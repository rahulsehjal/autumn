//! What Autumn writes and draws on the screen itself, above all windows. How that
//! looks is in `note`; here is what needs Windows. Every note has a small window
//! of its own, which lets all clicks through. One thread writes them, one after
//! the other, takes them away again, and sleeps while there is nothing to show.
use crate::layer::{self, Bell, Layer};
use crate::paint::{Area, Painter};
use crate::theme::Tone;
use crate::{hand, input, win};
use anyhow::{Context, Result};
use note::{BUTTON, Ground, Note, Screen};
use serde::Deserialize;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{LazyLock, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

pub mod note;

/// Where something is written.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum At {
    Center,
    Top,
    Bottom,
    Left,
    Right,
    Corner { right: bool, low: bool },
    /// Next to this part of the screen, without covering it.
    Beside(RECT),
}

/// How a place on the screen is shown.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Deserialize)]
#[serde(from = "String")]
pub enum How {
    #[default]
    Circle,
    Arrow,
    Underline,
}

impl From<String> for How {
    /// Every other way of showing something is a circle, too.
    fn from(name: String) -> Self {
        let name = name.to_lowercase();
        let has = |all: &[&str]| all.iter().any(|w| name.contains(w));
        if has(&["arrow", "point"]) { Self::Arrow } else if has(&["line", "highlight"]) { Self::Underline } else { Self::Circle }
    }
}

/// The part of the screen that has this name. None if it is something else.
pub fn side(name: &str) -> Option<At> {
    let name = name.trim().to_lowercase().replace(['_', '-'], " ");
    let (mut across, mut down) = (None, None);
    for word in name.split_whitespace() {
        match word {
            "left" => across = Some(false),
            "right" => across = Some(true),
            "top" | "upper" => down = Some(false),
            "bottom" | "lower" => down = Some(true),
            "center" | "centre" | "middle" | "screen" | "the" | "of" | "corner" | "side" => {}
            _ => return None,
        }
    }
    Some(match (across, down) {
        (None, None) => At::Center,
        (None, Some(low)) => if low { At::Bottom } else { At::Top },
        (Some(right), None) => if right { At::Right } else { At::Left },
        (Some(right), Some(low)) => At::Corner { right, low },
    })
}

/// So long a list stays when all of it is ticked.
const DONE: f32 = 8.0;
const FADE: f32 = 0.2;
/// Most things on the screen at one time.
const MOST: usize = 8;
/// The mouse rests on a note after this time, and has left it after that.
const REST: f32 = 0.3;
const LEAVE: f32 = 0.35;
/// Seconds between two pictures. Screens that are quicker gain nothing.
const FRAME: f32 = 0.012;
/// So long after something was marked it is looked at for the first time, and then
/// as often as this while the user does something. It has gone when something else
/// was there so many times in a row.
const CALM: f32 = 1.0;
const AGAIN: f32 = 0.15;
const TIMES: u32 = 3;
/// How often the mouse is looked at while nothing moves. A click on what is
/// marked is over soon.
const LOOK: u32 = 90;
const LOOK_CLICK: u32 = 40;

// ---- What there is to show ----

#[derive(Clone, PartialEq, Debug)]
enum What {
    Words { text: String, at: At, large: bool },
    Mark { place: RECT, text: String, how: How },
    /// Its lines, and which are ticked. The first `old` ones have been there
    /// before.
    List { title: String, items: Vec<(String, bool)>, old: usize },
}

/// This is all there is, and the thread only follows it. So everybody else sees
/// at once what will be on the screen.
struct Wish {
    /// There is somebody to show it.
    ready: bool,
    all: Vec<(u64, What)>,
    /// How many there have ever been.
    count: u64,
    tone: Tone,
}

impl Wish {
    const fn new() -> Self {
        Self { ready: false, all: Vec::new(), count: 0, tone: Tone::Dark }
    }

    fn put(&mut self, mut what: What) {
        if let What::List { title, items, old } = &mut what && let Some((_, had)) = self.list().filter(|(t, _)| t == title) {
            // It only gets longer, or a part of it is new.
            *old = items.iter().zip(&had).take_while(|(a, b)| a.0 == b.0).count();
            for (new, was) in items.iter_mut().zip(&had).take(*old) {
                new.1 |= was.1;
            }
        }
        self.all.retain(|(_, was)| match (was, &what) {
            (What::Words { at: a, .. }, What::Words { at: b, .. }) => a != b,
            (What::Mark { place: a, .. }, What::Mark { place: b, .. }) => a != b,
            (What::List { .. }, What::List { .. }) => false,
            _ => true,
        });
        if self.all.len() >= MOST {
            self.all.remove(0);
        }
        self.count += 1;
        self.all.push((self.count, what));
    }

