//! Tries out whether somebody can think for Autumn: whether the key is right,
//! whether the model is there and keeps to her rules, and how quick it is.
use crate::action::{Scanner, parse_line};
use crate::brain::{Brain, Piece};
use crate::company::Mind;
use crate::models::{self, Model};
use crate::net::Address;
use crate::store;
use crate::trouble::{Kind, Trouble};
use anyhow::Result;
use std::time::{Duration, Instant};

const QUESTION: &str = "Say hello to me in two or three words. There is nothing else to do.";
/// Nobody waits longer than this for a hello.
const LIMIT: Duration = Duration::from_secs(240);
/// A first word that takes longer than this feels slow.
const SLOW: f32 = 3.0;

pub struct Trial {
    /// With what the company says about the model.
    pub mind: Mind,
    /// What there is to choose from, if the company has said so.
    pub models: Option<Vec<Model>>,
    pub result: Result<Hello>,
}

/// How the hello was.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hello {
    /// Until the first word.
    pub seconds: f32,
    /// It was written the way Autumn needs it.
    pub right: bool,
}

impl Hello {
    /// For the settings: whether all is well, and what to say.
    pub fn words(&self) -> (bool, String) {
        let s = self.seconds;
        if !self.right {
            (false, "It answers, but it does not keep to my rules, so much will go wrong. A cleverer model would be better.".into())
        } else if s < SLOW {
            (true, format!("It works. The first word came after {s:.1} seconds."))
        } else {
            (true, format!("It works, but the first word took {s:.0} seconds. A quicker model or less effort would feel better."))
        }
    }
}

/// The same mind with a model that is in the list, and with what the list says
/// about it. A model that the user has named themself stays.
pub fn fitting(mind: &Mind, all: &[Model]) -> Mind {
    let wanted = &mind.model;
    let known = mind.company.models();
    let own = !wanted.is_empty() && !known.contains(&wanted.as_str());
    let best = || known.iter().find_map(|k| all.iter().find(|m| m.id == *k)).or_else(|| all.iter().find(|m| m.sees)).or(all.first());
    match all.iter().find(|m| m.id == *wanted).or_else(|| if own { None } else { best() }) {
        Some(m) => with(mind, m),
        // At home, there is nothing beyond the list.
        None if mind.company.is_local() && !own => mind.clone().with(""),
        None => mind.clone(),
    }
}

/// The same mind with this model.
pub fn with(mind: &Mind, m: &Model) -> Mind {
    let mut new = mind.clone().with(&m.id);
    new.efforts = m.efforts.clone();
    new.sees &= m.sees;
    // The effort stays if the next model knows it, too.
    new.effort = Some(&mind.effort).filter(|e| new.choices().contains(e)).cloned().unwrap_or_default();
    new
}

/// Look at the models, and ask something. `tell` hears how it goes on. `to` is
/// for tests.
pub fn run(mind: Mind, key: &str, to: Option<&Address>, tell: &dyn Fn(&str)) -> Trial {
    let c = mind.company;
    let listed = match to {
        Some(to) => models::list_at(c, key, to),
        None => models::list(&mind, key),
    };
    let models = match listed {
        Ok(all) => Some(all),
        // Some keys are good for questions, but not for this list.
        Err(e) => {
            let kind = e.downcast_ref::<Trouble>().map(|t| t.kind);
            if mind.model.is_empty() || matches!(kind, None | Some(Kind::Key | Kind::NoKey | Kind::Away | Kind::Region)) {
                return Trial { mind, models: None, result: Err(e) };
            }
            None
        }
    };
    let mind = models.as_deref().map_or_else(|| mind.clone(), |all| fitting(&mind, all));
    if mind.model.is_empty() {
        return Trial { result: Err(Trouble::new(c, Kind::Model, "").into()), mind, models };
    }
    let name = mind.title();
    let mut brain = Brain::on_trial(mind.clone(), key, to.cloned());
    tell(&if c.is_local() { format!("Getting {name} into the memory. This can take a minute\u{2026}") } else { format!("Saying hello to {name}\u{2026}") });
    let mut result = hello(&mut brain);
    // Getting a model into the memory happens only once.
    if c.is_local() && result.is_ok() {
        result = hello(&mut brain);
    }
    Trial { mind, models, result }
}

