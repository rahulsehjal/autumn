//! Whoever thinks for Autumn: an AI company, or a model on this PC.
use crate::api::Api;
use crate::company::{Company, Mind};
use crate::net::Address;
use crate::small;
use crate::person::{self, Manner};
use crate::tongue::Tongue;
use crate::trouble::{Kind, Trouble};
use anyhow::Result;
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

/// Part of a reply, as it is being written.
#[derive(Debug, PartialEq)]
pub enum Piece {
    Text(String),
    End,
}

/// Whom the user has chosen last, and whether she still has to turn to them.
static CHOSEN: Mutex<(Option<Mind>, bool)> = Mutex::new((None, false));

fn choice() -> MutexGuard<'static, (Option<Mind>, bool)> {
    CHOSEN.lock().unwrap_or_else(|e| e.into_inner())
}

/// This one thinks from now on. A request that is being worked on need not wait
/// for the old one any longer, which perhaps does not answer.
pub fn choose(mind: &Mind) {
    *choice() = (Some(mind.clone()), true);
}

/// Whoever was chosen and does not think yet.
pub fn chosen() -> Option<Mind> {
    let c = choice();
    if c.1 { c.0.clone() } else { None }
}

/// The same, and it is done now.
pub fn take_chosen() -> Option<Mind> {
    let mut c = choice();
    if std::mem::take(&mut c.1) { c.0.clone() } else { None }
}

/// Whoever was chosen last, if anybody was since the start.
pub fn latest() -> Option<Mind> {
    choice().0.clone()
}

pub struct Brain {
    mind: Mind,
    /// None if the user has not chosen anybody yet.
    api: Option<Box<Api>>,
    /// How she talks in this conversation.
    manner: Manner,
}

const PROMPT: &str = include_str!("prompt.md");
const NO_WEB: &str = "\n\nThere is no helper for the web here, so never write look_up. For news, prices, weather, scores and the like, open a page of search results with open_url and end with \"show\".";
const NO_EYES: &str = "\n\nYou cannot see pictures. Never write a click_at step, and work with CONTROLS. If they do not show what you need, a screenshot step gives you the words that can be read in the window.";

/// Ends every message. Without it, Claude often thinks in silence for a second
/// or more before its first step.
const AT_ONCE: &str = "Reply at once and do not think first: the user is watching. Begin with {\"action\": if something has to be done, or else with {\"say\":, {\"done\": or {\"question\":";

/// What this mind has to know from the beginning.
fn prompt(mind: &Mind) -> String {
    if mind.small() {
        return small::prompt().into();
    }
    let web = if mind.can_search() { "" } else { NO_WEB };
    let eyes = if mind.sees { "" } else { NO_EYES };
    format!("{}{web}{eyes}", PROMPT.trim_end().replace("\"Jarvis\"", &format!("\"{}\"", crate::person::MAN)))
}

fn api(mind: &Mind) -> Option<Box<Api>> {
    Some(Box::new(Api::new(mind.clone(), &prompt(mind)).driving()))
}

fn nobody() -> anyhow::Error {
    Trouble::new(Company::Claude, Kind::Nobody, "").into()
}

impl Brain {
    pub fn new(mind: Option<Mind>) -> Self {
        match mind {
            Some(mind) => Self { api: api(&mind), mind, manner: Manner::now() },
            None => Self { api: None, mind: Mind::new(Company::Claude), manner: Manner::now() },
        }
    }

    /// With a key that has not been saved yet. `to` is for tests.
    pub fn on_trial(mind: Mind, key: &str, to: Option<Address>) -> Self {
        let api = Api::with(mind.clone(), &prompt(&mind), key.to_string(), to).driving().strict();
        Self::with(mind, api)
    }

    /// For tests: a conversation that has been set up elsewhere.
    pub fn with(mind: Mind, api: Api) -> Self {
        Self { mind, api: Some(Box::new(api)), manner: Manner::now() }
    }

    pub fn mind(&self) -> &Mind {
        &self.mind
    }

    /// Somebody else thinks from now on, or the same one has a new key.
    pub fn set_mind(&mut self, mind: Mind) {
        self.api = api(&mind);
        self.mind = mind;
    }

    /// Only think more, or less, about the same conversation.
    pub fn set_effort(&mut self, effort: &str) {
        self.mind.effort = effort.to_string();
        if let Some(a) = &mut self.api {
            a.set_effort(&self.mind);
        }
    }

    /// The user is about to ask something.
    pub fn warm_up(&mut self) {
        self.keep_manner();
        if let Some(a) = &mut self.api {
            a.warm_up();
        }
    }

    /// Between tasks: swap a conversation that has become slow for a new one.
    pub fn tidy(&mut self) {
        if let Some(a) = &mut self.api {
            a.tidy();
        }
    }

    /// Forget the conversation.
    pub fn reset(&mut self) {
        if let Some(a) = &mut self.api {
            a.reset();
        }
    }

    /// Somebody has to be chosen before anything can be thought about.
    pub fn check(&self) -> Result<()> {
        self.api.as_ref().map(|_| ()).ok_or_else(nobody)
    }

