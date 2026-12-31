//! What the windows of Autumn are made of: rows, buttons, switches and fields,
//! all of them in ink and paper. This knows no page, only how a part looks and
//! how it goes from one state to the next.
use super::Act;
use crate::glyph::Glyph;
use crate::paint::{Area, Brush, Color, Painter, Picture, Style, Text};
use crate::theme::{BUTTON, FIRST, GROUP, HOVER, LINE, Look, SECOND, THIRD, Tone};
use anyhow::Result;
use std::f32::consts::TAU;
use std::mem::{Discriminant, discriminant};

/// Round corners: of a window, of a group of rows, and of what lies in a group.
pub(crate) const WINDOW: f32 = 16.0;
const GROUPED: f32 = 12.0;
const INNER: f32 = 8.0;
/// So far around a window there is its shadow.
pub(crate) const AROUND: f32 = 56.0;
/// From the edge of a group to what is written in it.
pub(crate) const INSET: f32 = 16.0;
/// How high the controls are.
pub(crate) const SEGMENTS: f32 = 32.0;
pub(crate) const MAIN: f32 = 36.0;
pub(crate) const PLAIN_BUTTON: f32 = 28.0;
const SWITCH: (f32, f32) = (40.0, 24.0);
/// So much below a sample is for its name.
pub const NAMED: f32 = 22.0;
/// The ground of the left side.
const SIDE: f32 = 0.036;

pub(crate) const TITLE: Style = Style::line(22.0).bold();
pub(crate) const NAME: Style = Style::line(20.0).bold();
pub(crate) const LABEL: Style = Style::line(15.0);
pub(crate) const STRONG: Style = Style::line(15.0).strong();
pub(crate) const HEAD: Style = Style::line(13.0).strong();
pub(crate) const SMALL: Style = Style::line(13.0);
const CONTROL: Style = Style::line(13.5).strong();
const TAB: Style = Style::line(14.5);

/// So long the caret can be seen, and then cannot.
pub const BLINK: f32 = 0.55;
/// One look goes over into the other within so many seconds.
const CROSS: f32 = 0.18;
/// So long something shakes its head.
const SHAKE: f32 = 0.42;

/// How something looks.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum What {
    Text(Style, f32),
    /// A sign that is so large and so strong.
    Glyph(Glyph, f32, f32),
    /// Her own sign, with a hole that is open so far.
    Mark(f32),
    /// The ground of the whole left side, and of a group of rows.
    Side,
    Group,
    /// A thin line between two rows, or two parts of a window.
    Line,
    /// A line in a list, with a sign before its name, and a few words and
    /// another sign at its end.
    Row { lead: Option<Glyph>, note: String, sign: Option<Glyph>, on: On },
    /// It has a name, and says below it what it is for.
    Switch(String),
    /// The one that matters most is filled.
    Button { main: bool, sign: Option<Glyph> },
    /// Something large to choose from, with a sign or with its name alone.
    /// A small one after the name says how far it is.
    Tile { sign: Option<Glyph>, note: String, state: Option<Glyph> },
    /// One of a few that are seen at once, with a sign or with some words below.
    Pick { sign: Option<Glyph>, note: String },
    /// A voice, with a picture of how it sounds.
    Voice { note: String, deep: bool },
    /// What lies over everything while there is a sheet, and the sheet.
    Veil,
    Sheet,
    /// A button that is only a sign, with a ground or without one.
    Sign(Glyph),
    Bare(Glyph),
    Link,
    /// A whole row that can be clicked. What is written on it lies above.
    Ground,
    Tab(Glyph),
    /// Names beside each other, the ground below them, and what lies below the
    /// chosen one, which slides from one to the next.
    Segment,
    Track,
    Thumb { kind: Discriminant<Act>, track: Area, solid: bool },
    Field { example: String, text: String, hidden: bool, sign: Option<Glyph>, caret: Option<(usize, usize)> },
    /// How far a list has been moved.
    Bar,
    /// So many steps, and which one this is.
    Dots(usize, usize),
    /// Something is being waited for.
    Busy,
    /// A small screen with this look.
    Sample(Look),
    /// How an answer comes: with her voice, and with words.
    Answer { voice: bool, text: bool },
}

/// What something is for somebody who hears it instead of seeing it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Role {
    Text,
    Picture,
    Button,
    Link,
    Tab,
    Switch,
    /// One of some, of which one is chosen.
    Choice,
    /// A line in a menu, or one that opens.
    Entry,
    Field,
}

/// What a line in a list lies on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum On {
    Group,
    Menu,
}

#[derive(Clone, Debug)]
pub struct Item {
    pub area: Area,
    /// What is written on it.
    pub name: String,
    pub act: Option<Act>,
    /// It is chosen, or switched on.
    pub on: bool,
    /// A sheet lies over it, so nobody can touch it.
    pub(crate) behind: bool,
    pub(crate) what: What,
    /// Only what is in this area can be seen, because it is in a list.
    pub(crate) clip: Option<Area>,
}

pub(crate) fn has(a: &Area, x: f32, y: f32) -> bool {
    x >= a.0 && y >= a.1 && x < a.0 + a.2 && y < a.1 + a.3
}

impl Item {
    pub(crate) fn has(&self, x: f32, y: f32) -> bool {
        has(&self.area, x, y) && self.clip.as_ref().is_none_or(|c| has(c, x, y))
    }

    /// What it is, for those who do not see it. The ground below something is
    /// nothing to them.
    pub fn role(&self) -> Option<Role> {
        if self.behind {
            return None;
        }
        Some(match &self.what {
            What::Text(..) => Role::Text,
            What::Glyph(..) | What::Mark(_) | What::Dots(..) if !self.name.is_empty() => Role::Picture,
            What::Row { on: On::Menu, .. } | What::Ground => Role::Entry,
            What::Row { .. } | What::Segment | What::Sample(_) | What::Tile { .. } | What::Pick { .. } | What::Voice { .. } => Role::Choice,
            What::Switch(_) => Role::Switch,
            What::Button { .. } | What::Sign(_) | What::Bare(_) => Role::Button,
            What::Link => Role::Link,
            What::Tab(_) => Role::Tab,
            What::Field { .. } => Role::Field,
            _ => return None,
        })
    }

    /// The words beside its name. What is in a hidden field stays there.
    pub fn note(&self) -> &str {
        match &self.what {
            What::Row { note, .. } | What::Tile { note, .. } | What::Pick { note, .. } | What::Voice { note, .. } | What::Switch(note) => note,
            What::Field { text, hidden: false, .. } => text,
            _ => "",
        }
    }

