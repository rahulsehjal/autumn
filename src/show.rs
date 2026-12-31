//! Autumn as one sees her: a round seat with her sign, which opens to a capsule
//! when there is something to say, to read or to press, and how all of it moves.
//! This makes one picture after the other, and knows no windows.
use crate::orb::{LIFT, Moment, Pose, State, nod, shake, sign, until_nod};
use crate::paint::Area;
use crate::pill::{self, AROUND, Canvas, HIGH, SEAT, TRAIL};
use crate::theme::Tone;
use crate::voice::Caption;
use crate::words::{CARD_SEAT, Kind, Line, Press, Stage};
use anyhow::Result;

/// Something has gone wrong for so long, and then it is the user's turn again.
const FLASH: f32 = 1.2;
/// So long her last words stay after she has said them.
const LINGER: f32 = 1.3;
/// So long a step and a request stay if nothing new comes, and if nothing can be
/// stopped.
const STEP: f32 = 4.0;
const REQUEST: f32 = 9.0;
/// A sound of this length is probably a voice, so the capsule opens. It closes
/// again if there are no words after `EARLY` seconds, and then it waits longer.
const VOICE: f32 = 0.24;
const EARLY: f32 = 1.8;
const REST: [f32; 5] = [1.0, 4.0, 15.0, 60.0, 240.0];
/// The mouse rests on her seat for so long before the controls open, and they
/// stay for so long after it has gone.
const HOVER: f32 = 0.25;
const LEAVE: f32 = 0.6;
/// Somebody who does not answer for so long is not there.
const ALONE: f32 = 60.0;
/// She does not look as if she hangs while she starts, but not for ever.
const START: f32 = 40.0;

/// What there is to see and to hear at some moment.
pub struct Input<'a> {
    pub state: State,
    /// Where the middle of her seat is while there is nothing to say.
    pub home: (f32, f32),
    /// The part of the screen that can be used: left, top, right and bottom.
    pub work: (f32, f32, f32, f32),
    pub scale: f32,
    pub tone: Tone,
    pub line: &'a Line,
    /// She is speaking.
    pub speaks: bool,
    pub caption: Option<Caption>,
    /// Her words can be read while she says them.
    pub captions: bool,
    /// Her sign is out, because it is the pointer that works.
    pub away: bool,
    /// How loud she or the user is, from 0 to 1.
    pub loud: f32,
    /// The length of a sound that may be the user's voice.
    pub voice: f32,
    /// The mouse is on her, on this button, and presses it.
    pub over: bool,
    pub hover: Option<usize>,
    pub down: bool,
}

impl<'a> Input<'a> {
    /// Nothing but this line, in silence.
    pub fn new(state: State, line: &'a Line, home: (f32, f32), work: (f32, f32, f32, f32), scale: f32) -> Self {
        Self { state, home, work, scale, tone: Tone::Dark, line, speaks: false, caption: None, captions: true, away: false, loud: 0.0, voice: 0.0, over: false, hover: None, down: false }
    }
}

/// Where everything is, in points of the screen.
#[derive(Clone, Debug, Default)]
pub struct Place {
    /// The picture.
    pub corner: (i32, i32),
    pub size: (usize, usize),
    /// The middle of her seat, and that of her sign, which is a little higher.
    pub seat: (f32, f32),
    pub sign: (f32, f32),
    /// The capsule, and the radius of its corners.
    pub sheet: Area,
    pub round: f32,
    pub buttons: Vec<(Area, Press)>,
    /// From 0, when there is only her seat, to 1.
    pub open: f32,
    /// Nothing moves any more, for so many seconds if nothing else happens.
    pub still: bool,
    pub rest: f32,
}

/// Something that moves as if it hung on a spring.
struct Spring {
    at: f32,
    speed: f32,
}

impl Spring {
    fn go(&mut self, to: f32, step: f32, quick: f32, damp: f32) {
        let n = (step / 0.004).ceil().max(1.0);
        for _ in 0..n as usize {
            self.speed += ((to - self.at) * quick * quick - 2.0 * damp * quick * self.speed) * step / n;
            self.at += self.speed * step / n;
        }
        if (to - self.at).abs() < 0.1 && self.speed.abs() < 4.0 {
            (self.at, self.speed) = (to, 0.0);
        }
    }
}

