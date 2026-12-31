//! How every company wants to be asked, and how its answers have to be read.
use crate::company::{Company, EFFORTS, Mind, rank};
use crate::net::{Address, Request};
use crate::small;
use crate::trouble::{self, Kind, Trouble};
use serde_json::{Value, json};

/// One message of a conversation.
#[derive(Clone, Debug, Default)]
pub struct Turn {
    pub user: bool,
    pub text: String,
    /// A picture, in the letters that all companies want.
    pub jpeg: Option<String>,
    /// A reply as the company wants to get it back, if that is more than text.
    pub raw: Vec<Value>,
}

/// A question, and what belongs to it.
pub struct Ask<'a> {
    pub mind: &'a Mind,
    pub prompt: &'a str,
    pub turns: &'a [Turn],
    /// Look on the web for the answer.
    pub search: bool,
    /// A small model is to write steps, so it gets examples, and a form that it
    /// has to fill in.
    pub small: bool,
    /// The same for the whole conversation, so that it is recognised.
    pub talk: &'a str,
    pub shape: &'a Shape,
}

/// What is done differently because a server did not take the usual question.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shape {
    /// Another effort than the user's, or none if this is empty.
    pub effort: Option<String>,
    /// Nothing but what is needed.
    pub bare: bool,
    /// The answer comes in one piece.
    pub whole: bool,
    /// The lines come inside an object. Some models of Google make mistakes
    /// if they are to write them one after the other.
    pub framed: bool,
    /// Without the form for a small model.
    pub loose: bool,
}

/// What an answer tells while it is arriving.
#[derive(Debug, PartialEq)]
pub enum Sign {
    Text(String),
    Source(Source),
    /// What was searched for on the web.
    Query(String),
    /// The whole reply, to be sent back like this.
    Raw(Vec<Value>),
    /// `cut` if there was no room for the rest.
    End { cut: bool },
    Wrong(Trouble),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Source {
    pub title: String,
    pub url: String,
}

/// The ways of asking that there are.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Style {
    Messages,
    Responses,
    Steps,
    Chat,
    Lines,
}

fn style(c: Company) -> Style {
    match c {
        Company::Claude => Style::Messages,
        Company::Plan | Company::OpenAi | Company::Grok => Style::Responses,
        Company::Gemini => Style::Steps,
        Company::Ollama => Style::Lines,
        _ => Style::Chat,
    }
}

/// What proves to a company who is asking.
pub fn headers(c: Company, key: &str) -> Vec<(&'static str, String)> {
    let mut all = vec![("content-type", "application/json".to_string())];
    match c {
        Company::Claude => {
            all.push(("anthropic-version", "2026-10-21".into()));
            all.push(("x-api-key", key.into()));
        }
        Company::Gemini => all.push(("x-goog-api-key", key.into())),
        _ if !key.is_empty() => all.push(("authorization", format!("Bearer {key}"))),
        _ => {}
    }
    all
}

pub fn request(ask: &Ask, to: &Address, key: &str) -> Request {
    let c = ask.mind.company;
    let path = match style(c) {
        Style::Messages => "/messages",
        Style::Responses => "/responses",
        Style::Steps => "/interactions",
        Style::Lines => "/api/chat",
        Style::Chat if c == Company::LmStudio => "/v1/chat/completions",
        Style::Chat => "/chat/completions",
    };
    let mut headers = headers(c, key);
    if c == Company::Claude && !ask.shape.bare && has_deputy(&ask.mind.model) {
        headers.push(("anthropic-beta", "server-side-fallback-2026-07-01".into()));
    }
    if !ask.shape.whole && c != Company::Ollama {
        headers.push(("accept", "text/event-stream".into()));
    }
    Request { to: to.clone(), path: path.into(), headers, body: Some(body(ask).to_string().into_bytes()) }
}

fn body(a: &Ask) -> Value {
    match style(a.mind.company) {
        Style::Messages => messages(a),
        Style::Responses => responses(a),
        Style::Steps => steps(a),
        Style::Chat => chat(a),
        Style::Lines => lines(a),
    }
}

/// The effort that goes into the question.
fn effort(a: &Ask) -> Option<String> {
    if a.shape.bare {
        return None;
    }
    a.shape.effort.clone().or_else(|| a.mind.effort()).filter(|e| !e.is_empty())
}

/// Room for thoughts and answer together.
fn room(effort: Option<&str>) -> u32 {
    match effort.map_or(2, rank) {
        0..=2 => 8_192,
        3 => 16_000,
        _ => 32_000,
    }
}

fn data_url(jpeg: &str) -> String {
    format!("data:image/jpeg;base64,{jpeg}")
}

/// The careful models of Claude sometimes refuse a harmless question. Then
/// another model can answer it at once.
fn has_deputy(model: &str) -> bool {
    ["claude-fable-5", "claude-opus-5", "claude-sonnet-5-"].iter().any(|m| model.starts_with(m))
}

/// Claude.
fn messages(a: &Ask) -> Value {
    let (m, short) = (a.mind.model.as_str(), json!({"type": "ephemeral"}));
    let turn = |t: &Turn| {
        let mut parts = Vec::new();
        if let Some(j) = &t.jpeg {
            parts.push(json!({"type": "image", "source": {"type": "base64", "media_type": "image/jpeg", "data": j}}));
        }
        parts.push(json!({"type": "text", "text": t.text}));
        json!({"role": if t.user { "user" } else { "assistant" }, "content": parts})
    };
    let effort = effort(a);
    let mut b = json!({
        "model": m,
        "max_tokens": room(effort.as_deref()).max(16_000),
        "stream": !a.shape.whole,
        "system": [{"type": "text", "text": a.prompt, "cache_control": short}],
        "messages": a.turns.iter().map(turn).collect::<Vec<_>>(),
    });
    if a.search {
        b["tools"] = json!([{"type": "web_search_20250305", "name": "web_search", "max_uses": 3}]);
    } else if !a.shape.bare {
        b["cache_control"] = short;
    }
    if !a.shape.bare && has_deputy(m) {
        b["fallbacks"] = "default".into();
    }
    if let Some(e) = effort {
        // At the lowest effort nobody wants to wait for thoughts, but the
        // newest models cannot do without.
        let still = match m {
            _ if e != "low" => "",
            "claude-opus-5" | "claude-sonnet-5" => "disabled",
            _ if m.contains("haiku-5") => "disabled",
            _ if m.contains("sonnet-5-5") => "between_tools",
            _ => "",
        };
        if !still.is_empty() {
            b["thinking"] = json!({"type": still});
        }
        b["output_config"] = json!({"effort": e});
    }
    b
}

/// ChatGPT and Grok.
fn responses(a: &Ask) -> Value {
    let (m, grok) = (a.mind.model.as_str(), a.mind.company == Company::Grok);
    let version: f32 = m.strip_prefix("gpt-").and_then(|v| v.split('-').next()).and_then(|v| v.parse().ok()).unwrap_or(0.0);
    let (new, old) = (version >= 5.6, version < 5.0);
    let mut input = vec![if grok {
        json!({"role": "system", "content": a.prompt})
    } else if new && !a.shape.bare && !a.search {
        json!({"role": "developer", "content": [{"type": "input_text", "text": a.prompt, "prompt_cache_breakpoint": {"mode": "explicit"}}]})
    } else {
        json!({"role": "developer", "content": a.prompt})
    }];
    for t in a.turns {
        match &t.jpeg {
            Some(j) => {
                let mut picture = json!({"type": "input_image", "image_url": data_url(j)});
                if !grok {
                    picture["detail"] = "high".into();
                }
                input.push(json!({"role": "user", "content": [{"type": "input_text", "text": t.text}, picture]}));
            }
            None if t.user => input.push(json!({"role": "user", "content": t.text})),
            None if t.raw.is_empty() => input.push(json!({"role": "assistant", "content": t.text})),
            None => input.extend(t.raw.iter().cloned()),
        }
    }
    let effort = effort(a);
    // With a plan, OpenAI refuses everything that sets a limit, and only streams.
    let plan = a.mind.company == Company::Plan;
    let mut b = json!({"model": m, "stream": plan || !a.shape.whole, "store": false, "input": input});
    if !plan {
        b["max_output_tokens"] = room(effort.as_deref()).into();
    }
    if !a.shape.bare {
        if grok {
            b["prompt_cache_key"] = a.talk.into();
        } else {
            if !a.shape.whole {
                b["stream_options"] = json!({"include_obfuscation": false});
            }
            if !old {
                b["text"] = json!({"verbosity": "low"});
            }
            if new && !a.search {
                b["prompt_cache_options"] = json!({"mode": "implicit", "ttl": "30m"});
            } else if !new {
                b["prompt_cache_key"] = a.talk.into();
            }
        }
    }
    if grok && !a.search && effort.as_ref().is_some_and(|e| e != "none") {
        // The thoughts come back with the next question, or it takes longer.
        b["include"] = json!(["reasoning.encrypted_content"]);
    }
    if let Some(e) = effort {
        b["reasoning"] = json!({"effort": e});
    }
    if a.search && grok {
        b["tools"] = json!([{"type": "web_search"}]);
        b["include"] = json!(["no_inline_citations"]);
        b["max_turns"] = 2.into();
    } else if a.search {
        b["tools"] = json!([{"type": "web_search", "search_context_size": "low", "user_location": {"type": "approximate"}}]);
        b["tool_choice"] = "required".into();
        if !plan {
            b["max_tool_calls"] = 3.into();
        }
    }
    b
}

