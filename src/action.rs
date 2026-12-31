//! The vocabulary Claude may use, one JSON object per line. Anything outside
//! it is rejected.
use crate::draw::Shape;
use crate::ink::How;
use crate::pc::Power;
use anyhow::{Context, Result};
use serde::de::Error;
use serde::{Deserialize, Deserializer};
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum Action {
    OpenApp { name: String },
    OpenUrl { url: String },
    OpenPath { path: String },
    FocusWindow { title: String },
    Click {
        /// An ID from the latest list, the exact name of a control, or its place
        /// among the main things on a page, such as "2nd video".
        #[serde(alias = "id", alias = "name")]
        on: String,
        #[serde(default)]
        button: Button,
        #[serde(default)]
        double: bool,
        /// Open a link in a tab of its own, behind the others.
        #[serde(default)]
        new_tab: bool,
    },
    ClickAt {
        x: i32,
        y: i32,
        #[serde(default)]
        button: Button,
        #[serde(default)]
        double: bool,
    },
    Type {
        text: String,
        #[serde(default, alias = "id", alias = "name")]
        on: Option<String>,
        #[serde(default)]
        replace: bool,
    },
    Key { keys: String },
    Scroll {
        direction: Direction,
        #[serde(default = "default_scroll")]
        amount: i32,
        #[serde(default, alias = "id", alias = "name")]
        on: Option<String>,
    },
    Draw {
        #[serde(flatten)]
        shape: Shape,
    },
    Wait { ms: u64 },
    WaitFor {
        text: String,
        #[serde(default)]
        gone: bool,
        #[serde(default = "default_wait")]
        ms: u64,
    },
    Screenshot {
        /// Of all screens, and not only of the window.
        #[serde(default)]
        all: bool,
    },
    Window {
        #[serde(rename = "do")]
        how: Place,
        #[serde(default)]
        title: Option<String>,
    },
    Timer {
        #[serde(default)]
        seconds: Option<u64>,
        #[serde(default)]
        at: Option<String>,
        #[serde(default)]
        text: String,
        /// The number of the timer to end, or "all".
        #[serde(default)]
        cancel: Value,
    },
    /// The sound of the PC: a level, a change, or silence.
    Volume {
        #[serde(default)]
        percent: Option<u8>,
        #[serde(default)]
        by: Option<i32>,
        #[serde(default)]
        mute: Option<bool>,
    },
    Power {
        #[serde(rename = "do")]
        how: Power,
    },
    ReadPage { question: String },
    LookUp { question: String },
    /// Something about Autumn herself.
    Autumn(Change),
    /// Large words on the screen itself.
    Write {
        text: String,
        /// A side of the screen, or a control to write next to.
        #[serde(default, alias = "on", alias = "id", alias = "place")]
        at: Option<String>,
        #[serde(default, deserialize_with = "large")]
        size: bool,
    },
    /// Show the user a control, and say what it is.
    Mark {
        #[serde(alias = "id", alias = "name", alias = "at")]
        on: String,
        #[serde(default, alias = "label")]
        text: String,
        #[serde(default)]
        how: How,
    },
    /// Lines to tick off, on the screen itself.
    List {
        #[serde(default)]
        title: String,
        #[serde(alias = "lines", deserialize_with = "lines")]
        items: Vec<String>,
    },
    /// The line with this number, from 1, is done.
    Tick {
        #[serde(alias = "line", alias = "item", alias = "number", deserialize_with = "number")]
        n: usize,
    },
    /// Take away everything that was written, marked and listed.
    Wipe,
}

impl Action {
    /// It only shows something on the screen, and touches no window. So what was
    /// typed before it is still what the next key is about.
    pub fn only_shows(&self) -> bool {
        matches!(self, Self::Write { .. } | Self::Mark { .. } | Self::List { .. } | Self::Tick { .. } | Self::Wipe)
    }
}

/// What the user wants to be different about Autumn.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Change {
    pub model: Option<String>,
    pub effort: Option<String>,
    pub place: Option<String>,
    /// With what she answers: "voice", "text" or "both".
    pub replies: Option<String>,
    pub look: Option<String>,
    /// Whose voice she has: "Autumn", or the name of the man.
    pub voice: Option<String>,
    pub humour: Option<String>,
    pub language: Option<String>,
    /// Open her settings.
    pub settings: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Place { Left, Right, Maximize, Minimize, Restore, Close, OtherScreen }

