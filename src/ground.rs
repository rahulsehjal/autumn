//! Finds the thing on the screen that a few words mean: "the second video",
//! "the title which says he is ready", "the last one in a new tab". It only
//! looks at a list of controls, so it clicks nothing and asks nobody.
use crate::names;
use crate::uia::{Element, Snapshot, clip};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use windows::Win32::Foundation::RECT;

/// What the user wants to be done with it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum How {
    #[default]
    Click,
    /// In a tab of its own, behind the others.
    NewTab,
    /// As files are opened.
    Double,
    Right,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pick {
    /// Places in `Snapshot::elements`, in the order in which they were named.
    pub hits: Vec<usize>,
    pub how: How,
    /// False if the user may mean something else.
    pub sure: bool,
    /// They named it by its place, such as "the third video".
    pub counts: bool,
}

/// From here on, a name fits.
const FITS: f32 = 0.72;
/// And this much worse everything else must be.
const CLEAR: f32 = 0.08;

// ---- What was said ----

#[derive(Clone, Copy, Debug, PartialEq)]
enum Role {
    Button,
    Link,
    Tab,
    Field,
    Menu,
    /// Something to tick, or a switch.
    Check,
    /// One of the main things on a page or in a folder.
    Item,
    Video,
    Short,
    File,
    Folder,
}

#[derive(Clone, Debug, Default, PartialEq)]
enum Count {
    /// It has a name, or there is only one.
    #[default]
    Named,
    /// Counted from 1, or with -1 as the last one.
    These(Vec<i32>),
    Any,
    Next,
    Previous,
    Both,
}

/// Where it is on the screen.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Side {
    left: bool,
    right: bool,
    top: bool,
    bottom: bool,
    middle: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Wanted {
    how: How,
    /// It is to be opened or played, and not only clicked.
    opens: bool,
    count: Count,
    role: Option<Role>,
    side: Side,
    name: Vec<String>,
    /// More and less of what was said, for things that are called "Show more" or
    /// "First day at work".
    whole: Vec<Vec<String>>,
    /// Nothing here can do this.
    odd: bool,
    /// Something else is to be done with the thing that was counted, or there is
    /// only a number in its name.
    unclear: bool,
}

const HESITATION: &[&str] = &["uh", "um", "umm", "uhm", "hmm", "ah", "er", "erm", "eh"];
const LEAD: &[&str] = &[
    "okay", "ok", "so", "well", "now", "then", "and", "also", "please", "hey", "hi", "yes", "yeah", "no", "man", "bro", "just", "quickly", "autumn", "wingman", "can you", "could you", "would you", "will you", "you", "i want you to",
    "i want to", "i need you to", "i need to", "i would like you to", "i would like to", "i said", "i mean", "i told you to", "i think", "go ahead and", "lets", "try to", "let me", "help me",
];
const CLICKS: &[&str] = &["click on", "click", "press on", "press", "tap on", "tap", "hit", "push", "clicking on", "click at", "put the cursor in", "focus on", "focus"];
const SELECTS: &[&str] = &["select", "choose", "pick", "tick", "untick", "check", "uncheck", "mark", "highlight"];
const OPENS: &[&str] = &["open up", "open", "play", "watch", "start", "launch", "show me", "show", "go to", "go into", "turn to", "switch to", "visit", "view", "give me", "take me to", "bring up", "pull up", "load", "run"];
const DOUBLE: &[&str] = &["double click on", "double click", "doubleclick on", "doubleclick"];
const RIGHT: &[&str] = &["right click on", "right click", "rightclick on", "rightclick"];
const TAIL: &[&str] = &["please", "for me", "now", "right now", "thanks", "thank you", "here", "there", "over there", "again", "quickly", "man", "bro", "okay", "ok", "and", "then", "to me", "each", "the", "a", "which", "is"];
/// After these the user reads a name out.
const QUOTES: &[&str] = &[
    "which says", "that says", "it says", "who says", "where it says", "says", "saying", "which is called", "that is called", "called", "which is named", "named", "titled", "entitled", "with the title", "with title", "with the name", "with the text",
    "whose title is", "whose name is", "the title is", "title is", "labeled", "labelled", "that reads", "which reads",
];
const ARTICLES: &[&str] = &["the", "a", "an", "this", "that", "these", "those", "my", "our", "your", "one of", "of"];
const SIDES: &[&str] = &["left", "right", "top", "bottom", "upper", "lower", "middle"];
/// "In the YouTube" says where to look, and not what it is called.
const PLACES: &[&str] = &[
    "page", "screen", "list", "window", "browser", "website", "site", "results", "result page", "results page", "search results", "youtube", "google", "chrome", "edge", "firefox", "brave", "amazon", "reddit", "netflix", "facebook", "desktop", "folder", "app",
    "feed", "homepage", "home page",
];
const STOPS: &[&str] = &[
    "the", "a", "an", "of", "to", "in", "on", "at", "is", "it", "this", "that", "and", "or", "for", "with", "from", "by", "my", "your", "he", "she", "be", "do", "i", "you", "we", "they", "are", "was", "were", "will", "can", "as", "not", "no", "his", "her", "its",
    "about", "me", "which", "hes", "im",
];

/// The words of a text, for comparing. "He's" becomes "hes", and "two" "2".
pub fn words(text: &str) -> Vec<String> {
    let plain = text.replace(['\'', '\u{2019}', '\u{2018}'], "").to_lowercase();
    in_short(plain.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(in_digits).collect())
}

/// "He is" becomes "hes", as "he's" does.
fn in_short(all: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(all.len());
    for w in all {
        let before = out.last().map(String::as_str).unwrap_or_default();
        let person = matches!(before, "i" | "you" | "he" | "she" | "it" | "we" | "they");
        let end = match w.as_str() {
            "is" if (person && before.len() > 1) || matches!(before, "that" | "what" | "who" | "where" | "there" | "how") => "s",
            "am" if before == "i" => "m",
            "are" if person => "re",
            "will" if person => "ll",
            "have" if person => "ve",
            "not" if matches!(before, "do" | "does" | "did" | "is" | "are" | "was" | "were" | "could" | "would" | "should" | "has" | "have") => "nt",
            "not" if before == "can" => "t",
            _ => "",
        };
        match out.last_mut().filter(|_| !end.is_empty()) {
            Some(last) => last.push_str(end),
            None => out.push(w),
        }
    }
    out
}

fn in_digits(w: &str) -> String {
    cardinal(w).map_or_else(|| w.to_string(), |n| n.to_string())
}

fn cardinal(w: &str) -> Option<i32> {
    const NAMES: [&str; 21] = [
        "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve", "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen", "twenty",
    ];
    NAMES.iter().position(|n| *n == w).map(|n| n as i32)
}

fn ordinal(w: &str) -> Option<i32> {
    const NAMES: [&str; 20] = [
        "first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth", "tenth", "eleventh", "twelfth", "thirteenth", "fourteenth", "fifteenth", "sixteenth", "seventeenth", "eighteenth", "nineteenth", "twentieth",
    ];
    match w {
        "forth" => return Some(4), // as it is often heard
        "last" => return Some(-1),
        _ => {}
    }
    let digits = ["st", "nd", "rd", "th"].iter().find_map(|end| w.strip_suffix(end)).and_then(|n| n.parse().ok()).filter(|n| (1..=99).contains(n));
    digits.or_else(|| NAMES.iter().position(|n| *n == w).map(|n| n as i32 + 1))
}

fn number(w: &str) -> Option<i32> {
    w.parse().ok().or_else(|| cardinal(w)).filter(|n| (1..=50).contains(n))
}

fn role(w: &str) -> Option<Role> {
    let one = w.strip_suffix("ies").map(|w| format!("{w}y")).or_else(|| w.strip_suffix('s').map(str::to_string)).unwrap_or_else(|| w.to_string());
    Some(match one.as_str() {
        "button" | "btn" | "icon" | "logo" => Role::Button,
        "link" => Role::Link,
        "tab" => Role::Tab,
        "field" | "input" | "textbox" => Role::Field,
        "menu" | "dropdown" => Role::Menu,
        "checkboxe" | "checkbox" | "switch" | "toggle" => Role::Check,
        "video" | "clip" => Role::Video,
        "short" => Role::Short,
        "file" | "document" => Role::File,
        "folder" => Role::Folder,
        "result" | "item" | "one" | "thing" | "entry" | "post" | "article" | "story" | "product" | "mail" | "email" | "message" | "song" | "track" | "movie" | "film" | "episode" | "title" | "heading" | "headline" | "option" | "row" | "suggestion" | "website" | "site"
        | "page" | "picture" | "photo" | "image" | "card" => Role::Item,
        _ => return None,
    })
}

/// These say what a thing is for. So a "video button" is a button.
fn is_control(r: Role) -> bool {
    matches!(r, Role::Button | Role::Link | Role::Tab | Role::Field | Role::Menu | Role::Check)
}

/// Words that were said, of which more and more are understood and taken away.
struct Said<'a>(Vec<&'a str>);

impl<'a> Said<'a> {
    /// The length of the longest of these phrases that stands here, or 0.
    fn at(&self, i: usize, all: &[&str]) -> usize {
        let here = &self.0[i.min(self.0.len())..];
        let fits = |p: &str| p.split(' ').enumerate().all(|(n, w)| here.get(n) == Some(&w));
        all.iter().filter(|p| fits(p)).map(|p| p.split(' ').count()).max().unwrap_or(0)
    }

