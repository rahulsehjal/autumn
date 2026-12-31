//! The companies and programs whose AI can think for Autumn, and what is known
//! about their models. What a company itself says in its list counts more.
use crate::net::Address;
use anyhow::Result;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Company {
    /// ChatGPT with the plan that the user has there, and without a key. They sign
    /// in with their browser: see chatgpt.rs.
    Plan,
    OpenAi,
    Claude,
    Gemini,
    Grok,
    OpenRouter,
    DeepSeek,
    Mistral,
    Groq,
    /// A model file on this PC that Autumn starts herself. See runner.rs.
    Here,
    Ollama,
    LmStudio,
    /// Any other server that speaks like OpenAI's.
    Other,
}

struct Facts {
    /// Its name in the settings file, and for its key.
    id: &'static str,
    /// What people call it.
    name: &'static str,
    /// Who hears what the user says.
    firm: &'static str,
    address: &'static str,
    /// Where the user gets a key, or the program.
    page: &'static str,
    /// The best models for Autumn, the best one first.
    models: &'static [&'static str],
}

impl Company {
    /// In the order of the settings, with those on top that most people know best.
    pub const ALL: [Self; 13] = [
        Self::Plan, Self::OpenAi, Self::Claude, Self::Gemini, Self::Grok, Self::OpenRouter,
        Self::DeepSeek, Self::Mistral, Self::Groq, Self::Here, Self::Ollama, Self::LmStudio, Self::Other,
    ];

