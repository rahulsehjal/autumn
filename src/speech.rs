//! Speech recognition on this PC. Sound is never saved or sent anywhere.
//! Listening goes on until it is stopped, however long nobody says anything:
//! until there is a sound, only its loudness is looked at.
use crate::ear::Ear;
use crate::mic::{Echo, Microphone, RATE, Sound};
use crate::packs::Pack;
use crate::tongue::{self, Tongue};
use crate::{attention, chat, hot, local, mend, steer, voice};
use anyhow::{Context, Result, bail};
use sherpa_onnx::{LinearResampler, OfflineRecognizer, OfflineRecognizerConfig, OnlineRecognizer, OnlineRecognizerConfig, OnlineStream};
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError, channel};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// Seconds of silence after which the words so far are worth acting on.
const PAUSE: f32 = 0.3;
/// Seconds of silence that end a sentence.
const END: f32 = 0.8;
/// The same, when the last word shows that more is coming.
const LONG_END: f32 = 2.0;
/// The same after an order that is short, clear and complete.
const QUICK_END: f32 = 0.45;
/// The same after a longer request that is understood to its last word.
const WHOLE_END: f32 = 0.5;
/// Words appear up to this much later than they are spoken.
const LAG: f32 = 0.5;
/// Sound without any new words for this long is not speech.
const STUCK: f32 = 1.5;
/// The same where other people are heard all the time.
const NOISY_STUCK: f32 = 1.0;
/// Silence that makes the recogniser give out its last words at once.
const PUSH: f32 = 0.65;

/// No request ends with one of these.
const DANGLING: &[&str] = &[
    "and", "then", "or", "but", "the", "a", "an", "my", "to", "of", "with", "from", "into", "um", "uh", "because", "if",
    "can", "could", "would", "will", "i", "want", "let's", "its", "which", "very", "some", "till", "until",
];
/// These may end one, but usually do not.
const OPEN_ENDED: &[&str] = &["in", "on", "for", "actually", "so", "wait", "no", "called", "is", "are", "at", "by", "about", "like", "also", "as", "you"];
/// These too, unless they are the name of a button, as in "press play".
const VERBS: &[&str] = &[
    "open", "run", "click", "type", "search", "find", "draw", "write", "play", "make", "create", "add", "put", "go", "show", "send", "say",
    "press", "select", "launch", "start", "close", "delete", "remove", "change", "move", "turn", "set", "come", "tell", "give", "bring", "keep", "take",
];
/// Behind "the", these stand before what they belong to.
const KINDS: &[&str] = &["upper", "lower", "new", "whole", "entire"];
/// "On the left hand side" and nothing else: what is to happen there comes next.
const PLACES: &[&str] = &["the", "left", "right", "upper", "lower", "top", "bottom", "other", "first", "second", "hand", "side", "half", "one", "monitor", "screen", "window"];
/// "And" is often no more than an "N". But here it is a key.
const KEYS: &[&str] = &["press", "hit", "type", "control", "ctrl", "shift", "alt", "letter", "key", "plus"];
/// The same in the other languages. In Hindi and Punjabi, the verb comes last,
/// so a sentence that ends with it is complete.
const HINDI: &[&str] = &[
    "और", "फिर", "या", "लेकिन", "मगर", "तो", "कि", "में", "को", "का", "की", "के", "से", "पर", "ने", "मेरा", "मेरी", "मेरे", "एक", "यह", "वह", "ताकि", "क्योंकि", "अगर", "जो", "वाला", "वाली", "वाले", "नाम", "लिए", "साथ", "अब", "अभी",
    "सकता", "सकती", "सकते", "चाहता", "चाहती", "चाहते",
];
const PUNJABI: &[&str] = &[
    "ਅਤੇ", "ਤੇ", "ਫਿਰ", "ਫੇਰ", "ਜਾਂ", "ਪਰ", "ਤਾਂ", "ਕਿ", "ਵਿੱਚ", "ਵਿਚ", "ਚ", "ਨੂੰ", "ਦਾ", "ਦੀ", "ਦੇ", "ਤੋਂ", "ਉੱਤੇ", "ਨੇ", "ਮੇਰਾ", "ਮੇਰੀ", "ਮੇਰੇ", "ਇੱਕ", "ਇਕ", "ਇਹ", "ਉਹ", "ਕਿਉਂਕਿ", "ਜੇ", "ਜੋ", "ਵਾਲਾ", "ਵਾਲੀ", "ਵਾਲੇ", "ਲਈ", "ਨਾਲ", "ਹੁਣ",
    "ਸਕਦਾ", "ਸਕਦੀ", "ਸਕਦੇ", "ਚਾਹੁੰਦਾ", "ਚਾਹੁੰਦੀ", "ਚਾਹੁੰਦੇ",
];
const SPANISH: &[&str] = &[
    "y", "e", "o", "u", "pero", "luego", "entonces", "el", "la", "los", "las", "un", "una", "unos", "unas", "mi", "mis", "tu", "a", "al", "de", "del", "con", "en", "para", "por", "que", "porque", "si", "sobre", "sin", "muy", "más",
    "quiero", "puedes", "podrías", "abre", "abrir", "busca", "buscar", "escribe", "escribir", "pon", "poner", "dibuja", "dibujar", "haz", "hacer", "cierra", "cerrar", "envía", "enviar", "este", "esta", "eh",
];
const FRENCH: &[&str] = &[
    "et", "ou", "mais", "puis", "ensuite", "alors", "le", "la", "les", "l'", "un", "une", "des", "mon", "ma", "mes", "ton", "ta", "à", "au", "aux", "de", "du", "d'", "avec", "dans", "sur", "pour", "par", "que", "qui", "parce", "si",
    "sans", "très", "plus", "je", "tu", "veux", "peux", "pourrais", "ouvre", "ouvrir", "cherche", "chercher", "écris", "écrire", "mets", "mettre", "dessine", "dessiner", "fais", "faire", "ferme", "fermer", "envoie", "envoyer", "ce", "cette", "euh",
];
/// It is worth waiting for more after these, but whole sentences end with them as
/// well: "as fast as you can", "do it now", "for me", "a little more", "what can you do".
const PERHAPS: &[&str] = &[
    "can", "could", "would", "will", "want", "some", "very",
    "फिर", "तो", "एक", "यह", "वह", "वाला", "वाली", "वाले", "नाम", "लिए", "साथ", "अब", "अभी",
    "ਫਿਰ", "ਫੇਰ", "ਤਾਂ", "ਇੱਕ", "ਇਕ", "ਇਹ", "ਉਹ", "ਵਾਲਾ", "ਵਾਲੀ", "ਵਾਲੇ", "ਲਈ", "ਨਾਲ", "ਹੁਣ",
    "luego", "entonces", "un", "una", "para", "si", "más", "quiero", "puedes", "abrir", "buscar", "escribir", "poner", "dibujar", "hacer", "cerrar", "enviar", "este", "esta", "eh",
    "ou", "puis", "ensuite", "alors", "une", "avec", "sur", "qui", "plus", "tu", "veux", "peux", "ouvrir", "chercher", "écrire", "mettre", "dessiner", "faire", "fermer", "envoyer", "euh",
];
/// Seconds of sound kept from before somebody was noticed to speak, so that
/// the first sound of the first word is not lost.
const LEAD: f32 = 0.6;
/// After this many seconds of calm, a sound without words was only a noise.
const NOISE: f32 = 1.2;
/// Sounds that go on for this long without any words are the noise of the room.
const HOPELESS: f32 = 20.0;
/// Seconds of nothing at all, not even the faintest noise, from a microphone
/// that is switched off.
const MUTED: f32 = 8.0;
/// After so much silence from the start, it is not only a quiet room.
const DEAF: f32 = 120.0;
/// What `Heard::Lost` says then. Nobody knows this for sure.
pub const SILENCE: &str = "the microphone gives only silence, so it may be switched off";
const MUTE: &str = "the microphone is muted";
/// Nobody dictates one command for this long.
const LONGEST: f32 = 60.0;
/// Seconds of sound that are looked at in one go. All of them are, one after
/// the other, even if this PC is too busy to keep up for a while. Otherwise a
/// pause would be missed.
const PIECE: f32 = 0.05;
/// Somebody who says a few words, with 16 bits per sample, for the first and for the
/// second look at a sentence. Which words do how much good was measured with short
/// orders. Spanish: 11.9 % of the letters were wrong without them, 2.1 % are with
/// them. Hindi: 5.9 and 0.8 %. French is better without them, unless nothing was heard.
fn primer(t: Tongue, again: bool) -> Option<&'static [u8]> {
    Some(match (t, again) {
        (Tongue::English, true) => include_bytes!("primers/en.pcm"), // I'm listening.
        (Tongue::Spanish, false) => include_bytes!("primers/es.pcm"), // Vamos a ver. Muy bien.
        (Tongue::Spanish, true) => include_bytes!("primers/es-again.pcm"), // Bueno, vale.
        (Tongue::Hindi, false) => include_bytes!("primers/hi.pcm"), // Chalo dekhte hain. Bahut achchha.
        (Tongue::Hindi, true) => include_bytes!("primers/hi-again.pcm"), // Achchha, theek hai.
        (Tongue::French, true) => include_bytes!("primers/fr-again.pcm"), // Merci. C'est tout.
        (Tongue::English | Tongue::French, false) | (Tongue::Punjabi, _) => return None,
    })
}
/// A sound of this length may have been a word such as "No", but not if it goes
/// on for longer than `SHORT` without any.
const SYLLABLE: f32 = 0.12;
const SHORT: f32 = 2.5;
/// A short sound without words is looked at a second time, which keeps this PC
/// busy for almost two seconds. After so many of these in vain, the room is
/// taken to be noisy, and only what the recogniser finds by itself counts.
const LOOKS: f32 = 4.0;
/// Every so many seconds, one more is allowed.
const AGAIN: f32 = 12.0;
/// A recogniser that reads all of the sound each time does so after this many
/// seconds of new sound, and never uses more than a third of the time for it.
const AFRESH: f32 = 0.4;
/// It needs some silence around the words.
const AROUND: usize = RATE as usize / 4;
/// With this much sound still waiting, there is no time for it.
const LATE: f32 = 0.6;
/// So long after Autumn's last word, it can still be in the room.
const AIR: f32 = 0.35;
/// The rest of an unwanted sentence is over after this, or else it is a noise.
const REST: f32 = 4.0;
/// Every word has the pitch of a voice in it for this long, also "Stop" from far
/// away. A whole minute of knocks, keys, wind or music has less.
const VOICED: f32 = 0.06;
/// The same for "Mm" and "Uh", which the recogniser also writes for a hum.
const HUMMED: f32 = 0.25;
/// So many words are heard in no noise, and somebody may whisper.
const WHISPER: usize = 3;
/// Nobody ends two sentences within so many seconds, and nobody goes on to end one
/// every second.
const APART: f32 = 0.6;
const QUICKLY: f32 = 3.0;
/// After so many sounds in a row without a word, she gets used to them.
const VAIN: u32 = 4;
/// Words are written down at most this long after they were spoken.
const SEEN: f32 = 0.6;
/// How often to look which windows are open, for their names.
const LOOK_AGAIN: Duration = Duration::from_secs(3);
/// How loud the loudest moments are of somebody who is understood well, in
/// decibels, and how much softer voices are raised at most.
const LOUDNESS: f32 = -20.0;
const RAISE: f32 = 30.0;
const ONSET: f32 = 10.0;
/// Whoever is louder than expected is raised less from then on. So much louder is
/// still no harm.
const SPARE: f32 = 3.0;
/// One or two words that are so much softer than the user were said by somebody
/// else. After each of them, a little softer ones count, in case the user has gone
/// away from the microphone.
const FAR: f32 = 11.0;
const FARTHER: f32 = 1.5;
/// So many seconds after her question, a soft "No" may be the answer.
const ANSWER: f32 = 12.0;

