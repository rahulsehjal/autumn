//! What Autumn writes on the screen, as pictures: words, a line around something
//! with a label, and a list. All of it comes as if a hand wrote it. This knows no
//! windows: it says where a note belongs, and paints it as it is at some moment.
//! Places are in points of the screen, and times in seconds since it began.
use super::{At, How};
use crate::glyph::Glyph;
use crate::paint::{Area, Painter, Picture, Style};
use crate::theme::{FIRST, SECOND, THIRD, Tone};
use anyhow::Result;
use std::cell::RefCell;
use std::f32::consts::TAU;

type Spot = (f32, f32);

/// So long the pen takes to come, before anything is written.
const LEAD: f32 = 0.14;
/// Letters per second, and the shortest and the longest time for one text.
const SPEED: f32 = 50.0;
const LEAST: f32 = 0.42;
const MOST: f32 = 2.0;
/// A line around something, and what follows it.
const CIRCLE: f32 = 0.35;
const TAIL: f32 = 0.12;
/// A label opens, and a tick is made.
const OPEN: f32 = 0.22;
const TICK: f32 = 0.26;
/// Somebody needs so long to notice a text, and then so long for each letter.
const NOTICE: f32 = 2.5;
const READ: f32 = 0.06;

/// Between a note and the edge of the screen, at a scaling of 100 % as everything
/// from here on.
const EDGE: f32 = 32.0;
/// The shadow of a card reaches this far.
const SHADOW: f32 = 36.0;
const RADIUS: f32 = 20.0;
/// How thick a line is, and the rim of the other colour on both sides of it.
const LINE: f32 = 3.0;
const RIM: f32 = 1.5;
/// Between the thing that is marked and its label.
const OUT: f32 = 34.0;

/// The part of the screen where a note goes.
#[derive(Clone, Debug, PartialEq)]
pub struct Screen {
    /// All of it, and the part without the taskbar.
    pub whole: Area,
    pub work: Area,
    pub scale: f32,
    /// Here is something else of Autumn.
    pub taken: Vec<Area>,
}

// ---- What lies below ----

/// How bright the screen is, in rough.
pub struct Ground {
    /// Where its first point is, and how many points of the screen are between
    /// two of its own.
    corner: Spot,
    step: f32,
    wide: usize,
    light: Vec<u8>,
    /// What to write on where nobody knows.
    own: Tone,
}

/// What lies below a note.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Below {
    pub tone: Tone,
    /// Letters can be read on it just as it is.
    pub calm: bool,
    /// Which part of it has something in it that would be covered.
    pub full: f32,
    /// How uneven it is, from 0.
    pub busy: f32,
}

/// So many points wide and high are the squares in which the ground is judged,
/// and above this unevenness there is something in a square.
const SQUARE: usize = 4;
const UNEVEN: f32 = 0.03;

impl Ground {
    /// `points` are red, green and blue, line by line.
    pub fn new(corner: Spot, step: f32, wide: usize, points: &[u32], own: Tone) -> Self {
        let light = |c: &u32| ((54 * (c >> 16 & 255) + 183 * (c >> 8 & 255) + 19 * (c & 255)) >> 8) as u8;
        Self { corner, step, wide, light: points.iter().map(light).collect(), own }
    }

    pub fn unknown(own: Tone) -> Self {
        Self::new((0.0, 0.0), 1.0, 0, &[], own)
    }

    /// Judged in small squares, because letters get lost in one restless corner,
    /// however calm all the rest is.
    pub fn below(&self, a: Area) -> Below {
        let high = self.light.len() / self.wide.max(1);
        let index = |v: f32, from: f32, most: usize| (((v - from) / self.step).round().max(0.0) as usize).min(most);
        let (left, right) = (index(a.0, self.corner.0, self.wide), index(a.0 + a.2, self.corner.0, self.wide));
        let (top, bottom) = (index(a.1, self.corner.1, high), index(a.1 + a.3, self.corner.1, high));
        let (mut count, mut sum, mut uneven) = ([0u32; 256], 0u64, vec![(0u32, 0u32); (right - left).div_ceil(SQUARE)]);
        let (mut all, mut squares, mut full) = (0.0, 0, 0);
        for y in top..bottom {
            let row = &self.light[y * self.wide..][left..right];
            let next = if y + 1 < bottom { &self.light[(y + 1) * self.wide..][left..right] } else { row };
            for (i, &v) in row.iter().enumerate() {
                count[v as usize] += 1;
                sum += u64::from(v);
                let square = &mut uneven[i / SQUARE];
                *square = (square.0 + u32::from(v.abs_diff(next[i])) + u32::from(v.abs_diff(row[(i + 1).min(row.len() - 1)])), square.1 + 1);
            }
            if (y + 1 - top) % SQUARE == 0 || y + 1 == bottom {
                for (steps, n) in uneven.iter_mut().map(std::mem::take) {
                    all += steps as f32;
                    squares += 1;
                    full += u32::from(steps as f32 > UNEVEN * 510.0 * n as f32);
                }
            }
        }
        let n = ((right - left) * (bottom - top)) as f32;
        if n < 1.0 {
            return Below { tone: self.own.other(), calm: false, full: 0.0, busy: 0.0 };
        }
        // Ink and paper can be read equally well on a grey that is a little darker
        // than the middle.
        let tone = if (sum as f32 / n) < 117.0 { Tone::Dark } else { Tone::Light };
        // Where it is as bright as the letters are, these would be lost.
        let lost: u32 = if tone == Tone::Dark { count[140..].iter().sum() } else { count[..100].iter().sum() };
        let full = full as f32 / squares as f32;
        Below { tone, calm: lost as f32 / n < 0.02 && full < 0.05, full, busy: all / (510.0 * n) }
    }
}

// ---- Places ----

fn middle(a: &Area) -> Spot {
    (a.0 + a.2 / 2.0, a.1 + a.3 / 2.0)
}

fn wider(a: &Area, by: f32) -> Area {
    (a.0 - by, a.1 - by, a.2 + 2.0 * by, a.3 + 2.0 * by)
}

fn meets(a: &Area, b: &Area) -> bool {
    a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3
}

/// `b` is a part of `a`.
fn holds(a: &Area, b: &Area) -> bool {
    a.0 <= b.0 && a.1 <= b.1 && a.0 + a.2 >= b.0 + b.2 && a.1 + a.3 >= b.1 + b.3
}

fn around(a: &Area, b: &Area) -> Area {
    let (x, y) = (a.0.min(b.0), a.1.min(b.1));
    (x, y, (a.0 + a.2).max(b.0 + b.2) - x, (a.1 + a.3).max(b.1 + b.3) - y)
}

/// Move something into an area. What is too large begins where the area does.
fn into(a: Area, room: &Area) -> Area {
    (a.0.min(room.0 + room.2 - a.2).max(room.0), a.1.min(room.1 + room.3 - a.3).max(room.1), a.2, a.3)
}

/// Where something of this size belongs.
fn place(size: Spot, at: At, screen: &Screen, ground: &Ground) -> Area {
    let (s, room) = (screen.scale, wider(&screen.work, -EDGE * screen.scale));
    let (free_x, free_y) = ((room.2 - size.0).max(0.0), (room.3 - size.1).max(0.0));
    let (x, y) = match at {
        // Seen as the middle, and what the user is working at stays free.
        At::Center => (0.5, 0.33),
        At::Top => (0.5, 0.0),
        At::Bottom => (0.5, 1.0),
        At::Left => (0.0, 0.4),
        At::Right => (1.0, 0.4),
        At::Corner { right, low } => (f32::from(right), f32::from(low)),
        At::Beside(r) => return beside(size, &area(&r), screen, ground),
    };
    let wanted = (room.0 + free_x * x, room.1 + free_y * y, size.0, size.1);
    let taken: Vec<Area> = screen.taken.iter().map(|t| wider(t, 12.0 * s)).collect();
    // As near as possible to where it should be, above or below what is there.
    let spots = std::iter::once(wanted.1).chain(taken.iter().flat_map(|t| [t.1 - size.1, t.1 + t.3])).map(|y| (wanted.0, y, size.0, size.1));
    let free = |a: &Area| a.1 >= room.1 - 0.5 && a.1 + a.3 <= room.1 + room.3 + 0.5 && !taken.iter().any(|t| meets(&wider(t, -0.5), a));
    let far = |a: &Area| (a.1 - wanted.1).abs();
    into(spots.filter(free).min_by(|a, b| far(a).total_cmp(&far(b))).unwrap_or(wanted), &room)
}

pub fn area(r: &windows::Win32::Foundation::RECT) -> Area {
    (r.left as f32, r.top as f32, (r.right - r.left) as f32, (r.bottom - r.top) as f32)
}

/// Which of these places is on the screen, covers nothing that must be seen, and
/// hides least. Each comes with what speaks against it from the beginning.
fn best(places: &[(Area, f32)], keep: &Area, screen: &Screen, ground: &Ground) -> Option<usize> {
    let room = wider(&screen.work, -8.0 * screen.scale);
    let free = |a: &Area| holds(&room, a) && !meets(keep, a) && !screen.taken.iter().any(|t| meets(t, a));
    // A little more than its size, because it should not touch anything.
    let cost = |i: usize| ground.below(wider(&places[i].0, 7.0 * screen.scale)).full + places[i].1;
    (0..places.len()).filter(|&i| free(&places[i].0)).min_by(|&a, &b| cost(a).total_cmp(&cost(b)))
}

