//! The icon next to the clock, and the menu that opens on it and on the ring.
use crate::reader::{self, Reader};
use crate::{WM_TRAY, choose, icon, is_busy, panel, pretty, ui};
use anyhow::Context;
use std::cell::RefCell;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};
use wingman::board::Act;
use wingman::board::menu::{Menu, Now};
use wingman::layer::Layer;
use wingman::store::{self, Replies};
use wingman::win;

pub const CLASS: PCWSTR = w!("AutumnMenu");

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Choice {
    Settings,
    History,
    Open,
    Stop,
    Fresh,
    Listen,
    Replies(Replies),
    Quit,
}

pub fn show(what: NOTIFY_ICON_MESSAGE) {
    let Some((bar, keys, ok, hears)) = ui(|u| (u.bar, pretty(&u.settings.hotkey), u.hotkey_ok, u.ears == crate::Ears::On)) else { return };
    let mut data = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: bar,
        uID: 1,
        uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
        uCallbackMessage: WM_TRAY,
        ..Default::default()
    };
    if what != NIM_DELETE {
        data.hIcon = icon::tray(hears).unwrap_or_default();
    }
    let tip = if ok { format!("Autumn ({keys})") } else { "Autumn".to_string() };
    for (d, s) in data.szTip.iter_mut().zip(tip.encode_utf16().take(127)) {
        *d = s;
    }
    let _ = unsafe { Shell_NotifyIconW(what, &data) };
    if !data.hIcon.is_invalid() {
        let _ = unsafe { DestroyIcon(data.hIcon) };
    }
}

// ---- The menu ----

const MOVE_TIMER: usize = 1;
/// It appears within so many seconds.
const FADE: f32 = 0.09;

struct Open {
    layer: Layer,
    menu: Menu,
    reader: Reader,
    at: POINT,
    seen: f32,
    last: Instant,
    /// When it opened, and where the mouse was then.
    since: (Instant, POINT),
    /// It is over, and this was chosen.
    done: Option<Option<Choice>>,
}

thread_local! {
    static OPEN: RefCell<Option<Open>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut Open) -> R) -> Option<R> {
    OPEN.with(|o| o.try_borrow_mut().ok().and_then(|mut o| o.as_mut().map(f)))
}

fn finish(choice: Option<Choice>) {
    with(|o| o.done = o.done.or(Some(choice)));
}

fn mouse() -> POINT {
    let mut p = POINT::default();
    let _ = unsafe { GetCursorPos(&mut p) };
    p
}

/// Let the user choose something at the mouse pointer, and above or below what
/// the menu is `of`. Like a menu of Windows, this only returns when that has
/// happened.
pub fn menu(bar: HWND, of: Option<RECT>) -> Option<Choice> {
    // Whoever clicks there once more wants it to go away.
    if with(|_| ()).is_some() {
        finish(None);
        return None;
    }
    let done = now().and_then(|n| open_menu(n, of)).map(wait);
    // Unless the user has clicked elsewhere, the window that belongs to the
    // caller has the keyboard after that.
    if with(|o| o.layer.handle()) == Some(win::foreground()) {
        let _ = unsafe { SetForegroundWindow(bar) };
    }
    take_apart();
    done.unwrap_or_else(|e| {
        store::note_error(&format!("the menu could not be opened: {e:#}"));
        Some(Choice::Settings) // everything can be done there as well
    })
}

fn take_apart() {
    // It must not be borrowed while Windows does that.
    let open = OPEN.with(|o| o.take());
    drop(open);
}

/// All messages go their way until something was chosen, or nothing.
fn wait(h: HWND) -> Option<Choice> {
    let mut msg = MSG::default();
    while with(|o| o.done.is_none()) == Some(true) {
        if !unsafe { GetMessageW(&mut msg, None, 0, 0) }.as_bool() {
            // Autumn ends, and the loop outside has to know that as well.
            unsafe { PostQuitMessage(msg.wParam.0 as i32) };
            break;
        }
        if msg.hwnd == h && matches!(msg.message, WM_KEYDOWN | WM_SYSKEYDOWN) && key(VIRTUAL_KEY(msg.wParam.0 as u16)) {
            continue;
        }
        unsafe {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    with(|o| o.done).flatten().flatten()
}

/// What the menu has to know.
fn now() -> anyhow::Result<Now> {
    let now = ui(|u| Now {
        can_listen: u.listener.is_some(),
        listens: u.settings.listen && !u.deaf,
        replies: u.settings.replies(),
        can_speak: u.can_speak,
        busy: is_busy(u),
        hotkey: if u.hotkey_ok { pretty(&u.settings.hotkey) } else { String::new() },
        look: u.settings.look(),
    });
    now.context("the menu was opened too early")
}

fn open_menu(now: Now, of: Option<RECT>) -> anyhow::Result<HWND> {
    let p = mouse();
    let screen = panel::screen(None, (p.x, p.y));
    let menu = Menu::new(screen.dpi as f32 / 96.0, &now)?;
    let at = corner(p, of, menu.points(), menu.around(), &screen.work);
    let layer = Layer::window(CLASS, w!("Autumn"))?;
    let hwnd = layer.handle();
    unsafe {
        // It is not in the taskbar, and lies on top of it.
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, (WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST).0 as isize);
        SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE)?;
    }
    let now = Instant::now();
    OPEN.with(|o| *o.borrow_mut() = Some(Open { layer, menu, reader: Reader::new(hwnd), at, seen: 0.0, last: now, since: (now, p), done: None }));
    paint()?;
    win::keep_front(false);
    unsafe {
        let _ = SetForegroundWindow(hwnd); // so that clicking elsewhere closes the menu
        let _ = SetFocus(Some(hwnd));
        SetTimer(Some(hwnd), MOVE_TIMER, 15, None);
    }
    Ok(hwnd)
}

