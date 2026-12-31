//! What the program hears, piece by piece: listen <en|hi|pa|es|fr> <wav>...
use std::time::Instant;
use wingman::speech::Recognizer;
use wingman::tongue::{self, Tongue};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let t = Tongue::from_id(&a[0]).unwrap();
    tongue::choose(t);
    let begin = Instant::now();
    let r = Recognizer::of(t).unwrap();
    println!("loaded in {:.1?}", begin.elapsed());
    let quick = std::env::var("QUICK").is_ok();
    for f in &a[1..] {
        let w = sherpa_onnx::Wave::read(f).unwrap();
        let x = if w.sample_rate() == 16000 { w.samples().to_vec() } else { sherpa_onnx::LinearResampler::create(w.sample_rate(), 16000).unwrap().resample(w.samples(), true) };
        let mut s = r.begin();
        let (begin, mut most, mut line) = (Instant::now(), 0.0f32, String::new());
        for (i, c) in x.chunks(800).enumerate() {
            let one = Instant::now();
            if let Some(t) = s.hear(c) { line = format!("{line}\n   {:.2}s {t}", (i + 1) as f32 * 0.05); }
            most = most.max(one.elapsed().as_secs_f32());
        }
        let one = Instant::now();
        s.push();
        println!("{f}: {:.1} s of sound in {:.1?}, at most {most:.2} s for a piece, the end in {:.2?}{}\n = {}\n > {}", x.len() as f32 / 16000.0, begin.elapsed(), one.elapsed(), if quick { "" } else { &line }, s.text(), tongue::hear(s.text()));
    }
}
