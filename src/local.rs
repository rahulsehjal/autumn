//! Understands everyday orders at once, however they are phrased, and without
//! asking anybody who thinks. Whatever is not certain is left to them: a wrong
//! step costs more than a second of waiting.
use crate::action::{Direction, Place};
use crate::apps::{self, App};
use crate::sites::{self, Site};
use crate::stencils::{self, Dyes};
use crate::{input, pc, safety};
use std::fmt;

/// Where a page opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum At {
    /// In the tab in front.
    Here,
    Tab,
    Window,
    /// In a window that remembers nothing.
    Private,
}

#[derive(Debug, Clone, PartialEq)]
pub enum What {
    /// Nothing yet: a new tab or window.
    Blank,
    Url(String),
    /// The results for these words. If no site was named, the one in front may
    /// be meant.
    Search(String, Option<&'static Site>),
}

#[derive(Debug, Clone)]
pub struct Page {
    pub what: What,
    pub at: At,
    /// The one that was named.
    pub browser: Option<App>,
}

/// Whose window is moved or closed.
#[derive(Debug, Clone, PartialEq)]
pub enum Whose {
    Front,
    Browser,
    App(String),
    /// Only the tab with this site, if it is the one in front.
    Site(&'static str),
}

#[derive(Debug, Clone)]
pub enum Instant {
    Launch(App),
    /// Go to its window, or open it if there is none.
    Switch(App),
    /// The window with this in its title.
    Turn(String),
    /// Any browser, best the one that is open.
    Browser,
    Page(Page),
    Folder(String),
    /// A page of the Windows settings: its name and its address.
    Settings(&'static str, &'static str),
    Scroll(Direction, i32),
    /// All the way up or down.
    End(Direction),
    /// Keys that Windows itself understands, so many times.
    Keys(&'static str, u32),
    /// In percent.
    Volume(u8),
    /// So much louder, or less if it is below zero.
    Louder(i32),
    Mute(bool),
    /// Let the music go on, or pause it.
    Play(bool),
    /// A shortcut for the window in front.
    Shortcut(String, u32),
    /// The same, but only for a browser.
    Tab(&'static str, u32),
    FullScreen(bool),
    Window(Place, Whose),
    /// Put these very words into the text field that has the keyboard.
    Type(String),
    /// On the screen itself, and take it away again.
    Write(String),
    Wipe,
    /// Something that is on the screen: "open the second video in a new tab".
    Pick(String),
    Draw(String),
    /// Other colours for what is drawn already.
    Dye(String),
    /// Take a drawing away: "delete the tree".
    Erase(String),
    /// In seconds, and what for.
    Timer(u64, String),
    /// Look for this in the page.
    Find(String),
}

impl fmt::Display for Page {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let place = match self.at {
            At::Here => "",
            At::Tab => "a new tab",
            At::Window => "a new window",
            At::Private => "a private window",
        };
        match &self.what {
            What::Blank => write!(f, "open {place}")?,
            What::Url(u) => write!(f, "open {u}")?,
            What::Search(w, Some(s)) => write!(f, "search {} for \"{w}\"", s.name())?,
            What::Search(w, None) => write!(f, "search for \"{w}\"")?,
        }
        if self.what != What::Blank && !place.is_empty() {
            write!(f, " in {place}")?;
        }
        self.browser.as_ref().map_or(Ok(()), |b| write!(f, " in {}", b.name))
    }
}

impl fmt::Display for Instant {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let times = |n: u32| if n > 1 { format!(" {n} times") } else { String::new() };
        match self {
            Self::Launch(a) => write!(f, "open {}", a.name),
            Self::Switch(a) => write!(f, "switch to {}", a.name),
            Self::Turn(t) => write!(f, "switch to the window {t:?}"),
            Self::Browser => write!(f, "open the browser"),
            Self::Page(p) => p.fmt(f),
            Self::Folder(p) if p == apps::RECYCLE_BIN => write!(f, "open the recycle bin"),
            Self::Folder(p) if p == apps::THIS_PC => write!(f, "open this PC"),
            Self::Folder(p) => write!(f, "open {}", std::path::Path::new(p).file_name().map_or(p.clone(), |n| n.to_string_lossy().into())),
            Self::Settings(name, _) => write!(f, "open the {name} settings"),
            Self::Scroll(d, n) => write!(f, "scroll {} {n}", format!("{d:?}").to_lowercase()),
            Self::End(d) => write!(f, "scroll to the {}", if *d == Direction::Up { "top" } else { "bottom" }),
            Self::Keys(k, n) => write!(f, "press {k}{}", times(*n)),
            Self::Shortcut(k, n) => write!(f, "press {k}{}", times(*n)),
            Self::Tab(k, n) => write!(f, "press {k}{} in the browser", times(*n)),
            Self::Volume(n) => write!(f, "set the volume to {n} percent"),
            Self::Louder(n) => write!(f, "turn the volume {} by {}", if *n < 0 { "down" } else { "up" }, n.abs()),
            Self::Mute(on) => write!(f, "{}", if *on { "mute the sound" } else { "turn the sound on" }),
            Self::Play(on) => write!(f, "{}", if *on { "play" } else { "pause" }),
            Self::FullScreen(on) => write!(f, "{} full screen", if *on { "go to" } else { "leave" }),
            Self::Window(how, whose) => {
                let how = match how {
                    Place::Left => "put on the left",
                    Place::Right => "put on the right",
                    Place::Maximize => "maximize",
                    Place::Minimize => "minimize",
                    Place::Restore => "restore",
                    Place::Close => "close",
                    Place::OtherScreen => "put on the other screen",
                };
                match whose {
                    Whose::Front => write!(f, "{how}: this window"),
                    Whose::Browser => write!(f, "{how}: the browser"),
                    Whose::App(a) => write!(f, "{how}: {a}"),
                    Whose::Site(s) => write!(f, "{how}: {s}"),
                }
            }
            Self::Type(t) => write!(f, "type {t:?}"),
            Self::Write(t) => write!(f, "write {t:?} on the screen"),
            Self::Wipe => write!(f, "clear the screen"),
            Self::Pick(w) => write!(f, "on the screen: {w}"),
            Self::Draw(w) => write!(f, "draw {w}"),
            Self::Dye(w) | Self::Erase(w) => write!(f, "{w}"),
            Self::Timer(s, t) => write!(f, "set a timer for {s} seconds{}", if t.is_empty() { String::new() } else { format!(": {t}") }),
            Self::Find(w) => write!(f, "find {w:?} in the page"),
        }
    }
}

impl Instant {
    /// True if this only opens something, and changes nothing that is there. So
    /// it can be done while the user is still speaking.
    fn only_opens(&self) -> bool {
        match self {
            Self::Launch(_) | Self::Folder(_) | Self::Settings(..) => true,
            Self::Page(p) => p.at != At::Here && matches!(p.what, What::Url(_)),
            _ => false,
        }
    }

    /// True if "again" or "a little more" can mean this.
    pub fn repeats(&self) -> bool {
        match self {
            Self::Scroll(..) | Self::Louder(_) => true,
            Self::Keys(k, _) => k.ends_with("track"),
            Self::Tab(k, _) => *k != "ctrl+w",
            Self::Shortcut(k, _) => ["plus", "minus", "z", "y", "up", "down", "left", "right", "tab", "pageup", "pagedown", "backspace"].iter().any(|end| k.rsplit('+').next() == Some(end)),
            _ => false,
        }
    }

    /// True if this harms nothing that is there, so it need not wait for the end
    /// of the sentence. What closes, writes or clicks waits, because more words
    /// can change what it means.
    fn is_harmless(&self) -> bool {
        match self {
            Self::Launch(_) | Self::Switch(_) | Self::Turn(_) | Self::Browser | Self::Page(_) | Self::Folder(_) | Self::Settings(..) | Self::Scroll(..) | Self::End(_) | Self::Volume(_)
            | Self::Louder(_) | Self::Mute(_) | Self::Play(_) => true,
            Self::Keys(k, _) => k.ends_with("track") || matches!(*k, "alt+tab" | "win+d"),
            // Going back or loading again can lose what somebody has typed there.
            Self::Tab(k, _) => k.ends_with("tab") || matches!(*k, "ctrl+t" | "ctrl+shift+t") || k.ends_with(|c: char| c.is_ascii_digit()),
            Self::Window(place, _) => *place != Place::Close,
            _ => false,
        }
    }

    /// True if this shows something else and leaves everything as it was, so it
    /// does not matter much if more words follow it after a short pause.
    fn shows(&self) -> bool {
        matches!(self, Self::Launch(_) | Self::Switch(_) | Self::Turn(_) | Self::Browser | Self::Page(_) | Self::Folder(_) | Self::Settings(..))
    }

    /// True if it has words of the user's in it, which can go on for long.
    fn is_free(&self) -> bool {
        matches!(self, Self::Page(Page { what: What::Search(..), .. }))
    }

    fn page(what: What, at: At, browser: Option<App>) -> Self {
        Self::Page(Page { what, at, browser })
    }
}

/// When a step may be done while the user is still speaking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ripe {
    /// The next order has begun, or no longer name is known.
    Now,
    /// More words could still change it, but few people pause before them.
    Paused,
    /// It is understood, but "scroll" may go on with "up", and "mute" with "your
    /// microphone". So the sentence must be over, or the next order must follow.
    Ended,
    /// Only once the whole request is there.
    Later,
}

/// What is to be done for a request.
#[derive(Debug, Default)]
pub struct Plan {
    /// This can be done at once, in this order.
    pub steps: Vec<Instant>,
    /// The words of the request from each of these steps on, for the case that
    /// one cannot be done so simply.
    pub left: Vec<String>,
    /// More words would not change the first step, so a pause is enough to go
    /// ahead with it.
    pub sure: bool,
    /// More words have followed the first step already.
    pub settled: bool,
    /// How certain each of the steps is while the user is still speaking.
    pub ripe: Vec<Ripe>,
    /// The part of a step that is certain before all of it is: Chrome opens while
    /// the user is still saying what to search for there.
    pub base: Vec<Option<Instant>>,
    /// What is left for whoever thinks, if anything.
    pub rest: String,
}

impl Plan {
    /// What can be done before the request is over, in this order.
    pub fn early(&self, pause: bool) -> Vec<Instant> {
        let n = self.ripe.iter().take_while(|r| **r == Ripe::Now || (pause && **r == Ripe::Paused)).count();
        self.steps.iter().take(n).cloned().chain(self.base.get(n).cloned().flatten()).collect()
    }

    /// Somebody has to think from step `i` on. `all` is the whole request.
    pub fn leave(&mut self, i: usize, all: &str) {
        self.rest = self.left.get(i).cloned().unwrap_or_else(|| all.into());
        self.steps.truncate(i);
        self.left.truncate(i);
        self.ripe.truncate(i);
        self.base.truncate(i);
    }