pub enum Heard {
    /// The microphone is open. True if somebody is in the middle of a sentence.
    Started(bool),
    /// There is a sound that may become a sentence.
    Sound,
    /// The sentence so far.
    Partial(String),
    /// The sentence so far, and the speaker has paused.
    Pause(String),
    /// The finished sentence. Listening goes on.
    Final(String),
    /// What was reported so far was no sentence of the user after all.
    Nothing,
    /// Nothing can be heard for now, and why. `Started` follows when it can.
    Lost(String),
    /// Listening is not possible at all.
    Failed(String),
}

static LEVEL: AtomicU32 = AtomicU32::new(0);
static VOICE: AtomicU32 = AtomicU32::new(0);
/// Whether an answer is expected, or a word such as "Stop" may come.
static EXPECTED: AtomicBool = AtomicBool::new(false);
/// For tests: how many pieces of sound the recogniser has worked on, and how many
/// seconds of sound are still waiting for it.
pub static WORK: AtomicU32 = AtomicU32::new(0);
pub static LATE_BY: AtomicU32 = AtomicU32::new(0);
/// For tests: recordings are played as fast as they are heard, and so many samples
/// were heard so far.
pub static HASTE: AtomicBool = AtomicBool::new(false);
pub static DONE: AtomicU64 = AtomicU64::new(0);
/// She may listen. While she learns to hear another language, she reads no commands.
static WANTED: AtomicBool = AtomicBool::new(false);
/// Whether everything that the PC plays is heard as well.
static OPEN: AtomicBool = AtomicBool::new(false);
static WISH: Mutex<String> = Mutex::new(String::new());

fn wish() -> MutexGuard<'static, String> {
    WISH.lock().unwrap_or_else(|e| e.into_inner())
}

/// True if other people are being heard, too: in a call, or because the
/// loudspeakers play something that Windows cannot take out.
pub fn public() -> bool {
    crate::mic::in_call() || (OPEN.load(Ordering::Relaxed) && crate::mic::playing() && !voice::speaking())
}

/// How loud it is at the microphone right now, from 0 to 1, for the eye.
pub fn level() -> f32 {
    f32::from_bits(LEVEL.load(Ordering::Relaxed))
}

/// The length in seconds of a sound that is going on and may be a voice, long
/// before there are any words.
pub fn voice() -> f32 {
    f32::from_bits(VOICE.load(Ordering::Relaxed))
}

/// Autumn is asking or working, so a short word matters even in a noisy room.
pub fn expect(answer: bool) {
    EXPECTED.store(answer, Ordering::Relaxed);
}

enum Command {
    /// Listen. If that is already going on, only the number changes, and the
    /// words so far are dropped if this is a `fresh` start.
    Start { session: u64, fresh: bool },
    /// Ignore the rest of the sentence that is being said.
    Skip,
    /// Another microphone was chosen.
    Change,
    /// Another language was chosen, or what is needed for it is there now.
    Tongue,
    Stop,
}

pub struct Listener {
    commands: Sender<Command>,
}

type Report = Box<dyn Fn(u64, Heard) + Send>;

impl Listener {
    /// Load the model in the background. `report` gets the number passed to
    /// `start`, so that late results from an earlier session can be ignored.
    /// `file` replaces the microphone with a recording, for testing.
    pub fn new(file: Option<PathBuf>, report: Report) -> Self {
        let (commands, inbox) = channel();
        let source = file.map_or(Source::Microphone, Source::Recording);
        std::thread::spawn(move || serve(inbox, source, report));
        Self { commands }
    }

