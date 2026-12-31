//! Autumn's voice. Sentences are made on a thread of their own, often before
//! they are needed, and can be silenced at any moment. Nothing leaves the PC.
use crate::butler;
use crate::mic::id;
use crate::packs::Pack;
use crate::person::{self, Person, Tuning};
use crate::store;
use crate::tongue::{self, Sound, Tongue, french, hindi, punjabi, spanish, tr};
use anyhow::{Context, Result, ensure};
use sherpa_onnx::{GenerationConfig, OfflineTts, OfflineTtsConfig, OfflineTtsKokoroModelConfig, OfflineTtsModelConfig};
use std::cell::OnceCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};
use windows::Media::SpeechSynthesis::{SpeechAppendedSilence, SpeechSynthesizer, VoiceGender, VoiceInformation};
use windows::Storage::Streams::DataReader;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
use windows::core::HSTRING;

/// Samples per second, whatever the loudspeakers use. Windows converts them.
const RATE: u32 = 24_000;
/// In units of 100 nanoseconds. Short, so that silence comes quickly.
const BUFFER: i64 = 400_000;
/// The loudspeakers are let go after this long, so that the PC can sleep.
const IDLE: Duration = Duration::from_secs(8);
/// Loudspeakers that were just opened, above all by Bluetooth, swallow the
/// first moment.
const WARM_UP: usize = RATE as usize / 8;
/// Its last words may still be in the air for this long.
const ECHO: u64 = 400;

/// The files of the natural voice, in the folder `.wingman\voice`, and how long
/// they are. This is Kokoro-82M 1.0, as sherpa-onnx offers it.
const FILES: [(&str, u64); 3] = [("model.onnx", 325_560_556), ("voices.bin", 28_200_960), ("tokens.txt", 687)];
/// So many voices are in that file.
const SPEAKERS: i32 = 54;
/// It is a little too quiet by itself.
const GAIN: f32 = 1.8;
/// Nobody should have to wait for these, so they are made only once for every
/// voice. If one of the voices changes, its folder needs another name.
fn ready_folder(person: Person, tongue: Tongue) -> String {
    match (person, tongue) {
        (Person::Autumn, Tongue::English) => "ready-1".into(),
        (Person::Autumn, t) => format!("ready-2-autumn-{}", t.id()),
        (Person::Jarvis, t) => format!("ready-3-jarvis-{}", t.id()),
    }
}
const PHRASES: &[&str] = &[
    "Yes?", "Any time.", "One moment.", "Still working on it.", "I'm listening.", "Sorry, that didn't work.", "Good morning. I'm listening.",
    "Good afternoon. I'm listening.", "Good evening. I'm listening.", "I'm here when you call me by my name.", "Good night.", "Let me check.", "Thank you.",
    "May I do that? Please click Allow, or say no.", "Please click Allow, or say no.",
];

struct Job {
    /// 0: only prepare it.
    turn: u64,
    /// The number of the text, or 0.
    id: u64,
    /// In the language of the user. Nothing, if only the voice is another one.
    text: String,
}

/// A text that is not said to its end yet.
struct Left {
    id: u64,
    /// As it was given to be said, in English if these are her own words.
    text: Arc<str>,
    /// As it is said.
    shown: Arc<str>,
}

#[derive(Default)]
struct Clip {
    turn: u64,
    id: u64,
    samples: Arc<[f32]>,
    /// The part of the text that can be heard in it, in bytes.
    from: f32,
    to: f32,
    /// Nothing more belongs to this text.
    end: bool,
}

static JOBS: OnceLock<Sender<Job>> = OnceLock::new();
static CLIPS: OnceLock<Sender<Clip>> = OnceLock::new();
/// The number of the sentence that may be heard now. Older ones fall silent.
static TURN: AtomicU64 = AtomicU64::new(1);
static LEVEL: AtomicU32 = AtomicU32::new(0);
/// When it was last heard, in milliseconds since `BEGIN`.
static HEARD: AtomicU64 = AtomicU64::new(0);
static BEGIN: LazyLock<Instant> = LazyLock::new(Instant::now);
static SAID: Mutex<VecDeque<(Instant, String)>> = Mutex::new(VecDeque::new());
/// What is still to be said, or was not heard to its end yet.
static LEFT: Mutex<VecDeque<Left>> = Mutex::new(VecDeque::new());
static NUMBER: AtomicU64 = AtomicU64::new(1);
/// The number of the text that is being said, and up to which byte.
static SPOT: Mutex<(u64, f32)> = Mutex::new((0, 0.0));
/// There are no loudspeakers that work.
static MUTE: AtomicBool = AtomicBool::new(false);
/// There is no voice, so her words are there to be read.
static DUMB: AtomicBool = AtomicBool::new(false);
/// Her own voices are here and speak every language, or else one of Windows does
/// what it can. Before that is known, the best is hoped for.
static OWN: AtomicBool = AtomicBool::new(true);
/// Whether Windows has a voice for a language.
static WINDOWS: Mutex<Vec<(Tongue, bool)>> = Mutex::new(Vec::new());
static UNHEARD: Mutex<Option<(Instant, String)>> = Mutex::new(None);
/// What was said to its end last.
static LAST: Mutex<Option<String>> = Mutex::new(None);

fn left() -> MutexGuard<'static, VecDeque<Left>> {
    LEFT.lock().unwrap_or_else(|e| e.into_inner())
}

fn now() -> u64 {
    BEGIN.elapsed().as_millis() as u64 + 1
}

/// Load the voice. Without this, everything here stays silent. `again`: the
/// program was started again after a crash.
pub fn start(again: bool) {
    let ((jobs, inbox), (clips, queue)) = (channel(), channel());
    if JOBS.set(jobs).is_err() || CLIPS.set(clips.clone()).is_err() {
        return;
    }
    std::thread::spawn(move || {
        while let Err(e) = synthesise(&inbox, &clips, again) {
            store::note_error(&format!("the voice stopped: {e:#}"));
            DUMB.store(true, Relaxed);
            left().clear();
            // Her own voices may still come.
            loop {
                match inbox.recv() {
                    Ok(job) if job.text.is_empty() && Pack::Voice.is_there() => break,
                    Ok(_) => left().clear(),
                    Err(_) => return,
                }
            }
        }
    });
    std::thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        while let Ok(first) = queue.recv() {
            let mut mixer = Mixer { clips: [first].into(), at: 0, gain: 1.0, ended: 0 };
            let mut tries = 0;
            loop {
                let began = Instant::now();
                let done = play(&mut mixer, &queue);
                if began.elapsed() > Duration::from_millis(500) {
                    tries = 8; // they worked, so others may take their place
                }
                match done {
                    Ok(true) => break,
                    Ok(false) => {} // go on with the new loudspeakers
                    Err(_) if tries > 0 => {
                        tries -= 1;
                        std::thread::sleep(Duration::from_millis(250));
                    }
                    Err(_) => {
                        // Without loudspeakers there is only text.
                        MUTE.store(true, Relaxed);
                        while queue.try_recv().is_ok() {}
                        left().clear();
                        break;
                    }
                }
            }
            LEVEL.store(0, Relaxed);
        }
    });
}

