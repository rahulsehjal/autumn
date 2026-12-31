//! Whether a model has done what it says, and what the task is called. Small
//! models like to answer "Done" without a single step, and the user would
//! believe it.
use crate::local;

/// What people ask for with these first words has to happen on the PC.
const DEEDS: &[&str] = &[
    "open", "close", "launch", "start", "click", "double click", "right click", "press", "type", "scroll", "search", "google", "pause", "mute", "unmute", "minimize", "maximize", "undo", "redo",
    "refresh", "reload", "zoom", "switch", "go to", "go back", "go forward", "turn up", "turn down", "turn on", "turn off", "turn it", "turn the", "delete", "save", "copy", "paste", "select", "draw", "sketch",
    "rename", "resize", "drag", "fill", "download", "set a timer", "set the timer", "set timer", "set an alarm", "set alarm", "set the volume", "take a screenshot", "take screenshot", "highlight", "underline",
    "quit", "exit", "hide", "snap", "skip", "next song", "next video", "next tab", "new tab", "open up", "bring up", "pull up", "send",
];
/// The same, but only with one of `PLACES` in the sentence: "Write a poem" needs
/// no step, and "write a poem in Notepad" does.
const PERHAPS: &[&str] = &["write", "make", "create", "put", "find", "look for", "show", "play", "add", "move", "remove", "change", "use", "paint", "run", "set", "circle", "mark"];
const PLACES: &[&str] = &[
    "screen", "notepad", "paint", "word", "excel", "browser", "chrome", "edge", "firefox", "brave", "youtube", "google", "facebook", "instagram", "spotify", "netflix", "tab", "tabs", "window", "windows", "folder", "file",
    "document", "page", "drawing", "picture", "landscape", "scenery", "music", "song", "songs", "video", "videos", "playlist", "movie", "desktop", "volume", "brightness", "cursor", "mouse", "button", "link",
];

/// Something must happen on the PC before this request is done. False if words
/// are enough, and if nobody can tell.
pub fn wants_deed(request: &str) -> bool {
    let t = plain(request);
    let t = local::without_lead(&t);
    let begins = |list: &[&str]| list.iter().any(|f| t.strip_prefix(f).is_some_and(|r| r.is_empty() || r.starts_with(' ')));
    begins(DEEDS) || (begins(PERHAPS) && t.split(' ').any(|w| PLACES.contains(&w)))
}

/// A reply that says honestly that something is missing or impossible.
pub fn admits(reply: &str) -> bool {
    const NO: &[&str] = &[
        "no", "not", "can't", "cannot", "couldn't", "don't", "doesn't", "didn't", "isn't", "aren't", "wasn't", "won't", "unable", "sorry", "nothing", "none", "failed", "impossible", "already", "without", "unfortunately",
    ];
    reply.contains('?') || plain(reply).split(' ').any(|w| NO.contains(&w))
}

/// A request for a deed has come to its end without any step, and the reply
/// does not say why.
pub fn is_empty_promise(request: &str, reply: &str) -> bool {
    wants_deed(request) && !admits(reply)
}

/// They want a picture to be drawn, or something in a picture.
pub fn wants_drawing(request: &str) -> bool {
    let t = plain(request);
    let t = local::without_lead(&t);
    ["draw", "sketch", "doodle"].iter().any(|v| t.strip_prefix(v).is_some_and(|r| r.starts_with(' '))) || crate::stencils::guest(request).is_some()
}

/// What the model is told if it has clicked around, but drawn nothing.
pub fn reminder_to_draw(request: &str) -> String {
    format!(
        "NOTHING WAS DRAWN: the page looks as before, and the user sees that. They asked: {request}\nWrite draw steps now, such as {{\"action\":\"draw\",\"known\":{{\"of\":\"tree\",\"at\":[700,200,950,520]}}}}, and then {{\"done\":true}}. Only if it really cannot be done, end with {{\"done\":true,\"say\":\"...\"}} and the reason.\n"
    )
}

/// What the model is told then.
pub fn reminder(request: &str) -> String {
    format!(
        "NOTHING HAPPENED: there was no step in your reply, so nothing was done on the PC, and the user sees that. They asked: {request}\nWrite the steps now, such as {{\"action\":\"open_app\",\"name\":\"Chrome\"}} or {{\"action\":\"click\",\"on\":\"e12\"}}, and then {{\"done\":true}}. Only if it really cannot be done, end with {{\"done\":true,\"say\":\"...\"}} and the reason.\n"
    )
}

