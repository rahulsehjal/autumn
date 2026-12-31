//! Shows Autumn in windows and a thread of its own: the seat with her sign, which
//! is there for as long as Autumn runs, and opens to a capsule with words. The
//! seat can be clicked, and dragged to another place.
use std::cell::RefCell;
use std::sync::{LazyLock, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::{CreateRoundRectRgn, SetWindowRgn};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;
use wingman::layer::{self, Bell, Layer};
pub use wingman::orb::State;
use wingman::paint::Area;
use wingman::pill::SEAT;
use wingman::show::{Input, Show};
use wingman::theme::Tone;
pub use wingman::words::{Kind, Line, Strip, Tool};
use wingman::words::Press;
use wingman::{hand, input, speech, voice};

/// Seconds between two pictures. Screens that are quicker gain nothing.
const FRAME: f32 = 0.012;
/// Nobody clicks on a button that has just appeared because they want to.
const SURPRISE: Duration = Duration::from_millis(500);

/// So often it looks whether the user reaches for a button while she works, in
/// milliseconds, and so often it comes to the front while nothing moves.
const WATCH: u32 = 16;
const RAISE: u32 = 1500;

struct Wish {
    state: State,
    /// Where the middle of her seat belongs while there is no capsule.
    home: (i32, i32),
    /// The part of the screen that can be used: left, top, right and bottom.
    work: (i32, i32, i32, i32),
    line: Line,
    tone: Tone,
    /// Her words can be read while she says them.
    captions: bool,
    /// Clicks are for her, and not for what is below.
    solid: bool,
    shown: bool,
    failed: bool,
    /// Something has just opened that would hide it.
    raise: bool,
}

static WISH: Mutex<Wish> = Mutex::new(Wish {
    state: State::Starting, home: (0, 0), work: (0, 0, 0, 0), line: Line::NOTHING, tone: Tone::Dark, captions: true, solid: false, shown: false, failed: false, raise: false,
});
static BELL: LazyLock<Bell> = LazyLock::new(Bell::new);
/// The window that is told about clicks, and the message for it.
static OWNER: Mutex<(isize, u32)> = Mutex::new((0, 0));
/// The capsule, if it is open.
static SHEET: Mutex<Option<Area>> = Mutex::new(None);

fn wish() -> MutexGuard<'static, Wish> {
    WISH.lock().unwrap_or_else(|e| e.into_inner())
}

/// What the owner is told.
pub enum Touch {
    Click,
    /// A click with the right button.
    Menu,
    /// It was dragged to this place and let go.
    Dropped(i32, i32),
    /// The first link in the capsule, or the second, and so on. "Allow" is 0, and
    /// "Don't" is 1.
    Button(usize),
    /// The button at the far end: stop what she does, or close what there is to
    /// read. It is there if `Line::stop` says so.
    Stop,
    /// Send what has been typed.
    Enter,
    /// One of the controls that open when the mouse rests on her seat.
    Strip(Tool),
}

impl Touch {
    pub fn read(wp: WPARAM, lp: LPARAM) -> Self {
        match wp.0 {
            0 => Self::Click,
            1 => Self::Menu,
            2 => Self::Dropped(lp.0 as i32, (lp.0 >> 32) as i32),
            3 => Self::Stop,
            4 => Self::Enter,
            n if n < BUTTON => Self::Strip(Tool::ALL[n.saturating_sub(TOOL).min(3)]),
            n => Self::Button(n - BUTTON),
        }
    }
}

/// The numbers from which on the message is about a control, or a button.
const TOOL: usize = 8;
const BUTTON: usize = 16;

fn press(p: Press) {
    let kind = match p {
        Press::Stop => 3,
        Press::Enter => 4,
        Press::Tool(t) => TOOL + Tool::ALL.iter().position(|a| *a == t).unwrap_or(0),
        Press::Button(n) => BUTTON + n,
    };
    tell(kind, (0, 0));
}

fn tell(kind: usize, (x, y): (i32, i32)) {
    let (h, m) = *OWNER.lock().unwrap_or_else(|e| e.into_inner());
    let detail = (x as u32 as u64 | (y as u32 as u64) << 32) as isize;
    let _ = unsafe { PostMessageW(Some(HWND(h as *mut _)), m, WPARAM(kind), LPARAM(detail)) };
}