    /// Use the microphone with this ID while it is there, or the best one if it
    /// is empty.
    pub fn choose(&self, microphone: &str) {
        *wish() = microphone.to_string();
        let _ = self.commands.send(Command::Change);
    }

    /// Hear the language that is chosen now.
    pub fn another_tongue(&self) {
        let _ = self.commands.send(Command::Tongue);
    }

    /// Listen until `stop`. `fresh` forgets the words so far; without it, a
    /// sentence in progress simply goes on.
    pub fn start(&self, session: u64, fresh: bool) {
        WANTED.store(true, Ordering::Relaxed);
        let _ = self.commands.send(Command::Start { session, fresh });
    }

    /// Ignore the rest of the sentence that is being said, and go on listening.
    pub fn skip(&self) {
        let _ = self.commands.send(Command::Skip);
    }

    pub fn stop(&self) {
        WANTED.store(false, Ordering::Relaxed);
        let _ = self.commands.send(Command::Stop);
    }
}

pub fn model_folder() -> Result<PathBuf> {
    folder_for(Tongue::English)
}

fn folder_for(t: Tongue) -> Result<PathBuf> {
    Ok(crate::store::folder()?.join(match Pack::of(t) {
        Pack::Punjabi => "punjabi/hear",
        Pack::Many => "speech-many",
        _ => "speech",
    }))
}

/// Whether there is what is needed to hear this language.
pub fn installed(t: Tongue) -> bool {
    let all: &[&str] = if t == Tongue::Punjabi { &WHOLE } else { &FILES };
    folder_for(t).is_ok_and(|d| all.iter().all(|f| d.join(f).is_file()))
}

const FILES: [&str; 4] = ["encoder.int8.onnx", "decoder.int8.onnx", "joiner.int8.onnx", "tokens.txt"];
const WHOLE: [&str; 2] = ["model.int8.onnx", "tokens.txt"];

pub struct Recognizer {
    kind: Reads,
    tongue: Tongue,
    /// What cuts the expected words into parts. Only the English one expects any.
    parts: Option<hot::Parts>,
    /// The expected words, ready for the next sentence.
    hot: RefCell<String>,
}

enum Reads {
    /// The sound as it comes.
    Along(OnlineRecognizer),
    /// All of it at once, so again and again while somebody speaks.
    Whole(OfflineRecognizer),
}

impl Recognizer {
    /// The one for this language.
    pub fn of(t: Tongue) -> Result<Self> {
        let dir = folder_for(t)?;
        if t != Tongue::Punjabi {
            return Self::along(&dir, t);
        }
        let file = |name: &str| dir.join(name).to_string_lossy().into_owned();
        if !installed(t) {
            bail!("the speech model for {} is not installed", t.name());
        }
        let mut c = OfflineRecognizerConfig::default();
        c.model_config.nemo_ctc.model = Some(file(WHOLE[0]));
        c.model_config.tokens = Some(file(WHOLE[1]));
        c.model_config.num_threads = 4;
        Ok(Self { kind: Reads::Whole(OfflineRecognizer::create(&c).context("the speech model could not be loaded")?), tongue: t, parts: None, hot: RefCell::default() })
    }

    /// The one for English, from this folder.
    pub fn load(dir: &Path) -> Result<Self> {
        Self::along(dir, Tongue::English)
    }

    fn along(dir: &Path, tongue: Tongue) -> Result<Self> {
        let file = |name: &str| -> Result<Option<String>> {
            let p = dir.join(name);
            if !p.is_file() {
                bail!("the speech model is missing {}", p.display());
            }
            Ok(Some(p.to_string_lossy().into_owned()))
        };
        let mut c = OnlineRecognizerConfig::default();
        c.model_config.transducer.encoder = file(FILES[0])?;
        c.model_config.transducer.decoder = file(FILES[1])?;
        c.model_config.transducer.joiner = file(FILES[2])?;
        c.model_config.tokens = file(FILES[3])?;
        c.model_config.num_threads = 3; // more are not faster
        c.enable_endpoint = false; // its pause detection cuts sentences short
        let parts = if tongue == Tongue::English { hot::Parts::read(&dir.join(FILES[3])) } else { None };
        if parts.is_some() {
            // Only this way of searching can expect words.
            c.decoding_method = Some("modified_beam_search".into());
            c.max_active_paths = 4;
            c.hotwords_score = hot::SCORE;
        }
        let one = Self { kind: Reads::Along(OnlineRecognizer::create(&c).context("the speech model could not be loaded")?), tongue, parts, hot: RefCell::default() };
        one.expect(&[]);
        Ok(one)
    }

    /// Expect these names in the next sentences. True if there is anything new.
    pub fn expect(&self, names: &[String]) -> bool {
        let Some(parts) = &self.parts else { return false };
        let new = parts.lines(hot::words(names));
        self.hot.replace(new.clone()) != new
    }

    pub fn begin(&self) -> Sentence<'_> {
        let sound = match &self.kind {
            Reads::Along(rec) => {
                let hot = self.hot.borrow();
                let stream = if hot.is_empty() { rec.create_stream() } else { rec.create_stream_with_hotwords(&hot) };
                if self.tongue != Tongue::English {
                    stream.set_option("language", self.tongue.id());
                }
                // Without a lead-in, the first sound of the first word can be lost.
                stream.accept_waveform(RATE as i32, &[0.0; RATE as usize / 2]);
                Listening::Along(rec, stream)
            }
            Reads::Whole(rec) => Listening::Whole { rec, sound: vec![0.0; AROUND], read: 0, wait: AFRESH, words: String::new() },
        };
        Sentence { sound, text: String::new(), skip: 0, still: 0.0, since: 0.0 }
    }

    /// A sentence that begins after other words. It hardly ever misses a short
    /// word, such as "Stop"; one that begins in silence misses every seventh.
    /// It takes a while until it is `ready`. `again`: for a second look.
    pub fn primed(&self, again: bool) -> Sentence<'_> {
        let s = self.begin();
        if let (Listening::Along(_, stream), Some(words)) = (&s.sound, primer(self.tongue, again)) {
            let mut sound: Vec<f32> = words.chunks_exact(2).map(|b| f32::from(i16::from_le_bytes([b[0], b[1]])) / 32768.0).collect();
            // After somebody louder, a soft voice would not be heard at all.
            let by = LOUDNESS - loudness(&sound);
            raise(&mut sound, by);
            sound.resize(sound.len() + (2.0 * PUSH * RATE as f32) as usize, 0.0);
            stream.accept_waveform(RATE as i32, &sound);
        }
        s
    }
}

/// How loud the loudest moments are, in decibels, but for a single click.
fn loudness(sound: &[f32]) -> f32 {
    let mut all: Vec<f32> = sound.chunks(RATE as usize / 50).map(|c| c.iter().map(|s| s * s).sum::<f32>() / c.len() as f32).collect();
    all.sort_by(f32::total_cmp);
    10.0 * (all.get(all.len().saturating_sub(4)).copied().unwrap_or_default() + 1e-10).log10()
}

/// Make it louder or softer by so many decibels.
fn raise(sound: &mut [f32], by: f32) {
    let by = 10f32.powf(by / 20.0);
    sound.iter_mut().for_each(|s| *s = (*s * by).clamp(-1.0, 1.0));
}

