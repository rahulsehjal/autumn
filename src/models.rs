//! The models that a company or a program at home has to offer.
use crate::chatgpt;
use crate::company::{Company, Mind, rank, title};
use crate::net::{self, Address, Part, Request};
use crate::trouble::{self, Kind, Trouble};
use crate::{runner, wire};
use anyhow::Result;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::time::Duration;

#[derive(Clone, Debug, PartialEq)]
pub struct Model {
    pub id: String,
    pub name: String,
    /// A few words about it.
    pub note: String,
    /// What the company says about the efforts, if it does. Empty if this model
    /// has none.
    pub efforts: Option<Vec<String>>,
    pub sees: bool,
}

const LIMIT: Duration = Duration::from_secs(20);
/// A download may stop for a while, but not for so long.
const SILENT: Duration = Duration::from_secs(120);

/// Ask for the list. This also shows whether the key is right.
pub fn list(mind: &Mind, key: &str) -> Result<Vec<Model>> {
    if mind.company == Company::Here {
        return here();
    }
    let to = mind.address().map_err(|e| Trouble::new(mind.company, Kind::Away, format!("{e:#}")))?;
    if mind.company.signs_in() && key.is_empty() {
        return list_for_plan(&to);
    }
    list_at(mind.company, key, &to)
}

fn list_for_plan(to: &Address) -> Result<Vec<Model>> {
    let is_refused = |e: &anyhow::Error| e.downcast_ref::<Trouble>().is_some_and(|t| t.kind == Kind::Key);
    let key = chatgpt::token()?.wait()?;
    match list_at(Company::Plan, &key, to) {
        // It may have been taken back before its time.
        Err(e) if is_refused(&e) => {}
        listed => return listed,
    }
    let key = chatgpt::another_token(&key).wait()?;
    // If a new one does not help, nobody has signed the user out.
    list_at(Company::Plan, &key, to).map_err(|e| if is_refused(&e) { Trouble { kind: Kind::Denied, ..Trouble::from_error(Company::Plan, e) }.into() } else { e })
}

/// The model files on this PC, the best one first.
fn here() -> Result<Vec<Model>> {
    if runner::program().is_none() {
        return Err(Trouble::new(Company::Here, Kind::Away, "").into());
    }
    let row = |m: runner::Local| {
        let note = format!("{}, {}", m.size(), if m.quick { "quick on this PC" } else { "slower on this PC" });
        Model { name: title(Company::Here, &m.name), note, efforts: None, sees: m.eyes.is_some(), id: m.name }
    };
    Ok(runner::models().into_iter().map(row).collect())
}

/// The best models of a company, without asking.
pub fn known(c: Company) -> Vec<Model> {
    c.models().iter().map(|id| Model { id: id.to_string(), name: title(c, id), note: c.note(id).to_string(), efforts: None, sees: true }).collect()
}

