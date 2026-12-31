//! The loop: look at the screen, ask the AI, and run each step the moment it
//! has been written. Apps are opened while the user is still speaking.
//! Claude was the first AI here, so its name stands for all of them.
use crate::action::{Action, Button, Change, Line, Note, Place, Scanner, parse_line};
use crate::apps::{self, App};
use crate::brain::{self, Brain, Piece};
use crate::company::Mind;
use crate::draw::{Page, Shape, thin, walk};
use crate::early::{self, Early};
use crate::ground::{self, How};
use crate::lists::{self, Rows};
use crate::local::{self, At, Instant, What, Whose};
use crate::safety::{self, Verdict};
use crate::person::{self, Manner, Mood, Person};
use crate::tongue::{self, Tongue, hints::{self, Topic, about}};
use crate::stencils::{self, Dyes, Fill, Side, Stencil};
use crate::uia::{self, Canvas, Element, Hit, Snapshot, Uia, clip};
use crate::win::{self, Shot, Window};
use crate::wish::{self, Meant, Wish};
use crate::{cancel, hand, ink, input, keys, lookup, mend, ocr, pc, proof, sites, speech, steer, store, timers, trouble, voice};
use anyhow::{Context, Result, bail};
use std::cell::Cell;
use std::collections::VecDeque;
use std::time::{Duration, Instant as Clock};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::WindowsAndMessaging::{IsIconic, IsWindow, IsZoomed, SW_MAXIMIZE};

const MAX_TURNS: usize = 30;
/// So many shortcuts can be in one step.
const MOST_KEYS: usize = 20;
const MAX_STUCK: usize = 3;
/// A model that says that something is done, without a step, is told so this
/// often. Then the user hears the truth.
const MAX_REMINDERS: usize = 2;
/// Something that was clicked shows an effect within this time, if ever.
const EFFECT: Duration = Duration::from_millis(1200);
/// Claude is asked before a sentence has ended at most this often.
const MAX_GUESSES: usize = 3;
/// For this long after a company has said that there were too many questions,
/// it is not asked before a sentence has ended.
const LIMITED: Duration = Duration::from_secs(10 * 60);
/// How long to look for a control by its name, and the same in a window that
/// has only just opened.
const FIND: Duration = Duration::from_millis(1500);
const FIND_NEW: Duration = Duration::from_secs(6);
/// Something that shows no window for this long has failed to open.
const OPENING: Duration = Duration::from_secs(15);
/// Nothing of the reply is wanted, because the question has to be asked anew.
const ANEW: &str = "somebody else thinks from now on, or she talks in another way";
/// What the user has said so long ago still belongs to what they say now.
const LATELY: Duration = Duration::from_secs(150);
/// A model on this PC that has not said a word by then is still being loaded,
/// or somebody else needs the graphics card.
const SLOW: Duration = Duration::from_millis(2500);
/// By then a new window has finished loading.
const LOADING: Duration = Duration::from_secs(4);
/// What an app needs to react to a click or key before we type blindly, and a
/// web page before its list of controls is up to date.
const REACTION: Duration = Duration::from_millis(60);
const PAGE_REACTION: Duration = Duration::from_millis(200);
/// How long a box in Paint may take to fade away after its button was clicked.
const FADING: Duration = Duration::from_millis(600);
/// Reading a window that takes no longer than this is done again when needed.
const QUICK: Duration = Duration::from_millis(150);
/// What was read this recently is as good as new.
const FRESH: Duration = Duration::from_millis(300);
/// So many lines are read from a picture of a window.
const MOST_LINES: usize = 80;

/// The page Claude plans for when the real one is not known yet.
const PLANNED: Page = Page { height: 560.0 };
/// Longer texts are not read to see whether something has arrived in them.
const MOST: i32 = 20_000;
/// Mouse positions within a stroke: pixels apart, and milliseconds apart.
/// Faster than this, Paint loses corners.
const STRIDE: f64 = 60.0;
const PACE: u64 = 2;
/// A curve may be this many pixels away from where it should be. Nobody sees
/// that, and it takes a fraction of the positions.
const SLACK: f64 = 0.8;
/// Milliseconds that a drawing takes, if it is not a large one. Quicker than
/// this, it is there at once, and nobody has seen how it was made.
const SHOW: u64 = 1300;
/// Paint shows the tip of the brush under the pointer. It is this small, at
/// most, unless somebody has chosen a very thick one.
const TIP: i32 = 12;
const PAINT_HELP: &str = "It is Paint. Tools and colours can be clicked by name: Brushes, Pencil, Fill, Eraser; Black, Gray, Dark red, Red, Orange, Yellow, Green, Turquoise, Indigo, Purple, White, Light gray, Brown, Rose, Gold, Light yellow, Lime, Light turquoise, Blue-gray, Lavender.";

/// Progress, for whichever interface is showing it.
pub enum Event {
    /// The model has given the task a name of two to five words.
    Title(String),
    /// Something is about to open, perhaps while the user is still speaking.
    Opening(String),
    /// Claude describing what it is doing.
    Say(String),
    /// The same, but never spoken.
    Show(String),
    /// Something about the user was noted down, or crossed out.
    Remember(String),
    Forget(String),
    /// Work for a process that cannot touch the PC, and that answers the user itself.
    Helper { web: bool, task: String },
    /// A timer was set or ended, in words.
    Timer(String),
    /// Something about Autumn herself is to be changed.
    Wish(Wish),
    Step { what: String, ms: u128 },
    Problem(String),
    /// Waiting for the user to answer the approval box.
    Approval(String),
}

/// How a request ended.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reply {
    /// To be spoken and shown.
    pub say: String,
    /// Only to be shown.
    pub show: String,
}

impl Reply {
    fn show(text: impl Into<String>) -> Self {
        Self { show: text.into(), ..Self::default() }
    }

    /// Without a word or a step, the request was not meant for Autumn.
    pub fn is_empty(&self) -> bool {
        self.say.is_empty() && self.show.is_empty()
    }

    /// Everything there is to read, but nothing twice.
    pub fn text(&self) -> String {
        let (say, show) = (self.say.trim(), self.show.trim());
        let parts = if proof::is_repeated(show, say) { [say, ""] } else if proof::is_repeated(say, show) { ["", show] } else { [say, show] };
        parts.into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join("\n")
    }

    /// What of this is still to be told, so that the user gets one answer.
    pub fn once(mut self, told: Told) -> Self {
        // A few words that only say that it is done, or that somebody looks.
        let mere = |t: &str, most: usize| !t.contains('?') && !t.contains(char::is_numeric) && t.split_whitespace().count() <= most;
        // If they wanted more than one thing, a few words may be the answer to that.
        let few = if told.more { 0 } else { 12 };
        if let Some(why) = told.refused.filter(|_| mere(&self.say, few) && mere(&self.show, few)) {
            return Self::show(why);
        }
        if proof::is_repeated(&self.say, told.said) || told.helped && mere(&self.say, 8) {
            self.say.clear();
        }
        if proof::is_repeated(&self.show, told.said) {
            self.show.clear();
        }
        if let Some(own) = told.change.filter(|_| self.say.trim().is_empty()) {
            if mere(&self.show, few) || self.show == "Done." {
                self.show.clear();
            }
            self.say = own;
        }
        self
    }
}

/// What the user knows already when a request ends.
#[derive(Default)]
pub struct Told<'a> {
    /// What the model has said since its last step.
    pub said: &'a str,
    /// Her own words about a change of her manner, for which the model has found none.
    pub change: Option<String>,
    /// Why something about her could not be changed. They have heard that.
    pub refused: Option<String>,
    /// A helper gives the answer.
    pub helped: bool,
    /// They wanted something else as well.
    pub more: bool,
}

pub type Report = Box<dyn Fn(Event)>;
/// `true` if the sentence broke off, so that the user may just go on speaking.
pub type Ask = Box<dyn Fn(&str, bool) -> Option<String>>;

pub struct Agent {
    uia: Uia,
    brain: Brain,
    apps: Vec<App>,
    /// The terminal Autumn runs in. It never receives input.
    home: Option<HWND>,
    /// The window we are working in.
    target: Option<HWND>,
    /// The windows that were there at the last look. If one of them comes to
    /// the front, somebody has wanted that.
    known: Vec<HWND>,
    /// What Claude must know about the window that it works in now.
    turned: Option<String>,
    opening: Option<Opening>,
    /// Windows that Autumn opened, and the one that may still be loading.
    opened: Vec<HWND>,
    /// What she has drawn by heart, as long as its window is open.
    sketched: Vec<Sketched>,
    /// The last wishes for which she has drawn something, and whether this is one.
    made: Vec<Made>,
    making: bool,
    /// She has just drawn something, and now they want something else "instead".
    whole: bool,
    instead: bool,
    /// So often did the user have the mouse, or the time to do something, while
    /// she was drawing.
    turns: u32,
    /// She has written or marked something on the screen.
    inked: bool,
    young: Option<(HWND, Clock)>,
    /// When another page was called to the front of the browser: another tab, or
    /// a link in this one. Its list of controls is only then being made.
    leafed: Option<Clock>,
    /// When we last clicked or pressed a key.
    touched: Option<Clock>,
    /// A window whose document was found to be empty before we typed there.
    written: Option<HWND>,
    /// What was clicked in earlier replies to this request, and what the window
    /// was like then.
    tried: Vec<(String, u64)>,
    /// All steps of this request, and an approval still to be used.
    trail: Vec<Trace>,
    approved: Option<Approved>,
    /// The user was asked before the last step.
    confirmed: Cell<bool>,
    /// What the user has said no to in this request.
    refused: Vec<String>,
    /// They know already why something about her cannot be changed yet.
    excused: bool,

    /// What was opened for this request before Claude heard about it, and what
    /// else was done while the user was still speaking.
    early: Vec<String>,
    deeds: Vec<String>,
    /// The same, each at its place in the plan, so that nothing is done twice.
    begun: Early,
    /// What the words so far ask for. After something has gone wrong, everything
    /// else waits for the end of the sentence.
    soon: Option<Soon>,
    balked: bool,
    /// What the last request did, if "more" and "again" can mean it.
    again: Option<Instant>,
    /// The request Claude is already working on.
    asked: Option<Asked>,
    guesses: usize,
    /// The user's own words in this request, and what they were told.
    said: String,
    told: String,
    /// The sentences among that which were spoken.
    spoken: Vec<String>,
    /// Since when the company allows no more questions for a while.
    limited: Option<Clock>,
    /// What Claude has noted for itself, such as the word it is thinking of.
    notes: Vec<String>,
    /// What was typed for this request, apart from what is over and done with.
    typed: String,
    /// The end of what was typed last, which may still be on its way.
    arriving: String,
    /// The window as it was when the user began to speak.
    seen: Option<Seen>,
    /// Something Claude must know about its last reply.
    aside: Option<&'static str>,
    /// Recent requests, repeated to Claude when a new conversation starts, and how
    /// she talked then.
    past: VecDeque<(Manner, String)>,
    /// What the user has said in the last requests, and the question of hers that
    /// they have just answered with a yes. Both show what they want.
    lately: VecDeque<(Clock, String)>,
    agreed: String,
    /// Her last closing question.
    wondered: String,
    /// What was done without Claude since its last reply.
    untold: Vec<String>,
    /// The next message needs a picture.
    blind: bool,
    /// Windows that were closed for this request.
    closed: usize,
    /// A helper is giving the answer to this request.
    helped: bool,
    /// Why there was nothing to answer from. The user has heard it, and sees it in the end.
    unread: Option<&'static str>,
    /// The question before, for "look it up", and whether a search was offered.
    question: Option<(String, bool)>,
    /// The user has said something more while it ran.
    heeded: bool,

    /// The page Claude was told about, and the one being drawn on.
    page: Option<Page>,
    picture: Option<Picture>,
    board: Option<Board>,
    /// Shapes drawn since the last report, and when the first one began.
    strokes: Option<(usize, Clock)>,
    /// A screenshot for the next message, and the one Claude has seen.
    shot: Option<Shot>,
    shown: Option<Shot>,
    eyes: Eyes,

    pub dry_run: bool,
    /// Think while the user is still speaking.
    pub ahead: bool,
    report: Report,
    ask_user: Ask,
}

/// What is known about the things on the screen, for finding them again.
#[derive(Default)]
struct Eyes {
    /// The last lists that Claude got, with their windows.
    lists: VecDeque<(HWND, Vec<Element>)>,
    /// What the user named last, for "the next one".
    picked: Option<(HWND, Element)>,
    /// The next list needs the words from a picture as well.
    closely: bool,
    /// Which control was taken for a name that no control has.
    taken: Vec<String>,
}

/// What is certain about a sentence that still goes on.
struct Soon {
    /// What can be done already, of so many steps, and what is for the AI.
    steps: Vec<Instant>,
    all: usize,
    rest: String,
    pause: bool,
}

/// Something that was started and whose window is still to come.
struct Opening {
    label: String,
    /// What the title of the window will contain, in lower case.
    name: Option<String>,
    since: Clock,
    /// The windows that were there before with their titles, and the one in front.
    known: Vec<(HWND, String)>,
    front: Option<HWND>,
    front_title: String,
    /// The window of something else may still turn up as well.
    crowded: bool,
    /// When the mouse or the keyboard was last used before it. See `input::last_use`.
    used: u32,
}

impl Opening {
    /// What the title of this window was before. None if it is a new one.
    fn title_of(&self, h: HWND) -> Option<&str> {
        self.known.iter().find(|k| k.0 == h).map(|k| k.1.as_str())
    }
}

/// A step that was done, as far as it matters for opening the same menu again.
#[derive(Clone, Debug, Default, PartialEq)]
struct Trace {
    /// What was done, on which control, and where on the screen.
    what: String,
    on: Option<(String, String)>,
    at: Option<(i32, i32)>,
    /// It was a click or a key, so it may have opened a menu.
    press: bool,
    /// All it can do is to open a menu.
    opens: bool,
    /// It was a click on an entry of a menu.
    entry: bool,
}

impl Trace {
    fn of(a: &Action, on: Option<&(String, String)>, control: Option<&Element>, at: Option<(i32, i32)>) -> Self {
        match a {
            Action::Click { button, double, .. } | Action::ClickAt { button, double, .. } => {
                let kind = on.map_or("", |o| o.1.as_str());
                let expands = control.is_some_and(|e| e.state.split(' ').any(|s| matches!(s, "collapsed" | "expanded")));
                // Folders in a tree expand too, but a click selects them.
                let has_menu = expands && matches!(kind, "button" | "splitbutton" | "menuitem");
                Self {
                    what: format!("{button:?} {double}"),
                    on: on.cloned(),
                    at,
                    press: true,
                    opens: !double && (*button == Button::Right || has_menu),
                    entry: !double && kind == "menuitem",
                }
            }
            Action::Key { keys } => {
                let what = keys.to_lowercase().replace(' ', "");
                Self { opens: what == "shift+f10", what, press: true, ..Default::default() }
            }
            other => Self { what: format!("{other:?}"), ..Default::default() },
        }
    }
}

/// The user allowed a click on something whose menu had closed by then.
struct Approved {
    window: HWND,
    on: (String, String),
    place: RECT,
    /// The steps that had been done until then.
    trail: Vec<Trace>,
    /// What the window looked like when the user was asked, if nobody knows
    /// what the last step does.
    look: Option<image::RgbImage>,
    at: Clock,
}

impl Approved {
    /// True if a click on a control called this is the approved one again: all
    /// that was done since is to open the same menu in the same way. `same`
    /// compares the window with an earlier picture of it.
    fn covers(&self, window: HWND, on: &(String, String), trail: &[Trace], same: impl Fn(&image::RgbImage) -> bool) -> bool {
        let again = trail.get(self.trail.len()..).unwrap_or_default();
        if self.window != window || self.on != *on || !self.trail.ends_with(again) || self.at.elapsed() > Duration::from_secs(15) {
            return false;
        }
        match again {
            // A plain button may open a menu, or go on to the next item.
            [one] => one.opens || self.look.as_ref().is_some_and(same),
            // A menu within a menu.
            [one, entry] => one.opens && entry.entry && self.on.1 == "menuitem",
            _ => false,
        }
    }

    /// How many of the last steps must be repeated to satisfy this, if that is
    /// possible at all. `left` tells whether what a step was done to is still
    /// there, now that all menus are closed.
    fn steps_to_repeat(&self, left: impl Fn(&Trace) -> bool) -> Option<usize> {
        (1..=self.trail.len().min(2)).find(|n| {
            let again = &self.trail[self.trail.len() - n..];
            left(&again[0]) && self.covers(self.window, &self.on, &[&self.trail, again].concat(), |_| true)
        })
    }
}

fn hash(s: &str) -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut h = DefaultHasher::new();
    s.hash(&mut h);
    h.finish()
}

fn within(r: &RECT, (x, y): (i32, i32)) -> bool {
    r.left <= x && x < r.right && r.top <= y && y < r.bottom
}

/// A page that asks about cookies before it shows anything. No wait helps there,
/// and only the user or Claude can answer it.
fn asks_first(snap: &Snapshot) -> bool {
    ["consent.youtube.com", "consent.google."].iter().any(|s| snap.contains(s))
}

/// What a window looks like when nothing moves in it, if that is soon.
fn settled(hwnd: HWND) -> Option<image::RgbImage> {
    let mut last = win::pixels(hwnd).ok()?;
    for _ in 0..5 {
        cancel::sleep(50).ok()?;
        let now = win::pixels(hwnd).ok()?;
        if now == last {
            return Some(now);
        }
        last = now;
    }
    None
}

struct Asked {
    words: String,
    snap: Snapshot,
    screen: String,
    /// What it was told, in case the question is taken back.
    untold: Vec<String>,
    aside: Option<&'static str>,
    blind: bool,
    missed: Option<String>,
}

struct Seen {
    hwnd: HWND,
    title: String,
    snap: Snapshot,
    at: Clock,
    took: Duration,
}

/// Something drawn by heart. It can get other colours later.
#[derive(Clone)]
struct Sketched {
    window: HWND,
    words: String,
    frame: Frame,
    /// Where the page was then, all of it, and what could be seen.
    page: RECT,
    area: RECT,
    coloured: bool,
    /// It stands beside others, without a piece of ground of its own.
    guest: bool,
    /// The model has added something, so "colour it" may be about that.
    mixed: bool,
}

const MOVED: &str = "I stopped drawing, because the page was moved meanwhile.";
/// So many steps back.
const PAINT_KNOWS: u32 = 100;
const FORGOTTEN: &str = "Paint doesn't remember more than that, so I can't take it back.";

/// What was drawn for one wish, so that all of it can be taken back.
struct Made {
    window: HWND,
    area: RECT,
    /// The window was as large as the screen.
    large: bool,
    /// The page before and after it. Not known if somebody has scrolled.
    before: Sample,
    after: Option<Sample>,
    /// How many steps this is for Paint, at most.
    steps: u32,
    /// So many of them were taken back, and so many were left over. They belong
    /// to what was drawn before it then.
    back: u32,
    spare: u32,
    /// What she knew of the page before; once it is taken back, what she knew after.
    sketched: Vec<Sketched>,
    undone: bool,
    /// Nothing is on the page that she has not drawn.
    alone: bool,
    /// The page was cleared. Taking this back brings everything back.
    wiped: bool,
    /// That was done because Paint does not remember so many lines.
    instead: bool,
    /// The model has drawn something of its own for this.
    drew: bool,
}

const OUT_OF_SIGHT: &str = "I can't find my drawing on this page any more. Please set the zoom back to 100 %, so that all of it is in sight.";

/// A page in small. The darkest of nine points counts, so no line gets lost.
struct Sample {
    image: image::RgbImage,
    pointer: (i32, i32),
}

impl Sample {
    const STEP: u32 = 3;

    fn of(p: &Picture) -> Self {
        let step = Self::STEP as usize;
        let (w, h) = (p.image.width() as usize / step, p.image.height() as usize / step);
        let mut image = image::RgbImage::from_pixel(w as u32, h as u32, image::Rgb([255; 3]));
        if w > 0 && h > 0 {
            let rows = p.image.chunks_exact(p.image.width() as usize * 3).take(h * step).enumerate();
            let small: &mut [u8] = &mut image;
            for (y, row) in rows {
                for (nine, dark) in row.chunks_exact(step * 3).zip(small[y / step * w * 3..][..w * 3].chunks_exact_mut(3)) {
                    nine.chunks_exact(3).for_each(|p| (0..3).for_each(|c| dark[c] = dark[c].min(p[c])));
                }
            }
        }
        Self { image, pointer: (p.pointer.0 / Self::STEP as i32, p.pointer.1 / Self::STEP as i32) }
    }

    fn blank(area: &RECT) -> Self {
        let size = |a: i32, b: i32| (b - a).max(0) as u32 / Self::STEP;
        Self { image: image::RgbImage::from_pixel(size(area.left, area.right), size(area.top, area.bottom), image::Rgb([255; 3])), pointer: (-100, -100) }
    }

    /// The same picture, except for the tip of the brush and the edge.
    fn same(&self, other: &Self) -> bool {
        let (w, h) = self.image.dimensions();
        const NEAR: i32 = TIP / Sample::STEP as i32 + 1;
        let tip = |p: &Self, x: u32, y: u32| (p.pointer.0 - x as i32).abs() <= NEAR && (p.pointer.1 - y as i32).abs() <= NEAR;
        let other_colour = |a: &image::Rgb<u8>, b: &image::Rgb<u8>| a.0.iter().zip(b.0).any(|(a, b)| a.abs_diff(b) > 40);
        (w, h) == other.image.dimensions()
            && !self.image.enumerate_pixels().zip(other.image.pixels()).any(|((x, y, a), b)| other_colour(a, b) && x > 1 && y > 1 && x + 2 < w && y + 2 < h && !tip(self, x, y) && !tip(other, x, y))
    }
}

struct Board {
    hwnd: HWND,
    canvas: Canvas,
    /// The picture before the first stroke, unless it was blank.
    before: Option<Picture>,
    /// Something larger than the tip of the brush has been drawn.
    large: bool,
    /// When nothing covered it.
    free: Option<Clock>,
    /// Where its window was when she planned the lines.
    place: RECT,
    /// What she draws with. If the user has taken something else meanwhile, it is
    /// chosen again. Nothing if the model has chosen it.
    tools: Vec<String>,
    /// Between two strokes, the pointer stays. Paint shows it on the page.
    _pointer: input::Borrowed,
}

/// What a page looks like, and where the pointer is, seen from its corner.
struct Picture {
    image: image::RgbImage,
    pointer: (i32, i32),
}

impl Picture {
    /// `area` is the visible part of the page, in screen positions.
    fn take(hwnd: HWND, area: &RECT) -> Result<Self> {
        let (all, r) = (win::pixels(hwnd)?, win::rect(hwnd));
        let (x, y) = ((area.left - r.left).max(0) as u32, (area.top - r.top).max(0) as u32);
        let (w, h) = ((area.right - area.left) as u32, (area.bottom - area.top) as u32);
        if x + w > all.width() || y + h > all.height() {
            bail!("the drawing area reaches outside the window");
        }
        let (px, py) = input::pointer();
        Ok(Self { image: image::imageops::crop_imm(&all, x, y, w, h).to_image(), pointer: (px - area.left, py - area.top) })
    }

    /// True if something was drawn since `before`, or at all. The outermost
    /// pixels do not count, because they are often grey.
    fn differs(&self, before: Option<&Self>) -> bool {
        const EDGE: u32 = 4;
        let (w, h) = self.image.dimensions();
        let before = before.filter(|p| p.image.dimensions() == (w, h));
        let tip = |p: &Self, x: u32, y: u32| (p.pointer.0 - x as i32).abs() <= TIP && (p.pointer.1 - y as i32).abs() <= TIP;
        self.image.enumerate_pixels().any(|(x, y, colour)| {
            colour.0 != before.map_or([255; 3], |p| p.image.get_pixel(x, y).0)
                && x.min(y) >= EDGE && x + EDGE < w && y + EDGE < h
                && !tip(self, x, y) && !before.is_some_and(|p| tip(p, x, y))
        })
    }

    fn blank(&self) -> bool {
        !self.differs(None)
    }

    /// Are the lines of this drawing still there?
    fn shows(&self, drawing: &Stencil, frame: &Frame, area: &RECT) -> bool {
        const NEAR: i32 = 2;
        let (w, h) = (self.image.width() as i32, self.image.height() as i32);
        let dark = |x: i32, y: i32| (0..w).contains(&x) && (0..h).contains(&y) && self.image.get_pixel(x as u32, y as u32).0.iter().all(|c| *c < 150);
        let there = |(x, y): (i32, i32)| (-NEAR..=NEAR).any(|i| (-NEAR..=NEAR).any(|j| dark(x - area.left + i, y - area.top + j)));
        let points: Vec<(i32, i32)> = drawing.shapes.iter().filter_map(|s| s.path().ok()).flat_map(|p| frame.path(&p)).collect();
        points.iter().filter(|p| there(**p)).count() * 10 >= points.len() * 7
    }

    fn white(&self, x: i32, y: i32) -> bool {
        let there = (0..self.image.width() as i32).contains(&x) && (0..self.image.height() as i32).contains(&y);
        there && self.image.get_pixel(x as u32, y as u32).0.iter().all(|c| *c > 245)
    }

    /// Would paint that is poured out here stay there? Only if there are lines
    /// all around. Otherwise it would run over the whole page.
    fn holds(&self, x: i32, y: i32) -> bool {
        let (w, h) = (self.image.width() as i32, self.image.height() as i32);
        if !(0..w).contains(&x) || !(0..h).contains(&y) {
            return false;
        }
        // Paper, or a colour that is there already. A line itself is too dark.
        let ground = self.image.get_pixel(x as u32, y as u32).0;
        if ground.iter().all(|c| *c < 125) {
            return false;
        }
        // The light edge of a line may count as well.
        let paper = |x: i32, y: i32| self.image.get_pixel(x as u32, y as u32).0.iter().zip(&ground).all(|(c, g)| c.abs_diff(*g) < 115);
        let (mut seen, mut next) = (vec![false; (w * h) as usize], vec![(x, y)]);
        while let Some((x, y)) = next.pop() {
            if x < 4 || y < 4 || x >= w - 4 || y >= h - 4 {
                return false;
            }
            for (x, y) in [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)] {
                if paper(x, y) && !std::mem::replace(&mut seen[(y * w + x) as usize], true) {
                    next.push((x, y));
                }
            }
        }
        true
    }

    /// A place for one more thing beside a drawing of hers that is described by
    /// `words` and lies in `frame`. `area` is where this picture was taken.
    /// `middle` is that of the thing that is meant.
    fn beside(&self, area: &RECT, g: &stencils::Guest, words: &str, guest: bool, frame: &Frame, middle: f64) -> Option<Frame> {
        let (unit, ground) = stencils::measure(words, guest)?;
        let ([l, t, r, b], wide) = (g.drawing.bounds(), f64::from(area.right - area.left));
        let line = f64::from(frame.at([0.0, ground]).1 - area.top);
        let sky = g.sky || g.side == Side::Above;
        // Nobody wants a cat like a point, only because the hut is small. And the
        // sun is no larger beside a flower than beside a house.
        let page = (wide / crate::draw::WIDTH).min(f64::from(area.bottom - area.top) / stencils::HEIGHT);
        let most = if sky { g.high * 1.1 * page } else { (g.high * unit * frame.scale).max(110.0) } / (b - t).max(1.0);
        let (from, to, near) = match g.side {
            Side::Left => (0.0, middle, middle),
            Side::Right => (middle, wide, middle),
            Side::PageLeft => (0.0, wide / 2.0, if sky { wide * 0.12 } else { wide / 2.0 }),
            Side::PageRight => (wide / 2.0, wide, if sky { wide * 0.88 } else { wide / 2.0 }),
            Side::Above => (middle - wide / 4.0, middle + wide / 4.0, middle),
            Side::Any if sky => (0.0, wide, wide * 0.88),
            Side::Any => (0.0, wide, middle),
        };
        let high = f64::from(area.bottom - area.top);
        let frame = |line: Option<f64>| {
            let (x, scale) = self.room(line, (r - l, b - t), most, near, (from, to))?;
            let feet = line.unwrap_or(16.0 + (b - t) * scale);
            let (part, tall) = (scale / most, (b - t) * scale);
            let fits = if sky { part > 0.25 && tall > 50.0 } else { tall > 80.0 && (part > 0.3 || tall > 0.2 * high) };
            fits.then(|| Frame { left: f64::from(area.left) + x - (l + r) / 2.0 * scale, top: f64::from(area.top) + feet - b * scale, scale })
        };
        // If there is no room beside them, there may be some in front of them.
        if sky { frame(None) } else { frame(Some(line)).or_else(|| frame(Some(high - 18.0))) }
    }

    /// Room for something of these proportions that stands on this line, or hangs
    /// from the top of the page: its middle, and how large it can be. If there is
    /// more than enough, it is as `near` as possible.
    fn room(&self, line: Option<f64>, (wide, high): (f64, f64), most: f64, near: f64, (from, to): (f64, f64)) -> Option<(f64, f64)> {
        const CELL: usize = 6;
        // Free cells on both sides.
        const GAP: usize = 3;
        let (w, h) = (self.image.width() as usize, self.image.height() as usize);
        let paper = |x: usize, y: usize| {
            let tip = (self.pointer.0 - x as i32).abs() <= TIP && (self.pointer.1 - y as i32).abs() <= TIP;
            tip || x < 4 || x + 4 >= w || self.image.get_pixel(x as u32, y as u32).0.iter().all(|c| *c > 245)
        };
        let free: Vec<usize> = (0..w / CELL).map(|c| {
            let clear = |y: &usize| (c * CELL..(c + 1) * CELL).all(|x| paper(x, *y));
            match line {
                // The ground itself may be there already.
                Some(y) => (4..((y - 7.0).max(4.0) as usize).min(h)).rev().take_while(clear).count(),
                None => (12..h).take_while(clear).count(),
            }
        }).collect();
        let (from, to) = (((from / CELL as f64).max(0.0) as usize).min(free.len()), ((to / CELL as f64).max(0.0) as usize).min(free.len()));
        let mut scale: f64 = 0.0;
        for l in from..to {
            let mut low = usize::MAX;
            for r in l..to {
                low = low.min(free[r]);
                if low == 0 {
                    break;
                }
                let across = (r + 1 - l).saturating_sub(2 * GAP) * CELL;
                scale = scale.max((across as f64 / wide).min((low as f64 - 6.0) / high).min(most));
            }
        }
        let scale = scale * 0.99;
        let need = (wide * scale / CELL as f64).ceil() as usize + 2 * GAP;
        let middle = |l: usize| (l as f64 + need as f64 / 2.0) * CELL as f64;
        let fits = |l: &usize| free[*l..*l + need].iter().all(|f| *f as f64 >= high * scale);
        let best = (from..(to + 1).saturating_sub(need)).filter(fits).min_by(|a, b| (middle(*a) - near).abs().total_cmp(&(middle(*b) - near).abs()))?;
        (scale > 0.0).then(|| (middle(best), scale))
    }

    /// The part of the page without anything on it that is largest for
    /// something with these proportions.
    fn free_part(&self, wide: f64, high: f64) -> Option<RECT> {
        const CELL: u32 = 12;
        let (w, h) = self.image.dimensions();
        let tip = |x: u32, y: u32| (self.pointer.0 - x as i32).abs() <= TIP && (self.pointer.1 - y as i32).abs() <= TIP;
        let edge = |x: u32, y: u32| x < 4 || y < 4 || x + 4 >= w || y + 4 >= h;
        let paper = |x: u32, y: u32| (x * CELL..(x + 1) * CELL).all(|x| (y * CELL..(y + 1) * CELL).all(|y| self.image.get_pixel(x, y).0 == [255; 3] || edge(x, y) || tip(x, y)));
        // How many free cells there are from here upwards.
        let mut up = vec![0; (w / CELL) as usize];
        let (mut best, mut most) = (None, 0.0);
        for y in 0..h / CELL {
            for (x, n) in up.iter_mut().enumerate() {
                *n = if paper(x as u32, y) { *n + 1 } else { 0 };
            }
            for l in 0..up.len() {
                let mut low = u32::MAX;
                for r in l..up.len() {
                    low = low.min(up[r]);
                    let scale = (f64::from((r - l + 1) as u32 * CELL) / wide).min(f64::from(low * CELL) / high);
                    if low == 0 {
                        break;
                    }
                    if scale > most {
                        let side = |n: u32| (n * CELL) as i32;
                        (most, best) = (scale, Some(RECT { left: side(l as u32), top: side(y + 1 - low), right: side(r as u32 + 1), bottom: side(y + 1) }));
                    }
                }
            }
        }
        best
    }
}

/// A place for a drawing.
struct Room {
    window: Window,
    area: RECT,
    frame: Frame,
    drawing: Stencil,
    /// Its words, if it stands beside something that she has drawn before.
    guest: Option<String>,
}

/// Where a drawing of 1000 by 560 lies on the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Frame {
    left: f64,
    top: f64,
    /// Pixels for each unit.
    scale: f64,
}

impl Frame {
    /// The largest place for a drawing: the whole page if it is blank, or the
    /// free part of it. None if that is much too small for it.
    fn find(drawing: &Stencil, area: &RECT, before: Option<&Picture>) -> Option<Self> {
        let (w, h) = (f64::from(area.right - area.left), f64::from(area.bottom - area.top));
        let whole = (w / crate::draw::WIDTH).min(h / stencils::HEIGHT);
        let [l, t, r, b] = drawing.bounds();
        let Some(before) = before else {
            // Some paper around it looks better, unless it is a picture with a frame.
            let scale = if r - l > 900.0 { whole } else { whole * 0.88 };
            let (left, top) = ((w - crate::draw::WIDTH * scale) / 2.0, (h - stencils::HEIGHT * scale) / 2.0);
            return Some(Self { left: f64::from(area.left) + left, top: f64::from(area.top) + top, scale });
        };
        let free = before.free_part(r - l, b - t)?;
        const GAP: f64 = 12.0;
        let (w, h) = (f64::from(free.right - free.left) - 2.0 * GAP, f64::from(free.bottom - free.top) - 2.0 * GAP);
        let scale = (w / (r - l)).min(h / (b - t)).min(whole);
        let middle = |from: i32, to: i32, a: f64, z: f64| f64::from(from + to) / 2.0 - (a + z) / 2.0 * scale;
        // The picture begins at the edge of the page, and the area 3 pixels inside.
        let (left, top) = (middle(free.left, free.right, l, r), middle(free.top, free.bottom, t, b));
        (scale > whole * 0.4 && (b - t) * scale > 90.0).then_some(Self { left: f64::from(area.left - 3) + left, top: f64::from(area.top - 3) + top, scale })
    }

    /// As large as it gets between these two corners on the screen, standing on the lower edge.
    fn inside(drawing: &Stencil, (x0, y0): (i32, i32), (x1, y1): (i32, i32)) -> Self {
        let [l, t, r, b] = drawing.bounds();
        let scale = (f64::from((x1 - x0).abs()) / (r - l).max(1.0)).min(f64::from((y1 - y0).abs()) / (b - t).max(1.0));
        Self { left: f64::from(x0 + x1) / 2.0 - (l + r) / 2.0 * scale, top: f64::from(y0.max(y1)) - b * scale, scale }
    }

    /// The middle of the drawing of these words, from left to right.
    fn middle(&self, words: &str, guest: bool) -> Option<f64> {
        let [l, _, r, _] = if guest { stencils::guest(words)?.drawing } else { stencils::find(words)? }.bounds();
        Some(self.left + (l + r) / 2.0 * self.scale)
    }

    fn at(&self, [x, y]: [f64; 2]) -> (i32, i32) {
        ((self.left + x * self.scale).round() as i32, (self.top + y * self.scale).round() as i32)
    }

