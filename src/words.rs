//! What is in the capsule besides her sign: words, a voice, and what can be
//! pressed. How much room all of it needs, and how one thing makes way for the
//! next.
use crate::glyph::Glyph;
use crate::paint::{Area, Brush, Painter, Picture, Style, Text};
use crate::pill::{BAR, Canvas, Front, HIGH, SEAT, TRAIL, Words};
use crate::theme::{BUTTON, FIRST, HOVER, SECOND, THIRD, Tone};
use crate::voice::Caption;
use anyhow::Result;
use std::ops::Range;

/// What the capsule says, and how.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Kind {
    /// There is nothing to say. It opens only for a voice.
    #[default]
    Nothing,
    /// It is open for the user, who has not said anything yet.
    Ear,
    /// What the user is saying.
    Heard,
    /// What they have asked for, while she thinks about it.
    Request,
    /// What she is doing.
    Step,
    /// What she is saying. It goes when her voice does.
    Said,
    /// Something to read, unless she is saying something.
    Note,
    /// Something to read, whatever she is saying.
    Card,
    /// It waits for an answer.
    Question,
    Typing,
    /// It waits for a click.
    Approval,
    /// The controls of `Line::strip`. They also open by themselves when the mouse
    /// rests on her seat.
    Strip,
}

/// Which of the quiet controls are on.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Strip {
    pub mic: bool,
    pub voice: bool,
    pub letters: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    Mic,
    Voice,
    Letters,
    Settings,
}

impl Tool {
    pub const ALL: [Self; 4] = [Self::Mic, Self::Voice, Self::Letters, Self::Settings];

    /// What it is, for somebody whose mouse rests on it.
    fn label(self, on: Strip) -> &'static str {
        match (self, self.is_on(on)) {
            (Self::Mic, true) => "Microphone on",
            (Self::Mic, false) => "Microphone off",
            (Self::Voice, true) => "Voice on",
            (Self::Voice, false) => "Voice off",
            (Self::Letters, true) => "Text on",
            (Self::Letters, false) => "Text off",
            (Self::Settings, _) => "Settings",
        }
    }

    fn is_on(self, on: Strip) -> bool {
        match self {
            Self::Mic => on.mic,
            Self::Voice => on.voice,
            Self::Letters => on.letters,
            Self::Settings => false,
        }
    }
}

impl Strip {
    /// What is on after this one has been pressed. She always answers in some way:
    /// if the last of voice and letters is turned off, the other one is on.
    pub fn press(self, t: Tool) -> Self {
        match t {
            Tool::Mic => Self { mic: !self.mic, ..self },
            Tool::Voice => Self { voice: !self.voice, letters: self.letters || self.voice, ..self },
            Tool::Letters => Self { letters: !self.letters, voice: self.voice || self.letters, ..self },
            Tool::Settings => self,
        }
    }
}

/// Something in the capsule that can be pressed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Press {
    /// The first link, the second, and so on. "Allow" is 0, and "Don't" is 1.
    Button(usize),
    /// What is at the far end. It stops what she does, or closes what there is
    /// to read.
    Stop,
    /// It sends what has been typed.
    Enter,
    Tool(Tool),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Line {
    pub kind: Kind,
    /// A few words for the whole task, such as "Draw a house". They stand before
    /// the text, or above it if that is long.
    pub title: String,
    pub text: String,
    /// What is selected while the user types, counted in UTF-16. Typing goes on
    /// at its end.
    pub caret: (usize, usize),
    /// The names of things to click on, such as the pages an answer is from.
    pub links: Vec<String>,
    /// There is something to stop or to close, so there is a button for it.
    pub stop: bool,
    /// The controls that open when the mouse rests on her seat, if they may.
    pub strip: Option<Strip>,
}

impl Default for Line {
    fn default() -> Self {
        Self::NOTHING
    }
}

impl Line {
    pub const NOTHING: Self = Self { kind: Kind::Nothing, title: String::new(), text: String::new(), caret: (0, 0), links: Vec::new(), stop: false, strip: None };

    pub fn new(kind: Kind, text: impl Into<String>) -> Self {
        Self { kind, text: text.into(), ..Self::NOTHING }
    }

    pub fn with(self, links: Vec<String>) -> Self {
        Self { links, ..self }
    }

    pub fn titled(self, title: impl Into<String>) -> Self {
        Self { title: title.into(), ..self }
    }

    /// With the button at the far end.
    pub fn stoppable(self) -> Self {
        Self { stop: true, ..self }
    }
}

/// Letters that are read, and those that say something beside that, at a scaling
/// of 100 %, as everything here.
const SIZE: f32 = 15.0;
const SMALL: f32 = 13.0;
/// How high a line of them is.
const ROW: f32 = 21.0;
/// Where words begin, seen from the end with her sign, and the room after them:
/// in a single line, and in a card. There, the middle of the first line is as far
/// from the top as her sign is from the side.
const BEGIN: (f32, f32) = (46.0, 54.0);
const END: (f32, f32) = (20.0, 20.0);
pub const CARD_SEAT: f32 = 30.0;
const TOP: f32 = CARD_SEAT - ROW / 2.0;
const BOTTOM: f32 = 19.5;
/// The widest single line, and the widest text of several lines.
const LINE: f32 = 560.0;
const CARD: f32 = 440.0;
/// Between a title and what comes after it.
const GAP: f32 = 9.0;
/// Even a short word gets so much room, and what is typed gets more.
const LEAST: f32 = 40.0;
/// The label of a button: its height, the room on its sides, and how far it is
/// from the capsule. It comes after so many seconds.
const TAG: (f32, f32, f32) = (24.0, 11.0, 7.0);
const LATE: f32 = 0.45;
const FIELD: f32 = 300.0;
/// The round button at the far end.
const ROUND: f32 = 28.0;
/// How high the buttons of a question are, how far from the edge, and how much
/// there is between two of them. Their corners have the same middle as those of
/// the card.
const ANSWER: (f32, f32, f32) = (34.0, 12.0, 8.0);
/// The same for the names of pages, and how much room there is inside.
const LINK: (f32, f32, f32) = (28.0, 13.0, 6.0);
/// How large a control is, and from one to the next.
const TOOL: (f32, f32) = (36.0, 40.0);
/// The bars of a voice when there is nothing else, and beside words.
const MANY: f32 = 24.0;
const FEW: f32 = 5.0;
/// Seconds for words to come and to go.
const COME: f32 = 0.12;
const GO: f32 = 0.09;
/// Where nobody reads aloud, letters come so quickly, in points for a second. The
/// longest text takes no more than so many seconds.
const READING: f32 = 420.0;
const LONGEST: f32 = 2.4;
/// Seconds for the light that runs over a title, and until it comes again.
const LIGHT: (f32, f32) = (1.25, 1.75);
/// The caret goes and comes in this time, and after so many times it stays.
const BLINK: (f32, f32) = (1.1, 9.0);

/// Some words that have been painted.
struct Page {
    text: String,
    style: Style,
    kind: Kind,
    /// For her own words: the number of the text, and of the part of it.
    part: Option<(u64, usize)>,
    layout: Text,
    picture: Picture,
    /// Where its corner is, seen from the corner of the capsule.
    at: (f32, f32),
    /// How far it still is from there.
    shift: (f32, f32),
    wide: f32,
    /// How wide each of its lines is.
    rows: Vec<f32>,
    /// How strong it is, now and in a moment. The same for how much does not fit
    /// on its left side.
    strong: (f32, f32),
    scroll: (f32, f32),
    /// How far the words have come, now and in a moment, how fast if they do not
    /// just glide, and how much is seen of the others.
    front: Option<(f32, f32)>,
    pace: Option<f32>,
    rest: f32,
    /// What is new from here on, and how much of it is seen yet.
    new: Option<(f32, f32)>,
    seen: f32,
    /// It moves a little while it comes and goes.
    drift: f32,
}

impl Page {
    /// Take over what these words were doing before they changed a little.
    fn follow(&mut self, old: Page) {
        (self.seen, self.strong.0, self.drift, self.scroll.0) = (old.seen, old.strong.0, old.drift, old.scroll.0);
        self.shift = (old.at.0 + old.shift.0 - self.at.0, old.at.1 + old.shift.1 - self.at.1);
        if old.text == self.text {
            // They need not come once more.
            (self.new, self.front) = (old.new, self.front.map(|f| (old.front.map_or(f.1, |o| o.0.min(f.1)), f.1)));
        } else if let Some(front) = &mut self.front {
            front.0 = old.front.map_or(old.wide, |f| f.0).min(front.1);
        }
    }
}

/// A place for words, and those that were there a moment ago.
#[derive(Default)]
struct Slot {
    now: Option<Page>,
    old: Vec<Page>,
}

