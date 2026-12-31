//! What Autumn answers by itself, at once and without Claude: remarks about
//! itself, and the few facts that are on the PC.
use crate::wish::{self, Wish};
use crate::person::{self, Mood};
use crate::{facts, local, pc};

#[derive(Clone, Debug, PartialEq)]
pub enum Own {
    /// Say this.
    Say(String),
    /// What it said last, once more.
    Again,
    /// Only its name wakes it up from now on.
    Sleep,
    /// Turn the microphone off.
    Deaf,
    /// Fall silent, this time.
    Hush,
    /// Speak, or only write, from now on.
    Voice(bool),
    /// Something else about Autumn herself.
    Wish(Wish),
}

/// The words in lower case, without marks, and without sounds between them.
fn plain(text: &str) -> String {
    let t = text.to_lowercase().replace('\u{2019}', "'");
    let words: Vec<&str> = t.split(|c: char| !c.is_alphanumeric() && c != '\'').filter(|w| !matches!(*w, "" | "uh" | "um" | "umm" | "uhm" | "uhh" | "hmm" | "er" | "erm")).collect();
    words.join(" ")
}

pub fn own(text: &str) -> Option<Own> {
    phrase(text).or_else(|| wish::heard(text).map(Own::Wish))
}

fn phrase(text: &str) -> Option<Own> {
    // What is often said before and after a request.
    const FIRST: &[&str] = &["okay", "ok", "hey", "hi", "hello", "autumn", "wingman", "oh", "so", "and", "well", "now", "yes", "yeah", "alright", "please", "bro", "man", "dude", "like", "actually", "just"];
    const LAST: &[&str] = &[" please", " autumn", " wingman", " now", " for me", " thanks", " thank you", " bro", " man", " right", " okay", " then"];
    let mut whole = plain(text);
    loop {
        let mut rest = whole.as_str();
        loop {
            if let Some(own) = answer(rest) {
                return Some(own);
            }
            match rest.split_once(' ') {
                Some((first, more)) if FIRST.contains(&first) => rest = more,
                _ => break,
            }
        }
        // This comes later, because "Can you hear me" would lose its beginning.
        if let Some(own) = answer(local::without_lead(&whole)) {
            return Some(own);
        }
        let end = LAST.iter().find(|end| whole.ends_with(*end))?;
        whole.truncate(whole.len() - end.len());
    }
}

/// "Do you know who created you?", but not "Who made this app?", which may be
/// about another one.
fn asks_maker(s: &str) -> bool {
    const MADE: &[&str] = &["made", "created", "built", "developed", "programmed", "designed", "invented", "coded"];
    const MAKER: &[&str] = &["maker", "creator", "developer", "designer", "programmer", "inventor"];
    const MORE: &[&str] = &["tell", "me", "do", "can", "say", "you", "know", "who", "who's", "is", "has", "were", "was", "by", "actually", "your", "autumn", "autumn's", "the", "of", "really"];
    let words: Vec<&str> = s.split(' ').collect();
    let has = |all: &[&str]| words.iter().any(|w| all.contains(w));
    let of_her = has(MADE) && (matches!(words.last(), Some(&("you" | "autumn"))) || (words.last() == Some(&"by") && has(&["you", "autumn"])))
        || has(MAKER) && has(&["your", "autumn", "autumn's"]);
    of_her && has(&["who", "who's"]) && words.iter().all(|w| MADE.contains(w) || MAKER.contains(w) || MORE.contains(w))
}

