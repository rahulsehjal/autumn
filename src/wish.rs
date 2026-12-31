//! What the user may want to change about Autumn herself by a word: who thinks
//! for her, how hard, and where she is.
use crate::person::{self, Person, Mood};
use crate::tongue::Tongue;
use crate::company::{Company, Mind, effort_name, plain, rank, title};
use crate::{local, pc, runner};
use std::cell::LazyCell;

#[derive(Clone, Debug, PartialEq)]
pub enum Wish {
    /// Open the settings.
    Settings,
    /// Say who thinks for her.
    Who,
    /// Think with this one, as the user calls it: "opus", "gemini", "9b" for one
    /// of that size, or "bigger", "biggest", "smaller" and "smallest".
    Model(String),
    /// One of the efforts, or "more" or "less".
    Effort(String),
    Place(Spot),
    /// How to answer: with "voice", "text" or "both".
    Replies(&'static str),
    /// How she looks: "dark", "light" or "auto", as Windows does.
    Look(&'static str),
    /// Hear and speak another language.
    Tongue(Tongue),
    /// Have the voice of somebody else.
    Person(Person),
    /// Another kind of humour.
    Mood(Mood),
    Quit,
    Restart,
}

impl Wish {
    /// It is about the way she talks.
    pub fn is_manner(&self) -> bool {
        matches!(self, Self::Tongue(_) | Self::Person(_) | Self::Mood(_))
    }
}

/// Where to go. -1 is left or up, 1 is right or down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Spot {
    /// Another place on the same screen. 0 stays as it is.
    Here(i8, i8),
    /// The next screen in this direction.
    Screen(i8, i8),
    OtherScreen,
    /// Where she is if nobody has moved her.
    Home,
}

/// What people call the companies, and what is often heard instead.
const CALLED: &[(Company, &[&str])] = &[
    (Company::Plan, &["chatgpt", "gpt", "openai"]),
    (Company::OpenAi, &["chatgpt", "gpt", "openai"]),
    (Company::Claude, &["claude", "clod", "claud", "anthropic"]),
    (Company::Gemini, &["gemini", "google"]),
    (Company::Grok, &["grok", "grock", "xai"]),
    (Company::OpenRouter, &["openrouter"]),
    (Company::DeepSeek, &["deepseek"]),
    (Company::Mistral, &["mistral"]),
    (Company::Groq, &["groq"]),
    (Company::Here, &["local", "computer", "pc", "llama"]),
    (Company::Ollama, &["ollama"]),
    (Company::LmStudio, &["lmstudio"]),
];

fn words(text: &str) -> Vec<String> {
    let mut t = format!(" {} ", text.to_lowercase().replace('\u{2019}', "'").split(|c: char| !(c.is_alphanumeric() || c == '\'' || c == '.')).map(|w| w.trim_matches('.')).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" "));
    for (two, one) in [("chat gpt", "chatgpt"), ("open ai", "openai"), ("open router", "openrouter"), ("deep seek", "deepseek"), ("lm studio", "lmstudio"), ("extra high", "xhigh"), ("x high", "xhigh"), ("log in", "login"), ("cloud login", "claude login"), ("clod login", "claude login")] {
        t = t.replace(&format!(" {two} "), &format!(" {one} "));
    }
    t.split_whitespace().map(str::to_string).collect()
}

/// What somebody wants who says this, if there can be no doubt. Anything else is
/// for whoever thinks.
pub fn heard(text: &str) -> Option<Wish> {
    const FILLERS: &[&str] = &["uh", "um", "umm", "hmm", "er", "like", "okay", "ok", "hey", "so", "now", "well", "just", "please", "autumn", "wingman", "and", "yeah", "yes", "oh", "actually", "right", "maybe", "then", "currently", "exactly"];
    const LEADS: &[&str] = &["is there any way that you can ", "is there any way you can ", "is there a way to ", "are you able to ", "you can ", "you should ", "i want to ", "let's "];
    let all = words(text);
    let few: Vec<&str> = all.iter().map(String::as_str).filter(|w| !FILLERS.contains(w)).collect();
    if few.is_empty() || few.len() > 22 {
        return None;
    }
    if asks_who(&few) {
        return Some(Wish::Who);
    }
    if let Some(w) = character(&all).or_else(|| brief(&all)) {
        return Some(w);
    }
    // "right" is a filler, but also a place.
    if let Some(spot) = goes(&all.iter().map(String::as_str).filter(|w| *w == "right" || !FILLERS.contains(w)).collect::<Vec<_>>()) {
        return Some(Wish::Place(spot));
    }
    let line = few.join(" ");
    let mut line = local::without_lead(&line);
    while let Some(rest) = LEADS.iter().find_map(|l| line.strip_prefix(l)) {
        line = local::without_lead(rest);
    }
    let order: Vec<&str> = line.split(' ').filter(|w| !matches!(*w, "bro" | "man" | "dude")).collect();
    let model = || by_size(&order).or_else(|| changes_model(&with_digits(&order).iter().map(String::as_str).collect::<Vec<_>>()));
    let look = || replies(&order).map(Wish::Replies).or_else(|| look(&order).map(Wish::Look));
    // "Use voice and text" names no model.
    changes_effort(&order).map(Wish::Effort).or_else(look).or_else(|| model().map(Wish::Model)).or_else(|| wants_another(&few).then_some(Wish::Settings))
}

/// What is heard instead of "Jarvis".
const JARVIS: &[&str] = &["java", "javas", "jarvi", "jarvy", "jarvey", "jervis", "jarvish", "javis", "jarviss", "jarves", "jarred", "jared", "jarrett", "garvis", "charvis"];

const HENRY: &[&str] = &["henri", "hendry", "henrys", "hennery"];

fn sounds_like_him(word: &str) -> bool {
    person::is_man(word) || JARVIS.contains(&word) || person::MAN == "Henry" && HENRY.contains(&word)
}

/// Every language, voice and humour that is named here, in whatever letters.
pub fn names(text: &str) -> Vec<Wish> {
    let all = words(text);
    // "Java" is something else if nothing is to be switched.
    let turns = all.iter().any(|w| matches!(w.as_str(), "switch" | "change" | "back" | "become"));
    let one = |w: &String| tongue(w).map(Wish::Tongue).or_else(|| tone(w).map(Wish::Mood)).or_else(|| (turns && sounds_like_him(w)).then_some(Wish::Person(Person::Jarvis)));
    all.iter().filter_map(one).chain(crate::tongue::named(text).into_iter().filter_map(heard)).collect()
}

/// "Can you switch back to Java" means him, unless he is there already. Alone, it
/// is a language for programmers.
fn means_jarvis(all: &[String]) -> bool {
    const LEAD: &[&str] = &["please", "okay", "ok", "hey", "autumn", "now", "can", "could", "would", "will", "you", "i", "want", "like", "to", "let's", "uh", "um", "just", "and", "again"];
    let mut rest = all.iter().map(String::as_str).skip_while(|w| LEAD.contains(w)).filter(|w| !matches!(*w, "please" | "now" | "again" | "over"));
    let shape = (rest.next(), rest.next(), rest.next(), rest.next(), rest.next());
    let name = match shape {
        (Some("switch" | "change" | "go"), Some("back"), Some("to"), Some(name), None) | (Some("switch" | "change"), Some("to"), Some(name), None, None) | (Some("back"), Some("to"), Some(name), None, None) => name,
        _ => return false,
    };
    sounds_like_him(name) && person::current() != Person::Jarvis
}