/// False if there is nothing that could say it.
fn job(turn: u64, id: u64, text: &str) -> bool {
    JOBS.get().filter(|_| !text.trim().is_empty()).is_some_and(|jobs| jobs.send(Job { turn, id, text: text.trim().to_string() }).is_ok())
}

/// Make a sentence now that will probably be said in a moment.
pub fn prepare(text: &str) {
    job(0, 0, &tr(text));
}

/// Another voice or another language was chosen.
pub fn changed() {
    if let Some(jobs) = JOBS.get() {
        let _ = jobs.send(Job { turn: 0, id: 0, text: String::new() });
    }
}

/// Say something, instead of whatever is being said.
pub fn say(text: &str) {
    stop();
    add(text);
}

/// Say something after what is being said.
pub fn add(text: &str) {
    let shown = tr(text.trim());
    let turn = TURN.load(Relaxed);
    if let Some(clips) = CLIPS.get() {
        // This opens the loudspeakers while the sentence is being made.
        let _ = clips.send(Clip { turn, ..Default::default() });
        let mut said = SAID.lock().unwrap_or_else(|e| e.into_inner());
        let from = said.back().map_or(Instant::now(), |(end, _)| (*end).max(Instant::now()));
        said.push_back((from + Duration::from_millis(500 + 75 * shown.chars().count() as u64), aloud(&spoken(&shown))));
        while said.len() > 40 {
            said.pop_front();
        }
    }
    let id = NUMBER.fetch_add(1, Relaxed);
    // Whoever says it must find it there.
    let mut left = left();
    if job(turn, id, &shown) {
        left.push_back(Left { id, text: text.trim().into(), shown: (&*shown).into() });
    }
}

/// What is being said, for the eye.
#[derive(Clone, Debug, PartialEq)]
pub struct Caption {
    pub id: u64,
    pub text: Arc<str>,
    /// So many bytes of it have been said.
    pub said: f32,
}

/// The words that are being said, or that will be in a moment.
pub fn caption() -> Option<Caption> {
    let (id, text) = left().front().map(|l| (l.id, l.shown.clone()))?;
    let spot = *SPOT.lock().unwrap_or_else(|e| e.into_inner());
    Some(Caption { id, text, said: if spot.0 == id { spot.1 } else { 0.0 } })
}

/// False if nobody can hear it, because there are no loudspeakers, or no voice.
pub fn works() -> bool {
    CLIPS.get().is_some() && !MUTE.load(Relaxed) && !DUMB.load(Relaxed) && speaks(tongue::current())
}

/// Whether there is a voice for this language.
fn speaks(t: Tongue) -> bool {
    if OWN.load(Relaxed) || (t == Tongue::Punjabi && punjabi::Voice::installed()) {
        return true;
    }
    let mut known = WINDOWS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(k) = known.iter().find(|k| k.0 == t) {
        return k.1;
    }
    let can = SpeechSynthesizer::AllVoices().is_ok_and(|all| all.into_iter().any(|v| speaks_it(&v, t)));
    known.push((t, can));
    can
}

fn speaks_it(v: &VoiceInformation, t: Tongue) -> bool {
    v.Language().is_ok_and(|l| l.to_string_lossy().to_lowercase().split('-').next() == Some(t.id()))
}

/// Fall silent at once.
pub fn stop() {
    cut();
}

/// The same, and nothing of it matters any more: she talks in another way now.
pub fn forget() {
    cut();
    *UNHEARD.lock().unwrap_or_else(|e| e.into_inner()) = None;
    *LAST.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// Returns what was not said to its end.
fn cut() -> VecDeque<String> {
    TURN.fetch_add(1, Relaxed);
    let left: VecDeque<String> = std::mem::take(&mut *left()).into_iter().map(|l| l.text.to_string()).collect();
    if let Some(now) = left.front() {
        *LAST.lock().unwrap_or_else(|e| e.into_inner()) = Some(now.clone());
    }
    // What she has not even begun to say are not her words.
    let mut said = SAID.lock().unwrap_or_else(|e| e.into_inner());
    let begun = said.len().saturating_sub(left.len().saturating_sub(1));
    said.truncate(begun);
    if let Some((end, _)) = said.back_mut() {
        *end = (*end).min(Instant::now());
    }
    left
}

/// The same, because the user has something to say. Returns what they have not
/// heard to its end, except for phrases that say nothing.
pub fn interrupt() -> Vec<String> {
    cut().into_iter().filter(|t| !PHRASES.contains(&t.as_str()) && !person::lines(person::tone()).any(|l| l == t)).collect()
}

/// Let Claude know that they have missed this.
pub fn missed(text: String) {
    *UNHEARD.lock().unwrap_or_else(|e| e.into_inner()) = Some((Instant::now(), text));
}

/// What was missed, only once, and only while it can still matter.
pub fn unheard() -> Option<String> {
    let text = UNHEARD.lock().unwrap_or_else(|e| e.into_inner()).take();
    text.filter(|(t, _)| t.elapsed() < Duration::from_secs(60)).map(|(_, s)| s)
}

/// The text that is being said, or was said last.
pub fn saying() -> Option<String> {
    let now = left().front().map(|l| l.text.to_string());
    now.or_else(|| LAST.lock().unwrap_or_else(|e| e.into_inner()).clone())
}

/// How loud the voice is right now, from 0 to 1, for the eye.
pub fn level() -> f32 {
    f32::from_bits(LEVEL.load(Relaxed))
}

/// True while it speaks, and for a moment after that.
pub fn speaking() -> bool {
    let last = HEARD.load(Relaxed);
    last > 0 && now() < last + ECHO
}

/// Seconds since it was heard last.
pub fn silence() -> f32 {
    match HEARD.load(Relaxed) {
        0 => f32::MAX,
        last => now().saturating_sub(last) as f32 / 1000.0,
    }
}

/// What is left of these words without those that Autumn herself has just been
/// saying, if the microphone picked them up, and whether that may still be hers:
/// misheard, or not complete yet. `faint`: hardly anything of hers gets through.
pub fn without_own(text: &str, faint: bool) -> (String, bool) {
    let said = SAID.lock().unwrap_or_else(|e| e.into_inner());
    // "Yes?" is a word of the user as well, so it counts for a moment only.
    let long = |s: &str| Duration::from_secs(if marks(s).len() < 2 { 5 } else { 60 });
    let recent = said.iter().filter(|(end, s)| end.elapsed() < long(s)).map(|(_, s)| s.as_str());
    split(&recent.collect::<Vec<_>>(), text, faint)
}

/// A text as the recogniser writes it, as far as that matters here.
fn aloud(text: &str) -> String {
    let coins = |w: &str| [('$', "dollars"), ('\u{20AC}', "euros"), ('\u{A3}', "pounds")].iter().find_map(|(c, name)| Some(format!("{} {name}", w.strip_prefix(*c)?)));
    let word = |w: &str| coins(w).unwrap_or_else(|| w.replace('%', " percent").replace('&', " and ").replace('+', " plus "));
    text.split_whitespace().map(word).collect::<Vec<_>>().join(" ")
}

fn split(said: &[&str], text: &str, faint: bool) -> (String, bool) {
    let all = said.join(" ");
    let (_, end, open) = said.iter().map(|s| own_part(s, text)).chain([own_part(&all, text)]).max_by_key(|p| p.1).unwrap_or_default();
    let rest = text[end..].trim_start_matches(|c: char| !c.is_alphanumeric());
    let (all, left) = (marks(&all), marks(rest));
    // The last word may not be complete yet.
    let same = |i: usize, w: &str| all.iter().any(|(_, s)| s == w || (i + 1 == left.len() && s.starts_with(w)));
    let known = left.iter().enumerate().filter(|(i, (_, w))| same(*i, w)).count();
    let unsure = match left.len() {
        0 => false,
        n if faint => n < 4 && known == n,
        n => open && (n < 2 || 2 * known >= n),
    };
    (rest.to_string(), unsure)
}

/// Words, and where they end. A number is one mark, however it is said: "1889",
/// "eighteen eighty nine" and "one thousand eight hundred and eighty nine".
fn marks(s: &str) -> Vec<(usize, String)> {
    const NUMBERS: &[&str] = &[
        "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve", "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen",
        "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety", "hundred", "thousand", "million", "first", "second", "third", "fifth", "eighth", "ninth", "twelfth", "twentieth",
        "thirtieth",
    ];
    let number = |w: &str| w.starts_with(|c: char| c.is_ascii_digit()) || NUMBERS.contains(&w) || w.strip_suffix("th").is_some_and(|w| NUMBERS.contains(&w));
    let mut out: Vec<(usize, String)> = Vec::new();
    // "and" or "o" came after a number, which may go on: "four hundred and
    // eight", but not "forty two and nine".
    let (mut and, mut big) = (false, false);
    for w in s.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()) {
        let end = w.as_ptr() as usize - s.as_ptr() as usize + w.len();
        let w = w.to_lowercase();
        let after = out.last().is_some_and(|l| l.1 == "#") || (and && out.len() > 1 && out[out.len() - 2].1 == "#");
        if w == "m" && let Some(l) = out.last_mut() && matches!(l.1.as_str(), "a" | "p") {
            (l.0, and) = (end, false);
            l.1.push('m');
        } else if number(&w) {
            if after {
                out.truncate(out.len() - usize::from(and));
                if let Some(l) = out.last_mut() {
                    l.0 = end;
                }
            } else {
                out.push((end, "#".into()));
            }
            and = false;
            big = matches!(w.as_str(), "hundred" | "thousand" | "million");
        } else {
            and = after && !and && (matches!(w.as_str(), "o" | "oh" | "point") || (big && w == "and"));
            out.push((end, w));
        }
    }
    out
}