/// `message` is sent to `owner` when she is touched. See `Touch`.
pub fn start(owner: HWND, message: u32) {
    *OWNER.lock().unwrap_or_else(|e| e.into_inner()) = (owner.0 as isize, message);
    std::thread::spawn(|| {
        let mut told = false;
        loop {
            if let Err(e) = run()
                && !std::mem::replace(&mut told, true)
            {
                wingman::store::note_error(&format!("the capsule cannot be shown: {e:#}"));
            }
            *SHEET.lock().unwrap_or_else(|e| e.into_inner()) = None;
            *GRIP.lock().unwrap_or_else(|e| e.into_inner()) = None;
            // It may work again in a moment.
            std::thread::sleep(std::time::Duration::from_secs(5));
        }
    });
}

pub fn show(state: State, home: (i32, i32), work: RECT, line: Line, solid: bool) {
    let held = GRIP.lock().unwrap_or_else(|e| e.into_inner()).is_some();
    let work = (work.left, work.top, work.right, work.bottom);
    let mut w = wish();
    // The hand that drags it decides.
    let (home, work) = if held { (w.home, w.work) } else { (home, work) };
    if (w.state, w.home, w.work, w.solid, w.shown) != (state, home, work, solid, true) || w.line != line {
        w.failed |= state == State::Failed && w.state != State::Failed;
        w.raise |= w.line.kind != line.kind;
        (w.state, w.home, w.work, w.solid, w.shown, w.line) = (state, home, work, solid, true, line);
        drop(w);
        BELL.ring();
    }
}

/// Paper on ink, or ink on paper.
pub fn set_tone(tone: Tone) {
    if std::mem::replace(&mut wish().tone, tone) != tone {
        BELL.ring();
    }
}

/// Whether her words can be read while she says them. Without that there is only
/// her voice to be seen; questions, links and whatever has to be read are always
/// there.
pub fn captions(yes: bool) {
    if std::mem::replace(&mut wish().captions, yes) != yes {
        BELL.ring();
    }
}

/// Out of sight, while a film or a game fills the screen.
pub fn hide() {
    if std::mem::take(&mut wish().shown) {
        BELL.ring();
        hand::homeless();
    }
}

/// There is sound to be seen, from the microphone or from the voice.
pub fn stir() {
    BELL.ring();
}

fn pointer() -> (i32, i32) {
    let mut p = POINT::default();
    let _ = unsafe { GetCursorPos(&mut p) };
    (p.x, p.y)
}

fn within(p: (i32, i32), a: &Area) -> bool {
    let (x, y) = (p.0 as f32 - a.0, p.1 as f32 - a.1);
    x >= 0.0 && y >= 0.0 && x < a.2 && y < a.3
}

/// The place that she takes on the screen at the moment.
pub fn area() -> RECT {
    let home = wish().home;
    let half = SEAT * layer::scale_at(home) / 2.0;
    let seat = (home.0 as f32 - half, home.1 as f32 - half, 2.0 * half, 2.0 * half);
    let a = SHEET.lock().unwrap_or_else(|e| e.into_inner()).unwrap_or(seat);
    RECT { left: a.0 as i32, top: a.1 as i32, right: (a.0 + a.2) as i32, bottom: (a.1 + a.3) as i32 }
}

/// The mouse is on the capsule, so somebody may be reading.
pub fn is_below_mouse() -> bool {
    SHEET.lock().unwrap_or_else(|e| e.into_inner()).is_some_and(|a| within(pointer(), &a))
}

/// Where the button went down, where her seat was then, and whether it has been
/// moved.
static GRIP: Mutex<Option<((i32, i32), (i32, i32), bool)>> = Mutex::new(None);

/// What can be touched at the moment. Only the thread of the windows knows.
#[derive(Default)]
struct Reach {
    /// Her sign is in it.
    seat: Area,
    buttons: Vec<(Area, Press)>,
    since: Option<Instant>,
    /// The mouse is on her, and on this button.
    over: bool,
    hover: Option<usize>,
    /// It went down on this one. Its number would not do: before the mouse goes up
    /// again, something else may be in its place.
    pressed: Option<Press>,
}

impl Reach {
    fn button(&self, p: (i32, i32)) -> Option<usize> {
        self.buttons.iter().position(|b| within(p, &b.0))
    }

    /// There are other buttons now, or they are about something else. Whoever has
    /// pressed one before has not meant these.
    fn renew(&mut self) {
        (self.since, self.hover) = ((!self.buttons.is_empty()).then(Instant::now), None);
        self.pressed.take_if(|p| matches!(p, Press::Button(_)));
    }

    /// The mouse goes up here: what the user has pressed, if they can have wanted
    /// it. Stopping is possible at any time.
    fn release(&mut self, p: (i32, i32), real: bool) -> Option<Press> {
        let ripe = self.since.is_some_and(|t| t.elapsed() > SURPRISE);
        let now = self.button(p).map(|b| self.buttons[b].1);
        self.pressed.take().filter(|b| real && now == Some(*b) && (ripe || !matches!(b, Press::Button(_))))
    }
}

