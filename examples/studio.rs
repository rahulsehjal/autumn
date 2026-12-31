//! Recordings of what somebody says, and what the recogniser makes of it:
//! studio <out folder> <language> <person|all> < lines
//! A line "!<speaker>,<speed>,<pitch> <phonemes>" is hummed as it is.
//! With HEAR=<folder of the multilingual model> or HEAR_PA=<folder of the Punjabi
//! model>, every recording is written down again.
use sherpa_onnx::*;
use std::io::{BufRead, Write};
use wingman::person::{Person, Tuning};
use wingman::tongue::{self, Tongue};
use wingman::voice::Studio;

enum Ear { Many(OnlineRecognizer), One(OfflineRecognizer), None }

impl Ear {
    fn new() -> Self {
        if let Ok(d) = std::env::var("HEAR_PA") {
            let mut c = OfflineRecognizerConfig::default();
            c.model_config.nemo_ctc.model = Some(format!("{d}/model.int8.onnx"));
            c.model_config.tokens = Some(format!("{d}/tokens.txt"));
            c.model_config.num_threads = 3;
            return Self::One(OfflineRecognizer::create(&c).expect("load"));
        }
        let Ok(d) = std::env::var("HEAR") else { return Self::None };
        let mut c = OnlineRecognizerConfig::default();
        let f = |n: &str| Some(format!("{d}/{n}"));
        c.model_config.transducer.encoder = f("encoder.int8.onnx");
        c.model_config.transducer.decoder = f("decoder.int8.onnx");
        c.model_config.transducer.joiner = f("joiner.int8.onnx");
        c.model_config.tokens = f("tokens.txt");
        c.model_config.num_threads = 3;
        Self::Many(OnlineRecognizer::create(&c).expect("load"))
    }

    fn hear(&self, s: &[f32], t: Tongue) -> String {
        match self {
            Self::None => String::new(),
            Self::One(r) => {
                let x = r.create_stream();
                x.accept_waveform(24_000, s);
                r.decode(&x);
                x.get_result().map(|r| r.text).unwrap_or_default()
            }
            Self::Many(r) => {
                let x = r.create_stream();
                x.set_option("language", t.id());
                x.accept_waveform(24_000, &[0.0; 12_000]);
                x.accept_waveform(24_000, s);
                x.accept_waveform(24_000, &[0.0; 24_000]);
                while r.is_ready(&x) { r.decode(&x); }
                r.get_result(&x).map(|r| r.text).unwrap_or_default()
            }
        }
    }
}

fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let t = Tongue::from_id(&a[1]).expect("language");
    tongue::choose(t);
    let who: Vec<Person> = Person::from_id(&a[2]).map_or(Person::ALL.to_vec(), |p| vec![p]);
    let (studio, ear) = (Studio::new()?, Ear::new());
    let out = std::io::stdout();
    for (i, line) in std::io::stdin().lock().lines().map_while(Result::ok).filter(|l| !l.trim().is_empty()).enumerate() {
        let mut all = Vec::new();
        if let Some((tuning, sounds)) = line.strip_prefix('!').and_then(|l| l.split_once(' ')) {
            let n: Vec<f32> = tuning.split(',').map(|n| n.parse().unwrap()).collect();
            all.push((format!("hum{}", n[0]), studio.hum(sounds, Tuning { speaker: n[0] as i32, speed: n[1], pitch: n[2], gain: 1.0 })?));
        } else {
            println!("{i}: {line}\n   {}", studio.parts(&line, Person::Autumn).join(" | "));
            for p in &who {
                wingman::person::choose(*p);
                let begin = std::time::Instant::now();
                let s = studio.say(&line, *p)?;
                println!("   {} ms for {:.1} s", begin.elapsed().as_millis(), s.len() as f32 / 24_000.0);
                all.push((p.id().to_string(), s));
            }
        }
        for (name, s) in all {
            let mut b: Vec<u8> = Vec::new();
            let n = s.len() as u32 * 2;
            b.extend(b"RIFF"); b.extend((36 + n).to_le_bytes()); b.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0"); b.extend(24_000u32.to_le_bytes()); b.extend(48_000u32.to_le_bytes()); b.extend([2, 0, 16, 0]); b.extend(b"data"); b.extend(n.to_le_bytes());
            b.extend(s.iter().flat_map(|s| ((s * 32767.0) as i16).to_le_bytes()));
            std::fs::write(format!("{}/{}-{name}-{i}.wav", a[0], t.id()), b)?;
            println!("   {name} heard: {}", ear.hear(&s, t));
        }
        out.lock().flush()?;
    }
    Ok(())
}