fn hello(brain: &mut Brain) -> Result<Hello> {
    brain.open()?;
    let start = Instant::now();
    brain.send(&format!("NOW: {}\nUSER REQUEST: {QUESTION}\n", store::now()), None)?;
    let (mut seconds, mut right, mut lines) = (None, false, Scanner::default());
    while start.elapsed() < LIMIT {
        match brain.next(Duration::from_millis(200))? {
            Some(Piece::Text(t)) => {
                seconds.get_or_insert(start.elapsed().as_secs_f32());
                right |= lines.feed(&t).iter().any(|l| parse_line(l).is_ok());
            }
            Some(Piece::End) => return Ok(Hello { seconds: seconds.unwrap_or(start.elapsed().as_secs_f32()), right }),
            None => {}
        }
    }
    Err(Trouble::new(brain.mind().company, Kind::Broken, "There was no answer for too long.").into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::company::Company;
    use crate::net::tests::{request, server};
    use std::cell::RefCell;
    use std::io::{BufReader, Write};

    fn model(id: &str, efforts: &[&str], sees: bool) -> Model {
        Model { id: id.into(), name: id.into(), note: String::new(), efforts: Some(efforts.iter().map(|e| e.to_string()).collect()), sees }
    }

    #[test]
    fn takes_a_model_that_is_there() {
        let all = [model("odd", &[], false), model("gpt-6-sol", &["none", "low"], true), model("gpt-6-luna", &["none"], true)];
        let mut mind = Mind::new(Company::OpenAi);
        mind.effort = "low".into();
        // The usual one is not for this key, so it is the next best one.
        let new = fitting(&mind, &all);
        assert_eq!((new.model.as_str(), new.effort.as_str(), new.choices().len()), ("gpt-6-sol", "low", 2));
        assert_eq!(fitting(&mind.clone().with("gpt-6-luna"), &all).effort().as_deref(), Some("none"));
        // The user knows best.
        assert_eq!(fitting(&mind.clone().with("my-own"), &all).model, "my-own");
        // At home, the first one that has eyes.
        assert_eq!(fitting(&Mind::new(Company::Ollama), &all).model, "gpt-6-sol");
        assert_eq!(fitting(&Mind::new(Company::Ollama), &[]).model, "");
        assert!(!with(&mind, &all[0]).sees && with(&mind, &all[0]).effort().is_none());
    }

    /// A server like the ones at home, which says this.
    fn home(says: &'static str) -> Address {
        server(move |stream| {
            let mut from = BufReader::new(stream.try_clone().unwrap());
            let mut stream = stream;
            while let Some((head, _)) = request(&mut from) {
                let body = if head.starts_with("get") {
                    r#"{"object":"list","data":[{"id":"tiny"},{"id":"nomic-embed-text"}]}"#.to_string()
                } else {
                    let part = serde_json::json!({"choices":[{"index":0,"delta":{"content":says},"finish_reason":null}]});
                    let end = serde_json::json!({"choices":[{"index":0,"delta":{},"finish_reason":"stop"}]});
                    format!("data: {part}\n\ndata: {end}\n\ndata: [DONE]\n\n")
                };
                let kind = if head.starts_with("get") { "application/json" } else { "text/event-stream" };
                let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n\r\n{body}", body.len());
            }
        })
    }

    #[test]
    fn says_hello() {
        for (says, right) in [("{\"say\":\"Hello there!\",\"done\":true}\n", true), ("Hello there! How can I help?", false)] {
            let told = RefCell::new(Vec::new());
            let mind = Mind { address: home(says).to_string(), ..Mind::new(Company::Other) };
            let t = run(mind, "", None, &|w| told.borrow_mut().push(w.to_string()));
            let hello = t.result.unwrap();
            assert_eq!((hello.right, t.mind.model.as_str(), t.models.unwrap().len()), (right, "tiny", 1), "{says}");
            assert!(hello.seconds < 2.0 && hello.words().0 == right && told.borrow()[0].contains("tiny"));
        }
        // Nobody is there.
        let t = run(Mind { address: "http://127.0.0.1:9".into(), ..Mind::new(Company::Other) }, "", None, &|_| ());
        assert_eq!(t.result.unwrap_err().downcast_ref::<Trouble>().unwrap().kind, Kind::Away);
        let t = run(Mind::new(Company::Claude), "", None, &|_| ());
        assert_eq!(t.result.unwrap_err().downcast_ref::<Trouble>().unwrap().kind, Kind::NoKey);
        // Nor has anybody signed in.
        let t = run(Mind::new(Company::Plan), "", None, &|_| ());
        assert_eq!((t.result.unwrap_err().downcast_ref::<Trouble>().unwrap().kind, t.models), (Kind::NoKey, None));
    }
}