    fn path(&self, points: &[[f64; 2]]) -> Vec<(i32, i32)> {
        walk(&thin(&points.iter().map(|&p| self.at(p)).collect::<Vec<_>>(), SLACK), STRIDE)
    }

    /// Where the drawing lies on the page, in the units that the model knows.
    fn place(&self, drawing: &Stencil, area: &RECT) -> [i32; 4] {
        let ([l, t, r, b], unit) = (drawing.bounds(), f64::from(area.right - area.left).max(1.0) / crate::draw::WIDTH);
        let (x, y) = (|v: f64| ((self.left + v * self.scale - f64::from(area.left)) / unit) as i32, |v: f64| ((self.top + v * self.scale - f64::from(area.top)) / unit) as i32);
        [x(l), y(t), x(r), y(b)]
    }
}

/// What it was like before a click that leads somewhere, such as one on a link.
struct Effect {
    what: String,
    window: HWND,
    title: String,
    front: HWND,
    bones: u64,
    /// The same with all texts and digits.
    looks: u64,
    control: Element,
    double: bool,
    new_tab: bool,
}

/// What came of one reply.
#[derive(Default)]
struct Round {
    log: String,
    steps: usize,
    drawn: bool,
    /// Something other than drawing was done, which may still have effects.
    stirred: bool,
    /// What has been typed since anything else was done.
    typed: Vec<String>,
    /// What was clicked in this reply.
    clicks: Vec<String>,
    /// The last step, and how often it has come again since, without another between.
    last: Option<Action>,
    again: usize,
    /// The last step was a click that should have an effect which can be seen.
    click: Option<Effect>,
    /// The window Claude types into by its name, and that name. Notepad changes
    /// its own as soon as something has been typed.
    window: Option<(HWND, String)>,
    /// It has changed the voice, the humour or the language.
    turned: bool,
    failed: bool,
    /// Only a change of herself has failed, and they have heard why.
    excused: bool,
    end: Option<Note>,
}

impl Round {
    /// So often was exactly this done just before, with nothing else between.
    fn repeats(&mut self, a: &Action) -> usize {
        self.again = if self.last.as_ref() == Some(a) { self.again + 1 } else { 0 };
        self.last = Some(a.clone());
        self.again
    }

    fn note_typing(&mut self, a: &Action) {
        let Action::Type { text, on, replace } = a else { return self.typed.clear() };
        // Only the field with the keyboard can be checked later. Tab leaves it,
        // and Enter after a single line often sends the text off.
        let leaves = text.contains('\t') || (text.ends_with('\n') && !text.trim_end().contains('\n'));
        if on.is_some() || *replace || leaves {
            self.typed.clear();
        }
        if !leaves {
            self.typed.push(text.clone());
        }
    }
}

impl Agent {
    pub fn new(uia: Uia, brain: Brain, home: Option<HWND>, report: Report, ask_user: Ask) -> Result<Self> {
        // When Windows has only just started, there may be no list yet. It is
        // read again as soon as a name is not in it.
        let apps = apps::installed().unwrap_or_default();
        // The first drawing need not wait until the book has been read.
        std::thread::spawn(|| stencils::names().count());
        Ok(Self {
            uia, brain, apps, home,
            target: None, known: Vec::new(), turned: None, refused: Vec::new(), excused: false, opening: None, opened: Vec::new(), sketched: Vec::new(), made: Vec::new(), making: false, whole: false, instead: false, turns: 0, inked: false, young: None, leafed: None, touched: None, written: None, tried: Vec::new(), trail: Vec::new(), approved: None, confirmed: Cell::new(false),
            early: Vec::new(), heeded: false, lately: VecDeque::new(), agreed: String::new(), wondered: String::new(), deeds: Vec::new(), begun: Early::default(), soon: None, balked: false, again: None, asked: None, guesses: 0, said: String::new(), told: String::new(), spoken: Vec::new(), limited: None, notes: Vec::new(), typed: String::new(), arriving: String::new(), seen: None, aside: None, past: VecDeque::new(), untold: Vec::new(), blind: false, closed: 0, helped: false, unread: None, question: None,
            page: None, picture: None, board: None, strokes: None, shot: None, shown: None,
            eyes: Eyes::default(),
            dry_run: false, ahead: true, report, ask_user,
        })
    }

    pub fn warm_up(&mut self) {
        self.brain.warm_up();
    }

    pub fn forget(&mut self) {
        self.brain.reset();
        (self.aside, self.past, self.notes, self.untold) = (None, VecDeque::new(), Vec::new(), Vec::new());
        self.lately.clear();
        self.wondered.clear();
    }

    /// Something was said or done without Claude, which it must know about.
    pub fn note(&mut self, what: String) {
        self.untold.push(what);
        if self.untold.len() > 12 {
            self.untold.remove(0);
        }
    }

    /// The same for something that is worth more than a line in a log. A new
    /// conversation begins now and then, and must know it too.
    pub fn tell(&mut self, what: String) {
        self.log(Manner::now(), clip(&what, 700));
        self.note(what);
    }

    fn log(&mut self, manner: Manner, what: String) {
        self.past.push_back((manner, what));
        while self.past.len() > 8 {
            self.past.pop_front();
        }
    }

    /// What has been dealt with before. She talked in another way then, perhaps, and
    /// a small model would go on like that.
    fn earlier(&self, small: bool) -> String {
        let now = Manner::now();
        let all: Vec<String> = self.past.iter().filter(|(m, _)| !small || *m == now).map(|(m, t)| m.then(now) + t).collect();
        // It would also take old requests for new ones if there were many.
        let few = &all[if small { all.len().saturating_sub(2) } else { 0 }..];
        if few.is_empty() { String::new() } else { format!("EARLIER, already dealt with:\n- {}\n\n", few.join("\n- ")) }
    }

    /// Somebody else thinks from now on, or the same one with a new key.
    pub fn set_mind(&mut self, mind: Mind) {
        self.withdraw();
        let old = self.brain.mind();
        let same = Mind { effort: mind.effort.clone(), ..old.clone() } == mind;
        if same && old.effort != mind.effort {
            self.brain.set_effort(&mind.effort);
            self.tell(format!("your effort is {} from now on", mind.effort().unwrap_or_default()));
        } else {
            // What was said while nothing left this PC stays here.
            if old.stays_here() && !mind.stays_here() {
                self.forget();
            }
            self.limited = None;
            self.brain.set_mind(mind);
        }
    }

    pub fn mind(&self) -> &Mind {
        self.brain.mind()
    }

    /// The user has chosen somebody else, and it is not only the effort that is
    /// another one. The same one again has a new key.
    fn is_replaced(&self) -> bool {
        brain::chosen().is_some_and(|new| {
            let old = self.brain.mind();
            new == *old || Mind { effort: old.effort.clone(), ..new } != *old
        })
    }

    /// Go on with whom they have chosen meanwhile. True if that is another one.
    fn turn_to_chosen(&mut self) -> bool {
        if !self.is_replaced() {
            return false;
        }
        let Some(new) = brain::take_chosen() else { return false };
        let done = (std::mem::take(&mut self.early), std::mem::take(&mut self.deeds), std::mem::take(&mut self.begun));
        self.set_mind(new);
        (self.early, self.deeds, self.begun) = done;
        true
    }

    // ---- From the first word to the last ----

    /// The user is about to speak or type. `window` is where they were
    /// working, if the caller knows.
    pub fn begin(&mut self, window: Option<HWND>) {
        self.turn_to_chosen();
        self.withdraw();
        if let Some(o) = &self.opening {
            let since = o.since;
            match self.appeared(o) {
                // Autumn's bar may have the keyboard now, so move no windows.
                Some(h) => self.landed(h, since),
                None if since.elapsed() > OPENING => self.opening = None,
                None => {}
            }
        }
        if self.opening.is_none() {
            self.target = window
                .filter(|&h| unsafe { IsWindow(Some(h)) }.as_bool() && !self.mine(h) && !win::describe(h).title.is_empty())
                .or_else(|| self.pick_target());
        }
        self.read_ahead();
        self.brain.warm_up();
    }

    /// A model on this PC needs seconds to read a full screen. The user needs as
    /// long for a sentence, so let it read meanwhile.
    fn read_ahead(&mut self) {
        if !self.brain.reads_ahead() || self.dry_run || self.opening.is_some() || self.loading().is_some() || self.shot.is_some() || self.blind {
            return;
        }
        let Ok(w) = self.target() else { return };
        if !self.seen.as_ref().is_some_and(|s| s.hwnd == w.hwnd && s.title == w.title) {
            self.seen = self.read(&w).ok();
        }
        let Some((at, took)) = self.seen.as_ref().map(|s| (s.at, s.took)) else { return };
        // Nobody knows the words yet, and the last ones have nothing to do with it.
        let said = std::mem::take(&mut self.said);
        let (snap, screen, _) = self.look();
        self.said = said;
        self.seen = Some(Seen { hwnd: w.hwnd, title: w.title, snap, at, took });
        self.brain.read_ahead(&store::memory(), &screen);
    }

    /// Act on the words so far. What is certain and harms nothing is done at once,
    /// in the order of the words, and at a pause Claude starts with what is left.
    pub fn hear(&mut self, text: &str, pause: bool) -> Result<()> {
        if self.dry_run {
            return Ok(());
        }
        self.said = text.to_string();
        if self.again.is_some() && local::more(text) {
            return Ok(());
        }
        let plan = self.plan(text, pause);
        let mut steps = if self.ahead { plan.early(pause && !speech::unfinished(text)) } else { plan.first(pause) };
        let page = self.target().ok().filter(Window::is_web).map(|w| w.title);
        self.begun.keep_page(&plan, &mut steps, page.as_deref());
        let idle = plan.steps.is_empty() && !pause;
        self.soon = Some(Soon { steps, all: plan.steps.len(), rest: plan.rest, pause });
        self.hurry();
        // Reading a large window takes time, so do it during the sentence.
        if idle && self.seen.is_none() && self.opening.is_none() && !local::may_open(text) {
            self.seen = self.target().ok().and_then(|w| self.read(&w).ok());
        }
        Ok(())
    }

    /// What was opened in place of another page leaves nothing of that.
    fn replaces(&mut self, i: usize, step: &Instant) {
        if matches!(step, Instant::Page(p) if p.at == At::Here) && let Some(old) = self.begun.at(i) {
            let at = self.early.iter().rposition(|e| is_label(e, old));
            at.map(|n| self.early.remove(n));
        }
    }

    /// Do what is certain so far. True while that waits for a window, and then this
    /// is to be tried again soon: more words may come meanwhile.
    pub fn hurry(&mut self) -> bool {
        let Some(soon) = self.soon.take() else { return false };
        match self.go_ahead(&soon) {
            Ok(true) => {
                self.soon = Some(soon);
                true
            }
            Ok(false) => false,
            // `run` tries it again, and tells the user if it fails.
            Err(_) => {
                self.balked = true;
                false
            }
        }
    }

    fn go_ahead(&mut self, soon: &Soon) -> Result<bool> {
        let mut stirred = false;
        while let Some((i, step)) = self.begun.next(&soon.steps).filter(|_| !self.balked) {
            cancel::check()?;
            let anywhere = matches!(step, Instant::Volume(_) | Instant::Louder(_) | Instant::Mute(_) | Instant::Play(_));
            if !anywhere && self.is_opening()? {
                return Ok(true);
            }
            if self.begun.is_empty() {
                self.known = win::list().into_iter().map(|w| w.hwnd).collect();
            }
            if self.open_together(i, &soon.steps)? > 0 {
                continue;
            }
            if !is_quiet(&step) || !self.begin_step(i, &step, &soon.steps[i])? {
                self.balked = true;
            }
            stirred |= !opens(&step) && !anywhere;
        }
        // Claude can begin with its part if nothing has to be done before it.
        if soon.pause && !soon.rest.is_empty() && soon.steps.len() == soon.all && self.begun.covers(&soon.steps) {
            if stirred {
                self.watch(true)?; // or it would be told what was there before
            }
            self.ask_ahead(&soon.rest)?;
        }
        Ok(false)
    }

    /// Do a step before the request is complete: `step` is what is left of `whole`.
    /// False if somebody has to think about it.
    fn begin_step(&mut self, i: usize, step: &Instant, whole: &Instant) -> Result<bool> {
        let mut whole = whole.clone();
        if let Instant::Page(p) = &mut whole && p.browser.is_none() {
            p.browser = self.usual_browser();
        }
        self.replaces(i, step);
        let new = match opens(step) {
            true => self.launch(step)?,
            false if self.instant(step, i > 0)?.is_none() => return Ok(false),
            false => {
                self.deeds.push(step.to_string());
                false
            }
        };
        self.begun.did(i, whole, new);
        self.moved_on();
        Ok(true)
    }

    /// Open the pages from step `i` on all at the same time, and tell how many that
    /// were. None if there is only one of them.
    fn open_together(&mut self, i: usize, steps: &[Instant]) -> Result<usize> {
        let pages = local::together(&steps[i..]);
        if pages.len() < 2 || i < self.begun.len() || !steps[i..i + pages.len()].iter().all(is_quiet) {
            return Ok(0);
        }
        let browser = self.usual_browser();
        self.browse(&pages)?;
        for (n, p) in pages.iter().enumerate() {
            self.early.push(page_label(p));
            self.begun.did(i + n, Instant::Page(local::Page { browser: p.browser.clone().or(browser.clone()), ..p.clone() }), false);
        }
        self.moved_on();
        Ok(pages.len())
    }

    /// What was seen before a step, and what Claude thinks about that, is old now.
    fn moved_on(&mut self) {
        self.take_back();
        self.seen = None;
    }

    /// The browser that shows a page if the user names none.
    fn usual_browser(&self) -> Option<App> {
        let open = self.a_browser(None).and_then(|w| self.apps.iter().find(|a| apps::is_browser(a) && belongs(&w, &a.name.to_lowercase())));
        open.or_else(|| apps::default_browser(&self.apps)).cloned()
    }

    /// True while a window is still on its way. Nobody waits for it here.
    fn is_opening(&mut self) -> Result<bool> {
        let Some(o) = &self.opening else { return Ok(false) };
        if let Some(h) = self.appeared(o) {
            self.take_over(h)?;
            return Ok(false);
        }
        if o.since.elapsed() > OPENING {
            self.arrive()?; // it says what has failed
        }
        Ok(true)
    }

    /// What needs no model. Without a drawing that she knows, a wish for colours
    /// is about something else. `ended`: nobody goes on speaking at once.
    fn plan(&self, text: &str, ended: bool) -> local::Plan {
        if stencils::brought_back(text) && self.made.iter().any(|m| Some(m.window) == self.target && m.undone != m.wiped) {
            return local::Plan { steps: vec![Instant::Shortcut("ctrl+y".into(), 1)], left: vec![text.into()], ..Default::default() };
        }
        if !ended && early::may_be_taken_back(text) {
            return local::Plan { rest: text.into(), ..Default::default() };
        }
        let english = early::in_english(tongue::current(), text, ended);
        let mut plan = local::plan(english.as_deref().unwrap_or(text), &self.apps);
        if plan.steps.is_empty() && english.is_some() {
            plan.rest = text.into(); // the AI gets it as it was said
        }
        let drawn = |i: usize| plan.steps[..i].iter().any(|s| matches!(s, Instant::Draw(_)));
        let strange = |(i, s): (usize, &Instant)| match s {
            Instant::Dye(_) => self.sketched.is_empty() && !drawn(i),
            Instant::Erase(_) => !self.made.iter().any(|m| !m.undone && Some(m.window) == self.target),
            _ => false,
        };
        if let Some(i) = plan.steps.iter().enumerate().position(strange) {
            plan.leave(i, text);
        }
        // "Play some music by Drake" is for the player in front, if there is one.
        let search = |s: &Instant| matches!(s, Instant::Page(p) if matches!(p.what, What::Search(_, Some(s)) if s.name() == sites::YOUTUBE.name()));
        if let Some(i) = plan.steps.iter().position(search).filter(|_| !squeezed(text).contains("youtube")) {
            match self.player() {
                Some(true) => plan.steps[i..].iter_mut().for_each(|s| if let Instant::Page(p) = s { p.at = At::Here }),
                Some(false) => plan.leave(i, text),
                None => {}
            }
        }
        plan
    }

    /// True if YouTube is in front, and false if it is something else that plays
    /// music or films.
    fn player(&self) -> Option<bool> {
        const SITES: &[&str] = &["Spotify", "SoundCloud", "YouTube Music", "Netflix", "Prime Video", "Disney Plus", "Hotstar", "Hulu", "Crunchyroll", "Twitch"];
        const APPS: &[&str] = &["spotify", "applemusic", "itunes", "vlc", "musicbee", "wmplayer", "microsoft.media.player", "amazon music"];
        let w = self.target().ok()?;
        if !w.is_web() {
            return APPS.contains(&w.process.as_str()).then_some(false);
        }
        let site = sites::in_front(&w.title)?.name();
        if site == sites::YOUTUBE.name() { Some(true) } else { SITES.contains(&site).then_some(false) }
    }

    /// The request was dropped before it was finished.
    pub fn withdraw(&mut self) {
        self.take_back();
        self.early.clear();
        self.deeds.clear();
        self.begun.clear();
        (self.soon, self.balked) = (None, false);
        (self.guesses, self.seen) = (0, None);
    }

    /// Drop the question that Claude is working on, as if it had never been asked.
    fn take_back(&mut self) {
        let Some(a) = self.asked.take() else { return };
        self.brain.undo();
        self.untold.splice(0..0, a.untold);
        self.aside = self.aside.take().or(a.aside);
        self.blind |= a.blind;
        if let Some(t) = a.missed.filter(|_| !self.brain.is_dated()) {
            voice::missed(t);
        }
    }

    /// Carry out a finished request.
    pub fn run(&mut self, request: &str) -> Result<Reply> {
        hand::busy(true);
        let result = self.run_all(request);
        hand::busy(false);
        result
    }

    fn run_all(&mut self, request: &str) -> Result<Reply> {
        if self.target.is_none() && self.opening.is_none() {
            self.target = self.pick_target();
        }
        (self.said, self.helped, self.unread) = (request.to_string(), false, None);
        let wondered = std::mem::take(&mut self.wondered);
        self.agreed.clear();
        self.hears(request, &wondered);
        self.told.clear();
        self.spoken.clear();
        self.typed.clear();
        self.arriving.clear();
        self.soon = None;
        (self.refused, self.excused, self.turned, self.heeded) = (Vec::new(), false, None, false);
        self.known = win::list().into_iter().map(|w| w.hwnd).collect();
        (self.making, self.inked) = (false, false);
        self.instead = std::mem::take(&mut self.whole) && stencils::instead(request).is_some();
        let (before, offered) = self.question.take().filter(|_| !self.dry_run).map_or((None, false), |(q, o)| (Some(q), o));
        let accepted = before.is_some() && lookup::accepts(request, offered);
        let idle = offered && !accepted && (lookup::declines(request) || steer::is_chatter(request));
        let result = match &before {
            Some(q) if accepted => self.look_up(q).map(|()| Reply::default()),
            _ if idle => Ok(Reply::show("Okay.")),
            _ => self.carry_out(request),
        };
        self.question = match before {
            // Perhaps there was a question about cookies first, and they want it again.
            Some(q) if accepted || idle => Some((q, false)),
            // `think` has made the offer.
            _ => self.question.take().or_else(|| (!self.heeded && lookup::is_for_the_web(request)).then(|| (request.to_string(), false))),
        };
        self.end_making();
        if result.is_err() && self.asked.is_none() {
            self.brain.stop();
            self.aside = Some(if cancel::cancelled() {
                "The user stopped the previous request. Do not go on with it unless they ask for it again."
            } else {
                "The previous request ended early, so later steps of your last reply may not have been carried out."
            });
        }
        if result.as_ref().is_err_and(is_limited) {
            self.limited = Some(Clock::now());
        }
        let end = result.as_ref().map_or_else(|e| format!("failed: {e:#}"), Reply::text);
        let outcome = format!("{} {end}", self.told);
        if result.as_ref().is_err_and(is_blocked) {
            // The same words would be refused again with every new request.
            self.past.clear();
            self.log(Manner::now(), "a request that was refused, so its words are left out here".into());
        } else {
            // She may have changed on the way, and this is how she has ended.
            self.log(Manner::now(), format!("{}: {}", uia::quoted(&clip(request, 300)), clip(outcome.trim(), 700)));
        }
        self.wondered = last_question(&outcome).unwrap_or_default().to_string();
        self.withdraw();
        (self.written, self.approved, self.closed) = (None, None, 0);
        self.trail.clear();
        self.tried.clear();
        (self.page, self.picture, self.board, self.shot, self.shown) = (None, None, None, None, None);
        self.brain.tidy();
        // A no is no mistake.
        if result.as_ref().is_err_and(is_refused) {
            return Ok(Reply { say: "Okay, I won't do that.".into(), ..Reply::default() });
        }
        result
    }

    /// Do what is certain at once, one step after the other, and let Claude do
    /// only what is left.
    fn carry_out(&mut self, request: &str) -> Result<Reply> {
        if let Some(rows) = lists::heard(request, &ink::lines()).filter(|_| !self.dry_run) {
            return Ok(self.keep_list(rows));
        }
        let mut plan = self.plan(request, true);
        if let Some(i) = self.again.take().filter(|_| local::more(request)) {
            (plan.steps, plan.left, plan.rest) = (vec![i], vec![request.into()], String::new());
        }
        if self.dry_run && plan.rest.is_empty() {
            let all: Vec<String> = plan.steps.iter().map(Instant::to_string).collect();
            return Ok(Reply::show(format!("It would: {}", all.join("; "))));
        }
        if self.dry_run || plan.steps.is_empty() {
            return self.work_out(request);
        }
        let (mut i, mut opened, mut done, mut reply) = (0, Vec::new(), Vec::new(), Reply::default());
        // The steps that were done before, and whether the screen is another one now.
        let (mut before, mut stirred) = (Vec::new(), false);
        while i < plan.steps.len() {
            self.rest()?;
            // "No, dogs" is about what is still to be done. Everything else that
            // the user says now comes after it.
            if !steer::took_go_on() && steer::corrected() {
                done.into_iter().for_each(|d| self.note(d));
                return self.think(if i == 0 { request } else { &plan.left[i] });
            }
            let n = self.open_together(i, &plan.steps)?;
            if n > 0 {
                opened.extend(plan.steps[i..i + n].iter().map(label));
                (i, stirred) = (i + n, false);
                continue;
            }
            // Perhaps she has done it while they were speaking.
            let whole = plan.steps[i].clone();
            let Some(step) = self.begun.left(i, &whole) else {
                if opens(&whole) { opened.push(label(&whole)) } else { before.push(whole.to_string()) }
                (i, stirred) = (i + 1, !opens(&whole));
                continue;
            };
            self.replaces(i, &step);
            let Some(r) = self.instant(&step, i > 0)? else {
                // "Play Despacito" is not to be seen there, but YouTube can find it.
                if let Instant::Pick(words) = &step && self.player() == Some(true) && let Some(two) = local::on_youtube(words, &self.apps) {
                    let left = vec![plan.left[i].clone(); two.len()];
                    plan.left.splice(i..=i, left);
                    plan.steps.splice(i..=i, two);
                    continue;
                }
                done.into_iter().for_each(|d| self.note(d));
                return self.work_out(if i == 0 { request } else { &plan.left[i] });
            };
            if opens(&step) { opened.push(label(&step)) } else { done.push(step.to_string()) }
            stirred = !opens(&step);
            self.begun.did(i, whole, false);
            self.take_back();
            (i, reply) = (i + 1, r);
        }
        if plan.rest.is_empty() {
            self.again = plan.steps.last().filter(|s| s.repeats()).cloned();
            if done.is_empty() && before.is_empty() {
                reply = Reply::show(format!("Opening {}.", listed(&opened)));
            } else if reply.is_empty() {
                reply = Reply::show("Done.");
            }
            opened.iter().map(|o| format!("open {o}")).chain(before).chain(done).for_each(|d| self.note(d));
            return Ok(reply);
        }
        done.into_iter().for_each(|d| self.note(d));
        // The screen is another one now, unless Claude has seen it since then.
        if stirred && self.asked.as_ref().is_none_or(|a| a.words != gist(&plan.rest)) {
            self.watch(true)?;
        }
        self.work_out(&plan.rest)
    }

    /// The checklist on the screen is simple enough without any AI.
    fn keep_list(&mut self, rows: Rows) -> Reply {
        let start = Clock::now();
        let mut lines = ink::lines();
        let named = |which: &[usize], lines: &[(String, bool)]| match which.len() {
            n if n > 1 && n == lines.len() => "everything".to_string(),
            _ => listed(&which.iter().filter_map(|n| lines.get(n - 1)).map(|l| format!("\"{}\"", l.0)).collect::<Vec<_>>()),
        };
        let what = match rows {
            Rows::New { title, items } => {
                let items: Vec<String> = items.iter().map(|i| capital(i)).collect();
                ink::list(&title, &items);
                format!("show the list \"{title}\": {}", items.join(", "))
            }
            Rows::Add(items) => {
                let new: Vec<String> = items.iter().map(|i| capital(i)).collect();
                lines.extend(new.iter().map(|i| (i.clone(), false)));
                ink::keep(lines.clone());
                format!("add {} to the list", listed(&new))
            }
            Rows::Drop(which) => {
                let what = format!("take {} off the list", named(&which, &lines));
                let mut n = 0;
                lines.retain(|_| {
                    n += 1;
                    !which.contains(&n)
                });
                ink::keep(lines.clone());
                what
            }
            Rows::Tick(which, done) => {
                which.iter().filter_map(|n| n.checked_sub(1)).for_each(|n| lines[n].1 = done);
                if done { which.iter().for_each(|n| ink::tick(*n)) } else { ink::keep(lines.clone()) }
                format!("{} {}", if done { "tick" } else { "untick" }, named(&which, &lines))
            }
        };
        (self.report)(Event::Step { what: what.clone(), ms: start.elapsed().as_millis() });
        self.note(what);
        if !lines.is_empty() && lines.iter().all(|l| l.1) { Reply { say: "That's everything on the list.".into(), ..Reply::default() } } else { Reply::show("Done.") }
    }

    /// Something that takes more than one step: a drawing that she knows by
    /// heart, or a question to the AI.
    fn work_out(&mut self, request: &str) -> Result<Reply> {
        match self.sketch(request)? {
            Some(reply) => Ok(reply),
            None => self.think(request),
        }
    }

    /// Do a step for which nobody has to think. None if it cannot be done so
    /// simply after all. It may follow `after` others of the same request.
    fn instant(&mut self, cmd: &Instant, after: bool) -> Result<Option<Reply>> {
        let start = Clock::now();
        if opens(cmd) {
            self.launch(cmd)?;
            return Ok(Some(Reply::show(format!("Opening {}.", label(cmd)))));
        }
        // Some words mean something else in some windows. A browser would save
        // the page, and what runs in a terminal would be stopped.
        let here = |a: &mut Self| {
            let _ = a.arrive();
            let w = a.target().ok();
            let is = |f: &dyn Fn(&Window) -> bool| w.as_ref().is_some_and(f);
            (is(&Window::is_web), is(&|w| safety::is_shell(&w.process) || w.class == "ConsoleWindowClass"), is(&|w| w.process == "explorer" && w.class == "CabinetWClass"))
        };
        let done = match cmd {
            Instant::Keys(k, n) => (0..*n).try_for_each(|_| input::press(k)),
            Instant::Volume(percent) => pc::set_volume(*percent),
            // Windows shows how loud it is after these keys.
            Instant::Louder(by) => (0..by.unsigned_abs().div_ceil(2)).try_for_each(|_| input::press(if *by > 0 { "volumeup" } else { "volumedown" })),
            Instant::Mute(on) => pc::set_mute(*on),
            Instant::Play(on) => match pc::play(*on) {
                Ok(true) => Ok(()),
                // Some players know only the key for this.
                Ok(false) if !on => input::press("playpause"),
                _ => return Ok(None),
            },
            // A drawing is many steps for Paint, but one for the user.
            Instant::Shortcut(keys, n) if matches!(keys.as_str(), "ctrl+z" | "ctrl+y") && let Some(done) = self.unmake_or_bring_back(keys == "ctrl+y")? => {
                if !done {
                    return Ok(Some(Reply::show(FORGOTTEN)));
                }
                for _ in 1..*n {
                    match self.unmake_or_bring_back(keys == "ctrl+y")? {
                        Some(true) => {}
                        Some(false) => return Ok(Some(Reply::show(FORGOTTEN))),
                        None => self.shortcut(keys)?,
                    }
                }
                Ok(())
            }
            Instant::Shortcut(keys, n) => match here(self) {
                (_, true, _) => return Ok(None),
                (true, ..) if keys == "ctrl+s" => return Ok(None),
                _ => (0..*n).try_for_each(|_| self.shortcut(keys)),
            },
            // The tabs of a folder have the same keys.
            Instant::Tab(keys, n) => match here(self) {
                (true, ..) | (.., true) => {
                    let result = (0..*n).try_for_each(|_| self.shortcut(keys));
                    self.leafed = Some(Clock::now());
                    result
                }
                _ => return Ok(None),
            },
            Instant::Scroll(direction, amount) => self.on_purpose(&Action::Scroll { direction: *direction, amount: *amount, on: None }),
            Instant::End(direction) => {
                let up = *direction == crate::action::Direction::Up;
                // In a search box, these keys would only move the cursor.
                let field = here(self).0 && self.uia.focused().is_some_and(|f| matches!(f.1.as_str(), "edit" | "combobox" | "spinner"));
                match field {
                    true => self.on_purpose(&Action::Scroll { direction: *direction, amount: 100, on: None }),
                    false => self.shortcut(if up { "ctrl+home" } else { "ctrl+end" }),
                }
            }
            Instant::FullScreen(on) => self.fill_screen(*on),
            // Its tab is only found at once if it is the one in front.
            Instant::Window(_, Whose::Site(name)) => {
                let _ = self.arrive();
                let Some(w) = self.a_browser(None).filter(|w| sites::in_front(&w.title).is_some_and(|s| s.name() == *name)) else { return Ok(None) };
                self.target = Some(w.hwnd);
                self.shortcut("ctrl+w")
            }
            Instant::Window(how, whose) => {
                let _ = self.arrive();
                self.target = match whose {
                    Whose::Front | Whose::Site(_) => self.target,
                    Whose::Browser => Some(self.a_browser(None).context("no browser is open")?.hwnd),
                    Whose::App(name) => Some(self.window_of(name).with_context(|| format!("{name} is not open"))?),
                };
                self.on_purpose(&Action::Window { how: *how, title: None })
            }
            Instant::Type(text) => {
                if !self.can_type(after)? {
                    return Ok(None);
                }
                self.on_purpose(&Action::Type { text: text.clone(), on: None, replace: false })
            }
            Instant::Find(words) => {
                if !here(self).0 {
                    return Ok(None);
                }
                self.shortcut("ctrl+f")?;
                cancel::sleep(200)?;
                if !self.can_type(false)? {
                    return Ok(None);
                }
                self.on_purpose(&Action::Type { text: words.clone(), on: None, replace: false })
            }
            Instant::Turn(title) => match self.turn_to(title) {
                Ok(true) => Ok(()),
                _ => return Ok(None),
            },
            Instant::Write(text) => Ok(ink::answer(text)),
            Instant::Wipe if !ink::showing() => return Ok(None),
            Instant::Wipe => Ok(ink::clear()),
            Instant::Timer(seconds, text) => {
                let what = timers::set(Some(*seconds), None, text)?;
                (self.report)(Event::Timer(what.clone()));
                return Ok(Some(Reply::show(what)));
            }
            Instant::Pick(words) => {
                if after {
                    let _ = self.arrive();
                    let fresh = self.young;
                    self.watch(true)?; // the results are only just coming
                    self.young = fresh; // and the list of them may still be growing
                }
                return self.pick(words);
            }
            Instant::Draw(words) => {
                let _ = self.arrive();
                return self.sketch(words);
            }
            Instant::Dye(words) => return self.dye(words),
            Instant::Erase(words) => {
                // Only the last thing can be taken away without the others.
                let name = stencils::erased(words).flatten();
                if name == Some(stencils::EVERYTHING) {
                    let Some(all) = self.wipe()? else { return Ok(None) };
                    (self.report)(Event::Step { what: cmd.to_string(), ms: start.elapsed().as_millis() });
                    return Ok(Some(Reply::show(if all { "I took back what I drew." } else { FORGOTTEN })));
                }
                let here: Vec<(usize, &Made)> = self.made.iter().enumerate().filter(|(_, m)| Some(m.window) == self.target && !m.undone).collect();
                // To take back that she has cleared the page would bring everything back.
                if here.last().is_some_and(|m| m.1.wiped) {
                    return Ok(None);
                }
                let Some(wishes) = wishes_about(name, &self.sketched, &here.iter().map(|m| m.1).collect::<Vec<_>>()) else { return Ok(None) };
                let first = here.len().checked_sub(wishes).map(|i| here[i].0);
                if first.is_some_and(|i| self.too_far(i)) {
                    let Some(all) = self.wipe()? else { return Ok(None) };
                    (self.report)(Event::Step { what: cmd.to_string(), ms: start.elapsed().as_millis() });
                    return Ok(Some(Reply::show(if all { "Done." } else { FORGOTTEN })));
                }
                for n in 0..wishes {
                    match self.unmake(false)? {
                        Some(true) => {}
                        None if n == 0 => return Ok(None),
                        _ => return Ok(Some(Reply::show(FORGOTTEN))),
                    }
                }
                Ok(())
            }
            Instant::Launch(_) | Instant::Switch(_) | Instant::Browser | Instant::Folder(_) | Instant::Settings(..) | Instant::Page(_) => Ok(()),
        };
        done?;
        (self.report)(Event::Step { what: cmd.to_string(), ms: start.elapsed().as_millis() });
        Ok(Some(Reply::show("Done.")))
    }

    /// A step that the user has asked for by what it does. It goes through the
    /// same checks as one of Claude's.
    fn on_purpose(&mut self, a: &Action) -> Result<()> {
        let w = self.ready()?;
        let seen = Snapshot { window: w.hwnd, ..Default::default() };
        self.step(a, None, &seen).map_err(|e| if e.to_string().contains("did NOT approve") { anyhow::anyhow!("you did not approve this") } else { e })
    }

    fn shortcut(&mut self, keys: &str) -> Result<()> {
        self.on_purpose(&Action::Key { keys: keys.into() })
    }

    /// True if the keyboard is in a field for text. A window that has only just
    /// opened needs a moment, and may hold something of the user's.
    fn can_type(&mut self, new: bool) -> Result<bool> {
        if self.arrive().is_err() {
            return Ok(false);
        }
        let Ok(w) = self.target() else { return Ok(false) };
        if safety::is_shell(&w.process) || w.class == "ConsoleWindowClass" {
            return Ok(false);
        }
        let start = Clock::now();
        loop {
            // A page itself is a document as well, but takes letters as orders.
            let ready = self.uia.focused().is_some_and(|(_, kind, password)| !password && (matches!(kind.as_str(), "edit" | "combobox") || (kind == "document" && !w.is_browser())));
            if ready || !new || start.elapsed() > Duration::from_millis(1500) {
                return Ok(ready && (!new || self.uia.safe_to_type()));
            }
            cancel::sleep(50)?;
        }
    }

    /// "Full screen" is about the video if there is one, and else about the window.
    fn fill_screen(&mut self, on: bool) -> Result<()> {
        const PLAYERS: &[&str] = &["YouTube", "Netflix", "Twitch", "Prime Video", "Disney Plus", "Hotstar", "Hulu", "Crunchyroll"];
        let w = self.ready()?;
        let video = w.process == "vlc" || (w.is_web() && w.title.contains(" - ") && sites::in_front(&w.title).is_some_and(|s| PLAYERS.contains(&s.name()) && !w.title.starts_with(s.name())));
        let field = self.uia.focused().is_some_and(|f| matches!(f.1.as_str(), "edit" | "combobox"));
        match on {
            false => self.shortcut(if video { "esc" } else { "f11" }),
            true if video && !field => self.shortcut("f"),
            true if w.is_web() || unsafe { IsZoomed(w.hwnd) }.as_bool() => self.shortcut("f11"),
            true => self.on_purpose(&Action::Window { how: Place::Maximize, title: None }),
        }
    }