thread_local!(static REACH: RefCell<Reach> = RefCell::default());

fn reach<R>(f: impl FnOnce(&mut Reach) -> R) -> R {
    REACH.with_borrow_mut(f)
}

/// The picture lets all clicks through, with its wide shadow. So there is a round
/// window on her seat, or on the whole capsule, which nobody can see.
unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let p = pointer();
    let grip = || GRIP.lock().unwrap_or_else(|e| e.into_inner());
    match m {
        WM_LBUTTONDOWN => {
            let on_seat = reach(|r| {
                r.pressed = r.button(p).map(|b| r.buttons[b].1);
                r.pressed.is_none() && within(p, &r.seat)
            });
            if on_seat {
                *grip() = Some((p, wish().home, false));
            }
            unsafe { SetCapture(h) };
            BELL.ring();
        }
        WM_MOUSEMOVE => {
            if let Some((from, began, dragged)) = &mut *grip() {
                let (dx, dy) = (p.0 - from.0, p.1 - from.1);
                *dragged |= dx.abs().max(dy.abs()) > 5;
                if *dragged {
                    wish().home = (began.0 + dx, began.1 + dy);
                    BELL.ring();
                }
            }
            let moved = reach(|r| {
                let now = r.button(p);
                let new = !std::mem::replace(&mut r.over, true);
                std::mem::replace(&mut r.hover, now) != now || new
            });
            if moved {
                let mut leave = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
                let _ = unsafe { TrackMouseEvent(&mut leave) };
                BELL.ring();
            }
        }
        WM_MOUSELEAVE => {
            reach(|r| (r.over, r.hover) = (false, None));
            BELL.ring();
        }
        WM_LBUTTONUP => {
            let held = grip().take(); // before the capture ends, which asks for it again
            // Autumn's own hands must not approve anything.
            let real = !input::is_ours(unsafe { GetMessageExtraInfo() }.0);
            let answer = reach(|r| r.release(p, real));
            let _ = unsafe { ReleaseCapture() };
            BELL.ring();
            match (held, answer) {
                (_, Some(b)) => press(b),
                (Some((from, began, true)), _) => tell(2, (began.0 + p.0 - from.0, began.1 + p.1 - from.1)),
                (Some(_), _) => tell(0, (0, 0)),
                _ => {}
            }
        }
        WM_CAPTURECHANGED => {
            *grip() = None;
            reach(|r| r.pressed = None);
        }
        WM_RBUTTONUP => tell(1, (0, 0)),
        WM_SETCURSOR => {
            let hand = reach(|r| r.button(p).is_some() || within(p, &r.seat));
            unsafe { SetCursor(LoadCursorW(None, if hand { IDC_HAND } else { IDC_ARROW }).ok()) };
            return LRESULT(1);
        }
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_CLOSE | WM_DPICHANGED => {}
        _ => return unsafe { DefWindowProcW(h, m, wp, lp) },
    }
    LRESULT(0)
}

struct Handle {
    hwnd: HWND,
    /// Left, top, width, height, and whether it is shown.
    now: (i32, i32, i32, i32, bool),
}

impl Drop for Handle {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(self.hwnd) };
    }
}

impl Handle {
    fn new() -> anyhow::Result<Self> {
        unsafe {
            let (instance, class) = (GetModuleHandleW(None)?.into(), w!("WingmanHandle"));
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: instance, lpszClassName: class, hCursor: LoadCursorW(None, IDC_HAND)?, ..Default::default() });
            let hwnd = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST, class, None, WS_POPUP, 0, 0, 1, 1, None, None, Some(instance), None,
            )?;
            // With 0, clicks would fall through.
            SetLayeredWindowAttributes(hwnd, COLORREF(0), 1, LWA_ALPHA)?;
            Ok(Self { hwnd, now: (0, 0, 0, 0, false) })
        }
    }

    fn place(&mut self, a: Area, round: f32, shown: bool, raise: bool) {
        let to = (a.0 as i32, a.1 as i32, a.2 as i32, a.3 as i32, shown);
        if self.now == to && !raise {
            return;
        }
        unsafe {
            if (to.2, to.3) != (self.now.2, self.now.3) {
                let round = (2.0 * round) as i32;
                SetWindowRgn(self.hwnd, Some(CreateRoundRectRgn(0, 0, to.2 + 1, to.3 + 1, round, round)), false);
            }
            let show = if shown { SWP_SHOWWINDOW } else { SWP_HIDEWINDOW };
            let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), to.0, to.1, to.2, to.3, SWP_NOACTIVATE | show);
        }
        self.now = to;
    }
}