/// A language or a kind of humour with hardly a word beside it.
fn brief(all: &[String]) -> Option<Wish> {
    const BESIDE: &[&str] = &["okay", "ok", "please", "now", "in", "again", "back", "to", "and", "hey", "autumn", "uh", "um", "the", "then", "just", "go", "yes", "alright", "a", "mode", "humour", "humor"];
    if means_jarvis(all) {
        return Some(Wish::Person(Person::Jarvis));
    }
    let has = |w: &str| all.iter().any(|o| o == w);
    // "Autumn" is her name, unless they want to go back to her.
    if let [.., back, to, name] = all && (back.as_str(), to.as_str()) == ("back", "to") && all.len() < 6 && all[..all.len() - 3].iter().all(|w| BESIDE.contains(&w.as_str())) {
        match name.as_str() {
            "autumn" => return Some(Wish::Person(Person::Autumn)),
            man if person::is_man(man) => return Some(Wish::Person(Person::Jarvis)),
            _ => {}
        }
    }
    let mut names = all.iter().filter(|w| !BESIDE.contains(&w.as_str()));
    let (Some(name), None) = (names.next(), names.next()) else { return None };
    if all.len() > 6 {
        return None;
    }
    let other = person::Manner::now() != person::Manner::default();
    if let Some(t) = tongue(name) {
        return (has("please") || has("back") || other || person::changed_lately()).then_some(Wish::Tongue(t));
    }
    // "Funny" and "crazy" are remarks about what she has just said.
    let one = tone(name).filter(|t| t.name().to_lowercase() == *name || name == "normal")?;
    // "Back to normal" may be about the volume, if there is nothing to end here.
    let clear = if one == Mood::Classic { person::mood() != Mood::Classic } else { person::changed_lately() };
    clear.then_some(Wish::Mood(one))
}

/// "Stop being sarcastic", if that is what she is.
fn ends(all: &[String]) -> bool {
    const BESIDE: &[&str] = &["a", "the", "so", "like", "please", "okay", "ok", "hey", "autumn", "can", "you", "now"];
    let rest: Vec<&str> = all.iter().map(String::as_str).filter(|w| !BESIDE.contains(w)).collect();
    let now = person::mood();
    matches!(rest[..], ["stop" | "don't", "being" | "be" | "acting" | "talking", name] | ["stop", name] if tone(name) == Some(now) && now != Mood::Classic)
}

/// True for "Hindi please" and the like. It may also be the answer to a question
/// of hers, so it counts only if none is open.
pub fn is_brief(text: &str) -> bool {
    let all = words(text);
    character(&all).is_none() && brief(&all).is_some()
}

/// "French please" may go on with "Translate this to Spanish". It is about her if
/// she was changed a moment ago, or if she is to go back.
pub fn may_be_for_a_task(text: &str) -> bool {
    let all = words(text);
    let back = |t| t == Tongue::English && crate::tongue::current() != t || all.iter().any(|w| w == "back");
    is_brief(text) && matches!(brief(&all), Some(Wish::Tongue(t)) if !back(t)) && !person::changed_lately()
}

fn tongue(w: &str) -> Option<Tongue> {
    Tongue::ALL.into_iter().find(|t| t.name().to_lowercase() == w || (*t == Tongue::Punjabi && matches!(w, "panjabi" | "punjab")) || (*t == Tongue::Spanish && w == "espanol"))
}

fn tone(w: &str) -> Option<Mood> {
    Some(match w {
        "professional" | "formal" | "serious" | "businesslike" => Mood::Professional,
        "butler" => Mood::Butler,
        "sarcastic" | "sarcasm" | "sarcastically" | "ironic" | "funny" | "funnier" => Mood::Sarcastic,
        "hype" | "hyped" | "motivating" | "motivational" | "enthusiastic" => Mood::Hype,
        "unhinged" | "insane" | "crazy" | "crazier" => Mood::Unhinged,
        "normal" | "classic" | "usual" => Mood::Classic,
        _ => return None,
    })
}

/// "Speak Hindi", "use the man's voice" and "be sarcastic". "Translate this to
/// Hindi" and "play something by Jarvis" are about something else.
fn character(all: &[String]) -> Option<Wish> {
    const AROUND: &[&str] = &[
        "please", "can", "could", "would", "will", "you", "your", "yourself", "the", "a", "an", "to", "me", "in", "with", "into", "from", "now", "on", "again", "back", "just", "only", "okay", "ok", "hey", "uh", "um", "i", "want",
        "wanna", "like", "let's", "go", "more", "very", "really", "be", "is", "as", "for", "and", "my", "one", "of", "by", "bit", "little", "totally", "completely", "some", "much", "so", "it", "language", "voice", "voices", "mode", "tone",
        "humour", "humor", "style", "personality", "character", "person", "someone", "somebody", "assistant", "instead", "set", "turn", "make", "give",
    ];
    const DO: &[&str] = &["speak", "talk", "answer", "reply", "respond", "switch", "change", "use", "become", "be", "act", "sound", "go", "set", "turn", "make", "give", "talking", "speaking"];
    if all.len() > 14 {
        return None;
    }
    if ends(all) {
        return Some(Wish::Mood(Mood::Classic));
    }
    // The words that matter, once all others are ones that may stand there.
    let has = |any: &[&str]| all.iter().any(|w| any.contains(&w.as_str()));
    let named = |of: &dyn Fn(&str) -> bool| (all.iter().any(|w| of(w)) && has(DO) && all.iter().all(|w| of(w) || AROUND.contains(&w.as_str()) || DO.contains(&w.as_str()))).then_some(());
    // "Make it sound more professional" is about a text, and "you sound funny"
    // about nothing.
    if has(&["it"]) || matches!(all.iter().map(String::as_str).filter(|w| !matches!(*w, "okay" | "ok" | "hey" | "uh" | "um" | "and" | "well")).collect::<Vec<_>>()[..], ["i", "want" | "like", "to", ..] | ["i", "wanna", ..] | ["you", "sound", ..]) {
        return None;
    }
    if named(&|w| tongue(w).is_some()).is_some() {
        let found: Vec<Tongue> = all.iter().filter_map(|w| tongue(w)).collect();
        // The language of a film or a page is another one.
        let hers = has(&["speak", "talk", "speaking", "talking", "answer", "reply", "respond", "your"]) || has(&["switch", "go", "use"]) && !has(&["the", "voice"]);
        // "Reply in Spanish" may be about a mail, and "I speak Hindi" is a remark.
        let writes = has(&["answer", "reply", "respond"]) && !has(&["speak", "talk", "speaking", "talking", "switch", "me", "your"]) && !(has(&["from"]) && has(&["now"]));
        let hers = hers && !writes && !(has(&["i"]) && !has(&["you", "me"]));
        return if let [one] = found[..] { hers.then_some(Wish::Tongue(one)) } else { None };
    }
    let person = |w: &str| {
        Some(match w.strip_suffix("'s").unwrap_or(w) {
            "man" | "mans" | "male" | "manly" | "guy" | "masculine" | "men" => Person::Jarvis,
            man if person::is_man(man) => Person::Jarvis,
            "autumn" | "woman" | "womans" | "female" | "lady" | "feminine" | "women" | "girl" => Person::Autumn,
            _ => return None,
        })
    };
    // "Hey Autumn, use the man's voice" is said to her, and "man" may be only a word.
    let voice = has(&["voice", "voices", "sound"]);
    let whom: Vec<Person> = all.iter().filter(|w| voice && w.as_str() != "autumn" || !voice && (w.as_str() == "autumn" || person::is_man(w))).filter_map(|w| person(w)).collect();
    let clear = voice || matches!(all.iter().map(String::as_str).collect::<Vec<_>>()[..], ["be" | "become", _] | ["switch" | "change", "to" | "back", _] | ["switch" | "change", "back", "to", _] | [.., "talk" | "speak", "to" | "with", _]);
    if clear && let Some(&last) = whom.last() && named(&|w| person(w).is_some()).is_some() {
        return Some(Wish::Person(last));
    }
    if has(&["tone", "style"]) && has(&["make", "change", "give", "set", "turn"]) && !has(&["your", "yourself", "mode"]) {
        return None;
    }
    let mode = has(&["mode", "tone", "humour", "humor", "style", "personality"]);
    let be = has(&["be", "act", "sound", "talk", "speak", "become", "answer", "reply"]) || mode;
    let found: Vec<Mood> = all.iter().filter_map(|w| tone(w)).collect();
    let [one] = found[..] else { return None };
    // "Use normal mode" may be about a game, and "it's crazy" is a remark.
    // There is something to end.
    let over = person::mood() != Mood::Classic && has(&["switch", "go", "back", "mode", "turn", "change"]);
    let clear = if one == Mood::Classic { over || all.iter().any(|w| w == "be" || w == "yourself" || w == "your") || has(&["humour", "humor", "personality"]) } else { be || has(&["switch", "go"]) && has(&["unhinged", "sarcastic", "professional", "hype", "butler"]) };
    // "Unhinged mode" is enough.
    let short = has(&["mode"]) && all.len() < 4 && all.iter().all(|w| tone(w).is_some() || AROUND.contains(&w.as_str()));
    (clear && (short || named(&|w| tone(w).is_some()).is_some())).then_some(Wish::Mood(one))
}