    /// Nothing else may lie on it.
    #[cfg(test)]
    pub(crate) fn is_solid(&self) -> bool {
        !matches!(self.what, What::Side | What::Group | What::Ground | What::Line | What::Track | What::Thumb { .. } | What::Bar | What::Veil | What::Sheet)
    }
}

/// Puts one thing after the other on a window.
pub(crate) struct Sheet<'a> {
    pub p: &'a Painter,
    pub items: Vec<Item>,
    pub clip: Option<Area>,
}

impl Sheet<'_> {
    pub fn size(&self, text: &str, style: Style) -> (f32, f32) {
        self.p.text(text, style).map_or((0.0, 0.0), |t| (t.wide, t.high))
    }

    pub fn put(&mut self, area: Area, what: What, name: &str, act: Option<Act>) -> &mut Item {
        self.items.push(Item { area, name: name.to_string(), act, on: false, behind: false, what, clip: self.clip });
        self.items.last_mut().expect("it was just put there")
    }

    pub fn text(&mut self, text: &str, (x, y): (f32, f32), style: Style, strength: f32) -> (f32, f32) {
        let (w, h) = self.size(text, style);
        self.put((x, y, w, h), What::Text(style, strength), text, None);
        (w, h)
    }

    /// The same in the middle of some height. Returns its width.
    pub fn text_in(&mut self, text: &str, (x, y, w, h): Area, style: Style, strength: f32) -> f32 {
        let style = if style.lines > 1 { style } else { style.within(w) };
        let high = self.size(text, style).1;
        self.text(text, (x, y + (h - high) / 2.0), style, strength).0
    }

    /// With its middle there. Returns its height.
    pub fn text_mid(&mut self, text: &str, (x, y): (f32, f32), style: Style, strength: f32) -> f32 {
        let w = self.size(text, style).0;
        self.text(text, (x - w / 2.0, y), style, strength).1
    }

    /// A few lines with their middle there, all of them about equally wide.
    /// Returns their height.
    pub fn lines_mid(&mut self, text: &str, (x, y): (f32, f32), style: Style, room: f32) -> f32 {
        let split = |room: f32| {
            let mut lines = vec![String::new()];
            for w in text.split(' ') {
                let last = lines.last_mut().expect("there is always one");
                let more = if last.is_empty() { w.to_string() } else { format!("{last} {w}") };
                if last.is_empty() || self.size(&more, style).0 <= room { *last = more } else { lines.push(w.into()) }
            }
            lines
        };
        let mut lines = split(room);
        let mut less = room;
        while less > 60.0 {
            less -= 10.0;
            let new = split(less);
            if new.len() > lines.len() {
                break;
            }
            lines = new;
        }
        lines.iter().fold(0.0, |high, l| high + self.text_mid(l, (x, y + high), style, SECOND))
    }

    /// The ground of some rows and the lines between them. Returns the rows.
    pub fn group(&mut self, (x, y, w): (f32, f32, f32), rows: &[f32]) -> Vec<Area> {
        self.put((x, y, w, rows.iter().sum()), What::Group, "", None);
        let mut at = y;
        let mut all = Vec::new();
        for (i, h) in rows.iter().enumerate() {
            if i > 0 {
                self.put((x + INSET, at, w - 2.0 * INSET, 1.0), What::Line, "", None);
            }
            all.push((x, at, w, *h));
            at += h;
        }
        all
    }

    /// What stands above a group, and below it. They return their height.
    pub fn head(&mut self, text: &str, (x, y): (f32, f32)) -> f32 {
        self.text(text, (x + 4.0, y), HEAD, SECOND).1 + 8.0
    }

    pub fn foot(&mut self, text: &str, (x, y, w): (f32, f32, f32), lines: usize) -> f32 {
        self.text(text, (x + INSET, y + 8.0), SMALL.wrapped(w - 2.0 * INSET, lines), SECOND).1 + 8.0
    }

    /// The name of a row, and below it what it is about. `end` is where its
    /// controls begin.
    pub fn label(&mut self, name: &str, note: &str, (x, y, _, h): Area, end: f32) {
        let room = end - x - INSET - 12.0;
        let one = self.size(name, LABEL).1;
        let two = if note.is_empty() { 0.0 } else { self.size(note, SMALL).1 };
        let top = y + (h - one - two) / 2.0;
        self.text(name, (x + INSET, top), LABEL.within(room), FIRST);
        if !note.is_empty() {
            self.text(note, (x + INSET, top + one), SMALL.within(room), SECOND);
        }
    }

    /// Returns its width. With `right`, `x` is where it ends. `y` is its middle.
    pub fn button(&mut self, name: &str, x: f32, y: f32, right: bool, what: What, act: Option<Act>) -> f32 {
        let (main, sign) = match what {
            What::Button { main, sign } => (main, sign),
            _ => (false, None),
        };
        let h = if main { MAIN } else { PLAIN_BUTTON };
        let w = (self.size(name, CONTROL).0 + if main { 40.0 } else { 26.0 } + if sign.is_some() { 18.0 } else { 0.0 }).ceil();
        self.put((if right { x - w } else { x }, y - h / 2.0, w, h), What::Button { main, sign }, name, act);
        w
    }

    /// A page in the web that ends at `end`. Returns its width.
    pub fn link(&mut self, name: &str, end: f32, y: f32, act: Act) -> f32 {
        let w = (self.size(name, CONTROL).0 + 24.0).ceil();
        self.put((end - w, y - 12.0, w, 24.0), What::Link, name, Some(act));
        w
    }

    /// Names beside each other, of which one is chosen. Returns the width. With
    /// `right`, `x` is where it ends. `y` is its middle.
    pub fn segments(&mut self, all: &[(&str, Act, bool)], x: f32, y: f32, right: bool, most: f32) -> f32 {
        let bare: f32 = all.iter().map(|(n, ..)| self.size(n, CONTROL).0).sum();
        let n = all.len() as f32;
        // They stand closer together where there is little room.
        let air = ((most - 4.0 - bare) / n).clamp(8.0, 28.0);
        let wide = bare + n * air + 4.0;
        self.segments_in(all, (if right { x - wide } else { x }, y - SEGMENTS / 2.0, wide, SEGMENTS));
        wide
    }

    /// The same, but it fills this place.
    pub fn segments_in(&mut self, all: &[(&str, Act, bool)], track: Area) {
        let bare: Vec<f32> = all.iter().map(|(n, ..)| self.size(n, CONTROL).0).collect();
        let (sum, n) = (bare.iter().sum::<f32>(), all.len() as f32);
        // All of them are equally wide, if there is room for that.
        let same = (track.2 - 4.0) / n;
        let bare = if bare.iter().all(|w| w + 28.0 <= same) { vec![same; all.len()] } else { bare };
        let air = (track.2 - 4.0 - sum.max(bare.iter().sum())) / n;
        self.put(track, What::Track, "", None);
        let mut at = track.0 + 2.0;
        let mut areas = Vec::new();
        for w in bare {
            areas.push((at, track.1 + 2.0, w + air, track.3 - 4.0));
            at += w + air;
        }
        if let Some(i) = all.iter().position(|a| a.2) {
            self.put(areas[i], What::Thumb { kind: discriminant(&all[i].1), track, solid: true }, "", None);
        }
        for ((name, act, on), area) in all.iter().zip(areas) {
            self.put(area, What::Segment, name, Some(act.clone())).on = *on;
        }
    }
}

