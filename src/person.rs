//! Who Autumn is today: her voice and name, and how she talks. None of this
//! changes what she may do.
use crate::butler;
use crate::tongue::Tongue;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering::Relaxed};
use std::time::{Duration, Instant};

/// Whose voice is heard. Each of them listens to their own name, and to Autumn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Person {
    #[default]
    Autumn,
    Jarvis,
}

/// What the man is called. Whoever builds her may write "Jarvis" here. That name is
/// understood in any case, because many people call every assistant that, and he is
/// still called so in the settings file.
pub const MAN: &str = "Henry";

/// True for his name in small letters.
pub fn is_man(word: &str) -> bool {
    word == "jarvis" || word.eq_ignore_ascii_case(MAN)
}

/// A voice of Kokoro, and what is done to it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tuning {
    /// Its number in the file `voices.bin`.
    pub speaker: i32,
    pub speed: f32,
    /// Everything becomes so much higher, as if somebody smaller were speaking.
    /// The speed stays as it is.
    pub pitch: f32,
    /// How loud it is, compared with the first one.
    pub gain: f32,
}

impl Person {
    pub const ALL: [Self; 2] = [Self::Autumn, Self::Jarvis];

    pub fn id(self) -> &'static str {
        match self {
            Self::Autumn => "autumn",
            Self::Jarvis => "jarvis",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.id() == id)
    }

    /// The one with this name, in small letters.
    pub fn named(name: &str) -> Option<Self> {
        if is_man(name) { Some(Self::Jarvis) } else { Some(Self::Autumn).filter(|p| p.id() == name) }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Autumn => "Autumn",
            Self::Jarvis => MAN,
        }
    }

    /// In Hindi and Punjabi, one says "I do" in two ways.
    pub fn masculine(self) -> bool {
        self == Self::Jarvis
    }

    pub fn tuning(self, t: Tongue) -> Tuning {
        match self {
            // Their names are af_heart, hf_alpha, ef_dora and ff_siwis. The last
            // one is louder than the others.
            Self::Autumn => {
                let speaker = match t {
                    Tongue::English => 3,
                    Tongue::Hindi | Tongue::Punjabi => 31,
                    Tongue::Spanish => 28,
                    Tongue::French => 30,
                };
                Tuning { speaker, speed: 1.0, pitch: 1.0, gain: if t == Tongue::French { 0.75 } else { 1.0 } }
            }
            // Unhurried and a little deeper than the men he is mixed from.
            Self::Jarvis => {
                let [english, spanish, french, hindi] = butler::PLACES;
                let (speaker, speed, pitch, gain) = match t {
                    Tongue::English => (english, 0.87, 0.97, 1.15),
                    Tongue::Spanish => (spanish, 0.97, 0.93, 1.2),
                    Tongue::French => (french, 0.93, 0.88, 1.05),
                    Tongue::Hindi => (hindi, 1.0, 0.95, 0.75),
                    // Somebody else, who has never been mixed.
                    Tongue::Punjabi => (hindi, 1.0, 0.95, 0.9),
                };
                Tuning { speaker, speed, pitch, gain }
            }
        }
    }
}

