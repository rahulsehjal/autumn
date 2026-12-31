//! Decides which sentences are meant for Autumn. The microphone stays on, so it
//! also hears what people say to each other, on the phone or on television.
use crate::{chat, sites, steer, tongue};
use std::time::{Duration, Instant};

/// After this long without a request, a sentence needs the name, or it must be
/// a clear order.
const DROWSY: Duration = Duration::from_secs(10 * 60);
/// So many sentences in a row that were not for Autumn mean the same.
const STRANGERS: u32 = 3;
/// For this long after her name was called, or after she has spoken, everything
/// is meant for Autumn, even during a phone call.
const CALLED: Duration = Duration::from_secs(12);

/// What it takes to be heard.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    /// Any request counts.
    Any,
    /// An order such as "Open Paint", or the name and anything else.
    Order,
    Name,
}

#[derive(Debug, Default)]
pub struct Attention {
    /// When the user last turned to Autumn.
    last: Option<Instant>,
    /// When her name was called, or when she said something.
    called: Option<Instant>,
    strangers: u32,
    /// She was sent to sleep.
    asleep: bool,
}

impl Attention {
    /// The user has asked for something, or touched the ring.
    pub fn wake(&mut self, now: Instant) {
        *self = Self { last: Some(now), called: self.called, strangers: 0, asleep: false };
    }

    /// What comes next is meant for Autumn in any case.
    pub fn expect(&mut self, now: Instant) {
        self.wake(now);
        self.called = Some(now);
    }

    /// Autumn says something that takes so long. An answer may follow, but this
    /// wakes nothing up.
    pub fn spoke(&mut self, now: Instant, length: Duration) {
        if self.asleep {
            return;
        }
        let end = self.called.map_or(now, |t| t.max(now)) + length;
        // What was read for ten minutes can still be talked about.
        if self.last.is_some_and(|t| now.saturating_duration_since(t) < DROWSY) {
            self.last = self.last.max(Some(end));
        }
        self.called = Some(end);
    }

    /// Something was asked for without the name. What follows still counts, but
    /// only what comes of it can show that it was meant for Autumn.
    pub fn overheard(&mut self, now: Instant, public: bool) {
        self.last = Some(now);
        if !public {
            self.called = Some(now);
        }
    }

    /// Something came of it.
    pub fn proved(&mut self, now: Instant) {
        if !self.asleep {
            self.wake(now);
        }
    }

    /// A sentence turned out to be meant for somebody else.
    pub fn stranger(&mut self) {
        self.strangers += 1;
        self.called = None;
    }

    /// Only the name counts until it is called again.
    pub fn sleep(&mut self) {
        *self = Self { asleep: true, ..Self::default() };
    }

    /// `public`: other people are being heard as well, as in a call.
    pub fn level(&self, now: Instant, public: bool) -> Level {
        let within = |t: Option<Instant>, time| t.is_some_and(|t| now.saturating_duration_since(t) < time);
        if within(self.called, CALLED) {
            Level::Any
        } else if self.asleep || public {
            Level::Name
        } else if self.strangers < STRANGERS && within(self.last, DROWSY) {
            Level::Any
        } else {
            Level::Order
        }
    }

    /// The words so far without the name, if they are meant for Autumn. They
    /// are empty if there is only the name.
    pub fn admit(&self, text: &str, now: Instant, public: bool) -> Option<String> {
        let level = self.level(now, public);
        match call(text) {
            // What was said before the name was meant for her as well.
            Some(c) if c.late && (level == Level::Any || (level == Level::Order && orders(text))) => Some(text.to_string()),
            Some(c) => Some(c.words.to_string()),
            None => match level {
                Level::Any => Some(text.to_string()),
                Level::Order => (orders(text) || asks_her(text)).then(|| text.to_string()),
                Level::Name => None,
            },
        }
    }
}

/// An order that nobody says to somebody else. In her own language, the words of the
/// user are looked at as well: "Busca tus zapatos" has become "search for tus
/// zapatos", but "busca" also means "find".
fn orders(text: &str) -> bool {
    is_order(text, &tongue::as_said(text))
}

fn is_order(text: &str, said: &str) -> bool {
    steer::orders(text) && !homely(said)
}