fn answer(s: &str) -> Option<Own> {
    let say = |t: &str| Some(Own::Say(t.to_string()));
    match s {
        "are you there" | "are you still there" | "are you listening" | "are you listening to me" | "can you hear me" | "do you hear me" | "are you awake"
        | "you there" | "open autumn" | "show autumn" => say("I'm listening."),
        _ if asks_maker(s) => say("Rahul Sehjal made me."),
        "who are you" | "what is your name" | "what's your name" | "what are you called" | "introduce yourself" => Some(Own::Say(format!("I'm {}. I work on this PC for you.", person::current().name()))),
        "say that again" | "say it again" | "repeat that" | "repeat it" | "repeat" | "what did you say" | "what did you just say" | "come again" | "pardon" => Some(Own::Again),
        "go to sleep" | "you can sleep" | "you can go to sleep" | "take a break" | "take a rest" | "you can rest" | "leave me alone" => Some(Own::Sleep),
        "stop listening" | "stop listening to me" | "don't listen" | "don't listen to me" | "turn off the microphone" | "turn off your microphone" | "turn the microphone off"
        | "turn your microphone off" | "turn off the mic" | "turn off your mic" | "mute the microphone" | "mute the mic" | "mute your microphone" => Some(Own::Deaf),
        "be quiet" | "quiet" | "shut up" | "hush" | "silence" | "stop talking" | "stop speaking" | "be silent" | "go away" | "hide autumn" | "hide yourself" | "minimize autumn" => Some(Own::Hush),
        "don't talk" | "don't talk to me" | "don't speak" | "don't speak to me" | "no more talking" | "mute yourself" | "mute your voice" | "turn off your voice"
        | "turn your voice off" | "stop talking to me" => Some(Own::Voice(false)),
        "talk to me" | "speak to me" | "you can talk" | "you can talk again" | "you can speak" | "you can speak again" | "turn on your voice" | "turn your voice on"
        | "unmute yourself" | "speak again" | "talk again" | "start talking" => Some(Own::Voice(true)),
        "close autumn" | "quit autumn" | "exit autumn" | "end autumn" | "kill autumn" | "turn off autumn" | "turn autumn off" | "shut down autumn" | "shut autumn down" | "switch off autumn"
        | "close wingman" | "quit wingman" | "exit wingman" | "turn off wingman" | "shut down wingman" | "close yourself" | "close yourself down" | "quit yourself" | "turn yourself off" | "turn off yourself"
        | "shut yourself down" | "shut yourself off" | "shut down yourself" | "switch yourself off" | "exit yourself" | "end yourself" | "you can close yourself" => Some(Own::Wish(Wish::Quit)),
        "restart autumn" | "restart yourself" | "start yourself again" | "reboot yourself" => Some(Own::Wish(Wish::Restart)),
        // Windows has settings as well.
        "open your settings" | "open up your settings" | "show your settings" | "show me your settings" | "go to your settings" | "change your settings" | "your settings" | "open autumn's settings"
        | "open autumn settings" | "open the autumn settings" | "open your settings panel" | "open the settings panel" | "open the setting panel" | "open settings panel" | "open setting panel"
        | "show the settings panel" | "settings panel" | "open your options" | "open your preferences" => Some(Own::Wish(Wish::Settings)),
        "what is your voice" | "what's your voice" | "which voice are you using" | "which voice is that" | "what voice are you using" | "whose voice is that" | "whose voice do you have" => {
            say("My voice is called Kokoro. It is made on this PC, and nothing of it goes to the web.")
        }
        "what time is it" | "what time is it now" | "what time is it right now" | "what's the time" | "what's the time now" | "what is the time" | "tell me the time" | "do you know what time it is"
        | "tell me what time it is" | "the time" | "what's the time right now" | "what is the time right now" | "what is the time now" | "what time it is" | "do you know the time"
        | "check the time" | "current time" | "tell me the current time" => Some(Own::Say(format!("It's {}.", pc::time()))),
        "what day is it" | "what day is it today" | "what day is today" | "what's the date" | "what's the date today" | "what is the date" | "what is the date today" | "what date is it"
        | "what's today's date" | "what is today's date" | "what date is it today" | "tell me the date" | "what is today" | "what's today" | "which day is it" | "which day is today"
        | "which day is it today" | "tell me what day it is" | "tell me today's date" | "today's date" | "what month is it"
        | "what is the day today" | "what's the day today" => Some(Own::Say(format!("It's {}.", pc::date()))),
        "what year is it" | "what year is it now" | "which year is it" | "what year is this" => {
            let now = crate::store::now();
            now.split(' ').nth(1).and_then(|d| d.get(..4)).map(|y| Own::Say(format!("It's {y}.")))
        }
        "how much battery do i have" | "how much battery do i have left" | "how much battery is left" | "how much battery" | "battery level" | "what's the battery level"
        | "what is the battery level" | "what's my battery level" | "what is my battery level" | "what's my battery" | "how is the battery" | "how's the battery"
        | "how is my battery" | "how's my battery" | "is the battery full" | "battery status" | "battery percentage" | "what's the battery percentage" | "what is the battery percentage"
        | "what's my battery percentage" | "what is my battery percentage" | "check the battery" | "check my battery"
        | "how much charge do i have" | "how much charge is left" | "how much charge do i have left" | "is my laptop charging" | "is my pc charging" | "is it charging"
        | "is the battery charging" | "how much battery is remaining" | "how much battery do we have" | "tell me the battery level" | "what is my battery" => Some(Own::Say(battery())),
        "good morning" | "good afternoon" | "good evening" => Some(Own::Say(format!("{}. It's {}.{}", pc::greeting(), pc::time(), low_battery()))),
        "good night" => say("Good night."),
        "what can you do" | "what can you do for me" | "how can you help me" | "what are you able to do" => {
            say("I open apps, click, type, draw, search the web, read pages to you and set timers. Just say what you need.")
        }
        _ => facts::answer(s).map(Own::Say),
    }
}

fn battery() -> String {
    match pc::battery() {
        None => "This PC has no battery.".into(),
        Some((100, _)) => "The battery is full.".into(),
        Some((n, true)) => format!("{n} percent, and it's charging."),
        Some((n, false)) => format!("{n} percent, and it's not charging."),
    }
}