#[derive(Debug, Clone, Copy, PartialEq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Button {
    #[default]
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

fn default_scroll() -> i32 {
    5
}
fn default_wait() -> u64 {
    5000
}

fn large<'de, D: Deserializer<'de>>(d: D) -> Result<bool, D::Error> {
    Ok(matches!(Value::deserialize(d)?.as_str(), Some("large" | "big" | "huge")))
}

/// Some write a number as a text.
fn number<'de, D: Deserializer<'de>>(d: D) -> Result<usize, D::Error> {
    let v = Value::deserialize(d)?;
    let n = v.as_u64().or_else(|| v.as_str()?.trim().parse().ok());
    n.map(|n| n as usize).ok_or_else(|| D::Error::custom("this must be the number of a line"))
}

/// The lines of a list, and some write them as one text. The signs that lists
/// have in a text are not wanted, because this one has its own.
fn lines<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    let text = |v: &Value| v.as_str().map_or_else(|| v.as_number().map(ToString::to_string).unwrap_or_default(), String::from);
    let all: Vec<String> = match Value::deserialize(d)? {
        Value::Array(all) => all.iter().map(text).collect(),
        v => text(&v).lines().map(String::from).collect(),
    };
    let clean = |l: &String| {
        let mut l = l.trim();
        for sign in ["- ", "* ", "\u{2022} ", "[ ] ", "[x] "] {
            l = l.strip_prefix(sign).unwrap_or(l).trim_start();
        }
        // "1. ", but not "1.5 litres" or "2 eggs".
        let digits = l.trim_start_matches(|c: char| c.is_ascii_digit());
        if digits.len() < l.len() { digits.strip_prefix(". ").or(digits.strip_prefix(") ")).unwrap_or(l).to_string() } else { l.to_string() }
    };
    Ok(all.iter().map(clean).filter(|l| !l.is_empty()).collect())
}

/// One line of a reply.
#[derive(Debug, PartialEq)]
pub enum Line {
    Step {
        action: Action,
        /// Set when Claude thinks the step has real-world consequences.
        risk: Option<String>,
    },
    Note(Note),
}

#[derive(Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Note {
    /// Spoken and shown.
    pub say: String,
    /// Only shown.
    pub show: String,
    pub done: bool,
    /// Set when Claude needs an answer from the user.
    pub question: Option<String>,
    /// The sentence breaks off, so the question comes only if nothing follows.
    pub more: bool,
    pub remember: Option<String>,
    pub forget: Option<String>,
    /// For Claude itself.
    pub note: Option<String>,
    /// What the task is called while it runs, in two to five words.
    pub title: Option<String>,
}

pub fn parse_line(object: &str) -> Result<Line> {
    let mut v: Value = serde_json::from_str(object).context("a line was not valid JSON")?;
    if let Some(o) = v.as_object_mut() {
        // Some write down every field that they know, and 512.0 for 512.
        o.retain(|_, x| !x.is_null());
        for k in ["x", "y", "amount", "ms", "seconds", "percent", "by"] {
            if let Some(n) = o.get(k).filter(|n| n.is_f64()).and_then(Value::as_f64) {
                o.insert(k.into(), (n.round() as i64).into());
            }
        }
    }
    // An ending is sometimes written like a step.
    let ending = matches!(v["action"].as_str(), Some("done" | "say" | "show" | "question" | "remember" | "forget" | "note" | "title"));
    if let Some(o) = v.as_object_mut().filter(|_| ending) {
        if o.remove("action").is_some_and(|a| a == "done") {
            o.insert("done".into(), true.into());
        }
    }
    if v.get("action").is_none() {
        let mut n: Note = serde_json::from_value(v).context("a line was neither a step nor an ending")?;
        // Some fill in every field that they know.
        n.question = n.question.filter(|q| !q.trim().is_empty());
        return Ok(Line::Note(n));
    }
    let risk = match v.get("risk") {
        None | Some(Value::Null | Value::Bool(false)) => None,
        Some(Value::String(s)) if s.trim().is_empty() => None,
        Some(Value::String(s)) => Some(s.clone()),
        // Any other mark still means Claude had doubts.
        Some(_) => Some("Claude marked this step as risky".into()),
    };
    Ok(Line::Step { action: serde_json::from_value(v).context("a step was not valid")?, risk })
}