/// "Cherche tes chaussures", "Tape dans tes mains" and "Cierra la ventana" are said
/// in every home.
fn homely(said: &str) -> bool {
    const SEEK: &[&str] = &["busca", "búscame", "buscar", "buscas", "cherche", "cherchez", "chercher"];
    /// What comes next is somebody, or belongs to somebody.
    const WHOSE: &[&str] = &["a", "al", "tu", "tus", "su", "sus", "mi", "mis", "nuestro", "nuestra", "ton", "ta", "tes", "votre", "vos", "son", "sa", "ses", "mon", "ma", "mes", "notre", "nos"];
    const WEB: &[&str] = &["internet", "web", "google", "googlea", "línea", "ligne", "net", "red", "navegador", "navigateur"];
    /// What people have lost, and not on the web.
    const LOST: &[&str] = &["llaves", "gafas", "lentes", "zapatos", "mando", "control", "cargador", "cartera", "bolso", "abrigo", "clés", "clefs", "lunettes", "chaussures", "télécommande", "chargeur", "portefeuille", "manteau", "sac"];
    const THE: &[&str] = &["el", "la", "las", "los", "le", "les", "l"];
    const TAP: &[&str] = &["tape", "tapez", "taper"];
    const ON: &[&str] = &["dans", "des", "sur", "du", "au"];
    const WINDOW: &[[&str; 3]] = &[["cierra", "la", "ventana"], ["cerrar", "la", "ventana"], ["ferme", "la", "fenêtre"], ["fermez", "la", "fenêtre"], ["fermer", "la", "fenêtre"]];
    let text = said.to_lowercase();
    let all: Vec<&str> = text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    // "Oye, busca ...", "Tu peux chercher ..."
    let verb = |list: &[&str]| all.iter().take(4).position(|w| list.contains(w));
    let next = |i: usize| all[i + 1..].iter().find(|w| **w != "moi").copied().unwrap_or_default();
    let web = || all.iter().any(|w| WEB.contains(w)) || (0..all.len()).any(|i| (1..=2).any(|n| i + n <= all.len() && all[i].len() > 1 && sites::named(&all[i..i + n].join(" ")).is_some()));
    verb(SEEK).is_some_and(|i| (WHOSE.contains(&next(i)) || (THE.contains(&next(i)) && all.last().is_some_and(|w| LOST.contains(w)))) && !web()) || verb(TAP).is_some_and(|i| ON.contains(&next(i)) || all[i + 1..].starts_with(&["à", "la"])) || (all.len() < 7 && all.windows(3).any(|w| WINDOW.iter().any(|o| w == o)) && !all.contains(&"actual"))
}

/// "Are you there?" But a family also says "Good morning" and "Say that again".
fn asks_her(text: &str) -> bool {
    matches!(chat::own(text), Some(chat::Own::Say(_) | chat::Own::Wish(_))) && !text.to_lowercase().contains("good ")
}

fn bare(w: &str) -> String {
    w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase()
}

/// What is asked for in a sentence that calls Autumn by her name, at the
/// beginning or at the end: "Hey Autumn, open Paint", "Good morning, Autumn".
/// In "I love autumn" nobody calls her. Her old name counts as well.
pub fn called(text: &str) -> Option<String> {
    call(text).map(|c| c.words.to_string())
}

struct Call<'a> {
    /// What is asked for.
    words: &'a str,
    /// Something else was said before, perhaps to somebody else.
    late: bool,
}

