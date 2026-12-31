//! What goes wrong between Autumn and an AI company, and how to say it.
use crate::company::Company;
use crate::keys;
use crate::net::Fault;
use serde_json::Value;
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Nobody has been chosen to think.
    Nobody,
    NoKey,
    /// There is a key, but the company does not take it.
    Key,
    /// There is nothing to pay with, or the user's own limit is reached.
    Credit,
    Limit,
    /// The plan allows less than a single question needs.
    Plan,
    /// Too many questions. It works again after a while.
    Slow,
    Busy,
    /// The model is unknown, or not for this key.
    Model,
    /// There is a server, but nothing that can think.
    Address,
    /// It is for accounts only that let it keep what it hears for some days.
    Keeps,
    /// It cannot see pictures.
    Blind,
    Region,
    Denied,
    /// The company does not want to answer this.
    Blocked,
    /// Too much text for this model.
    Long,
    /// No internet, or the program with the models does not run.
    Away,
    /// The answer stopped in the middle, or never came.
    Broken,
    /// The PC has too little memory for this model.
    Memory,
    /// There is no room on the disk for it.
    Disk,
    /// The server does not know something that belongs to the question.
    Field,
    /// `detail` says it all, in a sentence for the user.
    Told,
    Other,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Trouble {
    pub company: Company,
    pub kind: Kind,
    /// In the words of the company, without anything secret.
    pub detail: String,
    /// The company wants to be asked again after this time.
    pub wait: Option<Duration>,
}

impl std::error::Error for Trouble {}

/// Everything there is to know, for the history.
impl std::fmt::Display for Trouble {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.words())?;
        let detail = self.detail.trim();
        if detail.is_empty() || self.say().contains(detail) { Ok(()) } else { write!(f, "\n\u{201C}{detail}\u{201D}") }
    }
}

impl Trouble {
    pub fn new(company: Company, kind: Kind, detail: impl Into<String>) -> Self {
        Self { company, kind, detail: detail.into(), wait: None }
    }

    /// The connection itself has failed.
    pub fn from_fault(company: Company, fault: Fault) -> Self {
        Self::new(company, if fault.is_absent() { Kind::Away } else { Kind::Broken }, fault.to_string())
    }

    /// Any error of a request.
    pub fn from_error(company: Company, e: anyhow::Error) -> Self {
        match e.downcast::<Self>() {
            Ok(t) => t,
            Err(e) => match e.downcast_ref::<Fault>() {
                Some(&fault) => Self::from_fault(company, fault),
                None => Self::new(company, Kind::Other, format!("{e:#}")),
            },
        }
    }

    fn words(&self) -> String {
        [self.say().as_str(), self.more()].join(" ").trim_end().to_string()
    }

    /// For the eyes. What the company has written is often long, and only
    /// helps if it says something that is not clear yet.
    pub fn show(&self) -> String {
        match self.kind {
            Kind::Limit | Kind::Plan | Kind::Keeps | Kind::Region | Kind::Denied | Kind::Blocked | Kind::Field | Kind::Told | Kind::Other => self.to_string(),
            _ => self.words(),
        }
    }

