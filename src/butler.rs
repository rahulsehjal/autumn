//! The voice of Jarvis: three British men of Kokoro mixed into one who does not
//! exist, a little deeper, in a small quiet room. Nobody's voice was copied.
use anyhow::{Context, Result, ensure};
use std::f32::consts::TAU;
use std::io::Write;
use std::path::{Path, PathBuf};

const RATE: f32 = 24_000.0;
/// So many numbers describe one voice.
const VOICE: usize = 510 * 256;

/// He takes the places of Chinese voices, which nothing here uses. In English,
/// he is mostly bm_lewis, with bm_daniel and bm_george.
const ENGLISH: [(usize, f32); 3] = [(27, 0.62), (24, 0.28), (26, 0.10)];
pub const PLACES: [i32; 4] = [45, 46, 47, 48];
/// A native speaker in the mix keeps the other languages clear: em_alex, ff_siwis
/// and hm_omega. So much is still him.
const OTHERS: [(usize, f32); 3] = [(29, 0.5), (30, 0.7), (33, 0.5)];
/// Who speaks if the mix cannot be made: bm_george and the three above.
const PLAIN: [i32; 4] = [26, 29, 30, 33];

/// A copy of `voices.bin` with him in it, made if it is not there. If the mix
/// changes, the copy needs another name.
pub fn voices(folder: &Path) -> Result<PathBuf> {
    let (from, to) = (folder.join("voices.bin"), folder.join("voices-jarvis-1.bin"));
    let size = std::fs::metadata(&from)?.len();
    if std::fs::metadata(&to).is_ok_and(|m| m.len() == size) {
        return Ok(to);
    }
    let bytes = mixed(std::fs::read(&from)?)?;
    let part = folder.join(format!("voices-jarvis-{}.part", std::process::id()));
    // Everybody's voice is in it, so it has to be on the disk before it counts.
    let done = std::fs::File::create(&part).and_then(|mut f| f.write_all(&bytes).and_then(|()| f.sync_all())).and_then(|()| std::fs::rename(&part, &to));
    if done.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    done.context("the voice of Jarvis could not be saved")?;
    Ok(to)
}

fn mixed(mut all: Vec<u8>) -> Result<Vec<u8>> {
    let size = VOICE * 4;
    let last = PLACES[3] as usize;
    ensure!(all.len() >= (last + 1) * size, "it is another file with voices");
    let read = |all: &[u8], n: usize| -> Vec<f32> { all[n * size..][..size].chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect() };
    let mix = |parts: &[(Vec<f32>, f32)]| -> Vec<f32> { (0..VOICE).map(|i| parts.iter().map(|(v, w)| v[i] * w).sum()).collect() };
    let he = mix(&ENGLISH.map(|(n, w)| (read(&all, n), w)));
    let others = OTHERS.map(|(n, his)| mix(&[(he.clone(), his), (read(&all, n), 1.0 - his)]));
    for (place, v) in PLACES.into_iter().zip([he].into_iter().chain(others)) {
        for (to, v) in all[place as usize * size..][..size].chunks_exact_mut(4).zip(v) {
            to.copy_from_slice(&v.to_le_bytes());
        }
    }
    Ok(all)
}

/// The speaker for him while there is no mix.
pub fn plain(speaker: i32) -> i32 {
    PLACES.iter().position(|p| *p == speaker).map_or(speaker, |i| PLAIN[i])
}

/// The room can be heard for so many seconds after a sentence.
pub const TAIL: f32 = 0.12;

/// Clearer, and in a small room. `ends`: it is the end of a sentence, after which
/// the room may fade away.
pub fn polished(all: &[f32], ends: bool) -> Vec<f32> {
    let mut dry = all.to_vec();
    if ends {
        dry.resize(all.len() + (TAIL * RATE) as usize, 0.0);
    }
    for f in [Filter::high_pass(80.0), Filter::peak(280.0, 1.0, -1.5), Filter::peak(3200.0, 0.9, 2.0), Filter::high_shelf(7500.0, 2.0)] {
        f.run(&mut dry);
    }
    let mut wet = room(&dry);
    Filter::high_pass(350.0).run(&mut wet);
    let n = dry.len();
    let fade = |i: usize| ((n - i) as f32 / (0.03 * RATE)).min(1.0);
    dry.iter().zip(&wet).enumerate().map(|(i, (d, w))| soft(d + w * WET) * if ends { fade(i) } else { 1.0 }).collect()
}

/// How much of the room is heard.
const WET: f32 = 0.16;

/// Nothing is cut off hard, however loud it gets.
fn soft(x: f32) -> f32 {
    const FROM: f32 = 0.85;
    let over = x.abs() - FROM;
    if over <= 0.0 { x } else { x.signum() * (FROM + (1.0 - FROM) * (over / (1.0 - FROM)).tanh()) }
}

