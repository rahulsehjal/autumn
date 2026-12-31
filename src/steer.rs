//! Things the user says while a task is already running, and what kind of
//! words they are.
use crate::local;
use crate::tongue::{self, Tongue};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

static WAITING: Mutex<Vec<String>> = Mutex::new(Vec::new());
/// The user has said "Wait".
static HELD: AtomicBool = AtomicBool::new(false);

fn waiting() -> std::sync::MutexGuard<'static, Vec<String>> {
    WAITING.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn push(text: &str) {
    waiting().push(text.to_string());
}

pub fn pending() -> bool {
    !waiting().is_empty()
}

/// What waits, without taking it.
pub fn all_waiting() -> Vec<String> {
    waiting().clone()
}

/// The first of them have been dealt with.
pub fn dealt_with(many: usize) {
    let mut all = waiting();
    let many = many.min(all.len());
    all.drain(..many);
}

/// Everything said since the last call, as one instruction.
pub fn take() -> Option<String> {
    let all = std::mem::take(&mut *waiting());
    (!all.is_empty()).then(|| all.join(" "))
}

/// What "Go on" means for the AI, which looks at the screen again then.
pub const GO_ON: &str = "Go on with it now. Something on the screen may be different.";

/// True if the user only wants the work to go on after a rest. What needs no AI
/// can do that at once.
pub fn took_go_on() -> bool {
    let mut all = waiting();
    let only = !all.is_empty() && all.iter().all(|t| t == GO_ON);
    if only {
        all.clear();
    }
    only
}

/// Something that belongs to what is being done now, and not only one more wish.
pub fn urgent() -> bool {
    waiting().iter().any(|t| t == GO_ON || changes_course(t) || !orders(t))
}

/// The user wants something else than what is being done, and not more of it.
pub fn corrected() -> bool {
    waiting().iter().any(|t| changes_course(t))
}

/// The same, while she draws. Another colour is no reason to stop: that can be
/// done when the drawing is there.
pub fn redirected() -> bool {
    waiting().iter().any(|t| changes_course(t) && !recolours(t))
}

fn changes_course(text: &str) -> bool {
    let all = words(text);
    // "Actually, draw a cat too" is about something more.
    let more = all.iter().any(|w| w == "too" || w == "also") || text.to_lowercase().contains("as well");
    corrects(text) || all.iter().any(|w| w == "instead") || (all.first().is_some_and(|w| w == "actually") && !more)
}

fn recolours(text: &str) -> bool {
    let p = local::plan(text, &[]);
    p.rest.is_empty() && !p.steps.is_empty() && p.steps.iter().all(|s| matches!(s, local::Instant::Dye(_)))
}

/// She waits for the user's hand, or for the window that they have left.
static AFTER_YOU: AtomicBool = AtomicBool::new(false);

pub struct AfterYou(());

impl AfterYou {
    pub fn begin() -> Self {
        AFTER_YOU.store(true, Ordering::SeqCst);
        Self(())
    }
}

impl Drop for AfterYou {
    fn drop(&mut self) {
        AFTER_YOU.store(false, Ordering::SeqCst);
    }
}

pub fn waits_for_them() -> bool {
    AFTER_YOU.load(Ordering::SeqCst)
}

/// The work rests between two steps, or goes on.
pub fn hold(yes: bool) {
    HELD.store(yes, Ordering::SeqCst);
}

pub fn held() -> bool {
    HELD.load(Ordering::SeqCst)
}

fn words(text: &str) -> Vec<String> {
    let t = text.to_lowercase().replace('\u{2019}', "'");
    t.split(|c: char| !c.is_alphanumeric() && c != '\'').filter(|w| !w.is_empty()).map(str::to_string).collect()
}

/// The words of a refusal, without those that are often added and change nothing.
fn refusal(all: &[String]) -> Vec<&str> {
    const EXTRA: &[&str] = &["please", "autumn", "wingman", "ok", "okay", "no", "hey", "oh", "uh", "um", "now", "just", "wait", "it", "that", "this"];
    let mut core: Vec<&str> = all.iter().map(String::as_str).filter(|w| !EXTRA.contains(w)).collect();
    core.dedup();
    core
}