pub struct Show {
    stage: Stage,
    scale: f32,
    tone: Tone,
    pose: Pose,
    state: State,
    /// Seconds since it is so.
    since: f32,
    trail: [f32; TRAIL],
    /// The voice is hers.
    hers: bool,
    time: f32,
    flash: f32,
    line: Line,
    /// Seconds since the line changed, and since she fell silent.
    age: f32,
    after: f32,
    /// It has opened for a voice without words, for so many seconds.
    early: Option<f32>,
    /// How often that was for nothing, and how long it must not happen again.
    vain: usize,
    rest: f32,
    /// It has been quiet since then.
    fresh: bool,
    /// The controls are open. For how long the mouse has been on her, or away
    /// from her, and whether it must leave first.
    controls: bool,
    rests: f32,
    gone: f32,
    spent: bool,
    wide: Spring,
    high: Spring,
    /// How much it opens only to one side.
    lean: f32,
    /// Her sign is at the right end.
    mirrored: bool,
    /// What the last capsule was like, and the empty capsule if there was the
    /// same one twice. Most of the time only the words on it change.
    drawn: Option<((usize, usize), Area, f32, Tone)>,
    empty: Vec<u32>,
}

impl Show {
    pub fn new() -> Result<Self> {
        let closed = || Spring { at: SEAT, speed: 0.0 };
        Ok(Self {
            stage: Stage::new()?, scale: 1.0, tone: Tone::Dark, pose: State::Starting.pose(), state: State::Starting, since: 0.0, trail: [0.0; TRAIL], hers: false, time: 0.0, flash: 0.0,
            line: Line::default(), age: 0.0, after: f32::MAX, early: None, vain: 0, rest: 0.0, fresh: true, controls: false, rests: 0.0, gone: 0.0, spent: false, wide: closed(), high: closed(), lean: 0.0,
            mirrored: false, drawn: None, empty: Vec::new(),
        })
    }

    /// Something has gone wrong just now.
    pub fn fail(&mut self) {
        self.flash = FLASH;
    }

    /// The capsule opens for a voice, or would if there was one.
    pub fn state(&self) -> State {
        self.state
    }

    /// So many seconds have passed in which nothing moved, and no picture was made.
    pub fn pass(&mut self, seconds: f32) {
        for t in [&mut self.age, &mut self.since, &mut self.after] {
            *t += seconds;
        }
        self.rest = (self.rest - seconds).max(0.0);
    }

    /// Whether the controls should be open, because the mouse rests on her seat.
    fn hovered(&mut self, i: &Input, step: f32) -> bool {
        if i.over {
            (self.rests, self.gone) = (self.rests + step, 0.0);
        } else {
            (self.rests, self.gone, self.spent) = (0.0, self.gone + step, false);
        }
        let free = i.line.strip.is_some() && matches!(i.line.kind, Kind::Nothing | Kind::Said) && i.caption.is_none() && self.early.is_none();
        // Somebody who has clicked, or has just read something, does not want them.
        self.spent |= i.over && (!free || (!self.controls && self.wide.at > SEAT + 1.0));
        self.controls = free && if self.controls { self.gone < LEAVE } else { self.rests > HOVER && !self.spent };
        self.controls
    }

