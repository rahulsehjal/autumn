//! The capsule that Autumn lives in: one piece of ink, or of paper, that changes
//! its size. Two soft shadows are all that there is around it. This knows how to
//! paint it, and what can lie on it: round areas, words, and a voice.
use crate::paint::{Area, Color, Picture};
use crate::theme::{INK, Tone};
use std::sync::LazyLock;

/// At rest it is a round seat for her sign, so large at a scaling of 100 %, as
/// everything here.
pub const SEAT: f32 = 44.0;
/// So high is it with one line of words. Its ends are half circles.
pub const HIGH: f32 = 48.0;
/// The radius of its corners when it is higher.
pub const CORNER: f32 = 28.0;
/// So far around it there is shadow.
pub const AROUND: f32 = 40.0;
/// Pictures for which the loudness is remembered: more than a second.
pub const TRAIL: usize = 96;

/// A little of the screen shines through it. The fine line inside its edge keeps
/// it apart from a ground of the same colour.
const SOLID: f32 = 0.97;
const HAIR: f32 = 0.14;
/// The shadow where it touches the screen, and the one that it throws: how soft
/// they are, how far down they fall, and how strong they are.
const SHADOWS: [(f32, f32, f32); 2] = [(1.6, 1.0, 0.22), (10.5, 7.0, 0.30)];

/// The bars of a voice: how wide they are, from one to the next, and how high the
/// highest is.
pub const BAR: (f32, f32, f32) = (2.5, 5.0, 22.0);

/// The radius of its corners, if it is so high.
pub fn round(high: f32) -> f32 {
    (high / 2.0).min(CORNER)
}

/// The picture that is being painted. All places on it are counted in points from
/// its corner, however large things are on this screen.
pub struct Canvas<'a> {
    pub out: &'a mut [u32],
    /// So many points there are in a line, and so many of them are used.
    pub stride: usize,
    pub size: (usize, usize),
    pub scale: f32,
}

/// A picture of some words, and what is to be seen of it.
pub struct Words<'a> {
    pub picture: &'a Picture,
    /// Where its corner is.
    pub at: (f32, f32),
    pub seen: f32,
    /// Only what is between these is seen, and it fades over so many points.
    pub from: (f32, f32),
    pub to: (f32, f32),
    /// The same for the lower end.
    pub rows: (f32, f32),
    pub front: Option<Front<'a>>,
    /// From here on it is new, and only a part of it is seen yet.
    pub new: Option<(f32, f32)>,
    /// A light runs over the words. Here is its middle, and how wide it is.
    pub light: Option<(f32, f32)>,
}

/// Words that come one after the other.
pub struct Front<'a> {
    /// How high a line of the text is, and how far each of them has come.
    pub line: f32,
    pub ends: &'a [f32],
    /// It is no hard edge, but so wide.
    pub soft: f32,
    /// So much is seen of what comes behind it.
    pub rest: f32,
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How dark a soft shadow is, so many times its softness away from its edge.
fn shade(far: f32) -> f32 {
    const FINE: f32 = 64.0;
    static SHADE: LazyLock<Vec<f32>> = LazyLock::new(|| (0..(8.0 * FINE) as usize).map(|i| 1.0 / (1.0 + (1.702 * (i as f32 / FINE - 4.0)).exp())).collect());
    // Beyond that it is as good as over, and must not end in a step.
    let at = (far + 4.0) * FINE;
    if at < 0.0 { 1.0 } else { SHADE.get(at as usize).map_or(0.0, |s| (s - 0.0011).max(0.0)) }
}

/// One colour over another. `a`: how much of it is seen, from 0 to 256.
pub fn over(ink: u32, a: u32, below: u32) -> u32 {
    let part = |c: u32, shift: u32| (c >> shift & 255) * a >> 8;
    let through = 255 - part(ink, 24);
    [24, 16, 8, 0].iter().fold(0, |all, &s| all | (part(ink, s) + ((below >> s & 255) * through + 127) / 255).min(255) << s)
}

/// A colour without its opacity, as `over` wants it.
fn solid([r, g, b, _]: Color) -> u32 {
    let q = |v: f32| (v * 255.0 + 0.5) as u32;
    255 << 24 | q(r) << 16 | q(g) << 8 | q(b)
}

