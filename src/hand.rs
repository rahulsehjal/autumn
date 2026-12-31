//! Autumn's own mouse pointer: her sign leaves its seat in the capsule, shows
//! where she is at work while the user's pointer stays where it is, and flies home
//! again. It is only a picture: `input` does the work, and never waits for it.
use crate::glow::{Pointer, Pose, smooth};
use crate::layer::{self, Bell, Layer};
use crate::theme::{self, Tone};
use anyhow::Result;
use std::f32::consts::TAU;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

/// She stays for this long after the last thing she did.
const LINGER: Duration = Duration::from_millis(1200);
/// Without a seat to fly to, she fades.
const FADE: f32 = 0.25;
const RING: f32 = 0.40;
/// So far she leans while she flies, in degrees.
const LEAN: f32 = 12.0;
/// One breath of the glow takes so long.
const BREATH: f32 = 2.6;
/// In her seat, she takes on the colours of the capsule. Not before, because the paper
/// of the capsule could not be seen on a white page. Then she waits for as long again,
/// until the capsule shows her itself.
const LANDING: f32 = 0.13;
/// Menus and hints open above it, so it is raised as often as this.
const RAISE: Duration = Duration::from_millis(100);

/// How quickly she moves.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Pace {
    Calm,
    #[default]
    Normal,
    Fast,
}

impl Pace {
    /// So many times as long as usual takes a flight.
    fn times(self) -> f32 {
        match self {
            Self::Calm => 1.9,
            Self::Normal => 1.0,
            Self::Fast => 0.65,
        }
    }
}

/// What she has been asked for, as one picture sees it.
#[derive(Clone, Copy, Default)]
pub struct Order {
    /// A place that is new since the last picture.
    pub to: Option<(i32, i32)>,
    /// It is part of a line, so she must be exactly there.
    pub exact: bool,
    pub clicked: bool,
    /// A button is held.
    pub down: bool,
    /// She writes.
    pub pen: bool,
    /// The middle of her seat.
    pub home: Option<(i32, i32)>,
    /// A task runs.
    pub busy: bool,
    /// It is not yet time to go home.
    pub stay: bool,
    pub pace: Pace,
}

struct Wish {
    /// The window for it exists.
    ready: bool,
    order: Order,
    last: Option<Instant>,
    tone: Option<Tone>,
    /// Where her last picture was.
    place: Option<(i32, i32)>,
}

impl Wish {
    /// She stays for so long after the last thing she did.
    fn patience(&self) -> Duration {
        if self.order.busy || self.order.down || self.order.pen { Duration::from_secs(20) } else { LINGER }
    }

    /// What is new is told only once.
    fn take(&mut self) -> Order {
        let stay = self.last.is_some_and(|t| t.elapsed() < self.patience());
        let now = Order { stay, ..self.order };
        (self.order.to, self.order.clicked) = (None, false);
        now
    }
}

static WISH: Mutex<Wish> = Mutex::new(Wish {
    ready: false, order: Order { to: None, exact: false, clicked: false, down: false, pen: false, home: None, busy: false, stay: false, pace: Pace::Normal }, last: None, tone: None, place: None,
});
static BELL: LazyLock<Bell> = LazyLock::new(Bell::new);
static AWAY: AtomicBool = AtomicBool::new(false);
static MOVED: OnceLock<Box<dyn Fn(bool) + Send + Sync>> = OnceLock::new();

fn wish() -> MutexGuard<'static, Wish> {
    WISH.lock().unwrap_or_else(|e| e.into_inner())
}

fn tell(f: impl FnOnce(&mut Order)) {
    let mut w = wish();
    if w.ready {
        f(&mut w.order);
        w.last = Some(Instant::now());
        drop(w);
        BELL.ring();
    }
}

/// Make the pointer. Without this, nothing is shown.
pub fn start() {
    std::thread::spawn(|| loop {
        let _ = run();
        // Whatever went wrong may be all right again later.
        wish().ready = false;
        gone(false);
        std::thread::sleep(Duration::from_secs(5));
    });
}