    fn word(&self, i: usize) -> &'a str {
        self.0.get(i).copied().unwrap_or_default()
    }

    /// Take one of these phrases from the beginning.
    fn begins(&mut self, all: &[&str]) -> bool {
        let n = self.at(0, all);
        self.0.drain(..n);
        n > 0
    }

    fn trim(&mut self) {
        let tail = |s: &Self| TAIL.iter().filter(|p| s.0.ends_with(&p.split(' ').collect::<Vec<_>>())).map(|p| p.split(' ').count()).max();
        while let Some(n) = tail(self).filter(|n| *n < self.0.len()) {
            self.0.truncate(self.0.len() - n);
        }
        while self.0.len() > 1 && self.begins(ARTICLES) {}
    }

    /// Cut out every "in a new tab". The end of a sentence is often missing, as
    /// in "and the fourth video in another". Says if there was one, and if it
    /// was about a window.
    fn new_tabs(&mut self) -> (bool, bool) {
        const NEW: &[&str] = &["new", "another", "other", "different", "separate", "own"];
        let (mut tabs, mut windows, mut i) = (false, false, 0);
        while i < self.0.len() {
            let back = if matches!(self.0[i], "tab" | "tabs" | "window" | "windows" | "page" | "pages" | "one") { (1..=3).find(|n| *n <= i && NEW.contains(&self.0[i - n])) } else { None };
            let cut_off = self.0[i] == "another" && matches!(self.word(i + 1), "" | "and" | "the" | "then");
            let mut from = i - back.unwrap_or(0);
            while from > 0 && matches!(self.0[from - 1], "a" | "an" | "the" | "its" | "their" | "some" | "each") {
                from -= 1;
            }
            let into = from > 0 && matches!(self.0[from - 1], "in" | "into" | "on" | "as");
            // "Another page" may be one of the results, and "another one" as well.
            let tab = self.0[i].starts_with("tab");
            if (back.is_some() && (tab || into)) || (cut_off && into) || (self.0[i] == "background" && into) {
                (tabs, windows) = (true, windows || self.0[i].starts_with("window"));
                from -= usize::from(into);
                from -= usize::from(from > 0 && self.0[from - 1] == "each");
                self.0.drain(from..=i);
                i = from;
            } else {
                i += 1;
            }
        }
        (tabs, windows)
    }

    /// Cut out "in the YouTube" and the like, if the thing itself has been named.
    fn places(&mut self) {
        let mut i = 1;
        while i < self.0.len() {
            if matches!(self.0[i], "in" | "on" | "from" | "at" | "of") {
                let mut at = i + 1;
                while matches!(self.word(at), "the" | "this" | "that" | "my" | "our" | "your" | "a") {
                    at += 1;
                }
                let end = at + self.at(at, PLACES);
                let next = self.word(end);
                if end > at && (matches!(next, "" | "and" | "the" | "any" | "a" | "then" | "which" | "that") || ordinal(next).is_some()) {
                    self.0.drain(i..end);
                    continue;
                }
            }
            i += 1;
        }
    }

    /// Take "first, second and fourth", "last two" or "any random" out.
    fn count(&mut self) -> Count {
        let (mut these, mut count, mut keep): (Vec<i32>, _, Vec<&str>) = (Vec::new(), Count::Named, Vec::new());
        let thing = |w: &str| role(w).is_some_and(|r| !is_control(r) || matches!(r, Role::Link | Role::Tab));
        let mut i = 0;
        while i < self.0.len() {
            let (w, next) = (self.0[i], self.word(i + 1));
            // The place of the end of "from the bottom", if that is what follows.
            let from = |i: usize, ends: &[&str]| if self.word(i) == "from" { (i + 1..i + 4).find(|j| ends.contains(&self.word(*j))) } else { None };
            i += 1;
            if let Some(n) = ordinal(w) {
                let at = i + usize::from(thing(next));
                let many = number(next).filter(|m| *m > 1);
                if n > 0 && next == "last" || (next == "to" && self.word(i + 1) == "last") {
                    these.push(-n);
                    i += if next == "last" { 1 } else { 2 };
                } else if let Some(end) = from(at, &["last", "bottom", "end"]).filter(|_| n > 0) {
                    these.push(-n);
                    keep.extend(&self.0[i..at]);
                    i = end + 1;
                } else if let Some(end) = from(at, &["top", "beginning", "start", "left"]) {
                    these.push(n);
                    keep.extend(&self.0[i..at]);
                    i = end + 1;
                } else if let Some(m) = many.filter(|_| n.abs() == 1) {
                    these.extend(if n == 1 { 1..=m } else { -m..=-1 });
                    i += 1;
                } else {
                    these.push(n);
                }
                continue;
            }
            if let Some(m) = number(next).filter(|m| w == "top" && *m > 1) {
                these.extend(1..=m);
                i += 1;
                continue;
            }
            // "Number three", "video 3 and 5", "the videos one, two and four".
            let last = keep.last().copied().unwrap_or_default();
            let named = matches!(last, "number" | "no" | "nr");
            if let Some(n) = number(w).filter(|_| named || (thing(last) && last != "one") || (!these.is_empty() && (w != "one" || last == "and"))) {
                if named {
                    keep.pop();
                }
                let end = number(self.word(i + 1)).filter(|m| matches!(next, "to" | "through") && *m > n);
                these.extend(n..=end.unwrap_or(n));
                i += if end.is_some() { 2 } else { 0 };
                continue;
            }
            match w {
                "any" | "random" | "whichever" | "whatever" => count = Count::Any,
                "some" if i == 1 => count = Count::Any,
                "next" if next.is_empty() || thing(next) => count = Count::Next,
                "previous" if next.is_empty() || thing(next) => count = Count::Previous,
                "both" => count = Count::Both,
                _ => keep.push(w),
            }
        }
        self.0 = keep;
        let mut seen = HashSet::new();
        these.retain(|n| seen.insert(*n));
        if these.is_empty() { count } else { Count::These(these) }
    }

    /// Take the kind of the thing and its side of the screen out. What is left
    /// is its name. `ticks`: it is to be ticked.
    fn describe(&mut self, ticks: bool, spoken: bool) -> (Option<Role>, Side, Vec<String>) {
        let (mut kind, mut side) = (None, Side::default());
        for i in (1..self.0.len()).rev() {
            let (found, from) = match (self.0[i - 1], self.0[i]) {
                ("check" | "tick", "box" | "boxes") | ("radio", "button" | "buttons") => (Role::Check, i - 1),
                ("text" | "input", "box" | "bar" | "area" | "field") => (Role::Field, i - 1),
                ("drop", "down") => (Role::Menu, i - 1),
                // This one is called so.
                (_, "box") if ticks => (Role::Check, i),
                (_, "box" | "bar" | "field") => (Role::Field, i),
                _ => continue,
            };
            kind = Some(found);
            self.0.drain(from..=i);
            break;
        }
        const BETWEEN: &[&str] = &["and", "the", "a", "an", "of", "about", "with", "by", "from", "in", "on", "at", "for", "to", "it", "which", "that", "is", "side", "corner", "or", "just", "has", "have", "you", "see", "i", "can", "there", "where", "are", "me"];
        const VERBS: &[&str] = &["open", "click", "play", "then"];
        // An "email address" is no email, and a "page setup" no page.
        let is_name = |i: usize| self.0.get(i + 1).is_some_and(|n| role(self.0[i]) == Some(Role::Item) && role(n).is_none() && !BETWEEN.contains(n) && !VERBS.contains(n) && !SIDES.contains(n));
        let parts: Vec<bool> = (0..self.0.len()).map(is_name).collect();
        let roles: Vec<Role> = self.0.iter().zip(&parts).filter(|w| !w.1).filter_map(|w| role(w.0)).collect();
        let kind = kind.or_else(|| roles.iter().copied().rfind(|r| is_control(*r))).or_else(|| roles.iter().copied().find(|r| *r != Role::Item)).or(roles.first().copied());
        let mut name: Vec<String> = Vec::new();
        for (w, part) in self.0.iter().zip(parts) {
            let place = match *w {
                "left" => &mut side.left,
                "right" => &mut side.right,
                "top" | "upper" | "topmost" => &mut side.top,
                "bottom" | "lower" => &mut side.bottom,
                "middle" | "center" | "centre" => &mut side.middle,
                w => {
                    // Of a "video button", only the button is its kind.
                    let kind_of_it = !part && role(w).is_some_and(|r| is_control(r) || !kind.is_some_and(is_control));
                    let same = |n: &String| n.trim_end_matches('s') == w.trim_end_matches('s');
                    if !kind_of_it {
                        name.retain(|n| !same(n));
                        name.push(in_digits(w));
                    }
                    continue;
                }
            };
            *place = true;
        }
        let idle = |w: Option<&String>| w.is_some_and(|w| BETWEEN.contains(&w.as_str()) || (spoken && VERBS.contains(&w.as_str())));
        while idle(name.first()) {
            name.remove(0);
        }
        // A sentence may break off, but "sign in" and "turn on" are names.
        while name.len() != 2 && idle(name.last()) {
            name.pop();
        }
        (kind, side, name)
    }
}

/// Questions, and what is to be done with a thing instead of opening it.
const OTHERS: &[&str] = &["what", "whats", "who", "whos", "how", "why", "when", "where", "is", "are", "was", "does", "do", "did", "has", "tell", "read", "should"];

/// `spoken`: it is a request, and not only the name of something.
fn understand(said: &str, spoken: bool) -> Wanted {
    let plain = said.replace(['\'', '\u{2019}', '\u{2018}'], "").replace('#', " number ").to_lowercase();
    let mut s = Said(plain.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty() && !HESITATION.contains(w)).collect());
    let mut out = Wanted::default();
    let whole = |s: &Said| in_short(s.0.iter().map(|w| in_digits(w)).collect());
    while spoken && s.0.len() > 1 && s.begins(LEAD) {}
    out.whole.push(whole(&s));
    // "Click on show more" has only one verb, but "click click on" has it twice.
    let mut first = "";
    while spoken && s.0.len() > 1 {
        let (w, verbs) = (s.0[0], [DOUBLE, RIGHT, CLICKS, SELECTS, OPENS]);
        let Some(kind) = (0..verbs.len()).find(|k| s.at(0, verbs[*k]) > 0) else { break };
        let n = s.at(0, verbs[kind]);
        let goes_on = matches!(s.word(n), "the" | "a" | "an" | "any") || ordinal(s.word(n)).is_some();
        if n >= s.0.len() || !(first.is_empty() || first == w || goes_on) {
            break;
        }
        s.0.drain(..n);
        match kind {
            0 => out.how = How::Double,
            1 => out.how = How::Right,
            4 => out.opens = true,
            _ => {}
        }
        first = w;
        // "Open up our browser", "open of Firefox".
        while s.0.len() > 1 && s.begins(&["up", "of", "our"]) {}
        out.whole.push(whole(&s));
    }
    let (tabs, windows) = s.new_tabs();
    out.odd = windows || (spoken && OTHERS.contains(&s.word(0)));
    if tabs && out.how == How::Click {
        out.how = How::NewTab;
    }
    let any = matches!(s.word(0), "a" | "an");
    s.trim();
    out.whole.push(whole(&s));
    out.whole.retain(|w| !w.is_empty());
    out.whole.dedup();
    // The name, if the user reads it out, and what is said before it.
    let quote = (0..s.0.len()).map(|i| (i, i + s.at(i, QUOTES))).find(|(i, end)| end > i && *end < s.0.len());
    let mut quoted = None;
    if let Some((i, end)) = quote {
        quoted = Some(in_short(s.0[end..].iter().map(|w| in_digits(w)).collect()));
        s.0.truncate(i);
    } else {
        s.places();
    }
    // "Delete the second mail" and "search for the second world war" need more
    // than a click on something.
    let before = s.0.iter().take_while(|w| ordinal(w).is_none()).filter(|w| role(w).is_none() && number(w).is_none() && weight(w) > 0.5 && !matches!(**w, "number" | "last" | "very" | "both" | "any" | "random"));
    out.unclear = before.count() > 0 && s.0.iter().any(|w| ordinal(w).is_some());
    out.count = s.count();
    (out.role, out.side, out.name) = s.describe(matches!(first, "tick" | "untick" | "check" | "uncheck"), spoken);
    out.name = quoted.unwrap_or_else(|| in_short(std::mem::take(&mut out.name)));
    // "A video" is any of them.
    if any && out.count == Count::Named && out.role.is_some_and(|r| !is_control(r)) {
        out.count = Count::Any;
    }
    out
}

// ---- Names ----

/// Compares what was said with what is on the screen, word by word.
struct Ear {
    said: Vec<String>,
    /// From each word on, up to four of them as one: "make my trip" is MakeMyTrip.
    joined: Vec<Vec<(usize, String)>>,
    /// How much a word on the screen is like one that was said.
    known: RefCell<HashMap<(usize, String), f32>>,
    /// How many controls have this word in their names.
    common: HashMap<String, usize>,
    /// How much little words count. In a short name they make the difference, as
    /// between "Sign in" and "Sign up".
    little: f32,
}

fn weight(w: &str) -> f32 {
    if STOPS.contains(&w) { 0.15 } else { 1.0 }
}

