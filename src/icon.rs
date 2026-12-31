//! Autumn's sign as icons. The program has it in paper on a square of ink. Next to
//! the clock it stands alone, in the colour that can be seen there. Small icons are
//! drawn for their size: edges lie on whole points, and the hole is a little wider.
use crate::mark::{self, WIDE};
use crate::theme::{INK, PAPER, Tone};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::core::w;

/// The sizes that a program icon has.
pub const SIZES: [usize; 10] = [16, 20, 24, 32, 40, 48, 64, 96, 128, 256];

/// Where the sign is in a square, in points: how wide and high it is, where it
/// begins, and the hole's radius and distance from the top.
#[derive(Clone, Copy, Debug)]
struct Fit {
    wide: f32,
    high: f32,
    top: f32,
    hole: f32,
    eye: f32,
}

impl Fit {
    /// As it is in the logo, so high and beginning there.
    fn plain(high: f32, top: f32) -> Self {
        Self { wide: high * WIDE, high, top, hole: mark::HOLE_RADIUS * high, eye: (0.5 + mark::HOLE.1) * high }
    }

    /// The bare sign, which fills the square.
    fn alone(size: usize) -> Self {
        let (wide, high, top, hole, eye) = match size {
            16 => (16.0, 14.0, 1.0, 3.0, 6.0),
            20 => (20.0, 18.0, 1.0, 3.6, 7.5),
            24 => (24.0, 21.0, 1.0, 4.25, 8.5),
            28 => (28.0, 24.0, 2.0, 4.9, 10.0),
            32 => (32.0, 28.0, 2.0, 5.6, 11.5),
            _ => {
                let high = (size as f32 / WIDE).floor();
                return Self { wide: size as f32, ..Self::plain(high, ((size as f32 - high) / 2.0).floor()) };
            }
        };
        Self { wide, high, top, hole, eye }
    }

    /// The sign on a square.
    fn framed(size: usize) -> Self {
        let n = size as f32;
        match size {
            16 => Self { wide: 12.0, high: 10.0, top: 3.0, hole: 2.0, eye: 4.0 },
            20 => Self { wide: 14.0, high: 12.0, top: 4.0, hole: 2.5, eye: 5.0 },
            24 => Self { wide: 16.0, high: 14.0, top: 5.0, hole: 3.0, eye: 6.0 },
            32 => Self { wide: 22.0, high: 19.0, top: 6.0, hole: 3.9, eye: 7.5 },
            // Its feet are heavy, so it is a little above the middle.
            0..=64 => {
                let high = (n * 0.58).round();
                Self::plain(high, ((n - high) / 2.0 - 0.035 * n).round())
            }
            _ => Self::plain(n * 148.0 / 256.0, n * 45.0 / 256.0),
        }
    }

    /// How far a point is from the edge of the body, and from that of the hole.
    fn at(&self, size: usize, x: f32, y: f32) -> (f32, f32) {
        let x = x - size as f32 / 2.0;
        let body = mark::distance(x / self.wide * WIDE, (y - self.top) / self.high - 0.5, 0.0) * self.high;
        (body, x.hypot(y - self.top - self.eye) - self.hole)
    }
}

fn cover(d: f32) -> f32 {
    (0.5 - d).clamp(0.0, 1.0)
}

fn point(rgb: [f32; 3], a: f32) -> [u8; 4] {
    let q = |v: f32| (v * 255.0 + 0.5) as u8;
    [q(rgb[0]), q(rgb[1]), q(rgb[2]), q(a)]
}

fn picture_of(size: usize, paint: impl Fn(f32, f32) -> [u8; 4]) -> Vec<[u8; 4]> {
    (0..size * size).map(|i| paint((i % size) as f32 + 0.5, (i / size) as f32 + 0.5)).collect()
}

/// The program. The points of a square picture, line by line: red, green, blue and
/// opacity. The colours are not multiplied by the opacity in an icon.
pub fn picture(size: usize) -> Vec<[u8; 4]> {
    let (n, fit) = (size as f32, Fit::framed(size));
    // Large icons keep a little distance from others.
    let half = if size > 64 { n * 118.0 / 256.0 } else { n / 2.0 - (n * 0.042).floor() };
    let line = (n / 170.0).max(1.0);
    picture_of(size, |x, y| {
        // A square whose sides turn into its corners without a joint.
        const ROUND: f32 = 5.0;
        let (a, b) = ((x - n / 2.0).abs() / half, (y - n / 2.0).abs() / half);
        let r = (a.powf(ROUND) + b.powf(ROUND)).max(1e-9).powf(1.0 / ROUND);
        let steep = ((a / r).powf(2.0 * ROUND - 2.0) + (b / r).powf(2.0 * ROUND - 2.0)).sqrt().max(1e-3);
        let edge = (r - 1.0) * half / steep;
        let (body, hole) = fit.at(size, x, y);
        // On a dark ground, a fine line shows where it ends.
        let light = (cover(body) * (1.0 - cover(hole))).max(0.12 * cover(edge.abs() - line));
        point(std::array::from_fn(|i| INK[i] + (PAPER[i] - INK[i]) * light), cover(edge))
    })
}