/// Spoken words that mean "stop", not "do something else".
pub fn means_stop(text: &str) -> bool {
    const MORE: &[&str] = &["right", "bro", "man", "dude", "can", "could", "you", "there", "everything", "doing", "alright", "yes", "yeah", "so", "then", "i", "said"];
    let all = words(text);
    let core = refusal(&all);
    let mut bare: Vec<&str> = core.iter().copied().filter(|w| !MORE.contains(w)).collect();
    bare.dedup();
    // "Forget everything" is about her notes, and "can I cancel" is a question.
    matches!(core[..], ["cancel" | "nevermind" | "forget"] | ["never", "mind"])
        || matches!(bare[..], ["stop" | "abort"] | ["stop", "drawing" | "typing" | "scrolling" | "clicking" | "working"])
        || (bare == ["cancel"] && !core.contains(&"i"))
}

/// "No", "wait" or "hold on", and nothing else. That stops a task too, but
/// only when the sentence is over: "No, make it blue" is a change.
pub fn objects(text: &str) -> bool {
    let all = words(text);
    match refusal(&all)[..] {
        [] => all.iter().any(|w| w == "no" || w == "wait"),
        ["nope" | "don't"] | ["hold", "on"] => true,
        _ => false,
    }
}

/// Words that may stand around the ones that count.
const AROUND: &[&str] = &["please", "autumn", "wingman", "ok", "okay", "hey", "oh", "uh", "um", "now", "just", "yes", "yeah", "so", "and", "then", "there", "here", "bro", "man", "for", "me", "a", "bit", "you", "can", "let's"];

/// "Wait", "Hold on" or "Pause", and nothing else: the work is to rest, and not
/// to end.
pub fn waits(text: &str) -> bool {
    const PHRASES: &[&str] = &[
        "wait until i say go on", "wait until i say continue", "wait until i say so", "wait until i tell you", "wait until i'm done", "wait till i say continue", "wait till i say so", "wait till i'm done", "wait for me",
        "hold on", "hold it", "a minute", "a moment", "a second", "a sec", "one moment", "one second", "one sec", "wait", "pause", "give me", "stay",
    ];
    // "Wait, let me draw something": that is their part of it.
    const MYSELF: &[&str] = &[
        "let me", "while i", "i need to", "i have to", "i've got to", "i gotta", "i'll do", "i'll draw", "i'll try", "i'll be", "i'll just", "i'll finish", "i'll tell", "i'm not done", "i'm not ready", "i'm still", "i am still", "i'm thinking",
        "until i'm ready", "until i am", "until i have", "until i finish", "till i'm ready", "till i am", "till i have", "till i finish",
    ];
    let all = format!(" {} ", words(text).join(" "));
    let at = |p: &str| all.find(&format!(" {p} "));
    let mut own = MYSELF.iter().filter_map(|p| at(p)).min();
    if at("something").or(at("myself")).or(at("first")).is_some() {
        own = own.into_iter().chain(at("i want to")).chain(at("i wanna")).chain(at("i'd like to")).min();
    }
    let first = &all[..own.map_or(all.len(), |n| n + 1)];
    let left = without(first.trim(), PHRASES);
    left.len() < first.len() && left.split_whitespace().all(|w| AROUND.contains(&w))
}

/// "Go on", "Continue" or "I'm done", and nothing else.
pub fn goes_on(text: &str) -> bool {
    // That is about a place.
    if words(text).windows(2).any(|w| w[0] == "go" && ["there", "here"].contains(&w[1].as_str())) {
        return false;
    }
    const PHRASES: &[&str] = &["go on", "go ahead", "carry on", "keep going", "keep on", "continue", "resume", "proceed", "go", "i'm done", "i am done", "i'm ready", "i am ready", "done", "ready", "with it", "with that", "working", "to work"];
    let left = without(&words(text).join(" "), PHRASES);
    left.len() < words(text).join(" ").len() + 2 && left.split_whitespace().all(|w| AROUND.contains(&w))
}