/// How many words at the beginning of `heard` are words of `said` in the same
/// order, where they end, and whether more of `said` should follow. A few may
/// have been misheard. The words of somebody who begins to speak come after them.
fn own_part(said: &str, heard: &str) -> (usize, usize, bool) {
    /// So many words of `said` may be missing between two that were heard.
    const GAP: usize = 4;
    const NUMBER_BEGINS: &[&str] = &["tw", "th", "fo", "fi", "si", "se", "ei", "ni", "te", "el", "hu"];
    let said: Vec<String> = marks(said).into_iter().map(|m| m.1).collect();
    // A single word, such as "Yes", is not enough, unless she said no more.
    let need = said.len().min(2);
    let spots = marks(heard);
    let whole = heard.trim_end().len();
    let mut best = (0, 0, !said.is_empty());
    for start in 0..said.len() {
        let (mut at, mut same, mut missed) = (start, 0, 0);
        for (i, (end, w)) in spots.iter().enumerate() {
            // The last word may still be growing: "minut" becomes "minutes",
            // and "forty se" becomes "forty seven".
            let grows = i + 1 == spots.len() && *end == whole && same > 0;
            let digit = grows && w.len() > 1 && w.len() < 7 && NUMBER_BEGINS.iter().any(|b| w.starts_with(b));
            let after = at > 0 && said[at - 1] == "#";
            let fits = |s: &String| s == w || (grows && w.len() > 1 && s.starts_with(w.as_str())) || (digit && (s == "#" || (after && at > start)));
            let more = grows && after && (digit || matches!(w.as_str(), "o" | "oh") || (w == "and" && heard[..*end].to_lowercase().ends_with("d and")));
            if let Some(k) = said[at..].iter().take(GAP).position(fits) {
                at += k + 1;
                same += 1;
                missed = 0;
                if same >= need && same * 10 >= (i + 1) * 7 && same > best.0 {
                    best = (same, *end, at < said.len());
                }
            } else if more {
                same += 1;
                if same > best.0 {
                    best = (same, *end, true);
                }
            } else {
                missed += 1;
                if missed > 2 {
                    break;
                }
            }
        }
    }
    best
}

/// A text as it is said, in its own language.
fn spoken(text: &str) -> String {
    Tongue::of(text).spoken(text)
}

/// The voice that can be used here.
enum Engine {
    Natural(Box<Natural>),
    Windows(Windows),
}

/// What is made in one go.
#[derive(Clone, Debug, PartialEq)]
struct Part {
    /// For the natural voice, these are phonemes.
    sounds: String,
    tongue: Tongue,
    /// The pause after it in seconds.
    pause: f32,
    /// Where it ends in the spoken text.
    end: usize,
}
/// The voice for Punjabi, which the others have never learned. It is loaded when
/// it is needed.
type Punjabi = OnceCell<Option<punjabi::Voice>>;

fn ours(cell: &Punjabi) -> Option<&punjabi::Voice> {
    let load = || match punjabi::Voice::new() {
        Ok(v) => Some(v),
        Err(e) => {
            store::note_error(&format!("the Punjabi voice cannot be used: {e:#}"));
            None
        }
    };
    cell.get_or_init(|| punjabi::Voice::installed().then(load).flatten()).as_ref()
}

/// Parts that have been made, by whom and in which language.
type Ready = HashMap<(Person, Tongue, String), Arc<[f32]>>;

impl Engine {
    fn new(again: bool) -> Result<Self> {
        let folder = store::folder()?.join("voice");
        if folder.exists() {
            match Natural::new(folder, again) {
                Ok(n) => return Ok(Self::Natural(Box::new(n))),
                Err(e) => store::note_error(&format!("the natural voice cannot be used: {e:#}")),
            }
        }
        Ok(Self::Windows(Windows::new()?))
    }

    /// Take what was not there before. True if everything sounds different now.
    fn renew(&mut self) -> bool {
        let punjabi = match self {
            Self::Natural(n) => &mut n.punjabi,
            Self::Windows(w) => &mut w.1,
        };
        if matches!(punjabi.get(), Some(None)) {
            *punjabi = OnceCell::new();
        }
        match self {
            Self::Natural(_) => false,
            Self::Windows(_) if Pack::Voice.is_there() => match Self::new(false) {
                Ok(new @ Self::Natural(_)) => {
                    *self = new;
                    true
                }
                _ => false,
            },
            Self::Windows(_) => false,
        }
    }