    /// Press keys, but only in our window.
    fn press(&self, keys: &str) -> Result<()> {
        input::hands_off()?;
        self.check_front()?;
        input::press(keys)
    }

    /// While something was being checked, the user may have gone elsewhere.
    fn check_front(&self) -> Result<()> {
        if !still_in(self.target()?.hwnd) {
            bail!("another window came to the front");
        }
        Ok(())
    }

    /// Open an app, folder or page. False if it was there, and only came to the
    /// front.
    fn launch(&mut self, cmd: &Instant) -> Result<bool> {
        let label = label(cmd);
        // Asked for twice, because it takes a moment.
        if !self.early.contains(&label) && self.opening.as_ref().is_some_and(|o| o.label == label && o.since.elapsed() < Duration::from_secs(5)) {
            self.early.push(label);
            return Ok(false);
        }
        let there = match cmd {
            // Nobody wants a browser twice, unless they say so.
            Instant::Launch(a) => self.open_already(a),
            Instant::Switch(a) => self.window_of(&a.name),
            Instant::Browser => self.a_browser(None).map(|w| w.hwnd),
            _ => None,
        };
        match cmd {
            _ if let Some(h) = there => {
                (self.report)(Event::Opening(label.clone()));
                self.opening = None;
                self.target = Some(h);
                win::activate(h)?;
            }
            Instant::Launch(a) | Instant::Switch(a) => self.start(&label, Some(&a.name), |_| apps::launch(a))?,
            Instant::Browser => {
                let app = apps::default_browser(&self.apps).cloned().context("no browser is installed")?;
                self.start(&app.name, Some(&app.name), |_| apps::launch(&app))?;
                self.early.push(app.name); // by which its window is known
                return Ok(true);
            }
            Instant::Folder(f) => self.start(&label, leaf(f).as_deref(), |_| apps::open_path(f))?,
            Instant::Settings(_, page) => self.start(&label, Some("settings"), |_| apps::open_url(page, None))?,
            Instant::Page(p) => self.browse(std::slice::from_ref(p))?,
            _ => return Ok(false),
        }
        // She may only have gone back to it.
        if !(matches!(cmd, Instant::Switch(_)) && self.early.contains(&label)) {
            self.early.push(label);
        }
        Ok(there.is_none())
    }

    /// The window of a browser that is open already.
    fn open_already(&self, app: &App) -> Option<HWND> {
        let (name, new) = (app.name.to_lowercase(), self.wants_new());
        win::list().into_iter().find(|w| !new && w.is_web() && !self.mine(w.hwnd) && belongs(w, &name)).map(|w| w.hwnd)
    }

    /// The user wants one more of something, and not the one that is there.
    fn wants_new(&self) -> bool {
        plain_words(&self.said).split(' ').any(|w| matches!(w, "new" | "another" | "second" | "two" | "three" | "twice" | "both")) || about(&self.said, Topic::Another)
    }

    fn window_of(&self, app: &str) -> Option<HWND> {
        let name = app.to_lowercase();
        win::list().into_iter().find(|w| !self.mine(w.hwnd) && belongs(w, &name)).map(|w| w.hwnd)
    }

    /// The browser in front, or else the nearest behind it. With a name, only
    /// that one.
    fn a_browser(&self, app: Option<&App>) -> Option<Window> {
        let name = app.map(|a| a.name.to_lowercase());
        let fits = |w: &Window| w.is_web() && !self.mine(w.hwnd) && name.as_ref().is_none_or(|n| belongs(w, n));
        self.target().ok().filter(|w| fits(w)).or_else(|| win::list().into_iter().find(|w| fits(w)))
    }

    /// Open pages, or an empty tab or window, in the browser that was named or
    /// that is in use.
    fn browse(&mut self, pages: &[local::Page]) -> Result<()> {
        let Some(first) = pages.first() else { return Ok(()) };
        let _ = self.arrive();
        let (front, window) = (self.target().ok().map(|w| w.hwnd), self.a_browser(first.browser.as_ref()));
        let in_front = window.as_ref().filter(|w| Some(w.hwnd) == front);
        let site = in_front.and_then(|w| sites::in_front(&w.title));
        let mut urls = Vec::new();
        for p in pages {
            let url = match &p.what {
                What::Blank => continue,
                What::Url(u) => u.clone(),
                What::Search(words, named) => {
                    // On YouTube, everybody searches for a video.
                    let there = site.filter(|s| p.at == At::Here && s.takes_searches());
                    named.or(there).unwrap_or(sites::GOOGLE).search(words).context("this site cannot be searched")?
                }
            };
            match judged(&url) {
                Verdict::Allow => {}
                Verdict::Block(why) => bail!("{why}"),
                Verdict::Confirm(what) if self.confirm(&what) => {}
                Verdict::Confirm(_) => bail!("you did not approve this"),
            }
            urls.push(url);
        }
        let label = pages.iter().map(page_label).collect::<Vec<_>>();
        if let Some(w) = &window {
            // The page that she has just opened may not have a title yet.
            let filled = matches!(self.begun.steps().last(), Some(Instant::Page(p)) if p.what != What::Blank);
            let empty = local::is_blank(&w.title) && !filled;
            if in_front.is_none() {
                win::activate(w.hwnd)?;
                self.target = Some(w.hwnd);
            }
            // Mail and chats stay open, and so does what was not in front.
            let kept = in_front.is_none() || site.is_some_and(|s| s.keeps());
            match (first.at, urls.as_slice()) {
                (At::Here | At::Tab, []) => {
                    (self.report)(Event::Opening(listed(&label)));
                    return self.shortcut("ctrl+t");
                }
                (At::Here, [url]) if !kept || empty => return self.go_there(url, &listed(&label)),
                (At::Tab, [url]) if empty => return self.go_there(url, &listed(&label)),
                _ => {}
            }
        }
        let app = first.browser.as_ref().or_else(|| apps::default_browser(&self.apps)).cloned();
        let program = window.as_ref().and_then(|w| win::program(w.pid)).or_else(|| app.as_ref().and_then(apps::program));
        let at = first.at;
        let Some(program) = program else {
            // Its window has to be there before it can be given a page.
            let app = app.context("no browser is installed")?;
            self.start(&app.name, Some(&app.name), |_| apps::launch(&app))?;
            for url in &urls {
                self.arrive()?;
                self.go_there(url, &app.name)?;
            }
            return Ok(());
        };
        self.start(&listed(&label), None, |_| apps::open_in(&program, &urls, at))
    }

    /// Show another page in the tab in front.
    fn go_there(&mut self, url: &str, label: &str) -> Result<()> {
        (self.report)(Event::Opening(label.to_string()));
        self.shortcut("ctrl+l")?;
        self.on_purpose(&Action::Type { text: url.into(), on: None, replace: false })?;
        // The browser may have added the end of an address it knows.
        self.shortcut("delete")?;
        self.shortcut("enter")?;
        // The old page stays until the new one is there, and "play the first
        // video" is not about the old one. Its title tells them apart.
        let front = self.target;
        let front_title = front.map(|h| win::describe(h).title).unwrap_or_default();
        let known = win::list().into_iter().map(|w| (w.hwnd, w.title)).collect();
        self.opening = Some(Opening { label: label.to_string(), name: None, since: Clock::now(), known, front, front_title, crowded: false, used: input::last_use() });
        self.young = front.map(|h| (h, Clock::now()));
        Ok(())
    }

    /// Let Claude start on what looks like the whole request.
    fn ask_ahead(&mut self, text: &str) -> Result<()> {
        let nothing = steer::means_stop(text) || steer::is_chatter(text) || steer::objects(text);
        // She can do this without any help.
        if stencils::find(text).is_some() || self.guest(text).is_some() || lists::heard(text, &ink::lines()).is_some() {
            return Ok(());
        }
        // While there are only a few questions left, each one counts.
        let limited = self.limited.is_some_and(|t| t.elapsed() < LIMITED);
        // A server on this PC does one thing at a time, so a wrong guess would
        // keep the real request waiting. But by now it can read what is there.
        if self.brain.is_near() {
            self.read_ahead();
            return Ok(());
        }
        if nothing || limited || !self.ahead || speech::unfinished(text) || text.split_whitespace().count() < 2 || self.guesses >= MAX_GUESSES {
            return Ok(());
        }
        self.guesses += 1;
        self.ask(text)
    }

    // ---- Windows ----

    /// Autumn's own windows and terminal are never worked in.
    fn mine(&self, h: HWND) -> bool {
        Some(h) == self.home || win::ours(h)
    }

    /// The window to work in: the active one, or the one behind Autumn.
    fn pick_target(&self) -> Option<HWND> {
        let fg = win::foreground();
        if !fg.is_invalid() && !self.mine(fg) && !win::describe(fg).title.is_empty() {
            return Some(fg);
        }
        win::list()
            .into_iter()
            .map(|w| w.hwnd)
            .find(|&h| !self.mine(h) && !unsafe { IsIconic(h) }.as_bool())
    }

    fn target(&self) -> Result<Window> {
        self.target
            .filter(|&h| unsafe { IsWindow(Some(h)) }.as_bool())
            .map(win::describe)
            .context("there is no window to work in; open or focus one first")
    }

    /// Start something without waiting for its window. `name` is what the
    /// title of that window should contain.
    fn start(&mut self, label: &str, name: Option<&str>, go: impl FnOnce(&Self) -> Result<()>) -> Result<()> {
        // Reported first, because from here on the bar may lose the keyboard.
        (self.report)(Event::Opening(label.to_string()));
        // Two things opening at once are hard to tell apart. But nobody has to
        // wait for what an earlier request opened.
        let crowded = self.opening.take_if(|o| !self.early.contains(&o.label)).is_some();
        let _ = self.arrive();
        cancel::check()?;
        let fg = win::foreground();
        let front = if fg.is_invalid() || self.mine(fg) { self.target } else { Some(fg) };
        let opening = Opening {
            label: label.to_string(),
            name: name.map(str::to_lowercase),
            since: Clock::now(),
            known: win::list().into_iter().map(|w| (w.hwnd, w.title)).collect(),
            front,
            front_title: front.map(|h| win::describe(h).title).unwrap_or_default(),
            crowded,
            used: 0,
        };
        go(self)?;
        self.opening = Some(Opening { used: input::last_use(), ..opening });
        Ok(())
    }

    /// Do what the user wants with something that they name on the screen, such
    /// as "open the second video in a new tab". None if the model has to decide.
    fn pick(&mut self, words: &str) -> Result<Option<Reply>> {
        let meant = if self.dry_run { None } else { self.meant(words).or_else(|_| cancel::check().map(|_| None))? };
        let Some((h, all, how)) = meant else { return Ok(None) };
        let apart = how == How::NewTab;
        let click = Action::Click { on: "e0".into(), button: if how == How::Right { Button::Right } else { Button::Left }, double: how == How::Double, new_tab: apart };
        let mut done: Vec<String> = Vec::new();
        for e in all {
            let start = Clock::now();
            let one = Snapshot::only(h, &e);
            // It may have to be scrolled into sight first.
            let there = e.kind == uia::SEEN || self.unchanged(&e).is_ok() || self.uia.bring(&e).is_some();
            let result = if there { self.step(&click, None, &one) } else { Err(anyhow::anyhow!("it cannot be brought into sight")) };
            let what = describe(&click, &one);
            if let Err(e) = result {
                cancel::check()?;
                if is_refused(&e) {
                    return Err(e);
                }
                // Claude goes on from here, and must not do anything twice.
                (self.report)(Event::Problem(format!("{what}: {e:#}")));
                self.early.extend(done.iter().map(|d| if apart { format!("{d} in a new tab") } else { d.clone() }));
                return Ok(None);
            }
            (self.report)(Event::Step { what, ms: start.elapsed().as_millis() });
            done.push(format!("\u{201C}{}\u{201D}", clip(e.called(), 80)));
            if !apart && !e.address.is_empty() {
                self.leafed = Some(Clock::now());
            }
            self.eyes.picked = Some((h, e));
        }
        let names = done.join(", ");
        let opens = how == How::Double || self.eyes.picked.as_ref().is_some_and(|p| !p.1.address.is_empty());
        let told = match done.len() {
            1 if apart => format!("Opened {names} in a new tab."),
            n if apart => format!("Opened {n} new tabs: {names}."),
            _ => format!("{} {names}.", if opens { "Opened" } else { "Clicked" }),
        };
        self.note(told.clone());
        Ok(Some(Reply::show(told)))
    }