/// How much a word sounds or looks like another one.
fn same_word(a: &str, b: &str) -> f32 {
    if a == b {
        return 1.0;
    }
    let (n, m) = (a.chars().count(), b.chars().count());
    if n.max(m) > 2 * n.min(m) {
        return 0.0; // a whole page has many words to compare
    }
    // Short words and numbers are too easily mistaken.
    if n.min(m) < 3 || a.starts_with(|c: char| c.is_ascii_digit()) || b.starts_with(|c: char| c.is_ascii_digit()) {
        return 0.0;
    }
    let shared = a.chars().zip(b.chars()).take_while(|(x, y)| x == y).count();
    let ending = |w: &str| matches!(w.chars().skip(shared).collect::<String>().as_str(), "" | "s" | "es" | "ed" | "ing" | "er" | "ers" | "e" | "ly" | "y" | "ies");
    if shared >= 3 && ending(a) && ending(b) {
        return 0.95;
    }
    if n.min(m) < 4 {
        return 0.0;
    }
    let alike = names::alike(a, b);
    if alike >= 0.86 { alike * 0.92 } else { 0.0 }
}

impl Ear {
    fn new(said: &[String], all: &[Vec<String>]) -> Self {
        let mut common = HashMap::new();
        for name in all {
            for w in name.iter().collect::<HashSet<_>>() {
                *common.entry(w.clone()).or_default() += 1;
            }
        }
        let joined = (0..said.len()).map(|i| (2..=4).rev().filter(|n| i + n <= said.len()).map(|n| (n, said[i..i + n].concat())).filter(|j| j.1.len() > 3).collect()).collect();
        Self { said: said.to_vec(), joined, known: RefCell::default(), common, little: if said.len() <= 3 { 0.6 } else { 0.15 } }
    }

    fn like(&self, i: usize, w: &str) -> f32 {
        *self.known.borrow_mut().entry((i, w.to_string())).or_insert_with(|| same_word(&self.said[i], w))
    }

    /// How much of what was said is in this name, and how much of the name was
    /// said, from 0 to 1. A word that many things have in their names says
    /// little about any of them.
    fn shares(&self, name: &[String]) -> (f32, f32) {
        if self.said.is_empty() || name.is_empty() {
            return (0.0, 0.0);
        }
        let weight = |w: &str| if STOPS.contains(&w) { self.little } else { 1.0 };
        let rare = |w: &str| weight(w) / (1.0 + 0.35 * (*self.common.get(w).unwrap_or(&1) as f32).ln());
        let mut free = vec![true; name.len()];
        let (mut got, mut all) = (0.0, 0.0);
        let mut i = 0;
        while i < self.said.len() {
            let w = rare(&self.said[i]);
            // "You tube" and "YouTube" are the same, either way round.
            let one = self.joined[i].iter().find_map(|(n, w)| name.iter().position(|x| x == w).filter(|&j| free[j]).map(|j| (*n, j)));
            if let Some((n, j)) = one {
                let these: f32 = self.said[i..i + n].iter().map(|w| rare(w)).sum();
                (got, all, free[j]) = (got + these, all + these, false);
                i += n;
                continue;
            }
            all += w;
            if let Some(j) = (1..name.len()).find(|&j| free[j] && free[j - 1] && self.said[i].len() > 3 && self.said[i] == format!("{}{}", name[j - 1], name[j])) {
                (free[j], free[j - 1]) = (false, false);
                got += w;
            } else {
                let best = (0..name.len()).filter(|&j| free[j]).map(|j| (j, self.like(i, &name[j]))).filter(|b| b.1 > 0.0).max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)));
                if let Some((j, like)) = best {
                    free[j] = false;
                    got += w * like;
                }
            }
            i += 1;
        }
        let (told, there) = (name.iter().zip(&free).filter(|n| !n.1).map(|n| weight(n.0)).sum::<f32>(), name.iter().map(|w| weight(w)).sum::<f32>());
        (got / all.max(0.01), told / there.max(0.01))
    }

    /// How well this name fits what was said, from 0 to 1.
    fn fits(&self, name: &[String]) -> f32 {
        let (told, there) = self.shares(name);
        let by_word = told * (0.82 + 0.18 * there.sqrt());
        // A misheard name may have other words: "iron box" is Firefox. But "play"
        // is not "Pay".
        let short = self.said.len() <= 3 && name.len() <= 3 && self.said.concat().len() > 4;
        let by_sound = if short && by_word < FITS { names::alike(&self.said.join(" "), &name.join(" ")) * 0.95 } else { 0.0 };
        if by_sound >= FITS { by_word.max(by_sound) } else { by_word }
    }
}

// ---- What is there ----

fn width(r: &RECT) -> i32 {
    r.right - r.left
}

fn height(r: &RECT) -> i32 {
    r.bottom - r.top
}

fn holds(a: &RECT, b: &RECT) -> bool {
    a.left <= b.left && a.top <= b.top && a.right >= b.right && a.bottom >= b.bottom
}

fn has(r: &RECT, (x, y): (i32, i32)) -> bool {
    r.left <= x && x < r.right && r.top <= y && y < r.bottom
}

fn join(a: &RECT, b: &RECT) -> RECT {
    RECT { left: a.left.min(b.left), top: a.top.min(b.top), right: a.right.max(b.right), bottom: a.bottom.max(b.bottom) }
}

/// Where a link leads, without what only tells the site where the click was.
pub fn destination(address: &str) -> String {
    let plain = address.split_once("://").map_or(address, |a| a.1).trim_start_matches("www.");
    // Some sites have all their pages behind this sign, as in "#inbox/12".
    let plain = if plain.split_once('#').is_some_and(|p| p.1.contains('/')) { plain } else { plain.split('#').next().unwrap_or_default() };
    let (path, query) = plain.split_once('?').unwrap_or((plain, ""));
    let path = path.split("/ref=").next().unwrap_or_default().trim_end_matches('/');
    match query.split('&').find(|q| q.starts_with("v=") || q.starts_with("q=") || q.starts_with("id=") || q.starts_with("url=")) {
        Some(q) => format!("{path}?{q}"),
        None if path.contains("/dp/") || path.contains("/watch") => path.to_string(),
        None => plain.to_string(),
    }
}

fn is_video(address: &str) -> bool {
    ["/watch?", "youtu.be/", "/video/", "/videos/", "/watch/", "/shorts/", "/reel/"].iter().any(|p| address.contains(p))
}

fn is_short(address: &str) -> bool {
    address.contains("/shorts/") || address.contains("/reel/")
}

/// A thing on a page: all links that lead to the same place and lie together,
/// such as the picture and the title of a video.
struct Card {
    /// The part of it to click on, as a place in `Snapshot::elements`.
    at: usize,
    rect: RECT,
    words: usize,
    heading: bool,
    video: bool,
    short: bool,
    kind: &'static str,
    advert: bool,
    /// One of a few videos in a box of their own, between the results.
    boxed: bool,
}

struct Screen<'a> {
    snap: &'a Snapshot,
    page: Option<RECT>,
    /// Where the page itself is.
    here: String,
    /// The height of a line of text.
    unit: i32,
}

/// A line of a table is one thing with everything in it, such as a mail with its
/// sender and its subject. The first link in it is the surest place to click on.
fn one_for_each_row(cards: Vec<Card>) -> Vec<Card> {
    let (rows, others): (Vec<Card>, Vec<Card>) = cards.into_iter().partition(|c| c.kind != "link");
    let mut out: Vec<Card> = Vec::new();
    for r in rows {
        match out.iter().position(|o| holds(&o.rect, &r.rect)) {
            Some(_) => {} // a cell
            None => out.push(r),
        }
    }
    let mut taken = vec![false; out.len()];
    let mut left = Vec::new();
    for c in others {
        match out.iter().position(|o| holds(&o.rect, &c.rect)) {
            Some(i) if !taken[i] => (out[i].at, out[i].heading, out[i].video, taken[i]) = (c.at, c.heading, c.video, true),
            Some(_) => {}
            None => left.push(c),
        }
    }
    out.extend(left);
    out
}

impl<'a> Screen<'a> {
    fn of(snap: &'a Snapshot) -> Self {
        let mut lines: Vec<i32> = snap.elements.iter().filter(|e| matches!(e.kind, "text" | "link")).map(|e| height(&e.rect)).filter(|h| (8..=70).contains(h)).collect();
        lines.sort_unstable();
        // In a browser window, the page is most of it. A document in another
        // program has no links that lead anywhere.
        let web = snap.elements.iter().any(|e| e.kind == "link" && !e.address.is_empty());
        let page = snap.page().filter(|_| web);
        let here = snap.elements.iter().find(|e| e.kind == "document" && Some(e.rect) == page).map(|e| destination(&e.value)).unwrap_or_default();
        Self { snap, page, here, unit: lines.get(lines.len() / 2).copied().unwrap_or(20).max(12) }
    }

    fn on_page(&self, e: &Element) -> bool {
        self.page.is_none_or(|p| self.snap.view.is_some() || has(&p, e.center()))
    }

    fn cards(&self) -> Vec<Card> {
        let all = &self.snap.elements;
        let kinds: &[&str] = if self.page.is_some() { &["link", "listitem", "row"] } else { &["listitem", "row"] };
        let mut cards: Vec<Card> = Vec::new();
        let mut places: HashMap<String, Vec<usize>> = HashMap::new();
        for (i, e) in all.iter().enumerate() {
            let to = destination(&e.address);
            if !kinds.contains(&e.kind) || !e.enabled || !self.on_page(e) || (!to.is_empty() && to == self.here) {
                continue;
            }
            let title = !e.title.is_empty();
            let new = Card {
                at: i,
                rect: e.rect,
                words: words(e.called()).iter().filter(|w| w.chars().any(char::is_alphabetic)).count(),
                heading: title,
                video: is_video(&e.address),
                short: is_short(&e.address),
                kind: e.kind,
                advert: false,
                boxed: false,
            };
            if to.is_empty() {
                // One that is as high as the page only holds it together.
                if new.words > 0 && self.page.is_none_or(|p| height(&e.rect) < height(&p) / 2) {
                    cards.push(new);
                }
                continue;
            }
            let same = places.entry(to).or_default();
            // The gap between a picture and its title is small.
            let near = |c: &Card| {
                let gap = |a: (i32, i32), b: (i32, i32)| (b.0 - a.1).max(a.0 - b.1).max(0);
                let (x, y) = (gap((c.rect.left, c.rect.right), (e.rect.left, e.rect.right)), gap((c.rect.top, c.rect.bottom), (e.rect.top, e.rect.bottom)));
                x <= 3 * self.unit && y <= 3 * self.unit
            };
            match same.iter().copied().find(|&c| near(&cards[c])) {
                Some(c) => {
                    let old = &mut cards[c];
                    // The title is a surer place to click on than the picture.
                    let better = (new.heading, new.words) > (old.heading, old.words);
                    let rect = join(&old.rect, &e.rect);
                    *old = Card { rect, ..if better { new } else { std::mem::replace(old, Card { ..new }) } };
                }
                None => {
                    same.push(cards.len());
                    cards.push(new);
                }
            }
        }
        cards.retain(|c| c.words > 0);
        if self.page.is_some() {
            cards = one_for_each_row(cards);
        }
        self.mark_adverts(&mut cards);
        self.mark_boxed(&mut cards);
        cards
    }

    /// Google shows a few videos under a heading, and then goes on with results.
    fn mark_boxed(&self, cards: &mut [Card]) {
        if cards.iter().filter(|c| c.heading && !c.video && !c.advert).count() < 2 {
            return; // here, the videos are the results
        }
        let about_videos = |e: &Element| words(&e.name).last().is_some_and(|w| matches!(role(w), Some(Role::Video | Role::Short))) && e.name.split(' ').count() < 3;
        for h in self.snap.elements.iter().filter(|e| e.kind == "text" && !e.title.is_empty() && self.on_page(e) && about_videos(e)) {
            let below = |c: &Card| c.rect.top >= h.rect.top && c.rect.left < h.rect.right + 20 * self.unit;
            let end = cards.iter().filter(|c| below(c) && !c.video).map(|c| c.rect.top).min().unwrap_or(i32::MAX);
            cards.iter_mut().filter(|c| c.video && below(c) && c.rect.top < end).for_each(|c| c.boxed = true);
        }
    }