    /// Put the right things into the capsule. False if it should be closed.
    fn fill(&mut self, i: &Input, step: f32) -> Result<bool> {
        self.age += step;
        if self.line != *i.line {
            if (self.line.kind, &self.line.title, &self.line.text) != (i.line.kind, &i.line.title, &i.line.text) {
                self.age = 0.0;
            }
            self.line = i.line.clone();
        }
        let controls = self.hovered(i, step);
        let line = &self.line;
        // Words are on their way, or have come.
        let first = match line.kind {
            Kind::Heard => !line.text.is_empty(),
            Kind::Typing | Kind::Approval | Kind::Card | Kind::Question | Kind::Strip => true,
            _ => false,
        };
        self.rest = (self.rest - step).max(0.0);
        if let Some(c) = i.caption.as_ref().filter(|_| !first) {
            (self.after, self.early) = (0.0, None);
            if i.captions {
                self.stage.say(c, line.stop)?;
                return Ok(true);
            }
            // What is there to be read stays while she speaks.
            if matches!(line.kind, Kind::Nothing | Kind::Said | Kind::Ear | Kind::Heard) {
                self.stage.hum(line.stop)?;
                return Ok(true);
            }
        }
        self.after += step;
        let stays = match line.kind {
            Kind::Nothing | Kind::Said => false,
            Kind::Step => line.stop || self.age < STEP,
            Kind::Request => line.stop || self.age < REQUEST,
            _ => true,
        };
        if stays {
            self.early = None;
            if line.kind == Kind::Heard {
                self.vain = 0;
            }
            let empty = line.text.is_empty() && line.title.is_empty() && line.links.is_empty() && !matches!(line.kind, Kind::Typing | Kind::Strip);
            if empty { self.stage.hum(line.stop)? } else { self.stage.show(line)? }
            return Ok(true);
        }
        if controls {
            self.stage.show(&Line { strip: line.strip, ..Line::new(Kind::Strip, "") })?;
            return Ok(true);
        }
        if self.stage.saying().is_some() && self.after < LINGER {
            self.stage.said();
            return Ok(true);
        }
        // Somebody begins to speak. The first word takes a moment longer.
        self.fresh |= i.voice == 0.0;
        let begins = i.voice > VOICE && self.state == State::Listening && self.rest == 0.0 && self.fresh;
        self.early = match self.early {
            None => begins.then_some(0.0),
            Some(t) if t > EARLY || (i.voice == 0.0 && t > 0.8) => {
                self.rest = REST[self.vain.min(REST.len() - 1)];
                self.vain += 1;
                self.fresh = false;
                None
            }
            Some(t) => Some(t + step),
        };
        if self.early.is_some() { self.stage.hum(false)? } else { self.stage.clear() }
        Ok(self.early.is_some())
    }

    /// Go on by so many seconds.
    pub fn go_on(&mut self, i: &Input, step: f32) -> Result<Place> {
        let s = i.scale;
        (self.scale, self.tone) = (s, i.tone);
        if self.wide.at <= SEAT {
            self.mirrored = i.home.0 > i.work.0 + (i.work.2 - i.work.0) * 0.72;
        }
        self.stage.fit(s, i.work.2 - i.work.0, i.tone, self.mirrored);
        let part = |time: f32| 1.0 - (-step / time).exp();
        let state = match i.state {
            State::Asking => State::Asking,
            _ if i.speaks => State::Speaking,
            // That was a moment ago, and now it is the user's turn again.
            State::Failed if self.flash == 0.0 => State::Listening,
            state => state,
        };
        if state != self.state {
            (self.state, self.since) = (state, 0.0);
        }
        self.since += step;
        self.hers = i.speaks;
        // Up quickly and down slowly: every syllable shows, and nothing flickers.
        let now = self.trail[0] + (i.loud - self.trail[0]) * part(if i.loud > self.trail[0] { 0.035 } else { 0.16 });
        self.trail.copy_within(0..TRAIL - 1, 1);
        self.trail[0] = if now < 0.004 { 0.0 } else { now };
        let open = self.fill(i, step)?;
        // All movements repeat after this span, so nothing gets coarse, even after
        // weeks.
        self.time = (self.time + step) % 230.0;
        self.flash = (self.flash - step).max(0.0);

        let mut pose = if i.away { Pose::OUT } else { state.pose() };
        if state == State::Starting {
            // Nobody knows how long it takes, but it goes on.
            pose.level = 0.9 * (1.0 - (-self.since / 2.2).exp());
        }
        // She is out as soon as she is, and home as soon as she is.
        let turns = self.pose.toward(pose, part(if i.away || self.pose.line == Pose::OUT.line { 0.03 } else { 0.08 }));
        self.stage.keep_low(i.home.1 < i.work.1 + 70.0 * s);
        let moves = self.stage.go_on(step, i.hover, i.down);

        // Whole points, or its straight edges would be soft.
        let whole = |v: f32| (v * s).round() / s;
        let size = self.stage.size();
        let to = if open { (whole(size.0 / 2.0) * 2.0, whole(size.1)) } else { (SEAT, SEAT) };
        // Like a weight on a soft spring that swings over by 1 %, and not at all
        // when it closes.
        let (quick, damp) = if open { (19.6, 0.83) } else { (21.0, 1.0) };
        self.wide.go(to.0, step, quick, damp);
        self.high.go(to.1, step, quick, damp);
        // The mouse stays on her seat while the controls open.
        let lean = f32::from(self.controls);
        self.lean = if (lean - self.lean).abs() < 0.01 || self.wide.at <= SEAT { lean } else { self.lean + (lean - self.lean) * part(0.06) };

        let mut place = self.place(i);
        let rests = |a: &Spring, to: f32| a.at == to && a.speed == 0.0;
        let settled = rests(&self.wide, to.0) && rests(&self.high, to.1) && self.lean == lean;
        let hears = (self.pose.voice > 0.0 || self.stage.has_voice()) && (self.trail.iter().any(|t| *t > 0.02) || i.loud > 0.02);
        let waits = i.caption.is_some() || self.early.is_some() || self.stage.saying().is_some() || (self.controls && !i.over) || (i.over && self.rests <= HOVER) || self.flash > 0.0;
        let asks = state == State::Asking && self.since < ALONE;
        let busy = self.pose.dot > 0.0 || (state == State::Starting && self.since < START) || (asks && nod(self.since) > 0.0);
        place.still = settled && !moves && !turns && !hears && !waits && !busy;
        place.rest = match self.line.kind {
            Kind::Step if !self.line.stop => (STEP - self.age).max(0.0),
            Kind::Request if !self.line.stop => (REQUEST - self.age).max(0.0),
            _ => f32::MAX,
        };
        if asks {
            place.rest = place.rest.min(until_nod(self.since));
        }
        Ok(place)
    }

