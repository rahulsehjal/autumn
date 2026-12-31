//! What can be said about this PC at once: how many screens there are, and what
//! is open.
use crate::{pc, win};
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CMONITORS};

fn screens() -> u32 {
    unsafe { GetSystemMetrics(SM_CMONITORS) }.max(1) as u32
}

/// The answer to a question in plain words. The PC is only asked once it is
/// certain what the question is.
pub fn answer(question: &str) -> Option<String> {
    const SCREEN: &[&str] = &["monitor", "monitors", "screen", "screens", "display", "displays"];
    const SMALL: &[&str] = &["how", "many", "do", "does", "i", "have", "you", "know", "are", "there", "connected", "this", "pc", "computer", "laptop", "has", "my", "got", "can", "see",
        "tell", "me", "is", "to", "in", "use", "using", "we", "the", "of", "on", "both", "all", "two", "count", "number", "what", "currently", "attached", "it", "if", "right", "now", "at",
        "same", "time", "able", "here", "work", "with"];
    let words: Vec<&str> = question.split(' ').collect();
    let has = |w: &str| words.contains(&w);
    let on_screen = words.iter().find(|w| SCREEN.contains(w));
    let only = |more: &[&str]| words.iter().all(|w| SMALL.contains(w) || SCREEN.contains(w) || more.contains(w));
    if let Some(thing) = on_screen.filter(|_| only(&["other", "second"])) {
        let thing = thing.trim_end_matches('s');
        if question.contains("how many") || question.contains("number of") {
            let n = screens();
            return Some(format!("You have {} {thing}{}.", pc::number(n), if n == 1 { "" } else { "s" }));
        }
        if has("see") && (has("can") || has("do") || has("able")) && !has("what") && !has("how") {
            return Some(sees(screens(), thing, has("both") || has("two") || has("all") || has("other") || has("second")));
        }
    }
    match question {
        "can you see me" | "do you see me" | "are you watching me" | "can you see my face" => Some("No, I don't use a camera. But I hear you, and I can look at your screen.".into()),
        "can you see and hear me" | "can you hear and see me" => Some("I hear you. I don't use a camera, but I can look at your screen.".into()),
        _ if asks_what_is_open(&words) => Some(open(&names(&win::list()))),
        _ => None,
    }
}

fn sees(n: u32, thing: &str, several: bool) -> String {
    match n {
        1 if several => format!("I can only see one {thing}."),
        1 => format!("Yes, I can see your {thing}."),
        2 => format!("Yes, I can see both of your {thing}s."),
        n => format!("Yes, I can see all {} of your {thing}s.", pc::number(n)),
    }
}

/// "Which apps are open right now?"
fn asks_what_is_open(words: &[&str]) -> bool {
    const REST: &[&str] = &["what", "which", "what's", "is", "are", "do", "i", "have", "got", "right", "now", "currently", "on", "my", "the", "this", "pc", "computer", "tell", "me", "at",
        "moment", "that", "all", "in", "a", "list", "of", "screen", "you", "can", "see", "there", "were", "still", "here", "laptop", "currently", "show"];
    let things = |w: &&str| matches!(*w, "app" | "apps" | "windows" | "window" | "programs" | "program" | "applications" | "everything" | "things" | "stuff");
    let state = |w: &&str| matches!(*w, "open" | "opened" | "running");
    let asks = matches!(words.first(), Some(&("what" | "which" | "what's" | "list" | "tell" | "show")));
    let thing = words.iter().any(|w| things(w)) || matches!(words, ["what", "is", "open", ..] | ["what's", "open", ..] | ["what", "do", "i", "have", "open", ..]);
    asks && thing && words.iter().any(|w| state(w)) && words.iter().all(|w| REST.contains(w) || things(w) || state(w))
}

/// What the programs with these windows are called.
fn names(all: &[win::Window]) -> Vec<String> {
    let mut names = Vec::<String>::new();
    for w in all.iter().filter(|w| !win::ours(w.hwnd) && w.class != "Progman") {
        let title = w.title.replace('\u{200b}', "").replace('\u{2014}', "-");
        let last = title.rsplit(" - ").next().unwrap_or_default().trim();
        // Pages and files have long names, and those of programs are short.
        let name = if !last.is_empty() && last.split(' ').count() <= 3 { last.to_string() } else { capital(&w.process) };
        if !names.iter().any(|n| n.eq_ignore_ascii_case(&name)) {
            names.push(name);
        }
    }
    names
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

fn open(names: &[String]) -> String {
    match names {
        [] => "Nothing is open.".into(),
        [one] => format!("Only {one} is open."),
        [some @ .., last] if some.len() < 6 => format!("{} and {last} are open.", some.join(", ")),
        some => format!("{} and {} more are open.", some[..6].join(", "), some.len() - 6),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_the_screens() {
        for q in ["do you know how many monitors i have", "how many monitors do i have", "how many screens are connected to this pc", "tell me how many displays there are"] {
            assert!(answer(q).is_some_and(|a| a.starts_with("You have ")), "{q}");
        }
        for q in ["can you see both of my displays", "can you see my screen", "do you see my other monitor"] {
            assert!(answer(q).is_some_and(|a| a.contains("see")), "{q}");
        }
        assert_eq!((sees(2, "display", true), sees(1, "screen", false), sees(1, "monitor", true)), ("Yes, I can see both of your displays.".into(), "Yes, I can see your screen.".into(),
            "I can only see one monitor.".into()));
        for q in ["how many monitors can this cable drive", "what can you see on my screen", "how many people are there", "clean the screen", "which monitor should i buy", "how do i use two monitors", "see", ""] {
            assert_eq!(answer(q), None, "{q}");
        }
    }

    #[test]
    fn knows_what_is_open() {
        for q in ["what is open", "what apps are open right now", "which programs are running", "what do i have open", "tell me which windows are open", "what's open on my screen"] {
            assert!(answer(q).is_some_and(|a| a.contains("open")), "{q}");
        }
        for q in ["what time does the shop open", "open what", "is the window open", "what is an open source app", "which app should i open", "what is running in the terminal"] {
            assert_eq!(answer(q), None, "{q}");
        }
        let all = |names: &[&str]| open(&names.iter().map(|n| n.to_string()).collect::<Vec<_>>());
        assert_eq!((all(&[]), all(&["Brave"]), all(&["Brave", "Paint"])), ("Nothing is open.".into(), "Only Brave is open.".into(), "Brave and Paint are open.".into()));
        assert!(all(&["a", "b", "c", "d", "e", "f", "g", "h"]).ends_with("f and 2 more are open."));
    }
}
