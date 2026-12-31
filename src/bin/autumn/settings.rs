//! The window with the settings. `board` knows what is in it and what a click
//! means, and here that becomes true.
use crate::tray::{self, Choice};
use crate::reader::{self, Reader};
use crate::wishes::{signed_in, think_with};
use crate::{Ui, begin, choose, guard, history, layout, loads, panel, pretty, quit, register_hotkey, remark, save, ui, use_microphone};
use anyhow::{Result, anyhow};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{EM_GETSEL, EM_SETLIMITTEXT, EM_SETSEL, WM_MOUSELEAVE};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::{DefSubclassProc, NIM_MODIFY, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, HSTRING, PCWSTR, w};
use wingman::board::{self, Act, BLINK, Board, COFFEE, Field, MADE_WITH, News, PAGE, SITE, Switch, Tab, report};
use wingman::company::{Company, Mind};
use wingman::layer::Layer;
use wingman::models::{self, Model};
use wingman::packs::Pack;
use wingman::tongue::Tongue;
use wingman::theme::Look;
use wingman::trial::{self, Trial};
use wingman::trouble::{Kind as Why, Trouble};
use wingman::{apps, chatgpt, hand, input, keys, mic, runner, store, win};

pub const CLASS: PCWSTR = w!("AutumnSettings");
const WM_NEWS: u32 = WM_APP + 1;

/// Something moves, or the caret blinks.
const MOVE_TIMER: usize = 1;
/// A program on this PC may have been started in the meantime.
const LOOK_TIMER: usize = 2;
const FRAME: u32 = 15;
/// The window appears within so many seconds.
const FADE: f32 = 0.14;
const FIELDS: [Field; 3] = [Field::Key, Field::Address, Field::Find];
/// What screen readers call them.
const CALLED: [PCWSTR; 3] = [w!("Key"), w!("Address"), w!("Find a model")];

/// What a thread has found out about a company.
enum Answer {
    /// How it goes on.
    Word(String),
    Models(Result<Vec<Model>>),
    /// With the key that was used, if it is a new one.
    Tried(Box<Trial>, Option<String>),
    Fetched(String, Result<()>),
    /// The user has signed in, under this name, or has signed out.
    SignedIn(Result<String>),
    SignedOut(Result<()>),
}

struct Window {
    layer: Layer,
    board: Board,
    reader: Reader,
    /// Nobody sees these fields, but they know everything about typing. The
    /// board shows what is in them, and they lie below that.
    edits: [HWND; 3],
    places: [Option<(i32, i32, i32, i32)>; 3],
    /// What was chosen for each company, but is not in use.
    views: BTreeMap<Company, Mind>,
    news: (Sender<(Company, u64, Answer)>, Receiver<(Company, u64, Answer)>),
    /// The last question about each company. Answers to older ones come too late.
    asked: BTreeMap<Company, u64>,
    questions: u64,
    /// Ends the download that is running for a company, or the wait for the browser.
    stops: BTreeMap<Company, Arc<AtomicBool>>,
    /// What the mouse has pressed last.
    first: Option<Act>,
    /// Where it is, how much of it can be seen, and when it was last painted.
    at: POINT,
    seen: f32,
    last: Instant,
    /// How often the timer rings, in milliseconds.
    rate: u32,
    /// The user selects text, beginning here.
    drag: Option<(Field, usize)>,
    /// Windows will tell when the mouse is gone.
    tracked: bool,
    /// The field that had the keyboard when another window took it.
    back_to: Option<Field>,
    /// It has been closed, but still waits for the answer to a question.
    closed: bool,
    /// When the address was last changed.
    moved: Instant,
}

thread_local! {
    static WINDOW: RefCell<Option<Window>> = const { RefCell::new(None) };
}

/// Borrow the window briefly. What sends messages must not happen inside, or
/// they are not understood.
fn with<R>(f: impl FnOnce(&mut Window) -> R) -> Option<R> {
    WINDOW.with(|w| w.try_borrow_mut().ok().and_then(|mut w| w.as_mut().map(f)))
}

// ---- Opening and closing ----

/// Open them at this page.
pub fn show_tab(tab: Tab) {
    show();
    // Whoever has agreed long ago may look at everything.
    if ui(|u| u.settings.agreed) == Some(true) {
        with(|w| (w.board.welcome, w.board.sheet) = (false, false));
    }
    if with(|w| w.board.welcome) == Some(false) {
        perform(Act::Tab(tab));
    }
}

/// Open them where this company is.
pub fn show_company(c: Company) {
    if c.signs_in() {
        // The window may be open since before they were signed out.
        with(|w| w.board.page_mut(c).account = signed_in());
    }
    show();
    if with(|w| w.board.welcome) == Some(true) {
        change(|b| b.go_to_step(0));
        perform(Act::Company(c));
        if with(|w| w.board.view.company != c) == Some(true) {
            perform(Act::Way(c));
        }
    } else {
        closer(c);
        if c.signs_in() {
            change(|b| b.focus = Some(Act::SignIn));
        } else if c.needs_key() {
            focus(Some(Field::Key));
        }
    }
}

pub fn is_open() -> bool {
    with(|w| !w.closed) == Some(true)
}

/// Everything is there, but nobody thinks for her: the same steps as at the
/// first start.
pub fn show_steps() {
    show();
    change(|b| {
        b.welcome = true;
        b.go_to_step(0);
    });
}

pub fn show() {
    if let Some(h) = with(|w| w.layer.handle()) {
        with(|w| w.closed = false);
        refresh();
        unsafe {
            let _ = ShowWindow(h, if IsIconic(h).as_bool() { SW_RESTORE } else { SW_SHOW });
        }
        come_to_front(h);
        return wake();
    }
    if let Err(e) = open() {
        WINDOW.with(|w| w.take());
        crate::alert(&format!("The settings could not be opened: {e:#}"));
    }
}

fn open() -> Result<()> {
    let (home, settings) = ui(|u| (u.home, u.settings.clone())).unwrap_or_default();
    let view = settings.mind().unwrap_or_else(|| settings.mind_of(Company::ALL[0]));
    let c = view.company;
    let hwnd = build(home, view, settings.look())?;
    with(|w| {
        for c in Company::ALL {
            w.board.page_mut(c).key = hint(&settings.mind_of(c));
        }
        w.board.page_mut(Company::Plan).account = signed_in();
    });
    refresh();
    look_at(c);
    center(home);
    paint();
    come_to_front(hwnd);
    unsafe {
        let _ = SetFocus(Some(hwnd));
        SetTimer(Some(hwnd), LOOK_TIMER, 3000, None);
    }
    wake();
    Ok(())
}

/// Everything that belongs to the window. Nobody sees it yet.
fn build(near: (i32, i32), view: Mind, look: Look) -> Result<HWND> {
    let layer = Layer::window(CLASS, w!("Autumn"))?;
    let hwnd = layer.handle();
    let instance = unsafe { GetModuleHandleW(None)? }.into();
    let mut edits = [HWND::default(); 3];
    for (i, edit) in edits.iter_mut().enumerate() {
        let hidden = if FIELDS[i] == Field::Key { ES_PASSWORD } else { 0 };
        let style = WS_CHILD | WINDOW_STYLE((ES_AUTOHSCROLL | hidden) as u32);
        *edit = unsafe { CreateWindowExW(WINDOW_EX_STYLE(0), w!("EDIT"), None, style, 0, 0, 1, 20, Some(hwnd), Some(HMENU((i + 1) as *mut _)), Some(instance), None)? };
        unsafe {
            SendMessageW(*edit, EM_SETLIMITTEXT, Some(WPARAM(2000)), None);
            let _ = SetWindowSubclass(*edit, Some(behind), 1, 0);
        }
        reader::call(*edit, Some(CALLED[i]));
    }
    let (scale, room, _) = room(near);
    let mut board = Board::new(scale, room, view)?;
    board.set_look(look);
    WINDOW.with(|w| {
        *w.borrow_mut() = Some(Window {
            layer, board, reader: Reader::new(hwnd), edits, places: [None; 3], views: BTreeMap::new(), news: channel(), asked: BTreeMap::new(), questions: 0, stops: BTreeMap::new(), first: None, at: POINT::default(), seen: 0.0, last: Instant::now(), rate: 0,
            drag: None, tracked: false, back_to: None, closed: false, moved: Instant::now(),
        })
    });
    Ok(hwnd)
}

/// A field of Windows below a painted one. The mouse belongs to the picture.
unsafe extern "system" fn behind(h: HWND, m: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
    if m == WM_NCHITTEST {
        return LRESULT(HTTRANSPARENT as isize);
    }
    if m == WM_NCDESTROY {
        reader::call(h, None);
        let _ = unsafe { RemoveWindowSubclass(h, Some(behind), 1) };
    }
    unsafe { DefSubclassProc(h, m, wp, lp) }
}

fn come_to_front(h: HWND) {
    unsafe {
        win::keep_front(false);
        if !SetForegroundWindow(h).as_bool() || win::foreground() != h {
            // A spoken word does not count as input, so Windows would only let
            // the taskbar blink. See win::activate.
            let _ = input::tap(VIRTUAL_KEY(0xE8));
            let _ = SetForegroundWindow(h);
        }
    }
}

/// How large things are on the screen with this place, how much room there is,
/// and where. The ring keeps its place below.
fn room(near: (i32, i32)) -> (f32, (f32, f32), RECT) {
    let panel::Screen { work, dpi, .. } = panel::screen(None, near);
    let scale = dpi as f32 / 96.0;
    let below = (60.0 * scale) as i32;
    let work = RECT { bottom: work.bottom - below, ..work };
    (scale, ((work.right - work.left) as f32 / scale, (work.bottom - work.top) as f32 / scale), work)
}

fn center(near: (i32, i32)) {
    let (scale, size, work) = room(near);
    with(|w| {
        if w.board.scale() != scale {
            w.board.fit(scale, size);
        }
        let (wide, high) = w.board.points();
        w.at = POINT { x: (work.left + work.right - wide as i32) / 2, y: (work.top + work.bottom - high as i32) / 2 };
    });
}

pub fn close() {
    if with(|w| std::mem::take(&mut w.board.welcome)) == Some(true) && ui(|u| u.settings.agreed) != Some(true) {
        return quit();
    }
    end_recording(None);
    let Some((hwnd, waits)) = with(|w| {
        (w.closed, w.board.sheet) = (true, false);
        (w.layer.handle(), w.board.pages.values().any(|p| matches!(p.news, News::Busy(_))))
    }) else { return };
    let _ = unsafe { ShowWindow(hwnd, SW_HIDE) };
    if !waits {
        take_apart();
    }
}

fn take_apart() {
    // It must not be borrowed while Windows takes it apart.
    let window = WINDOW.with(|w| w.try_borrow_mut().ok().and_then(|mut w| w.take()));
    drop(window);
}

// ---- What there is to see ----

/// Something may have been changed elsewhere, for example by a word.
pub fn refresh() {
    if with(|_| ()).is_none() {
        return;
    }
    let Some((s, listens, can_listen, free)) = ui(|u: &mut Ui| (u.settings.clone(), u.settings.listen && !u.deaf, u.listener.is_some(), u.hotkey_ok)) else { return };
    let autostart = guard::starts_with_windows();
    let notes = store::notes();
    // It may be in many places, so nobody looks without need.
    let runs = s.company == Company::Here.id() && runner::program().is_some();
    follow(s.look());
    with(|w| {
        let b = &mut w.board;
        b.welcome |= !s.agreed;
        b.agreed = s.agreed;
        let before = b.now.clone();
        b.now = s.mind().filter(|m| match m.company {
            Company::Here => runs,
            c if c.signs_in() => b.has_access(c),
            c => !c.needs_key() || b.page(c).key.is_some(),
        });
        // What is half chosen stays, unless somebody else thinks now. The list of all
        // companies always shows the one that thinks.
        let list = !b.detail && !b.welcome;
        if b.now != before && let Some(now) = b.now.clone().filter(|n| list || n.company == b.view.company) {
            b.view = now;
        }
        b.switches = [listens, s.ahead, autostart];
        (b.person, b.mood, b.tongue, b.packs) = (s.person(), s.mood(), s.tongue(), loads::states());
        (b.replies, b.pace) = (s.replies(), s.pace());
        (b.can_listen, b.notes, b.hotkey) = (can_listen, notes, pretty(&s.hotkey));
        if !free && !b.recording && matches!(b.hotkey_news, News::Nothing) {
            b.hotkey_news = News::Bad("Another program uses these keys already. Please choose others.".into());
        }
        b.microphone = s.microphone.clone();
        if !b.microphones.iter().any(|m| m.0 == b.microphone) {
            b.microphone.clear();
        }
        b.lay();
        b.stir();
    });
    wake();
}