/// "Answer with voice only", "stop talking, just write" and "use both".
fn replies(words: &[&str]) -> Option<&'static str> {
    const AROUND: &[&str] = &["answer", "answers", "answering", "reply", "replies", "replying", "respond", "response", "responses", "me", "with", "in", "by", "only", "just", "your", "the",
        "to", "you", "can", "use", "from", "and", "both", "as", "of", "at", "same", "time", "but", "instead", "through", "using", "mode", "switch", "give", "don't", "stop", "no", "without",
        "not", "show", "never", "any", "also", "want", "i", "aloud", "loud", "out", "on", "back", "well", "too"];
    let voice = |w: &str| matches!(w, "voice" | "talk" | "talking" | "speak" | "speaking" | "speech");
    let text = |w: &str| matches!(w, "text" | "write" | "writing" | "written" | "texts");
    if words.len() > 12 || !words.iter().all(|w| AROUND.contains(w) || voice(w) || text(w)) {
        return None;
    }
    // "Stop talking" is about the next word or two.
    let wanted = |kind: &dyn Fn(&str) -> bool| {
        let i = words.iter().position(|w| kind(w))?;
        let mut before = words[..i].iter().rev().take(2).take_while(|w| !voice(w) && !text(w));
        Some(!before.any(|w| matches!(*w, "stop" | "don't" | "no" | "without" | "not" | "never")) && !words[..i].ends_with(&["instead", "of"]))
    };
    let has = |any: &[&str]| words.iter().any(|w| any.contains(w));
    let clear = has(&["only", "just", "mode", "instead", "both"]) || (has(&["answer", "answers", "reply", "replies", "respond", "responses"]) && has(&["with", "in", "by", "as", "through", "using"]));
    match (wanted(&voice), wanted(&text)) {
        // "Voice to text" is something else.
        (Some(true), Some(true)) if clear || !has(&["to"]) => Some("both"),
        (None, None) if has(&["both"]) && has(&["answer", "answers", "reply", "respond"]) => Some("both"),
        (Some(true), None) if clear => Some("voice"),
        (Some(true), Some(false)) => Some("voice"),
        (None, Some(true)) if clear && !has(&["both"]) => Some("text"),
        (Some(false), Some(true)) => Some("text"),
        _ => None,
    }
}

/// "Use the dark look". The dark mode of a page or of Windows is another one.
fn look(words: &[&str]) -> Option<&'static str> {
    const AROUND: &[&str] = &["your", "yourself", "the", "to", "a", "be", "look", "theme", "colour", "color", "colours", "colors", "mode", "you", "can", "with", "in", "again", "design",
        "version", "back", "style", "of", "like", "windows", "as", "want", "i", "more"];
    let how = |w: &str| {
        Some(match w {
            "dark" | "black" | "darker" => "dark",
            "light" | "white" | "bright" | "lighter" | "brighter" => "light",
            "auto" | "automatic" => "auto",
            _ => return None,
        })
    };
    let about_her = words.iter().any(|w| matches!(*w, "your" | "yourself" | "look"));
    let found: Vec<&str> = words.iter().filter_map(|w| how(w)).collect();
    let [one] = found[..] else { return None };
    (about_her && words.iter().all(|w| AROUND.contains(w) || VERBS.contains(w) || how(w).is_some())).then_some(one)
}

/// "Switch it to the nine billion parameter one" and "use the bigger model".
fn by_size(words: &[&str]) -> Option<String> {
    const AROUND: &[&str] = &["billion", "parameter", "parameters", "b", "size", "local", "that", "has", "of", "my", "a", "can", "llm", "one's"];
    let verb = words.iter().any(|w| VERBS.contains(w));
    let numbers: Vec<usize> = (0..words.len()).filter(|&i| words[i].starts_with(|c: char| c.is_ascii_digit()) || pc::as_number(words[i]).is_some_and(|n| n > 1)).collect();
    let how = |w: &str| {
        Some(match w {
            "big" | "biggest" | "largest" | "large" | "strongest" | "smartest" => "biggest",
            "bigger" | "larger" | "stronger" | "smarter" => "bigger",
            "small" | "smallest" | "tiny" | "tiniest" | "fastest" => "smallest",
            "smaller" | "faster" => "smaller",
            _ => return None,
        })
    };
    let fits = |more: &dyn Fn(usize) -> bool| verb && (0..words.len()).all(|i| VERBS.contains(&words[i]) || SMALL.contains(&words[i]) || AROUND.contains(&words[i]) || more(i));
    if let [first, ..] = numbers[..] {
        // "Nine billion", "9b", "nine b", and "twenty seven b"
        let last = *numbers.last()?;
        let number = words[first..=last].join(" ");
        let told = number.ends_with('b') || matches!(words.get(last + 1), Some(&("billion" | "b")));
        let n = number.trim_end_matches('b').trim();
        let n = n.parse::<f32>().ok().or_else(|| pc::as_number(n).map(|n| n as f32))?;
        return (told && last - first < 2 && fits(&|i| numbers.contains(&i))).then(|| format!("{n}b"));
    }
    // "Make it bigger" is about a window or a picture.
    let sizes: Vec<&str> = words.iter().filter_map(|w| how(w)).collect();
    let [one] = sizes[..] else { return None };
    // And "use the big one" is about whatever is on the screen.
    let model = words.iter().any(|w| matches!(*w, "model" | "brain" | "ai" | "llm"));
    (model && fits(&|i| how(words[i]).is_some())).then(|| one.to_string())
}

/// The size in a name such as "qwen3.5:9b" or "gemma-3-12b-it", in billions.
fn size(id: &str) -> Option<f32> {
    let id = id.to_lowercase();
    let parts = id.split(|c: char| !c.is_ascii_alphanumeric() && c != '.');
    // "35b-a3b" is one of 35 billion that uses three of them at a time.
    parts.filter_map(|p| p.strip_suffix('b')?.trim_start_matches(|c: char| c.is_ascii_alphabetic()).parse::<f32>().ok()).max_by(f32::total_cmp)
}