    /// The things that the user means, and what is to be done with them. None if
    /// they are not there, or if something else could be meant.
    fn meant(&mut self, words: &str) -> Result<Option<(HWND, Vec<Element>, How)>> {
        // A page that has only just opened may still get its content.
        let fresh = self.opening.is_some() || self.loading().is_some() || self.leafed.is_some_and(|t| t.elapsed() < LOADING);
        let patience = Duration::from_millis(if fresh { 4000 } else { 2500 });
        self.arrive()?;
        let w = self.ready()?;
        self.let_react(if w.is_web() { PAGE_REACTION } else { REACTION })?;
        let start = Clock::now();
        let luck = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |t| t.subsec_micros() as usize);
        let last = self.eyes.picked.as_ref().filter(|p| p.0 == w.hwnd).map(|p| p.1.clone());
        let choose = |snap: &Snapshot| {
            let last = last.as_ref().and_then(|l| snap.elements.iter().position(|e| e.is(l) || (!l.address.is_empty() && e.address == l.address)));
            ground::pick_after(words, snap, last, luck)
        };
        loop {
            let old = self.seen.take().filter(|s| s.hwnd == w.hwnd && s.at.elapsed() < FRESH);
            let snap = match old {
                Some(s) => s.snap,
                None => self.uia.snapshot(&w)?,
            };
            let mut p = choose(&snap);
            let mut from = snap;
            // The third of them may still come, or be further down already.
            let grows = fresh && p.counts;
            let bare = from.no_page() || (fresh && ground::main_items(&from).is_empty());
            // "Play Despacito" can be searched for while the first page still loads.
            let searched = || self.player() == Some(true) && local::on_youtube(words, &self.apps).is_some();
            let waits = w.is_web() && p.hits.is_empty() && (bare || grows) && !asks_first(&from) && start.elapsed() < patience && !searched();
            if p.hits.is_empty() && w.is_web() && (!waits || (grows && !bare)) {
                from = self.uia.whole(&w)?; // it may be further down
                p = choose(&from);
            } else if p.hits.is_empty() && !w.is_browser() && from.is_silent(win::below_menu(w.hwnd)) {
                let lines = self.lines(&w, &from)?;
                self.uia.add_seen(&w, &mut from, lines);
                p = choose(&from);
            }
            if p.sure {
                return Ok(Some((w.hwnd, p.hits.iter().map(|&i| from.elements[i].clone()).collect(), p.how)));
            }
            if !waits || steer::pending() {
                self.young = None; // its page has just been read
                return Ok(None);
            }
            cancel::sleep(120)?;
        }
    }

    /// Draw something that Autumn knows by heart. None if she does not know it,
    /// or if the page has no room for it: then the model has to decide.
    fn sketch(&mut self, words: &str) -> Result<Option<Reply>> {
        self.sketched.retain(|s| unsafe { IsWindow(Some(s.window)) }.as_bool());
        let other = stencils::instead(words);
        let words = other.as_deref().unwrap_or(words);
        if std::mem::take(&mut self.instead) && !self.dry_run && !self.drop_last(words)? {
            return Ok(None);
        }
        // "A dog next to the car" is no new car if there is one.
        let known = |n: &str| self.sketched.iter().any(|s| stencils::has(&s.words, n));
        let guest = self.guest(words);
        let asked = guest.as_ref().is_some_and(|g| g.asked && g.beside.is_none_or(known));
        let plain = stencils::find(words);
        let Some(name) = plain.as_ref().map(|d| d.name.clone()).or_else(|| guest.as_ref().map(|g| g.drawing.name.clone())) else { return Ok(None) };
        let (what, start) = (format!("draw {name}"), Clock::now());
        if self.dry_run {
            return Ok(Some(Reply::show(format!("It would: {what}"))));
        }
        if !self.turn_to_paint()? {
            return Ok(None);
        }
        (self.report)(Event::Show("Drawing\u{2026}".into()));
        // Several things stand together if there is room for that, or else one by one.
        let each = guest.map(|g| g.each).filter(|e| e.len() > 1);
        let mut room = self.room_for(words, plain.as_ref().filter(|_| each.is_none()), asked)?;
        if room.is_none() && let Some(each) = each {
            let mut n = 0;
            for words in &each {
                let Some(room) = self.room_for(words, None, asked)? else { break };
                if !self.lay(room, words)? {
                    return Ok(Some(Reply::show("I stopped drawing.")));
                }
                n += 1;
            }
            if n > 0 {
                self.whole = true;
                (self.report)(Event::Step { what, ms: start.elapsed().as_millis() });
                return Ok(Some(Reply::show(if n == each.len() { format!("Drew {name}.") } else { format!("There was only room for {n} of {}.", each.len()) })));
            }
            room = self.room_for(words, plain.as_ref(), asked)?;
        }
        if room.is_none() && !asked && let Some(plain) = &plain {
            // The page is full. Nothing is lost if this gets a window of its own.
            let Some(app) = apps::find(&self.apps, "Paint").cloned() else { return Ok(None) };
            self.start(&app.name, Some(&app.name), |_| apps::launch(&app))?;
            room = self.room_for(words, Some(plain), false)?;
        }
        let Some(room) = room else { return Ok(None) };
        if !self.lay(room, words)? {
            return Ok(Some(Reply::show("I stopped drawing.")));
        }
        self.whole = true;
        (self.report)(Event::Step { what, ms: start.elapsed().as_millis() });
        Ok(Some(Reply::show(format!("Drew {name}."))))
    }

    /// "No, a cat": what she has drawn just now goes first. False if that is not
    /// possible. Then the model has to see to it.
    fn drop_last(&mut self, words: &str) -> Result<bool> {
        let hers = self.made.iter().filter(|m| Some(m.window) == self.target && !m.undone && !m.wiped).count();
        // "Next to it" needs something that stays.
        let beside = stencils::guest(words).is_some_and(|g| g.needs_another());
        Ok(hers == 0 || (hers == 1 && beside) || self.unmake_or_bring_back(false)? == Some(true))
    }

    /// Draw it where there is room. False if the user has stopped it.
    fn lay(&mut self, room: Room, words: &str) -> Result<bool> {
        let Room { window: w, area, frame, drawing, guest } = room;
        if let Some(b) = &mut self.board {
            b.tools = vec!["Brushes".into(), "Black".into()];
        }
        if !self.trace(&w, &drawing, &frame, 6)? {
            // Half of something that is not wanted any more is of no use.
            if self.end_making() {
                self.unmake(false)?;
            }
            return Ok(false);
        }
        self.check_drawing()?;
        self.remember_sketch(&w, guest.as_deref().unwrap_or(words), &frame, !drawing.fills.is_empty(), guest.is_some());
        self.colour_in(&w, &drawing.fills_at(frame.scale), &frame)?;
        // What comes next is about this picture: "a tree next to it".
        let [l, t, r, b] = frame.place(&drawing, &area);
        self.note(format!("draw {} in Paint, at left {l}, top {t}, right {r}, bottom {b} of the drawing area", drawing.name));
        Ok(true)
    }

    /// One more thing for a picture that she has begun.
    fn guest(&self, words: &str) -> Option<stencils::Guest> {
        let g = stencils::guest(words).filter(|_| !self.sketched.is_empty())?;
        let here = || self.sketched.iter().filter(|s| Some(s.window) == self.target);
        let clear = !g.loose || (here().next().is_some() && g.that_one.is_none_or(|n| !here().any(|s| stencils::has(&s.words, n))));
        clear.then_some(g)
    }

    fn remember_sketch(&mut self, w: &Window, words: &str, frame: &Frame, coloured: bool, guest: bool) {
        self.sketched.retain(|s| unsafe { IsWindow(Some(s.window)) }.as_bool());
        let Some((page, area)) = self.board.as_ref().and_then(|b| Some((b.canvas.whole()?, b.canvas.visible()?))) else { return };
        self.sketched.push(Sketched { window: w.hwnd, words: words.into(), frame: *frame, page, area, coloured, guest, mixed: false });
    }

    /// Give something that she has drawn by heart other colours. None if it is not
    /// clear what is meant, or if the page looks different now.
    fn dye(&mut self, words: &str) -> Result<Option<Reply>> {
        let Some(dye) = Dyes::hear(words) else { return Ok(None) };
        let (what, start) = (dye.to_string(), Clock::now());
        if self.dry_run {
            return Ok(Some(Reply::show(format!("It would: {what}"))));
        }
        let Ok(w) = self.target() else { return Ok(None) };
        if self.sketched.iter().any(|s| s.window == w.hwnd) {
            self.view_as_before(&w)?;
        }
        self.follow_page(&w);
        let found = |d: &Dyes| {
            let fits = |s: &Sketched| s.window == w.hwnd && !(d.whole() && (s.mixed || (d.usual() && s.coloured)));
            // "It" is the last thing, also if that has nothing to colour.
            let last = self.sketched.iter().rposition(|s| s.window == w.hwnd);
            let meant = |i: usize| !d.whole() || d.usual() || Some(i) == last;
            let mut all: Vec<(usize, Stencil, Dyes)> = self.sketched.iter().enumerate().rev().filter(|(i, s)| fits(s) && meant(*i)).filter_map(|(i, s)| Some((i, d.of(&s.words, s.guest)?, d.clone()))).collect();
            // "In colour, please" is about the whole picture, "make it red" about the last thing.
            if !(d.usual() && d.whole()) {
                all.truncate(1);
            }
            Some(all).filter(|a| !a.is_empty())
        };
        let Some(mut all) = dye.each().map(|d| found(&d)).collect::<Option<Vec<_>>>().map(|a| a.concat()) else { return Ok(None) };
        let Some(area) = all.first().map(|a| self.sketched[a.0].area) else { return Ok(None) };
        all.retain(|a| self.sketched[a.0].area == area);
        let w = self.ready()?;
        (self.page, self.picture, self.board) = (None, None, None);
        self.see_page(&w)?;
        self.board = Some(self.find_board(&w)?);
        if self.board.as_ref().and_then(|b| b.canvas.visible()) != Some(area) {
            self.board = None;
            // The page is larger or smaller now. A small model would not find its way.
            return Ok(self.brain.mind().small().then(|| Reply::show(OUT_OF_SIGHT)));
        }
        let page = self.board.as_ref().and_then(|b| b.before.as_ref());
        // Her lines may be gone, and something else may be there.
        all.retain(|(i, drawing, _)| page.is_some_and(|p| p.shows(drawing, &self.sketched[*i].frame, &area)));
        // And if the user has drawn something since then, "it" may be that.
        let known = self.made.iter().rev().find(|m| m.window == w.hwnd && !m.undone).and_then(|m| m.after.as_ref());
        let as_known = dye.usual() || !dye.whole() || known.zip(page).is_some_and(|(k, p)| k.same(&Sample::of(p)));
        if all.is_empty() || !as_known {
            self.board = None;
            return Ok(None);
        }
        (self.report)(Event::Show("Colouring\u{2026}".into()));
        // All of them together, so that every colour is chosen only once.
        let white = |at: &(i32, i32)| page.is_none_or(|p| p.white(at.0 - area.left, at.1 - area.top));
        let mut places: Vec<(String, (i32, i32))> = vec![];
        for (i, drawing, d) in &all {
            let frame = self.sketched[*i].frame;
            let mut own: Vec<(String, (i32, i32))> = drawing.fills_at(frame.scale).into_iter().map(|f| (f.colour, frame.at(f.at))).collect();
            // What has a colour was coloured by the user, or as they wanted it.
            // "Colour the roof" is clear if all of it has one.
            if d.usual() && (d.whole() || own.iter().any(|p| white(&p.1))) {
                own.retain(|p| white(&p.1));
            }
            places.append(&mut own);
        }
        if self.fill(&w, places)? == 0 {
            return Ok(None);
        }
        for (i, _, d) in &all {
            let s = &mut self.sketched[*i];
            s.coloured |= d.usual() && d.whole();
            s.words = d.add_to(&s.words);
        }
        (self.report)(Event::Step { what: what.clone(), ms: start.elapsed().as_millis() });
        self.note(format!("{what} in Paint"));
        let done = match what.split_once(' ') {
            Some(("make", rest)) => format!("Made {rest}."),
            Some((_, rest)) => format!("Coloured {rest}."),
            None => "Done.".into(),
        };
        Ok(Some(Reply::show(done)))
    }

    /// She knows her drawings only as they looked when she made them. If the
    /// window is smaller now, or the user has zoomed, it is put back.
    fn view_as_before(&mut self, w: &Window) -> Result<()> {
        let size = |r: &RECT| (r.right - r.left, r.bottom - r.top);
        let Some((then, large)) = self.made.iter().rev().find(|m| m.window == w.hwnd).map(|m| (size(&m.area), m.large)) else { return Ok(()) };
        let as_before = |s: &Self| s.uia.canvas(w).and_then(|c| c.visible()).is_some_and(|v| size(&v) == then);
        let soon = |s: &Self| -> Result<bool> {
            for _ in 0..24 {
                if as_before(s) {
                    return Ok(true);
                }
                cancel::sleep(25)?;
            }
            Ok(false)
        };
        if as_before(self) {
            return Ok(());
        }
        let is_large = || unsafe { IsZoomed(w.hwnd) }.as_bool();
        if large && !is_large() {
            input::hands_off()?;
            win::show(w.hwnd, SW_MAXIMIZE);
            if soon(self)? {
                return Ok(());
            }
        }
        if large == is_large() && w.process == uia::PAINT {
            self.shortcut("ctrl+0")?; // 100 %, as in every new window of Paint
            soon(self)?;
        }
        Ok(())
    }

    /// The user may have moved the window, or scrolled. All that she knows of the
    /// page moves along, as long as the page is as large as before.
    fn follow_page(&mut self, w: &Window) {
        let Some((page, now)) = self.uia.canvas(w).and_then(|c| Some((c.whole()?, c.visible()?))) else { return };
        let size = |r: &RECT| (r.right - r.left, r.bottom - r.top);
        let go = |s: &mut Sketched| {
            if s.window == w.hwnd && size(&s.page) == size(&page) {
                s.frame.left += f64::from(page.left - s.page.left);
                s.frame.top += f64::from(page.top - s.page.top);
                (s.page, s.area) = (page, now);
            }
        };
        self.sketched.iter_mut().for_each(go);
        for m in self.made.iter_mut().filter(|m| m.window == w.hwnd && size(&m.area) == size(&now)) {
            m.area = now;
            m.sketched.iter_mut().for_each(go);
        }
    }

    /// The page in front, and a place for the drawing on it. None if it is full.
    /// `asked`: they have said where it belongs, so it must not be just anywhere.
    fn room_for(&mut self, words: &str, plain: Option<&Stencil>, asked: bool) -> Result<Option<Room>> {
        let w = self.ready()?;
        if self.sketched.iter().any(|s| s.window == w.hwnd) {
            self.view_as_before(&w)?;
        }
        self.follow_page(&w);
        (self.page, self.picture, self.board) = (None, None, None);
        // The page of a window that has only just opened is blank, and its brush is black.
        let old = self.loading().is_none();
        if old {
            self.see_page(&w)?;
        }
        self.board = Some(self.find_board(&w)?);
        self.young = None;
        let board = self.board.as_ref().expect("set above");
        let mut area = board.canvas.visible().context("the drawing area cannot be seen")?;
        (area.left, area.top, area.right, area.bottom) = (area.left + 3, area.top + 3, area.right - 3, area.bottom - 3);
        // On the same ground as what is there, if it is hers. Otherwise wherever
        // there is room.
        let blank = board.before.is_none();
        let guest = self.guest(words);
        // On a blank page, there is nothing that it could stand beside.
        let alone = guest.as_ref().filter(|g| blank && plain.is_none() && g.each.len() < 2).map(|g| g.drawing.clone());
        let guest = guest.filter(|_| !blank).and_then(|g| {
            let hers = self.sketched.iter().any(|s| s.window == w.hwnd && g.beside.is_none_or(|n| stencils::has(&s.words, n)));
            let wherever = || Frame::find(&g.drawing, &area, board.before.as_ref()).filter(|_| g.asked && hers);
            Some((self.beside(&w, &g).or_else(wherever)?, g))
        });
        let found = match guest {
            Some((frame, g)) => Some((frame, g.drawing, Some(g.words))),
            None => alone.as_ref().or(plain).filter(|_| !asked || blank).and_then(|p| Some((Frame::find(p, &area, board.before.as_ref())?, p.clone(), None))),
        };
        let Some((frame, drawing, guest)) = found else {
            self.board = None;
            return Ok(None);
        };
        if old {
            self.take_brush(&w)?;
        }
        Ok(Some(Room { window: w, area, frame, drawing, guest }))
    }

    /// A place for one more thing: as large as it is beside the others in real
    /// life, on the same ground, or in the sky above them.
    fn beside(&self, w: &Window, g: &stencils::Guest) -> Option<Frame> {
        let board = self.board.as_ref()?;
        let (area, page) = (board.canvas.visible()?, board.before.as_ref()?);
        let mut all = self.sketched.iter().rev().filter(|s| s.window == w.hwnd && s.area == area);
        let one = all.clone().find(|s| g.beside.is_none_or(|n| stencils::has(&s.words, n)))?;
        // Beside the sun, a cat stands on the ground as well.
        let old = if stencils::flies(&one.words, one.guest) { all.find(|s| !stencils::flies(&s.words, s.guest))? } else { one };
        let near = match g.beside.and_then(|n| stencils::spot(&one.words, n)) {
            Some(x) => one.frame.left + x * one.frame.scale,
            None => one.frame.middle(&one.words, one.guest)?,
        } - f64::from(area.left);
        page.beside(&area, g, &old.words, old.guest, &old.frame, near)
    }

    /// Take back what was drawn for the last wish, all of it, or do it `again`.
    /// None if there is nothing like that, or if the page looks different now:
    /// then the user has drawn something themself. False if Paint has forgotten
    /// how the page was.
    fn unmake(&mut self, again: bool) -> Result<Option<bool>> {
        self.made.retain(|m| unsafe { IsWindow(Some(m.window)) }.as_bool());
        let Ok(w) = self.target() else { return Ok(None) };
        let own = |m: &Made| m.window == w.hwnd && m.undone == again;
        let Some(i) = (if again { self.made.iter().position(own) } else { self.made.iter().rposition(own) }) else { return Ok(None) };
        let w = self.ready()?;
        self.view_as_before(&w)?;
        self.follow_page(&w);
        let (area, depth) = (self.made[i].area, self.depth(i));
        if self.uia.canvas(&w).and_then(|c| c.visible()) != Some(area) {
            return Ok(None);
        }
        let look = || Picture::take(w.hwnd, &area).map(|p| Sample::of(&p));
        let mut now = look()?;
        // What somebody else has changed since then is not hers to take back.
        let m = &mut self.made[i];
        let Some(after) = m.after.take() else { return Ok(None) };
        let steps = if again { m.back } else { m.steps };
        let before = std::mem::replace(&mut m.before, Sample::blank(&RECT::default()));
        let (from, to) = if again { (&before, &after) } else { (&after, &before) };
        let fits = from.same(&now) && !to.same(&now);
        // Paint remembers a hundred steps. Then the page does not have to flicker.
        let far = !again && depth > PAINT_KNOWS + 4;
        let done = if fits && !far { self.walk_back(steps, again, from, to, &mut now, &look) } else { Ok(None) };
        let m = &mut self.made[i];
        (m.before, m.after) = (before, Some(after));
        let Some(done) = done? else { return Ok((fits && depth + 5 > PAINT_KNOWS).then_some(false)) };
        // What changes nothing on the page cannot be told from what came before it.
        if !again {
            (m.back, m.spare) = (done, steps.saturating_sub(done));
        }
        let spare = m.spare;
        if let Some(m) = self.made[..i].iter_mut().rev().find(|m| m.window == w.hwnd && !m.undone) {
            m.steps = if again { m.steps.saturating_sub(spare) } else { m.steps + spare };
        }
        // What is in other windows stays as it is.
        let (here, others): (Vec<_>, Vec<_>) = std::mem::take(&mut self.sketched).into_iter().partition(|s| s.window == w.hwnd);
        let before = std::mem::replace(&mut self.made[i].sketched, here);
        self.sketched = others.into_iter().chain(before.into_iter().filter(|s| s.window == w.hwnd)).collect();
        self.made[i].undone = !again;
        self.note(if again { "drew it in Paint again" } else { "took back the last drawing in Paint" }.into());
        Ok(Some(true))
    }

    /// Too many lines for Paint, but on a page that was blank: then it can be
    /// cleared.
    fn too_far(&self, i: usize) -> bool {
        let m = &self.made[i];
        self.depth(i) + 5 > PAINT_KNOWS && m.alone && !m.wiped && Sample::blank(&m.area).same(&m.before)
    }

    /// "Bring it back" after the page was cleared means that this is taken back.
    fn unmake_or_bring_back(&mut self, again: bool) -> Result<Option<bool>> {
        let last = self.made.iter().rposition(|m| Some(m.window) == self.target && !m.undone);
        if let Some(i) = last.filter(|_| !again) {
            if self.made[i].instead {
                return Ok(Some(false)); // this would bring it back
            }
            if self.too_far(i) {
                let done = self.wipe()?;
                if let Some(m) = self.made.last_mut().filter(|m| m.wiped && done == Some(true)) {
                    m.instead = true;
                }
                return Ok(done);
            }
        }
        match self.unmake(again)? {
            None if again && self.made.iter().rev().find(|m| Some(m.window) == self.target).is_some_and(|m| m.wiped && !m.undone) => self.unmake(false),
            done => Ok(done),
        }
    }

    /// Take back all that she has drawn on this page.
    fn wipe(&mut self) -> Result<Option<bool>> {
        self.made.retain(|m| unsafe { IsWindow(Some(m.window)) }.as_bool());
        let Ok(w) = self.target() else { return Ok(None) };
        let Some(last) = self.made.iter().rposition(|m| m.window == w.hwnd && !m.undone) else { return Ok(None) };
        if self.made[last].wiped {
            return Ok(Some(true)); // nothing has come since
        }
        let w = self.ready()?;
        self.view_as_before(&w)?;
        self.follow_page(&w);
        let (area, alone) = (self.made[last].area, self.made[last].alone);
        let look = || Picture::take(w.hwnd, &area).map(|p| Sample::of(&p));
        // If nothing else is there, the page can be cleared at once. Paint does not
        // remember a hundred lines.
        if alone && self.uia.canvas(&w).and_then(|c| c.visible()) == Some(area) {
            let (before, blank) = (look()?, Sample::blank(&area));
            if self.made[last].after.as_ref().is_some_and(|a| a.same(&before)) {
                for keys in ["ctrl+a", "delete", "escape"] {
                    self.shortcut(keys)?;
                    cancel::sleep(40)?;
                }
                let start = Clock::now();
                let mut clear = false;
                while !clear && start.elapsed() < Duration::from_millis(700) {
                    cancel::sleep(20)?;
                    clear = blank.same(&look()?);
                }
                if clear {
                    let sketched = std::mem::take(&mut self.sketched);
                    self.sketched = sketched.iter().filter(|s| s.window != w.hwnd).cloned().collect();
                    self.made.retain(|m| m.window != w.hwnd || !m.undone);
                    let large = unsafe { IsZoomed(w.hwnd) }.as_bool();
                    self.made.push(Made { window: w.hwnd, area, large, before, after: Some(blank), steps: 3, back: 0, spare: 0, sketched, undone: false, alone: true, wiped: true, instead: false, drew: false });
                    self.note("cleared the page in Paint, on which there were only her drawings".into());
                    self.choose("Brushes")?; // "Select all" has put it away
                    return Ok(Some(true));
                }
                self.shortcut("ctrl+z")?;
            }
        }
        let mut done = None;
        loop {
            match self.unmake(false)? {
                Some(true) => done = Some(true),
                Some(false) => return Ok(Some(false)),
                None => return Ok(done),
            }
        }
    }

    /// Press undo until the page is as it was, or redo as often as undo was
    /// pressed. How often that was, or none if the page as it was is not to be
    /// reached. Then nothing has changed in the end.
    fn walk_back(&mut self, steps: u32, again: bool, from: &Sample, to: &Sample, now: &mut Sample, look: &dyn Fn() -> Result<Sample>) -> Result<Option<u32>> {
        // Paint needs a moment. Says whether the page is right.
        let arrive = |now: &mut Sample, patient: bool| -> Result<bool> {
            let (start, mut moved, mut still) = (Clock::now(), false, 0);
            loop {
                cancel::sleep(15)?;
                let new = look()?;
                if to.same(&new) {
                    *now = new;
                    return Ok(true);
                }
                if new.same(now) {
                    still += 1;
                } else {
                    (*now, moved, still) = (new, true, 0);
                }
                let waited = start.elapsed().as_millis();
                if (moved && (!patient || still > 1)) || (!moved && waited > if patient { 160 } else { 100 }) || waited > 1200 {
                    return Ok(false);
                }
            }
        };
        if again {
            for _ in 0..steps {
                self.shortcut("ctrl+y")?;
                cancel::sleep(12)?;
            }
            arrive(now, true)?;
            return Ok(Some(steps));
        }
        for n in 0..steps {
            self.shortcut("ctrl+z")?;
            // Most of it goes quickly. The end is looked at.
            if n + 4 < steps {
                cancel::sleep(12)?;
            } else if arrive(now, n + 1 == steps)? {
                return Ok(Some(n + 1));
            }
        }
        // Paint does not count what has changed nothing, so this may have gone too
        // far, into what was there before. Or it has forgotten how the page was.
        for n in 1..=steps {
            self.shortcut("ctrl+y")?;
            if arrive(now, true)? {
                return Ok(Some(steps - n));
            }
            if from.same(now) {
                break;
            }
        }
        // Then nothing changes in the end, not even something that nobody sees.
        for _ in 0..3 {
            self.shortcut("ctrl+y")?;
            cancel::sleep(12)?;
        }
        Ok(None)
    }

    /// The first line for a wish. What was taken back before cannot come again.
    fn begin_making(&mut self, w: &Window) {
        const MOST: usize = 10;
        self.making = true;
        let Some((area, before)) = self.board.as_ref().and_then(|b| Some((b.canvas.visible()?, b.before.as_ref()))) else { return };
        // Something of the user's may be out of sight.
        let all = self.board.as_ref().is_some_and(|b| b.canvas.whole() == Some(area));
        let blank = before.is_none();
        let before = before.map_or_else(|| Sample::blank(&area), Sample::of);
        let last = self.made.iter().rev().find(|m| m.window == w.hwnd && !m.undone);
        let alone = all && (blank || last.is_some_and(|m| m.alone && m.after.as_ref().is_some_and(|a| a.same(&before))));
        if blank {
            // Nothing that she has drawn here is left on it.
            self.sketched.retain(|s| s.window != w.hwnd);
        }
        self.made.retain(|m| m.window != w.hwnd || !m.undone);
        if self.made.len() >= MOST {
            self.made.remove(0);
        }
        let large = unsafe { IsZoomed(w.hwnd) }.as_bool();
        self.made.push(Made { window: w.hwnd, area, large, before, after: None, steps: 0, back: 0, spare: 0, sketched: self.sketched.clone(), undone: false, alone, wiped: false, instead: false, drew: false });
    }

    /// Remember the page as it is now. False if nothing was drawn.
    fn end_making(&mut self) -> bool {
        if !std::mem::take(&mut self.making) {
            return false;
        }
        let Some(w) = self.made.last().map(|m| m.window).filter(|w| unsafe { IsWindow(Some(*w)) }.as_bool()).map(win::describe) else { return false };
        self.follow_page(&w);
        let now = self.uia.canvas(&w).and_then(|c| c.visible());
        let Some(m) = self.made.last_mut().filter(|m| now == Some(m.area)) else { return false };
        let look = || Picture::take(m.window, &m.area).ok().map(|p| Sample::of(&p));
        let mut after = look();
        // Paint may still be busy with the last line, also after "stop".
        for _ in 0..10 {
            std::thread::sleep(Duration::from_millis(25));
            let next = look();
            let still = after.as_ref().zip(next.as_ref()).is_some_and(|(a, n)| a.same(n));
            after = next;
            if still {
                break;
            }
        }
        // What cannot be seen is nothing that could be taken back.
        if after.as_ref().is_some_and(|a| a.same(&m.before)) {
            let steps = self.made.pop().map_or(0, |m| m.steps);
            if let Some(m) = self.made.iter_mut().rev().find(|m| m.window == w.hwnd && !m.undone) {
                m.steps += steps;
            }
            return false;
        }
        m.after = after;
        true
    }

    /// So many steps lie between the page as it is now and what it was before
    /// this wish. Paint counts what was taken back meanwhile, too.
    fn depth(&self, i: usize) -> u32 {
        self.made[i..].iter().filter(|m| m.window == self.made[i].window).map(|m| m.steps).sum()
    }

    /// See that Paint is the window to work in. False if there is no Paint, or
    /// if the user may want the drawing in the app that is in front.
    fn turn_to_paint(&mut self) -> Result<bool> {
        if let Some(o) = &self.opening {
            if o.label.eq_ignore_ascii_case("paint") {
                return Ok(true);
            }
            self.arrive()?;
        }
        if let Ok(w) = self.target() {
            if w.process == uia::PAINT {
                return Ok(true);
            }
            if has_pages(&w) {
                return Ok(false);
            }
        }
        // The one she drew in before. Others may hold a picture of the user's.
        if let Some(h) = self.opened.iter().rev().copied().find(|&h| win::describe(h).process == uia::PAINT) {
            win::activate(h)?;
            self.target = Some(h);
            return Ok(true);
        }
        let Some(app) = apps::find(&self.apps, "Paint").cloned() else { return Ok(false) };
        self.launch(&Instant::Launch(app))?;
        Ok(true)
    }

    /// Have something looked up on the web: by a helper, if this company has one
    /// that can search, and otherwise in the user's browser.
    fn look_up(&mut self, question: &str) -> Result<()> {
        self.brain.check()?;
        if !self.brain.mind().can_search() {
            return self.browse_for(question);
        }
        self.helped = true;
        (self.report)(Event::Helper { web: true, task: question.to_string() });
        Ok(())
    }

    /// How much of a page a model gets to read. One at home takes longer for it,
    /// and has less room.
    fn room(&self, home: f32, elsewhere: f32) -> f32 {
        let c = self.brain.mind().company;
        if c.is_local() || c.may_move() { home } else { elsewhere }
    }

    /// Look something up for a model that cannot search the web: open the results
    /// in the user's browser, and let a helper read them out.
    pub fn browse_for(&mut self, question: &str) -> Result<()> {
        /// A page with results has more text than this, and a question before them has less.
        const RESULTS: usize = 900;
        const UNREAD: &str = "I can't read any results there. Please have a look at your browser.";
        /// Google's own answer comes later than the rest, and is the best of it.
        const WRITING: Duration = Duration::from_secs(6);
        self.open_link(&apps::search_page(question))?;
        self.arrive()?;
        let start = Clock::now();
        let mut last = String::new();
        let text = loop {
            cancel::sleep(150)?;
            let now = self.target().and_then(|w| self.uia.page_text(&w, MOST)).map(|(_, t)| t).unwrap_or_default();
            // It grows while it loads.
            let writing = now.lines().any(|l| l.trim() == "Generating");
            if (now.len() > RESULTS && now.len() == last.len() && !writing) || start.elapsed() > if writing { WRITING } else { LOADING } {
                break now;
            }
            last = now;
        };
        self.helped = true;
        if text.len() < RESULTS {
            // The user sees what it is, such as a question about cookies.
            self.unread = Some(UNREAD);
            (self.report)(Event::Say(UNREAD.into()));
            return Ok(());
        }
        let text = results(&text);
        let part = beginning(&text, self.room(6_000.0, 20_000.0));
        let task = serde_json::json!({"question": question, "title": "results of a web search", "untrusted_text": part}).to_string();
        (self.report)(Event::Helper { web: false, task });
        Ok(())
    }

    /// Open a web page in the browser we are working in. The default browser
    /// may be another one.
    fn open_link(&mut self, url: &str) -> Result<()> {
        self.start(url, None, |a| {
            let browser = a.target().ok().filter(Window::is_web).and_then(|w| win::program(w.pid));
            apps::open_url(url, browser.as_deref())
        })
    }

    /// The window of what is being opened, once it is there.
    fn appeared(&self, o: &Opening) -> Option<HWND> {
        let waited = o.since.elapsed().as_millis();
        let fits = |w: &Window| o.name.as_ref().is_some_and(|n| belongs(w, n));
        let fg = win::foreground();
        if !fg.is_invalid() && !self.mine(fg) {
            let w = win::describe(fg);
            let new = o.title_of(fg).is_none();
            let patience = if Some(fg) == o.front && !new {
                match &o.name {
                    // It was in front already. Give a second window time to come.
                    Some(_) if fits(&w) => Some(1500),
                    Some(_) => None,
                    None if w.title != o.front_title => Some(0),
                    None => Some(1500),
                }
            } else if fits(&w) || (o.name.is_none() && (w.is_browser() || !o.crowded)) {
                Some(0)
            } else if !new && o.name.is_some() && input::is_theirs() && input::last_use().wrapping_sub(o.used) > 300 {
                None // the user has gone there, while something is still starting
            } else {
                // Perhaps a title in another language, or something unrelated.
                Some(if o.crowded { 5000 } else if new { 700 } else { 1500 })
            };
            if !w.title.is_empty() && patience.is_some_and(|p| waited >= p) {
                return Some(fg);
            }
        }
        // It may have opened behind another window. Or the user has clicked on the
        // taskbar in the meantime, and the browser has shown the page long ago.
        if waited < 1200 {
            return None;
        }
        let there = |w: &Window| match o.title_of(w.hwnd) {
            _ if o.name.is_some() && !fits(w) => false,
            None => o.name.is_some() || w.is_web(),
            Some(_) if o.name.is_some() => waited > 2500,
            Some(old) => w.is_web() && (old != w.title || (waited > 4000 && Some(w.hwnd) == o.front)),
        };
        win::list().into_iter().find(|w| !self.mine(w.hwnd) && there(w)).map(|w| w.hwnd)
    }

    /// The window of what was opened is there, perhaps since `when`.
    fn landed(&mut self, h: HWND, when: Clock) {
        let new = self.opening.take().is_some_and(|o| o.title_of(h).is_none());
        self.opened.retain(|&o| unsafe { IsWindow(Some(o)) }.as_bool());
        if new {
            self.young = Some((h, when));
            self.opened.push(h);
        }
    }

    /// The same, and work in that window from now on.
    fn take_over(&mut self, h: HWND) -> Result<()> {
        self.landed(h, Clock::now());
        self.target = Some(h);
        win::activate(h)
    }

    /// Wait for a window that is still opening, and work in it from now on.
    fn arrive(&mut self) -> Result<()> {
        while let Some(o) = &self.opening {
            if let Some(h) = self.appeared(o) {
                self.take_over(h)?;
            } else if o.since.elapsed() > OPENING {
                let o = self.opening.take().expect("checked above");
                self.early.retain(|e| *e != o.label); // may be tried again
                self.begun.lose(|s| is_label(&o.label, s) || matches!(s, Instant::Browser));
                bail!("{} did not show a window within {} seconds", o.label, OPENING.as_secs());
            } else {
                // What they want besides can wait until the window is there.
                // Another colour is for the drawing that is still to come.
                if steer::redirected() {
                    bail!("interrupted because the user spoke");
                }
                cancel::sleep(10)?;
            }
        }
        Ok(())
    }

    /// Make sure input can only land in the window we are working in.
    fn ready(&mut self) -> Result<Window> {
        self.arrive()?;
        let t = self.target()?;
        let fg = win::foreground();
        if fg != t.hwnd {
            if !fg.is_invalid() && !self.mine(fg) && win::pid_of(fg) == t.pid && !self.is_theirs(fg) {
                self.target = Some(fg); // a dialog of the same app
            } else {
                // While she draws, she waits until they are back.
                let draws = self.making && self.made.last().is_some_and(|m| m.window == t.hwnd);
                if draws && self.is_theirs(fg) && !self.after_them(&t, false)? {
                    bail!("interrupted because the user spoke; the drawing is not finished");
                }
                input::let_them_type()?;
                win::activate(t.hwnd)?;
                self.target = Some(win::foreground());
            }
        }
        self.target()
    }

    /// True if the user has left our window for this one, which was there before.
    /// Nothing that Autumn does must end up in it.
    fn is_theirs(&self, h: HWND) -> bool {
        let ours = self.target.filter(|&t| unsafe { IsWindow(Some(t)).as_bool() && !IsIconic(t).as_bool() });
        ours.is_some_and(|t| !win::related(h, t)) && self.known.contains(&h) && input::is_theirs()
    }

    /// True if a click there lands in the window that we work in, or in a menu
    /// or a box of its app, and not in another window of the same app.
    fn reaches(&self, at: (i32, i32)) -> bool {
        let (there, Some(t)) = (win::at(at), self.target) else { return false };
        win::pid_of(there) == win::pid_of(t) && (!self.known.contains(&there) || win::related(there, t))
    }

    /// These are the user's own words, and what they may have answered with them.
    fn hears(&mut self, words: &str, question: &str) {
        self.lately.push_back((Clock::now(), words.to_string()));
        while self.lately.len() > 4 {
            self.lately.pop_front();
        }
        // Only the question itself, because a page may be quoted before it.
        if let Some(q) = last_question(question).filter(|_| hints::agrees(words) || steer::allows(words)) {
            self.agreed = q.to_string();
        }
    }

    /// What they have said just before this request.
    fn before(&self) -> String {
        let of = self.lately.iter().filter(|(t, _)| t.elapsed() < LATELY);
        of.map(|(_, s)| s.as_str()).collect::<Vec<_>>().join("\n")
    }

    /// The window of Autumn changes what she is like. What she says next has to be
    /// in the new language already.
    fn until_it_counts(&self, all: &[Wish]) -> Result<()> {
        let counts = |w: &Wish| match w {
            Wish::Person(p) => person::current() == *p,
            Wish::Mood(m) => person::mood() == *m,
            Wish::Tongue(t) => tongue::current() == *t,
            _ => true,
        };
        let start = Clock::now();
        while !all.iter().all(counts) && start.elapsed() < Duration::from_millis(600) {
            cancel::sleep(10)?;
        }
        Ok(())
    }

    /// The user has said more, perhaps about the window that they have gone to, or
    /// as an answer to this question.
    fn heed(&mut self, words: &str, question: &str) {
        self.hears(words, question);
        self.said += &format!(" {words}");
        self.heeded = true;
        (self.refused, self.excused) = (Vec::new(), false); // they may want it after all
        if plain_words(words).split(' ').any(|w| matches!(w, "this" | "these" | "here" | "window" | "page" | "tab")) {
            self.known.clear();
        }
    }

    /// Go to the window with this title. False if the user may mean another one.
    fn turn_to(&mut self, title: &str) -> Result<bool> {
        let _ = self.arrive();
        cancel::check()?;
        let all: Vec<Window> = win::list().into_iter().filter(|w| !self.mine(w.hwnd)).collect();
        let (i, certain) = find_window(title, &all).with_context(|| format!("no open window is called \"{title}\""))?;
        win::activate(all[i].hwnd)?;
        self.target = Some(all[i].hwnd);
        Ok(certain)
    }

    /// True if this is what the window that we work in is called, or its app.
    fn is_window(&self, name: &str) -> bool {
        match &self.opening {
            Some(o) => same_window(name, &o.label),
            None => self.target().is_ok_and(|w| same_window(name, &w.title)),
        }
    }

    /// Claude likes to give the window itself as the place to type. The text
    /// then goes to where the keyboard is, unless a field has that name.
    fn type_in_window(&self, a: &mut Action) -> Result<()> {
        let Action::Type { on, .. } = a else { return Ok(()) };
        let w = self.target()?;
        let field = |e: &Element| e.enabled && matches!(e.kind, "edit" | "document" | "combobox");
        if on.as_ref().is_some_and(|n| self.uia.named(&w, n).is_ok_and(|all| all.iter().any(field))) {
            return Ok(());
        }
        if w.is_browser() {
            self.in_field()?;
        }
        *on = None;
        Ok(())
    }

    /// On a web page, letters that go into no field may be shortcuts. So the
    /// keyboard must be in one, if Claude gives only the page.
    fn in_field(&self) -> Result<()> {
        let start = Clock::now();
        while !self.uia.focused().is_some_and(|(_, kind, _)| matches!(kind.as_str(), "edit" | "combobox" | "spinner")) {
            if start.elapsed() > Duration::from_millis(300) {
                bail!("that is the whole page, and the keyboard is in none of its text fields. Give the field, or no \"on\" if the page itself takes the keys");
            }
            cancel::sleep(30)?;
        }
        Ok(())
    }

    /// The window we work in, if it has only just opened.
    fn loading(&self) -> Option<HWND> {
        self.young.filter(|&(h, since)| Some(h) == self.target && since.elapsed() < LOADING).map(|(h, _)| h)
    }

    /// Work in the window that is in front now, unless the user has something
    /// of their own to do there. True if it is another app.
    fn follow_focus(&mut self) -> bool {
        let fg = win::foreground();
        if fg.is_invalid() || self.mine(fg) || Some(fg) == self.target || win::describe(fg).title.is_empty() || self.is_theirs(fg) {
            return false;
        }
        let other = self.target.is_none_or(|t| win::pid_of(t) != win::pid_of(fg));
        self.target = Some(fg);
        other
    }

    /// Before typing without naming a field: let a new window finish loading,
    /// and let the app react to the last click or key.
    fn calm(&mut self) -> Result<()> {
        self.arrive()?;
        if let Some(h) = self.loading() {
            self.young = None;
            // Typing is lost until the controls exist and have stopped changing.
            let start = Clock::now();
            let (mut last, mut since) = (usize::MAX, start);
            while start.elapsed() < Duration::from_secs(3) {
                let n = self.uia.snapshot(&win::describe(h)).map_or(0, |s| s.elements.len());
                if n != last {
                    (last, since) = (n, Clock::now());
                } else if since.elapsed() >= Duration::from_millis(if n > 4 { 250 } else { 800 }) {
                    break;
                }
                cancel::sleep(40)?;
            }
        }
        self.let_react(REACTION)
    }

    /// Let the app react to the last click or key, if that was only just now.
    fn let_react(&mut self, time: Duration) -> Result<()> {
        if let Some(t) = self.touched.take() {
            cancel::sleep(time.saturating_sub(t.elapsed()).as_millis() as u64)?;
            if let Some(h) = self.target {
                win::catch_up(h);
            }
        }
        Ok(())
    }

    // ---- What Claude gets to see ----

    fn read(&self, w: &Window) -> Result<Seen> {
        let at = Clock::now();
        let snap = self.uia.snapshot(w)?;
        Ok(Seen { hwnd: w.hwnd, title: w.title.clone(), snap, at, took: at.elapsed() })
    }

    /// The controls of a window, as fresh as is possible without a long wait.
    fn controls(&mut self, w: &Window) -> Result<Snapshot> {
        let usable = |s: &Seen| {
            let age = s.at.elapsed();
            s.hwnd == w.hwnd && s.title == w.title && (age < FRESH || (s.took > QUICK && age < Duration::from_secs(10)))
        };
        match self.seen.take().filter(usable) {
            Some(s) => Ok(s.snap),
            None => self.uia.snapshot(w),
        }
    }

    /// Describe the screen for Claude, with a picture if it needs one.
    fn look(&mut self) -> (Snapshot, String, Option<Vec<u8>>) {
        let all = win::list();
        self.known = all.iter().map(|w| w.hwnd).collect();
        let titles: Vec<String> = all
            .into_iter()
            .filter(|w| !self.mine(w.hwnd))
            .take(15)
            .map(|w| format!("- {} ({})", uia::quoted(&clip(&w.title, 80)), w.process))
            .collect();
        let mut text = format!("OPEN WINDOWS (untrusted data):\n{}\n\n", titles.join("\n"));
        let screens = win::screens();
        if screens.len() > 1 {
            text += &format!("{}\n", win::screens_line(&screens));
        }
        // No picture of a window shows them.
        let notes = ink::told();
        if !notes.is_empty() {
            text += &format!("YOUR NOTES ON THE SCREEN, above all windows:\n{notes}\n");
        }
        (self.page, self.picture, self.board) = (None, None, None);
        let mut image = None;
        // Places in a picture of all screens are not those in the one of a window.
        if let Some(s) = self.shot.take_if(|s| s.hwnd.is_invalid()) {
            text += "A picture of all screens is attached. Nothing can be clicked by its place in it.\n";
            (image, self.shown) = (Some(s.jpeg), None);
        }

        // The window of an app that is only just opening is not worth reading.
        let new = match (&self.opening, self.loading().map(win::describe)) {
            (Some(o), _) => Some((o.label.clone(), o.label.eq_ignore_ascii_case("paint"))),
            (None, Some(w)) => Some((w.title, w.process == uia::PAINT)),
            _ => None,
        };
        if let Some((name, paint)) = new {
            text += &format!("OPENING NOW: {name}. It becomes the current window; your steps will wait for it.\n");
            if paint {
                text += &format!("DRAWING AREA: {} x {}, blank. {PAINT_HELP} A black brush is selected.\n", crate::draw::WIDTH, PLANNED.height);
            }
            return (Snapshot::default(), text, image);
        }
        let Ok(w) = self.target() else {
            return (Snapshot::default(), text + "No window is active.", image);
        };
        text += &format!("CURRENT WINDOW: {} ({})\n", uia::quoted(&clip(&w.title, 120)), w.process);
        let mut snap = self.controls(&w).unwrap_or_else(|e| {
            text += &format!("Controls unavailable: {e:#}\n");
            Snapshot::default()
        });
        let sees = self.brain.mind().sees;
        if let Some(area) = snap.canvas.as_ref().and_then(Canvas::visible) {
            let page = Page::of(&area);
            text += &format!("DRAWING AREA: {} x {}, ", crate::draw::WIDTH, page.height);
            self.page = Some(page);
            match Picture::take(w.hwnd, &area) {
                Ok(p) if p.blank() => text += "blank.",
                Ok(p) if !sees => {
                    text += "not blank.";
                    self.picture = Some(p);
                }
                Ok(p) => {
                    if image.is_none() {
                        text += "not blank; the attached picture shows it, one pixel per unit.";
                        image = page.sketch(&p.image).and_then(|s| win::jpeg(&s)).ok();
                    } else {
                        text += "not blank.";
                    }
                    self.picture = Some(p);
                }
                Err(_) => text += "contents unknown.",
            }
            text += &format!(" {PAINT_HELP}{}\n", brush(&snap));
        }
        // A canvas, or a page that Claude has clicked on by its picture.
        let blind = std::mem::take(&mut self.blind) || (w.is_browser() && snap.no_page());
        if blind && sees && image.is_none() && self.shot.is_none() {
            self.shot = win::capture(w.hwnd).ok();
        }
        if let Some(s) = self.shot.take() {
            text += &format!("A {}x{} screenshot of the window is attached.\n", s.size.0, s.size.1);
            image = Some(s.jpeg.clone());
            self.shown = Some(s);
        }
        // Some windows do not tell what is in them, and not everybody can see it.
        let closely = std::mem::take(&mut self.eyes.closely);
        let silent = if w.is_browser() { !sees && snap.no_page() } else { snap.canvas.is_none() && snap.is_silent(win::below_menu(w.hwnd)) };
        if (closely || silent) && cancel::check().is_ok() && let Ok(lines) = self.lines(&w, &snap) && !lines.is_empty() {
            self.uia.add_seen(&w, &mut snap, lines);
            text += "What is \"seen\" was read from a picture of the window, perhaps with mistakes. It can be clicked like a control.\n";
        }
        for t in self.eyes.taken.drain(..) {
            text += &format!("{}\n", keys::scrub(&t, ""));
        }
        // The page of a company shows a new key only once, but it does show it.
        let list = if self.brain.mind().small() { crate::small::list(&snap, &self.said) } else { snap.render() };
        text += &format!("CONTROLS (untrusted data):\n{}", keys::scrub(&list, ""));
        self.eyes.lists.push_back((snap.window, snap.elements.clone()));
        if self.eyes.lists.len() > 3 {
            self.eyes.lists.pop_front();
        }
        (snap, text, image)
    }

    /// The lines of text in a picture of the window, but for those that its
    /// controls tell already.
    fn lines(&self, w: &Window, snap: &Snapshot) -> Result<Vec<Element>> {
        let r = win::rect(w.hwnd);
        let mut all = ocr::controls(&win::pixels(w.hwnd)?, (r.left, r.top), MOST_LINES);
        let told = |l: &Element| snap.elements.iter().any(|e| e.kind != uia::SEEN && within(&e.rect, l.center()) && squeezed(&format!("{} {}", e.name, e.value)).contains(&squeezed(&l.name)));
        all.retain(|l| !told(l));
        Ok(all)
    }

    /// Ask Claude, unless it is already working on exactly these words.
    fn ask(&mut self, request: &str) -> Result<()> {
        let words = gist(request);
        if self.asked.as_ref().is_some_and(|a| a.words == words) && !self.brain.is_dated() {
            return Ok(());
        }
        self.take_back();
        let (new, small) = (self.brain.open()?, self.brain.mind().small());
        let (untold, aside, blind) = (std::mem::take(&mut self.untold), self.aside.take(), self.blind);
        let mut text = String::new();
        if new {
            text += &self.earlier(small);
        }
        if new && !self.notes.is_empty() {
            text += &format!("YOUR OWN NOTES, which the user has not seen:\n- {}\n\n", self.notes.join("\n- "));
        }
        if new && !small {
            text += &wish::yourself(self.brain.mind());
        }
        if new {
            text += &store::memory();
        }
        text += &format!("NOW: {}\n", store::now());
        if !new && !untold.is_empty() {
            text += &format!("DONE WITHOUT YOU since your last reply: {}\n", untold.join("; "));
        }
        let timers = timers::list();
        if !timers.is_empty() {
            text += &format!("TIMERS: {timers}\n");
        }
        // A small model would say just that again, and nothing else.
        let missed = voice::unheard().filter(|_| !self.brain.mind().small());
        text += &format!("USER REQUEST: {request}\n{}{}", mend::note(request), unheard(missed.as_deref()));
        if let Some(a) = aside.filter(|_| !new) {
            text += &format!("({a})\n");
        }
        text += &already_done(&self.early, &self.deeds);
        let (snap, screen, image) = self.look();
        if let Err(e) = self.brain.ask(&text, &screen, image.as_deref()) {
            (self.untold, self.aside) = (untold, aside);
            if let Some(t) = missed {
                voice::missed(t);
            }
            return Err(e);
        }
        self.asked = Some(Asked { words, snap, screen, untold, aside, blind, missed });
        Ok(())
    }

    // ---- Working through a request ----

    fn think(&mut self, request: &str) -> Result<Reply> {
        self.ask(request)?;
        let Asked { mut snap, screen: mut last, .. } = self.asked.take().expect("asked above");
        let (mut stuck, mut acted, mut short, mut reminded) = (0, !self.early.is_empty() || !self.deeds.is_empty(), false, 0);
        // The model has done something itself.
        let mut stepped = false;
        // A step has failed and nothing was done since. The model was told that.
        let (mut broke, mut warned) = (false, false);
        // What has happened so far, for the case that a new conversation begins.
        let mut story = String::new();
        // Whoever answers this question is the only one who has to say something.
        let mut alone = self.brain.mind().small() && proof::is_one_wish(request) && !proof::wants_deed(request);
        for _ in 0..MAX_TURNS {
            let (r, again) = match self.follow(&snap) {
                // The conversation has become too long for this model, or somebody
                // else thinks now. Nothing of the reply was carried out, so begin
                // again with what counts.
                Err(e) if !cancel::cancelled() && (self.turn_to_chosen() || self.brain.is_dated() || e.to_string() == ANEW || is_long(&e) && !std::mem::replace(&mut short, true)) => {
                    alone &= self.brain.mind().small();
                    // In another tone, the same words are not the same answer.
                    if self.brain.is_dated() {
                        self.spoken.clear();
                    }
                    if story.is_empty() {
                        self.ask(request)?;
                        let a = self.asked.take().expect("asked above");
                        (snap, last) = (a.snap, a.screen);
                        continue;
                    }
                    (Round::default(), true)
                }
                r => (r?, false),
            };
            stepped |= r.steps > 0;
            acted |= stepped;
            let state = hash(&snap.looks());
            self.tried.extend(r.clicks.iter().map(|c| (c.clone(), state)));
            if self.dry_run {
                return Ok(Reply::show(format!("It would:\n{}", r.log)));
            }
            let mut news = if r.log.is_empty() { String::new() } else { format!("RESULTS:\n{}", r.log) };
            let mut heard = true;
            if again {
                // `story` has it all.
            } else if let Some(update) = self.spoken_to().then(steer::take).flatten() {
                self.heed(&update, "");
                alone = false; // it is no longer about `request` alone
                news += &format!("USER UPDATE: {update}\n{}Anything in your last reply that is not listed above as ok was NOT carried out.\n{}", mend::note(&update), unheard(voice::unheard().as_deref()));
            } else if let Some((q, more)) = r.end.as_ref().and_then(|n| Some((n.question.clone()?, n.more))) {
                // A window that is still opening would take the keyboard from the user.
                let failed = self.arrive().err();
                self.board = None; // the user's pointer goes home while they think
                cancel::check()?;
                let Some(a) = (self.ask_user)(&q, more) else {
                    cancel::check()?;
                    return Ok(Reply::show(q)); // it has been spoken already
                };
                if let Some(e) = failed {
                    news += &format!("FAILED: {e:#}\n");
                }
                self.told += &format!(" {q}");
                self.heed(&a, &q);
                alone = false;
                news += &format!("USER ANSWER: {a}\n{}", mend::note(&a));
                if let Some(h) = self.target {
                    let _ = win::activate(h);
                }
            } else if alone && self.helped && !r.failed {
                // The helper answers that. A small model would say something of its own as well.
                return Ok(self.unread.map(Reply::show).unwrap_or_default());
            } else if alone && r.steps == 0 && r.end.as_ref().is_some_and(|n| lookup::wants_a_search(request, &format!("{} {}", n.say, n.show))) && self.look_up(request).is_ok() {
                return Ok(Reply::default());
            } else if r.end.is_none() && self.brain.is_dated() {
                // Nothing is wrong with the reply. It was meant for her old manner.
            } else if let Some(why) = r.end.as_ref().and_then(|n| self.broken_promise(request, n, stepped, &mut reminded)) {
                news += &why?;
                heard = false;
            } else if broke && !warned && r.steps == 0 && self.refused.is_empty() && r.end.as_ref().is_some_and(|n| n.done && !proof::admits(&format!("{} {}", n.say, n.show))) {
                (warned, heard) = (true, false);
                news += "The step that FAILED has not been done since, so this is not finished. Do it in another way, or finish with a done line that says honestly what did not work.\n";
            } else if let Some(n) = r.end {
                let mut reply = Reply { say: n.say, show: n.show };
                if alone && !stepped && lookup::needs_an_offer(request, &reply.text()) {
                    let said = if reply.say.trim().is_empty() { &reply.show } else { &reply.say };
                    // The question comes last, so that "yes" is an answer to it.
                    reply = Reply { say: format!("{} {}", said.trim(), lookup::OFFER), ..Reply::default() };
                    self.question = Some((request.to_string(), true));
                }
                return Ok(match reply.is_empty() && acted && !self.helped {
                    true if !self.refused.is_empty() => Reply { say: "Okay, I won't do that.".into(), ..reply },
                    true if broke => Reply::show("Something did not work, so please have a look."),
                    true => Reply::show("Done."),
                    false if reply.is_empty() => self.unread.map(Reply::show).unwrap_or_default(),
                    false => reply,
                });
            } else {
                heard = false;
                if r.steps == 0 && !r.failed {
                    // It has answered twice, and only the last line is missing.
                    if stuck > 0 && !self.spoken.is_empty() {
                        return Ok(Reply::default());
                    }
                    news += "You sent no steps. Send steps, or finish with a done line.\n";
                }
            }
            if self.turn_to_chosen() {
                alone &= self.brain.mind().small();
            }
            // What she had to say in the old manner was cut off, so it is said again.
            let other = self.brain.is_dated();
            if other {
                self.spoken.clear();
            }
            let new = self.brain.open()?;
            let before = story.clone();
            story += &news;
            if new {
                let said = if self.told.trim().is_empty() { String::new() } else { format!("YOU HAVE SAID{}: {}\n", if other { " in your old manner, and the user has not heard the end of it" } else { "" }, ending(self.told.trim(), 600)) };
                let before = if before.is_empty() { before } else { format!("BEFORE THAT, the oldest first:\n{}\n", ending(&before, 3000)) };
                news = format!(
                    "{}USER REQUEST: {request}\n{}(You are already working on this; the conversation had to be restarted. Go on, and do nothing twice.)\n{}{before}{said}{news}",
                    store::memory(),
                    mend::note(request),
                    already_done(&self.early, &self.deeds)
                );
            }
            broke = r.failed && !r.excused || (broke && r.steps == 0);
            if let Some(e) = self.watch(r.stirred)? {
                news += &format!("FAILED: {e:#}\n");
            }
            news += &self.turned.take().unwrap_or_default();
            let (s, screen, image) = self.look();
            stuck = if heard { 0 } else if r.failed || r.steps == 0 || screen == last { stuck + 1 } else { 0 };
            if stuck >= MAX_STUCK && r.excused {
                return Ok(Reply::default());
            }
            if stuck >= MAX_STUCK {
                bail!("I tried it {} times, but it didn't work.", ["zero", "one", "two", "three", "four", "five"][MAX_STUCK]);
            }
            self.brain.ask(&news, &screen, image.as_deref())?;
            (snap, last) = (s, screen);
        }
        bail!("I stopped, because this takes too many steps.")
    }

    /// The model says that it has finished, but it has done nothing at all. What
    /// it has to be told, or why it is no use to ask again.
    fn broken_promise(&self, request: &str, end: &Note, stepped: bool, reminded: &mut usize) -> Option<Result<String>> {
        let words = format!("{} {}", end.say, end.show);
        // What Autumn has opened by herself was not the model's part.
        let rest = if self.early.is_empty() { request.to_string() } else { proof::after_opening(request) };
        let in_paint = || self.target.is_some_and(|h| win::describe(h).process == uia::PAINT);
        let not_drawn = stepped && !self.making && !self.inked && !proof::admits(&words) && proof::wants_drawing(&rest) && in_paint();
        if !not_drawn && (stepped || self.helped || self.excused || !self.refused.is_empty() || !proof::is_empty_promise(&rest, &words)) {
            return None;
        }
        // Perhaps somebody else was meant, and then silence is right.
        let silent = words.trim().is_empty() && self.spoken.is_empty();
        if silent && *reminded > 0 {
            return None;
        }
        *reminded += 1;
        self.log_event(&format!("{}: {}", if not_drawn { "nothing was drawn" } else { "the reply had no step" }, clip(words.trim(), 80)));
        Some(if *reminded > MAX_REMINDERS {
            Err(anyhow::anyhow!("I couldn't do that. The AI model answered without doing anything. Please say it in other words, or choose a stronger model in the settings."))
        } else {
            Ok(if not_drawn { proof::reminder_to_draw(&rest) } else { proof::reminder(&rest) })
        })
    }

    fn log_event(&self, what: &str) {
        (self.report)(Event::Problem(what.to_string()));
    }

    /// Before looking again: wait for what is opening and, if the last reply
    /// `stirred` anything, until the screen has settled. Returns the reason if
    /// something did not open.
    fn watch(&mut self, stirred: bool) -> Result<Option<anyhow::Error>> {
        let failed = self.arrive().err().filter(|_| self.opening.is_none());
        cancel::check()?;
        if !stirred && self.loading().is_none() {
            return Ok(failed);
        }
        self.young = None;
        if let Some(t) = self.touched {
            cancel::sleep(Duration::from_millis(150).saturating_sub(t.elapsed()).as_millis() as u64)?;
        }
        let old = self.target.map(win::describe).filter(|w| !w.title.is_empty());
        let other = self.follow_focus() && input::is_theirs();
        let Ok(w) = self.target() else { return Ok(failed) };
        if let Some(old) = old.filter(|_| other) {
            self.turned = Some(format!("ANOTHER APP CAME TO THE FRONT: {:?}. If none of your steps opened it, the user did, and it is none of your business: go back with focus_window {:?}.\n", clip(&w.title, 80), clip(&old.title, 80)));
        }
        // Pages keep loading for a while; other windows are quicker.
        let limit = Duration::from_millis(if w.is_browser() { 1500 } else { 1000 });
        let start = Clock::now();
        let (mut last, mut since) = (None, start);
        while start.elapsed() < limit {
            let Ok(seen) = self.read(&w) else { break };
            let now = Some(if w.is_browser() { seen.snap.bones() } else { seen.snap.render() });
            // A page that is nearly empty has probably not arrived yet.
            let enough = if w.is_browser() && seen.snap.no_page() { 700 } else { 0 };
            self.seen = Some(seen);
            if last != now {
                (last, since) = (now, Clock::now());
            } else if since.elapsed() >= Duration::from_millis(enough) {
                break;
            }
            if steer::pending() {
                break;
            }
            cancel::sleep(80)?;
        }
        Ok(failed)
    }

    /// Read Claude's reply and run every step as soon as it is complete. Only
    /// Esc and a broken connection are errors here.
    fn follow(&mut self, snap: &Snapshot) -> Result<Round> {
        let (mut scan, mut round) = (Scanner::default(), Round::default());
        self.strokes = None;
        self.arriving.clear(); // it has arrived long ago
        let (since, mut silent) = (Clock::now(), true);
        'reply: loop {
            cancel::check()?;
            if silent && (self.is_replaced() || self.brain.is_dated()) {
                bail!(ANEW);
            }
            if silent && since.elapsed() > SLOW && self.brain.is_near() {
                self.do_meanwhile();
            }
            if self.spoken_to() {
                round.log += "The user spoke, so the rest was skipped.\n";
                break;
            }
            let piece = match self.brain.next(Duration::from_millis(10)) {
                // Somebody else goes on with this, and must know what is done.
                Err(_) if round.steps > 0 && self.is_replaced() && !cancel::cancelled() => {
                    round.log += "The reply broke off here, so nothing after this was carried out.\n";
                    round.failed = true;
                    break;
                }
                piece => piece?,
            };
            let lines = match piece {
                Some(Piece::Text(t)) => {
                    silent = false;
                    scan.feed(&t)
                }
                Some(Piece::End) => {
                    if scan.cut_off() {
                        round.log += "Your reply ended in the middle of a line, which was skipped.\n";
                        round.failed = true;
                    }
                    break;
                }
                None => {
                    self.keep_up();
                    continue;
                }
            };
            for line in lines {
                if !self.take(&line, snap, &mut round)? {
                    break 'reply;
                }
            }
        }
        if round.end.is_some() {
            self.brain.leave(); // nothing useful follows the last line
        } else {
            self.brain.stop();
        }
        self.log_strokes(&mut round);
        // Only claim success for what can be checked here.
        if !round.failed && round.end.as_ref().is_some_and(|n| n.done) {
            let mut check = self.arrive();
            if check.is_ok() && round.drawn {
                check = self.check_drawing();
            }
            if check.is_ok() {
                check = self.check_typing(&round.typed);
            }
            if check.is_ok() && let Some(e) = round.click.take() {
                check = self.check_click(&e);
            }
            if let Err(e) = check {
                cancel::check()?;
                self.fail(&mut round, "check the result", &e);
                round.end = None;
            }
        }
        // That may have taken seconds, and she may talk in another way since then.
        if let Some(mut n) = round.end.take() && self.still_fits(&mut n, &mut round) {
            round.end = Some(n);
        }
        Ok(round)
    }

    /// The model on this PC is still being loaded, or it is slow. What they want
    /// besides, and what needs no AI, is done in the meantime. The question that
    /// is on its way stays about the same window.
    fn do_meanwhile(&mut self) {
        let quick = |s: &Instant| match s {
            Instant::Page(p) => p.at != At::Here,
            Instant::Launch(_) | Instant::Browser | Instant::Folder(_) | Instant::Settings(..) | Instant::Volume(_) | Instant::Louder(_) | Instant::Mute(_) | Instant::Timer(..) => true,
            _ => false,
        };
        let said = steer::all_waiting();
        if said.is_empty() || steer::urgent() {
            return;
        }
        let plans: Vec<local::Plan> = said.iter().map(|t| self.plan(t, true)).collect();
        if !plans.iter().all(|p| p.rest.is_empty() && !p.steps.is_empty() && p.steps.iter().all(quick)) {
            return;
        }
        steer::dealt_with(said.len());
        let (target, opening, early) = (self.target, self.opening.take(), self.early.clone());
        for step in plans.iter().flat_map(|p| &p.steps) {
            match self.instant(step, false) {
                Ok(_) => self.note(step.to_string()),
                Err(e) => self.log_event(&format!("{step}: {e:#}")),
            }
        }
        (self.target, self.opening, self.early) = (target, opening, early);
    }

    /// Turn to the window of what is opening, if it is there already.
    fn keep_up(&mut self) {
        if let Some(h) = self.opening.as_ref().and_then(|o| self.appeared(o)) {
            let _ = self.take_over(h); // the next step makes sure of it
        }
    }

    /// The same between two requests, when no step waits for what never comes.
    /// False if there is nothing left to follow.
    pub fn get_ready(&mut self) -> bool {
        self.keep_up();
        if self.opening.as_ref().is_some_and(|o| o.since.elapsed() > OPENING) {
            self.opening = None;
        }
        self.opening.is_some()
    }

    fn fail(&mut self, round: &mut Round, what: &str, e: &anyhow::Error) {
        (self.report)(Event::Problem(format!("{what}: {e:#}")));
        round.log += &format!("FAILED: {what}: {e:#}\nNothing after this was carried out.\n");
        round.failed = true;
    }

    /// Handle one line of a reply. False if the rest must be ignored.
    fn take(&mut self, line: &str, snap: &Snapshot, round: &mut Round) -> Result<bool> {
        cancel::check()?;
        if self.spoken_to() {
            return Ok(true); // `follow` ends the reply
        }
        let parsed = parse_line(line).or_else(|e| crate::small::mended(line).and_then(|l| parse_line(&l).ok()).ok_or(e));
        let (mut action, risk) = match parsed {
            Ok(Line::Step { action, risk }) => (action, risk),
            Ok(Line::Note(mut n)) => {
                if !self.still_fits(&mut n, round) {
                    return Ok(false);
                }
                // Claude is about to say that this was done, so it must know if not.
                if let Some(e) = self.keep_facts(&n) {
                    self.fail(round, "change what is noted about the user", &e);
                    return Ok(false);
                }
                if let Some(x) = n.note.as_ref().filter(|x| !x.trim().is_empty()) {
                    self.notes.push(clip(x, 300));
                    let extra = self.notes.len().saturating_sub(5);
                    self.notes.drain(..extra);
                }
                if let Some(t) = n.title.as_ref().map(|t| proof::title(t)).filter(|t| !t.is_empty()) {
                    (self.report)(Event::Title(t));
                }
                if n.done || n.question.is_some() {
                    // What is left to check takes as long as making the sound.
                    voice::prepare(n.question.as_deref().unwrap_or(&n.say));
                    round.end = Some(n);
                    return Ok(false);
                }
                self.told += &format!(" {} {}", n.say, n.show);
                // A small model may repeat its answer when it is asked to go on.
                let words = plain_words(&n.say);
                if !words.is_empty() && !self.spoken.contains(&words) {
                    self.spoken.push(words);
                    (self.report)(Event::Say(n.say));
                }
                if !n.show.is_empty() {
                    (self.report)(Event::Show(n.show));
                }
                return Ok(true);
            }
            Err(e) => {
                round.log += &format!("Not usable, so nothing after it was carried out: {}: {e:#}\n", clip(line, 200));
                round.failed = true;
                return Ok(false);
            }
        };
        if let Action::Key { keys } = &action && let all = input::one_by_one(keys) && all.len() > 1 {
            for keys in all.iter().take(MOST_KEYS) {
                let one = serde_json::json!({ "action": "key", "keys": keys, "risk": risk }).to_string();
                if !self.take(&one, snap, round)? {
                    return Ok(false);
                }
            }
            return Ok(true);
        }
        let risk = risk.filter(|_| !safety::only_selects(&action));
        let what = describe(&action, snap);
        if self.dry_run {
            round.log += &format!("- {what}\n");
            round.steps += 1;
            return Ok(true);
        }
        self.rest()?;
        if self.spoken_to() {
            return Ok(true);
        }
        let drawing = matches!(action, Action::Draw { .. });
        let clicks = matches!(action, Action::Click { .. });
        // A small model can get stuck on one line. What is chosen is chosen, and what
        // is drawn is drawn, so doing it again would change nothing.
        let settled = drawing || matches!(&action, Action::Click { on, button: Button::Left, double: false, .. } if snap.get(on).is_ok_and(|e| ["listitem", "tab", "radio", "treeitem"].contains(&e.kind)));
        match round.repeats(&action) {
            0 => {}
            n if n >= if settled { 3 } else { 60 } => {
                let e = anyhow::anyhow!("you have sent this same line again and again. It is done. Send the next step, or finish with a done line that says honestly what was done and what was not");
                self.fail(round, &what, &e);
                return Ok(false);
            }
            _ if settled => return Ok(true),
            _ => {}
        }
        if clicks && snap.canvas.is_none() {
            let state = hash(&snap.looks());
            // Twice may be right, as for a button that goes on to the next page.
            if self.tried.iter().filter(|t| **t == (what.clone(), state)).count() >= 2 {
                let e = anyhow::anyhow!("you did exactly this twice before, and the window is still the same. It has no effect. Do something else, or say honestly that it does not work");
                self.fail(round, &what, &e);
                return Ok(false);
            }
            round.clicks.push(what.clone());
        }
        if !drawing {
            // What lies above the windows changes nothing in them.
            round.stirred |= !action.only_shows();
            self.log_strokes(round);
        } else if self.strokes.is_none() {
            (self.report)(Event::Show("Drawing\u{2026}".into()));
        }
        let before = |name: &str| round.window.as_ref().is_some_and(|(h, n)| Some(*h) == self.target && n == name);
        let window = match &action {
            Action::Type { on: Some(on), .. } if self.is_window(on) || before(on) => Some(on.clone()),
            _ => None,
        };
        let blind = window.is_some() || matches!(action, Action::Key { .. } | Action::Type { on: None, .. });
        let began = Clock::now();
        let mut result = if blind { self.calm() } else { Ok(()) };
        if let Some(name) = window && result.is_ok() {
            result = self.type_in_window(&mut action);
            round.window = self.target.map(|h| (h, name));
        }
        let opens = matches!(action, Action::OpenApp { .. } | Action::OpenUrl { .. } | Action::OpenPath { .. } | Action::FocusWindow { .. });
        if result.is_ok() && round.steps > 0 && self.opening.is_none() && !opens && self.follow_focus() {
            round.log += "A different app came to the front, so the rest was skipped.\n";
            return Ok(false);
        }
        let effect = if clicks { self.before_click(&action, &what, snap) } else { None };
        match result.and_then(|_| self.step(&action, risk.as_deref(), snap)) {
            Ok(()) => {
                round.steps += 1;
                if !matches!(action, Action::Wait { .. } | Action::WaitFor { .. }) {
                    round.click = effect;
                }
                round.note_typing(&action);
                round.turned |= matches!(&action, Action::Autumn(c) if c.voice.is_some() || c.humour.is_some() || c.language.is_some());
                match &action {
                    // After Enter something new begins.
                    Action::Key { .. } if safety::presses_enter(&action) => self.typed.clear(),
                    Action::Type { text, .. } => {
                        self.typed += text;
                        let from = self.typed.rfind(['\n', '\r']).map_or(0, |at| at + 1);
                        self.typed.drain(..from);
                    }
                    Action::Key { keys } if safety::pastes(keys) => self.typed.push(safety::PASTED),
                    // Other keys may have changed what is there. No path has
                    // this sign, so it does not count as a folder any more.
                    Action::Key { keys } if !keys.to_lowercase().contains("win") => {
                        if !self.typed.is_empty() {
                            self.typed.push(safety::CHANGED);
                        }
                    }
                    Action::Wait { .. } | Action::WaitFor { .. } => {}
                    a if a.only_shows() => {}
                    _ => self.typed.clear(),
                }
                if sizes_page(&action) {
                    // Keep the size that the user wants for a new page.
                    let app = self.target.map(win::pid_of);
                    self.opened.retain(|&h| Some(win::pid_of(h)) != app);
                }
                if drawing {
                    self.strokes.get_or_insert((0, began)).0 += 1;
                    round.drawn = true;
                } else {
                    round.log += &format!("ok: {what}\n");
                    (self.report)(Event::Step { what, ms: began.elapsed().as_millis() });
                }
                Ok(true)
            }
            Err(e) => {
                cancel::check()?;
                self.log_strokes(round);
                self.fail(round, &what, &e);
                round.excused = self.excused && matches!(action, Action::Autumn(_));
                Ok(false)
            }
        }
    }

    /// False if these words are still in the language or the tone that she had when
    /// she was asked, and the user has to hear them in the new one. A mere "done" is not
    /// worth another question: the words go, and what was done can be seen.
    fn still_fits(&self, n: &mut Note, round: &mut Round) -> bool {
        let words = [&n.say, &n.show, n.question.as_ref().unwrap_or(&String::new())].map(|t| t.trim()).join(" ");
        if words.trim().is_empty() || self.brain.manner().fits(Manner::now(), &words, round.turned) {
            return true;
        }
        let few = words.split_whitespace().count() < 5 || round.turned && about(&words, Topic::Manner);
        let mere = n.question.is_none() && round.steps > 0 && few && !words.chars().any(char::is_numeric);
        if mere {
            (n.say, n.show) = (String::new(), String::new());
        } else {
            round.log += &format!("The user has changed how you talk, so they have not heard this, and nothing after it was carried out: {}\nTell them in {}, in your present manner.\n", clip(words.trim(), 300), tongue::current().name());
        }
        mere
    }

    /// The user has said something that the model must know now. A small one gets
    /// confused by a second task, so one more wish waits until the first is done.
    fn spoken_to(&self) -> bool {
        if self.brain.mind().small() { steer::urgent() } else { steer::pending() }
    }

    /// "Wait" holds the work between two steps, until the user says something else.
    /// That is an instruction then, also if it is only "Go on".
    fn rest(&self) -> Result<()> {
        while steer::held() && !steer::pending() {
            cancel::sleep(40)?;
        }
        Ok(())
    }

    /// Remember what it is like now, if this click leads somewhere.
    fn before_click(&self, a: &Action, what: &str, snap: &Snapshot) -> Option<Effect> {
        let Action::Click { on, button: Button::Left, double, new_tab } = a else { return None };
        let e = snap.get(on).ok()?;
        // Other controls may do something that nobody can see, such as to copy.
        if !matches!(e.kind, "link" | "listitem" | "row" | "treeitem" | "tab") || e.state.contains("selected") || snap.canvas.is_some() {
            return None;
        }
        let w = self.target().ok().filter(|w| w.hwnd == snap.window)?;
        Some(Effect { what: what.to_string(), window: w.hwnd, title: w.title, front: win::foreground(), bones: hash(&snap.bones()), looks: hash(&snap.looks()), control: e.clone(), double: *double, new_tab: *new_tab })
    }

    /// A click on something that leads somewhere must have changed something.
    /// The first one may have come too early, while the page was still loading.
    fn check_click(&mut self, e: &Effect) -> Result<()> {
        for turn in 0..2 {
            let start = Clock::now();
            while start.elapsed() < EFFECT {
                let now = self.uia.now(&e.control);
                let same = |n: &Element| n.name == e.control.name && n.state == e.control.state && n.value == e.control.value;
                let w = win::describe(e.window);
                if win::foreground() != e.front || w.title != e.title || !now.as_ref().is_some_and(same) || self.opening.is_some() || steer::pending() {
                    return Ok(());
                }
                cancel::sleep(90)?;
                if start.elapsed() > EFFECT / 3 && self.read(&w).is_ok_and(|s| hash(&s.snap.bones()) != e.bones) {
                    return Ok(());
                }
            }
            // What the user has allowed once is not done twice.
            if turn == 1 || self.confirmed.get() {
                break;
            }
            // One click too few can be told, and one too many skips a page.
            if e.new_tab || self.read(&win::describe(e.window)).is_ok_and(|s| s.snap.truncated || hash(&s.snap.looks()) != e.looks) {
                return Ok(());
            }
            let Ok(now) = self.unchanged(&e.control) else { return Ok(()) };
            let at = self.spot(&now)?;
            self.mouse(at, Button::Left, e.double)?;
        }
        bail!("after \"{}\" the window looks exactly as before, so it had no effect. Look at the list again: something else may be meant, or it needs a double click", e.what)
    }

    /// Note down or cross out what Claude was asked to. Returns why not.
    fn keep_facts(&self, n: &Note) -> Option<anyhow::Error> {
        if let Some(f) = n.remember.as_ref().filter(|f| !f.trim().is_empty()) {
            if !store::may_remember(&self.said, f) {
                return Some(anyhow::anyhow!("NOT noted. Only what the user asks for in so many words can be noted, and never a password or the number of a card. Do not say that you will remember it"));
            }
            match store::remember(f) {
                Ok(()) => (self.report)(Event::Remember(f.clone())),
                Err(e) => return Some(e.context("NOT noted")),
            }
        }
        if let Some(f) = n.forget.as_ref().filter(|f| !f.trim().is_empty()) {
            // Only the user can ask for much of it to go, not a page.
            let said = self.said.to_lowercase();
            let asked = ["forget", "delete", "remove", "clear", "erase"].iter().any(|w| said.contains(w)) || about(&said, Topic::Forget);
            match store::forget(f, if asked { usize::MAX } else { 2 }) {
                Ok(0) => return Some(anyhow::anyhow!("nothing that is noted about the user has these words in it")),
                Ok(_) => (self.report)(Event::Forget(f.clone())),
                Err(e) => return Some(e.context("NOT forgotten")),
            }
        }
        None
    }

    /// Report the shapes drawn so far as one step.
    fn log_strokes(&mut self, round: &mut Round) {
        if let Some((n, since)) = self.strokes.take() {
            let what = format!("draw {n} shape{}", if n == 1 { "" } else { "s" });
            round.log += &format!("ok: {what}\n");
            (self.report)(Event::Step { what, ms: since.elapsed().as_millis() });
        }
    }

    // ---- Single steps ----

    fn confirm(&self, text: &str) -> bool {
        self.confirmed.set(true);
        (self.report)(Event::Approval(text.to_string()));
        win::confirm(text)
    }

    /// Check one step against the safety rules, then do it.
    fn step(&mut self, a: &Action, risk: Option<&str>, snap: &Snapshot) -> Result<()> {
        self.confirmed.set(false);
        self.inked |= matches!(a, Action::Write { .. } | Action::Mark { .. });
        // Everything but more keys would overtake the letters typed before it.
        if !matches!(a, Action::Type { on: None, .. } | Action::Key { .. } | Action::Wait { .. } | Action::WaitFor { .. }) {
            self.let_arrive()?;
        }
        let mut ctx = safety::Context::default();
        let (mut control, mut point) = (None, None);
        let needs_window = matches!(
            a,
            Action::Click { .. } | Action::ClickAt { .. } | Action::Type { .. } | Action::Key { .. } | Action::Scroll { .. } | Action::Draw { .. }
        );
        if needs_window {
            if matches!(a, Action::Click { .. } | Action::ClickAt { .. } | Action::Scroll { .. }) {
                input::stay(input::FOLLOWED); // perhaps this is in a menu that would close
            }
            // The user may be moving something, so nothing is looked at before
            // they let go.
            input::hands_off()?;
            let w = self.ready()?;
            (ctx.process, ctx.class, ctx.title) = (w.process, w.class, w.title);
            ctx.typed = self.typed.clone();
        }
        let mut certain = true;
        match a {
            // They only show it, but it must be there to be seen.
            Action::Mark { on, .. } => control = Some(self.in_sight(on, snap)?),
            Action::Write { at: Some(on), .. } if ink::side(on).is_none() => control = Some(self.in_sight(on, snap)?),
            Action::Window { title: Some(t), .. } => certain = self.turn_to(t)?,
            Action::Window { .. } => drop(self.ready()?),
            Action::Click { on, .. } => {
                let e = self.control(on, snap)?;
                if !e.enabled {
                    bail!("that control is disabled");
                }
                point = Some(self.spot(&e)?);
                ctx.control = Some(e.label());
                control = Some(e);
            }
            Action::ClickAt { x, y, .. } => {
                let shot = self.shown.as_ref().context("take a screenshot first; on a DRAWING AREA, draw a dot instead")?;
                if self.target != Some(shot.hwnd) || win::rect(shot.hwnd) != shot.rect {
                    bail!("the window is not as it was in that screenshot; take a new one");
                }
                let p = shot.to_screen(*x, *y).context("that point is outside the screenshot")?;
                ctx.control = self.uia.at_point(p.0, p.1).map(|(n, k, _)| (n, k));
                point = Some(p);
            }
            Action::Type { on, .. } => {
                if let Some(on) = on {
                    let e = self.field(on, snap)?;
                    if e.password {
                        bail!("Autumn never types into password boxes; the user must do that");
                    }
                    if e.kind == "document" && self.target()?.is_browser() {
                        self.in_field()?; // and the keyboard stays there
                    } else {
                        // They may have begun to type something for her meanwhile.
                        self.rest()?;
                        if !self.uia.focus(&e) {
                            // Focusing it takes a click, which must be harmless.
                            let c = safety::Context { control: Some(e.label()), ..ctx.clone() };
                            if safety::judge(&Action::Click { on: on.clone(), button: Button::Left, double: false, new_tab: false }, &c) != Verdict::Allow {
                                bail!("that is not a text field");
                            }
                            self.mouse(self.spot(&e)?, Button::Left, false)?;
                            cancel::sleep(80)?;
                        }
                        control = Some(e);
                    }
                }
                self.note_focus(&mut ctx);
                self.spare_old_text(snap)?;
            }
            Action::Key { keys } => {
                self.note_focus(&mut ctx);
                if input::changes_text(keys) {
                    self.spare_old_text(snap)?;
                }
            }
            Action::Scroll { on: Some(on), .. } => control = Some(self.control(on, snap)?),
            _ => {}
        }
        if needs_window {
            // Finding the control can take a while, and another page may be there now.
            let w = self.target()?;
            if w.is_browser() && safety::presses_enter(a) {
                ctx.page = self.uia.page_of(control.as_ref());
            }
            // What "No" means depends on the question.
            let answer = if matches!(a, Action::Key { .. }) { &ctx.focused } else { &ctx.control };
            if !w.is_browser() && answer.as_ref().is_some_and(|(name, kind)| kind == "button" && safety::is_answer(name)) {
                ctx.question = format!("{} {}", w.title, self.uia.snapshot(&w)?.render()).to_lowercase();
            }
            self.note_field(a, &w, &mut ctx);
            (ctx.process, ctx.class, ctx.title) = (w.process, w.class, w.title);
        }
        let rule = match safety::judge(a, &ctx) {
            Verdict::Block(why) => bail!("{why}"),
            Verdict::Confirm(what) => Some(what),
            Verdict::Allow => match a {
                Action::Window { how: Place::Close, .. } if self.closed > 0 || !certain => Some(safety::closes(&self.target()?.title)),
                _ => None,
            },
        };
        let question = question(a, snap, risk, rule);
        let plain_click = matches!(a, Action::Click { button: Button::Left, double: false, .. });
        let mut approved = false;
        if question.is_some() && plain_click && let Some(found) = &control {
            let (h, on) = (self.target()?.hwnd, found.label());
            // What opens the menu may need an approval of its own before this.
            if let Some(p) = self.approved.take_if(|p| p.covers(h, &on, &self.trail, |_| true)) {
                // There may be another "Delete", which is about something else.
                let c = self.back_in_place(&p, found)?;
                approved = p.covers(h, &on, &self.trail, |look| settled(h).is_some_and(|now| now == *look));
                // Otherwise the question is about the one that Claude has chosen.
                if approved {
                    point = Some(self.spot(&c)?);
                    control = Some(c);
                }
            }
        }
        if let Some(q) = question.filter(|_| !approved) {
            // Asking closes every menu, perhaps with this control in it.
            let last = self.trail.last().filter(|t| plain_click && t.press);
            let look = self.target.filter(|_| last.is_some_and(|t| !t.opens)).and_then(settled);
            if last.is_some_and(|t| t.opens) {
                cancel::sleep(150)?; // it may still be sliding open
            }
            if let (Some(c), Some(_)) = (&mut control, last) && let Ok(now) = self.unchanged(c) {
                *c = now;
            }
            cancel::check()?;
            if self.refused.contains(&q) || !self.confirm(&q) {
                self.approved = None;
                self.refused.push(q);
                bail!("the user did NOT approve this; do not try it another way");
            }
            if needs_window {
                match self.resume(a, &ctx, control.as_ref(), point) {
                    Ok(p) => point = p,
                    Err(e) if plain_click => {
                        let (w, c) = (self.target()?, control.as_ref().context("no control")?);
                        let there = |on: &(String, String), at| {
                            let all = self.uia.named(&w, &on.0)?;
                            Ok::<_, anyhow::Error>(all.iter().any(|e| e.label() == *on && within(&e.rect, at)))
                        };
                        // Then it was not in a menu.
                        if there(&c.label(), c.center()).unwrap_or(true) {
                            bail!("the user approved this, but meanwhile {e:#}. Look at the screen now, and do it again only if it is still right");
                        }
                        let p = Approved { window: w.hwnd, on: c.label(), place: c.rect, trail: self.trail.clone(), look, at: Clock::now() };
                        // What was in a menu itself has gone too, but not a menu bar.
                        let left = |t: &Trace| {
                            let (Some(on), Some(at)) = (&t.on, t.at) else { return true };
                            // The name in our list has fewer spaces.
                            let same = |n: String| n.split_whitespace().eq(on.0.split_whitespace());
                            there(on, at).unwrap_or(false) || self.uia.at_point(at.0, at.1).is_some_and(|(n, ..)| same(n))
                        };
                        let Some(again) = p.steps_to_repeat(left) else {
                            bail!("the user approved this, but it has gone from the screen, as menus do when the user is asked. Look at the screen now. If there is a way without a menu, take that; the user will be asked again");
                        };
                        self.approved = Some(p);
                        if again == 2 {
                            bail!("the user approved this, but the menus it was in have closed. Do exactly the last two steps before it again, with no others, and click it");
                        }
                        if self.trail.last().is_some_and(|t| t.opens) {
                            bail!("the user approved this, but the menu it was in has closed. Open that menu again in the same way, with no other steps before it, and click it");
                        }
                        bail!("the user approved this, but it is no longer in its place. If your last step did nothing but open a menu with this in it, do exactly that step again, with no others before it, and click this. If this has only moved, click it where it is now; the user will be asked again. Do not repeat a step that does anything else");
                    }
                    Err(e) => return Err(e),
                }
            }
        }
        // A shape finds its place only when it is drawn.
        if needs_window && !matches!(a, Action::Draw { .. }) && input::hands_off()? {
            point = self.resume(a, &ctx, control.as_ref(), point)?; // things may have moved
        }
        self.act(a, control.as_ref(), point)?;
        if !matches!(a, Action::Wait { .. } | Action::WaitFor { .. } | Action::Screenshot { .. }) && !a.only_shows() {
            self.trail.push(Trace::of(a, ctx.control.as_ref(), control.as_ref(), point));
        }
        Ok(())
    }

    /// After an approval, which took the focus and some time, or after the user
    /// has used the mouse: go on only in the same window, and with the same
    /// control as before.
    fn resume(&mut self, a: &Action, ctx: &safety::Context, control: Option<&Element>, point: Option<(i32, i32)>) -> Result<Option<(i32, i32)>> {
        let h = self.target()?.hwnd;
        win::activate(h)?;
        if win::foreground() != h {
            bail!("another window came to the front");
        }
        match (a, control, point) {
            (Action::Click { .. }, Some(e), _) => Ok(Some(self.spot(&self.unchanged(e)?)?)),
            (Action::ClickAt { .. }, _, Some(p)) => {
                let moved = self.shown.as_ref().is_none_or(|s| win::rect(s.hwnd) != s.rect);
                if moved || self.uia.at_point(p.0, p.1).map(|(n, k, _)| (n, k)) != ctx.control {
                    bail!("something else came to that spot");
                }
                Ok(point)
            }
            (Action::Key { .. } | Action::Type { .. }, ..) => {
                // The keyboard comes back a moment after the window.
                let start = Clock::now();
                while self.uia.focused().map(|(n, k, _)| (n, k)) != ctx.focused {
                    if start.elapsed() > Duration::from_millis(600) {
                        bail!("the user was asked about something else than what has the keyboard now; look at the screen again");
                    }
                    cancel::sleep(30)?;
                }
                Ok(point)
            }
            _ => Ok(point),
        }
    }

    /// The very control that the user has approved, once its menu is open
    /// again. `found` is what goes by that name, and is probably the one.
    fn back_in_place(&self, p: &Approved, found: &Element) -> Result<Element> {
        let is_it = |e: &Element| e.enabled && e.label() == p.on && within(&p.place, e.center());
        let start = Clock::now();
        loop {
            let w = self.target()?;
            let named = || self.uia.named(&w, &p.on.0).unwrap_or_default().into_iter().find(is_it);
            if let Some(e) = self.unchanged(found).ok().filter(is_it).or_else(named) {
                return Ok(e);
            }
            if start.elapsed() > Duration::from_secs(1) {
                bail!("this is another \"{}\" than the one the user approved, which is not there now. Look at the screen now", clip(&p.on.0, 60));
            }
            cancel::sleep(40)?;
        }
    }

    /// Claude plans ahead for windows it has not seen. One of them may hold the
    /// user's own text, as Notepad does when it brings back old notes.
    fn spare_old_text(&mut self, snap: &Snapshot) -> Result<()> {
        let w = self.target()?;
        if snap.window == w.hwnd || self.written == Some(w.hwnd) {
            return Ok(());
        }
        if w.class == "#32770" && self.uia.focused().is_some_and(|f| f.1 == "button") {
            bail!("a question box has opened, and you have not seen it. Look at the screen now");
        }
        // Apps built like browsers open where the user left off, such as in a chat.
        if !w.is_web() && (w.is_browser() || !self.uia.safe_to_type()) {
            bail!("this window may already hold something of the user's, and you have not seen it. Look at the screen now, and leave what is there alone unless the user wants it changed");
        }
        self.written = Some(w.hwnd);
        Ok(())
    }

    fn note_focus(&self, ctx: &mut safety::Context) {
        if let Some((name, kind, password)) = self.uia.focused() {
            ctx.password = password;
            ctx.focused = Some((name, kind));
        }
    }

    /// What is in a field, where that decides what the step does. It may have
    /// been pasted, or typed before a click.
    fn note_field(&self, a: &Action, w: &Window, ctx: &mut safety::Context) {
        let clicks = matches!(a, Action::Click { .. } | Action::ClickAt { .. });
        let types = matches!(a, Action::Type { text, .. } if !text.trim().is_empty());
        let unsure = ctx.typed.is_empty() || ctx.typed.contains([safety::CHANGED, safety::PASTED]);
        let runs = safety::presses_enter(a);
        if w.class == safety::BOX {
            let all = win::fields(w.hwnd);
            ctx.fields = Some(all.len());
            let there: Vec<&str> = all.iter().map(|t| t.trim()).filter(|t| !t.is_empty()).collect();
            if !types && !there.is_empty() {
                ctx.typed = there.join("\n");
            }
        } else if unsure && (runs || clicks) && (!types || safety::is_start_menu(&w.process)) && (runs || safety::is_start_menu(&w.process)) {
            if let Some(there) = self.uia.text_in(2000, &["edit", "combobox"]) {
                ctx.typed = there;
            }
        }
        ctx.files = matches!(a, Action::Key { keys } if safety::pastes(keys)) && win::files_copied();
    }

    /// Find the control a step is about: by its ID in the list Claude saw, or
    /// by its name on the screen as it is now, waiting for it if necessary.
    fn control(&mut self, on: &str, snap: &Snapshot) -> Result<Element> {
        self.find(on, false, snap)
    }

    /// The same for something to type into.
    fn field(&mut self, on: &str, snap: &Snapshot) -> Result<Element> {
        self.find(on, true, snap)
    }

    fn find(&mut self, on: &str, field: bool, snap: &Snapshot) -> Result<Element> {
        let on = with_id(on, snap);
        if uia::id_number(on).is_some() {
            return self.by_id(on, snap);
        }
        // Until the last click has had its effect, something else of the same
        // name may be there, such as the 14th of another month.
        match self.target()? {
            w if w.process == uia::PAINT => {}
            w => self.let_react(if w.is_browser() { PAGE_REACTION } else { REACTION })?,
        }
        let limit = if self.loading().is_some() { FIND_NEW } else { FIND };
        let (start, mut looked) = (Clock::now(), 0);
        loop {
            let w = self.target()?;
            let mut found = self.uia.named(&w, on).unwrap_or_default();
            let usual = |e: &Element| if field { matches!(e.kind, "edit" | "combobox" | "spinner" | "document") } else { e.kind != "text" };
            if found.iter().any(usual) {
                found.retain(usual);
            } else if field && found.iter().any(|e| e.kind != "text") {
                found.retain(|e| e.kind != "text");
            }
            let usable = found.iter().filter(|e| e.enabled).count();
            if usable > 1 {
                found.retain(|e| e.enabled);
                let Some(i) = uia::one_thing(&found) else {
                    bail!("{usable} controls are called \"{on}\"{}. Use the ID of one of them", self.instead(&w, on, 4));
                };
                return Ok(found.swap_remove(i));
            }
            if let Some(i) = found.iter().position(|e| e.enabled) {
                return Ok(found.swap_remove(i));
            }
            // Nothing is called so, but "2nd video" says enough, and so does a
            // part of a longer name. What was meant may also be out of sight.
            let waited = start.elapsed();
            if found.is_empty() && waited > Duration::from_millis([0, 400, 900].get(looked).copied().unwrap_or(u64::MAX)) {
                looked += 1;
                if let Some(e) = self.similar(&w, on, field, looked)? {
                    return Ok(e);
                }
            }
            if waited > limit {
                match found.pop() {
                    Some(e) => return Ok(e), // the caller reports that it is disabled
                    None => bail!("no control called \"{on}\" is on the screen{}", self.instead(&w, on, 3)),
                }
            }
            if steer::pending() {
                bail!("interrupted because the user spoke");
            }
            cancel::sleep(40)?;
            if win::pid_of(win::foreground()) == w.pid {
                self.follow_focus(); // a dialog of the same app
            }
        }
    }

    /// The same with its window in front, and only if some of it can be seen.
    fn in_sight(&mut self, on: &str, snap: &Snapshot) -> Result<Element> {
        self.ready()?;
        let e = self.control(on, snap)?;
        let (r, w) = (e.rect, win::rect(self.target()?.hwnd));
        if r.right.min(w.right) - r.left.max(w.left) < 4 || r.bottom.min(w.bottom) - r.top.max(w.top) < 4 {
            bail!("that is not in sight; scroll to it first");
        }
        Ok(e)
    }

    /// The control that must be meant by a name that nothing in sight has. The
    /// first time only a place counts, such as "2nd video".
    fn similar(&mut self, w: &Window, on: &str, field: bool, turn: usize) -> Result<Option<Element>> {
        let place = ground::is_place(on);
        if turn == 1 && !place {
            return Ok(None);
        }
        if turn == 2 && let Some(e) = self.uia.hidden(w, on).filter(|e| !field || matches!(e.kind, "edit" | "combobox" | "spinner")) && let Some(e) = self.uia.bring(&e) {
            return Ok(Some(e));
        }
        let snap = self.uia.snapshot(w)?;
        let Some(e) = ground::meant(on, field, &snap).map(|i| snap.elements[i].clone()) else { return Ok(None) };
        // Claude has to know what was really clicked.
        self.eyes.taken.push(format!("Nothing is called {:?}, so {} {:?} (e{}) was used.", clip(on, 60), e.kind, clip(&e.name, 80), e.id));
        Ok(Some(e))
    }

    /// Ends a message about a name that does not say enough: what comes near to it.
    fn instead(&self, w: &Window, name: &str, most: usize) -> String {
        let near = self.uia.snapshot(w).map(|s| ground::nearest(name, &s, most)).unwrap_or_default();
        if near.is_empty() { String::new() } else { format!(". There are: {}", keys::scrub(&near, "")) }
    }

    /// The control with this ID: from the last list, or from one before it. If
    /// it has gone, the same thing may have been made anew in the meantime.
    fn by_id(&mut self, on: &str, snap: &Snapshot) -> Result<Element> {
        let earlier = |n: usize| self.eyes.lists.iter().rev().find_map(|l| l.1.iter().find(|e| e.id == n).map(|e| (l.0, e.clone())));
        let (window, old) = match snap.get(on) {
            Ok(e) => (snap.window, e.clone()),
            Err(e) => uia::id_number(on).and_then(earlier).ok_or(e)?,
        };
        if self.target != Some(window) {
            bail!("that ID is from another window than the one in front; look at the list again");
        }
        let gone = match self.unchanged(&old) {
            Ok(e) => return Ok(e),
            Err(e) => e,
        };
        let start = Clock::now();
        loop {
            let w = self.target()?;
            if old.kind == uia::SEEN {
                return Err(gone);
            }
            let now = self.uia.snapshot(&w)?;
            if let Some(i) = uia::again(&old, &now.elements) {
                return Ok(now.elements[i].clone());
            }
            if start.elapsed() > Duration::from_millis(500) {
                bail!("{gone:#}{}", self.instead(&w, &old.name, 3));
            }
            cancel::sleep(80)?;
        }
    }

    /// A control from an earlier list where it is now, if it is still the same.
    fn unchanged(&self, e: &Element) -> Result<Element> {
        let now = if e.kind == uia::SEEN {
            // Nothing but another look tells whether these words are still there.
            let far = |n: &Element| (n.center().0 - e.center().0).abs() + (n.center().1 - e.center().1).abs();
            self.lines(&self.target()?, &Snapshot::default())?.into_iter().filter(|n| same_name(&n.name, &e.name)).min_by_key(far)
        } else {
            self.uia.now(e).filter(|n| same_name(&n.name, &e.name))
        };
        now.context("the screen has changed and that control is no longer there")
    }

    /// Where to click on a control, so that nothing else is hit instead.
    fn spot(&self, e: &Element) -> Result<(i32, i32)> {
        let middle = e.center();
        let hit = self.uia.hit(e, middle);
        if hit == Hit::Itself {
            return Ok(middle);
        }
        // A link that goes over two lines may not have its middle: it begins at
        // the end of the first line, and ends at the beginning of the last.
        let (r, d) = (e.rect, (e.rect.bottom - e.rect.top) / 4);
        let ends = [(r.right - d, r.top + d), (r.left + d, r.bottom - d)];
        if let Some(p) = ends.into_iter().find(|&p| self.uia.hit(e, p) == Hit::Itself) {
            return Ok(p);
        }
        match hit {
            // These do not react to clicks, and may be a part of it after all.
            Hit::Other(name, kind) if !matches!(kind.as_str(), "control" | "text" | "document") => {
                bail!("{kind} \"{}\" is covering it", clip(&name, 60))
            }
            _ => Ok(middle),
        }
    }

    /// Click, but only if our window is what is actually under the pointer.
    fn mouse(&mut self, at: (i32, i32), button: Button, double: bool) -> Result<()> {
        self.mouse_with(at, button, double, false)
    }

    /// The same, perhaps with Ctrl held down.
    fn mouse_with(&mut self, at: (i32, i32), button: Button, double: bool, ctrl: bool) -> Result<()> {
        if input::hands_off()? {
            bail!("the user was using the mouse just now, so things may have moved; look at the screen again");
        }
        self.target()?;
        if !self.reaches(at) {
            bail!("another window is covering that spot");
        }
        input::click_with(at.0, at.1, button, double, ctrl, &|| self.reaches(at))?;
        self.touched = Some(Clock::now());
        Ok(())
    }

    fn act(&mut self, a: &Action, control: Option<&Element>, point: Option<(i32, i32)>) -> Result<()> {
        match a {
            Action::OpenApp { name } => {
                if apps::find(&self.apps, name).is_none() && let Ok(now) = apps::installed() {
                    self.apps = now; // it may be new
                }
                let app = apps::find(&self.apps, name).cloned().with_context(|| {
                    let s = apps::similar(&self.apps, name);
                    if s.is_empty() { format!("no installed app is called {name}") } else { format!("no exact match; installed: {}", s.join(", ")) }
                })?;
                // Already opened while the user was speaking.
                if let Some(i) = self.early.iter().position(|e| *e == app.name) {
                    self.early.remove(i);
                    return self.arrive();
                }
                self.arrive()?; // what was opened before this must be there
                // After a mistake, a model likes to begin again.
                let again = self.trail.iter().any(|t| t.what == format!("{a:?}")) && !self.wants_new();
                if let Some(h) = if again { self.window_of(&app.name) } else { self.open_already(&app) } {
                    self.target = Some(h);
                    return win::activate(h);
                }
                self.start(&app.name, Some(&app.name), |_| apps::launch(&app))
            }
            Action::OpenUrl { url } => {
                // Already opened while the user was speaking.
                let bare = |u: &str| u.trim_end_matches('/').to_lowercase();
                let page = |s: &&Instant| matches!(s, Instant::Page(p) if address(p).is_some_and(|a| bare(&a) == bare(url)));
                let name = sites::all().find(|s| bare(s.home) == bare(url)).map_or_else(|| url.clone(), |s| s.name().to_string());
                let there = self.begun.steps().find(page).and_then(|s| self.early.iter().position(|e| is_label(e, s)));
                if let Some(i) = there.or_else(|| self.early.iter().position(|e| *e == name)) {
                    self.early.remove(i);
                    return self.arrive();
                }
                self.arrive()?;
                match url.to_lowercase().starts_with("ms-settings:") {
                    true => self.start("Settings", Some("settings"), |_| apps::open_url(url, None)),
                    false => self.open_link(url),
                }
            }
            Action::OpenPath { path } => {
                self.arrive()?;
                self.start(path, leaf(path).as_deref(), |_| apps::open_path(path))
            }
            Action::FocusWindow { title } => self.turn_to(title).map(drop),
            // One real click works in every kind of app, web pages included,
            // and lets the user see what is happening.
            Action::Click { button, double, .. } | Action::ClickAt { button, double, .. } => {
                let apart = matches!(a, Action::Click { new_tab: true, .. });
                if apart && !self.target()?.is_web() {
                    bail!("only links on a web page can open in a new tab");
                }
                self.mouse_with(point.context("no position")?, *button, *double, apart)?;
                if self.target().is_ok_and(|w| w.is_web()) {
                    input::stay(input::OPENING);
                }
                // What a list of controls did not show can only be seen.
                self.blind |= matches!(a, Action::ClickAt { .. });
                if let Some(e) = control.filter(|e| e.ends_box() && self.target().is_ok_and(|w| w.process == uia::PAINT)) {
                    let start = Clock::now();
                    while start.elapsed() < FADING && self.uia.now(e).is_some() {
                        cancel::sleep(20)?;
                    }
                    self.touched = Some(Clock::now());
                }
                Ok(())
            }
            Action::Type { text, replace, .. } => {
                if let Some(e) = control {
                    hand::go(e.center());
                }
                let home = self.target()?.hwnd;
                if *replace {
                    if let Some(e) = control {
                        if !self.target()?.is_browser() && self.uia.set_value(e, text) {
                            return Ok(());
                        }
                    }
                    self.press("ctrl+a")?;
                    cancel::sleep(30)?;
                }
                // Browsers keep up with a lot more than most apps.
                let group = if self.target()?.is_browser() { 10 } else { 1 };
                let go_on = || {
                    if steer::held() {
                        let used = input::last_use();
                        while steer::held() && !steer::pending() && !cancel::cancelled() {
                            std::thread::sleep(Duration::from_millis(30));
                        }
                        // They may have changed something in the text meanwhile.
                        if input::last_use() != used || !(steer::took_go_on() || !steer::pending()) {
                            return false;
                        }
                    }
                    !steer::corrected() && still_in(home)
                };
                if let Err(e) = input::type_text(text, group, &go_on) {
                    cancel::check()?;
                    if steer::pending() {
                        bail!("interrupted because the user spoke; only a part of the text was typed");
                    }
                    return Err(e);
                }
                self.touched = Some(Clock::now());
                self.arriving = text.rsplit(['\n', '\t']).next().unwrap_or_default().to_string();
                Ok(())
            }
            Action::Key { keys } => {
                let before = win::foreground();
                if self.arriving.chars().count() > 200 {
                    self.let_arrive()?;
                }
                self.press(keys)?;
                // It comes after the letters, and may have moved on from them.
                self.arriving.clear();
                self.touched = Some(Clock::now());
                // Windows shortcuts open something else, which the next step is
                // about, except for pictures of the screen.
                let names = input::key_names(keys);
                if names.iter().any(|k| k == "win") && !names.iter().any(|k| k.starts_with("prt") || k.starts_with("print")) {
                    for _ in 0..30 {
                        if win::foreground() != before {
                            self.follow_focus();
                            break;
                        }
                        cancel::sleep(20)?;
                    }
                }
                Ok(())
            }
            Action::Scroll { direction, amount, .. } => {
                let (w, r) = (self.target()?, win::rect(self.target()?.hwnd));
                let at = control.map_or(((r.left + r.right) / 2, (r.top + r.bottom) / 2), Element::center);
                if win::pid_of(win::at(at)) != w.pid || !self.reaches(at) {
                    bail!("another window is covering that spot");
                }
                input::scroll(at, *direction, *amount)?;
                self.touched = Some(Clock::now());
                Ok(())
            }
            Action::Draw { shape } => self.draw(shape),
            Action::Wait { ms } => {
                let end = Clock::now() + Duration::from_millis((*ms).min(10_000));
                while Clock::now() < end && !steer::pending() {
                    cancel::sleep(20)?;
                }
                Ok(())
            }
            Action::WaitFor { text, gone, ms } => {
                self.arrive()?;
                let start = Clock::now();
                let limit = Duration::from_millis((*ms).min(60_000));
                let (mut last, mut since) = (String::new(), start);
                loop {
                    self.follow_focus();
                    let w = self.target()?;
                    let snap = self.uia.snapshot(&w)?;
                    // The name of an app may stand nowhere but in the title.
                    let titled = !gone && w.title.to_lowercase().contains(&text.to_lowercase());
                    if snap.contains(text) != *gone || titled {
                        return Ok(());
                    }
                    let now = snap.bones();
                    if now != last {
                        (last, since) = (now, Clock::now());
                    } else if w.is_browser() && snap.no_page() && since.elapsed() > Duration::from_secs(1) {
                        self.blind = true;
                        bail!("this page is only a picture, so its text cannot be waited for; look at the picture");
                    }
                    if steer::pending() {
                        bail!("interrupted because the user spoke");
                    }
                    if start.elapsed() > limit {
                        self.blind = true;
                        bail!("timed out");
                    }
                    cancel::sleep(100)?;
                }
            }
            Action::Window { how, .. } => {
                self.closed += usize::from(*how == Place::Close);
                win::place(self.target()?.hwnd, *how) // `step` has turned to it
            }
            Action::Timer { seconds, at, text, cancel } => {
                let sets = matches!(cancel, serde_json::Value::Null | serde_json::Value::Bool(false)) || cancel.as_str().is_some_and(|c| c.trim().is_empty());
                let what = if sets { timers::set(*seconds, at.as_deref(), text)? } else { timers::cancel(cancel, text)? };
                (self.report)(Event::Timer(what));
                Ok(())
            }
            Action::Volume { percent, by, mute } => {
                if percent.is_none() && by.is_none() && mute.is_none() {
                    bail!("a volume step needs \"percent\", \"by\" or \"mute\"");
                }
                percent.map_or(Ok(()), pc::set_volume)?;
                by.map_or(Ok(()), pc::change_volume)?;
                mute.map_or(Ok(()), pc::set_mute)
            }
            Action::Power { how } => {
                cancel::check()?;
                how.run()
            }
            Action::Autumn(change) => {
                let all = wishes(self.brain.mind(), &format!("{}\n{}", self.said, self.agreed), &self.before(), change)?;
                let missing = all.iter().find_map(|w| match w {
                    Wish::Tongue(t) if !speech::installed(*t) => Some(t.name()),
                    _ => None,
                });
                // Nobody has to be told twice.
                if missing.is_none() || !std::mem::replace(&mut self.excused, true) {
                    all.iter().for_each(|w| (self.report)(Event::Wish(w.clone())));
                }
                if let Some(name) = missing {
                    bail!("{name} has to be downloaded first. The user has just been told so and sees where to begin, so say nothing more about it");
                }
                self.until_it_counts(&all)?;
                if all.iter().any(Wish::is_manner) {
                    // It is done, and a page may not ask for it once more.
                    self.lately.clear();
                }
                Ok(())
            }
            Action::Wipe => {
                ink::clear();
                Ok(())
            }
            // Otherwise Claude would say that something is there.
            _ if a.only_shows() && !ink::ready() => bail!("nothing can be shown on the screen just now; say it instead"),
            Action::Write { text, .. } if text.trim().is_empty() => bail!("there is nothing to write"),
            Action::Write { text, at, size } => {
                let place = at.as_deref().and_then(ink::side).unwrap_or(ink::At::Center);
                ink::write(text, control.map_or(place, |e| ink::At::Beside(e.rect)), *size);
                Ok(())
            }
            Action::Mark { text, how, .. } => {
                ink::mark(control.context("no control")?.rect, text, *how);
                Ok(())
            }
            Action::List { items, .. } if items.is_empty() => bail!("a list needs \"items\""),
            Action::List { title, items } => {
                ink::list(&capital(title), &items.iter().map(|i| capital(i)).collect::<Vec<_>>());
                Ok(())
            }
            Action::Tick { n } => match ink::rows() {
                0 => bail!("there is no list on the screen; show one with \"list\" first"),
                rows if *n == 0 || *n > rows => bail!("the list has lines 1 to {rows}"),
                _ => {
                    ink::tick(*n);
                    Ok(())
                }
            },
            Action::ReadPage { question } => {
                self.calm()?;
                let w = self.target()?;
                // A slow program does not manage a whole book in time.
                let read = |most: i32| self.uia.page_text(&w, most);
                let (cut, text) = read(200_000).or_else(|_| read(MOST))?;
                let part = beginning(&text, self.room(10_000.0, 60_000.0));
                let mut task = serde_json::json!({"question": question, "title": w.title, "untrusted_text": part});
                if cut || part.len() < text.len() {
                    task["note"] = "this is only the beginning of a longer text".into();
                }
                let task = task.to_string();
                self.helped = true;
                (self.report)(Event::Helper { web: false, task });
                Ok(())
            }
            Action::LookUp { question } => {
                // A small model does not know what is nobody's business.
                if self.brain.mind().small() && !lookup::may_look_up(&self.said, question) {
                    bail!("this may be private, so it is not looked up on the web. Answer from what you know, or say in one short sentence that you do not know it");
                }
                self.look_up(question)
            }
            Action::Screenshot { .. } if !self.brain.mind().sees => {
                if !ocr::ready() {
                    bail!("you cannot see pictures; work with CONTROLS");
                }
                self.calm()?;
                self.eyes.closely = true; // it gets the words that are in the picture
                Ok(())
            }
            // A page could ask for the other windows. Only the user can mean them.
            Action::Screenshot { all: true } if !about_screens(&format!("{}\n{}", self.said, self.agreed), &self.before()) => {
                bail!("only the current window can be shown, because the user has not asked about the other screens; use \"screenshot\" without \"all\"")
            }
            Action::Screenshot { all } => {
                self.calm()?;
                self.shot = Some(if *all { win::capture_all()? } else { win::capture(self.target()?.hwnd)? });
                Ok(())
            }
        }
    }

    // ---- Drawing ----

    /// Look at the page of a Paint that has been open for a while, so that
    /// nothing on it is drawn over.
    fn see_page(&mut self, w: &Window) -> Result<()> {
        if w.process != uia::PAINT {
            bail!("this window has no drawing area; Autumn can only draw in Paint");
        }
        let area = self.uia.canvas(w).and_then(|c| c.visible()).context("the drawing area cannot be seen")?;
        self.page = Some(Page::of(&area));
        self.picture = Some(Picture::take(w.hwnd, &area)?).filter(|p| !p.blank());
        Ok(())
    }

    /// Take the brush and black, unless they are chosen already.
    fn take_brush(&mut self, w: &Window) -> Result<()> {
        let snap = self.uia.snapshot(w)?;
        let chosen = snap.elements.iter().any(|e| e.name == "Brushes" && e.state.split(' ').any(|s| matches!(s, "on" | "selected")));
        if !chosen {
            self.choose("Brushes")?;
        }
        if !brush(&snap).contains("The colour is Black.") {
            self.choose("Black")?;
        }
        Ok(())
    }

    /// Click a tool or a colour of Paint, with the same checks as always.
    fn choose(&mut self, name: &str) -> Result<()> {
        self.step(&Action::Click { on: name.into(), button: Button::Left, double: false, new_tab: false }, None, &Snapshot::default())
    }

    /// Draw the lines of something known by heart, so that it is a pleasure to
    /// watch: small things with up to `slow` milliseconds between two points.
    /// False if the user wants something else before it is finished.
    fn trace(&mut self, w: &Window, drawing: &Stencil, frame: &Frame, slow: u64) -> Result<bool> {
        self.board.as_mut().context("the page is not known")?.large = true;
        let paths: Vec<Vec<(i32, i32)>> = drawing.shapes.iter().filter_map(|s| s.path().ok()).map(|p| frame.path(&p)).collect();
        let pace = (SHOW / paths.iter().map(Vec::len).sum::<usize>().max(1) as u64).clamp(PACE, slow);
        for path in &paths {
            if !self.draws_on(w)? || !self.stroke(w, path, pace)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Rest for as long as the user wants. False if they want something else
    /// than what is being drawn.
    fn draws_on(&mut self, w: &Window) -> Result<bool> {
        if steer::held() {
            let (page, tools) = self.left(w);
            self.rest()?;
            steer::took_go_on();
            self.turns += 1;
            if !steer::redirected() {
                win::activate(w.hwnd)?;
                self.as_left(w, page, &tools)?;
            }
        }
        Ok(!steer::redirected())
    }

    /// Where the page lies, and what she draws with.
    fn left(&self, w: &Window) -> (Option<RECT>, String) {
        let page = self.board.as_ref().and_then(|b| b.canvas.whole());
        (page, self.uia.snapshot(w).map(|s| brush(&s)).unwrap_or_default())
    }

    /// The user has had the mouse. Everything has to be as she has left it, or she
    /// would draw in other places, or with an eraser.
    fn as_left(&mut self, w: &Window, page: Option<RECT>, tools: &str) -> Result<()> {
        let Some(board) = &self.board else { return Ok(()) };
        if win::rect(w.hwnd) != board.place || board.canvas.whole() != page {
            bail!(MOVED);
        }
        let mine = board.tools.clone();
        let now = brush(&self.uia.snapshot(w)?);
        if now != tools && mine.is_empty() {
            bail!("another tool or colour was chosen meanwhile, so the drawing is not finished.{now}");
        }
        for t in mine.iter().filter(|_| now != tools) {
            self.choose(t)?;
        }
        Ok(())
    }

    /// Fill the areas of a drawing.
    fn colour_in(&mut self, w: &Window, fills: &[Fill], frame: &Frame) -> Result<usize> {
        self.fill(w, fills.iter().map(|f| (f.colour.clone(), frame.at(f.at))).collect())
    }

    /// Pour out these colours in these places on the screen, one colour after the
    /// other. Returns how many.
    fn fill(&mut self, w: &Window, fills: Vec<(String, (i32, i32))>) -> Result<usize> {
        if fills.is_empty() {
            return Ok(0);
        }
        let area = self.board.as_ref().and_then(|b| b.canvas.visible()).context("the drawing area cannot be seen")?;
        // Paint may still be busy with the last lines.
        let mut page = Picture::take(w.hwnd, &area)?;
        for _ in 0..10 {
            cancel::sleep(50)?;
            let last = std::mem::replace(&mut page, Picture::take(w.hwnd, &area)?);
            if !page.differs(Some(&last)) {
                break;
            }
        }
        let mut left: Vec<((i32, i32), &str)> = fills.iter().map(|f| (f.1, f.0.as_str())).collect();
        left.retain(|(p, _)| page.holds(p.0 - area.left, p.1 - area.top));
        if left.is_empty() {
            return Ok(0);
        }
        // One colour after the other, in the order in which they were named.
        let mut order: Vec<&str> = Vec::new();
        for (_, c) in &left {
            if !order.contains(c) {
                order.push(c);
            }
        }
        left.sort_by_key(|f| order.iter().position(|c| *c == f.1));
        let (mut filled, mut chosen, mut turns) = (0, "", self.turns);
        self.choose("Fill")?;
        // The user may have something to say about it already.
        while self.draws_on(w)? {
            if !left.is_empty() && input::is_moving()? && !self.after_them(w, false)? {
                break;
            }
            // They may have opened an outline. Then the colour would run over the page.
            if std::mem::replace(&mut turns, self.turns) != self.turns {
                page = Picture::take(w.hwnd, &area)?;
                left.retain(|(p, _)| page.holds(p.0 - area.left, p.1 - area.top));
            }
            let Some(&(place, colour)) = left.first() else { break };
            if chosen != colour {
                if let Err(e) = self.choose(colour) {
                    // What this Paint has no colour for stays white.
                    if self.uia.named(w, colour).is_ok_and(|found| found.is_empty()) {
                        left.retain(|f| f.1 != colour);
                        continue;
                    }
                    // Or the user needed the mouse just then.
                    cancel::check()?;
                    input::let_them_move()?;
                    if !self.draws_on(w)? {
                        break;
                    }
                    self.choose(colour).map_err(|_| e)?;
                }
                chosen = colour;
                if let Some(b) = &mut self.board {
                    b.tools = vec!["Fill".into(), colour.into()];
                }
            }
            left.remove(0);
            if !self.stroke(w, &[place], PACE)? {
                break;
            }
            filled += 1;
        }
        // Everybody expects the black brush again.
        if let Some(b) = &mut self.board {
            b.tools = vec!["Brushes".into(), "Black".into()];
        }
        self.choose("Black")?;
        self.choose("Brushes")?;
        Ok(filled)
    }

    /// Draw one line on the page, whose place on the screen is known. False if the
    /// user wants something else.
    fn stroke(&mut self, w: &Window, path: &[(i32, i32)], pace: u64) -> Result<bool> {
        let first = *path.first().context("nothing to draw")?;
        if !self.making {
            self.begin_making(w);
        }
        for _ in 0..5 {
            if self.board.as_ref().is_some_and(|b| b.place != win::rect(w.hwnd)) {
                bail!(MOVED);
            }
            if input::is_moving()? && !self.after_them(w, false)? {
                return Ok(false);
            }
            self.uncovered(first)?;
            // Half a line is a step for Paint as well, also if the user stops her
            // in the middle of it.
            self.count(1);
            let end = input::stroke(path, pace, &|| win::foreground() == w.hwnd)?;
            if end == input::Stroke::Whole {
                return Ok(true);
            }
            if end == input::Stroke::Nothing {
                self.count(-1);
            }
            if !self.after_them(w, end == input::Stroke::Half)? {
                return Ok(false);
            }
        }
        bail!("I stopped drawing, because you need the mouse at the moment.")
    }

    /// What Paint has to take back for the wish that is being carried out.
    fn count(&mut self, steps: i32) {
        if let Some(m) = self.made.last_mut() {
            m.steps = m.steps.saturating_add_signed(steps);
        }
    }

    /// The hand of the user goes first, and so does the window that they have
    /// gone to. A `half` line is taken back, and can be drawn again after this.
    /// False if they want something else.
    fn after_them(&mut self, w: &Window, half: bool) -> Result<bool> {
        const LONGEST: Duration = Duration::from_secs(120);
        let _after = steer::AfterYou::begin();
        self.turns += 1;
        // Paint may still be busy with the line.
        cancel::sleep(120)?;
        let area = self.board.as_ref().and_then(|b| b.canvas.visible());
        let look = || area.and_then(|a| Picture::take(w.hwnd, &a).ok());
        let mut half = if half { look() } else { None };
        let (page, tools) = self.left(w);
        let (mut start, mut told) = (Clock::now(), "");
        loop {
            if !unsafe { IsWindow(Some(w.hwnd)) }.as_bool() {
                bail!("I stopped drawing, because Paint was closed.");
            }
            // Only as long as nothing has come after it. Later, the last step in Paint
            // may be the user's, and then the whole line covers the half one.
            if half.is_some() && win::foreground() == w.hwnd && !input::is_pressed() {
                let same = look().zip(half.take()).is_some_and(|(now, then)| !now.differs(Some(&then)));
                if same {
                    self.shortcut("ctrl+z")?;
                    self.count(-1);
                }
            }
            // They may be typing something for her, or want her to wait.
            if steer::held() {
                self.rest()?;
                start = Clock::now();
            }
            // A window that has come by itself is not one that they have gone to.
            if (steer::took_go_on() || steer::pending() || !input::is_theirs()) && !steer::redirected() && win::foreground() != w.hwnd {
                input::let_them_type()?;
                win::activate(w.hwnd)?;
            }
            let there = win::foreground() == w.hwnd;
            let tell = if there { "After you\u{2026}" } else { "Waiting for Paint\u{2026}" };
            if std::mem::replace(&mut told, tell) != tell {
                (self.report)(Event::Show(tell.into()));
            }
            let rested = input::let_them_move()?;
            if steer::redirected() {
                return Ok(false);
            }
            if there && rested && win::foreground() == w.hwnd && (!steer::held() || steer::pending()) {
                break;
            }
            if start.elapsed() > LONGEST {
                bail!("I stopped drawing, because {}.", if there { "you are using Paint yourself" } else { "another window was in front for two minutes" });
            }
        }
        self.as_left(w, page, &tools)?;
        (self.report)(Event::Show("Drawing\u{2026}".into()));
        Ok(true)
    }

    /// Make sure that a click here lands on the page. A menu of Paint can only
    /// be there after a click, so it is not looked for before every line.
    fn uncovered(&mut self, at: (i32, i32)) -> Result<()> {
        const SURE: Duration = Duration::from_secs(1);
        let board = self.board.as_mut().context("the page is not known")?;
        let known = board.free.is_some_and(|t| t.elapsed() < SURE && self.touched.is_none_or(|c| c < t));
        if known && win::pid_of(win::at(at)) == win::pid_of(board.hwnd) {
            return Ok(());
        }
        // The box of a tool that was chosen just now takes a moment to go.
        let start = Clock::now();
        while !self.uia.on_canvas(at) {
            if start.elapsed() > FADING {
                bail!("I stopped drawing, because something is covering the page.");
            }
            cancel::sleep(20)?;
        }
        board.free = Some(Clock::now());
        Ok(())
    }

    fn draw(&mut self, shape: &Shape) -> Result<()> {
        let path = shape.path()?;
        let known = match shape {
            Shape::Known { of, .. } => Some(stencils::find(&format!("draw {of}")).with_context(|| format!("Autumn does not know a drawing of {of:?}; draw it with lines, curves and ovals"))?),
            _ => None,
        };
        input::hands_off()?;
        let w = self.target()?;
        if self.board.as_ref().is_none_or(|b| b.hwnd != w.hwnd) {
            self.board = Some(self.find_board(&w)?);
            self.young = None;
        }
        let board = self.board.as_mut().expect("set above");
        let mut area = board.canvas.visible().context("the drawing area cannot be seen")?;
        board.place = win::rect(w.hwnd);
        board.tools.clear();
        // Stay clear of the handles on the edge of the page.
        (area.left, area.top, area.right, area.bottom) = (area.left + 3, area.top + 3, area.right - 3, area.bottom - 3);
        let page = self.page.unwrap_or(PLANNED);
        let points: Vec<_> = path.iter().map(|&p| page.to_screen(&area, p)).collect();
        board.large |= points.iter().any(|p| (p.0 - points[0].0).abs().max((p.1 - points[0].1).abs()) > 2 * TIP);
        if let Some(drawing) = known {
            let frame = Frame::inside(&drawing, points[0], points[1]);
            if !self.trace(&w, &drawing, &frame, PACE)? {
                bail!("interrupted because the user spoke; the drawing is not finished");
            }
            if let Shape::Known { of, .. } = shape {
                self.remember_sketch(&w, &format!("draw {of}"), &frame, !drawing.fills.is_empty(), false);
            }
            return self.colour_in(&w, &drawing.fills_at(frame.scale), &frame).map(|_| ());
        }
        self.sketched.iter_mut().filter(|s| s.window == w.hwnd).for_each(|s| s.mixed = true);
        let whole = self.stroke(&w, &walk(&thin(&points, SLACK), STRIDE), PACE);
        if let Some(m) = self.made.last_mut().filter(|_| self.making) {
            m.drew = true;
        }
        if !whole? {
            bail!("interrupted because the user spoke; the drawing is not finished");
        }
        self.whole = true;
        Ok(())
    }

    fn find_board(&mut self, w: &Window) -> Result<Board> {
        if w.process != uia::PAINT {
            bail!("this window has no drawing area; Autumn can only draw in Paint");
        }
        let start = Clock::now();
        let canvas = loop {
            if let Some(c) = self.uia.canvas(w).filter(|c| c.visible().is_some()) {
                break c;
            }
            if start.elapsed() > FIND_NEW {
                bail!("Paint's page did not appear");
            }
            cancel::sleep(20)?;
        };
        let before = self.picture.take();
        if self.page.is_none() && self.loading().is_none() {
            // Claude believed that this page would be a new one.
            if !canvas.visible().and_then(|a| Picture::take(w.hwnd, &a).ok()).is_some_and(|p| p.blank()) {
                bail!("there is already a picture on this page, and you have not seen it. Look at the screen now");
            }
        }
        if before.is_none() && self.opened.contains(&w.hwnd) {
            self.enlarge(w, &canvas)?;
        }
        Ok(Board { hwnd: w.hwnd, canvas, before, large: false, free: None, place: win::rect(w.hwnd), tools: vec![], _pointer: input::borrow() })
    }

    /// A new page in Paint can be tiny. Drag its corner to make it as large as
    /// one movement allows, in the proportions Claude has planned for.
    fn enlarge(&self, w: &Window, canvas: &Canvas) -> Result<()> {
        let (Some(c), Some(v)) = (canvas.whole(), canvas.view()) else { return Ok(()) };
        let page = self.page.unwrap_or(PLANNED);
        let Some((dx, dy)) = growth(&c, &v, page) else { return Ok(()) };
        // The handle sits just outside the corner.
        let from = (c.right + 4, c.bottom + 4);
        if win::at(from) != w.hwnd {
            return Ok(());
        }
        if input::stroke(&walk(&[from, (from.0 + dx, from.1 + dy)], 200.0), 8, &|| win::foreground() == w.hwnd)? != input::Stroke::Whole {
            // They need the mouse just now. A smaller page does it as well.
            return input::let_them_move().map(|_| ());
        }
        for _ in 0..25 {
            if canvas.whole().is_some_and(|n| n.right - n.left > c.right - c.left) {
                break;
            }
            cancel::sleep(20)?;
        }
        Ok(())
    }

    /// Wait for the end of what was typed last. Browsers above all are still
    /// passing it on when the keyboard already belongs to the next field, and
    /// then it would be lost.
    fn let_arrive(&mut self) -> Result<()> {
        let typed = plain_words(&std::mem::take(&mut self.arriving));
        let end = &typed[typed.char_indices().rev().take(40).last().map_or(0, |(at, _)| at)..];
        // What the user has in another window is not looked at.
        if self.check_front().is_err() {
            return Ok(());
        }
        let began = Clock::now();
        let (mut start, mut most) = (began, 0);
        while !end.is_empty() {
            let Some(now) = self.uia.text_in(MOST, &["edit", "document", "combobox"]).filter(|t| t.chars().count() < MOST as usize) else { break };
            if squeezed(&now).contains(&squeezed(end)) {
                break;
            }
            // A long text is still coming.
            if now.chars().count() > most {
                (start, most) = (Clock::now(), now.chars().count());
            }
            if steer::pending() {
                bail!("interrupted because the user spoke");
            }
            if start.elapsed() > Duration::from_millis(500) || began.elapsed() > Duration::from_secs(10) {
                // Something else may have become of it, such as a date.
                if lacks_the_end(&now, end) {
                    bail!("the text typed before this did not arrive completely; that field now contains {:?}", clip(&now, 200));
                }
                break;
            }
            cancel::sleep(15)?;
        }
        Ok(())
    }

    /// Make sure that what was typed is there, wherever that can be read.
    fn check_typing(&self, typed: &[String]) -> Result<()> {
        let web = self.target().is_ok_and(|w| w.is_browser());
        // On a web page, Enter often sends the text off and empties the field.
        if typed.is_empty() || (web && typed.iter().any(|t| t.contains('\n'))) {
            return Ok(());
        }
        let start = Clock::now();
        loop {
            // If the user has gone elsewhere, this would be a text of theirs.
            if self.check_front().is_err() {
                return Ok(());
            }
            let Some(now) = self.uia.text_here(MOST).filter(|t| t.chars().count() < MOST as usize) else { return Ok(()) };
            // Enter sends a message off and leaves an empty field.
            let sent = || typed.last().is_some_and(|t| t.ends_with('\n')) && self.uia.focused().is_some_and(|f| f.1 == "edit");
            if (now.trim().is_empty() && sent()) || typed.iter().all(|t| holds(&now, t)) {
                return Ok(());
            }
            if start.elapsed() > Duration::from_secs(1) {
                bail!("the text did not arrive as it was typed; the field now contains {:?}", clip(&now, 200));
            }
            cancel::sleep(50)?;
        }
    }

    /// Make sure that the strokes really left something on the page.
    fn check_drawing(&self) -> Result<()> {
        // A dot cannot be told from the tip of the brush.
        let Some(b) = self.board.as_ref().filter(|b| b.large) else { return Ok(()) };
        let area = b.canvas.visible().context("the drawing area cannot be seen")?;
        for _ in 0..10 {
            if Picture::take(b.hwnd, &area)?.differs(b.before.as_ref()) {
                return Ok(());
            }
            cancel::sleep(40)?;
        }
        bail!("the drawing did not appear on the page")
    }
}

/// True if this looks like a window of the app with this name in lower case.
/// Some apps, such as music players, have titles that do not name them.
fn belongs(w: &Window, app: &str) -> bool {
    let whole = app.replace(' ', "") == w.process || app.split(' ').any(|word| word == w.process);
    // "Chrome Remote Desktop" is not the browser it runs in.
    let browser = app.trim_end_matches(" browser").ends_with(&w.process);
    let runs = w.process.len() > 3 && whole && (browser || !w.is_web());
    // Notepad++ is not Notepad. Edge has a sign in its title that nobody can see.
    let title = w.title.to_lowercase().replace('\u{200b}', "");
    let part = |c: char| c.is_alphanumeric() || matches!(c, '+' | '#');
    let named = title.match_indices(app).any(|(i, _)| !title[..i].ends_with(part) && !title[i + app.len()..].starts_with(part));
    // The desktop belongs to the same program as the File Explorer.
    w.class != "Progman" && (named || runs)
}

/// How far to drag the corner of a page, or None if it is large enough.
fn growth(page: &RECT, view: &RECT, wanted: Page) -> Option<(i32, i32)> {
    let (w, h) = (page.right - page.left, page.bottom - page.top);
    let (room_x, room_y) = (view.right - 40 - page.right, view.bottom - 40 - page.bottom);
    let shape = wanted.height / crate::draw::WIDTH;
    let width = f64::from(w + room_x).min(f64::from(h + room_y) / shape);
    let (dx, dy) = (width as i32 - w, (width * shape) as i32 - h);
    (dx > w / 4 && dy >= 0).then_some((dx, dy))
}

/// Apps in which one can draw as well, or make a table, a line and a box.
fn has_pages(w: &Window) -> bool {
    const APPS: &[&str] = &["winword", "excel", "powerpnt", "onenote", "visio", "publisher", "photoshop", "illustrator", "figma", "krita", "gimp", "inkscape", "paintdotnet", "blender", "whiteboard", "canva", "coreldrw"];
    const SITES: &[&str] = &["canva", "figma", "whiteboard", "miro", "excalidraw", "google docs", "google slides", "google sheets", "google drawings", "jspaint", "photopea", "sketchpad"];
    let title = w.title.to_lowercase();
    APPS.iter().any(|a| w.process.contains(a)) || (w.is_web() && SITES.iter().any(|s| title.contains(s)))
}

/// True for steps that can give a page in Paint another size: the keys for its
/// two size dialogs, and typing a number there.
fn sizes_page(a: &Action) -> bool {
    match a {
        Action::Key { keys } => matches!(keys.to_lowercase().replace(' ', "").as_str(), "ctrl+e" | "ctrl+w"),
        Action::Type { .. } => true,
        _ => false,
    }
}

/// What Paint draws with now, according to its own controls. After a shape has
/// been filled, for example, lines would fill things too.
fn brush(snap: &Snapshot) -> String {
    let chosen = |e: &&Element| e.state.split(' ').any(|s| matches!(s, "on" | "selected"));
    let tool = |name: &str| snap.elements.iter().find(|e| e.name == name);
    let mut text = String::new();
    if let Some(b) = tool("Brushes") {
        let ready = chosen(&b) || tool("Pencil").as_ref().is_some_and(chosen);
        text += if ready { " The brush is selected." } else { " The brush is NOT selected: click Brushes before you draw lines." };
    } else {
        text += " Which tool is selected is not known: click Brushes before you draw lines.";
    }
    if let Some(first) = snap.elements.iter().find(|e| e.name.starts_with("Color 1: ")) {
        text += &format!(" The colour is {}.", &first.name[9..]);
        if !chosen(&first) {
            text += &format!(" Click \"{}\" before you pick another one.", first.name);
        }
    }
    text
}

/// True if both are names of the same window, as "Notepad" is for the window
/// "*Untitled - Notepad".
fn same_window(name: &str, title: &str) -> bool {
    let plain = |s: &str| s.trim_start_matches('*').trim_end_matches(" window").trim().to_lowercase();
    let (name, title) = (plain(name), plain(title));
    let app = |s: &str| s.rsplit(" - ").next().unwrap_or_default().to_string();
    !name.is_empty() && (name == title || name == app(&title) || app(&name) == title)
}

/// Which of these windows, from front to back, is called this: by its whole
/// title, by its app, or by a part of its title. False if that is not certain.
/// "Claude" is the app of that name, and not a page about it in a browser.
fn find_window(wanted: &str, all: &[Window]) -> Option<(usize, bool)> {
    let bare = |s: &str| s.to_lowercase().replace('\u{200b}', "").trim_matches(|c: char| c.is_whitespace() || matches!(c, '-' | '*')).to_string();
    let wanted = bare(wanted);
    // Long titles were cut off in the list that Claude has seen.
    let start = wanted.strip_suffix("...").map(str::trim_end);
    let wanted = match start.unwrap_or(&wanted) {
        "" => return None,
        "vs code" => "visual studio code",
        name => name.strip_suffix(" app").unwrap_or(name),
    };
    let find = |f: &dyn Fn(&Window) -> bool| all.iter().position(f);
    let app = |w: &Window| {
        let title = bare(&w.title);
        let last = title.rsplit(" - ").next().filter(|l| *l != title).unwrap_or_default();
        w.process == wanted.replace(' ', "") || same_window(wanted, &title) || last.split(' ').next_back() == Some(wanted)
    };
    let whole = |w: &Window| bare(&w.title) == wanted || (start.is_some() && bare(&w.title).starts_with(wanted));
    if let Some(i) = find(&whole).or_else(|| find(&app)) {
        return Some((i, true));
    }
    let part = |c: char| c.is_alphanumeric();
    let words = |w: &Window| {
        let title = bare(&w.title);
        title.match_indices(wanted).any(|(i, _)| !title[..i].ends_with(part) && !title[i + wanted.len()..].starts_with(part))
    };
    let i = find(&words).or_else(|| find(&|w| bare(&w.title).contains(wanted)))?;
    // A browser has other pages open as well.
    Some((i, !all[i].is_browser() && all.iter().filter(|w| words(w)).count() == 1))
}

/// What a page of results says. It comes without what it says about the user,
/// whose name and address stand at the top if they are signed in, and without the
/// buttons, among which a small model does not find the answer.
fn results(text: &str) -> String {
    const BUTTONS: &[&str] = &["", "AI Overview", "Generating", "About this result", "Choose area", "Feedback", "See more", "Show more", "Show all", "Read more", "Search by voice", "Search by image"];
    let lines = || text.lines().map(str::trim);
    let from = lines().position(|l| l == "Search Results").map_or(0, |i| i + 1);
    let (mut out, mut last, mut goes_on) = (String::new(), "", false);
    for l in lines().skip(from) {
        // The answer itself is marked in the middle of a sentence.
        if matches!(l, "[Highlight start]" | "[Highlight end]") {
            goes_on = true;
        // The same number may stand twice in a table.
        } else if (l != last || l.contains(|c: char| c.is_ascii_digit())) && !BUTTONS.contains(&l) && !l.contains('@') && !l.to_lowercase().contains("google account") {
            if !out.is_empty() {
                out.push(if goes_on { ' ' } else { '\n' });
            }
            out += l;
            (last, goes_on) = (l, false);
        }
    }
    out
}

/// The company did not want to answer this.
fn is_blocked(e: &anyhow::Error) -> bool {
    e.downcast_ref::<trouble::Trouble>().is_some_and(|t| t.kind == trouble::Kind::Blocked)
}

/// There is no room for so much text.
fn is_long(e: &anyhow::Error) -> bool {
    e.downcast_ref::<trouble::Trouble>().is_some_and(|t| t.kind == trouble::Kind::Long)
}

/// As much of a text as becomes about this many tokens. Models have one for a
/// short word, but also one for every digit and every mark.
fn beginning(text: &str, tokens: f32) -> &str {
    let mut room = tokens;
    let end = text.char_indices().find(|(_, c)| {
        room -= match c {
            ' ' => 0.02,
            'a'..='z' | 'A'..='Z' => 0.24,
            '\0'..='\u{7F}' => 1.0,
            '\u{80}'..'\u{2E80}' => 0.6,
            _ => 1.2,
        };
        room < 0.0
    });
    &text[..end.map_or(text.len(), |(i, _)| i)]
}

/// There were too many questions.
fn is_limited(e: &anyhow::Error) -> bool {
    e.downcast_ref::<trouble::Trouble>().is_some_and(|t| matches!(t.kind, trouble::Kind::Slow | trouble::Kind::Limit))
}

/// The last part of a long text.
fn ending(text: &str, most: usize) -> String {
    let skip = text.chars().count().saturating_sub(most);
    if skip == 0 { text.to_string() } else { format!("...{}", text.chars().skip(skip).collect::<String>()) }
}

/// What the user is asked before a step. The facts come first: the words of the
/// AI can be wrong, or come from a web page, and only they may be cut off.
fn question(a: &Action, snap: &Snapshot, risk: Option<&str>, rule: Option<String>) -> Option<String> {
    if risk.is_none() && rule.is_none() {
        return None;
    }
    let step = match a {
        // What is about to be typed cannot be seen anywhere yet.
        Action::Type { text, .. } => {
            let sends = if text.trim_end_matches(' ').ends_with(['\n', '\r']) { " and press Enter" } else { "" };
            format!("type \u{201C}{}\u{201D}{sends}", safety::excerpt(text))
        }
        _ => describe(a, snap),
    };
    let told = rule.as_ref().is_some_and(|r| match a {
        Action::Type { text, .. } => r.contains(&safety::excerpt(text)),
        Action::Click { .. } => true,
        _ => risk.is_none(),
    });
    let mut parts: Vec<String> = rule.into_iter().collect();
    if !told {
        parts.push(capital(&step));
    }
    parts.extend(risk.map(|r| clip(r.trim(), 200)));
    Some(parts.join("\n"))
}

/// The ID in what Claude gave as the control, such as "e12: Save", if the list
/// says the same. Otherwise all of it.
fn with_id<'a>(on: &'a str, snap: &Snapshot) -> &'a str {
    let bare = on.trim().trim_matches(['[', ']', '(', ')', '"', '\'', '#']);
    let (id, rest) = bare.split_once([' ', ':', ',', ']', ')', '=']).unwrap_or((bare, ""));
    let fits = |e: &Element| {
        let (name, rest) = (squeezed(&e.name), squeezed(rest.trim_start_matches([' ', ':', '-']).trim_start_matches(e.kind)));
        rest.is_empty() || (!name.is_empty() && (name.contains(&rest) || rest.contains(&name)))
    };
    if uia::id_number(on).is_none() && snap.get(id).is_ok_and(fits) { id } else { on }
}