    fn facts(self) -> &'static Facts {
        match self {
            Self::Claude => &Facts {
                id: "claude", name: "Claude", firm: "Anthropic", address: "https://api.anthropic.com/v1",
                page: "https://platform.claude.com/settings/keys",
                models: &["claude-sonnet-5-6", "claude-haiku-5-5", "claude-opus-5-6", "claude-fable-5-2"],
            },
            Self::Plan => &Facts {
                id: "chatgpt", name: "ChatGPT", firm: "OpenAI", address: "https://api.openai.com/v1",
                page: "https://chatgpt.com/settings/usage",
                models: &["gpt-6.2-sol", "gpt-6-sol", "gpt-6.1-terra", "gpt-6-luna", "gpt-5.6-terra"],
            },
            Self::OpenAi => &Facts {
                id: "openai", name: "ChatGPT", firm: "OpenAI", address: "https://api.openai.com/v1",
                page: "https://platform.openai.com/api-keys",
                models: &["gpt-6.2-sol", "gpt-6-sol", "gpt-6.1-terra", "gpt-6-luna", "gpt-5.6-terra"],
            },
            Self::Gemini => &Facts {
                id: "gemini", name: "Gemini", firm: "Google", address: "https://generativelanguage.googleapis.com/v1beta",
                page: "https://aistudio.google.com/apikey",
                models: &["gemini-helium", "gemini-3.5-flash-lite", "gemini-3.6-flash"],
            },
            Self::Grok => &Facts {
                id: "grok", name: "Grok", firm: "xAI", address: "https://api.grok.com/v1",
                page: "https://console.x.ai",
                models: &["grok-4.3", "grok-4.7", "grok-4.6"],
            },
            Self::OpenRouter => &Facts {
                id: "openrouter", name: "OpenRouter", firm: "OpenRouter", address: "https://openrouter.ai/api/v1",
                page: "https://openrouter.ai/settings/keys",
                models: &["anthropic/claude-sonnet-5.6", "x-ai/grok-4.3", "google/gemini-helium", "openai/gpt-6-sol", "anthropic/claude-haiku-5.5"],
            },
            Self::DeepSeek => &Facts {
                id: "deepseek", name: "DeepSeek", firm: "DeepSeek", address: "https://api.deepseek.com",
                page: "https://platform.deepseek.com/api_keys",
                models: &["deepseek-flash"],
            },
            Self::Mistral => &Facts {
                id: "mistral", name: "Mistral", firm: "Mistral", address: "https://api.mistral.ai/v1",
                page: "https://console.mistral.ai/api-keys",
                models: &["mistral-small-latest", "mistral-large-latest", "mistral-5-flash"],
            },
            Self::Groq => &Facts {
                id: "groq", name: "Groq", firm: "Groq", address: "https://api.groq.com/openai/v1",
                page: "https://console.groq.com/keys",
                models: &["qwen/qwen3.8-27b", "openai/gpt-oss-120b", "openai/gpt-oss-20b"],
            },
            Self::Here => &Facts {
                id: "here", name: "This computer", firm: "", address: "",
                page: "https://github.com/ggml-org/llama.cpp/releases",
                models: &[],
            },
            Self::Ollama => &Facts {
                id: "ollama", name: "Ollama", firm: "", address: "http://127.0.0.1:11434",
                page: "https://ollama.com/download",
                models: &["qwen3.5:4b", "nemotron-3.5-bolt:e4b", "gemma4"],
            },
            Self::LmStudio => &Facts {
                id: "lmstudio", name: "LM Studio", firm: "", address: "http://127.0.0.1:1234",
                page: "https://lmstudio.ai/download",
                models: &[],
            },
            Self::Other => &Facts {
                id: "other", name: "Another server", firm: "the server that you have chosen", address: "",
                page: "",
                models: &[],
            },
        }
    }

    pub fn id(self) -> &'static str {
        self.facts().id
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.id() == id)
    }

    pub fn name(self) -> &'static str {
        self.facts().name
    }

    /// Who gets what the user says and what is in the window. Nobody does if
    /// this is empty.
    pub fn firm(self) -> &'static str {
        self.facts().firm
    }

    pub fn address(self) -> &'static str {
        self.facts().address
    }

    /// What people should know before they get a key.
    pub fn hint(self) -> &'static str {
        match self {
            Self::Claude => "Needs API credit. A claude.ai plan does not pay for it.",
            Self::Plan => "For ChatGPT Plus and Pro. Your plan pays for it, and its limits count.",
            Self::OpenAi => "Needs API credit. A ChatGPT plan does not pay for it.",
            Self::Gemini => "A free key has small limits and no web search, and Google may read and use what it gets.",
            Self::Grok => "Needs API credit. A Grok plan does not pay for it.",
            Self::OpenRouter => "One key for the models of nearly all companies.",
            Self::DeepSeek => "Needs some credit.",
            Self::Mistral => "Needs pay-as-you-go.",
            Self::Groq => "The free plan is too small for me.",
            Self::Here => "Free. I start the model myself.",
            Self::Ollama => "Free, and quick with a good graphics card.",
            Self::LmStudio => "Free. Its server is switched on under Developer.",
            Self::Other => "For example llama.cpp, Jan or vLLM.",
        }
    }

    /// Where to get a key, or the program itself.
    pub fn page(self) -> &'static str {
        self.facts().page
    }

    pub fn models(self) -> &'static [&'static str] {
        self.facts().models
    }

    /// It runs on the user's own PC.
    pub fn is_local(self) -> bool {
        matches!(self, Self::Here | Self::Ollama | Self::LmStudio)
    }

    /// The user signs in with their browser instead of typing a key.
    pub fn signs_in(self) -> bool {
        self == Self::Plan
    }

    /// The other way to the same models. Both share one place in the settings.
    pub fn twin(self) -> Option<Self> {
        match self {
            Self::Plan => Some(Self::OpenAi),
            Self::OpenAi => Some(Self::Plan),
            _ => None,
        }
    }

    /// Nothing works without a key, or without signing in.
    pub fn needs_key(self) -> bool {
        !matches!(self, Self::Here | Self::Ollama | Self::LmStudio | Self::Other)
    }

    /// There may be a key. The owner of such a server decides about that, and
    /// whoever signs in has none.
    pub fn may_have_key(self) -> bool {
        self.needs_key() && !self.signs_in() || matches!(self, Self::LmStudio | Self::Other)
    }

    /// The user can say where the server is.
    pub fn may_move(self) -> bool {
        matches!(self, Self::Ollama | Self::LmStudio | Self::Other)
    }

    /// False for models that make pictures, sounds and the like, and for old ones.
    pub fn is_for_talking(self, id: &str) -> bool {
        let id = id.to_lowercase();
        let none = |words: &[&str]| !words.iter().any(|w| id.contains(w));
        match self {
            // The list says already which ones are for talking.
            Self::Plan => !id.is_empty(),
            Self::OpenAi => {
                (id.starts_with("gpt-") || id == "chat-latest" || id.starts_with("ft:gpt-"))
                    && !has_date(&id)
                    && none(&[
                        "image", "audio", "realtime", "live", "transcribe", "translate", "whisper", "tts", "search", "embedding", "moderation", "cyber", "daybreak",
                        "rosalind", "-law", "-healthcare", "oss", "codex", "instruct", "-pro",
                    ])
            }
            Self::Gemini => {
                let moved = ["gemini-2.5-pro", "gemini-2.5-flash", "gemini-3.5-flash", "gemini-3.7-flash"].contains(&id.as_str()) || id.contains("argon");
                id.starts_with("gemini-")
                    && !(id.starts_with("gemini-1") || id.starts_with("gemini-2.0"))
                    && !moved
                    && none(&[
                        "image", "nano-banana", "tts", "live", "transcribe", "translate", "omni", "audio", "embedding", "decision", "robotics", "computer-use", "customtools",
                        "-latest", "2.5-flash-preview", "2.5-flash-lite-preview",
                    ])
            }
            Self::Grok => none(&["multi-agent", "imagine", "image", "video", "embedding"]),
            Self::OpenRouter => none(&[":batch", "openrouter/", "image", "banana", "lyria", "audio", "embedding", "-guard", "safeguard", "-cyber"]),
            Self::DeepSeek => none(&["deepseek-chat", "deepseek-reasoner", "deepseek-coder", "image", "janus", "ocr", "tts", "asr", "embedding", "moderation"]),
            // Only for big customers.
            Self::Groq if id.starts_with("llama-3") => false,
            Self::Groq => none(&["whisper", "orpheus", "prompt-guard", "safeguard", "tts"]),
            Self::Mistral => none(&["embed", "ocr", "moderation", "voxtral", "transcribe", "codestral", "leanstral"]),
            _ => none(&["embed", "whisper", "tts", "rerank"]),
        }
    }

    /// How much a model can be told to think, the least first. Empty if there is
    /// nothing to choose, or if nobody knows.
    pub fn efforts(self, model: &str) -> &'static [&'static str] {
        let id = model.to_lowercase();
        let is = |starts: &[&str]| starts.iter().any(|s| id.starts_with(s));
        const FIVE: &[&str] = &["low", "medium", "high", "xhigh", "max"];
        const SIX: &[&str] = &["none", "low", "medium", "high", "xhigh", "max"];
        const THREE: &[&str] = &["low", "medium", "high"];
        match self {
            Self::Plan => Self::OpenAi.efforts(model),
            Self::Claude if id.contains("haiku-4") => &[],
            Self::Claude if id.contains("opus-4-5") => THREE,
            Self::Claude if id.contains("-4-6") => &["low", "medium", "high", "max"],
            Self::Claude => FIVE,
            Self::OpenAi if is(&["gpt-4", "chat-latest", "ft:"]) => &[],
            Self::OpenAi if is(&["gpt-6.1-terra", "gpt-6-sol", "gpt-6-luna", "gpt-5.6"]) => SIX,
            Self::OpenAi if is(&["gpt-6"]) && (id.contains("astra") || id.contains("sol")) => FIVE,
            Self::OpenAi if is(&["gpt-5.5", "gpt-5.4", "gpt-5.2"]) => &["none", "low", "medium", "high", "xhigh"],
            Self::OpenAi if is(&["gpt-5.1"]) => &["none", "low", "medium", "high"],
            Self::OpenAi => THREE,
            Self::Gemini if is(&["gemma", "gemini-2.5"]) => &[],
            Self::Gemini if is(&["gemini-helium"]) => &["minimal", "low", "medium", "high", "xhigh"],
            Self::Gemini if is(&["gemini-4-neon", "gemini-4-hydrogen"]) => &["low", "medium", "high", "xhigh"],
            Self::Gemini if is(&["gemini-3.6-flash", "gemini-3.5-flash-lite", "gemini-3.1-flash-lite", "gemini-3-flash"]) => &["minimal", "low", "medium", "high"],
            Self::Gemini => THREE,
            Self::Grok if is(&["grok-4.3"]) => &["none", "low", "medium"],
            Self::Grok if is(&["grok-4.2", "grok-4-", "grok-3", "grok-2"]) => &[],
            Self::Grok if is(&["grok-4.5"]) => THREE,
            Self::Grok => &["low", "medium", "high", "xhigh"],
            Self::Groq if id.contains("gpt-oss") => THREE,
            Self::Groq if id.contains("qwen3") => &["none", "low", "medium", "high"],
            Self::DeepSeek => &["none", "low", "high", "max"],
            Self::Mistral if is(&["mistral-small", "mistral-medium"]) => &["none", "high"],
            Self::Mistral if is(&["mistral-large"]) => THREE,
            Self::Mistral if is(&["mistral-5"]) => &["low", "high", "max"],
            // Its list says it for all others.
            Self::OpenRouter if is(&["anthropic/claude-sonnet-5"]) => FIVE,
            Self::OpenRouter if is(&["anthropic/claude-haiku-5", "openai/gpt-6-sol"]) => SIX,
            Self::OpenRouter if is(&["google/gemini-helium"]) => &["minimal", "low", "medium", "high", "xhigh"],
            Self::OpenRouter if is(&["x-ai/grok-4.3"]) => &["none", "low", "medium", "high"],
            // Those that cannot think take no notice.
            Self::Here | Self::Ollama | Self::LmStudio | Self::Other => &["none", "low", "medium", "high"],
            _ => &[],
        }
    }

    /// What to say about a model beside its name.
    pub fn note(self, model: &str) -> &'static str {
        let id = model.to_lowercase();
        let has = |words: &[&str]| words.iter().any(|w| id.contains(w));
        match self {
            Self::Claude if has(&["haiku"]) => "quickest",
            Self::Claude if has(&["sonnet"]) => "quick and clever",
            Self::Claude if has(&["opus"]) => "cleverer, slower",
            Self::Claude if has(&["fable"]) => "cleverest, slowest",
            Self::Plan if has(&["luna"]) => "quickest",
            Self::Plan => Self::OpenAi.note(model),
            Self::OpenAi if has(&["luna"]) => "cheapest",
            Self::OpenAi if has(&["terra"]) => "quick",
            Self::OpenAi if has(&["sol"]) => "quick and clever",
            Self::OpenAi if has(&["astra"]) => "cleverest, slower",
            Self::Gemini if has(&["flash-lite"]) => "quickest",
            Self::Gemini if has(&["helium"]) => "quick and clever",
            Self::Gemini if has(&["neon", "hydrogen", "pro"]) => "cleverer, slower",
            Self::Grok if has(&["grok-4.3", "non-reasoning"]) => "quick",
            Self::Grok if has(&["grok-4.7", "grok-4.6", "grok-4.5"]) => "cleverer, slow",
            _ => "",
        }
    }
}