/// The one of these models that is meant by what `Wish::Model` says about a
/// size. `now` is the one that thinks already.
pub fn of_size<'a>(wanted: &str, ids: &'a [String], now: &str) -> Option<&'a str> {
    let mut all: Vec<(f32, &str)> = ids.iter().filter_map(|id| Some((size(id)?, id.as_str()))).collect();
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    let here = size(now).unwrap_or(0.0);
    match wanted {
        "biggest" => all.last(),
        "smallest" => all.first(),
        "bigger" => all.iter().find(|m| m.0 > here),
        "smaller" => all.iter().rev().find(|m| m.0 < here),
        w => {
            let n: f32 = w.strip_suffix('b')?.parse().ok()?;
            all.iter().min_by(|a, b| (a.0 - n).abs().total_cmp(&(b.0 - n).abs())).filter(|m| (m.0 - n).abs() <= n * 0.15)
        }
    }
    .map(|m| m.1)
}

/// "Is there any other way that I can use another model?" Which one that is, the
/// user can choose best in the settings.
fn wants_another(words: &[&str]) -> bool {
    const AROUND: &[&str] = &["another", "other", "different", "some", "any", "models", "ais", "company", "way", "bit", "that", "can", "could", "is", "are", "there", "if", "how", "do", "possible", "of", "we", "a", "an", "about", "yours"];
    let thing = |w: &str| matches!(w, "model" | "models" | "ai" | "ais" | "brain");
    let another = words.windows(2).any(|w| matches!(w[0], "another" | "other" | "different") && (thing(w[1]) || w[1] == "company"));
    let changes = words.iter().any(|w| matches!(*w, "change" | "switch" | "choose" | "pick" | "select")) && words.iter().any(|w| matches!(*w, "model" | "models" | "brain"));
    words.len() <= 16 && (another || changes) && only(words, &|w| AROUND.contains(&w))
}

/// "Which model are you using", and the same about the effort.
fn asks_who(words: &[&str]) -> bool {
    let line = words.join(" ");
    let asks = |thing: &str| {
        ["are you using", "you are using", "you're using", "are you on", "are you running", "are you working", "you are working", "you are running", "do you use", "you use", "are you",
            "you are", "is it you are using"].iter().any(|end| {
            let whole = format!("{thing} {end}");
            // "What model are you looking at" is about something else.
            let goes_on = !end.contains("us") && !end.ends_with("on") && !end.ends_with("running");
            // "Which AI are you working on" is about a project.
            let whole = if end.ends_with("working") && line.ends_with("working with") { format!("{whole} with") } else { whole };
            let goes_on = goes_on || end.ends_with("working");
            line.find(&whole).is_some_and(|at| line[..at].split(' ').any(|w| matches!(w, "which" | "what")) && (!goes_on || line[at + whole.len()..].is_empty()))
        })
    };
    if line.contains("voice") || line.contains("microphone") {
        return false;
    }
    ["model", "ai", "ai model", "language model", "llm", "effort", "brain"].iter().any(|t| asks(t))
        || matches!(line.as_str(), "which company made you" | "what company made you" | "which company are you from"
        | "what company are you from" | "which company are you using" | "which company you are using" | "what are you running on" | "what are you based on" | "which ai is this"
        | "tell me your model" | "what is your model"
            | "what's your model" | "which one are you using" | "which model is this you are using" | "are you claude" | "are you chatgpt" | "are you gemini" | "are you grok"
            | "are you using claude" | "are you using chatgpt" | "are you using gemini" | "who is thinking for you" | "who thinks for you")
}

const VERBS: &[&str] = &["use", "switch", "change", "set", "go", "think", "try", "take", "pick", "choose", "select", "put", "make", "move", "turn"];
const SMALL: &[&str] = &["to", "your", "the", "model", "ai", "brain", "with", "back", "from", "on", "one", "version", "instead", "it", "over", "for", "language", "want", "you", "i", "again", "me", "yourself", "at", "in", "be", "using"];

/// True if there is a verb, and nothing but such words and these others.
fn only(words: &[&str], others: &dyn Fn(&str) -> bool) -> bool {
    words.iter().any(|w| VERBS.contains(w)) && words.iter().all(|w| VERBS.contains(w) || SMALL.contains(w) || others(w))
}

fn changes_effort(words: &[&str]) -> Option<String> {
    const AROUND: &[&str] = &["effort", "level", "thinking", "reasoning", "mode", "of"];
    let has = |w: &str| words.contains(&w);
    let line = words.join(" ");
    match line.trim_end_matches(" from on") {
        "think harder" | "think more" | "think deeper" | "think longer" | "think more carefully" | "increase your effort" | "increase the effort" | "raise your effort" | "raise the effort" | "more effort" | "use more effort" => return Some("more".into()),
        "think less" | "think faster" | "think quicker" | "don't think so much" | "don't think so long" | "decrease your effort" | "decrease the effort" | "lower your effort" | "lower the effort" | "reduce your effort" | "reduce the effort" | "less effort" | "use less effort" => return Some("less".into()),
        _ => {}
    }
    let level = |w: &str| {
        Some(match w {
            "none" => "none",
            "minimal" | "minimum" | "lowest" => "minimal",
            "low" => "low",
            "medium" | "middle" | "normal" => "medium",
            "high" => "high",
            "xhigh" => "xhigh",
            "max" | "maximum" | "highest" | "full" => "max",
            _ => return None,
        })
    };
    let levels: Vec<&str> = words.iter().filter_map(|w| level(w)).collect();
    let [one] = levels[..] else { return None };
    let plain = has("effort") && (words.len() <= 3 || only(words, &|w| AROUND.contains(&w) || level(w).is_some()));
    // "Is there any way that you can switch to the high"
    let short = words.len() <= 4 && ["switch", "change"].iter().any(|v| words[0] == *v) && has("to") && words.last().and_then(|w| level(w)).is_some() && only(words, &|w| level(w).is_some());
    (plain || short).then(|| one.to_string())
}

/// "Opus five point six" is "opus 5.6". A "one" alone is seldom a number.
fn with_digits(words: &[&str]) -> Vec<String> {
    let digit = |w: &str| pc::as_number(w).filter(|n| *n <= 20);
    let mut out: Vec<String> = vec![];
    let mut rest = words;
    while let [first, more @ ..] = rest {
        rest = more;
        out.push(match (digit(first), more) {
            (Some(a), ["point", b, after @ ..]) if let Some(b) = digit(b) => {
                rest = after;
                format!("{a}.{b}")
            }
            (Some(a), _) if *first != "one" => a.to_string(),
            _ => first.to_string(),
        });
    }
    out
}

fn changes_model(words: &[&str]) -> Option<String> {
    let of_claude = |w: &str| matches!(w, "haiku" | "sonnet" | "opus" | "fable");
    let company = |w: &str| CALLED.iter().any(|(_, names)| names.contains(&w));
    // Many people have a login for Claude. What they mean is the company.
    if words.contains(&"login") && words.contains(&"claude") && only(words, &|w| matches!(w, "login" | "claude" | "my")) {
        return Some("claude login".into());
    }
    // There are two ways to ChatGPT. "Change my ChatGPT plan" is about money.
    let chatgpt = |w: &str| matches!(w, "chatgpt" | "openai");
    let plan = |w: &str| matches!(w, "plan" | "login" | "subscription" | "account");
    let key = |w: &str| matches!(w, "key" | "api");
    let begins = matches!(words.first(), Some(&("use" | "think"))) || words.contains(&"to");
    if begins && words.iter().any(|w| chatgpt(w)) && only(words, &|w| chatgpt(w) || plan(w) || key(w) || w == "my") {
        match (words.iter().any(|w| plan(w)), words.iter().any(|w| key(w))) {
            (true, false) => return Some("chatgpt plan".into()),
            (false, true) => return Some("chatgpt key".into()),
            _ => {}
        }
    }
    let number = |w: &str| w.starts_with(|c: char| c.is_ascii_digit());
    let kind = |w: &str| matches!(w, "sol" | "luna" | "astra" | "terra" | "helium" | "neon" | "flash" | "lite" | "pro");
    let name = |w: &str| of_claude(w) || company(w) || number(w) || kind(w);
    if !only(words, &name) {
        return None;
    }
    // "Switch to ChatGPT" may mean a page or an app, and "use Google" a search.
    let used = words[0] == "use" && words.iter().any(|w| company(w) && !matches!(*w, "google" | "computer" | "pc"));
    let clear = used || words.iter().any(|w| of_claude(w)) || (words.iter().any(|w| company(w)) && ["model", "ai", "brain", "think"].iter().any(|w| words.contains(w)));
    let names: Vec<&str> = words.iter().copied().filter(|w| name(w)).collect();
    (clear && names.iter().any(|w| !number(w))).then(|| names.join(" "))
}