/// Words in lower case, with one space between them.
pub(crate) fn plain(s: &str) -> String {
    let t = s.to_lowercase().replace('\u{2019}', "'");
    t.split(|c: char| !c.is_alphanumeric() && c != '\'').filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
}

/// This question stands in what was said just before it: "Nineteen, noted. Last
/// question: what is your favourite food?" Nobody wants to hear it twice.
pub fn is_told(question: &str, said: &str) -> bool {
    let all = |s: &str| format!(" {} ", plain(s));
    // It may have been announced in other words.
    let core = all(question.rsplit_once(": ").map_or(question, |(_, q)| q));
    let said = all(said);
    match core.split_whitespace().count() {
        0 | 1 => false,
        2 => said.ends_with(&core),
        _ => said.contains(&core),
    }
}

/// These words say nothing that was not said just before. Two answers of the same
/// kind sound as if there were two of her.
pub fn is_repeated(words: &str, said: &str) -> bool {
    const SMALL: &[&str] = &["a", "an", "the", "is", "are", "was", "it", "it's", "its", "that", "that's", "this", "there", "to", "of", "and", "in", "on", "at", "for", "with", "i", "i'm", "i've", "you", "your", "have", "has", "now", "okay", "ok", "so", "just", "done", "been"];
    // "It was sent" is something else than "It was not sent".
    const NOT: &[&str] = &["not", "no", "never", "nothing", "none", "nobody", "cannot", "without", "नहीं", "मत", "न", "ਨਹੀਂ", "ਨਾ", "nunca", "nada", "sin", "ne", "pas", "jamais", "rien", "sans"];
    let denies = |s: &str| s.split(' ').any(|w| NOT.contains(&w) || w.ends_with("n't"));
    // And a question wants an answer.
    if words.contains('?') {
        return is_told(words, said);
    }
    let new = plain(words);
    let news: Vec<&str> = new.split(' ').filter(|w| !w.is_empty() && !SMALL.contains(w)).collect();
    let tells = |old: &str| {
        let old = plain(old);
        denies(&old) == denies(&new)
            && match news.len() {
                0 => false,
                1 => format!(" {old} ").contains(&format!(" {new} ")),
                _ => news.iter().all(|w| old.split(' ').any(|o| o == *w)),
            }
    };
    tells(said) || said.split(['.', '!', '?', '\u{964}', '\n']).any(tells)
}

/// The same sentence of at least four words.
pub fn is_same(a: &str, b: &str) -> bool {
    let (a, b) = (plain(a), plain(b));
    a == b && a.split(' ').count() > 3
}

const OPENS: &[&str] = &["open", "open up", "launch", "start", "go to", "bring up", "pull up", "switch to"];

/// Where the first part of a sentence in lower case ends, and where the next begins.
fn parted(low: &str, from: usize) -> Option<(usize, usize)> {
    const JOINS: &[&str] = &[" and ", ", ", " then ", ". ", "; ", "? ", "! "];
    JOINS.iter().filter_map(|j| Some((from + low[from..].find(j)?, j.len()))).min().map(|(end, wide)| (end, end + wide))
}

/// How a question begins.
pub(crate) const ASKS: &[&str] = &["who", "who's", "what", "what's", "when", "when's", "where", "where's", "which", "how", "how's", "why", "is", "are", "was", "were", "did", "does", "do", "has", "have", "will"];
/// Only one thing is wanted, and nothing else after it. In doubt there are two.
pub fn is_one_wish(request: &str) -> bool {
    const TELLS: &[&str] = &["tell me ", "let me know ", "explain ", "summarize ", "summarise ", "sum it up"];
    const MORE: &[&str] = &["remind", "read", "translate", "compare", "calculate", "check", "look", "give", "say", "tell", "email", "call", "reply", "answer", "buy", "book", "print", "share", "post", "stop", "wait", "lock", "keep", "let's"];
    let low = request.trim().trim_end_matches(['?', '.', '!']).to_lowercase();
    let mut at = lead(&low);
    while let Some((_, next)) = parted(&low, at) {
        at = next + lead(&low[next..]);
        let rest = plain(&low[at..parted(&low, at).map_or(low.len(), |p| p.0)]);
        // "Read this page and tell me who built it" is one thing.
        if TELLS.iter().any(|w| rest.starts_with(w)) {
            continue;
        }
        // So is "How many people live in Trinidad and Tobago, please?"
        let first = rest.split(' ').next().unwrap_or_default();
        let order = wants_deed(&rest) || [ASKS, PERHAPS, MORE].iter().any(|l| l.contains(&first));
        if order || rest.split(' ').count() > 3 {
            return false;
        }
    }
    true
}