/// Where its picture is, which has a shadow of so many points around it. The
/// menu opens at the mouse, to the side where there is room, and covers nothing
/// of what it is `of`.
fn corner(p: POINT, of: Option<RECT>, (wide, high): (usize, usize), around: i32, work: &RECT) -> POINT {
    let (w, h) = (wide as i32 - 2 * around, high as i32 - 2 * around);
    let x = if p.x + w > work.right { p.x - w } else { p.x };
    // At the clock, the mouse is outside of what `work` is.
    let air = 6;
    let (above, below) = of.map_or((p.y, p.y), |r| (r.top - 2 * air, r.bottom + 2 * air));
    let y = if below + h > work.bottom { above - h } else { below };
    POINT { x: x.min(work.right - w - air).max(work.left + air) - around, y: y.min(work.bottom - h - air).max(work.top + air) - around }
}

fn paint() -> anyhow::Result<()> {
    if with(|o| o.reader.sleeps()) == Some(false) {
        tell_reader();
    }
    with(|o| {
        let (wide, high) = o.menu.points();
        let (out, stride) = o.layer.wide_canvas(wide, high)?;
        o.menu.paint(out, stride)?;
        o.layer.show_from(o.at, o.seen)
    })
    .unwrap_or(Ok(()))
}

/// Screen readers should know what there is, and which one is chosen.
fn tell_reader() {
    let told = with(|o| o.reader.show(&o.menu.items, o.menu.at.as_ref(), o.at, |i| o.menu.spot(i)));
    reader::tell(told.flatten());
}

/// What a click or a key means. The menu stays open for the way she answers, so
/// that one sees what has become of it.
fn perform(act: Act) {
    if let Act::Replies(r) = act {
        with(|o| o.menu.choose(r));
        return choose(Choice::Replies(r));
    }
    finish(Some(match act {
        Act::Switch(_) => Choice::Listen,
        Act::Open => Choice::Open,
        Act::Stop => Choice::Stop,
        Act::Forget => Choice::Fresh,
        Act::Tab(_) => Choice::History,
        Act::Quit => Choice::Quit,
        _ => Choice::Settings,
    }));
}

/// True if this key means something here.
fn key(k: VIRTUAL_KEY) -> bool {
    match k {
        VK_ESCAPE | VK_MENU | VK_F10 => finish(None),
        VK_RETURN | VK_SPACE => {
            if let Some(Some(act)) = with(|o| o.menu.at.clone()) {
                perform(act);
            }
        }
        VK_UP | VK_DOWN => drop(with(|o| o.menu.arrow(false, k == VK_UP))),
        VK_LEFT | VK_RIGHT => drop(with(|o| o.menu.arrow(true, k == VK_LEFT))),
        VK_TAB => drop(with(|o| o.menu.arrow(false, unsafe { GetKeyState(VK_SHIFT.0 as i32) < 0 }))),
        _ => return false,
    }
    true
}

fn tick() {
    let p = mouse();
    let shown = with(|o| {
        let now = Instant::now();
        let step = (now - std::mem::replace(&mut o.last, now)).as_secs_f32();
        o.seen = (o.seen + step / FADE).min(1.0);
        o.menu.go_on(step);
        o.menu.act_at(p.x - o.at.x, p.y - o.at.y).is_some() || o.menu.has(p.x - o.at.x, p.y - o.at.y)
    });
    if let Err(e) = paint() {
        store::note_error(&format!("the menu could not be painted: {e:#}"));
        finish(None);
    }
    // Windows does not always give it the keyboard, and then does not tell that
    // somebody has clicked elsewhere.
    let clicks = [VK_LBUTTON, VK_RBUTTON].iter().any(|b| unsafe { GetAsyncKeyState(b.0 as i32) } < 0);
    let old = with(|o| o.since.0.elapsed() > Duration::from_millis(250)) == Some(true);
    if shown == Some(false) && clicks && old {
        finish(None);
    }
}