    /// Get ready to send. True if nothing has been told yet, so that the caller
    /// can repeat what has to be known.
    pub fn open(&mut self) -> Result<bool> {
        self.keep_manner();
        self.api.as_mut().map(|a| a.open()).ok_or_else(nobody)
    }

    /// She has been told to talk in another way since this was asked.
    pub fn is_dated(&self) -> bool {
        self.manner != Manner::now()
    }

    /// How she talked when this was asked.
    pub fn manner(&self) -> Manner {
        self.manner
    }

    /// A model goes on in the language and the tone of its last answers, whatever
    /// it is told. So another manner begins with a new conversation.
    fn keep_manner(&mut self) {
        if self.is_dated() {
            self.manner = Manner::now();
            self.reset();
        }
    }

    /// This mind works at home, so it does one thing at a time.
    pub fn is_near(&self) -> bool {
        self.api.as_ref().is_some_and(|a| a.is_near()) && !self.mind.is_in_the_cloud()
    }

    /// It is worth the trouble to tell what is on the screen beforehand.
    pub fn reads_ahead(&self) -> bool {
        self.api.as_ref().is_some_and(|a| a.reads_ahead())
    }

    /// What the user is like and what is on the screen, while they are still
    /// speaking. Nothing leaves this PC, and nothing is answered.
    pub fn read_ahead(&mut self, about: &str, screen: &str) {
        if let Some(a) = &mut self.api {
            a.read_ahead(about, screen);
        }
    }

    /// Ask for steps: what there is to do or what has happened, and what is on
    /// the screen now. The reply is collected with `next`.
    pub fn ask(&mut self, words: &str, screen: &str, jpeg: Option<&[u8]>) -> Result<()> {
        // What she knows about the user may be from a time before the last start.
        let before = words.split("USER REQUEST:").next().unwrap_or_default();
        let had = person::had_another() || !matches!(Tongue::of(before), Tongue::English) && Tongue::of(before) != self.manner.tongue;
        if self.mind.small() {
            let how = self.manner.told_briefly(had);
            let how = if how.is_empty() { how } else { format!("\n(How to talk: {how})") };
            self.send(&small::message(&format!("{words}{how}"), screen), jpeg)
        } else {
            let how = self.manner.told(had);
            let how = if how.is_empty() { how } else { format!("HOW YOU TALK, as the user has chosen it: {how}\n\n") };
            self.send(&format!("{words}\n{screen}\n\n{how}{AT_ONCE}"), jpeg)
        }
    }

    /// Send a message. The reply is collected with `next`.
    pub fn send(&mut self, text: &str, jpeg: Option<&[u8]>) -> Result<()> {
        self.api.as_mut().ok_or_else(nobody)?.send(text, jpeg)
    }

    /// The next part of the reply, or None if nothing arrived within `wait`.
    pub fn next(&mut self, wait: Duration) -> Result<Option<Piece>> {
        self.api.as_mut().map_or(Ok(Some(Piece::End)), |a| a.next(wait))
    }

    /// Abandon the reply being written. The conversation stays usable.
    pub fn stop(&mut self) {
        if let Some(a) = &mut self.api {
            a.stop();
        }
    }

    /// Ignore the rest of a reply that is about to end by itself.
    pub fn leave(&mut self) {
        if let Some(a) = &mut self.api {
            a.leave();
        }
    }

    /// Take back the last message, as if it had never been sent.
    pub fn undo(&mut self) {
        if let Some(a) = &mut self.api {
            a.undo();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action::parse_line;

    #[test]
    fn tells_each_mind_what_it_can_use() {
        let of = |c: Company, model: &str| prompt(&Mind { address: "http://127.0.0.1:9".into(), ..Mind::new(c).with(model) });
        let big = of(Company::Claude, "claude-sonnet-5");
        assert!(big.starts_with("You are Autumn") && !big.contains("no helper for the web"));
        assert!(of(Company::Ollama, "qwen3.5:35b").contains("no helper for the web") && of(Company::Groq, "openai/gpt-oss-120b").contains("cannot see pictures"));
        // The small ones get few rules, and nothing about what they do not have.
        let small = of(Company::Ollama, "gemma4:e4b");
        assert!(small.len() < 2_000 && small.starts_with("You are Autumn") && !small.contains("=>") && !small.contains("screenshot"));
        assert_eq!(small, of(Company::Other, "whatever.gguf"));
    }

    /// Every step in the prompts is one that Autumn knows.
    #[test]
    fn asks_for_nothing_that_is_not_there() {
        for text in [PROMPT, small::prompt()] {
            let mut steps = 0;
            for line in text.lines().filter(|l| l.starts_with("{\"")) {
                let all = crate::action::Scanner::default().feed(line);
                assert!(!all.is_empty(), "{line}");
                for one in all.iter().filter(|o| !o.contains("[x,y]") && !o.contains("[left,")) {
                    assert!(parse_line(one).is_ok(), "{one}");
                    steps += 1;
                }
            }
            assert!(steps > 15, "{steps}");
        }
    }
}