pub fn list_at(c: Company, key: &str, to: &Address) -> Result<Vec<Model>> {
    if c.needs_key() && key.is_empty() {
        return Err(Trouble::new(c, Kind::NoKey, "").into());
    }
    if !to.is_private() {
        return Err(Trouble::new(c, Kind::Told, "The address has to begin with https://, or others could read along.").into());
    }
    let get = |path: &str, body: Option<Value>| -> Result<Value> {
        let r = Request { to: to.clone(), path: path.into(), headers: wire::headers(c, key), body: body.map(|b| b.to_string().into_bytes()) };
        let a = net::fetch(r, LIMIT).map_err(|e| Trouble::from_error(c, e))?;
        if !(200..300).contains(&a.status) {
            return Err(trouble::read(c, a.status, &a.body, key).into());
        }
        // A web page is no list.
        let kind = if c.may_move() { Kind::Address } else { Kind::Other };
        Ok(serde_json::from_slice(&a.body).map_err(|_| Trouble::new(c, kind, "The list of models cannot be read."))?)
    };
    let mut all = match c {
        Company::Claude => rows(&get("/models?limit=1000", None)?["data"], |v| claude(v)),
        Company::Gemini => {
            let (mut all, mut page) = (Vec::new(), String::new());
            for _ in 0..5 {
                let v = get(&format!("/models?pageSize=1000{page}"), None)?;
                all.extend(rows(&v["models"], gemini));
                match v["nextPageToken"].as_str().filter(|t| !t.is_empty() && t.chars().all(|c| c.is_ascii_alphanumeric() || "-_=.".contains(c))) {
                    Some(next) => page = format!("&pageToken={next}"),
                    None => break,
                }
            }
            all
        }
        Company::Grok => rows(&get("/language-models", None)?["models"], |v| {
            let id = text(&v["id"]);
            talks(v).then(|| Model { name: title(c, &id), note: String::new(), efforts: words(&v["capabilities"]["reasoning_effort"]), sees: sees(v), id })
        }),
        Company::OpenRouter => {
            // The list is open to everybody, so it says nothing about the key.
            get("/key", None)?;
            rows(&get("/models?endpoints=/api/v1/chat/completions", None)?["data"], open_router)
        }
        Company::DeepSeek => rows(&get("/models", None)?["data"], |v| {
            let id = text(&v["id"]);
            let efforts = words(&v["effort"]["supported_levels"]).map(|l| [vec!["none".to_string()], l].concat());
            let name = v["name"].as_str().filter(|n| !n.is_empty()).map_or_else(|| title(c, &id), str::to_string);
            talks(v).then(|| Model { name, note: String::new(), efforts, sees: sees(v), id })
        }),
        Company::Mistral => rows(&get("/models", None)?["data"], |v| {
            let (id, can) = (text(&v["id"]), &v["capabilities"]);
            let fits = can["completion_chat"] != false && v["deprecation"].as_str().is_none_or(str::is_empty);
            let efforts = (can["reasoning"] == false).then(Vec::new);
            fits.then(|| Model { name: title(c, &id), note: String::new(), efforts, sees: can["vision"] != false, id })
        }),
        Company::Ollama => {
            let v = get("/api/tags", None)?;
            let mut all = rows(&v["models"], ollama);
            for m in all.iter_mut().filter(|m| m.efforts.is_none()).take(30) {
                let shown = get("/api/show", Some(json!({"model": m.id}))).unwrap_or_default();
                m.efforts = Some(thinking(&shown));
            }
            all
        }
        Company::LmStudio => match get("/api/v1/models", None) {
            Ok(v) => rows(&v["models"], lm_studio),
            // An older one has only names.
            Err(e) if e.downcast_ref::<Trouble>().is_some_and(|t| t.kind == Kind::Away) => return Err(e),
            Err(_) => rows(&get("/v1/models", None)?["data"], plain),
        },
        // What the account may use, in the order of OpenAI.
        Company::Plan => rows(&get("/models", None)?["models"], |v| {
            let id = text(&v["slug"]);
            let name = v["display_name"].as_str().filter(|n| !n.is_empty()).map_or_else(|| title(c, &id), str::to_string);
            (v["visibility"] == "list").then(|| Model { name, note: String::new(), efforts: None, sees: true, id })
        }),
        Company::OpenAi => rows(&get("/models", None)?["data"], |v| {
            let id = text(&v["id"]);
            let name = if id == "chat-latest" { "The one in ChatGPT now".into() } else { title(c, &id) };
            Some(Model { name, note: String::new(), efforts: None, sees: true, id })
        }),
        Company::Groq | Company::Here | Company::Other => rows(&get("/models", None)?["data"], |v| (v["active"] != false).then(|| plain(v)).flatten()),
    };
    all.retain(|m| !m.id.is_empty() && c.is_for_talking(&m.id));
    for m in &mut all {
        if m.note.is_empty() {
            m.note = c.note(&m.id).to_string();
        }
        m.sees &= !(c == Company::Groq && !m.id.contains("qwen3.8"));
        // The first one is the usual one, so it has to be the least.
        if let Some(e) = &mut m.efforts {
            e.sort_by_key(|e| rank(e));
        }
    }
    // The best ones first, and the others as the company lists them. For a plan,
    // OpenAI wants its own order.
    let place = |m: &Model| if c == Company::Plan { 0 } else { c.models().iter().position(|b| *b == m.id).unwrap_or(usize::MAX) };
    all.sort_by_key(place);
    let mut seen = Vec::new();
    all.retain(|m| !seen.contains(&m.id) && { seen.push(m.id.clone()); true });
    Ok(all)
}