/// A download has gone on. Everything else stays as it is.
pub fn progress() {
    change(|b| b.packs = loads::states());
}

/// Look like this, and move only if Windows does. What is half chosen stays.
fn follow(look: Look) {
    let mut moves = BOOL(1);
    let _ = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some((&raw mut moves).cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)) };
    change(|b| {
        b.still = !moves.as_bool();
        b.set_look(look);
    });
}

/// This has just been written into the history, which may be on show.
pub fn note_past(line: &str) {
    if with(|w| !w.closed && w.board.tab == Tab::Past) == Some(true) {
        change(|b| {
            b.today = history::today();
            b.add_past(line);
        });
    }
}

fn list_microphones() {
    let all = mic::all();
    let best = mic::best().and_then(|id| all.iter().find(|m| m.0 == id).map(|m| m.1.clone()));
    let first = best.map_or("The best one".into(), |name| format!("The best one, now {name}"));
    with(|w| w.board.microphones = [(String::new(), first)].into_iter().chain(all).collect());
}

fn paint() {
    let done = with(|w| {
        if unsafe { IsIconic(w.layer.handle()) }.as_bool() || w.closed {
            return Ok(());
        }
        let (wide, high) = w.board.points();
        let (out, stride) = w.layer.wide_canvas(wide, high)?;
        w.board.paint(out, stride)?;
        w.layer.show_from(w.at, w.seen)
    });
    if let Some(Err(e)) = done {
        store::note_error(&format!("the settings could not be painted: {e:#}"));
    }
    place_fields();
    if with(|w| w.reader.sleeps()) == Some(false) {
        tell_reader();
    }
}

/// Windows opens what helps with typing where the field is, and screen readers
/// look for it there.
fn place_fields() {
    let Some(moved) = with(|w| {
        let of = |f: Field| w.board.items.iter().find(|i| i.act == Some(Act::Field(f))).map(|i| w.board.spot(i).0);
        let old = std::mem::replace(&mut w.places, FIELDS.map(of));
        std::array::from_fn::<_, 3, _>(|i| (w.edits[i], w.places[i], w.places[i] != old[i]))
    }) else { return };
    for (edit, place, _) in moved.into_iter().filter(|m| m.2) {
        let (left, top, right, bottom) = place.unwrap_or((0, 0, 1, 20));
        // One that has the keyboard stays, so that nothing typed gets lost.
        let show = if place.is_some() || unsafe { GetFocus() } == edit { SWP_SHOWWINDOW } else { SWP_HIDEWINDOW };
        let _ = unsafe { SetWindowPos(edit, None, left, top, right - left, bottom - top, SWP_NOZORDER | SWP_NOACTIVATE | show) };
    }
}

/// Screen readers should know what is on show now.
fn tell_reader() {
    let told = with(|w| {
        let b = &w.board;
        let focus = b.focus.as_ref().filter(|_| b.keyboard && b.field.is_none());
        w.reader.show(&b.items, focus, w.at, |i| b.spot(i))
    });
    reader::tell(told.flatten());
}

/// Something is about to move.
fn wake() {
    pace(FRAME);
}

fn pace(rate: u32) {
    let Some((hwnd, old)) = with(|w| {
        if w.rate == 0 {
            w.last = Instant::now();
        }
        (w.layer.handle(), std::mem::replace(&mut w.rate, rate))
    }) else { return };
    // Setting it again would begin the wait again.
    if old != rate {
        unsafe {
            if rate == 0 {
                let _ = KillTimer(Some(hwnd), MOVE_TIMER);
            } else {
                SetTimer(Some(hwnd), MOVE_TIMER, rate, None);
            }
        }
    }
}

fn tick() {
    let Some((moves, types)) = with(|w| {
        let now = Instant::now();
        let step = (now - std::mem::replace(&mut w.last, now)).as_secs_f32();
        w.seen = (w.seen + step / FADE).min(1.0);
        (w.board.go_on(step) || w.seen < 1.0, w.board.field.is_some())
    }) else { return };
    paint();
    pace(if moves { FRAME } else if types { (BLINK * 1000.0) as u32 } else { 0 });
}

/// Change something on the board, and show that.
fn change(f: impl FnOnce(&mut Board)) {
    with(|w| {
        f(&mut w.board);
        w.board.lay();
        w.board.stir();
    });
    wake();
}

/// The end of the key that Windows keeps for this company, or this server.
fn hint(mind: &Mind) -> Option<String> {
    Some(saved(mind)).filter(|k| !k.is_empty()).map(|k| keys::hint(&k))
}

fn saved(mind: &Mind) -> String {
    let c = mind.company;
    // Tests know no key, or it would be the user's.
    if c.may_have_key() && !c.signs_in() && !cfg!(test) { keys::load(c.id(), &mind.place()).unwrap_or_default() } else { String::new() }
}

// ---- Fields ----

fn edit_of(f: Field) -> Option<HWND> {
    with(|w| w.edits[f as usize])
}

/// The keyboard is for this field, or for no field.
fn focus(f: Option<Field>) {
    let to = match f {
        Some(f) => edit_of(f),
        None => with(|w| w.layer.handle()),
    };
    let _ = unsafe { SetFocus(to) };
}

fn read(f: Field) {
    let Some(edit) = edit_of(f) else { return };
    let mut buf = vec![0u16; unsafe { GetWindowTextLengthW(edit) } as usize + 1];
    let n = unsafe { GetWindowTextW(edit, &mut buf) } as usize;
    let text = String::from_utf16_lossy(&buf[..n]);
    let (mut from, mut to) = (0u32, 0u32);
    unsafe { SendMessageW(edit, EM_GETSEL, Some(WPARAM(&raw mut from as usize)), Some(LPARAM(&raw mut to as isize))) };
    let caret = ((from as usize).min(n), (to as usize).min(n));
    let changed = with(|w| {
        let b = &mut w.board;
        let moved = b.field == Some(f) && b.caret != caret;
        let new = b.typed[f as usize] != text;
        if new {
            b.typed[f as usize] = text;
            // What was said about the old words is no longer true.
            let page = b.page_mut(b.view.company);
            if f != Field::Find && !matches!(page.news, News::Busy(_)) {
                page.news = News::Nothing;
            }
            match f {
                Field::Find => b.to_top(),
                // What there is at another address is not known yet.
                Field::Address => {
                    b.view.address = b.typed[f as usize].trim().to_string();
                    let key = hint(&b.view);
                    let page = b.page_mut(b.view.company);
                    (page.listed, page.key) = (false, key);
                    w.moved = Instant::now();
                }
                Field::Key => {}
            }
        }
        if moved {
            b.caret = caret;
        }
        moved || new
    });
    if changed == Some(true) {
        change(|b| b.begin_blink());
    }
}

fn write(f: Field, text: &str) {
    if let Some(edit) = edit_of(f) {
        let _ = unsafe { SetWindowTextW(edit, &HSTRING::from(text)) };
    }
    with(|w| w.board.typed[f as usize] = text.to_string());
}

fn select(f: Field, from: usize, to: isize) {
    if let Some(edit) = edit_of(f) {
        unsafe { SendMessageW(edit, EM_SETSEL, Some(WPARAM(from)), Some(LPARAM(to))) };
    }
    read(f);
}

/// After a message for one of the fields, what is in it may have changed.
pub fn after(msg: &MSG) {
    let field = with(|w| w.edits.iter().position(|e| *e == msg.hwnd)).flatten();
    if let Some(i) = field {
        read(FIELDS[i]);
    }
}

// ---- Questions about a company ----

/// Find something out on a thread of its own.
fn ask(c: Company, work: impl FnOnce(&dyn Fn(&str)) -> Answer + Send + 'static) {
    let Some((tx, n, hwnd)) = with(|w| {
        w.questions += 1;
        w.asked.insert(c, w.questions);
        (w.news.0.clone(), w.questions, w.layer.handle().0 as isize)
    }) else { return };
    std::thread::spawn(move || {
        let send = |a: Answer| {
            let _ = tx.send((c, n, a));
            let _ = unsafe { PostMessageW(Some(HWND(hwnd as *mut _)), WM_NEWS, WPARAM(0), LPARAM(0)) };
        };
        let answer = work(&|t| send(Answer::Word(t.to_string())));
        send(answer);
    });
}

/// What is typed counts, and otherwise what Windows has kept.
fn key_of(c: Company) -> Result<(String, bool)> {
    let typed = with(|w| w.board.typed(Field::Key).trim().to_string()).unwrap_or_default();
    if c.may_have_key() && !c.signs_in() && !typed.is_empty() {
        return Ok((keys::clean(&typed)?, true));
    }
    Ok((with(|w| w.board.view.clone()).map(|m| saved(&m)).unwrap_or_default(), false))
}

/// Get the list of models, if that is possible without the user.
fn look_up(aloud: bool) {
    if cfg!(test) {
        return; // tests ask nobody
    }
    let Some(mind) = with(|w| w.board.view.clone()) else { return };
    let c = mind.company;
    let saved = saved(&mind);
    let locked = if c.signs_in() { with(|w| w.board.has_access(c)) != Some(true) } else { c.needs_key() && saved.is_empty() };
    if locked || (c == Company::Other && mind.address.is_empty()) {
        return;
    }
    if aloud {
        change(|b| b.page_mut(c).news = News::Busy(format!("Asking {} for its models\u{2026}", c.name())));
    }
    ask(c, move |_| Answer::Models(models::list(&mind, &saved)));
}

/// See whether this company, key and model work. If they do, Autumn thinks with
/// them from then on.
fn try_out() {
    let Some((mind, ready)) = with(|w| (w.board.view.clone(), w.board.is_ready())) else { return };
    let c = mind.company;
    if !ready {
        return;
    }
    let (key, new) = match key_of(c) {
        Ok(k) => k,
        Err(e) => {
            return change(|b| {
                b.page_mut(c).news = News::Bad(sentence(&format!("{e:#}")));
                b.flash(false);
            });
        }
    };
    try_mind(mind, key, new);
}

fn try_mind(mind: Mind, key: String, new: bool) {
    let c = mind.company;
    change(|b| b.page_mut(c).news = News::Busy(if new { "Checking the key\u{2026}" } else { "One moment\u{2026}" }.into()));
    if cfg!(test) {
        return; // tests ask nobody
    }
    ask(c, move |tell| Answer::Tried(Box::new(trial::run(mind, &key, None, tell)), new.then_some(key)));
}

/// Let the user sign in with their browser. That goes on while they look at
/// something else here, or close the window.
fn sign_in() {
    let c = Company::Plan;
    if with(|w| w.board.page(c).waits || w.board.busy()) != Some(false) {
        return; // one page in the browser is enough
    }
    let stop = Arc::new(AtomicBool::new(false));
    with(|w| w.stops.insert(c, stop.clone()));
    const WAITS: &str = "Finish in your browser\u{2026}";
    change(|b| {
        let page = b.page_mut(c);
        (page.waits, page.limit, page.news) = (true, false, News::Busy(WAITS.into()));
        b.focus = Some(Act::GiveUp);
    });
    announce(WAITS);
    ask(c, move |_| {
        if cfg!(test) {
            // Tests say themselves what comes of it.
            while !stop.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(5));
            }
            return Answer::SignedIn(Err(anyhow!("it was stopped")));
        }
        // The address is long, and only for the browser.
        let open = |url: &str| apps::open_page(url).map_err(|_| anyhow!("Windows could not open your browser"));
        Answer::SignedIn(chatgpt::sign_in(&stop, &open).map(|a| a.who))
    });
}

/// Whatever is on its way for this company does not count any more.
fn give_up(c: Company) {
    with(|w| {
        if let Some(stop) = w.stops.remove(&c) {
            stop.store(true, Ordering::Relaxed);
        }
        w.asked.remove(&c);
        let page = w.board.page_mut(c);
        (page.waits, page.news) = (false, News::Nothing);
    });
}

/// The user has signed in, or that has not worked.
fn came_back(c: Company, who: Result<String>) {
    let Some(closed) = with(|w| {
        w.stops.remove(&c);
        w.board.page_mut(c).waits = false;
        w.closed
    }) else { return };
    let who = match who {
        Ok(who) => who,
        Err(e) => {
            let why = told(&e);
            if closed {
                remark(&why);
            }
            change(|b| {
                let page = b.page_mut(c);
                (page.account, page.news) = (signed_in(), News::Bad(why));
                if b.focus == Some(Act::GiveUp) {
                    b.focus = Some(Act::SignIn);
                }
                b.flash(false);
            });
            return say_news(c);
        }
    };
    let settings = ui(|u| u.settings.clone()).unwrap_or_default();
    let mind = with(|w| {
        w.board.cross();
        w.board.page_mut(c).account = Some(who);
        if w.board.view.company == c { w.board.view.clone() } else { w.views.get(&c).cloned().unwrap_or_else(|| settings.mind_of(c)) }
    });
    if let Some(mind) = mind {
        change(|b| b.focus = Some(Act::Usage));
        try_mind(mind, String::new(), false);
    }
    if !closed {
        come_back();
    }
}

