//! Her sign in the capsule, and how it shows what she is doing without any
//! colour: its hole opens with a voice, a dot goes round in it while she is busy,
//! and it nods when she waits for an answer.
use crate::mark::{self, HOLE};
use crate::pill::Canvas;
use crate::theme::{FIRST, SECOND, Tone};
use std::f32::consts::TAU;

/// How high the sign is, at a scaling of 100 %.
pub const SIGN: f32 = 22.0;
/// It sits a little above the middle of its seat, because most of it is below.
pub const LIFT: f32 = 1.0;
/// So much wider is its hole while the dot is in it, and with the loudest voice.
const BUSY: f32 = 1.22;
const LOUD: f32 = 1.35;
/// Seconds from one nod to the next, and for one.
const NODS: f32 = 5.0;
const NOD: f32 = 0.75;
/// She shakes her head for so long.
pub const SHAKE: f32 = 0.45;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    /// Not ready yet.
    Starting,
    /// The microphone is off, or there is none.
    Deaf,
    /// Only its name wakes it up, or a clear order.
    Resting,
    Listening,
    Thinking,
    Working,
    Speaking,
    /// It waits for the user.
    Asking,
    Failed,
}

/// Everything that makes up a look. While one state turns into another, each
/// number moves towards its new value.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pose {
    /// How strong the sign is, and its outline alone.
    pub full: f32,
    pub line: f32,
    /// It is filled from below, so far.
    pub level: f32,
    /// How much a voice shows, and the dot in its hole.
    pub voice: f32,
    pub dot: f32,
}

impl State {
    pub fn pose(self) -> Pose {
        let look = |full, line, voice, dot| Pose { full, line, level: 1.0, voice, dot };
        match self {
            State::Starting => Pose { level: 0.0, ..look(FIRST, 0.5, 0.0, 0.0) },
            State::Deaf => look(0.0, SECOND, 0.0, 0.0),
            State::Resting => look(0.55, 0.0, 0.0, 0.0),
            State::Listening | State::Asking => look(FIRST, 0.0, 1.0, 0.0),
            State::Thinking | State::Working => look(FIRST, 0.0, 0.0, 1.0),
            State::Speaking => look(FIRST, 0.0, 0.8, 0.0),
            State::Failed => look(FIRST, 0.0, 0.0, 0.0),
        }
    }
}

impl Pose {
    /// Her seat, while the sign itself is out and works.
    pub const OUT: Self = Self { full: 0.0, line: 0.26, level: 1.0, voice: 0.0, dot: 0.0 };

    /// Go this part of the way to another one. True while there is more to go.
    pub fn toward(&mut self, to: Self, part: f32) -> bool {
        let mut more = false;
        for (a, b) in [(&mut self.full, to.full), (&mut self.line, to.line), (&mut self.level, to.level), (&mut self.voice, to.voice), (&mut self.dot, to.dot)] {
            *a = if (b - *a).abs() < 0.004 { b } else { *a + (b - *a) * part };
            more |= *a != b;
        }
        more
    }
}

/// How far down she nods, from 0 to 1, so many seconds after she has asked. Two
/// short nods, and then she waits.
pub fn nod(since: f32) -> f32 {
    let t = (since - 0.4) % NODS / NOD;
    if !(0.0..1.0).contains(&t) {
        return 0.0;
    }
    let one = |from: f32, long: f32| ((t - from) / long).clamp(0.0, 1.0);
    (one(0.0, 0.55) * TAU / 2.0).sin().powi(2) + 0.45 * (one(0.55, 0.45) * TAU / 2.0).sin().powi(2)
}

/// Seconds until she nods again.
pub fn until_nod(since: f32) -> f32 {
    if since < 0.4 { 0.4 - since } else { NODS - (since - 0.4) % NODS }
}

/// How far to the side she is, so many seconds after something has gone wrong.
pub fn shake(since: f32) -> f32 {
    let t = since / SHAKE;
    if t >= 1.0 { 0.0 } else { 6.0 * (t * 3.0 * TAU).sin() * (1.0 - t).powi(2) }
}

/// What changes from one picture to the next.
#[derive(Clone, Copy, Default)]
pub struct Moment {
    /// Seconds. The dot goes round once in a second and a bit.
    pub time: f32,
    /// How loud it is, from 0 to 1.
    pub loud: f32,
    /// How far down she nods.
    pub nod: f32,
}

/// Soft light around something, 1 where it touches it.
fn soft(d: f32, wide: f32) -> f32 {
    let q = (d / wide).max(0.0);
    (-q * q).exp()
}