    fn list(&self) -> Option<(String, Vec<(String, bool)>)> {
        self.all.iter().find_map(|(_, w)| if let What::List { title, items, .. } = w { Some((title.clone(), items.clone())) } else { None })
    }

    /// Only a list goes on into the next request, because that may be about it.
    fn fresh(&mut self) {
        self.all.retain(|(_, w)| matches!(w, What::List { items, .. } if items.iter().any(|i| !i.1)));
    }

    fn keep(&mut self, items: Vec<(String, bool)>) {
        let Some((title, had)) = self.list() else { return };
        self.all.retain(|(_, w)| !matches!(w, What::List { .. }));
        if items.is_empty() {
            return;
        }
        // If a line has gone, none of the others is new.
        let same = items.iter().zip(&had).take_while(|(a, b)| a.0 == b.0).count();
        let old = if items.len() < had.len() { items.len() } else { same };
        self.count += 1;
        self.all.push((self.count, What::List { title, items, old }));
    }

    fn tick(&mut self, n: usize) {
        for (_, w) in &mut self.all {
            if let What::List { items, .. } = w && let Some(i) = n.checked_sub(1).and_then(|n| items.get_mut(n)) {
                i.1 = true;
            }
        }
    }

    fn told(&self) -> String {
        let one = |w: &What| match w {
            What::Words { text, .. } => format!("the words {text:?}"),
            What::Mark { text, .. } if text.is_empty() => "a mark around a control".into(),
            What::Mark { text, .. } => format!("a mark around a control: {text:?}"),
            What::List { title, items, .. } => {
                let lines = items.iter().enumerate().map(|(i, (t, done))| format!("{}. {t}{}", i + 1, if *done { " (ticked)" } else { "" }));
                format!("the list {title:?}: {}", lines.collect::<Vec<_>>().join("; "))
            }
        };
        self.all.iter().map(|(_, w)| one(w)).collect::<Vec<_>>().join("\n")
    }
}

static WISH: Mutex<Wish> = Mutex::new(Wish::new());
static BELL: LazyLock<Bell> = LazyLock::new(Bell::new);

fn wish() -> MutexGuard<'static, Wish> {
    WISH.lock().unwrap_or_else(|e| e.into_inner())
}

fn tell(f: impl FnOnce(&mut Wish)) {
    let mut w = wish();
    if w.ready {
        f(&mut w);
        drop(w);
        BELL.ring();
    }
}

/// Make everything ready. Without this, nothing is shown.
pub fn start() {
    std::thread::spawn(|| loop {
        let _ = run();
        // Whatever went wrong may be all right again later.
        let mut w = wish();
        (w.ready, w.all) = (false, Vec::new());
        drop(w);
        hand::pen(None);
        std::thread::sleep(Duration::from_secs(5));
    });
}

/// Whether something would be seen if it was shown now.
pub fn ready() -> bool {
    wish().ready
}

/// Short words in large letters, in the middle of the screen in use.
pub fn answer(text: &str) {
    write(text, At::Center, true);
}

pub fn write(text: &str, at: At, large: bool) {
    if !text.trim().is_empty() {
        tell(|w| w.put(What::Words { text: text.into(), at, large }));
    }
}

/// Show the user this part of the screen, and say what it is.
pub fn mark(place: RECT, text: &str, how: How) {
    tell(|w| w.put(What::Mark { place, text: text.trim().into(), how }));
}

/// There is only one. With the title of the one that is there, it goes on: what
/// was ticked stays ticked.
pub fn list(title: &str, items: &[String]) {
    if !items.is_empty() {
        let items = items.iter().map(|i| (i.trim().to_string(), false)).collect();
        tell(|w| w.put(What::List { title: title.trim().into(), items, old: 0 }));
    }
}

/// The line with this number, from 1, is done.
pub fn tick(n: usize) {
    tell(|w| w.tick(n));
}

/// How many lines the list has. 0 if there is none.
pub fn rows() -> usize {
    wish().list().map_or(0, |l| l.1.len())
}

/// The lines of the list, and which of them are done. None without a list.
pub fn lines() -> Vec<(String, bool)> {
    wish().list().map_or_else(Vec::new, |l| l.1)
}

/// The same list with these lines. Without any, it goes.
pub fn keep(lines: Vec<(String, bool)>) {
    tell(|w| w.keep(lines));
}

pub fn clear() {
    tell(|w| w.all.clear());
}

/// The user asks for something new: what was written about something else goes,
/// but not a list that is not done.
pub fn fresh() {
    tell(Wish::fresh);
}

pub fn showing() -> bool {
    !wish().all.is_empty()
}