/// The browser is in front, but the user is done there. If they do something
/// else by now, nobody gets in their way.
fn come_back() {
    if cfg!(test) || !win::describe(win::foreground()).is_web() {
        return;
    }
    if let Some(h) = with(|w| w.layer.handle()) {
        unsafe {
            let _ = ShowWindow(h, if IsIconic(h).as_bool() { SW_RESTORE } else { SW_SHOW });
        }
        come_to_front(h);
    }
}

fn sign_out() {
    let c = Company::Plan;
    change(|b| {
        b.cross();
        let page = b.page_mut(c);
        (page.account, page.limit, page.news) = (None, false, News::Busy("Signing out\u{2026}".into()));
    });
    ask(c, move |_| Answer::SignedOut(if cfg!(test) { Ok(()) } else { chatgpt::sign_out() }));
}

/// The other way to the same models. If the key is in use, or nobody is, the plan
/// is from now on, once it has shown that it works. A key costs more, so a look
/// at it is only a look.
fn go_other_way(from: Company, to: Company) {
    // What is being tried there must not win once the user has left. Only signing
    // out goes on.
    if with(|w| w.board.waits() || w.board.busy() && (w.board.has_access(from) || !from.signs_in())) == Some(true) {
        give_up(from);
    }
    let known = ui(|u| u.settings.minds.contains_key(to.id())) == Some(true);
    let Some((uses, sheet, keyboard)) = with(|w| {
        // Whoever comes here for the first time keeps the model.
        let old = w.board.view.clone();
        if !known && !w.views.contains_key(&to) && to.models().contains(&old.model.as_str()) {
            let mut new = Mind::new(to).with(&old.model);
            new.effort = Some(old.effort).filter(|e| new.choices().contains(e)).unwrap_or_default();
            w.views.insert(to, new);
        }
        (w.board.now.as_ref().is_none_or(|n| n.company == from), w.board.sheet, w.board.keyboard)
    }) else { return };
    focus(None);
    look_at(to);
    let there = with(|w| w.board.has_access(to)) == Some(true);
    change(|b| b.focus = Some(if !b.sheet { Act::Way(to) } else if there { Act::Use } else if to.signs_in() { Act::SignIn } else { Act::Way(from) }));
    if there && uses && !sheet && to.signs_in() {
        try_out();
    } else if !there && !to.signs_in() && (sheet || !keyboard) {
        focus(Some(Field::Key));
    }
}

fn fetch(model: String) {
    let Some(mind) = with(|w| w.board.view.clone()) else { return };
    let c = mind.company;
    write(Field::Find, "");
    change(|b| b.page_mut(c).news = News::Busy(format!("Downloading {model}\u{2026}")));
    let stop = Arc::new(AtomicBool::new(false));
    let old = with(|w| w.stops.insert(c, stop.clone())).flatten();
    if let Some(old) = old {
        old.store(true, Ordering::Relaxed);
    }
    ask(c, move |tell| {
        let said = std::cell::Cell::new(Instant::now());
        let gb = |n: u64| n as f64 / 1e9;
        let result = models::fetch(&mind, &model, &|there, all| {
            if all > 0 && said.get().elapsed().as_millis() > 250 {
                said.set(Instant::now());
                tell(&format!("Downloading {model}: {:.1} of {:.1} GB", gb(there), gb(all)));
            }
            !stop.load(Ordering::Relaxed)
        });
        Answer::Fetched(model, result)
    });
}

fn load(p: Pack, then: Option<Tongue>) {
    if let Some(link) = ui(|u| u.worker.link.clone()) {
        loads::get(p, then, link);
    }
    refresh();
}

/// "there is no key" is "There is no key."
fn sentence(t: &str) -> String {
    let mut letters = t.trim_end_matches('.').chars();
    letters.next().map_or(String::new(), |f| f.to_uppercase().chain(letters).chain(['.']).collect())
}

/// The plan is used up for now. It comes back by itself, or the user changes
/// what Autumn may take of it.
fn is_limit(e: &anyhow::Error) -> bool {
    e.downcast_ref::<Trouble>().is_some_and(|t| t.kind == Why::Limit && t.company.signs_in())
}

fn told(e: &anyhow::Error) -> String {
    // Beside it there is a button for the rest.
    if let Some(t) = e.downcast_ref::<Trouble>().filter(|_| is_limit(e)) {
        return format!("{} You can also use a key, or another AI.", t.say());
    }
    e.downcast_ref::<Trouble>().map_or_else(|| sentence(&format!("{e:#}")), Trouble::in_settings)
}

/// Threads have found something out.
fn drain() {
    while let Some(Some((c, n, answer))) = with(|w| w.news.1.try_recv().ok()) {
        if with(|w| w.asked.get(&c) == Some(&n)) != Some(true) {
            continue; // something else has been asked since then
        }
        match answer {
            Answer::Word(t) => change(|b| b.page_mut(c).news = News::Busy(t)),
            Answer::Models(Ok(all)) => with_models(c, all),
            Answer::Models(Err(e)) => {
                check_account(c, &e);
                change(|b| {
                    let page = b.page_mut(c);
                    (page.listed, page.limit, page.news) = (false, is_limit(&e), News::Bad(told(&e)));
                });
            }
            Answer::SignedIn(who) => came_back(c, who),
            Answer::SignedOut(result) => {
                let why = result.err().map(|e| told(&e));
                if let Some(why) = why.as_ref().filter(|_| with(|w| w.closed) == Some(true)) {
                    remark(why);
                }
                change(|b| {
                    let page = b.page_mut(c);
                    (page.account, page.news) = (signed_in(), why.map_or(News::Nothing, News::Bad));
                });
                // She must not go on with what is gone.
                if let Some(m) = ui(|u| u.settings.mind()).flatten().filter(|m| m.company == c) {
                    think_with(&m);
                }
                refresh();
                say_news(c);
            }
            Answer::Tried(t, key) => {
                tried(c, *t, key);
                // Whose plan pays matters more, and has just been said.
                if with(|w| w.board.greets) != Some(true) {
                    say_news(c);
                }
            }
            Answer::Fetched(model, Ok(())) => {
                with(|w| {
                    w.stops.remove(&c);
                    if w.board.view.company == c {
                        w.board.view = w.board.view.clone().with(&model);
                    }
                    w.board.page_mut(c).news = News::Nothing;
                });
                look_up(true);
            }
            Answer::Fetched(_, Err(e)) => {
                with(|w| w.stops.remove(&c));
                change(|b| {
                    b.page_mut(c).news = News::Bad(told(&e));
                    b.flash(false);
                });
                say_news(c);
            }
        }
    }
    // Nobody looks at it any more.
    if with(|w| w.closed && !w.board.pages.values().any(|p| matches!(p.news, News::Busy(_)))) == Some(true) {
        take_apart();
    }
}

/// ChatGPT may have signed the user out in the meantime. Then the page offers to
/// sign in again.
fn check_account(c: Company, e: &anyhow::Error) {
    let Some(t) = e.downcast_ref::<Trouble>().filter(|_| c.signs_in()) else { return };
    let who = match t.kind {
        // What is saved is of no use, even if it is still there.
        Why::Key => None,
        Why::NoKey | Why::Told => signed_in(),
        _ => return,
    };
    if who.is_none() {
        change(|b| b.now = b.now.take().filter(|n| n.company != c));
    }
    change(|b| b.page_mut(c).account = who);
    // The keyboard must not be at a button that is gone.
    change(|b| {
        if b.focus.as_ref().is_some_and(|f| !b.has(f)) && b.has(&Act::SignIn) {
            b.focus = Some(Act::SignIn);
        }
    });
}

/// For those who do not see it. Only the last one of these is sure to be heard.
fn announce(text: &str) {
    #[cfg(test)]
    tests::HEARD.with_borrow_mut(|h| h.push(text.into()));
    reader::say(with(|w| w.reader.window()).flatten(), text);
}

/// What came of a question.
fn say_news(c: Company) {
    let told = with(|w| match &w.board.page(c).news {
        News::Good(t) | News::Bad(t) => Some(t.clone()),
        _ => None,
    });
    if let Some(Some(text)) = told {
        announce(&text);
    }
}

fn with_models(c: Company, all: Vec<Model>) {
    with(|w| {
        let b = &mut w.board;
        let fit = |m: &Mind| trial::fitting(m, &all);
        if let Some(v) = w.views.get_mut(&c) {
            *v = fit(v);
        }
        // What is in use stays as it is.
        if b.view.company == c && !b.in_use() {
            b.view = fit(&b.view);
        }
        let page = b.page_mut(c);
        (page.models, page.listed, page.news) = (all, true, News::Nothing);
    });
    change(|_| ());
}

fn tried(c: Company, t: Trial, key: Option<String>) {
    let Trial { mind, models, result } = t;
    if let Some(all) = models {
        with(|w| {
            let page = w.board.page_mut(c);
            (page.models, page.listed) = (all, true);
        });
    }
    let hello = match result {
        Ok(h) => h,
        Err(e) => {
            // The key is right, and some companies show it only once.
            let right = |t: &Trouble| matches!(t.kind, Why::Credit | Why::Limit | Why::Plan | Why::Slow | Why::Busy | Why::Keeps | Why::Model);
            if let Some(key) = key.as_ref().filter(|_| e.downcast_ref().is_some_and(right)) && keys::save(c.id(), &mind.place(), key).is_ok() {
                write(Field::Key, "");
                with(|w| {
                    let page = w.board.page_mut(c);
                    (page.key, page.change) = (Some(keys::hint(key)), false);
                });
            }
            check_account(c, &e);
            let mut why = told(&e);
            // On the sheet there is no list to choose from, so the next one is tried.
            let model = e.downcast_ref::<Trouble>().is_some_and(|t| matches!(t.kind, Why::Model | Why::Keeps));
            let next = with(|w| {
                let b = &mut w.board;
                if !(model && b.sheet && b.view.company == c && c.needs_key()) {
                    return None;
                }
                let all = &b.page(c).models;
                let after = all.iter().position(|m| m.id == mind.model).map_or(0, |i| i + 1);
                b.view = trial::with(&mind, all.get(after)?);
                Some(b.view.title())
            });
            if let Some(Some(name)) = next {
                why = format!("{why} Next tries {name}.");
            }
            if with(|w| w.closed) == Some(true) {
                remark(&why);
            }
            return change(|b| {
                let page = b.page_mut(c);
                (page.limit, page.news) = (is_limit(&e), News::Bad(why));
                b.flash(false);
            });
        }
    };
    if let Some(key) = &key {
        if let Err(e) = keys::save(c.id(), &mind.place(), key) {
            return change(|b| b.page_mut(c).news = News::Bad(sentence(&format!("{e:#}"))));
        }
        write(Field::Key, "");
    }
    let new = with(|w| {
        let page = w.board.page_mut(c);
        if let Some(key) = &key {
            (page.key, page.change) = (Some(keys::hint(key)), false);
        }
        let (good, words) = hello.words();
        (page.limit, page.news) = (false, if good { News::Good(words) } else { News::Bad(words) });
        w.board.flash(good);
        w.views.remove(&c);
        w.board.now.as_ref() != Some(&mind)
    });
    let good = hello.right;
    if new == Some(true) || key.is_some() {
        think_with(&mind);
    }
    if with(|w| w.closed) == Some(true) {
        remark(&format!("It works. From now on, I think with {}.", wingman::wish::who(&mind)));
    }
    refresh();
    // Once, it is told whose plan pays from now on.
    if good && c.signs_in() && with(|w| w.closed) == Some(false) && ui(|u| u.settings.plan_told) != Some(true) {
        save(|s| s.plan_told = true);
        focus(None);
        announce("You're using your ChatGPT plan");
        return change(|b| {
            b.cross();
            (b.greets, b.focus) = (true, Some(Act::GotIt));
        });
    }
    // The next step comes by itself.
    if good && with(|w| w.board.sheet && w.board.view.company == c) == Some(true) {
        perform(Act::Step(1));
    }
}

// ---- What a click does ----

