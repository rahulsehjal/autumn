//! The Punjabi voice "Indic Tiny TTS: Punjabi" of Sulabh Katiyar. Three networks
//! work one after the other: from letters to how long each of them is and what it
//! sounds like on average, from there to a picture of the sound, and from the
//! picture to waves.
use super::onnx::{Data, Session, Tensor};
use anyhow::{Context, Result, ensure};
use serde_json::Value;
use std::collections::HashMap;
use std::f64::consts::PI;
use std::path::PathBuf;

/// The files, and how many bytes they have.
const FILES: [(&str, u64); 4] = [("config.json", 3_257), ("text_encoder.onnx", 17_693_278), ("flow_decoder.onnx", 19_169_253), ("vocoder.onnx", 54_150_036)];
const RATE: usize = 24_000;
/// More letters are said in several pieces, with this many samples between them.
const LONGEST: usize = 250;
const BETWEEN: usize = RATE * 15 / 100;
/// The picture always has an even number of columns.
const COLUMNS: usize = 2;
/// This loud is Kokoro, while she speaks.
const LOUD: f32 = 0.13;

pub struct Voice {
    encoder: Session,
    decoder: Session,
    vocoder: Session,
    config: Config,
}

/// What the file `config.json` says.
struct Config {
    /// The number of each letter.
    letters: HashMap<char, i64>,
    language: i64,
    style: i64,
    /// For the woman and the man: their number, and how slowly they speak.
    speakers: [(i64, f64); 2],
    steps: usize,
    /// How much chance there is in the voice.
    temperature: f32,
    mean: f32,
    deviation: f32,
    window: usize,
    hop: usize,
    /// So many samples are cut off at both ends.
    edge: usize,
}

impl Config {
    fn read(text: &str) -> Result<Self> {
        let all: Value = serde_json::from_str(text)?;
        let whole = |path: &str| all.pointer(path).and_then(Value::as_i64).with_context(|| format!("config.json has no {path}"));
        let real = |path: &str| all.pointer(path).and_then(Value::as_f64).with_context(|| format!("config.json has no {path}"));
        let word = |path: &str| all.pointer(path).and_then(Value::as_str).with_context(|| format!("config.json has no {path}"));
        let symbols = all.pointer("/vocab/symbols").and_then(Value::as_array).context("config.json has no letters")?;
        // Every letter is written as "c:" and itself.
        let letter = |(i, s): (usize, &Value)| Some((s.as_str()?.strip_prefix("c:")?.chars().next()?, i as i64));
        let speaker = |who: &str| {
            let name = word(&format!("/voices/{who}"))?;
            Ok::<_, anyhow::Error>((whole(&format!("/ids/speakers/{name}"))?, real(&format!("/synthesis/length_scale/{name}"))?))
        };
        let (window, hop) = (whole("/vocoder/head/n_fft")? as usize, whole("/vocoder/head/hop_length")? as usize);
        ensure!(whole("/sample_rate")? == RATE as i64 && window.is_power_of_two() && (256..=8192).contains(&window) && (1..=window / 2).contains(&hop), "it is another voice");
        Ok(Self {
            letters: symbols.iter().enumerate().filter_map(letter).collect(),
            language: whole("/ids/language")?,
            style: whole(&format!("/ids/styles/{}", word("/synthesis/style")?))?,
            speakers: [speaker("female")?, speaker("male")?],
            steps: whole("/synthesis/n_timesteps")?.clamp(1, 50) as usize,
            temperature: real("/synthesis/temperature")? as f32,
            mean: real("/mel_stats/0")? as f32,
            deviation: real("/mel_stats/1")? as f32,
            window,
            hop,
            edge: if word("/vocoder/head/padding")? == "center" { window / 2 } else { (window - hop) / 2 },
        })
    }

    /// The numbers of the letters, with an empty place before, between and after
    /// them. What the voice does not know is left out.
    fn ids(&self, text: &str) -> Vec<i64> {
        [0].into_iter().chain(text.chars().filter_map(|c| self.letters.get(&c)).flat_map(|id| [*id, 0])).collect()
    }
}

fn folder() -> Result<PathBuf> {
    match std::env::var_os("AUTUMN_PUNJABI") {
        Some(f) => Ok(f.into()),
        None => Ok(crate::store::folder()?.join("punjabi")),
    }
}

impl Voice {
    /// All its files are there, and none of them is cut off.
    pub fn installed() -> bool {
        folder().is_ok_and(|f| FILES.iter().all(|(name, size)| std::fs::metadata(f.join(name)).is_ok_and(|m| m.len() == *size)))
    }