/// What is on the screen, one thing in a line, for the AI. Empty if there is
/// nothing.
pub fn told() -> String {
    wish().told()
}

pub fn set_tone(tone: Tone) {
    let mut w = wish();
    if w.tone != tone {
        w.tone = tone;
        drop(w);
        BELL.ring();
    }
}

fn forget(id: u64) {
    wish().all.retain(|n| n.0 != id);
}

// ---- The screen below ----

fn middle(r: &RECT) -> (i32, i32) {
    ((r.left + r.right) / 2, (r.top + r.bottom) / 2)
}

fn has(a: &Area, p: (i32, i32), more: f32) -> bool {
    let (x, y) = (p.0 as f32, p.1 as f32);
    x >= a.0 - more && y >= a.1 - more && x < a.0 + a.2 + more && y < a.1 + a.3 + more
}

/// The screen that the user looks at.
fn in_use() -> HMONITOR {
    let front = win::foreground();
    let (x, y) = input::pointer();
    unsafe {
        if front.is_invalid() || win::ours(front) { MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST) } else { MonitorFromWindow(front, MONITOR_DEFAULTTONEAREST) }
    }
}

fn screen(m: HMONITOR) -> Screen {
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let _ = unsafe { GetMonitorInfoW(m, &mut info) };
    Screen { whole: note::area(&info.rcMonitor), work: note::area(&info.rcWork), scale: layer::scale_at(middle(&info.rcMonitor)), taken: Vec::new() }
}

/// What else of Autumn can be clicked, such as her capsule. `but`: not this one.
fn own_windows(but: HWND) -> Vec<Area> {
    let mut all = Vec::new();
    let mut next = unsafe { GetTopWindow(None) };
    while let Ok(h) = next {
        let style = unsafe { GetWindowLongPtrW(h, GWL_EXSTYLE) } as u32;
        if h != but && style & WS_EX_TRANSPARENT.0 == 0 && unsafe { IsWindowVisible(h) }.as_bool() && win::ours(h) {
            all.push(note::area(&win::rect(h)));
        }
        next = unsafe { GetWindow(h, GW_HWNDNEXT) };
    }
    all
}

/// The points of a part of the screen, only so many of them across and down.
/// Empty if Windows does not show them.
fn points(from: HDC, a: &Area, wide: i32, high: i32) -> Vec<u32> {
    let head = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: wide, biHeight: -high, biPlanes: 1, biBitCount: 32, ..Default::default() };
    let (mut points, mut seen) = (null_mut(), Vec::new());
    unsafe {
        let dc = CreateCompatibleDC(Some(from));
        if let Ok(bitmap) = CreateDIBSection(Some(dc), &BITMAPINFO { bmiHeader: head, ..Default::default() }, DIB_RGB_COLORS, &mut points, None, 0) {
            let old = SelectObject(dc, bitmap.into());
            // Single points, because an average would hide thin letters.
            SetStretchBltMode(dc, COLORONCOLOR);
            let done = StretchBlt(dc, 0, 0, wide, high, Some(from), a.0 as i32, a.1 as i32, a.2 as i32, a.3 as i32, SRCCOPY).as_bool();
            let _ = GdiFlush();
            if done && !points.is_null() {
                seen = std::slice::from_raw_parts(points.cast::<u32>(), (wide * high) as usize).to_vec();
            }
            SelectObject(dc, old);
            let _ = DeleteObject(bitmap.into());
        }
        let _ = DeleteDC(dc);
    }
    // All black is also what Windows gives when it does not want to show it.
    if seen.iter().all(|p| p & 0xFF_FF_FF == 0) { Vec::new() } else { seen }
}

fn on_screen<R>(look: impl FnOnce(HDC) -> R) -> R {
    unsafe {
        let all = GetDC(None);
        let seen = look(all);
        ReleaseDC(None, all);
        seen
    }
}

/// How bright the screen is. Nothing else of it is kept, and that only until the
/// note is made.
fn ground(from: HDC, s: &Screen, own: Tone) -> Ground {
    let step = (4.0 * s.scale).round().max(1.0);
    let (wide, high) = ((s.whole.2 / step) as i32, (s.whole.3 / step) as i32);
    match points(from, &s.whole, wide, high) {
        seen if seen.is_empty() => Ground::unknown(own),
        seen => Ground::new((s.whole.0, s.whole.1), step, wide as usize, &seen, own),
    }
}

/// A few points of what is marked, to know it again.
fn glance(from: HDC, a: &Area) -> Vec<u8> {
    let (wide, high) = ((a.2 / 3.0).clamp(1.0, 48.0) as i32, (a.3 / 3.0).clamp(1.0, 24.0) as i32);
    points(from, a, wide, high).iter().map(|p| (p >> 8 & 255) as u8).collect()
}