/// Let Ollama download a model. `tell` hears how many bytes are there, and of
/// how many, as soon as that is known. If it says no, the download ends: Ollama
/// stops when nobody listens any more, and keeps what it has.
pub fn fetch(mind: &Mind, model: &str, tell: &dyn Fn(u64, u64) -> bool) -> Result<()> {
    let c = mind.company;
    let to = mind.address().map_err(|e| Trouble::new(c, Kind::Away, format!("{e:#}")))?;
    let body = json!({"model": model, "stream": true}).to_string().into_bytes();
    let mut exchange = net::send(Request { to, path: "/api/pull".into(), headers: wire::headers(c, ""), body: Some(body) }).map_err(|e| Trouble::from_error(c, e))?;
    // A model comes in several pieces, and each has its own size.
    let mut pieces: BTreeMap<String, (u64, u64)> = BTreeMap::new();
    let (mut status, mut text, mut done) = (0, Vec::new(), false);
    loop {
        match exchange.next(SILENT).map_err(|e| Trouble::from_error(c, e))? {
            None => return Err(Trouble::new(c, Kind::Broken, "The download stands still.").into()),
            Some(Part::Head(s)) => status = s,
            Some(Part::Data(d)) => text.extend(d),
            Some(Part::End) if (200..300).contains(&status) && done => return Ok(()),
            Some(Part::End) if (200..300).contains(&status) => return Err(Trouble::new(c, Kind::Broken, "The download broke off.").into()),
            Some(Part::End) => return Err(trouble::read(c, status, &text, "").into()),
        }
        if !(200..300).contains(&status) {
            continue;
        }
        while let Some(end) = text.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = text.drain(..=end).collect();
            let Ok(v) = serde_json::from_slice::<Value>(&line) else { continue };
            if v["error"].is_string() {
                return Err(trouble::judge(c, 0, &v, "").into());
            }
            done |= v["status"] == "success";
            if let (Some(piece), Some(all)) = (v["digest"].as_str(), v["total"].as_u64()) {
                pieces.insert(piece.to_string(), (v["completed"].as_u64().unwrap_or(0), all));
            }
            if !tell(pieces.values().map(|p| p.0).sum(), pieces.values().map(|p| p.1).sum()) {
                return Err(Trouble::new(c, Kind::Broken, "The download was stopped.").into());
            }
        }
    }
}

fn rows(list: &Value, read: impl Fn(&Value) -> Option<Model>) -> Vec<Model> {
    list.as_array().into_iter().flatten().filter_map(read).collect()
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}

fn words(v: &Value) -> Option<Vec<String>> {
    Some(v.as_array()?.iter().filter_map(|w| Some(w.as_str()?.to_string())).collect())
}

/// It takes words and gives nothing else. Those who do not say are believed.
fn talks(v: &Value) -> bool {
    let takes = v["input_modalities"].as_array().is_none_or(|m| m.iter().any(|m| m == "text"));
    takes && v["output_modalities"].as_array().is_none_or(|m| m.iter().all(|m| m == "text"))
}

fn sees(v: &Value) -> bool {
    v["input_modalities"].as_array().is_none_or(|m| m.iter().any(|m| m == "image"))
}

fn plain(v: &Value) -> Option<Model> {
    let id = text(&v["id"]);
    // Some servers at home say what a model takes.
    let about = &v["architecture"];
    talks(about).then(|| Model { name: id.clone(), note: String::new(), efforts: None, sees: sees(about), id })
}

fn claude(v: &Value) -> Option<Model> {
    let can = &v["capabilities"];
    if matches!(v["lifecycle"].as_str(), Some("deprecated" | "retired")) {
        return None;
    }
    let efforts = can.is_object().then(|| {
        let all = ["low", "medium", "high", "xhigh", "max"];
        all.iter().filter(|e| can["effort"]["supported"] == true && can["effort"][**e]["supported"] == true).map(|e| e.to_string()).collect()
    });
    let name = v["display_name"].as_str().map_or_else(|| title(Company::Claude, v["id"].as_str().unwrap_or_default()), str::to_string);
    Some(Model { id: text(&v["id"]), name, note: String::new(), efforts, sees: can["image_input"]["supported"] != false })
}

fn gemini(v: &Value) -> Option<Model> {
    let id = v["name"].as_str()?.trim_start_matches("models/").to_string();
    let talks = v["supportedGenerationMethods"].as_array().is_none_or(|m| m.iter().any(|m| m == "generateContent"));
    let efforts = (v["thinking"] == false).then(Vec::new);
    talks.then(|| Model { name: title(Company::Gemini, &id), note: String::new(), efforts, sees: true, id })
}