    pub fn new() -> Result<Self> {
        ensure!(Self::installed(), "its files are missing or damaged");
        let folder = folder()?;
        let config = Config::read(&std::fs::read_to_string(folder.join(FILES[0].0))?)?;
        // More than four threads make these small networks hardly faster.
        let threads = std::thread::available_parallelism().map_or(2, |n| n.get() / 2).clamp(1, 4);
        let load = |i: usize| Session::new(&folder.join(FILES[i].0), threads);
        Ok(Self { encoder: load(1)?, decoder: load(2)?, vocoder: load(3)?, config })
    }

    /// One sentence, with 24,000 samples per second. `speed` 2 is twice as fast.
    pub fn speak(&self, text: &str, man: bool, speed: f32) -> Result<Vec<f32>> {
        let mut all = Vec::new();
        for piece in pieces(text) {
            let ids = self.config.ids(&piece);
            let mut wave = self.wave(&ids, man, speed)?;
            louder(&mut wave);
            let wave = awake(wave);
            if !all.is_empty() && !wave.is_empty() {
                all.resize(all.len() + BETWEEN, 0.0);
            }
            all.extend(wave);
        }
        Ok(all)
    }

    fn wave(&self, ids: &[i64], man: bool, speed: f32) -> Result<Vec<f32>> {
        let c = &self.config;
        let (speaker, slow) = c.speakers[usize::from(man)];
        let speed = if speed.is_finite() { speed.clamp(0.25, 4.0) } else { 1.0 };
        let length = [ids.len() as i64];
        let inputs = [
            (c"tokens", &[1, ids.len()][..], Data::Whole(ids)), (c"token_lengths", &[1], Data::Whole(&length)), (c"language", &[1], Data::Whole(&[c.language])),
            (c"speaker", &[1], Data::Whole(&[speaker])), (c"style", &[1], Data::Whole(&[c.style])),
        ];
        let [average, lengths, manner] = three(self.encoder.run(&inputs, &[c"mu_x", c"logw", c"cond"])?)?;
        let bands = average.shape.get(1).copied().unwrap_or(0);
        ensure!(bands > 0 && average.data.len() == bands * ids.len() && lengths.data.len() == ids.len(), "the letters came back in another shape");

        let (letter, len) = columns(&lengths.data, slow / f64::from(speed));
        if len < 2 {
            return Ok(Vec::new());
        }
        let wide = letter.len();
        let mask: Vec<f32> = letter.iter().map(|l| f32::from(l.is_some())).collect();
        let mu: Vec<f32> = (0..bands).flat_map(|b| letter.iter().map(move |l| (b, l))).map(|(b, l)| l.map_or(0.0, |l| average.data[b * ids.len() + l])).collect();
        // From pure noise, a few steps lead to the picture of the sound.
        let mut x = noise(mu.len());
        x.iter_mut().for_each(|x| *x *= c.temperature);
        let step = 1.0 / c.steps as f32;
        for i in 0..c.steps {
            let time = [i as f32 * step];
            let shape = [1, bands, wide];
            let inputs = [
                (c"x", &shape[..], Data::Real(&x)), (c"mask", &[1, 1, wide], Data::Real(&mask)), (c"mu", &shape, Data::Real(&mu)), (c"t", &[1], Data::Real(&time)), (c"cond", &manner.shape, Data::Real(&manner.data)),
            ];
            let way = self.decoder.run(&inputs, &[c"v"])?.pop().context("there is no way on")?;
            ensure!(way.data.len() == x.len(), "the picture came back in another shape");
            x.iter_mut().zip(&way.data).for_each(|(x, v)| *x += step * v);
        }
        let picture: Vec<f32> = x.chunks(wide).flat_map(|row| &row[..len]).map(|x| x * c.deviation + c.mean).collect();

        let mut out = self.vocoder.run(&[(c"mel", &[1, bands, len], Data::Real(&picture))], &[c"real", c"imag"])?;
        let (imag, real) = (out.pop().context("there is no sound")?, out.pop().context("there is no sound")?);
        ensure!(real.data.len() == (c.window / 2 + 1) * len && imag.data.len() == real.data.len(), "the sound came back in another shape");
        Ok(sound(&real.data, &imag.data, c.window, c.hop, c.edge))
    }
}

fn three(all: Vec<Tensor>) -> Result<[Tensor; 3]> {
    all.try_into().ok().context("something is missing")
}