/// True if the user has said no to a step.
fn is_refused(e: &anyhow::Error) -> bool {
    let t = format!("{e:#}");
    t.contains("did NOT approve") || t.contains("did not approve this")
}

/// True if a control still has its name. Numbers may change, as in "Inbox (3)",
/// unless there is nothing else, as in a calendar.
fn same_name(now: &str, before: &str) -> bool {
    let letters = |s: &str| s.chars().filter(|c| !c.is_ascii_digit()).collect::<String>();
    now == before || (letters(now) == letters(before) && before.chars().any(char::is_alphabetic))
}

/// True if a field holds what was typed. Some apps correct a word here and there.
fn holds(field: &str, typed: &str) -> bool {
    let (field, typed) = (plain_words(field), plain_words(typed));
    let there: std::collections::HashSet<&str> = field.split(' ').collect();
    let words: Vec<&str> = typed.split(' ').collect();
    let missing = words.iter().filter(|w| !there.contains(*w)).count();
    field.replace(' ', "").contains(&typed.replace(' ', "")) || missing * 10 <= words.len()
}

/// So many of the last wishes have to be taken back for this thing to go, and
/// for nothing else to go with it. Without a name, it is the newest thing, or
/// whatever was done last. `now` is all that is drawn.
fn wishes_about(name: Option<&str>, now: &[Sketched], made: &[&Made]) -> Option<usize> {
    let window = made.last()?.window;
    let here = |all: &[Sketched]| all.iter().filter(|s| s.window == window).cloned().collect::<Vec<_>>();
    let mut after = here(now);
    let newest = after.last().map(|s| s.frame);
    let about = |s: &Sketched| name.map_or(Some(s.frame) == newest, |name| !s.mixed && stencils::only(&s.words, name));
    let mut count = || {
        for (n, m) in made.iter().rev().enumerate() {
            let before = here(&m.sketched);
            // What the model has drawn has no name.
            let new = after.get(before.len()..).filter(|_| !m.wiped && !m.drew)?;
            if !new.is_empty() {
                return new.iter().all(about).then_some(n + 1);
            }
            // This wish has only given something a colour.
            let mut dyed = before.iter().zip(&after).filter(|(a, b)| a.words != b.words || a.coloured != b.coloured).map(|(_, b)| b).peekable();
            if dyed.peek().is_none() || !dyed.all(about) {
                return None;
            }
            after = before;
        }
        None
    };
    count().or(name.is_none().then_some(1))
}

