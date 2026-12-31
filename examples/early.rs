//! What Autumn does while somebody is still speaking, and when.
//!   early words <language> < sentences         word by word, without any sound
//!   early spoken <language> <wav>...           when each word has been said
//!   early heard <language> <seconds> <wav>...  what the ear reports, in real time
//!   early acts <language> < reports            which step she would do then, before and now
use std::io::BufRead;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};
use wingman::speech::{Heard, Listener, Recognizer};
use wingman::tongue::{self, Tongue};
use wingman::{apps, early::Early, local, speech};

/// The steps that follow from what the ear has reported, and when. `ahead` is
/// false for how it was: only the first step, and only if more has followed it.
fn acts(events: &[(f32, String, String)], apps: &[apps::App], ahead: bool) -> Vec<String> {
    let (mut done, mut out) = (Early::default(), Vec::new());
    for (at, what, text) in events {
        let p = local::plan(text, apps);
        let pause = what == "pause" && !speech::unfinished(text);
        let ready = match what.as_str() {
            "final" => p.steps.clone(),
            _ if ahead => p.early(pause),
            _ => p.first(what == "pause"),
        };
        while let Some((i, step)) = done.next(&ready) {
            out.push(format!("{at:.2} {what} {step}"));
            done.did(i, ready[i].clone(), false);
        }
        if what == "final" && !p.rest.is_empty() {
            out.push(format!("{at:.2} asks: {}", p.rest));
        }
    }
    out
}

fn sound(file: &str) -> Vec<f32> {
    let w = sherpa_onnx::Wave::read(file).expect("a recording");
    if w.sample_rate() == 16_000 { w.samples().to_vec() } else { sherpa_onnx::LinearResampler::create(w.sample_rate(), 16_000).unwrap().resample(w.samples(), true) }
}

fn plain(s: &str) -> Vec<String> {
    s.to_lowercase().split_whitespace().map(|w| w.trim_matches(|c: char| c.is_ascii_punctuation() || c == '\u{964}').to_string()).filter(|w| !w.is_empty()).collect()
}

/// The shortest beginning of the sound from which so many words are understood.
/// That is a little before the last of them has ended, so nothing here looks
/// quicker than it is.
fn spoken(rec: &Recognizer, x: &[f32]) -> Vec<(String, f32)> {
    const STEP: usize = 640; // 40 ms
    let hear = |n: usize| {
        let mut s = rec.begin();
        s.hear(&x[..(n * STEP).min(x.len())]);
        s.push();
        s.push();
        plain(s.text())
    };
    let last = x.len() / STEP + 1;
    let all = hear(last);
    let mut known = std::collections::BTreeMap::from([(0, 0), (last, all.len())]);
    let same = |w: &[String]| w.iter().zip(&all).take_while(|(a, b)| a == b).count();
    let mut out = Vec::new();
    for n in 1..=all.len() {
        let (mut low, mut high) = (0, last);
        for (&at, &words) in &known {
            if words >= n { high = high.min(at) } else if at < high { low = low.max(at) }
        }
        while high - low > 1 {
            let middle = (low + high) / 2;
            let got = same(&hear(middle));
            known.insert(middle, got);
            if got >= n { high = middle } else { low = middle }
        }
        out.push((all[n - 1].clone(), high as f32 * 0.04));
    }
    out
}

fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED) };
    let t = Tongue::from_id(&a[1]).expect("a language");
    tongue::choose(t);
    match a[0].as_str() {
        "words" => {
            let apps = apps::installed()?;
            for line in std::io::stdin().lock().lines().map_while(Result::ok).filter(|l| !l.trim().is_empty()) {
                println!("{line}");
                let mut last = String::new();
                let ends: Vec<usize> = line.char_indices().filter(|(_, c)| *c == ' ').map(|(i, _)| i).chain([line.len()]).collect();
                for end in ends {
                    let p = local::plan(&tongue::hear(&line[..end]), &apps);
                    let told = |s: &local::Instant| s.to_string();
                    let now = format!("{} > {}", p.steps.iter().map(told).collect::<Vec<_>>().join("; "), p.rest);
                    if now != last {
                        let all = |s: &[local::Instant]| s.iter().map(told).collect::<Vec<_>>().join("; ");
                        println!("   {:42} | {now} | now: {} | at a pause: {}", &line[line[..end].char_indices().rev().nth(39).map_or(0, |c| c.0)..end], all(&p.early(false)), all(&p.early(true)));
                    }
                    last = now;
                }
            }
        }
        "spoken" => {
            let rec = Recognizer::of(t)?;
            for f in &a[2..] {
                let words = spoken(&rec, &sound(f));
                println!("{f}\t{}", words.iter().map(|(w, t)| format!("{w}@{t:.2}")).collect::<Vec<_>>().join(" "));
            }
        }
        "heard" => {
            for f in &a[3..] {
                let (tx, heard) = channel();
                let listener = Listener::new(Some(f.into()), Box::new(move |_, h| drop(tx.send((Instant::now(), h)))));
                listener.start(1, true);
                let (mut start, secs) = (None::<Instant>, a[2].parse::<f32>()?);
                println!("{f}");
                while start.is_none_or(|s| s.elapsed().as_secs_f32() < secs) {
                    let Ok((at, h)) = heard.recv_timeout(Duration::from_millis(100)) else { continue };
                    let (what, text) = match h {
                        Heard::Started(_) => {
                            start = Some(at);
                            continue;
                        }
                        Heard::Partial(t) => ("words", t),
                        Heard::Pause(t) => ("pause", t),
                        Heard::Final(t) => ("final", t),
                        _ => continue,
                    };
                    println!("\t{:.2}\t{what}\t{text}", at.duration_since(start.unwrap_or(at)).as_secs_f32());
                }
            }
        }
        "acts" => {
            let apps = apps::installed()?;
            let mut all: Vec<(String, Vec<(f32, String, String)>)> = Vec::new();
            for line in std::io::stdin().lock().lines().map_while(Result::ok) {
                match line.split('\t').collect::<Vec<_>>()[..] {
                    ["", at, what, text] => all.last_mut().expect("a recording first").1.push((at.parse()?, what.into(), text.into())),
                    _ => all.push((line, Vec::new())),
                }
            }
            for (name, events) in &all {
                println!("{name}: {}", events.last().map_or("", |e| &e.2));
                for ahead in [false, true] {
                    println!("   {}: {}", if ahead { "now   " } else { "before" }, acts(events, &apps, ahead).join(" | "));
                }
            }
        }
        other => anyhow::bail!("{other} is unknown"),
    }
    Ok(())
}