/// A long text, cut at commas or else between words.
fn pieces(text: &str) -> Vec<String> {
    let mut all = Vec::new();
    let mut rest: Vec<char> = text.trim().chars().collect();
    while rest.len() > LONGEST {
        let last = |mark: char| rest[..LONGEST].iter().rposition(|c| *c == mark).filter(|i| *i > 0);
        let at = last(',').map(|i| i + 1).or_else(|| last(' ')).unwrap_or(LONGEST);
        let after = rest.split_off(at);
        all.push(rest.iter().collect());
        rest = after;
    }
    all.push(rest.iter().collect::<String>());
    // Marks alone are nothing.
    all.retain(|p| p.chars().any(char::is_alphabetic));
    all
}

/// Which letter each column of the picture belongs to, and how many columns have
/// sound. The others only fill it up.
fn columns(lengths: &[f32], slow: f64) -> (Vec<Option<usize>>, usize) {
    let mut end = 0.0f64;
    let ends: Vec<f64> = lengths.iter().map(|l| { end += f64::from(l.min(8.0).exp().ceil()) * slow; end }).collect();
    let len = (end.max(1.0) as usize).min(RATE * 10);
    let mut at = 0;
    let letter = |j: usize| {
        while ends.get(at).is_some_and(|e| *e <= j as f64) {
            at += 1;
        }
        (at < ends.len() && j < len).then_some(at)
    };
    ((0..len.next_multiple_of(COLUMNS)).map(letter).collect(), len)
}

/// The speakers were recorded very quietly, and not all sentences alike.
fn louder(all: &mut [f32]) {
    let strength: Vec<f32> = all.chunks(RATE / 50).map(|c| (c.iter().map(|s| s * s).sum::<f32>() / c.len() as f32).sqrt()).collect();
    let most = strength.iter().copied().fold(0.0, f32::max);
    // Pauses do not count.
    let voiced: Vec<f32> = strength.into_iter().filter(|s| *s > most / 10.0).collect();
    if voiced.is_empty() {
        return;
    }
    let now = (voiced.iter().map(|s| s * s).sum::<f32>() / voiced.len() as f32).sqrt();
    let gain = (LOUD / now.max(1e-6)).clamp(1.0, 9.0);
    // Peaks are bent, not cut off.
    let bend = |s: f32| if s.abs() <= 0.5 { s } else { (0.5 + 0.5 * ((s.abs() - 0.5) / 0.5).tanh()).copysign(s) };
    all.iter_mut().for_each(|s| *s = bend(*s * gain));
}

/// The voice often waits for half a second before it begins and after it has
/// ended. Only breathing is heard there.
fn awake(mut all: Vec<f32>) -> Vec<f32> {
    const FRAME: usize = RATE / 100;
    let heard = |c: &[f32]| c.iter().map(|s| s * s).sum::<f32>() > LOUD * LOUD / 160.0 * c.len() as f32;
    let Some(first) = all.chunks(FRAME).position(heard) else { return all };
    let last = all.chunks(FRAME).rposition(heard).unwrap_or(first);
    // An "f" or "s" is quiet when it begins, so a moment before it stays.
    all.truncate((last + 11) * FRAME);
    all.drain(..first.saturating_sub(6) * FRAME);
    let (len, soft) = (all.len(), (2 * FRAME).min(all.len() / 2));
    for i in 0..soft {
        let by = i as f32 / soft as f32;
        all[i] *= by;
        all[len - 1 - i] *= by;
    }
    all
}

/// Always the same noise, so that a sentence always sounds the same.
fn noise(len: usize) -> Vec<f32> {
    let mut state = 0x9E37_79B9_7F4A_7C15u64;
    // xorshift64*, as a number above 0 and up to 1.
    let mut next = || {
        state ^= state >> 12;
        state ^= state << 25;
        state ^= state >> 27;
        ((state.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) + 1) as f64 / (1u64 << 53) as f64
    };
    // Two even numbers become two of the bell curve.
    let pair = |_| {
        let (r, a) = ((-2.0 * next().ln()).sqrt(), 2.0 * PI * next());
        [(r * a.cos()) as f32, (r * a.sin()) as f32]
    };
    (0..len.div_ceil(2)).flat_map(pair).take(len).collect()
}