/// The echoes of a room of a few metres: four paths that go round and get weaker,
/// and two that scatter them.
fn room(dry: &[f32]) -> Vec<f32> {
    /// After so many seconds, hardly anything is left.
    const LASTS: f32 = 0.3;
    let late = (0.010 * RATE) as usize;
    let mut out = vec![0.0; dry.len()];
    for ms in [21.7, 25.3, 28.9, 33.1f32] {
        let (mut line, back) = (vec![0.0; (ms * RATE / 1000.0) as usize], 0.001f32.powf(ms / 1000.0 / LASTS));
        let (mut at, mut dull) = (0, 0.0);
        for (i, o) in out.iter_mut().enumerate() {
            let heard = line[at];
            // The walls swallow what is high.
            dull += (heard - dull) * 0.6;
            line[at] = i.checked_sub(late).map_or(0.0, |i| dry[i]) + dull * back;
            at = (at + 1) % line.len();
            *o += heard * 0.25;
        }
    }
    for ms in [5.3, 1.7f32] {
        let (mut line, mut at) = (vec![0.0; (ms * RATE / 1000.0) as usize], 0);
        for o in &mut out {
            let (old, new) = (line[at], *o + line[at] * 0.6);
            line[at] = new;
            *o = old - new * 0.6;
            at = (at + 1) % line.len();
        }
    }
    out
}

/// A filter of second order, as in the well-known recipes of R. Bristow-Johnson.
struct Filter([f32; 3], [f32; 2]);

impl Filter {
    fn new(b: [f32; 3], a: [f32; 3]) -> Self {
        Self(b.map(|b| b / a[0]), [a[1] / a[0], a[2] / a[0]])
    }

    fn high_pass(f: f32) -> Self {
        let (s, c) = (TAU * f / RATE).sin_cos();
        let a = s / 2.0 * std::f32::consts::SQRT_2;
        Self::new([(1.0 + c) / 2.0, -1.0 - c, (1.0 + c) / 2.0], [1.0 + a, -2.0 * c, 1.0 - a])
    }

    fn peak(f: f32, q: f32, db: f32) -> Self {
        let (s, c) = (TAU * f / RATE).sin_cos();
        let (a, g) = (s / (2.0 * q), 10f32.powf(db / 40.0));
        Self::new([1.0 + a * g, -2.0 * c, 1.0 - a * g], [1.0 + a / g, -2.0 * c, 1.0 - a / g])
    }

    fn high_shelf(f: f32, db: f32) -> Self {
        let (s, c) = (TAU * f / RATE).sin_cos();
        let g = 10f32.powf(db / 40.0);
        let r = 2.0 * g.sqrt() * s / 2.0 * std::f32::consts::SQRT_2;
        let (p, m) = (g + 1.0, g - 1.0);
        Self::new([g * (p + m * c + r), -2.0 * g * (m + p * c), g * (p + m * c - r)], [p - m * c + r, 2.0 * (m - p * c), p - m * c - r])
    }

    fn run(&self, all: &mut [f32]) {
        let (mut one, mut two) = (0.0, 0.0);
        for x in all {
            let y = self.0[0] * *x + one;
            one = self.0[1] * *x - self.1[0] * y + two;
            two = self.0[2] * *x - self.1[1] * y;
            *x = y;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixes_only_his_places() {
        let number = |n: usize| n as f32;
        let all: Vec<u8> = (0..54).flat_map(|n| std::iter::repeat_n(number(n).to_le_bytes(), VOICE).flatten()).collect();
        let new = mixed(all.clone()).unwrap();
        assert_eq!(new.len(), all.len());
        let of = |n: usize| f32::from_le_bytes(new[n * VOICE * 4 + 40..][..4].try_into().unwrap());
        let he = 27.0 * 0.62 + 24.0 * 0.28 + 26.0 * 0.10;
        for (n, want) in [(45, he), (46, he / 2.0 + 14.5), (47, he * 0.7 + 9.0), (48, he / 2.0 + 16.5), (3, 3.0), (27, 27.0), (44, 44.0), (49, 49.0), (53, 53.0)] {
            assert!((of(n) - want).abs() < 0.001, "{n}: {}", of(n));
        }
        assert!((ENGLISH.iter().map(|e| e.1).sum::<f32>() - 1.0).abs() < 0.0001 && mixed(vec![0; 1000]).is_err());
        assert_eq!([45, 48, 3].map(plain), [26, 33, 3]);
    }

    #[test]
    fn the_room_is_small_and_quiet() {
        let loud = |s: &[f32]| (s.iter().map(|v| v * v).sum::<f32>() / s.len().max(1) as f32).sqrt();
        // A second of a voice: many tones at once.
        let voice: Vec<f32> = (0..24_000).map(|i| (1..30).map(|k| (TAU * 113.0 * k as f32 * i as f32 / RATE).sin() / k as f32).sum::<f32>() * 0.2).collect();
        let end = polished(&voice, true);
        assert_eq!((polished(&voice, false).len(), end.len()), (24_000, 24_000 + 2880));
        assert!(end.iter().all(|v| v.is_finite() && v.abs() <= 1.0) && end[end.len() - 1].abs() < 0.001);
        let (during, after) = (loud(&end[2400..24_000]), loud(&end[24_100..25_300]));
        assert!((0.8..1.25).contains(&(during / loud(&voice[2400..]))), "{during}");
        assert!((0.01..0.12).contains(&(after / during)), "{}", after / during);
        assert!(polished(&[], false).is_empty() && polished(&[], true).len() == 2880);
        assert_eq!(soft(0.5), 0.5);
        assert!(soft(3.0) <= 1.0 && soft(-3.0) >= -1.0);
    }
}