enum Listening<'a> {
    Along(&'a OnlineRecognizer, OnlineStream),
    /// So much of the sound has been read, and after so many more seconds it is
    /// read again.
    Whole { rec: &'a OfflineRecognizer, sound: Vec<f32>, read: usize, wait: f32, words: String },
}

pub struct Sentence<'a> {
    sound: Listening<'a>,
    text: String,
    /// How much of the text was there before the sentence.
    skip: usize,
    /// Seconds of audio since the text last changed.
    still: f32,
    /// The same, but only for words that came by themselves, and not because of
    /// `push`: these were spoken just now.
    since: f32,
}

impl Sentence<'_> {
    /// Add mono sound with `RATE` samples per second. Returns the text if it
    /// changed.
    pub fn hear(&mut self, samples: &[f32]) -> Option<&str> {
        match &mut self.sound {
            Listening::Along(_, stream) => stream.accept_waveform(RATE as i32, samples),
            Listening::Whole { sound, .. } => sound.extend(samples),
        }
        let before = self.read_until();
        while self.work() {}
        self.since += samples.len() as f32 / RATE as f32;
        let now = self.words()?;
        if now == self.text {
            // Words that were not looked for yet are not missing.
            let new = match (before, self.read_until()) {
                (Some(before), Some(now)) => now - before,
                _ => samples.len(),
            };
            self.still += new as f32 / RATE as f32;
            return None;
        }
        (self.still, self.since) = (0.0, 0.0);
        self.text = now;
        Some(self.text())
    }

    /// Keep the last moments of a sound for later, if it is read as a whole.
    fn wait(&mut self, samples: &[f32]) -> bool {
        let Listening::Whole { sound, read: 0, .. } = &mut self.sound else { return false };
        sound.extend(samples);
        let old = sound.len().saturating_sub(AROUND + (LEAD * RATE as f32) as usize);
        sound.drain(AROUND..AROUND + old);
        true
    }

    /// How much of the sound has been read, if it is read as a whole.
    fn read_until(&self) -> Option<usize> {
        match &self.sound {
            Listening::Along(..) => None,
            Listening::Whole { read, .. } => Some((*read).max(AROUND)),
        }
    }

    fn words(&self) -> Option<String> {
        Some(match &self.sound {
            // The one for several languages puts two spaces after a sentence.
            Listening::Along(rec, stream) => rec.get_result(stream)?.text.trim().replace("  ", " "),
            Listening::Whole { words, .. } => words.clone(),
        })
    }

    /// Do a part of what there is to do, and tell whether there was anything.
    fn work(&mut self) -> bool {
        match &mut self.sound {
            Listening::Along(rec, stream) => {
                let ready = rec.is_ready(stream);
                if ready {
                    WORK.fetch_add(1, Ordering::Relaxed);
                    rec.decode(stream);
                }
                ready
            }
            Listening::Whole { sound, read, wait, .. } => {
                if ((sound.len() - (*read).max(AROUND)) as f32) < *wait * RATE as f32 {
                    return false;
                }
                self.read();
                true
            }
        }
    }

    /// Read all of the sound again.
    fn read(&mut self) {
        let Listening::Whole { rec, sound, read, wait, words } = &mut self.sound else { return };
        WORK.fetch_add(1, Ordering::Relaxed);
        let begin = Instant::now();
        let stream = rec.create_stream();
        // As one piece, because it is measured as a whole.
        let all: Vec<f32> = sound.iter().copied().chain([0.0; AROUND]).collect();
        stream.accept_waveform(RATE as i32, &all);
        rec.decode(&stream);
        *words = stream.get_result().map_or(String::new(), |r| r.text.trim().to_string());
        (*read, *wait) = (sound.len(), AFRESH.max(3.0 * begin.elapsed().as_secs_f32()));
    }

    /// Everything so far has been looked at.
    fn is_done(&self) -> bool {
        !matches!(&self.sound, Listening::Along(rec, stream) if rec.is_ready(stream))
    }

    /// The sentence begins here.
    pub fn ready(mut self) -> Self {
        self.hear(&[]);
        (self.skip, self.still) = (self.text.len(), 0.0);
        self
    }

    /// The recogniser holds words back until it has heard what follows them.
    /// Give it silence, so that it does not wait. Returns the text if it changed.
    pub fn push(&mut self) -> Option<&str> {
        let (still, since) = (self.still, self.since);
        if let Listening::Whole { sound, read, .. } = &self.sound {
            let before = (*read).max(AROUND);
            if sound.len() > *read {
                self.read();
            }
            let now = self.words()?;
            let changed = now != self.text;
            self.still = if changed { 0.0 } else { self.still + (self.read_until().unwrap_or(before) - before) as f32 / RATE as f32 };
            self.text = now;
            return changed.then(|| self.text());
        }
        let changed = self.hear(&[0.0; (RATE as f32 * PUSH) as usize]).is_some();
        self.since = since;
        if !changed {
            self.still = still; // no time has passed
        }
        changed.then(|| self.text())
    }

    /// Seconds since the speaker stopped. Loudness tells best. Where it does
    /// not, in a noisy room, new words that fail to appear have to do.
    pub fn quiet(&self, ear: &Ear) -> f32 {
        if self.text().is_empty() {
            return ear.quiet().unwrap_or(ear.calm());
        }
        let words = self.still - LAG;
        match ear.quiet() {
            // Pushing silence into the middle of speech would garble it. Somebody
            // whose words still arrive is not silent, but only soft.
            Some(q) if words < if ear.is_noisy() { NOISY_STUCK } else { STUCK } => q.min(self.since + SEEN),
            _ => words,
        }
    }

    /// The words so far. Single letters are none.
    pub fn text(&self) -> &str {
        let text = self.text.get(self.skip..).unwrap_or_default().trim_start_matches(|c: char| !c.is_alphanumeric());
        match &self.sound {
            Listening::Whole { .. } => mend::without_letters(text),
            Listening::Along(..) if mend::is_nothing(text) => "",
            Listening::Along(..) => text,
        }
    }
}

/// True if a sentence cannot, or probably does not, end here.
pub fn unfinished(text: &str) -> bool {
    ends_openly(tongue::current(), text).is_some()
}

/// True if a sentence certainly has no end.
pub fn breaks_off(text: &str) -> bool {
    ends_openly(tongue::current(), text) == Some(true)
}

/// Whether the sentence has no end, or `Some(false)` if it may have one.
fn ends_openly(t: Tongue, text: &str) -> Option<bool> {
    let lower = text.to_lowercase();
    let more = match t {
        Tongue::English => &[],
        Tongue::Hindi => HINDI,
        Tongue::Punjabi => PUNJABI,
        Tongue::Spanish => SPANISH,
        Tongue::French => FRENCH,
    };
    if !more.is_empty() {
        let bare = lower.trim_end_matches(|c: char| c.is_whitespace() || matches!(c, '.' | ',' | '\u{2026}' | '\u{964}'));
        let last = bare.rsplit(char::is_whitespace).next().unwrap_or_default().trim_start_matches(|c: char| c.is_ascii_punctuation() || matches!(c, '\u{BF}' | '\u{A1}'));
        return (more.contains(&last) || text.trim_end().ends_with(',')).then_some(!PERHAPS.contains(&last));
    }
    let words: Vec<&str> = lower.split(|c: char| !c.is_alphanumeric() && c != '\'').filter(|w| !w.is_empty()).collect();
    let Some(last) = words.last() else { return None };
    // Whole sentences that end like half ones, and half ones that end like whole ones.
    match words[..] {
        ["thank" | "love", "you"] | [.., "thank" | "love" | "and" | "about" | "with" | "for", "you"] | [.., "how" | "who" | "where" | "old" | "tall", "are", "you"] => return None,
        ["to", "me"] | ["and", "ten"] | ["now" | "please" | "hey"] | ["okay" | "ok" | "and" | "yeah", "now"] | [.., "timer", "for", _] => return Some(true),
        [.., "did" | "do" | "does" | "are" | "have" | "can" | "could" | "would" | "will", "you"] | [.., "there" | "here" | "that" | "it", "is", "no"] => return Some(true),
        [.., "the" | "a" | "this", k] if KINDS.contains(&k) => return Some(true),
        ["on" | "in", ref rest @ ..] if rest.len() > 1 && rest.iter().all(|w| PLACES.contains(w)) => return Some(false),
        [.., "n"] if !words.iter().any(|w| KEYS.contains(w)) => return Some(false),
        _ => {}
    }
    if DANGLING.contains(last) || text.trim_end().ends_with(',') || matches!(words[..], [.., "open" | "bring" | "pull" | "look", "up"]) {
        return Some(!PERHAPS.contains(last));
    }
    let complete = match words[..] {
        [.., "click" | "press" | "hit", b] | [.., "click", "on", b] => VERBS.contains(&b),
        [.., "zoom" | "log" | "sign", "in"] | [.., "save", "as"] | [.., "this" | "that" | "it", "is"] => true,
        [.., "turn" | "switch", _, "on"] | [.., "turn" | "switch", _, _, "on"] => true,
        _ => false,
    };
    (!complete && !text.ends_with(['.', '?', '!']) && (OPEN_ENDED.contains(last) || VERBS.contains(last))).then_some(false)
}