/// Next to a part of the screen, without covering it.
fn beside(size: Spot, r: &Area, screen: &Screen, ground: &Ground) -> Area {
    let gap = 14.0 * screen.scale;
    let room = wider(&screen.work, -8.0 * screen.scale);
    let (cx, cy) = middle(r);
    let (x, y) = (into((cx - size.0 / 2.0, 0.0, size.0, 0.0), &room).0, into((0.0, cy - size.1 / 2.0, 0.0, size.1), &room).1);
    let spots = [(r.0 + r.2 + gap, y), (r.0 - gap - size.0, y), (x, r.1 + r.3 + gap), (x, r.1 - gap - size.1)];
    let all: Vec<(Area, f32)> = spots.iter().enumerate().map(|(i, p)| ((p.0, p.1, size.0, size.1), 0.04 * i as f32)).collect();
    match best(&all, r, screen, ground) {
        Some(i) => all[i].0,
        None => into(all[2].0, &room),
    }
}

/// How bright a few points of something were, and how bright they are now: whether
/// that is something else. Below the mouse a button may be darker or brighter than
/// before, but what is written on it stays.
pub fn changed(before: &[u8], now: &[u8]) -> bool {
    let n = before.len() as f32;
    if before.len() != now.len() || before.len() < 24 {
        return false;
    }
    let mean = |v: &[u8]| v.iter().map(|&v| f32::from(v)).sum::<f32>() / n;
    let (a, b) = (mean(before), mean(now));
    let (mut same, mut one, mut two) = (0.0, 0.0, 0.0);
    for (&x, &y) in before.iter().zip(now) {
        let (x, y) = (f32::from(x) - a, f32::from(y) - b);
        (same, one, two) = (same + x * y, one + x * x, two + y * y);
    }
    // Something plain is hard to know again, so it has to look very different.
    if (one / n).sqrt() < 6.0 {
        return (two / n).sqrt() > 24.0 || (a - b).abs() > 90.0;
    }
    same / (one * two).sqrt().max(1.0) < 0.35
}

// ---- Movement ----

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How much of something is there at this time.
fn part(t: f32, time: Spot) -> f32 {
    ((t - time.0) / (time.1 - time.0).max(0.001)).clamp(0.0, 1.0)
}

/// The same for the way of a hand, which begins and ends a movement softly.
fn hand(t: f32, time: Spot) -> f32 {
    let u = part(t, time);
    0.6 * smooth(u) + 0.4 * u
}

/// Quick at first, and then it settles.
fn settle(t: f32, time: Spot) -> f32 {
    1.0 - (1.0 - part(t, time)).powi(3)
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Shares out the time for several texts, one after the other.
struct Clock {
    now: f32,
    /// Seconds for a letter.
    pace: f32,
}

impl Clock {
    fn new(now: f32, letters: usize, least: f32) -> Self {
        let n = letters.max(1) as f32;
        Self { now, pace: (n / SPEED).clamp(least, MOST) / n }
    }

    fn take(&mut self, text: &str) -> Spot {
        let from = self.now;
        self.now += self.pace * text.chars().count() as f32;
        (from, self.now)
    }
}

// ---- Letters ----

/// A line of letters.
struct Row {
    picture: Picture,
    /// Where the corner of the picture is.
    at: Spot,
    /// Where the letters begin in it, how wide they are, and the middle of the
    /// small ones.
    begin: f32,
    wide: f32,
    middle: f32,
    /// Over so many points they come into sight.
    soft: f32,
    time: Spot,
    /// It counts less since then.
    done: Option<f32>,
}

/// Blur it three times with a box, which is as good as a round brush.
fn blur(all: &mut [f32], wide: usize, radius: usize) {
    let high = all.len() / wide.max(1);
    let mut line = vec![0f32; wide.max(high)];
    let mut run = |all: &mut [f32], from: usize, step: usize, n: usize| {
        let mut sum: f32 = (0..radius.min(n)).map(|i| all[from + i * step]).sum();
        for (i, l) in line[..n].iter_mut().enumerate() {
            sum += if i + radius < n { all[from + (i + radius) * step] } else { 0.0 };
            sum -= if i > radius { all[from + (i - radius - 1) * step] } else { 0.0 };
            *l = sum / (2 * radius + 1) as f32;
        }
        (0..n).for_each(|i| all[from + i * step] = line[i]);
    };
    for _ in 0..3 {
        (0..high).for_each(|y| run(all, y * wide, 1, wide));
        (0..wide).for_each(|x| run(all, x, wide, high));
    }
}

/// One line of text, written on `tone`, with its left end and its upper edge
/// there. `halo`: how much of the ground's own colour lies softly around it.
fn row(p: &Painter, text: &str, style: Style, tone: Tone, halo: f32, at: Spot, s: f32, time: Spot) -> Result<Row> {
    let t = p.text(text, style)?;
    let soft = style.size * 0.24;
    let room = (if halo > 0.0 { 3.0 * soft + 2.0 } else { 3.0 }).ceil();
    let size = |v: f32| ((v + 2.0 * room) * s).ceil() as usize;
    let mut picture = p.picture(size(t.wide), size(t.high), s, |b| b.text(&t, room, room, tone.ink(FIRST)))?;
    if halo > 0.0 {
        let mut far: Vec<f32> = picture.points.iter().map(|c| (c >> 24) as f32 / 255.0).collect();
        blur(&mut far, picture.wide, ((soft * s / 1.5).round() as usize).max(1));
        for (point, a) in picture.points.iter_mut().zip(far) {
            *point = over(*point, 256, shade(tone.ground(), (a * 1.7).min(1.0) * halo));
        }
    }
    let line = style.size * style.leading;
    Ok(Row {
        picture, at: ((at.0 - room * s).round(), (at.1 - room * s).round()), begin: room * s, wide: t.wide * s,
        // The baseline is where `Painter` has put it.
        middle: (room + (line + style.size * 0.72) / 2.0 - style.size * 0.27) * s,
        soft: style.size * 0.55 * s, time, done: None,
    })
}

/// How large the letters of a text are, how wide a line may be, and whether it is
/// something to be seen from afar.
fn letters(text: &str, at: At, large: bool) -> (Style, f32, bool) {
    let n = text.chars().count();
    let big = |size: f32| (Style { tight: 0.024, leading: 1.18, ..Style::line(size).bold() }, 760.0, true);
    let small = |size: f32, room: f32| (Style { tight: 0.0, leading: 1.42, ..Style::line(size).strong() }, room, false);
    let beside = matches!(at, At::Beside(_));
    match n {
        0..=14 if large => big(56.0),
        15..=30 if large => big(48.0),
        31..=54 if large => big(40.0),
        55..=100 if large => big(34.0),
        0..=26 if !beside => big(34.0),
        0..=60 => small(24.0, if beside { 340.0 } else { 440.0 }),
        61..=180 => small(22.0, if beside { 360.0 } else { 560.0 }),
        _ => small(20.0, if beside { 400.0 } else { 560.0 }),
    }
}

/// Break a text into lines, and say how wide it becomes. The last line has all
/// that is left, and `Style::within` ends it with dots.
fn lines(p: &Painter, text: &str, style: Style, room: f32, most: usize) -> Result<(Vec<String>, f32)> {
    let whole = |room: f32| p.text(text, style.wrapped(room, 999));
    let (mut room, first) = (room, whole(room)?);
    if first.lines > 1 && !text.contains('\n') {
        // A single word on the last line looks forgotten, so all are equally long.
        let mut least = room / 2.0;
        while room - least > 6.0 {
            let half = (room + least) / 2.0;
            if whole(half)?.lines > first.lines { least = half } else { room = half }
        }
    }
    let all = whole(room)?;
    let letters: Vec<u16> = text.encode_utf16().collect();
    let begin = |i: usize| if i < all.lines { all.at(-1.0, (i as f32 + 0.5) * all.high / all.lines as f32) } else { letters.len() };
    let count = all.lines.min(most);
    let piece = |i: usize| {
        let end = if i + 1 == count { letters.len() } else { begin(i + 1) };
        let line = String::from_utf16_lossy(&letters[begin(i).min(end)..end]);
        line.split_whitespace().collect::<Vec<_>>().join(" ")
    };
    Ok(((0..count).map(piece).collect(), all.wide.min(room).ceil() + 1.0))
}

/// Without signs that only a computer can read, such as **bold**.
fn plain(text: &str) -> String {
    let lines = text.trim().lines().map(|l| l.trim().replace("**", "").replace('`', "").trim_start_matches(['#', ' ']).to_string());
    lines.collect::<Vec<_>>().join("\n")
}

// ---- Lines ----

/// A line that is drawn by hand: its places, and how thick it is there.
struct Stroke {
    way: Vec<(f32, f32, f32)>,
    time: Spot,
}

impl Stroke {
    /// How many of its places have been reached.
    fn reach(&self, t: f32) -> f32 {
        hand(t, self.time) * (self.way.len() - 1) as f32
    }

    fn pen(&self, t: f32) -> Spot {
        let r = self.reach(t);
        let (a, b) = (self.way[r as usize], self.way[(r as usize + 1).min(self.way.len() - 1)]);
        (mix(a.0, b.0, r.fract()), mix(a.1, b.1, r.fract()))
    }
}

/// The same way with equal steps.
fn even(way: &[Spot], step: f32) -> Vec<Spot> {
    let long: f32 = way.windows(2).map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1)).sum();
    let step = (long / (long / step).ceil().max(1.0)).max(0.05);
    let (mut out, mut left) = (vec![way[0]], step);
    for w in way.windows(2) {
        let far = (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1);
        let mut at = left;
        while at <= far {
            out.push((mix(w[0].0, w[1].0, at / far), mix(w[0].1, w[1].1, at / far)));
            at += step;
        }
        left = at - far;
    }
    if left < step * 0.5 {
        out.push(way[way.len() - 1]);
    }
    out
}