/// Gemini.
fn steps(a: &Ask) -> Value {
    let mut input = Vec::new();
    for t in a.turns {
        if t.user {
            let mut content = vec![json!({"type": "text", "text": t.text})];
            if let Some(j) = &t.jpeg {
                content.push(json!({"type": "image", "mime_type": "image/jpeg", "data": j}));
            }
            input.push(json!({"type": "user_input", "content": content}));
        } else if t.raw.is_empty() {
            input.push(json!({"type": "model_output", "content": [{"type": "text", "text": t.text}]}));
        } else {
            input.extend(t.raw.iter().cloned());
        }
    }
    let effort = effort(a);
    let mut b = json!({
        "model": a.mind.model.trim_start_matches("models/"),
        "stream": !a.shape.whole,
        "store": false,
        "system_instruction": a.prompt,
        "input": input,
        "generation_config": {"max_output_tokens": room(effort.as_deref())},
    });
    if let Some(e) = effort {
        b["generation_config"]["thinking_level"] = e.into();
        b["generation_config"]["thinking_summaries"] = "none".into();
    }
    if a.search {
        b["tools"] = json!([{"type": "google_search"}]);
    } else if a.shape.framed {
        b["response_format"] = json!({"type": "text", "mime_type": "application/json", "schema": frame()});
    }
    b
}

/// All that a line can have, for a company that wants to know it beforehand.
fn frame() -> Value {
    let (text, whole, yes) = (json!({"type": "string"}), json!({"type": "integer"}), json!({"type": "boolean"}));
    let point = json!({"type": "array", "items": {"type": "number"}});
    let points = json!({"type": "array", "items": point});
    let mut fields = serde_json::Map::new();
    // "cancel" is a number or "all", so it comes as text.
    for name in [
        "action", "name", "url", "path", "title", "on", "button", "text", "keys", "direction", "do", "at", "cancel", "question", "risk", "say", "show", "remember", "forget", "note", "model", "effort",
        "place", "how", "size", "replies", "look", "voice", "humour", "language",
    ] {
        fields.insert(name.into(), text.clone());
    }
    for name in ["x", "y", "amount", "ms", "seconds", "percent", "by", "n"] {
        fields.insert(name.into(), whole.clone());
    }
    for name in ["double", "new_tab", "replace", "gone", "all", "mute", "done", "more", "settings"] {
        fields.insert(name.into(), yes.clone());
    }
    for name in ["rect", "oval", "dot"] {
        fields.insert(name.into(), point.clone());
    }
    for name in ["line", "curve"] {
        fields.insert(name.into(), points.clone());
    }
    fields.insert("items".into(), json!({"type": "array", "items": text}));
    fields.insert("known".into(), json!({"type": "object", "properties": {"of": text, "at": point}, "required": ["of", "at"]}));
    json!({"type": "object", "properties": {"lines": {"type": "array", "items": {"type": "object", "properties": fields}}}, "required": ["lines"]})
}

/// Some servers want questions and answers to take turns.
fn merged(turns: &[Turn], pictures: usize) -> Vec<Turn> {
    let mut all: Vec<Turn> = Vec::new();
    for t in turns {
        match all.last_mut().filter(|l| l.user == t.user) {
            Some(last) => {
                last.text += &format!("\n\n{}", t.text);
                last.jpeg = t.jpeg.clone().or(last.jpeg.take());
            }
            None => all.push(t.clone()),
        }
    }
    // A picture takes a lot of room, so only the newest ones go along.
    for t in all.iter_mut().rev().filter(|t| t.jpeg.is_some()).skip(pictures) {
        t.jpeg = None;
    }
    all
}

/// What a small model gets to see before the real thing.
fn examples(a: &Ask) -> Vec<Turn> {
    if a.small { small::examples() } else { Vec::new() }
}

/// The lines that a small model may write, if the server can hold it to that.
fn form(a: &Ask) -> Option<Value> {
    a.turns.last().filter(|_| a.small && !a.shape.loose && !a.shape.bare).map(|t| small::schema(&t.text))
}

/// Steps are short. A small model that has to think as well goes on for minutes
/// if nobody stops it, and it does not get better by that.
fn thoughts(effort: Option<&str>) -> u32 {
    match effort {
        None | Some("none") => 0,
        Some("minimal" | "low") => 400,
        Some("medium") => 1_000,
        _ => 2_000,
    }
}
const STEPS: u32 = 700;

/// The way that most servers know.
fn chat(a: &Ask) -> Value {
    let (c, m) = (a.mind.company, a.mind.model.as_str());
    let mut messages = vec![json!({"role": "system", "content": a.prompt})];
    let near = matches!(c, Company::Here | Company::LmStudio | Company::Other);
    for t in examples(a).into_iter().chain(merged(a.turns, if near || c == Company::Groq { 1 } else { usize::MAX })) {
        let role = if t.user { "user" } else { "assistant" };
        messages.push(match t.jpeg {
            Some(j) => json!({"role": role, "content": [{"type": "text", "text": t.text}, {"type": "image_url", "image_url": {"url": data_url(&j)}}]}),
            None => json!({"role": role, "content": t.text}),
        });
    }
    let mut b = json!({"model": m, "messages": messages, "stream": !a.shape.whole});
    if a.search {
        match c {
            Company::OpenRouter => b["tools"] = json!([{"type": "openrouter:web_search", "parameters": {"max_results": 5}}]),
            Company::DeepSeek => b["tools"] = json!([{"type": "deepseek_web_search"}]),
            Company::Groq => {
                b["tools"] = json!([{"type": "browser_search"}]);
                b["tool_choice"] = "required".into();
            }
            _ => {}
        }
    }
    if a.shape.bare {
        return b;
    }
    if let Some(form) = form(a) {
        b["response_format"] = json!({"type": "json_schema", "json_schema": {"name": "lines", "strict": near, "schema": form}});
    }
    let effort = effort(a);
    let e = effort.as_deref();
    let known = |b: &mut Value| {
        if let Some(e) = e {
            b["reasoning_effort"] = e.into();
        }
    };
    match c {
        Company::OpenRouter => {
            b["max_tokens"] = room(e).into();
            b["session_id"] = a.talk.into();
            if let Some(e) = e {
                b["reasoning"] = json!({"effort": e});
            }
            // These remember the beginning only if they are told to.
            if m.starts_with("anthropic/") || m.starts_with("qwen/") {
                b["cache_control"] = json!({"type": "ephemeral"});
            }
        }
        Company::Groq => {
            // What is reserved here counts for the limit of a minute.
            b["max_completion_tokens"] = 4_096.into();
            known(&mut b);
            if m.contains("gpt-oss") {
                b["include_reasoning"] = false.into();
            } else if m.contains("qwen3") {
                b["reasoning_format"] = "hidden".into();
            }
        }
        Company::DeepSeek => {
            b["max_tokens"] = room(e).into();
            match e {
                Some("none") => b["thinking"] = json!({"type": "disabled"}),
                _ => known(&mut b),
            }
        }
        Company::Mistral => {
            b["max_tokens"] = room(e).into();
            b["prompt_cache_key"] = a.talk.into();
            known(&mut b);
        }
        Company::LmStudio => {
            b["max_tokens"] = if a.small { STEPS + thoughts(e) } else { room(e) }.into();
            b["temperature"] = if a.small { CALM } else { 0.3 }.into();
            known(&mut b);
            if e == Some("on") {
                b["reasoning_effort"] = "high".into(); // it has no word for that here
            }
        }
        _ => {
            // The model at home is asked in its own way below.
            if c != Company::Here {
                known(&mut b);
            }
            // On this PC a model would think for a minute if nobody forbids it.
            if e == Some("none") || e.is_none() && a.mind.stays_here() {
                b["chat_template_kwargs"] = json!({"enable_thinking": false});
            }
            if a.small {
                b["max_tokens"] = (STEPS + thoughts(e)).into();
                b["temperature"] = CALM.into();
            }
            if a.small || c == Company::Here {
                // If there is a form to fill in, llama.cpp lets a model think in
                // spite of the first of these, but not in spite of the second.
                b["chat_template_kwargs"] = json!({"enable_thinking": thoughts(e) > 0});
                b["reasoning_budget_tokens"] = thoughts(e).into();
            }
            // Unsloth looks for it here.
            if c == Company::Other && a.mind.stays_here() && (a.small || thoughts(e) == 0) {
                b["enable_thinking"] = (thoughts(e) > 0).into();
            }
        }
    }
    b
}