/// The middle of her seat in the capsule. She comes from there and flies back to
/// it, even if it moves meanwhile.
pub fn home(at: (i32, i32)) {
    wish().order.home = Some(at);
}

/// The capsule cannot be seen, so she would fly to an empty place. She fades instead.
pub fn homeless() {
    wish().order.home = None;
}

/// While a task runs, the pointer stays in sight between two steps.
pub fn busy(yes: bool) {
    let mut w = wish();
    if w.order.busy != yes {
        // Only what is in sight stays in sight.
        let limit = w.patience();
        w.last = w.last.filter(|t| t.elapsed() < limit).map(|_| Instant::now());
        w.order.busy = yes;
        drop(w);
        BELL.ring();
    }
}

/// Fly to a place.
pub fn go(at: (i32, i32)) {
    tell(|o| (o.to, o.exact) = (Some(at), false));
}

/// Show a click at this place.
pub fn press(at: (i32, i32)) {
    tell(|o| (o.to, o.exact, o.clicked) = (Some(at), false, true));
}

/// At a calm pace the user wants to see what she does, so whoever clicks waits here
/// until she has come to that place. Otherwise nobody waits for a picture.
pub fn reach(at: (i32, i32)) {
    let from = Instant::now();
    let there = || {
        let w = wish();
        !w.ready || w.order.pace != Pace::Calm || w.place == Some(at)
    };
    while !there() && from.elapsed() < Duration::from_millis(600) {
        std::thread::sleep(Duration::from_millis(4));
    }
}

/// Be exactly here now, because something is being drawn or dragged.
pub fn follow(at: (i32, i32)) {
    tell(|o| (o.to, o.exact, o.down) = (Some(at), true, true));
}

/// The stroke has ended.
pub fn lift() {
    tell(|o| o.down = false);
}

/// She writes on the screen and is at this place, or she has finished.
pub fn pen(place: Option<(i32, i32)>) {
    // Nobody has to know whether she was writing.
    if place.is_none() && !wish().order.pen {
        return;
    }
    tell(|o| match place {
        Some(at) => (o.to, o.exact, o.pen) = (Some(at), true, true),
        None => o.pen = false,
    });
}

pub fn set_pace(pace: Pace) {
    wish().order.pace = pace;
}

/// What the capsule looks like, because she takes its colours when she lands.
pub fn set_tone(tone: Tone) {
    wish().tone = Some(tone);
}

/// The pointer has left its seat, and has not come home yet.
pub fn away() -> bool {
    AWAY.load(Ordering::Relaxed)
}

/// `f` is told when she leaves her seat, and when she is back in it. It runs in the
/// thread of the pointer, so it must be quick.
pub fn on_away(f: impl Fn(bool) + Send + Sync + 'static) {
    let _ = MOVED.set(Box::new(f));
}

fn gone(yes: bool) {
    if AWAY.swap(yes, Ordering::Relaxed) != yes
        && let Some(f) = MOVED.get()
    {
        f(yes);
    }
}

/// Where a flight is after `t`, from 0 to 1. It starts fast, lands softly and
/// swings out a little to one side, as a hand does.
fn flight(from: (f32, f32), to: (f32, f32), t: f32) -> (f32, f32) {
    let done = 1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3);
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let bend = 4.0 * done * (1.0 - done) * (40.0 / dx.hypot(dy).max(1.0)).min(0.06);
    (from.0 + dx * done + dy * bend, from.1 + dy * done - dx * bend)
}

/// Seconds for a flight over `far` points of the screen.
fn duration(far: f32) -> f32 {
    (0.09 + far * 0.0001).clamp(0.11, 0.20)
}

/// The way home has time: it lifts off softly, and rises before it comes down.
fn way_home(from: (f32, f32), to: (f32, f32), t: f32, side: f32) -> (f32, f32) {
    let done = smooth(t.clamp(0.0, 1.0).powf(0.8));
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let bend = 4.0 * done * (1.0 - done) * (90.0 / dx.hypot(dy).max(1.0)).min(0.13) * side;
    (from.0 + dx * done + dy * bend, from.1 + dy * done - dx * bend)
}