/// Look at another company, with what was chosen for it before.
fn look_at(c: Company) {
    let settings = ui(|u| u.settings.clone()).unwrap_or_default();
    let address = with(|w| {
        let old = w.board.view.clone();
        w.views.insert(old.company, old);
        let now = w.board.now.clone().filter(|n| n.company == c);
        let view = now.or_else(|| w.views.remove(&c)).unwrap_or_else(|| settings.mind_of(c));
        let b = &mut w.board;
        b.cross();
        b.to_top();
        // What has been seen is over. What came in while nobody looked is still
        // to be read.
        let seen = if b.welcome { Some(c) } else { Some(b.view.company).filter(|_| b.detail) };
        if let Some(page) = seen.map(|c| b.page_mut(c)).filter(|p| !matches!(p.news, News::Busy(_))) {
            page.news = News::Nothing;
        }
        b.page_mut(c).change = false;
        b.view = view;
        b.view.address.clone()
    })
    .unwrap_or_default();
    write(Field::Key, "");
    write(Field::Find, "");
    write(Field::Address, if c.may_move() { &address } else { "" });
    change(|b| b.show(&Act::Company(board::tile(c))));
    let model = with(|w| w.board.view.model.clone()).unwrap_or_default();
    change(|b| b.show(&Act::Model(model)));
    if with(|w| w.board.busy()) == Some(false) {
        look_up(false);
    }
}

/// Show it on a page of its own.
fn closer(c: Company) {
    look_at(c);
    change(|b| b.look_closer());
    let model = with(|w| w.board.view.model.clone()).unwrap_or_default();
    change(|b| b.show(&Act::Model(model)));
    inside(c.name());
}

/// Another page has opened, and what has led there is gone. So the keyboard is at
/// the way back, and whoever does not see it hears what it is.
fn inside(name: &str) {
    change(|b| b.focus = Some(Act::Back));
    announce(name);
}

/// Back to all companies, with the one that thinks above them.
fn all_companies() {
    let Some((old, keyboard)) = with(|w| (w.board.view.company, w.board.keyboard)) else { return };
    if let Some(now) = with(|w| w.board.now.as_ref().map(|n| n.company)).flatten() {
        look_at(now);
    }
    change(|b| {
        b.look_at_all();
        b.lay();
        // The keyboard is at what has led there.
        b.look_at(Act::Company(board::tile(old)));
        b.keyboard = keyboard;
    });
}

/// On the sheet something else is chosen while it is being tried. What comes of
/// that does not count any more, but a download goes on.
fn another_one(c: Company) {
    with(|w| {
        if w.board.sheet && !w.stops.contains_key(&c) && matches!(w.board.page(c).news, News::Busy(_)) {
            w.asked.remove(&c);
            w.board.page_mut(c).news = News::Nothing;
        }
    });
}

fn perform(act: Act) {
    let Some((c, used)) = with(|w| {
        w.board.note = None;
        let c = w.board.view.company;
        (c, w.board.now.clone().filter(|n| n.company == c))
    }) else { return };
    let sure = with(|w| std::mem::take(&mut w.board.sure)).flatten();
    if act != Act::Hotkey {
        end_recording(None);
    }
    match act.clone() {
        Act::Close => return close(),
        Act::Quit => return quit(),
        Act::Step(n) => {
            focus(None);
            if n == 1 || n == 2 {
                list_microphones();
                refresh();
            }
            change(|b| {
                b.go_to_step(n);
                b.lay();
                // The keyboard is not on the way on: a second Enter would skip this one.
                b.focus = match n {
                    0 => Some(Act::Company(board::tile(b.now.as_ref().map_or(Company::Plan, |m| m.company)))),
                    1 => Some(Act::Person(b.person)),
                    2 => Some(Act::Replies(b.replies)),
                    _ => b.stops().first().cloned(),
                };
            });
            const CALLED: [&str; 4] = ["Which AI shall think for me?", "Who shall I be?", "How shall we talk?", "Before we begin"];
            announce(CALLED[n.min(3)]);
        }
        Act::Agree => {
            let new = ui(|u| u.settings.agreed) != Some(true);
            if new {
                save(|s| s.agreed = true);
            }
            close();
            if new {
                begin();
            }
            return;
        }
        Act::Cancel => {
            // What comes of a question that is still on its way does not count, unless
            // the user is being signed out. That happens all the same.
            if with(|w| c.signs_in() && w.board.busy() && !w.board.waits() && !w.board.has_access(c)) != Some(true) {
                give_up(c);
            }
            write(Field::Key, "");
            focus(None);
            change(|b| b.set_sheet(false));
            // The keyboard is at what has opened it.
            change(|b| b.focus = Some(Act::Company(board::tile(c))));
        }
        Act::Way(to) if to != c => go_other_way(c, to),
        Act::Way(_) => {}
        Act::SignIn => sign_in(),
        Act::GiveUp => {
            give_up(c);
            change(|b| b.focus = Some(Act::SignIn));
        }
        Act::SignOut if sure != Some(Act::SignOut) => change(|b| b.sure = Some(Act::SignOut)),
        Act::SignOut => {
            sign_out();
            change(|b| b.focus = Some(if b.sheet { Act::Cancel } else { Act::Back }));
        }
        Act::Usage => {
            if let Err(e) = apps::open_page(Company::Plan.page()) {
                change(|b| b.page_mut(Company::Plan).news = News::Bad(sentence(&format!("{e:#}"))));
            }
        }
        Act::GotIt => {
            change(|b| {
                b.cross();
                (b.greets, b.focus) = (false, Some(if b.detail { Act::Back } else { Act::Tab(b.tab) }));
            });
            if with(|w| w.board.welcome) == Some(true) {
                return perform(Act::Step(1));
            }
        }
        Act::Tab(tab) => {
            focus(None);
            // A company stays on show while one looks at something else. A second click
            // leads back to all of them.
            if tab == Tab::Mind && with(|w| w.board.tab == Tab::Mind && w.board.detail) == Some(true) {
                all_companies();
                change(|b| b.focus = Some(Act::Tab(tab)));
            }
            if tab == Tab::Replies {
                list_microphones();
                refresh();
            }
            if tab == Tab::Past {
                change(|b| {
                    b.today = history::today();
                    b.set_past(history::read());
                });
            }
            change(|b| b.turn(tab));
            if tab.parent() != tab {
                inside(tab.looks().0);
            }
        }
        Act::Back if with(|w| w.board.tab == Tab::Mind) == Some(true) => {
            focus(None);
            all_companies();
        }
        Act::Back => change(|b| {
            let from = b.tab;
            b.turn(from.parent());
            // The keyboard is at what has led there.
            b.focus = Some(Act::Tab(from));
        }),
        Act::Current => {
            if let Some(c) = with(|w| w.board.now.as_ref().map(|n| n.company)).flatten() {
                focus(None);
                closer(c);
            }
        }
        Act::Microphones => change(|b| b.unfolded = !b.unfolded),
        Act::Company(c) => {
            focus(None);
            let c = with(|w| w.board.way_of(c)).unwrap_or(c);
            if with(|w| w.board.welcome) == Some(false) {
                closer(c);
            } else {
                look_at(c);
                change(|b| {
                    b.set_sheet(true);
                    b.focus = Some(if b.waits() { Act::GiveUp } else if c.signs_in() && !b.has_access(c) { Act::SignIn } else { Act::Use });
                });
                if c.needs_key() && !c.signs_in() && with(|w| w.board.page(c).key.is_none()) == Some(true) {
                    focus(Some(Field::Key));
                }
            }
        }
        Act::Field(f) => focus(Some(f)),
        Act::Paste => {
            focus(Some(Field::Key));
            if let Some(edit) = edit_of(Field::Key) {
                unsafe { SendMessageW(edit, WM_PASTE, None, None) };
            }
            read(Field::Key);
        }
        Act::Change => {
            change(|b| b.page_mut(c).change = true);
            focus(Some(Field::Key));
        }
        Act::Remove if sure != Some(Act::Remove) => change(|b| b.sure = Some(Act::Remove)),
        Act::Remove => match keys::remove(c.id()) {
            Ok(()) => {
                with(|w| {
                    let page = w.board.page_mut(c);
                    (page.key, page.news) = (None, News::Nothing);
                });
                // She must not go on with a key that is gone.
                let was = used.is_some();
                if let Some(m) = used {
                    think_with(&m);
                }
                refresh();
                // Their plan costs nothing more, so she goes on with that.
                if let Some(plan) = c.twin().filter(|p| was && with(|w| w.board.has_access(*p)) == Some(true)) {
                    go_other_way(c, plan);
                }
            }
            Err(e) => change(|b| b.page_mut(c).news = News::Bad(sentence(&format!("{e:#}")))),
        },
        Act::Page => {
            // When they come back with the key, it can be pasted at once.
            if c.may_have_key() {
                with(|w| w.back_to = Some(Field::Key));
                focus(Some(Field::Key));
            }
            if let Err(e) = apps::open_page(c.page()) {
                change(|b| b.page_mut(c).news = News::Bad(sentence(&format!("{e:#}"))));
            }
        }
        Act::Model(id) => {
            another_one(c);
            let Some((mind, used, ready)) = with(|w| {
                let b = &mut w.board;
                let mind = match b.page(c).models.iter().find(|m| m.id == id) {
                    Some(m) => trial::with(&b.view, m),
                    None => b.view.clone().with(&id),
                };
                b.view = mind.clone();
                let page = b.page_mut(c);
                if !matches!(page.news, News::Busy(_)) {
                    page.news = News::Nothing;
                }
                let saved = b.has_access(c);
                (mind, b.in_use() && !b.sheet, saved && b.is_ready())
            }) else { return };
            if with(|w| !w.board.typed(Field::Find).is_empty()) == Some(true) {
                write(Field::Find, "");
                change(|b| b.show(&Act::Model(id)));
            }
            if used {
                think_with(&mind);
                refresh();
            } else if ready && c != Company::OpenAi && with(|w| w.board.sheet) == Some(false) {
                // With a key for ChatGPT, only the button below begins to use up credit.
                try_out();
            }
        }
        Act::Effort(e) => {
            another_one(c);
            let used = with(|w| {
                w.board.view.effort = e;
                // With this one, it has not been tried yet.
                let sheet = w.board.sheet;
                let page = w.board.page_mut(c);
                if sheet && !matches!(page.news, News::Busy(_)) {
                    page.news = News::Nothing;
                }
                (w.board.in_use() && !w.board.sheet).then(|| w.board.view.clone())
            });
            if let Some(Some(mind)) = used {
                think_with(&mind);
                refresh();
            }
        }
        // It answers, but does not keep to her rules, and is good enough for the user.
        Act::Use if with(|w| w.board.sheet && w.board.in_use() && w.board.typed(Field::Key).trim().is_empty() && w.board.page(c).news == News::Bad(trial::Hello { seconds: 0.0, right: false }.words().1)) == Some(true) => return perform(Act::Step(1)),
        Act::Use => try_out(),
        Act::Again => look_up(true),
        Act::Fetch(model) => fetch(model),
        Act::Switch(s) => {
            match s {
                Switch::Listen => choose(Choice::Listen),
                Switch::Autostart => {
                    if let Err(e) = guard::start_with_windows(!guard::starts_with_windows()) {
                        crate::alert(&format!("Windows did not accept this: {e:#}"));
                    }
                }
                Switch::Ahead => {
                    save(|s| s.ahead = !s.ahead);
                    ui(|u| u.send(crate::Command::Ahead(u.settings.ahead)));
                }
            }
            refresh();
        }
        Act::Microphone(id) => {
            use_microphone(&id);
            refresh();
        }
        // Saving also shows it here.
        Act::Replies(r) => choose(Choice::Replies(r)),
        Act::Person(p) => remark(&crate::take_voice(p)),
        Act::Mood(t) => remark(&crate::take_mood(t)),
        Act::Tongue(t) if Pack::of(t).is_there() => match crate::take_tongue(t) {
            Ok(said) | Err(said) => remark(&said),
        },
        // How large that is stands beside it.
        Act::Tongue(t) => load(Pack::of(t), Some(t)),
        Act::Load(p) => load(p, None),
        Act::Halt(p) => {
            loads::stop(p);
            refresh();
        }
        Act::Look(look) => save(|s| s.look = look.id().into()),
        Act::Pace(p) => {
            save(|s| s.set_pace(p));
            hand::set_pace(p);
        }
        Act::Hotkey => begin_recording(),
        Act::Middle => {
            save(|s| (s.place, s.screen) = (None, String::new()));
            layout();
        }
        Act::Note(n) if sure.as_ref() != Some(&Act::Note(n.clone())) => change(|b| b.sure = Some(Act::Note(n))),
        Act::Note(n) => {
            if let Err(e) = store::drop_note(&n) {
                crate::alert(&format!("This could not be deleted: {e:#}"));
            }
            change(|b| b.cross());
            refresh();
        }
        Act::Memory | Act::File => {
            let file = if act == Act::Memory { store::memory_file() } else { store::history_file() };
            if let Some(Err(e)) = file.map(|p| apps::open_path(&p.to_string_lossy())) {
                crate::alert(&format!("The file could not be opened: {e:#}"));
            }
        }
        Act::Past(i) => change(|b| b.unfold(i)),
        Act::Copy(i) => {
            let text = with(|w| w.board.past(i).map(|e| [e.asked.as_str(), e.answer.as_str()].join("\n").trim().to_string())).flatten();
            copy(&text.unwrap_or_default());
            change(|b| b.note = Some((Act::Copy(i), String::new())));
        }
        Act::Clear if sure != Some(Act::Clear) => change(|b| b.sure = Some(Act::Clear)),
        Act::Clear => {
            if let Err(e) = store::clear_history() {
                crate::alert(&format!("This could not be deleted: {e:#}"));
            }
            change(|b| {
                b.cross();
                b.set_past(history::read());
            });
        }
        Act::Forget => {
            choose(Choice::Fresh);
            change(|b| b.note = Some((Act::Forget, "Forgotten. We begin again.".into())));
        }
        Act::Part(i) => {
            if let Some(Err(e)) = MADE_WITH.get(i).map(|m| apps::open_page(m.2)) {
                crate::alert(&format!("The page could not be opened: {e:#}"));
            }
        }
        Act::Home | Act::Site | Act::Coffee | Act::Report => {
            let page = match act {
                Act::Home => Some(PAGE.into()),
                Act::Site => Some(SITE.into()),
                Act::Coffee => Some(COFFEE.into()),
                _ => report(),
            };
            if let Err(e) = page.map_or_else(apps::open_mail, |p| apps::open_page(&p)) {
                crate::alert(&format!("The page could not be opened: {e:#}"));
            }
        }
        // These are only in the menu.
        Act::Open | Act::Stop | Act::Settings => {}
    }
    change(|_| ());
}