    fn parts(&self, text: &str, person: Person) -> Vec<Part> {
        match self {
            Self::Natural(n) => n.parts(text, person),
            Self::Windows(_) => vec![Part { sounds: text.to_string(), tongue: Tongue::of(text), pause: 0.0, end: text.len() }],
        }
    }

    fn speak(&self, part: &Part, person: Person) -> Result<Arc<[f32]>> {
        // It is loaded with the first Punjabi sentence, and not before.
        let punjabi = match self {
            _ if part.tongue != Tongue::Punjabi => None,
            Self::Natural(n) => n.punjabi(),
            Self::Windows(w) => ours(&w.1),
        };
        let all = match (punjabi, self) {
            (Some(v), _) => {
                let tuning = person.tuning(part.tongue);
                higher(&v.speak(&part.sounds, person.masculine(), tuning.speed / tuning.pitch)?, tuning.pitch)
            }
            (None, Self::Natural(n)) => n.kokoro(&part.sounds, person.tuning(part.tongue))?,
            (None, Self::Windows(w)) => w.speak(part, person)?,
        };
        Ok(finished(trim(&all), part, person).into())
    }
}

fn synthesise(inbox: &Receiver<Job>, clips: &Sender<Clip>, again: bool) -> Result<()> {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let mut engine = Engine::new(again)?;
    OWN.store(matches!(engine, Engine::Natural(_)), Relaxed);
    DUMB.store(false, Relaxed);
    let mut ready = Ready::new();
    let mut later: VecDeque<&str> = VecDeque::new();
    let mut next = None;
    let mut who = None;
    loop {
        // Somebody else may speak from now on.
        let now = (person::current(), tongue::current());
        if who != Some((now, person::mood())) {
            who = Some((now, person::mood()));
            later = match &engine {
                Engine::Natural(n) => PHRASES.iter().copied().chain(person::lines(person::tone())).filter(|p| !n.load(p, now, &mut ready)).collect(),
                Engine::Windows(_) => VecDeque::new(),
            };
        }
        let job = match next.take().map_or_else(|| inbox.try_recv(), Ok) {
            Ok(job) => job,
            Err(TryRecvError::Disconnected) => return Ok(()),
            Err(TryRecvError::Empty) => match (later.pop_front(), &engine) {
                // There is nothing to say, so there is time for this.
                (Some(phrase), Engine::Natural(n)) => {
                    if let Err(e) = n.keep(phrase, now, &mut ready) {
                        store::note_error(&format!("a phrase could not be kept: {e:#}"));
                    }
                    continue;
                }
                _ => match inbox.recv() {
                    Ok(job) => job,
                    Err(_) => return Ok(()),
                },
            },
        };
        if job.text.is_empty() {
            // Another voice was chosen, or its files have come only now.
            if engine.renew() {
                OWN.store(true, Relaxed);
                (who, ready) = (None, Ready::new());
            }
            continue;
        }
        let current = || job.turn == 0 || TURN.load(Relaxed) == job.turn;
        if !current() {
            continue;
        }
        let speaker = person::current();
        let said = spoken(&job.text);
        let places = places(&said, &job.text);
        let mut from = 0.0;
        for part in engine.parts(&said, speaker) {
            let (pause, end) = (part.pause, part.end);
            // A sentence that is only being prepared makes way for the next.
            if next.is_none() {
                next = inbox.try_recv().ok();
            }
            if !current() || (job.turn == 0 && next.is_some()) {
                break;
            }
            let key = (speaker, part.tongue, part.sounds.clone());
            let samples = match ready.get(&key) {
                Some(s) => s.clone(),
                None => {
                    let s = match engine.speak(&part, speaker) {
                        Ok(s) => s,
                        Err(e) => {
                            store::note_error(&format!("a sentence could not be spoken: {e:#}"));
                            continue; // the next one may be all right
                        }
                    };
                    if ready.len() > 300 {
                        ready.clear();
                    }
                    ready.insert(key, s.clone());
                    s
                }
            };
            if job.turn != 0 {
                let silence = vec![0.0; (pause * RATE as f32) as usize].into();
                let to = place(&places, end);
                for (samples, from) in [(samples, from), (silence, to)] {
                    if clips.send(Clip { turn: job.turn, id: job.id, samples, from, to, end: false }).is_err() {
                        return Ok(());
                    }
                }
                from = to;
            }
        }
        let _ = clips.send(Clip { turn: job.turn, end: true, ..Default::default() });
    }
}

/// Places that belong together in the text as it is said and as it is written:
/// "It's twenty degrees" and "It's 20 \u{B0}C".
fn places(said: &str, written: &str) -> Vec<(usize, usize)> {
    let words = |s: &str| -> Vec<(usize, String)> {
        let words = s.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty());
        words.map(|w| (w.as_ptr() as usize - s.as_ptr() as usize, w.to_lowercase())).collect()
    };
    let there = words(written);
    let (mut out, mut from) = (vec![(0, 0)], 0);
    for (at, w) in words(said) {
        if let Some(i) = there[from..].iter().take(8).position(|(_, o)| *o == w) {
            out.push((at, there[from + i].0));
            from += i + 1;
        }
    }
    out.push((said.len(), written.len()));
    out
}

/// Where a place in the spoken text is in the written one.
fn place(places: &[(usize, usize)], at: usize) -> f32 {
    let i = places.partition_point(|p| p.0 <= at).clamp(1, places.len() - 1);
    let ((a, x), (b, y)) = (places[i - 1], places[i]);
    x as f32 + (y as f32 - x as f32) * ((at as f32 - a as f32) / (b as f32 - a as f32).max(1.0)).clamp(0.0, 1.0)
}

/// Without the silence before and after, except for a moment.
fn trim(all: &[f32]) -> &[f32] {
    let loud = |s: &f32| s.abs() > 0.006;
    let Some(first) = all.iter().position(loud) else { return &[] };
    let last = all.iter().rposition(loud).unwrap_or(first);
    &all[first.saturating_sub(RATE as usize / 100)..(last + 1 + RATE as usize / 16).min(all.len())]
}

/// Jarvis is heard in a small room, which may fade away after a sentence.
fn finished(all: &[f32], part: &Part, person: Person) -> Vec<f32> {
    if person != Person::Jarvis || all.is_empty() {
        return all.to_vec();
    }
    butler::polished(all, fades(&part.sounds))
}

/// Known from the sounds alone, because equal ones are made only once.
fn fades(sounds: &str) -> bool {
    sounds.trim_end().ends_with(['.', '!', '?', '\u{964}'])
}

/// Kokoro, a neural voice that sounds like a person and runs on this PC.
struct Natural {
    speech: OfflineTts,
    punjabi: Punjabi,
    /// The phonemes that it knows.
    known: HashSet<char>,
    folder: PathBuf,
    /// Whether Jarvis is in its file.
    mixed: bool,
}