fn far(a: (f32, f32), b: (f32, f32)) -> f32 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

/// Follows its goal as a weight on a spring would, but never swings.
#[derive(Clone, Copy, Default)]
struct Spring {
    at: f32,
    speed: f32,
}

impl Spring {
    /// It has done nearly all of the way after 5 / `quick` seconds.
    fn go(&mut self, to: f32, quick: f32, step: f32) -> f32 {
        let (off, less) = (self.at - to, (-quick * step).exp());
        let pull = self.speed + quick * off;
        (self.at, self.speed) = (to + (off + pull * step) * less, (self.speed - quick * pull * step) * less);
        if (self.at - to).abs() < 0.003 && self.speed.abs() < 0.05 {
            (self.at, self.speed) = (to, 0.0);
        }
        self.at
    }
}

struct Trip {
    from: (f32, f32),
    to: (f32, f32),
    /// How far she was in her seat when it began.
    seat: f32,
    time: f32,
    takes: f32,
    /// The side to which the way home bends.
    home: Option<f32>,
}

/// Her pointer from one picture to the next: where it is, and how it looks. It
/// knows no window, so it can be tried without one.
#[derive(Default)]
pub struct Flyer {
    pub place: (f32, f32),
    pub pose: Pose,
    /// How much of her is seen, from 0 to 1.
    pub seen: f32,
    /// She has left her seat.
    pub out: bool,
    /// The ring of a click stays where the click was: that place, and how far it has
    /// run, from 0 to 1.
    pub ring: Option<((f32, f32), f32)>,
    trip: Option<Trip>,
    lean: Spring,
    hold: Spring,
    dot: Spring,
    light: Spring,
    /// Seconds since a click, and whether there is one to come.
    click: Option<f32>,
    clicks: bool,
    /// How far she is dressed for the way, from 0 to 1. Down to -1 while she waits for
    /// the capsule.
    dress: f32,
    /// Seconds since she was told to be exactly somewhere, since she did anything, and
    /// of her breath.
    exact: f32,
    idle: f32,
    breath: f32,
}