// ---- The thread ----

struct Page {
    id: u64,
    note: Note,
    window: Layer,
    screen: Screen,
    /// Seconds since it began, how much of it is seen, and how long it stays when
    /// it has been written.
    t: f32,
    seen: f32,
    left: f32,
    /// The window that something marked belongs to, where that was, and how far it
    /// has moved since.
    on: Option<(HWND, RECT)>,
    moved: (i32, i32),
    /// That window cannot be seen now.
    away: bool,
    /// What the marked thing looked like, and how often something else was there
    /// since. None before it has been looked at again. Its looks are empty if they
    /// change by themselves, as those of a film.
    looks: Vec<u8>,
    others: Option<u32>,
    /// All of a list is ticked.
    done: bool,
    /// Nobody wants it any more.
    over: bool,
    stale: bool,
}

impl Page {
    /// Where that is now.
    fn here(&self, a: Area) -> Area {
        (a.0 + self.moved.0 as f32, a.1 + self.moved.1 as f32, a.2, a.3)
    }

    fn writing(&self) -> bool {
        !self.over && self.t < self.note.written
    }

    /// Follow the window that it belongs to. False if that has changed too much.
    fn follow(&mut self) -> bool {
        let (Some((h, was)), Some(about)) = (self.on, self.note.about) else { return true };
        if !unsafe { IsWindow(Some(h)) }.as_bool() {
            return false;
        }
        if unsafe { IsIconic(h) }.as_bool() || !unsafe { IsWindowVisible(h) }.as_bool() {
            self.away = true;
            return true;
        }
        let now = win::rect(h);
        if (now.right - now.left, now.bottom - now.top) != (was.right - was.left, was.bottom - was.top) {
            return false; // everything in it is elsewhere now
        }
        self.moved = (now.left - was.left, now.top - was.top);
        let a = self.here(about);
        let top = win::at(((a.0 + a.2 / 2.0) as i32, (a.1 + a.3 / 2.0) as i32));
        // Its own menus may cover it, and so may Autumn.
        self.away = !top.is_invalid() && top != h && win::pid_of(top) != win::pid_of(h) && !win::ours(top);
        true
    }

    /// Whether what is marked is still there, or was scrolled away. This is looked
    /// at while the user does something.
    fn still_there(&mut self) -> bool {
        let Some(a) = self.note.about.filter(|_| !self.looks.is_empty() && !self.away) else { return true };
        let now = on_screen(|s| glance(s, &self.here(a)));
        match (self.others, note::changed(&self.looks, &now)) {
            (None, true) => self.looks.clear(),
            (Some(n), true) => self.others = Some(n + 1),
            (_, false) => self.others = Some(0),
        }
        self.others.is_none_or(|n| n < TIMES)
    }

    /// Show it as it is after another `step` seconds. True if that goes on.
    fn go(&mut self, step: f32, quick: f32, moved: bool) -> bool {
        self.t += step * quick;
        let to = if self.over || self.away { 0.0 } else { 1.0 };
        let before = self.seen;
        let by = step * quick / FADE;
        self.seen = if to < before { (before - by).max(to) } else { (before + by).min(to) };
        if self.seen == 0.0 {
            self.window.hide();
            return false;
        }
        let paints = self.stale || self.note.moves(self.t);
        if paints || moved || self.seen != before {
            // On a locked screen this fails. It is tried again, but not at once.
            self.stale = self.show(paints).is_err();
        }
        !self.stale && (paints || self.seen != to)
    }

    fn show(&mut self, paints: bool) -> Result<()> {
        if paints {
            let (points, stride) = self.window.wide_canvas(self.note.size.0, self.note.size.1)?;
            self.note.paint(points, stride, self.t);
        }
        let to = POINT { x: self.note.corner.0 + self.moved.0, y: self.note.corner.1 + self.moved.1 };
        self.window.show_from(to, self.seen)
    }
}

#[derive(Default)]
struct Stage {
    painter: Option<Painter>,
    pages: Vec<Page>,
    button: Option<Button>,
    /// The mouse is on this note, or was a moment ago, and for how long.
    rest: Option<(u64, f32, f32)>,
    wrote: bool,
    /// When the user last did something, and how long ago it is that what is marked
    /// was looked at.
    used: u32,
    looked: f32,
}

fn run() -> Result<()> {
    unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    let mut stage = Stage::default();
    wish().ready = true;
    let mut then = Instant::now();
    loop {
        layer::pump();
        let real = then.elapsed().as_secs_f32().min(1.0);
        if real < FRAME {
            BELL.next_frame();
            continue;
        }
        then = Instant::now();
        if stage.go(real)? {
            BELL.next_frame();
        } else if stage.pages.is_empty() {
            BELL.sleep(None);
            then = Instant::now();
        } else {
            BELL.sleep(Some(if stage.pages.iter().any(|p| p.note.about.is_some()) { LOOK_CLICK } else { LOOK }));
        }
    }
}