/// Windows copies it out of a field that nobody sees.
fn copy(text: &str) {
    let Some(hwnd) = with(|w| w.layer.handle()) else { return };
    unsafe {
        let style = WS_CHILD | WINDOW_STYLE(ES_MULTILINE as u32);
        if let Ok(edit) = CreateWindowExW(WINDOW_EX_STYLE(0), w!("EDIT"), &HSTRING::from(text.replace('\n', "\r\n")), style, 0, 0, 1, 1, Some(hwnd), None, None, None) {
            SendMessageW(edit, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
            SendMessageW(edit, WM_COPY, None, None);
            let _ = DestroyWindow(edit);
        }
    }
}

// ---- Another shortcut ----

fn begin_recording() {
    if with(|w| w.board.recording) == Some(true) {
        return end_recording(None);
    }
    // Otherwise the old keys would open the pill.
    if let Some(bar) = ui(|u| u.bar) {
        let _ = unsafe { UnregisterHotKey(Some(bar), 1) };
    }
    focus(None);
    change(|b| (b.recording, b.hotkey_news) = (true, News::Nothing));
}

/// These keys, or the old ones again.
fn end_recording(new: Option<String>) {
    if with(|w| std::mem::take(&mut w.board.recording)) != Some(true) {
        return;
    }
    let Some((bar, old)) = ui(|u| (u.bar, u.settings.hotkey.clone())) else { return };
    let news = match new {
        Some(new) if register_hotkey(bar, &new) => {
            save(|s| s.hotkey = new);
            News::Good("Done. Press these keys when you want to type.".into())
        }
        other => {
            let ok = register_hotkey(bar, &old);
            ui(|u| u.hotkey_ok = ok);
            if other.is_some() { News::Bad("Another program uses these keys already. Please try others.".into()) } else { News::Nothing }
        }
    };
    if matches!(news, News::Good(_)) {
        ui(|u| u.hotkey_ok = true);
    }
    tray::show(NIM_MODIFY);
    refresh();
    change(|b| b.hotkey_news = news);
}

fn held(k: VIRTUAL_KEY) -> bool {
    unsafe { GetKeyState(k.0 as i32) < 0 }
}

fn record(key: VIRTUAL_KEY) {
    if matches!(key, VK_CONTROL | VK_SHIFT | VK_MENU | VK_LWIN | VK_RWIN | VK_LCONTROL | VK_RCONTROL | VK_LSHIFT | VK_RSHIFT | VK_LMENU | VK_RMENU) {
        return;
    }
    if key == VK_ESCAPE {
        return end_recording(None);
    }
    let holds = [("ctrl", held(VK_CONTROL)), ("alt", held(VK_MENU)), ("shift", held(VK_SHIFT)), ("win", held(VK_LWIN) || held(VK_RWIN))];
    match shortcut(&holds, input::key_name(key)) {
        Ok(keys) => end_recording(Some(keys)),
        Err(why) => change(|b| b.hotkey_news = News::Bad(why.into())),
    }
}

/// The keys as they are written in the settings, unless people need them for
/// something else.
fn shortcut(holds: &[(&str, bool)], key: Option<String>) -> Result<String, &'static str> {
    let Some(key) = key else { return Err("I don't know this key. Please try another one.") };
    let mut all: Vec<&str> = holds.iter().filter(|h| h.1).map(|h| h.0).collect();
    let is_f = key.len() > 1 && key[1..].bytes().all(|b| b.is_ascii_digit());
    if all.iter().all(|h| *h == "shift") && !is_f {
        return Err("Please hold Ctrl or Alt as well, or you could not type this key any more.");
    }
    let plain = all == ["ctrl"] && !is_f && key != "space";
    if plain || (all == ["alt"] && matches!(key.as_str(), "f4" | "tab")) {
        return Err("Other programs need these keys. Please hold Shift as well.");
    }
    all.push(&key);
    Ok(all.join("+"))
}

// ---- Keys and the mouse ----

/// A key that means something here. True if it needs nobody else.
pub fn key(msg: &MSG) -> bool {
    if !matches!(msg.message, WM_KEYDOWN | WM_SYSKEYDOWN) {
        return false;
    }
    let Some(Some((recording, field))) = with(|w| (msg.hwnd == w.layer.handle() || w.edits.contains(&msg.hwnd)).then_some((w.board.recording, w.board.field))) else { return false };
    let key = VIRTUAL_KEY(msg.wParam.0 as u16);
    if recording {
        record(key);
        return true;
    }
    if msg.message == WM_SYSKEYDOWN || held(VK_CONTROL) {
        return false;
    }
    let again = msg.lParam.0 & 1 << 30 != 0;
    let step = |back: bool| {
        let focused = with(|w| w.board.arrow(back)).flatten();
        change(|_| ());
        // All of these can be undone in the same way, so it happens at once.
        if let Some(act @ (Act::Tab(_) | Act::Replies(_) | Act::Look(_) | Act::Pace(_) | Act::Effort(_))) = focused {
            perform(act);
        }
    };
    match key {
        // Held down, it would press what has just appeared, and so undo what it has done.
        VK_RETURN if again => {}
        VK_SPACE if again && field.is_none() => {}
        VK_ESCAPE if field == Some(Field::Find) && with(|w| !w.board.typed(Field::Find).is_empty()) == Some(true) => {
            write(Field::Find, "");
            change(|b| b.caret = (0, 0));
        }
        VK_ESCAPE if with(|w| w.board.greets) == Some(true) => perform(Act::GotIt),
        VK_ESCAPE if with(|w| w.board.waits() && (w.board.sheet || w.board.detail && w.board.tab == Tab::Mind)) == Some(true) => perform(Act::GiveUp),
        VK_ESCAPE if with(|w| w.board.welcome && w.board.sheet) == Some(true) => perform(Act::Cancel),
        VK_ESCAPE if with(|w| w.board.is_inner() && !w.board.welcome) == Some(true) => perform(Act::Back),
        VK_ESCAPE => close(),
        VK_TAB => {
            change(|b| b.next(held(VK_SHIFT)));
            focus(match with(|w| w.board.focus.clone()).flatten() {
                Some(Act::Field(f)) => {
                    select(f, 0, -1);
                    Some(f)
                }
                _ => None,
            });
        }
        VK_RETURN => match field {
            // The model has been chosen with the Enter before this one.
            Some(Field::Find) if with(|w| w.board.sheet && w.board.typed(Field::Find).trim().is_empty()) == Some(true) => perform(Act::Use),
            // Without a word in it, the first of the list is nobody's wish.
            Some(Field::Find) if with(|w| w.board.typed(Field::Find).trim().is_empty()) == Some(true) => {}
            Some(Field::Find) => {
                let found = with(|w| w.board.found());
                if let Some(m) = found.and_then(|f| f.into_iter().next()) {
                    let new = c_fetches(&m);
                    perform(if new { Act::Fetch(m.id) } else { Act::Model(m.id) });
                }
            }
            Some(_) => perform(Act::Use),
            None => press(),
        },
        VK_SPACE if field.is_none() => press(),
        VK_DOWN if field == Some(Field::Find) => {
            focus(None);
            if let Some(m) = with(|w| w.board.found().into_iter().next()).flatten() {
                change(|b| b.look_at(Act::Model(m.id)));
            }
        }
        VK_PRIOR | VK_NEXT => {
            with(|w| {
                let (x, y) = w.board.size();
                w.board.wheel(x * 0.7, y * 0.6, if key == VK_PRIOR { 3.0 } else { -3.0 });
                w.board.stir();
            });
            wake();
        }
        VK_UP if field.is_none() => step(true),
        VK_DOWN if field.is_none() => step(false),
        VK_LEFT if field.is_none() => step(true),
        VK_RIGHT if field.is_none() => step(false),
        _ => return false,
    }
    true
}

/// Ollama has to get this one first.
fn c_fetches(m: &Model) -> bool {
    with(|w| w.board.view.company == Company::Ollama && !w.board.page(Company::Ollama).models.iter().any(|p| p.id == m.id)) == Some(true)
}

/// The keyboard presses what it has gone to.
fn press() {
    let act = with(|w| w.board.focus.clone().filter(|f| w.board.keyboard && w.board.has(f))).flatten();
    if let Some(act) = act {
        perform(act);
    }
}

/// Where the mouse is on the window.
fn place(lp: LPARAM) -> (f32, f32) {
    let (x, y) = (i32::from(lp.0 as u16 as i16), i32::from((lp.0 >> 16) as u16 as i16));
    with(|w| w.board.place(x, y)).unwrap_or_default()
}

fn mouse_moves(hwnd: HWND, lp: LPARAM) {
    let (x, y) = place(lp);
    let Some((new, track, drag)) = with(|w| {
        let act = w.board.act_at(x, y);
        let new = w.board.hover != act;
        w.board.hover = act;
        let drag = w.drag.map(|(f, from)| (f, from, w.board.letter(f, x)));
        (new, !std::mem::replace(&mut w.tracked, true), drag)
    }) else { return };
    if track {
        let _ = unsafe { TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 }) };
    }
    if let Some((f, from, to)) = drag {
        select(f, from, to as isize);
    }
    if new {
        with(|w| w.board.stir());
        wake();
    }
}

fn mouse_down(hwnd: HWND, lp: LPARAM, twice: bool) {
    let (x, y) = place(lp);
    unsafe { SetCapture(hwnd) };
    let act = with(|w| {
        let b = &mut w.board;
        // The second press of a double click may meet something that has just
        // appeared, such as the next step.
        b.pressed = b.act_at(x, y).filter(|a| !twice || w.first.as_ref() == Some(a));
        w.first = b.pressed.clone();
        (b.keyboard, b.focus) = (false, b.pressed.clone());
        b.pressed.clone()
    })
    .flatten();
    if let Some(Act::Field(f)) = act {
        focus(Some(f));
        let at = with(|w| w.board.letter(f, x)).unwrap_or(0);
        if twice {
            select(f, 0, -1);
        } else {
            with(|w| w.drag = Some((f, at)));
            select(f, at, at as isize);
        }
    }
    change(|_| ());
}

fn mouse_up(lp: LPARAM) {
    let (x, y) = place(lp);
    let _ = unsafe { ReleaseCapture() };
    let act = with(|w| {
        w.drag = None;
        let pressed = w.board.pressed.take();
        pressed.filter(|p| w.board.act_at(x, y).as_ref() == Some(p))
    })
    .flatten();
    change(|_| ());
    match act {
        Some(Act::Field(_)) | None => {}
        Some(act) => perform(act),
    }
}