impl Flyer {
    /// The next picture comes `step` seconds after the last one.
    pub fn go_on(&mut self, o: &Order, scale: f32, step: f32) {
        let point = |p: (i32, i32)| (p.0 as f32, p.1 as f32);
        let before = self.place;
        // Somebody may have forgotten to say that a line has ended.
        let (down, pen) = (o.down && o.stay, o.pen && o.stay);
        (self.exact, self.idle, self.breath) = (self.exact + step, self.idle + step, self.breath + step);
        if let Some(to) = o.to.map(point) {
            self.set_out(to, o, scale);
        }
        self.clicks |= o.clicked;
        self.ring = self.ring.map(|(at, t)| (at, t + step / RING)).filter(|r| r.1 < 1.0);
        self.dress = if self.out { (self.dress.max(0.0) + step / 0.07).min(1.0) } else { (self.dress - step / LANDING).max(-1.0) };
        self.pose.dress = smooth(self.dress);
        if !self.out && self.dress == -1.0 {
            // She sits in the capsule, which shows her itself.
            (self.seen, self.clicks, self.ring) = (0.0, false, None);
            return;
        }
        let homeward = self.trip.as_ref().is_some_and(|t| t.home.is_some());
        if self.out && !o.stay && o.to.is_none() && !homeward {
            match o.home.map(point) {
                Some(home) => {
                    let far = far(self.place, home);
                    let takes = (0.34 + far * 0.00012).min(0.52) * o.pace.times().sqrt();
                    // To the right it bends one way and to the left the other, so
                    // it always rises.
                    let side = if home.0 >= self.place.0 { 1.0 } else { -1.0 };
                    self.trip = Some(Trip { from: self.place, to: home, seat: self.pose.seat, time: 0.0, takes, home: Some(side) });
                }
                None => {
                    self.seen = (self.seen - step / FADE).max(0.0);
                    self.out = self.seen > 0.0;
                }
            }
        } else if self.out {
            self.seen = (self.seen + step / 0.08).min(1.0);
        }
        self.travel(o.home.map(point), step);

        // Whatever is pulled along hangs behind, and swings back when it stops.
        let turn = (crate::glow::TURN * (1.0 - self.pose.seat)).to_radians();
        let (vx, vy) = ((self.place.0 - before.0) / step.max(0.001) / scale, (self.place.1 - before.1) / step.max(0.001) / scale);
        let across = vx * turn.cos() + vy * turn.sin();
        let lean = if self.trip.is_some() && !down && !pen { across / (across.abs() + 1500.0) } else { 0.0 };
        self.pose.lean = LEAN * self.lean.go(lean, 32.0, step);

        if self.trip.is_none() && std::mem::take(&mut self.clicks) {
            (self.click, self.ring) = (Some(0.0), Some((self.place, 0.0)));
        }
        // The eye blinks, and she is pressed flat for a moment.
        let (mut blink, mut flat) = (0.0, 0.0);
        if let Some(t) = &mut self.click {
            blink = smooth(*t / 0.06) * (1.0 - smooth((*t - 0.10) / 0.14));
            flat = smooth(*t / 0.045) * (1.0 - smooth((*t - 0.06) / 0.20));
            *t += step;
            if *t > 0.30 {
                self.click = None;
            }
        }
        let hold = self.hold.go(f32::from(down), 26.0, step);
        self.pose.press = flat.max(0.45 * hold);
        self.pose.hole = (1.0 - blink) * (1.0 - 0.26 * hold);
        self.pose.dot = self.dot.go(f32::from(pen), 30.0, step).clamp(0.0, 1.0);

        if self.trip.is_some() && !homeward || self.click.is_some() || down || pen {
            self.idle = 0.0;
        }
        let breath = 0.84 + 0.16 * (self.breath / BREATH * TAU).cos();
        let light = match (o.busy || o.stay, homeward || !self.out) {
            (_, true) | (false, _) => 0.0,
            // She holds her breath, so the same picture only has to be moved.
            _ if down || pen => 1.1,
            _ if self.idle < 0.5 => breath,
            _ => if o.busy { 0.72 * breath } else { 0.0 },
        };
        self.pose.glow = self.light.go(light, if light > self.light.at { 22.0 } else { 9.0 }, step).max(0.0);
        self.pose.slip = (self.place.0 - self.place.0.round(), self.place.1 - self.place.1.round());
    }

    fn set_out(&mut self, to: (f32, f32), o: &Order, scale: f32) {
        if !self.out {
            if self.seen == 0.0 {
                // She comes out of the capsule, if there is one.
                *self = Self { place: o.home.map_or(to, |h| (h.0 as f32, h.1 as f32)), breath: 0.0, exact: 9.0, ..Self::default() };
                (self.pose.seat, self.seen, self.dress) = if o.home.is_some() { (1.0, 1.0, 0.0) } else { (0.0, 0.0, 1.0) };
            }
            self.out = true;
        }
        let (far, soon) = (far(self.place, to), self.exact < 0.6);
        if o.exact {
            self.exact = 0.0;
        }
        match &mut self.trip {
            // What she draws goes on while she comes.
            Some(t) if t.home.is_none() && (o.exact || t.to == to) => t.to = to,
            _ if self.pose.seat == 0.0 && (far < 0.5 || o.exact && far < 40.0 * scale) => (self.place, self.trip) = (to, None),
            _ => {
                // From one line of a drawing to the next there is hardly any time.
                let takes = if !o.exact { duration(far) * o.pace.times() } else if soon { 0.05 } else { 0.13 };
                self.trip = Some(Trip { from: self.place, to, seat: self.pose.seat, time: 0.0, takes, home: None });
                self.click = None;
            }
        }
    }