    /// One sentence for the ears.
    pub fn say(&self) -> String {
        let c = self.company;
        let name = match c {
            Company::Other => "your server",
            Company::Here => "the model on your PC",
            _ => c.name(),
        };
        let firm = if c.firm().is_empty() { name } else { c.firm() };
        let words = match self.kind {
            Kind::Nobody => "I need an AI to think with. Please pick one in my settings.".into(),
            Kind::NoKey if c.signs_in() => "I need you to sign in with ChatGPT in my settings.".into(),
            Kind::Key if c.signs_in() => "ChatGPT has signed you out. Please sign in again in my settings.".into(),
            Kind::Limit if c.signs_in() => "The limit of your ChatGPT plan is reached.".into(),
            Kind::Plan if c.signs_in() => "Your ChatGPT account does not allow this. It needs Plus or Pro.".into(),
            Kind::NoKey => format!("I need a key for {name}. Please add it in my settings."),
            Kind::Key => format!("{name} does not accept the key. Please check it in my settings."),
            Kind::Credit => format!("There is no credit left at {firm}."),
            Kind::Limit => format!("Your spending limit at {firm} is reached."),
            Kind::Plan => format!("Your plan at {firm} is too small for me."),
            // With a free key, one long sentence can use up a minute, and some use up the day.
            Kind::Slow if c == Company::Gemini => "Gemini allows no more questions for now. Please try again in a minute. With a free key, it can last until tomorrow.".into(),
            Kind::Slow => format!("{name} says that was too much for now. Please try again in a minute."),
            Kind::Busy => format!("{name} is too busy right now. Please try again in a moment."),
            Kind::Model if self.detail.contains("newer version") => format!("This model needs a newer version of {name}."),
            Kind::Model if ["load", "incompatible"].iter().any(|w| self.detail.contains(w)) => format!("{name} cannot load this model. Please pick another one in my settings."),
            Kind::Model if c.is_local() => format!("{name} does not have this model. Please pick another one in my settings."),
            Kind::Model => format!("{name} does not give me this model. Please pick another one in my settings."),
            Kind::Address => "There is no AI at this address. Please check it in my settings.".into(),
            Kind::Keeps => "Your account does not allow this model. Please pick another one in my settings.".into(),
            Kind::Blind => "This model cannot see pictures.".into(),
            Kind::Region => format!("{name} does not work in this country."),
            Kind::Denied => format!("{name} does not let me in."),
            Kind::Blocked => format!("{name} did not want to do that."),
            Kind::Long => "That was too much text at once for this model.".into(),
            Kind::Away if c == Company::Here => "The program that runs models is missing on this PC.".into(),
            Kind::Away if c.is_local() => format!("{name} is not running. Please start it."),
            Kind::Away if c == Company::Other => "Your server does not answer. Please start it, or check its address in my settings.".into(),
            Kind::Away => format!("I can't reach {name}. Please check the internet."),
            Kind::Broken => format!("{name} did not finish the answer. Please try again."),
            Kind::Memory => "This model is too big for this PC. Please pick a smaller one in my settings.".into(),
            Kind::Disk => "There is not enough room on the disk for this model.".into(),
            Kind::Field => format!("{name} did not understand me."),
            Kind::Told => self.detail.clone(),
            Kind::Other => format!("Something went wrong at {name}. Please try again."),
        };
        let mut rest = words.chars();
        rest.next().map_or(String::new(), |first| first.to_uppercase().chain(rest).collect())
    }

    /// The same for somebody who is looking at the settings.
    pub fn in_settings(&self) -> String {
        self.show().replace(" in my settings", "")
    }

    /// What may help.
    fn more(&self) -> &'static str {
        match (self.kind, self.company) {
            (Kind::Credit, Company::OpenAi) => "Sign in with your ChatGPT plan instead, or add credit at platform.openai.com, under Billing.",
            (Kind::Credit, Company::Claude) => "Add credit at platform.claude.com, under Billing. Max, Ultra and Team plans include some that you can claim on claude.ai.",
            (Kind::Credit, Company::Grok) => "A Grok subscription does not pay for this. Add credit at console.x.ai.",
            (Kind::Key, Company::Gemini) => "A new key needs about a minute until it works.",
            (Kind::Key, _) if self.detail.contains("workspace-id") => "This key belongs to the whole organization. Please make one for a single workspace.",
            (Kind::Slow, Company::Gemini) => "A free key has a small limit for each minute and each day, and cannot search the web.",
            (Kind::Slow, Company::Claude) => "New accounts begin with small limits.",
            (Kind::Slow, Company::Mistral) => "Without pay-as-you-go, the limit for most models is zero.",
            (Kind::Limit, Company::Plan) => "ChatGPT shows how much is left under Usage. You can also use a key, or another AI.",
            (Kind::Denied, Company::Plan) => "Signing in again may help. You can also use a key, or another AI.",
            (Kind::Plan, Company::Plan) => "You can also use a key, or another AI.",
            (Kind::Plan, _) => "The free plan allows less text in a minute than one question needs.",
            (Kind::Keeps, _) => "It is only for accounts that let Anthropic keep the questions for 30 days.",
            (Kind::Away, Company::Here) => "It is called llama-server and is a part of llama.cpp, which is free.",
            (Kind::Away, Company::LmStudio) => "In LM Studio, the server is switched on under Developer.",
            (Kind::Long, Company::LmStudio | Company::Other) => "It needs a context length of about 20,000.",
            (Kind::Denied, Company::Claude) if self.detail.contains("not allowed") => "In some countries, Claude is not available.",
            _ => "",
        }
    }

    /// The user can change something about it in the settings.
    pub fn is_for_settings(&self) -> bool {
        let own = self.company.may_move() && matches!(self.kind, Kind::Away | Kind::Other | Kind::Field);
        own || matches!(self.kind, Kind::Nobody | Kind::NoKey | Kind::Key | Kind::Credit | Kind::Limit | Kind::Plan | Kind::Model | Kind::Address | Kind::Keeps | Kind::Blind | Kind::Region | Kind::Denied | Kind::Long | Kind::Memory | Kind::Told)
            || (self.company == Company::Here && self.kind == Kind::Away)
    }

    /// The same question may work if it is asked again.
    pub fn may_pass(&self) -> bool {
        matches!(self.kind, Kind::Slow | Kind::Busy | Kind::Broken)
    }
}