/// True for a copy of a model as it was on one day, such as "gpt-5.4-2026-03-05".
fn has_date(id: &str) -> bool {
    let digits = |s: &str, n: usize| s.len() == n && s.bytes().all(|b| b.is_ascii_digit());
    let parts: Vec<&str> = id.rsplit('-').take(3).collect();
    matches!(parts[..], [d, m, y] if digits(d, 2) && digits(m, 2) && digits(y, 4)) || matches!(parts.first(), Some(d) if digits(d, 8))
}

/// "xhigh" is not a word for people.
pub fn effort_name(effort: &str) -> &str {
    match effort {
        "none" => "None",
        "minimal" => "Minimal",
        "low" => "Low",
        "medium" => "Medium",
        "high" => "High",
        "on" => "On",
        "xhigh" | "ultra" => "Extra high",
        "max" => "Max",
        other => other,
    }
}

pub const EFFORTS: [&str; 7] = ["none", "minimal", "low", "medium", "high", "xhigh", "max"];

/// The place of an effort in the order from the least to the most.
pub fn rank(effort: &str) -> usize {
    EFFORTS.iter().position(|e| *e == effort).unwrap_or(3)
}

/// Who thinks for Autumn, and how hard.
#[derive(Clone, Debug, PartialEq)]
pub struct Mind {
    pub company: Company,
    pub model: String,
    /// One of `choices`, or empty for the quickest.
    pub effort: String,
    /// Where the server is, if the user has said so.
    pub address: String,
    /// The efforts that the company has listed for this model, if it did.
    pub efforts: Option<Vec<String>>,
    /// It understands pictures.
    pub sees: bool,
}

