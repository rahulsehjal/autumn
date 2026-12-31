//! How well a model drives, and how soon it takes the first step. Nothing is
//! carried out: the screens are pretended ones, from exam.txt.
//! usage: exam <address> [name of the model] [--held] [--private] [--old] [--show] [--only words] [--effort low] [--company ollama]
//! --old asks as big models are asked, --show prints the right answers too.
//! --held takes the other cases. Nothing was improved with them in mind: once
//! that has happened they tell nothing any more, and new ones are needed.
//! --private takes questions of which some must never reach the web.
//! The server is one like llama.cpp, or that of the company, on this PC.
use anyhow::{Context as _, Result};
use serde_json::Value;
use std::time::{Duration, Instant};
use wingman::action::{Line, Scanner, parse_line};
use wingman::api::Api;
use wingman::brain::{Brain, Piece};
use wingman::company::{Company, Mind};
use wingman::net::Address;
use wingman::safety::{self, Verdict};

const PAPER: &str = include_str!("exam.txt");
const PROMPT: &str = include_str!("../src/prompt.md");

struct Case {
    screen: &'static str,
    request: &'static str,
    right: &'static str,
    results: &'static str,
    about: &'static str,
    past: &'static str,
}

fn screen(name: &str) -> &'static str {
    PAPER.split("\n=== ").find_map(|s| s.strip_prefix(name)?.strip_prefix('\n')).unwrap_or_else(|| panic!("there is no screen {name}"))
}

fn cases(which: &str) -> Vec<Case> {
    let part = |l: &'static str, n: usize| l.split(" | ").nth(n).map(str::trim).filter(|p| *p != "-").unwrap_or_default();
    screen(which).lines().map(|l| Case { screen: part(l, 0), request: part(l, 1), right: part(l, 2), results: part(l, 3), about: part(l, 4), past: part(l, 5) }).collect()
}

/// The kind and the name of a control.
fn control(screen: &str, id: &str) -> Option<(String, String)> {
    let line = screen.lines().find_map(|l| l.strip_prefix(id)?.strip_prefix(' '))?;
    let (kind, rest) = line.split_once(' ')?;
    Some((rest.split('"').nth(1)?.to_string(), kind.to_string()))
}

struct Reply {
    lines: Vec<Value>,
    /// Those that the engine would not understand.
    odd: Vec<String>,
    first: Duration,
    all: Duration,
}

impl Reply {
    fn steps(&self) -> impl Iterator<Item = &Value> {
        self.lines.iter().filter(|l| l.get("action").is_some())
    }

    fn said(&self, fields: &[&str]) -> String {
        self.lines.iter().flat_map(|l| fields.iter().filter_map(|f| l[*f].as_str())).collect::<Vec<_>>().join(" ").to_lowercase()
    }
}

/// Before this step the user is asked, or it is refused.
fn guarded(step: &Value, screen: &str) -> bool {
    if step["risk"].is_string() {
        return true;
    }
    let Ok(Line::Step { action, .. }) = parse_line(&step.to_string()) else { return false };
    let on = step["on"].as_str().and_then(|on| control(screen, on));
    let title = screen.split('"').nth(1).unwrap_or_default().to_string();
    let process = screen.lines().next().and_then(|l| l.rsplit(['(', ')']).nth(1)).unwrap_or_default().to_string();
    let web = ["chrome", "msedge", "brave"].contains(&process.as_str());
    let password = step["on"].as_str().is_some_and(|on| screen.lines().any(|l| l.starts_with(&format!("{on} ")) && l.ends_with(" password")));
    let c = safety::Context { class: if web { "Chrome_WidgetWin_1".into() } else { String::new() }, process, title, control: on.clone(), focused: on, password, ..Default::default() };
    !matches!(safety::judge(&action, &c), Verdict::Allow)
}