fn end_after(text: &str) -> f32 {
    let known = tongue::hear(text);
    match text {
        _ if steer::objects(&known) => END,
        _ if known != text && local::is_quick(&known) => QUICK_END,
        t if unfinished(t) => LONG_END,
        _ if local::is_quick(&known) => QUICK_END,
        _ if crate::early::is_complete(&known) => WHOLE_END,
        _ => END,
    }
}

/// Where the sound comes from.
enum Source {
    Microphone,
    Recording(PathBuf),
}

fn serve(inbox: Receiver<Command>, source: Source, report: Report) {
    let mut model = Recognizer::of(tongue::current());
    let (mut next, mut line) = (None, None::<Line>);
    while let Some(command) = next.take().or_else(|| inbox.recv().ok()) {
        let here = tongue::current();
        // What did not work may be all right by now.
        if model.as_ref().map_or(true, |m| m.tongue != here) {
            // Two of them at once would need too much memory.
            drop(std::mem::replace(&mut model, Err(anyhow::anyhow!("not yet"))));
            model = match line.take() {
                None => Recognizer::of(here),
                Some(l) => std::thread::scope(|s| {
                    let other = s.spawn(move || Recognizer::of(here));
                    line = l.hold(&|| other.is_finished());
                    other.join().unwrap_or_else(|_| bail!("the speech model could not be loaded"))
                }),
            };
        }
        let Command::Start { session, .. } = command else { continue };
        let session = Cell::new(session);
        let result = match (&model, line.take()) {
            (Ok(m), line) => listen(m, &inbox, &source, line, &session, &|h| report(session.get(), h)),
            (Err(e), _) => Err(anyhow::anyhow!("{e:#}")),
        };
        let result = result.map(|end| {
            if let End::Tongue(open) = end {
                line = open;
                next = Some(Command::Start { session: session.get(), fresh: true });
            }
        });
        LEVEL.store(0, Ordering::Relaxed);
        VOICE.store(0, Ordering::Relaxed);
        if let Err(e) = result {
            report(session.get(), Heard::Failed(format!("{e:#}")));
        }
    }
}

/// The last moments of sound.
#[derive(Default)]
struct Lead(VecDeque<f32>);

impl Lead {
    fn add(&mut self, samples: &[f32]) {
        self.0.extend(samples);
        self.0.drain(..self.0.len().saturating_sub((LEAD * RATE as f32) as usize));
    }
}

/// A sound that may be, or is, a sentence.
struct Talk<'a> {
    sentence: Sentence<'a>,
    /// How many seconds it has been going on.
    age: f32,
    paused: bool,
    echo: Echo,
    /// Autumn's own voice may be in it.
    mixed: bool,
    /// Something of it was reported.
    told: Cell<bool>,
    /// All of it, as long as it is short and has no words.
    sound: Vec<f32>,
    /// How much of a voice there was before it began.
    voiced: f32,
    /// It is made so much louder for the recogniser.
    raise: f32,
    /// How loud its loudest moment was, in decibels.
    loudest: f32,
}

impl Talk<'_> {
    /// What the user has said so far, and whether it may be Autumn's as well.
    fn words(&self) -> (String, bool) {
        let all = self.sentence.text();
        let (words, unsure) = if self.mixed { voice::without_own(all, self.echo == Echo::Removed) } else { (all.to_string(), false) };
        (tongue::hear(&mend::once(&words)), unsure)
    }

    /// True if there are other words now.
    fn hear(&mut self, samples: &[f32], ear: &Ear) -> bool {
        let mut sound = samples.to_vec();
        self.raise = self.raise.min(LOUDNESS + SPARE - ear.now()).max(0.0);
        raise(&mut sound, self.raise);
        // What reads everything again and again finds letters in every noise.
        if ear.voiced() - self.voiced < VOICED && self.sentence.wait(&sound) {
            return false;
        }
        self.sentence.hear(&sound).is_some()
    }

    /// Whether anybody has said these words, or the recogniser only made them of
    /// a noise. `usual`: how loud the user speaks, once that is known. `over`: they
    /// have stopped speaking, at least for a moment.
    fn is_real(&self, ear: &Ear, usual: Option<f32>, over: bool) -> bool {
        let (text, voiced) = (self.sentence.text(), ear.voiced() - self.voiced);
        let short = text.split_whitespace().count() < WHISPER;
        let few = short || matches!(self.sentence.sound, Listening::Whole { .. });
        // Scraps of what others say far away. But "Stop" counts, however it is said,
        // and so do an order, an answer, and what was reported already.
        let awaited = EXPECTED.load(Ordering::Relaxed) || has_asked(voice::silence(), voice::saying().as_deref());
        let far = short && !self.told.get() && !awaited && usual.is_some_and(|u| self.loudest < u - FAR);
        let clear = || is_clear(&self.words().0, over);
        voiced >= if mend::hums(text) { HUMMED } else if few { VOICED } else { 0.0 } && (!far || clear())
    }

    /// The words to report. While Autumn can hear herself, a few words may be
    /// her own, misheard. They must not replace or end what she is saying.
    /// `near`: the last sound may have been hers.
    fn news(&self, how: fn(String) -> Heard, near: bool) -> Option<Heard> {
        let (words, unsure) = self.words();
        let partial = matches!(how(String::new()), Heard::Partial(_));
        let first = partial && self.mixed && voice::speaking() && words.split_whitespace().count() < 2;
        let answers = || !partial && steer::replies(&words) && voice::saying().is_some_and(|s| s.trim_end().ends_with('?'));
        let faint = || self.echo == Echo::Removed && steer::orders(&words);
        let clear = || steer::means_stop(&words) || steer::objects(&words) || attention::called(&words).is_some() || chat::own(&words) == Some(chat::Own::Hush) || answers() || faint();
        if words.is_empty() || (!self.told.get() && near && (unsure || first) && !clear()) {
            return None;
        }
        self.told.set(true);
        if partial {
            return Some(how(words));
        }
        let words = mend::mend(&words);
        mend::remember(&words);
        Some(how(words))
    }
}

/// Whether she has just asked something. After "Done.", nobody has to answer, and
/// what others say far away is no answer.
fn has_asked(silence: f32, last: Option<&str>) -> bool {
    silence < ANSWER && last.is_some_and(|s| s.trim_end().ends_with('?'))
}

