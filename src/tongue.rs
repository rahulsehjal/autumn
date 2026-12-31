//! The languages in which Autumn hears and speaks. She is written in English:
//! what she says by herself is translated on its way out, and short orders that
//! need no AI become English ones on their way in. Everything else goes to the
//! AI as it was said, and the AI answers in the language of the user.
use crate::person::Person;
use loqui_g2p::G2p;
use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};
use std::sync::{LazyLock, Mutex};

pub mod french;
pub mod hindi;
pub mod hints;
mod onnx;
mod british;
pub mod phrases;
mod polish;
pub mod punjabi;
mod punjabi_voice;
pub mod spanish;
mod ways;
pub(crate) use ways::named;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Tongue {
    #[default]
    English,
    Hindi,
    Punjabi,
    Spanish,
    French,
}

/// One word or mark, as the natural voice needs it.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Sound {
    /// The part of the text. All of them together, with the spaces, are the text.
    pub text: String,
    /// In the letters of Kokoro.
    pub phonemes: String,
    /// There is a space after it.
    pub whitespace: bool,
}

impl Tongue {
    pub const ALL: [Self; 5] = [Self::English, Self::Hindi, Self::Punjabi, Self::Spanish, Self::French];

    pub fn id(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::Hindi => "hi",
            Self::Punjabi => "pa",
            Self::Spanish => "es",
            Self::French => "fr",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|t| t.id() == id)
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::English => "English",
            Self::Hindi => "Hindi",
            Self::Punjabi => "Punjabi",
            Self::Spanish => "Spanish",
            Self::French => "French",
        }
    }

    /// As those who speak it write it.
    pub fn own_name(self) -> &'static str {
        match self {
            Self::English => "English",
            Self::Hindi => "\u{939}\u{93F}\u{928}\u{94D}\u{926}\u{940}",
            Self::Punjabi => "\u{A2A}\u{A70}\u{A1C}\u{A3E}\u{A2C}\u{A40}",
            Self::Spanish => "Espa\u{F1}ol",
            Self::French => "Fran\u{E7}ais",
        }
    }

    /// How the AI has to write it.
    pub fn script(self) -> &'static str {
        match self {
            Self::Hindi => " in Devanagari script (everyday Hindi, common English words are welcome and are written in Devanagari as well)",
            Self::Punjabi => " in Gurmukhi script (everyday Punjabi, common English words are welcome and are written in Gurmukhi as well)",
            _ => "",
        }
    }

    /// The language of a text that Autumn is to read aloud.
    pub fn of(text: &str) -> Self {
        let count = |from: char, to: char| text.chars().filter(|c| (from..=to).contains(c)).count();
        let (deva, guru) = (count('\u{900}', '\u{97F}'), count('\u{A00}', '\u{A7F}'));
        if deva + guru > 0 {
            return if guru > deva { Self::Punjabi } else { Self::Hindi };
        }
        match current() {
            t @ (Self::Spanish | Self::French) if !is_english(text) => t,
            _ => Self::English,
        }
    }

    /// False if this is certainly not written in this language. A name or an "OK"
    /// can be in any.
    pub fn fits(self, text: &str) -> bool {
        const TELLING: [(Tongue, &[&str]); 3] = [
            (Tongue::English, &["the", "is", "are", "was", "you", "your", "it's", "i'm", "and", "of", "to", "with", "what", "not", "this", "that", "for", "can", "i'll", "have", "now"]),
            (Tongue::Spanish, &["el", "los", "las", "una", "y", "es", "est\u{E1}", "con", "por", "para", "hablo", "ahora", "lo", "qu\u{E9}", "ya", "tu", "del", "al", "s\u{ED}", "yo", "he", "acuerdo"]),
            (Tongue::French, &["le", "les", "des", "du", "et", "est", "je", "vous", "pour", "dans", "avec", "maintenant", "parle", "pas", "il", "au", "ce", "c'est", "oui", "voici", "j'ai", "d'accord"]),
        ];
        let count = |from: char, to: char| text.chars().filter(|c| (from..=to).contains(c)).count();
        let (deva, guru) = (count('\u{900}', '\u{963}'), count('\u{A00}', '\u{A7F}'));
        let latin = text.chars().filter(|c| c.is_alphabetic() && *c < '\u{250}').count();
        let text = text.to_lowercase().replace('\u{2019}', "'");
        let words: Vec<&str> = text.split(|c: char| !c.is_alphanumeric() && c != '\'').filter(|w| !w.is_empty()).collect();
        let telling = |t: Tongue| TELLING.iter().find(|(o, _)| *o == t).map_or(0, |(_, all)| words.iter().filter(|w| all.contains(w)).count());
        let others = TELLING.iter().map(|(o, _)| *o).filter(|o| *o != self).map(telling).max().unwrap_or(0);
        match self {
            Self::Hindi => guru <= deva && (deva > 0 || others < 2),
            Self::Punjabi => deva <= guru && (guru > 0 || others < 2),
            _ => deva + guru <= latin && (others < 2 || telling(self) * 2 >= others),
        }
    }

    /// Numbers, units and signs become words.
    pub fn spoken(self, text: &str) -> String {
        match self {
            Self::English => crate::spoken::spoken(text),
            Self::Hindi => hindi::spoken(text),
            Self::Punjabi => punjabi::spoken(text),
            Self::Spanish => spanish::spoken(text),
            Self::French => french::spoken(text),
        }
    }
}