/// How long the longest of these is with which the text begins, and the space after it.
fn starts(low: &str, list: &[&str]) -> Option<usize> {
    list.iter().filter(|f| low.strip_prefix(**f).is_some_and(|r| r.starts_with(' '))).map(|f| f.len() + 1).max()
}

fn lead(low: &str) -> usize {
    low.len() - local::without_lead(low).len()
}

/// What is left of a request once the app that it begins with has been opened:
/// "draw a hut" of "open Paint and draw a hut". Nothing if that was all.
pub fn after_opening(request: &str) -> String {
    let low = request.to_lowercase();
    let at = lead(&low);
    match parted(&low, at) {
        Some((_, next)) if starts(&low[at..], OPENS).is_some() => low[next + lead(&low[next..])..].to_string(),
        _ => String::new(),
    }
}

/// What a task is called while it runs: two to five words from the request, such
/// as "Draw a small hut" for "Can you open up Paint and draw a small hut for me".
pub fn title(request: &str) -> String {
    const MOST: usize = 5;
    /// What is asked for comes after these.
    const ASKS: &[&str] = &[
        "tell me", "do you know", "i was wondering", "i want", "what is the", "what's the", "what is", "what's", "what are the", "what are", "how is the", "how's the", "who is", "who was", "is there", "are there",
        "show me", "give me", "find out",
    ];
    /// No title ends with one of these.
    const LOOSE: &[&str] = &[
        "a", "an", "the", "of", "in", "on", "at", "to", "for", "from", "with", "and", "or", "my", "your", "me", "you", "i", "we", "it", "is", "are", "was", "do", "does", "can", "could", "will", "that", "which", "who", "then", "so",
        "please", "now", "there", "by", "into", "up", "uh", "um", "have", "has", "new", "some", "very", "really",
    ];
    /// Sounds between the words, wherever they are.
    const NOISE: &[&str] = &["uh", "um", "umm", "uhm", "hmm", "please", "bro", "man"];
    let clean: Vec<&str> = request.split_whitespace().filter(|w| !NOISE.contains(&plain(w).as_str())).collect();
    let clean = clean.join(" ");
    // Its own letters, so that names stay as they are.
    let low = clean.to_lowercase();
    let same = low.len() == clean.len();
    let mut at = lead(&low);
    // To open something is only the way to what the user wants.
    let mut end = low.len();
    if let Some((stop, next)) = parted(&low, at) {
        let goes_on = next + lead(&low[next..]);
        if starts(&low[at..], OPENS).is_some() && low[goes_on..].split_whitespace().count() > 1 {
            (at, end) = (goes_on, parted(&low, goes_on).map_or(low.len(), |p| p.0));
        } else {
            end = stop;
        }
    }
    while let Some(skip) = starts(&low[at..], ASKS).filter(|s| at + s < end) {
        at += skip;
    }
    let from = if same { &clean } else { &low };
    let mut words: Vec<&str> = from.get(at..end).unwrap_or_default().split_whitespace().take(MOST).collect();
    while words.len() > 1 && words.last().is_some_and(|w| LOOSE.contains(&plain(w).as_str())) {
        words.pop();
    }
    let text = words.join(" ");
    let text = text.trim_matches(|c: char| !c.is_alphanumeric());
    let mut letters = text.chars();
    let first = letters.next().map(|c| c.to_uppercase().collect::<String>()).unwrap_or_default();
    let title = first + letters.as_str();
    // One very long word is not a title.
    if title.chars().count() > 40 { title.chars().take(38).collect::<String>().trim_end().to_string() + "\u{2026}" } else { title }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_wish_is_told_from_two() {
        for s in [
            "What's the weather in Berlin?", "who won the match, please", "Can you please tell me how tall it is", "Read this page.", "Read this page and tell me who built the tower", "What's the weather in Berlin and in Paris", "",
            "What's the population of London, Ontario?", "How many people live in Bosnia and Herzegovina",
        ] {
            assert!(is_one_wish(s), "{s}");
        }
        for s in [
            "look up the weather, then write it in Notepad", "Who won? And when is the next match?", "Read this page and tell me who built it and then close it", "What's the weather in Berlin and remind me to take an umbrella", "How tall is it and open Paint",
            "Read this page, close it", "What's the weather and what's the time", "Who won the world cup, and make the window bigger",
        ] {
            assert!(!is_one_wish(s), "{s}");
        }
    }

    #[test]
    fn no_question_is_heard_twice() {
        for (q, said) in [
            ("Question three: what is your favourite number?", "A peacock, nice choice. Question three: what is your favourite number?"),
            ("Question four: what is your favourite food?", "Nineteen, noted. Last question: what is your favourite food?"),
            ("Rock, paper or scissors?", "Five matches. Say rock, paper or scissors for match one."),
            ("Which one?", "There are two of them. Which one?"),
        ] {
            assert!(is_told(q, said), "{q}");
        }
        for (q, said) in [
            ("What is your favourite food?", ""), ("What is your favourite food?", "Got it. Next question."), ("Ready?", "Get ready."), ("Which one?", "I found the one which you want."),
            ("Rock, paper or scissors?", "You chose rock, so you win this one."), ("Question two: what is your favourite animal?", "Blue, nice. That was question one: what is your favourite colour."),
        ] {
            assert!(!is_told(q, said), "{q}");
        }
    }

    #[test]
    fn deeds_are_told_from_talk() {
        for s in [
            "Open Firefox", "Uh, can you please close that browser", "Click on the title which says he is ready", "Scroll down a little bit", "Search for Yahoo", "Go to D drive", "Can you write thank you on my screen",
            "Create a beautiful scenery landscape", "Play the first video", "Draw a hut", "Make a new folder", "Turn it up",
        ] {
            assert!(wants_deed(s), "{s}");
        }
        for s in [
            "Write a poem about rain", "What is two into four", "Tell me a joke", "Play rock paper scissors with me", "Make me laugh", "How are you", "Create a story", "Find a rhyme for blue", "What are you doing", "Who opened the door", "",
        ] {
            assert!(!wants_deed(s), "{s}");
        }
    }

    #[test]
    fn empty_promises_are_noticed() {
        for reply in ["", "Done.", "I've opened Firefox for you.", "Opening it now.", "YouTube is a video site."] {
            assert!(is_empty_promise("Open YouTube in Firefox", reply), "{reply}");
        }
        for reply in ["Firefox isn't installed.", "I can't do that.", "Which one?", "It is already open.", "There is no such video."] {
            assert!(!is_empty_promise("Open YouTube in Firefox", reply), "{reply}");
        }
        assert!(!is_empty_promise("Tell me a joke", "Why did the chicken cross the road"));
        for (request, rest) in [("Can you open Paint and draw a hut", "draw a hut"), ("Open YouTube, then can you tell me a joke", "then can you tell me a joke"), ("Open Paint", ""), ("Draw a hut and a tree", "")] {
            assert_eq!(after_opening(request).trim_start_matches("then ").trim_start_matches("can you "), rest.trim_start_matches("then ").trim_start_matches("can you "), "{request}");
        }
    }

    #[test]
    fn a_task_has_a_short_name() {
        for (request, name) in [
            ("Can you open up uh Paint and draw a small hut for me", "Draw a small hut"),
            ("open up a Google Chrome", "Open up a Google Chrome"),
            ("Okay, uh, can you tell me what is the weather in Dublin", "Weather in Dublin"),
            ("Search for tech events happening in Toronto next week", "Search for tech events happening"),
            ("Click on the title which says he is ready to do anything", "Click on the title"),
            ("What is two into four?", "Two into four"),
            ("Open Chrome", "Open Chrome"),
            ("Make it blue, and add a tree", "Make it blue"),
            ("Create a beautiful scenery landscape", "Create a beautiful scenery landscape"),
            ("Öffne Übung bitte", "Öffne Übung bitte"),
            ("", ""),
        ] {
            assert_eq!(title(request), name, "{request}");
        }
        assert!(title(&"x".repeat(90)).chars().count() <= 40);
    }
}