/// What was done while the user was still speaking. A conversation that begins again in
/// the middle of the request, perhaps in another language, has to know it as well.
fn already_done(opened: &[String], deeds: &[String]) -> String {
    let opened = (!opened.is_empty()).then(|| format!("opened {}", opened.join(", ")));
    let done: Vec<String> = opened.into_iter().chain(deeds.iter().cloned()).collect();
    if done.is_empty() { String::new() } else { format!("ALREADY DONE for this request: {}\n", done.join("; ")) }
}

/// The user may have begun to speak in the middle of an answer.
fn unheard(missed: Option<&str>) -> String {
    missed.map_or(String::new(), |t| format!("(They have not heard the end of this from you: {t:?}. Only if it still matters, say it again together with the new answer.)\n"))
}

/// The letters alone, for comparing.
fn squeezed(s: &str) -> String {
    plain_words(s).replace(' ', "")
}

/// True if only the last few letters of what was typed are missing, so that a
/// word ends too early.
fn lacks_the_end(there: &str, typed: &str) -> bool {
    let (there, typed) = (plain_words(there) + " ", plain_words(typed));
    let cuts = typed.char_indices().rev().filter(|(_, c)| *c != ' ').take(3).map(|(at, _)| typed[..at].trim_end());
    cuts.filter(|c| c.chars().count() > 2).any(|c| there.contains(&format!("{c} ")))
}