    fn mark_adverts(&self, cards: &mut [Card]) {
        const PAID: &[&str] = &["googleadservices.", "/aclk?", "doubleclick.", "/pagead/", "/sspa/", "adurl=", "/aclick?"];
        for c in cards.iter_mut() {
            let e = &self.snap.elements[c.at];
            c.advert = PAID.iter().any(|p| e.address.contains(p)) || is_advert(&e.name) || words(&e.name).last().is_some_and(|w| w == "sponsored");
        }
        let end = |e: &&Element| e.name.to_lowercase().starts_with("hide sponsored");
        for l in self.snap.elements.iter().filter(|e| self.on_page(e) && is_advert(&e.name)) {
            let (x, y) = l.center();
            // One word can stand above several of them, down to a button that hides them.
            if words(&l.name).get(1).is_some_and(|w| w.starts_with("result")) {
                let end = self.snap.elements.iter().find(end).map_or(i32::MAX, |e| e.rect.top);
                cards.iter_mut().filter(|c| c.rect.top >= l.rect.top - self.unit && c.rect.top < end && c.rect.left < x + 20 * self.unit).for_each(|c| c.advert = true);
                continue;
            }
            let gap = |c: &Card| if y < c.rect.top { c.rect.top - y } else { (y - c.rect.bottom).max(0) };
            let near = cards.iter_mut().filter(|c| c.rect.left - self.unit <= x && x <= c.rect.right.max(c.rect.left + 20 * self.unit)).min_by_key(|c| (gap(c), y >= c.rect.top));
            if let Some(c) = near.filter(|c| gap(c) <= 6 * self.unit) {
                c.advert = true;
            }
        }
    }

    /// The largest group of things that look like each other and stand in a
    /// column or in rows, in reading order.
    fn main(&self, cards: Vec<Card>) -> Vec<Card> {
        let tol = (self.unit / 4).max(3);
        let near = |a: i32, b: i32| (a - b).abs() <= tol;
        let alike = |a: i32, b: i32, share: f32| a.min(b) as f32 >= share * a.max(b) as f32;
        let together = |a: &Card, b: &Card| {
            a.kind == b.kind && a.heading == b.heading && a.short == b.short && alike(height(&a.rect), height(&b.rect), 0.6)
                && ((near(a.rect.left, b.rect.left) && (self.page.is_some() || alike(width(&a.rect), width(&b.rect), 0.8))) || (near(a.rect.top, b.rect.top) && alike(width(&a.rect), width(&b.rect), 0.8)))
        };
        let mut group: Vec<usize> = (0..cards.len()).collect();
        for i in 0..cards.len() {
            for j in 0..i {
                if group[i] != group[j] && together(&cards[i], &cards[j]) {
                    let (from, to) = (group[i].max(group[j]), group[i].min(group[j]));
                    group.iter_mut().filter(|g| **g == from).for_each(|g| *g = to);
                }
            }
        }
        let mut best: (f32, Option<usize>) = (0.0, None);
        for g in 0..cards.len() {
            let all: Vec<&Card> = cards.iter().zip(&group).filter(|c| *c.1 == g).map(|c| c.0).collect();
            let Some(first) = all.first() else { continue };
            let mut heights: Vec<i32> = all.iter().map(|c| height(&c.rect)).collect();
            heights.sort_unstable();
            let tall = heights[heights.len() / 2] as f32 >= 3.5 * self.unit as f32;
            let words = all.iter().map(|c| c.words.min(12)).sum::<usize>() as f32;
            let video = all.iter().filter(|c| c.video).count() * 2 > all.len();
            // Menus and the ends of pages are full of short links in columns.
            let real = if self.page.is_some() { first.heading || video || tall || words / all.len() as f32 >= 3.0 } else { true };
            if !real || all.len() < if first.heading || video || self.snap.files { 1 } else { 3 } {
                continue;
            }
            let mut score = (words + all.len() as f32) * if first.heading { 2.0 } else { 1.0 } * if video { 1.5 } else { 1.0 } * if tall { 1.5 } else { 1.0 };
            if self.page.is_none() {
                // The list of files is larger than the one of places beside it.
                score = all.iter().map(|c| width(&c.rect) as f32 * height(&c.rect) as f32).sum::<f32>();
            }
            if score > best.0 {
                best = (score, Some(g));
            }
        }
        let mut out: Vec<Card> = cards.into_iter().zip(&group).filter(|c| Some(*c.1) == best.1).map(|c| c.0).collect();
        in_rows(&mut out, self.unit, |c| c.rect.top, |c| c.rect.left);
        out
    }
}

/// Reading order: row by row, and each from left to right. What stands a little
/// lower than the first in a row still belongs to it.
fn in_rows<T>(all: &mut [T], unit: i32, y: impl Fn(&T) -> i32, x: impl Fn(&T) -> i32) {
    all.sort_by_key(&y);
    let mut from = 0;
    while from < all.len() {
        let top = y(&all[from]);
        let end = all.iter().position(|t| y(t) > top + unit).unwrap_or(all.len());
        all[from..end].sort_by_key(&x);
        from = end;
    }
}

/// The word that has to stand at everything that somebody has paid for.
fn is_advert(name: &str) -> bool {
    const WORDS: &[&str] = &["sponsored", "ad", "ads", "advert", "advertisement", "promoted", "anzeige", "anzeigen", "gesponsert", "patrocinado", "anuncio", "sponsoris\u{E9}", "annonce", "sponsorizzato"];
    let plain = name.to_lowercase();
    let mut parts = plain.split(['\u{B7}', '|', '-', '\u{2022}', ':']).map(str::trim);
    let first = parts.next().unwrap_or_default();
    WORDS.contains(&first) || matches!(first, "sponsored result" | "sponsored results" | "sponsored by" | "sponsored links") || (first.starts_with("sponsored") && first.split(' ').count() <= 3)
}

/// The main things on a page or in a folder, as the user counts them: results,
/// videos, posts or files, in reading order. Adverts and menus are left out.
pub fn main_items(snap: &Snapshot) -> Vec<usize> {
    let screen = Screen::of(snap);
    let mut cards = screen.cards();
    cards.retain(|c| !c.advert && !c.boxed);
    // A shelf of short videos is not what anybody counts if there are others.
    if cards.iter().any(|c| c.video && !c.short) {
        cards.retain(|c| !c.short);
    }
    screen.main(cards).iter().map(|c| c.at).collect()
}

/// The same as a line for a model, which often counts badly. Only for pages.
pub fn numbered(snap: &Snapshot, most: usize, letters: usize) -> String {
    if snap.page().is_none() {
        return String::new();
    }
    let all = main_items(snap);
    if all.len() < 2 || snap.elements[all[0]].address.is_empty() {
        return String::new();
    }
    let one = |(n, &i): (usize, &usize)| format!("{}. {:?} (e{})", n + 1, clip(snap.elements[i].called(), letters), snap.elements[i].id);
    let more = if all.len() > most { ", ..." } else { "" };
    format!("MAIN ITEMS, as the user counts them: {}{more}\n", all.iter().take(most).enumerate().map(one).collect::<Vec<_>>().join(", "))
}

// ---- Choosing ----

/// What the user means with these words.
pub fn pick(said: &str, snap: &Snapshot) -> Pick {
    let luck = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |t| t.subsec_millis() as usize);
    pick_after(said, snap, None, luck)
}

/// `last` is what was picked before, for "the next one", and `luck` a number for
/// "any of them".
pub fn pick_after(said: &str, snap: &Snapshot, last: Option<usize>, luck: usize) -> Pick {
    let want = understand(said, true);
    let (hits, mut sure) = if want.odd { (Vec::new(), false) } else { Finder::new(snap).find(&want, last, luck) };
    let mut how = want.how;
    let each = |f: &dyn Fn(&Element) -> bool| hits.iter().all(|&i| f(&snap.elements[i]));
    if how == How::Click && sure && hits.len() > 1 {
        how = How::NewTab; // each of them would replace the one before
    }
    if how == How::Click && want.opens && snap.files && each(&|e| matches!(e.kind, "listitem" | "row")) {
        how = How::Double;
    }
    sure &= !hits.is_empty() && (how != How::NewTab || each(&|e| !e.address.is_empty()));
    Pick { hits, how, sure, counts: matches!(want.count, Count::These(_)) }
}

/// True for a place such as "2nd video", which needs no control of that name.
pub fn is_place(name: &str) -> bool {
    let want = understand(name, false);
    !want.odd && !want.unclear && matches!(want.count, Count::These(_) | Count::Any) && (want.role.is_some() || want.name.is_empty())
}

/// The control that an AI means with a name that no control has exactly, or with
/// a place such as "2nd video". `field`: it is to be typed into.
pub fn meant(name: &str, field: bool, snap: &Snapshot) -> Option<usize> {
    let mut want = understand(name, false);
    if want.odd {
        return None;
    }
    if field && want.role.is_none_or(|r| !is_control(r)) {
        want.role = Some(Role::Field);
    }
    let find = Finder::new(snap);
    let (hits, sure) = find.find(&want, None, 0);
    let &hit = hits.first().filter(|_| sure && hits.len() == 1)?;
    let e = &snap.elements[hit];
    if field || want.count != Count::Named {
        return Some(hit).filter(|_| !field || is_field(e));
    }
    // An AI spells names rightly, but it may leave out the end of a long title.
    // "Save" is not "Save as", though, and "Open file" is not "Open file location".
    let (told, there) = [&find.names[hit], &find.titles[hit]].map(|n| Ear::new(&want.name, &[]).shares(n)).into_iter().reduce(|a, b| if b.0 * b.1 > a.0 * a.1 { b } else { a })?;
    let title = matches!(e.kind, "link" | "listitem" | "row" | "treeitem") && want.name.iter().filter(|w| weight(w) > 0.5).count() > 1;
    Some(hit).filter(|_| told > 0.97 && (title || there > 0.75))
}

/// The controls that come closest to a name, to tell an AI about them.
pub fn nearest(name: &str, snap: &Snapshot, most: usize) -> String {
    let find = Finder::new(snap);
    let mut want = understand(name, false);
    if want.name.is_empty() {
        want.name = words(name);
    }
    let mut all: Vec<usize> = find.rank(&want.name, &want).into_iter().filter(|r| r.1 > 0.25).map(|r| r.0).collect();
    all.truncate(most);
    all.iter().map(|&i| format!("e{} {} {:?}", snap.elements[i].id, snap.elements[i].kind, clip(snap.elements[i].called(), 60))).collect::<Vec<_>>().join(", ")
}

fn is_field(e: &Element) -> bool {
    matches!(e.kind, "edit" | "combobox" | "spinner" | "document")
}

fn is_switch(e: &Element) -> bool {
    matches!(e.kind, "checkbox" | "radio") || e.state.split(' ').any(|s| matches!(s, "on" | "off"))
}

struct Finder<'a> {
    screen: Screen<'a>,
    /// The words in the name of every control.
    names: Vec<Vec<String>>,
    titles: Vec<Vec<String>>,
}

impl<'a> Finder<'a> {
    fn new(snap: &'a Snapshot) -> Self {
        let names = snap.elements.iter().map(|e| words(&e.name)).collect();
        let titles = snap.elements.iter().map(|e| if e.title == e.name { Vec::new() } else { words(&e.title) }).collect();
        Self { screen: Screen::of(snap), names, titles }
    }