/// From the spectrum of each column to waves: every column becomes a short piece
/// of sound, and all of them are laid over each other.
fn sound(real: &[f32], imag: &[f32], window: usize, hop: usize, edge: usize) -> Vec<f32> {
    let (half, len) = (window / 2, real.len() / (window / 2 + 1));
    let turn: Vec<(f64, f64)> = (0..half).map(|i| (2.0 * PI * i as f64 / window as f64).sin_cos()).map(|(s, c)| (c, s)).collect();
    let shade: Vec<f64> = (0..window).map(|i| 0.5 - 0.5 * (2.0 * PI * i as f64 / window as f64).cos()).collect();
    let total = window + hop * len.saturating_sub(1);
    let (mut wave, mut weight) = (vec![0.0f64; total], vec![0.0f64; total]);
    let mut column = vec![(0.0, 0.0); window];
    for t in 0..len {
        for f in 0..=half {
            let (re, im) = (f64::from(real[f * len + t]), f64::from(imag[f * len + t]));
            // The upper half mirrors the lower one, because sound has no imaginary part.
            let im = if f == 0 || f == half { 0.0 } else { im };
            column[f] = (re, im);
            column[(window - f) % window] = (re, -im);
        }
        column[0].1 = 0.0;
        back(&mut column, &turn);
        for i in 0..window {
            wave[t * hop + i] += column[i].0 / window as f64 * shade[i];
            weight[t * hop + i] += shade[i] * shade[i];
        }
    }
    let end = total.saturating_sub(edge);
    (edge..end).map(|i| (wave[i] / weight[i].max(1e-8)) as f32).collect()
}