/// "Put yourself on the lower monitor" or "Go to the bottom right corner".
fn goes(words: &[&str]) -> Option<Spot> {
    const HER: &[&str] = &["yourself", "ring", "circle", "orb", "light", "pill", "bubble", "dot"];
    const GO: &[&str] = &["put", "move", "place", "bring", "go", "drag", "take", "come", "send", "get", "sit", "stay"];
    const REST: &[&str] = &["your", "the", "to", "on", "in", "at", "of", "my", "a", "can", "you", "could", "would", "over", "side", "corner", "place", "part", "want", "i", "back", "into", "will", "near", "one", "which", "is"];
    let on_screen = |w: &&str| matches!(*w, "monitor" | "screen" | "display");
    let begins = words.iter().find(|w| !REST.contains(w)).is_some_and(|w| matches!(*w, "come" | "go"));
    let about_her = words.contains(&"yourself") || (words.contains(&"your") && words.iter().any(|w| HER.contains(w))) || (begins && words.iter().any(|w| on_screen(&w)));
    let known = |w: &&str| HER.contains(w) || GO.contains(w) || REST.contains(w) || on_screen(w) || direction(w).is_some();
    (about_her && words.iter().any(|w| GO.contains(w)) && words.iter().all(|w| known(&w))).then(|| spot(words)).flatten()
}

fn direction(word: &str) -> Option<(i8, i8)> {
    Some(match word {
        "left" => (-1, 0),
        "right" => (1, 0),
        "above" | "upper" | "top" | "up" => (0, -1),
        "below" | "lower" | "bottom" | "down" | "under" => (0, 1),
        "other" | "second" | "another" | "middle" | "center" | "centre" | "home" => (0, 0),
        _ => return None,
    })
}

/// Read a place such as "screen below" or "bottom right".
pub fn spot(words: &[&str]) -> Option<Spot> {
    let has = |all: &[&str]| words.iter().any(|w| all.contains(w));
    let mut found = words.iter().filter_map(|w| direction(w)).peekable();
    found.peek()?;
    let (x, y) = found.fold((0, 0), |a, b| (if b.0 == 0 { a.0 } else { b.0 }, if b.1 == 0 { a.1 } else { b.1 }));
    let screen = has(&["monitor", "screen", "display"]);
    Some(match (x, y) {
        (0, 0) if has(&["other", "second", "another"]) => Spot::OtherScreen,
        (0, 0) => Spot::Home,
        // "The bottom right corner of the screen" is on the same one.
        _ if screen && !(x != 0 && y != 0) && !has(&["corner", "side", "part", "middle", "center", "centre"]) => Spot::Screen(x, y),
        _ => Spot::Here(x, y),
    })
}

// ---- Who is meant ----

/// Whom a name such as "opus" or "gpt 6 sol" means.
#[derive(Debug, PartialEq)]
pub enum Meant {
    /// The one that thinks already.
    Same,
    New(Mind),
    /// Something is missing before this one can think.
    NotYet(Company),
    Nobody,
}

/// `now` thinks at the moment. `ready` gives what was chosen for a company, if
/// it can be used.
pub fn meant(name: &str, now: Option<&Mind>, ready: &dyn Fn(Company) -> Option<Mind>) -> Meant {
    const EXTRA: &[&str] = &["the", "model", "ai", "a", "an", "version", "to", "from", "by", "of", "on", "this", "my", "own", "one"];
    let wanted: Vec<String> = words(name).into_iter().filter(|w| !EXTRA.contains(&w.as_str())).collect();
    if wanted.is_empty() {
        return Meant::Nobody;
    }
    // Claude itself, and not a model of Claude that another company has.
    let own = match wanted.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["claude", "login"] => Some(Company::Claude),
        ["chatgpt", "plan"] => Some(Company::Plan),
        ["chatgpt", "key"] => Some(Company::OpenAi),
        _ => None,
    };
    if let Some(c) = own {
        return match ready(c) {
            _ if now.is_some_and(|m| m.company == c) => Meant::Same,
            Some(m) => Meant::New(m),
            None => Meant::NotYet(c),
        };
    }
    // The server that they have set up at home comes before any other file.
    if wanted == ["local"] && !now.is_some_and(Mind::stays_here) && let Some(m) = ready(Company::Other).filter(|m| m.stays_here() && !m.model.is_empty()) {
        return Meant::New(m);
    }
    let called = |c: Company| CALLED.iter().filter(move |(of, _)| *of == c).flat_map(|(_, names)| names.iter().map(|n| n.to_string()));
    let fits = |c: Company, id: &str| {
        let own: Vec<String> = words(&format!("{} {}", title(c, id), id.replace(['-', '/', ':', '_'], " "))).into_iter().chain(called(c)).collect();
        wanted.iter().all(|w| own.contains(w))
    };
    // What is on this PC, the quick ones first.
    let files = LazyCell::new(|| runner::models().into_iter().map(|m| m.name).collect::<Vec<_>>());
    let of = |c: Company| match c {
        Company::Here => files.iter().find(|id| fits(c, id)).cloned(),
        _ => c.models().iter().find(|id| fits(c, id)).map(|id| id.to_string()),
    };
    let is_company = |c: Company| called(c).any(|n| wanted == [n]);
    if let Some(now) = now {
        if fits(now.company, &now.model) {
            return Meant::Same;
        }
        if let Some(id) = of(now.company).filter(|_| !is_company(now.company)) {
            return Meant::New(now.clone().with(&id));
        }
    }
    for c in Company::ALL {
        let Some(id) = of(c) else { continue };
        if let Some(mind) = ready(c) {
            return Meant::New(if is_company(c) { mind } else { mind.with(&id) });
        }
    }
    let mut all = Company::ALL.into_iter();
    all.clone().find(|c| is_company(*c)).and_then(ready).map(Meant::New).unwrap_or_else(|| all.find(|c| is_company(*c) || of(*c).is_some()).map_or(Meant::Nobody, Meant::NotYet))
}

/// Whoever has used their plan and is signed out does not want to pay for a key
/// instead without knowing it. They have to ask for the key.
/// `plans` are those that they have used.
pub fn without_surprise(meant: Meant, name: &str, now: Option<&Mind>, plans: &[Company]) -> Meant {
    let Meant::New(m) = &meant else { return meant };
    if !m.company.needs_key() || plans.contains(&m.company) || now.is_some_and(|n| n.company == m.company) || words(name).iter().any(|w| w == "key") {
        return meant;
    }
    // Some companies also have the models of others.
    let same = |p: Company| p.twin() == Some(m.company) || matches!(self::meant(name, None, &|c| (c == p).then(|| Mind::new(c))), Meant::New(n) if n.company == p);
    plans.iter().find(|p| same(**p)).map_or(meant, |p| Meant::NotYet(*p))
}