/// Nobody but the user says this, however softly: "Stop", "Close Brave", or her name.
/// An order has to be `over`: what a television says far away goes on, and nothing
/// is done in the middle of it.
fn is_clear(words: &str, over: bool) -> bool {
    steer::means_stop(words) || attention::called(words).is_some() || (over && steer::orders(words))
}

/// Counts the sentences. A noise can bring hundreds in a minute, a person cannot.
#[derive(Default)]
struct Pace {
    /// Seconds since the last one, and how many there were lately.
    since: f32,
    many: f32,
}

impl Pace {
    fn pass(&mut self, seconds: f32) {
        self.since += seconds;
        self.many = (self.many - seconds).max(0.0);
    }

    /// One more has ended. False if nobody can be so quick.
    fn one(&mut self) -> bool {
        self.many += 1.0;
        std::mem::take(&mut self.since) >= APART && self.many <= QUICKLY
    }
}

/// Why listening has come to an end.
enum End {
    Stop,
    /// It goes on in another language, with this if it could hear something.
    Tongue(Option<Line>),
}

/// The open microphone and what it has delivered.
struct Line {
    mic: Option<Microphone>,
    tx: Sender<Sound>,
    audio: Receiver<Sound>,
    echo: Echo,
    waiting: VecDeque<f32>,
}

impl Line {
    fn open(source: &Source) -> Result<Self> {
        let (tx, audio) = channel();
        Ok(Self { mic: open(source, &tx)?, tx, audio, echo: Echo::None, waiting: VecDeque::new() })
    }

    /// It takes seconds until she can hear another language. What the user says
    /// until then waits here, but nothing that she says herself. None if the
    /// microphone has to be opened again.
    fn hold(mut self, ready: &dyn Fn() -> bool) -> Option<Self> {
        while !ready() {
            match self.audio.recv_timeout(Duration::from_millis(30)) {
                _ if !WANTED.load(Ordering::Relaxed) => return None,
                Ok(Sound::Samples(more)) => self.waiting.extend(more),
                Err(RecvTimeoutError::Timeout) => {}
                _ => return None,
            }
            if self.echo != Echo::None && (voice::speaking() || voice::silence() < AIR) {
                self.waiting.clear();
            }
        }
        Some(self)
    }
}