/// A curve from `a` towards `b`, which comes to `d` from `c`.
fn curve(a: Spot, b: Spot, c: Spot, d: Spot) -> Vec<Spot> {
    let at = |t: f32| {
        let k = [(1.0 - t).powi(3), 3.0 * t * (1.0 - t).powi(2), 3.0 * t * t * (1.0 - t), t.powi(3)];
        (k[0] * a.0 + k[1] * b.0 + k[2] * c.0 + k[3] * d.0, k[0] * a.1 + k[1] * b.1 + k[2] * c.1 + k[3] * d.1)
    };
    (0..=32).map(|i| at(i as f32 / 32.0)).collect()
}

/// `a`, and so far from there in one direction and in another.
fn from(a: Spot, one: Spot, far: f32, other: Spot, more: f32) -> Spot {
    (a.0 + one.0 * far + other.0 * more, a.1 + one.1 * far + other.1 * more)
}

/// A line around something that ends on this `side` of it. `turn` is 1 if it runs
/// clockwise, and -1 if not. It is not quite closed, as nobody closes it.
fn circle(r: &Area, whole: &Area, side: Spot, turn: f32, s: f32) -> Vec<Spot> {
    let half = |long: f32, least: f32| (long / 2.0 + (least * s + long * 0.05).min(22.0 * s)).max(21.0 * s);
    let (cx, cy) = middle(r);
    let (a, b) = (half(r.2, 14.0), half(r.3, 13.0));
    // The corners belong inside, and the line does not touch them. So something
    // wide gets a line that is less round, but it is rather a little larger than
    // like a box.
    let fits = |n: f32, a: f32, b: f32| ((r.2 / 2.0 + 5.0 * s) / a).powf(n) + ((r.3 / 2.0 + 8.0 * s) / b).powf(n) <= 1.0;
    let shapes = || (8..=28).map(|i| i as f32 / 4.0);
    let more = shapes().find_map(|n| [0.0, 4.0 * s, 8.0 * s].into_iter().find(|m| fits(n, a + m, b + m))).unwrap_or(8.0 * s);
    // At the edge of the screen it comes closer, because it must be seen.
    let room = wider(whole, -6.0 * s);
    let squeeze = |c: f32, a: f32, from: f32, long: f32| {
        let (low, high) = ((c - a).max(from), (c + a).min(from + long));
        ((low + high) / 2.0, ((high - low) / 2.0).max(6.0 * s))
    };
    let ((cx, a), (cy, b)) = (squeeze(cx, a + more, room.0, room.2), squeeze(cy, b + more, room.1, room.3));
    let n = shapes().find(|n| fits(*n, a, b)).unwrap_or(7.0);
    let bow = |v: f32| v.abs().powf(2.0 / n).copysign(v);
    let end = side.1.atan2(side.0) + turn * 0.12;
    // It overlaps by about the same length, whatever its size is.
    let more = (30.0 * s / a.max(b)).clamp(0.10, 0.55);
    let round = |i: usize| {
        let angle = end - turn * (TAU + more) * (1.0 - i as f32 / 240.0);
        (a * bow(angle.cos()), b * bow(angle.sin()))
    };
    let way = even(&(0..=240).map(round).collect::<Vec<_>>(), 3.0 * s);
    let last = way.len() - 1;
    let tilt = -(0.05f32).min(4.0 * s / a.max(b));
    let sway = (1.1 * s + a.min(b) * 0.008).min(2.6 * s);
    let bent = |i: usize| {
        let u = i as f32 / last as f32;
        let (p, q) = (way[i.saturating_sub(1)], way[(i + 1).min(last)]);
        let (dx, dy) = (q.0 - p.0, q.1 - p.1);
        let long = dx.hypot(dy).max(0.001);
        let off = s * mix(-3.0, 3.4, u) + sway * (u * 9.4 - 0.8).sin();
        let (x, y) = (way[i].0 + turn * dy / long * off, way[i].1 - turn * dx / long * off);
        (cx + x * tilt.cos() - y * tilt.sin(), cy + x * tilt.sin() + y * tilt.cos())
    };
    (0..=last).map(bent).collect()
}

/// How something is shown from one side: the lines, and the place where they meet
/// the label.
struct Draft {
    lines: Vec<Vec<(f32, f32, f32)>>,
    side: Spot,
    joint: Spot,
}

/// `out`: so far away is the label. None if there is none.
fn draft(how: How, r: &Area, whole: &Area, side: Spot, turn: f32, s: f32, out: Option<f32>) -> Draft {
    let (label, out) = (out.is_some(), out.unwrap_or(0.0) * s);
    // The way along the edge there.
    let along = (-side.1 * turn, side.0 * turn);
    let (cx, cy) = middle(r);
    let thick = |way: Vec<Spot>, f: &dyn Fn(f32) -> f32| -> Vec<(f32, f32, f32)> {
        let last = (way.len() - 1).max(1) as f32;
        way.iter().enumerate().map(|(i, p)| (p.0, p.1, LINE * s * f(i as f32 / last))).collect()
    };
    // The end of a line runs on to the label in the same stroke, or gets thin.
    let on = |mut way: Vec<Spot>, along: Spot, far: f32| {
        let (p, e, body) = (way[way.len().saturating_sub(3)], way[way.len() - 1], way.len() as f32);
        let long = (e.0 - p.0).hypot(e.1 - p.1).max(0.001);
        let d = ((e.0 - p.0) / long, (e.1 - p.1) / long);
        let joint = from(e, along, far * s, side, out);
        if label {
            let more = curve(e, from(e, d, 17.0 * s, d, 0.0), from(joint, side, -20.0 * s, side, 0.0), from(joint, side, 7.0 * s, side, 0.0));
            way.extend(even(&more, 3.0 * s).into_iter().skip(1));
        }
        let (whole, tail) = (way.len() as f32, body / way.len() as f32);
        let f = move |u: f32| {
            let begin = 0.45 + 0.55 * smooth(u * whole / 14.0);
            let end = if label { mix(1.0, 0.72, smooth((u - tail) * whole / 8.0)) } else { 0.40 + 0.60 * smooth((1.0 - u) * whole / 16.0) };
            begin * end * (1.0 + 0.10 * (u * 11.0).sin())
        };
        (thick(way, &f), joint)
    };
    match how {
        How::Circle => {
            let (line, joint) = on(circle(r, whole, side, turn, s), along, 16.0);
            Draft { lines: vec![line], side, joint }
        }
        How::Underline => {
            // It is drawn towards the label.
            let to = if side.0 != 0.0 { side.0 } else { turn };
            let (half, y, sag) = (r.2 / 2.0 + 4.0 * s, r.1 + r.3 + 5.0 * s, (r.2 * 0.012).min(4.0 * s));
            let way: Vec<Spot> = (0..=40).map(|i| i as f32 / 20.0 - 1.0).map(|u| (cx + to * half * u, y - 0.6 * s * u + sag * (1.0 - u * u))).collect();
            let (line, joint) = on(even(&way, 3.0 * s), if side.0 != 0.0 { LOW } else { (to, 0.0) }, 14.0);
            Draft { lines: vec![line], side, joint }
        }
        How::Arrow => {
            let tip = from((cx + side.0 * r.2 / 2.0, cy + side.1 * r.3 / 2.0), side, 8.0 * s, side, 0.0);
            let joint = from(tip, side, 28.0 * s + out.max(OUT * s), along, 36.0 * s);
            let begin = from(joint, side, if label { 7.0 * s } else { 0.0 }, side, 0.0);
            // It arrives at a slant.
            let back = from((0.0, 0.0), side, 0.86, along, 0.50);
            let shaft = even(&curve(begin, from(joint, side, -30.0 * s, side, 0.0), from(tip, back, 26.0 * s, back, 0.0), tip), 3.0 * s);
            let wing = |angle: f32, long: f32| {
                let d = crate::mark::turned(back, angle);
                thick(even(&[tip, from(tip, d, long * 0.5 * s, along, 0.5 * s), from(tip, d, long * s, along, 0.0)], 3.0 * s), &|u| 1.0 - 0.45 * u)
            };
            let line = thick(shaft, &|u| if label { mix(0.72, 1.0, smooth(u * 3.0)) } else { 0.45 + 0.55 * smooth(u * 5.0) });
            Draft { lines: vec![line, wing(33.0, 14.0), wing(-31.0, 13.0)], side, joint }
        }
    }
}

const RIGHT: Spot = (1.0, 0.0);
const LEFT: Spot = (-1.0, 0.0);
const LOW: Spot = (0.0, 1.0);
const HIGH: Spot = (0.0, -1.0);

/// The label of this size that touches the end of a line.
/// Below or above, `shift` moves it to the left or to the right, from -1 to 1.
fn hang(d: &Draft, size: Spot, shift: f32, room: &Area, s: f32) -> Area {
    let (x, y) = d.joint;
    if d.side.0 != 0.0 {
        return (if d.side.0 > 0.0 { x } else { x - size.0 }, y - size.1 / 2.0, size.0, size.1);
    }
    // Below or above it may move, as long as the line meets its straight edge.
    let play = (size.0 / 2.0 - RADIUS * s).max(0.0);
    let left = into((x - size.0 / 2.0 + shift * play, 0.0, size.0, 0.0), room).0.clamp(x - size.0 / 2.0 - play, x - size.0 / 2.0 + play);
    (left, if d.side.1 > 0.0 { y } else { y - size.1 }, size.0, size.1)
}

struct Mark {
    lines: Vec<Stroke>,
    /// The label, where it comes from, and when.
    label: Option<(Area, Spot, Spot)>,
    /// What it is drawn on.
    tone: Tone,
}

// ---- A whole note ----

struct Card {
    area: Area,
    tone: Tone,
    /// It grows with what is written on it.
    grows: bool,
}

/// The round box in front of a line of a list.
struct Box {
    at: Spot,
    from: f32,
    tick: Option<Stroke>,
}