    /// The same for whoever does not want her to think ahead: only what the first
    /// words open, and only once more has followed them.
    pub fn first(&self, pause: bool) -> Vec<Instant> {
        self.steps.first().filter(|s| s.only_opens() && (self.settled || (pause && self.sure))).cloned().into_iter().collect()
    }
}

/// A request that is complete and that is understood to its last word, so nobody
/// has to wait long for more. What closes a window or has words to be written in
/// it is none, because the next word can change it. Nor is what was done at the
/// first pause already: nothing would be quicker, and "Open YouTube ... and play
/// Yellow" would fall apart.
pub fn is_whole(request: &str, installed: &[App]) -> bool {
    let p = plan(request, installed);
    let certain = |(i, s): (usize, &Instant)| match s {
        // Alone it may still go on, as in "close this tab and the next one".
        Instant::Tab("ctrl+w", _) => i + 1 < p.steps.len(),
        // "Click the third video" and "play the first one"
        Instant::Pick(what) => words(what).last().is_some_and(|w| THINGS.contains(&w.low.as_str())),
        s if s.is_free() => p.ripe.get(i) == Some(&Ripe::Now),
        _ => p.ripe.get(i).is_some_and(|r| *r != Ripe::Later),
    };
    p.rest.is_empty() && p.early(true).len() < p.steps.len() && p.steps.iter().enumerate().all(certain)
}

/// A short order that is complete as it is, such as "scroll down" or "next tab",
/// so nobody has to wait for more words. What closes something is none.
pub fn is_quick(request: &str) -> bool {
    let p = plan(request, &[]);
    let harmless = |s: &Instant| match s {
        Instant::Tab(keys, _) => *keys != "ctrl+w",
        Instant::Window(place, _) => !matches!(place, Place::Close),
        Instant::Shortcut(keys, _) => !matches!(keys.as_str(), "ctrl+w" | "alt+f4" | "ctrl+f4"),
        Instant::Scroll(..) | Instant::End(_) | Instant::Keys(..) | Instant::Volume(_) | Instant::Louder(_) | Instant::Mute(_) | Instant::Play(_) | Instant::FullScreen(_) | Instant::Wipe => true,
        _ => false,
    };
    p.rest.is_empty() && matches!(&p.steps[..], [s] if harmless(s))
}

/// Words people put before a request without changing its meaning.
const LEAD: &[&str] = &[
    "please", "can you", "could you", "would you", "will you", "i want you to", "i want to", "i need you to", "i need to",
    "i would like to", "i'd like to", "i would like you to", "i'd like you to", "go ahead and", "hey", "hi", "hello", "autumn", "wingman",
    "just", "uh", "um", "umm", "hmm", "okay", "ok", "so", "now", "and", "then", "well", "yes", "yeah", "alright", "all right",
    "actually", "also", "first", "let's", "quickly",
];
/// More of them, which are only noise in front of an order.
const NOISE: &[&str] = &[
    "bro", "yo", "man", "dude", "buddy", "like", "oh", "yep", "yup", "kindly", "maybe", "perhaps", "basically", "again", "after that", "afterwards", "real quick", "i think", "i guess",
    "you know", "go ahead", "you can", "you should", "you could", "can we", "could we",
    "let's do some work", "let's do some", "let's do", "let us", "i told you to", "i said", "i asked you to", "i'm telling you to", "i am telling you to", "i'm asking you to", "i want",
    "do me a favor and", "is it possible to", "are you able to", "try to", "help me to", "help me",
    "once again", "one more time", "my friend", "finally", "lastly", "quickly", "please can you", "why don't you", "for me", "i just want you to", "i just want to", "i also want you to",
    "i also want to", "would you mind",
];
/// The same, but only if an order follows directly. "They open up a browser" was
/// once "hey, open up a browser", and "next" could begin "next tab".
const MISHEARD: &[&str] = &["they", "there", "then you", "no", "nope", "no no", "next", "right", "wait", "look", "listen", "see", "and you", "you", "to", "good", "great", "nice", "perfect",
    "cool", "thanks", "thank you", "sorry", "oops", "wrong", "that's wrong", "that is wrong", "that was wrong", "no that's wrong", "not like that"];
const TAIL: &[&str] = &[
    "please", "for me", "right now", "now", "thanks", "thank you", "quickly", "again", "man", "bro", "dude", "buddy", "okay", "ok", "real quick", "you know", "would you", "will you",
    "can you", "if you can", "if possible", "if you could", "as well", "too", "also", "then", "autumn",
    "wingman", "like", "yeah", "actually", "immediately", "i think", "i guess", "first", "fast", "so", "and", "for us", "once more", "one more time", "real fast", "instead",
];
/// These can stand after any words that were given to be searched or written.
const POLITE: &[&str] = &["please", "for me", "thanks", "thank you", "bro", "for me please", "autumn", "right now"];
/// They mean nothing anywhere.
const SOUNDS: &[&str] = &["uh", "um", "umm", "uhm", "uhh", "hmm", "hm", "mm", "mhm", "er", "erm", "ah", "eh"];
/// Said twice, these were only meant once.
const TWICE: &[&str] = &[
    "open", "go", "close", "scroll", "search", "click", "play", "type", "write", "can", "could", "you", "i", "want", "to", "the", "a", "an", "my", "our", "for", "in", "on", "of", "up",
    "down", "new", "tab", "it", "and", "then", "please", "switch", "turn", "make", "set", "show",
    "start", "stop", "back", "let's", "is", "that", "this", "with", "at", "draw", "select", "press", "hit", "minimize", "maximize", "first", "second", "third", "video", "browser", "do",
    "me", "next", "another", "tell", "take",
];
/// Before a name, also as they are misheard: "open up our browser".
const ARTICLES: &[&str] = &["the", "a", "an", "my", "me", "our", "of", "up", "us", "your", "both"];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Verb { Open, Start, Run, Go, Switch }
use Verb::*;

const VERBS: &[(Verb, &[&str])] = &[
    (Open, &["open up", "open", "bring up", "pull up", "opened up", "open also"]),
    (Start, &["launch", "start up", "start", "fire up"]),
    // Also said about code and tests, so only an app's exact name may follow.
    (Run, &["run"]),
    (Switch, &["switch to", "switch over to", "switch back to", "go back to", "bring back"]),
    // Often said about something inside the current program.
    (Go, &["go to", "goto", "go on to", "go on", "go into", "go over to", "take me to", "bring me to", "navigate to", "visit", "browse to", "head to", "head over to", "jump to", "move to", "get me to"]),
];
/// Whoever says one of these first wants something to be done, and nearly
/// everything here can be done at once.
const ORDERS: &[&str] = &[
    "open", "launch", "start", "run", "bring", "pull", "fire", "go", "goto", "switch", "navigate", "visit", "browse", "head", "take", "search", "google", "look", "find", "close", "shut",
    "exit", "quit", "scroll", "page", "zoom", "minimize", "minimise", "maximize", "maximise", "restore",
    "snap", "move", "put", "full", "fullscreen", "make", "enter", "leave", "undo", "redo", "copy", "paste", "cut", "select", "click", "tap", "choose", "pick", "press", "hit", "push",
    "type", "write", "play", "pause", "resume", "stop", "continue", "skip", "mute", "unmute", "turn", "set",
    "increase", "decrease", "raise", "lower", "reload", "refresh", "reopen", "show", "hide", "draw", "sketch", "clear", "clean", "wipe", "erase", "remove", "capture", "save", "remind",
    "watch", "double", "jump", "bring", "keep", "get", "do",
];
/// The same for what takes some thinking.
const OTHERS: &[&str] = &[
    "delete", "send", "buy", "order", "email", "mail", "call", "message", "download", "upload", "install", "uninstall", "create", "add", "compare", "tell", "give", "summarize", "summarise",
    "explain", "translate", "check", "book", "fill", "rename", "change", "edit", "fix", "help", "say", "sign", "log",
    "submit", "reply", "share", "post", "record", "schedule", "calculate", "count", "describe", "read", "paint", "sort", "wait", "pay", "listen", "ask", "let", "don't", "cancel", "colour",
    "color", "print", "bookmark", "subscribe", "like",
];
/// What comes after them takes back what was said before.
const CORRECTS: &[&str] = &["no", "nope", "sorry", "i mean", "i meant", "wait", "actually", "rather", "or", "not", "but", "never mind", "nevermind", "scratch that", "cancel that", "forget it"];
/// The order of things is another one than the order of the words.
const HEDGES: &[&str] = &["but", "except", "unless", "before", "until", "if", "when", "whenever", "while", "without", "not", "don't", "never", "once", "every", "each", "tomorrow", "later"];
/// Names that many programs use for a part of their own. In the middle of a
/// request, only somebody who sees the screen can tell which one is meant.
const COMMON: &[&str] = &["settings", "mail", "calendar", "photos", "files", "home", "downloads", "documents", "desktop", "pictures", "music", "videos"];
/// "Go to" these is even more often about a part of the program in front.
const INSIDE: &[&str] = &["messages", "notes", "contacts", "people", "store", "camera", "clock", "news", "games", "search", "help", "tools", "terminal", "chat", "chats", "history",
    "profile", "library", "account", "news feed", "code", "console", "home page", "homepage", "page", "menu", "options"];
const ORDINALS: &[&[&str]] = &[&["first", "1st"], &["second", "2nd"], &["third", "3rd"], &["fourth", "4th", "forth"], &["fifth", "5th"], &["sixth", "6th"], &["seventh", "7th"],
    &["eighth", "8th"], &["ninth", "9th"], &["tenth", "10th"]];
/// What can be seen on a page or in a list, to be opened or played.
const THINGS: &[&str] = &[
    "video", "videos", "link", "links", "result", "results", "one", "ones", "item", "items", "song", "songs", "picture", "image", "email", "emails", "message", "post", "posts", "article",
    "articles", "story", "product", "products", "playlist", "short", "shorts", "channel", "movie", "episode", "button", "title",
    "thumbnail", "option", "row", "file", "photo", "clip", "headline", "suggestion", "answer", "track", "album",
];
/// The pages of the Windows settings, and what people call them.
const PAGES: &[(&str, &str, &[&str])] = &[
    ("Bluetooth", "ms-settings:bluetooth", &["bluetooth", "blue tooth"]),
    ("Wi-Fi", "ms-settings:network-wifi", &["wifi", "wi-fi", "wi fi", "wireless", "why fi", "why five", "y five", "y fi", "wife i"]),
    ("network", "ms-settings:network", &["network", "internet", "network and internet"]),
    ("display", "ms-settings:display", &["display", "screen", "monitor", "brightness", "resolution", "displays"]),
    ("sound", "ms-settings:sound", &["sound", "audio", "volume", "speaker", "microphone", "sounds"]),
    ("notification", "ms-settings:notifications", &["notification", "notifications"]),
    ("battery", "ms-settings:batterysaver", &["battery", "power and battery"]),
    ("power", "ms-settings:powersleep", &["power", "sleep", "power and sleep"]),
    ("storage", "ms-settings:storagesense", &["storage", "disk"]),
    ("background", "ms-settings:personalization-background", &["background", "wallpaper", "personalization", "personalisation"]),
    ("theme", "ms-settings:themes", &["theme", "themes"]),
    ("colour", "ms-settings:colors", &["color", "colors", "colour", "colours"]),
    ("taskbar", "ms-settings:taskbar", &["taskbar", "task bar"]),
    ("mouse", "ms-settings:mousetouchpad", &["mouse"]),
    ("touchpad", "ms-settings:devices-touchpad", &["touchpad", "touch pad"]),
    ("keyboard", "ms-settings:typing", &["keyboard", "typing"]),
    ("printer", "ms-settings:printers", &["printer", "printers"]),
    ("update", "ms-settings:windowsupdate", &["update", "updates", "windows update"]),
    ("apps", "ms-settings:appsfeatures", &["app", "apps", "installed apps"]),
    ("language", "ms-settings:regionlanguage", &["language", "languages"]),
    ("date and time", "ms-settings:dateandtime", &["date", "time", "date and time"]),
    ("privacy", "ms-settings:privacy", &["privacy"]),
    ("startup", "ms-settings:startupapps", &["startup", "startup apps"]),
];

pub fn encode(q: &str) -> String {
    q.bytes()
        .map(|b| match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' => (b as char).to_string(),
            b' ' => "+".into(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn ending(name: &str) -> bool {
    matches!(name, "com" | "org" | "net" | "io" | "dev" | "ai" | "app" | "co" | "uk" | "in" | "edu" | "gov" | "tv" | "me" | "ca" | "us" | "de" | "fr" | "au" | "info" | "gg" | "xyz")
}

fn domain(s: &str) -> Option<String> {
    let (scheme, rest) = match s.split_once("://") {
        Some((sch @ ("http" | "https"), r)) => (sch, r),
        Some(_) => return None,
        None => ("https", s),
    };
    let host = rest.split('/').next()?;
    let tld = host.rsplit('.').next()?.to_lowercase();
    let ok = host.contains('.')
        && !s.contains(char::is_whitespace)
        && !host.starts_with('.')
        && host.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
        && ending(&tld);
    ok.then(|| format!("{scheme}://{}{}", host.to_lowercase(), &rest[host.len()..]))
}

fn mark(c: char) -> bool {
    matches!(c, ' ' | ',' | '.' | '!' | '?' | ';' | ':')
}

pub fn without_lead(mut s: &str) -> &str {
    let lead = |s: &str| LEAD.iter().filter_map(|w| s.strip_prefix(w)).filter(|r| r.is_empty() || r.starts_with(mark)).map(str::len).min();
    while let Some(left) = lead(s) {
        s = s[s.len() - left..].trim_start_matches(mark);
    }
    s
}

/// Two parts of a sentence. The second was heard as a sentence of its own, so it
/// begins with a capital letter, which only names keep.
pub fn join(first: &str, rest: &str) -> String {
    const COMMON: &str = " a an the my your his her our their this that these those it him them me you we they in on at to for from of with about by into over under after before \
        and or but then one two three four five six seven eight nine ten eleven twelve fifteen twenty thirty forty fifty sixty half tomorrow today tonight next last every all some any \
        no not is are was were will can could would should do does how what when where who why which if because so as than up down between without please ";
    let first = first.trim_end().trim_end_matches(['.', '\u{2026}']);
    let word = rest.split(|c: char| !c.is_alphanumeric()).next().unwrap_or_default().to_lowercase();
    let rest = if !word.is_empty() && rest.is_char_boundary(word.len()) && COMMON.contains(&format!(" {word} ")) { word.clone() + &rest[word.len()..] } else { rest.to_string() };
    format!("{first} {rest}").trim().to_string()
}

/// Spoken words, with one put right that is known to be misheard: "draw a hut"
/// often arrives as "draw a HUD". `drawing` is true if the talk is already about
/// a drawing, as in "make the hut red" or the answer to "What should I draw?"
pub fn as_heard(text: &str, drawing: bool) -> String {
    // Then it is about a real HUD, or about something else of that name.
    const ANYWHERE: &[&str] = &["game", "games", "display", "heads", "cockpit", "unity"];
    const EARLIER: &[&str] = &["search", "google", "letter", "mail", "email"];
    const JUST_BEFORE: &[&str] = &["to", "for", "from", "of", "with", "at", "by", "about", "write", "type"];
    let lower = text.to_ascii_lowercase();
    let words: Vec<&str> = lower.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let mut out = text.to_string();
    let (mut about, mut other) = (drawing, words.iter().any(|w| ANYWHERE.contains(w)));
    let mut last = "";
    for w in words {
        about |= w == "draw";
        other |= EARLIER.contains(&w);
        if w == "hud" && about && !other && !JUST_BEFORE.contains(&last) {
            let at = w.as_ptr() as usize - lower.as_ptr() as usize;
            out.replace_range(at..at + 3, "hut");
        }
        last = w;
    }
    out
}

/// True if a request has been introduced, but nothing has been asked for yet.
pub fn only_lead(text: &str) -> bool {
    without_lead(&text.to_lowercase()).trim_matches(mark).is_empty() && !more(text)
}

/// "Scroll down", and then only "a little more" or "again".
pub fn more(text: &str) -> bool {
    let w = words(text);
    let few: Vec<&str> = w.iter().map(|w| w.low.as_str()).filter(|w| !matches!(*w, "okay" | "ok" | "yeah" | "yes" | "please" | "bro" | "man" | "and" | "now" | "just" | "can" | "you" | "a"
    | "little" | "bit" | "some" | "even" | "then")).collect();
    matches!(few.join(" ").as_str(), "more" | "again" | "once more" | "once again" | "one more time" | "do it again" | "do that again" | "keep going" | "go on" | "continue" | "further"
    | "same again" | "repeat" | "repeat that" | "one more" | "still more" | "do more" | "more more")
}

/// True while the sentence could still turn out to open something.
pub fn may_open(text: &str) -> bool {
    let all = words(text);
    let w = &all[lead(&all)..];
    let l = line(w);
    VERBS.iter().filter(|(v, _)| matches!(v, Open | Start | Run)).any(|(_, all)| all.iter().any(|v| v.starts_with(&l)) || behind(w, all).is_some())
}

// ---- Words ----

/// A word as it was said, without the marks around it.
#[derive(Debug, Clone)]
struct Word {
    low: String,
    said: String,
    /// A mark after it, where a part of the sentence may end.
    stop: Option<char>,
    /// Where it begins in the request.
    at: usize,
}

/// The words that count: without sounds, and without what was only said twice.
fn words(text: &str) -> Vec<Word> {
    let mut all: Vec<Word> = Vec::new();
    for part in text.split_whitespace() {
        let at = part.as_ptr() as usize - text.as_ptr() as usize;
        let edge = |c: char| matches!(c, ',' | '.' | '!' | '?' | ';' | ':' | '"' | '\u{201C}' | '\u{201D}' | '(' | ')' | '\u{2026}' | '\u{2013}' | '\u{2014}' | '-');
        // "C:\" and "https://" have marks of their own.
        let word = part.trim_start_matches(|c| edge(c) && c != '.').trim_end_matches(edge);
        let end = part.trim_end_matches(['"', '\u{201D}', ')']).chars().next_back().filter(|c| edge(*c)).map(|c| if matches!(c, '\u{2013}' | '\u{2014}' | '-') { ',' } else { c });
        let low = word.to_lowercase().replace('\u{2019}', "'");
        if low.is_empty() || SOUNDS.contains(&low.as_str()) {
            // "Open up a, uh, Chrome": the marks around it mean nothing either.
            if let Some(last) = all.last_mut() {
                last.stop = last.stop.or(end);
            }
            continue;
        }
        all.push(Word { low, said: word.to_string(), stop: end, at });
    }
    for w in &mut all {
        // Nobody ends a sentence with "a".
        if ARTICLES.contains(&w.low.as_str()) && !matches!(w.low.as_str(), "up" | "me" | "us") || matches!(w.low.as_str(), "to" | "for" | "in" | "on" | "with" | "and" | "open" | "and then") {
            w.stop = None;
        }
    }
    for i in 0..all.len() {
        let near = |i: Option<usize>, any: &[&str]| i.and_then(|i| all.get(i)).is_some_and(|w| any.contains(&w.low.as_str()));
        let meant = match all[i].low.as_str() {
            "stroll" | "scrawl" | "crawl" | "scrolled" | "school" | "troll" | "strolled" if near(Some(i + 1), &["down", "up"]) => "scroll",
            "tap" | "tape" if near(i.checked_sub(1), &["new", "another", "this", "next", "previous", "last", "close", "second", "third", "current", "one", "other"]) => "tab",
            "taps" | "tapes" if near(i.checked_sub(1), &["new", "two", "three", "four", "five", "more", "2", "3", "4", "5"]) => "tabs",
            _ => continue,
        };
        all[i].low = meant.into();
    }
    // "Open up you too"
    if let Some(i) = (2..all.len()).find(|&i| all[i].low == "too" && all[i - 1].low == "you" && matches!(all[i - 2].low.as_str(), "open" | "up")) {
        let stop = all.remove(i).stop;
        (all[i - 1].low, all[i - 1].said, all[i - 1].stop) = ("youtube".into(), "YouTube".into(), stop);
    }
    once(&mut all);
    addresses(&mut all);
    all
}

/// "Go go back", and "can you can you open".
fn once(all: &mut Vec<Word>) {
    for n in [3, 2, 1] {
        let mut i = 0;
        while i + 2 * n <= all.len() {
            let same = (0..n).all(|k| all[i + k].low == all[i + n + k].low && TWICE.contains(&all[i + k].low.as_str()));
            if same {
                all.drain(i..i + n);
            } else {
                i += 1;
            }
        }
    }
}

/// "Facebook dot com" is an address.
fn addresses(all: &mut Vec<Word>) {
    let mut i = all.len();
    while i > 2 {
        i -= 1;
        let last = all[i].low.rsplit('.').next().unwrap_or_default();
        if all[i - 1].low == "dot" && ending(last) {
            let (tail, _) = (all.remove(i), all.remove(i - 1));
            let head = &mut all[i - 2];
            (head.low, head.said, head.stop) = (format!("{}.{}", head.low, tail.low), format!("{}.{}", head.said, tail.said), tail.stop);
            i = (i - 1).max(2);
        }
    }
    // "Github dot com slash rust-lang"
    while let Some(i) = (1..all.len().saturating_sub(1)).find(|&i| all[i].low == "slash" && all[i - 1].low.contains('.')) {
        let (tail, _) = (all.remove(i + 1), all.remove(i));
        let head = &mut all[i - 1];
        (head.low, head.said, head.stop) = (format!("{}/{}", head.low, tail.low), format!("{}/{}", head.said, tail.said), tail.stop);
    }
}

fn line(w: &[Word]) -> String {
    w.iter().map(|w| w.low.as_str()).collect::<Vec<_>>().join(" ")
}

/// The words as they were said, with the marks between them.
fn said(w: &[Word]) -> String {
    let mut out = String::new();
    for (i, w) in w.iter().enumerate() {
        if i > 0 {
            out.push(' ');
        }
        out += &w.said;
        out.extend(w.stop);
    }
    out.trim_end_matches([',', '.', ';', ':', '?', '!']).to_string()
}

fn begins(w: &[Word], phrase: &str) -> bool {
    let mut n = 0;
    phrase.split(' ').all(|p| {
        n += 1;
        w.get(n - 1).is_some_and(|w| w.low == p)
    })
}

fn long(phrase: &str) -> usize {
    phrase.split(' ').count()
}

/// The words behind one of these, if it stands at the beginning.
fn behind<'a>(w: &'a [Word], phrases: &[&str]) -> Option<&'a [Word]> {
    phrases.iter().filter(|p| begins(w, p)).map(|p| &w[long(p)..]).min_by_key(|r| r.len())
}

/// The words ahead of one of these, if it stands at the end.
fn ahead<'a>(w: &'a [Word], phrases: &[&str]) -> Option<&'a [Word]> {
    phrases.iter().filter(|p| w.len() >= long(p) && begins(&w[w.len() - long(p)..], p)).map(|p| &w[..w.len() - long(p)]).min_by_key(|r| r.len())
}

fn is(w: Option<&Word>, any: &[&str]) -> bool {
    w.is_some_and(|w| any.contains(&w.low.as_str()))
}

/// "Google cheap flights" is an order, and "Google, Facebook" are two names.
fn googles(w: &[Word]) -> bool {
    is(w.first(), &["google"]) && w[0].stop.is_none() && w.len() > 1 && !is(w.get(1), &["and", "then", "&"])
}

fn order(w: &[Word]) -> bool {
    // "Open Chrome and Paint" ends with an app.
    if w.len() == 1 && w[0].low == "paint" { false } else if is(w.first(), &["google"]) { googles(w) } else { is(w.first(), ORDERS) || is(w.first(), OTHERS) || begins(w, "right click") }
}

/// The first word of a question.
fn asks(w: &[Word]) -> bool {
    is(w.first(), &["what", "what's", "how", "how's", "who", "who's", "when", "where", "where's", "why", "which", "is", "are", "do", "does", "did", "can", "could", "will", "would", "should", "i"])
}

/// How many words stand before the order itself.
fn lead(w: &[Word]) -> usize {
    let mut i = 0;
    loop {
        let rest = &w[i..];
        let known = LEAD.iter().chain(NOISE).filter(|p| begins(rest, p)).map(|p| long(p)).max();
        let misheard = || MISHEARD.iter().filter(|p| begins(rest, p) && order(&rest[long(p)..]) && !begins(rest, "right click")).map(|p| long(p)).max();
        match known.or_else(misheard) {
            Some(n) => i += n,
            None => return i,
        }
    }
}

fn without_articles(mut w: &[Word]) -> &[Word] {
    while w.len() > 1 && is(w.first(), ARTICLES) {
        w = &w[1..];
    }
    w
}

fn without_tail<'a>(mut w: &'a [Word], tail: &[&str]) -> &'a [Word] {
    while let Some(rest) = ahead(w, tail).filter(|r| !r.is_empty()) {
        w = rest;
    }
    w
}

/// A number at the beginning, and how many words it takes.
fn number(w: &[Word]) -> Option<(u32, usize)> {
    match w.first()?.low.as_str() {
        "a" | "an" => return Some((1, 1)),
        "couple" => return Some((2, 1 + usize::from(begins(&w[1..], "of")))),
        "few" => return Some((3, 1)),
        _ => {}
    }
    (1..=2).rev().filter(|n| w.len() >= *n).find_map(|n| Some((pc::as_number(&line(&w[..n]))?, n)))
}

fn ordinal(word: &str) -> Option<usize> {
    ORDINALS.iter().position(|all| all.contains(&word))
}

// ---- Clauses ----

/// Where something is wanted: a tab, a browser, or a site.
#[derive(Default, Clone)]
struct Where {
    at: Option<At>,
    browser: Option<App>,
    site: Option<&'static Site>,
}

impl Where {
    fn is_web(&self) -> bool {
        self.at.is_some() || self.browser.is_some()
    }
}

/// A step, and how certain it is while the user still speaks.
struct Found {
    what: Instant,
    /// A pause is enough to be certain, whatever else could follow.
    sure: bool,
    /// Nobody has to wait even for that.
    whole: bool,
    /// Its name is written as it was heard.
    exact: bool,
    /// Many programs have a part of that name.
    common: bool,
    /// Where the next clause begins, whether this one is over, and whether
    /// something in it says that it is not as simple as it looks.
    until: usize,
    over: bool,
    hedged: bool,
    /// What it was before the clause behind it said more about it.
    base: Option<Instant>,
}

impl Found {
    /// True if this harms nothing and has been understood without any doubt.
    fn is_clear(&self) -> bool {
        self.what.is_harmless() && self.exact && !self.common && !self.hedged
    }
}

impl From<Instant> for Found {
    fn from(what: Instant) -> Self {
        Self { what, sure: false, whole: false, exact: true, common: false, until: 0, over: false, hedged: false, base: None }
    }
}

fn one(what: Instant) -> Option<Vec<Found>> {
    Some(vec![what.into()])
}

fn page(what: What, place: &Where, at: At) -> Instant {
    Instant::page(what, place.at.unwrap_or(at), place.browser.clone())
}

struct Reader<'a> {
    apps: &'a [App],
    /// What goes on in the next clause: "open Chrome, Firefox and Paint".
    list: Option<Verb>,
    /// So many new tabs were ordered, and it may still be said what for.
    tabs: u32,
    place: Where,
    /// The site that the step before this opens, if it can be searched.
    last: Option<&'static Site>,
    /// It opens a folder, or a program to write in, or the settings.
    files: bool,
    editor: bool,
    settings: bool,
    /// It opens a program or a page that plays things itself.
    inside: bool,
    /// It was about a tab, or about the place of a window.
    tab: bool,
    placed: bool,
    /// What is done with one window after the other: "close Spotify and Discord".
    window: Option<Place>,
}

/// Where the next part of the sentence begins, if it can begin with word `k`.
fn joint(w: &[Word], k: usize) -> Option<usize> {
    let mut i = k;
    while is(w.get(i), &["and", "then", "&", "after", "afterwards", "also", "that"]) && (w[i].low != "after" || is(w.get(i + 1), &["that"])) && (w[i].low != "that" || (i > k && w[i - 1].low == "after")) {
        i += 1;
    }
    (i > k || w[k - 1].stop.is_some()).then_some(i)
}

/// "Open Brave go to YouTube": nothing stands between the two orders.
fn runs_on(w: &[Word], k: usize) -> bool {
    const AGAIN: &[&str] = &["go to", "search for", "open up", "click on", "scroll down", "scroll up", "can you open", "can you go", "can you search", "can you close", "i want you to"];
    let place = || tab(&w[k..]).is_some_and(|(_, n)| is(w.get(k), &["in"]) && order(&w[k + n..]));
    // "Three tabs, one for Google one for YouTube"
    let item = || is(w.get(k), &["one", "another"]) && is(w.get(k + 1), &["for", "with", "is", "should"]) && w[..k].iter().any(|w| matches!(w.low.as_str(), "tab" | "tabs"));
    AGAIN.iter().any(|a| begins(&w[k..], a)) || place() || item()
}

/// "In another tab": which one that is, and how many words it takes.
fn tab(w: &[Word]) -> Option<(At, usize)> {
    const KIND: &[&str] = &["the", "a", "an", "my", "our", "one", "another", "other", "new", "separate", "different", "first", "second", "third", "fourth", "fifth", "next", "same", "this",
        "current", "fresh", "private", "incognito", "browser", "own", "its", "that", "single"];
    let from = usize::from(is(w.first(), &["in", "into", "on", "as", "inside"]));
    let n = w[from..].iter().take_while(|w| KIND.contains(&w.low.as_str())).count();
    let kinds = &w[from..from + n];
    let at = match w.get(from + n)?.low.as_str() {
        _ if n == 0 => return None,
        "tab" | "tabs" | "window" | "mode" if kinds.iter().any(|w| matches!(w.low.as_str(), "private" | "incognito")) => At::Private,
        "tab" | "tabs" | "window" if kinds.iter().any(|w| matches!(w.low.as_str(), "same" | "this" | "current" | "that")) => At::Here,
        "tab" | "tabs" => At::Tab,
        "window" => At::Window,
        _ => return None,
    };
    Some((at, from + n + 1))
}