/// What the mouse and the keyboard are at.
pub(crate) struct Touch<'a> {
    pub hover: Option<&'a Act>,
    pub pressed: Option<&'a Act>,
    /// Only while it has to be seen.
    pub focus: Option<&'a Act>,
}

/// How far something is on its way to being touched, and to being chosen.
struct Level {
    act: Act,
    hover: f32,
    on: f32,
}

/// Where the ground of the chosen one is, and how quickly it moves.
struct Slide {
    kind: Discriminant<Act>,
    track: Area,
    x: (f32, f32),
    y: (f32, f32),
    wide: (f32, f32),
}

impl Slide {
    /// `y` counts from its track, which may be on a page that is moved.
    fn at(kind: Discriminant<Act>, track: Area, area: Area) -> Self {
        Self { kind, track, x: (area.0, 0.0), y: (area.1 - track.1, 0.0), wide: (area.2, 0.0) }
    }
}

/// A spring that comes to rest without swinging.
fn spring((at, speed): (f32, f32), to: f32, step: f32, time: f32) -> (f32, f32) {
    let w = TAU / time;
    let far = at - to;
    let (k, e) = ((speed + w * far) * step, (-w * step).exp());
    if far.abs() < 0.05 && speed.abs() < 1.0 { (to, 0.0) } else { (to + (far + k) * e, (speed - w * k) * e) }
}

/// Paints the parts of one window.
pub(crate) struct Skin {
    pub painter: Painter,
    pub tone: Tone,
    pub scale: f32,
    pub size: (f32, f32),
    radius: f32,
    levels: Vec<Level>,
    slides: Vec<Slide>,
    shade: Vec<u32>,
    ink: Picture,
    /// What there was before, how much of the new is seen, and from how far to
    /// the right on it is something else.
    last: Option<(Picture, f32, f32)>,
    pub stale: bool,
    pub blink: f32,
    /// For what goes on for as long as one waits.
    time: f32,
    /// So long she still speaks in the picture of an answer, and how that looks.
    speaks: (f32, bool, bool),
    shake: f32,
}

/// Then the picture of an answer comes to rest.
const SPEAKS: f32 = 5.0;

impl Skin {
    pub fn new(scale: f32, size: (f32, f32), radius: f32) -> Result<Self> {
        let mut skin = Self {
            painter: Painter::new()?, tone: Tone::Dark, scale, size, radius, levels: Vec::new(), slides: Vec::new(), shade: Vec::new(), ink: Picture::default(), last: None, stale: true, blink: 0.0,
            time: 0.0, speaks: (0.0, false, false), shake: 0.0,
        };
        skin.fit(scale, size);
        Ok(skin)
    }

    /// The edges are always between two points of the screen, or they would be
    /// blurred.
    pub fn fit(&mut self, scale: f32, size: (f32, f32)) {
        let whole = |v: f32| (v * scale).floor() / scale;
        (self.scale, self.size) = (scale, (whole(size.0), whole(size.1)));
        (self.shade, self.ink, self.last, self.stale) = (Vec::new(), Picture::default(), None, true);
        self.slides.clear();
    }

    fn corner(&self) -> usize {
        (AROUND * self.scale).round() as usize
    }

    fn inside(&self) -> (usize, usize) {
        ((self.size.0 * self.scale).round() as usize, (self.size.1 * self.scale).round() as usize)
    }

    /// The size of the picture in points, with the shadow around the window.
    pub fn points(&self) -> (usize, usize) {
        let (w, h) = self.inside();
        (w + 2 * self.corner(), h + 2 * self.corner())
    }

    /// A point of the picture, as a place in the window.
    pub fn place(&self, x: i32, y: i32) -> (f32, f32) {
        let part = |v: i32| (v as f32 + 0.5 - self.corner() as f32) / self.scale;
        (part(x), part(y))
    }

    /// Where something is in the picture, from the left, top, right and bottom,
    /// and whether it can be seen at all.
    pub fn spot(&self, i: &Item) -> ((i32, i32, i32, i32), bool) {
        let (a, c) = (i.area, i.clip.unwrap_or((0.0, 0.0, self.size.0, self.size.1)));
        let (from, to) = ((a.0.max(c.0), a.1.max(c.1)), ((a.0 + a.2).min(c.0 + c.2), (a.1 + a.3).min(c.1 + c.3)));
        let at = |v: f32| (v * self.scale).round() as i32 + self.corner() as i32;
        let seen = from.0 < to.0 && from.1 < to.1;
        let (from, to) = if seen { (from, to) } else { ((a.0, a.1), (a.0 + a.2, a.1 + a.3)) };
        ((at(from.0), at(from.1), at(to.0), at(to.1)), seen)
    }

    /// What is seen now goes over into what comes next, to the right of this.
    pub fn cross(&mut self, from: f32) {
        if self.ink.wide > 1 {
            (self.last, self.stale) = (Some((std::mem::take(&mut self.ink), 0.0, from)), true);
        }
    }

    pub fn shake(&mut self) {
        self.shake = SHAKE;
    }

    /// So far something is to the side that shakes its head.
    pub fn shaken(&self) -> f32 {
        let part = self.shake / SHAKE;
        (part * 3.0 * TAU).sin() * 5.0 * part
    }