pub struct Note {
    /// Its picture on the screen.
    pub corner: (i32, i32),
    pub size: (usize, usize),
    /// What there is to read, and the part of the screen it is about.
    pub area: Area,
    pub about: Option<Area>,
    /// When all of it is written, and how long it takes to read that.
    pub written: f32,
    pub read: f32,
    /// What it is written on.
    pub tone: Tone,
    scale: f32,
    card: Option<Card>,
    mark: Option<Mark>,
    boxes: Vec<Box>,
    rows: Vec<Row>,
    /// The card as it was painted last: its area, how much of it is seen, and its
    /// points. Nothing takes as long as a soft shadow, and soon it stays the same.
    still: RefCell<(Area, f32, Vec<u32>)>,
}

/// The picture for something: its corner, and its size.
fn frame(a: &Area) -> ((i32, i32), (usize, usize)) {
    let (x, y) = (a.0.floor(), a.1.floor());
    ((x as i32, y as i32), ((a.0 + a.2 - x).ceil() as usize + 1, (a.1 + a.3 - y).ceil() as usize + 1))
}

/// Words anywhere on the screen. None if there are none.
pub fn words(p: &Painter, text: &str, at: At, large: bool, screen: &Screen, ground: &Ground) -> Result<Option<Note>> {
    let (text, s) = (plain(text), screen.scale);
    if text.is_empty() {
        return Ok(None);
    }
    let (style, room, big) = letters(&text, at, large);
    let pad = if big { (style.size * 0.55 + 6.0, style.size * 0.34 + 4.0) } else { (22.0, 16.0) };
    let line = (style.size * style.leading).round();
    let room = room.min(screen.work.2 / s - 2.0 * (EDGE + pad.0)).max(120.0);
    let most = (((screen.work.3 / s) * 0.72 / line) as usize).max(1);
    let (texts, wide) = lines(p, &text, style, room, most)?;
    let size = ((wide + 2.0 * pad.0) * s, (line * texts.len() as f32 + 2.0 * pad.1) * s);
    let area = place(size, at, screen, ground);
    let below = ground.below(wider(&area, -0.4 * pad.1 * s));
    let tone = if below.calm { below.tone } else { below.tone.other() };
    let halo = if below.calm { 0.30 + 14.0 * below.busy } else { 0.0 };
    let n = text.chars().count();
    let mut clock = Clock::new(LEAD, n, LEAST);
    let mut rows = Vec::new();
    for (i, t) in texts.iter().enumerate() {
        let own = p.text(t, style.within(wide + 2.0))?.wide;
        let x = if big { (wide - own) / 2.0 } else { 0.0 };
        let at = (area.0 + (pad.0 + x) * s, area.1 + (pad.1 + line * i as f32) * s);
        rows.push(row(p, t, style.within(wide + 2.0), tone, halo, at, s, clock.take(t))?);
    }
    let card = (!below.calm).then_some(Card { area, tone, grows: rows.len() == 1 });
    let (corner, size) = frame(&wider(&area, if card.is_some() { SHADOW * s } else { style.size * s }));
    Ok(Some(Note { corner, size, area, about: None, written: clock.now, read: NOTICE + READ * n as f32, tone, scale: s, card, mark: None, boxes: Vec::new(), rows, still: Default::default() }))
}

/// Show a part of the screen, and say what it is.
pub fn mark(p: &Painter, r: Area, text: &str, how: How, screen: &Screen, ground: &Ground) -> Result<Note> {
    let (text, s) = (plain(text).replace('\n', " "), screen.scale);
    let style = Style { tight: 0.0, leading: 1.38, ..Style::line(16.0).strong() };
    let line = (style.size * style.leading).round();
    let (texts, wide) = if text.is_empty() { (Vec::new(), 0.0) } else { lines(p, &text, style, 280.0, 4)? };
    let pad = (17.0, if texts.len() > 1 { 12.0 } else { 9.0 });
    let size = ((wide + 2.0 * pad.0) * s, (line * texts.len() as f32 + 2.0 * pad.1) * s);
    // A label beside something wide would be far away from its middle.
    let flat = r.2 > 5.0 * r.3 || r.2 > 420.0 * s;
    let ways = match how {
        How::Underline => [(RIGHT, 1.0), (LOW, 1.0), (LEFT, 1.0), (LOW, -1.0), (HIGH, 1.0), (HIGH, -1.0), (LOW, 1.0), (LOW, -1.0)],
        _ if flat => [(LOW, 1.0), (LOW, -1.0), (HIGH, 1.0), (HIGH, -1.0), (RIGHT, 1.0), (RIGHT, -1.0), (LEFT, -1.0), (LEFT, 1.0)],
        _ => [(RIGHT, 1.0), (RIGHT, -1.0), (LEFT, -1.0), (LEFT, 1.0), (LOW, -1.0), (LOW, 1.0), (HIGH, 1.0), (HIGH, -1.0)],
    };
    let there = !texts.is_empty();
    let outs: &[f32] = if there { &[OUT, 1.9 * OUT] } else { &[0.0] };
    let room = wider(&screen.work, -8.0 * s);
    let mut all: Vec<Draft> = outs.iter().flat_map(|&out| ways.iter().map(move |&(side, turn)| (out, side, turn)))
        .map(|(out, side, turn)| draft(how, &r, &screen.whole, side, turn, s, there.then_some(out))).collect();
    let mut labels = Vec::new();
    for (i, d) in all.iter().enumerate() {
        let shifts: &[f32] = if d.side.0 == 0.0 { &[0.0, 1.0, -1.0] } else { &[0.0] };
        for &shift in shifts {
            let against = 0.02 * (i % ways.len()) as f32 + 0.05 * (i / ways.len()) as f32 + 0.02 * shift.abs();
            labels.push((i, (hang(d, size, shift, &room, s), against)));
        }
    }
    let places: Vec<(Area, f32)> = labels.iter().map(|l| l.1).collect();
    let chosen = if there { best(&places, &wider(&r, 9.0 * s), screen, ground).map(|i| (labels[i].0, places[i].0)) } else { None };
    // Without any room beside it, the label lies on it.
    let (i, label) = chosen.unwrap_or((if !there && how == How::Circle { 6 } else { 0 }, into(places[0].0, &room)));
    let d = all.swap_remove(i);
    let below = ground.below(wider(&r, 26.0 * s));
    let mut now = LEAD;
    let mut strokes = Vec::new();
    for (k, way) in d.lines.into_iter().enumerate() {
        let time = match how {
            _ if k > 0 => 0.07,
            How::Circle => CIRCLE + if there { TAIL } else { 0.0 },
            How::Arrow => 0.26,
            How::Underline => 0.24 + if there { TAIL } else { 0.0 },
        };
        strokes.push(Stroke { way, time: (now, now + time) });
        now += time;
    }
    let paper = below.tone.other();
    let n = text.chars().count();
    let mut clock = Clock::new(now + 0.06, n, 0.24);
    let mut rows = Vec::new();
    for (i, t) in texts.iter().enumerate() {
        let at = (label.0 + pad.0 * s, label.1 + (pad.1 + line * i as f32) * s);
        rows.push(row(p, t, style.within(wide + 2.0), paper, 0.0, at, s, clock.take(t))?);
    }
    let ends = strokes.iter().flat_map(|l| &l.way).map(|p| (p.0, p.1, 0.0, 0.0)).reduce(|a, b| around(&a, &b)).unwrap_or(r);
    let whole = if there { around(&wider(&ends, 6.0 * s), &wider(&label, 24.0 * s)) } else { wider(&ends, 6.0 * s) };
    let (corner, size) = frame(&whole);
    let mark = Mark { lines: strokes, label: there.then_some((label, d.joint, (now - 0.03, now - 0.03 + OPEN))), tone: below.tone };
    let written = if there { clock.now.max(now + OPEN) } else { now };
    Ok(Note {
        corner, size, area: if there { label } else { ends }, about: Some(r), written, read: NOTICE + READ * n as f32, tone: paper, scale: s, card: None, mark: Some(mark), boxes: Vec::new(), rows, still: Default::default(),
    })
}

/// How large the round box of a list is, and how far the words are from its left
/// side.
const BOX: f32 = 20.0;
const INDENT: f32 = 33.0;
/// Most lines of a list, and how wide its words may be.
const ITEMS: usize = 12;
const WIDEST: f32 = 292.0;