impl Reader<'_> {
    /// Read the next order. Returns it with the first word behind it, and
    /// whether that part of the sentence is complete.
    fn next(&mut self, w: &[Word], from: usize) -> Option<(Vec<Found>, usize, bool)> {
        let free = free(&w[from..]);
        // "Click on search and type cats": only a name can stand in between.
        let clicks = behind(&w[from..], &["click", "tap", "double click", "right click", "press", "select all", "select everything"]).is_some();
        for k in from + 1..=w.len() {
            let after = if k == w.len() { Some(k) } else { joint(w, k) };
            let runs = after.is_none() && !free && runs_on(w, k);
            let Some(after) = after.or_else(|| (runs || self.leads_on(w, from, k)).then_some(k)) else { continue };
            // "Movies and TV" is one name.
            if k < w.len() && self.is_name(w, k) {
                continue;
            }
            if free && k < w.len() && self.is_text(&w[from..k], &w[after..]) {
                return None;
            }
            // What is searched or written may have such words in it.
            let next = || is(w.get(after), &["copy", "cut"]) || (after + 1 < w.len() && is(w.get(after), &["type", "write", "click", "search", "press", "scroll", "hit"]));
            if free && k < w.len() && !self.goes_on(&w[after..]) && !(clicks && next()) {
                continue;
            }
            let kept = (self.list, self.tabs, self.place.clone());
            if let Some(found) = self.clause(&w[from..k]) {
                return Some((found, after, k < w.len() || matches!(w[k - 1].stop, Some(',' | ';')) || after > k));
            }
            (self.list, self.tabs, self.place) = kept;
        }
        None
    }

    /// True if nobody can tell what is still to be typed or searched, and what is
    /// an order: "type I will finish it today and close the tab", "search for how
    /// to save a file and close the window", "type hello, no, hi".
    fn is_text(&self, said: &[Word], next: &[Word]) -> bool {
        const TAKEN_BACK: &[&str] = &["no", "sorry", "i mean", "i meant", "wait", "scratch that"];
        if said.last().is_some_and(|w| w.stop == Some(',')) && TAKEN_BACK.iter().any(|t| begins(next, t)) {
            return true;
        }
        let said = &said[lead(said)..];
        let types = behind(said, &["type", "write"]).is_some_and(|t| t.len() > 2);
        let how = said.windows(2).any(|w| w[0].low == "how" && w[1].low == "to");
        let next = &next[lead(next)..];
        let about_it = is(next.first(), &["press", "hit", "click", "tap", "send", "submit"]) || next.iter().take(4).any(|w| ordinal(&w.low).is_some());
        (types || how) && !about_it && self.goes_on(next)
    }

    /// "Open Paint to draw a hut."
    fn leads_on(&self, w: &[Word], from: usize, k: usize) -> bool {
        let opens = || VERBS.iter().any(|(_, v)| behind(&w[from..k], v).is_some_and(|name| apps::exact(self.apps, &line(without_articles(name))).is_some() || sites::named(&line(without_articles(name))).is_some()));
        (is(w.get(k), &["to"]) && order(&w[k + 1..]) || is(w.get(k), &["so"])) && !matches!(w[k - 1].low.as_str(), "pane" | "panes" | "go") && opens()
    }

    /// True if the "and" in the middle belongs to a name.
    fn is_name(&self, w: &[Word], k: usize) -> bool {
        // "One hour and thirty minutes"
        if is(w.get(k), &["and"]) && is(w.get(k - 1), HOURS) && (span(&w[k + 1..]).is_some() || begins(&w[k + 1..], "a half")) {
            return true;
        }
        const PAIRS: &[(&str, &str)] = &[("copy", "paste"), ("cut", "paste"), ("drag", "drop"), ("pick", "choose"), ("wait", "see"), ("stop", "go")];
        let Some(next) = w.get(k + 1).filter(|_| matches!(w[k].low.as_str(), "and" | "&")) else { return false };
        let last = w[k - 1].low.as_str();
        let whole = format!("{last} and {}", next.low);
        let of_app = |a: &App| a.name.contains(['&', ' ']) && a.name.to_lowercase().replace('&', "and").contains(&whole);
        PAIRS.contains(&(last, next.low.as_str())) || PAGES.iter().any(|p| p.2.contains(&whole.as_str())) || self.apps.iter().any(of_app)
    }

    /// True if an order follows a free text, and not only another word of it.
    fn goes_on(&self, w: &[Word]) -> bool {
        const ITS: &[&str] = &["the", "a", "an", "it", "me", "my", "them", "this", "that", "one", "to", "on", "for", "up", "down", "all", "first", "in", "back"];
        let w = &w[lead(w)..];
        if w.is_empty() || (order(w) && is(w.get(1), ITS)) {
            return true;
        }
        let mut other = Reader { apps: self.apps, list: None, tabs: 0, place: Where::default(), last: None, files: false, editor: false, settings: false, inside: false, tab: false, placed: false, window: None };
        order(w) && w.len() > 1 && !free(w) && (1..=w.len()).any(|k| (k == w.len() || joint(w, k).is_some()) && other.clause(&w[..k]).is_some())
    }

    /// What this part of the sentence asks for, or None if that is not certain.
    fn clause(&mut self, w: &[Word]) -> Option<Vec<Found>> {
        let w = &w[lead(w)..];
        let (place, w) = self.place_before(w);
        let w = &w[lead(w)..];
        if w.is_empty() {
            // "In a new tab, open YouTube."
            self.place = if place.is_web() || place.site.is_some() { place } else { return Some(Vec::new()) };
            return Some(Vec::new());
        }
        let (polite, w) = (without_tail(w, POLITE), without_tail(w, TAIL));
        let place = Where { at: place.at.or(self.place.at.take()), browser: place.browser.or(self.place.browser.take()), site: place.site.or(self.place.site.take()) };
        // "I'm talking about the Edge browser."
        if let Some(name) = behind(w, &["i'm talking about", "i am talking about", "i was talking about", "i mean", "i meant", "not that one"]) {
            let app = apps::kind(&line(name)).and_then(|_| apps::heard(self.apps, &line(without_articles(name))))?;
            return one(Instant::Launch(app.0.clone()));
        }
        // "Chrome to the left and Firefox to the right"
        if self.placed && !order(w) {
            let put = Word { low: "put".into(), said: "put".into(), stop: None, at: w[0].at };
            return self.windows(&[&[put], w].concat());
        }
        if let Some(how) = self.window.filter(|_| !order(w)) {
            let app = apps::exact(self.apps, &line(without_articles(w))).cloned();
            return app.and_then(|a| one(Instant::Window(how, Whose::App(a.name))));
        }
        // "Go to the first tab and close it"
        if self.tab {
            match line(w).as_str() {
                "close it" | "close that" | "close that one" => return one(Instant::Tab("ctrl+w", 1)),
                "open a new one" | "open another one" | "open new one" | "open another" => return one(Instant::page(What::Blank, At::Tab, None)),
                _ => {}
            }
        }
        // "YouTube search how to cook rice"
        let site = (1..w.len().min(4)).find(|&n| w[n].low == "search" && n + 1 < w.len()).filter(|_| !order(w)).and_then(|n| Some((sites::named(&line(&w[..n])).filter(|s| s.is_searched())?, n)));
        if let Some((s, n)) = site {
            return self.searches(&polite[n..], &Where { site: Some(s), ..place });
        }
        // "In colour, please" and "make the roof blue"
        if !place.is_web() && Dyes::hear(&said(polite)).is_some() {
            return one(Instant::Dye(said(polite)));
        }
        if !place.is_web() && stencils::erased(&said(polite)).is_some() {
            return one(Instant::Erase(said(polite)));
        }
        if !self.goes_with_list(w) && !order(w) && !place.is_web() {
            let new = is(w.first(), &["new", "another"]).then(|| self.new_tabs(Open, w, false, &place));
            return self.simple(w).or_else(|| new.flatten());
        }
        self.simple(w)
            .or_else(|| self.searches(polite, &place))
            .or_else(|| self.writes(polite))
            .or_else(|| self.picks(polite, &place))
            .or_else(|| self.windows(w))
            .or_else(|| self.opens(w, place))
    }

    fn goes_with_list(&self, w: &[Word]) -> bool {
        !order(w) && (self.list.is_some() || self.tabs > 0)
    }

    /// "In Chrome search for a game" and "In another tab open YouTube".
    fn place_before<'a>(&self, mut w: &'a [Word]) -> (Where, &'a [Word]) {
        let mut place = Where::default();
        loop {
            let listed = |rest: &[Word]| self.list.is_some() && sites::named(&line(without_articles(rest))).is_some();
            let ready = |rest: &[Word]| rest.is_empty() || order(&rest[lead(rest)..]) || is(rest.first(), &["in", "on"]) || listed(rest);
            // "The new tab search for Yahoo" had an "in" before it.
            if is(w.first(), &["in", "into", "on", "the"]) && let Some((at, n)) = tab(w).filter(|(_, n)| ready(&w[*n..])) {
                (place.at, w) = (Some(at), &w[n..]);
                continue;
            }
            let named = is(w.first(), &["in", "on", "using", "with", "from"]).then(|| (2..=5.min(w.len())).rev().find_map(|n| Some((self.at_name(&w[1..n]).filter(|_| ready(&w[n..]))?, n)))).flatten();
            let Some((found, n)) = named else { return (place, w) };
            (place.browser, place.site, w) = (place.browser.or(found.browser), place.site.or(found.site), &w[n..]);
        }
    }

    /// The same at the end: "in a new tab in Brave", "on YouTube".
    fn place_after<'a>(&self, mut w: &'a [Word], place: &mut Where) -> &'a [Word] {
        loop {
            let from = (1..w.len()).rev().take(7).find(|&i| is(w.get(i), &["in", "into", "on", "using", "with", "from", "at", "through", "as", "inside"]));
            let Some(i) = from else { return w };
            if let Some((at, _)) = tab(&w[i..]).filter(|(_, n)| i + n == w.len()) {
                (place.at, w) = (Some(at), &w[..i]);
            } else if let Some(found) = self.at_name(&w[i + 1..]).filter(|f| w[i].low != "from" || f.site.is_some()) {
                (place.browser, place.site, w) = (place.browser.take().or(found.browser), place.site.or(found.site), &w[..i]);
            } else {
                return w;
            }
        }
    }

    /// A browser or a site by its name. Here the name must be clear, because
    /// "in Toronto" is also a place.
    fn at_name(&self, w: &[Word]) -> Option<Where> {
        let name = line(without_articles(w));
        if matches!(name.as_str(), "browser" | "web browser" | "internet" | "web") {
            return Some(Where::default()); // any will do
        }
        let browser = apps::browser(self.apps, &name).cloned();
        // "In booking" and "on zoom" may mean anything, but "booking dot com" does not.
        let site = sites::named(&name).filter(|s| browser.is_none() && (name.contains('.') || !matches!(s.name(), "X" | "Booking" | "Zoom" | "Indeed")));
        (browser.is_some() || site.is_some()).then_some(Where { at: None, browser, site })
    }

    // ---- What needs no name ----

    fn simple(&self, w: &[Word]) -> Option<Vec<Found>> {
        // "Close that browser" and "close the browser" are the same.
        let few: Vec<&str> = w.iter().map(|w| w.low.as_str()).filter(|w| !matches!(*w, "the" | "a" | "an" | "this" | "that" | "my" | "our" | "current" | "of")).collect();
        let l = few.join(" ");
        let key = |k: &str| one(Instant::Shortcut(k.into(), 1));
        let tab = |k| one(Instant::Tab(k, 1));
        match l.as_str() {
            "full volume" | "maximum volume" | "max volume" | "volume to maximum" | "volume to max" | "set volume to maximum" | "set volume to max" | "turn volume to max"
            | "turn volume all way up" => return one(Instant::Volume(100)),
            "mute" | "mute sound" | "turn sound off" | "turn off sound" | "mute it" | "mute volume" | "mute pc" | "mute computer" | "mute video" | "mute music" => return one(Instant::Mute(true)),
            "unmute" | "unmute sound" | "turn sound on" | "turn on sound" | "unmute it" | "turn sound back on" | "unmute volume" | "unmute video" => return one(Instant::Mute(false)),
            "turn off music" | "turn music off" | "stop playing video" | "pause" | "pause it" | "pause music" | "pause song" | "pause video" | "pause movie" | "stop music" | "stop song" | "stop video" | "stop playing" | "stop playing music"
            | "pause youtube" | "pause youtube video" | "stop youtube video" | "pause playing" => return one(Instant::Play(false)),
            "play" | "play music" | "play some music" | "resume" | "resume music" | "resume video" | "resume it" | "resume song" | "continue playing" | "continue video" | "play video"
            | "unpause" | "play it" | "play song" | "continue music" => return one(Instant::Play(true)),
            "next song" | "next track" | "skip song" | "skip track" | "play next song" | "play next track" | "skip to next song" => return one(Instant::Keys("nexttrack", 1)),
            "previous song" | "previous track" | "play previous song" | "play previous track" | "last song" | "go back to previous song" => return one(Instant::Keys("prevtrack", 1)),
            "show desktop" | "go to desktop" | "show me desktop" | "minimize everything" | "minimize all windows" | "minimize all" | "hide all windows" | "minimise everything"
            | "minimise all windows" => return one(Instant::Keys("win+d", 1)),
            "switch window" | "switch windows" | "switch to other window" | "switch to previous window" | "switch to last window" | "go to other window" | "go to previous window"
            | "go back to previous window" | "go back to other window" | "go back to last window" => return one(Instant::Keys("alt+tab", 1)),
            "take screenshot" | "screenshot" | "take screen shot" | "make screenshot" | "capture screen" | "take picture screen" | "take screenshot screen"
            | "screen shot" => return one(Instant::Keys("win+printscreen", 1)),
            "copy" | "copy it" | "copy text" | "copy selection" | "copy selected text" => return key("ctrl+c"),
            "paste" | "paste it" | "paste it here" | "paste here" | "paste text" => return key("ctrl+v"),
            "cut" | "cut it" | "cut text" => return key("ctrl+x"),
            "undo" | "undo it" | "undo last change" | "undo change" | "undo last thing" | "undo last one" | "undo last step" | "undo last action" | "undo last edit" | "undo your last change"
            | "undo your last step" | "undo what you did" | "undo what you just did" | "take back" | "take it back" | "take last thing back" | "take last one back" | "revert it" | "revert last change" => return key("ctrl+z"),
            "redo" | "redo it" => return key("ctrl+y"),
            "select all" | "select everything" | "select all text" => return key("ctrl+a"),
            "save" | "save it" | "save file" | "save document" => return key("ctrl+s"),
            "zoom reset" | "reset zoom" | "zoom to normal" | "zoom to 100" | "zoom to 100 percent" | "normal zoom" | "zoom to hundred percent" => return key("ctrl+0"),
            "close tab" | "close out tab" => return tab("ctrl+w"),
            "reopen tab" | "reopen closed tab" | "reopen last tab" | "reopen last closed tab" | "open closed tab" | "open last closed tab" | "restore tab" | "restore closed tab"
            | "bring back tab" | "bring back closed tab" | "undo close tab" | "open tab again" => return tab("ctrl+shift+t"),
            "back" | "go back" | "go back page" | "go back one page" | "previous page" | "go to previous page" | "go back to previous page" | "take me back" | "go one page back"
            | "go back once" | "go back to last page" => return tab("alt+left"),
            "forward" | "go forward" | "go forward page" | "go forward one page" | "next page back" => return tab("alt+right"),
            "reload" | "refresh" | "reload page" | "refresh page" | "refresh it" | "reload it" | "reload tab" | "refresh tab" | "refresh website" | "reload website" | "refresh site"
            | "refresh browser" => return tab("f5"),
            "full screen" | "fullscreen" | "go full screen" | "go fullscreen" | "make it full screen" | "make it fullscreen" | "enter full screen" | "enter fullscreen" | "full screen mode"
            | "go to full screen" | "go to full screen mode" | "make video full screen" | "make video fullscreen" | "video full screen"
            | "full screen video" | "put it in full screen" | "put it on full screen" | "open it in full screen" | "open full screen" | "turn on full screen" | "make window full screen"
            | "make screen full screen" | "make it full" | "fullscreen video" | "play in full screen" | "play it in full screen"
            | "make full screen" | "do full screen" => return one(Instant::FullScreen(true)),
            "exit full screen" | "exit fullscreen" | "leave full screen" | "leave fullscreen" | "close full screen" | "get out full screen" | "go out full screen" | "exit full screen mode"
            | "stop full screen" | "turn off full screen" | "come out full screen" | "exit from full screen" => return one(Instant::FullScreen(false)),
            "clear screen" | "clean screen" | "wipe screen" | "erase screen" | "remove text" | "remove text from screen" | "remove writing" | "remove writing from screen" | "clear text"
            | "clear text from screen" | "erase text from screen" | "remove drawing" | "remove drawings" | "clear drawing"
            | "clear drawings" | "clean up screen" | "clear writing" | "erase writing" | "remove everything from screen" | "clear everything from screen" | "remove text on screen"
            | "clear text on screen" | "clear" | "clear it" | "wipe it" => return one(Instant::Wipe),
            "open incognito mode" | "open incognito" | "open private mode" | "open private browsing" | "incognito mode" | "private mode" | "go incognito" => return one(Instant::page(What::Blank, At::Private, None)),
            "next video" | "next page" | "go to next page" | "skip video" | "skip to next video" => return one(Instant::Pick("click next".into())),
            "skip ad" | "skip ads" | "skip it" | "skip" => return one(Instant::Pick("click skip".into())),
            _ => {}
        }
        self.scrolls(&l).or_else(|| zooms(&l)).or_else(|| tabs(&l)).or_else(|| volume(&l)).or_else(|| louder(&l)).or_else(|| timer(&line(w), w)).or_else(|| repeats(&l)).map(|i| vec![i.into()])
            .or_else(|| closes_tab(&l))
    }

    fn scrolls(&self, l: &str) -> Option<Instant> {
        use Direction::*;
        match l {
            "go to top" | "go to top page" | "go to very top" | "back to top" | "go back to top" | "go back up to top" | "go all way up" | "jump to top" | "top page"
            | "go up to top" => return Some(Instant::End(Up)),
            "go to bottom" | "go to bottom page" | "go to very bottom" | "go to end" | "go to end page" | "go all way down" | "jump to bottom" | "bottom page"
            | "go down to bottom" => return Some(Instant::End(Down)),
            "keep scrolling" | "scroll more" | "scroll" | "scroll page" | "go down page" => return Some(Instant::Scroll(Down, 5)),
            "scroll all way up" | "scroll all way to top" | "scroll all way back up" | "scroll back to top" => return Some(Instant::End(Up)),
            "scroll all way down" | "scroll all way to bottom" | "scroll all way to end" => return Some(Instant::End(Down)),
            _ => {}
        }
        // "Scroll the page down a little bit"
        let l = [(" page ", " "), (" website ", " "), (" down on page", " down"), (" up on page", " up"), (" screen ", " "), (" please", ""), ("more down", "down"),
            ("more up", "up")].iter().fold(l.to_string(), |l, (a, b)| l.replace(a, b));
        let l = l.trim_end_matches(" page").trim_end_matches(" website").trim_end_matches(" in").trim_end_matches(" on");
        let ways = [("scroll down", Down), ("scroll up", Up), ("page down", Down), ("page up", Up), ("go down", Down), ("go up", Up), ("scroll back up", Up), ("scroll back down", Down),
            ("move down", Down), ("move up", Up), ("scroll left", Left), ("scroll right", Right), ("scroll to right", Right), ("scroll to left", Left), ("keep scrolling down", Down),
            ("keep scrolling up", Up), ("scroll it down", Down), ("scroll it up", Up), ("scroll to", Down), ("scroll", Down)];
        let (more, way) = ways.iter().filter_map(|(p, d)| Some((l.strip_prefix(p).filter(|r| r.is_empty() || r.starts_with(' '))?.trim(), *d))).min_by_key(|(r, _)| r.len())?;
        let end = |d| Some(Instant::End(d));
        match more {
            "" | "more" | "again" | "further" | "some more" | "slowly" => Some(Instant::Scroll(way, 5)),
            "bit" | "little" | "little bit" | "slightly" | "tiny bit" | "small bit" | "just bit" | "just little bit" | "little more" | "little bit more" | "bit more"
            | "slightly more" => Some(Instant::Scroll(way, 2)),
            "lot" | "whole lot" | "much more" | "much" | "far" | "way more" | "lot more" | "fast" => Some(Instant::Scroll(way, 15)),
            "to top" | "to very top" | "all way to top" | "all way up" | "top" | "to beginning" | "to start" => end(Up),
            "to bottom" | "to very bottom" | "all way to bottom" | "all way down" | "bottom" | "to end" | "till end" | "until end" | "to end page" => end(Down),
            "all way" => end(way),
            n => {
                let n = n.trim_start_matches("by ").trim_end_matches(" more");
                let times = match n {
                    "twice" => 2,
                    "once" | "one" => 1,
                    n => pc::as_number(n.strip_suffix(" times").or_else(|| n.strip_suffix(" time")).or_else(|| n.strip_suffix(" pages")).or_else(|| n.strip_suffix(" page"))?)?,
                };
                (1..=20).contains(&times).then_some(Instant::Scroll(way, 5 * times as i32))
            }
        }
    }

    // ---- What is searched, written or picked ----

    fn searches(&self, w: &[Word], place: &Where) -> Option<Vec<Found>> {
        const PLAIN: &[&str] = &["search for", "search up", "search about", "search", "google for", "google search for", "google search", "google", "do a search for",
            "do a google search for", "make a search for", "run a search for", "search the web for", "search the internet for", "search online for", "search on the internet for", "look up",
            "search out", "do a search on", "search it up"];
        // Whoever looks for something has perhaps lost it.
        const WITH_PLACE: &[&str] = &["look for", "find me", "find", "show me", "type", "write"];
        // These are said about searching, or about Google.
        const ABOUT: &[&str] = &[
            "is", "isn't", "was", "wasn't", "has", "hasn't", "does", "doesn't", "did", "didn't", "can", "can't", "will", "won't", "says", "said", "keeps", "wants", "are", "aren't", "bar",
            "box", "field", "button", "engine", "engines", "history", "through", "within", "inside", "by",
        ];
        const PRODUCTS: &[&str] = &["maps", "chrome", "drive", "docs", "sheets", "slides", "photos", "translate", "calendar", "meet", "earth", "play", "keep", "images", "news", "classroom", "forms"];
        const PRONOUNS: &[&str] = &["it", "this", "that", "them", "these", "those", "him", "her", "something", "anything", "everything", "again"];
        // Then it is about what is on this PC.
        const OWN: &[&str] = &["file", "files", "folder", "folders", "document", "documents", "email", "emails", "mail", "mails", "computer", "pc", "laptop", "desktop", "downloads",
            "inbox", "message", "messages", "page", "here", "screen", "chat"];
        const WAY: &[&str] = &["show me the way to", "find the way to", "give me directions to", "show me directions to", "get directions to", "get me directions to", "find directions to",
            "show directions to", "directions to", "navigate me to"];
        if let Some(to) = behind(w, WAY).map(|r| without_tail(r, POLITE)).filter(|r| !r.is_empty() && !is(r.first(), &["the", "a", "my", "it", "this", "that"])) {
            let maps = sites::named("google maps").filter(|_| place.site.is_none());
            return one(page(What::Search(format!("the way to {}", said(to)), maps), place, if self.last.is_some_and(|s| s.name() == "Google Maps") { At::Here } else { At::Tab }));
        }
        let (words, plain) = behind(w, PLAIN).map(|r| (r, true)).or_else(|| behind(w, WITH_PLACE).map(|r| (r, false)))?;
        let google = googles(w);
        if is(w.first(), &["google"]) && !google {
            return None;
        }
        let mut place = place.clone();
        // "Search YouTube for cats" and "search on Google for cats"
        let named = (1..words.len().min(6)).find_map(|n| {
            let from = usize::from(is(words.first(), &["on", "in"]));
            (words[n].low == "for" && n > from).then(|| self.at_name(&words[from..n])).flatten().map(|p| (p, n + 1))
        });
        // "Search in Google best phones"
        let named = named.or_else(|| (2..words.len().min(5)).rev().filter(|_| is(words.first(), &["on", "in"])).find_map(|n| Some((self.at_name(&words[1..n])?, n))));
        let words = match named {
            Some((p, n)) if plain => {
                (place.site, place.browser) = (p.site.or(place.site), p.browser.or(place.browser));
                &words[n..]
            }
            _ => words,
        };
        // "Search for cats in the YouTube", but not "search for YouTube".
        let all = words.len();
        // This is how "Search YouTube for cats" and "search on Google for cats" begin.
        let begins = self.at_name(words).or_else(|| self.at_name(behind(words, &["on", "in"])?)).is_some() || is(words.first(), &["online"]);
        let words = self.place_after(words, &mut place);
        let whole = words.len() < all;
        let words = without_tail(words, POLITE);
        let mut words = ahead(words, &["in the search bar", "in the search box", "in the address bar", "in search bar", "in search box"]).filter(|r| !r.is_empty()).unwrap_or(words);
        if !plain {
            // "Find cheap flights on this page"
            if let Some(there) = behind(w, &["find"]).and_then(|r| ahead(r, &["on this page", "in this page", "on the page", "in the page", "on this website", "in this document",
                "in the document"])).filter(|t| !t.is_empty()) {
                return one(Instant::Find(said(there)));
            }
            // "Open YouTube and find a video about cats"
            place.site = place.site.or(self.last);
            place.site?;
        } else if google {
            place.site = place.site.or(Some(sites::GOOGLE));
        }
        while is(words.first(), &["for", "up", "about", ":"]) && words.len() > 1 {
            words = &words[1..];
        }
        let first = words.first()?;
        let about = |list: &[&str]| list.contains(&first.low.as_str());
        let bare = plain && !is(w.get(1), &["for", "up", "about"]);
        // "The same thing on YouTube": only the conversation knows what that was.
        let same = behind(words, &["the same", "same"]).is_some_and(|r| r.is_empty() || is(r.first(), &["thing", "one", "on", "in"]));
        let looks = is(w.first(), &["look"]) && is(words.first(), &["at", "to", "from", "in", "here", "there", "and"]);
        if same || looks || (bare && about(ABOUT)) || (google && about(PRODUCTS)) || (words.len() <= 2 && about(PRONOUNS)) {
            return None;
        }
        let own = is(words.last(), OWN) && words.len() > 1 && is(words.get(words.len() - 2), &["my", "this", "the", "these", "our", "in", "on"]);
        if own || (is(words.first(), &["my", "the", "a"]) && is(words.get(1), OWN)) || place.site.is_some_and(|s| !s.is_searched()) {
            return None;
        }
        Some(vec![Found { whole, hedged: bare && begins, ..page(What::Search(said(words), place.site), &place, At::Here).into() }])
    }

    fn writes(&self, w: &[Word]) -> Option<Vec<Found>> {
        if let Some(text) = behind(w, &["write down", "write", "put", "show"]) {
            let there = ahead(text, THERE).or_else(|| behind(text, THERE)).filter(|t| !t.is_empty() && !is(w.first(), &["put", "show"]));
            if let Some(text) = there {
                return one(Instant::Write(literal(text)?));
            }
        }
        // "Open Notepad and write hello world"
        let kinds: &[&str] = if self.editor { &["type in", "type out", "type", "write down", "write"] } else { &["type in", "type out", "type"] };
        if let Some(text) = behind(w, kinds) {
            // "Type hello in the search box"
            let field = is(text.last(), &["box", "field", "bar",
                "search"]).then(|| (1..text.len()).rev().take(5).find(|&i| is(text.get(i), &["in", "into", "on"]) && is(text.get(i + 1), &["the", "this", "that", "my"]))).flatten();
            if let Some(i) = field {
                return Some(vec![Instant::Pick(format!("click on {}", said(&text[i + 1..]))).into(), Instant::Type(literal(&text[..i])?).into()]);
            }
            return one(Instant::Type(literal(text)?));
        }
        if let Some(what) = behind(w, &["draw me", "draw", "sketch"]) {
            let what = said(without_tail(what, TAIL));
            return stencils::find(&what).and_then(|_| one(Instant::Draw(what)));
        }
        let keys = behind(w, &["press the", "press", "hit the", "hit", "push the"])?;
        let keys = without_tail(keys, TAIL);
        let (keys, times) = match ahead(keys, &["times"]) {
            Some(r) => (1..r.len()).rev().take(2).find_map(|i| Some((&r[..i], pc::as_number(&line(&r[i..])).filter(|n| (1..=50).contains(n))?)))?,
            None => ahead(keys, &["twice"]).map_or((keys, 1), |r| (r, 2)),
        };
        one(Instant::Shortcut(spoken_keys(&line(keys))?, times))
    }

    /// Something that has no name of its own, but can be seen.
    fn picks(&self, w: &[Word], place: &Where) -> Option<Vec<Found>> {
        const PEOPLE: &[&str] = &["it", "this", "that", "him", "her", "them", "me", "us", "on", "for", "a", "an", "any", "down", "up", "ahead", "forward", "release", "conference"];
        // Without the lead, because only this part is about the screen.
        let pick = || {
            let place = if place.at == Some(At::Tab) && tab(&w[w.len() - w.len().min(4)..]).is_none() { " in a new tab" } else { "" };
            one(Instant::Pick(said(w) + place))
        };
        if let Some(r) = behind(w, &["click on", "click", "tap on", "tap", "select", "choose", "pick", "press on", "double click on", "double click", "right click on", "right click",
            "press the", "hit the", "push the"]) {
            let vague = r.is_empty() || (r.len() == 1 && is(r.first(), &["it", "this", "that", "here", "there", "them", "one"])) || is(r.first(), &["away", "all", "anywhere", "everything"]);
            return if vague { None } else { pick() };
        }
        // "Press OK", but not "press him for an answer"
        if behind(w, &["press"]).is_some_and(|r| (1..=3).contains(&r.len()) && !is(r.first(), PEOPLE) && !is(r.last(), &["control", "ctrl", "shift", "alt", "windows"])) {
            return pick();
        }
        // "Switch to the YouTube tab"
        if let Some(name) = behind(w, &["switch to", "go to", "go back to", "switch back to", "open"]).map(without_articles).and_then(|r| ahead(r, &["tab"])).filter(|r| sites::named(&line(r)).is_some()) {
            return one(Instant::Pick(format!("click on the {} tab", said(name))));
        }
        // A folder that has no name of its own for us may be in the window.
        let folder = behind(w, &["open up", "open", "go to", "go into"]).map(without_articles).filter(|r| r.len() > 1 && r.len() < 7);
        if folder.is_some_and(|r| (is(r.last(), &["folder"]) || behind(r, &["folder called", "folder named", "file called", "file named"]).is_some()) && self.folder(Open, r,
            &line(r)).is_none() && !is(r.first(), &["new", "another"])) {
            return pick();
        }
        let r = behind(w, &["open up", "open", "play", "watch", "start", "show me", "go to", "go into", "put on", "start playing"])?;
        let r = without_articles(r);
        let kind = r.iter().take(4).position(|w| THINGS.contains(&w.low.as_str()));
        if let Some(found) = self.plays(w, place) {
            return Some(found);
        }
        // "The first, second and fourth video", but not "the first tab"
        let counted = ordinal(&r.first()?.low).is_some() || is(r.first(), &["last", "top", "bottom", "next"]);
        let several = r.iter().any(|w| THINGS.contains(&w.low.as_str())) && !r.iter().take(3).any(|w| matches!(w.low.as_str(), "tab" | "window" | "screen" | "monitor"));
        // "Any random video", "the video about cats", but not "the video editor"
        let any = is(r.first(), &["any", "some", "random"]) && kind.is_some();
        let described = kind == Some(0) && (r.len() == 1 || is(r.get(1), &["about", "called", "named", "titled", "with", "by", "from", "of", "that", "which", "where", "on", "in", "number", "saying"]));
        let numbered = kind == Some(0) && r.get(1).is_some_and(|w| pc::as_number(&w.low).is_some());
        if (counted && several) || any || described || numbered || (counted && r.len() == 1 && is(w.first(), &["play", "watch"])) {
            // "Open the file" or "the message" is no order for a machine.
            let vague = described && r.len() == 1 && !is(r.first(), &["video", "link"]);
            return if vague { None } else { pick() };
        }
        // It may be one of those on the screen, but "play chess with me" is not.
        behind(w, &["play", "watch", "put on"])?;
        let mut there = place.clone();
        self.place_after(w, &mut there);
        let other = w.iter().any(|w| matches!(w.low.as_str(), "me" | "us" | "game" | "tomorrow" | "later" | "tonight"));
        if there.site.is_none() && !there.is_web() && !other { pick() } else { None }
    }

    /// "Play a song of Drake on YouTube": search for it there, and play what comes
    /// first. None if it is about something that is on the screen already.
    fn plays(&self, w: &[Word], place: &Where) -> Option<Vec<Found>> {
        let r = behind(w, &["start playing", "play me", "play", "watch", "put on", "listen to"])?;
        let mut place = place.clone();
        let words = self.place_after(r, &mut place);
        let whole = words.len() < r.len();
        let bare = without_articles(words);
        let vague = is(bare.first(), &["it", "this", "that", "them", "one", "these", "those"]) && bare.len() < 3 || is(bare.first(), &["something", "anything"]) && !is(bare.get(1), WHOSE);
        let counted = bare.first().is_some_and(|f| ordinal(&f.low).is_some_and(|_| bare.len() == 1 || is(bare.get(1), THINGS)) || is(Some(f), &["next", "previous", "last", "top", "bottom"]));
        // "Any random video" is one of those that can be seen.
        let any = bare.iter().all(|w| THINGS.contains(&w.low.as_str()) || matches!(w.low.as_str(), "any" | "some" | "random" | "other" | "good" | "nice" | "another" | "more"));
        if vague || counted || any {
            return None;
        }
        // "Open YouTube and play Despacito": its first page has something else.
        let youtube = |s: &&Site| matches!(s.name(), "YouTube" | "YouTube Music");
        let last = self.last.filter(youtube).filter(|_| place.site.is_none());
        // Nobody says "some music by Drake" about what is on the screen.
        let music = place.site.is_none() && !self.inside && !is(words.first(), &["the", "that", "this"]) && tune(words).is_some_and(|t| t.1);
        let site = place.site.or(last).or(music.then_some(sites::YOUTUBE)).filter(youtube)?;
        place.site = Some(site);
        let what = tune(words).map_or_else(|| said(behind(words, &["some", "a", "the", "me some", "me a", "any"]).filter(|r| !r.is_empty()).unwrap_or(words)), |t| t.0);
        let search = page(What::Search(what, Some(site)), &place, if last.is_some() { At::Here } else { At::Tab });
        Some(vec![Found { whole, ..search.into() }, Instant::Pick("play the first video".into()).into()])
    }

    // ---- Windows ----

    fn windows(&self, w: &[Word]) -> Option<Vec<Found>> {
        let whose = |w: &[Word]| {
            let w = without_articles(w);
            let l = line(w);
            match l.trim_start_matches("this ").trim_start_matches("that ").trim_start_matches("current ").trim_end_matches(" window").trim_end_matches(" app") {
                "" | "it" | "this" | "that" | "window" | "app" | "program" | "application" | "this window" | "active" | "current" | "screen" | "page" => Some(Whose::Front),
                "browser" | "web browser" | "internet" | "browser window" => Some(Whose::Browser),
                "pane" | "panes" => None, // a part of a window, and not Paint
                name => apps::heard(self.apps, name).filter(|(_, how)| *how >= 0.86 || apps::kind(name).is_some()).map(|(a, _)| Whose::App(a.name.clone())),
            }
        };
        // "Bring Chrome to the front" and "show me Chrome"
        let front = behind(w, &["bring", "put", "move"]).and_then(|r| ahead(r, &["to the front", "to front", "in front", "in the front", "to the foreground", "back"])).or_else(|| behind(w, &["show me", "show"]));
        if let Some(r) = front.map(without_articles).filter(|r| !r.is_empty()) {
            let name = line(r);
            if name == "browser" {
                return one(Instant::Browser);
            }
            let app = apps::exact(self.apps, &name).filter(|_| !COMMON.contains(&name.as_str()) && !INSIDE.contains(&name.as_str()))?;
            return one(Instant::Switch(app.clone()));
        }
        // "Close YouTube" is about its tab.
        if let Some(r) = behind(w, &["close", "exit"]) {
            let r = without_articles(r);
            let name = line(ahead(r, &["tab", "page", "website", "site"]).unwrap_or(r));
            if let Some(s) = sites::named(&name).filter(|s| r.len() < 4 && apps::exact(self.apps, &name).is_none() && s.name().len() > 1) {
                return one(Instant::Window(Place::Close, Whose::Site(s.name())));
            }
        }
        let (how, r) = if let Some(r) = behind(w, &["close down", "close out", "close", "exit", "quit", "shut"]) {
            // "Close it" can be about a box, a page or a window.
            let vague = r.is_empty() || matches!(line(r).as_str(), "it" | "this" | "that" | "page" | "the page" | "this page" | "screen" | "the screen" | "this screen");
            (Place::Close, if vague { return None } else { r })
        } else if let Some(r) = behind(w, &["minimize", "minimise", "hide"]) {
            (Place::Minimize, if r.is_empty() && w[0].low == "hide" { return None } else { r })
        } else if let Some(r) = behind(w, &["maximize", "maximise"]) {
            (Place::Maximize, r)
        } else if let Some(r) = behind(w, &["restore"]) {
            (Place::Restore, r)
        } else {
            const SIDES: &[(&[&str], Place)] = &[
                (&["to the left", "on the left", "to the left side", "on the left side", "to left", "on left", "left", "to the left half", "on the left half"], Place::Left),
                (&["to the right", "on the right", "to the right side", "on the right side", "to right", "on right", "right", "to the right half", "on the right half"], Place::Right),
                (&["to the other screen", "to the other monitor", "on the other screen", "on the other monitor", "to the second screen", "to the second monitor", "on the second screen",
                "on the second monitor", "to the other display", "to my other monitor", "to my other screen", "to my second monitor", "to my second screen", "on my other monitor",
                "on my other screen", "on my second monitor", "on my second screen", "to the next screen", "to the next monitor", "to another screen",
                "to another monitor"], Place::OtherScreen),
                (&["bigger", "big", "full size", "full screen", "fullscreen", "in full screen"], Place::Maximize),
            ];
            let r = behind(w, &["snap", "move", "put", "make", "bring", "send", "drag", "throw"])?;
            // What is on a page is no window.
            let of_side = |w: &[Word]| if w.len() > 3 { without_tail(w, &["of the screen", "of my screen", "of screen"]).len() } else { w.len() };
            let r = &r[..of_side(r)];
            SIDES.iter().find_map(|(ends, how)| Some((*how, ahead(r, ends)?)))?
        };
        let whose = whose(r)?;
        // Nobody says so about a program.
        if whose == Whose::Front && is(w.first(), &["shut"]) {
            return None;
        }
        // "Make it bigger" and "move it left" may be about anything.
        let it = matches!(line(r).as_str(), "it" | "this" | "that" | "");
        let vague = whose == Whose::Front && it && (is(w.first(), &["make", "drag", "send", "throw", "bring", "put", "move"]) && how != Place::OtherScreen);
        if vague { None } else { one(Instant::Window(how, whose)) }
    }

    // ---- What is opened by its name ----

    fn opens(&mut self, w: &[Word], mut place: Where) -> Option<Vec<Found>> {
        let found = VERBS.iter().filter_map(|(v, all)| Some((*v, behind(w, all)?))).min_by_key(|(_, r)| r.len());
        let (verb, mut r) = match found {
            Some(f) => f,
            None if self.goes_with_list(w) => {
                let r = if self.tabs > 0 { item(w) } else { w };
                (self.list.unwrap_or(Open), r)
            }
            None => return None,
        };
        let listed = found.is_none();
        if listed && self.tabs > 0 {
            place.at = place.at.or(Some(At::Tab));
        }
        let (article, own) = (is(r.first(), ARTICLES), is(r.first(), &["my"]));
        r = without_articles(r);
        if r.is_empty() || (r.len() == 1 && is(r.first(), ARTICLES)) {
            return None;
        }
        if let Some(found) = self.new_tabs(verb, r, article, &place) {
            self.list = Some(verb);
            return Some(found);
        }
        let r = self.place_after(r, &mut place);
        let r = without_tail(r, TAIL);
        // "Open another Chrome"
        if let Some(a) = behind(r, &["another", "new", "a new", "a second"]).filter(|_| verb == Open || verb == Start).and_then(|r| apps::exact(self.apps, &line(r))) {
            return one(if apps::is_browser(a) { Instant::page(What::Blank, At::Window, Some(a.clone())) } else { Instant::Launch(a.clone()) });
        }
        // "Go to the Notepad window" and "open the D drive in File Explorer"
        let window = ahead(r, &["window"]).filter(|r| !r.is_empty() && matches!(verb, Go | Switch));
        let r = window.unwrap_or(r);
        let r = ahead(r, &["in file explorer", "in the file explorer", "in explorer", "in my file explorer"]).filter(|r| self.folder(Open, r, &line(r)).is_some()).unwrap_or(r);
        let Some(mut found) = self.named(verb, r, article, &place, listed) else {
            // "Switch to the budget window"
            const OTHER: &[&str] = &["other", "another", "new", "next", "previous", "first", "second", "third", "last", "same", "main", "right", "left", "this", "that"];
            return window.filter(|r| !r.iter().any(|w| OTHER.contains(&w.low.as_str()))).and_then(|r| one(Instant::Turn(said(r))));
        };
        if self.tabs > 0 {
            self.tabs = u32::MAX; // now it is known what for
        }
        let name = line(r);
        // "My ChatGPT" may go on with "account". And what only sounds like a name, as
        // "pane" does, can be another word.
        let is_it = |a: &App| apps::norm(&a.name).contains(&apps::norm(&name));
        found.whole = found.sure && found.exact && !own && matches!(&found.what, Instant::Launch(a) | Instant::Switch(a) if is_it(a)) && !self.goes_on_to(&name);
        // "Go to Gmail and YouTube"
        self.list = Some(if verb == Go || verb == Switch { Open } else { verb });
        Some(vec![found])
    }

    /// "A new tab", "three tabs", "a new Chrome window" and "a new tab which is
    /// YouTube dot com".
    fn new_tabs(&mut self, verb: Verb, r: &[Word], article: bool, place: &Where) -> Option<Vec<Found>> {
        const NEW: &[&str] = &["new", "another", "more", "fresh", "empty", "blank", "extra", "private", "incognito", "separate", "different", "additional", "other", "browser"];
        let t = r.iter().take(6).position(|w| matches!(w.low.as_str(), "tab" | "tabs" | "window" | "windows"))?;
        if !matches!(verb, Open | Start) || r[..t].iter().any(|w| matches!(w.low.as_str(), "in" | "on" | "and" | "with" | "for")) {
            return None;
        }
        let window = r[t].low.starts_with('w');
        let (count, n) = number(r).filter(|(_, n)| *n <= t).unwrap_or((1, 0));
        let new = n > 0 || r[..t].iter().any(|w| NEW.contains(&w.low.as_str()) && w.low != "browser" && w.low != "other") || (t == 0 && !window);
        if !new || count > 10 || count == 0 {
            return None;
        }
        let mut place = place.clone();
        let private = r[..t].iter().any(|w| matches!(w.low.as_str(), "private" | "incognito"));
        let at = if private { At::Private } else if window { At::Window } else { At::Tab };
        // "A new YouTube tab" and "a new Chrome window"
        let name: Vec<Word> = r[n..t].iter().filter(|w| !NEW.contains(&w.low.as_str())).cloned().collect();
        let mut what = What::Blank;
        if !name.is_empty() {
            let named = self.at_name(&name)?;
            place.browser = named.browser.or(place.browser);
            if let Some(s) = named.site {
                what = What::Url(s.home.into());
            }
        }
        place.at = Some(at);
        let after = self.place_after(&r[t..], &mut place);
        place.at = Some(at);
        // "A new tab with YouTube"
        if let Some(s) = place.site.take() {
            what = What::Url(s.home.into());
        }
        let after = &after[after.len().min(1)..];
        let after = without_tail(after, TAIL);
        if after.is_empty() {
            // "Open two Chrome windows": there is nothing to be said about them.
            if count > 1 && what == What::Blank && at == At::Window && place.browser.is_some() {
                return Some((0..count).map(|_| page(what.clone(), &place, at).into()).collect());
            }
            if count > 1 && what == What::Blank {
                (self.tabs, self.place.browser) = (count, place.browser);
                return Some(Vec::new());
            }
            self.tabs = 0;
            return one(page(what, &place, at));
        }
        // "A new tab to search for cats" and "a new tab with YouTube"
        let rest = behind(after, &["to", "and", "where you", "so you can"]).unwrap_or(after);
        if order(rest) {
            let mut found = self.searches(rest, &place).or_else(|| self.opens(rest, place.clone()))?;
            if let Some(Instant::Page(p)) = found.first_mut().map(|f| &mut f.what) {
                p.at = at;
            }
            return Some(found);
        }
        let found = self.named(Go, without_articles(item(after)), article, &place, true)?;
        if count > 1 {
            self.tabs = u32::MAX;
        }
        // "Two tabs of YouTube"
        let copies = if is(after.first(), &["of"]) { count } else { 1 };
        let Instant::Page(p) = found.what.clone() else { return None };
        let more = (1..copies).map(|_| Instant::Page(Page { browser: None, ..p.clone() }).into());
        Some(std::iter::once(found).chain(more).collect())
    }

    /// An app, a folder or a page.
    fn named(&self, verb: Verb, w: &[Word], article: bool, place: &Where, listed: bool) -> Option<Found> {
        const NOTHING: &[&str] = &["it", "this", "that", "them", "these", "those", "everything", "something", "all", "one", "here", "there", "something else", "both"];
        let name = line(w);
        if w.is_empty() || NOTHING.contains(&name.as_str()) || w.len() > 7 {
            return None;
        }
        let common = COMMON.contains(&name.as_str());
        let done = |what: Instant, sure: bool| Some(Found { sure, common, ..what.into() });
        let web = place.is_web() || ahead(w, &["website", "site", "web site", "web page", "webpage", "homepage"]).is_some();
        if let Some(s) = place.site.filter(|_| verb != Run) {
            // "Open Gmail in Google" is about Gmail, and "open maps on Google" about its maps.
            return sites::named(&name).or_else(|| sites::named(&format!("{} {name}", s.name()))).and_then(|s| done(page(What::Url(s.home.into()), place, At::Tab), false));
        }
        let at = if !listed && matches!(verb, Go | Switch) { At::Here } else { At::Tab };
        let site = |s: &Site, sure: bool| done(page(What::Url(s.home.into()), place, at), sure);
        let address = || w.first().filter(|_| w.len() == 1).and_then(|w| domain(&w.said));
        if web && verb != Run {
            // "Open Brave in a new window"
            if let Some(b) = apps::browser(self.apps, &name).filter(|_| place.browser.is_none() && matches!(place.at, Some(At::Window | At::Private | At::Tab))) {
                return done(Instant::page(What::Blank, place.at.unwrap_or(At::Window), Some(b.clone())), false);
            }
            if let Some(s) = sites::named(&name) {
                return site(s, true);
            }
            if let Some(u) = address() {
                return done(page(What::Url(u), place, at), false);
            }
            return sites::heard(&name).filter(|(_, how)| *how >= 0.86).and_then(|(s, _)| site(s, false));
        }
        if matches!(name.as_str(), "browser" | "web browser" | "internet browser" | "default browser" | "internet" | "browser window") && verb != Run {
            return done(Instant::Browser, false);
        }
        if let Some(folder) = self.folder(verb, w, &name) {
            return done(Instant::Folder(folder), !common);
        }
        // "Open the settings and go to Bluetooth"
        const OF_WINDOWS: &[&str] = &["Bluetooth", "Wi-Fi", "network", "display", "sound", "battery", "power", "storage", "taskbar", "mouse", "touchpad", "printer", "update"];
        let part = || PAGES.iter().find(|p| self.settings && OF_WINDOWS.contains(&p.0) && p.2.contains(&name.as_str())).map(|p| Instant::Settings(p.0, p.1));
        if verb != Run && let Some(p) = settings(w).or_else(part) {
            return Some(p.into());
        }
        // "Notepad" may go on with "plus plus", and "Google" with "Drive".
        let short = apps::norm(&name);
        let goes_on = |a: &App| {
            let full = a.name.to_lowercase();
            let more = full.strip_prefix(&name).filter(|m| !m.starts_with(char::is_alphanumeric));
            more.is_some_and(|m| m.split_whitespace().count() == 1) && apps::norm(&a.name).len() > short.len()
        };
        let longer = name == "google" || self.apps.iter().any(goes_on);
        // "Run the setup" can do harm, so somebody else passes it on for approval.
        let fits = |a: &&App| match verb {
            Run => !article && name != "code" && safety::opens_freely(&a.name),
            Go => !common && !INSIDE.contains(&name.as_str()),
            _ => true,
        };
        let app = |a: &App| if verb == Go || verb == Switch { Instant::Switch(a.clone()) } else { Instant::Launch(a.clone()) };
        if let Some(a) = apps::exact(self.apps, &name).filter(fits) {
            return done(app(a), !common && !longer);
        }
        if verb == Run || (verb == Go && (common || INSIDE.contains(&name.as_str()))) {
            return None;
        }
        // "Go back to YouTube" is about a tab, and which one cannot be known here.
        if verb == Switch && !place.is_web() && (sites::named(&name).is_some() || address().is_some()) {
            return None;
        }
        if let Some(s) = sites::named(&name) {
            // "Chat GBT" is this app, too.
            if let Some(a) = apps::exact(self.apps, s.name()).filter(|_| !name.contains('.') && !is(w.last(), &["page", "com"])).filter(fits) {
                return done(app(a), false);
            }
            return site(s, !longer);
        }
        if let Some(u) = address() {
            return done(page(What::Url(u), place, at), false);
        }
        let (heard, there) = (apps::heard(self.apps, &name), sites::heard(&name));
        // The better one counts, and an app a little more. After "browser",
        // the name is complete, and nothing else is called so.
        let whole = apps::kind(&name).is_some();
        let free = |a: &App, how: f32| how >= 0.99 || safety::opens_freely(&a.name);
        if let Some((a, how)) = heard.filter(|(a, how)| free(a, *how) && (whole || there.is_none_or(|(_, site)| *how + 0.05 >= site))) {
            return Some(Found { sure: whole, exact: whole || how >= 0.99, ..app(a).into() });
        }
        if let Some((s, _)) = there.filter(|(_, how)| *how >= 0.86 && verb != Switch) {
            return site(s, false).map(|f| Found { exact: false, ..f });
        }
        // "Open spot" means Spotify, but "open the spreadsheet" is not an app's name.
        apps::find(self.apps, &name).filter(|a| !article && verb != Go && !apps::is_plain(&name) && safety::opens_freely(&a.name)).map(|a| Found { exact: false, ..app(a).into() })
    }

    /// True if this can be the beginning of something longer, as "Paint" is of "Paint
    /// 3D" and "Word" of "WordPad". Short ones are the beginning of too much.
    fn goes_on_to(&self, name: &str) -> bool {
        // "The Excel file from yesterday" and "the camera folder"
        const BEFORE_OTHERS: &[&str] = &["word", "excel", "powerpoint", "power point"];
        let longer = |full: &str| full.len() > name.len() && full.is_char_boundary(name.len()) && full[..name.len()].eq_ignore_ascii_case(name);
        // "ChatGPT" is a program, but "ChatGPT in Chrome" is a site, and both would open.
        let site = || sites::named(name).is_some() || sites::all().flat_map(|s| s.names).any(|n| longer(n));
        name.len() < 4 || [BEFORE_OTHERS, COMMON, INSIDE].iter().any(|l| l.contains(&name)) || self.apps.iter().any(|a| longer(&a.name)) || site()
    }

    fn folder(&self, verb: Verb, w: &[Word], name: &str) -> Option<String> {
        // "Go to dra D drive"
        let n = w.len();
        let letter = |w: &Word| match w.low.trim_end_matches(':') {
            "see" | "sea" | "cee" => Some('c'),
            "dee" => Some('d'),
            "bee" | "be" => Some('b'),
            "eff" => Some('f'),
            "gee" => Some('g'),
            one if one.len() == 1 => one.chars().next().filter(char::is_ascii_alphabetic),
            _ => None,
        };
        let drive = match w.last()?.low.as_str() {
            "drive" | "disk" if (2..=4).contains(&n) => letter(&w[n - 2]),
            _ if (2..=3).contains(&n) && matches!(w[n - 2].low.as_str(), "drive" | "disk") => letter(&w[n - 1]),
            _ => None,
        };
        if let Some(c) = drive {
            return Some(format!("{}:\\", c.to_ascii_uppercase()));
        }
        match name.strip_suffix(" folder") {
            Some(f) => apps::known_folder(f).or_else(|| apps::known_folder(&format!("{f}s"))),
            None if verb == Open || (verb == Go && self.files) => apps::known_folder(name),
            None => None,
        }
    }
}