/// Finds complete JSON objects in a reply that is still being written. Text
/// around them, such as code fences, is ignored.
#[derive(Default)]
pub struct Scanner {
    part: String,
    depth: usize,
    /// Lists that are open directly in the outermost object.
    lists: usize,
    in_text: bool,
    escaped: bool,
}

impl Scanner {
    pub fn feed(&mut self, more: &str) -> Vec<String> {
        let mut found = Vec::new();
        for c in more.chars() {
            if self.depth == 0 && c != '{' {
                continue;
            }
            self.part.push(c);
            if self.in_text {
                match c {
                    _ if self.escaped => self.escaped = false,
                    '\\' => self.escaped = true,
                    '"' => self.in_text = false,
                    _ => {}
                }
                continue;
            }
            match c {
                '"' => self.in_text = true,
                '[' if self.depth == 1 => self.lists += 1,
                ']' if self.depth == 1 => self.lists = self.lists.saturating_sub(1),
                // No line has a list of objects. So this is one line of several
                // that somebody has put into an object: {"lines":[{...},{...}]}
                '{' if self.depth == 1 && self.lists == 1 => {
                    self.part = c.into();
                    self.lists = 0;
                }
                '{' => self.depth += 1,
                '}' => {
                    self.depth -= 1;
                    if self.depth == 0 {
                        self.lists = 0;
                        found.push(std::mem::take(&mut self.part));
                    }
                }
                _ => {}
            }
        }
        found
    }