/// Not a request: what people say to themselves or to others while they watch,
/// or the beginning of a sentence that has not come yet.
pub fn is_chatter(text: &str) -> bool {
    const PHRASES: &[&str] = &[
        "not bad", "no way", "here we go", "there we go", "here it goes", "there it goes", "here it is", "there it is", "let's see",
        "let me see", "look at", "looks like", "well done", "it's drawing", "it is drawing", "it's working", "it is working", "you are",
        "how cool", "how nice", "how lovely", "what a", "got it", "i got it",
    ];
    const WORDS: &[&str] = &[
        "a", "ah", "alright", "amazing", "and", "awesome", "beautiful", "brilliant", "cool", "crazy", "excellent", "fantastic",
        "fast", "god", "good", "goodness", "gosh", "great", "ha", "haha", "hello", "hey", "hi", "hm", "hmm", "i", "impressive",
        "incredible", "insane", "is", "it", "it's", "job", "like", "looks", "lot", "love", "lovely", "man", "mm", "mmm", "much", "my", "neat",
        "nice", "oh", "ok", "okay", "perfect", "pretty", "quick", "really", "right", "see", "so", "stuff", "super", "sure", "sweet", "thank",
        "thanks", "that", "that's", "the", "this", "uh", "um", "very", "was", "well", "whoa", "wonderful", "works", "wow", "yeah",
        "yep", "yes", "you", "you're",
    ];
    // "Is this right?" is a question.
    let asks = matches!(&words(text)[..], [a, b, _, ..] if matches!(a.as_str(), "is" | "was") && matches!(b.as_str(), "it" | "this" | "that"));
    (!asks && without(&words(text).join(" "), PHRASES).split_whitespace().all(|w| WORDS.contains(&w))) || local::only_lead(text) || is_scrap(text)
}

/// One letter alone, perhaps several times. The listeners for Hindi and Punjabi
/// hear that in the noise of a quiet room, and an answer to it would be a second
/// one to the last request. Whoever spells something says different letters.
fn is_scrap(text: &str) -> bool {
    let mut all = text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty());
    let Some(first) = all.next() else { return false };
    let mut letters = first.chars();
    // "Come" is a word of one letter.
    let one = letters.next().is_some_and(|c| c.is_alphabetic() && ('\u{904}'..='\u{A74}').contains(&c) && !['\u{906}', '\u{A06}'].contains(&c)) && letters.next().is_none();
    one && all.all(|w| w == first)
}

/// What is left of these words without some phrases.
fn without(words: &str, phrases: &[&str]) -> String {
    let mut left = format!(" {words} ");
    for p in phrases.iter().map(|p| format!(" {p} ")) {
        // "Wait, wait" has only one space between the two.
        while left.contains(&p) {
            left = left.replace(&p, " ");
        }
    }
    left
}

/// A sentence that only somebody at a computer says, and to nobody else.
pub fn orders(text: &str) -> bool {
    const FIRST: &[&str] = &[
        "open", "close", "launch", "draw", "type", "click", "double click", "right click", "press", "scroll", "search", "google", "play", "pause", "mute", "unmute",
        "minimize", "maximize", "undo", "redo", "refresh", "reload", "zoom in", "zoom out", "switch to", "go to", "go back", "turn up", "turn down", "turn the volume",
        "turn it up", "turn it down", "volume", "louder", "quieter", "next song", "next track", "skip song", "previous song", "set a timer", "set the volume", "start a timer",
        "set an alarm", "remind me", "take a screenshot", "take a note", "write", "create", "delete", "save", "copy", "paste", "select", "look up", "new tab", "next tab",
        "show desktop", "show the desktop", "start paint", "what time is it", "what's the time", "what is the time", "what's the weather", "what is the weather", "how is the weather",
        "how's the weather", "set timer", "set the timer", "set alarm", "set the alarm", "start timer", "start the timer", "take screenshot", "take note", "next video", "previous video",
        "make it louder", "make it quieter", "translate", "calculate", "rename", "tell me a joke",
    ];
    begins(text, FIRST) || (begins(text, SOFT) && words(text).iter().any(|w| THINGS.contains(&w.as_str())))
}