/// The inverse Fourier transform (not yet divided by the length, which is a power
/// of two). `turn` has the first half of a full turn.
fn back(x: &mut [(f64, f64)], turn: &[(f64, f64)]) {
    let n = x.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n / 2;
        while j & bit != 0 {
            j ^= bit;
            bit /= 2;
        }
        j |= bit;
        if i < j {
            x.swap(i, j);
        }
    }
    let mut size = 2;
    while size <= n {
        for start in (0..n).step_by(size) {
            for k in 0..size / 2 {
                let (c, s) = turn[k * (n / size)];
                let (a, b) = (x[start + k], x[start + k + size / 2]);
                let b = (b.0 * c - b.1 * s, b.0 * s + b.1 * c);
                x[start + k] = (a.0 + b.0, a.1 + b.1);
                x[start + k + size / 2] = (a.0 - b.0, a.1 - b.1);
            }
        }
        size *= 2;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONFIG: &str = r#"{"sample_rate": 24000, "voices": {"female": "pa_F", "male": "pa_M"}, "mel_stats": [-3.0, 2.5], "vocab": {"symbols": ["<blank>", "<unk>", "c: ", "c:ਹ", "c:ਂ", "c:ਾ"]},
        "synthesis": {"n_timesteps": 4, "temperature": 0.667, "style": "read", "length_scale": {"pa_F": 1.0182, "pa_M": 0.9917}}, "ids": {"language": 2, "speakers": {"pa_F": 4, "pa_M": 5}, "styles": {"read": 0}},
        "vocoder": {"head": {"n_fft": 1024, "hop_length": 256, "padding": "center"}}}"#;

    #[test]
    fn reads_its_description() {
        let c = Config::read(CONFIG).unwrap();
        assert_eq!(c.ids("ਹਾਂx "), [0, 3, 0, 5, 0, 4, 0, 2, 0]);
        assert_eq!((c.speakers[0].0, c.speakers[1].0, c.edge, c.steps), (4, 5, 512, 4));
        for (from, to) in [("24000", "16000"), ("1024", "1000"), ("1024", "0"), ("256", "0"), ("\"language\"", "\"l\""), ("[-3.0, 2.5]", "[]"), ("{\"sample", "{sample")] {
            assert!(Config::read(&CONFIG.replacen(from, to, 1)).is_err(), "{from}");
        }
    }

    /// What the forward transform makes of a sound becomes the same sound again.
    #[test]
    fn waves_come_back() {
        let (window, hop, len) = (64, 16, 20);
        let wave: Vec<f64> = (0..window + hop * (len - 1)).map(|i| (i as f64 * 0.37).sin() * 0.4 + (i as f64 * 1.9).cos() * 0.2).collect();
        let (mut real, mut imag) = (vec![0.0f32; (window / 2 + 1) * len], vec![0.0f32; (window / 2 + 1) * len]);
        for t in 0..len {
            for f in 0..=window / 2 {
                for i in 0..window {
                    let x = wave[t * hop + i] * (0.5 - 0.5 * (2.0 * PI * i as f64 / window as f64).cos());
                    let (s, c) = (2.0 * PI * (f * i % window) as f64 / window as f64).sin_cos();
                    real[f * len + t] += (x * c) as f32;
                    imag[f * len + t] -= (x * s) as f32;
                }
            }
        }
        let out = sound(&real, &imag, window, hop, window / 2);
        assert_eq!(out.len(), hop * (len - 1));
        assert!(out.iter().zip(&wave[window / 2..]).all(|(a, b)| (f64::from(*a) - b).abs() < 1e-4));
        assert!(sound(&[], &[], window, hop, window / 2).is_empty());
    }

    #[test]
    fn letters_become_columns() {
        // e^0 and e^1, rounded up: one column and three.
        assert_eq!(columns(&[0.0, 1.0], 1.0), (vec![Some(0), Some(1), Some(1), Some(1)], 4));
        assert_eq!(columns(&[0.0, 1.0], 0.75), (vec![Some(0), Some(1), Some(1), None], 3));
        assert_eq!(columns(&[], 1.0).1, 1);
        assert_eq!(columns(&[f32::NAN, f32::INFINITY, f32::NEG_INFINITY], 1.0).0.len() % COLUMNS, 0);
    }

    #[test]
    fn noise_is_like_the_bell_curve() {
        let n = noise(100_001);
        let mean = n.iter().sum::<f32>() / n.len() as f32;
        let square = n.iter().map(|x| x * x).sum::<f32>() / n.len() as f32;
        assert!(n.len() == 100_001 && mean.abs() < 0.02 && (square - 1.0).abs() < 0.03 && n.iter().all(|x| x.is_finite()));
    }

    #[test]
    fn long_texts_are_cut() {
        let long = "ਹਾਂ ਜੀ ".repeat(100);
        assert!(pieces(&long).len() > 2 && pieces(&long).iter().all(|p| p.chars().count() <= LONGEST));
        assert_eq!(pieces(&"ਕ".repeat(600)).len(), 3);
        assert!(pieces(" ,। ").is_empty() && pieces("").is_empty());
        assert_eq!(pieces("ਹਾਂ।"), ["ਹਾਂ।"]);
    }

    #[test]
    fn quiet_voices_become_louder_and_do_not_wait() {
        let mut all = vec![0.0; RATE / 2];
        all.extend((0..RATE).map(|i| (i as f32 * 0.1).sin() * 0.04));
        all.extend(vec![0.0; RATE / 2]);
        louder(&mut all);
        let voiced = &all[RATE / 2..RATE * 3 / 2];
        let strength = (voiced.iter().map(|s| s * s).sum::<f32>() / voiced.len() as f32).sqrt();
        assert!((strength - LOUD).abs() < 0.01 && all.iter().all(|s| s.abs() <= 1.0));
        let awake = awake(all);
        assert!((RATE..RATE * 6 / 5).contains(&awake.len()) && awake[0] == 0.0);
        louder(&mut []);
        assert!(super::awake(Vec::new()).is_empty() && super::awake(vec![0.0; 10]).len() == 10);
    }

    /// Needs the files of the voice, in the folder that AUTUMN_PUNJABI names.
    #[test]
    #[ignore]
    fn speaks_punjabi() {
        let begin = std::time::Instant::now();
        let v = Voice::new().unwrap();
        println!("loaded in {} ms", begin.elapsed().as_millis());
        for (text, least, most) in [("ਹਾਂ।", 0.15, 1.0), ("ਠੀਕ ਹੈ।", 0.3, 1.2), ("ਮੈਂ ਤੁਹਾਡੇ ਲਈ ਕ੍ਰੋਮ ਖੋਲ੍ਹ ਦਿੱਤਾ ਹੈ।", 1.2, 4.0)] {
            for man in [false, true] {
                let begin = std::time::Instant::now();
                let s = v.speak(text, man, 1.0).unwrap();
                let seconds = s.len() as f32 / RATE as f32;
                println!("{} ms for {seconds:.2} s: {text}", begin.elapsed().as_millis());
                assert!((least..most).contains(&seconds) && s.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
                assert_eq!(s, v.speak(text, man, 1.0).unwrap());
                assert!(v.speak(text, man, 1.6).unwrap().len() < s.len());
            }
        }
        assert!(v.speak("", false, 1.0).unwrap().is_empty() && v.speak("...", true, 0.0).unwrap().is_empty());
        for strange in ["ਕ", "abc", "😀 ਂ", "੍੍੍", "ਾਾਾ,,,"] {
            assert!(v.speak(strange, false, f32::NAN).is_ok(), "{strange}");
        }
        assert!(v.speak(&"ਹਾਂ ਜੀ, ".repeat(60), false, 2.0).unwrap().len() > RATE * 10);
    }
}