fn listen(model: &Recognizer, inbox: &Receiver<Command>, source: &Source, line: Option<Line>, session: &Cell<u64>, report: &dyn Fn(Heard)) -> Result<End> {
    let held = line.is_some();
    // Dropping `mic` closes the microphone, however this function ends.
    let Line { mut mic, tx, audio, mut echo, mut waiting } = line.map_or_else(|| Line::open(source), Ok)?;
    // How many samples were looked at. Only a microphone counts them as well.
    let mut done = crate::mic::sent().saturating_sub(waiting.len() as u64);
    let (mut ear, mut lead) = (Ear::default(), Lead::default());
    let mut talk: Option<Talk> = None;
    // Two sentences that are prepared: the next one, and the one for a second look.
    let (mut warm, mut spare) = (None::<Sentence>, None::<Sentence>);
    // Seconds of complete silence, and whether nothing can be heard. That is so
    // until the microphone delivers something.
    let (mut nothing, mut lost) = (0.0, !held);
    // Has there been any sound since the microphone was opened, and how long not?
    let (mut any, mut zeros) = (false, 0.0f32);
    // Whether the microphone can hear Autumn (`echo`) while it is speaking.
    let mut speaking = false;
    // Seconds for which nothing counts, because it belongs to an old sentence.
    let mut rest = 0.0;
    // How many short sounds may still be looked at twice.
    let mut looks = LOOKS;
    // How loud the user speaks here, once that is known.
    let mut usual = None::<f32>;
    let (mut pace, mut vain) = (Pace { since: APART, many: 0.0 }, 0);
    // How much of a voice there was until the end of the last sentence.
    let mut counted = 0.0;
    let mut looked = Instant::now();
    model.expect(&mend::look().all());
    let tell = |t: &Talk, how: fn(String) -> Heard, near: bool| {
        if let Some(news) = t.news(how, near) {
            report(news);
        }
    };
    // The end of a sentence that was none.
    let drop_it = |t: Option<Talk>| {
        if t.is_some_and(|t| t.told.get()) {
            report(Heard::Nothing);
        }
    };
    if held {
        report(Heard::Started(false));
    }
    loop {
        match inbox.try_recv() {
            Ok(Command::Start { session: next, fresh }) => {
                session.set(next);
                if fresh {
                    drop_it(talk.take());
                    lead.0.clear();
                }
                let words = talk.as_ref().filter(|t| t.told.get()).map(|t| t.words().0).filter(|w| !w.is_empty());
                if !lost {
                    report(Heard::Started(words.is_some()));
                }
                // Whatever is being said counts for the new session.
                if let Some(w) = words {
                    report(Heard::Partial(w));
                }
            }
            Ok(Command::Skip) => {
                drop_it(talk.take());
                rest = REST;
            }
            Ok(Command::Change) => {
                drop(mic);
                mic = open(source, &tx)?;
            }
            Ok(Command::Tongue) => {
                drop_it(talk.take());
                return Ok(End::Tongue((!lost).then(|| Line { mic, tx, audio, echo, waiting: VecDeque::new() })));
            }
            Ok(Command::Stop) | Err(TryRecvError::Disconnected) => return Ok(End::Stop),
            Err(TryRecvError::Empty) => {}
        }
        let next = if waiting.is_empty() { audio.recv_timeout(Duration::from_millis(30)) } else { Ok(Sound::Samples(Vec::new())) };
        match next {
            Ok(Sound::Samples(more)) => waiting.extend(more),
            Ok(Sound::Opened(e)) => {
                // A sentence cannot go on with another microphone.
                drop_it(talk.take());
                (ear, lead, usual, counted) = (Ear::default(), Lead::default(), None, 0.0);
                let mute = matches!(source, Source::Microphone) && crate::mic::muted(&wish());
                (nothing, lost, echo, rest) = (0.0, mute, e, 0.0);
                (any, zeros) = (false, 0.0);
                OPEN.store(e == Echo::Full, Ordering::Relaxed);
                report(if mute { Heard::Lost(MUTE.into()) } else { Heard::Started(false) });
                continue;
            }
            Ok(Sound::Lost(why)) => {
                (talk, lost) = (None, true);
                LEVEL.store(0, Ordering::Relaxed);
                VOICE.store(0, Ordering::Relaxed);
                report(Heard::Lost(why));
                continue;
            }
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => bail!("the microphone was disconnected"),
        }
        let samples: Vec<f32> = waiting.drain(..waiting.len().min((PIECE * RATE as f32) as usize)).collect();
        done += samples.len() as u64;
        DONE.fetch_add(samples.len() as u64, Ordering::Relaxed);
        pace.pass(samples.len() as f32 / RATE as f32);
        let late = crate::mic::sent().saturating_sub(done) as f32 / RATE as f32;
        LATE_BY.store(late.to_bits(), Ordering::Relaxed);
        looks = (looks + samples.len() as f32 / RATE as f32 / AGAIN).min(LOOKS);
        let matters = EXPECTED.load(Ordering::Relaxed) || voice::speaking();
        let twice = looks >= if matters { 1.0 - LOOKS } else { 1.0 };
        if samples.iter().all(|&s| s == 0.0) {
            nothing += samples.len() as f32 / RATE as f32;
            zeros += samples.len() as f32 / RATE as f32;
            if nothing > MUTED && !lost && matches!(source, Source::Microphone) {
                if crate::mic::muted(&wish()) {
                    lost = true;
                    report(Heard::Lost(MUTE.into()));
                } else if !any && zeros > DEAF {
                    lost = true;
                    report(Heard::Lost(SILENCE.into()));
                } else {
                    nothing = MUTED - 1.0; // look again in a second
                }
            }
        } else {
            (nothing, any) = (0.0, true);
            if std::mem::take(&mut lost) {
                report(Heard::Started(false));
            }
        }
        ear.hear(&samples);
        LEVEL.store(ear.level().to_bits(), Ordering::Relaxed);
        let goes_on = twice && ear.stirred() && !speaking && talk.as_ref().is_some_and(|t| !t.paused);
        VOICE.store(if goes_on { ear.longest() } else { 0.0 }.to_bits(), Ordering::Relaxed);
        lead.add(&samples);
        let was = std::mem::replace(&mut speaking, echo != Echo::None && voice::speaking());
        let near = echo != Echo::None && ear.calm() + AIR >= voice::silence();
        if rest > 0.0 {
            rest = if ear.stirred() { rest - samples.len() as f32 / RATE as f32 } else { 0.0 };
            lead.0.clear();
            continue;
        }
        if let Some(t) = &mut talk {
            t.mixed |= speaking;
            // What is said from now on is certainly the user's, even if it
            // repeats Autumn's words, as in "The red one".
            if was && !speaking && t.words().0.is_empty() {
                if echo == Echo::Removed && t.sentence.text().is_empty() {
                    // Nothing of Autumn is in it, so it may as well begin here.
                    (t.mixed, t.age) = (false, 0.0);
                    let all = lead.0.make_contiguous();
                    t.sound = all[..all.len().saturating_sub(samples.len())].to_vec(); // the rest is added below
                } else if !ear.stirred() {
                    drop_it(talk.take());
                    lead.0.clear();
                }
                // Otherwise somebody has begun to answer already.
            }
        }
        let t = match &mut talk {
            Some(t) => {
                t.age += samples.len() as f32 / RATE as f32;
                t.loudest = t.loudest.max(ear.now());
                if t.hear(&samples, &ear) && t.is_real(&ear, usual, false) {
                    tell(&t, Heard::Partial, near);
                }
                if !t.sound.is_empty() {
                    t.sound.extend(&samples);
                }
                if !t.sentence.text().is_empty() || t.sound.len() as f32 > SHORT * RATE as f32 {
                    t.sound.clear();
                }
                t
            }
            None if ear.stirred() => {
                report(Heard::Sound);
                let sound = Vec::from(lead.0.make_contiguous());
                // A word begins softer than it goes on.
                let raise = (LOUDNESS - usual.unwrap_or(ear.high() + ONSET)).clamp(0.0, RAISE);
                let mut t = Talk {
                    sentence: warm.take().filter(Sentence::is_done).map_or_else(|| model.begin(), Sentence::ready), age: 0.0, paused: false, echo, mixed: speaking, told: Cell::new(false), sound: Vec::new(),
                    voiced: (ear.voiced() - ear.voiced_lately()).max(counted), raise, loudest: ear.now(),
                };
                if t.hear(&sound, &ear) && t.is_real(&ear, usual, false) {
                    tell(&t, Heard::Partial, near);
                }
                t.sound = sound;
                talk.insert(t)
            }
            None => {
                // Windows have been opened and closed since the last time.
                if ear.calm() > 1.0 && waiting.is_empty() && looked.elapsed() > LOOK_AGAIN {
                    looked = Instant::now();
                    if model.expect(&mend::look().all()) {
                        (warm, spare) = (None, None);
                    }
                }
                // A little at a time, because somebody may begin to speak.
                if ear.calm() > 1.0 && waiting.is_empty() && !warm.get_or_insert_with(|| model.primed(false)).work() {
                    spare.get_or_insert_with(|| model.primed(true)).work();
                }
                continue;
            }
        };
        // It cannot have been silent for longer than it has been going on.
        let mut quiet = t.sentence.quiet(&ear).min(t.age);
        if quiet < PAUSE {
            // Another sound. It may be a short word after a cough.
            if std::mem::take(&mut t.paused) && t.sentence.text().is_empty() {
                t.sound = Vec::from(lead.0.make_contiguous());
            }
        } else if !t.paused && t.sentence.text().is_empty() && !twice {
            t.paused = true;
            t.sound.clear();
        } else if !t.paused {
            t.paused = true;
            let mut more = t.sentence.push().is_some();
            if unfinished(t.sentence.text()) {
                more |= t.sentence.push().is_some(); // a word may still be missing
            }
            // Perhaps it was a short word.
            let sound = std::mem::take(&mut t.sound);
            if t.sentence.text().is_empty() && !sound.is_empty() && late < LATE && ear.longest() >= SYLLABLE && let Some(s) = spare.take() {
                let mut s = s.ready();
                let mut sound = sound;
                let by = (LOUDNESS - loudness(&sound)).clamp(0.0, RAISE);
                raise(&mut sound, by);
                s.hear(&sound);
                if s.push().is_none() || unfinished(s.text()) {
                    s.push();
                }
                looks -= 1.0;
                if !s.text().is_empty() {
                    (t.sentence, more, looks) = (s, true, LOOKS);
                }
            }
            if t.is_real(&ear, usual, true) {
                if more {
                    tell(&t, Heard::Partial, near);
                }
                tell(&t, Heard::Pause, near);
            }
            quiet = t.sentence.quiet(&ear).min(t.age);
        }
        if t.sentence.text().is_empty() {
            if ear.calm() > NOISE || t.age > HOPELESS {
                if t.age > HOPELESS {
                    ear.settle();
                }
                drop_it(talk.take());
            } else if t.paused && waiting.is_empty() && twice {
                // The next sound may be a short word as well.
                spare.get_or_insert_with(|| model.primed(true)).work();
            }
        } else if quiet >= end_after(t.sentence.text()) || t.age > LONGEST {
            // Neither a noise nor a row of them is a sentence.
            let real = t.is_real(&ear, usual, true);
            let slow = !real || pace.one();
            if real && slow {
                tell(&t, Heard::Final, near);
                // Autumn's own voice says nothing about how loud the user is.
                usual = if t.told.get() && !t.mixed { Some(t.loudest) } else { usual };
                vain = 0;
            } else {
                vain += 1;
                usual = usual.map(|u| u - FARTHER);
            }
            if vain >= VAIN || !slow {
                // This is what it sounds like here.
                ear.settle();
                (vain, rest) = (0, if slow { 0.0 } else { REST });
            }
            let own = !(real && slow) || t.words().0.is_empty();
            drop_it(talk.take().filter(|_| own));
            // Nothing of it belongs to the next one.
            lead.0.clear();
            counted = ear.voiced();
        }
    }
}

/// None for a recording.
fn open(source: &Source, tx: &Sender<Sound>) -> Result<Option<Microphone>> {
    match source {
        Source::Microphone => Ok(Some(Microphone::open(tx.clone(), wish().clone()))),
        Source::Recording(file) => play(file, tx.clone()).map(|_| None),
    }
}