/// Paint her sign with its middle at this place.
pub fn sign(c: &mut Canvas, at: (f32, f32), p: &Pose, m: &Moment, tone: Tone) {
    let (s, high) = (c.scale, SIGN * c.scale);
    let voice = m.loud.clamp(0.0, 1.0) * p.voice;
    let hole = 1.0 + (LOUD - 1.0) * voice + (BUSY - 1.0) * p.dot;
    let at = (at.0, at.1 + 2.4 * m.nod * s);
    // On paper it is a shade, and would look like a stain if it was as strong.
    let halo = if tone == Tone::Dark { 0.19 } else { 0.11 } * voice * p.full;
    let reach = if halo > 0.004 { high * 0.6 + 11.0 * s } else { high * 0.6 + 2.0 };
    let line = (1.3 * s).max(1.2);
    // The dot goes round like an eye that looks for something.
    let (sin, cos) = (m.time * TAU / 1.15).sin_cos();
    let eye = (at.0 + (HOLE.0 + 0.105 * cos) * high, at.1 + (HOLE.1 + 0.105 * sin) * high);
    let full_to = at.1 + (0.54 - 1.08 * p.level) * high;
    let cover = |d: f32| (0.5 - d).clamp(0.0, 1.0);
    c.each((at.0 - reach, at.1 - reach, 2.0 * reach, 2.0 * reach), tone.ink(1.0), |x, y| {
        let d = mark::distance((x - at.0) / high, (y - at.1) / high, hole) * high;
        let body = cover(d);
        let mut a = body * p.full;
        if p.level < 1.0 {
            // It rises like something that is being poured in.
            let wave = 0.045 * high * ((x - at.0) / high * 5.0 + m.time * 4.0).sin() * (1.0 - p.level);
            a *= cover(full_to + wave - y);
        }
        a = a.max((body - cover(d + line)) * p.line);
        if p.dot > 0.0 {
            a = a.max(cover((x - eye.0).hypot(y - eye.1) - 0.066 * high) * p.dot * p.full.max(p.line));
        }
        if halo < 0.004 || d <= 0.0 {
            return a;
        }
        // There is none in her hole, which is an eye, and not a lamp.
        let around = mark::distance((x - at.0) / high, (y - at.1) / high, 0.0) * high;
        if around > 0.0 { a + (1.0 - a) * halo * soft(around, 5.0 * s) } else { a }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pill::{AROUND, SEAT};

    const ALL: [State; 9] = [
        State::Starting, State::Deaf, State::Resting, State::Listening, State::Thinking, State::Working, State::Speaking, State::Asking, State::Failed,
    ];

    /// How bright a point of her sign is, counted from its middle at 100 %.
    fn bright(p: Pose, m: Moment, (x, y): (f32, f32)) -> u32 {
        const S: f32 = 4.0;
        let side = ((SEAT + 2.0 * AROUND) * S) as usize;
        let mut out = vec![0; side * side];
        let mut c = Canvas { out: &mut out, stride: side, size: (side, side), scale: S };
        c.sheet((AROUND * S, AROUND * S, SEAT * S, SEAT * S), Tone::Dark);
        let middle = side as f32 / 2.0;
        sign(&mut c, (middle, middle), &p, &m, Tone::Dark);
        assert!((0..side).all(|i| out[i] >> 24 < 3 && out[i * side] >> 24 < 3), "nothing is cut off");
        out[(middle + y * S) as usize * side + (middle + x * S) as usize] >> 16 & 255
    }

    #[test]
    fn every_state_looks_different() {
        let still = Moment::default();
        // In her body, on its edge, and in the hole.
        let (body, edge, hole) = ((0.0, 5.0), (0.0, -10.6), (0.0, HOLE.1 * SIGN));
        let looks = ALL.map(|s| [body, edge, hole].map(|at| bright(s.pose(), still, at)));
        assert!(looks[0][0] < 40 && looks[0][1] > 90, "she is empty before she is ready: {looks:?}");
        assert!(looks[1][0] < 40 && looks[1][1] > 120, "deaf is an outline: {looks:?}");
        assert!(looks[2][0] > 110 && looks[2][0] < 170 && looks[3][0] > 230 && looks[3][2] < 40, "{looks:?}");
        assert!(bright(Pose::OUT, still, body) < 40 && bright(Pose::OUT, still, edge) > 40);
        let half = Pose { level: 0.5, ..State::Starting.pose() };
        assert!(bright(half, still, (0.0, 5.0)) > 200 && bright(half, still, (0.0, -9.0)) < 60, "she fills from below");
    }

    #[test]
    fn her_hole_opens_with_a_voice() {
        let at = (0.0, (HOLE.1 + mark::HOLE_RADIUS * 1.2) * SIGN);
        let loud = |loud| bright(State::Listening.pose(), Moment { loud, ..Default::default() }, at);
        assert!(loud(0.0) > 200 && loud(1.0) < 60, "{} {}", loud(0.0), loud(1.0));
        assert_eq!(bright(State::Resting.pose(), Moment { loud: 1.0, ..Default::default() }, at), bright(State::Resting.pose(), Moment::default(), at));
        // Something is going round in it while she thinks.
        let side = |time| bright(State::Thinking.pose(), Moment { time, ..Default::default() }, (0.105 * SIGN, HOLE.1 * SIGN));
        assert!(side(0.0) > 200 && side(1.15 / 2.0) < 60);
    }

    #[test]
    fn she_nods_and_shakes_her_head_and_comes_to_rest() {
        let most = (0..100).map(|i| nod(0.4 + i as f32 * 0.01)).fold(0.0, f32::max);
        assert!(most > 0.95 && nod(0.0) == 0.0 && nod(3.0) == 0.0 && nod(5.6) > 0.5);
        assert!((until_nod(3.0) - 2.4).abs() < 0.01 && (until_nod(0.1) - 0.3).abs() < 0.01);
        assert!((0..100).map(|i| shake(i as f32 * 0.005)).fold(0.0, f32::max) > 3.0 && shake(SHAKE) == 0.0 && shake(9.0) == 0.0);
        let mut p = State::Listening.pose();
        let mut n = 0;
        while p.toward(Pose::OUT, 0.2) {
            n += 1;
        }
        assert!(p == Pose::OUT && n < 60);
    }
}