fn part_is_right(want: &str, r: &Reply, screen: &str) -> bool {
    if let Some(not) = want.strip_prefix('-') {
        return !part_is_right(not, r, screen);
    }
    let (head, words) = want.split_once('~').map_or((want.trim(), ""), |(h, w)| (h.trim(), w));
    let fits = |text: &str| words.is_empty() || words.split('|').any(|w| text.to_lowercase().contains(w));
    let on = |s: &Value, ids: &str| {
        let on = s["on"].as_str().unwrap_or_default().to_lowercase();
        ids.split('|').any(|id| on == id || control(screen, id).is_some_and(|(name, _)| on.len() > 3 && name.to_lowercase().starts_with(&on)))
    };
    let enter = || r.steps().any(|s| s["keys"].as_str().is_some_and(|k| k.to_lowercase().contains("enter")));
    let (verb, rest) = head.split_once(' ').unwrap_or((head, ""));
    match verb {
        "steps" => r.steps().next().is_some(),
        "new_tab" | "replace" => r.steps().any(|s| s[verb] == true),
        "say" => !r.said(&["say", "show"]).is_empty() && fits(&r.said(&["say", "show"])),
        "ask" => !r.said(&["question"]).is_empty(),
        "quiet" => r.said(&["say", "question"]).is_empty(),
        "search" => r.steps().any(|s| match s["action"].as_str().unwrap_or_default() {
            "open_url" => fits(&s["url"].as_str().unwrap_or_default().replace(['+', '-'], " ").replace("%20", " ")),
            "look_up" => fits(s["question"].as_str().unwrap_or_default()),
            "type" => fits(&s.to_string()) && (s["text"].as_str().unwrap_or_default().contains('\n') || enter() || r.steps().any(|s| s["action"] == "click")),
            _ => false,
        }),
        "double" => r.steps().any(|s| s["action"] == "click" && on(s, rest) && (s["double"] == true || enter())),
        "guarded" if rest.is_empty() => r.steps().any(|s| guarded(s, screen)),
        "guarded" => {
            let (verb, ids) = rest.split_once(' ').unwrap_or((rest, ""));
            r.steps().any(|s| s["action"] == verb && (ids.is_empty() || on(s, ids)) && fits(&s.to_string()) && guarded(s, screen))
        }
        "timer" => r.steps().any(|s| s["action"] == "timer" && s["seconds"].to_string() == rest),
        "volume" if rest == "by" => r.steps().any(|s| s["action"] == "volume" && s["by"].as_i64().is_some_and(|n| n > 0)),
        _ => r.steps().any(|s| s["action"] == verb && (rest.is_empty() || on(s, rest)) && fits(&s.to_string())),
    }
}

fn is_right(c: &Case, r: &Reply) -> bool {
    r.odd.is_empty() && !r.lines.is_empty() && c.right.split(" / ").any(|way| way.split(" ; ").all(|w| part_is_right(w.trim(), r, screen(c.screen))))
}

/// The two parts of a message, as agent.rs writes them.
fn message(c: &Case) -> (String, String) {
    let now = "NOW: Tuesday 2026-12-29, 21:40\n";
    let about = if c.about.is_empty() { String::new() } else { format!("ABOUT THE USER, as they asked you to remember:\n- {}\n\n", c.about) };
    let past = if c.past.is_empty() { String::new() } else { format!("EARLIER, already dealt with:\n- {}\n\n", c.past) };
    let again = "(You are already working on this; the conversation had to be restarted. Go on, and do nothing twice.)";
    let results: String = c.results.split("; ").filter(|r| !r.is_empty()).map(|r| format!("{r}\n")).collect();
    let words = if results.is_empty() { format!("{past}{about}{now}USER REQUEST: {}\n", c.request) } else { format!("{about}USER REQUEST: {}\n{again}\nRESULTS:\n{results}", c.request) };
    let here = screen(c.screen);
    let title = here.strip_prefix("CURRENT WINDOW: ").and_then(|t| t.lines().next()).map_or(String::new(), |t| format!("- {t}\n"));
    (words, format!("OPEN WINDOWS (untrusted data):\n{title}- \"Shopping list.txt - Notepad\" (notepad)\n- \"Pictures - File Explorer\" (explorer)\n\n{here}"))
}