/// The effort that is nearest to a wish, or None if there is nothing to choose.
pub fn effort(mind: &Mind, how: &str) -> Option<String> {
    let all = mind.choices();
    let now = mind.effort().and_then(|e| all.iter().position(|a| *a == e)).unwrap_or(0);
    let at = match how {
        _ if all.is_empty() => return None,
        "more" => (now + 1).min(all.len() - 1),
        "less" => now.saturating_sub(1),
        level => all.iter().enumerate().min_by_key(|(_, e)| rank(e).abs_diff(rank(level))).map_or(0, |(i, _)| i),
    };
    Some(all[at].clone())
}

/// "GPT-6.2 Sol from OpenAI on your ChatGPT plan, with low effort"
pub fn who(mind: &Mind) -> String {
    let name = mind.title();
    let whole = match mind.company {
        // "U2DIA/gemma4-particle-edu-e4b" is hard to say.
        c if c.is_local() || (mind.stays_here() && !name.is_empty()) => format!("{} on this PC", plain(name.rsplit('/').next().unwrap_or(&name))),
        Company::Other if name.is_empty() => "a server of your own".into(),
        Company::Other => format!("{name} on a server of your own"),
        c if c.signs_in() => format!("{name} from {} on your ChatGPT plan", c.firm()),
        c => format!("{name} from {}", c.firm()),
    };
    whole + &mind.effort().filter(|e| e != "none").map_or(String::new(), |e| format!(", with {} effort", effort_name(&e).to_lowercase()))
}