    /// True if the reply stopped in the middle of an object.
    pub fn cut_off(&self) -> bool {
        self.depth > 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(s: &str) -> Action {
        match parse_line(s).unwrap() {
            Line::Step { action, .. } => action,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn finds_lines_however_they_arrive() {
        let reply = "Sure:\n```json\n{\"action\":\"type\",\"text\":\"a } b {\\\" c\"}\n{\"action\":\"draw\",\"line\":[[1,2],[3,4]]}\n{\"done\":true}\n```";
        let whole = Scanner::default().feed(reply);
        assert_eq!(whole.len(), 3);
        let mut slow = Scanner::default();
        let parts: Vec<String> = reply.chars().flat_map(|c| slow.feed(&c.to_string())).collect();
        assert_eq!(parts, whole);
        assert!(!slow.cut_off());
        slow.feed("{\"action\":\"cl");
        assert!(slow.cut_off());
        // Some models put all lines into one object.
        let framed = Scanner::default().feed("{\"lines\": [ {\"action\":\"draw\",\"line\":[[1,2],[3,4]]},\n{\"say\":\"a [{ b\"} , {\"done\":true}]}");
        assert_eq!(framed, ["{\"action\":\"draw\",\"line\":[[1,2],[3,4]]}", "{\"say\":\"a [{ b\"}", "{\"done\":true}"]);
        assert_eq!(step(&whole[0]), Action::Type { text: "a } b {\" c".into(), on: None, replace: false });
    }

    #[test]
    fn rejects_unknown_steps_and_notes() {
        for bad in ["{\"action\":\"run_shell\",\"cmd\":\"x\"}", "{\"actions\":[]}", "{\"action\":\"draw\"}", "{\"action\":\"click\"}", "{oops}"] {
            assert!(parse_line(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn reads_steps_with_defaults() {
        assert_eq!(step("{\"action\":\"scroll\",\"direction\":\"down\"}"), Action::Scroll { direction: Direction::Down, amount: 5, on: None });
        let click = |on: &str| Action::Click { on: on.into(), button: Button::Left, double: false, new_tab: false };
        assert_eq!(step("{\"action\":\"click\",\"on\":\"e3\"}"), click("e3"));
        assert_eq!(step("{\"action\":\"click\",\"id\":\"e3\"}"), click("e3"));
        assert_eq!(step("{\"action\":\"click\",\"on\":\"2nd video\",\"new_tab\":true}"), Action::Click { on: "2nd video".into(), button: Button::Left, double: false, new_tab: true });
        assert_eq!(step("{\"action\":\"screenshot\"}"), Action::Screenshot { all: false });
        assert_eq!(step("{\"action\":\"screenshot\",\"all\":true}"), Action::Screenshot { all: true });
        assert_eq!(step("{\"action\":\"draw\",\"oval\":[1,2,3,4.5]}"), Action::Draw { shape: Shape::Oval([1.0, 2.0, 3.0, 4.5]) });
        assert_eq!(step("{\"action\":\"draw\",\"dot\":[5,6],\"risk\":null}"), Action::Draw { shape: Shape::Dot([5.0, 6.0]) });
    }

    #[test]
    fn reads_what_to_show_however_it_is_written() {
        let write = |text: &str, at: Option<&str>, size| Action::Write { text: text.into(), at: at.map(Into::into), size };
        let mark = |on: &str, text: &str, how| Action::Mark { on: on.into(), text: text.into(), how };
        let list = |title: &str, items: &[&str]| Action::List { title: title.into(), items: items.iter().map(|i| i.to_string()).collect() };
        for (line, action) in [
            (r#"{"action":"write","text":"Thank you","at":"center"}"#, write("Thank you", Some("center"), false)),
            (r#"{"action":"write","text":"42","size":"large"}"#, write("42", None, true)),
            (r#"{"action":"write","text":"Here","on":"e12","size":null}"#, write("Here", Some("e12"), false)),
            (r#"{"action":"mark","on":"e12","text":"Click here"}"#, mark("e12", "Click here", How::Circle)),
            (r#"{"action":"mark","id":"Save","how":"arrow"}"#, mark("Save", "", How::Arrow)),
            (r#"{"action":"mark","on":"e3","label":"This","how":"box"}"#, mark("e3", "This", How::Circle)),
            (r#"{"action":"list","title":"Swiss clock","items":["Red second hand","Fine ticks"]}"#, list("Swiss clock", &["Red second hand", "Fine ticks"])),
            (r#"{"action":"list","items":"1. Eggs\n2) 1.5 litres of milk\n- [ ] 2 lemons\n\n"}"#, list("", &["Eggs", "1.5 litres of milk", "2 lemons"])),
            (r#"{"action":"list","items":["\u2022 One", 2, ""]}"#, list("", &["One", "2"])),
            (r#"{"action":"tick","n":1}"#, Action::Tick { n: 1 }),
            (r#"{"action":"tick","line":" 2 "}"#, Action::Tick { n: 2 }),
            (r#"{"action":"wipe"}"#, Action::Wipe),
        ] {
            assert_eq!(step(line), action, "{line}");
            assert!(action.only_shows());
            // It also arrives as one line.
            assert_eq!(Scanner::default().feed(line), [line]);
        }
        for bad in [r#"{"action":"write"}"#, r#"{"action":"mark","text":"Click here"}"#, r#"{"action":"list","title":"x"}"#, r#"{"action":"tick","n":"first"}"#, r#"{"action":"tick","n":-1}"#] {
            assert!(parse_line(bad).is_err(), "{bad}");
        }
        assert!(!step(r#"{"action":"wait","ms":5}"#).only_shows());
    }

    #[test]
    fn keeps_every_sign_of_risk() {
        let risk = |r: &str| match parse_line(&format!("{{\"action\":\"key\",\"keys\":\"enter\"{r}}}")).unwrap() {
            Line::Step { risk, .. } => risk,
            other => panic!("{other:?}"),
        };
        assert_eq!(risk(""), None);
        assert_eq!(risk(",\"risk\":false"), None);
        assert_eq!(risk(",\"risk\":\" \""), None);
        assert_eq!(risk(",\"risk\":\"sends the message\"").as_deref(), Some("sends the message"));
        assert!(risk(",\"risk\":true").is_some());
    }

    #[test]
    fn reads_endings() {
        let note = |s: &str| match parse_line(s).unwrap() {
            Line::Note(n) => n,
            other => panic!("{other:?}"),
        };
        assert_eq!(note("{\"done\":true,\"say\":\"Drew a hut.\"}"), Note { say: "Drew a hut.".into(), done: true, ..Default::default() });
        assert_eq!(note("{\"question\":\"Which one?\"}").question.as_deref(), Some("Which one?"));
        // Written like steps.
        assert_eq!(note("{\"action\":\"done\",\"say\":\"Drew a hut.\"}"), Note { say: "Drew a hut.".into(), done: true, ..Default::default() });
        assert_eq!(note("{\"action\":\"question\",\"question\":\"Which one?\"}").question.as_deref(), Some("Which one?"));
    }
}