/// A list to tick off. The first `old` lines have been there before. `front` is
/// the window that the user works in, which should not be covered.
pub fn list(p: &Painter, title: &str, items: &[(String, bool)], old: usize, tone: Tone, front: Option<Area>, screen: &Screen, ground: &Ground) -> Result<Note> {
    let s = screen.scale;
    const PAD: f32 = 20.0;
    let head = Style { tight: 0.004, leading: 1.3, ..Style::line(17.0).strong() };
    let style = Style { tight: 0.0, leading: 1.4, ..Style::line(15.5) };
    let (head_high, high) = ((head.size * head.leading).round(), (style.size * style.leading).round());
    let title = plain(title).replace('\n', " ");
    let (titles, mut wide) = if title.is_empty() { (Vec::new(), 0.0) } else { lines(p, &title, head, WIDEST, 2)? };
    let mut texts = Vec::new();
    for (t, _) in items.iter().take(ITEMS) {
        let (l, w) = lines(p, &plain(t).replace('\n', " "), style, WIDEST - INDENT, 2)?;
        wide = wide.max(w + INDENT);
        texts.push(l);
    }
    let more = items.len().saturating_sub(ITEMS);
    if more > 0 {
        texts.push(vec![format!("and {more} more")]);
    }
    let wide = wide.max(148.0);
    let gap = 11.0;
    let top = if titles.is_empty() { 0.0 } else { head_high * titles.len() as f32 + 13.0 };
    let body: f32 = texts.iter().map(|l| high * l.len() as f32 + gap).sum::<f32>() - gap;
    let size = ((wide + 2.0 * PAD) * s, (top + body.max(0.0) + 2.0 * PAD) * s);
    // On the side where it hides less.
    let covered = |a: &Area| front.map_or(0.0, |f| ((a.0 + a.2).min(f.0 + f.2) - a.0.max(f.0)).max(0.0) * ((a.1 + a.3).min(f.1 + f.3) - a.1.max(f.1)).max(0.0) / (a.2 * a.3));
    let sides = [At::Right, At::Left].map(|at| place(size, at, screen, ground));
    let cost = |a: &Area| covered(a) + 0.5 * ground.below(*a).full;
    let area = if cost(&sides[1]) + 0.08 < cost(&sides[0]) { sides[1] } else { sides[0] };
    let n = titles.iter().map(|t| t.chars().count()).sum::<usize>() + texts.iter().skip(old).flatten().map(|t| t.chars().count()).sum::<usize>();
    let mut clock = Clock::new(LEAD, n, LEAST);
    let (mut rows, mut boxes) = (Vec::new(), Vec::new());
    let x = area.0 + PAD * s;
    let mut y = area.1 + PAD * s;
    for t in &titles {
        rows.push(row(p, t, head.within(wide + 2.0), tone, 0.0, (x, y), s, if old > 0 { (0.0, 0.0) } else { clock.take(t) })?);
        y += head_high * s;
    }
    y = area.1 + (PAD + top) * s;
    for (i, l) in texts.iter().enumerate() {
        if i < ITEMS {
            boxes.push(Box { at: (x + BOX / 2.0 * s, y + high / 2.0 * s), from: if i < old { 0.0 } else { clock.now }, tick: None });
        }
        for t in l {
            let written = row(p, t, style.within(wide - INDENT + 2.0), tone, 0.0, (x + INDENT * s, y), s, if i < old { (0.0, 0.0) } else { clock.take(t) })?;
            rows.push(Row { done: (i >= ITEMS).then_some(-9.0), ..written });
            y += high * s;
        }
        y += gap * s;
    }
    let (corner, size) = frame(&wider(&area, SHADOW * s));
    let mut note = Note {
        corner, size, area, about: None, written: clock.now, read: NOTICE + READ * n as f32, tone, scale: s, card: Some(Card { area, tone, grows: false }), mark: None, boxes, rows, still: Default::default(),
    };
    for (i, _) in items.iter().enumerate().filter(|(_, item)| item.1) {
        note.tick(i, -9.0);
    }
    Ok(note)
}

/// The radius of the button that closes a note, and the room for its shadow.
pub const BUTTON: f32 = 13.0;
const AROUND: f32 = 9.0;

/// That button. `over`: the mouse is on it.
pub fn button(p: &Painter, tone: Tone, over: bool, s: f32) -> Result<Picture> {
    let side = (2.0 * (BUTTON + AROUND) * s).round() as usize;
    p.picture(side, side, s, |b| {
        let c = side as f32 / s / 2.0;
        for (more, dark) in [(6.0, 0.03), (4.0, 0.04), (2.5, 0.06), (1.0, 0.08)] {
            b.dot(c, c + 1.5, BUTTON + more, [0.0, 0.0, 0.0, dark]);
        }
        // A line around it, as cards have one.
        b.dot(c, c, BUTTON, tone.solid(0.30));
        b.dot(c, c, BUTTON - 1.0, tone.solid(if over { 0.26 } else { 0.12 }));
        b.glyph(Glyph::Close, c, c, 15.0, tone.ink(FIRST));
    })
}

impl Note {
    /// Line `i` of a list is done from this time on.
    pub fn tick(&mut self, i: usize, t: f32) {
        let s = self.scale;
        // One after the other, and with a pause between them.
        let t = self.boxes.iter().filter_map(|b| b.tick.as_ref()).fold(t, |t, l| t.max(l.time.1 + 0.12));
        let Some(b) = self.boxes.get_mut(i).filter(|b| b.tick.is_none()) else { return };
        let at = |x: f32, y: f32| (b.at.0 + x * s, b.at.1 + y * s);
        // It is larger than its box, as if made in passing.
        let way = [curve(at(-4.6, 0.2), at(-3.4, 1.4), at(-2.0, 3.0), at(-1.0, 4.6)), curve(at(-1.0, 4.6), at(1.4, -0.4), at(5.0, -5.6), at(9.8, -9.4))].concat();
        let way = even(&way, 1.5 * s);
        let last = way.len() as f32;
        let thick = |i: usize| s * 2.3 * (0.6 + 0.4 * smooth(i as f32 / 4.0)) * (0.55 + 0.45 * smooth((last - i as f32) / 6.0));
        let (y, half) = (b.at.1, BOX / 2.0 * s);
        b.tick = Some(Stroke { way: way.iter().enumerate().map(|(i, p)| (p.0, p.1, thick(i))).collect(), time: (t, t + TICK) });
        // Its words are as high as the box, or one line below.
        let next = self.boxes.get(i + 1).map_or(f32::MAX, |n| n.at.1 - half);
        for r in &mut self.rows {
            let at = r.at.1 + r.middle;
            if at > y - half && at < next && r.at.0 > self.area.0 + INDENT * s {
                r.done = Some(t + TICK * 0.6);
            }
        }
    }

    pub fn is_list(&self) -> bool {
        !self.boxes.is_empty()
    }

    /// Where the pen is. None if nothing is being written.
    pub fn pen(&self, t: f32) -> Option<Spot> {
        let lines = self.mark.iter().flat_map(|m| &m.lines).chain(self.boxes.iter().filter_map(|b| b.tick.as_ref())).map(|l| (l.time, l.pen(t)));
        let rows = self.rows.iter().map(|r| (r.time, r.pen(t)));
        lines.chain(rows).filter(|(time, _)| t < time.1 && t > time.0 - 0.6).min_by(|a, b| a.0.0.total_cmp(&b.0.0)).map(|(_, p)| p)
    }

    /// Something still changes at this time.
    pub fn moves(&self, t: f32) -> bool {
        let ticks = self.boxes.iter().filter_map(|b| b.tick.as_ref()).any(|l| (l.time.0..l.time.1 + 0.4).contains(&t));
        t < self.written + 0.25 || ticks
    }

    /// Where the button is that closes it.
    pub fn button(&self) -> Spot {
        let s = self.scale;
        (self.area.0 + self.area.2 - 5.0 * s, self.area.1 + 5.0 * s)
    }

    /// Paint it as it is at this time. There are `stride` points in a line.
    pub fn paint(&self, out: &mut [u32], stride: usize, t: f32) {
        out.chunks_mut(stride).take(self.size.1).for_each(|row| row[..self.size.0].fill(0));
        let mut sheet = Sheet { out, stride, wide: self.size.0, high: self.size.1, corner: (self.corner.0 as f32, self.corner.1 as f32), s: self.scale };
        if let Some(c) = &self.card {
            let mut a = c.area;
            let seen = smooth(part(t, (0.0, 0.16)));
            if c.grows && let Some(r) = self.rows.first() {
                // It is always a little ahead of the pen.
                let begin = r.at.0 + r.begin;
                let after = a.0 + a.2 - begin - r.wide;
                a.2 = (begin + r.wide * hand(t + 0.05, r.time) + after - a.0).min(a.2);
            } else {
                a = wider(&a, -7.0 * self.scale * (1.0 - settle(t, (0.0, OPEN))));
            }
            let still = &mut *self.still.borrow_mut();
            if (still.0, still.1) == (a, seen) {
                sheet.out.chunks_mut(stride).zip(still.2.chunks(self.size.0)).for_each(|(row, was)| row[..was.len()].copy_from_slice(was));
            } else {
                sheet.card(&a, c.tone, seen);
                (still.0, still.1) = (a, seen);
                still.2.clear();
                sheet.out.chunks(stride).take(self.size.1).for_each(|row| still.2.extend_from_slice(&row[..self.size.0]));
            }
        }
        if let Some(m) = &self.mark {
            sheet.mark(m, t);
        }
        for b in &self.boxes {
            sheet.ring(b, self.tone, t);
        }
        for r in &self.rows {
            sheet.row(r, t);
        }
        for b in &self.boxes {
            if let Some(l) = b.tick.as_ref().filter(|l| t > l.time.0) {
                let mut far = Field::new(&wider(&(b.at.0, b.at.1, 0.0, 0.0), 14.0 * self.scale), sheet.corner, (sheet.wide, sheet.high));
                far.stroke(l, t, 1.5);
                sheet.ink(&far, self.tone.writing(), None);
            }
        }
    }
}

impl Row {
    /// How far the letters are there, seen from the left side of the picture.
    fn edge(&self, t: f32) -> f32 {
        self.begin - self.soft / 2.0 + (self.wide + self.soft) * hand(t, self.time)
    }

    fn pen(&self, t: f32) -> Spot {
        let x = self.edge(t).clamp(self.begin, self.begin + self.wide);
        // A hand goes up and down with the letters.
        (self.at.0 + x, self.at.1 + self.middle + 0.22 * self.soft * (x / self.soft * 3.1).sin())
    }
}

// ---- Painting ----

/// A colour with this opacity, multiplied by it.
fn shade(c: [f32; 3], a: f32) -> u32 {
    let a = a.clamp(0.0, 1.0) * 255.0;
    let q = |v: f32| (v * a + 0.5) as u32;
    q(1.0) << 24 | q(c[0]) << 16 | q(c[1]) << 8 | q(c[2])
}