    fn place(&self, i: &Input) -> Place {
        let s = i.scale;
        let (w, h) = (self.wide.at.max(SEAT) * s, self.high.at.max(SEAT) * s);
        // Her seat is in the round end of a single line, and a little further
        // inside in a card.
        let half = h.min(HIGH * s) / 2.0;
        let t = ((h / s - HIGH) / 30.0).clamp(0.0, 1.0);
        let seat = half + (CARD_SEAT * s - half) * t * t * (3.0 - 2.0 * t);
        let grown = w / s - SEAT;
        // It opens to both sides, as far as there is room.
        let edge = 8.0 * s * (grown / 60.0).min(1.0);
        let both = i.home.0 - w / 2.0;
        let one = if self.mirrored { i.home.0 + half - w } else { i.home.0 - half };
        let moved = (both + (one - both) * self.lean) + shake(FLASH - self.flash) * s;
        let left = moved.min(i.work.2 - edge - w).max(i.work.0 + edge);
        let up = i.home.1 > (i.work.1 + i.work.3) / 2.0;
        let top = if up { i.home.1 + half - h } else { i.home.1 - half };
        // Only something very long needs the other half of the screen, too.
        let edge = 8.0 * s * t;
        let top = top.min(i.work.3 - edge - h).max(i.work.1 + edge);
        let seat = (if self.mirrored { left + w - seat } else { left + seat }, top + seat);
        let open = (grown / 40.0).min(1.0);
        let around = AROUND * s;
        let corner = ((left - around).floor(), (top - around).floor());
        let size = (((w + 2.0 * around).ceil() + 1.0) as usize, ((h + 2.0 * around).ceil() + 1.0) as usize);
        let sheet = (left, top, w, h);
        Place {
            corner: (corner.0 as i32, corner.1 as i32), size, seat, sign: (seat.0, seat.1 - LIFT * s), sheet, round: pill::round(h / s) * s, buttons: self.stage.buttons(sheet), open: open * open * (3.0 - 2.0 * open),
            still: false, rest: f32::MAX,
        }
    }