impl Slot {
    /// `goes_on`: the new words are the old ones with a little more.
    fn put(&mut self, new: Option<Page>, goes_on: impl FnOnce(&Page, &Page) -> bool) {
        let now = self.now.take();
        self.now = new;
        match (now, &mut self.now) {
            (Some(old), Some(new)) if goes_on(&old, new) => new.follow(old),
            (old, _) => self.old.extend(old),
        }
        if self.old.len() > 2 {
            self.old.remove(0);
        }
    }

    fn pages(&self) -> impl Iterator<Item = &Page> {
        self.old.iter().chain(&self.now)
    }
}

/// Something round to press.
struct Knob {
    press: Press,
    /// Seen from the upper corner on this side.
    area: Area,
    right: bool,
    /// What is on it.
    face: Picture,
    /// How strong its ground is, now and in a moment.
    fill: (f32, f32),
    seen: f32,
    /// How much the mouse is on it, and presses it.
    over: f32,
    down: f32,
}

/// A few words beside the capsule, about the button below the mouse.
struct Tag {
    text: &'static str,
    face: Picture,
    wide: f32,
    high: f32,
    /// The middle of the button, seen from the left end of the capsule.
    x: f32,
}

/// What belongs into the capsule.
#[derive(Default)]
struct Plan {
    head: Option<Page>,
    body: Option<Page>,
    knobs: Vec<Knob>,
    bars: f32,
    size: (f32, f32),
    /// The room that words leave free at both ends.
    ends: (f32, f32),
}

pub struct Stage {
    painter: Painter,
    tone: Tone,
    scale: f32,
    /// The widest line that fits on the screen.
    room: f32,
    /// Her sign is at the right end.
    mirrored: bool,
    line: Option<Line>,
    head: Slot,
    body: Slot,
    knobs: Vec<Knob>,
    gone: Vec<Knob>,
    /// How many bars there are, now and in a moment.
    bars: (f32, f32),
    size: (f32, f32),
    ends: (f32, f32),
    /// What she is saying: its number, all of it, and the parts that fit, with
    /// the width of the widest.
    speech: Option<(u64, String, Vec<Range<usize>>, f32)>,
    blink: f32,
    light: f32,
    /// The words about a button, how much is seen of them, and how long the mouse
    /// has been on it.
    tag: Option<Tag>,
    told: f32,
    rests: f32,
    /// There is no room above the capsule.
    low: bool,
}

impl Stage {
    pub fn new() -> Result<Self> {
        Ok(Self {
            painter: Painter::new()?, tone: Tone::Dark, scale: 0.0, room: LINE, mirrored: false, line: None, head: Slot::default(), body: Slot::default(), knobs: Vec::new(), gone: Vec::new(),
            bars: (0.0, 0.0), size: (SEAT, SEAT), ends: (BEGIN.0, END.0), speech: None, blink: 0.0, light: 0.0, tag: None, told: 0.0, rests: 0.0, low: false,
        })
    }

    /// `wide`: the width of the screen in points.
    pub fn fit(&mut self, scale: f32, wide: f32, tone: Tone, mirrored: bool) {
        let room = (wide / scale - BEGIN.0 - END.0 - 40.0).clamp(120.0, LINE);
        if (scale, room, tone, mirrored) != (self.scale, self.room, self.tone, self.mirrored) {
            (self.scale, self.room, self.tone, self.mirrored) = (scale, room, tone, mirrored);
            (self.line, self.speech, self.bars.0) = (None, None, self.bars.1);
            (self.head, self.body) = (Slot::default(), Slot::default());
            self.knobs.clear();
            self.gone.clear();
            self.tag = None;
        }
    }

    /// Words about a button go below the capsule if it is at the top of the screen.
    pub fn keep_low(&mut self, low: bool) {
        self.low = low;
    }

    /// Say what the button below the mouse is for, once it has rested there.
    fn tell(&mut self, step: f32, hover: Option<usize>) -> bool {
        let on = self.line.as_ref().and_then(|l| l.strip).unwrap_or_default();
        let below = hover.and_then(|i| self.knobs.get(i)).and_then(|k| if let Press::Tool(t) = k.press { Some((t.label(on), k.area.0 + k.area.2 / 2.0, k.right)) } else { None });
        self.rests = if below.is_some() { self.rests + step } else { 0.0 };
        // Whoever reads one of them reads the next one at once.
        let wanted = below.filter(|_| self.rests > LATE || self.told > 0.0);
        if let Some((text, x, right)) = wanted
            && self.tag.as_ref().is_none_or(|t| t.text != text)
        {
            let style = Style::line(12.5);
            self.tag = self.painter.text(text, style).and_then(|layout| {
                let s = self.scale;
                let face = self.painter.picture(((layout.wide + 3.0) * s).ceil() as usize, (layout.high * s).ceil() as usize + 1, s, |b| b.text(&layout, 0.0, 0.0, self.tone.ink(FIRST)))?;
                Ok(Tag { text, face, wide: layout.wide, high: layout.high, x: if right { self.size.0 - x } else { x } })
            }).ok();
        }
        let to = f32::from(wanted.is_some());
        let was = self.told;
        self.told = if to > was { (was + step / COME).min(1.0) } else { (was - step / COME).max(to) };
        if self.told == 0.0 {
            self.tag = None;
        }
        self.told != was || (below.is_some() && self.rests <= LATE)
    }

    /// The label of a button, beside the capsule.
    fn tag(&self, c: &mut Canvas, sheet: Area, open: f32) {
        let Some(t) = &self.tag else { return };
        let (s, seen) = (self.scale, self.told * open);
        let (w, h) = (((t.wide + 2.0 * TAG.1) * s).round(), (TAG.0 * s).round());
        let x = (sheet.0 + t.x * s - w / 2.0).clamp(2.0 * s, (c.size.0 as f32 - w - 2.0 * s).max(2.0 * s)).round();
        let y = if self.low { sheet.1 + sheet.3 + TAG.2 * s } else { sheet.1 - TAG.2 * s - h }.round();
        let [r, g, b] = self.tone.writing();
        c.fill((x - 1.0, y - 1.0, w + 2.0, h + 2.0), (h + 2.0) / 2.0, [r, g, b, 0.16 * seen]);
        let [r, g, b] = self.tone.ground();
        c.fill((x, y, w, h), h / 2.0, [r, g, b, 0.97 * seen]);
        let at = (x + TAG.1 * s, y + (h - t.high * s) / 2.0);
        c.write(&Words { picture: &t.face, at, seen, from: (x, 0.0), to: (x + w, 0.0), rows: (f32::MAX, 1.0), front: None, new: None, light: None });
    }

    /// How large the capsule must be for what is in it now.
    pub fn size(&self) -> (f32, f32) {
        self.size
    }

    /// A voice can be seen besides her sign.
    pub fn has_voice(&self) -> bool {
        self.bars.1 > 0.0
    }

    fn page(&self, kind: Kind, text: &str, style: Style, strong: f32) -> Result<Page> {
        let layout = self.painter.text(text, style)?;
        self.paint(kind, text, style, strong, layout, |_, _| ())
    }

    fn paint(&self, kind: Kind, text: &str, style: Style, strong: f32, layout: Text, below: impl FnOnce(&Brush, &Text)) -> Result<Page> {
        let s = self.scale;
        let picture = self.painter.picture(((layout.wide + 3.0) * s).ceil() as usize, (layout.high * s).ceil() as usize + 1, s, |b| {
            below(b, &layout);
            b.text(&layout, 0.0, 0.0, self.tone.ink(FIRST));
        })?;
        let line = layout.high * s / layout.lines as f32;
        let mut rows = vec![0f32; layout.lines];
        for (y, points) in picture.points.chunks(picture.wide).enumerate() {
            let last = points.iter().rposition(|p| *p >> 24 > 24).map_or(0.0, |x| (x + 1) as f32 / s);
            let row = &mut rows[((y as f32 / line) as usize).min(layout.lines - 1)];
            *row = row.max(last);
        }
        Ok(Page {
            text: text.into(), style, kind, part: None, picture, at: (0.0, 0.0), shift: (0.0, 0.0), wide: layout.wide, rows, strong: (strong, strong), scroll: (0.0, 0.0),
            front: None, pace: None, rest: 0.0, new: None, seen: 0.0, drift: 1.0, layout,
        })
    }

    /// How much lower small words begin than large ones beside them, so that both
    /// stand on the same line. Windows moves that line to a whole point.
    fn lower(&self) -> f32 {
        let line = |size: f32| (((size * 1.42).round() + size * 0.72) / 2.0 * self.scale).round();
        (line(SIZE) - line(SMALL)) / self.scale
    }