/// What whoever thinks has to know about itself.
pub fn yourself(mind: &Mind) -> String {
    let efforts = match mind.choices() {
        all if all.is_empty() => String::new(),
        all => format!(" Efforts to choose from: {}.", all.join(", ")),
    };
    let models: Vec<&str> = mind.company.models().iter().copied().filter(|m| *m != mind.model).collect();
    let models = if models.is_empty() { String::new() } else { format!(" Other models: {}.", models.join(", ")) };
    format!("YOURSELF: you think with {}.{efforts}{models}\n", who(mind))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_who_she_shall_be() {
        let _alone = person::ALONE.lock().unwrap_or_else(|e| e.into_inner());
        let mut wrong = Vec::new();
        for (t, w) in [
            ("Speak Hindi", Wish::Tongue(Tongue::Hindi)), ("Can you speak Punjabi please?", Wish::Tongue(Tongue::Punjabi)), ("Talk to me in Spanish", Wish::Tongue(Tongue::Spanish)), ("Switch to French", Wish::Tongue(Tongue::French)),
            ("Speak English", Wish::Tongue(Tongue::English)), ("Please answer in Hindi from now on", Wish::Tongue(Tongue::Hindi)), ("Change your language to Spanish", Wish::Tongue(Tongue::Spanish)), ("I want you to talk in French", Wish::Tongue(Tongue::French)),
            ("Use the man's voice", Wish::Person(Person::Jarvis)), ("Speak with a male voice", Wish::Person(Person::Jarvis)), ("Switch to Jarvis", Wish::Person(Person::Jarvis)), ("Use Jarvis's voice", Wish::Person(Person::Jarvis)),
            ("Use the girl's voice", Wish::Person(Person::Autumn)), ("Switch back to Autumn", Wish::Person(Person::Autumn)), ("Use the female voice again", Wish::Person(Person::Autumn)),
            ("Be sarcastic", Wish::Mood(Mood::Sarcastic)), ("Be more professional", Wish::Mood(Mood::Professional)), ("Switch to unhinged mode", Wish::Mood(Mood::Unhinged)), ("Talk like a butler", Wish::Mood(Mood::Butler)), ("Be normal again", Wish::Mood(Mood::Classic)),
            ("Go into hype mode", Wish::Mood(Mood::Hype)), ("Unhinged mode", Wish::Mood(Mood::Unhinged)), ("Be funny", Wish::Mood(Mood::Sarcastic)),
        ] {
            if heard(t).as_ref() != Some(&w) {
                wrong.push(format!("{t}: {:?}", heard(t)));
            }
        }
        for t in [
            "Translate this to Hindi", "How do you say hello in Spanish?", "Open the French website", "Write a letter in French", "Play a Punjabi song", "Change the language to French", "Who speaks French?", "Search for Hindi movies", "Call Jarvis",
            "Who is Jarvis?", "Play the voice of a man", "Search for a sarcastic quote", "Make this text more professional", "Write it in a professional tone", "It's crazy", "This is crazy", "Is it normal?", "That's funny", "Set the game to normal mode",
            "Open the kids folder", "Talk to the man", "Do you speak with a man?", "Read this in a funny voice to the kids at school", "Switch to normal mode in Paint", "Make the picture funny",
            "Make it sound more professional", "Make the tone more professional", "Change the tone to formal", "Give it a more professional tone", "I want to sound more professional", "You sound funny", "You sound like a man", "Professional tone",
            "Switch to Travis", "Open Java", "Is Java installed?", "Switch to the Java file", "Change this to Java", "Call Jared", "Back to the top", "Go back", "Java", "The English page", "Normal", "Back to normal", "Classic music",
            "Reply in Spanish", "Answer it in French", "I speak Hindi", "I want to speak Spanish", "I like to speak French", "Respond to it in Hindi",
        ] {
            if matches!(heard(t), Some(Wish::Tongue(_) | Wish::Person(_) | Wish::Mood(_))) {
                wrong.push(format!("{t}: {:?}", heard(t)));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn finds_the_way_back() {
        let _alone = person::ALONE.lock().unwrap_or_else(|e| e.into_inner());
        let (t, p, m) = (Wish::Tongue, Wish::Person, Wish::Mood);
        // He is misheard as a language for programmers.
        for s in [format!("Switch to {}", person::MAN), format!("Okay, back to {}", person::MAN), format!("Use {}'s voice", person::MAN), format!("Be {}", person::MAN)] {
            assert_eq!(heard(&s), Some(p(Person::Jarvis)), "{s}");
        }
        for s in ["Call Henry", "Send Henry a message", "Search for Henry Cavill", "Who is Henry?", "Open the chat with Henry", "Write to Henry", "Henry is late again"] {
            assert_eq!(heard(s), None, "{s}");
        }
        for s in ["Can you switch back to Java?", "Please switch to JavaS", "Switch to Jervis", "Okay, go back to Jarvi please", "back to Jarvis"] {
            assert_eq!(heard(s), Some(p(Person::Jarvis)), "{s}");
        }
        person::choose(Person::Jarvis);
        assert_eq!((heard("Switch to Java"), heard("Back to Autumn"), heard("Autumn")), (None, Some(p(Person::Autumn)), None), "he is there already");
        person::choose(Person::Autumn);
        // A humour can be ended in some more words while there is one.
        person::choose_mood(Mood::Sarcastic);
        for s in ["Back to normal", "Go back to normal", "Normal mode please", "Switch to classic", "Normal", "Stop being sarcastic", "Stop being so sarcastic please", "Be yourself again, be normal"] {
            assert_eq!(heard(s), Some(m(Mood::Classic)), "{s}");
        }
        assert_eq!((heard("Stop being a butler"), heard("Is it normal?"), heard("Stop the music")), (None, None, None));
        assert_eq!((heard("Funny"), heard("Okay, crazy")), (None, None), "a remark");
        // And a name is enough just after a change, or while she speaks another language.
        crate::tongue::choose(Tongue::Hindi);
        for (s, w) in [("English", t(Tongue::English)), ("Okay, Punjabi", t(Tongue::Punjabi)), ("Hindi please", t(Tongue::Hindi)), ("back to English", t(Tongue::English)), ("Switch your language to English", t(Tongue::English)), ("Unhinged", m(Mood::Unhinged))] {
            assert_eq!(heard(s), Some(w), "{s}");
        }
        // It was not changed a moment ago, so it may be about what she is doing.
        person::long_ago();
        for (s, may) in [("Punjabi please", true), ("And in French, please", true), ("English", false), ("Back to Punjabi", false), ("Speak Punjabi", false), ("Translate it to French", false)] {
            assert_eq!(may_be_for_a_task(s), may, "{s}");
        }
        crate::tongue::choose(Tongue::English);
        assert!(!may_be_for_a_task("French please"), "just changed");
        person::long_ago();
        assert!(may_be_for_a_task("French please") && may_be_for_a_task("English please"));
        person::choose_mood(Mood::Classic);
        assert_eq!(names("back to Java, \u{905}\u{902}\u{917}\u{94D}\u{930}\u{947}\u{91C}\u{93C}\u{940}, funnier"), [p(Person::Jarvis), m(Mood::Sarcastic), t(Tongue::English)]);
        assert_eq!(names("Open the Java folder"), []);
        assert!(is_brief("English please") && is_brief("Okay, Hindi") && !is_brief("Speak English") && !is_brief("English breakfast") && !is_brief("What time is it?"));
    }

    #[test]
    fn hears_what_is_about_her() {
        let model = |m: &str| Some(Wish::Model(m.into()));
        let effort = |e: &str| Some(Wish::Effort(e.into()));
        let place = |s: Spot| Some(Wish::Place(s));
        for (text, wish) in [
            // Said by the user in the first days.
            ("Okay, uh tell me what uh which model you are using right now like Clod GT or which one", Some(Wish::Who)),
            ("Uh which effort you are uh uh using high medium max low whatever", Some(Wish::Who)),
            ("Is there any way that you can switch to the high", effort("high")),
            ("And put yourself to the below monitor", place(Spot::Screen(0, 1))),
            ("Is there any other bit that I can use another uh model", Some(Wish::Settings)),
            ("Can I change the model?", Some(Wish::Settings)), ("Switch to a different model", Some(Wish::Settings)), ("Is there a way to use another AI", Some(Wish::Settings)), ("Change your model", Some(Wish::Settings)),
            ("What AI model are you using?", Some(Wish::Who)), ("Which model do you use", Some(Wish::Who)), ("What model are you?", Some(Wish::Who)), ("Are you ChatGPT?", Some(Wish::Who)),
            ("Can you switch to Opus?", model("opus")), ("Change your model to Haiku, please.", model("haiku")), ("Use the Sonnet model", model("sonnet")), ("I want you to use Claude Fable", model("claude fable")),
            ("Switch back to Sonnet", model("sonnet")), ("Use the Gemini model", model("gemini")), ("Switch your model to Chat GPT", model("chatgpt")), ("Think with Grok", model("grok")), ("Use GPT 6 Sol as your model", None),
            ("Use the GPT 6 Sol model", model("gpt 6 sol")), ("Use GPT six point two Sol", model("gpt 6.2 sol")), ("Use Opus five point six", model("opus 5.6")), ("Use GPT six", model("gpt 6")), ("Switch to the other one", None), ("Use Paint for two minutes", None), ("Use Gemini", model("gemini")), ("Can you use Grok?", model("grok")), ("Use ChatGPT please", model("chatgpt")),
            ("Can you switch it to the nine billion parameter one", model("9b")), ("Switch to the 4B model", model("4b")), ("Use the nine B model", model("9b")),
            ("Okay, switch to cloud login", model("claude login")), ("Switch to my Claude log in", model("claude login")), ("Use the Claude login please", model("claude login")), ("Use my Claude login", model("claude login")),
            ("Use my ChatGPT plan", model("chatgpt plan")), ("Switch to my Chat GPT subscription please", model("chatgpt plan")), ("Can you use my OpenAI API key", model("chatgpt key")), ("Switch your model to ChatGPT", model("chatgpt")),
            ("Use the twenty seven billion one", model("27b")), ("Use the big model", model("biggest")), ("Switch to the smaller model", model("smaller")),
            ("Can you use the fastest model bro", model("smallest")),
            ("Answer with voice only", Some(Wish::Replies("voice"))), ("Only answer with text please", Some(Wish::Replies("text"))), ("Answer with both", Some(Wish::Replies("both"))),
            ("Stop talking, just write", Some(Wish::Replies("text"))), ("Can you reply with voice and text?", Some(Wish::Replies("both"))),
            ("Don't write, just talk", Some(Wish::Replies("voice"))), ("Text only", Some(Wish::Replies("text"))), ("Answer in text instead of voice", Some(Wish::Replies("text"))),
            ("Use both voice and text", Some(Wish::Replies("both"))),
            ("Use voice and text", Some(Wish::Replies("both"))), ("Voice only please", Some(Wish::Replies("voice"))), ("Use text only", Some(Wish::Replies("text"))),
            ("Use the dark look", Some(Wish::Look("dark"))), ("Make yourself white", Some(Wish::Look("light"))), ("Change your theme to dark", Some(Wish::Look("dark"))),
            ("Switch to the light look", Some(Wish::Look("light"))),
            ("What company are you from?", Some(Wish::Who)), ("Who made you?", None),
            ("Use high effort", effort("high")), ("Set your effort to maximum", effort("max")), ("Can you change the effort to extra high?", effort("xhigh")), ("Think harder", effort("more")), ("Think less from now on", effort("less")),
            ("Move yourself to the other screen", place(Spot::OtherScreen)), ("Go to the bottom right corner of the screen", place(Spot::Here(1, 1))), ("Move your ring to the left", place(Spot::Here(-1, 0))),
            ("Come to the upper monitor", place(Spot::Screen(0, -1))), ("Put yourself back in the middle", place(Spot::Home)), ("Put yourself on the right side", place(Spot::Here(1, 0))),
        ] {
            assert_eq!(heard(text), wish, "{text}");
        }
        for text in [
            "Change my ChatGPT plan", "Open my ChatGPT account", "Switch to ChatGPT", "Use Google", "Open Claude", "Switch to dark mode", "Make it bigger", "Use the big picture", "Write me a text", "Write a text to Peter",
            "Make the text white", "Just write my name", "Use the other one", "Turn on the light", "Use nine of them", "Which AI are you working on", "Choose the second one",
            "Open the big one", "Use the big one", "Use the smaller one", "Switch to the big one", "Write a haiku", "Use a haiku for the card", "Ask Gemini about the model", "Search for the opus magnum", "Which model of the car are you talking about?",
            "What kind of model you are using for your voice", "Set the volume to low", "Change it to high quality", "Which AI do you recommend?", "Move the window to the left", "Drag the propeller to the upper monitor",
            "Can you drag the cloud upward", "Open the cloud login", "Switch to the login page", "Go to the cloud", "Go to the second tab", "Put the light on", "Turn the brightness to high", "What model are you looking at", "", "Make it higher", "Switch to the browser", "Go to sleep", "Go back",
            "Is there another model of this car", "Use another model for the picture", "Choose another picture", "Change the other one", "Are there other models", "Use the model", "Select the model in the list",
        ] {
            assert_eq!(heard(text), None, "{text}");
        }
    }

    #[test]
    fn knows_who_is_meant() {
        let now = Mind::new(Company::OpenAi);
        let none = |_: Company| None;
        let keys = |c: Company| matches!(c, Company::Claude | Company::Gemini).then(|| Mind::new(c));
        assert_eq!(meant("GPT 6.2 Sol", Some(&now), &none), Meant::Same);
        assert_eq!(meant("chatgpt", Some(&now), &none), Meant::Same);
        assert!(matches!(meant("gpt luna", Some(&now), &none), Meant::New(m) if m.model == "gpt-6-luna" && m.company == Company::OpenAi));
        assert!(matches!(meant("opus", Some(&now), &keys), Meant::New(m) if m.model == "claude-opus-5-6"));
        assert!(matches!(meant("the gemini model", None, &keys), Meant::New(m) if m == Mind::new(Company::Gemini)));
        assert_eq!(meant("opus", Some(&now), &none), Meant::NotYet(Company::Claude));
        assert_eq!(meant("grok", Some(&now), &keys), Meant::NotYet(Company::Grok));
        assert_eq!(meant("banana", Some(&now), &keys), Meant::Nobody);
        assert_eq!(meant("claude login", Some(&now), &none), Meant::NotYet(Company::Claude));
        // There is no other way to Claude than with a key.
        assert!(matches!(meant("claude login", Some(&now), &|c| (c == Company::Claude).then(|| Mind::new(c).with("claude-opus-5-6"))), Meant::New(m) if m.company == Company::Claude && m.model == "claude-opus-5-6"));
        assert_eq!(meant("claude login", Some(&Mind::new(Company::Claude)), &keys), Meant::Same);
        // The plan comes before the key, unless the key is in use or asked for.
        let both = |c: Company| c.twin().is_some().then(|| Mind::new(c).with("gpt-6-sol"));
        let key = |c: Company| both(c).filter(|m| !m.company.signs_in());
        let claude = Mind::new(Company::Claude);
        for (name, now, ready, to) in [
            ("chatgpt", Some(&claude), &both as &dyn Fn(Company) -> Option<Mind>, Company::Plan), ("chatgpt", None, &key, Company::OpenAi), ("gpt 6 sol", Some(&claude), &both, Company::Plan),
            ("chatgpt key", Some(&claude), &both, Company::OpenAi), ("chatgpt plan", Some(&now), &both, Company::Plan),
        ] {
            assert!(matches!(meant(name, now, ready), Meant::New(m) if m.company == to && m.model == "gpt-6-sol"), "{name}");
        }
        assert_eq!((meant("chatgpt", Some(&claude), &none), meant("chatgpt key", None, &none)), (Meant::NotYet(Company::Plan), Meant::NotYet(Company::OpenAi)));
        assert_eq!((meant("chatgpt", Some(&now), &both), meant("chatgpt plan", Some(&Mind::new(Company::Plan)), &both)), (Meant::Same, Meant::Same));
        // Nobody pays for a key because their plan has signed them out.
        let to = |name: &str, now: Option<&Mind>, had_plan: bool| match without_surprise(meant(name, now, &key), name, now, if had_plan { &[Company::Plan] } else { &[] }) {
            Meant::New(m) => Ok(m.company),
            m => Err(m),
        };
        for name in ["chatgpt", "gpt 6 luna"] {
            for other in [None, Some(&claude)] {
                assert_eq!((to(name, other, true), to(name, other, false)), (Err(Meant::NotYet(Company::Plan)), Ok(Company::OpenAi)), "{name}");
            }
        }
        assert_eq!((to("chatgpt key", None, true), to("gpt 6 luna", Some(&now), true)), (Ok(Company::OpenAi), Ok(Company::OpenAi)));
        // Others sell the same models, and a model on this PC costs nothing.
        for (name, c, plan) in [("gpt", Company::OpenRouter, true), ("openai", Company::Groq, true), ("gpt 6 sol", Company::OpenRouter, true), ("openrouter", Company::OpenRouter, false), ("gpt oss 120b", Company::Groq, false), ("groq", Company::Groq, false), ("claude", Company::Claude, false)] {
            let only = |x: Company| (x == c).then(|| Mind::new(x));
            assert_eq!(without_surprise(meant(name, None, &only), name, None, &[Company::Plan]) == Meant::NotYet(Company::Plan), plan, "{name}");
            assert!(matches!(without_surprise(meant(name, None, &only), name, Some(&Mind::new(c)), &[Company::Plan]), Meant::New(m) if m.company == c), "{name}");
        }
        // Of those that have the same model, its own company comes first.
        let two = |c: Company| matches!(c, Company::Claude | Company::OpenRouter).then(|| Mind::new(c));
        for (name, now) in [("opus", Some(&now)), ("opus", None), ("claude", Some(&now)), ("claude login", Some(&Mind::new(Company::OpenRouter)))] {
            assert!(matches!(meant(name, now, &two), Meant::New(m) if m.company == Company::Claude), "{name}");
        }
        // The user has a server at home.
        let home = Mind { address: "http://127.0.0.1:8888/v1".into(), ..Mind::new(Company::Other).with("my/gemma-e4b") };
        assert_eq!(meant("local model", Some(&now), &|c| (c == Company::Other).then(|| home.clone())), Meant::New(home));
        let sonnet = Mind::new(Company::Claude);
        assert!(matches!(meant("claude haiku", Some(&sonnet), &none), Meant::New(m) if m.model == "claude-haiku-5-5"));
        // The words in the name of an id.
        let router = Mind::new(Company::OpenRouter);
        assert!(matches!(meant("gemini", Some(&router), &keys), Meant::New(m) if m.company == Company::OpenRouter && m.model.starts_with("google/gemini")));
    }

    #[test]
    fn finds_a_model_by_its_size() {
        let ids: Vec<String> = ["qwen3.5:4b", "qwen3.5:9b", "gemma-3-27b-it", "nomic-embed-text", "llama3.2:1b"].map(String::from).into();
        let of = |w: &str| of_size(w, &ids, "qwen3.5:9b");
        assert_eq!((of("9b"), of("4b"), of("biggest"), of("smallest")), (Some("qwen3.5:9b"), Some("qwen3.5:4b"), Some("gemma-3-27b-it"), Some("llama3.2:1b")));
        assert_eq!((of("bigger"), of("smaller"), of("26b"), of("14b"), of("opus")), (Some("gemma-3-27b-it"), Some("qwen3.5:4b"), Some("gemma-3-27b-it"), None, None));
        assert_eq!((size("qwen3.5:35b-a3b"), size("gpt-6"), size("gemma-4-e4b")), (Some(35.0), None, Some(4.0)));
    }

    #[test]
    fn finds_the_nearest_effort() {
        let mut m = Mind::new(Company::Claude);
        assert_eq!((effort(&m, "more").unwrap(), effort(&m, "less").unwrap(), effort(&m, "minimal").unwrap()), ("medium".into(), "low".into(), "low".into()));
        m.effort = "max".into();
        assert_eq!((effort(&m, "more").unwrap(), effort(&m, "less").unwrap()), ("max".into(), "xhigh".into()));
        assert_eq!(effort(&Mind::new(Company::Grok), "max").as_deref(), Some("medium"));
        assert_eq!(effort(&Mind::new(Company::Claude).with("claude-haiku-4-5"), "high"), None);
        assert_eq!(who(&m), "Claude Sonnet 5.6 from Anthropic, with max effort");
        assert_eq!((who(&Mind::new(Company::Plan)), who(&Mind::new(Company::OpenAi))), ("GPT-6.2 Sol from OpenAI on your ChatGPT plan, with low effort".into(), "GPT-6.2 Sol from OpenAI, with low effort".into()));
        assert_eq!(who(&Mind::new(Company::Ollama)), "Qwen3.5:4b on this PC");
        assert!(yourself(&m).contains("Efforts to choose from: low, medium") && yourself(&m).contains("claude-opus-5-6"));
    }

    #[test]
    fn reads_places() {
        for (text, to) in [("screen below", Spot::Screen(0, 1)), ("other screen", Spot::OtherScreen), ("bottom right", Spot::Here(1, 1)), ("middle", Spot::Home), ("left", Spot::Here(-1, 0))] {
            assert_eq!(spot(&text.split(' ').collect::<Vec<_>>()), Some(to), "{text}");
        }
        assert_eq!(spot(&["somewhere"]), None);
    }
}