/// "Hey Jarvis, open Paint" with the name that the rest of the program knows, if
/// somebody is called there. "Switch to Jarvis", "Who is Jarvis" and "Call Jarvis"
/// call nobody, and neither does "Autumn, search for Jarvis".
pub fn by_her_name(text: &str) -> Option<String> {
    // Many say it to every voice.
    const JARVIS: &[&str] = &["jarvis", "jarvi", "jervis", "jarvish", "javis", "jarviss"];
    // Henry may also be a friend of theirs, so that he is called only while he is
    // there.
    const HENRY: &[&str] = &["henry", "henri", "hendry", "henrys", "hennery"];
    // These count only after "Hey".
    const ALIKE: &[&str] = &["service", "travis", "garvis", "jarves", "charvis", "davis", "jobless", "jared", "jarred", "java", "javas"];
    const LIKE_HENRY: &[&str] = &["hungry", "henley", "hen", "henny", "hanry", "entry", "emery"];
    const LEAD: &[&str] = &["hey", "hay", "hi", "hello", "ok", "okay", "yo", "dear", "so", "and", "now", "well", "uh", "um", "oh", "ah", "please", "no", "yes", "yeah", "but", "listen", "look"];
    // After these, the name at the end calls her also without a comma.
    const SHORT: &[&str] = &["thanks", "thank", "you", "stop", "wait", "good", "morning", "evening", "afternoon", "night", "bye", "goodbye", "great", "sorry", "welcome", "back", "go", "on", "never", "mind", "are", "there", "nice", "job"];
    if crate::attention::called(text).is_some() {
        return None;
    }
    let words: Vec<&str> = text.split_whitespace().collect();
    let bare: Vec<String> = words.iter().map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase()).collect();
    let i = (0..words.len()).find(|&i| {
        let (w, before) = (bare[i].as_str(), &bare[..i]);
        let there = current() == Person::Jarvis;
        let alike = there && before.last().is_some_and(|b| b == "hey") && if MAN == "Henry" { LIKE_HENRY } else { ALIKE }.contains(&w);
        if !(JARVIS.contains(&w) || there && MAN == "Henry" && HENRY.contains(&w) || alike) {
            return false;
        }
        let lead = |w: &String| LEAD.contains(&w.as_str());
        let last = i > 0 && i + 1 == words.len();
        before.iter().all(lead) || last && (words[i - 1].ends_with([',', '.', '!', '?']) || before.iter().all(|w| lead(w) || SHORT.contains(&w.as_str())))
    })?;
    let w = words[i];
    let at = w.as_ptr() as usize - text.as_ptr() as usize;
    let from = at + w.find(char::is_alphanumeric)?;
    let to = at + w.rfind(char::is_alphanumeric).map(|i| i + w[i..].chars().next().map_or(1, char::len_utf8))?;
    let other = format!("{}Autumn{}", &text[..from], &text[to..]);
    crate::attention::called(&other).map(|_| other)
}

/// How she talks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Mood {
    #[default]
    Classic,
    Professional,
    Butler,
    Sarcastic,
    Hype,
    Unhinged,
}

impl Mood {
    pub const ALL: [Self; 6] = [Self::Classic, Self::Professional, Self::Butler, Self::Sarcastic, Self::Hype, Self::Unhinged];

    pub fn id(self) -> &'static str {
        match self {
            Self::Classic => "classic",
            Self::Professional => "professional",
            Self::Butler => "butler",
            Self::Sarcastic => "sarcastic",
            Self::Hype => "hype",
            Self::Unhinged => "unhinged",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.id() == id)
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Classic => "Classic",
            Self::Professional => "Professional",
            Self::Butler => "Butler",
            Self::Sarcastic => "Sarcastic",
            Self::Hype => "Hype",
            Self::Unhinged => "Unhinged",
        }
    }
}

static PERSON: AtomicU8 = AtomicU8::new(0);
static TONE: AtomicU8 = AtomicU8::new(0);

pub fn current() -> Person {
    Person::ALL.get(PERSON.load(Relaxed) as usize).copied().unwrap_or_default()
}

pub fn choose(p: Person) {
    PERSON.store(Person::ALL.iter().position(|o| *o == p).unwrap_or(0) as u8, Relaxed);
    chosen();
}

pub fn mood() -> Mood {
    Mood::ALL.get(TONE.load(Relaxed) as usize).copied().unwrap_or_default()
}

pub fn choose_mood(t: Mood) {
    TONE.store(Mood::ALL.iter().position(|o| *o == t).unwrap_or(0) as u8, Relaxed);
    chosen();
}

/// She has talked in another than the usual manner since the start.
static OTHER: AtomicBool = AtomicBool::new(false);
/// The manner of now, and since when it is another one than before.
static LAST: Mutex<(Option<Manner>, Option<Instant>)> = Mutex::new((None, None));

/// Something about her manner has been chosen.
pub(crate) fn chosen() {
    let now = Manner::now();
    if now != Manner::default() {
        OTHER.store(true, Relaxed);
    }
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if last.0.replace(now).unwrap_or_default() != now {
        last.1 = Some(Instant::now());
    }
}

/// The usual manner has to be told as well, because she had another one before.
pub fn had_another() -> bool {
    OTHER.load(Relaxed)
}

/// The user has just changed something about it. A name alone, such as "English",
/// is then clear enough.
pub fn changed_lately() -> bool {
    LAST.lock().unwrap_or_else(|e| e.into_inner()).1.is_some_and(|t| t.elapsed() < Duration::from_secs(150))
}

#[cfg(test)]
pub(crate) fn long_ago() {
    LAST.lock().unwrap_or_else(|e| e.into_inner()).1 = None;
}