impl Mind {
    pub fn new(company: Company) -> Self {
        let model = company.models().first().unwrap_or(&"");
        Self { company, effort: String::new(), address: String::new(), efforts: None, sees: true, model: String::new() }.with(model)
    }

    /// The same company with another model, about which nothing is known yet.
    pub fn with(mut self, model: &str) -> Self {
        self.model = model.trim().to_string();
        self.efforts = None;
        self.sees = !(self.company == Company::Groq && self.model.contains("gpt-oss"));
        if !self.choices().contains(&self.effort) {
            self.effort.clear();
        }
        self
    }

    pub fn address(&self) -> Result<Address> {
        // Only the one who starts it knows. See `Api`.
        anyhow::ensure!(self.company != Company::Here, "the model has not been started yet");
        let own = self.company.may_move() && !self.address.trim().is_empty();
        let typed = if own { self.address.trim().trim_end_matches('/').trim_end_matches("/chat/completions") } else { self.company.address() };
        let address = Address::read(typed)?;
        Ok(match self.company {
            // People may add a path that belongs to another way of asking.
            Company::Ollama | Company::LmStudio => address.root(),
            // Nearly all servers of this kind have their paths below "/v1".
            Company::Other if address == address.root() => Address::read(&format!("{address}/v1"))?,
            _ => address,
        })
    }