/// "They autumn" is what is left of a quick "Hey Autumn".
const HELLO: &[&str] = &["hey", "hay", "hi", "hello", "ok", "okay", "yo", "dear", "they"];
const FILLER: &[&str] = &["so", "and", "now", "well", "uh", "um", "oh", "ah", "please", "alright", "right", "no", "yes", "yeah", "there", "then", "but", "listen", "look"];
/// What the recogniser writes when "Hey" and the name run together.
const JOINED: &[&str] = &["heyautumn", "hayautumn", "hiautumn", "haywingman", "heywingman", "heyingman", "hiwingman"];
/// What the name can sound like. This counts only after a greeting.
const ALIKE: &[&str] = &[
    "autumns", "autum", "autom", "automn", "automne", "autun", "auto", "autumnal", "ottoman", "ottom", "ottum", "ottam", "otom", "otum", "otam", "atom", "atum", "odom", "item", "bottom", "autism",
    "ringman", "winkman", "wigman", "winman", "wickman", "wyngman", "wingmann", "wingham", "wingmen's", "wegman",
];
/// Before the name at the end of a sentence: then it is about the season, or
/// about a wingman.
const ABOUT: &[&str] = &[
    "a", "an", "the", "my", "your", "his", "her", "our", "their", "is", "was", "be", "as", "of", "to", "with", "for", "called", "like", "good", "best", "and", "or", "this", "that", "s",
    "in", "until", "till", "by", "since", "before", "after", "during", "through", "throughout", "from", "about", "on", "into", "than", "next", "last", "every", "each", "early", "late", "mid", "it's", "that's",
    "when", "if", "not", "love", "loves", "likes", "liked", "loved", "hate", "hates", "prefer", "enjoy", "miss", "name", "word", "draw", "paint", "type", "write", "say", "spell", "search", "google",
    "translate", "play", "show", "find", "happy", "beautiful", "warm", "cold", "golden", "favorite",
];
const SEASONS: &[&str] = &["spring", "summer", "winter", "fall"];
/// After the name at the beginning: then something is told about it.
const TELLS: &[&str] = &[
    "is", "was", "has", "had", "does", "app", "project", "code", "program", "movie", "window", "icon", "should", "will", "said", "says", "in", "of", "and", "or", "comes", "came", "starts", "started", "begins",
    "began", "ends", "ended", "arrives", "leaves", "leaf", "season", "weather", "colors", "colours", "break", "sale", "sales", "semester", "term", "collection", "festival", "days", "day", "wind", "winds", "sun",
    "storm", "storms", "equinox", "vibes", "fashion", "wedding", "evenings", "mornings", "nights",
];
/// "Autumn, is it going to rain?" tells nothing.
const ASKED: &[&str] = &["it", "there", "this", "that", "my"];
/// What becomes of the name if it is said quickly. This counts only before an
/// order.
const HASTY: &[&str] = &["bottom", "autum", "autom"];
/// And of "stop" after the name.
const STOP: &[&str] = &["stub", "stab", "stob", "stopp", "starbe", "stopped", "step", "stock", "stuff"];