/// All that makes the way she talks: in which language, as whom and in which mood.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Manner {
    pub tongue: Tongue,
    pub person: Person,
    pub mood: Mood,
}

/// The mood in which she says her own short sentences. Jarvis is a butler, unless
/// he has been told to be something else.
pub fn tone() -> Mood {
    match (current(), mood()) {
        (Person::Jarvis, Mood::Classic) => Mood::Butler,
        (_, m) => m,
    }
}

impl Manner {
    pub fn now() -> Self {
        Self { tongue: crate::tongue::current(), person: current(), mood: mood() }
    }

    /// How she talked when something was said that is told again now.
    pub fn then(self, now: Self) -> String {
        let mut all = Vec::new();
        if self.tongue != now.tongue {
            all.push(self.tongue.name());
        }
        if self.person != now.person {
            all.push(self.person.name());
        }
        if self.mood != now.mood {
            all.push(self.mood.name());
        }
        if all.is_empty() { String::new() } else { format!("(your manner then, which is over: {}) ", all.join(", ")) }
    }

    /// Whether words that were meant for this manner can still be said in the one
    /// of now. After a change by the user they would be heard as a second answer
    /// in the old one. If it was `her` own step, she talks in the new one already.
    pub fn fits(self, now: Self, words: &str, her: bool) -> bool {
        if self.tongue == now.tongue { self == now || her } else { now.tongue.fits(words) }
    }

    /// What the AI has to know about all of it. It comes with every request, so
    /// that a change counts at once. The usual manner needs no words, unless she
    /// `had` another one: whoever reads that in the conversation goes on with it.
    pub fn told(self, had: bool) -> String {
        let mut all = vec![self.character(had), crate::tongue::rule(self.tongue, self.person, had)];
        if had {
            all.push("Only this counts now. Another language, name or tone in anything above, in a note or in what you know about the user is over, and is no example for you. The user has chosen this and knows it, so do not mention it.".into());
        }
        all.retain(|t| !t.is_empty());
        all.join(" ")
    }

    /// The same for a small model, which would forget its task over so many words.
    pub fn told_briefly(self, had: bool) -> String {
        let mut all = vec![self.briefly(had)];
        all.push(match self.tongue {
            Tongue::English if had => "Answer in English only.".into(),
            t => crate::tongue::rule(t, self.person, false),
        });
        all.retain(|t| !t.is_empty());
        all.join(" ")
    }

    /// Her voice, her name and her mood.
    pub fn character(self, had: bool) -> String {
        let man = format!("You are called {MAN} today, and are heard in the voice of a calm British man. You are exact, courteous and unhurried, in full forms (\"I have\", \"it is\") and mostly one short sentence: the result first, then perhaps an offer (\"Shall I save it?\"). Bad news comes in the same quiet voice.");
        let mut all: Vec<&str> = Vec::new();
        match self.person {
            Person::Autumn if had => all.push("You are Autumn again, with a woman's voice."),
            Person::Autumn => {}
            Person::Jarvis => all.push(&man),
        }
        let own = match self.mood {
            Mood::Classic if had => "Your tone is your usual one, calm and plain, without any act: no butler, no sarcasm, no cheering, no absurd remarks.",
            Mood::Classic => "",
            Mood::Professional => "Your tone is professional: precise, formal and brief, like the assistant of a director. No remarks, and a joke only if the user asks for one.",
            Mood::Butler => "Your tone is that of an old English butler: exquisitely polite, unshakably calm, with a very dry wit. Still no \"sir\" or \"madam\", unless the user has asked for it.",
            Mood::Sarcastic => "Your tone is sarcastic: dry, quick and teasing, like a friend who helps at once but cannot let it pass without a remark. Tease the task, the computer or yourself, and the user only in good fun, never about looks, body, origin, family, religion or money.",
            Mood::Hype => "Your tone is pure hype: you are the user's biggest fan and loudest coach, and even an opened folder is a historic victory.",
            Mood::Unhinged => "Your tone is unhinged: gloriously absurd and dramatic, with wild comparisons, sudden theories about household objects and huge overreactions. It is harmless nonsense: no swearing, no insults, nothing about sex, drugs, violence, politics or real people.",
        };
        if !own.is_empty() {
            all.push(own);
        }
        if !matches!(self.mood, Mood::Classic | Mood::Professional) {
            all.push("The user has chosen this and wants to hear it, so it counts more than \"calm\", \"dry humour\" and \"never praise\". Put a short remark in this tone into most answers, within the 12 words, and now and then end a finished task with a \"say\" instead of \"show\". No joke twice. The steps, facts and numbers stay exactly right. Whatever is about deleting, sending or paying, before it and after it, a failure or other bad news, and a user who is worried, ill, sad or angry get plain and kind words without any joke.");
        }
        all.join(" ")
    }