/// What stands between a song and whose it is.
const WHOSE: &[&str] = &["of", "by", "from"];

/// "A song of The Weeknd" is found by "The Weeknd song", and "the song Yellow" by
/// "Yellow". The second is true if this can only be music.
fn tune(w: &[Word]) -> Option<(String, bool)> {
    const MUSIC: &[&str] = &["song", "songs", "music", "track", "tracks", "album", "albums", "playlist", "tune", "tunes"];
    const SIZE: &[&str] = &["me", "some", "any", "a", "an", "the", "one", "random", "good", "nice", "another", "few", "couple", "more", "of", "other"];
    let from = w.iter().take_while(|w| SIZE.contains(&w.low.as_str())).count();
    let (kind, r) = w[from..].split_first()?;
    let music = MUSIC.contains(&kind.low.as_str());
    if !music && !matches!(kind.low.as_str(), "video" | "videos" | "something" | "anything") {
        return None;
    }
    // "The song Yellow"
    let Some((how, r)) = r.split_first().filter(|(how, r)| !r.is_empty() && is(Some(how), &["of", "by", "from", "about", "called", "named", "titled", "with"])) else {
        return (music && !r.is_empty() && is(w.first(), &["the"])).then(|| (said(r), false));
    };
    // Nobody can tell this band from the end of the week by its sound.
    let singer = |w: &[Word]| if matches!(line(w).as_str(), "the weekend" | "weekend" | "the weeknd" | "weeknd" | "the weekends") { "The Weeknd".to_string() } else { said(w) };
    if !WHOSE.contains(&how.low.as_str()) {
        return Some((said(r), music && how.low != "about"));
    }
    // "A song by Adele called Hello"
    if let Some(i) = (1..r.len().saturating_sub(1)).find(|&i| is(r.get(i), &["called", "named", "titled"])) {
        return Some((format!("{} {}", said(&r[i + 1..]), singer(&r[..i])), music));
    }
    let kind = match kind.low.as_str() {
        "something" | "anything" => "songs",
        "video" | "videos" => "",
        k => k,
    };
    Some((format!("{} {kind}", singer(r)).trim().to_string(), music))
}

