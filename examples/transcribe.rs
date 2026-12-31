//! Check speech recognition on recordings, with the times at which Autumn
//! would react: cargo run --release --example transcribe -- a.wav b.wav
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};
use wingman::speech::{Heard, Listener, installed};

fn main() -> anyhow::Result<()> {
    anyhow::ensure!(installed(wingman::tongue::Tongue::English), "the speech model is not installed");
    for file in std::env::args().skip(1) {
        let wave = sherpa_onnx::Wave::read(&file).ok_or_else(|| anyhow::anyhow!("cannot read {file}"))?;
        let loud = wave.samples().iter().rposition(|s| s.abs() > 0.02).unwrap_or(0) as f32 / wave.sample_rate() as f32;
        println!("{file}: the voice ends at {loud:.2} s");
        let (tx, heard) = channel();
        let listener = Listener::new(Some(file.into()), Box::new(move |_, h| drop(tx.send(h))));
        listener.start(1, true);
        // Loading the model takes a while. A recording ends in silence.
        let mut start = None;
        while start.is_none_or(|s: Instant| s.elapsed().as_secs_f32() < loud + 3.0) {
            let Ok(h) = heard.recv_timeout(Duration::from_millis(100)) else { continue };
            let (what, text) = match h {
                Heard::Started(_) => {
                    start = Some(Instant::now());
                    continue;
                }
                Heard::Sound => ("sound", String::new()),
                Heard::Partial(t) => ("words", t),
                Heard::Pause(t) => ("PAUSE", t),
                Heard::Final(t) => ("FINAL", t),
                Heard::Nothing => ("nothing", String::new()),
                Heard::Lost(why) => ("lost", why),
                Heard::Failed(why) => anyhow::bail!(why),
            };
            println!("  {:5.2} s  {what}  {text}", start.map_or(0.0, |s| s.elapsed().as_secs_f32()));
        }
    }
    Ok(())
}