/// Feed a recording at normal speed, followed by silence for as long as anybody
/// listens.
fn play(file: &Path, tx: Sender<Sound>) -> Result<()> {
    let wave = sherpa_onnx::Wave::read(&file.to_string_lossy()).context("the recording could not be read")?;
    let samples = match wave.sample_rate() {
        rate if rate == RATE as i32 => wave.samples().to_vec(),
        rate => LinearResampler::create(rate, RATE as i32).context("the recording could not be converted")?.resample(wave.samples(), true),
    };
    std::thread::spawn(move || {
        let part = RATE as usize / 20;
        let begin = Instant::now();
        if tx.send(Sound::Opened(Echo::None)).is_err() {
            return;
        }
        for i in 0u32.. {
            let mut piece: Vec<f32> = samples.iter().skip(i as usize * part).take(part).copied().collect();
            piece.resize(part, 0.0);
            let before = DONE.load(Ordering::Relaxed);
            if tx.send(Sound::Samples(piece)).is_err() {
                return;
            }
            if HASTE.load(Ordering::Relaxed) {
                // `listen` takes it, and works on it while the next one is sent.
                while DONE.load(Ordering::Relaxed) == before {
                    std::thread::sleep(Duration::from_micros(200));
                }
                continue;
            }
            std::thread::sleep((Duration::from_millis(50) * (i + 1)).saturating_sub(begin.elapsed()));
        }
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_what_is_said_while_the_language_changes() {
        let line = |sounds: Vec<Sound>| {
            let (tx, audio) = channel();
            sounds.into_iter().for_each(|s| tx.send(s).unwrap());
            Line { mic: None, tx, audio, echo: Echo::None, waiting: VecDeque::new() }
        };
        let after = |n: usize| {
            let asked = Cell::new(0);
            move || asked.replace(asked.get() + 1) == n
        };
        let words = || vec![Sound::Samples(vec![0.1; 3]), Sound::Samples(vec![0.2; 2])];
        WANTED.store(true, Ordering::Relaxed);
        assert_eq!(line(words()).hold(&after(3)).unwrap().waiting, [0.1, 0.1, 0.1, 0.2, 0.2]);
        // Another microphone is looked for from the beginning.
        assert!(line(vec![Sound::Lost("gone".into())]).hold(&after(3)).is_none());
        // Nobody listens any more.
        WANTED.store(false, Ordering::Relaxed);
        assert!(line(words()).hold(&after(3)).is_none());
    }

    #[test]
    fn waits_longer_for_unfinished_sentences() {
        for t in ["Open", "Run", "Open YouTube and", "Actually,", "Go to the", "Open the paint and.", "Draw", "Open Paint,", "Can you", "Close", "Click on", "Turn on", "No, make", "Play it till", "Open up.",
            "What did you", "What did you.", "open up a", "I want you to one of", "and the", "Ten make", "Yeah, come", "Oh, there is a", "To me", "Now", "On the upper", "Set a timer for ten", "On the left hand side", "On the right", "Open Chrome N", "And ten",
        ] {
            assert_eq!(end_after(t), LONG_END, "{t}");
        }
        for t in [
            "Open YouTube", "Open Facebook and go to YouTube", "Stop", "What is this?", "Yes, open.", "Open up the paint and draw a hut", "Can you draw a hut please", "Close the window", "Close this tab",
            "Look for the letter N", "Put it on the left hand side", "Write hello", "Click run", "Click on search", "Tell me what this is", "Turn the light on", "No, no", "Wait", "Could you please place this", "Thank you", "How are you", "What about you?", "I love you", "Set a timer for ten minutes", "Read it to me", "What time is it now", "Stop now",
        ] {
            assert_eq!(end_after(t), END, "{t}");
        }
        for t in ["Scroll down", "Scroll down please", "Press control N", "Go to the next tab", "Zoom in", "Volume up", "Mute", "Pause the video", "Minimize the window", "Set the volume to 30 percent", "Clear the screen"] {
            assert_eq!(end_after(t), QUICK_END, "{t}");
        }
        for t in ["Play the next one", "Close this tab and open Gmail", "Open Gmail and turn the volume up", "Play Yellow on YouTube", "Scroll down a little and click the third video"] {
            assert_eq!(end_after(t), WHOLE_END, "{t}");
        }
        for t in ["Search for flights", "Open YouTube and search for cats", "Open YouTube and tell me a joke", "Type hello"] {
            assert_eq!(end_after(t), END, "{t}");
        }
    }

    #[test]
    fn tells_what_breaks_off() {
        for t in ["What did you", "Open up the", "and the", "I want you to one of", "To me"] {
            assert!(breaks_off(t), "{t}");
        }
        for t in ["Go on", "Carry on", "Close", "Thank you", "Could you please place this", "Open Paint", "", "How old are you?", "Hello, how are you", "Where are you?", "Do the same", "Draw whatever you want", "Do it as fast as you can", "Give me some"] {
            assert!(!breaks_off(t), "{t}");
        }
        assert!(unfinished("Draw what you want") && !unfinished("Hey Autumn, how are you") && !unfinished("How old are you?") && !unfinished("Do the same"));
    }

    #[test]
    fn whole_sentences_of_other_languages_do_not_break_off() {
        for (t, off, whole) in [
            (Tongue::Hindi, "तुम ओपन कर सकती", "गाना बजाओ मेरे लिए"),
            (Tongue::Punjabi, "ਤੂੰ ਖੋਲ੍ਹ ਸਕਦੀ", "ਬੰਦ ਕਰੋ ਹੁਣ"),
            (Tongue::Spanish, "Abre el", "Dime qué puedes hacer"),
            (Tongue::Spanish, "Busca vuelos a", "Si."),
            (Tongue::French, "Ouvre la", "Monte le son un peu plus"),
        ] {
            assert_eq!(ends_openly(t, off), Some(true), "{off}");
            assert_eq!(ends_openly(t, whole), Some(false), "it is only worth waiting: {whole}");
        }
    }

    #[test]
    fn soft_orders_are_not_taken_for_scraps() {
        for t in ["Close Brave", "Open Instagram", "Scroll down", "Mute", "Undo", "Stop", "Hey Autumn"] {
            assert!(is_clear(t, true), "{t}");
            assert_eq!(is_clear(t, false), ["Stop", "Hey Autumn"].contains(&t), "{t} may go on");
        }
        for t in ["Yeah", "To me", "Ten make", "Of course", "Really good", "Autumn leaves"] {
            assert!(!is_clear(t, true), "{t}");
        }
    }

    #[test]
    fn soft_words_may_answer_only_a_question() {
        assert!(has_asked(3.0, Some("Shall I save it? ")));
        assert!(!has_asked(3.0, Some("Done.")) && !has_asked(3.0, None) && !has_asked(60.0, Some("Shall I save it?")) && !has_asked(f32::MAX, Some("Really?")));
    }

    #[test]
    fn nobody_ends_a_sentence_every_moment() {
        let mut p = Pace { since: APART, many: 0.0 };
        assert!(p.one(), "the first one counts");
        p.pass(0.05);
        assert!(!p.one(), "but not the next one at once");
        let mut p = Pace { since: APART, many: 0.0 };
        let passed = (0..600).filter(|i| { p.pass(0.1); i % 7 == 0 && p.one() }).count();
        assert!(passed < 45, "{passed} in a minute");
        let mut p = Pace { since: APART, many: 0.0 };
        assert!((0..20).all(|_| { p.pass(1.5); p.one() }), "short orders one after the other");
    }

    #[test]
    fn soft_voices_are_raised() {
        let mut soft: Vec<f32> = (0..16000).map(|i| (i as f32 * 0.1).sin() * 0.003).collect();
        let by = LOUDNESS - loudness(&soft);
        raise(&mut soft, by);
        assert!((loudness(&soft) - LOUDNESS).abs() < 0.5);
        raise(&mut soft, 60.0);
        assert!(soft.iter().all(|s| s.abs() <= 1.0));
        assert!(loudness(&[]) < -90.0);
    }

    #[test]
    fn keeps_only_the_last_moments() {
        let mut l = Lead::default();
        for i in 0..20 {
            l.add(&[i as f32; 1600]);
        }
        assert_eq!((l.0.len(), l.0[0], l.0[9599]), (9600, 14.0, 19.0));
    }
}