    /// Paint it. There are `stride` points in a line of `out`.
    pub fn paint(&mut self, out: &mut [u32], stride: usize, p: &Place) {
        let (x, y) = (p.corner.0 as f32, p.corner.1 as f32);
        let mut c = Canvas { out, stride, size: p.size, scale: self.scale };
        let sheet = (p.sheet.0 - x, p.sheet.1 - y, p.sheet.2, p.sheet.3);
        let new = Some((p.size, sheet, self.scale, self.tone));
        let same = self.drawn == new;
        if same && !self.empty.is_empty() {
            for (to, from) in c.out.chunks_mut(stride).zip(self.empty.chunks(p.size.0)) {
                to[..p.size.0].copy_from_slice(from);
            }
        } else {
            c.sheet(sheet, self.tone);
            self.drawn = new;
            self.empty.clear();
            if same {
                self.empty.extend(c.out.chunks(stride).take(p.size.1).flat_map(|row| &row[..p.size.0]));
            }
        }
        if p.open > 0.0 {
            self.stage.draw(&mut c, sheet, p.open, &self.trail, self.hers);
        }
        let asks = self.state == State::Asking && self.since < ALONE;
        let moment = Moment { time: self.time, loud: self.trail[0], nod: if asks { nod(self.since) } else { 0.0 } };
        sign(&mut c, (p.sign.0 - x, p.sign.1 - y), &self.pose, &moment, self.tone);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::words::{Strip, Tool};

    const WORK: (f32, f32, f32, f32) = (-1920.0, 0.0, 0.0, 1032.0);

    fn input<'a>(line: &'a Line, home: (f32, f32), scale: f32) -> Input<'a> {
        Input::new(State::Listening, line, home, WORK, scale)
    }

    /// The place after some seconds.
    fn wait(show: &mut Show, i: &Input, seconds: f32) -> Place {
        let mut p = Place::default();
        for _ in 0..(seconds / 0.016) as usize {
            p = show.go_on(i, 0.016).unwrap();
            let s = p.sheet;
            assert!(s.0 >= WORK.0 && s.0 + s.2 <= WORK.2 && s.1 >= WORK.1 && s.1 + s.3 <= WORK.3, "{p:?}");
            assert!(p.sign.0 > s.0 && p.sign.0 < s.0 + s.2 && p.sign.1 > s.1 && p.sign.1 < s.1 + s.3, "{p:?}");
        }
        p
    }

    #[test]
    fn it_opens_and_closes_wherever_it_is() {
        let (nothing, heard) = (Line::default(), Line::new(Kind::Heard, "Open Paint and draw a little house for me"));
        let card = Line::new(Kind::Card, "First line\nSecond line\nThird line\nFourth line");
        for scale in [1.0, 1.75] {
            let room = f32::ceil(26.0 * scale);
            for x in [WORK.0 + room, -1500.0, -960.0, -300.0, -room] {
                for y in [room, 400.0, WORK.3 - room] {
                    let mut show = Show::new().unwrap();
                    let i = |line| input(line, (x, y), scale);
                    let closed = wait(&mut show, &i(&nothing), 0.2);
                    assert!((closed.seat.0 - x).abs() < 0.01 && closed.seat.1 == y && closed.open == 0.0 && closed.sheet.2 == SEAT * scale);
                    let open = wait(&mut show, &i(&heard), 1.0);
                    assert!(open.open == 1.0 && open.sheet.2 > 300.0 * scale && (open.sheet.3 - HIGH * scale).abs() < 0.01 && open.seat.1 == y);
                    let sharp = |v: f32| (v - v.round()).abs() < 0.01;
                    assert!(sharp(open.sheet.0) && sharp(open.sheet.1) && sharp(open.sheet.2) && sharp(open.sheet.3), "its edges are sharp: {open:?}");
                    let high = wait(&mut show, &i(&card), 1.0);
                    assert!(high.sheet.3 > 100.0 * scale);
                    let wide = high.size.0 + 3;
                    let pictures = [0; 3].map(|_| {
                        let mut out = vec![9; wide * high.size.1];
                        show.paint(&mut out, wide, &high);
                        out
                    });
                    assert!((0..high.size.0).all(|x| pictures[0][x] >> 24 < 4) && pictures[0][high.size.0] == 9);
                    assert!(pictures[1] == pictures[0] && pictures[2] == pictures[0], "it remembers the empty capsule as it was");
                    let closed = wait(&mut show, &i(&nothing), 1.5);
                    assert!((closed.seat.0 - x).abs() < 0.01 && closed.open == 0.0, "{closed:?}");
                }
            }
        }
    }

    #[test]
    fn something_long_stays_on_the_screen() {
        let long = Line::new(Kind::Approval, "Delete the file with a long name and all others in it. ".repeat(16));
        for y in [40.0, 400.0, 500.0, 530.0, 700.0, 990.0] {
            let mut show = Show::new().unwrap();
            let p = wait(&mut show, &input(&long, (-960.0, y), 1.75), 1.5);
            assert!(p.sheet.3 > 600.0 && p.buttons.len() == 2 && p.buttons.iter().all(|(b, _)| b.1 > WORK.1 && b.1 + b.3 < WORK.3), "{y}: {p:?}");
            let p = wait(&mut show, &input(&Line::default(), (-960.0, y), 1.75), 1.5);
            assert!(p.seat == (-960.0, y) && p.open == 0.0, "it comes back to its place: {p:?}");
        }
    }

    #[test]
    fn it_swings_over_by_very_little() {
        let line = Line::new(Kind::Note, "Nine degrees and rain in the afternoon.");
        let mut show = Show::new().unwrap();
        let (mut most, mut half) = (0f32, None);
        let end = wait(&mut Show::new().unwrap(), &input(&line, (-960.0, 980.0), 1.0), 3.0).sheet.2;
        for n in 0..200 {
            let p = show.go_on(&input(&line, (-960.0, 980.0), 1.0), 0.008).unwrap();
            most = most.max(p.sheet.2);
            half = half.or((p.sheet.2 > end / 2.0).then_some(n as f32 * 0.008));
        }
        assert!(most > end && (most - end) < 0.03 * end, "{most} {end}");
        assert!(half.is_some_and(|t| t < 0.15), "it answers at once: {half:?}");
    }

    #[test]
    fn everything_ends_some_time() {
        let home = (-960.0, 980.0);
        let mut show = Show::new().unwrap();
        let nothing = Line::default();
        assert!(wait(&mut show, &input(&nothing, home, 1.0), 3.0).still, "nothing moves in silence");
        // A card stays, but does not move.
        let card = Line::new(Kind::Card, "Milk\nBread");
        let p = wait(&mut show, &input(&card, home, 1.0), 4.0);
        assert!(p.still && p.open == 1.0);
        // A step goes away even if she goes on working.
        let step = Line::new(Kind::Step, "Opening Paint");
        let busy = |line| Input { state: State::Working, ..input(line, home, 1.0) };
        assert!(wait(&mut show, &busy(&step), 2.0).open == 1.0);
        let p = wait(&mut show, &busy(&step), 4.0);
        assert!(p.open == 0.0 && !p.still, "she is still busy");
        // But not while there is something to stop. Then her sign may be out.
        let task = Line::new(Kind::Step, "Opening Paint").titled("Draw a house").stoppable();
        assert!(!wait(&mut show, &busy(&task), 12.0).still);
        let p = wait(&mut show, &Input { away: true, ..busy(&task) }, 1.0);
        assert!(p.open == 1.0 && p.still && p.buttons.len() == 1 && show.pose == Pose::OUT, "she is somewhere else");
        // A nod now and then needs no picture in between.
        let question = Line::new(Kind::Question, "Which colour?");
        let asks = Input { state: State::Asking, ..input(&question, home, 1.0) };
        let p = wait(&mut show, &asks, 2.0);
        assert!(p.still && p.rest > 1.0 && p.rest < 4.0, "{}", p.rest);
        show.pass(p.rest + 0.1);
        assert!(!wait(&mut show, &asks, 0.1).still);
    }

    #[test]
    fn it_opens_for_a_voice_but_not_for_every_noise() {
        let home = (-960.0, 980.0);
        let nothing = Line::default();
        let sound = |voice| Input { voice, loud: 0.5, ..input(&nothing, home, 1.0) };
        let mut show = Show::new().unwrap();
        wait(&mut show, &sound(0.0), 0.5);
        assert!(wait(&mut show, &sound(0.1), 0.5).open == 0.0, "a knock is no voice");
        assert!(wait(&mut show, &sound(0.4), 0.5).open == 1.0);
        assert!(wait(&mut show, &sound(0.4), 2.5).open < 1.0, "there are no words");
        // Every time it takes longer until that can happen again.
        let mut opened = 0;
        for _ in 0..30 {
            wait(&mut show, &sound(0.0), 0.5);
            for _ in 0..90 {
                let before = show.early.is_some();
                show.go_on(&sound(0.4), 0.016).unwrap();
                opened += usize::from(!before && show.early.is_some());
            }
        }
        assert!((2..=4).contains(&opened), "{opened}");
        // While she needs her name, a voice is probably not meant for her.
        let mut show = Show::new().unwrap();
        let p = wait(&mut show, &Input { state: State::Resting, ..sound(0.4) }, 2.0);
        assert!(p.open == 0.0 && p.still, "and she does not move for it");
    }

    #[test]
    fn her_words_go_with_her_voice() {
        let home = (-960.0, 980.0);
        let said = Line::new(Kind::Said, "I opened Paint.");
        let speaks = |at| Input { speaks: true, loud: 0.4, caption: Some(Caption { id: 3, text: "I opened Paint.".into(), said: at }), ..input(&said, home, 1.0) };
        let mut show = Show::new().unwrap();
        assert!(wait(&mut show, &speaks(4.0), 1.0).open == 1.0 && show.state() == State::Speaking);
        assert!(wait(&mut show, &input(&said, home, 1.0), 1.0).open == 1.0, "one can finish reading");
        assert!(wait(&mut show, &input(&said, home, 1.0), 1.5).open == 0.0);
        // The words of the user come first.
        let heard = Line::new(Kind::Heard, "No, make it red");
        wait(&mut show, &Input { line: &heard, ..speaks(4.0) }, 0.5);
        assert_eq!(show.stage.saying(), None);
    }

    #[test]
    fn without_captions_there_is_only_a_voice() {
        let home = (-960.0, 980.0);
        fn speaks(line: &Line) -> Input<'_> {
            Input { speaks: true, loud: 0.4, caption: Some(Caption { id: 4, text: "Which one do you mean?".into(), said: 5.0 }), captions: false, ..input(line, (-960.0, 980.0), 1.0) }
        }
        let mut show = Show::new().unwrap();
        let said = Line::new(Kind::Said, "Which one do you mean?");
        assert!(wait(&mut show, &speaks(&said), 0.5).open == 1.0 && show.stage.has_voice() && show.stage.saying().is_none());
        assert!(wait(&mut show, &input(&said, home, 1.0), 0.6).open == 0.0, "nothing is left to be read");
        // What has to be read is there in any case.
        for line in [Line::new(Kind::Question, "Which one do you mean?"), Line::new(Kind::Note, "From").with(vec!["bbc.com".into()]), Line::new(Kind::Step, "Opening Paint").stoppable()] {
            let p = wait(&mut show, &speaks(&line), 0.5);
            assert!(p.open == 1.0 && show.stage.saying().is_none() && p.sheet.2 > 120.0, "{line:?}");
        }
    }

    #[test]
    fn the_controls_open_for_a_mouse_that_rests() {
        let home = (-960.0, 980.0);
        let line = Line { strip: Some(Strip { mic: true, voice: true, letters: false }), ..Line::default() };
        let mouse = |over, line| Input { over, ..input(line, home, 1.0) };
        let mut show = Show::new().unwrap();
        wait(&mut show, &mouse(false, &line), 0.3);
        assert!(wait(&mut show, &mouse(true, &line), 0.2).open == 0.0, "it may only pass by");
        let p = wait(&mut show, &mouse(true, &line), 1.0);
        assert!(p.open == 1.0 && p.still && p.buttons.iter().map(|b| b.1).eq(Tool::ALL.map(Press::Tool)));
        // A mouse that rests on one of them wants to know what it is.
        let points = |show: &mut Show, on: Option<usize>, s: f32| {
            let p = wait(show, &Input { hover: on, ..mouse(true, &line) }, s);
            let mut out = vec![0; p.size.0 * p.size.1];
            show.paint(&mut out, p.size.0, &p);
            // Everything above the capsule that is not shadow.
            let rows = (p.sheet.1 as i32 - p.corner.1) as usize - 6;
            (out[..rows * p.size.0].iter().filter(|c| (**c >> 16 & 255) > 90).count(), p.still)
        };
        assert_eq!(points(&mut show, Some(1), 0.2), (0, false), "it may only pass by");
        let (some, still) = points(&mut show, Some(1), 0.8);
        assert!(some > 60 && still, "{some}");
        assert!(points(&mut show, Some(3), 0.2).0 > 60, "the next one comes at once");
        assert_eq!(points(&mut show, None, 0.5), (0, true));
        assert!((p.seat.0 - home.0).abs() < 3.0, "her seat stays below the mouse: {:?}", p.seat);
        assert!(wait(&mut show, &mouse(false, &line), 0.5).open == 1.0, "it may come back");
        assert!(wait(&mut show, &mouse(false, &line), 1.0).open == 0.0);
        // Whoever clicks wants to speak, and not to change anything.
        let ear = Line { kind: Kind::Ear, ..line.clone() };
        wait(&mut show, &mouse(true, &line), 0.1);
        wait(&mut show, &mouse(true, &ear), 0.5);
        assert!(wait(&mut show, &mouse(true, &line), 2.0).open == 0.0);
        wait(&mut show, &mouse(false, &line), 0.1);
        assert!(wait(&mut show, &mouse(true, &line), 1.0).open == 1.0);
        // They are only there if they may be.
        let none = Line::default();
        assert!(wait(&mut show, &mouse(true, &none), 1.0).open == 0.0);
    }
}