    fn travel(&mut self, home: Option<(f32, f32)>, step: f32) {
        let Some(t) = &mut self.trip else { return };
        t.time += step;
        let part = (t.time / t.takes).min(1.0);
        if let Some(side) = t.home {
            t.to = home.unwrap_or(t.to);
            self.place = way_home(t.from, t.to, part, side);
            self.pose.seat = t.seat + (1.0 - t.seat) * smooth((part - 0.25) / 0.65);
        } else {
            self.place = flight(t.from, t.to, part);
            self.pose.seat = t.seat * (1.0 - smooth(part / 0.6));
        }
        if part >= 1.0 {
            self.place = t.to;
            self.out = t.home.is_none();
            self.trip = None;
        }
    }

    /// The next picture will be another one. If not, only her glow breathes.
    pub fn moves(&self) -> bool {
        let still = |s: &Spring| s.speed == 0.0;
        self.trip.is_some() || self.click.is_some() || self.ring.is_some() || ![&self.lean, &self.hold, &self.dot].into_iter().all(still) || self.seen < 1.0 || !self.out
    }
}

fn run() -> Result<()> {
    let (mut window, mut ring) = (Layer::new()?, Layer::new()?);
    let (mut art, mut she) = (Pointer::new(1.0), Flyer::default());
    wish().ready = true;
    let (mut then, mut raised) = (Instant::now(), Instant::now());
    let mut painted: Option<(Pose, f32, Tone)> = None;
    let mut at = (0, 0);
    loop {
        let (order, tone) = {
            let mut w = wish();
            (w.take(), *w.tone.get_or_insert_with(theme::windows_tone))
        };
        layer::pump();
        let step = then.elapsed().as_secs_f32().min(0.05);
        then = Instant::now();
        let hidden = she.seen == 0.0;
        she.go_on(&order, art.scale, step);
        if she.seen == 0.0 && !she.out {
            window.hide();
            ring.hide();
            gone(false);
            painted = None;
            wish().place = None;
            BELL.sleep(None);
            then = Instant::now();
            continue;
        }
        let spot = (she.place.0.round() as i32, she.place.1.round() as i32);
        let scale = layer::scale_at(spot);
        if scale != art.scale {
            (art, painted) = (Pointer::new(scale), None);
        }
        // Nobody sees a smaller change of the glow.
        let pose = Pose { glow: (she.pose.glow * 50.0).round() / 50.0, ..she.pose };
        let now = Some((pose, she.seen, tone));
        if painted != now {
            art.draw(window.canvas(art.side)?, &pose, tone);
            // On a locked screen this fails, so it is tried again.
            painted = now.filter(|_| window.show(spot, she.seen).is_ok());
        } else if spot != at {
            window.place(spot);
        }
        at = spot;
        let before = ring.shown();
        if let Some((at, part)) = she.ring {
            let at = (at.0 as i32, at.1 as i32);
            let art = Pointer::new(layer::scale_at(at));
            art.ring(ring.canvas(art.side)?, part);
            let _ = ring.show(at, 1.0);
        } else {
            ring.hide();
        }
        // The capsule raises itself as well, but she lands on top of it.
        if hidden || !she.out || !before && ring.shown() || raised.elapsed() > RAISE {
            if ring.shown() {
                ring.raise();
            }
            window.raise();
            raised = Instant::now();
        }
        // The capsule lets go of her when she can be seen here, and has her again
        // while she still can.
        gone(she.out);
        wish().place = Some(spot);
        if she.moves() {
            BELL.next_frame();
        } else {
            // Breathing is slow.
            BELL.sleep(Some(if she.pose.glow > 0.0 { 45 } else { RAISE.as_millis() as u32 }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flight_begins_and_ends_where_it_should() {
        let (a, b) = ((100.0, 50.0), (900.0, -350.0));
        assert_eq!(flight(a, b, 0.0), a);
        let end = flight(a, b, 1.0);
        assert!((end.0 - b.0).abs() < 0.1 && (end.1 - b.1).abs() < 0.1);
        // Most of the way is behind it after half of the time.
        let half = flight(a, b, 0.5);
        assert!((half.0 - a.0) / (b.0 - a.0) > 0.7);
        assert!(duration(0.0) >= 0.1 && duration(9000.0) <= 0.2);
    }

    const STEP: f32 = 1.0 / 60.0;
    const HOME: (i32, i32) = (900, 1000);

    /// So many pictures of her, and how far she moved from one to the next.
    fn watch(she: &mut Flyer, o: Order, pictures: usize) -> f32 {
        let mut most = 0.0f32;
        for i in 0..pictures {
            let before = she.place;
            // What is new is told only once.
            she.go_on(&if i == 0 { o } else { Order { to: None, clicked: false, ..o } }, 1.0, STEP);
            most = most.max(far(before, she.place));
        }
        most
    }

    #[test]
    fn she_flies_out_clicks_and_comes_home() {
        let mut she = Flyer::default();
        let o = Order { home: Some(HOME), stay: true, busy: true, ..Order::default() };
        watch(&mut she, o, 3);
        assert!(!she.out && she.seen == 0.0, "she stays in her seat until there is something to do");
        watch(&mut she, Order { to: Some((300, 200)), clicked: true, ..o }, 1);
        assert!(she.out && she.seen == 1.0 && she.pose.seat > 0.7 && she.ring.is_none() && far(she.place, (900.0, 1000.0)) < 500.0);
        watch(&mut she, o, 13);
        assert_eq!((she.place, she.pose.seat), ((300.0, 200.0), 0.0), "there within 0.23 s");
        assert!(she.ring.is_some_and(|r| r.0 == she.place) && she.pose.press > 0.5 && she.pose.hole < 0.9, "{:?}", she.pose);
        watch(&mut she, Order { to: Some((500, 260)), ..o }, 8);
        assert!(she.ring.is_some_and(|r| r.0 == (300.0, 200.0) && r.1 > 0.3), "it stays there when she flies on");
        watch(&mut she, o, 60);
        assert!(!she.moves() && she.ring.is_none() && she.pose.hole == 1.0 && she.pose.lean == 0.0, "{:?}", she.pose);
        assert!(she.pose.glow > 0.4, "she still works");

        // The work is over, and meanwhile her seat has moved.
        let o = Order { stay: false, busy: false, ..o };
        let most = watch(&mut she, o, 10);
        assert!(she.out && most < 90.0 && she.pose.glow < 0.5);
        let moved = Order { home: Some((700, 40)), ..o };
        let took = (1..60).find(|_| {
            watch(&mut she, moved, 1);
            !she.out
        });
        assert!(took.is_some_and(|n| (12..24).contains(&n)), "{took:?}");
        assert_eq!((she.place, she.pose.seat, she.seen), ((700.0, 40.0), 1.0, 1.0));
        assert!(she.pose.glow < 0.05 && she.pose.lean.abs() < 2.5 && she.pose.dress == 1.0, "seen on every page until she is there: {:?}", she.pose);
        watch(&mut she, moved, 9);
        assert!(she.seen == 1.0 && she.pose.dress == 0.0, "the capsule has some time to show her");
        watch(&mut she, moved, 9);
        assert!(she.seen == 0.0 && she.pose.dress == 0.0 && she.pose.lean.abs() < 0.3, "the capsule shows her now: {:?}", she.pose);
    }

    #[test]
    fn on_her_way_home_she_can_turn_round() {
        let mut she = Flyer::default();
        let o = Order { home: Some(HOME), stay: true, ..Order::default() };
        watch(&mut she, Order { to: Some((300, 200)), ..o }, 40);
        watch(&mut she, Order { stay: false, ..o }, 18);
        let (place, seat) = (she.place, she.pose.seat);
        assert!(she.out && far(place, (300.0, 200.0)) > 200.0 && seat > 0.0);
        she.go_on(&Order { to: Some((320, 260)), ..o }, 1.0, STEP);
        assert!(she.pose.seat <= seat && far(place, she.place) < 300.0);
        watch(&mut she, o, 20);
        assert_eq!((she.place, she.pose.seat), ((320.0, 260.0), 0.0));
    }

    #[test]
    fn she_is_exact_when_she_draws_and_a_drop_when_she_writes() {
        let mut she = Flyer::default();
        let o = Order { home: Some(HOME), stay: true, busy: true, ..Order::default() };
        let line = |i: i32| Order { to: Some((300 + 9 * i, 200 + 5 * i)), exact: true, down: true, ..o };
        (0..9).for_each(|i| she.go_on(&line(i), 1.0, STEP));
        for i in 9..40 {
            she.go_on(&line(i), 1.0, STEP);
            assert_eq!(she.place, ((300 + 9 * i) as f32, (200 + 5 * i) as f32));
        }
        let still = she.pose;
        assert!(still.press > 0.3 && still.glow > 0.85 && still.lean == 0.0, "{still:?}");
        (40..60).for_each(|i| she.go_on(&line(i), 1.0, STEP));
        assert_eq!(she.pose, still, "the same picture only has to be moved");
        // The next line of a drawing begins somewhere else.
        (0..4).for_each(|i| she.go_on(&Order { to: Some((800, 500 + i)), ..line(0) }, 1.0, STEP));
        assert_eq!(she.place, (800.0, 503.0));
        let write = |i: i32| Order { to: Some((400 + 7 * i, 300)), exact: true, pen: true, ..o };
        (0..30).for_each(|i| she.go_on(&write(i), 1.0, STEP));
        assert_eq!((she.place, she.pose.dot), ((603.0, 300.0), 1.0));
        watch(&mut she, o, 40);
        assert!(she.pose.dot == 0.0 && !she.moves(), "{:?}", she.pose);
        // Nobody has told her that the writing is over, and time has run out.
        watch(&mut she, Order { pen: true, down: true, stay: false, ..o }, 60);
        assert_eq!((she.pose.dot, she.pose.press, she.out), (0.0, 0.0, false));
    }

    #[test]
    fn without_a_seat_she_fades() {
        let mut she = Flyer::default();
        let o = Order { stay: true, ..Order::default() };
        watch(&mut she, Order { to: Some((50, 60)), ..o }, 2);
        assert!(she.place == (50.0, 60.0) && she.pose.seat == 0.0 && she.seen > 0.0 && she.seen < 1.0);
        watch(&mut she, o, 90);
        assert!(!she.moves() && she.pose.glow < 0.02, "nothing moves, and nothing glows without work: {:?}", she.pose);
        watch(&mut she, Order::default(), 18);
        assert!(!she.out && she.seen == 0.0);
        // The capsule has gone away while she was at work.
        watch(&mut she, Order { to: Some((50, 60)), home: Some(HOME), ..o }, 30);
        watch(&mut she, Order::default(), 18);
        assert!(!she.out && she.seen == 0.0 && she.place == (50.0, 60.0));
    }

    #[test]
    fn she_can_take_her_time() {
        let pictures = [Pace::Fast, Pace::Normal, Pace::Calm].map(|pace| {
            let (mut she, o) = (Flyer::default(), Order { home: Some(HOME), stay: true, pace, ..Order::default() });
            she.go_on(&Order { to: Some((100, 100)), ..o }, 1.0, STEP);
            (1..).find(|_| {
                she.go_on(&o, 1.0, STEP);
                she.place == (100.0, 100.0)
            })
            .unwrap()
        });
        assert!(pictures[0] <= 9 && (9..13).contains(&pictures[1]) && (18..26).contains(&pictures[2]), "{pictures:?}");
    }

    #[test]
    fn a_spring_never_swings() {
        for step in [0.004, 0.016, 0.05] {
            let mut s = Spring::default();
            let mut last = 0.0;
            for _ in 0..(1.2 / step) as usize {
                let at = s.go(1.0, 26.0, step);
                assert!(at >= last && at <= 1.0);
                last = at;
            }
            assert_eq!((s.at, s.speed), (1.0, 0.0));
        }
    }

    #[test]
    fn nothing_is_kept_without_a_window() {
        go((1, 2));
        press((3, 4));
        set_pace(Pace::Calm);
        let from = Instant::now();
        reach((3, 4));
        assert!(from.elapsed() < Duration::from_millis(300), "nobody waits for her if she cannot come");
        set_pace(Pace::Normal);
        let w = wish();
        assert!(w.order.to.is_none() && !w.order.clicked && w.last.is_none());
    }
}