pub unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let at = || (i32::from(lp.0 as u16 as i16), i32::from((lp.0 >> 16) as u16 as i16));
    match msg {
        WM_TIMER => tick(),
        WM_MOUSEMOVE => {
            let (x, y) = at();
            // It opened below the mouse, which has not chosen anything by that.
            let p = mouse();
            with(|o| {
                if (p.x - o.since.1.x).abs() + (p.y - o.since.1.y).abs() > 3 {
                    o.menu.touch(o.menu.act_at(x, y));
                }
            });
        }
        WM_LBUTTONDOWN | WM_RBUTTONDOWN => {
            let (x, y) = at();
            let inside = with(|o| {
                o.menu.pressed = o.menu.act_at(x, y);
                o.menu.touch(o.menu.pressed.clone());
                o.menu.has(x, y)
            });
            if inside == Some(false) {
                finish(None);
            }
        }
        WM_LBUTTONUP | WM_RBUTTONUP => {
            let (x, y) = at();
            // One may also press the button, move to an entry and let go there.
            let act = with(|o| {
                let pressed = o.menu.pressed.take().is_some();
                o.menu.act_at(x, y).filter(|_| pressed || o.since.0.elapsed() > Duration::from_millis(400))
            });
            if let Some(Some(act)) = act {
                perform(act);
            }
        }
        WM_ACTIVATE if wp.0 & 0xFFFF == 0 => finish(None),
        WM_CLOSE | WM_DISPLAYCHANGE => finish(None),
        WM_GETOBJECT if reader::is_asked(lp) => {
            let root = with(|o| o.reader.ask());
            tell_reader();
            if let Some(r) = root {
                return reader::answer(hwnd, wp, lp, &r);
            }
        }
        reader::WM_PRESS => {
            if let Some(act) = with(|o| o.reader.act(wp)).flatten() {
                perform(act);
            }
        }
        WM_DESTROY => reader::leave(hwnd),
        WM_DPICHANGED => {}
        _ => return unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
    LRESULT(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::tests::{ask_outside, find, go_to_another_desktop, register};
    use windows::Win32::UI::Accessibility::*;
    use wingman::theme::Look;

    #[test]
    #[ignore = "opens windows, on a desktop that nobody sees"]
    fn the_keys_and_the_mouse_choose() {
        go_to_another_desktop();
        register(CLASS, proc);
        let open = || open_menu(Now { can_listen: true, listens: true, replies: Replies::Both, can_speak: true, busy: false, hotkey: "F9".into(), look: Look::Dark }, None).unwrap();
        let h = open();
        // To the way she answers, another one of them, and on to the history.
        for k in [VK_DOWN, VK_DOWN, VK_DOWN, VK_DOWN, VK_LEFT, VK_RETURN, VK_DOWN, VK_RETURN] {
            unsafe { PostMessageW(Some(h), WM_KEYDOWN, WPARAM(k.0 as usize), LPARAM(0)) }.unwrap();
        }
        assert_eq!(wait(h), Some(Choice::History));
        let chosen = with(|o| o.menu.items.iter().filter(|i| i.on).map(|i| i.name.clone()).collect::<Vec<_>>());
        assert_eq!(chosen.unwrap(), ["Text", "History"]);
        take_apart();
        let click = |x: i32, y: i32| {
            let h = open();
            for m in [WM_LBUTTONDOWN, WM_LBUTTONUP] {
                unsafe { SendMessageW(h, m, None, Some(LPARAM((y << 16 | x) as isize))) };
            }
            let choice = wait(h);
            take_apart();
            choice
        };
        let (wide, high) = {
            open();
            let points = with(|o| o.menu.points()).unwrap();
            take_apart();
            (points.0 as i32, points.1 as i32)
        };
        // The last row is at the bottom, and around everything there is a shadow.
        assert_eq!((click(wide / 2, high - 56 - 20), click(2, 2)), (Some(Choice::Quit), None));
        let h = open();
        unsafe { SendMessageW(h, WM_ACTIVATE, Some(WPARAM(0)), None) };
        assert_eq!(wait(h), None);
        take_apart();
        // A screen reader finds all of it, and can choose as well.
        let h = open();
        ask_outside(h, |all| {
            let quit = find(all(), "Quit Autumn", UIA_MenuItemControlTypeId);
            find(all(), "Both", UIA_RadioButtonControlTypeId);
            unsafe { quit.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId).unwrap().Invoke() }.unwrap();
        });
        assert_eq!(wait(h), Some(Choice::Quit));
        take_apart();
    }

    #[test]
    fn the_menu_opens_where_there_is_room() {
        let work = RECT { left: 0, top: 0, right: 1920, bottom: 1032 };
        let at = |x, y| {
            let p = corner(POINT { x, y }, None, (404, 420), 56, &work);
            (p.x + 56, p.y + 56)
        };
        // Above the capsule, or below it.
        let capsule = |top| RECT { left: 900, top, right: 1100, bottom: top + 48 };
        let beside = |y, top| corner(POINT { x: 920, y }, Some(capsule(top)), (404, 420), 56, &work).y + 56;
        assert_eq!((beside(960, 940), beside(30, 10)), (940 - 12 - 308, 58 + 12));
        assert_eq!(at(400, 300), (400, 300));
        // Beside the clock, which is below the place for windows.
        assert_eq!(at(1800, 1060), (1508, 718));
        assert_eq!((at(1919, 3), at(-5, 500)), ((1622, 6), (6, 500)));
    }
}