impl Natural {
    fn new(folder: PathBuf, again: bool) -> Result<Self> {
        for (name, size) in FILES {
            ensure!(std::fs::metadata(folder.join(name)).is_ok_and(|m| m.len() == size), "{name} is missing or damaged");
        }
        // Broken files can end the whole program. Then the next start does
        // without them.
        let mark = folder.join("loading");
        ensure!(!again || !mark.exists(), "it ended the program the last time");
        std::fs::write(&mark, "")?;
        let file = |name: &str| Some(folder.join(name).to_string_lossy().into_owned());
        let mixed = butler::voices(&folder);
        if let Err(e) = &mixed {
            store::note_error(&format!("Jarvis has another voice: {e:#}"));
        }
        let voices = mixed.as_ref().map_or_else(|_| file(FILES[1].0), |m| Some(m.to_string_lossy().into_owned()));
        let kokoro = OfflineTtsKokoroModelConfig { model: file(FILES[0].0), voices, tokens: file(FILES[2].0), ..Default::default() };
        // One thread for every real core.
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get() / 2).clamp(2, 8) as i32;
        let model = OfflineTtsModelConfig { kokoro, num_threads: threads, ..Default::default() };
        let speech = OfflineTts::create(&OfflineTtsConfig { model, ..Default::default() }).context("its files could not be loaded")?;
        ensure!(speech.sample_rate() == RATE as i32 && speech.num_speakers() == SPEAKERS, "it is another voice");
        let tokens = std::fs::read_to_string(folder.join(FILES[2].0))?;
        let me = Self { speech, punjabi: OnceCell::new(), known: tokens.lines().filter_map(|l| l.chars().next()).collect(), folder, mixed: mixed.is_ok() };
        me.forget();
        me.kokoro("j\u{2C8}\u{25B}s.", Person::Autumn.tuning(Tongue::English))?;
        let _ = std::fs::remove_file(mark);
        Ok(me)
    }

    /// What was kept of voices that nobody has any more.
    fn forget(&self) {
        let Ok(all) = std::fs::read_dir(&self.folder) else { return };
        for f in all.flatten() {
            let name = f.file_name().to_string_lossy().into_owned();
            if ["ready-2-jarvis-", "ready-2-poppy-"].iter().any(|old| name.starts_with(old)) && f.file_type().is_ok_and(|t| t.is_dir()) {
                let _ = std::fs::remove_dir_all(f.path());
            }
        }
    }

    /// The first part is short, so that the voice begins soon. The others are
    /// made while it speaks.
    fn parts(&self, text: &str, person: Person) -> Vec<Part> {
        /// A long sentence can be divided before one of these.
        const JOINTS: [&[&str]; 5] = [
            &["and", "but", "or", "so", "because", "which", "that", "when", "while", "if", "where", "with", "for", "in", "on", "at", "from", "to"],
            &["और", "लेकिन", "या", "क्योंकि", "कि", "जो", "जब", "अगर", "तो", "ताकि"],
            &["ਅਤੇ", "ਪਰ", "ਜਾਂ", "ਕਿਉਂਕਿ", "ਕਿ", "ਜੋ", "ਜਦੋਂ", "ਜੇ", "ਤਾਂ"],
            &["y", "pero", "o", "porque", "que", "cuando", "si", "donde", "con", "para", "desde"],
            &["et", "mais", "ou", "parce", "que", "quand", "si", "où", "avec", "pour", "dans"],
        ];
        let tongue = Tongue::of(text);
        let joints = JOINTS[Tongue::ALL.iter().position(|t| *t == tongue).unwrap_or(0)];
        // Whoever speaks Punjabi reads the words themselves.
        let reads = tongue == Tongue::Punjabi && self.punjabi().is_some();
        let (mut parts, mut part, mut words) = (Vec::<Part>::new(), String::new(), 0);
        let mut at = 0;
        let cut = |part: &mut String, pause, end| Part { tongue, sounds: std::mem::take(part).trim().to_string(), pause, end };
        for t in if reads { tongue::phrases::split(text) } else { sounds(tongue, text, person) } {
            let sounds: String = if reads { t.text.clone() } else { t.phonemes.chars().filter(|c| self.known.contains(c)).collect() };
            let mark = sounds.chars().next_back().filter(|c| ".,!?;:\u{2026}\u{2014}\u{964}".contains(*c));
            let enough = if parts.is_empty() { 7 } else { 24 };
            if words >= enough && joints.contains(&t.text.to_lowercase().as_str()) {
                parts.push(cut(&mut part, 0.0, at));
                words = 0;
            }
            at += t.text.len() + usize::from(t.whitespace);
            words += usize::from(if reads { sounds.chars().any(char::is_alphabetic) } else { mark.is_none() && !sounds.is_empty() });
            part += &sounds;
            if t.whitespace {
                part.push(' ');
            }
            let (ends, pauses) = (matches!(mark, Some('.' | '!' | '?' | '\u{964}')), mark.is_some());
            if words > 0 && ((pauses && words >= if parts.is_empty() { 4 } else { 14 }) || (ends && words >= 6)) {
                parts.push(cut(&mut part, if ends { 0.3 } else { 0.1 }, at));
                words = 0;
            }
        }
        // Very short parts sound worse, and marks alone are nothing.
        match parts.last_mut() {
            Some(last) if words < 3 => last.sounds = format!("{} {}", last.sounds, part.trim()).trim().to_string(),
            _ if words > 0 => parts.push(cut(&mut part, 0.0, at)),
            _ => {}
        }
        if let Some(last) = parts.last_mut() {
            (last.pause, last.end) = (0.0, text.len());
        }
        // The room that fades away is part of the pause.
        for p in parts.iter_mut().filter(|p| person == Person::Jarvis && p.pause > 0.0 && fades(&p.sounds)) {
            p.pause = (p.pause - butler::TAIL).max(0.0);
        }
        parts
    }

    fn punjabi(&self) -> Option<&punjabi::Voice> {
        ours(&self.punjabi)
    }

    fn speak(&self, part: &Part, person: Person) -> Result<Vec<f32>> {
        let tuning = person.tuning(part.tongue);
        let all = match self.punjabi().filter(|_| part.tongue == Tongue::Punjabi) {
            Some(v) => higher(&v.speak(&part.sounds, person.masculine(), tuning.speed / tuning.pitch)?, tuning.pitch),
            None => self.kokoro(&part.sounds, tuning)?,
        };
        Ok(finished(trim(&all), part, person))
    }

    fn kokoro(&self, sounds: &str, tuning: Tuning) -> Result<Vec<f32>> {
        let config = GenerationConfig { sid: if self.mixed { tuning.speaker } else { butler::plain(tuning.speaker) }, speed: tuning.speed / tuning.pitch, silence_scale: 1.0, phoneme_codepoints: Some(vec![sounds.chars().map(|c| c as i32).collect()]), ..Default::default() };
        let all = self.speech.generate_with_config("-", &config, None::<fn(&[f32], f32) -> bool>).context("a sentence could not be spoken")?;
        let all: Vec<f32> = all.samples().iter().map(|s| (s * GAIN * tuning.gain).clamp(-1.0, 1.0)).collect();
        Ok(higher(&all, tuning.pitch))
    }

    fn file(&self, phrase: &str, who: (Person, Tongue)) -> PathBuf {
        let name: String = phrase.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
        self.folder.join(ready_folder(who.0, who.1)).join(name.trim_matches('_').to_string() + ".pcm")
    }

    /// Take a phrase from the disk. False if it is not there.
    fn load(&self, phrase: &str, who: (Person, Tongue), ready: &mut Ready) -> bool {
        let Ok(bytes) = std::fs::read(self.file(phrase, who)) else { return false };
        let samples: Vec<f32> = bytes.chunks_exact(2).map(|b| f32::from(i16::from_le_bytes([b[0], b[1]])) / 32768.0).collect();
        match self.parts(&spoken(&tr(phrase)), who.0).pop() {
            Some(part) if !samples.is_empty() => {
                ready.insert((who.0, part.tongue, part.sounds), samples.into());
                true
            }
            _ => false,
        }
    }

    /// Make a phrase and put it on the disk.
    fn keep(&self, phrase: &str, who: (Person, Tongue), ready: &mut Ready) -> Result<()> {
        // The other accent is only for as long as the right voice is missing.
        if who.1 == Tongue::Punjabi && self.punjabi().is_none() {
            return Ok(());
        }
        // And the other man is only there as long as his mix cannot be made.
        if who.0 == Person::Jarvis && !self.mixed {
            return Ok(());
        }
        if let [part] = &self.parts(&spoken(&tr(phrase)), who.0)[..] {
            let samples = self.speak(part, who.0)?;
            std::fs::create_dir_all(self.folder.join(ready_folder(who.0, who.1)))?;
            std::fs::write(self.file(phrase, who), samples.iter().flat_map(|s| ((s * 32767.0) as i16).to_le_bytes()).collect::<Vec<u8>>())?;
            ready.insert((who.0, part.tongue, part.sounds.clone()), samples.into());
        }
        Ok(())
    }
}