/// Read an answer that is an error. `body` can be anything.
pub fn read(company: Company, status: u16, body: &[u8], key: &str) -> Trouble {
    let text = String::from_utf8_lossy(body);
    let text = text.trim().trim_start_matches('\u{FEFF}');
    // Some send errors in the form of a stream.
    let data = text.lines().find_map(|l| l.strip_prefix("data:")).filter(|_| text.starts_with("event:") || text.starts_with("data:")).unwrap_or(text);
    let v = serde_json::from_str(data).unwrap_or_else(|_| {
        // A web page says nothing that a person could use.
        Value::String(if text.starts_with('<') { String::new() } else { text.to_string() })
    });
    judge(company, status, &v, key)
}

/// The same for an error that has been read already.
pub fn judge(company: Company, status: u16, v: &Value, key: &str) -> Trouble {
    let v = v.get(0).unwrap_or(v);
    let e = [&v["error"], &v["response"]["error"], &v["detail"]].into_iter().find(|e| e.is_object()).unwrap_or(v);
    let places = [&e["message"], &v["error"], &v["message"], &e["msg"], &v["detail"], &v["detail"][0]["msg"], v];
    let message = places.into_iter().filter_map(Value::as_str).map(str::trim).find(|m| !m.is_empty()).unwrap_or_default();
    let word = |v: &Value| v.as_str().map(str::to_string).or_else(|| v.as_i64().map(|n| n.to_string())).unwrap_or_default();
    let mut marks: Vec<String> = [&e["code"], &e["type"], &e["status"], &e["param"], &v["code"], &v["type"], &e["metadata"]["limit_source"], &e["metadata"]["error_type"], &e["details"]["error_code"]].into_iter().map(word).collect();
    marks.extend(e["details"].as_array().into_iter().flatten().map(|d| word(&d["reason"])));
    // Inside a stream, the number stands for what the status would have been.
    let number = [&e["code"], &e["status"], &v["code"]].into_iter().find_map(Value::as_u64).filter(|n| (400..600).contains(n));
    let status = if status < 400 { number.unwrap_or(0) as u16 } else { status };
    // OpenRouter passes on what the company behind it has said.
    if let Some(raw) = e["metadata"]["raw"].as_str().filter(|r| company == Company::OpenRouter && !r.trim().is_empty()) {
        let behind = judge(company, status, &serde_json::from_str(raw).unwrap_or_else(|_| raw.into()), key);
        // What it says about a key or money is not about the user's.
        let own = matches!(behind.kind, Kind::Long | Kind::Blind | Kind::Blocked | Kind::Slow | Kind::Busy | Kind::Field);
        return if own { behind } else { Trouble { kind: Kind::Other, ..behind } };
    }
    let detail: String = keys::scrub(message, key).chars().take(600).collect();
    let words = format!("{} {message}", marks.join(" ")).to_lowercase();
    let kind = match kind(status, &words) {
        // Somebody else lives there, or the path is wrong.
        Kind::Model | Kind::Field if company.may_move() && matches!(status, 404 | 405) && !words.contains("model") => Kind::Address,
        Kind::Key if company == Company::Ollama => Kind::Denied,
        Kind::Key if key.is_empty() && company.may_move() => Kind::NoKey,
        // Another way of asking does not help if it is the model.
        Kind::Field if company == Company::Plan && e["param"] == "model" => Kind::Model,
        k => k,
    };
    let detail = if detail.is_empty() && status > 0 { format!("status {status}") } else { detail };
    let delays = e["details"].as_array().into_iter().flatten().filter_map(|d| d["retryDelay"].as_str());
    let wait = delays.map(|d| format!("retry in {d}")).chain([words]).find_map(|w| delay(&w)).filter(|_| matches!(kind, Kind::Slow | Kind::Busy));
    Trouble { wait, ..Trouble::new(company, kind, detail) }
}

/// How long to wait, if the words tell it: "Please try again in 1m2.5s."
fn delay(words: &str) -> Option<Duration> {
    let start = ["try again in ", "retry in ", "retry after ", "try again after ", "please wait "].iter().filter_map(|m| words.find(m).map(|i| i + m.len())).min()?;
    let (mut all, mut number, mut rest) = (0.0, String::new(), &words[start..]);
    let mut found = false;
    while let Some(c) = rest.chars().next() {
        if c.is_ascii_digit() || c == '.' && !number.is_empty() {
            number.push(c);
        } else if c != ' ' || number.is_empty() {
            let Ok(n) = number.trim_end_matches('.').parse::<f64>() else { break };
            all += n * match () {
                _ if rest.starts_with("ms") || rest.starts_with("milli") => 0.001,
                _ if c == 's' => 1.0,
                _ if c == 'm' => 60.0,
                _ if c == 'h' => 3600.0,
                _ => break,
            };
            (found, number) = (true, String::new());
            rest = rest.trim_start_matches(|c: char| c.is_ascii_alphabetic());
            continue;
        }
        rest = &rest[c.len_utf8()..];
    }
    Duration::try_from_secs_f64(all).ok().filter(|_| found)
}