/// This area with some more around it.
fn wider(a: Area, by: f32) -> Area {
    (a.0 - by, a.1 - by, a.2 + 2.0 * by, a.3 + 2.0 * by)
}

fn run() -> anyhow::Result<()> {
    let mut window = Layer::new()?;
    let mut handle = Handle::new()?;
    let mut show = Show::new()?;
    let (mut home, mut seen) = ((0.0f32, 0.0f32), 0.0f32);
    let mut line = Line::default();
    let (mut last_state, mut open) = (State::Starting, false);
    // The buttons are about something else than before.
    let mut asked = false;
    let mut then = Instant::now();
    // Where the user's own mouse was last, and whether it was on the button to
    // stop her.
    let (mut mouse, mut reaches) = (pointer(), false);
    // The picture that is on the screen, if nothing was moving in it.
    let mut there = None;
    let mut raised = Instant::now();
    loop {
        layer::pump();
        let (state, to, work, tone, captions, solid, shown, mut raise);
        {
            let mut w = wish();
            (state, to, work, tone, captions, solid, shown, raise) = (w.state, w.home, w.work, w.tone, w.captions, w.solid, w.shown, w.raise);
            if w.line != line {
                asked |= (w.line.kind, &w.line.title, &w.line.text, &w.line.links) != (line.kind, &line.title, &line.text, &line.links);
                line = w.line.clone();
            }
            if std::mem::take(&mut w.failed) {
                show.fail();
            }
        }
        let step = then.elapsed().as_secs_f32();
        if step < FRAME {
            BELL.next_frame();
            continue;
        }
        then = Instant::now();
        if raise {
            wish().raise = false;
        }
        let step = step.min(0.05);
        let part = |time: f32| 1.0 - (-step / time).exp();

        // It glides to another screen, but follows the hand at once.
        let far = (to.0 as f32 - home.0).hypot(to.1 as f32 - home.1);
        let held = *GRIP.lock().unwrap_or_else(|e| e.into_inner());
        home = if seen == 0.0 || held.is_some() || far < 0.6 { (to.0 as f32, to.1 as f32) } else { (home.0 + (to.0 as f32 - home.0) * part(0.07), home.1 + (to.1 as f32 - home.1) * part(0.07)) };
        seen = if shown { (seen + step / 0.18).min(1.0) } else { (seen - step / 0.18).max(0.0) };

        let level = voice::level();
        let speaks = level > 0.0 || voice::speaking();
        let away = hand::away();
        let scale = layer::scale_at(to);
        let (over, hover, down) = reach(|r| (r.over && held.is_none(), r.hover, r.pressed.is_some()));
        let place = show.go_on(
            &Input {
                state, home, work: (work.0 as f32, work.1 as f32, work.2 as f32, work.3 as f32), scale, tone, line: &line, speaks, caption: voice::caption(), captions, away,
                loud: if speaks { level } else { speech::level() }, voice: speech::voice(), over, hover, down,
            },
            step,
        )?;
        raise |= show.state() != last_state || (place.open > 0.0) != open;
        (last_state, open) = (show.state(), place.open > 0.0);
        *SHEET.lock().unwrap_or_else(|e| e.into_inner()) = (open && shown).then_some(place.sheet);
        hand::home((place.sign.0.round() as i32, place.sign.1.round() as i32)); // she flies out of it, and back

        let side = SEAT * scale;
        let seat = (place.seat.0 - side / 2.0, place.seat.1 - side / 2.0, side, side);
        reach(|r| {
            // They move while the capsule grows, but that does not make them others.
            let same = r.buttons.iter().map(|b| b.1).eq(place.buttons.iter().map(|b| b.1));
            (r.seat, r.buttons) = (seat, place.buttons.clone());
            if std::mem::take(&mut asked) || !same {
                r.renew();
            }
        });
        // What is typed is not for the app below, and neither is a click on a
        // button. But while she works, she may have to click on something that is
        // below, so then only the button to stop her is there, and only for the
        // user's mouse.
        let (at, whole) = (pointer(), (matches!(line.kind, Kind::Typing | Kind::Approval) || !place.buttons.is_empty()) && open);
        let theirs = !input::is_lent();
        let stop = place.buttons.iter().find(|b| b.1 == Press::Stop && open && !solid).map(|b| wider(b.0, 5.0 * scale));
        let reached = stop.filter(|a| theirs && within(at, a));
        if theirs {
            // It may also rest there from before. That does not hold her up.
            if reached.is_some() && at != mouse || reached.is_none() && reaches {
                input::reach_for_stop(reached.is_some());
            }
            (mouse, reaches) = (at, reached.is_some());
        }
        let (area, round, takes) = match reached {
            _ if whole && solid => (place.sheet, place.round, shown),
            Some(stop) => (stop, stop.3 / 2.0, shown),
            None => (seat, side / 2.0, shown && solid),
        };
        handle.place(area, round, takes, raise);
        if !(takes && within(at, &area)) {
            // Windows does not tell it if that has gone away, and not the mouse.
            reach(|r| if r.pressed.is_none() { (r.over, r.hover) = (false, None) });
        }
        if seen == 0.0 {
            window.hide();
            there = None;
            BELL.sleep(None);
            then = Instant::now();
            continue;
        }
        let still = place.still && far < 0.6 && seen == 1.0;
        let new = Some((place.corner, place.size, tone));
        // A sound that changes nothing needs no new picture.
        if !still || there != new {
            let (canvas, stride) = window.wide_canvas(place.size.0, place.size.1)?;
            show.paint(canvas, stride, &place);
            // A locked screen is no reason to end, but then this must be done
            // again.
            let done = window.show_from(POINT { x: place.corner.0, y: place.corner.1 }, seen);
            there = new.filter(|_| still && done.is_ok());
        }
        // The taskbar may come to the front at any time.
        if raise || (still && raised.elapsed() >= Duration::from_millis(RAISE.into())) {
            window.raise();
            raised = Instant::now();
        }

        if still {
            // Somebody rings when it gets loud again, or when anything changes.
            let most = if stop.is_some() || away { WATCH } else { (place.rest * 1000.0).clamp(1.0, RAISE as f32) as u32 };
            BELL.sleep(Some(most));
            show.pass(then.elapsed().as_secs_f32());
            then = Instant::now();
        } else {
            BELL.next_frame();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_was_wanted_is_pressed() {
        let (allow, dont, stop) = ((100.0, 100.0, 50.0, 30.0), (40.0, 100.0, 50.0, 30.0), (100.0, 100.0, 28.0, 28.0));
        let long_ago = || Some(Instant::now() - 2 * SURPRISE);
        let approval = || vec![(allow, Press::Button(0)), (dont, Press::Button(1))];
        let on = |a: Area| (a.0 as i32 + 9, a.1 as i32 + 9);
        let reach = |buttons, pressed| Reach { buttons, pressed, since: long_ago(), ..Default::default() };
        let yes = Some(Press::Button(0));

        assert_eq!(reach(approval(), yes).release(on(allow), true), yes);
        assert_eq!(reach(approval(), yes).release(on(allow), false), None, "her own hand must not allow anything");
        assert_eq!(reach(approval(), yes).release(on(dont), true), None, "the mouse has left it");
        assert_eq!(reach(approval(), None).release(on(allow), true), None, "it went down somewhere else");
        assert_eq!(reach(approval(), Some(Press::Stop)).release(on(allow), true), None, "there was another button when it went down");
        // They have just come, whether there were others before or not.
        let mut r = reach(approval(), None);
        r.renew();
        r.pressed = yes;
        assert_eq!(r.release(on(allow), true), None);
        let mut r = reach(approval(), yes);
        r.renew();
        r.since = long_ago();
        assert_eq!(r.release(on(allow), true), None, "that was about something else");
        // To stop her, nobody has to wait, and the next step changes nothing.
        let mut r = reach(vec![(stop, Press::Stop)], Some(Press::Stop));
        r.renew();
        assert_eq!(r.release(on(stop), true), Some(Press::Stop));
    }

    #[test]
    fn the_owner_is_told_what_was_touched() {
        let read = |kind| Touch::read(WPARAM(kind), LPARAM(0));
        for (i, t) in Tool::ALL.into_iter().enumerate() {
            assert!(matches!(read(TOOL + i), Touch::Strip(told) if told == t));
        }
        assert!(matches!(read(BUTTON), Touch::Button(0)) && matches!(read(BUTTON + 5), Touch::Button(5)));
        assert!(matches!(read(3), Touch::Stop) && matches!(read(4), Touch::Enter) && matches!(read(0), Touch::Click) && matches!(read(1), Touch::Menu));
        let (x, y) = (-1500, 700);
        assert!(matches!(Touch::read(WPARAM(2), LPARAM((x as u32 as u64 | (y as u32 as u64) << 32) as isize)), Touch::Dropped(-1500, 700)));
    }
}