/// The words of a text in this language, with the phonemes of Kokoro.
fn sounds(tongue: Tongue, text: &str, person: Person) -> Vec<Sound> {
    match tongue {
        Tongue::English if person == Person::Jarvis => tongue::british_sounds(text),
        Tongue::English => tongue::english_sounds(text),
        Tongue::Hindi => hindi::sounds(text),
        // Without the other voice, she says it with a Hindi accent.
        Tongue::Punjabi => punjabi::sounds(text),
        Tongue::Spanish => spanish::sounds(text),
        Tongue::French => french::sounds(text),
    }
}

/// The same sound as if somebody smaller had made it: everything is higher and
/// shorter by this factor. What nobody could hear any more is taken out first.
fn higher(s: &[f32], by: f32) -> Vec<f32> {
    /// So many samples on each side are looked at.
    const REACH: isize = 12;
    if (by - 1.0).abs() < 0.001 {
        return s.to_vec();
    }
    let top = f64::from(1.0 / by.max(1.0)) * 0.97;
    let sinc = |x: f64| if x.abs() < 1e-9 { 1.0 } else { (std::f64::consts::PI * x).sin() / (std::f64::consts::PI * x) };
    (0..(s.len() as f64 / f64::from(by)) as usize)
        .map(|i| {
            let at = i as f64 * f64::from(by);
            let near = at as isize;
            let (mut sum, mut all) = (0.0, 0.0);
            for k in near - REACH + 1..=near + REACH {
                let x = k as f64 - at;
                let w = sinc(x * top) * (0.5 + 0.5 * (std::f64::consts::PI * x / REACH as f64).cos());
                all += w;
                sum += w * f64::from(usize::try_from(k).ok().and_then(|k| s.get(k)).copied().unwrap_or(0.0));
            }
            (sum / all) as f32
        })
        .collect()
}

/// For tests: what is heard when this person says this in the chosen language,
/// with 24,000 samples per second.
pub struct Studio(Box<Natural>);

impl Studio {
    pub fn new() -> Result<Self> {
        Ok(Self(Box::new(Natural::new(store::folder()?.join("voice"), false)?)))
    }

    pub fn say(&self, text: &str, person: Person) -> Result<Vec<f32>> {
        let mut all = Vec::new();
        for part in self.0.parts(&spoken(text), person) {
            all.extend_from_slice(&self.0.speak(&part, person)?);
            all.resize(all.len() + (part.pause * RATE as f32) as usize, 0.0);
        }
        Ok(all)
    }

    /// Phonemes of Kokoro, with any of its voices.
    pub fn hum(&self, phonemes: &str, tuning: Tuning) -> Result<Vec<f32>> {
        self.0.kokoro(phonemes, tuning)
    }

    /// The parts in which a text is made: their phonemes, or their words.
    pub fn parts(&self, text: &str, person: Person) -> Vec<String> {
        self.0.parts(&spoken(text), person).into_iter().map(|p| p.sounds).collect()
    }
}

/// A voice that comes with Windows.
struct Windows(SpeechSynthesizer, Punjabi);

impl Windows {
    fn new() -> Result<Self> {
        let s = SpeechSynthesizer::new()?;
        // The last one that is there.
        for wanted in ["Microsoft Hazel", "Microsoft Susan", "Microsoft Zira"] {
            for v in SpeechSynthesizer::AllVoices()? {
                if v.DisplayName()? == wanted {
                    s.SetVoice(&v)?;
                }
            }
        }
        // Nobody would understand a German voice that reads English, so `speak`
        // looks for one that fits.
        s.Options()?.SetAppendedSilence(SpeechAppendedSilence::Min)?;
        Ok(Self(s, OnceCell::new()))
    }

    /// Silence, if Windows has no voice for this language.
    fn speak(&self, part: &Part, person: Person) -> Result<Vec<f32>> {
        let gender = if person.masculine() { VoiceGender::Male } else { VoiceGender::Female };
        let speaks = |v: &VoiceInformation| speaks_it(v, part.tongue);
        let fits = |v: &VoiceInformation| speaks(v) && v.Gender().is_ok_and(|g| g == gender);
        if !self.0.Voice().is_ok_and(|v| fits(&v)) {
            let all: Vec<VoiceInformation> = SpeechSynthesizer::AllVoices()?.into_iter().collect();
            let Some(v) = all.iter().find(|v| fits(v)).or_else(|| all.iter().find(|v| speaks(v))) else { return Ok(Vec::new()) };
            self.0.SetVoice(v)?;
        }
        let wave = self.0.SynthesizeTextToStreamAsync(&HSTRING::from(&part.sounds))?.join()?;
        let size = wave.Size()? as u32;
        let reader = DataReader::CreateDataReader(&wave.GetInputStreamAt(0)?)?;
        reader.LoadAsync(size)?.join()?;
        let mut bytes = vec![0; size as usize];
        reader.ReadBytes(&mut bytes)?;
        let (rate, samples) = read_wave(&bytes).context("Windows made an unknown kind of recording")?;
        Ok(resample(&samples, rate, RATE))
    }
}