/// Companies use the same number for different things, so the words come first.
fn kind(status: u16, t: &str) -> Kind {
    let has = |words: &[&str]| words.iter().any(|w| t.contains(w));
    let no = has(&["not support", "unsupported", "no endpoints", "unknown variant", "not enabled", "cannot process", "not a multimodal", "not a vision"]);
    if has(&["data retention"]) {
        Kind::Keeps
    } else if has(&["user_not_eligible"]) {
        Kind::Plan
    } else if has(&["subscription_sharing_invalid_user"]) {
        Kind::Key
    } else if has(&["subscription_sharing_unsupported"]) {
        if has(&["input_image", "image_url"]) { Kind::Blind } else { Kind::Field }
    } else if has(&["subscription_sharing_route", "chatpass_v2_"]) {
        Kind::Denied
    } else if has(&["verified to stream"]) {
        Kind::Field
    } else if has(&["image input", "image_url", "input_image", "images", "multimodal", "vision", "support media", "mmproj"]) && no {
        Kind::Blind
    } else if has(&["in_flight"]) {
        Kind::Slow
    } else if has(&["spend_limit", "spending limit", "api usage limits", "key_limit", "usage_limit_exceeded", "blocked_api_access"]) && !has(&["all available credits"]) {
        Kind::Limit
    } else if status == 402
        || has(&["credit balance", "credit_balance", "openrouter_credits", "insufficient_quota", "insufficient balance", "billing_not_active", "billing_error", "payment_required", "out of credits", "any credits", "available credits", "credits remaining"])
    {
        Kind::Credit
    } else if status == 413 && has(&["per minute", "rate_limit"]) {
        Kind::Plan
    } else if has(&["unsupported_country", "location is not supported", "unsupported countries", "country or region is not supported", "not available in your region", "not available in your country"]) {
        if has(&["this model"]) { Kind::Model } else { Kind::Region }
    } else if status == 413
        || has(&["context_length", "context length", "context size", "context window", "exceed_context", "prompt is too long", "maximum context", "prompt length", "input token count", "3059"])
    {
        Kind::Long
    } else if status == 401
        || has(&["api key not valid", "api_key_invalid", "invalid api key", "invalid_api_key", "incorrect api key", "x-api-key", "api key is invalid", "access_token", "unauthenticated", "reported as leaked", "anthropic-workspace-id", "authentication_error"])
    {
        Kind::Key
    } else if has(&["safety", "moderation", "screening"]) && has(&["temporarily", "unavailable", "timed out", "try again"]) {
        // Whoever looks at the words is not there. That is not a refusal.
        Kind::Busy
    } else if has(&[
        "safety", "prohibited_content", "blocklist", "jailbreak", "recitation", "spii", "content_blocked", "content_filter", "content exists risk", "invalid_prompt", "_policy", "usage guidelines", "flagged",
    ]) {
        Kind::Blocked
    } else if has(&["no space left", "not enough space", "not enough disk space", "disk is full"]) {
        Kind::Disk
    } else if has(&["repeat limit"]) {
        Kind::Broken
    } else if has(&["out of memory", "out-of-memory", "failed to allocate", "insufficient memory", "more system memory", "insufficient system resources", "resource limitations"]) {
        Kind::Memory
    } else if has(&["model_not_found", "invalid_model", "invalid model", "not a valid model", "no running session", "no running model"])
        || (status == 404 && !t.trim().is_empty())
        || (has(&["model"]) && has(&["not exist", "not found", "not have access", "not have permission", "not available in your plan", "not available for your", "is blocked at", "newer version", "unable to load", "failed to load", "error loading"]))
    {
        Kind::Model
    } else if has(&["capacity"]) {
        Kind::Busy
    } else if status == 429 || has(&["rate_limit", "slow_down", "too_many_requests", "quota_exceeded"]) {
        Kind::Slow
    } else if status == 408
        || status >= 500
        || has(&["overloaded", "server_error", "server error", "internal error", "internal_error", "unavailable", "timeout", "timed out", "loading model", "api_error", "is busy", "server busy"])
    {
        Kind::Busy
    } else if status == 403 {
        Kind::Denied
    } else if matches!(status, 400 | 404 | 405 | 409 | 415 | 422) {
        Kind::Field
    } else {
        Kind::Other
    }
}