    /// Something round, of which the middle is painted by `face`. It gets the
    /// writing colour, or that of the ground if its own ground is `full`.
    fn knob(&self, press: Press, area: Area, right: bool, fill: f32, strong: f32, face: impl FnOnce(&Brush, [f32; 4])) -> Result<Knob> {
        let s = self.scale;
        let ink = if fill > 0.5 { self.tone.paper(1.0) } else { self.tone.ink(strong) };
        let face = self.painter.picture((area.2 * s).round() as usize, (area.3 * s).round() as usize, s, |b| face(b, ink))?;
        Ok(Knob { press, area, right, face, fill: (fill, fill), seen: 0.0, over: 0.0, down: 0.0 })
    }

    fn sign(&self, press: Press, area: Area, right: bool, fill: f32, strong: f32, glyph: Glyph, size: f32) -> Result<Knob> {
        self.knob(press, area, right, fill, strong, |b, ink| b.glyph(glyph, area.2 / 2.0, area.3 / 2.0, size, ink))
    }

    fn label(&self, press: Press, area: Area, right: bool, fill: f32, name: &Text) -> Result<Knob> {
        self.knob(press, area, right, fill, FIRST, |b, ink| b.text(name, (area.2 - name.wide) / 2.0, (area.3 - name.high) / 2.0, ink))
    }

    /// The button at the far end, `inset` from its corner.
    fn far(&self, line: &Line, inset: f32) -> Result<Option<Knob>> {
        let area = (inset, inset, ROUND, ROUND);
        let right = !self.mirrored;
        Ok(match line.kind {
            Kind::Typing => {
                let full = !line.text.trim().is_empty();
                Some(self.sign(Press::Enter, area, right, if full { FIRST } else { BUTTON }, if full { FIRST } else { SECOND }, Glyph::Enter, 17.0)?)
            }
            _ if !line.stop => None,
            Kind::Note | Kind::Card | Kind::Question => Some(self.sign(Press::Stop, area, right, BUTTON, FIRST, Glyph::Close, 15.0)?),
            _ => Some(self.sign(Press::Stop, area, right, BUTTON, FIRST, Glyph::Stop, 20.0)?),
        })
    }

    /// What belongs into the capsule for this line.
    fn plan(&self, line: &Line) -> Result<Plan> {
        let strong = Style::line(SIZE).strong();
        match line.kind {
            Kind::Nothing => return Ok(Plan { size: (SEAT, SEAT), ends: (BEGIN.0, END.0), ..Default::default() }),
            Kind::Strip => return self.controls(line.strip.unwrap_or_default()),
            // What the user allows is shown as it is.
            Kind::Approval => return self.approval(line.text.trim_end(), if line.title.is_empty() { "Allow this?" } else { &line.title }),
            _ => {}
        }
        let (text, title) = (&*printed(line.text.trim_end()), &*printed(line.title.trim()));
        let bars = match line.kind {
            Kind::Ear => MANY,
            Kind::Heard | Kind::Question => FEW,
            _ => 0.0,
        };
        // The far end: a button, and the bars before it.
        let knob = self.far(line, (HIGH - ROUND) / 2.0)?;
        let button = if knob.is_some() { (HIGH - ROUND) / 2.0 + ROUND + 12.0 } else { END.0 };
        let end = if bars > 0.0 { button + bars * BAR.1 + 8.0 } else { button };
        let mut knobs: Vec<Knob> = knob.into_iter().collect();
        if line.kind == Kind::Ear {
            return Ok(Plan { knobs, bars, size: (BEGIN.0 + bars * BAR.1 - 2.5 + button, HIGH), ends: (BEGIN.0, end), ..Default::default() });
        }
        let room = (self.room + END.0 - end).max(120.0);
        let mut head = if title.is_empty() { None } else { Some(self.page(line.kind, title, strong.within(room), FIRST)?) };
        let used = head.as_ref().map_or(0.0, |h| h.wide + GAP);

        // Everything that is not there to be read is a single line.
        let reads = matches!(line.kind, Kind::Note | Kind::Card | Kind::Question);
        let small = !title.is_empty() && matches!(line.kind, Kind::Step | Kind::Request);
        let style = if small { Style::line(SMALL) } else if line.kind == Kind::Question || (line.kind == Kind::Step && title.is_empty()) { strong } else { Style::line(SIZE) };
        let links: Vec<Text> = line.links.iter().map(|n| self.painter.text(n, Style::line(SMALL).strong().within(200.0))).collect::<Result<_>>()?;
        let names: f32 = links.iter().map(|t| (t.wide + 2.0 * LINK.1).ceil() + LINK.2).sum();
        let layout = self.painter.text(text, style)?;
        let long = text.contains('\n') || used + layout.wide + names > room;
        if reads && long {
            drop(knobs);
            return self.card(line, text, title, style, &links);
        }
        let body = match line.kind {
            Kind::Typing => self.typed(line)?,
            // While the user speaks, the newest words stay in view.
            Kind::Heard | Kind::Request if !small => self.page(line.kind, text, style, FIRST)?,
            _ if long => self.page(line.kind, &text.replace('\n', " "), style.within((room - used).max(60.0)), if small { SECOND } else { FIRST })?,
            _ => self.paint(line.kind, text, style, if small { SECOND } else { FIRST }, layout, |_, _| ())?,
        };
        let mut body = Page { at: (used, if small { self.lower() } else { 0.0 }), ..body };
        if matches!(line.kind, Kind::Heard | Kind::Request) && !small {
            body.scroll.1 = (body.wide - (room - used)).max(0.0);
            body.wide = body.wide.min(room - used);
        }
        if line.kind == Kind::Typing {
            let caret = body.layout.x(line.caret.1);
            body.wide = body.wide.max(FIELD).min((room - used).max(120.0));
            body.scroll.1 = (caret + 3.0 - body.wide).max(0.0);
        }
        if line.kind == Kind::Heard {
            // The last word may still turn into another.
            let last = text.rfind(char::is_whitespace).map_or(0, |i| text[..i].encode_utf16().count() + 1);
            let sure = body.layout.x(last) - 2.0;
            (body.front, body.rest) = (Some((sure, sure)), SECOND);
        } else if reads {
            read(&mut body);
        }
        let mut wide = used + body.wide;
        // If there is a name at the far end, it has the same middle as the end of
        // the capsule.
        let last = !links.is_empty() && !line.stop && (!self.mirrored || wide == 0.0);
        let end = if last { (HIGH - LINK.0) / 2.0 } else { end };
        for (i, name) in links.iter().enumerate() {
            let w = (name.wide + 2.0 * LINK.1).ceil();
            wide += if wide > 0.0 { if i == 0 { LINK.2 + 4.0 } else { LINK.2 } } else { 0.0 };
            knobs.push(self.label(Press::Button(i), (self.start(BEGIN.0, end) + wide, (HIGH - LINK.0) / 2.0, w, LINK.0), false, BUTTON, name)?);
            wide += w;
        }
        let corner = (self.start(BEGIN.0, end), (HIGH - ROW) / 2.0);
        for p in head.iter_mut().chain([&mut body]) {
            p.at = (p.at.0 + corner.0, p.at.1 + corner.1);
        }
        Ok(Plan { head, body: Some(body).filter(|b| !b.text.is_empty()), knobs, bars, size: (BEGIN.0 + wide.max(LEAST) + end, HIGH), ends: (BEGIN.0, end) })
    }

    /// Where words begin, seen from the left.
    fn start(&self, begin: f32, end: f32) -> f32 {
        if self.mirrored { end } else { begin }
    }