fn pointer() -> bool {
    let act = with(|w| w.board.hover.clone()).flatten();
    let which = match act {
        Some(Act::Field(_)) => IDC_IBEAM,
        Some(Act::Page | Act::Usage | Act::Part(_) | Act::Home | Act::Site | Act::Coffee | Act::Report) => IDC_HAND,
        _ => IDC_ARROW,
    };
    unsafe {
        let Ok(cursor) = LoadCursorW(None, which) else { return false };
        SetCursor(Some(cursor));
    }
    true
}

pub unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let usual = || unsafe { DefWindowProcW(hwnd, msg, wp, lp) };
    match msg {
        WM_NEWS => drain(),
        WM_TIMER if wp.0 == MOVE_TIMER => tick(),
        WM_TIMER if wp.0 == LOOK_TIMER => {
            let waits = with(|w| {
                let (b, c) = (&w.board, w.board.view.company);
                // A half-typed address may be somebody else's.
                let still = w.moved.elapsed() > Duration::from_millis(1500);
                let there = if b.welcome { b.sheet } else { b.tab == Tab::Mind && b.detail };
                still && !w.closed && there && c.is_local() && !b.page(c).listed && !b.busy()
            });
            if waits == Some(true) {
                look_up(false);
            }
        }
        WM_NCHITTEST => {
            let (x, y) = (i32::from(lp.0 as u16 as i16), i32::from((lp.0 >> 16) as u16 as i16));
            let head = with(|w| {
                let (x, y) = w.board.place(x - w.at.x, y - w.at.y);
                w.board.is_head(x, y)
            });
            return LRESULT(if head == Some(true) { HTCAPTION } else { HTCLIENT } as isize);
        }
        // The user drags it, or Windows puts it somewhere else.
        WM_WINDOWPOSCHANGED => {
            let p = unsafe { &*(lp.0 as *const WINDOWPOS) };
            if !p.flags.contains(SWP_NOMOVE) && !unsafe { IsIconic(hwnd) }.as_bool() {
                with(|w| w.at = POINT { x: p.x, y: p.y });
            }
            return usual();
        }
        WM_DPICHANGED => {
            let to = unsafe { &*(lp.0 as *const RECT) };
            let (scale, size, _) = room(((to.left + to.right) / 2, (to.top + to.bottom) / 2));
            with(|w| {
                w.at = POINT { x: to.left, y: to.top };
                w.board.fit(scale, size);
            });
            paint();
        }
        WM_DISPLAYCHANGE => {
            let middle = with(|w| (w.at.x + w.board.points().0 as i32 / 2, w.at.y + w.board.points().1 as i32 / 2));
            if let Some(at) = middle {
                center(at);
                wake();
            }
        }
        WM_MOUSEMOVE => mouse_moves(hwnd, lp),
        WM_MOUSELEAVE => {
            with(|w| {
                (w.tracked, w.board.hover) = (false, None);
                w.board.stir();
            });
            wake();
        }
        WM_LBUTTONDOWN => mouse_down(hwnd, lp, false),
        WM_LBUTTONDBLCLK => mouse_down(hwnd, lp, true),
        WM_LBUTTONUP => mouse_up(lp),
        WM_MOUSEWHEEL => {
            let (x, y) = (i32::from(lp.0 as u16 as i16), i32::from((lp.0 >> 16) as u16 as i16));
            let turned = f32::from((wp.0 >> 16) as u16 as i16) / WHEEL_DELTA as f32;
            with(|w| {
                let (x, y) = w.board.place(x - w.at.x, y - w.at.y);
                w.board.wheel(x, y, turned);
                w.board.stir();
            });
            wake();
        }
        WM_SETCURSOR if lp.0 as u32 & 0xFFFF == HTCLIENT && pointer() => return LRESULT(1),
        WM_COMMAND => {
            let field = FIELDS.get((wp.0 & 0xFFFF).wrapping_sub(1)).copied();
            match (field, (wp.0 >> 16) as u32) {
                (Some(f), EN_SETFOCUS) => {
                    with(|w| (w.board.field, w.board.focus) = (Some(f), Some(Act::Field(f))));
                    read(f);
                    change(|b| b.begin_blink());
                }
                (Some(f), EN_KILLFOCUS) => change(|b| b.field = b.field.filter(|n| *n != f)),
                (Some(f), EN_CHANGE) => read(f),
                _ => {}
            }
        }
        WM_ACTIVATE => {
            if wp.0 & 0xFFFF == 0 {
                with(|w| w.back_to = w.board.field);
                end_recording(None);
            }
            return usual();
        }
        WM_SETFOCUS => {
            let back = with(|w| w.back_to.take()).flatten();
            if back.is_some() {
                focus(back);
            }
        }
        WM_CLOSE => close(),
        WM_GETOBJECT if reader::is_asked(lp) => {
            let root = with(|w| w.reader.ask());
            tell_reader();
            return root.map_or_else(usual, |r| reader::answer(hwnd, wp, lp, &r));
        }
        reader::WM_PRESS => {
            if let Some(act) = with(|w| w.reader.act(wp)).flatten() {
                perform(act);
            }
        }
        WM_DESTROY => reader::leave(hwnd),
        WM_SIZE => wake(), // it may come back from the taskbar
        // Windows may be light now instead of dark, or stand still.
        WM_SETTINGCHANGE => {
            if let Some(look) = ui(|u| u.settings.look()) {
                follow(look);
            }
        }
        _ => return usual(),
    }
    LRESULT(0)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use wingman::person::{self, Mood, Person};
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
    use windows::Win32::UI::Accessibility::*;

    thread_local! {
        /// What was said to the user, and to screen readers.
        pub static HEARD: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn CreateDesktopW(name: PCWSTR, device: *const u16, mode: *const u16, flags: u32, access: u32, security: *const u16) -> *mut u16;
        fn SetThreadDesktop(desktop: *mut u16) -> BOOL;
    }

    /// The windows of this thread open where nobody sees them.
    pub fn go_to_another_desktop() {
        const ALL: u32 = 0x1000_0000;
        // Each program of tests has one of its own, so that several can run at once.
        let name = HSTRING::from(format!("AutumnTests{}", std::process::id()));
        let desktop = unsafe { CreateDesktopW(PCWSTR(name.as_ptr()), std::ptr::null(), std::ptr::null(), 0, ALL, std::ptr::null()) };
        assert!(!desktop.is_null() && unsafe { SetThreadDesktop(desktop) }.as_bool(), "without that, the user would see them");
    }

    pub fn register(name: PCWSTR, proc: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT) {
        let class = WNDCLASSW { style: CS_DBLCLKS, lpfnWndProc: Some(proc), hInstance: unsafe { GetModuleHandleW(None) }.unwrap().into(), lpszClassName: name, ..Default::default() };
        assert!(unsafe { RegisterClassW(&class) } != 0 || unsafe { GetLastError() } == ERROR_CLASS_ALREADY_EXISTS);
    }

    /// Everything that waits for the window of this thread.
    fn pump() {
        let mut msg = MSG::default();
        while unsafe { PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE) }.as_bool() {
            unsafe {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }

    /// Until everything has come to rest.
    fn settle() {
        let start = Instant::now();
        while with(|w| w.rate).is_some_and(|r| r == FRAME) {
            assert!(start.elapsed() < Duration::from_secs(9), "it never comes to rest");
            pump();
        }
    }

    /// The window where nobody sees it, with files that do not belong to anybody.
    fn hidden() -> HWND {
        assert!(store::folder().unwrap().join("for-tests").is_file(), "this must not touch the files of the user");
        go_to_another_desktop();
        register(CLASS, proc);
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        build((0, 0), Mind::new(Company::Claude), Look::Dark).unwrap()
    }

    #[test]
    fn a_shortcut_leaves_typing_alone() {
        let keys = |held: &[&str], key: &str| shortcut(&["ctrl", "alt", "shift", "win"].map(|k| (k, held.contains(&k))), Some(key.to_string()));
        assert_eq!(keys(&["ctrl", "shift"], "space").unwrap(), "ctrl+shift+space");
        assert_eq!(keys(&["alt"], "a").unwrap(), "alt+a");
        assert_eq!((keys(&[], "f9").unwrap(), keys(&["shift"], "f12").unwrap()), ("f9".into(), "shift+f12".into()));
        assert!(keys(&[], "a").is_err() && keys(&["shift"], "space").is_err() && keys(&[], "f").is_err());
        assert!(shortcut(&[], None).is_err());
        for k in ["ctrl+shift+space", "alt+a", "f9", "shift+f12"] {
            assert!(input::parse_keys(k).is_ok(), "{k}");
        }
    }

    fn click(act: &Act) {
        let (hwnd, a, scale, size, points) = with(|w| {
            let b = &w.board;
            (w.layer.handle(), b.items.iter().find(|i| i.act.as_ref() == Some(act)).map(|i| i.area), b.scale(), b.size(), b.points())
        }).unwrap();
        let a = a.unwrap_or_else(|| panic!("{act:?} is not there"));
        let at = |v: f32, size: f32, points: usize| ((points as f32 - size * scale) / 2.0 + v * scale) as i32;
        let lp = LPARAM(((at(a.1 + a.3 / 2.0, size.1, points.1) << 16) | at(a.0 + a.2 / 2.0, size.0, points.0) & 0xFFFF) as isize);
        [WM_MOUSEMOVE, WM_LBUTTONDOWN, WM_LBUTTONUP].into_iter().for_each(|m| _ = unsafe { SendMessageW(hwnd, m, None, Some(lp)) });
        settle();
    }

    fn press(k: VIRTUAL_KEY) {
        let at = with(|w| w.board.field.map_or(w.layer.handle(), |f| w.edits[f as usize])).unwrap();
        assert!(key(&MSG { hwnd: at, message: WM_KEYDOWN, wParam: WPARAM(k.0 as usize), ..Default::default() }), "{k:?}");
        settle();
    }

    /// A key that perhaps means nothing here.
    fn press_any(k: VIRTUAL_KEY) {
        let at = with(|w| w.board.field.map_or(w.layer.handle(), |f| w.edits[f as usize])).unwrap();
        key(&MSG { hwnd: at, message: WM_KEYDOWN, wParam: WPARAM(k.0 as usize), ..Default::default() });
        pump();
    }

    fn type_in(f: Field, text: &str) {
        text.encode_utf16().for_each(|c| _ = unsafe { SendMessageW(edit_of(f).unwrap(), WM_CHAR, Some(WPARAM(c as usize)), None) });
    }

    /// Nothing goes out here: what a company would say is made up.
    #[test]
    #[ignore = "opens windows, on a desktop that nobody sees"]
    fn the_first_start_goes_step_by_step() {
        hidden();
        change(|b| b.welcome = true);
        paint();
        settle();
        let state = || with(|w| (w.board.step, w.board.sheet, w.board.view.company, w.board.field)).unwrap();
        // ChatGPT asks for the plan first, and for a key only if somebody wants that.
        click(&Act::Company(Company::Plan));
        assert_eq!((state(), with(|w| w.board.focus.clone()).flatten()), ((0, true, Company::Plan, None), Some(Act::SignIn)));
        // A click on a company asks for its key, and one can type at once.
        click(&Act::Way(Company::OpenAi));
        assert_eq!(state(), (0, true, Company::OpenAi, Some(Field::Key)));
        assert!(with(|w| w.board.is_ready()) == Some(false), "there is no key yet");
        type_in(Field::Key, "sk-1");
        assert!(with(|w| w.board.is_ready()) == Some(true));
        // The next stop after the key is not the way to the page of the company.
        press(VK_TAB);
        assert_eq!(with(|w| w.board.focus.clone()).flatten(), Some(Act::Use));
        // What is behind the sheet cannot be clicked.
        let hidden = with(|w| {
            let b = &w.board;
            let at = |act: Act| b.items.iter().find(|i| i.act.as_ref() == Some(&act)).map(|i| (i.area.0 + i.area.2 / 2.0, i.area.1 + i.area.3 / 2.0)).unwrap();
            [Act::Step(1), Act::Close, Act::Company(Company::Claude)].map(|a| { let (x, y) = at(a.clone()); b.act_at(x, y) != Some(a) })
        });
        assert_eq!(hidden, Some([true; 3]));
        // The keyboard stays on the sheet.
        for _ in 0..12 {
            press(VK_TAB);
            let at = with(|w| w.board.focus.clone()).flatten();
            assert!(!matches!(at, None | Some(Act::Company(_) | Act::Step(_) | Act::Close)), "{at:?}");
        }
        press(VK_ESCAPE);
        assert_eq!((state(), with(|w| w.board.typed(Field::Key).len())), ((0, false, Company::OpenAi, None), Some(0)), "the half-typed key is gone");
        assert_eq!(with(|w| w.board.focus.clone()).flatten(), Some(Act::Company(Company::Plan)));
        // An answer that comes after that changes nothing, and nor does a bad one.
        let hello = |c: Company, result| Answer::Tried(Box::new(Trial { mind: Mind::new(c).with("some"), models: None, result }), None);
        let answer = |c: Company, n: u64, a: Answer| {
            with(|w| w.news.0.send((c, n, a)).unwrap());
            drain();
            settle();
        };
        answer(Company::OpenAi, 1, hello(Company::OpenAi, Ok(trial::Hello { seconds: 1.0, right: true })));
        assert_eq!(state().0, 0);
        click(&Act::Company(Company::LmStudio));
        assert_eq!(state(), (0, true, Company::LmStudio, None));
        // Neither the arrows nor Enter reach what is behind it.
        with(|w| w.board.keyboard = true);
        [VK_DOWN, VK_RETURN, VK_RIGHT, VK_RETURN].into_iter().for_each(press_any);
        assert_eq!(state(), (0, true, Company::LmStudio, None));
        // With the search empty, Enter does not choose the first of the list.
        with(|w| {
            let model = |id: &str| Model { id: id.into(), ..models::known(Company::Claude)[0].clone() };
            let page = w.board.page_mut(Company::LmStudio);
            (page.models, page.listed) = (["one", "two", "gemma"].map(model).to_vec(), true);
        });
        change(|_| ());
        type_in(Field::Find, "gemma");
        focus(Some(Field::Find));
        press(VK_RETURN);
        assert_eq!(with(|w| w.board.view.model.clone()).as_deref(), Some("gemma"));
        with(|w| w.board.page_mut(Company::LmStudio).news = News::Busy("One moment".into()));
        press_any(VK_RETURN);
        assert_eq!(with(|w| w.board.view.model.clone()).as_deref(), Some("gemma"));
        let ask = |n| with(|w| w.asked.insert(Company::LmStudio, n));
        ask(901);
        answer(Company::LmStudio, 901, hello(Company::LmStudio, Err(anyhow::anyhow!("it is not there"))));
        assert!(state().1 && with(|w| matches!(w.board.page(Company::LmStudio).news, News::Bad(_))) == Some(true));
        // Another model that is chosen in the meantime is not passed over.
        ask(905);
        with(|w| w.board.page_mut(Company::LmStudio).news = News::Busy("One moment".into()));
        perform(Act::Model("two".into()));
        answer(Company::LmStudio, 905, hello(Company::LmStudio, Ok(trial::Hello { seconds: 1.0, right: true })));
        assert_eq!((state().0, with(|w| w.board.view.model.clone()).as_deref()), (0, Some("two")));
        // Cancel ends a download.
        let stop = Arc::new(AtomicBool::new(false));
        with(|w| w.stops.insert(Company::LmStudio, stop.clone()));
        perform(Act::Cancel);
        assert!(stop.load(Ordering::Relaxed) && !state().1);
        click(&Act::Company(Company::LmStudio));
        // It works, so the next step comes by itself, and then the last one.
        ask(902);
        answer(Company::LmStudio, 902, hello(Company::LmStudio, Ok(trial::Hello { seconds: 1.0, right: true })));
        assert_eq!((state().0, state().1), (1, false));
        // A double click goes on by one step, and does not agree to anything.
        click(&Act::Step(2));
        click(&Act::Step(3));
        let (agree, twice) = with(|w| {
            let a = w.board.items.iter().find(|i| i.act == Some(Act::Agree)).map(|i| i.area).unwrap();
            let (scale, size, points) = (w.board.scale(), w.board.size(), w.board.points());
            let at = |v: f32, size: f32, points: usize| ((points as f32 - size * scale) / 2.0 + v * scale) as i32;
            let (x, y) = (a.0 + a.2 / 2.0, a.1 + a.3 / 2.0);
            (w.board.act_at(x, y), LPARAM(((at(y, size.1, points.1) << 16) | at(x, size.0, points.0) & 0xFFFF) as isize))
        }).unwrap();
        assert_eq!(agree, Some(Act::Agree));
        let h = with(|w| w.layer.handle()).unwrap();
        [WM_LBUTTONDBLCLK, WM_LBUTTONUP].into_iter().for_each(|m| _ = unsafe { SendMessageW(h, m, None, Some(twice)) });
        assert_eq!((state().0, with(|w| w.closed)), (3, Some(false)));
        click(&Act::Step(2));
        click(&Act::Step(1));
        click(&Act::Step(0));
        assert_eq!(state().0, 0);
        with(|w| w.board.welcome = false);
        close();
    }

    /// The browser, OpenAI and the model are made up here, too.
    #[test]
    #[ignore = "opens windows, on a desktop that nobody sees"]
    fn signs_in_with_chatgpt() {
        const PLAN: Company = Company::Plan;
        const KEY: Company = Company::OpenAi;
        hidden();
        change(|b| b.now = Some(Mind::new(Company::Claude)));
        paint();
        settle();
        let page = |c: Company| with(|w| w.board.page(c)).unwrap();
        let at = || with(|w| w.board.focus.clone()).flatten();
        let answer = |c: Company, a: Answer| {
            with(|w| w.news.0.send((c, w.asked[&c], a)).unwrap());
            drain();
            pump();
        };
        // What a trial has found out. Nobody has really been asked.
        let tried = |c: Company, result| {
            with(|w| _ = w.asked.entry(c).or_insert(500));
            answer(c, Answer::Tried(Box::new(Trial { mind: Mind::new(c), models: None, result }), None));
        };
        let works = || Ok(trial::Hello { seconds: 1.0, right: true });
        click(&Act::Company(PLAN));
        let waits = || with(|w| (w.board.waits(), w.stops.contains_key(&PLAN), w.asked.get(&PLAN).copied())).unwrap();
        // Somebody thinks better of it.
        perform(Act::SignIn);
        let (first, stop) = (waits(), with(|w| w.stops[&PLAN].clone()).unwrap());
        assert!(first.0 && first.1 && at() == Some(Act::GiveUp));
        // A key that is held down does not press the next button as well.
        with(|w| w.board.keyboard = true);
        for k in [VK_RETURN, VK_SPACE] {
            assert!(key(&MSG { hwnd: with(|w| w.layer.handle()).unwrap(), message: WM_KEYDOWN, wParam: WPARAM(k.0 as usize), lParam: LPARAM(1 << 30), ..Default::default() }));
            assert_eq!((waits(), at()), (first, Some(Act::GiveUp)));
        }
        with(|w| w.board.keyboard = false);
        perform(Act::SignIn);
        assert_eq!(waits(), first, "a second page in the browser would only confuse");
        press(VK_ESCAPE);
        assert!(stop.load(Ordering::Relaxed) && !waits().0 && page(PLAN).news == News::Nothing && at() == Some(Act::SignIn));
        assert_eq!(with(|w| w.board.detail), Some(true));
        // It does not work, and she says why.
        perform(Act::SignIn);
        answer(PLAN, Answer::SignedIn(Err(Trouble::new(PLAN, Why::Told, "Please allow it.").into())));
        assert!(page(PLAN).news == News::Bad("Please allow it.".into()) && page(PLAN).account.is_none() && at() == Some(Act::SignIn));
        // It goes on while one looks at something else, and is tried out at once.
        perform(Act::SignIn);
        perform(Act::Tab(Tab::Voice));
        perform(Act::Tab(Tab::Mind));
        assert!(waits().0);
        answer(PLAN, Answer::SignedIn(Ok("sam@example.com".into())));
        assert!(page(PLAN).account.as_deref() == Some("sam@example.com") && matches!(page(PLAN).news, News::Busy(_)) && !waits().0);
        // The plan is used up for now.
        tried(PLAN, Err(Trouble::new(PLAN, Why::Limit, "x").into()));
        assert!(page(PLAN).at_limit() && page(PLAN).news == News::Bad("The limit of your ChatGPT plan is reached. You can also use a key, or another AI.".into()));
        settle();
        // It works, and that is told once.
        tried(PLAN, works());
        settle();
        assert!(with(|w| w.board.greets) == Some(true) && at() == Some(Act::GotIt) && !page(PLAN).at_limit());
        assert_eq!(HEARD.take().last().map(String::as_str), Some("You're using your ChatGPT plan"), "nothing may take its place");
        press(VK_ESCAPE);
        assert_eq!(with(|w| (w.board.greets, w.board.detail, w.closed)), Some((false, true, false)));
        // The other way shows its own page, and the first one is still there after that.
        change(|b| b.now = Some(Mind::new(PLAN)));
        click(&Act::Way(KEY));
        assert_eq!(with(|w| (w.board.view.company, w.board.field)), Some((KEY, Some(Field::Key))));
        type_in(Field::Key, "sk-half");
        perform(Act::Way(PLAN));
        assert_eq!(with(|w| (w.board.view.company, w.board.typed(Field::Key).len(), w.board.in_use())), Some((PLAN, 0, true)));
        assert!(page(PLAN).news == News::Nothing, "it has been in use all the time");
        // What is still being tried on the page that the user leaves does not win,
        // whether that key is saved or has just been typed.
        for key in [Some("abcd".to_string()), None] {
            perform(Act::Way(KEY));
            change(|b| (b.page_mut(KEY).key, b.page_mut(KEY).news) = (key, News::Busy("One moment".into())));
            with(|w| w.asked.insert(KEY, 600));
            perform(Act::Way(PLAN));
            assert!(with(|w| w.asked.contains_key(&KEY)) == Some(false) && page(KEY).news == News::Nothing);
        }
        // A look at the key does not begin to use up credit, even if nobody thinks.
        for now in [Some(Mind::new(PLAN)), None] {
            change(|b| (b.now, b.page_mut(KEY).key) = (now, Some("abcd".into())));
            perform(Act::Way(KEY));
            assert!(page(KEY).news == News::Nothing && with(|w| w.board.is_ready()) == Some(true));
            perform(Act::Model("gpt-6-luna".into()));
            assert!(page(KEY).news == News::Nothing && with(|w| w.board.view.model.clone()).as_deref() == Some("gpt-6-luna"));
            change(|b| b.now = Some(Mind::new(PLAN)));
            perform(Act::Way(PLAN));
        }
        // If the key is in use, a click on the plan means that the plan shall be.
        change(|b| {
            b.now = Some(Mind::new(KEY));
            b.page_mut(KEY).key = Some("abcd".into());
        });
        perform(Act::Way(KEY));
        assert!(page(KEY).news == News::Nothing && with(|w| w.board.in_use()) == Some(true));
        perform(Act::Way(PLAN));
        assert!(matches!(page(PLAN).news, News::Busy(_)));
        tried(PLAN, Err(Trouble::new(PLAN, Why::Busy, "").into()));
        change(|b| b.now = Some(Mind::new(PLAN)));
        // They may be let in later, so they stay signed in.
        change(|b| b.focus = Some(Act::Use));
        tried(PLAN, Err(Trouble::new(PLAN, Why::Denied, "").into()));
        assert!(page(PLAN).account.is_some() && with(|w| w.board.in_use()) == Some(true) && at() == Some(Act::Use));
        // Whoever has to sign in again finds the button for that.
        tried(PLAN, Err(Trouble::new(PLAN, Why::Key, "").into()));
        assert!(page(PLAN).news == News::Bad("ChatGPT has signed you out. Please sign in again.".into()) && page(PLAN).account.is_none());
        assert!(with(|w| w.board.has(&Act::SignIn) && w.board.now.is_none()) == Some(true) && at() == Some(Act::SignIn));
        change(|b| (b.now, b.page_mut(PLAN).account, b.page_mut(PLAN).news) = (Some(Mind::new(PLAN)), Some("sam@example.com".into()), News::Nothing));
        // The way back from there leads to the one tile.
        perform(Act::Back);
        assert_eq!(at(), Some(Act::Company(PLAN)));
        click(&Act::Current);
        // Signing out asks once more, and nobody is signed in after that.
        settle();
        click(&Act::SignOut);
        assert!(page(PLAN).account.is_some() && with(|w| w.board.sure.clone()).flatten() == Some(Act::SignOut));
        perform(Act::SignOut);
        assert!(page(PLAN).account.is_none(), "it is gone at once");
        // The thread is on the desktop of the user, and its message does not get here.
        let start = Instant::now();
        while page(PLAN).news != News::Nothing {
            assert!(start.elapsed() < Duration::from_secs(5));
            drain();
        }
        assert!(page(PLAN).account.is_none() && with(|w| w.board.has(&Act::SignIn)) == Some(true));
        // Cancel does not take back that one signs out, and what went wrong is told
        // even if the window is closed.
        let untold = || Answer::SignedOut(Err(Trouble::new(PLAN, Why::Told, "I could not tell ChatGPT.").into()));
        change(|b| (b.sheet, b.page_mut(PLAN).news) = (true, News::Busy("Signing out".into())));
        with(|w| w.asked.insert(PLAN, 700));
        perform(Act::Cancel);
        assert!(with(|w| (w.board.sheet, w.asked.get(&PLAN) == Some(&700))) == Some((false, true)));
        HEARD.take();
        with(|w| w.closed = true);
        with(|w| w.board.page_mut(Company::Claude).news = News::Busy("so that the window stays".into()));
        answer(PLAN, untold());
        assert_eq!(HEARD.take(), ["I could not tell ChatGPT."; 2], "by her voice, and for a screen reader");
        with(|w| (w.closed, w.board.page_mut(Company::Claude).news) = (false, News::Nothing));
        // Closed while the browser is open: it waits for the answer, and is gone then.
        perform(Act::SignIn);
        close();
        assert!(with(|w| w.closed) == Some(true));
        answer(PLAN, Answer::SignedIn(Err(anyhow!("nobody was there"))));
        assert!(with(|_| ()).is_none());
        // If it works, she says whose plan pays, because nobody sees it.
        build((0, 0), Mind::new(PLAN), Look::Dark).unwrap();
        change(|b| b.look_closer());
        perform(Act::SignIn);
        close();
        answer(PLAN, Answer::SignedIn(Ok("sam@example.com".into())));
        HEARD.take();
        tried(PLAN, works());
        let told = HEARD.take();
        assert!(told[0].starts_with("It works. From now on, I think with ") && told[0].contains(" from OpenAI on your ChatGPT plan"), "{told:?}");
        assert!(with(|_| ()).is_none());
    }

    /// This needs a folder of its own for the files of Autumn, and nobody may see
    /// its windows. So it only runs if somebody asks for it, like this:
    /// USERPROFILE=<an empty folder with the file .wingman/for-tests> autumn-….exe --ignored
    #[test]
    #[ignore = "opens windows, on a desktop that nobody sees"]
    fn clicks_and_keys_do_what_they_say() {
        let hwnd = hidden();
        store::write("history.txt", "2026-12-29 18:16:02  > open Paint\n2026-12-29 18:16:03    = Done.  [1.2 s]\n").unwrap();
        ["You like tea.", "You live in Toronto."].into_iter().for_each(|n| store::remember(n).unwrap());
        change(|b| {
            (b.now, b.notes) = (Some(Mind::new(Company::Claude)), vec!["You like tea.".into()]);
            b.hotkey = "Ctrl+Shift+Space".into();
        });
        paint();
        let tab = || with(|w| w.board.tab).unwrap();
        settle();
        for t in Tab::ALL.into_iter().rev() {
            click(&Act::Tab(t));
            assert_eq!(tab(), t);
        }
        // One company has a page of its own, and one gets back from there.
        let inner = || with(|w| (w.board.detail, w.board.view.company)).unwrap();
        click(&Act::Company(Company::Gemini));
        assert_eq!((tab(), inner()), (Tab::Mind, (true, Company::Gemini)));
        press(VK_ESCAPE);
        assert_eq!(inner(), (false, Company::Claude));
        // What comes in after that is still there when one looks again.
        with(|w| w.board.page_mut(Company::Gemini).news = News::Bad("That key is wrong.".into()));
        click(&Act::Company(Company::Gemini));
        let bad = || with(|w| matches!(w.board.page(Company::Gemini).news, News::Bad(_)));
        assert_eq!(bad(), Some(true));
        // A look at another page takes nothing away.
        type_in(Field::Key, "half");
        click(&Act::Tab(Tab::Voice));
        click(&Act::Tab(Tab::Mind));
        assert_eq!((tab(), inner(), with(|w| w.board.typed(Field::Key).to_string()).as_deref()), (Tab::Mind, (true, Company::Gemini), Some("half")));
        // With the keyboard, one is never nowhere.
        with(|w| w.board.keyboard = true);
        press(VK_ESCAPE);
        assert_eq!((inner(), bad(), with(|w| (w.board.focus.clone(), w.board.keyboard))), ((false, Company::Claude), Some(false), Some((Some(Act::Company(Company::Gemini)), true))));
        press(VK_RETURN);
        assert_eq!((inner(), with(|w| w.board.has(w.board.focus.as_ref().unwrap()))), ((true, Company::Gemini), Some(true)));
        click(&Act::Tab(Tab::Mind));
        assert_eq!(inner(), (false, Company::Claude));
        click(&Act::Current);
        assert_eq!(inner(), (true, Company::Claude));
        // Whoever types into a field sees it at once.
        click(&Act::Field(Field::Key));
        assert_eq!(with(|w| w.board.field), Some(Some(Field::Key)));
        type_in(Field::Key, "sk-1");
        assert_eq!(with(|w| (w.board.typed(Field::Key).to_string(), w.board.caret)).unwrap(), ("sk-1".to_string(), (4, 4)));
        // The keyboard goes everywhere, and back.
        press(VK_TAB);
        assert!(with(|w| (w.board.keyboard, w.board.field)) == Some((true, None)));
        change(|b| b.look_at(Act::Tab(Tab::Mind)));
        press(VK_RIGHT);
        assert_eq!(tab(), Tab::Voice);
        press(VK_DOWN);
        press(VK_UP);
        assert_eq!(tab(), Tab::Voice);
        // Another voice and another humour count at once.
        click(&Act::Person(Person::Jarvis));
        click(&Act::Mood(Mood::Butler));
        assert_eq!((person::current(), person::mood()), (Person::Jarvis, Mood::Butler));
        perform(Act::Person(Person::Autumn));
        perform(Act::Mood(Mood::Classic));
        // What is missing is offered, with its size.
        change(|b| b.packs = [(Pack::Many, wingman::packs::Load::Missing), (Pack::Punjabi, wingman::packs::Load::Runs(0.5))].into());
        assert!(with(|w| w.board.items.iter().any(|i| i.act == Some(Act::Tongue(Tongue::Hindi)) && i.note().contains("683 MB"))) == Some(true));
        assert!(with(|w| w.board.items.iter().any(|i| i.act == Some(Act::Halt(Pack::Punjabi)))) == Some(true));
        for t in [Tab::Privacy, Tab::Licences] {
            click(&Act::Tab(Tab::About));
            click(&Act::Tab(t));
            assert_eq!(tab(), t);
            click(&Act::Back);
            assert_eq!(tab(), Tab::About);
        }
        click(&Act::Tab(Tab::Memory));
        // The second click deletes it, and nothing else.
        let tea = Act::Note("You like tea.".into());
        click(&tea);
        assert_eq!((with(|w| w.board.sure.clone()).flatten(), store::notes().len()), (Some(tea.clone()), 2));
        click(&tea);
        assert_eq!(store::notes(), ["You live in Toronto."]);
        click(&Act::Tab(Tab::Past));
        assert_eq!((tab(), with(|w| w.board.past(0).map(|e| e.answer.clone())).flatten().as_deref()), (Tab::Past, Some("Done.")));
        click(&Act::Past(0));
        note_past("2026-12-29 18:20:00  > and now a house\n");
        assert!(with(|w| w.board.items.iter().any(|i| i.act == Some(Act::Copy(1)))) == Some(true), "what was open stays open");
        click(&Act::Clear);
        assert!(!history::read().is_empty() && with(|w| w.board.past(0).is_some()) == Some(true), "it asks once more");
        click(&Act::Clear);
        assert!(history::read().is_empty() && with(|w| w.board.past(0).is_none()) == Some(true));
        press(VK_ESCAPE);
        assert_eq!(tab(), Tab::Memory);
        // Windows takes the mouse, the keyboard and the look away.
        for (m, wp) in [(WM_MOUSELEAVE, 0), (WM_MOUSEWHEEL, 120 << 16), (WM_ACTIVATE, 0), (WM_SETTINGCHANGE, 0), (WM_DISPLAYCHANGE, 32), (WM_SIZE, 0)] {
            unsafe { SendMessageW(hwnd, m, Some(WPARAM(wp)), Some(LPARAM(0))) };
        }
        change(|b| b.set_look(Look::Light));
        settle();
        close();
        assert!(with(|_| ()).is_none() && !unsafe { IsWindow(Some(hwnd)) }.as_bool());
    }

    /// The way of a screen reader, which asks from outside.
    #[test]
    #[ignore = "opens windows, on a desktop that nobody sees"]
    fn it_can_be_used_without_seeing_it() {
        let hwnd = hidden();
        change(|b| {
            b.now = Some(Mind::new(Company::Claude));
            b.look_closer();
        });
        paint();
        type_in(Field::Key, "sk-secret");
        let count = ask_outside(hwnd, |all| {
            let model = find(all(), "Model", UIA_TabItemControlTypeId);
            let replies = find(all(), "Talk", UIA_TabItemControlTypeId);
            assert!(chosen(&model) && !chosen(&replies));
            let edits = all().into_iter().filter(|e| unsafe { e.CurrentControlType() }.unwrap() == UIA_EditControlTypeId).count();
            assert_eq!(edits, 1, "only the fields that are there");
            let key = find(all(), "Key", UIA_EditControlTypeId);
            unsafe {
                let value = key.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId).and_then(|v| v.CurrentValue());
                let told = format!("{value:?} {:?}", key.CurrentHelpText());
                assert!(key.CurrentIsPassword().unwrap().as_bool() && !told.contains("secret") && !told.contains("sk-"), "nobody gets the key");
                let (r, m) = (key.CurrentBoundingRectangle().unwrap(), model.CurrentBoundingRectangle().unwrap());
                assert!(r.right - r.left > 100 && r.bottom - r.top > 16 && r.left > m.right, "{r:?} beside {m:?}");
                replies.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId).unwrap().Select().unwrap();
            }
            let start = Instant::now();
            while chosen(&model) {
                assert!(start.elapsed() < Duration::from_secs(5), "the page did not change");
                std::thread::sleep(Duration::from_millis(20));
            }
            assert!(chosen(&find(all(), "Voice and text", UIA_RadioButtonControlTypeId)));
            let listen = find(all(), "Listen", UIA_ButtonControlTypeId);
            assert!(unsafe { listen.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId) }.is_ok());
            all().len()
        });
        assert!(count > 10);
        close();
    }

    /// Like a screen reader: from another thread, and only with what Windows
    /// tells. The window of this thread goes on in the meantime.
    pub fn ask_outside<R: Send + 'static>(h: HWND, question: impl FnOnce(&dyn Fn() -> Vec<IUIAutomationElement>) -> R + Send + 'static) -> R {
        let at = h.0 as isize;
        let reader = std::thread::spawn(move || {
            go_to_another_desktop();
            unsafe {
                CoInitializeEx(None, COINIT_MULTITHREADED).unwrap();
                let auto: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).unwrap();
                let window = auto.ElementFromHandle(HWND(at as *mut _)).unwrap();
                question(&|| {
                    let found = window.FindAll(TreeScope_Children, &auto.CreateTrueCondition().unwrap()).unwrap();
                    (0..found.Length().unwrap()).map(|i| found.GetElement(i).unwrap()).collect()
                })
            }
        });
        while !reader.is_finished() {
            pump();
        }
        reader.join().unwrap()
    }

    pub fn find(all: Vec<IUIAutomationElement>, name: &str, kind: UIA_CONTROLTYPE_ID) -> IUIAutomationElement {
        all.into_iter().find(|e| unsafe { e.CurrentName().unwrap() == name && e.CurrentControlType().unwrap() == kind }).unwrap_or_else(|| panic!("{name} is not there"))
    }

    fn chosen(e: &IUIAutomationElement) -> bool {
        unsafe { e.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId).unwrap().CurrentIsSelected().unwrap().as_bool() }
    }

    #[test]
    fn says_it_in_a_sentence() {
        assert_eq!(sentence("there is no key"), "There is no key.");
        assert_eq!(sentence("That failed."), "That failed.");
        // What the company says is only there if it helps.
        let of = |k| Trouble::new(Company::OpenAi, k, "In other words").into();
        assert_eq!(told(&of(wingman::trouble::Kind::Key)), "ChatGPT does not accept the key. Please check it.");
        assert_eq!(told(&of(wingman::trouble::Kind::Denied)), "ChatGPT does not let me in.\n\u{201C}In other words\u{201D}");
    }
}