/// People say these to each other as well: "Find my shoes", "Turn off the light".
const SOFT: &[&str] = &[
    "start", "run", "find", "look for", "show", "read", "check", "stop", "cancel", "skip", "turn on", "turn off", "turn the", "switch on", "switch off", "put on", "bring up", "pull up", "send", "reply",
    "answer", "print", "move", "lock", "unlock", "restart", "shut down", "add", "make a", "make me", "make the", "tell me", "lower", "raise", "increase", "decrease", "remove", "use", "what day", "what's",
    "what is", "is there", "do i have", "clear", "empty", "hide", "change", "download", "install",
];
/// With one of these, they are meant for a PC.
const THINGS: &[&str] = &[
    "timer", "alarm", "reminder", "music", "song", "songs", "playlist", "video", "videos", "volume", "sound", "brightness", "screen", "screenshot", "window", "windows", "tab", "tabs", "page", "website",
    "site", "link", "internet", "web", "online", "browser", "chrome", "firefox", "edge", "brave", "google", "youtube", "spotify", "netflix", "whatsapp", "facebook", "instagram", "email", "emails", "mail",
    "mails", "gmail", "inbox", "message", "messages", "file", "files", "folder", "folders", "download", "downloads", "document", "documents", "pdf", "app", "apps", "program", "programs", "computer", "pc",
    "laptop", "desktop", "notepad", "paint", "calculator", "word", "excel", "powerpoint", "settings", "calendar", "weather", "news", "date", "wifi", "bluetooth", "microphone", "recycle",
];

/// It begins like an order or a question, whoever is meant.
pub fn sounds_like_one(text: &str) -> bool {
    const FIRST: &[&str] = &["make", "what", "how", "who", "when", "where", "why", "wake me"];
    text.trim().contains(' ') && (begins(text, SOFT) || begins(text, FIRST) || orders(text))
}

/// True if a sentence begins with one of these, after "Can you" and the like.
fn begins(text: &str, first: &[&str]) -> bool {
    let t = words(text).join(" ");
    let t = local::without_lead(&t);
    first.iter().any(|f| t.strip_prefix(f).is_some_and(|rest| rest.is_empty() || rest.starts_with(' ')))
}

/// "Yes" and the like, which is small talk unless something was asked.
pub fn agrees(text: &str) -> bool {
    is_chatter(text) && words(text).iter().any(|w| matches!(w.as_str(), "yes" | "yeah" | "yep" | "ok" | "okay" | "sure" | "alright"))
}

/// True if somebody has begun to speak, but asked for nothing yet.
pub fn says_nothing(text: &str) -> bool {
    local::only_lead(text) || hesitates(text)
}

/// Sounds and words of somebody who is still thinking about an answer.
pub fn hesitates(text: &str) -> bool {
    const WORDS: &[&str] = &["uh", "um", "umm", "hm", "hmm", "er", "ah", "oh", "well", "so", "wait", "let", "let's", "me", "see", "think"];
    // "One minute" alone may be the answer to "For how long?"
    const PHRASES: &[&str] = &[
        "hold on", "wait a minute", "just a minute", "give me a minute", "wait a moment", "just a moment", "give me a moment", "one moment", "a moment", "wait a second", "just a second", "give me a second",
        "one second", "let me think about it", "let me think about that", "let me check", "i'm thinking", "i am thinking",
    ];
    let all = words(text).join(" ");
    let mut left = without(&all, PHRASES);
    if left.len() < all.len() + 2 {
        left = without(&left, &["please"]);
    }
    left.split_whitespace().all(|w| WORDS.contains(&w)) || is_scrap(text)
}

/// A short answer to a question, such as "No", "It is" or "That's right".
pub fn replies(text: &str) -> bool {
    let answer = |w: &String| matches!(w.as_str(), "yes" | "yeah" | "yep" | "ok" | "okay" | "sure" | "alright" | "no" | "nope" | "right" | "is" | "it's" | "was" | "don't");
    !hesitates(text) && words(text).iter().any(answer)
}

/// "No, don't send it", "Not now" or "No, send it to Mark instead". But not "I
/// don't know", which somebody else may have said.
pub fn refuses(text: &str) -> bool {
    refuses_in(tongue::current(), text)
}