/// What is said about a tab before it is named: "the second one is for Google".
fn item(mut w: &[Word]) -> &[Word] {
    const AROUND: &[&str] = &["the", "one", "first", "second", "third", "fourth", "fifth", "last", "other", "another", "next", "is", "should", "be", "will", "for", "with", "to", "as",
        "has", "having", "of", "in", "tab", "tabs", "page", "a", "an", "which", "that", "shows", "showing", "it", "going", "would", "are", "being"];
    while w.len() > 1 && is(w.first(), AROUND) {
        w = &w[1..];
    }
    w
}

/// True if these words are not for Autumn, but to be searched, written or found.
fn free(w: &[Word]) -> bool {
    let w = &w[lead(w)..];
    let from = tab(w).filter(|(_, n)| is(w.first(), &["in", "on", "the"]) && order(&w[*n..])).map_or(0, |(_, n)| n);
    let w = &w[from..];
    // "In Chrome search for a game"
    let w = if is(w.first(), &["in", "on", "using", "from"]) { w.iter().take(6).position(|w| ORDERS.contains(&w.low.as_str())).map_or(w, |i| &w[i..]) } else { w };
    googles(w)
        || (1..4).any(|n| is(w.get(n), &["search"]) && !order(w) && sites::named(&line(&w[..n])).is_some())
        || is(w.first(), &["search", "look", "find", "type", "write", "click", "tap", "select", "choose", "pick", "play", "watch", "draw", "sketch", "double", "right"])
        || behind(w, &["open up", "open", "show me", "start", "go to"]).is_some_and(|r| {
            let r = without_articles(r);
            let counted = r.first().is_some_and(|w| ordinal(&w.low).is_some()) || is(r.first(), &["any", "some", "random"]);
            (counted && r.iter().any(|w| THINGS.contains(&w.low.as_str())) && !is(r.get(1), &["tab"])) || (is(r.first(), &["video"]) && r.len() > 1)
        })
}

/// Words that are to be written as they are. "A letter to my boss" is not, and
/// neither is "essay about cats", from which only the article is missing.
fn literal(w: &[Word]) -> Option<String> {
    const MADE: &[&str] = &["a", "an", "some", "something", "about", "what", "how", "out", "whatever", "anything", "exactly", "down", "me", "into", "over"];
    const PART: &[&str] = &["the", "my", "your", "it", "that", "this", "these", "in", "his", "her", "their", "to", "on", "and", "here", "with"];
    const VERB: &[&str] = &["is", "are", "am", "was", "were", "will", "has", "have", "can", "should", "would", "it's", "that's"];
    const TEXTS: &[&str] = &[
        "letter", "email", "mail", "essay", "poem", "story", "note", "notes", "list", "paragraph", "report", "summary", "message", "article", "application", "speech", "script", "code",
        "program", "lyrics", "song", "review", "plan", "recipe", "description", "lines", "sentence", "sentences", "joke", "resume",
        "reply", "answer", "caption", "tweet", "post", "comment", "function", "table", "points", "name", "address", "password", "number", "signature", "date", "time",
    ];
    if let Some(r) = behind(w, &["the word", "the words", "the text", "the sentence", "the letters", "the letter", "the number"]) {
        return Some(said(r)).filter(|t| !t.is_empty());
    }
    let whole = w.iter().any(|w| VERB.contains(&w.low.as_str()));
    let made = is(w.first(), MADE) || (is(w.first(), PART) && !whole) || (!whole && w.iter().take(4).any(|w| TEXTS.contains(&w.low.as_str())));
    (!w.is_empty() && !made).then(|| said(w)).filter(|t| t.chars().count() <= 300)
}

/// "Control shift T" and "the escape key"
fn spoken_keys(l: &str) -> Option<String> {
    let l = format!(" {l} ").replace(" key ", " ").replace(" keys ", " ").replace(" button ", " ").replace(" space bar ", " space ").replace(" arrow ", " ").replace(" page up ",
        " pageup ").replace(" page down ", " pagedown ").replace(" back space ", " backspace ").replace(" the ", " ").replace(" and ", " ").replace(" plus ", " ");
    let one = |w: &str| match w {
        "control" | "ctrl" => "ctrl".into(),
        "windows" => "win".into(),
        "escape" => "esc".into(),
        "f" => "f".to_string(),
        w => w.to_string(),
    };
    let mut names: Vec<String> = l.split_whitespace().map(one).collect();
    // "F five"
    if let [.., f, n] = names.as_slice() && f == "f" && let Some(n) = pc::as_number(n).filter(|n| (1..=12).contains(n)) {
        names.truncate(names.len() - 2);
        names.push(format!("f{n}"));
    }
    let (last, held) = names.split_last()?;
    // "Press play" is about a button, and one letter alone is no order.
    let plain = matches!(last.as_str(), "enter" | "return" | "esc" | "tab" | "space" | "backspace" | "delete" | "home" | "end" | "pageup" | "pagedown" | "up" | "down" | "left" | "right"
    | "insert") || (last.starts_with('f') && last.len() > 1);
    if names == ["win"] {
        return Some("win".into()); // it opens the start menu
    }
    let right = held.iter().all(|h| matches!(h.as_str(), "ctrl" | "shift" | "alt"
    | "win")) && names.len() <= 4 && (plain || (!held.is_empty() && last.chars().count() == 1) || (!held.is_empty() && held[0] != "shift" && matches!(last.as_str(), "plus" | "minus")));
    let keys = names.join("+");
    (right && input::parse_keys(&keys).is_ok()).then_some(keys)
}

fn settings(w: &[Word]) -> Option<Instant> {
    let name = ahead(w, &["settings", "setting"]).or_else(|| behind(w, &["settings for", "settings of", "settings to"]).map(without_articles));
    let name = name.map(line).or_else(|| Some(line(w)).filter(|l| l == "windows update" || l == "windows updates"))?;
    PAGES.iter().find(|p| p.2.contains(&name.trim_start_matches("windows "))|| p.2.contains(&name.as_str())).map(|(name, page, _)| Instant::Settings(name, page))
}

fn zooms(l: &str) -> Option<Instant> {
    let (more, key) = [("zoom in", "ctrl+plus"), ("zoom out", "ctrl+minus")].iter().find_map(|(p, k)| Some((l.strip_prefix(p)?.trim(), *k)))?;
    let n = match more.trim_end_matches(" page").trim_start_matches("on page").trim_start_matches("page").trim() {
        "" | "bit" | "little" | "little bit" | "more" | "slightly" | "again" | "bit more" | "little more" | "once" => 1,
        "lot" | "much" | "much more" | "lot more" => 4,
        "twice" => 2,
        n => pc::as_number(n.strip_suffix(" times")?).filter(|n| (1..=8).contains(n))?,
    };
    Some(Instant::Shortcut(key.into(), if more.is_empty() { 1 } else { n }))
}

/// "Go to the third tab", "tab five" and "the next tab".
/// "Close the second tab": go there first.
fn closes_tab(l: &str) -> Option<Vec<Found>> {
    let there = l.strip_prefix("close ").filter(|t| t.ends_with(" tab") || t.starts_with("tab ")).and_then(tabs)?;
    Some(vec![there.into(), Instant::Tab("ctrl+w", 1).into()])
}