/// What to say about any error. The whole text can be read.
pub fn in_short(e: &anyhow::Error) -> String {
    if let Some(t) = e.chain().find_map(|c| c.downcast_ref::<Trouble>()) {
        return t.say();
    }
    let text = e.to_string();
    if is_for_people(&text) { text } else { "Sorry, that didn't work.".into() }
}

/// Most other errors are written for whoever thinks.
fn is_for_people(text: &str) -> bool {
    text.ends_with("took too long.") || text.starts_with("I ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speaks_like_a_person() {
        assert_eq!(in_short(&anyhow::anyhow!("I tried it three times, but it didn't work.")), "I tried it three times, but it didn't work.");
        assert_eq!(in_short(&anyhow::anyhow!("there is no window to work in; open or focus one first")), "Sorry, that didn't work.");
        let t = Trouble::new(Company::Gemini, Kind::Slow, "Quota exceeded for metric x");
        assert!(!t.show().contains("metric") && t.show().contains("A free key") && t.to_string().contains("metric x"));
        let say = |c, kind, detail: &str| Trouble::new(c, kind, detail).say();
        assert_eq!(say(Company::Other, Kind::Broken, ""), "Your server did not finish the answer. Please try again.");
        assert_eq!(say(Company::Other, Kind::Other, ""), "Something went wrong at your server. Please try again.");
        assert_eq!(say(Company::Ollama, Kind::Credit, ""), "There is no credit left at Ollama.");
        assert_eq!(say(Company::Ollama, Kind::Model, "unable to load model: this model may be incompatible"), "Ollama cannot load this model. Please pick another one in my settings.");
        assert_eq!(say(Company::Ollama, Kind::Model, "requires a newer version of Ollama"), "This model needs a newer version of Ollama.");
        let told = Trouble::new(Company::Gemini, Kind::Told, "It thought for too long.");
        assert_eq!((told.show(), told.to_string()), ("It thought for too long.".into(), "It thought for too long.".into()));
    }

    #[test]
    fn hears_how_long_to_wait() {
        let wait = |body: &str| read(Company::Groq, 429, body.as_bytes(), "").wait.map(|w| w.as_millis());
        for (words, ms) in [
            ("Rate limit reached for model `x` on tokens per minute (TPM): Limit 8000, Used 7000. Please try again in 7.66s. Visit y", Some(7_660)),
            ("Please try again in 1m2.5s.", Some(62_500)),
            ("Please try again in 320ms.", Some(320)),
            ("Please retry after 5 seconds", Some(5_000)),
            ("Please retry in 2 minutes.", Some(120_000)),
            ("Please try again in a moment", None),
            ("Please try again in 99999999999999999999999999h", None),
            ("Too many requests", None),
        ] {
            assert_eq!(wait(&serde_json::json!({"error": {"message": words}}).to_string()), ms, "{words}");
        }
        assert_eq!(wait(r#"{"error":{"message":"x","details":[{"reason":"y"},{"retryDelay":"7s"}]}}"#), Some(7_000));
    }

    #[test]
    fn knows_the_errors_of_every_company() {
        use Company::*;
        for (c, status, body, kind) in [
            (Claude, 401, r#"{"type":"error","error":{"type":"authentication_error","message":"invalid x-api-key"},"request_id":"r"}"#, Kind::Key),
            (Claude, 400, r#"{"type":"error","error":{"type":"invalid_request_error","message":"Your credit balance is too low to access the Anthropic API."}}"#, Kind::Credit),
            (Claude, 400, r#"{"type":"error","error":{"type":"invalid_request_error","message":"You have reached your specified API usage limits."}}"#, Kind::Limit),
            (Claude, 429, r#"{"type":"error","error":{"type":"rate_limit_error","message":"x","details":{"error_code":"enforced_spend_limit_reached"}}}"#, Kind::Limit),
            (Claude, 429, r#"{"type":"error","error":{"type":"rate_limit_error","message":"This request would exceed your rate limit"}}"#, Kind::Slow),
            (Claude, 404, r#"{"type":"error","error":{"type":"not_found_error","message":"model: sonnet"}}"#, Kind::Model),
            (Claude, 400, r#"{"type":"error","error":{"type":"invalid_request_error","message":"In order to access this model, your organization or workspace must have data retention enabled."}}"#, Kind::Keeps),
            (Claude, 400, r#"{"type":"error","error":{"type":"invalid_request_error","message":"This model does not support the effort parameter."}}"#, Kind::Field),
            (Claude, 400, r#"{"type":"error","error":{"type":"invalid_request_error","message":"prompt is too long: 210000 tokens"}}"#, Kind::Long),
            (Claude, 400, r#"{"type":"error","error":{"type":"invalid_request_error","message":"This API key is not scoped to a workspace, so this request must include the anthropic-workspace-id header"}}"#, Kind::Key),
            (Claude, 529, r#"{"type":"error","error":{"type":"overloaded_error","message":"Overloaded"}}"#, Kind::Busy),
            (Claude, 200, r#"{"type":"error","error":{"type":"overloaded_error","message":"Overloaded"}}"#, Kind::Busy),
            (OpenAi, 429, r#"{"error":{"message":"You have no credits remaining.","type":"insufficient_quota","param":null,"code":"credit_balance_exhausted"}}"#, Kind::Credit),
            (OpenAi, 429, r#"{"error":{"message":"x","type":"insufficient_quota","code":"project_spend_limit_exceeded"}}"#, Kind::Limit),
            (OpenAi, 403, r#"{"error":{"message":"Project `p` does not have access to model `gpt-5.1`","type":"invalid_request_error","code":"model_not_found"}}"#, Kind::Model),
            (OpenAi, 403, r#"{"error":{"code":"unsupported_country_region_territory","message":"Country, region, or territory not supported"}}"#, Kind::Region),
            (OpenAi, 400, r#"{"error":{"message":"Unsupported value: 'none' is not supported with the 'gpt-6.2-sol' model. Supported values are: 'low' and 'high'.","code":"unsupported_value","param":"reasoning.effort"}}"#, Kind::Field),
            (OpenAi, 400, r#"{"error":{"message":"Your organization must be verified to stream this model.","param":"stream","code":"unsupported_value"}}"#, Kind::Field),
            (OpenAi, 200, r#"{"type":"error","sequence_number":2,"error":{"type":"insufficient_quota","code":null,"message":"x"}}"#, Kind::Credit),
            (OpenAi, 200, r#"{"type":"response.failed","response":{"status":"failed","error":{"code":"server_error","message":"failed"}}}"#, Kind::Busy),
            // Before a question is even looked at, there are only words.
            (Plan, 401, r#"{"detail":"Unauthorized"}"#, Kind::Key),
            (Plan, 403, r#"{"detail":"Direct access is not permitted."}"#, Kind::Denied),
            (Plan, 403, r#"{"detail":"Country, region, or territory not supported (unsupported_country)"}"#, Kind::Region),
            (Plan, 503, r#"{"detail":"Direct routing is not enabled"}"#, Kind::Busy),
            (Plan, 403, r#"{"error":{"code":"subscription_sharing_user_not_eligible","message":"x","type":"invalid_request_error","param":null}}"#, Kind::Plan),
            (Plan, 429, r#"{"error":{"code":"subscription_sharing_usage_limit_exceeded","message":"x"}}"#, Kind::Limit),
            (Plan, 503, r#"{"error":{"code":"subscription_sharing_usage_unavailable","message":"x"}}"#, Kind::Busy),
            (Plan, 400, r#"{"error":{"code":"subscription_sharing_unsupported_capability","message":"This is not supported.","param":"text.verbosity"}}"#, Kind::Field),
            (Plan, 400, r#"{"error":{"code":"subscription_sharing_unsupported_capability","message":"This model is not supported.","param":"model"}}"#, Kind::Model),
            (Plan, 400, r#"{"error":{"code":"subscription_sharing_unsupported_capability","message":"x","param":"input[1].content[1].image_url"}}"#, Kind::Blind),
            (Plan, 403, r#"{"error":{"code":"subscription_sharing_route_not_supported","message":"x"}}"#, Kind::Denied),
            (Plan, 401, r#"{"error":{"code":"subscription_sharing_invalid_user","message":"x"}}"#, Kind::Key),
            (Plan, 403, r#"{"error":{"code":"chatpass_v2_scope_not_authorized","message":"x"}}"#, Kind::Denied),
            (Plan, 403, r#"{"error":{"code":"chatpass_v2_invalid_authorization_context","message":"x"}}"#, Kind::Denied),
            (Plan, 503, r#"{"error":{"code":"subscription_sharing_user_unavailable","message":"x"}}"#, Kind::Busy),
            // The same in the middle of an answer.
            (Plan, 200, r#"{"type":"response.failed","response":{"status":"failed","error":{"code":"subscription_sharing_usage_limit_exceeded","message":"x"}}}"#, Kind::Limit),
            (Plan, 200, r#"{"type":"response.failed","response":{"status":"failed","error":{"code":"subscription_sharing_usage_unavailable","message":"x"}}}"#, Kind::Busy),
            (Plan, 200, r#"{"type":"error","code":"subscription_sharing_user_unavailable","message":"x","param":null}"#, Kind::Busy),
            (Gemini, 403, r#"[{"error":{"code":403,"message":"Permission denied on the service.","status":"PERMISSION_DENIED","details":[{"reason":"ACCESS_DENIED"}]}}]"#, Kind::Denied),
            (Gemini, 400, r#"{"error":{"code":400,"message":"API key not valid. Please pass a valid API key.","status":"INVALID_ARGUMENT","details":[{"reason":"API_KEY_INVALID"}]}}"#, Kind::Key),
            (Gemini, 400, "event: error\ndata: {\"error\":{\"message\":\"User location is not supported for the API use.\",\"code\":\"invalid_request\"},\"event_type\":\"error\"}\n\n", Kind::Region),
            (Gemini, 200, r#"{"error":{"message":"Request blocked","code":"safety"},"event_type":"error"}"#, Kind::Blocked),
            (Gemini, 429, r#"{"error":{"message":"You exceeded your current quota, please check your plan and billing details.","code":"too_many_requests"}}"#, Kind::Slow),
            (Gemini, 404, "", Kind::Field),
            (Grok, 403, r#"{"code":"The caller does not have permission to execute the specified operation","error":"Your newly created teams doesn't have any credits yet."}"#, Kind::Credit),
            (Grok, 403, r#"{"code":"x","error":"Your team 1 has either used all available credits or reached its monthly spending limit."}"#, Kind::Credit),
            (Grok, 400, r#"{"code":"Client specified an invalid argument","error":"Incorrect API key provided: xa***kA."}"#, Kind::Key),
            (Grok, 404, r#"{"code":"not-found","error":"The model grok-9 does not exist or your team does not have access to it."}"#, Kind::Model),
            (Grok, 200, r#"{"type":"error","code":503,"message":"Service temporarily unavailable"}"#, Kind::Busy),
            (OpenRouter, 403, r#"{"error":{"code":403,"message":"Key limit exceeded","metadata":{"limit_source":"openrouter_key_limit"}}}"#, Kind::Limit),
            (OpenRouter, 402, r#"{"error":{"code":402,"message":"Insufficient credits","metadata":{"limit_source":"openrouter_credits"}}}"#, Kind::Credit),
            (OpenRouter, 404, r#"{"error":{"code":404,"message":"No endpoints found that support image input"}}"#, Kind::Blind),
            (OpenRouter, 403, r#"{"error":{"code":403,"message":"Content safety screening is temporarily unavailable. Please try again."}}"#, Kind::Busy),
            (OpenRouter, 403, r#"{"error":{"code":403,"message":"Your input was flagged by our safety check"}}"#, Kind::Blocked),
            (Groq, 413, r#"{"error":{"message":"Request too large for model `x` on tokens per minute (TPM): Limit 8000, Requested 8102","code":"rate_limit_exceeded"}}"#, Kind::Plan),
            (DeepSeek, 402, r#"{"error":{"message":"Insufficient Balance","type":"unknown_error","code":"invalid_request_error"}}"#, Kind::Credit),
            (Mistral, 401, r#"{"detail":"Invalid API Key"}"#, Kind::Key),
            (Mistral, 422, r#"{"detail":[{"loc":["body","store"],"msg":"Extra inputs are not permitted"}]}"#, Kind::Field),
            (Mistral, 400, r#"{"object":"error","message":"Invalid model: x","type":"invalid_model","code":"1500"}"#, Kind::Model),
            (Mistral, 429, r#"{"object":"error","message":"Rate limit exceeded","type":"rate_limited","code":"1300"}"#, Kind::Slow),
            (Ollama, 404, r#"{"error":"model 'xyz' not found"}"#, Kind::Model),
            (Ollama, 400, r#"{"error":"\"llama3.2\" does not support thinking"}"#, Kind::Field),
            (Ollama, 400, r#"{"error":"request (21000 tokens) exceeds the available context size (20480 tokens), try increasing it"}"#, Kind::Long),
            (Ollama, 500, r#"{"error":"llama-server reported out-of-memory during startup: x"}"#, Kind::Memory),
            (Ollama, 400, r#"{"error":"model does not support media in tokenized prompts"}"#, Kind::Blind),
            (LmStudio, 500, r#"{"error":{"message":"request exceeds the available context size","type":"internal_error"}}"#, Kind::Long),
            (Other, 404, "No running session found for model 'X'", Kind::Model),
            (Other, 400, r#"{"error":{"message":"Qwen/Qwen3.5-4B is not a multimodal model","type":"BadRequestError","param":null,"code":400}}"#, Kind::Blind),
            (Other, 503, r#"{"error":{"code":503,"message":"Loading model","type":"unavailable_error"}}"#, Kind::Busy),
            (Other, 502, "<html><body>Bad gateway</body></html>", Kind::Busy),
            (Other, 404, "404 page not found", Kind::Address),
            (Other, 404, r#"{"error":{"code":404,"message":"File Not Found","type":"not_found_error"}}"#, Kind::Address),
            (Other, 404, "<html><body>Not Found</body></html>", Kind::Address),
            (Other, 408, "", Kind::Busy),
            (Other, 401, "Unauthorized", Kind::NoKey),
            (Grok, 400, r#"{"code":"x","error":"This model's maximum prompt length is 1000000 but the request contains 1000001 tokens."}"#, Kind::Long),
            (Grok, 403, r#"{"code":"x","error":"Content violates usage guidelines."}"#, Kind::Blocked),
            (Grok, 429, r#"{"code":"x","error":"The model is at capacity and currently cannot serve this request."}"#, Kind::Busy),
            (Grok, 200, r#"{"type":"error","message":"The request could not be completed"}"#, Kind::Other),
            (Groq, 200, r#"{"error":{"message":"Internal server error: the model stopped early"}}"#, Kind::Busy),
            (Groq, 403, r#"{"error":{"message":"Access denied. Your country or region is not supported."}}"#, Kind::Region),
            (Groq, 403, r#"{"error":{"message":"The model `qwen/qwen3.8-27b` is blocked at the project level."}}"#, Kind::Model),
            (Mistral, 403, r#"{"object":"error","message":"The model x is not available in your plan.","type":"forbidden","code":"1000"}"#, Kind::Model),
            (OpenRouter, 403, r#"{"error":{"code":403,"message":"This model is not available in your region."}}"#, Kind::Model),
            (OpenRouter, 408, r#"{"error":{"code":408,"message":"Request timed out"}}"#, Kind::Busy),
            (OpenRouter, 502, r#"{"error":{"code":502,"message":"Provider returned error","metadata":{"raw":"{\"error\":{\"message\":\"prompt is too long: 9 tokens\"}}"}}}"#, Kind::Long),
            (OpenRouter, 400, r#"{"error":{"code":400,"message":"Provider returned error","metadata":{"raw":"{\"error\":{\"message\":\"invalid x-api-key\"}}"}}}"#, Kind::Other),
            (OpenRouter, 429, r#"{"error":{"code":429,"message":"Provider returned error","metadata":{"raw":"x is temporarily rate-limited upstream"}}}"#, Kind::Slow),
            (Ollama, 500, r#"{"error":"unable to load model: this model may be incompatible with your version of Ollama"}"#, Kind::Model),
            (Ollama, 200, r#"{"error":"pull model manifest: 412: The model you are attempting to pull requires a newer version of Ollama."}"#, Kind::Model),
            (Ollama, 200, r#"{"error":"write /models/blobs/x: no space left on device"}"#, Kind::Disk),
            (Ollama, 200, r#"{"error":"prediction aborted, token repeat limit reached"}"#, Kind::Broken),
            (Ollama, 200, r#"{"error":"an error was encountered while running the model"}"#, Kind::Other),
            (Gemini, 400, r#"{"error":{"code":400,"message":"The input token count (1200000) exceeds the maximum number of tokens allowed (1048576).","status":"INVALID_ARGUMENT"}}"#, Kind::Long),
        ] {
            let t = read(c, status, body.as_bytes(), "");
            assert_eq!(t.kind, kind, "{status} {body}: {t}");
        }
    }

    #[test]
    fn says_it_in_plain_words_without_the_key() {
        let t = read(Company::OpenAi, 401, br#"{"error":{"message":"Incorrect API key provided: sk-proj-abcdefgh1234.","code":"invalid_api_key"}}"#, "sk-proj-abcdefgh1234");
        assert!(t.say().starts_with("ChatGPT does not accept the key") && !t.to_string().contains("abcdefgh"), "{t}");
        assert!(in_short(&anyhow::Error::from(t).context("asking")).starts_with("ChatGPT does not accept"));
        assert_eq!(in_short(&anyhow::anyhow!("The search took too long.")), "The search took too long.");
        assert!(in_short(&anyhow::anyhow!("the network drive is not connected")).starts_with("Sorry"));
        let away = Trouble::from_error(Company::Ollama, Fault(12029).into());
        assert_eq!((away.kind, away.say().as_str()), (Kind::Away, "Ollama is not running. Please start it."));
        // Whoever signs in hears nothing of a key that they do not have.
        for kind in [Kind::NoKey, Kind::Key, Kind::Limit, Kind::Plan] {
            let t = Trouble::new(Company::Plan, kind, "");
            assert!(!t.say().contains("key") && t.say().contains("ChatGPT") && t.is_for_settings(), "{t}");
        }
    }
}