fn refuses_in(t: Tongue, text: &str) -> bool {
    // "Ne l'envoie pas" and "ये मत भेजो" are no orders that are known, so nobody has
    // made English of them.
    if let Some(no) = tongue::phrases::refuses(t, text) {
        return no;
    }
    const FINE: &[&str] = &["no problem", "no worries", "no doubt", "why not", "not bad", "don't worry", "don't mind", "do not mind", "not a problem"];
    const WANTS: &[&str] = &["i don't want", "i do not want", "i said no", "i said don't", "i said not", "that's not", "it's not", "that is not", "this is not"];
    /// These may stand before the refusal.
    const BEFORE: &[&str] = &[
        "oh", "ah", "uh", "um", "well", "so", "ok", "okay", "please", "actually", "wait", "stop", "hold", "on", "hey", "autumn", "wingman", "but", "and", "do", "sorry", "god", "my", "just",
    ];
    let all = without(&words(text).join(" "), FINE);
    let begins = all.split_whitespace().find(|w| !BEFORE.contains(w)).is_some_and(|w| matches!(w, "no" | "nope" | "not" | "don't" | "never" | "cancel"));
    objects(text) || means_stop(text) || begins || WANTS.iter().any(|p| all.trim_start().starts_with(p))
}

/// "No, in Hamburg" or "I mean the one in Texas": it replaces what was asked for
/// before.
pub fn corrects(text: &str) -> bool {
    const BEFORE: &[&str] = &["oh", "uh", "um", "wait", "sorry", "okay", "ok", "well"];
    let all = words(text);
    let first = all.iter().find(|w| !BEFORE.contains(&w.as_str()));
    let joined = format!(" {} ", all.join(" "));
    first.is_some_and(|w| matches!(w.as_str(), "no" | "nope" | "not")) || [" i mean ", " i meant "].iter().any(|p| joined.contains(p))
}

/// "Yes, do it", "Okay" or "Go ahead".
pub fn allows(text: &str) -> bool {
    allows_in(tongue::current(), text)
}