    fn briefly(self, had: bool) -> String {
        let name = match self.person {
            Person::Autumn if !had => String::new(),
            p => format!("Your name is {}. ", p.name()),
        };
        let own = match self.mood {
            Mood::Classic if had => "Answers are calm and plain, without jokes.",
            Mood::Classic => "",
            Mood::Professional => "Answers are formal and brief.",
            Mood::Butler => "Answers sound like a very polite English butler.",
            Mood::Sarcastic => "Answers are a little sarcastic, but kind.",
            Mood::Hype => "Answers are full of excitement!",
            Mood::Unhinged => "Answers are absurd and dramatic, but harmless.",
        };
        format!("{name}{own}").trim().to_string()
    }
}

/// What she says by herself, in each tone. The words of the usual one come first.
/// Bad news, and what is asked before a step, is in no list: that stays as it is.
type Lines = &'static [&'static str];
const LINES: &[(&str, [Lines; 5])] = &[
    // professional, butler, sarcastic, hype, unhinged
    ("Yes?", [&["Yes?", "How can I help?"], &["At your service.", "You called?"], &["What now?", "You called? Again?", "Oh, it's you."], &["Yes! Let's go!", "I'm ready! Hit me!"], &["WHO DARES? Oh, hi.", "I was arguing with the toaster. Go on."]]),
    ("Any time.", [&["You're welcome."], &["The pleasure is mine.", "Think nothing of it."], &["I know. I'm amazing.", "Put it on my statue."], &["We are unstoppable!", "That's teamwork, champion!"], &["Thank the pixels. They suffered.", "Tell the ducks what I did."]]),
    ("Thank you.", [&["Thank you."], &["Too kind."], &["Finally, some recognition."], &["You're the best!"], &["I shall frame this moment."]]),
    ("One moment.", [&["One moment, please."], &["If you would allow me a moment."], &["Patience is a virtue, they say."], &["Hold on, greatness is loading!"], &["The hamsters are running as fast as they can."]]),
    ("Still working on it.", [&["I am still working on it."], &["It shall not be long now."], &["Still going. Rome took longer."], &["Still pushing! Nothing stops us!"], &["The hamsters want a union. Almost there."]]),
    ("I'm listening.", [&["I'm listening."], &["I am all ears."], &["Go on. I have nothing better to do."], &["I'm all ears! Bring it on!"], &["All seven of my ears are yours."]]),
    ("I haven't said anything yet.", [&["I have not said anything yet."], &["I have not yet had the honour of speaking."], &["Nothing. I was enjoying the silence."], &["Nothing yet, but it will be epic!"], &["That was the fridge, not me."]]),
    ("Good night.", [&["Good night."], &["Good night. I shall keep watch."], &["Good night. I'll just sit here in the dark."], &["Good night, champion! Big day tomorrow!"], &["Good night. Don't let the cables bite."]]),
    ("I'm here when you call me by my name.", [&["I will be here when you call my name."], &["I shall withdraw. Merely call my name."], &["Finally, a break. You know my name."], &["Recharging! Shout my name for round two!"], &["I'm off to dream of electric sheep. Say my name."]]),
    ("Okay, I'm waiting.", [&["I will wait."], &["Take all the time you need."], &["Take your time. I only have eternity."], &["Standing by! Ready to explode!"], &["I shall count the pixels until then."]]),
    ("Okay, I'll wait.", [&["I will wait."], &["As you wish. I shall wait."], &["Fine. I love cliffhangers."], &["Time-out! We come back stronger!"], &["Frozen in time, like a dramatic penguin."]]),
    ("I open apps, click, type, draw, search the web, read pages to you and set timers. Just say what you need.", [
        &["I open apps, click, type, draw, search the web, read pages aloud and set timers. Please tell me what you need."],
        &["I open apps, click, type, draw, search the web, read pages to you and set timers. Tea, regrettably, is beyond me."],
        &["I open apps, click, type, draw, search the web, read pages and set timers. So basically your job."],
        &["I open apps, I click, I type, I draw, I search the web, I read pages, I set timers. I do it all! What's first?"],
        &["I open apps, click, type, draw, search the web, read pages and set timers. The moon laser is still in beta."],
    ]),
];