    /// Go on by so many seconds. True while something moves.
    pub fn go_on(&mut self, items: &[Item], touch: &Touch, step: f32) -> bool {
        let part = |time: f32| 1.0 - (-step / time).exp();
        let mut moves = false;
        let mut toward = |now: &mut f32, to: f32, time: f32| {
            let far = to - *now;
            *now = if far.abs() < 0.01 { to } else { *now + far * part(time) };
            moves |= far != 0.0;
        };
        // What has just appeared is at once as it should be.
        self.levels.retain(|l| items.iter().any(|i| i.act.as_ref() == Some(&l.act)));
        for i in items {
            let Some(act) = &i.act else { continue };
            let hover = f32::from(touch.hover == Some(act));
            match self.levels.iter_mut().find(|l| l.act == *act) {
                Some(l) => {
                    toward(&mut l.hover, hover, 0.05);
                    toward(&mut l.on, f32::from(i.on), 0.06);
                }
                None => self.levels.push(Level { act: act.clone(), hover: 0.0, on: f32::from(i.on) }),
            }
        }
        let thumbs: Vec<_> = items.iter().filter_map(|i| if let What::Thumb { kind, track, .. } = i.what { Some((kind, track, i.area)) } else { None }).collect();
        self.slides.retain(|s| thumbs.iter().any(|t| t.0 == s.kind));
        for (kind, track, area) in thumbs {
            match self.slides.iter_mut().find(|s| s.kind == kind) {
                Some(s) if (s.track.0, s.track.2) == (track.0, track.2) => {
                    let old = (s.x, s.y, s.wide);
                    (s.x, s.y, s.wide) = (spring(s.x, area.0, step, 0.30), spring(s.y, area.1 - track.1, step, 0.30), spring(s.wide, area.2, step, 0.30));
                    moves |= old != (s.x, s.y, s.wide);
                }
                Some(s) => *s = Slide::at(kind, track, area),
                None => self.slides.push(Slide::at(kind, track, area)),
            }
        }
        if let Some((_, seen, _)) = &mut self.last {
            *seen += step / CROSS;
            moves = true;
            if *seen >= 1.0 {
                self.last = None;
            }
        }
        if self.shake > 0.0 {
            (self.shake, moves) = ((self.shake - step).max(0.0), true);
        }
        let answer = items.iter().find_map(|i| if let What::Answer { voice, text } = i.what { Some((voice, text)) } else { None }).unwrap_or_default();
        if (self.speaks.1, self.speaks.2) != answer {
            self.speaks = (if answer.0 { SPEAKS } else { 0.0 }, answer.0, answer.1);
        }
        self.speaks.0 = (self.speaks.0 - step).max(0.0);
        if self.speaks.0 > 0.0 || items.iter().any(|i| matches!(i.what, What::Busy)) {
            (self.time, moves) = ((self.time + step) % 60.0, true);
        }
        self.stale |= moves;
        moves
    }

    /// Paint all of it. There are `stride` points in a line of `out`.
    pub fn paint(&mut self, items: &[Item], touch: &Touch, out: &mut [u32], stride: usize) -> Result<()> {
        let ((wide, high), (w, h), corner) = (self.points(), self.inside(), self.corner());
        if self.shade.len() != wide * high {
            self.shade = shadow((wide, high), corner, (w, h), self.scale, self.radius);
        }
        if std::mem::take(&mut self.stale) || self.ink.wide != w {
            self.ink = self.painter.picture(w, h, self.scale, |b| {
                let all = (0.0, 0.0, self.size.0, self.size.1);
                b.fill(all, self.radius, self.tone.paper(1.0));
                // Nothing covers how far a list has been moved.
                let is_bar = |i: &&Item| i.what == What::Bar;
                for i in items.iter().filter(|i| !is_bar(i)).chain(items.iter().filter(is_bar)) {
                    match i.clip {
                        Some(clip) => b.within(clip, |b| self.draw(b, i, touch)),
                        None => self.draw(b, i, touch),
                    }
                }
                b.edge(all, self.radius, self.thin(), self.tone.ink(LINE));
            })?;
        }
        for (to, from) in out.chunks_mut(stride).zip(self.shade.chunks(wide)) {
            to[..wide].copy_from_slice(from);
        }
        let last = self.last.as_ref().filter(|(p, ..)| (p.wide, p.high) == (w, h));
        for (y, line) in self.ink.points.chunks(w).enumerate() {
            let row = &mut out[(corner + y) * stride + corner..][..w];
            match last {
                Some((old, seen, from)) => {
                    let part = (seen * seen * (3.0 - 2.0 * seen) * 256.0) as u32;
                    let same = ((from * self.scale).round() as usize).min(w);
                    row.iter_mut().zip(line).zip(&old.points[y * w..]).enumerate().for_each(|(x, ((to, &new), &old))| *to = over(if x < same { new } else { mix(old, new, part) }, *to));
                }
                None => row.iter_mut().zip(line).for_each(|(to, &new)| *to = over(new, *to)),
            }
        }
        Ok(())
    }

    /// The thinnest line that is one or more whole points of the screen.
    fn thin(&self) -> f32 {
        self.scale.floor().max(1.0) / self.scale
    }

    /// The text of a field, and how far it is moved to the left.
    fn line(&self, i: &Item) -> Option<(Text, f32, f32)> {
        let What::Field { text, hidden, sign, caret, .. } = &i.what else { return None };
        let shown = if *hidden { "\u{2022}".repeat(text.encode_utf16().count()) } else { text.clone() };
        let t = self.painter.text(&shown, Style::line(14.0)).ok()?;
        let (begin, room) = field_room(i.area, sign.is_some());
        let left = (caret.map_or(0.0, |c| t.x(c.1)) + 2.0 - room).max(0.0);
        Some((t, begin, left))
    }

    /// Which place in the text of a field somebody has clicked on.
    pub fn letter(&self, i: &Item, x: f32) -> usize {
        self.line(i).map_or(0, |(t, begin, left)| t.at(x - begin + left, 5.0))
    }