    /// Something to read that has several lines.
    fn card(&self, line: &Line, text: &str, title: &str, style: Style, links: &[Text]) -> Result<Plan> {
        let bars = if line.kind == Kind::Question { FEW } else { 0.0 };
        let inset = CARD_SEAT - ROUND / 2.0;
        let mut knobs: Vec<Knob> = self.far(line, inset)?.into_iter().collect();
        let button = if knobs.is_empty() { END.1 } else { inset + ROUND + 10.0 };
        let end = if bars > 0.0 { button + bars * BAR.1 + 8.0 } else { button };
        let room = self.room.min(CARD);
        let start = self.start(BEGIN.1, end);
        let (mut y, mut wide) = (TOP, 0f32);
        let mut head = None;
        if !title.is_empty() {
            let page = self.page(line.kind, title, Style::line(SIZE).strong().within(room), FIRST)?;
            wide = page.wide;
            head = Some(Page { at: (start, y), ..page });
            y += ROW + 2.0;
        }
        let mut body = None;
        if !text.is_empty() {
            // What nobody says must be there to its end.
            let most = match line.kind {
                Kind::Card => 24,
                Kind::Note => 16,
                _ => 6,
            };
            let mut page = self.page(line.kind, text, style.wrapped(room, most), FIRST)?;
            page.at = (start, y);
            read(&mut page);
            wide = wide.max(page.wide);
            y += page.layout.high;
            body = Some(page);
        }
        if !links.is_empty() {
            let (tall, pad, gap) = LINK;
            y += if body.is_some() { 11.0 } else { 0.0 };
            let mut x = 0.0;
            for (i, name) in links.iter().enumerate() {
                let w = (name.wide + 2.0 * pad).ceil();
                if x > 0.0 && x + w > room {
                    (x, y) = (0.0, y + tall + gap);
                }
                knobs.push(self.label(Press::Button(i), (start + x, y, w, tall), false, BUTTON, name)?);
                wide = wide.max(x + w);
                x += w + gap;
            }
            y += tall;
        }
        Ok(Plan { head, body, knobs, bars, size: (BEGIN.1 + wide.max(LEAST) + end, y + if links.is_empty() { BOTTOM } else { 16.0 }), ends: (BEGIN.1, end) })
    }

    /// She needs the user's leave for something.
    fn approval(&self, text: &str, title: &str) -> Result<Plan> {
        let (tall, inset, gap) = ANSWER;
        let start = self.start(BEGIN.1, END.1);
        // Nobody can allow what they have not read, so a long text gets more room
        // than any other.
        let style = Style::line(SIZE);
        let long = self.painter.text(text, style.wrapped(CARD - 60.0, 5))?.lines > 4;
        let room = self.room.min(CARD + if long { 40.0 } else { -60.0 });
        let mut head = self.page(Kind::Approval, title, style.strong().within(room), FIRST)?;
        let mut body = self.page(Kind::Approval, text, style.wrapped(room, 14), FIRST)?;
        (head.at, body.at) = ((start, TOP), (start, TOP + ROW + 2.0));
        let y = body.at.1 + body.layout.high + 16.0;
        let mut x = inset;
        let mut knobs = Vec::new();
        // "Allow" is the first one for whoever is told of it, and the last one
        // for the eye.
        for (i, (name, fill)) in [("Allow", FIRST), ("Don\u{2019}t", BUTTON)].into_iter().enumerate() {
            let name = self.painter.text(name, Style::line(14.0).strong())?;
            let w = (name.wide + 36.0).max(88.0).ceil();
            knobs.push(self.label(Press::Button(i), (x, y, w, tall), true, fill, &name)?);
            x += w + gap;
        }
        let wide = (BEGIN.1 + head.wide.max(body.wide) + END.1).max(BEGIN.1 + x - gap);
        Ok(Plan { head: Some(head), body: Some(body), knobs, bars: 0.0, size: (wide, y + tall + inset), ends: (BEGIN.1, END.1) })
    }

    /// The controls that open when the mouse rests on her seat.
    fn controls(&self, on: Strip) -> Result<Plan> {
        let (size, next) = TOOL;
        let inset = (HIGH - size) / 2.0;
        let signs = [
            (Tool::Mic, Some(on.mic), if on.mic { Glyph::Mic } else { Glyph::MicOff }), (Tool::Voice, Some(on.voice), if on.voice { Glyph::Voice } else { Glyph::VoiceOff }),
            (Tool::Letters, Some(on.letters), Glyph::Letters), (Tool::Settings, None, Glyph::Gear),
        ];
        let begin = BEGIN.0 + 3.0;
        let end = begin + (signs.len() - 1) as f32 * next + size + inset;
        let knobs = signs.into_iter().enumerate().map(|(i, (tool, on, glyph))| {
            // They stay beside her sign, and are there once the capsule is.
            let area = (begin + i as f32 * next, inset, size, size);
            let (fill, strong) = match on {
                Some(true) => (HOVER, FIRST),
                Some(false) => (0.0, THIRD),
                None => (0.0, SECOND),
            };
            self.sign(Press::Tool(tool), area, self.mirrored, fill, strong, glyph, 20.0)
        });
        Ok(Plan { knobs: knobs.collect::<Result<_>>()?, size: (end, HIGH), ends: (BEGIN.0, inset), ..Default::default() })
    }

    /// What the user types.
    fn typed(&self, line: &Line) -> Result<Page> {
        let style = Style::line(SIZE);
        if line.text.is_empty() {
            return self.page(line.kind, if line.title.is_empty() { "Ask Autumn" } else { "Add or change something" }, style, THIRD);
        }
        let (from, to) = (line.caret.0.min(line.caret.1), line.caret.0.max(line.caret.1));
        let layout = self.painter.text(&line.text, style)?;
        self.paint(line.kind, &line.text, style, FIRST, layout, |b, t| {
            if from < to {
                let (x, end) = (t.x(from), t.x(to));
                b.fill((x, 0.0, end - x, t.high), 4.0, self.tone.ink(HOVER));
            }
        })
    }

    /// Show this.
    pub fn show(&mut self, line: &Line) -> Result<()> {
        if self.line.as_ref() == Some(line) {
            return Ok(());
        }
        let own = |k: Kind| matches!(k, Kind::Heard | Kind::Request);
        let mut plan = self.plan(line)?;
        if let (Some(new), Some(old)) = (&mut plan.body, &self.body.now)
            && own(line.kind) && own(old.kind) && old.style.size == new.style.size && plan.head.is_none()
        {
            if old.wide > new.wide {
                // It would be restless if it shrank while somebody speaks.
                (plan.size.0, new.wide) = (plan.size.0 + old.wide - new.wide.max(LEAST), old.wide);
            }
            let same = same_words(&old.text, &new.text);
            if same < new.text.len() {
                let x = new.layout.x(new.text[..same].encode_utf16().count()) - 1.0;
                new.new = Some((x, old.new.filter(|n| n.0 <= x).map_or(0.0, |n| n.1)));
            }
            if new.front.is_none() && let Some(front) = old.front {
                // Now the last word is sure, too.
                (new.front, new.rest) = (Some((front.0, new.layout.wide + 30.0)), old.rest);
            }
        }
        self.put(plan);
        self.line = Some(line.clone());
        Ok(())
    }

    fn put(&mut self, plan: Plan) {
        let own = |k: Kind| matches!(k, Kind::Heard | Kind::Request);
        self.head.put(plan.head, |old, new| old.text == new.text);
        // Words that are added to others stay where they are, and what she has
        // just said is there already.
        self.body.put(plan.body, |old, new| {
            let same = old.text == new.text && old.style.size == new.style.size && old.part == new.part;
            same || (old.kind == Kind::Typing && new.kind == Kind::Typing) || (own(old.kind) && own(new.kind) && old.style.size == new.style.size) || (old.kind == Kind::Said && new.text == old.text)
        });
        // The same for whatever can be pressed.
        let mut old = std::mem::replace(&mut self.knobs, plan.knobs);
        for k in &mut self.knobs {
            if let Some(i) = old.iter().position(|o| o.press == k.press && o.right == k.right && (o.area.2, o.area.3) == (k.area.2, k.area.3)) {
                let o = old.swap_remove(i);
                (k.seen, k.over, k.down, k.fill.0) = (o.seen, o.over, o.down, o.fill.0);
            }
        }
        self.gone.extend(old);
        (self.bars.1, self.size, self.ends) = (plan.bars, plan.size, plan.ends);
        self.blink = 0.0;
        self.line = None;
    }

    /// Only a voice, because nobody wants to read what she says.
    pub fn hum(&mut self, stop: bool) -> Result<()> {
        self.show(&Line { stop, ..Line::new(Kind::Ear, "") })
    }

