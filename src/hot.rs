//! Words that the speech recognition should expect: the names of what there is on
//! this PC, and what people say to her all the time. Without them, "Paint" becomes
//! "pane" and "Jarvis" becomes "harvest" as soon as somebody has an accent.
use std::collections::HashMap;
use std::path::Path;

/// How much each part of an expected word counts. With 3, she hears "Chrome" in
/// everything. With 1, half of the names stay as wrong as without it.
pub const SCORE: f32 = 1.5;
/// So many are enough. Each one makes it a little likelier to hear it by mistake.
const MOST: usize = 160;

/// What is said to her every day, apart from names. All of these were heard as
/// something else.
const DAILY: &[&str] = &[
    "Hey Autumn", "Autumn", "Hey Jarvis", "Jarvis", "the Paint", "File Explorer", "file explorer", "YouTube", "ChatGPT", "Gmail", "upper monitor", "other monitor", "left monitor", "right monitor",
    "monitor", "tabs", "tab", "windows", "window", "browser", "a hut", "the hut", "not to save", "volume", "timer", "settings", "screenshot", "downloads", "Minimize", "minimize", "maximize",
    "Scroll down", "Scroll up", "Undo the last", "Switch to", "Switch back to", "Remove", "Close all",
];

/// The parts of which the recogniser makes its words, each with its number. They
/// were joined in this order when it was made.
pub struct Parts(HashMap<String, u32>);

/// Where a word begins.
const START: char = '\u{2581}';

impl Parts {
    pub fn read(tokens: &Path) -> Option<Self> {
        let text = std::fs::read_to_string(tokens).ok()?;
        Some(Self(text.lines().filter_map(|l| l.rsplit_once(' ')).filter_map(|(t, n)| Some((t.to_string(), n.parse().ok()?))).collect()))
    }

    /// The parts of a word. None if it has a letter that the recogniser never writes.
    fn cut(&self, word: &str) -> Option<Vec<String>> {
        let mut all: Vec<String> = std::iter::once(START).chain(word.chars()).map(String::from).collect();
        loop {
            let first = (1..all.len()).filter_map(|i| Some((self.0.get(&(all[i - 1].clone() + &all[i]))?, i))).min();
            let Some((_, i)) = first else { break };
            let second = all.remove(i);
            all[i - 1] += &second;
        }
        all.iter().all(|p| self.0.contains_key(p)).then_some(all)
    }

    /// Phrases as the recogniser wants to have them: in parts, one in each line.
    pub fn lines(&self, phrases: impl Iterator<Item = impl AsRef<str>>) -> String {
        let mut lines: Vec<String> = Vec::new();
        for p in phrases {
            let parts: Option<Vec<Vec<String>>> = p.as_ref().split_whitespace().map(|w| self.cut(w)).collect();
            let line = parts.unwrap_or_default().concat().join(" ");
            // One part alone, such as a single letter, would be heard everywhere.
            if line.contains(' ') && !lines.contains(&line) {
                lines.push(line);
            }
            if lines.len() == MOST {
                break;
            }
        }
        lines.join("\n")
    }
}

/// What to expect now: `names` first, because the others are always the same.
pub fn words(names: &[String]) -> impl Iterator<Item = &str> {
    DAILY.iter().copied().chain(names.iter().map(String::as_str))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_are_cut_as_the_recogniser_does() {
        let list = ["<unk>", "\u{2581}t", "in", "\u{2581}C", "ro", "om", "h", "r", "o", "m", "e", "\u{2581}", "t", "\u{2581}Ch", "ome", "a", "b", "\u{2581}ta"];
        let parts = Parts(list.iter().enumerate().map(|(i, t)| (t.to_string(), i as u32)).collect());
        assert_eq!(parts.cut("tab").unwrap(), ["\u{2581}ta", "b"]);
        assert_eq!(parts.cut("Chrome").unwrap(), ["\u{2581}Ch", "ro", "m", "e"]);
        assert_eq!(parts.cut("x"), None);
        assert_eq!(parts.lines(["Chrome tab", "x", "t", "tab", "tab"].iter()), "\u{2581}Ch ro m e \u{2581}ta b\n\u{2581}ta b");
    }
}