/// A small model should do the same thing for the same words.
const CALM: f64 = 0.1;

/// Ollama.
fn lines(a: &Ask) -> Value {
    let mut messages = vec![json!({"role": "system", "content": a.prompt})];
    for t in examples(a).into_iter().chain(merged(a.turns, 1)) {
        let mut one = json!({"role": if t.user { "user" } else { "assistant" }, "content": t.text});
        if let Some(j) = t.jpeg {
            one["images"] = json!([j]);
        }
        messages.push(one);
    }
    let effort = effort(a);
    let think = match effort.as_deref() {
        None | Some("none") => Value::Bool(false),
        Some("on") => Value::Bool(true),
        Some(level) => level.into(),
    };
    let most = match think {
        _ if a.small => STEPS + thoughts(effort.as_deref()),
        Value::Bool(false) => 2_048,
        _ => 6_144,
    };
    let mut b = json!({
        "model": a.mind.model,
        "messages": messages,
        "stream": !a.shape.whole,
        "keep_alive": "30m",
        // It would forget the beginning without a word.
        "truncate": false,
        "shift": false,
        "options": {"num_ctx": context(a.mind), "num_predict": most, "temperature": if a.small { CALM } else { 0.3 }, "presence_penalty": 0},
    });
    if !a.shape.bare {
        b["think"] = think;
    }
    if let Some(form) = form(a) {
        b["format"] = form;
    }
    b
}

/// The length of a conversation that fits into the memory of most PCs, in the
/// units that models count with. A small model never gets more than one screen,
/// or a page of 10,000. The room that it does not need is there for the model
/// itself, which is many times slower if a part of it is not on the graphics card.
pub fn context(mind: &Mind) -> u32 {
    if mind.small() { 14_336 } else { 20_480 }
}

/// Another way to ask after a server did not understand the question.
pub fn simpler(shape: &Shape, mind: &Mind, t: &Trouble) -> Option<Shape> {
    if t.kind != Kind::Field {
        return None;
    }
    let why = t.detail.to_lowercase();
    let mut new = shape.clone();
    if why.contains("verified to stream") && mind.company != Company::Plan {
        new.whole = true;
        return (!shape.whole).then_some(new);
    }
    if why.contains("malformed") && mind.company == Company::Gemini {
        new.framed = true;
        return (!shape.framed).then_some(new);
    }
    if shape.framed && ["schema", "response_format", "response format"].iter().any(|w| why.contains(w)) {
        new.framed = false;
        return Some(new);
    }
    // Many servers cannot hold a model to a form, and some say so in odd words.
    if mind.small() && !shape.loose && !shape.bare && ["schema", "response_format", "response format", "format", "grammar", "json", "sampler", "structured"].iter().any(|w| why.contains(w)) {
        new.loose = true;
        return Some(new);
    }
    let sent = shape.effort.clone().or_else(|| mind.effort()).unwrap_or_default();
    let about = ["effort", "reasoning", "thinking", "think ", "does not support think"].iter().any(|w| why.contains(w));
    if about && !shape.bare && !sent.is_empty() {
        new.effort = Some(nearest(&why, &sent));
        return Some(new);
    }
    new.bare = true;
    (!shape.bare).then_some(new)
}

/// The effort closest to the wanted one among those that an error names as
/// possible, or nothing if it names none.
fn nearest(why: &str, wanted: &str) -> String {
    let after = ["values are", "valid values", "must be", "expected one of", "supported levels", "allowed values", "one of"].iter().filter_map(|m| why.find(m).map(|i| i + m.len())).min();
    let words: Vec<&str> = why[after.unwrap_or(why.len())..].split(|c: char| !c.is_ascii_alphanumeric()).collect();
    let known = EFFORTS.into_iter().filter(|e| words.contains(e) && *e != wanted);
    known.min_by_key(|e| (rank(e).abs_diff(rank(wanted)), rank(e))).unwrap_or_default().to_string()
}

/// Models at home may write down their thoughts before the answer.
#[derive(Debug)]
enum Thoughts {
    /// The answer may still begin with some.
    Maybe(String),
    Now(String),
    Over,
}

/// Reads an answer while it arrives, in pieces that may end anywhere.
pub struct Reader {
    company: Company,
    line: Vec<u8>,
    after_cr: bool,
    data: String,
    /// The first letter has arrived.
    begun: bool,
    /// The answer comes in one piece, which is collected here.
    whole: Option<Vec<u8>>,
    text: String,
    /// What Claude has said before it looked on the web, which is not much more
    /// than that it is going to do so.
    held: Option<String>,
    /// Words that the model writes beside its answer, and whether it does so now.
    aside: String,
    beside: bool,
    phase: Option<String>,
    refusal: String,
    steps: Vec<(u64, Value)>,
    thoughts: Thoughts,
    blanks: usize,
    cut: bool,
    /// Nothing more is said, but the end is still to come.
    pub done: bool,
    over: bool,
}

impl Reader {
    /// `search` if the answer comes from the web.
    pub fn new(company: Company, search: bool) -> Self {
        Self {
            company, line: Vec::new(), after_cr: false, data: String::new(), begun: false, whole: None,
            text: String::new(), held: (search && company == Company::Claude).then(String::new), aside: String::new(), beside: false, phase: None, refusal: String::new(), steps: Vec::new(),
            thoughts: Thoughts::Maybe(String::new()), blanks: 0, cut: false, done: false, over: false,
        }
    }

    pub fn feed(&mut self, bytes: &[u8]) -> Vec<Sign> {
        let mut out = Vec::new();
        for &b in bytes {
            if self.over {
                break;
            }
            if let Some(all) = &mut self.whole {
                all.push(b);
                continue;
            }
            if !self.begun {
                // A mark that says how the text is written may come first.
                if b.is_ascii_whitespace() || matches!(b, 0xEF | 0xBB | 0xBF) {
                    continue;
                }
                self.begun = true;
                if matches!(b, b'{' | b'[') && style(self.company) != Style::Lines {
                    self.whole = Some(vec![b]);
                    continue;
                }
            }
            match b {
                b'\n' if self.after_cr => self.after_cr = false,
                b'\n' | b'\r' => {
                    self.after_cr = b == b'\r';
                    let line = std::mem::take(&mut self.line);
                    self.line(&String::from_utf8_lossy(&line), &mut out);
                }
                _ => {
                    self.after_cr = false;
                    self.line.push(b);
                }
            }
        }
        out
    }

    /// Nothing more will arrive.
    pub fn end(&mut self) -> Vec<Sign> {
        let mut out = Vec::new();
        if self.over {
            return out;
        }
        if let Some(all) = self.whole.take() {
            match serde_json::from_slice(&all) {
                Ok(v) => self.answer(&v, &mut out),
                Err(_) => out.push(self.broken("the answer broke off")),
            }
        } else {
            let line = std::mem::take(&mut self.line);
            self.line(&String::from_utf8_lossy(&line), &mut out);
            self.line("", &mut out);
            if !self.over && self.done {
                self.finish(&mut out);
            } else if !self.over {
                out.push(self.broken("the answer broke off"));
            }
        }
        self.over = true;
        out
    }