impl Stage {
    /// `real` seconds later. True if something moves, so that the next picture
    /// has to follow at once.
    fn go(&mut self, real: f32) -> Result<bool> {
        let step = real.min(0.05);
        let (wanted, tone) = {
            let w = wish();
            (w.all.clone(), w.tone)
        };
        for p in &mut self.pages {
            match wanted.iter().find(|w| w.0 == p.id) {
                None => p.over = true,
                Some((_, What::List { items, .. })) => {
                    items.iter().enumerate().filter(|i| i.1.1).for_each(|(i, _)| p.note.tick(i, p.t.max(p.note.written)));
                    p.done = items.iter().all(|i| i.1);
                }
                Some(_) => {}
            }
        }
        // There is only one pen, and it needs a free place.
        let next = wanted.iter().find(|w| self.pages.iter().all(|p| p.id != w.0));
        let quick = if next.is_some() { 2.5 } else { 1.0 };
        if let Some((id, what)) = next && !self.pages.iter().any(|p| p.over || p.writing()) {
            match self.make(*id, what, tone) {
                Ok(Some(page)) => self.pages.push(page),
                _ => forget(*id),
            }
        }
        let mouse = input::pointer();
        self.rests(mouse, real);
        self.notice_clicks(mouse);
        self.looked += real;
        let used = input::last_use();
        let look = self.looked > AGAIN && (used != self.used || self.pages.iter().any(|p| p.others != Some(0)));
        if look {
            (self.used, self.looked) = (used, 0.0);
        }
        let mut moves = false;
        for p in &mut self.pages {
            let was = p.moved;
            // Words stay until they have been read, and a list until it is done.
            let waits = if p.note.is_list() { !p.done || p.note.moves(p.t) } else { p.t < p.note.written };
            if !waits && self.rest.is_none_or(|r| r.0 != p.id) {
                p.left -= real;
            }
            if !p.over && (p.left < 0.0 || !p.follow() || look && p.t > p.note.written + CALM && !p.still_there()) {
                forget(p.id);
                p.over = true;
            }
            moves |= p.go(step, quick, p.moved != was) || p.moved != was;
        }
        self.pages.retain(|p| !(p.over && p.seen == 0.0));
        // On another screen, or if things are larger now, a list is written again.
        self.pages.retain(|p| !p.note.is_list() || p.over || p.writing() || p.screen == screen(unsafe { MonitorFromRect(&whole(&p.note.area), MONITOR_DEFAULTTONEAREST) }));
        let pen = self.pages.iter().filter(|p| !p.over && !p.away).find_map(|p| p.note.pen(p.t).map(|s| (s.0 as i32 + p.moved.0, s.1 as i32 + p.moved.1)));
        if pen.is_some() || self.wrote {
            hand::pen(pen);
        }
        self.wrote = pen.is_some();
        moves |= self.show_button(mouse, step, tone)?;
        // Something waits for the pen, or for its place.
        let waits = wish().all.iter().any(|w| self.pages.iter().all(|p| p.id != w.0));
        Ok(moves || waits)
    }

    fn make(&mut self, id: u64, what: &What, tone: Tone) -> Result<Option<Page>> {
        let monitor = match what {
            What::Mark { place, .. } | What::Words { at: At::Beside(place), .. } => unsafe { MonitorFromRect(place, MONITOR_DEFAULTTONEAREST) },
            _ => in_use(),
        };
        let mut s = screen(monitor);
        s.taken = own_windows(self.button.as_ref().map_or(HWND::default(), |b| b.handle));
        s.taken.extend(self.pages.iter().map(|p| p.here(p.note.area)));
        // What was there before must be gone from the screen, not only for us.
        let _ = unsafe { DwmFlush() };
        let ground = on_screen(|d| ground(d, &s, tone));
        if self.painter.is_none() {
            self.painter = Some(Painter::new()?);
        }
        let p = self.painter.as_ref().context("no painter")?;
        let (note, left) = match what {
            What::Words { text, at, large } => {
                let Some(mut n) = note::words(p, text, *at, *large, &s, &ground)? else { return Ok(None) };
                // Next to something they belong to it, as a mark does.
                n.about = if let At::Beside(r) = at { Some(note::area(r)) } else { None };
                let read = n.read;
                (n, read)
            }
            What::Mark { place, text, how } => (note::mark(p, note::area(place), text, *how, &s, &ground)?, f32::MAX),
            What::List { title, items, old } => {
                let front = win::foreground();
                let front = (!front.is_invalid() && !win::ours(front)).then(|| note::area(&win::rect(front)));
                (note::list(p, title, items, *old, tone, front, &s, &ground)?, DONE)
            }
        };
        let on = note.about.map(|a| win::at(middle(&whole(&a)))).filter(|h| !h.is_invalid() && !win::ours(*h)).map(|h| (h, win::rect(h)));
        if note.about.is_some() {
            // Clicks from before do not count.
            unsafe { (GetAsyncKeyState(i32::from(VK_LBUTTON.0)), GetAsyncKeyState(i32::from(VK_RBUTTON.0))) };
        }
        let looks = note.about.map(|a| on_screen(|d| glance(d, &a))).unwrap_or_default();
        s.taken.clear();
        Ok(Some(Page { id, note, window: Layer::new()?, screen: s, t: 0.0, seen: 1.0, left, on, moved: (0, 0), away: false, looks, others: None, done: false, over: false, stale: true }))
    }