impl Canvas<'_> {
    /// Paint the capsule, its shadows, and nothing everywhere else.
    pub fn sheet(&mut self, a: Area, tone: Tone) {
        let (s, (wide, high)) = (self.scale, self.size);
        let r = round(a.3 / s) * s;
        let (cx, cy) = (a.0 + a.2 / 2.0, a.1 + a.3 / 2.0);
        let (hx, hy) = ((a.2 / 2.0 - r).max(0.0), (a.3 / 2.0 - r).max(0.0));
        let hair = (0.8 * s).max(1.0);
        let (ground, writing) = (tone.ground(), tone.writing());
        // A point that is so far from the edge, and in so much shadow.
        let paint = |d: f32, dark: f32| {
            let inside = (0.5 - d).clamp(0.0, 1.0);
            let line = HAIR * (inside - (0.5 - d - hair).clamp(0.0, 1.0));
            let body = SOLID * inside;
            let through = (1.0 - body) * (1.0 - line);
            let part = |i: usize| (((INK[i] * dark * through + ground[i] * body * (1.0 - line) + writing[i] * line) * 255.0) + 0.5) as u32;
            let opacity = ((1.0 - (1.0 - dark) * through) * 255.0 + 0.5) as u32;
            opacity << 24 | part(0).min(opacity) << 16 | part(1).min(opacity) << 8 | part(2).min(opacity)
        };
        // Whatever shadow there is, one hardly sees it through the capsule.
        let within = paint(-r - 9.0, 0.4);
        // Between the round ends, only the height matters, and between those above
        // and below, it does not.
        let from = ((cx - hx).ceil().max(0.0) as usize).min(wide);
        let to = ((cx + hx).floor().max(0.0) as usize).clamp(from, wide);
        let falls = SHADOWS.iter().map(|x| x.1 * s).fold(0.0, f32::max);
        let mut flat = None;
        for y in 0..high {
            let dy = y as f32 + 0.5 - cy;
            if dy <= hy && dy >= falls - hy {
                let first = *flat.get_or_insert(y);
                if first < y {
                    self.out.copy_within(first * self.stride..first * self.stride + wide, y * self.stride);
                    continue;
                }
            }
            // How far it is from the straight part, if the capsule lay lower.
            let under = |down: f32| ((dy - down).abs() - hy).max(0.0).powi(2);
            let (own, shadows) = (under(0.0), SHADOWS.map(|(soft, down, strong)| (under(down * s), 1.0 / (soft * s), strong)));
            let point = |nx: f32| {
                let far = |ny: f32| (nx * nx + ny).sqrt() - r;
                let d = far(own);
                if d < -0.5 - hair { within } else { paint(d, 1.0 - shadows.iter().fold(1.0, |light, (ny, fine, strong)| light * (1.0 - strong * shade(far(*ny) * fine)))) }
            };
            let row = &mut self.out[y * self.stride..][..wide];
            row[from..to].fill(point(0.0));
            for x in (0..from).chain(to..wide) {
                row[x] = point(((x as f32 + 0.5 - cx).abs() - hx).max(0.0));
            }
        }
    }

    /// Go through all points in this area, and paint each as strongly as `cover`
    /// says for its middle.
    pub fn each(&mut self, a: Area, c: Color, cover: impl Fn(f32, f32) -> f32) {
        let range = |from: f32, long: f32, most: usize| {
            let to = (from + long).ceil().clamp(0.0, most as f32) as usize;
            (from.floor().max(0.0) as usize).min(to)..to
        };
        let ink = solid(c);
        for y in range(a.1, a.3, self.size.1) {
            for x in range(a.0, a.2, self.size.0) {
                let a = (cover(x as f32 + 0.5, y as f32 + 0.5) * c[3] * 256.0 + 0.5) as u32;
                if a > 0 {
                    let to = &mut self.out[y * self.stride + x];
                    *to = over(ink, a.min(256), *to);
                }
            }
        }
    }

    /// An area with round corners.
    pub fn fill(&mut self, a: Area, radius: f32, c: Color) {
        let (cx, cy) = (a.0 + a.2 / 2.0, a.1 + a.3 / 2.0);
        let r = radius.min(a.2 / 2.0).min(a.3 / 2.0);
        let (hx, hy) = (a.2 / 2.0 - r, a.3 / 2.0 - r);
        self.each((a.0 - 1.0, a.1 - 1.0, a.2 + 2.0, a.3 + 2.0), c, |x, y| {
            let (nx, ny) = (((x - cx).abs() - hx).max(0.0), ((y - cy).abs() - hy).max(0.0));
            (0.5 + r - (nx * nx + ny * ny).sqrt()).clamp(0.0, 1.0)
        });
    }

    /// A voice, as a row of bars with round ends: dots where it is quiet. `first`
    /// is the middle of the first one, and the others follow `way` from there: 1
    /// to the right, or -1 to the left. `loud` knows how loud it is at each of
    /// them, and `count` how many there are. A part of one is only seen faintly.
    pub fn bars(&mut self, first: (f32, f32), way: f32, count: f32, loud: impl Fn(usize) -> f32, c: Color) {
        let s = self.scale;
        let (wide, next, most) = BAR;
        for i in 0..count.ceil().max(0.0) as usize {
            let level = loud(i).clamp(0.0, 1.0);
            // Neighbours are never equally high, as in every real voice.
            let own = 0.80 + 0.20 * (i as f32 * 2.4).sin();
            let high = wide + (most - wide) * level.powf(0.85) * own;
            let x = first.0 + way * i as f32 * next * s;
            // Dots are quieter than bars.
            let part = (count - i as f32).min(1.0) * (0.45 + 0.55 * smooth(level * 4.0));
            self.fill((x - wide / 2.0 * s, first.1 - high / 2.0 * s, wide * s, high * s), wide / 2.0 * s, [c[0], c[1], c[2], c[3] * part]);
        }
    }

    /// Put words on it.
    pub fn write(&mut self, w: &Words) {
        let (left, top) = (w.at.0.round() as isize, w.at.1.round() as isize);
        let begin = left.max(0).max(w.from.0 as isize) as usize;
        let end = (left + w.picture.wide as isize).min(self.size.0 as isize).min(w.to.0.ceil() as isize).max(0) as usize;
        if begin >= end || w.seen <= 0.0 {
            return;
        }
        // How much is seen in each column of a line that has come so far.
        let columns = |front: Option<(f32, f32, f32)>| -> Vec<u32> {
            let column = |x: usize| {
                let x = x as f32 + 0.5;
                let within = x - left as f32;
                let mut a = w.seen * smooth((x - w.from.0) / w.from.1.max(0.01)) * smooth((w.to.0 - x) / w.to.1.max(0.01));
                if let Some((end, soft, rest)) = front {
                    a *= rest + (1.0 - rest) * smooth((end - within) / soft.max(0.01) + 0.5);
                }
                if let Some((from, seen)) = w.new && within > from {
                    a *= seen;
                }
                if let Some((middle, wide)) = w.light {
                    a *= 0.52 + 0.48 * smooth(1.0 - (within - middle).abs() / wide);
                }
                (a * 256.0 + 0.5) as u32
            };
            (begin..end).map(column).collect()
        };
        let mut seen = if w.front.is_some() { Vec::new() } else { columns(None) };
        let mut now = usize::MAX;
        for y in 0..w.picture.high {
            let to = top + y as isize;
            // The capsule may not be high enough yet.
            let low = smooth((w.rows.0 - to as f32) / w.rows.1);
            if let Some(f) = &w.front {
                let line = ((y as f32 / f.line) as usize).min(f.ends.len().saturating_sub(1));
                if line != now {
                    (now, seen) = (line, columns(Some((f.ends.get(line).copied().unwrap_or(0.0), f.soft, f.rest))));
                }
            }
            if to < 0 || to as usize >= self.size.1 || low == 0.0 {
                continue;
            }
            let low = (low * 256.0) as u32;
            let from = &w.picture.points[y * w.picture.wide..][(begin as isize - left) as usize..];
            for ((out, &ink), &a) in self.out[to as usize * self.stride..][begin..end].iter_mut().zip(from).zip(&seen) {
                let a = a * low >> 8;
                if ink != 0 && a != 0 {
                    *out = over(ink, a, *out);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOTH: [Tone; 2] = [Tone::Dark, Tone::Light];

    /// A capsule on a picture that is a little wider than what is used of it.
    fn paint(scale: f32, (w, h): (f32, f32), tone: Tone, more: impl FnOnce(&mut Canvas)) -> (usize, usize, Vec<u32>) {
        let size = (((w + 2.0 * AROUND) * scale).ceil() as usize, ((h + 2.0 * AROUND) * scale).ceil() as usize);
        let mut out = vec![7; (size.0 + 5) * size.1];
        let mut c = Canvas { out: &mut out, stride: size.0 + 5, size, scale };
        c.sheet((AROUND * scale, AROUND * scale, w * scale, h * scale), tone);
        more(&mut c);
        (size.0, size.1, out)
    }

    #[test]
    fn it_is_solid_and_its_shadow_ends_before_the_picture_does() {
        for tone in BOTH {
            for scale in [1.0, 1.5, 1.75] {
                for size in [(SEAT, SEAT), (300.0, HIGH), (460.0, 180.0)] {
                    let (wide, high, out) = paint(scale, size, tone, |_| ());
                    let at = |x: usize, y: usize| out[y * (wide + 5) + x];
                    assert!((0..wide).all(|x| at(x, 0) >> 24 < 3 && at(x, high - 1) >> 24 < 3) && (0..high).all(|y| at(0, y) >> 24 < 3 && at(wide - 1, y) >> 24 < 3), "{tone:?} {size:?}");
                    let middle = at(wide / 2, high / 2);
                    assert!(middle >> 24 > 244 && (middle >> 16 & 255 > 128) == (tone == Tone::Light), "{middle:08x}");
                    let below = at(wide / 2, high - (AROUND * scale * 0.75) as usize) >> 24;
                    let above = at(wide / 2, (AROUND * scale * 0.75) as usize) >> 24;
                    assert!(below > 20 && above < below, "the light comes from above: {above} {below}");
                    // The colours never exceed the opacity.
                    assert!((0..high).all(|y| (0..wide).all(|x| [16, 8, 0].iter().all(|s| at(x, y) >> s & 255 <= at(x, y) >> 24))));
                    assert!((0..high).all(|y| at(wide + 2, y) == 7), "only the picture is painted");
                }
            }
        }
    }

    #[test]
    fn a_fine_line_keeps_it_apart_from_a_ground_of_its_colour() {
        for tone in BOTH {
            let (wide, _, out) = paint(1.0, (200.0, HIGH), tone, |_| ());
            let red = |y: usize| (out[y * (wide + 5) + wide / 2] >> 16 & 255) as i32;
            let top = AROUND as usize;
            assert!((red(top) - red(top + 3)).abs() > 20 && (red(top + 1) - red(top + 3)).abs() < 4, "{tone:?}: {} {}", red(top), red(top + 3));
        }
    }

    #[test]
    fn words_fade_where_they_should() {
        let ink = Picture { wide: 300, high: 20, points: vec![0xFFFF_FFFF; 6000] };
        let bright = |front: Option<Front>, new, x: usize, y: usize| {
            let words = Words { picture: &ink, at: (80.0, 50.0), seen: 1.0, from: (100.0, 20.0), to: (300.0, 20.0), rows: (99.0, 5.0), front, new, light: None };
            let (wide, _, out) = paint(1.0, (330.0, HIGH), Tone::Dark, |c| c.write(&words));
            out[(50 + y) * (wide + 5) + x] >> 16 & 255
        };
        assert!(bright(None, None, 96, 5) < 60 && bright(None, None, 200, 5) == 255 && bright(None, None, 298, 5) < 60);
        // Of two lines, the first is there, and the second only begins.
        let ends = [400.0, 100.0];
        let front = |rest| Some(Front { line: 10.0, ends: &ends, soft: 10.0, rest });
        assert!(bright(front(0.0), None, 250, 5) == 255 && bright(front(0.0), None, 150, 15) == 255 && bright(front(0.0), None, 250, 15) < 40);
        let half = bright(front(0.5), None, 250, 15);
        assert!(half > 110 && half < 170, "{half}");
        assert!(bright(None, Some((100.0, 0.0)), 170, 5) == 255 && bright(None, Some((100.0, 0.0)), 200, 5) < 40);
    }

    #[test]
    fn a_voice_makes_bars_and_silence_dots() {
        let tall = |loud: f32| {
            let (wide, high, out) = paint(2.0, (200.0, HIGH), Tone::Dark, |c| c.bars((240.0, (AROUND + HIGH / 2.0) * 2.0), -1.0, 4.0, |_| loud, Tone::Dark.ink(1.0)));
            (0..high).filter(|y| out[y * (wide + 5) + 240] >> 16 & 255 > 90).count()
        };
        assert!((4..=6).contains(&tall(0.0)), "{}", tall(0.0));
        assert!(tall(1.0) > 30 && tall(1.0) <= 44 && tall(0.4) > tall(0.1), "{}", tall(1.0));
    }
}