    /// Show what she is saying.
    pub fn say(&mut self, c: &Caption, stop: bool) -> Result<()> {
        let style = Style::line(SIZE);
        if self.speech.as_ref().is_none_or(|s| s.0 != c.id) {
            let text = c.text.replace(['\n', '\r', '\t'], " ");
            let all = self.painter.text(&text, style)?;
            let mut places = vec![0; text.len() + 1];
            let mut n = 0;
            for (i, letter) in text.char_indices() {
                places[i..i + letter.len_utf8()].fill(n);
                n += letter.len_utf16();
            }
            places[text.len()] = n;
            let x = |at: usize| all.x(places[at]);
            // There is always room for the button beside them.
            let parts = divide(&text, &x, self.room - ROUND - 8.0);
            let wide = parts.iter().map(|p| x(p.end) - x(p.start)).fold(0.0, f32::max);
            self.speech = Some((c.id, text, parts, wide));
        }
        let Some((_, text, parts, wide)) = &self.speech else { return Ok(()) };
        let i = parts.iter().rposition(|p| c.said >= p.start as f32).unwrap_or(0);
        let Some(part) = parts.get(i).cloned() else { return Ok(()) };
        let has_stop = self.knobs.iter().any(|k| k.press == Press::Stop);
        if self.body.now.as_ref().is_none_or(|p| p.part != Some((c.id, i))) || has_stop != stop {
            let line = Line { stop, ..Line::new(Kind::Said, &text[part.clone()]) };
            let wide = *wide;
            let mut plan = self.plan(&line)?;
            if let Some(page) = &mut plan.body {
                // If only the button is new, the words that have come stay.
                let come = self.body.now.as_ref().filter(|p| p.part == Some((c.id, i))).and_then(|p| p.front).map_or(0.0, |f| f.0);
                plan.size.0 += wide.max(page.wide) - page.wide.max(LEAST);
                (page.part, page.front, page.wide) = (Some((c.id, i)), Some((come, come)), wide.max(page.wide));
            }
            self.put(plan);
        }
        let Some((_, text, _, _)) = &self.speech else { return Ok(()) };
        if let Some(page) = &mut self.body.now {
            // A word comes as a whole, when she begins to say it.
            let far = (c.said as usize).clamp(part.start, part.end);
            let far = (far..part.end).find(|i| text.is_char_boundary(*i) && text[*i..].starts_with(' ')).unwrap_or(part.end);
            let x = page.layout.x(text[part.start..far].encode_utf16().count());
            page.front = page.front.map(|(now, _)| (now, if far == part.end { x + 30.0 } else { x + 3.0 }));
        }
        Ok(())
    }

    /// She has said all of it.
    pub fn said(&mut self) {
        if let Some(Page { front: Some(front), wide, part: Some(_), .. }) = &mut self.body.now {
            front.1 = *wide + 30.0;
        }
    }

    /// The number of the text that is being shown, if she says it.
    pub fn saying(&self) -> Option<u64> {
        self.body.now.as_ref().and_then(|p| p.part).map(|p| p.0)
    }

    pub fn clear(&mut self) {
        if self.line.is_some() || self.body.now.is_some() || self.bars.1 > 0.0 {
            self.put(Plan { size: (SEAT, SEAT), ends: self.ends, ..Default::default() });
        }
    }

    /// Go on by so many seconds. The mouse is on the button with the number
    /// `hover`, and may hold it `down`. True while something moves.
    pub fn go_on(&mut self, step: f32, hover: Option<usize>, down: bool) -> bool {
        let part = |time: f32| 1.0 - (-step / time).exp();
        let glide = |v: &mut (f32, f32), time: f32, near: f32| {
            v.0 = if (v.1 - v.0).abs() < near { v.1 } else { v.0 + (v.1 - v.0) * part(time) };
            v.0 != v.1
        };
        let mut moves = false;
        for slot in [&mut self.head, &mut self.body] {
            for p in &mut slot.old {
                p.seen -= step / GO;
                p.drift -= step / GO * 0.7;
            }
            slot.old.retain(|p| p.seen > 0.0);
            moves |= !slot.old.is_empty();
            let Some(p) = &mut slot.now else { continue };
            // The old words go first.
            if slot.old.iter().all(|p| p.seen < 0.3) {
                p.seen = (p.seen + step / COME).min(1.0);
            }
            p.new = p.new.map(|n| (n.0, n.1 + step / COME)).filter(|n| n.1 < 1.0);
            moves |= p.seen < 1.0 || p.new.is_some();
            for (v, time) in [(&mut p.drift, 0.07), (&mut p.shift.0, 0.06), (&mut p.shift.1, 0.06)] {
                *v = if v.abs() < 0.02 { 0.0 } else { *v - *v * part(time) };
                moves |= *v != 0.0;
            }
            moves |= glide(&mut p.strong, 0.10, 0.01) | glide(&mut p.scroll, 0.09, 0.3);
            if let Some(front) = &mut p.front {
                match p.pace {
                    Some(pace) => front.0 = (front.0 + pace * step).min(front.1),
                    None => _ = glide(front, 0.055, 0.3),
                }
                moves |= front.0 != front.1;
            }
            // Once all of it is there, it is a text like any other.
            p.front.take_if(|f| p.pace.is_some() && f.0 >= f.1);
        }
        for k in &mut self.gone {
            k.seen -= step / GO;
        }
        self.gone.retain(|k| k.seen > 0.0);
        for (i, k) in self.knobs.iter_mut().enumerate() {
            let on = f32::from(hover == Some(i));
            k.seen = (k.seen + step / 0.16).min(1.0);
            moves |= k.seen < 1.0;
            for (v, to) in [(&mut k.over, on), (&mut k.down, if down { on } else { 0.0 })] {
                *v = if (to - *v).abs() < 0.02 { to } else { *v + (to - *v) * part(0.05) };
                moves |= *v != to;
            }
            moves |= glide(&mut k.fill, 0.06, 0.004);
        }
        moves |= glide(&mut self.bars, 0.07, 0.05) || !self.gone.is_empty();
        moves |= self.tell(step, hover);
        self.blink = (self.blink + step).min(BLINK.0 * BLINK.1);
        self.light = (self.light + step) % LIGHT.1;
        let kind = self.line.as_ref().map(|l| l.kind);
        if kind != Some(Kind::Request) {
            self.light = 0.0;
        }
        moves || kind == Some(Kind::Request) || (kind == Some(Kind::Typing) && self.blink < BLINK.0 * BLINK.1)
    }

    /// Paint all of it on the capsule. `open`: how much of that is there. `trail`
    /// is the loudness of the last second, the newest first; `hers`: it is that
    /// of her own voice.
    pub fn draw(&self, c: &mut Canvas, sheet: Area, open: f32, trail: &[f32; TRAIL], hers: bool) {
        let s = self.scale;
        let (left, top, right, bottom) = (sheet.0, sheet.1, sheet.0 + sheet.2, sheet.1 + sheet.3);
        let ink = |k: f32| self.tone.ink(k);
        for k in self.gone.iter().chain(&self.knobs) {
            let (x, y, w, h) = self.on(k, sheet);
            // It is only there if there is room around it, so it never lies on the
            // edge while the capsule grows.
            let room = (right - x - w).min(bottom - y - h).min(x - left);
            let seen = k.seen * open * ((room / s - 1.0) / 4.5).clamp(0.0, 1.0);
            if seen <= 0.0 {
                continue;
            }
            let full = k.fill.0 > 0.5;
            let fill = if full { k.fill.0 - 0.14 * k.over - 0.10 * k.down } else { k.fill.0 + (HOVER - BUTTON) * k.over + 0.08 * k.down };
            let less = k.down * 0.8 * s;
            c.fill((x + less, y + less, w - 2.0 * less, h - 2.0 * less), h / 2.0, ink(fill * seen));
            c.write(&Words { picture: &k.face, at: (x, y), seen, from: (x, 0.0), to: (x + w, 0.0), rows: (f32::MAX, 1.0), front: None, new: None, light: None });
        }
        if self.bars.0 > 0.02 {
            let button = if self.knobs.iter().any(|k| matches!(k.press, Press::Stop | Press::Enter)) { 1.0 } else { 0.0 };
            let card = sheet.3 > (HIGH + 4.0) * s;
            let (end, inset) = if card { (END.1, CARD_SEAT - ROUND / 2.0) } else { (END.0 - 1.0, (HIGH - ROUND) / 2.0) };
            let far = (end + button * (inset + ROUND + 12.0 - end) + BAR.0 / 2.0) * s;
            let (x, way) = if self.mirrored { (left + far, 1.0) } else { (right - far, -1.0) };
            let y = top + if card { CARD_SEAT * s } else { sheet.3 / 2.0 };
            // Those that are too many make room for the words, and all of them for
            // her sign, which the capsule may not have left behind yet.
            let fit = |room: f32| (room / s / BAR.1 + 1.0).max(0.0);
            let sign = if self.mirrored { right - x } else { x - left } - (BEGIN.0 - 2.0) * s;
            let words = self.body.now.as_ref().map_or(f32::MAX, |p| if self.mirrored { left + p.at.0 * s - x } else { x - left - (p.at.0 + p.wide) * s } - 7.0 * s);
            let count = self.bars.0.min(fit(words).max(self.bars.1)).min(fit(sign));
            // The user's voice runs towards her, and her own away from her.
            let n = count.ceil().max(1.0) as usize;
            let loud = |i: usize| trail[((if hers { n - 1 - i.min(n - 1) } else { i }) as f32 * 2.7) as usize % TRAIL];
            c.bars((x, y), way, count, loud, ink(open));
        }
        // Words end where the other things begin. Only what is too long for now
        // fades there.
        const FADE: f32 = 9.0;
        let to = right - (if self.mirrored { self.ends.0 } else { self.ends.1 } - FADE) * s;
        let titled = self.head.now.is_some();
        for (p, first) in self.head.pages().map(|p| (p, true)).chain(self.body.pages().map(|p| (p, !titled))) {
            let at = (left + (p.at.0 + p.shift.0) * s, top + (p.at.1 + p.shift.1) * s);
            let slides = (p.scroll.0 / 14.0).min(1.0);
            let line = p.layout.high / p.layout.lines as f32;
            let mut before = 0.0;
            let ends: Vec<f32> = p.front.iter().flat_map(|f| p.rows.iter().map(move |r| (f.0, r))).map(|(front, r)| {
                let end = front - before;
                before += r;
                end * s
            }).collect();
            let runs = p.kind == Kind::Request && first;
            c.write(&Words {
                picture: &p.picture,
                at: (at.0 - p.scroll.0 * s, at.1 + p.drift * 5.0 * s),
                // Those that go are nearly gone when the others come.
                seen: p.seen.clamp(0.0, 1.0).powf(if self.is_old(p) { 1.8 } else { 1.0 }) * open * p.strong.0,
                from: (at.0 - 3.0 * s, 34.0 * slides * s),
                to: (to + 0.5, FADE * s),
                rows: (bottom - 3.0 * s, 10.0 * s),
                front: p.front.map(|_| Front { line: line * s, ends: &ends, soft: if p.rest > 0.0 { 10.0 } else { 26.0 } * s, rest: p.rest }),
                new: p.new.map(|(x, seen)| (x * s, seen)),
                light: runs.then(|| {
                    let wide = 70.0;
                    let t = (self.light / LIGHT.0).min(1.0);
                    ((p.scroll.0 - wide + (p.wide + 2.0 * wide) * t) * s, wide * s)
                }),
            });
        }
        if let (Some(p), Some(line)) = (&self.body.now, self.line.as_ref().filter(|l| l.kind == Kind::Typing)) {
            let blink = 0.5 + 0.5 * (self.blink / BLINK.0 * std::f32::consts::TAU).cos();
            let x = left + (p.at.0 + if line.text.is_empty() { -1.5 } else { p.layout.x(line.caret.1) - p.scroll.0 }) * s;
            let y = top + (p.at.1 + 0.5) * s;
            c.fill((x.round(), y.round(), (1.6 * s).round().max(1.0), (20.0 * s).round()), 0.8 * s, ink(p.seen * open * (0.10 + 0.90 * (blink * 1.7).min(1.0))));
        }
        self.tag(c, sheet, open);
    }