    fn draw(&self, b: &Brush, i: &Item, touch: &Touch) {
        let (a, ink) = (i.area, |s: f32| self.tone.ink(s));
        let middle = a.1 + a.3 / 2.0;
        let text = |t: &str, style: Style| self.painter.text(t, style).ok();
        let write = |t: &str, x: f32, style: Style, strength: f32| {
            if let Some(t) = text(t, style) {
                b.text(&t, x, middle - t.high / 2.0, ink(strength));
            }
        };
        // So strong on a ground that is so strong itself. It is one colour without
        // opacity, because rounding two of them would give it a tint.
        let solid = |below: f32, s: f32| self.tone.solid(1.0 - (1.0 - below) * (1.0 - s));
        let is = |act: Option<&Act>| act.is_some() && act == i.act.as_ref();
        let level = self.levels.iter().find(|l| Some(&l.act) == i.act.as_ref());
        let (hover, on) = level.map_or((0.0, f32::from(i.on)), |l| (l.hover, l.on));
        let (works, pressed) = (i.act.is_some(), is(touch.pressed) && is(touch.hover));
        // What the ring of the keyboard goes around, and with how much air.
        let (mut around, mut round, mut air) = (a, INNER, 2.0);
        match &i.what {
            What::Text(style, strength) => {
                if let Some(t) = text(&i.name, *style) {
                    b.text(&t, a.0, a.1, ink(*strength));
                }
            }
            What::Glyph(g, size, strength) => b.glyph(*g, a.0 + a.2 / 2.0, middle, *size, ink(*strength)),
            What::Mark(hole) => b.mark(a.0 + a.2 / 2.0, middle, a.3, 0.0, *hole, None, ink(FIRST)),
            What::Side => {
                // Its left corners are those of the window.
                b.within(a, |b| b.fill((a.0, a.1, a.2 + 40.0, a.3), self.radius, solid(0.0, SIDE)));
            }
            What::Group => b.fill(a, GROUPED, solid(0.0, GROUP)),
            What::Line => {
                let at = |v: f32| (v * self.scale).round() / self.scale;
                let flat = a.2 >= a.3;
                b.fill(if flat { (a.0, at(a.1), a.2, self.thin()) } else { (at(a.0), a.1, self.thin(), a.3) }, 0.0, ink(LINE));
            }
            What::Bar => b.fill(a, a.2 / 2.0, ink(HOVER)),
            What::Row { lead, note, sign, on: ground } => {
                let (list, menu) = (*ground == On::Group, *ground == On::Menu);
                around = if list { (a.0 + 4.0, a.1 + 4.0, a.2 - 8.0, a.3 - 8.0) } else { a };
                air = if menu { -2.0 } else { 0.0 };
                // In a menu, the mouse has no time to wait for anything.
                let chosen = if menu { BUTTON * f32::from(i.on) } else { 0.0 };
                let below = if list { GROUP } else { 0.0 };
                let strength = (chosen + GROUP * hover * (1.0 - on)).max(if pressed { if menu { HOVER } else { BUTTON } } else { 0.0 });
                if strength > 0.0 {
                    b.fill(around, round, solid(below, strength));
                }
                let inset = if list { INSET } else { 12.0 };
                let (mut x, mut end) = (a.0 + inset, a.0 + a.2 - inset);
                let strength = if works || !menu { FIRST } else { THIRD };
                if let Some(g) = lead {
                    b.glyph(*g, x + 9.0, middle, 18.0, ink(strength));
                    x += 30.0;
                }
                if let Some(g) = sign {
                    // The tick of a list is there for the chosen one only.
                    let there = if *g == Glyph::Check && list { on } else { 1.0 };
                    b.glyph(*g, end - 8.0, middle, if *g == Glyph::Check { 18.0 } else { 16.0 }, ink(there * if *g == Glyph::Check { FIRST } else { SECOND }));
                    end -= 28.0;
                }
                if let Some(t) = (!note.is_empty()).then(|| text(note, SMALL.within(a.2 * 0.45))).flatten() {
                    b.text(&t, end - t.wide, middle - t.high / 2.0, ink(SECOND));
                    end -= t.wide + 12.0;
                }
                let style = if list { LABEL } else { Style::line(14.0) };
                write(&i.name, x, style.within(end - x), strength);
            }
            What::Switch(note) => {
                let (w, h) = SWITCH;
                let at = (a.0 + a.2 - w - 14.0, middle - h / 2.0, w, h);
                let part = if works { 1.0 } else { 0.45 };
                let track = BUTTON + (HOVER - BUTTON) * hover;
                b.fill(at, h / 2.0, ink((track + (FIRST - track) * on) * part));
                // The knob becomes a hole in the ink.
                let (from, to) = (self.tone.solid(SECOND), self.tone.paper(1.0));
                let knob: Color = std::array::from_fn(|k| (from[k] + (to[k] - from[k]) * on) * if k == 3 { part } else { 1.0 });
                b.dot(at.0 + h / 2.0 + (w - h) * on, middle, h / 2.0 - 3.0, knob);
                let room = at.0 - a.0 - 2.0 * INSET;
                if let (Some(one), Some(two)) = (text(&i.name, LABEL.within(room)), text(note, SMALL.within(room))) {
                    let two_high = if note.is_empty() { 0.0 } else { two.high };
                    let top = middle - (one.high + two_high) / 2.0;
                    b.text(&one, a.0 + INSET, top, ink(if works { FIRST } else { SECOND }));
                    if !note.is_empty() {
                        b.text(&two, a.0 + INSET, top + one.high, ink(SECOND));
                    }
                }
                (around, round) = (at, h / 2.0);
            }
            What::Button { main, sign } => {
                round = a.3 / 2.0;
                let (ground, word) = match (main, works) {
                    (true, true) => (ink(if pressed { 0.72 } else { FIRST - 0.14 * hover }), self.tone.paper(1.0)),
                    (_, false) => (ink(GROUP), ink(THIRD)),
                    _ => (ink(if pressed { 0.28 } else { BUTTON + (HOVER - BUTTON) * hover }), ink(FIRST)),
                };
                b.fill(a, round, ground);
                if let Some(t) = text(&i.name, if a.3 > MAIN { STRONG } else { CONTROL }) {
                    // The large one has more room for its sign.
                    let large = a.3 > MAIN;
                    let more = if sign.is_none() { 0.0 } else if large { 29.0 } else { 18.0 };
                    let x = a.0 + (a.2 - t.wide - more) / 2.0;
                    if let Some(g) = sign {
                        b.glyph(*g, x + if large { 9.0 } else { 6.0 }, middle, if large { 21.0 } else { 16.0 }, word);
                    }
                    b.text(&t, x + more, middle - t.high / 2.0, word);
                }
            }
            What::Tile { sign, note, state } => {
                round = GROUPED;
                b.fill(a, round, solid(0.0, if pressed { HOVER } else { GROUP + (BUTTON - GROUP) * hover }));
                if i.on {
                    b.edge(a, round, 1.5, ink(FIRST));
                }
                match sign {
                    Some(g) => {
                        b.glyph(*g, a.0 + 20.0 + 18.0, middle, 36.0, ink(FIRST));
                        let room = a.2 - 76.0 - 40.0;
                        if let (Some(one), Some(two)) = (text(&i.name, NAME.within(room)), text(note, SMALL.within(room))) {
                            let top = middle - (one.high + two.high) / 2.0;
                            b.text(&one, a.0 + 74.0, top, ink(FIRST));
                            b.text(&two, a.0 + 74.0, top + one.high, ink(SECOND));
                        }
                        b.glyph(if i.on { Glyph::Check } else { Glyph::Right }, a.0 + a.2 - 24.0, middle, 18.0, ink(if i.on { FIRST } else { SECOND }));
                    }
                    None => {
                        let more = if state.is_some() { 20.0 } else { 0.0 };
                        let room = a.2 - 12.0 - more;
                        // In a small window, a long name is written smaller.
                        let whole = |size| text(&i.name, Style::line(size).strong()).filter(|t| t.wide <= room);
                        if let Some(t) = whole(14.0).or_else(|| whole(12.5)).or_else(|| text(&i.name, Style::line(12.5).strong().within(room))) {
                            let x = a.0 + (a.2 - t.wide - more) / 2.0;
                            b.text(&t, x, middle - t.high / 2.0, ink(FIRST));
                            if let Some(g) = state {
                                b.glyph(*g, x + t.wide + 13.0, middle, if *g == Glyph::Check { 16.0 } else { 14.0 }, ink(if matches!(g, Glyph::Key | Glyph::Person) { SECOND } else { FIRST }));
                            }
                        }
                    }
                }
            }
            What::Pick { sign, note } => {
                round = GROUPED;
                b.fill(a, round, solid(0.0, if pressed { HOVER } else { GROUP + (BUTTON - GROUP) * hover }));
                if i.on {
                    b.edge(a, round, 1.5, ink(FIRST));
                }
                let mut left = a.0 + INSET;
                if let Some(g) = sign {
                    b.glyph(*g, left + 10.0, middle, 20.0, ink(SECOND + (FIRST - SECOND) * on.max(hover)));
                    left += 32.0;
                    write(&i.name, left, Style::line(14.0).strong().within(a.0 + a.2 - left - 8.0), FIRST);
                } else {
                    let room = a.2 - 12.0;
                    let name = Style::line(14.0).strong().within(room);
                    if let (Some(one), Some(two)) = (text(&i.name, name), text(note, Style::line(12.0).within(room))) {
                        let (more, load) = if note.is_empty() { (0.0, 0.0) } else { (two.high, 14.0) };
                        let top = middle - (one.high + more) / 2.0;
                        b.text(&one, a.0 + (a.2 - one.wide) / 2.0, top, ink(if note.is_empty() { FIRST } else { SECOND }));
                        if !note.is_empty() {
                            let x = a.0 + (a.2 - two.wide - load) / 2.0;
                            b.glyph(Glyph::Download, x + 5.0, top + one.high + two.high / 2.0, 12.0, ink(SECOND));
                            b.text(&two, x + load, top + one.high, ink(SECOND));
                        }
                    }
                }
            }
            What::Voice { note, deep } => {
                round = GROUPED;
                b.fill(a, round, solid(0.0, if pressed { HOVER } else { GROUP + (BUTTON - GROUP) * hover }));
                if i.on {
                    b.edge(a, round, 1.5, ink(FIRST));
                }
                let left = a.0 + 20.0;
                // Long, even waves for a deep voice, and lively ones for a high one.
                const DEEP: [f32; 14] = [0.10, 0.28, 0.60, 0.88, 1.0, 0.86, 0.52, 0.22, 0.34, 0.62, 0.74, 0.56, 0.28, 0.10];
                const HIGH: [f32; 14] = [0.14, 0.44, 0.22, 0.70, 0.36, 0.92, 0.50, 0.78, 0.30, 0.62, 0.86, 0.34, 0.48, 0.16];
                let bars = if *deep { DEEP } else { HIGH };
                let begin = a.0 + a.2 - 20.0 - bars.len() as f32 * 5.0;
                for (k, high) in bars.into_iter().map(|v| 3.0 + 31.0 * v).enumerate() {
                    b.fill((begin + k as f32 * 5.0, middle - high / 2.0, 2.5, high), 1.25, ink(THIRD + (FIRST - THIRD) * on.max(hover * 0.6)));
                }
                let room = begin - left - 12.0;
                if let (Some(one), Some(two)) = (text(&i.name, NAME.within(room)), text(note, SMALL.within(room))) {
                    let top = middle - (one.high + two.high) / 2.0;
                    b.text(&one, left, top, ink(FIRST));
                    b.text(&two, left, top + one.high, ink(SECOND));
                }
            }
            // Both looks get darker behind a sheet.
            What::Veil => b.fill(a, self.radius, [0.0, 0.0, 0.0, if self.tone == Tone::Dark { 0.55 } else { 0.32 }]),
            What::Sheet => {
                b.glow((a.0, a.1 + 6.0, a.2, a.3), WINDOW, 28.0, [0.0, 0.0, 0.0, 0.10]);
                b.fill(a, WINDOW, self.tone.paper(1.0));
                b.edge(a, WINDOW, self.thin(), ink(HOVER));
            }
            What::Sign(g) => {
                round = a.3 / 2.0;
                b.fill(a, round, ink(if pressed { 0.28 } else { GROUP + (HOVER - GROUP) * hover }));
                b.glyph(*g, a.0 + a.2 / 2.0, middle, a.3 * 0.6, ink(SECOND + (FIRST - SECOND) * hover));
            }
            What::Bare(g) => {
                round = a.3 / 2.0;
                b.fill(a, round, ink(if pressed { HOVER } else { BUTTON * hover }));
                b.glyph(*g, a.0 + a.2 / 2.0, middle, a.3 * 0.6, ink(SECOND + (FIRST - SECOND) * hover));
            }
            What::Ground => {
                around = (a.0 + 4.0, a.1 + 4.0, a.2 - 8.0, a.3 - 8.0);
                air = 0.0;
                if pressed || hover > 0.0 {
                    b.fill(around, round, solid(GROUP, if pressed { BUTTON } else { GROUP * hover }));
                }
            }
            What::Link => {
                if let Some(t) = text(&i.name, CONTROL) {
                    let y = middle - t.high / 2.0;
                    b.text(&t, a.0, y, ink(FIRST));
                    b.glyph(Glyph::Out, a.0 + t.wide + 15.0, middle, 15.0, ink(SECOND + (FIRST - SECOND) * hover));
                }
            }
            What::Tab(g) => {
                (round, air) = (10.0, -2.0);
                b.fill(a, round, ink(GROUP * hover * (1.0 - on)));
                let strength = SECOND + (FIRST - SECOND) * on.max(hover);
                b.glyph(*g, a.0 + 22.0, middle, 20.0, ink(strength));
                write(&i.name, a.0 + 44.0, if i.on { TAB.strong() } else { TAB }, strength);
            }
            What::Track => b.fill(a, a.3 / 2.0, ink(BUTTON)),
            What::Thumb { kind, solid, track } => {
                let s = self.slides.iter().find(|s| s.kind == *kind);
                let a = s.map_or(a, |s| (s.x.0, track.1 + s.y.0, s.wide.0, a.3));
                if *solid {
                    b.glow((a.0, a.1 + 1.0, a.2, a.3), a.3 / 2.0, 4.0, [0.0, 0.0, 0.0, 0.16]);
                    b.fill(a, a.3 / 2.0, self.tone.paper(1.0));
                    b.edge(a, a.3 / 2.0, self.thin(), ink(LINE));
                } else {
                    b.fill(a, 10.0, ink(BUTTON));
                }
            }
            What::Segment => {
                (round, air) = (a.3 / 2.0, 0.0);
                if let Some(t) = text(&i.name, if i.on { CONTROL } else { Style { weight: crate::paint::Weight::Plain, ..CONTROL } }) {
                    b.text(&t, a.0 + (a.2 - t.wide) / 2.0, middle - t.high / 2.0, ink(SECOND + (FIRST - SECOND) * on.max(hover)));
                }
            }
            What::Field { example, text: typed, sign, caret, .. } => {
                round = if sign.is_some() { a.3 / 2.0 } else { 10.0 };
                // To find something is above a list, and the others are in a row.
                b.fill(a, round, solid(if sign.is_some() { 0.0 } else { GROUP }, GROUP + (BUTTON - GROUP) * hover * f32::from(caret.is_none())));
                if let Some(g) = sign {
                    b.glyph(*g, a.0 + 17.0, middle, 16.0, ink(SECOND));
                }
                let Some((t, begin, left)) = self.line(i) else { return };
                let room = field_room(a, sign.is_some()).1;
                if typed.is_empty() {
                    write(example, begin + if caret.is_some() { 3.0 } else { 0.0 }, Style::line(14.0).within(room), THIRD);
                }
                let y = middle - t.high / 2.0;
                b.within((begin - 2.0, a.1, room + 6.0, a.3), |b| {
                    let (from, to) = caret.map_or((0, 0), |c| (c.0.min(c.1), c.0.max(c.1)));
                    if from < to {
                        let (start, end) = (t.x(from), t.x(to));
                        b.fill((begin + start - left, y, end - start, t.high), 3.0, ink(HOVER));
                    }
                    b.text(&t, begin - left, y, ink(FIRST));
                    if let Some(c) = caret.filter(|_| self.blink < BLINK) {
                        b.fill((begin + t.x(c.1) - left, y + 1.0, 1.5, t.high - 2.0), 0.75, ink(FIRST));
                    }
                });
                if caret.is_some() {
                    b.edge(a, round, 2.0, ink(FIRST));
                }
                return;
            }
            What::Dots(all, now) => {
                let wide = |k: usize| if k == *now { 18.0 } else { 6.0 };
                let mut x = a.0;
                for k in 0..*all {
                    b.fill((x, middle - 3.0, wide(k), 6.0), 3.0, ink(if k == *now { FIRST } else { HOVER }));
                    x += wide(k) + 6.0;
                }
            }
            What::Busy => {
                let (x, r) = (a.0 + a.2 / 2.0, a.2.min(a.3) / 2.0 - 1.0);
                let at = |k: usize| {
                    let turn = self.time * 1.1 * TAU + k as f32 / 24.0 * 0.7 * TAU;
                    (x + turn.cos() * r, middle + turn.sin() * r)
                };
                b.edge((x - r - 0.9, middle - r - 0.9, 2.0 * r + 1.8, 2.0 * r + 1.8), r + 0.9, 1.8, ink(LINE));
                b.stroke(&(0..=24).map(at).collect::<Vec<_>>(), 1.8, ink(FIRST));
            }
            What::Sample(look) => {
                let whole = a;
                let a = (a.0, a.1, a.2, a.3 - NAMED);
                (round, air, around) = (9.0, 5.0, a);
                sample(b, a, *look);
                if let Some(t) = text(&i.name, if i.on { SMALL.strong() } else { SMALL }) {
                    b.text(&t, a.0 + (a.2 - t.wide) / 2.0, whole.1 + whole.3 - t.high, ink(SECOND + (FIRST - SECOND) * on.max(hover)));
                }
                b.edge(a, round, self.thin(), ink(HOVER));
                if on > 0.0 {
                    let far = 3.0;
                    b.edge((a.0 - far, a.1 - far, a.2 + 2.0 * far, a.3 + 2.0 * far), round + far, 2.0, ink(on));
                } else if hover > 0.0 {
                    b.edge(a, round, 1.5, ink(SECOND * hover));
                }
            }
            What::Answer { voice, text: writes } => self.answer(b, a, *voice, *writes),
        }
        if is(touch.focus) {
            let far = air + 2.0;
            b.edge((around.0 - far, around.1 - far, around.2 + 2.0 * far, around.3 + 2.0 * far), round + far, 2.0, ink(FIRST));
        }
    }