/// One colour over another. `a`: how much of it is seen, from 0 to 256.
fn over(ink: u32, a: u32, below: u32) -> u32 {
    let part = |c: u32, shift: u32| (c >> shift & 255) * a >> 8;
    let through = 255 - part(ink, 24);
    [24, 16, 8, 0].iter().fold(0, |all, &s| all | (part(ink, s) + ((below >> s & 255) * through + 127) / 255).min(255) << s)
}

/// How far a point is from the edge of an area with round corners; less than 0
/// inside.
fn outside(x: f32, y: f32, a: &Area, radius: f32) -> f32 {
    let r = radius.min(a.2 / 2.0).min(a.3 / 2.0);
    let (qx, qy) = ((x - a.0 - a.2 / 2.0).abs() - a.2 / 2.0 + r, (y - a.1 - a.3 / 2.0).abs() - a.3 / 2.0 + r);
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}

/// The shadow of an edge that is so far away. It ends at three quarters of `wide`.
fn dusk(far: f32, wide: f32) -> f32 {
    smooth(0.5 - far / (1.5 * wide))
}

/// How far every point of a part of the picture is from the ink.
struct Field {
    left: usize,
    top: usize,
    wide: usize,
    high: usize,
    corner: Spot,
    far: Vec<f32>,
}

impl Field {
    fn new(a: &Area, corner: Spot, size: (usize, usize)) -> Self {
        let cut = |v: f32, most: usize| (v.max(0.0) as usize).min(most);
        let (left, top) = (cut(a.0 - corner.0, size.0), cut(a.1 - corner.1, size.1));
        let (wide, high) = (cut(a.0 + a.2 - corner.0 + 1.0, size.0) - left, cut(a.1 + a.3 - corner.1 + 1.0, size.1) - top);
        Self { left, top, wide, high, corner: (corner.0 + left as f32, corner.1 + top as f32), far: vec![999.0; wide * high] }
    }

    fn each(&mut self, a: &Area, f: impl Fn(f32, f32, f32) -> f32) {
        let cut = |v: f32, most: usize| (v.max(0.0) as usize).min(most);
        let (l, r) = (cut(a.0 - self.corner.0, self.wide), cut(a.0 + a.2 - self.corner.0 + 1.0, self.wide));
        for y in cut(a.1 - self.corner.1, self.high)..cut(a.1 + a.3 - self.corner.1 + 1.0, self.high) {
            let sy = self.corner.1 + y as f32 + 0.5;
            for (x, far) in (l..).zip(&mut self.far[y * self.wide..][l..r]) {
                *far = f(self.corner.0 + x as f32 + 0.5, sy, *far);
            }
        }
    }

    /// A line as far as it has been drawn. Beyond `most` nobody needs to know.
    fn stroke(&mut self, l: &Stroke, t: f32, most: f32) {
        let reach = l.reach(t);
        let end = l.way.len() - 1;
        for i in 0..end.min(reach.ceil() as usize) {
            let (a, mut b) = (l.way[i], l.way[i + 1]);
            let u = (reach - i as f32).min(1.0);
            b = (mix(a.0, b.0, u), mix(a.1, b.1, u), mix(a.2, b.2, u));
            let (ex, ey) = (b.0 - a.0, b.1 - a.1);
            let long = (ex * ex + ey * ey).max(1e-6);
            let near = around(&(a.0, a.1, 0.0, 0.0), &(b.0, b.1, 0.0, 0.0));
            self.each(&wider(&near, a.2.max(b.2) / 2.0 + most), |x, y, far| {
                let (wx, wy) = (x - a.0, y - a.1);
                let h = ((wx * ex + wy * ey) / long).clamp(0.0, 1.0);
                far.min((wx - ex * h).hypot(wy - ey * h) - mix(a.2, b.2, h) / 2.0)
            });
        }
    }

    /// An area that lines run into as ink runs into ink.
    fn area(&mut self, a: &Area, radius: f32, most: f32, soft: f32) {
        self.each(&wider(a, most), |x, y, far| {
            let d = outside(x, y, a, radius);
            let h = (soft - (far - d).abs()).max(0.0) / soft;
            far.min(d) - h * h * soft / 4.0
        });
    }
}

struct Sheet<'a> {
    out: &'a mut [u32],
    stride: usize,
    wide: usize,
    high: usize,
    corner: Spot,
    s: f32,
}