/// Worth a word without being asked.
fn low_battery() -> String {
    match pc::battery() {
        Some((n, false)) if n < 25 => format!(" The battery is down to {n} percent."),
        _ => String::new(),
    }
}

/// The first words after the start. She introduces herself once.
pub fn hello(first: bool) -> String {
    let name = if first { format!("I'm {}. ", person::current().name()) } else { String::new() };
    format!("{}. {name}{}{}", pc::greeting(), person::hello(person::tone()), low_battery())
}

/// These are the first words of `hello`, which nobody has to hear to the end.
pub fn greets(text: &str) -> bool {
    text.starts_with("Good ") && Mood::ALL.into_iter().any(|t| text.contains(person::hello(t)))
}

/// "Hello", typed to her. Aloud, people say so to each other.
pub fn greeted(text: &str) -> bool {
    matches!(plain(text).as_str(), "hello" | "hi" | "hey" | "hi there" | "hello there" | "hey there" | "hello again" | "hi again")
}

/// True if somebody thanks Autumn.
pub fn thanks(text: &str) -> bool {
    let t = plain(text);
    t.split(' ').any(|w| matches!(w, "thanks" | "thank")) || text.to_lowercase().contains("thank")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_who_has_made_her() {
        for s in ["Who made you?", "Who made Autumn", "hey, who created you", "Do you know who built you?", "Tell me who made you.", "Can you tell me who developed Autumn?", "Who is your creator?", "Who's the maker of Autumn?", "who were you made by", "Who was Autumn made by?", "Autumn, who programmed you"] {
            assert_eq!(own(s), Some(Own::Say("Rahul Sehjal made me.".into())), "{s}");
        }
        for s in ["Who made this app?", "Who made the Eiffel tower", "who created Python", "Tell your maker thanks", "who made you angry", "Who designed this page", "made you look"] {
            assert!(!matches!(own(s), Some(Own::Say(t)) if t.contains("Rahul")), "{s}");
        }
    }

    #[test]
    fn a_greeting_is_no_task() {
        assert!(greeted("Hello") && greeted("hi there!") && !greeted("Hello world in Python") && !greeted("Hi, open Paint"));
        assert!(matches!(own("What year is it?"), Some(Own::Say(s)) if s.starts_with("It's 20")));
    }

    #[test]
    fn answers_only_whole_phrases() {
        for s in ["Are you there?", "Hey Autumn, are you listening to me?", "Can you hear me?", "Okay, can you hear me now?"] {
            assert_eq!(own(s), Some(Own::Say("I'm listening.".into())), "{s}");
        }
        assert_eq!(own("What did you say?"), Some(Own::Again));
        assert_eq!(own("Can you repeat that please?"), Some(Own::Again));
        assert_eq!((own("Go to sleep now."), own("Stop listening!")), (Some(Own::Sleep), Some(Own::Deaf)));
        assert_eq!((own("Please don't talk."), own("You can talk again")), (Some(Own::Voice(false)), Some(Own::Voice(true))));
        for s in ["Close Autumn.", "Can you shut down Autumn?", "Please quit Autumn", "Okay, turn yourself off"] {
            assert_eq!(own(s), Some(Own::Wish(Wish::Quit)), "{s}");
        }
        assert_eq!((own("Restart Autumn please"), own("Can you open your settings?")), (Some(Own::Wish(Wish::Restart)), Some(Own::Wish(Wish::Settings))));
        assert_eq!(own("Okay, use high effort please"), Some(Own::Wish(Wish::Effort("high".into()))));
        assert!(matches!(own("Uh, what time is it now?"), Some(Own::Say(t)) if t.starts_with("It's ")));
        // As the speech recognition has written it down.
        for s in ["Do you know how many uh monitors I have", "can you see both of my displays", "Bro, what apps are open right now", "Uh what's the time man", "Okay, uh, how much charge do I have"] {
            assert!(matches!(own(s), Some(Own::Say(_))), "{s}");
        }
        for s in ["Okay, tell me which model you are currently using", "Can you tell me which model you are using right now", "tell me which model you are working", "Hey, which model are you currently using"] {
            assert_eq!(own(s), Some(Own::Wish(Wish::Who)), "{s}");
        }
        assert_eq!(own("Can you switch it to the nine billion parameter one"), Some(Own::Wish(Wish::Model("9b".into()))));
        assert_eq!((own("Stop talking, just write."), own("Stop talking")), (Some(Own::Wish(Wish::Replies("text"))), Some(Own::Hush)));
        for s in ["What time is it in Tokyo?", "Close the window", "Repeat that ten times", "Stop listening to music", "Talk to me about cats", "Quiet the music", "Are you there yet", "", "Hey Autumn", "Open the settings", "Close yours"] {
            assert_eq!(own(s), None, "{s}");
        }
    }

    #[test]
    fn knows_thanks() {
        assert!(thanks("Thank you very much") && thanks("Okay, thanks!") && !thanks("Okay"));
    }
}