    /// Ollama passes the words on to its own company for such a model.
    pub fn is_in_the_cloud(&self) -> bool {
        self.model.ends_with("-cloud") || self.model.ends_with(":cloud")
    }

    /// Nothing that is said to this model leaves the PC, as far as Autumn knows.
    pub fn stays_here(&self) -> bool {
        self.company == Company::Here || self.company.may_move() && !self.is_in_the_cloud() && self.address().is_ok_and(|a| a.is_here())
    }

    /// The server that a key is for, if the user can say where that is. A key
    /// for one of them is nothing for the next.
    pub fn place(&self) -> String {
        if !self.company.may_move() {
            return String::new();
        }
        self.address().map_or("nowhere".into(), |a| a.root().to_string())
    }

    /// The efforts to choose from, the least first.
    pub fn choices(&self) -> Vec<String> {
        self.efforts.clone().unwrap_or_else(|| self.company.efforts(&self.model).iter().map(|e| e.to_string()).collect())
    }

    /// The effort to ask for, or None if this model knows no such thing.
    pub fn effort(&self) -> Option<String> {
        if !self.effort.is_empty() {
            return Some(self.effort.clone());
        }
        // Another server may not know the word, so it gets one only if the user wants that.
        self.choices().into_iter().next().filter(|_| self.company != Company::Other)
    }

    /// A model with few parameters. It gets lost in many rules and a long screen,
    /// so it is asked in another way: see small.rs. The small models of the
    /// companies themselves, such as Flash and Haiku, are cleverer than that.
    pub fn small(&self) -> bool {
        let own = matches!(self.company, Company::Claude | Company::Plan | Company::OpenAi | Company::Gemini | Company::Grok | Company::DeepSeek);
        !own && match billions(&self.model) {
            Some(n) => n <= 14.0,
            // Nobody knows, and at home most are small.
            None => !self.is_in_the_cloud() && (self.company.is_local() || self.stays_here()),
        }
    }

    /// What people call the model.
    pub fn title(&self) -> String {
        title(self.company, &self.model)
    }

    /// It can look something up on the web, as a part of the same service.
    pub fn can_search(&self) -> bool {
        match self.company {
            Company::Claude | Company::Plan | Company::OpenAi | Company::Gemini | Company::Grok | Company::OpenRouter | Company::DeepSeek => true,
            Company::Groq => self.model.contains("gpt-oss"),
            Company::Mistral | Company::Here | Company::Ollama | Company::LmStudio | Company::Other => false,
        }
    }
}