impl Sheet<'_> {
    /// A card with a fine line along its edge and a soft shadow.
    fn card(&mut self, a: &Area, tone: Tone, seen: f32) {
        let s = self.s;
        let radius = RADIUS * s;
        let whole = shade(tone.ground(), seen);
        // The inside is all the same.
        let (left, right) = (a.0 - self.corner.0, a.0 + a.2 - self.corner.0);
        for y in 0..self.high {
            let sy = self.corner.1 + y as f32 + 0.5;
            let deep = (sy - a.1).min(a.1 + a.3 - sy);
            let inset = if deep > radius { 2.0 * s } else if deep > 2.0 * s { radius + 1.0 } else { f32::MAX };
            let (from, to) = ((left + inset).min(self.wide as f32) as usize, (right - inset).max(0.0) as usize);
            let row = &mut self.out[y * self.stride..][..self.wide];
            if from < to {
                row[from..to].fill(whole);
            }
            for x in (0..from.min(self.wide)).chain(to.max(from)..self.wide) {
                let sx = self.corner.0 + x as f32 + 0.5;
                let d = outside(sx, sy, a, radius);
                if d > SHADOW * s {
                    continue;
                }
                let inside = (0.5 - d).clamp(0.0, 1.0);
                let edge = inside * (d + s + 0.5).clamp(0.0, 1.0);
                let near = 0.16 * dusk(outside(sx, sy - 1.5 * s, a, radius), 7.0 * s);
                let wide = 0.20 * dusk(outside(sx, sy - 7.0 * s, a, radius), 34.0 * s);
                let dark = shade([0.0; 3], (1.0 - (1.0 - near) * (1.0 - wide)) * (1.0 - inside) * seen);
                let card = over(shade(tone.writing(), 0.14 * edge / inside.max(0.001)), 256, shade(tone.ground(), 1.0));
                row[x] = over(card, (inside * seen * 256.0) as u32, dark);
            }
        }
    }

    /// Ink, and a rim of another colour so that it is seen everywhere.
    fn ink(&mut self, far: &Field, c: [f32; 3], rim: Option<([f32; 3], f32)>) {
        for y in 0..far.high {
            let row = &mut self.out[(far.top + y) * self.stride + far.left..][..far.wide];
            for (point, &d) in row.iter_mut().zip(&far.far[y * far.wide..]) {
                if let Some((c, wide)) = rim && d < wide + 0.5 {
                    *point = over(shade(c, (0.5 - d + wide).clamp(0.0, 1.0)), 256, *point);
                }
                if d < 0.5 {
                    *point = over(shade(c, (0.5 - d).clamp(0.0, 1.0)), 256, *point);
                }
            }
        }
    }

    /// Lines and their label are one drop of ink.
    fn mark(&mut self, m: &Mark, t: f32) {
        let (s, most) = (self.s, (RIM + 1.0) * self.s + 1.0);
        let all = (self.corner.0, self.corner.1, self.wide as f32, self.high as f32);
        let mut far = Field::new(&all, self.corner, (self.wide, self.high));
        m.lines.iter().filter(|l| t > l.time.0).for_each(|l| far.stroke(l, t, 7.0 * s));
        if let Some((a, from, time)) = m.label.as_ref().filter(|l| t > l.2.0) {
            let u = settle(t, *time);
            let least = 14.0 * s;
            let (w, h) = (mix(least, a.2, u), mix(least, a.3, settle(t, (time.0, time.0 + 0.6 * OPEN))));
            let at = |from: f32, a: f32, long: f32, now: f32| a + (from - a).clamp(0.0, long) / long * (long - now);
            let now = (at(from.0, a.0, a.2, w), at(from.1, a.1, a.3, h), w, h);
            self.shadow(&now, 0.24 * u);
            far.area(&now, RADIUS * s, most, 9.0 * s);
        }
        self.ink(&far, m.tone.writing(), Some((m.tone.ground(), RIM * s)));
    }

    /// The soft shadow of a label.
    fn shadow(&mut self, a: &Area, dark: f32) {
        let s = self.s;
        for y in 0..self.high {
            let sy = self.corner.1 + y as f32 + 0.5 - 4.0 * s;
            if sy < a.1 - 20.0 * s || sy > a.1 + a.3 + 20.0 * s {
                continue;
            }
            for (x, point) in self.out[y * self.stride..][..self.wide].iter_mut().enumerate() {
                let d = outside(self.corner.0 + x as f32 + 0.5, sy, a, RADIUS * s);
                if d < 15.0 * s {
                    *point = over(shade([0.0; 3], dark * dusk(d, 20.0 * s)), 256, *point);
                }
            }
        }
    }

    fn ring(&mut self, b: &Box, tone: Tone, t: f32) {
        let s = self.s;
        let seen = smooth(part(t, (b.from, b.from + 0.16)));
        let radius = (BOX / 2.0 - 1.0) * s * mix(0.7, 1.0, seen);
        let mut far = Field::new(&wider(&(b.at.0, b.at.1, 0.0, 0.0), BOX * 0.6 * s), self.corner, (self.wide, self.high));
        let whole = (far.corner.0, far.corner.1, far.wide as f32, far.high as f32);
        far.each(&whole, |x, y, _| ((x - b.at.0).hypot(y - b.at.1) - radius).abs() - 0.85 * s);
        for y in 0..far.high {
            let row = &mut self.out[(far.top + y) * self.stride + far.left..][..far.wide];
            for (point, &d) in row.iter_mut().zip(&far.far[y * far.wide..]) {
                *point = over(shade(tone.writing(), (0.5 - d).clamp(0.0, 1.0) * THIRD * seen), 256, *point);
            }
        }
    }

    fn row(&mut self, r: &Row, t: f32) {
        let edge = r.edge(t);
        if t <= r.time.0 && r.time.1 > 0.0 {
            return;
        }
        let strong = r.done.map_or(1.0, |d| mix(1.0, SECOND, smooth((t - d) / 0.3)));
        let (left, top) = ((r.at.0 - self.corner.0) as isize, (r.at.1 - self.corner.1) as isize);
        let seen: Vec<u32> = (0..r.picture.wide).map(|x| (256.0 * strong * smooth((edge - x as f32) / r.soft + 0.5)) as u32).collect();
        for y in 0..r.picture.high {
            let to = top + y as isize;
            if to < 0 || to as usize >= self.high {
                continue;
            }
            let ink = &r.picture.points[y * r.picture.wide..][..r.picture.wide];
            for (x, (&c, &a)) in ink.iter().zip(&seen).enumerate() {
                let x = left + x as isize;
                if c != 0 && a != 0 && x >= 0 && (x as usize) < self.wide {
                    let point = &mut self.out[to as usize * self.stride + x as usize];
                    *point = over(c, a, *point);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Foundation::RECT;

    const STEP: f32 = 4.0;

    /// A screen that is `light(x, y)` bright, from 0 to 255.
    fn ground(wide: f32, high: f32, scale: f32, light: impl Fn(f32, f32) -> u8) -> (Screen, Ground) {
        let (w, h) = ((wide / STEP) as usize, (high / STEP) as usize);
        let points: Vec<u32> = (0..w * h).map(|i| u32::from(light((i % w) as f32 * STEP, (i / w) as f32 * STEP)) * 0x01_01_01).collect();
        let whole = (0.0, 0.0, wide, high);
        (Screen { whole, work: (0.0, 0.0, wide, high - 48.0 * scale), scale, taken: Vec::new() }, Ground::new((0.0, 0.0), STEP, w, &points, Tone::Dark))
    }

    fn painted(n: &Note, t: f32) -> Vec<u32> {
        let mut out = vec![7u32; (n.size.0 + 9) * n.size.1];
        n.paint(&mut out, n.size.0 + 9, t);
        // What is next to the picture is left alone.
        assert!(out.chunks(n.size.0 + 9).all(|row| row[n.size.0..].iter().all(|p| *p == 7)));
        out.chunks(n.size.0 + 9).flat_map(|row| row[..n.size.0].to_vec()).collect()
    }

    /// How many points are different.
    fn unlike(a: &[u32], b: &[u32]) -> usize {
        a.iter().zip(b).filter(|(a, b)| a != b).count()
    }

    /// Nothing is cut off at the edge of its window, no colour is brighter than
    /// its opacity allows, there is more and more of it, and then it rests.
    fn proper(n: &Note, name: &str) {
        let last = painted(n, n.written + 5.0);
        let (w, h) = n.size;
        let edge = (0..w).flat_map(|x| [x, (h - 1) * w + x]).chain((0..h).flat_map(|y| [y * w, y * w + w - 1]));
        assert!(edge.map(|i| last[i] >> 24).max().unwrap() <= 6, "{name}: cut off");
        assert!(last.iter().all(|c| [c >> 16 & 255, c >> 8 & 255, c & 255].iter().all(|v| *v <= c >> 24)), "{name}");
        // Less and less is missing.
        let all: Vec<usize> = (1..=6).map(|i| unlike(&painted(n, n.written * i as f32 / 6.0), &last)).collect();
        assert!(all.windows(2).all(|w| w[1] <= w[0]) && all[1] > 60 && all[5] < all[1] / 4, "{name}: {all:?}");
        assert!(painted(n, n.written + 0.3) == last && !n.moves(n.written + 0.3) && n.moves(0.0), "{name} still moves");
        assert!(n.pen(n.written + 0.1).is_none() && n.pen(0.05).is_some(), "{name}: the pen");
        for i in 0..40 {
            // The pen is where something is written.
            if let Some((x, y)) = n.pen(n.written * i as f32 / 40.0) {
                let (x, y) = (x - n.corner.0 as f32, y - n.corner.1 as f32);
                assert!(x > -1.0 && y > -1.0 && x < w as f32 + 1.0 && y < h as f32 + 1.0, "{name}: the pen is at {x}, {y}");
            }
        }
    }

    #[test]
    fn judges_what_lies_below() {
        let all = (0.0, 0.0, 400.0, 200.0);
        let below = |light: &dyn Fn(f32, f32) -> u8| ground(400.0, 200.0, 1.0, light).1.below(all);
        for (name, tone, calm, light) in [
            ("black", Tone::Dark, true, &(|_, _| 0u8) as &dyn Fn(f32, f32) -> u8),
            ("white", Tone::Light, true, &|_, _| 255),
            ("dark grey", Tone::Dark, true, &|_, _| 90),
            ("grey", Tone::Light, true, &|_, _| 140),
            ("a sky", Tone::Light, true, &|_, y| 235 - (y / 3.0) as u8),
            ("text", Tone::Light, false, &|x, y| if y as u32 % 28 < 12 && x as u32 / 4 % 3 == 1 { 40 } else { 255 }),
            ("one word in a corner", Tone::Light, false, &|x, y| if x < 90.0 && y < 50.0 && x as u32 / 4 % 2 == 1 { 40 } else { 255 }),
            ("two halves", Tone::Dark, false, &|x, _| if x < 140.0 { 250 } else { 10 }),
            ("a white spot in the dark", Tone::Dark, false, &|x, y| if x < 60.0 && y < 60.0 { 255 } else { 10 }),
            ("snow", Tone::Light, false, &|x, y| (x as u32 * 37 % 101 + y as u32 * 53 % 97 + 57) as u8),
        ] {
            let b = below(light);
            assert_eq!((b.tone, b.calm), (tone, calm), "{name}: {b:?}");
        }
        // Nobody knows, or it is not on the screen: there will be a card.
        assert!(!Ground::unknown(Tone::Dark).below(all).calm && !ground(400.0, 200.0, 1.0, |_, _| 0).1.below((900.0, 0.0, 50.0, 50.0)).calm);
    }

    #[test]
    fn words_are_written_where_they_belong() {
        let p = Painter::new().unwrap();
        let long = "The Eiffel Tower is 330 metres high. It was finished in 1889 and was the tallest building in the world for 41 years.";
        for scale in [1.0, 1.5, 2.0] {
            let (screen, calm) = ground(1920.0, 1080.0, scale, |_, _| 20);
            let (_, restless) = ground(1920.0, 1080.0, scale, |x, y| if (x + y) as u32 / 4 % 2 == 0 { 0 } else { 255 });
            for (text, large) in [("4", true), ("Thank you", true), ("Good evening, it is ten past eight", true), (long, true), ("Thank you", false), (long, false), (&long.repeat(9), false), ("One\nTwo\nThree", true)] {
                for at in [At::Center, At::Top, At::Bottom, At::Left, At::Right, At::Corner { right: true, low: true }] {
                    let (a, b) = (words(&p, text, at, large, &screen, &calm).unwrap().unwrap(), words(&p, text, at, large, &screen, &restless).unwrap().unwrap());
                    assert!(a.card.is_none() && b.card.is_some() && a.tone == Tone::Dark);
                    for n in [&a, &b] {
                        assert!(holds(&screen.work, &n.area), "{:?} is not in {:?}", n.area, screen.work);
                        assert!(n.written > 0.4 && n.written < MOST + LEAD + 0.1 && n.read >= NOTICE, "{}", n.written);
                    }
                    let ((x, y), (w, h)) = (middle(&a.area), (screen.work.2, screen.work.3));
                    let right = match at {
                        At::Center => (x - w / 2.0).abs() < 2.0 && y < h * 0.55,
                        At::Top => (x - w / 2.0).abs() < 2.0 && a.area.1 < 40.0 * scale,
                        At::Bottom => (x - w / 2.0).abs() < 2.0 && a.area.1 + a.area.3 > h - 40.0 * scale,
                        At::Left => a.area.0 < 40.0 * scale,
                        _ => a.area.0 + a.area.2 > w - 40.0 * scale,
                    };
                    assert!(right, "{at:?}: {:?}", a.area);
                }
            }
        }
        // Large words are larger, short ones larger than long ones.
        let (screen, calm) = ground(1920.0, 1080.0, 1.0, |_, _| 20);
        let high = |text: &str, large| words(&p, text, At::Center, large, &screen, &calm).unwrap().unwrap().rows[0].picture.high;
        assert!(high("Thank you", true) > high("Thank you", false) && high("Thank you", true) > high("Good evening, it is ten past eight", true));
        assert!(words(&p, " \n ", At::Center, true, &screen, &calm).unwrap().is_none());
        assert_eq!(plain("## **Hello** `you`\n\n there "), "Hello you\n\nthere");
        for (text, light) in [("Thank you", 20), ("Thank you", 250), (long, 20)] {
            let (screen, calm) = ground(1920.0, 1080.0, 1.0, |_, _| light);
            proper(&words(&p, text, At::Center, true, &screen, &calm).unwrap().unwrap(), text);
            let (_, restless) = ground(1920.0, 1080.0, 1.0, |x, _| if x as u32 / 4 % 2 == 0 { 0 } else { 255 });
            proper(&words(&p, text, At::Bottom, false, &screen, &restless).unwrap().unwrap(), "a card");
        }
    }

    #[test]
    fn lines_are_broken_evenly() {
        let p = Painter::new().unwrap();
        let style = Style::line(22.0).strong();
        let text = "The Eiffel Tower is 330 metres high. It was finished in 1889 and was the tallest building in the world for 41 years.";
        let (all, wide) = lines(&p, text, style, 560.0, 9).unwrap();
        assert_eq!(all.join(" "), text);
        let wides: Vec<f32> = all.iter().map(|l| p.text(l, style).unwrap().wide).collect();
        assert!(wides.iter().all(|w| *w <= wide && *w > 0.55 * wide), "{wides:?} in {wide}");
        // Only so many lines, and the last one has the rest of it.
        let (all, _) = lines(&p, text, style, 300.0, 2).unwrap();
        assert!(all.len() == 2 && all[1].ends_with("years."));
        assert_eq!(lines(&p, "One\nTwo", style, 300.0, 9).unwrap().0, ["One", "Two"]);
    }

    #[test]
    fn a_label_never_covers_what_it_is_about() {
        let p = Painter::new().unwrap();
        for (w, h, scale) in [(1920.0, 1080.0, 1.0), (1366.0, 768.0, 1.25), (3840.0, 2160.0, 2.0)] {
            let (screen, calm) = ground(w, h, scale, |x, y| if y < 300.0 && x as u32 / 4 % 2 == 0 { 30 } else { 240 });
            let places = [
                (0.0, 0.0, 32.0, 32.0), (w - 40.0, 0.0, 40.0, 30.0), (0.0, h - 48.0 * scale - 30.0, 90.0, 30.0), (w - 60.0, h - 48.0 * scale - 24.0, 60.0, 24.0),
                (w / 2.0, h / 2.0, 120.0, 40.0), (100.0, 60.0, w - 200.0, 40.0), (w / 2.0, 500.0, 6.0, 6.0), (20.0, 100.0, 300.0, h - 300.0), (300.0, 500.0, 480.0, 60.0),
            ];
            for r in places {
                for text in ["", "OK", "Click here to save what you have written", "This line does nothing. Take it out, and the program is faster than before, and nobody will ever miss it"] {
                    for how in [How::Circle, How::Arrow, How::Underline] {
                        let n = mark(&p, r, text, how, &screen, &calm).unwrap();
                        if !text.is_empty() {
                            assert!(!meets(&n.area, &r) && holds(&screen.work, &n.area), "{how:?} {text:?} for {r:?} is at {:?} on {w} x {h}", n.area);
                        }
                        assert_eq!(n.about, Some(r));
                    }
                }
            }
        }
        // Something as large as the screen leaves no place beside it.
        let (screen, calm) = ground(1920.0, 1080.0, 1.0, |_, _| 250);
        let n = mark(&p, screen.whole, "All of this", How::Circle, &screen, &calm).unwrap();
        assert!(holds(&screen.work, &n.area));
        for how in [How::Circle, How::Arrow, How::Underline] {
            for (r, text) in [((300.0, 400.0, 115.0, 40.0), "Click here"), ((300.0, 400.0, 900.0, 40.0), "Type the address of the page here"), ((300.0, 400.0, 24.0, 24.0), "")] {
                let n = mark(&p, r, text, how, &screen, &calm).unwrap();
                proper(&n, &format!("{how:?} {text}"));
                // The line does not touch what it is about.
                let last = painted(&n, 9.0);
                let inside = |x: usize, y: usize| holds(&wider(&r, 0.5), &(x as f32 + n.corner.0 as f32, y as f32 + n.corner.1 as f32, 1.0, 1.0));
                let touched = (0..last.len()).filter(|i| inside(i % n.size.0, i / n.size.0) && last[*i] >> 24 > 90).count();
                assert!(touched == 0, "{how:?} {text} touches it with {touched} points");
            }
        }
    }

    #[test]
    fn knows_when_something_else_is_there() {
        // A button with letters, as wide as 48 points and as high as 12.
        let button = |ground: u8, letters: u8, dx: usize| -> Vec<u8> { (0..576).map(|i| (i % 48, i / 48)).map(|(x, y)| if (4..8).contains(&y) && (12..36).contains(&x) && (x + dx) * 7 % 5 < 2 { letters } else { ground }).collect() };
        let text = |dy: usize| -> Vec<u8> { (0..576).map(|i| (i % 48, i / 48 + dy)).map(|(x, y)| if y % 7 < 4 && (x * 13 + y / 7 * 5) % 6 < 3 { 60 } else { 250 }).collect() };
        let before = button(120, 250, 0);
        for (name, now, other) in [
            ("as it was", before.clone(), false), ("below the mouse", button(90, 250, 0), false), ("pressed", button(60, 200, 0), false), ("white", vec![255; 576], true),
            ("a page", text(0), true), ("no picture", Vec::new(), false),
        ] {
            assert_eq!(changed(&before, &now), other, "{name}");
        }
        assert!(changed(&text(0), &text(5)) && !changed(&text(3), &text(3)));
        let plain = vec![250u8; 576];
        assert!(!changed(&plain, &vec![225; 576]) && changed(&plain, &text(0)) && changed(&plain, &vec![20; 576]));
    }

    #[test]
    fn marks_can_be_seen_on_every_ground() {
        let p = Painter::new().unwrap();
        for (light, tone) in [(250, Tone::Light), (15, Tone::Dark)] {
            let (screen, calm) = ground(1920.0, 1080.0, 1.0, |_, _| light);
            let n = mark(&p, (300.0, 400.0, 115.0, 40.0), "Click here", How::Circle, &screen, &calm).unwrap();
            assert_eq!(n.tone, tone.other());
            // The line has the colour of writing there, and a rim of the other one.
            let last = painted(&n, 9.0);
            let shades = |c: [f32; 3]| last.iter().filter(|p| **p == shade(c, 1.0)).count();
            assert!(shades(tone.writing()) > 1000 && shades(tone.ground()) > 100, "{} {}", shades(tone.writing()), shades(tone.ground()));
        }
    }

    #[test]
    fn a_list_is_ticked_line_by_line() {
        let p = Painter::new().unwrap();
        let (screen, calm) = ground(1920.0, 1080.0, 1.0, |_, _| 250);
        let items = |done: &[bool]| -> Vec<(String, bool)> { ["Red second hand", "Fine ticks for every minute, and strong ones for the hours", "White face"].iter().zip(done).map(|(t, d)| (t.to_string(), *d)).collect() };
        let make = |done: &[bool], old, front| list(&p, "Swiss railway clock", &items(done), old, Tone::Dark, front, &screen, &calm).unwrap();
        let mut n = make(&[false; 3], 0, None);
        proper(&n, "a list");
        assert!(n.is_list() && n.boxes.len() == 3 && n.area.0 > 1500.0);
        let before = painted(&n, 5.0);
        n.tick(1, 5.0);
        n.tick(1, 5.0);
        n.tick(0, 5.0);
        n.tick(7, 5.0);
        // The second one waits for the first.
        let times: Vec<Option<f32>> = n.boxes.iter().map(|b| b.tick.as_ref().map(|t| t.time.0)).collect();
        assert!(times[1] == Some(5.0) && times[0].unwrap() > 5.0 + TICK && times[2].is_none());
        assert!(n.pen(5.1).is_some() && n.moves(5.4) && !n.moves(6.5));
        // Only the lines that are done become quieter, both rows of a long one.
        assert_eq!(n.rows.iter().map(|r| r.done.is_some()).collect::<Vec<_>>(), [false, true, true, true, false]);
        assert!(painted(&n, 9.0) != before);
        n.tick(2, 9.0);
        assert!(n.is_list() && n.boxes.iter().all(|b| b.tick.is_some()));
        // The same list again is there at once.
        let again = make(&[true, false, false], 3, None);
        assert!(again.written <= LEAD + 0.01 && again.boxes[0].tick.is_some() && unlike(&painted(&again, 0.45), &painted(&again, 9.0)) == 0);
        // It does not lie on the window in use if there is room beside it.
        assert!(make(&[false; 3], 0, Some((900.0, 0.0, 1020.0, 1000.0))).area.0 < 100.0);
        assert!(make(&[false; 3], 0, Some((0.0, 0.0, 1920.0, 1032.0))).area.0 > 1500.0);
        let many: Vec<(String, bool)> = (0..40).map(|i| (format!("Line {i}"), false)).collect();
        let mut n = list(&p, "", &many, 0, Tone::Light, None, &screen, &calm).unwrap();
        assert!(n.boxes.len() == ITEMS && n.rows.len() == ITEMS + 1 && holds(&screen.work, &n.area));
        // Some of its lines are not seen, but nothing is wrong with ticking them.
        (0..40).for_each(|i| n.tick(i, 5.0));
        assert!(n.boxes.iter().all(|b| b.tick.is_some()));
    }

    #[test]
    fn notes_keep_clear_of_each_other() {
        let p = Painter::new().unwrap();
        let (mut screen, calm) = ground(1920.0, 1080.0, 1.0, |_, _| 250);
        let mut all: Vec<Area> = vec![(700.0, 940.0, 520.0, 80.0)];
        for (text, at) in [("One", At::Bottom), ("Two", At::Bottom), ("Three", At::Center), ("Four", At::Center), ("Five", At::Top), ("Six", At::Beside(RECT { left: 300, top: 600, right: 360, bottom: 630 }))] {
            screen.taken = all.clone();
            let n = words(&p, text, at, true, &screen, &calm).unwrap().unwrap();
            assert!(all.iter().all(|a| !meets(a, &n.area)) && holds(&screen.work, &n.area), "{text}: {:?} among {all:?}", n.area);
            all.push(n.area);
        }
        // The sign of a colour over another.
        assert_eq!((over(shade([1.0; 3], 1.0), 256, 0xFF_00_00_00), over(0, 256, 0x80_40_40_40), over(shade([1.0; 3], 1.0), 0, 5)), (0xFF_FF_FF_FF, 0x80_40_40_40, 5));
    }
}