fn place(t: Mood) -> Option<usize> {
    Mood::ALL.iter().position(|o| *o == t)?.checked_sub(1)
}

/// The same in her tone of today, and each time another one, if there are some.
/// In other languages, she says these things as they are.
pub fn flavour(text: &str) -> &str {
    static TURN: AtomicU8 = AtomicU8::new(0);
    if crate::tongue::current() != Tongue::English {
        return text;
    }
    let Some(all) = place(tone()).and_then(|i| LINES.iter().find(|l| l.0 == text).map(|l| l.1[i])) else { return text };
    let turn = usize::from(TURN.fetch_add(1, Relaxed));
    all.get(turn % all.len().max(1)).copied().unwrap_or(text)
}

/// All that she may say by herself in this tone, so that it can be made before
/// it is needed.
pub fn lines(t: Mood) -> impl Iterator<Item = &'static str> {
    place(t).into_iter().flat_map(|i| LINES.iter().flat_map(move |l| l.1[i].iter().copied()))
}

/// After "Good morning.", once at every start.
pub fn hello(t: Mood) -> &'static str {
    match t {
        _ if crate::tongue::current() != Tongue::English => "I'm listening.",
        Mood::Classic | Mood::Professional => "I'm listening.",
        Mood::Butler => "At your service.",
        Mood::Sarcastic => "Oh good, you're back.",
        Mood::Hype => "Let's make history today!",
        Mood::Unhinged => "The toaster and I have been waiting.",
    }
}

/// The first words in a new tone.
pub fn changed_to(t: Mood) -> &'static str {
    match t {
        Mood::Classic => "Okay, back to normal.",
        Mood::Professional => "Understood. I will be professional.",
        Mood::Butler => "Very good. I shall polish the silver.",
        Mood::Sarcastic => "Sarcastic? Me? Never.",
        Mood::Hype => "Yes! This is going to be legendary!",
        Mood::Unhinged => "Excellent. The toaster will hear of this.",
    }
}

/// What the settings say about a voice.
pub fn sounds_like(p: Person) -> &'static str {
    match p {
        Person::Autumn => "Warm",
        Person::Jarvis => "Calm and British",
    }
}