fn call(text: &str) -> Option<Call<'_>> {
    let spots: Vec<(usize, &str)> = text.split_whitespace().map(|w| (w.as_ptr() as usize - text.as_ptr() as usize, w)).collect();
    let words: Vec<String> = spots.iter().map(|(_, w)| bare(w)).collect();
    let hello = |i: usize| i > 0 && HELLO.contains(&words[i - 1].as_str());
    let ends = |i: usize| spots[i].1.ends_with(['.', '!', '?', '\u{2026}']);
    let about = |i: usize, list: &[&str]| words.get(i).is_some_and(|w| list.contains(&w.as_str()));
    let after = |i: usize| spots.get(i).map_or("", |&(from, _)| &text[from..]);
    if about(0, HASTY) && (steer::orders(after(1)) || steer::means_stop(after(1)) || (words.len() == 2 && about(1, STOP))) {
        return Some(Call { words: if about(1, STOP) { "stop" } else { after(1) }, late: false });
    }
    (0..words.len()).find_map(|at| {
        let long = match words[at].as_str() {
            "autumn" | "wingman" | "wingmen" => 1,
            "wing" if about(at + 1, &["man", "men"]) => 2,
            w if JOINED.contains(&w) || (hello(at) && ALIKE.contains(&w)) => 1,
            _ => return None,
        };
        let next = at + long;
        // Where the sentence with the name in it begins.
        let first = (0..at).rev().find(|&i| ends(i)).map_or(0, |i| i + 1);
        let greeted = hello(at) || JOINED.contains(&words[at].as_str()) || (first..at).any(|i| about(i, HELLO));
        let begins = (first..at).all(|i| about(i, HELLO) || about(i, FILLER)) || hello(at);
        let last = next == words.len();
        if begins && (first == 0 || greeted || !last) {
            let clear = greeted || spots[next - 1].1.ends_with([',', '.', '!', '?', ':']);
            let told = about(next, TELLS) && (!about(next + 1, ASKED) || about(next + 2, &["favorite", "favourite"]));
            let rest = if about(next, STOP) && next + 1 == words.len() { "stop" } else { after(next) };
            // "Hey Autumn. Hey Autumn, open Paint."
            let again = call(rest).filter(|c| !c.late && !rest.starts_with(c.words));
            let words = again.map_or(rest.trim(), |c| c.words);
            let before = (0..at).any(|i| !about(i, HELLO) && !about(i, FILLER));
            return (clear || !told).then_some(Call { words, late: before });
        }
        // "Open Paint, Autumn", but not "spring, summer, autumn".
        let named = last && at > 0 && !about(at - 1, SEASONS) && !about(at - 1, &["and", "or"]) && (spots[at - 1].1.ends_with([',', '.', '!', '?']) || !about(at - 1, ABOUT));
        named.then(|| Call { words: text[..spots[at].0].trim_end_matches(|c: char| c.is_whitespace() || c == ','), late: false })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_when_she_is_called() {
        for (said, meant) in [
            ("Hey Autumn, open up the paint and draw a hut", "open up the paint and draw a hut"),
            ("Hay autumn open up the paint", "open up the paint"),
            ("Autumn.", ""),
            ("Autumn open Paint", "open Paint"),
            ("Autumn opened up the paint and draw a hut", "opened up the paint and draw a hut"),
            ("Okay, Autumn, stop!", "stop!"),
            ("Heyautumn", ""),
            ("They autumn opened up the paint", "opened up the paint"),
            ("Autumn stub", "stop"),
            ("Bottom stab", "stop"),
            ("Bottom stop", "stop"),
            ("Bottom open paint", "open paint"),
            ("Hey atom, what time is it?", "what time is it?"),
            ("Uh, hey Autumn can you scroll down", "can you scroll down"),
            ("Good morning, Autumn.", "Good morning"),
            ("Thank you, Autumn!", "Thank you"),
            ("Thank you autumn", "Thank you"),
            ("Are you there, Autumn?", "Are you there"),
            ("What is this, Autumn?", "What is this"),
            ("Open Paint. Autumn.", "Open Paint."),
            ("Hey Autumn is Chrome open?", "is Chrome open?"),
            ("Autumn is it going to rain today", "is it going to rain today"),
            ("Autumn, is Chrome open?", "is Chrome open?"),
            ("Hey Autumn, open the autumn folder", "open the autumn folder"),
            ("Autumn, what is autumn like in Japan?", "what is autumn like in Japan?"),
            ("Hey Autumn. Hey Autumn, open Paint", "open Paint"),
            // She is called in the middle of other people's talk.
            ("And then he said no. Hey Autumn, open Chrome", "open Chrome"),
            ("That was fun. Autumn, stop the music.", "stop the music."),
            ("I love autumn. Hey Autumn, open Paint", "open Paint"),
            ("and so on hey Autumn", ""),
            // The old name.
            ("Hey Wingman, open Paint", "open Paint"),
            ("Haywingman", ""),
            ("Okay, wing man, stop!", "stop!"),
            ("Good morning, Wingman.", "Good morning"),
        ] {
            assert_eq!(called(said).as_deref(), Some(meant), "{said}");
        }
        for s in [
            "I love autumn", "In autumn the leaves fall", "Autumn is my favorite season", "Autumn leaves are falling", "What is the weather like in autumn?", "It's autumn", "This autumn", "Spring, summer, autumn",
            "Winter and autumn", "Autumn in New York", "The autumn sale starts today", "Autumn starts in September", "How many days until autumn", "It rained. Autumn is here", "Show me pictures of autumn", "Early autumn.",
            "My friend was my wingman at the party last night", "He is a wingman", "Wingman is great", "The Wingman app is running", "Hey", "Open the Wingman folder", "Is that a wing", "Hey man, look at that",
            "The atom is small", "Bottom right corner", "Bottom", "Auto save is off", "",
        ] {
            assert_eq!(called(s), None, "{s}");
        }
    }

    #[test]
    fn keeps_what_was_said_before_the_name() {
        let now = Instant::now();
        let mut a = Attention::default();
        let both = "Open up the paint. Autumn, draw a hut.";
        assert_eq!(a.admit(both, now, false).as_deref(), Some(both), "an order");
        assert_eq!(a.admit("He said no. Autumn, draw a hut.", now, false).as_deref(), Some("draw a hut."));
        assert_eq!(a.admit(both, now, true).as_deref(), Some("draw a hut."), "the rest may come from a film");
        a.wake(now);
        assert_eq!(a.admit("Make it red. Autumn, draw a hut.", now, false).as_deref(), Some("Make it red. Autumn, draw a hut."));
    }

    #[test]
    fn listens_to_everything_only_while_it_is_needed() {
        let start = Instant::now();
        let after = |s: u64| start + Duration::from_secs(s);
        let mut a = Attention::default();
        assert_eq!(a.level(start, false), Level::Order, "nobody has spoken to it yet");
        a.wake(start);
        assert_eq!((a.level(after(599), false), a.level(after(601), false)), (Level::Any, Level::Order));
        assert_eq!(a.admit("make it blue", after(30), false).as_deref(), Some("make it blue"));
        assert_eq!(a.admit("make it blue", after(700), false), None);
        assert_eq!(a.admit("Open up the paint", after(700), false).as_deref(), Some("Open up the paint"));
        assert_eq!(a.admit("Hey Autumn, make it blue", after(700), false).as_deref(), Some("make it blue"));
        // In a call.
        assert_eq!(a.admit("Open up the paint", after(30), true), None);
        assert_eq!(a.admit("Autumn, open up the paint", after(30), true).as_deref(), Some("open up the paint"));
        a.expect(after(30));
        assert_eq!(a.admit("Make it blue", after(40), true).as_deref(), Some("Make it blue"));
        assert_eq!(a.admit("Make it blue", after(43), true), None);
        // People in the room talk to each other.
        (0..3).for_each(|_| a.stranger());
        assert_eq!(a.level(after(60), false), Level::Order);
        a.wake(after(61));
        assert_eq!(a.level(after(62), false), Level::Any);
        a.sleep();
        assert_eq!((a.level(after(63), false), a.admit("Open Paint", after(63), false)), (Level::Name, None));
        assert_eq!(a.admit("Hey Autumn", after(63), false).as_deref(), Some(""));
        // Neither a reminder nor the end of a task wakes her up.
        a.spoke(after(70), Duration::from_secs(3));
        a.proved(after(74));
        assert_eq!(a.level(after(75), false), Level::Name);
    }

    #[test]
    fn a_long_text_is_not_the_end_of_a_conversation() {
        let start = Instant::now();
        let after = |s: u64| start + Duration::from_secs(s);
        let mut a = Attention::default();
        a.wake(start);
        a.spoke(after(5), Duration::from_secs(720));
        assert_eq!((a.level(after(1000), false), a.level(after(1400), false)), (Level::Any, Level::Order));
        // But a reminder does not begin a new one.
        a.spoke(after(2000), Duration::from_secs(3));
        assert_eq!((a.level(after(2010), false), a.level(after(2020), false)), (Level::Any, Level::Order));
        // One sentence of a call was meant for her, and the others were not.
        a.overheard(after(3000), true);
        assert_eq!((a.level(after(3001), true), a.level(after(3001), false)), (Level::Name, Level::Any));
    }

    #[test]
    fn knows_what_is_meant_after_a_quiet_while() {
        let now = Instant::now();
        let mut a = Attention::default();
        for s in [
            "Are you there?", "Can you hear me", "What day is it today", "Start Chrome", "Show me my downloads", "Set timer for ten minutes", "Stop the timer",
            "Turn off the music", "Lower the volume", "Next video", "Read this page to me", "Check my email", "Send an email to Sam", "Take screenshot", "How's the weather today", "What's on my screen",
        ] {
            assert!(a.admit(s, now, false).is_some(), "{s}");
        }
        assert_eq!(a.admit("Good morning", now, false), None);
        let talk = ["Did you call your mother", "She said she comes on Sunday", "Then we need more chairs", "I like it", "He is at home"];
        assert!(talk.iter().all(|s| a.admit(s, now, false).is_none()));
        // Others are talking all the time, and each sentence was looked at.
        for s in talk {
            a.overheard(now, false);
            assert!(a.admit(s, now, false).is_some());
            a.stranger();
        }
        assert_eq!((a.admit("Read this", now, false), a.level(now, false)), (None, Level::Order));
        assert!(a.admit("Open Paint", now, false).is_some() && a.admit("Are you there", now, false).is_some());
    }

    #[test]
    fn what_is_said_in_every_home_needs_her_name() {
        use tongue::Tongue::{French, Spanish};
        let mut wrong = Vec::new();
        for (t, home, orders) in [
            (Spanish, &["Busca tus zapatos", "Busca a tu hermano", "Cierra la ventana", "Oye, busca mis llaves", "¿Me buscas las gafas?"][..], &["Busca recetas de pan", "Busca a Shakira en YouTube", "Busca mi hotel en Google", "Cierra esta ventana", "Abre la calculadora"][..]),
            (French, &["Cherche tes chaussures", "Cherche les clés", "Tape dans tes mains", "Taper des mains", "Ferme la fenêtre", "Mais la musique..."], &["Cherche une recette de crêpes", "Cherche mon hôtel sur Google Maps", "Ferme cette fenêtre", "Tape bonjour à tous"]),
        ] {
            for (list, yes) in [(home, false), (orders, true)] {
                for s in list {
                    let heard = tongue::heard(t, s);
                    if is_order(&heard, s) != yes {
                        wrong.push(format!("{s} => {heard}"));
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }
}