    /// Her capsule while she answers.
    fn answer(&self, b: &Brush, a: Area, voice: bool, writes: bool) {
        let tone = self.tone;
        let style = Style::line(14.0);
        let words = self.painter.text("It is 21 degrees in Toronto.", style).ok().filter(|_| writes);
        const BARS: usize = 9;
        let bars = if voice { BARS as f32 * 5.0 } else { 0.0 };
        let wide = 48.0 + words.as_ref().map_or(0.0, |t| t.wide + 12.0) + bars + if voice { 12.0 } else { 0.0 } + 6.0;
        let (x, h) = (a.0 + (a.2 - wide) / 2.0, 44.0);
        let y = a.1 + (a.3 - h) / 2.0;
        b.glow((x, y + 3.0, wide, h), h / 2.0, 12.0, [0.0, 0.0, 0.0, 0.10]);
        b.fill((x, y, wide, h), h / 2.0, tone.paper(1.0));
        b.edge((x, y, wide, h), h / 2.0, self.thin(), tone.ink(HOVER));
        let loud = (self.speaks.0 / 0.6).min(1.0);
        b.mark(x + 24.0, y + h / 2.0 - 0.5, 20.0, 0.0, if voice { 1.0 + 0.2 * loud * (self.time * 5.0).sin() } else { 1.0 }, None, tone.ink(FIRST));
        let mut at = x + 48.0;
        if let Some(t) = words {
            b.text(&t, at, y + (h - t.high) / 2.0, tone.ink(FIRST));
            at += t.wide + 12.0;
        }
        for k in 0..if voice { BARS } else { 0 } {
            let t = self.time * 6.0 - k as f32 * 0.9;
            // At rest, one still sees that there is a voice.
            let wave = loud * (t.sin() * (t * 0.37 + 1.0).cos()).abs() + (1.0 - loud) * [0.2, 0.5, 0.3, 0.8, 1.0, 0.6, 0.9, 0.4, 0.2][k];
            let high = 4.0 + 14.0 * wave * (1.0 - (k as f32 / BARS as f32 - 0.5).abs());
            b.fill((at + k as f32 * 5.0, y + (h - high) / 2.0, 2.5, high), 1.25, tone.ink(FIRST));
        }
    }
}