/// Next to the clock: full while she listens. While she is deaf, full and empty have
/// changed places. `tone`: that of the taskbar.
pub fn tray(size: usize, tone: Tone, listens: bool) -> Vec<[u8; 4]> {
    let (fit, color) = (Fit::alone(size), tone.writing());
    let line = (size as f32 / 11.0).max(1.4);
    picture_of(size, |x, y| {
        let (body, hole) = fit.at(size, x, y);
        let full = cover(body) * (1.0 - cover(hole));
        let empty = cover((body + line / 2.0).abs() - line / 2.0).max(cover(hole + 0.36 * fit.hole));
        point(color, if listens { full } else { empty })
    })
}

/// Whether the taskbar is light or dark, which differs from the apps.
pub fn taskbar_tone() -> Tone {
    let (mut light, mut size) = (0u32, 4u32);
    let read = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER, w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"), w!("SystemUsesLightTheme"), RRF_RT_REG_DWORD, None,
            Some((&raw mut light).cast()), Some(&mut size),
        )
    };
    // The taskbar is dark until somebody changes it.
    if read.is_ok() && light != 0 { Tone::Light } else { Tone::Dark }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(points: &[[u8; 4]], size: usize, x: usize, y: usize) -> [u8; 4] {
        points[y * size + x]
    }

    #[test]
    fn the_program_is_paper_on_ink() {
        let (ink, paper) = (point(INK, 1.0), point(PAPER, 1.0));
        for size in SIZES {
            let icon = picture(size);
            assert_eq!(icon.len(), size * size);
            let middle = size / 2;
            assert!(at(&icon, size, 0, 0)[3] < 90 && at(&icon, size, size - 1, size - 1)[3] < 90, "{size}: the corners are round");
            // Down the middle: ink, the sign, its hole, the sign, ink.
            let mut seen: Vec<char> = Vec::new();
            for y in 1..size - 1 {
                let p = at(&icon, size, middle, y);
                let c = if p == ink { 'i' } else if p == paper { 'p' } else { continue };
                if seen.last() != Some(&c) {
                    seen.push(c);
                }
            }
            assert_eq!(seen, ['i', 'p', 'i', 'p', 'i'], "{size}");
            for y in 0..size {
                for x in 0..middle {
                    assert_eq!(at(&icon, size, x, y), at(&icon, size, size - 1 - x, y), "{size}: both sides are equal");
                }
            }
        }
    }

    #[test]
    fn next_to_the_clock_it_can_be_read() {
        for size in [16, 20, 24, 28, 32, 40, 48] {
            for (tone, color) in [(Tone::Dark, PAPER), (Tone::Light, INK)] {
                let [full, deaf] = [true, false].map(|listens| tray(size, tone, listens));
                assert!(full.iter().chain(&deaf).all(|p| p[..3] == point(color, 1.0)[..3]), "one colour");
                let fit = Fit::alone(size);
                let (middle, eye) = (size / 2, fit.eye as usize + fit.top as usize);
                // What is full is empty in the other one, and the other way round.
                assert!(at(&full, size, middle, eye)[3] == 0 && at(&deaf, size, middle, eye)[3] == 255, "{size}");
                let belly = (fit.top + fit.eye + fit.hole + 0.06 * fit.high) as usize;
                assert!(at(&full, size, middle, belly)[3] == 255 && at(&deaf, size, middle, belly)[3] < 60, "{size}: {:?}", at(&deaf, size, middle, belly));
                // It fills the width, and its lowest line lies on whole points.
                let row = |y: usize| (0..size).map(|x| u32::from(at(&full, size, x, y)[3])).max().unwrap();
                let (first, last) = (fit.top as usize, (fit.top + fit.high) as usize - 1);
                assert!(row(last) > 200 && row(first) > 150 && (last + 1 == size || row(last + 1) < 30), "{size}: {} {}", row(first), row(last));
                assert!((0..size).any(|y| at(&full, size, 0, y)[3] > 100), "{size}: as wide as it can be");
            }
        }
    }

    /// The program file gets its icon from there.
    #[test]
    fn the_file_shows_the_same() {
        let ico = include_bytes!("../assets/logo/autumn.ico");
        let word = |i: usize| u32::from_le_bytes(ico[i..i + 4].try_into().unwrap()) as usize;
        assert_eq!(usize::from(ico[4]), SIZES.len());
        for (i, &size) in SIZES.iter().enumerate().take_while(|(_, n)| **n <= 64) {
            let entry = 6 + 16 * i;
            let points = &ico[word(entry + 12) + 40..][..size * size * 4];
            let own: Vec<u8> = picture(size).chunks(size).rev().flatten().flat_map(|p| [p[2], p[1], p[0], p[3]]).collect();
            assert!(usize::from(ico[entry]) == size && points == own, "{size}: cargo run --example icons logo assets/logo");
        }
    }
}