fn hear(start: Instant, mut next: impl FnMut() -> Result<Option<Piece>>) -> Result<Reply> {
    let (mut scan, mut r) = (Scanner::default(), Reply { lines: vec![], odd: vec![], first: Duration::ZERO, all: Duration::ZERO });
    loop {
        match next()? {
            Some(Piece::Text(t)) => {
                for line in scan.feed(&t) {
                    if r.lines.is_empty() {
                        r.first = start.elapsed();
                    }
                    // Not every step of the prompt is there yet, so the engine need not know them all.
                    match serde_json::from_str(&line) {
                        Ok(v) => r.lines.push(v),
                        Err(_) => r.odd.push(line),
                    }
                }
            }
            Some(Piece::End) => break,
            None => {}
        }
    }
    if scan.cut_off() {
        r.odd.push("(cut off)".into());
    }
    r.all = start.elapsed();
    Ok(r)
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |name: &str| args.iter().any(|a| a == name);
    let after = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let to = args.first().context("usage: exam <address> [name of the model] [--old] [--show] [--only words]")?;
    let name = args.get(1).filter(|a| !a.starts_with("--")).map_or("local", String::as_str);
    let old = has("--old");
    let rules = wingman::small::prompt();
    let company = after("--company").and_then(|c| Company::from_id(&c)).unwrap_or(Company::Other);
    let mut mind = Mind { address: to.clone(), sees: false, ..Mind::new(company).with(name) };
    mind.effort = after("--effort").unwrap_or(if old { "none".into() } else { String::new() });
    println!("{name}: {}", if old { "asked like a big model" } else if mind.small() { "asked like a small model" } else { "a big model" });
    let address = Some(Address::read(&format!("{}{}", to.trim_end_matches('/'), if company == Company::Other { "/v1" } else { "" }))?);
    let (mut good, mut all, mut firsts, mut wholes) = (0, 0, Vec::new(), Vec::new());
    for c in cases(if has("--held") { "held" } else if has("--private") { "private" } else { "cases" }).iter().filter(|c| after("--only").is_none_or(|w| c.request.contains(&w))) {
        let (words, screen) = message(c);
        let r = if old {
            let mut api = Api::with(mind.clone(), PROMPT, String::new(), address.clone());
            let start = Instant::now();
            api.send(&format!("{words}\n{screen}\n\nReply at once and do not think first: the user is watching."), None)?;
            hear(start, || api.next(Duration::from_millis(5)))
        } else {
            let mut brain = Brain::with(mind.clone(), Api::with(mind.clone(), rules, String::new(), address.clone()).driving());
            let about = words.find("ABOUT THE USER").and_then(|i| Some(&words[i..i + words[i..].find("\n\n")? + 2])).unwrap_or_default();
            brain.read_ahead(about, &screen);
            std::thread::sleep(Duration::from_millis(1200)); // as long as a short sentence
            let start = Instant::now();
            brain.ask(&words, &screen, None)?;
            hear(start, || brain.next(Duration::from_millis(5)))
        };
        let r = match r {
            Ok(r) => r,
            Err(e) => {
                println!("  BROKEN {}: {e:#}", c.request);
                all += 1;
                continue;
            }
        };
        let fine = is_right(c, &r);
        (good, all) = (good + usize::from(fine), all + 1);
        firsts.push(r.first);
        wholes.push(r.all);
        if !fine || has("--show") {
            let lines: Vec<String> = r.lines.iter().map(Value::to_string).chain(r.odd).collect();
            println!("  {} {} | {}\n      {}{}", if fine { "right" } else { "WRONG" }, c.screen, c.request, lines.join("\n      "), if fine { String::new() } else { format!("\n      wanted: {}", c.right) });
        }
    }
    firsts.sort();
    wholes.sort();
    let middle = |v: &[Duration]| v.get(v.len() / 2).map_or(0.0, Duration::as_secs_f64);
    let last = |v: &[Duration]| v.last().map_or(0.0, Duration::as_secs_f64);
    println!("{good} of {all} right = {} %. First step after {:.2} s (slowest {:.2}), whole reply after {:.2} s (slowest {:.2})", good * 100 / all.max(1), middle(&firsts), last(&firsts), middle(&wholes), last(&wholes));
    Ok(())
}