    /// Somebody has clicked on what is marked, so they have found it.
    fn notice_clicks(&mut self, mouse: (i32, i32)) {
        if self.pages.iter().all(|p| p.note.about.is_none()) {
            return;
        }
        let (left, right) = unsafe { (GetAsyncKeyState(i32::from(VK_LBUTTON.0)), GetAsyncKeyState(i32::from(VK_RBUTTON.0))) };
        if left == 0 && right == 0 {
            return;
        }
        for p in self.pages.iter().filter(|p| !p.away && p.note.about.is_some_and(|a| has(&p.here(a), mouse, 2.0))) {
            forget(p.id);
        }
    }

    /// Which note the mouse rests on.
    fn rests(&mut self, mouse: (i32, i32), real: f32) {
        // What is marked is there to be clicked, not to be read.
        let on = |p: &&Page| !p.over && !p.away && p.t > p.note.written && has(&p.here(p.note.area), mouse, 6.0) && !p.note.about.is_some_and(|a| has(&p.here(a), mouse, 0.0));
        let now = self.pages.iter().find(on).map(|p| p.id);
        let on_button = self.button.as_ref().is_some_and(|b| b.seen > 0.0 && has(&b.area, mouse, 0.0));
        self.rest = match (self.rest, now) {
            (Some((id, since, _)), _) if on_button => Some((id, since + real, 0.0)),
            (Some((id, since, _)), Some(n)) if id == n => Some((id, since + real, 0.0)),
            (Some((id, since, gone)), _) if since > REST && gone + real < LEAVE && self.pages.iter().any(|p| p.id == id && !p.over) => Some((id, since, gone + real)),
            (_, Some(n)) => Some((n, 0.0, 0.0)),
            _ => None,
        };
    }

    /// The button that closes the note below the mouse. True while it changes.
    fn show_button(&mut self, mouse: (i32, i32), step: f32, tone: Tone) -> Result<bool> {
        let page = self.rest.filter(|r| r.1 > REST).and_then(|r| self.pages.iter().find(|p| p.id == r.0 && !p.over));
        let Some(page) = page else {
            return Ok(self.button.as_mut().is_some_and(|b| b.go(None, step)));
        };
        if self.button.is_none() {
            self.button = Some(Button::new()?);
        }
        let (Some(b), Some(p)) = (&mut self.button, &self.painter) else { return Ok(false) };
        if PRESSED.swap(0, Ordering::Relaxed) == 2 {
            forget(page.id);
            BELL.ring();
        }
        let s = page.screen.scale;
        let to = page.note.button();
        let whole = page.screen.whole;
        let keep = |v: f32, from: f32, long: f32| v.clamp(from + BUTTON * s, from + long - BUTTON * s);
        let at = (keep(to.0 + page.moved.0 as f32, whole.0, whole.2), keep(to.1 + page.moved.1 as f32, whole.1, whole.3));
        b.area = (at.0 - BUTTON * s, at.1 - BUTTON * s, 2.0 * BUTTON * s, 2.0 * BUTTON * s);
        // On a card it has its colours, and else those that can be seen there.
        let tone = if page.note.is_list() { tone } else { page.note.tone };
        b.paint(p, tone, s, has(&b.area, mouse, 0.0))?;
        Ok(b.go(Some(at), step))
    }
}

fn whole(a: &Area) -> RECT {
    RECT { left: a.0 as i32, top: a.1 as i32, right: (a.0 + a.2) as i32, bottom: (a.1 + a.3) as i32 }
}

// ---- The button that closes a note ----

/// 1 while the mouse is pressed on it, and 2 when it has been let go there.
static PRESSED: AtomicU8 = AtomicU8::new(0);