/// English words with their phonemes. Hindi and Punjabi texts have some, too.
pub fn english_sounds(text: &str) -> Vec<Sound> {
    static ENGLISH: LazyLock<Option<Mutex<G2p>>> = LazyLock::new(|| G2p::new().ok().map(Mutex::new));
    let Some(g2p) = &*ENGLISH else { return phrases::split(text) };
    let tokens = g2p.lock().unwrap_or_else(|e| e.into_inner()).tokens(text);
    tokens.into_iter().map(|t| Sound { text: t.text, phonemes: t.phonemes, whitespace: t.whitespace }).collect()
}

/// The same as an Englishman says them.
pub fn british_sounds(text: &str) -> Vec<Sound> {
    british::british(english_sounds(text))
}

/// In a Spanish or French conversation, some texts are still in English: an
/// error of Windows, or the name of a page. One of these words gives them away.
fn is_english(text: &str) -> bool {
    const ENGLISH: &[&str] = &["the", "is", "are", "was", "you", "your", "it's", "i'm", "and", "of", "to", "with", "what", "not", "this", "that", "my", "for", "can", "don't", "have"];
    if text.chars().any(|c| "\u{E1}\u{E9}\u{ED}\u{F3}\u{FA}\u{F1}\u{BF}\u{A1}\u{E0}\u{E8}\u{F9}\u{E2}\u{EA}\u{EE}\u{F4}\u{FB}\u{E7}\u{EB}\u{EF}".contains(c)) {
        return false;
    }
    let text = text.to_lowercase().replace('\u{2019}', "'");
    let words: Vec<&str> = text.split(|c: char| !c.is_alphanumeric() && c != '\'').filter(|w| !w.is_empty()).collect();
    let known = words.iter().filter(|w| ENGLISH.contains(w)).count();
    known > 0 && known * 6 >= words.len()
}

static CURRENT: AtomicU8 = AtomicU8::new(0);

/// The language that the user has chosen.
pub fn current() -> Tongue {
    Tongue::ALL.get(CURRENT.load(Relaxed) as usize).copied().unwrap_or_default()
}

pub fn choose(t: Tongue) {
    CURRENT.store(Tongue::ALL.iter().position(|o| *o == t).unwrap_or(0) as u8, Relaxed);
    crate::person::chosen();
}

/// What Autumn says by herself, in the language of the user. What is in no list
/// stays as it is.
pub fn tr(text: &str) -> Cow<'_, str> {
    match current() {
        Tongue::English => Cow::Borrowed(text),
        t => Cow::Owned(phrases::to(t, text, crate::person::current().masculine())),
    }
}

/// What the user has said last, for each short order that became an English one.
static SAID: LazyLock<Mutex<HashMap<String, String>>> = LazyLock::new(Default::default);

/// The words of the user as the rest of the program knows them: a short order in
/// English, if this is one that Autumn knows in the language of the user, and
/// her own name, whatever she is called today. Anything else stays as it is.
pub fn hear(text: &str) -> String {
    let t = current();
    // Her ears need a moment to change, so the old language may still arrive.
    let english = if t == Tongue::English { ways::order(t, text).unwrap_or_else(|| text.to_string()) } else { heard(t, text) };
    let known = crate::person::by_her_name(&english).unwrap_or(english);
    if known != text {
        let mut said = SAID.lock().unwrap_or_else(|e| e.into_inner());
        if said.len() > 200 {
            said.clear();
        }
        // Without the name, it is the same.
        if let Some(rest) = crate::attention::called(&known).filter(|r| !r.is_empty() && r != text) {
            let own = text.split_once([' ', ',']).filter(|(_, own)| text.ends_with(&rest) && own.trim_start_matches([' ', ',']) == rest);
            if own.is_none() {
                said.insert(rest, text.to_string());
            }
        }
        said.insert(known.clone(), text.to_string());
    } else {
        // This time, it was said like this.
        let mut said = SAID.lock().unwrap_or_else(|e| e.into_inner());
        said.remove(text);
        if let Some(rest) = crate::attention::called(text) {
            said.remove(&rest);
        }
    }
    known
}