fn tabs(l: &str) -> Option<Instant> {
    const KEYS: [&str; 8] = ["ctrl+1", "ctrl+2", "ctrl+3", "ctrl+4", "ctrl+5", "ctrl+6", "ctrl+7", "ctrl+8"];
    let verbs = ["go to ", "switch to ", "open ", "open up ", "move to ", "jump to ", "show me ", "show ", "take me to ", "go back to ", "change to ", "select ", "click on ", "go on "];
    let name = verbs.iter().find_map(|v| l.strip_prefix(v)).unwrap_or(l);
    let by = |n: usize| KEYS.get(n).map(|k| Instant::Tab(k, 1));
    match name {
        "next tab" | "other tab" | "right tab" | "tab on right" | "tab to right" => return Some(Instant::Tab("ctrl+tab", 1)),
        "previous tab" | "left tab" | "tab on left" | "tab to left" | "tab before" | "tab before one" => return Some(Instant::Tab("ctrl+shift+tab", 1)),
        "last tab" => return Some(Instant::Tab(if name == l { "ctrl+shift+tab" } else { "ctrl+9" }, 1)),
        "switch tab" | "switch tabs" | "change tab" | "change tabs" => return Some(Instant::Tab("ctrl+tab", 1)),
        _ => {}
    }
    if let Some(n) = name.strip_suffix(" tab").and_then(ordinal) {
        return by(n);
    }
    let n = name.strip_prefix("tab number ").or_else(|| name.strip_prefix("tab "))?;
    pc::as_number(n).filter(|n| *n > 0).and_then(|n| by(n as usize - 1))
}

/// "Make it a little bit louder" and "turn the volume down"
fn louder(l: &str) -> Option<Instant> {
    let has = |any: &[&str]| l.split(' ').any(|w| any.contains(&w));
    let by = if has(&["little", "bit", "slightly"]) { 5 } else if has(&["lot", "much", "way"]) { 20 } else { 10 };
    let few: Vec<&str> = l.split(' ').filter(|w| !matches!(*w, "little" | "bit" | "slightly" | "lot" | "much" | "way" | "more" | "even" | "please" | "again" | "just" | "make" | "it"
    | "sound" | "music" | "video" | "audio")).collect();
    let about = l.contains("volume") || l.contains("sound") || l.contains("music") || l.contains("audio");
    let up = match few.join(" ").as_str() {
        "volume up" | "turn up volume" | "turn volume up" | "louder" | "increase volume" | "raise volume" => true,
        "volume down" | "turn down volume" | "turn volume down" | "quieter" | "softer" | "decrease volume" | "lower volume" | "reduce volume" => false,
        "volume" if has(&["more"]) => true,
        "turn up" if about || l.starts_with("turn it") => true,
        "turn down" if about || l.starts_with("turn it") => false,
        "increase" | "raise" if about => true,
        "decrease" | "lower" | "reduce" if about => false,
        _ => return None,
    };
    Some(Instant::Louder(if up { by } else { -by }))
}

fn volume(l: &str) -> Option<Instant> {
    let percent = |n: &str| pc::as_number(n.trim_end_matches("percent").trim()).filter(|n| *n <= 100);
    for before in ["set volume to ", "set volume at ", "turn volume up to ", "turn volume down to ", "turn volume to ", "turn up volume to ", "turn down volume to ", "volume to ",
        "volume at ", "put volume to ", "put volume at ", "change volume to ", "make volume ", "increase volume to ", "decrease volume to ", "lower volume to ", "raise volume to ",
        "reduce volume to ", "volume ", "set volume ", "set sound to ", "turn it up to ", "turn it down to "] {
        if let Some(n) = l.strip_prefix(before).and_then(percent) {
            return Some(Instant::Volume(n as u8));
        }
    }
    let ways = [("turn volume up by ", 1), ("turn up volume by ", 1), ("increase volume by ", 1), ("raise volume by ", 1), ("volume up by ", 1), ("volume up ", 1), ("turn it up by ", 1),
        ("turn volume down by ", -1), ("turn down volume by ", -1), ("decrease volume by ", -1), ("lower volume by ", -1), ("reduce volume by ", -1), ("volume down by ", -1),
        ("volume down ", -1), ("turn it down by ", -1)];
    ways.iter().find_map(|(p, way)| Some(Instant::Louder(way * percent(l.strip_prefix(p)?)? as i32)))
}

/// "Go back two pages" and "undo that three times" are the same step several times.
fn repeats(l: &str) -> Option<Instant> {
    let (words, key) = [("go back ", "alt+left"), ("go forward ", "alt+right"), ("undo it ", "ctrl+z"), ("undo last ", "ctrl+z"), ("undo ", "ctrl+z"), ("redo it ", "ctrl+y"), ("redo ", "ctrl+y")]
        .iter().find_map(|(p, k)| Some((l.strip_prefix(p)?, *k)))?;
    let units = if key.starts_with("ctrl") { [" times", " steps", " changes"] } else { [" times", " steps", " pages"] };
    let n = if words == "twice" { 2 } else { pc::as_number(units.iter().find_map(|u| words.strip_suffix(u))?)? };
    (1..=10).contains(&n).then(|| if key.starts_with("ctrl") { Instant::Shortcut(key.into(), n) } else { Instant::Tab(key, n) })
}

const HOURS: &[&str] = &["hour", "hours", "minute", "minutes", "min", "mins"];

/// "Ten minutes" and "one hour and thirty minutes", and what follows.
fn span(w: &[Word]) -> Option<(u64, usize)> {
    let (mut seconds, mut i) = (0, 0);
    loop {
        if i > 0 && begins(&w[i..], "and a half") {
            return Some((seconds + if w[i - 1].low.starts_with('h') { 1800 } else { 30 }, i + 3));
        }
        if i > 0 && is(w.get(i), &["and"]) && number(&w[i + 1..]).is_some_and(|(_, n)| is(w.get(i + 1 + n), HOURS) || is(w.get(i + 1 + n), &["second", "seconds"])) {
            i += 1;
        }
        let half = begins(&w[i..], "half an hour") || begins(&w[i..], "half hour");
        if half {
            return Some((seconds + 1800, i + if begins(&w[i..], "half hour") { 2 } else { 3 }));
        }
        let Some((n, mut long)) = number(&w[i..]) else { break };
        // "Two and a half minutes"
        let half = begins(&w[i + long..], "and a half");
        long += if half { 3 } else { 0 };
        let unit = match w.get(i + long).map_or("", |w| w.low.as_str()) {
            "second" | "seconds" | "sec" | "secs" => 1,
            "minute" | "minutes" | "min" | "mins" => 60,
            "hour" | "hours" => 3600,
            _ => break,
        };
        (seconds, i) = (seconds + u64::from(n) * unit + if half { unit / 2 } else { 0 }, i + long + 1);
    }
    (seconds > 0).then_some((seconds, i))
}

fn timer(l: &str, w: &[Word]) -> Option<Instant> {
    if !l.contains("timer") && !l.starts_with("remind me") && !l.starts_with("wake me") {
        return None;
    }
    if let Some(r) = behind(w, &["wake me up in", "wake me in", "wake me up after"]) {
        return span(r).filter(|(_, n)| *n == r.len()).map(|(seconds, _)| Instant::Timer(seconds, "wake up".into()));
    }
    let what_for = |w: &[Word]| behind(w, &["to", "for the", "for my", "for", "that", "about", "called"]).map(said);
    if let Some(r) = behind(w, &["set a timer for", "set timer for", "set a timer of", "start a timer for", "set me a timer for", "set the timer for", "set up a timer for",
        "make a timer for", "timer for", "set a timer to", "start timer for", "create a timer for", "put a timer for", "put on a timer for", "timer", "set timer", "set timer to", "set the timer to",
        "set another timer for", "start another timer for", "start the timer for", "another timer for"]) {
        let (seconds, n) = span(r)?;
        let text = if n == r.len() { String::new() } else { what_for(&r[n..])? };
        return Some(Instant::Timer(seconds, text));
    }
    if let Some(r) = behind(w, &["remind me in", "remind me after"]) {
        let (seconds, n) = span(r)?;
        return Some(Instant::Timer(seconds, if n == r.len() { return None } else { what_for(&r[n..])? }));
    }
    if let Some(r) = behind(w, &["remind me to", "remind me about", "remind me that"]) {
        let i = (1..r.len()).rev().find(|&i| is(r.get(i), &["in", "after"]) && span(&r[i + 1..]).is_some_and(|(_, n)| i + 1 + n == r.len()))?;
        return Some(Instant::Timer(span(&r[i + 1..])?.0, said(&r[..i])));
    }
    // "Set a five minute timer" and "ten minute timer for the pasta"
    let r = behind(w, &["set a", "start a", "set", "start", "make a", "give me a", "set me a", "put on a", "create a", "a"]).unwrap_or(w);
    let at = r.iter().position(|w| w.low == "timer")?;
    let (seconds, _) = span(&r[..at]).filter(|(_, n)| *n == at)?;
    Some(Instant::Timer(seconds, if at + 1 == r.len() { String::new() } else { what_for(&r[at + 1..])? }))
}

// ---- The whole request ----

/// Where Autumn writes with her own hand.
const THERE: &[&str] = &["on my screen", "on the screen", "on screen", "on this screen", "to my screen", "to the screen", "in the screen", "on the display", "on my display",
    "on my monitor", "across the screen", "in my screen"];

/// "Right, thank you on my screen" is what "write" sounds like.
fn meant_write(request: &str) -> Option<String> {
    let rest = request.trim_start().get(5..).filter(|_| request.trim_start()[..5].eq_ignore_ascii_case("right"))?;
    let rest = rest.starts_with([',', '.', ' ']).then(|| rest.trim_start_matches([',', '.', ' ']))?;
    let w = words(rest);
    let text = ahead(&w, THERE).filter(|t| !t.is_empty())?;
    let first = matches!(text[0].low.as_str(), "click" | "side" | "half" | "arrow" | "now" | "here" | "there");
    (!first && !order(&w) && !asks(&w)).then(|| format!("Write {rest}"))
}

/// "Play Despacito" for whoever is on YouTube: search for it there.
pub fn on_youtube(request: &str, installed: &[App]) -> Option<Vec<Instant>> {
    let w = words(request);
    let reader = Reader { apps: installed, list: None, tabs: 0, place: Where::default(), last: Some(sites::YOUTUBE), files: false, editor: false, settings: false, inside: false, tab: false, placed: false, window: None };
    Some(reader.plays(&w[lead(&w)..], &Where::default())?.into_iter().map(|f| f.what).collect())
}

/// Everything that is certain about a request, or about the words of it so far.
pub fn plan(request: &str, installed: &[App]) -> Plan {
    let heard = meant_write(request);
    let request = heard.as_deref().unwrap_or(request);
    let whole = || Plan { rest: request.trim().to_string(), ..Plan::default() };
    // "Make the roof blue and the door green" is one wish. "I want" is only
    // politeness in others, but not in "I want the roof red".
    let wants = ["i want ", "i would like ", "i'd like "].iter().any(|p| request.trim_start().to_lowercase().starts_with(p));
    if Dyes::hear(request).is_some_and(|d| d.0.len() > 1 || wants) {
        let all = request.trim().to_string();
        return Plan { steps: vec![Instant::Dye(all.clone())], left: vec![all], ..Plan::default() };
    }
    let w = words(request);
    let mut reader = Reader { apps: installed, list: None, tabs: 0, place: Where::default(), last: None, files: false, editor: false, settings: false, inside: false, tab: false, placed: false, window: None };
    let (mut plan, mut found, mut from) = (Plan::default(), Vec::<Found>::new(), start(&w));
    let mut settled = false;
    let left = |i: usize| request[w[i].at..].trim().to_string();
    let blank = |browser: Option<App>| Found::from(Instant::page(What::Blank, At::Tab, browser));
    while from < w.len() {
        let begin = from + lead(&w[from..]);
        if begin == w.len() {
            break;
        }
        // "Open Chrome so I can work" says no more than "open Chrome".
        if is(w.get(from), &["so"]) && !found.is_empty() && w[from + 1..].iter().find(|w| w.low != "that").is_some_and(|w| matches!(w.low.as_str(), "i" | "we")) {
            settled = true;
            found.iter_mut().for_each(|f| f.over = true);
            break;
        }
        // "Open Chrome, no, Firefox"
        let takes_back = !found.is_empty() && CORRECTS.iter().any(|c| begins(&w[from..], c));
        let tabs = reader.tabs;
        let next = if takes_back { None } else { reader.next(&w, begin) };
        let Some((steps, after, more)) = next else {
            let hedged = w[begin..].iter().any(|w| HEDGES.contains(&w.low.as_str()) || w.low == "first");
            // What cannot be taken back is not done before it is clear why.
            let closes = found.iter().any(|f| matches!(f.what, Instant::Window(Place::Close, _) | Instant::Tab("ctrl+w", _) | Instant::Type(_)));
            // "Open Word and Excel files from yesterday" is about files.
            let sentence = from > 0 && matches!(w[from - 1].stop, Some('.' | '?' | '!'));
            let verbless = !order(&w[begin..]) && !asks(&w[begin..]) && !sentence && !is(w.get(begin), &["in", "on"]);
            if takes_back || verbless || found.is_empty() || ((hedged || closes) && !found[0].what.only_opens()) || found[0].common {
                return whole();
            }
            plan.rest = left(begin);
            break;
        };
        // Nobody has said what the new tabs are for.
        if tabs > 0 && tabs < 100 && reader.tabs == tabs && !steps.is_empty() {
            for _ in 0..tabs {
                found.push(Found { until: begin, over: true, ..blank(None) });
                plan.left.push(left(begin));
            }
            reader.tabs = 0;
        }
        for s in steps {
            // "Facebook and Instagram in Brave"
            if let Instant::Page(Page { browser: Some(b), .. }) = &s.what && !order(&w[begin..]) {
                for f in found.iter_mut().rev() {
                    let Instant::Page(p) = &mut f.what else { break };
                    if p.browser.is_some() || p.at != At::Tab {
                        break;
                    }
                    p.browser = Some(b.clone());
                }
            }
            if !merge(&mut found, &s) {
                found.push(s);
                plan.left.push(left(begin));
            }
            if refuses(&found) {
                // This page can only be searched by hand.
                found.pop();
                plan.left.pop();
                plan.rest = left(begin);
            }
            if let Some(last) = found.last_mut() {
                (last.until, last.over) = (after, more);
                // "Don't Stop Me Now" is a song, but "don't open it" is a wish.
                last.hedged |= hedged(&w[..if last.what.is_free() { begin } else { after }]);
            }
        }
        (from, settled) = (after, more);
        // "Remind me in an hour to save the file and close Chrome": what follows is
        // for later, too. "Set a timer for five minutes and play some music" is not.
        let later = |what: &str| !what.is_empty() || is(w.get(from - 1), &["then", "after", "afterwards", "that"]);
        if from < w.len() && matches!(found.last().map(|f| &f.what), Some(Instant::Timer(_, what)) if later(what)) && !w[begin..from].iter().any(|w| matches!(w.stop, Some('.' | '!' | '?'))) {
            return whole();
        }
        if !plan.rest.is_empty() {
            break;
        }
        reader.last = found.last().and_then(|f| match &f.what {
            Instant::Page(Page { what: What::Url(u), .. }) => sites::all().find(|s| s.home == *u && s.is_searched()),
            Instant::Page(Page { what: What::Search(_, site), .. }) => *site,
            _ => None,
        });
        let last = found.last().map(|f| &f.what);
        reader.files = matches!(last, Some(Instant::Folder(_))) || matches!(last, Some(Instant::Launch(a) | Instant::Switch(a)) if a.name == "File Explorer");
        reader.settings = matches!(last, Some(Instant::Launch(a) | Instant::Switch(a)) if a.name == "Settings");
        reader.inside = match last {
            Some(Instant::Launch(a) | Instant::Switch(a)) => !apps::is_browser(a),
            Some(Instant::Page(p)) => !matches!(p.what, What::Blank),
            _ => false,
        };
        reader.tab = matches!(last, Some(Instant::Tab(..)));
        reader.window = match last {
            Some(Instant::Window(how, Whose::App(_))) if matches!(how, Place::Close | Place::Minimize | Place::Maximize) => Some(*how),
            _ => None,
        };
        reader.placed = matches!(last, Some(Instant::Window(Place::Left | Place::Right | Place::OtherScreen, _)));
        reader.editor = matches!(last, Some(Instant::Launch(a) | Instant::Switch(a)) if matches!(a.name.as_str(), "Notepad" | "Notepad++" | "Word" | "WordPad" | "Microsoft Word" | "Sticky Notes" | "OneNote"));
    }
    if (1..100).contains(&reader.tabs) {
        let browser = reader.place.browser.take();
        for i in 0..reader.tabs {
            let b = Found::from(blank(browser.clone().filter(|_| i == 0)).what);
            if i > 0 || !merge(&mut found, &b) {
                found.push(b);
                plan.left.push(request.trim().to_string());
            }
            // Perhaps they are about to say what these are for: "one for Google ..."
            if let Some(last) = found.last_mut() {
                (last.until, last.hedged) = (w.len(), reader.tabs > 1);
            }
        }
    }
    let Some(first) = found.first() else { return whole() };
    plan.settled = first.exact && (settled || found.len() > 1 || !plan.rest.is_empty());
    plan.sure = first.sure && found.len() == 1;
    // "Open the settings, bluetooth": only whoever sees the screen knows.
    if first.common && (settled || !plan.rest.is_empty() || found.iter().any(|f| !f.what.only_opens())) {
        return whole();
    }
    // The first step is taken from the beginning, with every word that was said.
    if let Some(all) = plan.left.first_mut() {
        *all = request.trim().to_string();
    }
    let known = if plan.rest.is_empty() { found.last().map_or(0, |f| f.until) } else { usize::MAX };
    plan.ripe = found.iter().map(|f| ripe(f, known > f.until, w.len() > 1)).collect();
    plan.base = found.iter_mut().map(|f| f.base.take()).collect();
    plan.steps = found.into_iter().map(|f| f.what).collect();
    plan
}

/// When this may be done. `followed` is true if the words behind it are
/// understood, or are for whoever thinks. A comma behind a single word means
/// little (`more` is false): "Mute, the microphone", "Play, uh, something else".
fn ripe(f: &Found, followed: bool, more: bool) -> Ripe {
    // Behind "search for salt and" there may be pepper, and no other order.
    let over = followed || (f.over && more && !f.what.is_free());
    match f.is_clear() {
        false => Ripe::Later,
        true if f.whole || over => Ripe::Now,
        true if f.what.shows() => Ripe::Paused,
        true => Ripe::Ended,
    }
}

/// "Instead" and "when" say that things are not as simple as they look.
fn hedged(w: &[Word]) -> bool {
    w.iter().any(|w| matches!(w.low.as_str(), "instead" | "after") || HEDGES.contains(&w.low.as_str()))
}

/// Where the request begins. "Woodland can you open Chrome" has a first word
/// that nobody has said.
fn start(w: &[Word]) -> usize {
    const ASKING: &[&str] = &["can you", "could you", "would you", "will you", "i want you to", "please"];
    const NOT_NOISE: &[&str] = &["how", "what", "when", "where", "why", "which", "who", "if", "don't", "not", "never", "whether", "because", "after", "before", "until", "that"];
    if order(&w[lead(w)..]) {
        return 0;
    }
    let from = (1..w.len().min(5)).find(|&i| ASKING.iter().any(|a| begins(&w[i..], a) && order(&w[i + long(a)..])));
    from.filter(|&i| !w[..i].iter().any(|w| NOT_NOISE.contains(&w.low.as_str()) || ORDERS.contains(&w.low.as_str()) || OTHERS.contains(&w.low.as_str()))).unwrap_or(0)
}