/// Where the text of a field begins, and how much of it can be seen.
fn field_room(a: Area, sign: bool) -> (f32, f32) {
    let left = if sign { 32.0 } else { 14.0 };
    (a.0 + left, a.2 - left - 14.0)
}

/// A small screen with a window and her capsule on it, light or dark.
fn sample(b: &Brush, a: Area, look: Look) {
    let half = |b: &Brush, tone: Tone| {
        b.fill(a, 10.0, tone.solid(if tone == Tone::Dark { 0.30 } else { 0.16 }));
        let window = (a.0 + 12.0, a.1 + 8.0, a.2 - 24.0, a.3 - 29.0);
        b.fill(window, 4.0, tone.paper(1.0));
        for (k, w) in [0.34, 0.60, 0.48].into_iter().enumerate() {
            b.fill((window.0 + 7.0, window.1 + 6.0 + k as f32 * 6.0, window.2 * w, 3.0), 1.5, tone.ink(if k == 0 { SECOND } else { HOVER }));
        }
        let own = (a.0 + a.2 / 2.0 - 16.0, a.1 + a.3 - 15.0, 32.0, 10.0);
        b.fill(own, 5.0, tone.paper(1.0));
        b.dot(own.0 + 5.5, own.1 + 5.0, 2.0, tone.ink(FIRST));
        b.fill((own.0 + 11.0, own.1 + 3.75, 15.0, 2.5), 1.25, tone.ink(SECOND));
    };
    let (left, right) = ((a.0, a.1, a.2 / 2.0, a.3), (a.0 + a.2 / 2.0, a.1, a.2 / 2.0, a.3));
    match look {
        Look::Dark => half(b, Tone::Dark),
        Look::Light => half(b, Tone::Light),
        Look::Auto => {
            b.within(left, |b| half(b, Tone::Light));
            b.within(right, |b| half(b, Tone::Dark));
        }
    }
}