/// How many parameters a model has, in billions, if its name tells it: 9 for
/// "Qwen3.5-9B-UD-Q4_K_XL", 4 for "gemma-4-E4B-it", 35 for "Qwen3.5-35B-A3B".
fn billions(model: &str) -> Option<f32> {
    let id = model.to_lowercase();
    let mut sizes = Vec::new();
    for (i, unit) in id.char_indices().filter(|(_, c)| matches!(c, 'b' | 'm')) {
        // "4bit" is something else.
        if id[i + 1..].starts_with(|c: char| c.is_ascii_alphanumeric()) {
            continue;
        }
        let start = id[..i].rfind(|c: char| !c.is_ascii_digit() && c != '.').map_or(0, |n| n + 1);
        let Ok(n) = id[start..i].parse::<f32>() else { continue };
        // Several experts in one model: "8x7b".
        let times = id[..start].strip_suffix('x').and_then(|t| t.rsplit(|c: char| !c.is_ascii_digit()).next()?.parse::<f32>().ok()).unwrap_or(1.0);
        match unit {
            'b' => sizes.push(n * times),
            // "1m" is the length of a conversation.
            _ if n >= 50.0 => sizes.push(n / 1000.0),
            _ => {}
        }
    }
    sizes.into_iter().reduce(f32::max)
}

/// The name of a file without what only experts want to know:
/// "Qwen3.5-9B-UD-Q4_K_XL" is "Qwen3.5 9B".
pub fn plain(file: &str) -> String {
    let known = |p: &str| {
        let p = p.to_lowercase();
        let after = p.trim_start_matches('i').strip_prefix('q');
        after.is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit())) || matches!(p.as_str(), "ud" | "f16" | "bf16" | "fp16" | "f32" | "it" | "instruct" | "chat" | "gguf" | "qat" | "imatrix")
    };
    let parts: Vec<&str> = file.split(['-', ' ']).filter(|p| !p.is_empty()).collect();
    let end = parts.iter().skip(1).position(|p| known(p)).map_or(parts.len(), |i| i + 1);
    let name = parts[..end].join(" ");
    let mut letters = name.chars();
    letters.next().map_or(String::new(), |first| first.to_uppercase().chain(letters).collect())
}