    fn is_old(&self, p: &Page) -> bool {
        self.head.old.iter().chain(&self.body.old).any(|o| std::ptr::eq(o, p))
    }

    /// Where a button is, in whole points of the picture.
    fn on(&self, k: &Knob, sheet: Area) -> Area {
        let s = self.scale;
        let (w, h) = ((k.area.2 * s).round(), (k.area.3 * s).round());
        let x = if k.right { sheet.0 + sheet.2 - k.area.0 * s - w } else { sheet.0 + k.area.0 * s };
        (x.round(), (sheet.1 + k.area.1 * s).round(), w, h)
    }

    /// Where the buttons are, and what they are for.
    pub fn buttons(&self, sheet: Area) -> Vec<(Area, Press)> {
        self.knobs.iter().map(|k| (self.on(k, sheet), k.press)).collect()
    }
}

/// "don't" with the apostrophe of a book, and not that of a typewriter. It is one
/// letter as before, so every place in the text stays the same. Other marks may be
/// quotation marks, or code.
fn printed(text: &str) -> String {
    let mut parts = text.split('\'');
    let mut out = parts.next().unwrap_or_default().to_string();
    for part in parts {
        let end = part.split(|c: char| !c.is_alphanumeric()).next().unwrap_or_default();
        let short = out.ends_with(char::is_alphabetic) && ["s", "t", "re", "ve", "ll", "d", "m"].contains(&end);
        out.push(if short { '\u{2019}' } else { '\'' });
        out.push_str(part);
    }
    out
}

/// These words come letter by letter.
fn read(p: &mut Page) {
    let all: f32 = p.rows.iter().sum::<f32>() + 30.0;
    (p.front, p.pace) = (Some((0.0, all)), Some(READING.max(all / LONGEST)));
}