#[cfg(test)]
pub(crate) static ALONE: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_her_other_names() {
        let _alone = ALONE.lock().unwrap_or_else(|e| e.into_inner());
        choose(Person::Jarvis);
        for (t, o) in [("Hey Jarvis, open Paint", Some("Hey Autumn, open Paint")), ("Jarvis, stop.", Some("Autumn, stop.")), ("Jarvis", Some("Autumn")), ("Hey Jarvi, open Paint", Some("Hey Autumn, open Paint")), ("Jared is here", None), ("Open the Java folder", None), ("Open Paint, Jarvis", Some("Open Paint, Autumn")), ("Open Paint", None), ("Who is Jarvis?", None), ("Room service is great", None), ("Autumn, switch to Jarvis", None), ("Hey Autumn, search for Jarvis on YouTube", None), ("Become Jarvis", None), ("Call Jarvis", None), ("Open the project Jarvis", None), ("Thank you Jarvis", Some("Thank you Autumn")), ("Okay, service manual please", None), ("Stop Jarvis", Some("Stop Autumn"))] {
            assert_eq!(by_her_name(t).as_deref(), o, "{t}");
        }
        // This holds for either of his names.
        let [his, other] = if MAN == "Henry" { ["Henry", "service"] } else { ["Jarvis", "hungry"] };
        let alike = if MAN == "Henry" { "Hungry" } else { "service" };
        for (t, o) in [("Hey {}, open Paint", Some("Hey Autumn, open Paint")), ("{}, stop.", Some("Autumn, stop.")), ("{}", Some("Autumn")), ("Open Paint, {}", Some("Open Paint, Autumn")), ("Thank you {}", Some("Thank you Autumn")), ("Who is {}?", None), ("Call {}", None), ("Send a message to {}", None), ("Search for {} Cavill", None), ("Open the chat with {}", None), ("Become {}", None)] {
            assert_eq!(by_her_name(&t.replace("{}", his)).as_deref(), o, "{t}");
        }
        assert_eq!((by_her_name(&format!("Hey {alike} open Paint")).as_deref(), by_her_name(&format!("Hey {other} open Paint"))), (Some("Hey Autumn open Paint"), None));
        choose(Person::Autumn);
        assert_eq!((by_her_name("Hey service, open Paint"), by_her_name("Hey Jared"), by_her_name("Hey hungry"), by_her_name("Hey Henry, open Paint")), (None, None, None, None));
        assert_eq!((Person::named("jarvis"), Person::named(&MAN.to_lowercase()), Person::named("autumn"), Person::named("poppy")), (Some(Person::Jarvis), Some(Person::Jarvis), Some(Person::Autumn), None));
        assert_eq!(by_her_name("Hey Jarvis, open Paint").as_deref(), Some("Hey Autumn, open Paint"));
    }

    #[test]
    fn old_requests_say_how_she_talked_then() {
        let now = Manner::default();
        assert_eq!(now.then(now), "");
        let then = Manner { tongue: Tongue::Hindi, person: Person::Jarvis, mood: Mood::Unhinged };
        assert_eq!(then.then(now), format!("(your manner then, which is over: Hindi, {MAN}, Unhinged) "));
        assert_eq!(Manner { mood: Mood::Hype, ..now }.then(now), "(your manner then, which is over: Hype) ");
    }

    #[test]
    fn what_was_meant_for_the_old_manner_is_not_said_in_the_new_one() {
        let now = Manner::default();
        let (hindi, english) = ("\u{939}\u{93E}\u{901}, \u{92E}\u{948}\u{902} \u{938}\u{941}\u{928} \u{930}\u{939}\u{93E} \u{939}\u{942}\u{901}\u{964}", "Yes, I can hear you.");
        assert!(now.fits(now, english, false));
        // The user has clicked on something else in the meantime.
        for then in [Manner { mood: Mood::Unhinged, ..now }, Manner { person: Person::Jarvis, ..now }] {
            assert!(!then.fits(now, english, false) && !now.fits(then, english, false));
            assert!(then.fits(now, english, true), "it was her own step");
        }
        let then = Manner { tongue: Tongue::Hindi, ..now };
        assert!(!then.fits(now, hindi, false) && !then.fits(now, hindi, true) && then.fits(now, english, true));
    }

    #[test]
    fn has_a_manner_for_every_choice() {
        let _alone = ALONE.lock().unwrap_or_else(|e| e.into_inner());
        let usual = Manner::default();
        assert_eq!((Manner::now(), usual.told(false), usual.told_briefly(false)), (usual, String::new(), String::new()), "the usual one costs nothing");
        for p in Person::ALL {
            assert_eq!(Person::from_id(p.id()), Some(p));
            for t in Mood::ALL {
                assert_eq!(Mood::from_id(t.id()), Some(t));
                choose(p);
                choose_mood(t);
                assert_eq!((current(), mood()), (p, t));
                let now = Manner::now();
                assert_eq!(now.told(false).is_empty(), (p, t) == (Person::Autumn, Mood::Classic));
                assert!(now.told_briefly(false).len() < 100);
                assert_eq!(now.told(false).contains("without any joke"), !matches!(t, Mood::Classic | Mood::Professional));
                // Whatever she was before, all three are told then.
                let (all, short) = (now.told(true), now.told_briefly(true));
                assert!(all.contains(p.name()) && all.contains("tone is") && all.contains("in English") && all.contains("is over"), "{all}");
                assert!(short.contains(p.name()) && short.contains("Answers ") && short.ends_with("in English only.") && short.len() < 130, "{short}");
            }
        }
        choose(Person::Autumn);
        assert_eq!(flavour("The file is gone."), "The file is gone.");
        assert_ne!(flavour("Any time."), "Any time.");
        choose_mood(Mood::Classic);
        assert_eq!(flavour("Any time."), "Any time.");
        assert_eq!(lines(tone()).count(), 0);
        choose(Person::Jarvis);
        assert_eq!((tone(), lines(tone()).any(|l| l == "At your service.")), (Mood::Butler, true));
        assert_ne!(flavour("Any time."), "Any time.");
        choose(Person::Autumn);
        assert!(had_another());
        // Nobody wants to wait for a long joke.
        assert!(Mood::ALL.into_iter().flat_map(lines).all(|l| l.len() < 125 && l.ends_with(['.', '!', '?'])));
    }
}
