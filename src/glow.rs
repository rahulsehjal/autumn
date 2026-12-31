//! Autumn's pointer as a picture: her sign, turned until its tip touches the
//! place. It is ink with a rim of paper, so it is seen on every ground. While she
//! works it glows: paper light close to it, and a shade of ink around that for
//! pages that are white themselves.
use crate::mark::{self, HOLE, HOLE_RADIUS, TIP};
use crate::theme::{INK, PAPER, Tone};
use std::sync::LazyLock;

/// How large the picture is, at a scaling of 100 %. The place is in its middle.
const BOX: f32 = 112.0;
/// The sign at work, and in its seat in the capsule. The pointer of Windows is 19
/// high.
const HIGH: f32 = 30.0;
pub const SEAT: f32 = 22.0;
/// It points to the upper left, and its left side is upright, as with every other
/// pointer. The sides of the sign lean by just so much.
pub const TURN: f32 = -32.0;
const RIM: f32 = 1.6;
/// The radius of the dot that writes.
const DOT: f32 = 4.6;
/// The glow ends this far from the rim.
const REACH: f32 = 17.0;

/// Soft light around a line: 1 on it, a quarter at `width`.
pub fn falloff(d: f32, width: f32) -> f32 {
    let w = width * width;
    let q = w / (w + d * d);
    q * q
}

/// From 0 to 1 without a jerk at either end.
pub fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// `hypot` is exact and slow.
fn long(x: f32, y: f32) -> f32 {
    (x * x + y * y).sqrt()
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// How she looks at one moment.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pose {
    /// 0: at work, with her tip at the place. 1: in the capsule, upright and with her
    /// middle there.
    pub seat: f32,
    /// 1: ink with a rim of paper, for any ground. 0: in the colours of the capsule.
    pub dress: f32,
    /// Degrees to the right, while she flies.
    pub lean: f32,
    /// How hard she presses, from 0 to 1.
    pub press: f32,
    /// How far her eye is open: 1 as in the logo.
    pub hole: f32,
    /// 1: she is a drop of ink around the place, because she writes.
    pub dot: f32,
    pub glow: f32,
    /// The place is this far from the middle of the picture, less than a point.
    pub slip: (f32, f32),
}

impl Default for Pose {
    fn default() -> Self {
        Self { seat: 0.0, dress: 1.0, lean: 0.0, press: 0.0, hole: 1.0, dot: 0.0, glow: 0.0, slip: (0.0, 0.0) }
    }
}

/// The distance from the edge of the sign without its hole, worked out once for
/// the right half. Up to `FAR` from its middle, in steps of 1 / `FINE`.
const FAR: usize = 2;
const FINE: usize = 96;
const SIDE: usize = FAR * FINE + 2;

static FIELD: LazyLock<Vec<f32>> = LazyLock::new(|| {
    let at = |i: usize| i as f32 / FINE as f32;
    (0..SIDE * 2 * SIDE).map(|i| mark::distance(at(i % SIDE), at(i / SIDE) - FAR as f32, 0.0)).collect()
});

fn body(field: &[f32], (x, y): (f32, f32)) -> f32 {
    let most = FAR as f32;
    let (a, b) = (x.abs().min(most), y.clamp(-most, most));
    // Whatever lies outside is about as much farther away.
    let more = if x.abs() > most || y.abs() > most { long(x.abs() - a, y - b) } else { 0.0 };
    let (x, y) = (a * FINE as f32, (b + most) * FINE as f32);
    let (i, k) = (x as usize, y as usize);
    let (u, v, at) = (x - i as f32, y - k as f32, k * SIDE + i);
    let (up, low) = (&field[at..at + 2], &field[at + SIDE..at + SIDE + 2]);
    mix(mix(up[0], up[1], u), mix(low[0], low[1], u), v) + more
}

/// Two shapes that run into each other like drops, over so many points.
fn melt(a: f32, b: f32, over: f32) -> f32 {
    let near = (over - (a - b).abs()).max(0.0);
    a.min(b) - near * near / (4.0 * over.max(0.01))
}

/// Lay a colour over what is there. `c` is already multiplied by its opacity.
fn over(c: &mut [f32; 4], rgb: [f32; 3], a: f32) {
    for i in 0..3 {
        c[i] = rgb[i] * a + c[i] * (1.0 - a);
    }
    c[3] = a + c[3] * (1.0 - a);
}

fn packed(c: [f32; 4]) -> u32 {
    let q = |v: f32| (v * 255.0 + 0.5) as u32;
    q(c[3]) << 24 | q(c[0]) << 16 | q(c[1]) << 8 | q(c[2])
}

pub struct Pointer {
    pub side: usize,
    pub scale: f32,
}

impl Pointer {
    pub fn new(scale: f32) -> Self {
        Self { side: (BOX * scale).round() as usize & !1, scale }
    }