fn open_router(v: &Value) -> Option<Model> {
    if !talks(&v["architecture"]) {
        return None;
    }
    let r = &v["reasoning"];
    let mut efforts = match &r["supported_efforts"] {
        Value::Array(_) => words(&r["supported_efforts"]).unwrap_or_default(),
        Value::Null if r.is_object() && r.get("supported_efforts").is_some() => ["low", "medium", "high"].map(str::to_string).to_vec(),
        _ => Vec::new(),
    };
    if !efforts.is_empty() && r["mandatory"] != true && !efforts.iter().any(|e| e == "none") {
        efforts.push("none".into());
    }
    let price = |k: &str| v["pricing"][k].as_str().and_then(|p| p.parse::<f64>().ok()).filter(|p| *p >= 0.0).map(|p| p * 1e6);
    let note = match (price("prompt"), price("completion")) {
        (Some(0.0), Some(0.0)) => "free".to_string(),
        (Some(i), Some(o)) => format!("${} / ${}", money(i), money(o)),
        _ => String::new(),
    };
    Some(Model { id: text(&v["id"]), name: v["name"].as_str().map_or_else(|| text(&v["id"]), str::to_string), note, efforts: Some(efforts), sees: sees(&v["architecture"]) })
}

/// Dollars for a million words or so, short.
fn money(n: f64) -> String {
    let s = format!("{n:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn ollama(v: &Value) -> Option<Model> {
    let id = text(&v["model"]).trim_end_matches(":latest").to_string();
    let can = v["capabilities"].as_array();
    let has = |what: &str| can.is_some_and(|c| c.iter().any(|c| c == what));
    // Some names stand for a model on the servers of Ollama.
    if v["remote_model"].is_string() || v["remote_host"].is_string() || (can.is_some() && !has("completion")) {
        return None;
    }
    let size = v["size"].as_f64().map(|b| format!("{:.1} GB", b / 1e9)).unwrap_or_default();
    Some(Model { name: id.clone(), note: size, efforts: (can.is_some() && !has("thinking")).then(Vec::new), sees: can.is_none() || has("vision"), id })
}

/// The efforts that Ollama lists for a model. Most models only know yes and no.
fn thinking(shown: &Value) -> Vec<String> {
    let Some(values) = shown["thinking"]["values"].as_array() else {
        let can = shown["capabilities"].as_array().is_some_and(|c| c.iter().any(|c| c == "thinking"));
        return if can { vec!["none".into(), "on".into()] } else { Vec::new() };
    };
    let mut all = Vec::new();
    for v in values {
        let word = match v {
            Value::Bool(false) => "none",
            Value::Bool(true) => "on",
            other => other.as_str().map_or("", |w| if w == "off" { "none" } else { w }),
        };
        if !word.is_empty() && !all.iter().any(|w| w == word) {
            all.push(word.to_string());
        }
    }
    // A single one is nothing to choose.
    if all.len() > 1 { all } else { Vec::new() }
}

fn lm_studio(v: &Value) -> Option<Model> {
    let id = text(&v["key"]);
    let can = &v["capabilities"];
    let mut efforts: Vec<String> = words(&can["reasoning"]["allowed_options"]).unwrap_or_default().into_iter().map(|w| if w == "off" { "none".into() } else { w }).collect();
    if efforts.len() < 2 {
        efforts.clear(); // nothing to choose
    }
    let size = v["size_bytes"].as_f64().map(|b| format!("{:.1} GB", b / 1e9)).unwrap_or_default();
    (v["type"] == "llm").then(|| Model { name: v["display_name"].as_str().map_or_else(|| id.clone(), str::to_string), note: size, efforts: Some(efforts), sees: can["vision"] == true, id })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::tests::{request, server};
    use std::cell::RefCell;
    use std::io::{BufReader, Write};

    fn ollama_that_says(status: u16, lines: &'static str) -> Mind {
        let to = server(move |stream| {
            let (head, body) = request(&mut BufReader::new(stream.try_clone().unwrap())).unwrap();
            assert!(head.starts_with("post /api/pull ") && body.contains("\"qwen3.5:4b\""), "{head} {body}");
            let mut stream = stream;
            let _ = write!(stream, "HTTP/1.1 {status} Yes\r\nContent-Type: application/x-ndjson\r\nConnection: close\r\n\r\n");
            for part in lines.as_bytes().chunks(50) {
                let _ = stream.write_all(part);
                std::thread::sleep(Duration::from_millis(5));
            }
        });
        Mind { address: to.to_string(), ..Mind::new(Company::Ollama) }
    }

    /// A company that says this to whoever has the key.
    fn lists(status: u16, body: &'static str) -> Address {
        server(move |stream| {
            let (head, _) = request(&mut BufReader::new(stream.try_clone().unwrap())).unwrap();
            assert!(head.starts_with("get /models ") && ["key", "access-anna-"].iter().any(|k| head.contains(&format!("authorization: bearer {k}"))), "{head}");
            let mut stream = stream;
            let _ = write!(stream, "HTTP/1.1 {status} x\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
        })
    }

    /// If a new proof does not help either, that is no reason to sign in again.
    #[test]
    fn a_plan_that_is_refused_is_still_signed_in() {
        let (_home, _world) = chatgpt::tests::signed_in();
        let to = lists(401, r#"{"error":{"code":"subscription_sharing_invalid_user","message":"x"}}"#);
        assert_eq!(list_for_plan(&to).unwrap_err().downcast::<Trouble>().unwrap().kind, Kind::Denied);
        assert!(chatgpt::account().is_some() && chatgpt::tests::is_saved("access-anna-2"));
        chatgpt::sign_out().unwrap();
        assert_eq!(list_for_plan(&to).unwrap_err().downcast::<Trouble>().unwrap().kind, Kind::NoKey);
    }

    #[test]
    fn lists_what_a_plan_may_use() {
        let to = lists(200, r#"{"models":[{"slug":"gpt-new","display_name":"GPT New","visibility":"list"},{"slug":"gpt-6.2-sol","display_name":"","visibility":"list"},{"slug":"secret","display_name":"S","visibility":"hide"},{"slug":"gpt-new","visibility":"list"},{"visibility":"list"}]}"#);
        let all = list_at(Company::Plan, "key", &to).unwrap();
        // In the order of OpenAI, and without what is not for choosing.
        assert_eq!(all.iter().map(|m| (m.id.as_str(), m.name.as_str())).collect::<Vec<_>>(), [("gpt-new", "GPT New"), ("gpt-6.2-sol", "GPT-6.2 Sol")]);
        assert!(all.iter().all(|m| m.sees && m.efforts.is_none()));
        let kind = |r: Result<Vec<Model>>| r.unwrap_err().downcast_ref::<Trouble>().unwrap().kind;
        assert_eq!(kind(list_at(Company::Plan, "key", &lists(503, r#"{"detail":"Direct routing is not enabled"}"#))), Kind::Busy);
        assert_eq!(kind(list_at(Company::Plan, "", &to)), Kind::NoKey);
        // Nobody is signed in here.
        assert_eq!(kind(list(&Mind::new(Company::Plan), "")), Kind::NoKey);
    }

    #[test]
    fn downloads_a_model() {
        let told = RefCell::new(Vec::new());
        let get = |status, lines| fetch(&ollama_that_says(status, lines), "qwen3.5:4b", &|there, all| {
            told.borrow_mut().push((there, all));
            there < 100 || all != 100
        });
        get(200, "{\"status\":\"pulling manifest\"}\n{\"status\":\"pulling a\",\"digest\":\"a\",\"total\":100}\n{\"status\":\"pulling a\",\"digest\":\"a\",\"total\":100,\"completed\":60}\n\
            {\"status\":\"pulling b\",\"digest\":\"b\",\"total\":10,\"completed\":10}\n{\"status\":\"pulling a\",\"digest\":\"a\",\"total\":100,\"completed\":100}\n{\"status\":\"success\"}\n").unwrap();
        assert_eq!(told.take(), [(0, 0), (0, 100), (60, 100), (70, 110), (110, 110), (110, 110)]);
        let kind = |e: anyhow::Error| e.downcast_ref::<Trouble>().unwrap().clone();
        let e = kind(get(200, "{\"status\":\"pulling manifest\"}\n{\"error\":\"pull model manifest: file does not exist\"}\n").unwrap_err());
        assert!(e.detail.contains("does not exist"), "{e:?}");
        assert_eq!(kind(get(200, "{\"status\":\"pulling manifest\"}\n").unwrap_err()).kind, Kind::Broken);
        // Whoever has heard enough gets no more.
        told.take();
        assert!(get(200, "{\"digest\":\"a\",\"total\":100,\"completed\":100}\n{\"status\":\"success\"}\n").is_err());
        assert_eq!(told.take(), [(100, 100)]);
        assert!(!kind(get(500, "{\"error\":\"no space left on device\"}\n").unwrap_err()).detail.is_empty());
    }
}