    fn all(&self) -> &'a [Element] {
        &self.screen.snap.elements
    }

    /// What is meant, and whether that is certain. Without anything that fits,
    /// it is nothing at all.
    fn find(&self, want: &Wanted, last: Option<usize>, luck: usize) -> (Vec<usize>, bool) {
        for whole in &want.whole {
            let found = self.exactly(whole, want);
            if !found.0.is_empty() {
                return found;
            }
        }
        // "We Built a Second Moon" is a name, though there is a number in it.
        if let Some(all) = want.whole.last().filter(|_| want.count != Count::Named && !want.name.is_empty()) {
            let ear = Ear::new(all, &[]);
            let has_all = |i: usize| ear.shares(&self.names[i]).0.max(ear.shares(&self.titles[i]).0) > 0.97;
            let full: Vec<(usize, f32)> = self.rank(all, &Wanted::default()).into_iter().filter(|r| has_all(r.0)).collect();
            if !full.is_empty() {
                return self.settle(&full, want, CLEAR);
            }
        }
        if want.unclear {
            return (Vec::new(), false);
        }
        let sided = want.side != Side::default();
        let items = || {
            let mut all = self.things(want.role);
            if !want.name.is_empty() {
                all = self.among(&all, &want.name);
                if all.is_empty() {
                    all = self.all_called(want);
                }
            }
            // On a whole page, they are counted from what is in sight.
            all.retain(|&i| self.screen.snap.view.is_none_or(|v| self.all()[i].center().1 > v.top));
            if sided { self.beside(&all, want.side, false) } else { all }
        };
        let certain = |found: Option<Vec<usize>>| found.map_or((Vec::new(), false), |f| (f, true));
        match &want.count {
            Count::These(these) => {
                let all = items();
                let at = |n: &i32| if *n > 0 { all.get(*n as usize - 1) } else { all.len().checked_sub(n.unsigned_abs() as usize).map(|i| &all[i]) };
                certain(these.iter().map(|n| at(n).copied()).collect())
            }
            Count::Any => {
                let all = items();
                certain(all.get(luck % all.len().max(1)).map(|&i| vec![i]))
            }
            Count::Both => match items() {
                two if two.len() == 2 => (two, true),
                all => (all, false),
            },
            Count::Next | Count::Previous => {
                let by = if want.count == Count::Next { 1 } else { -1 };
                let Some(last) = last else { return self.exactly(&[if by > 0 { "next" } else { "previous" }.to_string()], want) };
                let all = self.things(want.role);
                let at = all.iter().position(|&i| self.one(i, last)).and_then(|at| usize::try_from(at as i32 + by).ok());
                certain(at.and_then(|at| all.get(at)).map(|&i| vec![i]))
            }
            // "Watch this!" is said to somebody in the room, though one of the
            // videos may have a "this" in its name.
            Count::Named if !want.name.is_empty() && want.name.iter().all(|w| STOPS.contains(&w.as_str())) => (Vec::new(), false),
            Count::Named if want.name.is_empty() => {
                let all = if want.role.is_some() { self.things(want.role) } else { Vec::new() };
                if sided && all.len() > 1 { certain(Some(self.beside(&all, want.side, true)).filter(|b| b.len() == 1)) } else { (all.clone(), all.len() == 1) }
            }
            Count::Named => {
                let by = |name: &[String], want: &Wanted| {
                    let ranked = self.rank(name, want);
                    if ranked.first().is_some_and(|b| b.1 >= FITS) { self.settle(&ranked, want, CLEAR) } else { (Vec::new(), false) }
                };
                let found = by(&want.name, want);
                // "The video settings" are no video.
                let all = want.whole.last().filter(|w| found.0.is_empty() && **w != want.name);
                all.map_or(found, |w| by(w, &Wanted { side: want.side, ..Default::default() }))
            }
        }
    }

    /// The control that is called exactly this, or those of them that could be meant.
    fn exactly(&self, said: &[String], want: &Wanted) -> (Vec<usize>, bool) {
        let said = said.concat();
        // YouTube calls a button "Next (SHIFT+n)", and others "Inbox (3)".
        let bare = |e: &Element| e.name.split(" (").next().map(|n| words(n).concat()).unwrap_or_default();
        let is = |i: &usize| {
            let e = &self.all()[*i];
            e.enabled && e.kind != "document" && (self.names[*i].concat() == said || (!self.titles[*i].is_empty() && self.titles[*i].concat() == said) || bare(e) == said)
        };
        let mut found: Vec<(usize, f32)> = (0..self.all().len()).filter(is).map(|i| (i, self.leaning(i, want))).collect();
        found.sort_by(|a, b| b.1.total_cmp(&a.1));
        self.settle(&found, want, 0.05)
    }

    /// The best of these, if nothing else is as good but for `gap`. Otherwise all
    /// that are as good.
    fn settle(&self, ranked: &[(usize, f32)], want: &Wanted, gap: f32) -> (Vec<usize>, bool) {
        let Some(&(best, score)) = ranked.first() else { return (Vec::new(), false) };
        let all = self.all();
        let mut rivals: Vec<usize> = ranked.iter().take_while(|r| score - r.1 < gap).map(|r| r.0).filter(|&i| i == best || !self.one(best, i)).collect();
        // The words beside a field are often the same as its name.
        if rivals.iter().any(|&i| all[i].kind != "text") {
            rivals.retain(|&i| all[i].kind != "text");
        }
        match rivals[..] {
            [only] => return (vec![only], true),
            // A search field and the button beside it: first the one, then the other.
            [a, b] if is_field(&all[a]) != is_field(&all[b]) && all[a].center().1.abs_diff(all[b].center().1) < self.screen.unit as u32 => {
                let (field, button) = if is_field(&all[a]) { (a, b) } else { (b, a) };
                return (vec![if all[field].value.trim().is_empty() || want.role == Some(Role::Field) { field } else { button }], true);
            }
            _ => {}
        }
        if want.side != Side::default() && let [only] = self.beside(&rivals, want.side, true)[..] {
            return (vec![only], true);
        }
        (rivals, false)
    }

    /// True if both are one thing for the user.
    fn one(&self, a: usize, b: usize) -> bool {
        let (x, y) = (&self.all()[a], &self.all()[b]);
        let same_place = !x.address.is_empty() && !y.address.is_empty() && destination(&x.address) == destination(&y.address);
        a == b || same_place || holds(&x.rect, &y.rect) || holds(&y.rect, &x.rect)
    }

    /// A small bonus for the kind that was named, and for what is on the page.
    fn leaning(&self, i: usize, want: &Wanted) -> f32 {
        let e = &self.all()[i];
        let kind = |all: &[&str]| all.contains(&e.kind);
        let fits = match want.role {
            Some(Role::Button) => if kind(&["button", "splitbutton", "menuitem", "tab", "checkbox", "radio"]) { 0.05 } else if kind(&["text", "edit"]) { -0.15 } else { 0.0 },
            Some(Role::Link) => if kind(&["link"]) { 0.05 } else if kind(&["text", "edit"]) { -0.1 } else { 0.0 },
            Some(Role::Tab) => if kind(&["tab"]) { 0.08 } else { -0.05 },
            Some(Role::Field) => if is_field(e) { 0.1 } else { -0.3 },
            Some(Role::Menu) => if kind(&["menuitem", "splitbutton", "button", "combobox"]) { 0.05 } else { -0.05 },
            Some(Role::Check) => if is_switch(e) { 0.08 } else { -0.1 },
            Some(_) => if kind(&["link", "listitem", "row", "treeitem"]) { 0.04 } else if kind(&["text", "edit"]) { -0.06 } else { 0.0 },
            None => if kind(&["text"]) { -0.06 } else { 0.0 },
        };
        // The same words can be on a tab or in the history of the browser.
        let outside = self.screen.page.is_some() && !self.screen.on_page(e) && want.role != Some(Role::Tab);
        // "Skip navigation" is there for the keyboard, and not what "skip" means.
        let for_keys = self.names[i].len() > 1 && self.names[i][0] == "skip" && matches!(self.names[i][1].as_str(), "navigation" | "to");
        fits - if outside { 0.12 } else { 0.0 } - if for_keys { 0.2 } else { 0.0 }
    }

    /// Everything that has some of these words in its name, the best first.
    fn rank(&self, name: &[String], want: &Wanted) -> Vec<(usize, f32)> {
        let ear = Ear::new(name, &self.names);
        let mut out: Vec<(usize, f32)> = Vec::new();
        for (i, e) in self.all().iter().enumerate() {
            if e.enabled && e.kind != "document" {
                let fits = ear.fits(&self.names[i]).max(ear.fits(&self.titles[i]));
                if fits > 0.0 {
                    out.push((i, fits + self.leaning(i, want)));
                }
            }
        }
        // "The video by MrBeast": that stands below the title, as a link of its own.
        if want.role.is_some_and(|r| !is_control(r)) {
            let items = self.things(want.role);
            let less = if matches!(want.role, Some(Role::Video | Role::Short)) { 0.3 } else { 0.1 };
            out.iter_mut().filter(|o| !items.iter().any(|&i| self.one(i, o.0))).for_each(|o| o.1 -= less);
            for i in items {
                let fits = ear.fits(&self.with_surroundings(i)) * 0.95 + self.leaning(i, want);
                match out.iter_mut().find(|o| o.0 == i) {
                    Some(o) => o.1 = o.1.max(fits),
                    None => out.push((i, fits)),
                }
            }
        }
        out.sort_by(|a, b| b.1.total_cmp(&a.1));
        out
    }

    /// The words of one of the main things, and of what stands below its title.
    fn with_surroundings(&self, i: usize) -> Vec<String> {
        let (r, unit) = (&self.all()[i].rect, self.screen.unit);
        let near = |e: &Element| e.rect.left >= r.left - unit && e.rect.left < r.right && e.rect.top >= r.top && e.rect.top < r.bottom + 4 * unit;
        self.names[i].iter().cloned().chain(self.all().iter().enumerate().filter(|(n, e)| *n != i && near(e) && e.kind != "document").flat_map(|(n, _)| self.names[n].clone())).collect()
    }

    /// Those of the main things that fit a name.
    fn among(&self, all: &[usize], name: &[String]) -> Vec<usize> {
        let ear = Ear::new(name, &[]);
        all.iter().copied().filter(|&i| ear.fits(&self.with_surroundings(i)).max(ear.fits(&self.titles[i])) >= FITS).collect()
    }

    /// Everything with such a name, from top to bottom: "the second reply button".
    fn all_called(&self, want: &Wanted) -> Vec<usize> {
        let mut out: Vec<usize> = Vec::new();
        for (i, fits) in self.rank(&want.name, want) {
            if fits >= FITS && self.all()[i].kind != "text" && !out.iter().any(|&o| self.one(i, o)) {
                out.push(i);
            }
        }
        self.in_order(&mut out);
        out
    }

    fn in_order(&self, all: &mut [usize]) {
        in_rows(all, self.screen.unit / 2, |&i| self.all()[i].center().1, |&i| self.all()[i].rect.left);
    }

    /// All things of a kind in reading order, or none if nobody could count them.
    fn things(&self, role: Option<Role>) -> Vec<usize> {
        let screen = &self.screen;
        let of = |f: &dyn Fn(&Element) -> bool| {
            let mut all: Vec<usize> = (0..self.all().len()).filter(|&i| f(&self.all()[i]) && self.all()[i].enabled).collect();
            self.in_order(&mut all);
            all
        };
        let main = |f: &dyn Fn(&Card) -> bool| {
            let mut cards = screen.cards();
            cards.retain(|c| !c.advert && f(c));
            screen.main(cards)
        };
        let places = |all: Vec<Card>| all.iter().map(|c| c.at).collect::<Vec<_>>();
        match role {
            Some(Role::Button | Role::Menu) => Vec::new(),
            Some(Role::Tab) => {
                let mut all = of(&|e| e.kind == "tab");
                let top = all.first().map_or(0, |&i| self.all()[i].center().1);
                all.retain(|&i| (self.all()[i].center().1 - top).abs() <= screen.unit);
                all
            }
            Some(Role::Field) => of(&|e| is_field(e) && e.kind != "document" && screen.on_page(e)),
            Some(Role::Check) => of(&|e| is_switch(e) && screen.on_page(e)),
            Some(Role::Short) => places(main(&|c| c.short)),
            Some(Role::Video) => {
                let videos = main(&|c| c.video && !c.short);
                if videos.is_empty() {
                    // Not every site has addresses that tell. But a video has a picture.
                    let all = main(&|_| true);
                    let tall = all.iter().filter(|c| height(&c.rect) >= 3 * screen.unit).count() * 2 > all.len();
                    if tall || screen.snap.files { places(all) } else { Vec::new() }
                } else {
                    places(videos)
                }
            }
            Some(Role::Folder | Role::File) if screen.snap.files => {
                let mut all = places(main(&|_| true));
                let told = |i: usize| self.all().iter().any(|e| (e.value.contains("folder") || e.name == "File folder") && matches!(e.kind, "edit" | "text") && has(&self.all()[i].rect, e.center()));
                all.retain(|&i| told(i) == (role == Some(Role::Folder)));
                all
            }
            Some(Role::Link) => match places(main(&|c| !c.boxed)) {
                none if none.is_empty() => of(&|e| e.kind == "link" && !e.name.is_empty() && screen.on_page(e)),
                all => all,
            },
            _ => places(main(&|c| !c.boxed)),
        }
    }

    /// Those at this side: whole rows, or only the one that is nearest to it.
    fn beside(&self, all: &[usize], side: Side, one: bool) -> Vec<usize> {
        let (mut left, unit) = (all.to_vec(), self.screen.unit);
        let place = |i: usize| self.all()[i].center();
        let top = |i: usize| self.all()[i].rect.top;
        if side.bottom {
            let last = left.iter().map(|&i| top(i)).max().unwrap_or(0);
            left.retain(|&i| top(i) >= last - unit);
        } else if side.top || (one && (side.left || side.right)) {
            let first = left.iter().map(|&i| top(i)).min().unwrap_or(0);
            left.retain(|&i| top(i) <= first + unit);
        }
        if one && left.len() > 1 {
            let xs = |f: fn(i32, i32) -> i32| left.iter().map(|&i| place(i).0).reduce(f).unwrap_or(0);
            let goal = if side.left { xs(i32::min) } else if side.right { xs(i32::max) } else { (xs(i32::min) + xs(i32::max)) / 2 };
            let nearest = left.iter().copied().min_by_key(|&i| (place(i).0 - goal).abs());
            left = nearest.into_iter().collect();
        }
        left
    }
}

