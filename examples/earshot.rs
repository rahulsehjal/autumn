//! What she makes of recordings, as if they came from the microphone, but as fast
//! as this PC can: earshot <en|hi|pa|es|fr> < paths of WAV files
//! ALL=1 also shows what comes before the end of a sentence.
use std::io::BufRead;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::channel;
use std::time::Duration;
use wingman::speech::{DONE, HASTE, Heard, Listener};
use wingman::tongue::{self, Tongue};

fn main() {
    let t = Tongue::from_id(&std::env::args().nth(1).unwrap()).unwrap();
    tongue::choose(t);
    HASTE.store(true, Relaxed);
    let all = std::env::var("ALL").is_ok();
    for p in std::io::stdin().lock().lines().map_while(Result::ok) {
        let p = p.trim().to_string();
        let w = sherpa_onnx::Wave::read(&p).unwrap();
        let long = w.samples().len() as f32 / w.sample_rate() as f32;
        let name = p.rsplit(['/', '\\']).next().unwrap().trim_end_matches(".wav").to_string();
        let (tx, rx) = channel();
        let from = DONE.load(Relaxed);
        let now = move || (DONE.load(Relaxed) - from) as f32 / 16000.0;
        let l = Listener::new(Some(p.into()), Box::new(move |_, h| drop(tx.send((now(), h)))));
        l.start(1, true);
        let (mut finals, mut lines, mut parts) = (Vec::new(), String::new(), 0);
        while now() < long + 3.0 {
            let Ok((at, h)) = rx.recv_timeout(Duration::from_millis(50)) else { continue };
            let (what, text) = match h {
                Heard::Final(t) => {
                    finals.push(format!("{at:.2}={t}"));
                    ("FINAL", t)
                }
                Heard::Partial(t) => {
                    parts += 1;
                    ("part", t)
                }
                Heard::Pause(t) => ("pause", t),
                Heard::Nothing => ("nothing", String::new()),
                Heard::Failed(t) => panic!("{t}"),
                _ => continue,
            };
            lines += &format!("   {at:6.2} {what:<8}{text}\n");
        }
        l.stop();
        println!("{name}|{}|{long:.2}|{parts}", finals.join("|").replace('\n', " "));
        if all {
            print!("{lines}");
        }
    }
}