/// Two orders that are one step: "open Brave", "go to YouTube" and "search for
/// lo-fi". Returns false if the second is a step of its own.
fn merge(found: &mut [Found], next: &Found) -> bool {
    let Some(last) = found.last_mut() else { return false };
    // "Open File Explorer and go to downloads"
    if let (Instant::Launch(a) | Instant::Switch(a), Instant::Folder(f)) = (&last.what, &next.what) && a.name == "File Explorer" {
        *last = Found { sure: next.sure, whole: next.whole, exact: last.exact && next.exact, ..Instant::Folder(f.clone()).into() };
        return true;
    }
    if matches!((&last.what, &next.what), (Instant::Launch(a) | Instant::Switch(a), Instant::Settings(..)) if a.name == "Settings") {
        *last = Found { what: next.what.clone(), ..Found::from(Instant::Browser) };
        return true;
    }
    let Instant::Page(new) = &next.what else { return false };
    let same = |b: &Option<App>, old: Option<&App>| b.as_ref().is_none_or(|b| old.is_some_and(|o| o.name == b.name));
    let merged = match &last.what {
        Instant::Launch(b) | Instant::Switch(b) if apps::is_browser(b) && same(&new.browser, Some(b)) => Page { what: new.what.clone(),
            at: if new.at == At::Here { At::Tab } else { new.at }, browser: Some(b.clone()) },
        Instant::Browser if new.browser.is_none() => Page { at: if new.at == At::Here { At::Tab } else { new.at }, ..new.clone() },
        Instant::Page(old) if old.what == What::Blank && new.what != What::Blank && new.at != At::Window && same(&new.browser, old.browser.as_ref()) && (new.at == At::Here || matches!(old.at, At::Window
        | At::Private)) => Page { what: new.what.clone(), ..old.clone() },
        // "Go to YouTube and search for lo-fi"
        Instant::Page(old) if new.at == At::Here && new.browser.is_none() => match (&old.what, &new.what) {
            (What::Url(u), What::Search(words, site)) => {
                let there = sites::all().find(|s| s.home == *u && s.is_searched());
                match (there, site) {
                    (Some(s), None) => Page { what: What::Search(words.clone(), Some(s)), ..old.clone() },
                    (Some(s), Some(t)) if s.name() == t.name() => Page { what: new.what.clone(), ..old.clone() },
                    _ => return false,
                }
            }
            _ => return false,
        },
        _ => return false,
    };
    let base = last.is_clear().then(|| last.what.clone());
    *last = Found { sure: next.sure, whole: next.whole, exact: last.exact && next.exact, base, ..Instant::Page(merged).into() };
    true
}

/// True if the last step is a search in a page that has no address for that.
fn refuses(found: &[Found]) -> bool {
    let [.., Found { what: Instant::Page(old), .. }, Found { what: Instant::Page(new), .. }] = found else { return false };
    matches!((&old.what, &new.what, new.at), (What::Url(_), What::Search(_, None), At::Here))
}

/// The pages at the beginning of these steps that one browser can open in new
/// tabs, all at the same time.
pub fn together(steps: &[Instant]) -> Vec<Page> {
    let mut all: Vec<Page> = Vec::new();
    for s in steps {
        match s {
            Instant::Page(p) if p.at == At::Tab && !matches!(p.what, What::Blank | What::Search(_,
                None)) && (all.is_empty() || p.browser.as_ref().is_none_or(|b| all[0].browser.as_ref().is_some_and(|a| a.name == b.name))) => all.push(p.clone()),
            _ => break,
        }
    }
    all
}

/// True for the title of a browser that shows nothing yet.
pub fn is_blank(title: &str) -> bool {
    let title = title.replace('\u{200b}', "").replace('\u{2014}', "-").to_lowercase();
    let page = title.split(" - ").next().unwrap_or_default().trim();
    matches!(page, "new tab" | "neuer tab" | "speed dial" | "start page" | "startpage" | "start" | "new private tab" | "new inprivate tab" | "new incognito tab" | "about:blank"
    | "mozilla firefox" | "google chrome" | "brave") || page.starts_with("new tab and ")
}

#[cfg(test)]
mod tests {
    use super::*;

    const FEW: &[&str] = &["Paint", "Paint 3D", "Google Chrome", "Notepad", "Movies and TV", "Spotify", "Settings", "Visual Studio Code", "PdfCraft", "Command Prompt", "Uninstall"];

    fn few(s: &str) -> Plan {
        plan(s, &apps::pretend(FEW))
    }

    /// All steps in words, then what is left after a ">". Only "?" if somebody
    /// has to think about all of it.
    fn told(p: &Plan) -> String {
        let steps: Vec<String> = p.steps.iter().map(Instant::to_string).collect();
        assert!(p.steps.len() == p.left.len() && p.left.iter().all(|l| !l.is_empty()), "{p:?}");
        match (steps.is_empty(), p.rest.is_empty()) {
            (true, _) => "?".into(),
            (_, true) => steps.join("; "),
            _ => format!("{} > {}", steps.join("; "), p.rest),
        }
    }

    /// Compares them all, because one mistake often explains another.
    fn check(table: &[(&str, &str)]) {
        let apps = apps::pretend(apps::MANY);
        let wrong: Vec<String> = table.iter().filter_map(|(s, wanted)| Some(told(&plan(s, &apps))).filter(|t| t != wanted).map(|t| format!("{s}\n      is: {t}\n  wanted: {wanted}"))).collect();
        assert!(wrong.is_empty(), "{} of {} are wrong:\n{}", wrong.len(), table.len(), wrong.join("\n"));
    }

    #[test]
    fn joins_two_parts_of_a_sentence() {
        for (first, rest, all) in [
            ("Set a timer for", "Five minutes.", "Set a timer for five minutes."), ("Write a mail to\u{2026}", "Peter.", "Write a mail to Peter."), ("Open Paint and.", "The calculator", "Open Paint and the calculator"),
            ("I think", "I'm done", "I think I'm done"), ("", "Yes", "Yes"), ("Go to", "", "Go to"), ("Say", "\u{C9}t\u{E9}", "Say \u{C9}t\u{E9}"),
        ] {
            assert_eq!(join(first, rest), all);
        }
    }

    /// The app that is opened while the user still speaks, and whether more follows.
    fn first(s: &str) -> Option<(String, bool)> {
        let p = few(s);
        match p.first(false).first() {
            Some(Instant::Launch(a)) => Some((a.name.clone(), !p.rest.is_empty() || p.steps.len() > 1)),
            _ => None,
        }
    }

    #[test]
    fn the_app_is_known_before_the_sentence_ends() {
        for s in ["Open up the paint and", "open the paint and", "Uh, can you open up a paint, and", "Okay, so open Paint then", "Please open paint,"] {
            assert_eq!(first(s), Some(("Paint".into(), false)), "{s}");
        }
        for s in ["Open up the paint and draw a hut.", "Open Paint. Draw a hut.", "open paint to draw a hut", "Hey Autumn, start paint and then draw", "Run paint and draw a hut"] {
            assert_eq!(first(s), Some(("Paint".into(), true)), "{s}");
        }
        assert_eq!(first("Uh, can you open up a Chrome and search for"), Some(("Google Chrome".into(), true)));
        // Said quickly, "paint" sounds like this.
        assert_eq!(first("Okay, open up the pane and draw a hut"), Some(("Paint".into(), true)));
        assert_eq!(first("Open up the pain and"), Some(("Paint".into(), false)));
        assert_eq!(first("Open up Chrome browser and search for"), Some(("Google Chrome".into(), true)));
        // Not certain yet: the name may go on.
        for s in ["Open up the", "Open up the paint", "Open pain", "open movies and", "Open Paint, no", "Close Paint and"] {
            assert_eq!(first(s), None, "{s}");
        }
        // Pages are opened early only if nothing else goes away for them.
        let apps = apps::pretend(apps::MANY);
        let early = |s: &str, pause: bool| plan(s, &apps).first(pause).first().map(Instant::to_string);
        assert_eq!(early("Open YouTube", false), None);
        assert_eq!(early("Open YouTube", true).as_deref(), Some("open https://www.youtube.com in a new tab"));
        assert_eq!(early("open up a bridge browser", true).as_deref(), Some("open Brave"));
        assert_eq!(early("In one tab open Facebook, in another tab open", false).as_deref(), Some("open https://www.facebook.com in a new tab"));
        for s in ["go to YouTube", "search for cats", "open the settings", "scroll down", "close this window", "open a new tab", "type hello"] {
            assert_eq!(early(s, true), None, "{s}");
        }
    }

    #[test]
    fn puts_right_what_is_known_to_be_misheard() {
        for (said, meant) in [
            ("Draw a HUD", "Draw a hut"),
            ("Okay, open up the paint and draw me a hud.", "Okay, open up the paint and draw me a hut."),
            ("Draw a house, a tree and a little HUD, and a man next to the HUD", "Draw a house, a tree and a little hut, and a man next to the hut"),
            ("Draw a \u{fc}ber cool sun and another HUD", "Draw a \u{fc}ber cool sun and another hut"),
            ("Draw a nice little HUD", "Draw a nice little hut"),
            ("Draw a blue HUD and write my name under the HUD", "Draw a blue hut and write my name under the hut"),
        ] {
            assert_eq!(as_heard(said, false), meant);
        }
        for s in [
            "Open the HUD", "Draw Hudson bay", "Draw a hut", "", "HUD", "Write that the HUD should draw the altitude", "Draw up a letter to HUD about my lease",
            "Search YouTube for how to draw a HUD", "Draw a HUD for my racing game", "Draw a line and send it to HUD",
        ] {
            assert_eq!(as_heard(s, false), s);
        }
        // Answers, and what is said during a drawing or after it.
        for (said, meant) in [("A HUD.", "A hut."), ("HUD", "hut"), ("No, a hud", "No, a hut"), ("Now make the HUD red", "Now make the hut red"), ("Write my name under the HUD", "Write my name under the hut")] {
            assert_eq!(as_heard(said, true), meant);
        }
        for s in ["A HUD, a heads-up display", "Search Google for the HUD office", "Send it to HUD", "Type HUD", "Write an email about the HUD office", "Make the roof red"] {
            assert_eq!(as_heard(s, true), s);
        }
    }

    #[test]
    fn whole_requests_that_only_open_something() {
        for s in ["Open up the paint.", "open the Paint", "Can you open Paint for me please?", "Um, open paint now.", "Run Paint", "Okay, open up the pane", "Open the pane"] {
            assert_eq!(told(&few(s)), "open Paint", "{s}");
        }
        // A pause in "Open Notepad ... plus plus" must not open Notepad.
        let sure = |s: &str| plan(s, &apps::pretend(&["Paint", "Paintbrush", "Notepad", "Notepad++", "Firefox", "Firefox Private Browsing"])).sure;
        assert!(sure("Open up the paint") && sure("Open Firefox") && !sure("Open Notepad") && !sure("Open Google") && sure("Open YouTube"));
        for (s, what, sure) in [
            ("open movies and tv", "open Movies and TV", true), ("open spot", "open Spotify", false), ("Open my Downloads folder", "open Downloads", true),
            ("open YouTube", "open https://www.youtube.com in a new tab", true),
            ("go to github.com/Rust-lang/Rust", "open https://github.com/Rust-lang/Rust", false), ("go to my downloads folder", "open Downloads", true),
            // The end of the sentence may still say in which program.
            ("open the settings", "open Settings", false), ("open downloads", "open Downloads", false),
        ] {
            let p = few(s);
            assert_eq!((told(&p).as_str(), p.sure), (what, sure), "{s}");
        }
    }

    #[test]
    fn as_it_was_heard() {
        check(&[
            ("Okay, uh, let's do some can you open up uh Chrome", "open Google Chrome"), ("Quickly scroll down", "scroll down 5"), ("Can you open a new tab", "open a new tab"),
            ("Uh okay can you open up a new tab", "open a new tab"), ("Okay open open new tab", "open a new tab"),
            ("Uh search for tetra call line", "search for \"tetra call line\""), ("Yeah, search for address online", "search for \"address online\""),
            ("In Chrome search for a game", "search for \"a game\" in Google Chrome"), ("Go go back man", "press alt+left in the browser"),
            // These are answered in `chat`.
            ("Do you know how many uh monitors I have", "?"), ("can you see both of my displays", "?"), ("Okay, tell me which model you are currently using", "?"),
            ("Can you tell me which model you are using right now", "?"), ("tell me which model you are working", "?"), ("Hey, which model are you currently using", "?"),
            ("Can you switch it to the nine billion parameter one", "?"),
            ("I'm talking about Edge Browser", "open Microsoft Edge"), ("Open up our Edge browser", "open Microsoft Edge"), ("Yeah, like that full screen", "go to full screen"),
            ("The new tab search for Yahoo", "search for \"Yahoo\" in a new tab"), ("Okay, can you open up a new tab", "open a new tab"),
            ("Search for Yahoo search engine", "search for \"Yahoo search engine\""), ("Okay, close that browser", "close: the browser"),
            ("Open up a new tab which is YouTube dot com", "open https://www.youtube.com in a new tab"), ("Can you scroll down a little bit", "scroll down 2"),
            ("I want you to open up a new tab in a Brave browser and I want you to search for tech events happening in Toronto", "search for \"tech events happening in Toronto\" in a new tab in Brave"),
            ("can you write thank you on my screen", "write \"thank you\" on the screen"), ("Right, thank you on my screen", "write \"thank you\" on the screen"),
            ("Right hello world on the screen.", "write \"hello world\" on the screen"), ("Yeah, can you open up a brave", "open Brave"), ("Uh, go to YouTube", "open https://www.youtube.com"),
            ("Can you open up the first video in another tab the second video in another tab and uh fourth video in another",
            "on the screen: open up the first video in another tab the second video in another tab and fourth video in another"),
            ("open up a Google Chrome", "open Google Chrome"), ("Search Ada Lovelace on Google", "search Google for \"Ada Lovelace\""), ("Can you open up a bridge browser", "open Brave"),
            ("Okay, can you open up a Chrome browser for me", "open Google Chrome"),
            ("Okay, uh, in one tab go to Facebook dot com in another tab open up the YouTube", "open https://www.facebook.com in a new tab; open https://www.youtube.com in a new tab"),
            ("Uh click on the video button videos in the Youtube", "on the screen: click on the video button videos in the Youtube"),
            (
                "They open up a Chrome browser and in a Chrome open up three tab one is for Google, the other one is for Facebook and the third one is for YouTube",
                "open https://www.google.com in a new tab in Google Chrome; open https://www.facebook.com in a new tab; open https://www.youtube.com in a new tab",
            ),
            ("Can you open up a video in the YouTube any random video",
            "on the screen: open up a video in the YouTube any random video"), ("Okay, uh, can you tell me what is the weather in Doubling", "?"), ("I think open up uh VLC player",
            "open VLC media player"),
            ("Uh just open up file explorer", "open File Explorer"), ("Uh go to dra D drive", "open D:\\"), ("Woodland can you open up our File Explorer", "open File Explorer"),
            ("No open up of Firefox", "open Firefox"), ("Can you open up a firebox", "open Firefox"),
            ("I told you to open up a Firefox browser", "open Firefox"), ("Okay, let's do some work uh open up a iron box browser", "open Firefox"),
            ("Okay, click on the title which says he is ready to do anything for this job", "on the screen: click on the title which says he is ready to do anything for this job"),
        ]);
        // What she can draw by heart, only `stencils` knows.
        let p = plan("can you open up uh paint and draw uh small can ray for me", &apps::pretend(apps::MANY));
        assert!(told(&p) == "open Paint > draw uh small can ray for me" || told(&p).starts_with("open Paint; draw small can ray"), "{p:?}");
    }

    #[test]
    fn programs_and_folders() {
        check(&[
            ("Open Spotify", "open Spotify"), ("launch notepad plus plus", "open Notepad++"), ("Could you please start Discord for me", "open Discord"),
            ("open chrome and firefox", "open Google Chrome; open Firefox"), ("Open Word, Excel and PowerPoint please", "open Word; open Excel; open PowerPoint"),
            ("open the calculator please", "open Calculator"), ("Open another Chrome", "open a new window in Google Chrome"), ("open a new notepad", "open Notepad"),
            ("open up steam man", "open Steam"), ("start obs", "open OBS Studio"), ("open task manager", "open Task Manager"), ("open vs code", "open Visual Studio Code"),
            ("open the movies and tv app", "open Movies & TV"),
            ("Open the crome browser", "open Google Chrome"), ("open up a rave browser", "open Brave"), ("open breath browser", "open Brave"), ("open the browser", "open the browser"),
            ("Can you open up my browser bro", "open the browser"), ("switch to Discord", "switch to Discord"),
            ("go to Spotify", "switch to Spotify"), ("go back to chrome", "switch to Google Chrome"), ("open premiere pro", "open Adobe Premiere Pro 2026"),
            ("bring up teams", "open Microsoft Teams"), ("open chat gpt", "open ChatGPT"), ("open up a chat gbt", "open ChatGPT"), ("open H browser", "open Microsoft Edge"),
            ("run paint", "open Paint"), ("open note pad", "open Notepad"),
            ("open up VLC and Spotify and Discord", "open VLC media player; open Spotify; open Discord"), ("open Chrome so I can work", "open Google Chrome"), ("hey open up uh, Discord, please", "open Discord"),
            ("open my downloads folder", "open Downloads"), ("open downloads", "open Downloads"), ("open the documents folder", "open Documents"), ("go to the D drive", "open D:\\"),
            ("go to the sea drive", "open C:\\"), ("open my computer", "open this PC"), ("Open Y five settings", "open the Wi-Fi settings"), ("open drive C", "open C:\\"),
            ("open the recycle bin", "open the recycle bin"), ("open this PC", "open this PC"),
            ("open bluetooth settings", "open the Bluetooth settings"), ("open the settings for wifi", "open the Wi-Fi settings"), ("go to display settings", "open the display settings"),
            ("open windows update", "open the update settings"), ("open settings", "open Settings"), ("open up the settings and go to display", "open the display settings"),
            ("open the D drive in file explorer", "open D:\\"), ("go to the Notepad window", "switch to Notepad"), ("switch to the budget window", "switch to the window \"budget\""),
            ("Switch to the other window", "press alt+tab"),
            // The rest is for somebody who thinks.
            ("open notepad and write a poem about rain", "open Notepad > write a poem about rain"), ("open chrome and tell me a joke",
            "open Google Chrome > tell me a joke"), ("Open Spotify, then delete my playlist", "open Spotify > delete my playlist"),
            ("open spotify and play some jazz", "open Spotify; on the screen: play some jazz"), ("open notepad and type hello world",
            "open Notepad; type \"hello world\""), ("open up Discord and send a message to Peter", "open Discord > send a message to Peter"),
            ("open notepad and write hello world", "open Notepad; type \"hello world\""), ("open word and write essay about climate change",
            "open Word > write essay about climate change"), ("open notepad and type my name is Peter", "open Notepad; type \"my name is Peter\""),
            ("open up a file explorer and go to downloads", "open Downloads"), ("open file explorer and go to the D drive", "open D:\\"), ("switch to the browser", "open the browser"),
            ("open both Chrome and Firefox", "open Google Chrome; open Firefox"), ("open Word, Excel and Paint", "open Word; open Excel; open Paint"),
            ("open Chrome, then Spotify, and finally Discord", "open Google Chrome; open Spotify; open Discord"),
            ("close the browser and open up paint", "close: the browser; open Paint"), ("open calculator and calculate five plus five",
            "open Calculator > calculate five plus five"), ("Open Chrome. What's the weather in Paris?", "open Google Chrome > What's the weather in Paris?"),
            ("open Chrome, no, Firefox", "?"), ("open Chrome or Firefox", "?"), ("open mail and delete the last one", "?"), ("open calendar and add a meeting", "?"),
        ]);
    }