struct Button {
    window: Layer,
    /// Pictures let clicks through, so this is what takes them. Nobody sees it.
    handle: HWND,
    /// Its colours, how large things are, and whether the mouse is on it.
    look: Option<(Tone, f32, bool)>,
    seen: f32,
    area: Area,
}

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_LBUTTONDOWN => PRESSED.store(1, Ordering::Relaxed),
        WM_LBUTTONUP => {
            // Only the user closes something, and not the end of some other movement.
            let real = !input::is_ours(unsafe { GetMessageExtraInfo() }.0);
            let _ = PRESSED.compare_exchange(1, if real { 2 } else { 0 }, Ordering::Relaxed, Ordering::Relaxed);
            BELL.ring();
        }
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_CLOSE | WM_DPICHANGED => {}
        _ => return unsafe { DefWindowProcW(h, m, wp, lp) },
    }
    LRESULT(0)
}

impl Button {
    fn new() -> Result<Self> {
        let window = Layer::new()?;
        unsafe {
            let (instance, class) = (GetModuleHandleW(None)?.into(), w!("AutumnInk"));
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: instance, lpszClassName: class, hCursor: LoadCursorW(None, IDC_HAND)?, ..Default::default() });
            let handle = CreateWindowExW(WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST, class, None, WS_POPUP, 0, 0, 1, 1, None, None, Some(instance), None)?;
            // With 0, clicks would fall through.
            SetLayeredWindowAttributes(handle, COLORREF(0), 1, LWA_ALPHA)?;
            Ok(Self { window, handle, look: None, seen: 0.0, area: Area::default() })
        }
    }

    fn paint(&mut self, p: &Painter, tone: Tone, s: f32, over: bool) -> Result<()> {
        if self.look == Some((tone, s, over)) {
            return Ok(());
        }
        let picture = note::button(p, tone, over, s)?;
        self.window.canvas(picture.wide)?.copy_from_slice(&picture.points);
        (self.look, self.seen) = (Some((tone, s, over)), self.seen.min(0.99));
        Ok(())
    }

    /// Be there, or go. True while that changes.
    fn go(&mut self, at: Option<(f32, f32)>, step: f32) -> bool {
        let (before, by) = (self.seen, step / 0.12);
        self.seen = if at.is_some() { (before + by).min(1.0) } else { (before - by).max(0.0) };
        if let Some(at) = at && self.seen != before {
            let _ = self.window.show((at.0.round() as i32, at.1.round() as i32), self.seen);
            let r = whole(&self.area);
            let _ = unsafe { SetWindowPos(self.handle, Some(HWND_TOPMOST), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOACTIVATE | SWP_SHOWWINDOW) };
        } else if at.is_none() && before > 0.0 {
            let _ = unsafe { ShowWindow(self.handle, SW_HIDE) };
            PRESSED.store(0, Ordering::Relaxed);
            let middle = (self.area.0 + self.area.2 / 2.0, self.area.1 + self.area.3 / 2.0);
            let _ = self.window.show((middle.0.round() as i32, middle.1.round() as i32), self.seen);
            if self.seen == 0.0 {
                self.window.hide();
            }
        }
        self.seen != before
    }
}

impl Drop for Button {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(self.handle) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(all: &[&str]) -> Vec<(String, bool)> {
        all.iter().map(|t| (t.to_string(), false)).collect()
    }

    fn words(text: &str, at: At) -> What {
        What::Words { text: text.into(), at, large: true }
    }

    fn list(title: &str, items: &[&str]) -> What {
        What::List { title: title.into(), items: lines(items), old: 0 }
    }

    #[test]
    fn a_new_thing_takes_the_place_of_an_old_one() {
        let mut w = Wish::new();
        let (a, b) = (RECT { left: 1, top: 2, right: 30, bottom: 40 }, RECT { left: 5, top: 2, right: 30, bottom: 40 });
        let mark = |place, text: &str| What::Mark { place, text: text.into(), how: How::Circle };
        for (what, there) in [
            (words("4", At::Center), 1), (words("5", At::Center), 1), (words("Hello", At::Top), 2), (words("Here", At::Beside(a)), 3),
            (mark(a, "Save"), 4), (mark(b, "Open"), 5), (mark(a, "Click here"), 5), (list("One", &["a"]), 6), (list("Two", &["b"]), 6),
        ] {
            w.put(what.clone());
            assert_eq!((w.all.len(), &w.all.last().unwrap().1), (there, &what));
        }
        assert!(w.told().contains("\"Click here\"") && !w.told().contains("Save") && !w.told().contains('4'), "{}", w.told());
        for i in 0..20 {
            w.put(mark(RECT { left: i, ..b }, ""));
        }
        assert_eq!(w.all.len(), MOST);
        let ids: Vec<u64> = w.all.iter().map(|n| n.0).collect();
        assert!(ids.windows(2).all(|p| p[0] < p[1]));
    }