/// Samples per second, and the samples of a mono recording with 16 bits.
fn read_wave(b: &[u8]) -> Option<(u32, Vec<f32>)> {
    let number = |at: usize| Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?));
    let (mut at, mut rate) = (12, 0);
    while let Some(size) = number(at + 4) {
        let data = b.get(at + 8..)?;
        match b.get(at..at + 4)? {
            b"fmt " => {
                rate = number(at + 12)?;
                let plain = data.get(..4)? == [1, 0, 1, 0] && data.get(14..16)? == [16, 0];
                plain.then_some(())?;
            }
            b"data" => {
                let data = &data[..(size as usize).min(data.len())];
                return (rate > 0).then(|| (rate, data.chunks_exact(2).map(|c| f32::from(i16::from_le_bytes([c[0], c[1]])) / 32768.0).collect()));
            }
            _ => {}
        }
        at += 8 + (size as usize).next_multiple_of(2);
    }
    None
}

fn resample(s: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to || s.is_empty() {
        return s.to_vec();
    }
    let step = f64::from(from) / f64::from(to);
    (0..(s.len() as f64 / step) as usize)
        .map(|i| {
            let at = i as f64 * step;
            let (a, part) = (s[at as usize], at.fract() as f32);
            let b = s.get(at as usize + 1).copied().unwrap_or(a);
            a + (b - a) * part
        })
        .collect()
}

/// What is being played, one sample after the other.
#[derive(Default)]
struct Mixer {
    clips: VecDeque<Clip>,
    at: usize,
    gain: f32,
    /// How many texts have been said to their end.
    ended: usize,
}

impl Mixer {
    /// Clips that belong to an older turn fade out within 10 milliseconds.
    fn next(&mut self, turn: u64) -> f32 {
        while let Some(c) = self.clips.front() {
            // What has not begun by then is not said at all.
            if self.at >= c.samples.len() || self.gain <= 0.0 || (self.at == 0 && c.turn != turn) {
                self.ended += usize::from(c.end && c.turn == turn);
                self.clips.pop_front();
                (self.at, self.gain) = (0, 1.0);
                continue;
            }
            if c.turn != turn {
                self.gain -= 1.0 / (RATE as f32 / 100.0);
            }
            let s = c.samples[self.at] * self.gain.max(0.0);
            self.at += 1;
            return s;
        }
        0.0
    }

    /// The number of the text that is being said, and up to which byte.
    fn spot(&self) -> Option<(u64, f32)> {
        let c = self.clips.front().filter(|c| c.id != 0)?;
        Some((c.id, c.from + (c.to - c.from) * (self.at as f32 / c.samples.len().max(1) as f32)))
    }
}

struct Event(HANDLE);