    fn broken(&self, why: &str) -> Sign {
        Sign::Wrong(Trouble::new(self.company, Kind::Broken, why))
    }

    fn line(&mut self, line: &str, out: &mut Vec<Sign>) {
        if self.over {
            return;
        }
        if style(self.company) == Style::Lines || line.starts_with('{') {
            if let Ok(v) = serde_json::from_str(line) {
                self.event(&v, out);
            }
        } else if let Some(data) = line.strip_prefix("data:") {
            if !self.data.is_empty() {
                self.data.push('\n');
            }
            self.data += data.strip_prefix(' ').unwrap_or(data);
        } else if line.is_empty() && !self.data.is_empty() {
            let data = std::mem::take(&mut self.data);
            if data.trim() == "[DONE]" {
                // Without an end before it, only this way of asking is at its end.
                if self.done || !self.text.is_empty() && style(self.company) == Style::Chat {
                    self.finish(out);
                } else {
                    out.push(self.broken("the answer was empty"));
                    self.over = true;
                }
            } else if let Ok(v) = serde_json::from_str(&data) {
                self.event(&v, out);
            }
        }
    }

    fn event(&mut self, v: &Value, out: &mut Vec<Sign>) {
        let has_error = v["error"].is_object() || v["error"].as_str().is_some_and(|e| !e.is_empty());
        if has_error || v["type"] == "error" || v["event_type"] == "error" {
            return self.wrong(v, out);
        }
        match style(self.company) {
            Style::Messages => self.messages(v, out),
            Style::Responses => self.responses(v, out),
            Style::Steps => self.steps(v, out),
            Style::Chat => self.chat(v, out),
            Style::Lines => {
                self.say(v["message"]["content"].as_str().unwrap_or_default(), out);
                if v["done"] == true {
                    self.cut = v["done_reason"] == "length";
                    self.finish(out);
                }
            }
        }
    }

    fn wrong(&mut self, v: &Value, out: &mut Vec<Sign>) {
        let mut t = trouble::judge(self.company, 200, v, "");
        // It wrote its lines as if they were a program. There is another way.
        if v["error"]["code"].as_str().is_some_and(|c| c.starts_with("malformed_")) {
            (t.kind, t.detail) = (Kind::Field, "malformed".into());
        }
        out.push(Sign::Wrong(t));
        self.over = true;
    }

    fn blocked(&mut self, why: &str, out: &mut Vec<Sign>) {
        out.push(Sign::Wrong(Trouble::new(self.company, Kind::Blocked, why)));
        self.over = true;
    }

    /// Words of the answer.
    fn say(&mut self, text: &str, out: &mut Vec<Sign>) {
        let text = if matches!(style(self.company), Style::Chat | Style::Lines) { self.outside(text) } else { text.to_string() };
        if text.is_empty() || self.over {
            return;
        }
        // Small models can get stuck and write nothing but empty space.
        self.blanks = if text.trim().is_empty() { self.blanks + text.len() } else { 0 };
        if self.blanks > 3_000 {
            out.push(self.broken("the model got stuck"));
            self.over = true;
            return;
        }
        self.text += &text;
        out.push(Sign::Text(text));
    }

    /// What is left of a text without thoughts at the beginning.
    fn outside(&mut self, text: &str) -> String {
        match &mut self.thoughts {
            Thoughts::Over => text.to_string(),
            Thoughts::Maybe(all) => {
                *all += text;
                let start = all.trim_start();
                let marks = ["<think>", "<thinking>"];
                if marks.iter().any(|m| start.starts_with(m)) {
                    self.thoughts = Thoughts::Now(start.to_string());
                    return self.outside("");
                }
                if all.len() <= 3_000 && marks.iter().any(|m| m.starts_with(start)) {
                    return String::new();
                }
                let all = std::mem::take(all);
                self.thoughts = Thoughts::Over;
                all
            }
            Thoughts::Now(all) => {
                *all += text;
                let Some(end) = all.find("</think").and_then(|i| Some(i + all[i..].find('>')? + 1)) else { return String::new() };
                let rest = all[end..].trim_start().to_string();
                self.thoughts = Thoughts::Over;
                rest
            }
        }
    }

    fn finish(&mut self, out: &mut Vec<Sign>) {
        if self.over {
            return;
        }
        if let Thoughts::Maybe(start) = &mut self.thoughts {
            let start = std::mem::take(start);
            self.thoughts = Thoughts::Over;
            self.say(&start, out);
        }
        if self.text.is_empty() {
            let rest = self.held.take().unwrap_or_default() + &std::mem::take(&mut self.aside);
            self.say(&rest, out);
        }
        if !self.refusal.is_empty() && self.text.is_empty() {
            let why = std::mem::take(&mut self.refusal);
            return self.blocked(&why, out);
        }
        self.over = true;
        if self.text.is_empty() && self.cut {
            out.push(Sign::Wrong(Trouble::new(self.company, Kind::Told, "The model thought for so long that it never came to an answer. Less effort in my settings helps.")));
            return;
        }
        let raw = self.raw();
        if !raw.is_empty() && !self.cut {
            out.push(Sign::Raw(raw));
        }
        out.push(Sign::End { cut: self.cut });
    }

    /// The same for a reply that was stopped, of which only these words count.
    pub fn so_far(&mut self, words: &str) -> Vec<Value> {
        match self.company {
            Company::Gemini => {
                let before = self.steps.drain(..).map(|(_, s)| s).take_while(|s| s["type"] != "model_output");
                let mut all: Vec<Value> = before.filter(is_thought).collect();
                if !all.is_empty() {
                    all.push(json!({"type": "model_output", "content": [{"type": "text", "text": words}]}));
                }
                all
            }
            Company::Plan | Company::OpenAi => self.phase.iter().map(|p| json!({"role": "assistant", "content": words, "phase": p})).collect(),
            _ => Vec::new(),
        }
    }

    /// The reply as it has to be sent back, if that is not just its text.
    fn raw(&mut self) -> Vec<Value> {
        match self.company {
            Company::Gemini => {
                let thought = is_thought;
                let all: Vec<Value> = self.steps.drain(..).map(|(_, s)| s).filter(|s| thought(s) || s["type"] == "model_output").collect();
                if all.iter().any(thought) { all } else { Vec::new() }
            }
            Company::Plan | Company::OpenAi => self.phase.iter().map(|p| json!({"role": "assistant", "content": self.text, "phase": p})).collect(),
            Company::Grok => {
                let all: Vec<Value> = self.steps.drain(..).map(|(_, s)| s).collect();
                if all.iter().any(|s| s["encrypted_content"].is_string()) { all } else { Vec::new() }
            }
            _ => Vec::new(),
        }
    }

    fn source(&self, v: &Value, out: &mut Vec<Sign>) {
        // Some put it into an object of its own.
        let v = if v["url_citation"].is_object() { &v["url_citation"] } else { v };
        if let Some(url) = v["url"].as_str().filter(|u| u.starts_with("https://") || u.starts_with("http://")) {
            out.push(Sign::Source(Source { title: v["title"].as_str().unwrap_or_default().to_string(), url: url.to_string() }));
        }
    }

    fn messages(&mut self, v: &Value, out: &mut Vec<Sign>) {
        match v["type"].as_str().unwrap_or_default() {
            "content_block_start" => match v["content_block"]["type"].as_str() {
                Some("server_tool_use") => self.held.iter_mut().for_each(String::clear),
                Some("web_search_tool_result") => self.held = None,
                Some("text") if self.text.ends_with(['.', '!', '?', ':']) => self.say(" ", out),
                _ => {}
            },
            "content_block_delta" => match v["delta"]["type"].as_str() {
                Some("text_delta") => {
                    let text = v["delta"]["text"].as_str().unwrap_or_default();
                    if let Some(h) = &mut self.held { *h += text } else { self.say(text, out) }
                }
                Some("citations_delta") => self.source(&v["delta"]["citation"], out),
                _ => {}
            },
            "message_delta" => self.stopped(&v["delta"], out),
            "message_stop" => self.finish(out),
            _ => {}
        }
    }