    #[test]
    fn pages_tabs_and_searches() {
        check(&[
            ("open Facebook", "open https://www.facebook.com in a new tab"), ("open youtube in brave", "open https://www.youtube.com in a new tab in Brave"),
            ("go to netflix", "open https://www.netflix.com"), ("open gmail and youtube", "open https://mail.google.com in a new tab; open https://www.youtube.com in a new tab"),
            ("go to whatsapp web", "open https://web.whatsapp.com"), ("open instagram in a new window", "open https://www.instagram.com in a new window"),
            ("open x", "open https://x.com in a new tab"), ("open the chatgpt website", "open https://chatgpt.com in a new tab"),
            ("open chatgpt in chrome", "open https://chatgpt.com in a new tab in Google Chrome"),
            ("open claude dot ai", "open https://claude.ai in a new tab"), ("go to the BBC website", "open https://www.bbc.com"), ("take me to amazon", "open https://www.amazon.com"),
            ("open my google calendar", "open https://calendar.google.com in a new tab"), ("go to example dot org", "open https://example.org"),
            ("In the Brave browser go to reddit", "open https://www.reddit.com in Brave"), ("open up you too", "open https://www.youtube.com in a new tab"),
            ("open yahoo mail", "open https://mail.yahoo.com in a new tab"), ("open face book", "open https://www.facebook.com in a new tab"),
            ("go to stack overflow", "open https://stackoverflow.com"),
            // Searches
            ("search youtube for lo-fi beats", "search YouTube for \"lo-fi beats\""), ("search for cats on youtube", "search YouTube for \"cats\""),
            ("google the weather in paris", "search Google for \"the weather in paris\""), ("look up flights to Delhi", "search for \"flights to Delhi\""),
            ("search for cats and dogs", "search for \"cats and dogs\""),
            ("search google for cats and dogs", "search Google for \"cats and dogs\""), ("open youtube and search for lo-fi", "search YouTube for \"lo-fi\" in a new tab"),
            ("go to youtube and search for relaxing music", "search YouTube for \"relaxing music\""),
            ("open youtube and find a rust tutorial", "search YouTube for \"a rust tutorial\" in a new tab"),
            ("open Brave, go to YouTube and search for lo-fi", "search YouTube for \"lo-fi\" in a new tab in Brave"),
            ("open a new tab and search for the weather", "search for \"the weather\" in a new tab"), ("search for shoes, size 10 on amazon please", "search Amazon for \"shoes, size 10\""),
            ("search for spinning tops", "search for \"spinning tops\""),
            ("open chrome and search for cheap flights and open the first result",
            "search for \"cheap flights\" in a new tab in Google Chrome; on the screen: open the first result"), ("go to google and type best phones",
            "search Google for \"best phones\""), ("Can you search on Google for the best laptop please", "search Google for \"the best laptop\""),
            ("search for best restaurants in Toronto in Chrome", "search for \"best restaurants in Toronto\" in Google Chrome"),
            ("find cheap flights on google", "search Google for \"cheap flights\""), ("open a new tab to search for cats", "search for \"cats\" in a new tab"),
            ("search for flights and then scroll down", "search for \"flights\"; scroll down 5"),
            ("Okay, uh, can you open up the YouTube and search for uh jazz songs", "search YouTube for \"jazz songs\" in a new tab"), ("Open up the Chrome and go to the Gmail",
            "open https://mail.google.com in a new tab in Google Chrome"), ("Can you go to the Instagram", "open https://www.instagram.com"),
            ("Open up a Chrome and open up a YouTube", "open https://www.youtube.com in a new tab in Google Chrome"), ("Can you search for uh weather in Toronto",
            "search for \"weather in Toronto\""), ("Search YouTube for how to make butter chicken and play the first video",
            "search YouTube for \"how to make butter chicken\"; on the screen: play the first video"),
            ("search in google best phones", "search Google for \"best phones\""), ("go on google and search for news", "search Google for \"news\""),
            ("search how to tie a tie", "search for \"how to tie a tie\""), ("can you look up the score of the game", "search for \"the score of the game\""),
            ("go to youtube and show me cat videos", "search YouTube for \"cat videos\""),
            ("go to amazon and search for wireless headphones under 100 dollars and open the first one",
            "search Amazon for \"wireless headphones under 100 dollars\"; on the screen: open the first one"), ("open weather dot com",
            "open https://weather.com in a new tab"), ("on youtube search for cats", "search YouTube for \"cats\""),
            ("open Google, Facebook and YouTube",
            "open https://www.google.com in a new tab; open https://www.facebook.com in a new tab; open https://www.youtube.com in a new tab"), ("open youtube in a new tab and gmail in another tab",
            "open https://www.youtube.com in a new tab; open https://mail.google.com in a new tab"),
            ("YouTube search how to cook biryani", "search YouTube for \"how to cook biryani\""), ("Can you play some lo-fi music on YouTube",
            "search YouTube for \"lo-fi music\" in a new tab; on the screen: play the first video"), ("Find hotels in Goa on booking dot com", "search Booking for \"hotels in Goa\""),
            ("Open Facebook and Instagram in Brave",
            "open https://www.facebook.com in a new tab in Brave; open https://www.instagram.com in a new tab in Brave"), ("Open Facebook in Brave and Instagram in Chrome",
            "open https://www.facebook.com in a new tab in Brave; open https://www.instagram.com in a new tab in Google Chrome"),
            ("Can you open up the Google in one tab and in the another tab YouTube",
            "open https://www.google.com in a new tab; open https://www.youtube.com in a new tab"), ("switch to the YouTube tab", "on the screen: click on the YouTube tab"),
            ("Close this tab and open a new one", "press ctrl+w in the browser; open a new tab"), ("Okay go to the first tab and close it", "press ctrl+1 in the browser; press ctrl+w in the browser"),
            ("Can you search for the news in my browser", "search for \"the news\""), ("Open Chrome and go to github.com slash rust-lang",
            "open https://github.com/rust-lang in a new tab in Google Chrome"), ("Open Google Maps and show me the way to Toronto",
            "search Google Maps for \"the way to Toronto\" in a new tab"),
            ("give me directions to Union Station please", "search Google Maps for \"the way to Union Station\" in a new tab"), ("Open incognito mode", "open a private window"),
            ("Open the YouTube app", "open https://www.youtube.com in a new tab"), ("Yo open up YouTube", "open https://www.youtube.com in a new tab"),
            ("In the first tab open Google and in the second tab open Facebook", "open https://www.google.com in a new tab; open https://www.facebook.com in a new tab"),
            ("Open up two tabs of YouTube", "open https://www.youtube.com in a new tab; open https://www.youtube.com in a new tab"), ("Close YouTube", "close: YouTube"),
            ("Close the Gmail tab", "close: Gmail"),
            ("play despacito on youtube", "search YouTube for \"despacito\" in a new tab; on the screen: play the first video"), ("open gmail and search for invoices",
            "open https://mail.google.com in a new tab > search for invoices"), ("find rain on this page", "find \"rain\" in the page"),
            // Tabs and windows of a browser
            ("new tab", "open a new tab"), ("open three tabs", "open a new tab; open a new tab; open a new tab"), ("open up two tabs one for google and one for youtube",
            "open https://www.google.com in a new tab; open https://www.youtube.com in a new tab"),
            ("open three taps one with facebook one with instagram and one with twitter", "open https://www.facebook.com in a new tab; open https://www.instagram.com in a new tab; open https://x.com in a new tab"),
            ("open up another tap", "open a new tab"), ("Can you open YouTube in another tab and search for music", "search YouTube for \"music\" in a new tab"),
            ("open two new tabs in brave", "open a new tab in Brave; open a new tab"), ("open a new tab with YouTube", "open https://www.youtube.com in a new tab"),
            ("open a new youtube tab", "open https://www.youtube.com in a new tab"),
            ("open Chrome and three tabs: Google, Facebook and YouTube",
            "open https://www.google.com in a new tab in Google Chrome; open https://www.facebook.com in a new tab; open https://www.youtube.com in a new tab"),
            ("in one tab go to facebook dot com, in another tab open YouTube", "open https://www.facebook.com in a new tab; open https://www.youtube.com in a new tab"),
            ("open a new window", "open a new window"), ("open a new chrome window", "open a new window in Google Chrome"), ("open an incognito window", "open a private window"),
            ("open a private window in brave", "open a private window in Brave"), ("close the tab", "press ctrl+w in the browser"), ("go to the second tab", "press ctrl+2 in the browser"),
            ("switch to the last tab", "press ctrl+9 in the browser"), ("next tab please", "press ctrl+tab in the browser"), ("go to tab number four", "press ctrl+4 in the browser"),
            ("Go back to the previous tab", "press ctrl+shift+tab in the browser"), ("reopen the closed tab", "press ctrl+shift+t in the browser"),
            ("refresh the page", "press f5 in the browser"), ("go back two pages", "press alt+left 2 times in the browser"), ("go forward", "press alt+right in the browser"),
        ]);
    }

    #[test]
    fn everything_else_in_words() {
        check(&[
            ("scroll up", "scroll up 5"), ("scroll down a lot", "scroll down 15"), ("scroll to the bottom", "scroll to the bottom"), ("scroll down three times", "scroll down 15"),
            ("go to the top of the page", "scroll to the top"), ("scroll down the page a little", "scroll down 2"), ("scroll all the way up", "scroll to the top"),
            ("scroll more down", "scroll down 5"), ("scroll down please a bit more", "scroll down 2"), ("scroll down by two pages", "scroll down 10"),
            ("can you scroll up man", "scroll up 5"), ("stroll down a bit", "scroll down 2"), ("go down a little", "scroll down 2"), ("keep scrolling", "scroll down 5"),
            ("scroll to the top please", "scroll to the top"), ("zoom in", "press ctrl+plus"), ("zoom out a bit", "press ctrl+minus"), ("zoom in three times", "press ctrl+plus 3 times"),
            ("reset the zoom", "press ctrl+0"),
            ("minimize this window", "minimize: this window"), ("maximize chrome", "maximize: Google Chrome"), ("snap the window to the left", "put on the left: this window"),
            ("move notepad to the other screen", "put on the other screen: Notepad"), ("put chrome on the left side of the screen", "put on the left: Google Chrome"),
            ("Put Chrome on the left and Notepad on the right", "put on the left: Google Chrome; put on the right: Notepad"),
            ("Put this on my other screen", "put on the other screen: this window"),
            ("close spotify", "close: Spotify"), ("close the window please", "close: this window"), ("make the window bigger", "maximize: this window"),
            ("minimize everything", "press win+d"), ("show me the desktop", "press win+d"), ("move it to the other monitor", "put on the other screen: this window"),
            ("close Chrome and open Firefox", "close: Google Chrome; open Firefox"), ("Close Spotify, Discord and Paint", "close: Spotify; close: Discord; close: Paint"),
            ("make it full screen", "go to full screen"), ("exit full screen", "leave full screen"),
            ("set the volume to 30 percent", "set the volume to 30 percent"), ("Can you turn the volume down to twenty five percent?", "set the volume to 25 percent"),
            ("volume up please", "turn the volume up by 10"), ("turn it down a little bit", "turn the volume down by 5"), ("volume up by 20", "turn the volume up by 20"),
            ("can you make it a little bit louder", "turn the volume up by 5"), ("increase the volume", "turn the volume up by 10"),
            ("turn the music down a lot", "turn the volume down by 20"), ("mute", "mute the sound"), ("unmute the sound", "turn the sound on"),
            ("pause the video", "pause"), ("play some music", "play"), ("next song", "press nexttrack"), ("take a screenshot", "press win+printscreen"),
            ("press enter", "press enter"), ("press control shift t", "press ctrl+shift+t"), ("hit escape", "press esc"), ("press the down arrow three times", "press down 3 times"),
            ("press f five", "press f5"), ("Press Control and C", "press ctrl+c"), ("press the play button", "on the screen: press the play button"),
            ("Can you press the space bar", "press space"), ("hit enter bro", "press enter"), ("Type hello in the search box", "on the screen: click on the search box; type \"hello\""),
            ("press OK", "on the screen: press OK"), ("Go to the D drive and open the games folder", "open D:\\; on the screen: open the games folder"),
            ("Open the folder called projects", "on the screen: Open the folder called projects"),
            ("Bring Chrome to the front", "switch to Google Chrome"), ("Show me the browser", "open the browser"), ("Pause the YouTube video", "pause"),
            ("Play the previous track", "press prevtrack"), ("Press the windows key and type notepad", "press win; type \"notepad\""),
            ("Click on search and type cats", "on the screen: Click on search; type \"cats\""), ("right click on the desktop", "on the screen: right click on the desktop"),
            ("copy that", "press ctrl+c"), ("paste it here", "press ctrl+v"), ("undo that", "press ctrl+z"), ("undo the last thing", "press ctrl+z"), ("Take that back.", "press ctrl+z"), ("that's wrong, undo it", "press ctrl+z"), ("I want the roof red", "I want the roof red"), ("select all", "press ctrl+a"),
            ("Select all, copy, open Notepad and paste", "press ctrl+a; press ctrl+c; open Notepad; press ctrl+v"), ("select all and copy", "press ctrl+a; press ctrl+c"),
            ("Okay, save it.", "press ctrl+s"),
            ("type hello world", "type \"hello world\""), ("Type Hello, how are you? and press enter", "type \"Hello, how are you\"; press enter"),
            ("type the word banana", "type \"banana\""), ("write good morning on the screen", "write \"good morning\" on the screen"),
            ("write on my screen see you later", "write \"see you later\" on the screen"), ("clear the screen", "clear the screen"),
            ("click save", "on the screen: click save"), ("play the third one", "on the screen: play the third one"),
            ("Open the first, second and fourth video in new tabs", "on the screen: Open the first, second and fourth video in new tabs"),
            ("open the video about cats", "on the screen: open the video about cats"), ("play the second video", "on the screen: play the second video"),
            ("Can you open the second link", "on the screen: open the second link"), ("play the next video", "on the screen: play the next video"),
            ("open the first video and the third video in new tabs", "on the screen: open the first video and the third video in new tabs"),
            ("click on number three", "on the screen: click on number three"), ("skip the ad", "on the screen: click skip"),
            ("set a timer for ten minutes", "set a timer for 600 seconds"), ("set a five minute timer", "set a timer for 300 seconds"),
            ("remind me in half an hour to call mom", "set a timer for 1800 seconds: call mom"), ("remind me to drink water in twenty minutes", "set a timer for 1200 seconds: drink water"),
            ("set a timer for one hour and thirty minutes", "set a timer for 5400 seconds"), ("wake me up in an hour and a half", "set a timer for 5400 seconds: wake up"),
            ("scroll down and then click on the login button", "scroll down 5; on the screen: click on the login button"), ("go back and scroll down", "press alt+left in the browser; scroll down 5"),
            ("Set timer 5 minutes", "set a timer for 300 seconds"), ("10 minute timer", "set a timer for 600 seconds"),
            ("Set a 10 minute timer for the pasta", "set a timer for 600 seconds: pasta"), ("Set another timer for ten minutes", "set a timer for 600 seconds"),
            ("Set the timer to ten minutes", "set a timer for 600 seconds"), ("Set a timer for two and a half minutes", "set a timer for 150 seconds"),
            ("Set a timer for one and a half hours", "set a timer for 5400 seconds"), ("Undo twice", "press ctrl+z 2 times"), ("Undo that three times", "press ctrl+z 3 times"),
            ("Undo the last two changes", "press ctrl+z 2 times"), ("Go back two pages", "press alt+left 2 times in the browser"),
            ("Close the second tab", "press ctrl+2 in the browser; press ctrl+w in the browser"), ("Turn it up to 80", "set the volume to 80 percent"),
            ("Scroll down one page", "scroll down 5"), ("Turn off the music", "pause"), ("Next video", "on the screen: click next"),
            ("Open Microsoft Word", "open Word"), ("Open a new window", "open a new window"),
        ]);
    }

    #[test]
    fn what_cannot_be_told_apart_goes_to_the_model() {
        let apps = apps::pretend(apps::MANY);
        // What comes after a timer is for later, dictated words may sound like an
        // order, and a question is none.
        for s in ["Remind me in an hour to save the file and close Chrome", "Set a timer for ten minutes and then close Chrome", "Remind me in ten minutes to send the mail to Peter and close Word",
            "Type I will finish it today and close the tab", "Type don't forget to lock the door and close the window", "Search for how to save a file and close the window",
            "Type hello, no wait, type hi", "Search for flights to Paris, sorry, Rome", "Can I close Chrome?", "Can I close this tab?", "Can I press delete", "Can I go back",
            "Shut the window", "Shut the window please", "Open the window", "Open a window", "Close the pane"] {
            let p = plan(s, &apps);
            assert!(p.steps.is_empty() && !p.rest.is_empty(), "{s}: {}", told(&p));
        }
        for (s, want) in [("Set a timer for ten minutes. Open Chrome.", "set a timer for 600 seconds; open Google Chrome"), ("Type hello and press enter", "type \"hello\"; press enter")] {
            assert_eq!(told(&plan(s, &apps)), want);
        }
    }

    #[test]
    fn anything_unclear_goes_to_claude() {
        let apps = apps::pretend(apps::MANY);
        let both = [
            "open report.exe", "open file:///c:/windows", "open the camera folder in pictures", "delete everything in downloads", "set the volume to 300", "close the tab with the news",
            "save it as a PDF", "running paint",
            // Probably about the program or page that is open.
            "go to settings and turn on dark mode", "go to settings", "open settings and turn on dark mode", "open the settings,", "go to home and make it bold", "run the code", "run code",
            "run the code and fix it", "run code and fix it", "run spot", "run socket.io", "run the paint",
            "run command prompt", "run uninstall", "run command prompt and type dir", "open the PDF", "open the preview pane", "open the pane to the left",
            "open the panes so that I can see both", "start the music", "start the download", "and", "",
            // Remarks and questions
            "Chrome is really slow today", "I opened chrome yesterday", "what is the capital of france", "how do I open a new tab", "should I close this window", "don't open chrome",
            "how can you open a file", "New York is great", "the first video was good", "Google is down again", "search engines are bad", "open minded people are nice",
            "tab key is broken", "do you like Chrome", "what happens if I press enter", "can you explain how to open Paint", "I think Chrome is better than Firefox", "why did you close Chrome",
            // Risky, or not clear enough
            "delete the file", "send an email to Peter", "buy the first one", "uninstall spotify", "shut down the computer", "restart the pc", "close everything", "close all tabs",
            "close it", "open it", "click it", "write an email to my boss", "type my password", "type a letter to my landlord", "write a poem on my screen",
            "open the door", "open the lights", "turn off the light", "turn on bluetooth", "switch to dark mode", "go to the gym", "go home", "go figure", "close your eyes", "open a file",
            "open the file", "open a document", "start a new project", "run the tests", "set an alarm for 7", "take a note", "copy the second paragraph",
            "paste it into the email", "zoom call with peter", "scroll down until you see the comments", "find my phone", "make a website", "show me how to cook rice",
            "search my computer for photos", "search for the file report.docx", "move on", "look at this", "close the deal", "open", "open the", "search", "search for", "go to", "press",
            "type",
            "open Word and Excel files from yesterday", "call Peter", "summarize this page", "translate it to French", "book a table for two", "change the background", "install Blender",
            "post it on Facebook", "submit the form", "pay the bill", "download the file", "log out", "sign in",
            "go back to youtube", "type an answer to him", "make the font bigger", "turn up the heating", "raise your hand", "lower your voice", "open your mouth", "open a can of worms",
            "Close the door please", "Google, open the door", "Search for the same thing on YouTube", "Go to downloads", "show me the way", "show me how it works", "Look up at the sky",
            "Go to the last page", "Open window", "Play a game with me", "Let's play some cricket tomorrow", "press him for an answer", "open a new folder", "make a new folder",
            "close the shop", "bring it back", "bring me the front page", "The search for intelligent life goes on", "I search for a job", "in the end open source wins",
            "increase the brightness", "find it",
        ];
        let wrong: Vec<String> = both.iter().flat_map(|s| [(s, few(s)), (s, plan(s, &apps))]).filter(|(_, p)| told(p) != "?").map(|(s, p)| format!("{s}: {}", told(&p))).collect();
        assert!(wrong.is_empty(), "{} are wrong:\n{}", wrong.len(), wrong.join("\n"));
        // Then all of it is left, as it was said.
        assert_eq!(few(" Open it, please. ").rest, "Open it, please.");
    }

    #[test]
    fn more_of_the_same() {
        for s in ["more", "A little more.", "a little bit more please", "again", "Okay, again", "do it again", "keep going", "one more time"] {
            assert!(more(s) && !only_lead(s), "{s}");
        }
        for s in ["", "okay", "more cats", "tell me more", "no more", "again and again it rains", "one more tab"] {
            assert!(!more(s), "{s}");
        }
        let apps = apps::pretend(apps::MANY);
        let repeats = |s: &str| plan(s, &apps).steps.first().is_some_and(Instant::repeats);
        assert!(repeats("scroll down") && repeats("zoom in") && repeats("volume up") && repeats("next song") && repeats("go back") && repeats("undo that"));
        assert!(!repeats("close the tab") && !repeats("open Paint") && !repeats("press enter") && !repeats("type hello"));
    }

    #[test]
    fn it_takes_no_time() {
        // It runs with every word that is heard. A real PC has many more apps.
        let names: Vec<String> = (0..6).flat_map(|n| apps::MANY.iter().map(move |a| if n == 0 { a.to_string() } else { format!("{a} {n}") })).collect();
        let apps = apps::pretend(&names.iter().map(String::as_str).collect::<Vec<_>>());
        let start = std::time::Instant::now();
        for s in ["Okay, uh, can you open up a bridge browser and go to face buk and then open up the wether app",
            "I was wondering what the best way to open a jar is, and whether you know a good one", "search for tech events happening in Toronto and then open the first one"] {
            plan(s, &apps);
        }
        println!("a sentence takes {:?}", start.elapsed() / 3);
        assert!(start.elapsed().as_millis() < 600);
    }

    #[test]
    fn knows_when_a_sentence_may_still_open_something() {
        for s in ["", "Uh,", "Can you", "Op", "Open up the", "Start", "Ru", "Run paint", "open paint and draw"] {
            assert!(may_open(s), "{s}");
        }
        for s in ["Draw a", "Click the second", "What is", "Go to the"] {
            assert!(!may_open(s), "{s}");
        }
        for s in ["", "Uh,", "Hey Autumn, can you", "Okay. So,"] {
            assert!(only_lead(s), "{s}");
        }
        assert!(!only_lead("Can you see") && !only_lead("Open"));
    }
}