fn bare(w: &str) -> String {
    w.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// Up to where the words of `new` are those of `old`, whatever their marks are.
fn same_words(old: &str, new: &str) -> usize {
    let mut before = old.split_whitespace();
    for w in new.split_whitespace() {
        if before.next().is_none_or(|b| bare(b) != bare(w)) {
            return w.as_ptr() as usize - new.as_ptr() as usize;
        }
    }
    new.len()
}

/// Divide a text into parts that are no wider than `room`, if possible where a
/// sentence ends. `x` tells how far to the right a place in the text is.
fn divide(text: &str, x: &dyn Fn(usize) -> f32, room: f32) -> Vec<Range<usize>> {
    let words: Vec<Range<usize>> = text
        .split_whitespace()
        .map(|w| {
            let at = w.as_ptr() as usize - text.as_ptr() as usize;
            at..at + w.len()
        })
        .collect();
    let (mut out, mut from) = (Vec::new(), 0);
    let Some(last) = words.last().map(|w| w.end) else { return out };
    while from < words.len() {
        let left = x(words[from].start);
        // How much is filled if `i` is the first word of the next part.
        let filled = |i: usize| (x(words[i - 1].end) - left) / room;
        let ends = |i: usize, marks: &str| text[words[i - 1].clone()].trim_end_matches(['"', '\'', ')', '\u{201D}', '\u{2019}']).ends_with(|c| marks.contains(c));
        let n = words.len();
        if filled(n) <= 1.0 {
            out.push(words[from].start..last);
            break;
        }
        let most = (from + 1..n).rev().find(|&i| filled(i) <= 1.0).unwrap_or(from + 1);
        let at = |least: f32, marks: &str| (from + 1..=most).rev().find(|&i| filled(i) >= least && ends(i, marks));
        // A single word at the very end would look forgotten.
        let half = || {
            let all = (x(last) - left) / room;
            (all < 1.4).then(|| (from + 1..=most).find(|&i| filled(i) >= all / 2.0)).flatten()
        };
        let next = at(0.35, ".!?\u{2026}").or_else(|| at(0.5, ",;:\u{2014}\u{2013}")).or_else(half).unwrap_or(most);
        out.push(words[from].start..words[next - 1].end);
        from = next;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_texts_are_divided_where_one_pauses() {
        let x = |i: usize| i as f32 * 10.0; // every letter is equally wide
        let parts = |t: &str| divide(t, &x, 400.0).into_iter().map(|r| t[r].to_string()).collect::<Vec<_>>();
        assert_eq!(parts("Yes?"), ["Yes?"]);
        assert_eq!(parts(""), [""; 0]);
        assert_eq!(parts("  One.  Two. "), ["One.  Two."]);
        assert_eq!(parts("I opened Paint and drew it. Now I add a tree, and then a big sun over the roof."), ["I opened Paint and drew it.", "Now I add a tree, and then", "a big sun over the roof."]);
        assert_eq!(parts("The weather is cloudy, with eight degrees and rain."), ["The weather is cloudy,", "with eight degrees and rain."]);
        assert_eq!(parts("This line is just a little bit too long now"), ["This line is just a little", "bit too long now"]);
        let endless = "w".repeat(90);
        assert_eq!(parts(&format!("A {endless} b")), ["A".to_string(), endless, "b".to_string()]);
    }

    #[test]
    fn only_new_words_appear() {
        for (old, new, same) in [("open paint", "Open Paint and", 11), ("Open pain", "Open paint", 5), ("", "Open", 0), ("open paint and", "Open Paint.", 11), ("a b c", "a x c", 2)] {
            assert_eq!(same_words(old, new), same, "{old}: {new}");
        }
    }

    fn stage(scale: f32) -> Stage {
        let mut s = Stage::new().unwrap();
        s.fit(scale, 1920.0 * scale, Tone::Dark, false);
        s
    }

    /// Everything that can be pressed is inside, and nothing lies on anything else.
    fn inside(s: &Stage, scale: f32) -> Vec<Press> {
        let (w, h) = s.size();
        let sheet = (40.0, 40.0, w * scale, h * scale);
        let b = s.buttons(sheet);
        assert!(b.iter().all(|(a, _)| a.0 >= sheet.0 + 5.0 && a.1 >= sheet.1 + 5.0 && a.0 + a.2 <= sheet.0 + sheet.2 - 5.0 && a.1 + a.3 <= sheet.1 + sheet.3 - 5.0), "{b:?} {sheet:?}");
        for (i, (a, _)) in b.iter().enumerate() {
            assert!(b[i + 1..].iter().all(|(o, _)| o.0 >= a.0 + a.2 || a.0 >= o.0 + o.2 || o.1 >= a.1 + a.3 || a.1 >= o.1 + o.3), "{b:?}");
        }
        b.into_iter().map(|b| b.1).collect()
    }

    fn body(s: &Stage) -> &Page {
        s.body.now.as_ref().unwrap()
    }

    #[test]
    fn the_capsule_fits_the_words() {
        let mut s = stage(1.5);
        assert_eq!(s.size(), (SEAT, SEAT));
        s.show(&Line::new(Kind::Ear, "")).unwrap();
        assert!(s.size().0 > 150.0 && s.size().1 == HIGH && s.has_voice());
        s.show(&Line::new(Kind::Heard, "open")).unwrap();
        let short = s.size().0;
        s.show(&Line::new(Kind::Heard, "Open Paint and draw a hut with a tree")).unwrap();
        let wide = s.size().0;
        assert!(wide > short + 150.0 && s.body.old.is_empty() && body(&s).new.is_some_and(|n| n.0 > 30.0));
        s.show(&Line::new(Kind::Request, "Open Paint.")).unwrap();
        assert!(body(&s).wide > 200.0 && s.body.old.is_empty(), "it does not shrink while somebody speaks");
        s.show(&Line::new(Kind::Step, "Opening Paint")).unwrap();
        assert!(s.size().0 < wide - 60.0 && s.body.old.len() == 1 && !s.has_voice());
        let long = "Open Paint and draw a hut. ".repeat(40);
        s.show(&Line::new(Kind::Heard, &*long)).unwrap();
        assert!(s.size().0 <= BEGIN.0 + LINE + END.0 + 1.0 && s.size().1 == HIGH && body(&s).scroll.1 > 1000.0);
        s.show(&Line::new(Kind::Card, &*long)).unwrap();
        assert!(s.size().1 > 200.0 && s.size().1 < 560.0 && s.size().0 <= BEGIN.1 + CARD + END.1 + 1.0);
    }

    #[test]
    fn a_task_is_one_line_with_its_name_its_step_and_a_way_to_stop_it() {
        let mut s = stage(1.0);
        let task = |step: &str| Line::new(Kind::Step, step).titled("Draw a house").stoppable();
        s.show(&task("Opening Paint")).unwrap();
        s.go_on(0.5, None, false);
        let head = s.head.now.as_ref().unwrap();
        assert!(head.at.0 + head.wide < body(&s).at.0 && body(&s).strong.1 == SECOND && s.size().1 == HIGH);
        assert_eq!(inside(&s, 1.0), [Press::Stop]);
        s.show(&task("Clicking \u{201C}Pencil\u{201D}, which is a button with a name that never seems to come to any end at all, or so it seems to us")).unwrap();
        assert!(s.head.old.is_empty() && s.head.now.as_ref().unwrap().seen == 1.0 && s.body.old.len() == 1 && s.knobs[0].seen > 0.9, "only the step changes");
        assert!(s.size().0 <= BEGIN.0 + LINE + 60.0 && s.size().1 == HIGH, "a long step ends with dots");
    }

    #[test]
    fn what_needs_an_answer_has_its_buttons_at_the_right() {
        for scale in [1.0, 1.5] {
            for mirrored in [false, true] {
                let mut s = Stage::new().unwrap();
                s.fit(scale, 2880.0, Tone::Light, mirrored);
                for text in ["Close Paint", "Close the window \u{201C}Untitled \u{2013} Paint\u{201D}. What has not been saved may be lost, and nobody will be able to bring it back."] {
                    s.show(&Line::new(Kind::Approval, text)).unwrap();
                    assert_eq!(inside(&s, scale), [Press::Button(0), Press::Button(1)]);
                    let (w, h) = s.size();
                    let b = s.buttons((0.0, 0.0, w * scale, h * scale));
                    assert!(b[0].0.0 > b[1].0.0 && (w * scale - b[0].0.0 - b[0].0.2 - ANSWER.1 * scale).abs() < 1.5, "\"Allow\" is the last one: {b:?}");
                    assert!(body(&s).front.is_none(), "nobody has to wait for these words");
                }
            }
        }
    }

    #[test]
    fn links_are_beside_the_words_or_below_them() {
        let mut s = stage(1.0);
        let names = |n: usize| ["bbc.com", "uefa.com", "a.very.long.name.of.a.page.that.never.ends.example.org"][..n].iter().map(|n| n.to_string()).collect::<Vec<_>>();
        s.show(&Line::new(Kind::Note, "From").with(names(2))).unwrap();
        assert_eq!((s.size().1, inside(&s, 1.0)), (HIGH, vec![Press::Button(0), Press::Button(1)]));
        s.go_on(0.5, Some(1), false);
        assert!(s.knobs[1].over > 0.9 && s.knobs[0].over == 0.0 && s.body.old.is_empty(), "nothing blinks because of the mouse");
        let long = "Spain won against England, and the first goal came after only four minutes. ".repeat(3);
        s.show(&Line::new(Kind::Note, &*long).with(names(3)).stoppable()).unwrap();
        assert!(s.size().1 > 120.0 && inside(&s, 1.0).len() == 4);
        s.show(&Line::new(Kind::Note, "").with(names(3))).unwrap();
        assert_eq!(inside(&s, 1.0).len(), 3);
        // They never touch her sign, at whichever end that is.
        for (mirrored, text) in [(false, "From"), (true, "From"), (false, ""), (true, "")] {
            s.fit(1.0, 1920.0, Tone::Dark, mirrored);
            s.show(&Line::new(Kind::Note, text).with(names(2))).unwrap();
            let (w, b) = (s.size().0, s.buttons((0.0, 0.0, s.size().0, HIGH)));
            let far = if mirrored { w - b[1].0.0 - b[1].0.2 } else { b[0].0.0 };
            assert!((far - BEGIN.0).abs() < 1.5 || (far > BEGIN.0 && !mirrored), "{mirrored} {text}: {far}");
        }
    }

    #[test]
    fn she_always_answers_in_some_way() {
        let on = |mic, voice, letters| Strip { mic, voice, letters };
        for (tool, before, after) in [
            (Tool::Voice, on(true, true, true), on(true, false, true)), (Tool::Voice, on(true, false, true), on(true, true, true)), (Tool::Voice, on(true, true, false), on(true, false, true)),
            (Tool::Letters, on(true, true, true), on(true, true, false)), (Tool::Letters, on(true, true, false), on(true, true, true)), (Tool::Letters, on(true, false, true), on(true, true, false)),
            (Tool::Mic, on(true, false, true), on(false, false, true)), (Tool::Settings, on(false, true, false), on(false, true, false)),
        ] {
            assert_eq!(before.press(tool), after, "{tool:?} {before:?}");
        }
    }

    #[test]
    fn the_controls_show_what_is_on() {
        let mut s = stage(1.0);
        let strip = |mic| Line { strip: Some(Strip { mic, voice: true, letters: false }), ..Line::new(Kind::Strip, "") };
        s.show(&strip(true)).unwrap();
        assert_eq!(inside(&s, 1.0), Tool::ALL.map(Press::Tool));
        let b = s.buttons((0.0, 0.0, s.size().0, HIGH));
        assert!(b.windows(2).all(|b| b[0].0.0 < b[1].0.0) && b[0].0.0 >= BEGIN.0, "{b:?}");
        assert_eq!(s.knobs.iter().map(|k| k.fill.1 > 0.0).collect::<Vec<_>>(), [true, true, false, false]);
        s.go_on(0.3, None, false);
        s.show(&strip(false)).unwrap();
        assert!(s.knobs[0].fill.0 > 0.1 && s.knobs[0].fill.1 == 0.0 && s.knobs[0].seen == 1.0, "it fades");
    }

    #[test]
    fn the_last_letter_is_as_strong_as_the_first() {
        for (scale, mirrored) in [(1.0, false), (1.75, false), (1.75, true)] {
            let mut s = Stage::new().unwrap();
            s.fit(scale, 2880.0, Tone::Dark, mirrored);
            // Long enough that the capsule is only as wide as they need.
            let words = "A house on a hill";
            for line in [Line::new(Kind::Note, words), Line::new(Kind::Note, words).stoppable(), Line::new(Kind::Request, words).titled("Draw").stoppable(), Line::new(Kind::Card, format!("Now\n{words}"))] {
                s.show(&line).unwrap();
                for _ in 0..60 {
                    s.go_on(0.05, None, false);
                }
                let (w, h) = (s.size().0 * scale, s.size().1 * scale);
                let size = (w.ceil() as usize, h.ceil() as usize);
                let mut out = vec![0; size.0 * size.1];
                s.draw(&mut Canvas { out: &mut out, stride: size.0, size, scale }, (0.0, 0.0, w, h), 1.0, &[0.0; TRAIL], false);
                // The words alone, as they were painted.
                let p = body(&s);
                let (left, top) = ((p.at.0 * scale).round() as usize, (p.at.1 * scale).round() as usize);
                let best = |x: usize| (0..p.picture.high).map(|y| p.picture.points[y * p.picture.wide + x] >> 24).max().unwrap();
                let last = (0..p.picture.wide).rev().find(|x| best(*x) > 150).unwrap();
                let seen = (0..p.picture.high).filter(|y| top + y < size.1).map(|y| out[(top + y) * size.0 + left + last] >> 24).max().unwrap();
                assert!(seen as f32 > best(last) as f32 * p.strong.0 * 0.96, "{line:?} at {scale}: {seen} of {}", best(last));
            }
        }
    }

    #[test]
    fn small_words_stand_on_the_line_of_large_ones() {
        // How far down the lowest point of an "x" is.
        let foot = |p: &Page, scale: f32| {
            let row = p.picture.points.chunks(p.picture.wide).rposition(|r| r.iter().any(|c| c >> 24 > 100)).unwrap();
            (p.at.1 * scale).round() as i32 + row as i32
        };
        for scale in [1.0, 1.25, 1.5, 1.75, 2.0, 2.5] {
            let mut s = stage(scale);
            s.show(&Line::new(Kind::Step, "xxx").titled("xxx")).unwrap();
            let (large, small) = (foot(s.head.now.as_ref().unwrap(), scale), foot(body(&s), scale));
            assert!((large - small).abs() <= i32::from(scale > 2.0), "at {scale}: {large} {small}");
        }
    }

    #[test]
    fn a_voice_is_seen_while_new_words_come() {
        let mut s = stage(1.0);
        // How many points are painted between the words and the far end.
        let bars = |s: &Stage, wide: f32| {
            let size = (wide.ceil() as usize, HIGH as usize);
            let mut out = vec![0; size.0 * size.1];
            s.draw(&mut Canvas { out: &mut out, stride: size.0, size, scale: 1.0 }, (0.0, 0.0, wide, HIGH), 1.0, &[0.8; TRAIL], false);
            (0..size.1).flat_map(|y| (size.0 - 45..size.0).map(move |x| (x, y))).filter(|(x, y)| out[y * size.0 + x] >> 24 > 100).count()
        };
        s.show(&Line::new(Kind::Heard, "Open Paint")).unwrap();
        for _ in 0..60 {
            s.go_on(0.016, None, false);
        }
        let before = s.size().0;
        let all = bars(&s, before);
        s.show(&Line::new(Kind::Heard, "Open Paint and draw a little house")).unwrap();
        s.go_on(0.016, None, false);
        assert!(all > 100 && bars(&s, before + 30.0) >= all, "the capsule still grows: {all} {}", bars(&s, before + 30.0));
    }

    #[test]
    fn typing_has_a_place_and_a_caret() {
        let mut s = stage(1.0);
        let typed = |text: &str, caret| Line { caret, ..Line::new(Kind::Typing, text) };
        s.show(&typed("", (0, 0))).unwrap();
        let empty = s.size();
        assert_eq!((body(&s).text.as_str(), body(&s).strong.1, inside(&s, 1.0)), ("Ask Autumn", THIRD, vec![Press::Enter]));
        s.show(&typed("Open Paint", (10, 10))).unwrap();
        assert!(s.size() == empty && s.knobs[0].fill.1 == FIRST && s.body.old.is_empty(), "it keeps its size");
        let long = "w".repeat(200);
        s.show(&typed(&long, (200, 200))).unwrap();
        assert!(body(&s).scroll.1 > 1000.0 && s.size().0 <= BEGIN.0 + LINE + 60.0);
        s.show(&typed(&long, (0, 0))).unwrap();
        assert_eq!(body(&s).scroll.1, 0.0);
        s.go_on(2.0, None, false);
        assert!(s.go_on(0.5, None, false), "the caret blinks");
        for _ in 0..20 {
            s.go_on(0.5, None, false);
        }
        assert!(!s.go_on(0.5, None, false), "but not if nobody types");
    }

    #[test]
    fn follows_the_voice() {
        let mut s = stage(1.0);
        let text = "I opened Paint, and I drew a hut for you. ".repeat(5);
        let at = |said: f32| Caption { id: 7, text: text.as_str().into(), said };
        s.say(&at(0.0), false).unwrap();
        assert_eq!((s.saying(), body(&s).part), (Some(7), Some((7, 0))));
        let wide = s.size().0;
        s.say(&at(20.0), false).unwrap();
        let first = body(&s).front.unwrap().1;
        s.say(&at(30.0), false).unwrap();
        assert!(first > 80.0 && body(&s).front.unwrap().1 > first + 40.0);
        s.say(&at(text.len() as f32), false).unwrap();
        assert!(body(&s).part.unwrap().1 >= 1 && (s.size().0 - wide).abs() < 0.1, "it keeps its width while she speaks");
        for _ in 0..200 {
            s.go_on(0.016, None, false);
        }
        assert!(!s.go_on(0.016, None, false));
    }

    #[test]
    fn a_button_takes_nothing_from_what_she_says() {
        let mut s = stage(1.0);
        // Sentences of all widths around the widest that fits beside it.
        for (id, text) in (9..).zip((36..44).flat_map(|w| (1..25).map(move |i| format!("{} {}", "w".repeat(w), "i".repeat(i))))) {
            s.say(&Caption { id, text: text.as_str().into(), said: 0.0 }, true).unwrap();
            let all = s.painter.text(&body(&s).text, Style::line(SIZE)).unwrap().wide;
            assert!(body(&s).layout.wide >= all - 0.1, "{text} ends with dots: {all}");
        }
        // What she has said already stays there when it comes or goes.
        let at = |said| Caption { id: 1, text: "I opened Paint and drew a hut.".into(), said };
        for _ in 0..60 {
            s.say(&at(20.0), false).unwrap();
            s.go_on(0.016, None, false);
        }
        let before = body(&s).front.unwrap().0;
        s.say(&at(20.0), true).unwrap();
        assert!(before > 80.0 && body(&s).front.unwrap().0 == before && body(&s).seen == 1.0, "{before} {:?}", body(&s).front);
    }

    #[test]
    fn a_long_text_can_be_read_before_it_is_allowed() {
        let mut s = stage(1.0);
        // Never less than twelve lines of 480 points.
        let text = "Delete the file with a long name and all others in it. ".repeat(16);
        let wide = s.painter.text(&text, Style::line(SIZE)).unwrap().wide;
        assert!(wide > 11.0 * 480.0 && wide < 12.0 * 480.0, "{wide}");
        s.show(&Line::new(Kind::Approval, &*text)).unwrap();
        let read: f32 = body(&s).rows.iter().sum();
        assert!(read > 0.93 * wide, "{read} of {wide}");
    }

    #[test]
    fn apostrophes_are_printed_and_not_typed() {
        for (typed, printed) in [
            ("I don't, and she's sure", "I don\u{2019}t, and she\u{2019}s sure"), ("They've left. We'll see, I'd say", "They\u{2019}ve left. We\u{2019}ll see, I\u{2019}d say"),
            ("print(f'total')", "print(f'total')"), ("the word 'so'", "the word 'so'"), ("", ""), ("'t", "'t"),
        ] {
            assert_eq!(super::printed(typed), printed);
        }
    }

    #[test]
    fn what_nobody_says_comes_letter_by_letter() {
        let mut s = stage(1.0);
        s.show(&Line::new(Kind::Note, "It is ten past nine.")).unwrap();
        s.go_on(0.1, None, false);
        let (now, all) = body(&s).front.unwrap();
        assert!(now > 20.0 && now < 60.0 && all > 120.0, "{now} {all}");
        let long = "Open Paint and draw a hut. ".repeat(80);
        s.show(&Line::new(Kind::Card, &*long)).unwrap();
        assert!(body(&s).rows.len() == 24 && body(&s).rows[..23].iter().all(|r| *r > 300.0), "{:?}", body(&s).rows);
        for _ in 0..160 {
            s.go_on(0.016, None, false);
        }
        assert!(body(&s).front.is_none() && !s.go_on(0.016, None, false), "it does not take for ever");
    }
}