    /// Why Claude has stopped writing.
    fn stopped(&mut self, v: &Value, out: &mut Vec<Sign>) {
        match v["stop_reason"].as_str() {
            Some("refusal") => self.blocked(v["stop_details"]["explanation"].as_str().unwrap_or_default(), out),
            Some("max_tokens" | "model_context_window_exceeded") => self.cut = true,
            // It wants to go on searching, but nobody waits for so long.
            Some("pause_turn") if self.text.is_empty() => {
                out.push(self.broken("the search took too many steps"));
                self.over = true;
            }
            _ => {}
        }
    }

    fn responses(&mut self, v: &Value, out: &mut Vec<Sign>) {
        match v["type"].as_str().unwrap_or_default() {
            "response.output_item.added" if v["item"]["type"] == "message" => {
                self.phase = v["item"]["phase"].as_str().map(str::to_string);
                self.beside = self.phase.as_deref() == Some("commentary");
                // Another message is never the rest of a line.
                if !self.beside && !self.text.is_empty() && !self.text.ends_with('\n') {
                    self.say("\n", out);
                }
            }
            "response.output_text.delta" => {
                let text = v["delta"].as_str().unwrap_or_default();
                if self.beside { self.aside += text } else { self.say(text, out) }
            }
            "response.output_text.annotation.added" => self.source(&v["annotation"], out),
            "response.output_item.done" => {
                let parts = v["item"]["content"].as_array().into_iter().flatten();
                parts.flat_map(|p| p["annotations"].as_array().into_iter().flatten()).for_each(|a| self.source(a, out));
            }
            "response.refusal.delta" => self.refusal += v["delta"].as_str().unwrap_or_default(),
            "response.content_part.added" | "response.content_part.done" if v["part"]["type"] == "refusal" => {
                self.refusal = v["part"]["refusal"].as_str().filter(|r| !r.is_empty()).map_or(std::mem::take(&mut self.refusal), str::to_string);
            }
            "response.completed" | "response.done" | "response.incomplete" => self.response(&v["response"], out),
            "response.failed" => self.wrong(v, out),
            _ => {}
        }
    }

    /// A whole answer, which also comes at the end of a stream.
    fn response(&mut self, v: &Value, out: &mut Vec<Sign>) {
        let output = v["output"].as_array().cloned().unwrap_or_default();
        // Within a stream, a refusal has come already, piece by piece.
        let refused = !self.refusal.is_empty();
        if self.text.is_empty() && self.aside.is_empty() {
            for part in output.iter().filter(|i| i["type"] == "message").flat_map(|i| i["content"].as_array().into_iter().flatten()) {
                match part["type"].as_str() {
                    Some("output_text") => {
                        self.say(part["text"].as_str().unwrap_or_default(), out);
                        part["annotations"].as_array().into_iter().flatten().for_each(|a| self.source(a, out));
                    }
                    Some("refusal") if !refused => self.refusal += part["refusal"].as_str().unwrap_or_default(),
                    _ => {}
                }
            }
        }
        if self.company == Company::Grok {
            self.steps = output.into_iter().filter(|i| i["type"] == "reasoning" || i["type"] == "message").map(|i| (0, i)).collect();
        }
        if v["status"] == "incomplete" {
            if v["incomplete_details"]["reason"] == "content_filter" {
                return self.blocked("", out);
            }
            self.cut = true;
        }
        self.finish(out);
    }

    fn steps(&mut self, v: &Value, out: &mut Vec<Sign>) {
        let index = v["index"].as_u64().unwrap_or_default();
        match v["event_type"].as_str().unwrap_or_default() {
            "step.start" => {
                let mut step = v["step"].clone();
                if step["type"] == "model_output" {
                    let text = joined(&step["content"]);
                    self.say(&text, out);
                    step = json!({"type": "model_output", "content": [{"type": "text", "text": text}]});
                }
                self.steps.push((index, step));
            }
            "step.delta" => {
                let d = &v["delta"];
                match d["type"].as_str().unwrap_or_default() {
                    "text" => {
                        let text = d["text"].as_str().unwrap_or_default();
                        self.say(text, out);
                        if let Some((_, s)) = self.steps.iter_mut().find(|(i, _)| *i == index) {
                            let so_far = s["content"][0]["text"].as_str().unwrap_or_default().to_string();
                            s["content"] = json!([{"type": "text", "text": so_far + text}]);
                        }
                    }
                    "thought_signature" => {
                        if let Some((_, s)) = self.steps.iter_mut().find(|(i, _)| *i == index) {
                            s["signature"] = d["signature"].clone();
                        }
                    }
                    "google_search_call" => out.extend(d["arguments"]["queries"].as_array().into_iter().flatten().filter_map(|q| Some(Sign::Query(q.as_str()?.to_string())))),
                    "text_annotation_delta" => d["annotations"].as_array().into_iter().flatten().for_each(|a| self.source(a, out)),
                    _ => {}
                }
            }
            "interaction.completed" => match v["interaction"]["status"].as_str() {
                Some("completed") => self.finish(out),
                Some("incomplete" | "budget_exceeded") => {
                    self.cut = true;
                    self.finish(out);
                }
                other => {
                    out.push(self.broken(&format!("the answer ended as {}", other.unwrap_or("nothing"))));
                    self.over = true;
                }
            },
            _ => {}
        }
    }

    fn chat(&mut self, v: &Value, out: &mut Vec<Sign>) {
        if let Some(why) = v["x_groq"]["error"].as_str() {
            return self.wrong(&json!({"error": why}), out);
        }
        let choice = &v["choices"][0];
        if choice["error"].is_object() {
            return self.wrong(choice, out);
        }
        // An answer in one piece has another name for it.
        let d = if choice["delta"].is_object() { &choice["delta"] } else { &choice["message"] };
        let text = d["content"].as_str().map_or_else(|| joined(&d["content"]), str::to_string);
        self.say(&text, out);
        self.refusal += d["refusal"].as_str().unwrap_or_default();
        d["annotations"].as_array().into_iter().flatten().for_each(|a| self.source(a, out));
        for tool in d["executed_tools"].as_array().into_iter().flatten() {
            tool["search_results"]["results"].as_array().into_iter().flatten().for_each(|r| self.source(r, out));
        }
        match choice["finish_reason"].as_str() {
            None => {}
            Some("content_filter") if self.text.is_empty() => {
                let why = std::mem::take(&mut self.refusal);
                self.blocked(&why, out);
            }
            Some("error" | "insufficient_system_resource" | "aborted") => {
                out.push(Sign::Wrong(Trouble::new(self.company, Kind::Busy, "the answer was stopped")));
                self.over = true;
            }
            Some(why) => {
                self.cut = why == "length";
                self.done = true;
            }
        }
    }

    /// An answer that came in one piece.
    fn answer(&mut self, v: &Value, out: &mut Vec<Sign>) {
        if v.get(0).is_some_and(|v| v["error"].is_object()) {
            return self.wrong(&v[0], out);
        }
        if v["error"].is_object() || v["error"].is_string() || v["type"] == "error" {
            return self.wrong(v, out);
        }
        match style(self.company) {
            Style::Messages => {
                self.say(&joined(&v["content"]), out);
                self.stopped(v, out);
            }
            Style::Responses => return self.response(v, out),
            Style::Steps => {
                let steps = v["steps"].as_array().or(v["outputs"].as_array()).cloned().unwrap_or_default();
                let said: String = steps.iter().filter(|s| s["type"] == "model_output").map(|s| joined(&s["content"])).collect();
                self.steps = steps.into_iter().enumerate().map(|(i, s)| (i as u64, s)).collect();
                self.say(&said, out);
                self.cut = v["status"] == "incomplete";
            }
            Style::Chat => self.chat(v, out),
            Style::Lines => {}
        }
        self.finish(out);
    }
}

/// A thought of Gemini that can be sent back.
fn is_thought(step: &Value) -> bool {
    step["type"] == "thought" && step["signature"].as_str().is_some_and(|s| !s.is_empty())
}

/// The lines of a reply that were complete when it was stopped.
pub fn complete(text: &str, framed: bool) -> String {
    if !framed {
        return text.rfind('\n').map_or("", |i| &text[..i]).trim().to_string();
    }
    // The lines are objects in a list in an object.
    let (mut deep, mut quoted, mut escaped, mut end) = (0, false, false, 0);
    for (i, c) in text.char_indices() {
        match c {
            _ if escaped => escaped = false,
            '\\' if quoted => escaped = true,
            '"' => quoted = !quoted,
            _ if quoted => {}
            '{' | '[' => deep += 1,
            '}' | ']' => {
                deep -= 1;
                if c == '}' && deep == 2 {
                    end = i + 1;
                }
            }
            _ => {}
        }
    }
    if end == 0 { String::new() } else { format!("{}]}}", &text[..end]) }
}