/// One large soft shadow around a window. There is nothing below the window.
fn shadow((wide, high): (usize, usize), corner: usize, (w, h): (usize, usize), scale: f32, radius: f32) -> Vec<u32> {
    // It lies a little lower, as if the light came from above.
    let (soft, low, dark) = (15.0, 14.0, 0.42);
    let half = (w as f32 / 2.0 / scale - radius, h as f32 / 2.0 / scale - radius);
    let middle = (wide as f32 / 2.0, high as f32 / 2.0);
    let far = |x: f32, y: f32| x.max(0.0).hypot(y.max(0.0)) + x.max(y).min(0.0) - radius;
    let mut out = vec![0u32; wide * high];
    for y in 0..high {
        let dy = (y as f32 + 0.5 - middle.1) / scale;
        for x in 0..wide {
            // The window covers this.
            if x > corner + 20 && x + corner + 20 < wide && y > corner + 20 && y + corner + 20 < high {
                continue;
            }
            let dx = ((x as f32 + 0.5 - middle.0) / scale).abs() - half.0;
            let below = far(dx, (dy - low).abs() - half.1);
            let edge = ((AROUND - far(dx, dy.abs() - half.1)) / 16.0).clamp(0.0, 1.0);
            let part = dark * edge / (1.0 + (below / soft * 1.7).exp());
            // What nobody can see must not take the clicks for the window behind.
            let a = (part * 255.0 + 0.5) as u32;
            out[y * wide + x] = if a < 4 { 0 } else { a << 24 };
        }
    }
    out
}

/// `ink` on top of something, both with their colours multiplied by the opacity.
fn over(ink: u32, below: u32) -> u32 {
    match ink >> 24 {
        255 => ink,
        0 => below,
        a => {
            let left = 256 - a - (a >> 7);
            let odd = ((below & 0x00FF_00FF) * left >> 8) & 0x00FF_00FF;
            let even = ((below >> 8 & 0x00FF_00FF) * left) & 0xFF00_FF00;
            ink + (odd | even)
        }
    }
}

/// So much of 256 is the second one.
fn mix(a: u32, b: u32, part: u32) -> u32 {
    let two = |a: u32, b: u32| (a & 0x00FF_00FF) * (256 - part) + (b & 0x00FF_00FF) * part;
    (two(a, b) >> 8 & 0x00FF_00FF) | (two(a >> 8, b >> 8) & 0xFF00_FF00)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn points_are_mixed_and_laid_on_each_other() {
        let (ink, half) = (0xFF10_2030, 0x8010_2030);
        assert_eq!((over(ink, 0xFFFF_FFFF), over(0, 0x1234_5678)), (ink, 0x1234_5678));
        let c = over(half, 0xFFFF_FFFF);
        assert!(c >> 24 >= 0xFE && (0x8E..=0x92).contains(&(c >> 16 & 255)), "{c:x}");
        assert_eq!((mix(ink, 0xFFFF_FFFF, 0), mix(0, ink, 256)), (ink, ink));
        assert_eq!(mix(0xFF00_0000, 0xFFFF_FFFF, 128) & 255, 127);
    }

    #[test]
    fn a_spring_comes_to_rest_without_swinging() {
        let mut s = (0.0, 0.0);
        let mut most = 0.0f32;
        let n = (0..400).find(|_| {
            s = spring(s, 100.0, 1.0 / 60.0, 0.30);
            most = most.max(s.0);
            s == (100.0, 0.0)
        });
        assert!(n.is_some_and(|n| (8..60).contains(&n)) && most <= 100.0, "{n:?} {most}");
    }

    #[test]
    fn the_shadow_ends_before_the_picture() {
        for scale in [1.0, 1.5] {
            let skin = Skin::new(scale, (300.0, 200.0), WINDOW).unwrap();
            let ((w, h), corner) = (skin.points(), skin.corner());
            let s = shadow((w, h), corner, skin.inside(), scale, WINDOW);
            let at = |x: usize, y: usize| s[y * w + x] >> 24;
            assert!((0..w).all(|x| at(x, 0) < 3 && at(x, h - 1) < 3) && (0..h).all(|y| at(0, y) < 3 && at(w - 1, y) < 3));
            // It is deeper below than above.
            assert!(at(w / 2, h - corner + 4) > 50 && at(w / 2, corner - 5) < at(w / 2, h - corner + 4) / 2);
        }
    }
}