impl Drop for Event {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// Open the loudspeakers and play until there has been nothing to say for a
/// while. False if others are in use now, and there is more to say.
fn play(mixer: &mut Mixer, queue: &Receiver<Clip>) -> Result<bool> {
    unsafe {
        let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let device = all.GetDefaultAudioEndpoint(eRender, eConsole)?;
        let client: IAudioClient = device.Activate(CLSCTX_ALL, None)?;
        let format = WAVEFORMATEX { wFormatTag: 3, nChannels: 1, nSamplesPerSec: RATE, nAvgBytesPerSec: RATE * 4, nBlockAlign: 4, wBitsPerSample: 32, cbSize: 0 };
        let flags = AUDCLNT_STREAMFLAGS_EVENTCALLBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
        client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, BUFFER, 0, &format, None)?;
        let event = Event(CreateEventW(None, false, false, None)?);
        client.SetEventHandle(event.0)?;
        let writer: IAudioRenderClient = client.GetService()?;
        let size = client.GetBufferSize()?;
        let mut silence = WARM_UP;
        let (mut last, mut looked) = (Instant::now(), Instant::now());
        client.Start()?;
        while last.elapsed() < IDLE {
            WaitForSingleObject(event.0, 100);
            mixer.clips.extend(queue.try_iter());
            let free = size - client.GetCurrentPadding()?;
            if free == 0 {
                continue;
            }
            let turn = TURN.load(Relaxed);
            let out = std::slice::from_raw_parts_mut(writer.GetBuffer(free)?.cast::<f32>(), free as usize);
            let mut sum = 0.0;
            for s in out.iter_mut() {
                *s = if silence > 0 { 0.0 } else { mixer.next(turn) };
                silence = silence.saturating_sub(1);
                sum += *s * *s;
            }
            writer.ReleaseBuffer(free, 0)?;
            MUTE.store(false, Relaxed);
            for _ in 0..std::mem::take(&mut mixer.ended) {
                let text = left().pop_front().map(|l| l.text.to_string());
                *LAST.lock().unwrap_or_else(|e| e.into_inner()) = text;
            }
            if let Some(spot) = mixer.spot() {
                *SPOT.lock().unwrap_or_else(|e| e.into_inner()) = spot;
            }
            let loud = (sum / free as f32).sqrt();
            if loud > 0.001 {
                HEARD.store(now(), Relaxed);
            }
            LEVEL.store((loud * 5.0).min(1.0).to_bits(), Relaxed);
            if !mixer.clips.is_empty() || silence > 0 {
                last = Instant::now();
            }
            // Somebody may put on a headset, or take it off. The microphone looks
            // once a second, and must not take her for the user.
            if looked.elapsed() > Duration::from_millis(500) {
                looked = Instant::now();
                if all.GetDefaultAudioEndpoint(eRender, eConsole).is_ok_and(|d| id(&d) != id(&device)) {
                    let _ = client.Stop();
                    return Ok(mixer.clips.is_empty());
                }
            }
        }
        let _ = client.Stop();
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_its_own_words() {
        let said = "I opened Paint and drew a hut for you.";
        let left = |s: &str| split(&[said], s, false).0;
        for s in ["opened paint and drew a hut", "I opened paint and true a hut for you", "a hut for you", "drew a hut"] {
            assert_eq!(left(s), "", "{s}");
        }
        for s in ["Stop", "open Chrome and search for a hut", "now draw a tree", "Yes", "hut", ""] {
            assert_eq!(left(s), s, "{s}");
        }
        // Somebody speaks while Autumn does.
        assert_eq!(left("I opened Paint and drew a hut now make it red"), "now make it red");
        assert_eq!(left("Paint and drew a stop"), "stop");
        // A single word is hers only if she has said no other.
        assert_eq!((own_part("Yes?", "Yes").1, own_part("Yes, I opened Paint.", "Yes").1, own_part("Yes?", "Yes, open Paint").1), (3, 0, 3));
    }

    #[test]
    fn knows_what_may_be_its_own() {
        let said = ["Spotify is a music service from Sweden.", "It has 87% of the market, for $25 a year."].map(aloud);
        let both = |s: &str, faint| split(&said.iter().map(String::as_str).collect::<Vec<_>>(), s, faint);
        let split = |s: &str| both(s, false);
        // One word, or known words that were heard in the wrong place.
        for s in ["Spatify", "Spatify is", "Sweden", "Service music"] {
            assert!(split(s).1, "{s}");
        }
        for s in ["Open the window", "Now make it red", "Spotify is a music service open Paint now"] {
            assert!(!split(s).1 && !split(s).0.is_empty(), "{s}");
        }
        // Nothing more of hers can follow.
        assert_eq!(split("It has eighty seven percent of the market for twenty five dollars a year thanks"), ("thanks".into(), false));
        assert_eq!(split("It has eighty seven percent"), (String::new(), false));
        assert_eq!(split(""), (String::new(), false));
        // If hardly anything gets through, only words of hers are hers.
        assert!(both("Sweden", true).1 && both("market", true).1 && !both("Yes", true).1 && !both("Open the window", true).1);
    }

    #[test]
    fn knows_its_own_numbers() {
        let rest = |said: &str, heard: &str| split(&[&aloud(&spoken(said))], heard, false).0;
        // What the recogniser writes, and how a sentence grows.
        for (said, heard) in [
            ("It's 4:30 PM.", &["It's four", "It's four thir", "It's four thirty", "It's four thirty PM"][..]),
            ("Good morning. It's 9:05 AM.", &["Good morning", "It's nine o", "It's nine o five", "It's nine oh five AM", "It's nine o five a.m."]),
            ("87 percent, and it's not charging.", &["Eighty seven perc", "Eighty seven percent and it's not charging"]),
            ("Your 10 minutes are over.", &["Your ten", "Your ten minut", "Your ten minutes are over"]),
            ("It is 408.", &["It is", "It is four hundred", "It is four hundred and", "It is four hundred and eight"]),
            ("It was built in 1889.", &["It was built in eighteen eighty nine", "It was built in one thousand eight hundred and eighty nine"]),
            ("It's Sunday, December 27.", &["It's Sunday, December", "It's Sunday, December twenty se", "It's Sunday, December twenty seventh"]),
            ("Twelve.", &["Twelve"]), ("42.", &["Forty two"]), ("Canberra is the capital of Australia.", &["Canberra is the capital of Austral"]),
        ] {
            for h in heard {
                assert_eq!(rest(said, h), "", "{said}: {h}");
            }
        }
        for (said, heard, user) in [
            ("It is 408.", "It is four hundred and eight thank you", "thank you"),
            ("Shall I delete it?", "Yes", "Yes"),
            ("Shall I delete it?", "Shall I delete it no", "no"),
            ("One or two?", "Two", "Two"),
            ("It was built in 1889.", "Nineteen", "Nineteen"),
            ("Your 10 minutes are over.", "Set another timer for five minutes", "Set another timer for five minutes"),
            ("It is 23 degrees and sunny in Boston today.", "It is twenty three degrees and sunny in Boston today and tomorrow", "and tomorrow"),
            ("How long should the timer be?", "Ten minutes", "Ten minutes"),
            ("I set a timer for 10 minutes.", "Make it twenty minutes", "Make it twenty minutes"),
            ("42.", "Forty two and what is seven times nine", "and what is seven times nine"),
        ] {
            assert_eq!(rest(said, heard), user, "{said}: {heard}");
        }
    }

    #[test]
    fn falls_silent_softly_and_goes_on_with_the_next_sentence() {
        let clip = |turn, v: f32| Clip { turn, samples: vec![v; 1000].into(), id: turn, from: 10.0, to: 20.0, end: false };
        let end = |turn| Clip { turn, end: true, ..Default::default() };
        let mut m = Mixer { clips: [clip(1, 0.5), clip(1, 0.5), end(1), clip(3, 0.25), end(3)].into(), at: 0, gain: 1.0, ended: 0 };
        assert!((0..500).all(|_| m.next(1) == 0.5));
        assert_eq!(m.spot(), Some((1, 15.0)));
        let after: Vec<f32> = (0..1700).map(|_| m.next(3)).collect();
        assert!(after[0] > 0.49 && after[120] < 0.3 && after[1690] == 0.0);
        assert!(after.windows(2).all(|w| (w[0] - w[1]).abs() < 0.3), "no click");
        // The second sentence of the old turn is dropped as well.
        assert_eq!(after.iter().filter(|&&s| s == 0.25).count(), 1000);
        assert_eq!(m.ended, 1, "only what was said to its end counts");
    }

    #[test]
    fn knows_which_written_words_it_says() {
        let written = "It's 20 \u{B0}C in Berlin at 4:30 PM. Take an umbrella with you!";
        let said = spoken(written);
        let places = places(&said, written);
        let at = |w: &str| place(&places, said.find(w).unwrap()) as usize;
        for w in ["in Berlin", "Berlin", "Take", "umbrella", "you"] {
            assert_eq!(at(w), written.find(w).unwrap(), "{said}: {w}");
        }
        // Whatever sounds different is somewhere between its neighbours.
        let degrees = at("degrees");
        assert!(degrees > 4 && degrees < written.find("in Berlin").unwrap(), "{degrees}");
        assert_eq!(place(&places, said.len()) as usize, written.len());
        assert!((0..said.len()).all(|i| place(&places, i) <= place(&places, i + 1)));
        assert_eq!(place(&super::places("", ""), 0), 0.0);
    }

    /// Needs the files of the voice, but no loudspeakers. SOUND names a folder
    /// for the recordings.
    #[test]
    #[ignore]
    fn speaks_like_a_person() {
        let begin = Instant::now();
        let n = Natural::new(store::folder().unwrap().join("voice"), false).unwrap();
        println!("loaded in {} ms", begin.elapsed().as_millis());
        for (i, text) in [
            "Yes?", "Good evening. I'm listening.", "I opened Paint and drew a hut for you.", "It's 20 \u{B0}C in Berlin, with light rain until 5 PM. Take an umbrella with you!",
            "The weather in Berlin is cloudy with eight degrees and a little rain in the evening.", "Your timer for the pasta is done.",
        ].iter().enumerate() {
            let mut all = Vec::new();
            for part in n.parts(&spoken(text), Person::Autumn) {
                let pause = part.pause;
                let begin = Instant::now();
                let sound = n.speak(&part, Person::Autumn).unwrap();
                let sound = trim(&sound);
                println!("{i}: {} ms for {:.2} s, then {pause} s of silence: {}", begin.elapsed().as_millis(), sound.len() as f32 / RATE as f32, part.sounds);
                all.extend_from_slice(sound);
                all.resize(all.len() + (pause * RATE as f32) as usize, 0.0);
            }
            if let Ok(folder) = std::env::var("SOUND") {
                std::fs::write(format!("{folder}/{i}.pcm"), all.iter().flat_map(|s| ((s * 32767.0) as i16).to_le_bytes()).collect::<Vec<u8>>()).unwrap();
            }
        }
    }

    #[test]
    fn reads_a_recording() {
        let mut b = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0".to_vec();
        b.extend(16_000u32.to_le_bytes());
        b.extend(32_000u32.to_le_bytes());
        b.extend([2, 0, 16, 0]);
        b.extend(b"LIST\x03\0\0\0abc\0data\x04\0\0\0\x00\x40\x00\xC0");
        assert_eq!(read_wave(&b), Some((16_000, vec![0.5, -0.5])));
        assert_eq!(resample(&[0.0, 1.0], 1, 2), [0.0, 0.5, 1.0, 1.0]);
        assert_eq!(read_wave(b"RIFF"), None);
    }

    #[test]
    fn cuts_off_silence() {
        let mut s = vec![0.0; 5000];
        s.extend([0.5; 100]);
        s.extend([0.0; 9000]);
        assert_eq!(trim(&s).len(), 240 + 100 + 1500);
        assert!(trim(&[0.0; 100]).is_empty());
    }
}