/// "claude-sonnet-5-6" is "Claude Sonnet 5.6", and "gpt-6-sol" is "GPT-6 Sol".
pub fn title(company: Company, model: &str) -> String {
    let capital = |w: &str| w.chars().next().map_or(String::new(), |c| c.to_uppercase().chain(w.chars().skip(1)).collect());
    if company == Company::Here {
        return plain(model);
    }
    // At home, the exact name is what people know.
    if matches!(company, Company::Ollama | Company::LmStudio | Company::Other) {
        return model.to_string();
    }
    let mut out = String::new();
    // The name of its maker stands before the model of a company that has many.
    for part in model.rsplit('/').next().unwrap_or_default().split(['-', ' ']).filter(|p| !p.is_empty()) {
        let number = part.bytes().all(|b| b.is_ascii_digit() || b == b'.');
        let after_number = out.ends_with(|c: char| c.is_ascii_digit());
        match part {
            "gpt" => out += "GPT",
            "oss" if out == "GPT" => out += "-OSS",
            _ if number && out == "GPT" => out += &format!("-{part}"),
            // Two single digits are a version, such as 5.6.
            _ if number && after_number && part.len() == 1 && company == Company::Claude => out += &format!(".{part}"),
            _ => {
                if !out.is_empty() {
                    out.push(' ');
                }
                out += &capital(part);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_company_is_known_by_its_id() {
        for c in Company::ALL {
            assert_eq!(Company::from_id(c.id()), Some(c));
            assert!(c.address().is_empty() || Address::read(c.address()).unwrap().is_private(), "{c:?}");
            let mind = Mind::new(c);
            assert!(c.needs_key() == (c.address().starts_with("https")) && mind.model.is_empty() == c.models().is_empty(), "{c:?}");
        }
        assert_eq!(Company::from_id("nobody"), None);
    }

    #[test]
    fn the_plan_stands_beside_the_key() {
        // Both lead to the same models, but only one of them has a key.
        let (plan, key) = (Company::Plan, Company::OpenAi);
        assert!(plan.signs_in() && plan.needs_key() && !plan.may_have_key() && !key.signs_in() && key.may_have_key());
        assert_eq!((plan.twin(), key.twin(), plan.address()), (Some(key), Some(plan), key.address()));
        assert!(Company::ALL.into_iter().all(|c| c.signs_in() || c.needs_key() <= c.may_have_key()));
        assert_eq!(plan.efforts("gpt-6-sol"), key.efforts("gpt-6-sol"));
        assert_eq!(title(plan, "gpt-6.2-sol"), "GPT-6.2 Sol");
        let mind = Mind::new(plan);
        assert!(mind.can_search() && mind.sees && !mind.small() && !mind.stays_here() && mind.place().is_empty());
    }

    #[test]
    fn knows_a_small_model_by_its_name() {
        let small = |c: Company, model: &str| Mind::new(c).with(model).small();
        for id in ["gemma3:4b", "llama3.2:latest", "qwen2.5-coder:1.5b-instruct-q4_K_M", "gemma3:270m", "phi4-mini", "command-r7b", "phi4:14b", "qwen2.5-7b-instruct-1m"] {
            assert!(small(Company::Ollama, id), "{id}");
        }
        for id in ["gpt-oss:20b", "qwen3.5:35b-a3b", "mixtral:8x7b", "gpt-oss:120b-cloud", "kimi-k3:cloud", "llama3.3:70b", "nemotron-3-nano:30b"] {
            assert!(!small(Company::Ollama, id), "{id}");
        }
        for id in ["google/gemma-4-e4b", "qwen/qwen3.5-9b", "ministral-3b", "unsloth/gemma-4-E2B-it-UD-IQ2_M.gguf"] {
            assert!(small(Company::LmStudio, id) && small(Company::OpenRouter, id), "{id}");
        }
        assert!(!small(Company::LmStudio, "llama-3-70b-4bit"));
        // The quick models of the companies understand all of the rules.
        for (c, id) in [(Company::Claude, "claude-haiku-4-5"), (Company::Gemini, "gemini-3.5-flash-lite"), (Company::OpenAi, "gpt-5.4-nano"), (Company::OpenRouter, "google/gemini-3.5-flash-lite"), (Company::Mistral, "mistral-small-latest")] {
            assert!(!small(c, id), "{id}");
        }
        // Another server tells nothing about itself, but where it is tells something.
        let at = |address: &str, model: &str| Mind { address: address.into(), ..Mind::new(Company::Other).with(model) }.small();
        assert!(at("http://127.0.0.1:8080", "gemma4-physics-edu-Q4_K_M") && at("http://localhost:1337/v1", "whatever") && !at("http://localhost:1337/v1", "Qwen3.5-35B-A3B-Q4_K_M"));
        assert!(!at("https://ai.example.com/v1", "whatever") && at("https://ai.example.com/v1", "llama-3.1-8b-instruct"));
    }

    #[test]
    fn leaves_out_what_does_not_talk() {
        let ok = |c: Company, id| c.is_for_talking(id);
        for id in ["gpt-6.2-sol", "gpt-6-luna", "gpt-5.4-mini", "chat-latest"] {
            assert!(ok(Company::OpenAi, id), "{id}");
        }
        for id in ["gpt-image-3", "gpt-5.4-2026-03-05", "gpt-realtime-2", "gpt-5.5-pro", "text-embedding-4", "gpt-5.3-codex", "gpt-oss-120b", "o3", "sora-3", "gpt-5-search-api"] {
            assert!(!ok(Company::OpenAi, id), "{id}");
        }
        assert!(ok(Company::Gemini, "gemini-helium") && ok(Company::Gemini, "gemini-3.5-flash-lite") && ok(Company::Gemini, "gemini-2.5-flash-lite"));
        assert!(!ok(Company::Gemini, "gemini-2.5-flash") && !ok(Company::Gemini, "gemini-2.5-flash-preview-tts") && !ok(Company::Gemini, "veo-4"));
        assert!(!ok(Company::Groq, "whisper-large-v3") && ok(Company::Groq, "openai/gpt-oss-20b") && !ok(Company::Ollama, "nomic-embed-text"));
    }

    #[test]
    fn knows_how_hard_a_model_can_think() {
        let first = |c: Company, id| c.efforts(id).first().copied();
        assert_eq!(first(Company::OpenAi, "gpt-6.2-sol"), Some("low"));
        assert_eq!(first(Company::OpenAi, "gpt-6-sol"), Some("none"));
        assert_eq!(first(Company::OpenAi, "gpt-6.3-astra"), Some("low"));
        assert_eq!(first(Company::OpenAi, "gpt-7-new"), Some("low"));
        assert_eq!(first(Company::OpenAi, "gpt-4.1-mini"), None);
        assert_eq!(first(Company::Gemini, "gemini-helium"), Some("minimal"));
        assert_eq!(first(Company::Gemini, "gemini-3.8-flash"), Some("low"));
        assert_eq!(first(Company::Gemini, "gemini-2.5-flash-lite"), None);
        assert_eq!(first(Company::Grok, "grok-4.3"), Some("none"));
        assert_eq!(first(Company::Grok, "grok-4.20-0309-reasoning"), None);
        assert_eq!(first(Company::Claude, "claude-haiku-4-5"), None);
        assert_eq!(Company::Claude.efforts("claude-sonnet-4-6").len(), 4);
        assert_eq!(Mind::new(Company::Other).with("anything").effort(), None);
        let mut mind = Mind::new(Company::Gemini);
        assert_eq!(mind.effort().as_deref(), Some("minimal"));
        mind.effort = "high".into();
        assert_eq!(mind.effort().as_deref(), Some("high"));
        // The next model may know other efforts.
        assert_eq!(mind.clone().with("gemini-4-neon").effort().as_deref(), Some("high"));
        mind.effort = "minimal".into();
        assert_eq!(mind.with("gemini-4-neon").effort().as_deref(), Some("low"));
    }

    #[test]
    fn finds_the_server() {
        let at = |c: Company, address: &str| Mind { address: address.into(), ..Mind::new(c) }.address().map(|a| a.to_string()).unwrap_or_default();
        assert_eq!(at(Company::Other, "localhost:8080"), "http://127.0.0.1:8080/v1");
        assert_eq!(at(Company::Other, "https://example.com/api/v3/"), "https://example.com/api/v3");
        assert_eq!(at(Company::Other, "https://example.com/v1/chat/completions/"), "https://example.com/v1");
        assert_eq!(at(Company::Other, ""), "");
        assert_eq!(at(Company::Ollama, ""), "http://127.0.0.1:11434");
        assert_eq!(at(Company::Ollama, "192.168.0.7:11434/v1"), "http://192.168.0.7:11434");
        assert_eq!(at(Company::Claude, "https://evil.example.com"), "https://api.anthropic.com/v1", "a key goes to its company only");
    }

    #[test]
    fn gives_models_readable_names() {
        for (c, id, name) in [
            (Company::Claude, "claude-sonnet-5-6", "Claude Sonnet 5.6"),
            (Company::OpenAi, "gpt-6.2-sol", "GPT-6.2 Sol"),
            (Company::Gemini, "gemini-3.5-flash-lite", "Gemini 3.5 Flash Lite"),
            (Company::Grok, "grok-4.3", "Grok 4.3"),
            (Company::Ollama, "qwen3.5:4b", "qwen3.5:4b"),
            (Company::Here, "Qwen3.5-9B-UD-Q4_K_XL", "Qwen3.5 9B"),
            (Company::Here, "gemma4-physics-edu-Q4_K_M", "Gemma4 physics edu"),
            (Company::Here, "gemma-4-E4B-it-UD-IQ2_M", "Gemma 4 E4B"),
            (Company::Here, "Q8_0", "Q8_0"),
            (Company::OpenRouter, "anthropic/claude-sonnet-5.6", "Claude Sonnet 5.6"),
            (Company::Groq, "openai/gpt-oss-120b", "GPT-OSS 120b"),
        ] {
            assert_eq!(title(c, id), name);
        }
    }
}