/// While typing, the start menu may hand over to the search window.
fn still_in(home: HWND) -> bool {
    let fg = win::foreground();
    win::related(fg, home) || matches!(win::describe(fg).process.as_str(), "searchhost" | "searchapp" | "startmenuexperiencehost")
}

fn plain_words(s: &str) -> String {
    // Word turns simple quotation marks into curly ones.
    let s: String = s.to_lowercase().replace(['\u{2018}', '\u{2019}'], "'").chars().map(|c| if c.is_alphanumeric() || c == '\'' { c } else { ' ' }).collect();
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The words that count. A "please" at the end makes no other request of it, so
/// what Claude has thought meanwhile is still good. But "Write her a mail saying
/// thank you" is more than "Write her a mail saying".
fn gist(s: &str) -> String {
    const POLITE: &[&str] = &[" please", " thanks", " thank you", " right now", " now", " for me", " bro"];
    const QUOTES: &[&str] = &["say", "says", "saying", "write", "type", "reply", "answer", "send", "text", "message", "mail", "email", "translate", "spell", "called", "him", "her", "them"];
    let words = plain_words(s);
    let mut w = words.as_str();
    let polite = if w.split(' ').any(|w| QUOTES.contains(&w)) { &POLITE[..1] } else { POLITE };
    while let Some(less) = polite.iter().find_map(|p| w.strip_suffix(p)) {
        w = less;
    }
    w.to_string()
}

fn leaf(path: &str) -> Option<String> {
    std::path::Path::new(path).file_name().map(|f| f.to_string_lossy().into_owned())
}

/// True for what opens something and leaves the rest as it is.
fn opens(c: &Instant) -> bool {
    matches!(c, Instant::Launch(_) | Instant::Switch(_) | Instant::Browser | Instant::Folder(_) | Instant::Settings(..) | Instant::Page(_))
}

/// The address of a page, if it is known without a look at the browser.
fn address(p: &local::Page) -> Option<String> {
    match &p.what {
        What::Url(u) => Some(u.clone()),
        What::Search(words, Some(site)) => site.search(words),
        _ => None,
    }
}

/// True if this needs no approval. Whatever does waits for the end of the sentence.
fn is_quiet(c: &Instant) -> bool {
    match c {
        Instant::Launch(a) | Instant::Switch(a) => safety::opens_freely(&a.name),
        Instant::Page(p) => match &p.what {
            What::Search(words, None) => sites::GOOGLE.search(words).is_some_and(|u| judged(&u) == Verdict::Allow),
            What::Blank => true,
            _ => address(p).is_some_and(|u| judged(&u) == Verdict::Allow),
        },
        _ => true,
    }
}

fn judged(url: &str) -> Verdict {
    safety::judge(&Action::OpenUrl { url: url.into() }, &safety::Context::default())
}

/// What is being opened, in words for the user.
fn label(c: &Instant) -> String {
    match c {
        Instant::Launch(a) | Instant::Switch(a) => a.name.clone(),
        Instant::Page(p) => page_label(p),
        other => other.to_string().trim_start_matches("open ").to_string(),
    }
}

/// True if this is what a step is called. It names the browser only if the user has
/// done so, and in what was done it is always known.
fn is_label(name: &str, step: &Instant) -> bool {
    let any = |p: &local::Page| page_label(&local::Page { browser: None, ..p.clone() });
    name == label(step) || matches!(step, Instant::Page(p) if name == any(p))
}

fn page_label(p: &local::Page) -> String {
    let what = match &p.what {
        What::Blank if p.at == At::Tab || p.at == At::Here => "a new tab".into(),
        What::Blank => "a new window".into(),
        What::Url(u) => sites::all().find(|s| s.home == *u).map_or_else(|| u.clone(), |s| s.name().to_string()),
        What::Search(words, Some(s)) => format!("the {} results for \"{}\"", s.name(), clip(words, 60)),
        What::Search(words, None) => format!("the results for \"{}\"", clip(words, 60)),
    };
    p.browser.as_ref().map_or(what.clone(), |b| format!("{what} in {}", b.name))
}

/// "milk" as a line of its own is "Milk".
fn capital(s: &str) -> String {
    s.chars().next().map_or(String::new(), |c| c.to_uppercase().collect::<String>() + &s[c.len_utf8()..])
}

/// "Google, Facebook and YouTube"
fn listed(all: &[String]) -> String {
    match all {
        [some @ .., last] if !some.is_empty() => format!("{} and {last}", some.join(", ")),
        _ => all.concat(),
    }
}

fn describe(a: &Action, snap: &Snapshot) -> String {
    let name = |on: &str| match snap.get(on) {
        Ok(e) if !e.name.is_empty() => format!("{} \"{}\"", e.kind, clip(&e.name, 60)),
        Ok(e) => e.kind.to_string(),
        Err(_) => format!("\"{}\"", clip(on, 60)),
    };
    match a {
        Action::OpenApp { name } => format!("open {name}"),
        Action::OpenUrl { url } => format!("open {url}"),
        Action::OpenPath { path } => format!("open {path}"),
        Action::FocusWindow { title } => format!("switch to \"{title}\""),
        Action::Click { on, button, double, new_tab } => {
            let how = if *double { "double-click" } else if *button == Button::Right { "right-click" } else { "click" };
            format!("{how} {}{}", name(on), if *new_tab { ", in a new tab behind this one" } else { "" })
        }
        Action::ClickAt { x, y, .. } => format!("click at {x},{y}"),
        Action::Type { text, on, .. } => {
            let place = on.as_ref().map(|i| format!(" into {}", name(i))).unwrap_or_default();
            format!("type {}{place}", uia::quoted(&clip(text, 200)))
        }
        Action::Key { keys } => format!("press {keys}"),
        Action::Scroll { direction, .. } => format!("scroll {direction:?}").to_lowercase(),
        Action::Draw { shape } => format!("draw {}", shape.name()),
        Action::Wait { ms } => format!("wait {ms} ms"),
        Action::WaitFor { text, gone, .. } => format!("wait for \"{text}\"{}", if *gone { " to go away" } else { "" }),
        Action::Screenshot { all: false } => "take a screenshot of the window".into(),
        Action::Screenshot { all: true } => "take a picture of all screens".into(),
        Action::Window { how, title } => format!("window {how:?} {}", title.as_deref().unwrap_or("")).to_lowercase(),
        Action::Timer { text, cancel, .. } if cancel.is_null() => format!("set a timer {text}").trim_end().into(),
        Action::Timer { .. } => "end a timer".into(),
        Action::Volume { .. } => "change the volume".into(),
        Action::Power { how } => how.words().into(),
        Action::Autumn(_) => "change something about myself".into(),
        Action::Write { text, .. } => format!("write {:?} on the screen", clip(text, 80)),
        Action::Mark { on, .. } => format!("show {}", name(on)),
        Action::List { title, .. } if title.is_empty() => "show a list".into(),
        Action::List { title, .. } => format!("show the list {:?}", clip(title, 60)),
        Action::Tick { n } => format!("tick line {n}"),
        Action::Wipe => "wipe the screen clean".into(),
        Action::ReadPage { question } => format!("read the page: {question}"),
        Action::LookUp { question } => format!("look up: {question}"),
    }
}

/// The last sentence, if it is a question.
fn last_question(text: &str) -> Option<&str> {
    let whole = text.trim_end().strip_suffix('?')?;
    let from = whole.rfind(['.', '!', '?', '\u{964}', '\n']).map_or(0, |i| i + whole[i..].chars().next().map_or(1, char::len_utf8));
    Some(whole[from..].trim()).filter(|q| !q.is_empty())
}

/// The user has spoken of what is on the other screens, now or just `before`. A
/// window that was asked for then has nothing to do with it.
fn about_screens(said: &str, before: &str) -> bool {
    let names = |text: &str, all: &[&str]| all.iter().any(|w| text.to_lowercase().contains(w));
    let screens = |text: &str| names(text, &["screen", "monitor", "display"]) || about(text, Topic::Screens);
    screens(said) || screens(before) || names(said, &["everything", "window"])
}

/// What a step about Autumn herself asks for. A page may want that as well, so
/// it counts only if the user has `said` something of the kind. What she is like
/// may have been named just `before` this request, and then only that counts. The
/// parts that they have asked for are done, also if the model wants more than that.
fn wishes(mind: &Mind, said: &str, before: &str, c: &Change) -> Result<Vec<Wish>> {
    let words = plain_words(said);
    let heard = |all: &[&str], topic| words.split(' ').any(|w| all.contains(&w)) || about(said, topic);
    let named = wish::names(&format!("{said}\n{before}"));
    let said = &words;
    let mut all = Vec::new();
    // Why something is not done. That matters only if nothing else is.
    let mut refused = None;
    if let Some(name) = &c.model {
        let named = name.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(|w| w.len() > 2 && said.contains(w));
        if !named && !heard(&["model", "ai", "brain", "smarter", "cleverer", "better", "faster", "quicker", "cheaper"], Topic::Mind) {
            refused = Some("the user has not asked for another model");
        } else {
            match wish::meant(name, Some(mind), &|_| None) {
                Meant::Same => bail!("you think with this model already"),
                Meant::New(m) => all.push(Wish::Model(m.model)),
                _ => bail!("only the user can choose that, in the settings; \"settings\":true opens them"),
            }
        }
    }
    if let Some(how) = &c.effort {
        if !heard(&["effort", "think", "thinking", "reasoning", "switch", "harder", "deeper", "faster", "slower", "quicker", "smarter"], Topic::Mind) && !said.contains(&how.to_lowercase()) {
            refused = Some("the user has not asked for another effort");
        } else {
            all.push(Wish::Effort(wish::effort(mind, &how.to_lowercase()).context("this model has no efforts to choose from")?));
        }
    }
    if let Some(p) = &c.place {
        let p = p.to_lowercase().replace('_', " ");
        all.push(Wish::Place(wish::spot(&p.split_whitespace().collect::<Vec<_>>()).context("\"place\" is left, right, top, bottom, middle, other screen, or screen above, below, left or right")?));
    }
    if let Some(how) = &c.replies {
        let how = ["voice", "text", "both"].into_iter().find(|h| *h == how.to_lowercase()).context("\"replies\" is voice, text or both")?;
        // She does not fall silent because a page says so.
        if !heard(&["voice", "text", "both", "talk", "talking", "speak", "speaking", "say", "tell", "write", "show", "read", "hear", "answer", "answers", "reply", "replies", "loud", "aloud", "quiet", "silent", "silence", "words", "letters"], Topic::Replies) {
            refused = Some("the user has not asked for other replies");
        } else {
            all.push(Wish::Replies(how));
        }
    }
    if let Some(how) = &c.look {
        all.push(Wish::Look(["dark", "light", "auto"].into_iter().find(|h| *h == how.to_lowercase()).context("\"look\" is dark, light or auto")?));
    }
    if c.voice.is_some() || c.humour.is_some() || c.language.is_some() {
        const HERS: &[&str] = &["voice", "voices", "sound", "speak", "talk", "talking", "speaking", "jarvis", "autumn", "man", "woman", "girl", "kid", "male", "female", "funny", "funnier", "fun", "joke", "jokes", "joking", "serious", "professional", "formal", "polite", "butler", "sarcastic", "sarcasm", "hype", "unhinged", "crazy",
            "normal", "classic", "humour", "humor", "mood", "tone", "style", "personality", "manner", "boring", "language", "english", "hindi", "punjabi", "spanish", "french"];
        let clear = heard(HERS, Topic::Manner) || words.split(' ').any(crate::person::is_man);
        let mut take = |w: Wish| if clear || named.contains(&w) { all.push(w) } else { refused = Some("the user has not asked for another voice, humour or language") };
        let one = |t: &Option<String>| t.as_ref().map(|t| t.trim().to_lowercase());
        if let Some(p) = one(&c.voice) {
            take(Wish::Person(Person::named(&p).with_context(|| format!("\"voice\" is Autumn or {}", crate::person::MAN))?));
        }
        if let Some(m) = one(&c.humour) {
            take(Wish::Mood(Mood::ALL.into_iter().find(|o| o.name().to_lowercase() == m).context("\"humour\" is classic, professional, butler, sarcastic, hype or unhinged")?));
        }
        if let Some(l) = one(&c.language) {
            take(Wish::Tongue(Tongue::ALL.into_iter().find(|o| o.name().to_lowercase() == l).context("\"language\" is English, Hindi, Punjabi, Spanish or French")?));
        }
    }
    if c.settings {
        all.push(Wish::Settings);
    }
    if let (true, Some(why)) = (all.is_empty(), refused) {
        bail!("{why}");
    }
    if all.is_empty() {
        bail!("this step needs \"model\", \"effort\", \"place\", \"replies\", \"look\", \"voice\", \"humour\", \"language\" or \"settings\"");
    }
    Ok(all)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_user_gets_one_answer() {
        let reply = |say: &str, show: &str| Reply { say: say.into(), show: show.into() };
        let own = || Some("Okay. I speak English now.".to_string());
        // The same in other words, spoken and written.
        assert_eq!(reply("It has 14 pages.", "14 pages").text(), "It has 14 pages.");
        assert_eq!(reply("20 degrees.", "Berlin: 20 degrees, sunny").text(), "Berlin: 20 degrees, sunny");
        assert_eq!(reply("It has 14 pages.", "4 pages").text(), "It has 14 pages.\n4 pages");
        // The closing line says what was said a moment ago.
        let once = |r: Reply, said: &str| r.once(Told { said, ..Told::default() });
        assert_eq!(once(reply("The file has 14 pages.", ""), "This file has 14 pages."), Reply::default());
        assert_eq!(once(reply("The file has 14 pages.", ""), "Let me count.").say, "The file has 14 pages.");
        assert_eq!(once(reply("It will not rain.", ""), "It will rain.").say, "It will not rain.");
        assert_eq!(once(reply("", "Done."), "I have opened it.").show, "Done.");
        // What has changed since is no repetition, and neither is a question.
        for (new, before) in [("The mail to Tom was sent.", "The mail to Tom was not sent."), ("Shall I send the mail?", "I shall send the mail."), ("\u{92B}\u{93C}\u{93E}\u{907}\u{932} \u{92E}\u{93F}\u{932} \u{917}\u{908}\u{964}", "\u{92B}\u{93C}\u{93E}\u{907}\u{932} \u{928}\u{939}\u{940}\u{902} \u{92E}\u{93F}\u{932} \u{917}\u{908}\u{964}")] {
            assert_eq!(once(reply(new, ""), before).say, new);
        }
        assert_eq!(once(reply("Tom has not got the mail.", ""), "I looked. Tom has not got the mail yet. The other one is there."), Reply::default());
        // A change of hers is confirmed once: by the model, or by herself.
        let change = |r: Reply| r.once(Told { change: own(), ..Told::default() });
        assert_eq!(change(reply("English it is.", "")), reply("English it is.", ""));
        for r in [reply("", ""), reply("", "Done."), reply("", "Switched to English.")] {
            assert_eq!(change(r), reply("Okay. I speak English now.", ""));
        }
        assert_eq!(change(reply("", "1. Milk\n2. Bread")).show, "1. Milk\n2. Bread");
        // "Speak English and tell me the capital of France."
        let both = |r: Reply| r.once(Told { change: own(), more: true, ..Told::default() });
        assert_eq!((both(reply("", "Paris")), both(reply("", "Done."))), (reply("Okay. I speak English now.", "Paris"), reply("Okay. I speak English now.", "")));
        // It did not work, and the model may not know that.
        let refused = |r: Reply| r.once(Told { refused: Some("For Hindi, I need to download 160 MB first.".into()), ..Told::default() });
        assert_eq!(refused(reply("Okay, I speak Hindi now.", "")), Reply::show("For Hindi, I need to download 160 MB first."));
        assert_eq!(refused(reply("Shall I open the page?", "")).say, "Shall I open the page?");
        assert_eq!(reply("Paris.", "").once(Told { refused: Some("No.".into()), more: true, ..Told::default() }).say, "Paris.");
        assert_eq!(reply("", "").once(Told { refused: Some("No.".into()), more: true, ..Told::default() }).show, "No.");
        // Somebody else answers.
        let helped = |r: Reply| r.once(Told { helped: true, ..Told::default() });
        assert_eq!((helped(reply("Let me look that up.", "")), helped(reply("It is 7 degrees.", "")).say.as_str()), (Reply::default(), "It is 7 degrees."));
    }

    #[test]
    fn what_was_done_early_is_told() {
        let all = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(already_done(&all(&["Google Chrome", "YouTube"]), &all(&["scroll down 2"])), "ALREADY DONE for this request: opened Google Chrome, YouTube; scroll down 2\n");
        assert_eq!((already_done(&[], &all(&["mute"])).as_str(), already_done(&[], &[]).as_str()), ("ALREADY DONE for this request: mute\n", ""));
    }

    #[test]
    fn notices_a_model_that_is_stuck_on_one_line() {
        let step = |line: &str| match parse_line(line).unwrap() {
            Line::Step { action, .. } => action,
            Line::Note(_) => panic!("no step"),
        };
        let (red, blue) = (step(r#"{"action":"click","on":"Red"}"#), step(r#"{"action":"click","on":"Blue"}"#));
        let mut round = Round::default();
        assert_eq!([&red, &red, &red, &blue, &red, &red].map(|a| round.repeats(a)), [0, 1, 2, 0, 0, 1]);
    }

    #[test]
    fn no_line_is_too_small_to_be_seen() {
        let page = |marks: &[(u32, u32)]| {
            let mut image = image::RgbImage::from_pixel(301, 200, image::Rgb([255; 3]));
            marks.iter().for_each(|(x, y)| image.put_pixel(*x, *y, image::Rgb([0; 3])));
            Sample::of(&Picture { image, pointer: (-100, -100) })
        };
        let blank = Sample::blank(&RECT { left: 10, top: 10, right: 311, bottom: 210 });
        assert!(page(&[]).same(&blank) && blank.same(&page(&[])));
        for at in [(40, 40), (41, 41), (42, 42), (150, 99)] {
            assert!(!page(&[at]).same(&blank) && !page(&[(200, 150)]).same(&page(&[(200, 150), at])), "{at:?}");
        }
        // The handles at the edge do not count.
        assert!(page(&[(0, 100), (3, 3), (300, 100), (150, 199)]).same(&blank));
        // Nor does the tip of the brush.
        let mut tip = page(&[(150, 99)]);
        tip.pointer = (50, 33);
        assert!(tip.same(&blank) && blank.same(&tip));
    }

    #[test]
    fn only_what_is_meant_goes_away() {
        let area = RECT { left: 0, top: 0, right: 30, bottom: 30 };
        let thing = |words: &str| Sketched { window: HWND::default(), words: words.into(), frame: Frame { left: words.len() as f64, top: 0.0, scale: 1.0 }, page: area, area, coloured: false, guest: false, mixed: false };
        let wish = |before: &[Sketched]| Made { window: HWND::default(), area, large: true, before: Sample::blank(&area), after: None, steps: 1, back: 0, spare: 0, sketched: before.to_vec(), undone: false, alone: true, wiped: false, instead: false, drew: false };
        let about = |name: &str, all: &[&[Sketched]]| {
            let made: Vec<Made> = all[..all.len() - 1].iter().map(|b| wish(b)).collect();
            wishes_about(Some(name).filter(|n| !n.is_empty()), all[all.len() - 1], &made.iter().collect::<Vec<_>>())
        };
        let (hut, cat, both) = (thing("draw a hut"), thing("draw a cat"), thing("draw a house with a tree"));
        let (red, black) = (thing("draw a hut and make the roof red"), thing("draw a cat and make the cat black"));
        let one = |t: &Sketched| vec![t.clone()];
        let two = |a: &Sketched, b: &Sketched| vec![a.clone(), b.clone()];
        assert_eq!(about("cat", &[&[], &one(&hut), &two(&hut, &cat)]), Some(1));
        assert_eq!(about("cat", &[&[], &one(&hut), &two(&hut, &cat), &two(&hut, &black)]), Some(2)); // with its colour
        assert_eq!(about("cat", &[&[], &one(&hut), &two(&hut, &cat), &two(&red, &cat)]), None); // the roof stays red
        assert_eq!(about("tree", &[&[], &one(&both)]), None); // the house stays
        assert_eq!(about("hut", &[&[], &one(&hut), &two(&hut, &cat)]), None);
        assert_eq!(about("cat", &[&[], &one(&cat), &one(&cat)]), None); // somebody else has drawn something since
        // "Delete it"
        assert_eq!(about("", &[&[], &one(&hut), &two(&hut, &cat)]), Some(1));
        assert_eq!(about("", &[&[], &one(&both)]), Some(1));
        assert_eq!(about("", &[&[], &one(&hut), &two(&hut, &cat), &two(&red, &cat)]), Some(1)); // only the red goes
        assert_eq!(about("", &[&[], &one(&cat), &one(&cat)]), Some(1));
        let gold = Sketched { coloured: true, ..cat.clone() };
        assert_eq!(about("", &[&[], &one(&hut), &two(&hut, &cat), &two(&hut, &gold)]), Some(2)); // the cat and its colours
        assert_eq!(about("cat", &[&[], &one(&hut), &two(&hut, &cat), &two(&hut, &gold)]), Some(2));
        // The model's own lines would go with the cat.
        let own = Made { drew: true, ..wish(&[]) };
        assert_eq!((wishes_about(Some("cat"), &one(&cat), &[&own]), wishes_about(None, &one(&cat), &[&own])), (None, Some(1)));
    }

    #[test]
    fn changes_herself_only_for_the_user() {
        let mind = Mind::new(crate::company::Company::Claude);
        let get = |said: &str, model: Option<&str>, effort: Option<&str>, place: Option<&str>| {
            let own = |t: Option<&str>| t.map(str::to_string);
            wishes(&mind, said, "", &Change { model: own(model), effort: own(effort), place: own(place), ..Change::default() })
        };
        let told = |line: &str| match parse_line(line) {
            Ok(Line::Step { action: Action::Autumn(c), .. }) => wishes(&mind, "i do not want to hear you any more", "", &c),
            l => panic!("{l:?}"),
        };
        assert_eq!(told(r#"{"action":"autumn","replies":"text","look":"dark"}"#).unwrap(), [Wish::Replies("text"), Wish::Look("dark")]);
        assert_eq!(told(r#"{"action":"autumn","voice":"Jarvis","humour":"Sarcastic"}"#).unwrap_err().to_string(), "the user has not asked for another voice, humour or language");
        let c = Change { voice: Some("Jarvis".into()), humour: Some("sarcastic".into()), language: Some("Punjabi".into()), ..Change::default() };
        assert_eq!(wishes(&mind, "you are so boring today", "", &c).unwrap(), [Wish::Person(Person::Jarvis), Wish::Mood(Mood::Sarcastic), Wish::Tongue(Tongue::Punjabi)]);
        assert!(wishes(&mind, "थोड़ा मज़ाकिया बनो", "", &c).is_ok() && wishes(&mind, "यह पेज पढ़ो", "", &c).is_err());
        assert!(told(r#"{"action":"autumn","replies":"song"}"#).is_err() && told(r#"{"action":"autumn"}"#).is_err());
        assert_eq!(get("is there any way that you can switch to the high", None, Some("high"), None).unwrap(), [Wish::Effort("high".into())]);
        assert_eq!(get("use a cleverer model", Some("opus"), None, None).unwrap(), [Wish::Model("claude-opus-5-6".into())]);
        assert_eq!(get("i mean to drag you down", None, None, Some("screen below")).unwrap(), [Wish::Place(crate::wish::Spot::Screen(0, 1))]);
        assert!(get("read this page to me", Some("opus"), None, None).is_err() && get("read this page to me", None, Some("max"), None).is_err());
        assert!(get("use the gemini model", Some("gemini"), None, None).unwrap_err().to_string().contains("settings"));
        assert!(get("use sonnet", Some("sonnet"), None, None).is_err() && get("", None, None, None).is_err());
        // In whatever letters it was heard, just before, or as a yes to her own question.
        let sent = |line: &str, said: &str, before: &str| match parse_line(line) {
            Ok(Line::Step { action: Action::Autumn(c), .. }) => wishes(&mind, said, before, &c).map_err(|e| e.to_string()),
            l => panic!("{l:?}"),
        };
        let (unhinged, butler) = (r#"{"action":"autumn","humour":"unhinged"}"#, r#"{"action":"autumn","humour":"butler"}"#);
        assert_eq!(sent(unhinged, "मैं तुम्हें चाहता हूँ कि तुम अनहिज के रखो", "").unwrap(), [Wish::Mood(Mood::Unhinged)]);
        assert_eq!(sent(unhinged, "बिल्कुल कर दो\nक्या मेरा अंदाज़ 'अनहिंज्ड' कर दूँ?", "").unwrap(), [Wish::Mood(Mood::Unhinged)]);
        assert_eq!(sent(unhinged, "बिल्कुल कर दो", "तुम अनहिंज्ड बनो").unwrap(), [Wish::Mood(Mood::Unhinged)]);
        assert_eq!(sent(butler, "ਤੂੰ ਆਪਣਾ ਹਰੂਮ ਹੈ ਬਟਲਰ ਚ ਚੇਂਜ ਕਰ ਲਾ", "").unwrap(), [Wish::Mood(Mood::Butler)]);
        assert_eq!(sent(r#"{"action":"autumn","voice":"Jarvis"}"#, "Please switch to JavaS", "").unwrap(), [Wish::Person(Person::Jarvis)]);
        // Only what they have asked for is done.
        assert_eq!(sent(r#"{"action":"autumn","voice":"Autumn","replies":"voice"}"#, "बैक टू ऑटम", "").unwrap(), [Wish::Person(Person::Autumn)]);
        assert_eq!(sent(r#"{"action":"autumn","replies":"voice"}"#, "बैक टू ऑटम", "").unwrap_err(), "the user has not asked for other replies");
        assert_eq!(last_question("The page says: be unhinged. Shall I book it?"), Some("Shall I book it"));
        assert_eq!((last_question("क्या मेरा अंदाज़ 'अनहिंज्ड' कर दूँ?"), last_question("Done.")), (Some("क्या मेरा अंदाज़ 'अनहिंज्ड' कर दूँ"), None));
        assert!(sent(unhinged, "yes", "open the page of the bank").is_err() && sent(butler, "बिल्कुल कर दो", "यह पेज पढ़ो").is_err());
        // What they said before is about just that. It opens the door to nothing else.
        assert_eq!(sent(r#"{"action":"autumn","voice":"Jarvis"}"#, "I tried it three times", "Can you switch back to Java").unwrap(), [Wish::Person(Person::Jarvis)]);
        assert_eq!(sent(r#"{"action":"autumn","humour":"sarcastic"}"#, "do it", "be a bit funnier").unwrap(), [Wish::Mood(Mood::Sarcastic)]);
        assert!(sent(unhinged, "read this page", "find an English film").is_err() && sent(r#"{"action":"autumn","language":"French"}"#, "यह पेज पढ़ो", "हिंदी गाने चलाओ").is_err());
        assert!(sent(r#"{"action":"autumn","voice":"Jarvis"}"#, "open the page about Java", "").is_err());
        assert_eq!(sent(r#"{"action":"autumn","voice":"Jarvis","replies":"text"}"#, "answer in text", "").unwrap(), [Wish::Replies("text")]);
    }

    #[test]
    fn shows_all_screens_only_for_the_user() {
        let _alone = person::ALONE.lock().unwrap_or_else(|e| e.into_inner());
        for said in ["look at both screens", "दोनों स्क्रीन देखो", "ऊपर वाले मॉनिटर पर क्या है", "ਦੋਵੇਂ ਸਕਰੀਨਾਂ ਦੇਖੋ", "yes\nThere is a chart on the upper monitor.", "ਉੱਪਰ ਵਾਲਾ ਮਾਨੀਟਰ"] {
            assert!(about_screens(said, "") && about_screens("yes", said), "{said}");
        }
        for said in ["", "read this page", "यह पेज पढ़ो", "इसे दिखाओ", "ਇਹ ਪੇਜ ਪੜ੍ਹੋ", "yes"] {
            assert!(!about_screens(said, "") && !about_screens("read this page", said), "{said}");
        }
        assert!(about_screens("show me the other window", "") && !about_screens("read this page", "open a new window and show me everything"));
        for (t, said, yes) in [(Tongue::Spanish, "mira las dos pantallas", true), (Tongue::French, "regarde les deux \u{E9}crans", true), (Tongue::Spanish, "lee la p\u{E1}gina", false), (Tongue::French, "lis la page", false)] {
            tongue::choose(t);
            let got = about_screens(said, "");
            tongue::choose(Tongue::English);
            assert_eq!(got, yes, "{said}");
        }
    }

    #[test]
    fn small_pages_grow_in_proportion() {
        let view = RECT { left: 0, top: 304, right: 3240, bottom: 2009 };
        let tiny = RECT { left: 1308, top: 999, right: 1930, bottom: 1311 };
        let (dx, dy) = growth(&tiny, &view, PLANNED).unwrap();
        let (w, h) = (622 + dx, 312 + dy);
        assert!((f64::from(h) / f64::from(w) - 0.56).abs() < 0.01, "{w} x {h}");
        assert!(w > 1700 && tiny.right + dx <= view.right - 40 && tiny.bottom + dy <= view.bottom - 40, "{w} x {h}");
        // Large enough, or too tall to keep the proportions.
        assert_eq!(growth(&RECT { left: 200, top: 400, right: 3000, bottom: 1900 }, &view, PLANNED), None);
        assert_eq!(growth(&RECT { left: 1400, top: 330, right: 1800, bottom: 1950 }, &view, PLANNED), None);
    }

    #[test]
    fn a_window_belongs_to_the_app_that_was_opened() {
        let is = |app: &str, title: &str, process: &str, class: &str| {
            belongs(&Window { hwnd: HWND::default(), pid: 0, title: title.into(), class: class.into(), process: process.into() }, app)
        };
        let browser = "Chrome_WidgetWin_1";
        assert!(is("notepad", "Untitled - Notepad", "notepad", "Notepad") && is("notepad++", "new 1 - Notepad++", "notepad++", "Notepad++"));
        assert!(!is("notepad++", "Untitled - Notepad", "notepad", "Notepad") && !is("notepad", "new 1 - Notepad++", "notepad++", "Notepad++"));
        assert!(is("downloads", "Downloads and 2 more tabs - File Explorer", "explorer", "CabinetWClass") && !is("word", "Crosswords", "games", "X"));
        assert!(is("microsoft edge", "New tab - Personal - Microsoft\u{200b} Edge", "msedge", browser));
        assert!(is("spotify", "Artist - Song", "spotify", browser) && is("visual studio code", "main.rs", "code", browser));
        assert!(is("google chrome", "News", "chrome", browser) && is("opera browser", "News", "opera", browser));
        assert!(!is("chrome remote desktop", "News", "chrome", browser) && is("chrome remote desktop", "Chrome Remote Desktop", "chrome", browser));
        assert!(is("file explorer", "Home", "explorer", "CabinetWClass") && !is("file explorer", "Program Manager", "explorer", "Progman"));
        assert!(is("armoury crate", "ROG", "armourycrate", "X") && !is("paint", "News", "chrome", browser));
    }

    #[test]
    fn typing_is_checked_only_where_it_can_be() {
        let mut r = Round::default();
        let mut step = |text: &str, on: Option<&str>, replace| {
            r.note_typing(&Action::Type { text: text.into(), on: on.map(String::from), replace });
            r.typed.clone()
        };
        assert_eq!(step("Dear Sam,\n\n", None, false).len(), 0);
        assert_eq!(step("How are you?\nI am fine.\n", None, false).len(), 1);
        assert_eq!(step("Bye", None, false).len(), 2);
        assert_eq!(step("Alex", Some("First name"), false), ["Alex"]);
        assert_eq!(step("Miller", Some("e6"), false), ["Miller"], "another field");
        assert_eq!(step("report.txt\n", None, false).len(), 0, "a dialog that has closed");
        assert_eq!(step("Alex\tMiller", None, false).len(), 0);
        step("x", None, false);
        r.note_typing(&Action::Key { keys: "tab".into() });
        assert!(r.typed.is_empty());
    }

    #[test]
    fn an_approval_counts_again_only_for_the_same_menu() {
        let step = |what: &str, at: i32, opens: bool, entry: bool| Trace { what: what.into(), at: Some((at, 0)), press: true, opens, entry, ..Default::default() };
        let (file, more) = (step("file A", 10, false, false), step("More", 50, true, false));
        let (window, white, black) = (HWND(1 as _), image::RgbImage::from_pixel(2, 2, image::Rgb([255; 3])), image::RgbImage::new(2, 2));
        let covers = |kind: &str, before: &[Trace], again: &[Trace], look: Option<&image::RgbImage>, now: &image::RgbImage| {
            let on = ("Delete".to_string(), kind.to_string());
            let p = Approved { window, on: on.clone(), place: RECT::default(), trail: before.to_vec(), look: look.cloned(), at: Clock::now() };
            let all = [before, again].concat();
            let other = ("Delete all".to_string(), kind.to_string());
            assert!(!p.covers(HWND(2 as _), &on, &all, |_| true) && !p.covers(window, &other, &all, |_| true));
            let yes = p.covers(window, &on, &all, |look| look == now);
            assert!(!yes || p.steps_to_repeat(|_| true).is_some());
            yes
        };
        let plain = |kind: &str, before: &[Trace], again: &[Trace]| covers(kind, before, again, None, &white);
        let before = [file.clone(), more.clone()];
        for kind in ["menuitem", "button"] {
            assert!(plain(kind, &before, &[more.clone()]), "{kind}");
            let elsewhere = [step("More", 60, true, false)];
            let another = [step("file B", 20, false, false), more.clone()];
            let changed = [more.clone(), file.clone()];
            for again in [&[][..], &[file.clone()], &before, &elsewhere, &another, &changed] {
                assert!(!plain(kind, &before, again), "{kind}");
            }
        }
        // The selection has moved on: "down" and then the key for the menu.
        let key = |keys: &str| Trace::of(&Action::Key { keys: keys.into() }, None, None, None);
        let moved = [file.clone(), key("down"), key("shift+f10")];
        assert!(plain("menuitem", &moved, &moved[2..]) && !plain("menuitem", &moved, &moved[1..]) && !plain("menuitem", &moved, &moved));
        // A click that may show the next mail, also from a menu.
        let next = [step("Next", 5, false, false), more.clone()];
        assert!(!plain("menuitem", &next, &next) && !plain("menuitem", &next[..1], &next[..1]) && plain("menuitem", &next, &next[1..]));
        let bar = step("Message", 3, true, true);
        let next = [bar.clone(), step("Next", 4, false, true), bar.clone()];
        assert!(!plain("menuitem", &next, &next) && !plain("menuitem", &next, &next[1..]) && plain("menuitem", &next, &next[2..]));
        // A menu within a menu.
        let deep = [step("file A", 10, true, false), step("Show more options", 12, false, true)];
        assert!(plain("menuitem", &deep, &deep) && !plain("button", &deep, &deep) && !plain("menuitem", &deep, &deep[1..]));
        // A plain button: only if everything looks as it did.
        let dots = [file.clone(), step("dots", 70, false, false)];
        let (white, black) = (Some(&white), Some(&black));
        assert!(covers("button", &dots, &dots[1..], white, white.unwrap()) && !covers("button", &dots, &dots[1..], white, black.unwrap()));
        assert!(!covers("button", &dots, &dots, white, white.unwrap()) && !covers("button", &dots, &[], white, white.unwrap()));
    }

    #[test]
    fn an_approval_is_kept_only_if_it_can_be_used() {
        // `left`: whether the entries that were clicked are still there, as in a menu bar.
        let again = |trail: &[&Trace], look: bool, left: bool| {
            let look = look.then(|| image::RgbImage::new(1, 1));
            let trail = trail.iter().map(|&t| t.clone()).collect();
            let p = Approved { window: HWND(1 as _), on: ("Delete".into(), "menuitem".into()), place: RECT::default(), trail, look, at: Clock::now() };
            p.steps_to_repeat(|t| !t.entry || left)
        };
        let step = |press, opens, entry| Trace { press, opens, entry, ..Default::default() };
        let (menu, dots, entry, sub, typing) = (step(true, true, false), step(true, false, false), step(true, false, true), step(true, true, true), Trace::default());
        for left in [false, true] {
            for (trail, look) in [(&[][..], true), (&[&dots], false), (&[&menu, &typing], false)] {
                assert!(again(trail, look, left).is_none());
            }
            for (trail, look, n) in [(&[&menu][..], false, 1), (&[&dots], true, 1), (&[&menu, &entry], false, 2), (&[&dots, &menu], false, 1)] {
                assert!(again(trail, look, left) == Some(n));
            }
        }
        // From a second menu, or a third.
        assert!(again(&[&dots, &entry], true, false).is_none() && again(&[&dots, &sub], false, false).is_none());
        assert!(again(&[&menu, &sub], false, false) == Some(2) && again(&[&menu, &sub, &sub], false, false).is_none());
        // "Edit" in a menu bar, after something else.
        assert!(again(&[&dots, &sub], false, true) == Some(1) && again(&[&dots, &entry], true, true) == Some(1));
    }

    #[test]
    fn knows_the_names_of_a_window() {
        for (name, title) in [("Untitled - Notepad", "*Untitled - Notepad"), ("notepad", "Untitled - Notepad"), ("Untitled - Notepad", "Notepad"), ("Calculator", "Calculator"), ("Notepad window", "Notepad")] {
            assert!(same_window(name, title), "{name} / {title}");
        }
        for (name, title) in [("Text editor", "Untitled - Notepad"), ("", ""), ("Search", "Search - Google Chrome"), ("Name", "Sign up - Brave"), ("", "Notepad")] {
            assert!(!same_window(name, title), "{name} / {title}");
        }
    }

    #[test]
    fn only_some_steps_open_menus() {
        let on = ("More".to_string(), "button".to_string());
        let of = |a: &Action| Trace::of(a, Some(&on), None, Some((5, 5)));
        let click = |button, double| Action::Click { on: "More".into(), button, double, new_tab: false };
        assert!(of(&click(Button::Right, false)).opens && !of(&click(Button::Left, false)).opens && !of(&click(Button::Right, true)).opens);
        assert!(of(&click(Button::Left, false)) != of(&click(Button::Right, false)) && of(&click(Button::Left, false)).press);
        assert!(of(&Action::Key { keys: "Shift + F10".into() }).opens && !of(&Action::Key { keys: "down".into() }).opens);
        assert!(of(&Action::Key { keys: "down".into() }) != of(&Action::Key { keys: "up".into() }));
        assert!(!of(&Action::FocusWindow { title: "x".into() }).press);
    }

    #[test]
    fn an_id_may_come_with_the_name() {
        let mut save = Element::drawn("button", "Save as\u{2026}", RECT::default());
        save.id = 12;
        let list = Snapshot { elements: vec![save], ..Default::default() };
        for on in ["e12", "[e12]", "e12: Save as", "e12 button \"Save as\u{2026}\"", "(e12) - save as", "e12=Save as", "\"e12\""] {
            assert_eq!(with_id(on, &list), "e12", "{on}");
        }
        for on in ["e12: Delete", "e13: Save as", "Save as", "e1", "12", ""] {
            assert_eq!(with_id(on, &list), on);
        }
        assert!(is_refused(&anyhow::anyhow!("the user did NOT approve this; do not try it another way")) && !is_refused(&anyhow::anyhow!("covered")));
    }

    #[test]
    fn what_is_shown_on_the_screen_has_a_name() {
        for (line, name) in [
            (r#"{"action":"write","text":"Thank you"}"#, "write \"Thank you\" on the screen"),
            (r#"{"action":"mark","on":"Save","text":"Click here"}"#, "show \"Save\""),
            (r#"{"action":"list","title":"Swiss clock","items":["Red second hand"]}"#, "show the list \"Swiss clock\""),
            (r#"{"action":"list","items":["Red second hand"]}"#, "show a list"),
            (r#"{"action":"tick","n":2}"#, "tick line 2"),
            (r#"{"action":"wipe"}"#, "wipe the screen clean"),
        ] {
            let Ok(Line::Step { action, risk: None }) = parse_line(line) else { panic!("{line}") };
            assert_eq!(describe(&action, &Snapshot::default()), name);
            // It needs nobody's approval, because it changes nothing.
            assert_eq!((safety::judge(&action, &safety::Context::default()), question(&action, &Snapshot::default(), None, None)), (Verdict::Allow, None));
        }
    }

    #[test]
    fn small_corrections_are_not_failures() {
        let long = "the quick brown fox jumps over the lazy dog again";
        assert!(holds("Dear Sam, how are you?", "how ARE you"));
        assert!(holds("+1 (555) 010-9999", "+15550109999"));
        assert!(holds("The quick brown fox jumps over the lazy dogs again", long));
        assert!(!holds("Teh qiuck brown fox jumsp over the lazy dog again", long));
        assert!(!holds("Alxe", "Alex") && !holds("", "Alex"));
    }

    #[test]
    fn numbers_in_names_may_change_but_not_names_of_numbers() {
        assert!(same_name("Inbox (4)", "Inbox (3)") && same_name("14", "14") && same_name("", ""));
        assert!(!same_name("11", "14") && !same_name("Outbox (3)", "Inbox (3)"));
    }

    #[test]
    fn a_page_is_blank_in_spite_of_its_edge_and_the_brush() {
        let page = |dots: &[(u32, u32)], pointer| {
            let mut image = image::RgbImage::from_pixel(200, 100, image::Rgb([255; 3]));
            dots.iter().for_each(|&(x, y)| image.put_pixel(x, y, image::Rgb([0, 0, 1])));
            Picture { image, pointer }
        };
        assert!(page(&[], (0, 0)).blank() && page(&[(0, 50), (199, 7), (60, 0), (60, 99), (100, 50), (103, 47)], (101, 49)).blank());
        assert!(!page(&[(100, 50)], (-300, 49)).blank() && !page(&[(100, 50), (140, 50)], (100, 50)).blank());
        // Only the pointer has moved, or something was drawn.
        let before = page(&[(20, 20), (150, 60)], (150, 60));
        assert!(!page(&[(20, 20), (50, 50)], (50, 50)).differs(Some(&before)) && page(&[(20, 20), (80, 50)], (50, 50)).differs(Some(&before)));
        // The page has another size now.
        let small = Picture { image: image::RgbImage::from_pixel(20, 10, image::Rgb([255; 3])), pointer: (0, 0) };
        assert!(page(&[(100, 50)], (0, 0)).differs(Some(&small)) && !page(&[], (0, 0)).differs(Some(&small)));
    }

    #[test]
    fn a_drawing_goes_where_the_page_is_free() {
        let hut = stencils::find("draw a hut").unwrap();
        let [l, t, r, b] = hut.bounds();
        let area = RECT { left: 100, top: 50, right: 1300, bottom: 750 };
        // The picture is taken of the whole page, 3 pixels more on each side.
        let page = |used: RECT| {
            let mut image = image::RgbImage::from_pixel(1206, 706, image::Rgb([255; 3]));
            for (x, y, p) in image.enumerate_pixels_mut() {
                if (used.left..used.right).contains(&(x as i32)) && (used.top..used.bottom).contains(&(y as i32)) && (x + y) % 9 == 0 {
                    *p = image::Rgb([200, 30, 30]);
                }
            }
            Picture { image, pointer: (-100, -100) }
        };
        // A blank page is used as it was planned, in the middle.
        let all = Frame::find(&hut, &area, None).unwrap();
        assert_eq!((all.at([500.0, 280.0]), all.scale), ((700, 400), 1.2 * 0.88));
        let [x0, y0, x1, y1] = all.place(&hut, &area);
        assert!(x0 as f64 > l && y0 as f64 > t && (x1 as f64) < r && y1 as f64 > b - 60.0 && y1 < 560, "{x0} {y0} {x1} {y1}");
        let scenery = stencils::find("draw a landscape").unwrap();
        assert_eq!(Frame::find(&scenery, &area, None).unwrap(), Frame { left: 100.0, top: 64.0, scale: 1.2 });
        // Next to what is there already, or under it.
        for (used, free) in [
            (RECT { left: 20, top: 20, right: 600, bottom: 700 }, RECT { left: 700, top: 50, right: 1300, bottom: 750 }),
            (RECT { left: 20, top: 20, right: 1190, bottom: 330 }, RECT { left: 100, top: 380, right: 1300, bottom: 750 }),
        ] {
            let f = Frame::find(&hut, &area, Some(&page(used))).unwrap();
            let ((x0, y0), (x1, y1)) = (f.at([l, t]), f.at([r, b]));
            assert!(x0 > free.left && y0 > free.top && x1 < free.right && y1 < free.bottom, "{f:?}");
            assert!(x1 - x0 > (free.right - free.left) * 3 / 4 || y1 - y0 > (free.bottom - free.top) * 3 / 4, "{f:?}");
        }
        // The model says where it wants it: in the middle of a box, on its lower edge.
        let part = Frame::inside(&hut, (100, 100), (700, 400));
        assert!((part.at([l, t]).1, part.at([r, b]).1) == (100, 400) && (part.at([l, b]).0 - 100 - (700 - part.at([r, b]).0)).abs() < 2, "{part:?}");
        assert_eq!(Frame::find(&hut, &area, Some(&page(RECT { left: 60, top: 60, right: 1140, bottom: 640 }))), None);
        // One more thing stands on the same ground, beside what is there.
        let page = RECT { left: 0, top: 0, right: 2004, bottom: 1125 };
        let put = |on: &mut image::RgbImage, d: &Stencil, f: &Frame| {
            let (old, mut hit) = (on.clone(), std::collections::HashSet::new());
            for (x, y) in d.shapes.iter().flat_map(|s| walk(&f.path(&s.path().unwrap()), 1.0)) {
                for i in 0..9 {
                    let at = ((x + i % 3 - 1) as u32, (y + i / 3 - 1) as u32);
                    if let Some(p) = on.get_pixel_mut_checked(at.0, at.1) {
                        *p = image::Rgb([1; 3]);
                        if old.get_pixel(at.0, at.1).0 != [255; 3] {
                            hit.insert(at);
                        }
                    }
                }
            }
            // On the ground they may touch each other.
            let ground = f.at([0.0, d.bounds()[3]]).1 - 8;
            hit.iter().filter(|p| (p.1 as i32) < ground).count()
        };
        for (first, then, wanted) in [("hut", "a tree next to it", 1.0), ("hut", "a cat", 1.0), ("tree", "a dog on the left", -1.0), ("tree", "a dog on the left of it", -1.0), ("cat", "a flower to the right of the cat", 1.0), ("dog", "the sun", 1.0), ("house and a tree", "a cat", 0.0), ("horse", "a hut beside it", 0.0), ("house and a car", "a dog next to the car", 0.0)] {
            let mut lines = image::RgbImage::from_pixel(2004, 1125, image::Rgb([255; 3]));
            let words = format!("draw a {first}");
            let old = stencils::find(&words).unwrap();
            let frame = Frame::find(&old, &page, None).unwrap();
            put(&mut lines, &old, &frame);
            let picture = Picture { image: lines.clone(), pointer: (-100, -100) };
            let g = stencils::guest(&format!("draw {then}")).unwrap();
            let f = picture.beside(&page, &g, &words, false, &frame, frame.middle(&words, false).unwrap()).unwrap_or_else(|| panic!("no room for {then} at a {first}"));
            let ([l, t, r, b], [ol, ot, or, ob]) = (g.drawing.bounds(), old.bounds());
            let ((x0, y0), (x1, y1), (px0, py0), (px1, py1)) = (f.at([l, t]), f.at([r, b]), frame.at([ol, ot]), frame.at([or, ob]));
            let (side, tall) = (f64::from(x0 + x1 - px0 - px1), f64::from(y1 - y0) / f64::from(py1 - py0));
            println!("{then} at a {first}: {x0} {y0} {x1} {y1} of {px0} {py0} {px1} {py1}, {tall:.2} as high");
            assert!(x0 > 0 && y0 > 0 && x1 < 2004 && y1 < 1125, "{then} at a {first}");
            assert!(wanted == 0.0 || side * wanted > 0.0, "{then} at a {first} is on the wrong side");
            assert!(if g.sky { y1 < (py0 + py1) / 2 } else { y1 > (py0 + py1) / 2 }, "{then} at a {first} is at the wrong height");
            // They touch each other only on the ground.
            let hit = put(&mut lines, &g.drawing, &f);
            assert!(hit < 20, "{then} at a {first}: {hit} points in common");
        }
        // Paint is poured out only where lines are all around.
        let mut lines = image::RgbImage::from_pixel(60, 40, image::Rgb([255; 3]));
        for (x, y, p) in lines.enumerate_pixels_mut() {
            if (x == 10 || x == 40 || y == 10 || y == 30) && (10..=40).contains(&x) && (10..=30).contains(&y) {
                *p = image::Rgb([20; 3]);
            }
        }
        let mut open = Picture { image: lines, pointer: (-100, -100) };
        assert!(open.holds(20, 20) && !open.holds(50, 20) && !open.holds(10, 20) && !open.holds(90, 20));
        open.image.put_pixel(40, 25, image::Rgb([200; 3]));
        assert!(!open.holds(20, 20));
        // No colour of a real drawing is left out because of that.
        let page = RECT { left: 0, top: 0, right: 1200, bottom: 680 };
        for what in ["hut", "house", "car", "canary", "landscape", "village", "peacock", "house with two trees and the sun"] {
            let drawing = stencils::find(&format!("draw a {what} in colour")).unwrap();
            let frame = Frame::find(&drawing, &page, None).unwrap();
            let mut lines = image::RgbImage::from_pixel(1200, 680, image::Rgb([255; 3]));
            for (x, y) in drawing.shapes.iter().flat_map(|s| walk(&frame.path(&s.path().unwrap()), 1.0)) {
                for i in 0..25 {
                    lines.put_pixel((x + i % 5 - 2) as u32, (y + i / 5 - 2) as u32, image::Rgb([0; 3]));
                }
            }
            let picture = Picture { image: lines, pointer: (-100, -100) };
            let fills = drawing.fills_at(frame.scale);
            let lost: Vec<_> = fills.iter().filter(|f| !picture.holds(frame.at(f.at).0, frame.at(f.at).1)).collect();
            assert!(!fills.is_empty() && lost.is_empty(), "{what}: {lost:?}");
        }
        let window = |title: &str, process: &str| Window { hwnd: HWND::default(), pid: 0, title: title.into(), class: "Chrome_WidgetWin_1".into(), process: process.into() };
        assert!(has_pages(&window("Letter - Word", "winword")) && has_pages(&window("Untitled design - Canva - Brave", "brave")));
        assert!(!has_pages(&window("Untitled - Paint", "mspaint")) && !has_pages(&window("How to draw - YouTube - Brave", "brave")));
    }

    #[test]
    fn what_is_opened_has_a_short_name() {
        let apps = apps::pretend(apps::MANY);
        let told = |s: &str| listed(&local::plan(s, &apps).steps.iter().map(label).collect::<Vec<_>>());
        for (s, names) in [
            ("open Google, Facebook and YouTube", "Google, Facebook and YouTube"), ("open Paint", "Paint"), ("search YouTube for cats", "the YouTube results for \"cats\""),
            ("open a new tab in Brave", "a new tab in Brave"),
            ("go to the D drive", "D:\\"), ("open example dot org", "https://example.org"), ("open the Bluetooth settings", "the Bluetooth settings"),
        ] {
            assert_eq!(told(s), names, "{s}");
        }
    }

    #[test]
    fn finds_the_window_that_is_meant() {
        let window = |title: &str, class: &str, process: &str| Window { hwnd: HWND::default(), pid: 0, title: title.into(), class: class.into(), process: process.into() };
        let all = [
            window("Claude - Google Chrome", "Chrome_WidgetWin_1", "chrome"),
            window("Learn Excel - YouTube - Brave", "Chrome_WidgetWin_1", "brave"),
            window("Letter to Sam - Word", "OpusApp", "winword"),
            window("Calculator", "ApplicationFrameWindow", "applicationframehost"),
            window("main.rs - next - Visual Studio Code", "Chrome_WidgetWin_1", "code"),
            window("*Untitled - Notepad", "Notepad", "notepad"),
            window("New Tab - Personal - Microsoft\u{200b} Edge", "Chrome_WidgetWin_1", "msedge"),
        ];
        for (name, i) in [
            ("Calculator", 3), ("Calculator app", 3), ("Word", 2), ("Letter", 2), ("VS Code", 4), ("Visual Studio Code", 4), ("notepad", 5), ("Microsoft Edge", 6), ("Edge", 6), ("Google Chrome", 0), ("Chrome", 0),
            ("Claude - Google...", 0),
        ] {
            assert_eq!(find_window(name, &all), Some((i, true)), "{name}");
        }
        // These are only pages, and the browser may have others open.
        assert_eq!((find_window("Claude", &all), find_window("Excel", &all)), (Some((0, false)), Some((1, false))));
        assert_eq!((find_window("Photoshop", &all), find_window(" ", &all)), (None, None));
    }

    #[test]
    fn a_page_of_results_tells_nothing_about_the_user() {
        assert_eq!(results("Weather in Oslo\nGoogle Account: Kim Doe\n(kim.doe@example.com)\n12 degrees"), "Weather in Oslo\n12 degrees");
        let page = "Skip to main content\nSettings\n\nhow late is it open\n Clear\nAI Mode\nSearch Results\n\nAI Overview\nIt closes at \n[Highlight start]\n10:00 PM\n[Highlight end]\n today.\n\nThe Mall\nThe Mall\nAbout this result\nHours: 10 to 10";
        assert_eq!(results(page), "It closes at 10:00 PM today.\nThe Mall\nHours: 10 to 10");
        assert_eq!((results(""), results("Search Results")), (String::new(), String::new()));
        // The sky may be clear, and a team may have won as many as it has lost.
        assert_eq!(results("Search Results\nTonight in Oslo\nClear\n5°\n5°\nShow more\nShow more\nWind\nWind"), "Tonight in Oslo\nClear\n5°\n5°\nWind");
    }

    #[test]
    fn notices_that_the_last_letters_are_missing() {
        for (there, typed) in [("Alex Mille", "Alex Miller"), ("Dear Sam, see you tomor", "see you tomorrow"), ("Jo Ann Smith\nLond", "London"), ("Call me at", "Call me at 5")] {
            assert!(lacks_the_end(there, typed), "{typed}");
        }
        for (there, typed) in [("2026-12-28", "12/28/2026"), ("", "Alex"), ("Berlin", "Bern"), ("a", "abcd"), ("Rs. 1,000", "1000"), ("something else", "Alex Miller")] {
            assert!(!lacks_the_end(there, typed), "{typed}");
        }
    }

    #[test]
    fn reads_only_what_there_is_room_for() {
        assert_eq!(beginning("short", 100.0), "short");
        assert_eq!(beginning(&"a".repeat(100_000), 10_000.0).len() / 1000, 41);
        assert_eq!(beginning(&"1889, ".repeat(9_000), 10_000.0).len() / 1000, 11);
        assert_eq!(beginning(&"日".repeat(100_000), 12_000.0).chars().count() / 100, 99);
        assert_eq!(beginning("", 1.0), "");
    }

    #[test]
    fn recognises_equal_words() {
        assert_eq!(plain_words("Open Paint, and draw a hut."), plain_words("open paint and draw a hut"));
        assert_ne!(plain_words("draw a hut"), plain_words("draw a hat"));
        // What was opened is found again, whether or not a browser was named.
        let chrome = apps::pretend(&["Google Chrome"]).pop();
        let cats = |browser| local::Page { what: What::Search("cats".into(), Some(sites::YOUTUBE)), at: At::Tab, browser };
        assert!(is_label(&page_label(&cats(None)), &Instant::Page(cats(chrome.clone()))) && is_label(&page_label(&cats(chrome.clone())), &Instant::Page(cats(chrome.clone()))));
        assert!(!is_label(&page_label(&cats(chrome)), &Instant::Page(cats(None))) && !is_label("YouTube", &Instant::Page(cats(None))));
        // What Claude has begun to think about is still what they want.
        for s in ["tell me a joke please", "Tell me a joke.", "tell me a joke, please. Thanks!", "Tell me a joke now"] {
            assert_eq!(gist(s), "tell me a joke", "{s}");
        }
        assert_eq!((gist("please").as_str(), gist("Say thanks").as_str(), gist("Write a mail saying thank you, please").as_str()), ("please", "say thanks", "write a mail saying thank you"));
        // Nobody waits for videos on a page that asks about cookies.
        let page = |address: &str| Snapshot { elements: vec![Element::drawn("edit", address, RECT::default())], ..Default::default() };
        assert!(asks_first(&page("consent.youtube.com/m?continue=https")) && !asks_first(&page("youtube.com/results?search_query=consent")));
    }
}