// ---- What a small model gets to see ----

/// Controls that help with a request, whatever they are called.
const HELPS: &[(&[&str], &[&str])] = &[
    (&["search", "find", "look", "google"], &["search", "find"]),
    (&["play", "pause", "stop", "resume", "continue"], &["play", "pause", "resume"]),
    (&["mute", "unmute", "sound", "volume", "loud", "quiet"], &["mute", "unmute", "volume", "sound"]),
    (&["big", "bigger", "full", "screen"], &["full", "screen", "fullscreen", "maximize"]),
    (&["next", "skip"], &["next", "skip"]),
    (&["back", "previous", "return"], &["back", "previous"]),
    (&["setting", "settings", "option", "options", "change", "turn"], &["settings", "options", "preferences", "more"]),
    (&["close", "cancel", "leave"], &["close", "cancel"]),
    (&["save", "download", "export"], &["save", "download", "export"]),
    (&["send", "reply", "answer"], &["send", "reply"]),
    (&["login", "log", "sign"], &["login", "log", "sign"]),
];
/// Such requests are about a field.
const WRITES: &[&str] = &["type", "write", "enter", "search", "find", "look", "fill", "put", "google", "reply", "message", "answer", "ask"];

/// Which controls a model that cannot read much gets to see: those that fit the
/// request, the best first, and then the most useful others in their order.
/// Places in `Snapshot::elements`, at most so many together.
pub fn choose(request: &str, snap: &Snapshot, most: usize) -> (Vec<usize>, Vec<usize>) {
    let said = words(request);
    let find = Finder::new(snap);
    let known: HashSet<&String> = said.iter().filter(|w| weight(w) > 0.5).collect();
    let helps: HashSet<&str> = HELPS.iter().filter(|h| h.0.iter().any(|w| said.iter().any(|s| s == w))).flat_map(|h| h.1.iter().copied()).collect();
    let writes = said.iter().any(|w| WRITES.contains(&w.as_str()));
    let items = main_items(snap);
    let picked = pick_after(request, snap, None, 0);
    let mut count: HashMap<&str, usize> = HashMap::new();
    snap.elements.iter().for_each(|e| *count.entry(e.name.as_str()).or_default() += 1);
    let score = |i: usize| -> (f32, f32) {
        let (e, name) = (&snap.elements[i], if find.titles[i].is_empty() { &find.names[i] } else { &find.titles[i] });
        let there: f32 = name.iter().map(|w| weight(w)).sum::<f32>().max(0.5);
        let asked: f32 = known.len().max(1) as f32;
        let hit: f32 = name.iter().filter(|w| known.contains(w) || known.iter().any(|k| k.len() > 4 && same_word(k, w) > 0.75)).map(|w| weight(w)).sum();
        let help: f32 = name.iter().filter(|w| helps.contains(w.as_str())).count() as f32;
        // All of a short name, or most of what was asked for.
        let mut fits = (hit / there).max(hit / asked).min(1.0) * if hit >= 1.0 { 1.0 } else { 0.3 };
        fits = fits.max((help / there).min(1.0) * 0.8);
        if picked.sure && picked.hits.contains(&i) {
            fits = 2.0;
        }
        if writes && is_field(e) && e.kind != "document" {
            fits = fits.max(0.7);
        }
        if matches!(e.kind, "text" | "document") {
            fits *= 0.5;
        }
        let item = items.iter().position(|&n| n == i).map_or(0.0, |n| (50.0 - 2.0 * n as f32).max(0.0));
        let kind = match e.kind {
            "edit" | "combobox" => 45.0,
            "menuitem" => 48.0,
            "button" | "splitbutton" | "checkbox" | "radio" | "slider" | "spinner" => 22.0,
            "listitem" | "row" | "treeitem" | "tab" => 18.0,
            "link" => 12.0,
            "text" if !e.title.is_empty() => 14.0,
            _ => 5.0,
        };
        let mut less = i as f32 * 0.02;
        if e.name.trim().is_empty() && !is_field(e) {
            less += 30.0;
        }
        // Twenty times "More actions", what cannot be used, and the edge of the window.
        if count[e.name.as_str()] > 2 || !e.enabled || matches!(e.name.as_str(), "Minimize" | "Maximize" | "Restore" | "Close") {
            less += 15.0;
        }
        if find.screen.page.is_some() && !find.screen.on_page(e) && e.kind != "tab" {
            less += 8.0;
        }
        (fits, item.max(kind) + if e.focused { 60.0 } else { 0.0 } - less)
    };
    let mut all: Vec<(usize, f32, f32)> = (0..snap.elements.len()).filter(|&i| !snap.repeats(i)).map(|i| (i, score(i).0, score(i).1)).collect();
    all.sort_by(|a, b| b.1.total_cmp(&a.1));
    let likely: Vec<usize> = all.iter().take(most.min(12)).filter(|a| a.1 >= 0.5).map(|a| a.0).collect();
    all.retain(|a| !likely.contains(&a.0));
    all.sort_by(|a, b| b.2.total_cmp(&a.2));
    let mut rest: Vec<usize> = all.iter().take(most - likely.len()).map(|a| a.0).collect();
    rest.sort_unstable();
    (likely, rest)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A window that somebody has made up.
    #[derive(Default)]
    struct Made(Snapshot);

    impl Made {
        fn add(&mut self, kind: &'static str, name: &str, (left, top, w, h): (i32, i32, i32, i32)) -> &mut Element {
            let id = self.0.elements.len();
            self.0.elements.push(Element::drawn(kind, name, RECT { left, top, right: left + w, bottom: top + h }));
            self.0.elements[id].id = id;
            &mut self.0.elements[id]
        }
        fn link(&mut self, name: &str, address: &str, place: (i32, i32, i32, i32)) -> &mut Element {
            let e = self.add("link", name, place);
            e.address = address.into();
            e
        }
        /// The part of a browser window that is above the page.
        fn browser(tabs: &[&str], address: &str) -> Self {
            let mut m = Self::default();
            for (i, t) in tabs.iter().enumerate() {
                m.add("tab", t, (10 + 200 * i as i32, 5, 195, 30));
                m.add("button", "Close", (180 + 200 * i as i32, 10, 20, 20));
            }
            m.add("button", "New Tab", (800, 5, 30, 30));
            for (i, n) in ["Back", "Forward", "Reload"].iter().enumerate() {
                m.add("button", n, (10 + 40 * i as i32, 40, 35, 35));
            }
            m.add("edit", "Address and search bar", (140, 40, 800, 35)).value = address.into();
            m.add("document", tabs[0], (0, 80, 1280, 1600)).value = address.into();
            m
        }
        fn called(&self, i: usize) -> &str {
            self.0.elements[i].called()
        }
        fn picks(&self, said: &str) -> (Vec<&str>, How, bool) {
            let p = pick_after(said, &self.0, None, 1);
            (p.hits.iter().map(|&i| self.called(i)).collect(), p.how, p.sure)
        }
        /// The one thing that this must mean.
        fn means(&self, table: &[(&str, &str)]) {
            for (said, name) in table {
                let (hits, how, sure) = self.picks(said);
                assert!(sure && hits == [*name], "{said}: {hits:?} {how:?} {sure}, {:?}", understand(said, true));
            }
        }
        fn unsure(&self, all: &[&str]) {
            for said in all {
                let p = self.picks(said);
                assert!(!p.2, "{said}: {p:?} {:?}", understand(said, true));
            }
        }
    }

    const VIDEOS: [&str; 6] = [
        "He's Ready to Do ANYTHING for This Job\u{2026}", "We Built A Second Moon", "Relaxing Piano Music for Studying", "I Survived 100 Days in Space", "Ten Card Tricks Anyone Can Do", "Cooking Pasta Like an Italian",
    ];
    const MAKERS: [&str; 6] = ["Rashford Lane", "MrBeast", "Quiet Hours", "MrBeast", "Magic Mike", "Nonna Lucia"];

    /// The first page of YouTube: videos in rows, with an advert and a row of Shorts.
    fn youtube() -> Made {
        let mut m = Made::browser(&["YouTube", "Inbox (3) - Gmail"], "https://www.youtube.com/");
        m.add("button", "Guide", (10, 90, 40, 40));
        m.link("YouTube Home", "https://www.youtube.com/", (60, 95, 90, 30));
        m.add("combobox", "Search", (400, 92, 400, 36));
        m.add("button", "Search", (800, 92, 60, 36));
        m.add("button", "Search with your voice", (870, 92, 36, 36));
        m.add("button", "Create", (1000, 92, 80, 36));
        for (i, n) in ["Home", "Shorts", "Subscriptions", "You", "History", "Playlists", "Watch later", "Liked videos"].iter().enumerate() {
            m.link(n, &format!("https://www.youtube.com/s{i}"), (10, 150 + 40 * i as i32, 200, 38));
        }
        for (i, n) in ["All", "Music", "Gaming", "Videos", "Podcasts", "Live"].iter().enumerate() {
            m.add("tab", n, (230 + 90 * i as i32, 145, 80, 32));
        }
        // The first place is an advert.
        let place = |n: usize| (230 + 340 * (n % 3) as i32, 200 + 300 * (n / 3) as i32);
        let (x, y) = place(0);
        m.link("", "https://www.googleadservices.com/pagead/aclk?sa=L&ai=x", (x, y, 320, 180));
        m.link("Buy A Better Mattress Today", "https://www.googleadservices.com/pagead/aclk?sa=L&ai=x", (x, y + 190, 280, 40)).title = "Buy A Better Mattress Today".into();
        m.add("text", "Sponsored \u{B7} Sleepy", (x, y + 235, 120, 18));
        for (i, title) in VIDEOS.iter().enumerate().take(5) {
            let (x, y) = place(i + 1);
            let address = format!("https://www.youtube.com/watch?v=vid{i}");
            m.link(["12:04", "", "3:20:11", "", "9 minutes, 2 seconds", ""][i], &format!("{address}&pp=ygU"), (x, y, 320, 180));
            m.link(&format!("{title} 12 minutes"), &address, (x + 45, y + 190, 260, 40)).title = title.to_string();
            m.link(&format!("Go to channel {}", MAKERS[i]), &format!("https://www.youtube.com/@m{}", MAKERS[i].len()), (x, y + 190, 36, 36));
            m.link(MAKERS[i], &format!("https://www.youtube.com/@m{}", MAKERS[i].len()), (x + 45, y + 235, 90, 18));
            m.add("text", "1.2M views 3 days ago", (x + 45, y + 255, 160, 18));
            m.add("button", "More actions", (x + 300, y + 190, 24, 24));
        }
        for (i, n) in ["Cat Jumps", "Dog Sings", "Bird Dances"].iter().enumerate() {
            m.link(&format!("{n}, 3 million views - play Short"), &format!("https://www.youtube.com/shorts/s{i}"), (230 + 200 * i as i32, 780, 180, 320));
        }
        m
    }

    /// Search results on YouTube: one below the other, with a playlist and Shorts between.
    fn found_on_youtube() -> Made {
        let mut m = Made::browser(&["piano - YouTube"], "https://www.youtube.com/results?search_query=piano");
        m.add("combobox", "Search", (400, 92, 400, 36)).value = "piano".into();
        m.add("button", "Search", (800, 92, 60, 36));
        for (i, n) in ["All", "Shorts", "Videos", "Unwatched", "Watched"].iter().enumerate() {
            m.add("tab", n, (230 + 90 * i as i32, 145, 80, 32));
        }
        for i in 0..6 {
            let (x, y, address) = (230, 200 + 230 * i as i32, format!("https://www.youtube.com/watch?v=vid{i}"));
            m.link("", &format!("{address}&pp=a"), (x, y, 360, 200));
            m.link(&format!("{} 12 minutes", VIDEOS[i]), &format!("{address}&pp=b"), (x + 375, y, 500, 28)).title = VIDEOS[i].into();
            m.link(MAKERS[i], &format!("https://www.youtube.com/@m{i}"), (x + 375, y + 60, 100, 18));
            m.add("button", "Action menu", (x + 900, y, 24, 24));
        }
        m
    }

    /// Results of Google, with two adverts and questions between.
    fn google() -> Made {
        let mut m = Made::browser(&["cheap flights to goa - Google Search"], "https://www.google.com/search?q=cheap+flights+to+goa");
        m.link("Go to Google Home", "https://www.google.com/", (20, 95, 90, 30));
        m.add("combobox", "Search", (160, 92, 500, 40)).value = "cheap flights to goa".into();
        m.add("button", "Google Search", (670, 92, 40, 40));
        for (i, n) in ["AI Mode", "All", "Images", "News", "Videos", "Shopping", "More"].iter().enumerate() {
            m.link(n, &format!("https://www.google.com/search?q=cheap&udm={i}"), (160 + 70 * i as i32, 140, 60, 30));
        }
        m.add("text", "Sponsored results", (160, 185, 130, 20));
        for (i, n) in ["Flights To Goa From $49", "Book Goa Flights - Lowest Fares"].iter().enumerate() {
            m.link(&format!("{n} Fly www.fly{i}.com"), &format!("https://www.google.com/aclk?sa=l&ai=D{i}&adurl="), (160, 210 + 100 * i as i32, 500, 50)).title = n.to_string();
        }
        m.add("button", "Hide sponsored results", (160, 410, 200, 24));
        for (i, n) in ["Cheap Flights to Goa - Skyscanner", "Goa Flight Tickets | MakeMyTrip", "Flights to Goa (GOI) - Expedia", "How to Fly to Goa for Less"].iter().enumerate() {
            let (y, address) = (450 + 130 * i as i32, format!("https://www.site{i}.com/goa"));
            m.link(&format!("{n} site{i} https://www.site{i}.com \u{203A} goa"), &address, (160, y, 520, 50)).title = n.to_string();
            m.add("button", "About this result", (640, y, 24, 24));
            m.add("text", "Find the cheapest month and even day to fly there", (160, y + 60, 520, 40));
            if i == 1 {
                for (j, q) in ["What is the cheapest month to fly to Goa?", "Which airline is best for Goa?"].iter().enumerate() {
                    m.add("button", q, (160, y + 105 + 12 * j as i32, 520, 12)).state = "collapsed".into();
                }
            }
        }
        m.add("text", "Videos", (160, 990, 100, 24)).title = "Videos".into();
        for (i, n) in ["Goa Travel Guide 2026", "Goa on a Budget"].iter().enumerate() {
            m.link(&format!("{n} YouTube 3 months ago"), &format!("https://www.youtube.com/watch?v=goa{i}"), (160, 1020 + 90 * i as i32, 500, 50)).title = n.to_string();
        }
        m.link("Goa Airport - Wikipedia", "https://en.wikipedia.org/wiki/Goa_Airport", (160, 1220, 520, 50)).title = "Goa Airport - Wikipedia".into();
        for (i, n) in ["Help", "Send feedback", "Privacy", "Terms"].iter().enumerate() {
            m.link(n, &format!("https://policies.google.com/{i}"), (160 + 100 * i as i32, 1400, 80, 20));
        }
        m
    }

    /// Mails in a table. Every cell is called a row as well.
    fn mail() -> Made {
        let mut m = Made::browser(&["Inbox (3)"], "https://mail.example.com/#inbox");
        m.add("button", "Compose", (10, 100, 120, 40));
        for (i, n) in ["Inbox", "Starred", "Sent", "Drafts"].iter().enumerate() {
            m.link(n, &format!("https://mail.example.com/#{n}"), (10, 160 + 30 * i as i32, 120, 28));
        }
        for (i, (who, what)) in [("Anna Bell", "Lunch on Friday?"), ("City Bank", "Your statement is ready"), ("GitHub", "Pull request 12 was merged"), ("Tom", "Photos from the trip")].iter().enumerate() {
            let y = 160 + 40 * i as i32;
            m.add("row", &format!("Select Not starred {who} {what} {} Dec", i + 1), (230, y, 1000, 38));
            m.add("row", "Select", (230, y, 30, 38));
            m.add("checkbox", "Select", (235, y + 8, 20, 20)).state = "off".into();
            m.add("row", who, (280, y, 200, 38));
            m.add("row", &format!("{what} - Hello"), (490, y, 600, 38));
            if i != 3 {
                m.link(&format!("{what} - Hello"), &format!("https://mail.example.com/#inbox/{i}"), (495, y + 5, 500, 25));
            }
        }
        m
    }

    fn explorer() -> Made {
        let mut m = Made::default();
        m.0.files = true;
        m.add("tab", "Downloads", (10, 5, 200, 30));
        m.add("button", "Back", (10, 45, 30, 30));
        m.add("button", "Delete", (400, 85, 40, 30));
        m.add("edit", "Search Downloads", (900, 45, 250, 30));
        for (i, n) in ["Home", "Gallery", "Desktop", "Downloads", "Documents", "Pictures", "This PC"].iter().enumerate() {
            m.add("treeitem", n, (10, 130 + 32 * i as i32, 180, 30));
        }
        for (i, (n, kind)) in [("Photos", "File folder"), ("Work", "File folder"), ("budget 2026.xlsx", "Excel sheet"), ("resume final.pdf", "PDF"), ("resume old.pdf", "PDF"), ("setup.exe", "Application")].iter().enumerate() {
            let y = 160 + 24 * i as i32;
            m.add("listitem", n, (220, y, 900, 23));
            m.add("edit", "Name", (240, y + 2, 300, 19)).value = n.to_string();
            m.add("edit", "Type", (700, y + 2, 200, 19)).value = kind.to_string();
        }
        m
    }

    fn settings() -> Made {
        let mut m = Made::default();
        m.add("button", "Back", (5, 5, 40, 30));
        m.add("edit", "Search box, Find a setting", (15, 90, 280, 34));
        for (i, n) in ["Home", "System", "Bluetooth & devices", "Network & internet", "Personalization", "Apps", "Accounts", "Time & language"].iter().enumerate() {
            m.add("listitem", n, (15, 140 + 38 * i as i32, 280, 36));
        }
        for (i, (n, d)) in [("Bluetooth", "on"), ("Mobile devices", "off"), ("Night light", "off")].iter().enumerate() {
            let y = 140 + 80 * i as i32;
            m.add("text", n, (340, y, 200, 20));
            m.add("button", n, (900, y, 60, 30)).state = d.to_string();
        }
        m.add("button", "Add device", (340, 420, 140, 32));
        m.add("button", "View more devices", (340, 470, 180, 32));
        m.add("text", "More Bluetooth settings", (340, 520, 200, 20));
        m
    }

    fn form() -> Made {
        let mut m = Made::browser(&["Sign up"], "https://example.com/new");
        for (i, n) in ["First name", "Last name", "E-mail address", "City"].iter().enumerate() {
            m.add("text", n, (300, 150 + 80 * i as i32, 100, 20));
            m.add("edit", n, (300, 172 + 80 * i as i32, 400, 36));
        }
        m.add("checkbox", "I agree to the terms", (300, 480, 20, 20)).state = "off".into();
        m.add("checkbox", "Send me the newsletter", (300, 510, 20, 20)).state = "on".into();
        m.link("terms", "https://example.com/terms", (420, 480, 50, 20));
        for (i, y) in [560, 640].iter().enumerate() {
            m.add("text", ["Home address", "Work address"][i], (300, *y, 120, 20));
            m.add("button", "Edit", (640, *y, 60, 30));
        }
        m.add("button", "Create account", (300, 740, 160, 40));
        m.add("button", "Cancel", (480, 740, 100, 40));
        m
    }

    fn names<'a>(m: &'a Made, all: &[usize]) -> Vec<&'a str> {
        all.iter().map(|&i| m.called(i)).collect()
    }

    #[test]
    fn main_items_are_what_the_user_would_count() {
        let m = youtube();
        assert_eq!(names(&m, &main_items(&m.0)), VIDEOS[..5]);
        let m = found_on_youtube();
        assert_eq!(names(&m, &main_items(&m.0)), VIDEOS);
        let m = google();
        assert_eq!(names(&m, &main_items(&m.0)), ["Cheap Flights to Goa - Skyscanner", "Goa Flight Tickets | MakeMyTrip", "Flights to Goa (GOI) - Expedia", "How to Fly to Goa for Less", "Goa Airport - Wikipedia"]);
        let m = mail();
        assert_eq!(names(&m, &main_items(&m.0)), ["Lunch on Friday? - Hello", "Your statement is ready - Hello", "Pull request 12 was merged - Hello", "Select Not starred Tom Photos from the trip 4 Dec"]);
        let m = explorer();
        assert_eq!(names(&m, &main_items(&m.0)), ["Photos", "Work", "budget 2026.xlsx", "resume final.pdf", "resume old.pdf", "setup.exe"]);
        let m = form();
        assert!(main_items(&m.0).is_empty() && numbered(&m.0, 10, 80).is_empty(), "{:?}", names(&m, &main_items(&m.0)));
        assert!(main_items(&Snapshot::default()).is_empty());
        let line = numbered(&google().0, 2, 12);
        assert!(line.contains("1. \"Cheap Flight...\" (e") && line.contains(" 2. \"") && line.ends_with(", ...\n") && !line.contains(" 3. "), "{line}");
    }

    #[test]
    fn a_row_need_not_be_straight() {
        let mut all = [(30, 100), (10, 104), (20, 97), (5, 140), (50, 131), (0, 97)];
        in_rows(&mut all, 10, |p| p.1, |p| p.0);
        assert_eq!(all, [(0, 97), (10, 104), (20, 97), (30, 100), (5, 140), (50, 131)]);
        in_rows(&mut [(0, 0); 0], 10, |p| p.1, |p| p.0);
    }

    #[test]
    fn several_can_be_opened_at_once() {
        let m = youtube();
        for (said, which) in [
            ("Can you open up the first video in another tab the second video in another tab and uh fourth video in another", vec![0, 1, 3]),
            ("open the first, second and fourth video in new tabs", vec![0, 1, 3]),
            ("open first two videos in new tabs", vec![0, 1]),
            ("open the first and the third video", vec![0, 2]),
            ("open videos one, two and five in separate tabs", vec![0, 1, 4]),
            ("open the last two videos in a new tab each", vec![3, 4]),
            ("open top 3 videos in new tabs", vec![0, 1, 2]),
            ("open the third video in a new tab", vec![2]),
            ("open video number two in another tab please", vec![1]),
        ] {
            let (hits, how, sure) = m.picks(said);
            assert!(sure && how == How::NewTab && hits == which.iter().map(|&i| VIDEOS[i]).collect::<Vec<_>>(), "{said}: {hits:?} {how:?} {sure} {:?}", understand(said, true));
        }
    }

    #[test]
    fn one_is_found_by_its_place_or_its_name() {
        let m = youtube();
        m.means(&[
            ("open the second video", VIDEOS[1]),
            ("play the 3rd video", VIDEOS[2]),
            ("click on the first one", VIDEOS[0]),
            ("the last one", VIDEOS[4]),
            ("open the second last video", VIDEOS[3]),
            ("Can you open up a video in the YouTube any random video", VIDEOS[1]),
            ("Okay, click on the title which says he is ready to do anything for this job", VIDEOS[0]),
            ("open the video called second moon", VIDEOS[1]),
            ("open the video about card tricks", VIDEOS[4]),
            ("play the one with the piano music", VIDEOS[2]),
            ("open the video by quiet hours", VIDEOS[2]),
            ("click on we built a second moon", VIDEOS[1]),
            ("open the second video by mr beast", VIDEOS[3]),
            ("Uh click on the video button videos in the Youtube", "Videos"),
            ("click on videos", "Videos"),
            ("click on shorts", "Shorts"),
            ("open the first short", "Cat Jumps, 3 million views - play Short"),
            ("go to subscriptions", "Subscriptions"),
            ("click on gaming", "Gaming"),
            ("click on the music tab", "Music"),
            ("switch to the gmail tab", "Inbox (3) - Gmail"),
            ("click on the search box", "Search"),
            ("click the watch later link", "Watch later"),
            ("click on reload", "Reload"),
        ]);
        assert_eq!(m.0.elements[pick_after("click the search bar", &m.0, None, 0).hits[0]].kind, "combobox");
        m.unsure(&["open the video", "open the video by mrbeast", "click on more actions", "open the ninth video", "open the video about gardening", "delete everything", "what is this", "open a new window", "open the first video in a new window", "", "the"]);
        m.unsure(&["delete the second video", "download the first video", "copy the first link", "tell me about the first video", "search for the second world war", "what is the first video about", "close the second tab", "read the first title", "is the second video good", "click it", "open that"]);
        // "The next one" is counted from the last.
        let second = pick_after("open the second video", &m.0, None, 0).hits[0];
        let next = |said: &str| names(&m, &pick_after(said, &m.0, Some(second), 0).hits).concat();
        assert_eq!((next("open the next one"), next("open the previous video")), (VIDEOS[2].to_string(), VIDEOS[0].to_string()));
    }

    #[test]
    fn results_are_counted_without_adverts() {
        let m = google();
        m.means(&[
            ("open the first result", "Cheap Flights to Goa - Skyscanner"),
            ("click on the first link", "Cheap Flights to Goa - Skyscanner"),
            ("open the third website", "Flights to Goa (GOI) - Expedia"),
            ("open the last result", "Goa Airport - Wikipedia"),
            ("open the first video", "Goa Travel Guide 2026"),
            ("open make my trip", "Goa Flight Tickets | MakeMyTrip"),
            ("click on the expedia link", "Flights to Goa (GOI) - Expedia"),
            ("open sky scanner", "Cheap Flights to Goa - Skyscanner"),
            ("go to images", "Images"),
            ("click on videos", "Videos"),
        ]);
        m.unsure(&["open the seventh result", "open the flights", "open the result"]);
        mail().means(&[("open the second mail", "Your statement is ready - Hello"), ("open the mail from tom", "Tom"), ("open the last message", "Select Not starred Tom Photos from the trip 4 Dec"), ("click compose", "Compose")]);
        let m = found_on_youtube();
        m.means(&[("open the fifth video", VIDEOS[4]), ("play the video from nonna lucia", VIDEOS[5])]);
    }

    #[test]
    fn files_open_with_a_double_click() {
        let m = explorer();
        for (said, name, how) in [
            ("open the first folder", "Photos", How::Double),
            ("open the second folder", "Work", How::Double),
            ("open the first file", "budget 2026.xlsx", How::Double),
            ("open the last file", "setup.exe", How::Double),
            ("open budget 2026", "budget 2026.xlsx", How::Double),
            ("open the final resume", "resume final.pdf", How::Double),
            ("select the third item", "budget 2026.xlsx", How::Click),
            ("right click on resume old", "resume old.pdf", How::Right),
            ("double click on work", "Work", How::Double),
            ("click on documents", "Documents", How::Click),
        ] {
            assert_eq!(m.picks(said), (vec![name], how, true), "{said} {:?}", understand(said, true));
        }
        m.unsure(&["open the resume", "open the first file in a new tab"]);
    }

    #[test]
    fn controls_are_found_by_what_they_are() {
        settings().means(&[
            ("click on personalization", "Personalization"),
            ("open network and internet", "Network & internet"),
            ("turn to apps", "Apps"),
            ("click add device", "Add device"),
            ("click on view more", "View more devices"),
            ("click the second toggle", "Mobile devices"),
        ]);
        let m = form();
        m.means(&[
            ("click on first name", "First name"),
            ("click on the city field", "City"),
            ("focus on the email address", "E-mail address"),
            ("click the second field", "Last name"),
            ("tick I agree to the terms", "I agree to the terms"),
            ("check the newsletter box", "Send me the newsletter"),
            ("press create account", "Create account"),
            ("click the cancel button", "Cancel"),
        ]);
        let p = pick_after("click the second edit button", &m.0, None, 0);
        assert!(p.sure && m.0.elements[p.hits[0]].rect.top == 640, "{p:?}");
        assert!(matches!(m.0.elements[pick_after("click on first name", &m.0, None, 0).hits[0]].kind, "edit"));
        m.unsure(&["click edit", "click on the button"]);
    }

    #[test]
    fn little_words_make_a_difference_in_short_names() {
        let mut m = Made::default();
        for (i, n) in ["Sign up", "Save", "Pay", "Turn off", "He's Ready to Do ANYTHING", "I don't know", "Skip navigation", "Skip Ads"].iter().enumerate() {
            m.add("button", n, (10, 40 * i as i32, 200, 30));
        }
        m.unsure(&["click sign in", "click on save as", "click play", "click turn on"]);
        m.means(&[("click on sign up", "Sign up"), ("click he is ready", "He's Ready to Do ANYTHING"), ("click on I do not know", "I don't know"), ("press save", "Save"), ("click skip", "Skip Ads")]);
        assert_eq!(words("He's We\u{2019}re you are do not cannot 2 two"), ["hes", "were", "youre", "dont", "cannot", "2", "2"]);
    }

    #[test]
    fn an_ai_may_name_things_loosely() {
        let m = youtube();
        let name = |on: &str, field: bool| meant(on, field, &m.0).map(|i| (m.called(i).to_string(), m.0.elements[i].kind));
        assert_eq!(name("2nd video", false), Some((VIDEOS[1].into(), "link")));
        assert_eq!(name("Search box", true), Some(("Search".into(), "combobox")));
        assert_eq!(name("search", true), Some(("Search".into(), "combobox")));
        assert_eq!(name("Address bar", true), Some(("Address and search bar".into(), "edit")));
        assert_eq!(name("We Built a Second Moon", false), Some((VIDEOS[1].into(), "link")));
        assert_eq!((name("Watch", false), name("Search with", false), name("Second Sun", false)), (None, None, None));
        assert_eq!(name("Create button", false), Some(("Create".into(), "button")));
        assert_eq!(name("Subscribe", false), None);
        assert_eq!(name("Open History", false), None, "that may be another control");
        assert_eq!(name("Home", true), None);
        assert!(is_place("2nd video") && is_place("the last one") && !is_place("Second Life") && !is_place("Save"));
        let near = nearest("search the voice", &m.0, 3);
        assert!(near.starts_with("e") && near.contains("\"Search with your voice\"") && near.split(", ").count() == 3, "{near}");
        assert_eq!(nearest("zebra", &m.0, 3), "");
    }

    #[test]
    fn a_small_model_sees_what_fits_first() {
        let m = youtube();
        let (likely, rest) = choose("search for lofi music", &m.0, 12);
        assert_eq!(m.0.elements[likely[0]].kind, "combobox", "{:?}", names(&m, &likely));
        assert!(names(&m, &likely).contains(&"Search") && likely.len() + rest.len() == 12);
        assert!(rest.windows(2).all(|w| w[0] < w[1]) && rest.iter().all(|i| !likely.contains(i)));
        let (likely, rest) = choose("open the third video", &m.0, 12);
        assert_eq!(m.called(likely[0]), VIDEOS[2]);
        assert!(VIDEOS[..5].iter().filter(|v| names(&m, &rest).contains(*v)).count() >= 4, "{:?}", names(&m, &rest));
        assert!(!names(&m, &rest).contains(&"More actions"));
        let (likely, _) = choose("mute it and make it louder", &m.0, 12);
        assert!(likely.is_empty(), "{:?}", names(&m, &likely));
    }
}