    #[test]
    fn a_list_goes_on_until_it_is_done() {
        let mut w = Wish::new();
        w.tick(1); // nothing to tick
        w.put(list("Clock", &["Hands", "Face"]));
        w.put(words("Hello", At::Center));
        [0, 2, 3, 99].into_iter().for_each(|n| w.tick(n));
        assert_eq!(w.list().unwrap().1.iter().map(|i| i.1).collect::<Vec<_>>(), [false, true]);
        w.fresh();
        assert_eq!(w.told(), "the list \"Clock\": 1. Hands; 2. Face (ticked)");
        // One more line, and what is ticked stays ticked.
        w.put(list("Clock", &["Hands", "Face", "Numbers"]));
        assert_eq!(w.all[0].1, What::List { title: "Clock".into(), items: vec![("Hands".into(), false), ("Face".into(), true), ("Numbers".into(), false)], old: 2 });
        // Another line in the middle is something else.
        w.put(list("Clock", &["Hands", "Date", "Numbers"]));
        assert!(matches!(&w.all[0].1, What::List { old: 1, items, .. } if items.iter().all(|i| !i.1)));
        (1..=3).for_each(|n| w.tick(n));
        w.fresh();
        assert!(w.all.is_empty() && w.told().is_empty());
    }

    #[test]
    fn nothing_is_kept_without_a_window() {
        answer("Hello");
        super::list("One", &["a".into()]);
        mark(RECT::default(), "x", How::Arrow);
        assert!(!showing() && !ready() && rows() == 0 && told().is_empty());
    }

    #[test]
    fn looks_at_the_right_part_of_a_screen() {
        // A small screen in memory: dark on the left, and light on the right.
        let p = Painter::new().unwrap();
        let (dark, light) = (Tone::Dark.paper(1.0), Tone::Light.paper(1.0));
        unsafe {
            let dc = CreateCompatibleDC(None);
            let head = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: 800, biHeight: -400, biPlanes: 1, biBitCount: 32, ..Default::default() };
            let mut points = null_mut();
            let bitmap = CreateDIBSection(Some(dc), &BITMAPINFO { bmiHeader: head, ..Default::default() }, DIB_RGB_COLORS, &mut points, None, 0).unwrap();
            let old = SelectObject(dc, bitmap.into());
            for scale in [1.0, 1.5, 2.0] {
                p.on(dc, 800, 400, 1.0, Some(dark), |b| b.fill((400.0, 0.0, 400.0, 400.0), 0.0, light)).unwrap();
                let whole = (0.0, 0.0, 800.0, 400.0);
                let s = Screen { whole, work: whole, scale, taken: Vec::new() };
                let g = ground(dc, &s, Tone::Dark);
                for (a, tone, calm) in [((20.0, 20.0, 300.0, 300.0), Tone::Dark, true), ((440.0, 20.0, 300.0, 300.0), Tone::Light, true), ((380.0, 100.0, 120.0, 40.0), Tone::Light, false)] {
                    let b = g.below(a);
                    assert_eq!((b.tone, b.calm), (tone, calm), "{a:?} at {scale}: {b:?}");
                }
                let looks = glance(dc, &(380.0, 100.0, 120.0, 40.0));
                assert!(looks.len() == 40 * 13 && looks[0] < 30 && looks[39] > 220);
                p.on(dc, 800, 400, 1.0, Some([0.0, 0.0, 0.0, 1.0]), |_| ()).unwrap();
                assert!(!ground(dc, &s, Tone::Dark).below(whole).calm && glance(dc, &whole).is_empty());
            }
            SelectObject(dc, old);
            let _ = DeleteObject(bitmap.into());
            let _ = DeleteDC(dc);
        }
    }

    #[test]
    fn knows_the_sides_of_the_screen() {
        for (name, at) in [
            ("", Some(At::Center)), ("center", Some(At::Center)), ("Middle of the screen", Some(At::Center)), ("top", Some(At::Top)), ("bottom", Some(At::Bottom)),
            ("left", Some(At::Left)), ("right side", Some(At::Right)), ("top_right", Some(At::Corner { right: true, low: false })), ("lower left corner", Some(At::Corner { right: false, low: true })),
            ("e12", None), ("Save", None), ("Top stories", None),
        ] {
            assert_eq!(side(name), at, "{name}");
        }
        for (name, how) in [("circle", How::Circle), ("Arrow", How::Arrow), ("underline", How::Underline), ("box", How::Circle), ("", How::Circle)] {
            assert_eq!(How::from(name.to_string()), how, "{name}");
        }
    }
}