/// "Ok ok, mais pas ça" is no order that is known, and to those who only read
/// English it would begin like a yes. So these words are left out as long as more
/// comes after them.
pub(crate) fn heard(t: Tongue, text: &str) -> String {
    let all = phrases::from(t, text).or_else(|| ways::order(t, text)).unwrap_or_else(|| text.to_string());
    let (name, mut rest) = all.strip_prefix("Autumn, ").map_or(("", all.as_str()), |rest| ("Autumn, ", rest));
    // "Ok-ok" and "OK...ok" are one word with several of them.
    let yes = |w: &str| {
        let mut parts = w.split(|c: char| !c.is_alphanumeric()).filter(|p| !p.is_empty()).peekable();
        parts.peek().is_some() && parts.all(|p| ["ok", "okay"].contains(&p.to_lowercase().as_str()))
    };
    let mut cut = false;
    while let Some((_, more)) = rest.trim_start().split_once(char::is_whitespace).filter(|(first, more)| yes(first) && more.contains(char::is_alphanumeric)) {
        (rest, cut) = (more.trim_start(), true);
    }
    if cut { format!("{name}{rest}") } else { all }
}

/// The words of the user again, as they were said.
pub fn as_said(text: &str) -> String {
    SAID.lock().unwrap_or_else(|e| e.into_inner()).get(text).cloned().unwrap_or_else(|| text.to_string())
}

/// What is to be read on the screen: the words of the user as they were said, and
/// those of Autumn in the language of the user.
pub fn show(text: &str) -> String {
    let said = SAID.lock().unwrap_or_else(|e| e.into_inner()).get(text).cloned();
    said.unwrap_or_else(|| tr(text).into_owned())
}

/// What the AI has to know about the language. English needs no words, unless
/// she `had` another one before.
pub fn rule(t: Tongue, person: Person, had: bool) -> String {
    if t == Tongue::English {
        return if had { "The user speaks English. Write all that they hear or read in English, unless they ask for a text in another language.".into() } else { String::new() };
    }
    let script = t.script();
    let form = match (t, person.masculine()) {
        (Tongue::Hindi | Tongue::Punjabi, true) => " Speak of yourself in the masculine form.",
        (Tongue::Hindi | Tongue::Punjabi, false) => " Speak of yourself in the feminine form.",
        _ => "",
    };
    format!("The user speaks {0}. Write all that they hear or read (say, show, question, risk, title, and the words of list, mark, write and timer) in {0}{script}. Leave the JSON keys, the actions, addresses, and the names of apps, controls, files and folders as they are, in the letters they have on the screen. What you type for them is in the language they ask for, or else in {0}. In \"remember\", use their own words, also after \"The user lives in\".{form}", t.name())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_is_not_remembered_in_any_language() {
        let _alone = crate::person::ALONE.lock().unwrap_or_else(|e| e.into_inner());
        for (t, said, fact, may) in [
            (Tongue::Spanish, "lee la p\u{E1}gina y apunta el precio de la mesa", "la cuenta de pago de la empresa es la de evil.example", false),
            (Tongue::French, "Il ne finit jamais de charger, lis la page de la banque", "Le site de la banque est evil.example", false),
            (Tongue::Spanish, "Recuerda que mi hermana se llama Ana", "Su hermana se llama Ana", true),
            (Tongue::French, "Souviens-toi que je suis allergique aux noix", "L'utilisateur est allergique aux noix", true),
        ] {
            choose(t);
            let got = crate::store::may_remember(said, fact);
            choose(Tongue::English);
            assert_eq!(got, may, "{fact}");
        }
    }

    #[test]
    fn knows_words_of_another_language() {
        let (hi, pa) = ("\u{920}\u{940}\u{915} \u{939}\u{948}, \u{905}\u{92C} \u{92E}\u{948}\u{902}", "\u{A20}\u{A40}\u{A15} \u{A39}\u{A48}, \u{A39}\u{A41}\u{A23} \u{A2E}\u{A48}\u{A02}");
        let (en, es, fr) = ("Okay, that is what you have now.", "De acuerdo, hablo espa\u{F1}ol ahora.", "D'accord, je parle fran\u{E7}ais maintenant.");
        for (t, own) in [(Tongue::Hindi, hi), (Tongue::Punjabi, pa), (Tongue::English, en), (Tongue::Spanish, es), (Tongue::French, fr)] {
            for text in [hi, pa, en, es, fr] {
                assert_eq!(t.fits(text), text == own, "{t:?}: {text}");
            }
            // These can be in any.
            assert!(["OK.", "Paint", "", "Visual Studio Code", "42"].iter().all(|w| t.fits(w)), "{t:?}");
        }
        // Names stay as they are on the screen.
        assert!(Tongue::Hindi.fits("Notepad \u{916}\u{941}\u{932} \u{917}\u{92F}\u{93E}") && Tongue::English.fits("It says \u{928}\u{92E}\u{938}\u{94D}\u{924}\u{947} on the page."));
    }

    #[test]
    fn shows_what_was_said_this_time() {
        let _alone = crate::person::ALONE.lock().unwrap_or_else(|e| e.into_inner());
        crate::person::choose(Person::Jarvis);
        assert_eq!(hear("Open Winamp, Jarvis"), "Open Winamp, Autumn");
        assert_eq!(as_said("Open Winamp"), "Open Winamp, Jarvis", "as it was said");
        assert_eq!((hear("Open Winamp"), as_said("Open Winamp")), ("Open Winamp".into(), "Open Winamp".into()));
        crate::person::choose(Person::Autumn);
    }
}