pub(crate) fn allows_in(t: Tongue, text: &str) -> bool {
    const PHRASES: &[&str] = &["go ahead", "do it", "you can", "you may", "that's fine", "please do", "i agree", "i don't mind", "no worries", "no problem"];
    let begins = |t: &str| PHRASES.iter().any(|p| words(t).join(" ").starts_with(p));
    // In another language, nobody knows here what comes after a "yes" or a "sure":
    // "Yes, lekin mat bhejo". So all of it has to be a yes.
    let rest = || text.trim_start().split_once(char::is_whitespace).is_none_or(|(_, more)| t == Tongue::English || agrees(text) || begins(more) || orders(more));
    !refuses_in(t, text) && ((text.split_whitespace().next().is_some_and(agrees) && rest()) || begins(text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn another_colour_can_wait_until_the_drawing_is_there() {
        for t in ["No, make it blue.", "No, the roof should be red.", "Oh wait, no, make it green"] {
            assert!(changes_course(t) && recolours(t), "{t}");
        }
        for t in ["No, draw a cat.", "Draw a cat instead.", "Actually, draw a cat.", "No, bigger."] {
            assert!(changes_course(t) && !recolours(t), "{t}");
        }
        for t in ["Actually, draw a cat too.", "And make the roof red.", "Add a tree as well."] {
            assert!(!changes_course(t), "{t}");
        }
    }

    #[test]
    fn chatter_is_not_a_request() {
        for s in [
            "Wow.", "Oh my god, that's amazing!", "Okay, nice.", "Thank you very much.", "Mm-hmm.", "", "Looks good.", "I see.", "Look at that!",
            "Wow, it's drawing it.", "How cool is that!", "What a beautiful job!", "That was fast.", "Not bad.", "I like it.", "Oh no way!", "Here we go.", "That looks really good, thanks a lot.",
            "Hey Autumn", "Uh, can you", "Okay, so", "Could you please",
        ] {
            assert!(is_chatter(s), "{s}");
        }
        assert!(is_chatter("Got it") && is_chatter("Is it") && !is_chatter("Is that okay?") && !is_chatter("Is this right?"));
        for s in [
            "Make it blue.", "And a tree.", "Yes, open it.", "No.", "Stop.", "Undo that.", "Good, now draw a tree", "I like the red one", "It's too small",
            "That's not good", "Not there", "Go there", "What is this?", "How much is it?", "What is it like?", "Hey Autumn, open Paint",
        ] {
            assert!(!is_chatter(s), "{s}");
        }
    }

    #[test]
    fn stop_is_understood_in_any_wording() {
        for s in ["Stop right now!", "Stop bro", "Can you stop please", "I said stop", "Stop doing that", "Stop there", "Stop everything", "Stop, stop, stop!", "Never mind", "Okay stop it now", "Forget it", "Can you cancel that", "Stop scrolling"] {
            assert!(means_stop(s), "{s}");
        }
        for s in ["Stop the music", "Don't stop", "I forget", "Stop the video at two minutes", "Where is the bus stop", "Forget everything", "Can you forget everything", "Can I cancel it"] {
            assert!(!means_stop(s), "{s}");
        }
    }

    #[test]
    fn orders_are_clear_without_a_name() {
        for s in ["Open up the paint and draw a hut", "Can you please close this tab?", "Okay, scroll down", "Volume up", "Uh, can you play some music", "What time is it?", "Hey, search YouTube for cats"] {
            assert!(orders(s), "{s}");
        }
        for s in ["Make it blue", "I told him to open it", "He plays football", "That is nice", "Opening is at nine", "Uh, can you", "Go home", ""] {
            assert!(!orders(s), "{s}");
        }
    }

    #[test]
    fn people_also_say_much_to_each_other() {
        for s in [
            "Turn off the light", "Put on your shoes", "Send him home", "Tell me what she said", "Make a sandwich for me", "Add some salt", "Lock the door", "Read it to the children", "Find your keys",
            "Stop this noise", "Check the oven", "Show me your hands", "Answer the door", "Lower your voice", "Restart the heating", "What day are they coming", "What's for dinner",
        ] {
            assert!(!orders(s) && sounds_like_one(s), "{s}");
        }
        for s in [
            "Start Chrome", "Run the calculator", "Find my documents", "Show me the weather", "Read this page to me", "Check my email", "Set timer for ten minutes", "Stop the timer", "Cancel the alarm", "Stop the music",
            "Lower the volume", "Send an email to Sam", "Print the document", "Lock my PC", "Put on some music", "How's the weather today", "What's the date", "Is there any news", "Hide this window", "What's on my screen",
        ] {
            assert!(orders(s), "{s}");
        }
        assert!(!sounds_like_one("She comes on Sunday") && !sounds_like_one("Read") && !sounds_like_one(""));
    }

    #[test]
    fn short_answers_count_while_a_question_is_open() {
        for s in ["No", "Yes", "It is", "That's right", "Okay", "No, don't"] {
            assert!(replies(s), "{s}");
        }
        for s in ["Wow", "Thank you", "Hold on", "Um", "Open Paint", ""] {
            assert!(!replies(s), "{s}");
        }
    }

    #[test]
    fn joins_and_empties() {
        assert!(!pending());
        push("actually make it blue");
        push("and bigger");
        assert!(pending());
        assert_eq!(take().as_deref(), Some("actually make it blue and bigger"));
        assert_eq!(take(), None);
        for (t, now) in [("Draw a tree too.", false), ("Open the calculator", false), ("The second one", true), ("No, draw a cat", true), ("Draw a cat instead", true), (GO_ON, true)] {
            push(t);
            assert_eq!(urgent(), now, "{t}");
            assert!(take().is_some());
        }
    }

    #[test]
    fn stop_words_are_exact() {
        for s in ["Stop.", "Autumn, stop!", "Never mind.", "Cancel that please", "Okay, stop.", "No, no, stop it!", "Stop, stop, stop!", "Please stop drawing now"] {
            assert!(means_stop(s) && !objects(s), "{s}");
        }
        for s in ["Stop the music", "Cancel my subscription", "Don't stop", "No", "Forget the tree", "Wait", "Stop. Draw a cat instead.", ""] {
            assert!(!means_stop(s), "{s}");
        }
        for s in ["No.", "No, no, no!", "Wait, wait!", "Hold on.", "Oh no, please wait"] {
            assert!(objects(s) && !is_chatter(s), "{s}");
        }
        for s in ["No, make it blue", "Wait for the page", "Okay", "That is it", ""] {
            assert!(!objects(s), "{s}");
        }
    }

    #[test]
    fn wait_is_not_stop() {
        for s in ["Wait.", "Wait, wait!", "Hold on.", "Autumn, hold on a second", "Pause", "Okay, wait a minute please", "Wait there", "Just a moment", "Wait until I say continue", "Give me a second",
            "Wait, let me draw something.", "Hold on, I want to add something", "Wait, I have to answer this", "Hold on a second, let me think", "Wait, I'll do the roof myself", "Okay wait, I want to do that myself", "Wait until I have finished"] {
            assert!(waits(s) && !means_stop(s) && !goes_on(s), "{s}");
        }
        for s in ["Wait for the page", "Pause the video", "No", "Stop", "Okay", "", "Hold on to it", "Wait, make it blue", "One of them", "Please", "Let me draw something", "Wait, I want to see a dog instead", "Wait, I want a red roof", "I have to wait", "Open Chrome while I wait", "Let me", "I'm still waiting"] {
            assert!(!waits(s), "{s}");
        }
        for s in ["Go on", "Okay, continue", "You can go on now", "I'm done", "Carry on please", "Go ahead", "Let's go", "Okay Autumn, keep going", "Done", "Yes, go on with it"] {
            assert!(goes_on(s) && !waits(s), "{s}");
        }
        for s in ["Go back", "Go to YouTube", "Okay", "", "Continue with the second one", "Yes", "Is it done", "Go there", "Now go here please"] {
            assert!(!goes_on(s), "{s}");
        }
    }

    #[test]
    fn thinking_aloud_is_no_answer() {
        assert!(hesitates("Um") && hesitates("Let me think.") && hesitates("Hmm, let's see"));
        assert!(!hesitates("Yes") && !hesitates("No") && !hesitates("Okay") && !hesitates("Um, cats"));
        for s in ["Hold on.", "One second", "Wait a moment", "One second please", "Uh, just a moment", "Give me a minute", "Let me think about it"] {
            assert!(hesitates(s), "{s}");
        }
        for s in ["One minute", "A minute", "One", "The second one", "Please", "Wait for the page", "Hold on to it"] {
            assert!(!hesitates(s), "{s}");
        }
    }

    #[test]
    fn an_approval_can_be_refused_in_many_ways() {
        for s in ["No.", "No, don't send it", "No thanks", "Not now", "Don't send it", "No, send it to Mark instead", "Stop", "Cancel that", "Oh wait, please don't", "Actually no, not that one", "Stop, don't send it", "Wait, don't send it", "Do not send it", "Hold on, don't do that", "I don't want that", "I said no"] {
            assert!(refuses(s) && !allows(s), "{s}");
        }
        for s in ["Yes", "Okay", "Yes do it", "Sure, go ahead", "Go ahead", "Do it"] {
            assert!(allows(s) && !refuses(s), "{s}");
        }
        assert!(!refuses("No problem") && !refuses("Why not") && !refuses("Stop listening"));
        for s in ["I don't know where the keys are", "I don't mind, go ahead", "No worries, do it", "There is no milk left", "He never comes on time"] {
            assert!(!refuses(s), "{s}");
        }
        assert!(allows("I don't mind, go ahead") && allows("No worries, do it") && !allows("I don't know where the keys are"));
        assert!(corrects("No, in Hamburg") && corrects("Wait, I meant Hamburg") && !corrects("And in Hamburg?") && !corrects("What is a no brainer"));
        assert!(!allows("The weather is nice") && !refuses("The weather is nice") && !allows(""));
        assert!(says_nothing("Um") && says_nothing("Hey Autumn, can you") && says_nothing("") && !says_nothing("Is this right?") && !says_nothing("Like this"));
        // One letter out of the noise, and words that are short.
        for s in ["\u{A38}", " \u{939}\u{964}", "\u{A15}.", "\u{A38} \u{A38}"] {
            assert!(is_chatter(s) && says_nothing(s) && hesitates(s), "{s}");
        }
        for s in ["\u{906}", "\u{A06}", "\u{91C}\u{93E}", "\u{A39}\u{A3E}\u{A02}", "B", "\u{A38} \u{A15}", "7"] {
            assert!(!is_chatter(s) && !hesitates(s), "{s}");
        }
        assert!(agrees("Yes, please.") && agrees("Okay") && !agrees("Wow") && !agrees("Yes, open it") && !agrees("Hey Autumn"));
    }

    #[test]
    fn a_refusal_counts_in_every_language() {
        use Tongue::{French, Hindi, Punjabi, Spanish};
        let mut wrong = Vec::new();
        for (t, noes, others) in [
            (French, &["Non, ne l'envoie pas", "Non, pas celui-là", "N'envoie pas ça", "Pas question", "Non, attends", "OK, OK, attends, pas encore", "Ok ok, mais n'envoie pas", "Ok-ok, mais pas ça", "Envoie pas ça", "Je ne veux pas", "Surtout ne l'envoie pas", "Laisse tomber, c'est trop cher", "Yes, mais n'envoie pas", "D'accord, mais pas ça"][..],
                &["Je ne sais pas", "Pas mal", "Pas de problème", "Pas de souci, vas-y", "Pourquoi pas", "N'hésite pas", "Il ne vient pas demain", "C'est pas grave", "Envoie-le"][..]),
            (Hindi, &["मत करो", "नहीं, मत भेजो", "ये मत भेजो", "लेकिन मत भेजो", "इसे अभी मत भेजो यार", "ये नहीं", "यह नहीं भेजना", "ना, रहने दो", "भेजना मत", "अभी मत भेजना"], &["भेज दो ना", "ठीक है ना, भेज दो", "पता नहीं", "मुझे नहीं पता", "कोई बात नहीं", "वह कल नहीं आया", "मुझे नहीं लगता कि यह सही है"]),
            (Punjabi, &["ਨਹੀਂ, ਨਾ ਭੇਜੋ", "ਇਹ ਨਾ ਭੇਜੋ", "ਪਰ ਨਾ ਭੇਜੋ", "ਇਹ ਨਹੀਂ ਭੇਜਣਾ", "ਇਹ ਨਹੀਂ", "ਨਾ ਕਰੋ", "ਭੇਜਿਓ ਨਾ", "ਇਹਨੂੰ ਨਾ ਭੇਜੀਂ"], &["ਭੇਜ ਦਿਓ ਨਾ", "ਮੈਨੂੰ ਨਹੀਂ ਪਤਾ", "ਕੋਈ ਗੱਲ ਨਹੀਂ", "ਉਹ ਕੱਲ੍ਹ ਨਹੀਂ ਆਇਆ"]),
            (Spanish, &["No, no lo mandes", "Ok ok, pero no lo mandes", "Espera, no lo mandes", "Ni se te ocurra", "Eso no", "No se lo mandes", "No hay problema, pero no lo mandes", "Ahora no, gracias", "Prefiero que no"], &["No hay problema", "No te preocupes", "Mándalo", "Creo que no viene"]),
        ] {
            for (list, no) in [(noes, true), (others, false)] {
                for s in list {
                    let heard = tongue::heard(t, s);
                    if refuses_in(t, &heard) != no || (allows_in(t, &heard) && no) {
                        wrong.push(format!("{s} => {heard}"));
                    }
                }
            }
            // Only what is a yes to its end.
            for s in ["Yes, lekin mat bhejo", "Sure, pero no", "ok ok lekin mat bhejo", "Yes mais pas ça", "No problem, but don't send it"] {
                if allows_in(t, &tongue::heard(t, s)) {
                    wrong.push(format!("a yes: {s}"));
                }
            }
            for s in ["Yes", "Okay", "Ok, ok", "Yes, do it", "Yes please"] {
                if !allows_in(t, &tongue::heard(t, s)) {
                    wrong.push(format!("no yes: {s}"));
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }
}