/// The words in a list of parts.
fn joined(parts: &Value) -> String {
    parts.as_array().into_iter().flatten().filter(|p| p["type"] == "text").filter_map(|p| p["text"].as_str()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(mind: &Mind, shape: Shape, search: bool) -> (String, Vec<(&'static str, String)>, Value) {
        let turns = [
            Turn { user: true, text: "one".into(), jpeg: Some("AAAA".into()), ..Default::default() },
            Turn { text: "{\"done\":true}".into(), ..Default::default() },
            Turn { user: true, text: "two".into(), jpeg: Some("BBBB".into()), ..Default::default() },
        ];
        let r = request(&Ask { mind, prompt: "RULES", turns: &turns, search, small: false, talk: "id", shape: &shape }, &Address::read("https://example.com/v1").unwrap(), "KEY");
        (r.path, r.headers, serde_json::from_slice(&r.body.unwrap()).unwrap())
    }

    /// A company that is told beforehand what a line can have writes nothing else.
    #[test]
    fn the_frame_has_all_that_the_rules_name() {
        let frame = frame();
        let known = &frame["properties"]["lines"]["items"]["properties"];
        let rules = include_str!("prompt.md");
        let names = rules.split('"').collect::<Vec<_>>();
        let names = names.windows(2).filter(|w| w[1].starts_with(':') && w[0].chars().all(|c| c.is_ascii_lowercase() || c == '_') && !w[0].is_empty()).map(|w| w[0]);
        let mut seen = 0;
        for name in names {
            assert!(known.get(name).or(known["known"]["properties"].get(name)).is_some(), "{name:?} is missing");
            seen += 1;
        }
        assert!(seen > 50, "{seen}");
    }

    #[test]
    fn asks_a_small_model_in_its_own_way() {
        let steps = |c: Company, effort: &str, shape: Shape| {
            let mind = Mind { effort: effort.into(), address: "http://127.0.0.1:9".into(), ..Mind::new(c).with("tiny-4b") };
            let turns = [Turn { user: true, text: "CONTROLS:\ne7 button \"Save\"\n\nUSER REQUEST: save it".into(), ..Default::default() }];
            let r = request(&Ask { mind: &mind, prompt: "RULES", turns: &turns, search: false, small: true, talk: "id", shape: &shape }, &Address::read("http://127.0.0.1:9").unwrap(), "");
            serde_json::from_slice::<Value>(&r.body.unwrap()).unwrap()
        };
        let form = |v: &Value| v["properties"]["lines"].is_object() && v.to_string().contains("\"e7\"");
        let b = steps(Company::Other, "", Shape::default());
        assert!(form(&b["response_format"]["json_schema"]["schema"]) && b["max_tokens"] == 700);
        // Together with a form, llama.cpp needs both of them.
        assert!(b["chat_template_kwargs"]["enable_thinking"] == false && b["reasoning_budget_tokens"] == 0 && b.get("reasoning_effort").is_none());
        let all = b["messages"].as_array().unwrap();
        assert!(all[0]["content"] == "RULES" && all.len() > 9 && all[2]["role"] == "assistant" && all.last().unwrap()["content"].as_str().unwrap().ends_with("save it"));
        // Whoever wants it to think gets that, but not for minutes.
        let b = steps(Company::Other, "high", Shape::default());
        assert!(b["chat_template_kwargs"]["enable_thinking"] == true && b["reasoning_budget_tokens"] == 2_000 && b["max_tokens"] == 2_700 && b["reasoning_effort"] == "high");
        let b = steps(Company::Ollama, "", Shape::default());
        assert!(form(&b["format"]) && b["think"] == false && b["options"]["num_predict"] == 700 && b["options"]["num_ctx"] == 14_336);
        let b = steps(Company::LmStudio, "", Shape::default());
        assert!(form(&b["response_format"]["json_schema"]["schema"]) && b["reasoning_effort"] == "none" && b["max_tokens"] == 700);
        let b = steps(Company::Other, "", Shape { loose: true, ..Default::default() });
        assert!(b.get("response_format").is_none() && b["max_tokens"] == 700);
        let b = steps(Company::Other, "", Shape { bare: true, ..Default::default() });
        assert_eq!(b.as_object().unwrap().len(), 3);
        // A large one on this PC, and the helper that reads a page, need not think either.
        let quiet = |address: &str| ask(&Mind { address: address.into(), ..Mind::new(Company::Other).with("big-70b") }, Shape::default(), false).2["chat_template_kwargs"]["enable_thinking"] == false;
        assert!(quiet("http://127.0.0.1:9") && !quiet("https://ai.example.com/v1"));
        // First without the form, and then with nothing but what is needed.
        let mind = Mind { address: "http://127.0.0.1:9".into(), ..Mind::new(Company::Other).with("tiny-4b") };
        let t = Trouble::new(Company::Other, Kind::Field, "failed to parse grammar");
        let loose = simpler(&Shape::default(), &mind, &t).unwrap();
        assert!(loose.loose && !loose.bare && simpler(&loose, &mind, &t).unwrap().bare);
    }

    #[test]
    fn asks_every_company_in_its_own_way() {
        for c in Company::ALL {
            let mut mind = Mind::new(c);
            if mind.model.is_empty() {
                mind = mind.with("some-model");
            }
            let (path, headers, body) = ask(&mind, Shape::default(), false);
            let text = body.to_string();
            assert_eq!(headers.iter().filter(|(_, v)| v.contains("KEY")).count(), 1, "{c:?}");
            assert!(!text.contains("KEY") && !path.contains("KEY"), "{c:?}");
            assert!(text.contains("RULES") && text.contains("BBBB") && body["stream"] == true && body["model"] == mind.model.as_str(), "{c:?}: {text}");
            // The big companies refuse this, or say that it makes their models worse.
            assert!(matches!(c, Company::Ollama | Company::LmStudio) || !text.contains("temperature"), "{c:?}");
            // At home there is room for one picture only.
            assert_eq!(text.contains("AAAA"), !matches!(c, Company::Here | Company::Ollama | Company::LmStudio | Company::Other | Company::Groq), "{c:?}");
            // Without anything that a server may not know.
            let bare = ask(&mind, Shape { bare: true, ..Default::default() }, false).2;
            let most = ["model", "messages", "input", "stream", "store", "max_tokens", "max_output_tokens", "system", "system_instruction", "generation_config", "keep_alive", "truncate", "shift", "options"];
            assert!(bare.as_object().unwrap().keys().all(|k| most.contains(&k.as_str())), "{c:?}: {bare}");
        }
    }

    /// With a plan, OpenAI refuses the whole question because of one of these.
    #[test]
    fn asks_nothing_that_a_plan_does_not_allow() {
        const NEVER: [&str; 17] = [
            "background", "conversation", "max_output_tokens", "max_tool_calls", "metadata", "moderation", "multi_agent", "prompt", "prompt_cache_retention", "safety_identifier", "temperature",
            "top_logprobs", "top_p", "truncation", "user", "previous_response_id", "service_tier",
        ];
        for model in ["gpt-6.2-sol", "gpt-6-luna", "gpt-5.4", "some-new-one"] {
            for shape in [Shape::default(), Shape { bare: true, ..Default::default() }, Shape { whole: true, ..Default::default() }, Shape { effort: Some("high".into()), ..Default::default() }] {
                for search in [false, true] {
                    let (path, headers, body) = ask(&Mind::new(Company::Plan).with(model), shape.clone(), search);
                    assert!(body["stream"] == true && body["store"] == false && body["input"].is_array(), "{body}");
                    assert!(NEVER.iter().all(|n| body.get(n).is_none()), "{body}");
                    assert!(body["input"].as_array().unwrap().iter().all(|i| i["role"] != "system"), "{body}");
                    let tools: Vec<&Value> = body["tools"].as_array().into_iter().flatten().map(|t| &t["type"]).collect();
                    assert_eq!(tools, if search { vec!["web_search"] } else { vec![] });
                    assert!(path == "/responses" && headers.contains(&("authorization", "Bearer KEY".into())));
                }
            }
        }
        // It is never asked for an answer in one piece, which would be refused.
        let why = Trouble::new(Company::Plan, Kind::Field, "Your organization must be verified to stream this model.");
        assert!(!simpler(&Shape::default(), &Mind::new(Company::Plan), &why).unwrap().whole);
    }

    #[test]
    fn asks_for_the_right_effort() {
        let with = |c, model: &str, effort: &str| {
            let mut mind = Mind::new(c).with(model);
            mind.effort = effort.into();
            ask(&mind, Shape::default(), false).2
        };
        let b = with(Company::Claude, "claude-haiku-5-5", "");
        assert_eq!((&b["output_config"]["effort"], &b["thinking"]["type"]), (&json!("low"), &json!("disabled")));
        let b = with(Company::Claude, "claude-opus-5-6", "high");
        assert_eq!((&b["output_config"]["effort"], &b["thinking"], &b["max_tokens"]), (&json!("high"), &Value::Null, &json!(32_000)));
        assert_eq!(with(Company::Claude, "claude-sonnet-5-6", "")["thinking"], Value::Null);
        assert_eq!(with(Company::Claude, "claude-haiku-4-5", "")["output_config"], Value::Null);
        assert_eq!(with(Company::OpenAi, "gpt-6-sol", "")["reasoning"]["effort"], "none");
        assert_eq!(with(Company::OpenAi, "gpt-4.1", "")["reasoning"], Value::Null);
        assert_eq!(with(Company::Gemini, "gemini-helium", "")["generation_config"]["thinking_level"], "minimal");
        assert_eq!(with(Company::Grok, "grok-4.3", "")["include"], Value::Null);
        assert_eq!(with(Company::Grok, "grok-4.7", "")["include"][0], "reasoning.encrypted_content");
        assert_eq!(with(Company::DeepSeek, "deepseek-flash", "")["thinking"]["type"], "disabled");
        assert_eq!(with(Company::DeepSeek, "deepseek-flash", "max")["reasoning_effort"], "max");
        assert_eq!(with(Company::Ollama, "qwen3.5:4b", "")["think"], false);
        assert_eq!(with(Company::Ollama, "gpt-oss:20b", "high")["think"], "high");
        assert_eq!(with(Company::Other, "x", "")["reasoning_effort"], Value::Null);
        // The company's own list counts more than what is known here.
        let own = Mind { efforts: Some(vec!["low".into()]), ..Mind::new(Company::OpenAi) };
        assert_eq!(ask(&own, Shape::default(), false).2["reasoning"]["effort"], "low");
        assert_eq!(ask(&Mind { efforts: Some(vec![]), ..own }, Shape::default(), false).2["reasoning"], Value::Null);
    }

    #[test]
    fn asks_more_simply_after_a_refusal() {
        let mind = Mind::new(Company::OpenAi).with("gpt-6-sol");
        let why = |detail: &str| Trouble::new(Company::OpenAi, Kind::Field, detail);
        let now = Shape::default();
        let next = simpler(&now, &mind, &why("Unsupported value: 'none' is not supported with this model. Supported values are: 'low', 'medium', and 'high'. (reasoning.effort)")).unwrap();
        assert_eq!(next.effort.as_deref(), Some("low"));
        let next = simpler(&next, &mind, &why("Unrecognized parameter: reasoning.effort")).unwrap();
        assert_eq!(next.effort.as_deref(), Some(""));
        assert_eq!(ask(&mind, next.clone(), false).2["reasoning"], Value::Null);
        let last = simpler(&next, &mind, &why("Unknown parameter: prompt_cache_key")).unwrap();
        assert!(last.bare);
        assert_eq!(simpler(&last, &mind, &why("Something else")), None);
        assert!(simpler(&now, &mind, &why("Your organization must be verified to stream this model.")).unwrap().whole);
        assert_eq!(simpler(&now, &mind, &Trouble::new(Company::OpenAi, Kind::Busy, "effort")), None);
        assert_eq!(nearest("supported values are: 'minimal', 'high'", "medium"), "high");
        assert_eq!(nearest("must be one of low, xhigh", "none"), "low");
        assert_eq!(nearest("this model has no effort setting", "low"), "");
    }

    /// Everything that is heard if it arrives in pieces of this size.
    fn hear(c: Company, search: bool, stream: &str, size: usize) -> Vec<Sign> {
        let mut r = Reader::new(c, search);
        let mut all = Vec::new();
        let signs: Vec<Sign> = stream.as_bytes().chunks(size).flat_map(|b| r.feed(b)).collect();
        for sign in signs.into_iter().chain(r.end()) {
            match (all.last_mut(), sign) {
                (Some(Sign::Text(a)), Sign::Text(b)) => *a += &b,
                (_, sign) => all.push(sign),
            }
        }
        all
    }

    fn check(c: Company, search: bool, stream: &str, signs: &[Sign]) {
        for size in [1, 2, 3, 7, 64, 100_000] {
            assert_eq!(hear(c, search, stream, size), signs, "{c:?} in pieces of {size}");
            assert_eq!(hear(c, search, &stream.replace('\n', "\r\n"), size), signs, "{c:?} in pieces of {size}, with other ends of lines");
        }
    }

    fn text(t: &str) -> Sign {
        Sign::Text(t.into())
    }

    const END: Sign = Sign::End { cut: false };

    #[test]
    fn reads_claude() {
        check(Company::Claude, false, "event: message_start\ndata: {\"type\":\"message_start\",\"message\":{\"stop_reason\":null}}\n\nevent: ping\ndata: {\"type\": \"ping\"}\n\n\
            data: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"thinking\",\"thinking\":\"\"}}\n\ndata: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"thinking_delta\",\"thinking\":\"hm\"}}\n\n\
            data: {\"type\":\"content_block_start\",\"index\":1,\"content_block\":{\"type\":\"text\",\"text\":\"\"}}\n\ndata: {\"type\":\"content_block_delta\",\"index\":1,\"delta\":{\"type\":\"text_delta\",\"text\":\"Größe 日\"}}\n\n\
            data: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"end_turn\"}}\n\nevent: message_stop\ndata: {\"type\":\"message_stop\"}\n\n", &[text("Größe 日"), END]);
        // It says that it is going to search, and then what it has found.
        let found = Source { title: "BBC".into(), url: "https://bbc.com/a".into() };
        check(Company::Claude, true, "data: {\"type\":\"content_block_delta\",\"delta\":{\"type\":\"text_delta\",\"text\":\"I'll look.\"}}\n\ndata: {\"type\":\"content_block_start\",\"content_block\":{\"type\":\"server_tool_use\"}}\n\n\
            data: {\"type\":\"content_block_start\",\"content_block\":{\"type\":\"web_search_tool_result\",\"content\":[]}}\n\ndata: {\"type\":\"content_block_delta\",\"delta\":{\"type\":\"text_delta\",\"text\":\"Spain won.\"}}\n\n\
            data: {\"type\":\"content_block_delta\",\"delta\":{\"type\":\"citations_delta\",\"citation\":{\"url\":\"https://bbc.com/a\",\"title\":\"BBC\"}}}\n\ndata: {\"type\":\"content_block_start\",\"content_block\":{\"type\":\"text\"}}\n\n\
            data: {\"type\":\"content_block_delta\",\"delta\":{\"type\":\"text_delta\",\"text\":\"Twice.\"}}\n\ndata: {\"type\":\"message_stop\"}\n\n", &[text("Spain won."), Sign::Source(found), text(" Twice."), END]);
        let paused = hear(Company::Claude, true, "data: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"pause_turn\"}}\n\ndata: {\"type\":\"message_stop\"}\n\n", 9);
        assert!(matches!(&paused[..], [Sign::Wrong(t)] if t.may_pass()));
        let blocked = "data: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"refusal\"}}\n\ndata: {\"type\":\"message_stop\"}\n\n";
        check(Company::Claude, false, blocked, &[Sign::Wrong(Trouble::new(Company::Claude, Kind::Blocked, ""))]);
    }

    #[test]
    fn reads_chatgpt_and_grok() {
        let raw = Sign::Raw(vec![json!({"role": "assistant", "content": "{}", "phase": "final_answer"})]);
        check(Company::OpenAi, false, "data: {\"type\":\"response.output_item.added\",\"item\":{\"type\":\"message\",\"phase\":\"commentary\"}}\n\ndata: {\"type\":\"response.output_text.delta\",\"delta\":\"First I look.\"}\n\n\
            data: {\"type\":\"response.output_item.added\",\"item\":{\"type\":\"message\",\"phase\":\"final_answer\"}}\n\ndata: {\"type\":\"response.output_text.delta\",\"delta\":\"{}\"}\n\n\
            data: {\"type\":\"response.completed\",\"response\":{\"status\":\"completed\",\"output\":[]}}\n\n", &[text("{}"), raw, END]);
        check(Company::OpenAi, false, "data: {\"type\":\"response.output_text.delta\",\"delta\":\"a\"}\n\ndata: {\"type\":\"response.incomplete\",\"response\":{\"status\":\"incomplete\",\"incomplete_details\":{\"reason\":\"max_output_tokens\"}}}\n\n", &[text("a"), Sign::End { cut: true }]);
        let two = "data: {\"type\":\"response.output_item.added\",\"item\":{\"type\":\"message\"}}\n\ndata: {\"type\":\"response.output_text.delta\",\"delta\":\"{}\"}\n\n".repeat(2);
        check(Company::OpenAi, false, &format!("{two}data: {{\"type\":\"response.completed\",\"response\":{{\"status\":\"completed\",\"output\":[]}}}}\n\n"), &[text("{}\n{}"), END]);
        // The company did not allow this account to get an answer in pieces.
        let whole = "{\n\"id\":\"r\",\"error\":null,\"status\":\"completed\",\"output\":[{\"type\":\"reasoning\"},{\"type\":\"message\",\"content\":[{\"type\":\"output_text\",\"text\":\"{}\",\"annotations\":[]}]}]}\n";
        check(Company::OpenAi, false, whole, &[text("{}"), END]);
        let output = json!([{"type": "reasoning", "encrypted_content": "xyz"}, {"type": "message", "role": "assistant", "content": [{"type": "output_text", "text": "{}"}]}]);
        let done = json!({"type": "response.completed", "response": {"status": "completed", "output": output}});
        check(Company::Grok, false, &format!("data: {{\"type\":\"response.output_text.delta\",\"delta\":\"{{}}\"}}\n\ndata: {done}\n\n"), &[text("{}"), Sign::Raw(output.as_array().unwrap().clone()), END]);
        // With a plan, the limit can be reached in the middle of an answer.
        let limit = hear(Company::Plan, false, "data: {\"type\":\"response.output_text.delta\",\"delta\":\"a\"}\n\ndata: {\"type\":\"response.failed\",\"response\":{\"status\":\"failed\",\"error\":{\"code\":\"subscription_sharing_usage_limit_exceeded\",\"message\":\"x\"}}}\n\n", 9);
        assert!(matches!(&limit[..], [Sign::Text(_), Sign::Wrong(t)] if t.kind == Kind::Limit), "{limit:?}");
        let Sign::Wrong(t) = &hear(Company::Grok, false, "data: {\"type\":\"error\",\"code\":503,\"message\":\"overloaded\"}\n\n", 9)[0] else { panic!() };
        assert_eq!(t.kind, Kind::Busy);
    }

    #[test]
    fn reads_gemini() {
        let start = "event: step.start\ndata: {\"event_type\":\"step.start\",\"index\":0,\"step\":{\"type\":\"thought\"}}\n\ndata: {\"event_type\":\"step.delta\",\"index\":0,\"delta\":{\"type\":\"thought_signature\",\"signature\":\"abc\"}}\n\n\
            data: {\"event_type\":\"step.start\",\"index\":1,\"step\":{\"type\":\"model_output\",\"content\":[{\"type\":\"text\",\"text\":\"{\\\"done\\\"\"}]}}\n\ndata: {\"event_type\":\"step.delta\",\"index\":1,\"delta\":{\"type\":\"text\",\"text\":\":true}\"}}\n\n";
        let raw = Sign::Raw(vec![json!({"type": "thought", "signature": "abc"}), json!({"type": "model_output", "content": [{"type": "text", "text": "{\"done\":true}"}]})]);
        check(Company::Gemini, false, &format!("{start}data: {{\"event_type\":\"interaction.completed\",\"interaction\":{{\"status\":\"completed\"}}}}\n\ndata: [DONE]\n\n"), &[text("{\"done\":true}"), raw, END]);
        // It thought that the lines were a program. They are asked for in another way then.
        let wrong = hear(Company::Gemini, false, "data: {\"event_type\":\"error\",\"error\":{\"code\":\"malformed_function_call\",\"message\":\"x\"}}\n\n", 5);
        let Sign::Wrong(t) = &wrong[0] else { panic!() };
        // If it is stopped, its thoughts still go back with the lines that count.
        let mut r = Reader::new(Company::Gemini, false);
        r.feed(start.as_bytes());
        assert_eq!(r.so_far("x"), [json!({"type": "thought", "signature": "abc"}), json!({"type": "model_output", "content": [{"type": "text", "text": "x"}]})]);
        assert_eq!(Reader::new(Company::Gemini, false).so_far("x"), Vec::<Value>::new());
        let mind = Mind::new(Company::Gemini);
        let next = simpler(&Shape::default(), &mind, t).unwrap();
        let body = ask(&mind, next, false).2;
        assert!(body["response_format"]["schema"]["properties"]["lines"]["items"]["properties"]["action"].is_object());
    }

    #[test]
    fn keeps_only_whole_lines() {
        assert_eq!((complete("{\"a\":1}\n{\"b\"", false).as_str(), complete("{\"a\":1}", false).as_str()), ("{\"a\":1}", ""));
        let framed = r#"{"lines":[{"text":"a } \" ]"},{"line":[[1,2]],"rect":[1]},{"tex"#;
        assert_eq!(complete(framed, true), r#"{"lines":[{"text":"a } \" ]"},{"line":[[1,2]],"rect":[1]}]}"#);
        assert_eq!(complete("{\"lines\":[{\"a\"", true), "");
        assert_eq!(complete(r#"{"lines":[{"a":1}]}"#, true), r#"{"lines":[{"a":1}]}"#);
    }

    #[test]
    fn reads_the_others() {
        let part = |content: &str, end: &str| format!("data: {{\"choices\":[{{\"delta\":{{\"content\":{content}}},\"finish_reason\":{end}}}]}}\n\n");
        let done = "data: [DONE]\n\n";
        for c in [Company::OpenRouter, Company::DeepSeek, Company::Groq, Company::LmStudio, Company::Other] {
            let all = [": wait\n\n", &part("null", "null"), &part("\"a 日\"", "null"), "data: {\"choices\":[]}\n\n", &part("\"b\"", "\"stop\""), done].concat();
            check(c, false, &all, &[text("a 日b"), END]);
            // Some close the connection without a word.
            check(c, false, &part("\"a\"", "\"length\""), &[text("a"), Sign::End { cut: true }]);
            assert!(matches!(&hear(c, false, &part("\"a\"", "null"), 4)[1], Sign::Wrong(t) if t.kind == Kind::Broken));
        }
        let list = "[{\"type\":\"thinking\",\"thinking\":[]},{\"type\":\"text\",\"text\":\"ok\"}]";
        check(Company::Mistral, false, &[&part(list, "\"stop\""), done].concat(), &[text("ok"), END]);
        // Thoughts inside the answer, as small models write them.
        let thinks = [&part("\"<thi\"", "null"), &part("\"nk>\\n{no}\"", "null"), &part("\"</think>\\n\\n{y\"", "null"), &part("\"es}\"", "\"stop\"")].map(String::as_str).concat();
        check(Company::Other, false, &thinks, &[text("{yes}"), END]);
        check(Company::Ollama, false, "{\"message\":{\"content\":\"\",\"thinking\":\"hm\"},\"done\":false}\n{\"message\":{\"content\":\"a\"},\"done\":false}\n{\"message\":{\"content\":\"\"},\"done\":true,\"done_reason\":\"stop\"}\n", &[text("a"), END]);
        assert!(matches!(&hear(Company::Ollama, false, "{\"error\":\"model requires more system memory (9 GiB) than is available\"}\n", 6)[0], Sign::Wrong(t) if t.kind == Kind::Memory));
        // A model that has got stuck writes nothing but empty lines.
        assert!(matches!(&hear(Company::Other, false, &part("\"  \\n\"", "null").repeat(1_100), 999).last(), Some(Sign::Wrong(t)) if t.detail.contains("stuck")));
    }
}