    /// What is left of a click after `t`, from 0 to 1: a fine ring of paper with one of
    /// ink around it, which run outwards. A picture of its own, as large as the other.
    pub fn ring(&self, out: &mut [u32], t: f32) {
        let t = t.clamp(0.0, 1.0);
        let (radius, seen, wide) = (5.0 + 20.0 * (1.0 - (1.0 - t).powi(3)), 1.0 - t * t, 1.0 - 0.35 * t);
        let at = |i: usize| (i as f32 + 0.5 - (self.side / 2) as f32) / self.scale;
        let cover = |d: f32| (0.5 - d * self.scale).clamp(0.0, 1.0);
        for (i, out) in out.iter_mut().enumerate() {
            let off = long(at(i % self.side), at(i / self.side)) - radius;
            let mut c = [0.0; 4];
            if off.abs() < 3.0 {
                over(&mut c, INK, 0.85 * seen * cover((off - 1.15 * wide).abs() - 0.55 * wide));
                over(&mut c, PAPER, seen * cover(off.abs() - 0.7 * wide));
            }
            *out = packed(c);
        }
    }

    /// `tone`: what the capsule looks like.
    pub fn draw(&self, out: &mut [u32], p: &Pose, tone: Tone) {
        let (field, scale, middle) = (&**FIELD, self.scale, (self.side / 2) as f32);
        let work = 1.0 - p.seat;
        // As a drop, the sign shrinks into its own tip.
        let high = mix(HIGH, SEAT, p.seat) * (1.0 - smooth(p.dot)).max(0.01);
        let (sin, cos) = (TURN * work + p.lean).to_radians().sin_cos();
        // What she presses against stays where it is.
        let (flat, broad) = (high * (1.0 - 0.13 * p.press), high * (1.0 + 0.055 * p.press));
        // From a point of the picture into the sign, as if it were 1 high.
        let into = |x: f32, y: f32| ((x * cos + y * sin) / broad, (y * cos - x * sin) / flat + TIP.1 * work);
        let drop = (mix(-2.0, DOT, p.dot), 5.0 * p.dot * (1.0 - p.dot) * 4.0);

        // If the capsule is ink itself, her eye opens until all of her is paper, and a
        // pupil of ink appears in it.
        let dressed = p.dress;
        let turned = if tone == Tone::Dark { 1.0 - dressed } else { 0.0 };
        let hole = HOLE_RADIUS * p.hole * high * (1.0 - 1.5 * p.dot).max(0.0);
        let (eye, pupil) = (mix(hole, 0.8 * high, smooth(turned / 0.7)), hole * smooth(turned * 2.0 - 1.0));
        let rim = RIM * dressed;

        let glow = p.glow * dressed;
        let reach = REACH * (0.75 + 0.25 * glow).min(1.05);
        let cover = |d: f32| (0.5 - d * scale).clamp(0.0, 1.0);
        let edge = BOX / 2.0 - 1.0;
        for (row, out) in out.chunks_exact_mut(self.side).enumerate() {
            out.fill(0);
            let y0 = (row as f32 + 0.5 - middle) / scale;
            let half = (edge * edge - y0 * y0).max(0.0).sqrt() * scale;
            let (begin, end) = ((middle - half).ceil() as usize, (middle + half).floor() as usize);
            let mut next = begin;
            while next < end {
                let i = next;
                next += 1;
                let x0 = (i as f32 + 0.5 - middle) / scale;
                let (x, y) = (x0 - p.slip.0 / scale, y0 - p.slip.1 / scale);
                let distance = |x: f32, y: f32| {
                    let (at, dot) = (into(x, y), long(x, y) - drop.0);
                    let d = if p.dot < 1.0 { body(field, at) * high } else { dot };
                    (if p.dot > 0.0 { melt(d, dot, drop.1) } else { d }, at)
                };
                let (d, at) = distance(x, y);
                let gap = d - rim;
                // Where there is nothing, there is nothing next to it either.
                if gap > reach {
                    next += (0.8 * (gap - reach) * scale) as usize;
                    continue;
                }
                let mut c = [0.0; 4];
                let mut over = |rgb: [f32; 3], a: f32| over(&mut c, rgb, a);
                if d > -1.0 {
                    // Nothing may be cut off at the edge of the picture.
                    let fade = ((edge - long(x0, y0)) / 6.0).clamp(0.0, 1.0) * smooth(1.0 - gap / reach);
                    if glow > 0.0 {
                        over(INK, 0.17 * glow * fade * mix(0.4, 1.0, smooth(gap / 6.0)));
                    }
                    if dressed > 0.0 && gap < 8.0 {
                        // Light has no shadow.
                        over(INK, 0.36 * dressed * (1.0 - 0.5 * glow).max(0.0) * smooth(1.0 - (distance(x, y - 1.5).0 - rim + 2.0) / 8.0));
                    }
                    if glow > 0.0 {
                        over(PAPER, (0.72 * glow * falloff(gap.max(0.0), 4.6) * fade).min(1.0));
                    }
                    over(PAPER, dressed * cover(gap));
                }
                if d < 1.0 {
                    let from = long(at.0 - HOLE.0, at.1 - HOLE.1) * high;
                    let (light, dark) = (cover(from - eye) * f32::from(eye > 0.0), cover(from - pupil) * f32::from(pupil > 0.0));
                    over(std::array::from_fn(|i| mix(mix(INK[i], PAPER[i], light), INK[i], dark)), cover(d));
                }
                out[i] = packed(c);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paint(scale: f32, p: &Pose, tone: Tone) -> (Pointer, Vec<u32>) {
        let art = Pointer::new(scale);
        let mut points = vec![7; art.side * art.side];
        art.draw(&mut points, p, tone);
        (art, points)
    }

    #[test]
    fn the_tip_is_in_the_middle_and_ink_has_a_rim_of_paper() {
        for scale in [1.0, 1.75] {
            let (art, points) = paint(scale, &Pose::default(), Tone::Dark);
            let at = |x: f32, y: f32| points[(art.side as f32 / 2.0 + y * scale) as usize * art.side + (art.side as f32 / 2.0 + x * scale) as usize];
            // Along the line from the tip through the middle of the sign.
            let along = |far: f32| at(far * 0.574, far * 0.819);
            let light = |c: u32| c >> 8 & 255;
            assert!(along(2.5) >> 24 == 255 && light(along(2.5)) < 40, "ink behind the tip: {:08x}", along(2.5));
            assert!(light(along(-0.9)) > 200, "paper before it: {:08x}", along(-0.9));
            assert!(light(along(12.0)) > 225 && light(along(24.0)) < 40, "the hole and the body");
            assert!(at(-9.0, -9.0) >> 24 < 12, "{:08x}", at(-9.0, -9.0));
        }
    }

    #[test]
    fn nothing_is_cut_off_and_the_colours_fit() {
        let still = Pose::default();
        let fits = |art: &Pointer, points: &[u32], what: &str| {
            assert!(points.iter().all(|c| [c >> 16 & 255, c >> 8 & 255, c & 255].iter().all(|v| *v <= c >> 24)), "the colours never exceed the opacity: {what}");
            let last = art.side - 1;
            assert!((0..art.side).all(|i| [i, last * art.side + i, i * art.side, i * art.side + last].iter().all(|k| points[*k] == 0)), "{what}");
        };
        for p in [
            still,
            Pose { glow: 1.2, lean: 12.0, press: 1.0, ..still },
            Pose { glow: 1.2, lean: -12.0, slip: (0.5, -0.5), ..still },
            Pose { dot: 1.0, glow: 1.0, ..still },
            Pose { dot: 0.5, seat: 0.5, glow: 0.5, hole: 0.3, ..still },
            Pose { seat: 1.0, ..still },
            Pose { seat: 1.0, dress: 0.4, ..still },
        ] {
            for scale in [1.0, 1.25, 1.75] {
                let (art, points) = paint(scale, &p, Tone::Light);
                fits(&art, &points, &format!("{p:?}"));
            }
        }
        // A ring runs outwards from the place, fades, and is of both colours.
        let mut before = 0;
        for t in [0.0, 0.3, 0.6, 0.95] {
            let art = Pointer::new(1.25);
            let mut points = vec![7; art.side * art.side];
            art.ring(&mut points, t);
            fits(&art, &points, &format!("ring {t}"));
            let row = &points[art.side / 2 * art.side..][..art.side / 2];
            let most = |light: bool| (0..row.len()).filter(|i| ((row[*i] >> 8 & 255) * 2 > row[*i] >> 24) == light).max_by_key(|i| row[*i] >> 24).unwrap();
            let (paper, ink) = (row.len() - most(true), row.len() - most(false));
            assert!(ink > paper && paper > before && row[row.len() - 1] == 0, "{t}: {ink} {paper}");
            before = paper;
        }
    }

    #[test]
    fn in_her_seat_she_is_the_sign_of_the_capsule() {
        for tone in [Tone::Dark, Tone::Light] {
            let (art, points) = paint(1.0, &Pose { seat: 1.0, dress: 0.0, ..Pose::default() }, tone);
            let seen: Vec<(usize, usize)> = (0..points.len()).filter(|i| points[*i] >> 24 > 127).map(|i| (i % art.side, i / art.side)).collect();
            let (top, bottom) = (seen.iter().map(|p| p.1).min().unwrap(), seen.iter().map(|p| p.1).max().unwrap());
            let (left, right) = (seen.iter().map(|p| p.0).min().unwrap(), seen.iter().map(|p| p.0).max().unwrap());
            assert_eq!((bottom + 1 - top, top + bottom + 1, left + right + 1), (SEAT as usize, art.side, art.side), "{tone:?}");
            let foot = points[(art.side / 2 + 6) * art.side + art.side / 2];
            assert!((foot >> 8 & 255) as f32 / 255.0 - tone.writing()[1] < 0.01, "{tone:?}: {foot:08x}");
        }
    }
}
