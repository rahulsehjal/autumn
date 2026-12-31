//! Synthetic mouse and keyboard input.
use crate::action::{Button, Direction};
use crate::{cancel, hand};
use anyhow::{Result, bail};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{LazyLock, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{LPARAM, POINT, WPARAM};
use windows::Win32::UI::Controls::EM_REPLACESEL;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::HSTRING;

/// Marks input as ours, so it can be told apart from the user's.
pub const TAG: usize = 0x57494E47;

/// `extra`: what Windows keeps with every click and key.
pub fn is_ours(extra: isize) -> bool {
    extra as usize == TAG
}

/// When Autumn herself has last used the mouse or the keyboard. 0 for never.
static OWN: AtomicU32 = AtomicU32::new(0);

fn ticks() -> u32 {
    unsafe { windows::Win32::System::SystemInformation::GetTickCount() }
}

fn send(inputs: &[INPUT]) -> Result<()> {
    let n = unsafe { SendInput(inputs, size_of::<INPUT>() as i32) };
    OWN.store(ticks().max(1), Ordering::Relaxed);
    if n as usize != inputs.len() {
        bail!("Windows blocked the input (is the app running as administrator?)");
    }
    Ok(())
}

fn kbd(vk: VIRTUAL_KEY, scan: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: scan, dwFlags: flags, dwExtraInfo: TAG, ..Default::default() } },
    }
}

fn mouse(flags: MOUSE_EVENT_FLAGS, data: i32) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: flags, mouseData: data as u32, dwExtraInfo: TAG, ..Default::default() } },
    }
}

fn vk_event(vk: VIRTUAL_KEY, up: bool) -> INPUT {
    // Navigation keys must be marked "extended" or they act as numpad keys.
    let extended = matches!(vk.0, 0x21..=0x28 | 0x2C | 0x2D | 0x2E | 0x5B | 0x5C | 0x5D | 0xAD..=0xB3);
    let mut f = KEYBD_EVENT_FLAGS(0);
    if up {
        f |= KEYEVENTF_KEYUP;
    }
    if extended {
        f |= KEYEVENTF_EXTENDEDKEY;
    }
    let scan = unsafe { MapVirtualKeyW(vk.0 as u32, MAPVK_VK_TO_VSC) } as u16;
    kbd(vk, scan, f)
}

pub fn tap(vk: VIRTUAL_KEY) -> Result<()> {
    send(&[vk_event(vk, false), vk_event(vk, true)])
}

/// Wait for the user to let go of Ctrl, Shift, Alt and Win. Otherwise our
/// Enter could arrive as Ctrl+Enter, which often means "send". And whatever
/// they are dragging with the mouse would be dropped where we click. True if
/// there was something to wait for: then things may be in other places now.
pub fn hands_off() -> Result<bool> {
    const HELD: [VIRTUAL_KEY; 8] = [VK_CONTROL, VK_SHIFT, VK_MENU, VK_LWIN, VK_RWIN, VK_LBUTTON, VK_RBUTTON, VK_MBUTTON];
    // Whoever is about to press "stop" must not lose the mouse just then.
    let mut waited = false;
    while is_reached_for() {
        cancel::sleep(20)?;
        waited = true;
    }
    let held = || HELD.iter().any(|k| unsafe { GetAsyncKeyState(k.0 as i32) } < 0);
    for i in 0..150 {
        if !held() {
            return Ok(waited || i > 0);
        }
        cancel::sleep(20)?;
    }
    bail!("a mouse button or a Ctrl, Shift, Alt or Windows key is being held down")
}

/// The same in the middle of a text or of a movement: they may be pressing the
/// shortcut, and only the keys matter for what comes next.
fn keys_up() -> Result<()> {
    const HELD: [VIRTUAL_KEY; 5] = [VK_CONTROL, VK_SHIFT, VK_MENU, VK_LWIN, VK_RWIN];
    for _ in 0..1000 {
        if HELD.iter().all(|k| unsafe { GetAsyncKeyState(k.0 as i32) } >= 0) {
            return Ok(());
        }
        cancel::sleep(10)?;
    }
    bail!("a Ctrl, Shift, Alt or Windows key is being held down")
}

/// Hand a text to a classic multi-line text field in one piece, as if it had
/// been pasted. Windows 11's Notepad garbles what is typed quickly. False if
/// something else has the keyboard.
fn insert(text: &str) -> bool {
    let mut info = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
    if unsafe { GetGUIThreadInfo(0, &mut info) }.is_err() {
        return false;
    }
    let field = info.hwndFocus;
    let style = unsafe { GetWindowLongPtrW(field, GWL_STYLE) } as i32;
    let classic = crate::win::describe(field).class.to_lowercase().contains("edit");
    if !classic || style & ES_MULTILINE == 0 || style & ES_READONLY != 0 {
        return false;
    }
    let text = HSTRING::from(text.replace("\r\n", "\n").replace('\n', "\r\n"));
    let sent = unsafe { SendMessageTimeoutW(field, EM_REPLACESEL, WPARAM(1), LPARAM(text.as_ptr() as isize), SMTO_ABORTIFHUNG, 3000, None) };
    sent.0 != 0
}

/// Type text as Unicode, so it does not depend on the keyboard layout, `group`
/// characters at a time. Stops if `here` says that the text would now land
/// somewhere else.
pub fn type_text(text: &str, group: usize, here: &dyn Fn() -> bool) -> Result<()> {
    hands_off()?;
    if here() && insert(text) {
        return Ok(());
    }
    let chars: Vec<char> = text.replace("\r\n", "\n").chars().collect();
    for part in chars.chunks(group.max(1)) {
        cancel::check()?;
        if part.iter().any(|c| matches!(c, '\n' | '\r' | '\t')) {
            keys_up()?;
        }
        if !here() {
            bail!("another window came to the front while typing; only part of the text was typed");
        }
        let mut ev = Vec::new();
        for ch in part {
            match ch {
                '\n' | '\r' => ev.extend([vk_event(VK_RETURN, false), vk_event(VK_RETURN, true)]),
                '\t' => ev.extend([vk_event(VK_TAB, false), vk_event(VK_TAB, true)]),
                _ => {
                    for &u in ch.encode_utf16(&mut [0u16; 2]).iter() {
                        ev.push(kbd(VIRTUAL_KEY(0), u, KEYEVENTF_UNICODE));
                        ev.push(kbd(VIRTUAL_KEY(0), u, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP));
                    }
                }
            }
        }
        send(&ev)?;
        std::thread::sleep(std::time::Duration::from_millis(3));
    }
    Ok(())
}

fn key_code(name: &str) -> Option<VIRTUAL_KEY> {
    Some(match name {
        "ctrl" => VK_CONTROL,
        "shift" => VK_SHIFT,
        "alt" => VK_MENU,
        "win" => VK_LWIN,
        "enter" => VK_RETURN,
        "esc" => VK_ESCAPE,
        "tab" => VK_TAB,
        "space" => VK_SPACE,
        "backspace" => VK_BACK,
        "delete" => VK_DELETE,
        "insert" => VK_INSERT,
        "home" => VK_HOME,
        "end" => VK_END,
        "pageup" | "pgup" => VK_PRIOR,
        "pagedown" | "pgdn" => VK_NEXT,
        "up" => VK_UP,
        "down" => VK_DOWN,
        "left" => VK_LEFT,
        "right" => VK_RIGHT,
        "plus" => VK_ADD, // that one is a plus on every keyboard
        "equals" | "=" => VK_OEM_PLUS,
        "minus" | "-" => VK_OEM_MINUS,
        "comma" | "," => VK_OEM_COMMA,
        "period" | "." => VK_OEM_PERIOD,
        "slash" | "/" => VK_OEM_2,
        "printscreen" | "prtscn" | "prtsc" | "prtscr" | "print" => VK_SNAPSHOT,
        "volumeup" => VK_VOLUME_UP,
        "volumedown" => VK_VOLUME_DOWN,
        "volumemute" | "mute" => VK_VOLUME_MUTE,
        "playpause" | "mediaplaypause" => VK_MEDIA_PLAY_PAUSE,
        "nexttrack" | "medianexttrack" => VK_MEDIA_NEXT_TRACK,
        "prevtrack" | "previoustrack" | "mediaprevioustrack" => VK_MEDIA_PREV_TRACK,
        _ => {
            let mut c = name.chars();
            match (c.next(), c.as_str()) {
                (Some(ch), "") if ch.is_ascii_alphanumeric() => VIRTUAL_KEY(ch.to_ascii_uppercase() as u16),
                (Some('f'), n) => {
                    let n: u16 = n.parse().ok().filter(|n| (1..=24).contains(n))?;
                    VIRTUAL_KEY(0x6F + n)
                }
                _ => return None,
            }
        }
    })
}

/// What a key is called here, if it can be a part of a shortcut.
pub fn key_name(key: VIRTUAL_KEY) -> Option<String> {
    const NAMES: [&str; 19] = [
        "space", "enter", "tab", "backspace", "delete", "insert", "home", "end", "pageup", "pagedown", "up", "down", "left", "right", "equals", "minus", "comma", "period", "slash",
    ];
    let letters = ('a'..='z').chain('0'..='9').map(String::from);
    NAMES.into_iter().map(str::to_string).chain(letters).chain((1..=24).map(|n| format!("f{n}"))).find(|n| key_code(n) == Some(key))
}

/// The keys in something like "Ctrl + Shift+S". Each has only one name here, so
/// that no rule about a key can be missed.
pub fn key_names(keys: &str) -> Vec<String> {
    let keys = keys.to_lowercase().replace([' ', '_'], "");
    // "ctrl++" means the plus key itself.
    let keys = if keys == "+" { "plus".into() } else { keys.strip_suffix("++").map_or(keys.clone(), |k| format!("{k}+plus")) };
    let one = |k: &str| match k {
        "control" => "ctrl",
        "windows" | "meta" | "super" => "win",
        "return" => "enter",
        "escape" => "esc",
        "del" => "delete",
        k => k,
    }
    .to_string();
    keys.split('+').map(one).collect()
}

pub fn parse_keys(keys: &str) -> Result<Vec<VIRTUAL_KEY>> {
    key_names(keys).iter().map(|k| key_code(k).ok_or_else(|| anyhow::anyhow!("unknown key \"{k}\""))).collect()
}

/// "ctrl+z ctrl+z" is two shortcuts, one after the other. "Ctrl + Shift+S" and
/// "page down" are only one.
pub fn one_by_one(keys: &str) -> Vec<String> {
    let close = keys.replace(" +", "+").replace("+ ", "+");
    let parts: Vec<&str> = close.split([' ', ',']).filter(|p| !p.is_empty()).collect();
    let several = parts.len() > 1 && parse_keys(keys).is_err() && parts.iter().all(|p| parse_keys(p).is_ok());
    if several { parts.iter().map(|p| p.to_string()).collect() } else { vec![keys.to_string()] }
}

/// True for keys that could overwrite or delete something in a text.
pub fn changes_text(keys: &str) -> bool {
    let names = key_names(keys);
    let Some((last, held)) = names.split_last() else { return false };
    if held.iter().any(|p| p == "alt" || p == "win") {
        return false;
    }
    let deletes = matches!(last.as_str(), "delete" | "backspace" | "enter" | "space" | "tab");
    deletes || if held.iter().any(|p| p == "ctrl") { last == "x" || last == "v" } else { last.chars().count() == 1 }
}

pub fn press(keys: &str) -> Result<()> {
    let codes = parse_keys(keys)?;
    hands_off()?;
    let mut ev: Vec<INPUT> = codes.iter().map(|&k| vk_event(k, false)).collect();
    ev.extend(codes.iter().rev().map(|&k| vk_event(k, true)));
    send(&ev)
}

/// Changes whenever the mouse or the keyboard is used.
pub fn last_use() -> u32 {
    let mut last = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    let _ = unsafe { GetLastInputInfo(&mut last) };
    last.dwTime
}

/// For so long, nobody has touched the mouse or the keyboard.
pub fn rest() -> std::time::Duration {
    std::time::Duration::from_millis(ticks().wrapping_sub(last_use()).into())
}

/// True if the last use of the mouse or the keyboard was the user's, and not
/// Autumn's own.
pub fn is_theirs() -> bool {
    let own = OWN.load(Ordering::Relaxed);
    // The clock moves in steps of 16 ms, and Windows takes a moment as well.
    own == 0 || last_use().wrapping_sub(own) as i32 > 40
}

/// Wait for a break if the user is typing something of their own. What moves
/// the pointer is only the mouse, and in nobody's way.
pub fn let_them_type() -> Result<()> {
    const BREAK: Duration = Duration::from_millis(600);
    if !is_theirs() || rest() > BREAK {
        return Ok(());
    }
    let (start, mut since, mut last, mut at) = (Instant::now(), Instant::now(), last_use(), pointer());
    while since.elapsed() < BREAK && start.elapsed() < Duration::from_secs(12) {
        cancel::sleep(30)?;
        let (now, place) = (last_use(), pointer());
        if now != last && place == at {
            since = Instant::now();
        }
        (last, at) = (now, place);
    }
    Ok(())
}

pub fn pointer() -> (i32, i32) {
    let mut p = POINT::default();
    let _ = unsafe { GetCursorPos(&mut p) };
    (p.x, p.y)
}

// ---- The user's pointer ----

/// Apps get this long to react to a click before the pointer goes home.
const KEEP: Duration = Duration::from_millis(250);
/// Where something may have opened that is there only while the pointer is on
/// it, the next step gets this long to come.
pub const OPENING: Duration = Duration::from_millis(400);
/// And this is how long it stays if another click is about to follow.
pub const FOLLOWED: Duration = Duration::from_millis(1000);
/// Within this time nobody can have noticed that the pointer is elsewhere, so
/// the user is still moving it as if it were at home.
const UNNOTICED: Duration = Duration::from_millis(500);

/// Windows has only one real mouse pointer, and that is the user's. Autumn's
/// own is a picture. So it borrows the real one for a moment, and brings it back.
struct Loan {
    home: (i32, i32),
    /// Where Autumn has put it, and when. If it is somewhere else, the user
    /// has moved it.
    left: (i32, i32),
    since: Instant,
    /// When the pointer has gone away from home.
    begun: Instant,
    users: u32,
    /// When it goes home, once nobody uses it.
    due: Instant,
}

impl Loan {
    /// Where the pointer belongs while it is here. After a while, the user moves
    /// it from where it can be seen. If it went home then, their next click would
    /// land somewhere else.
    fn wanted(&self, now: (i32, i32)) -> (i32, i32) {
        let after = if self.begun.elapsed() > UNNOTICED { UNNOTICED } else { self.since.elapsed() };
        place(now, self.home, self.left, after)
    }
}

static LOAN: Mutex<Option<Loan>> = Mutex::new(None);

/// How long Autumn holds still after the user's mouse has moved on the button
/// that stops her.
const REACH: Duration = Duration::from_millis(1500);
static REACHED: Mutex<Option<Instant>> = Mutex::new(None);

/// The user's mouse has moved to the button that stops her or on it, or it has
/// left it.
pub fn reach_for_stop(yes: bool) {
    *REACHED.lock().unwrap_or_else(|e| e.into_inner()) = yes.then(Instant::now);
}

fn is_reached_for() -> bool {
    REACHED.lock().unwrap_or_else(|e| e.into_inner()).is_some_and(|t| t.elapsed() < REACH)
}

/// The pointer is where Autumn has put it, and not where the user has it. While
/// she draws, she moves it all the time.
pub fn is_lent() -> bool {
    loan().as_ref().is_some_and(|l| l.since.elapsed() < Duration::from_millis(40) || is_near(pointer(), l.left))
}

/// So little is not a movement.
fn is_near(a: (i32, i32), b: (i32, i32)) -> bool {
    (a.0 - b.0).abs().max((a.1 - b.1).abs()) <= 2
}
/// Brings the pointer back in time.
static KEEPER: LazyLock<Sender<()>> = LazyLock::new(|| {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        while rx.recv().is_ok() {
            while let Some(wait) = bring_back() {
                std::thread::sleep(wait);
            }
        }
    });
    tx
});

fn loan() -> MutexGuard<'static, Option<Loan>> {
    LOAN.lock().unwrap_or_else(|e| e.into_inner())
}

/// Where the user's pointer would be now without the loan. `after` is how long
/// ago Autumn has moved it.
fn place((x, y): (i32, i32), home: (i32, i32), left: (i32, i32), after: Duration) -> (i32, i32) {
    let (dx, dy) = (x - left.0, y - left.1);
    match dx.abs().max(dy.abs()) {
        0..=2 => home,
        _ if after < UNNOTICED => (home.0 + dx, home.1 + dy),
        // They have taken it from there.
        _ => (x, y),
    }
}

/// Bring the pointer back if it is time to. Returns how long there is to wait
/// if it is not.
fn bring_back() -> Option<Duration> {
    let mut all = loan();
    let l = all.as_ref().filter(|l| l.users == 0)?;
    let wait = l.due.saturating_duration_since(Instant::now());
    if !wait.is_zero() {
        return Some(wait);
    }
    // Whatever the user is dragging would come along.
    if [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON].iter().any(|k| unsafe { GetAsyncKeyState(k.0 as i32) } < 0) {
        return Some(Duration::from_millis(15));
    }
    let now = pointer();
    let to = l.wanted(now);
    if to != now {
        let _ = send(&[moved(to, MOUSE_EVENT_FLAGS(0))]);
    }
    *all = None;
    None
}

/// While this lives, the real pointer is Autumn's.
pub struct Borrowed(());

/// Borrowing it again before it has gone home prolongs the loan.
pub fn borrow() -> Borrowed {
    let mut all = loan();
    let (now, time) = (pointer(), Instant::now());
    let home = all.as_ref().map_or(now, |l| l.wanted(now));
    let begun = all.as_ref().filter(|l| l.home == home).map_or(time, |l| l.begun);
    let users = all.as_ref().map_or(0, |l| l.users) + 1;
    *all = Some(Loan { home, left: now, since: time, begun, users, due: time });
    Borrowed(())
}

/// The pointer does not go home yet, if it is borrowed at all.
pub fn stay(time: Duration) {
    if let Some(l) = loan().as_mut() {
        l.due = l.due.max(Instant::now() + time);
    }
}

impl Drop for Borrowed {
    fn drop(&mut self) {
        if let Some(l) = loan().as_mut() {
            l.users -= 1;
            l.due = Instant::now() + KEEP;
        }
        let _ = KEEPER.send(());
    }
}

impl Borrowed {
    fn put(&self, at: (i32, i32), button: MOUSE_EVENT_FLAGS) -> Result<()> {
        if let Some(l) = loan().as_mut() {
            (l.left, l.since) = (at, Instant::now());
        }
        send(&[moved(at, button)])
    }
}

/// The events of a mouse button. For those who use the mouse with the left hand,
/// Windows takes the one on the right for the first.
fn events(button: Button) -> (MOUSE_EVENT_FLAGS, MOUSE_EVENT_FLAGS) {
    let left = (button == Button::Left) != is_swapped();
    if left { (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP) } else { (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP) }
}

fn is_swapped() -> bool {
    unsafe { GetSystemMetrics(SM_SWAPBUTTON) != 0 }
}

pub fn click(x: i32, y: i32, button: Button, double: bool) -> Result<()> {
    click_with(x, y, button, double, false, &|| true)
}

/// The same, or with Ctrl held down: then browsers open a link in a new tab.
/// Does nothing if `here` says that something else is at that place by now.
pub fn click_with(x: i32, y: i32, button: Button, double: bool, ctrl: bool, here: &dyn Fn() -> bool) -> Result<()> {
    hands_off()?;
    hand::press((x, y));
    // At the calm pace, the click waits until everybody has seen her come.
    hand::reach((x, y));
    if hands_off()? {
        bail!("the user was using the mouse just now, so things may have moved; look at the screen again");
    }
    let pointer = borrow();
    pointer.put((x, y), MOUSE_EVENT_FLAGS(0))?;
    cancel::sleep(25)?;
    if !here() {
        bail!("another window came to that spot");
    }
    let (down, up) = events(button);
    // The user may have moved the mouse meanwhile, so the click says where it is.
    let mut all = [moved((x, y), down), moved((x, y), up)].repeat(if double { 2 } else { 1 });
    if ctrl {
        // All in one piece, so that nothing of the user's can come in between.
        all.insert(0, vk_event(VK_CONTROL, false));
        all.push(vk_event(VK_CONTROL, true));
    }
    let sent = send(&all);
    if ctrl && sent.is_err() {
        let _ = send(&[vk_event(VK_CONTROL, true)]);
    }
    sent
}

/// A mouse position in the units SendInput wants. Windows rounds down, so this
/// aims at the middle of the pixel.
fn part(v: i32, from: i32, len: i32) -> i32 {
    ((i64::from(v - from) * 65536 + 32768) / i64::from(len.max(1))) as i32
}

/// Move the mouse and, if `button` says so, press or release it right there.
fn moved((x, y): (i32, i32), button: MOUSE_EVENT_FLAGS) -> INPUT {
    let size = |i| unsafe { GetSystemMetrics(i) };
    let mut i = mouse(MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK | button, 0);
    i.Anonymous.mi.dx = part(x, size(SM_XVIRTUALSCREEN), size(SM_CXVIRTUALSCREEN));
    i.Anonymous.mi.dy = part(y, size(SM_YVIRTUALSCREEN), size(SM_CYVIRTUALSCREEN));
    i
}

/// Lets go of the mouse button however the stroke ends, Esc included.
struct Held(MOUSE_EVENT_FLAGS);

impl Drop for Held {
    fn drop(&mut self) {
        let _ = send(&[mouse(self.0, 0)]);
        hand::lift();
    }
}

/// Nobody moves the mouse so far by accident, in pixels.
const PULL: i32 = 40;

/// How a stroke has ended.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stroke {
    Whole,
    /// The user has moved the mouse, and the line has gone with it, or has ended
    /// with their click. Or they have gone to another window.
    Half,
    /// It has not begun, because another window is in front.
    Nothing,
}

/// Wait until the user has left the mouse, its wheel and the keyboard alone for
/// a moment, or has said something. False if they are still busy.
pub fn let_them_move() -> Result<bool> {
    const LONGEST: Duration = Duration::from_secs(30);
    const REST: Duration = Duration::from_millis(800);
    let begin = Instant::now();
    let (mut at, mut last, mut since) = (pointer(), last_use(), begin);
    while since.elapsed() < REST && begin.elapsed() < LONGEST && !crate::steer::redirected() {
        cancel::sleep(30)?;
        let used = last_use();
        if is_pressed() || is_reached_for() || used != last || pointer() != at {
            (at, last, since) = (pointer(), used, Instant::now());
        }
    }
    Ok(since.elapsed() >= REST)
}

/// A button of the mouse is held down.
pub fn is_pressed() -> bool {
    [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON].iter().any(|k| unsafe { GetAsyncKeyState(k.0 as i32) } < 0)
}

/// The user's hand is moving the mouse at this moment, or holds a button of it
/// down. Between two lines of a drawing, the pointer lies where she has left it.
pub fn is_moving() -> Result<bool> {
    if is_pressed() {
        cancel::sleep(20)?; // Windows may only be late with her own
        if is_pressed() {
            return Ok(true);
        }
    }
    if is_lent() {
        return Ok(false);
    }
    let at = pointer();
    cancel::sleep(20)?;
    Ok(!is_near(pointer(), at))
}

/// How far the user's hand has pulled the mouse away while she draws, over all
/// lines, and when that was. An ordinary movement is only a few pixels long
/// between two points.
static PULLED: Mutex<(i32, Option<Instant>)> = Mutex::new((0, None));

fn pulled(far: i32) -> bool {
    let mut p = PULLED.lock().unwrap_or_else(|e| e.into_inner());
    let before = if p.1.is_some_and(|t| t.elapsed() < Duration::from_secs(1)) { p.0 } else { 0 };
    let now = pull(before, far);
    *p = (if now > PULL { 0 } else { now }, Some(Instant::now()));
    now > PULL
}

/// So far have they pulled in all, after one more point.
fn pull(before: i32, far: i32) -> i32 {
    if far > 1 { before + far } else { (before - 1).max(0) }
}

/// How far this is from the last points of a path. Windows may be a little late
/// with the pointer, so it need not be at the very last one.
fn astray(at: (i32, i32), last: &[(i32, i32)]) -> i32 {
    last.iter().rev().take(12).map(|p| (at.0 - p.0).abs().max((at.1 - p.1).abs())).min().unwrap_or(0)
}

/// Drag the mouse along `path` with the left button down, `pace` milliseconds
/// between points. Stops if `here` says that it would now draw elsewhere, and
/// as soon as the user wants the mouse.
pub fn stroke(path: &[(i32, i32)], pace: u64, here: &dyn Fn() -> bool) -> Result<Stroke> {
    let Some(&first) = path.first() else { return Ok(Stroke::Whole) };
    hands_off()?;
    if !here() {
        return Ok(Stroke::Nothing);
    }
    let still = MOUSE_EVENT_FLAGS(0);
    let pointer = borrow();
    pointer.put(first, still)?;
    hand::follow(first);
    cancel::sleep(pace)?;
    let (down, up) = events(Button::Left);
    let held = Held(up);
    pointer.put(first, down)?;
    for (i, &p) in path.iter().enumerate().skip(1) {
        cancel::sleep(pace)?;
        // Whatever has moved it since the last point is the user's hand.
        let far = astray(self::pointer(), &path[..i]);
        if pulled(far) || !here() {
            drop(held);
            drop(pointer);
            if let Some(l) = loan().as_mut() {
                l.due = Instant::now();
            }
            let _ = KEEPER.send(());
            return Ok(Stroke::Half);
        }
        pointer.put(p, still)?;
        hand::follow(p);
    }
    cancel::sleep(pace)?;
    // There is only one left button. If the user has clicked, it is up now, and
    // nothing was drawn from there on.
    let button = if is_swapped() { VK_RBUTTON } else { VK_LBUTTON };
    let up = || unsafe { GetAsyncKeyState(button.0 as i32) } >= 0;
    if path.len() > 1 && up() {
        cancel::sleep(20)?; // Windows may only be late
        if up() {
            return Ok(Stroke::Half);
        }
    }
    Ok(Stroke::Whole)
}

/// How many notches of a wheel that moves by `lines` each are worth `notches`
/// of an ordinary one, which moves by three.
fn same_distance(notches: i32, lines: u32) -> i32 {
    // The highest number means a whole screen.
    let lines = if lines == u32::MAX { 15 } else { lines.clamp(1, 100) as i32 };
    ((notches.clamp(1, 50) * 3 + lines / 2) / lines).max(1)
}

/// Turn the wheel over a place.
pub fn scroll(at: (i32, i32), direction: Direction, notches: i32) -> Result<()> {
    let (flag, step, setting) = match direction {
        Direction::Up => (MOUSEEVENTF_WHEEL, 120, SPI_GETWHEELSCROLLLINES),
        Direction::Down => (MOUSEEVENTF_WHEEL, -120, SPI_GETWHEELSCROLLLINES),
        Direction::Right => (MOUSEEVENTF_HWHEEL, 120, SPI_GETWHEELSCROLLCHARS),
        Direction::Left => (MOUSEEVENTF_HWHEEL, -120, SPI_GETWHEELSCROLLCHARS),
    };
    let mut lines = 3u32;
    let _ = unsafe { SystemParametersInfoW(setting, 0, Some((&raw mut lines).cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)) };
    hands_off()?;
    let pointer = borrow();
    hand::go(at);
    pointer.put(at, MOUSE_EVENT_FLAGS(0))?;
    cancel::sleep(20)?;
    for _ in 0..same_distance(notches, lines) {
        cancel::check()?;
        keys_up()?; // together with Ctrl, this would change the size of the page
        send(&[mouse(flag, step)])?;
        std::thread::sleep(std::time::Duration::from_millis(8));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hand_is_told_from_a_late_pointer() {
        let path: Vec<(i32, i32)> = (0..40).map(|i| (100 + 9 * i, 200)).collect();
        // Windows still shows where it was three points ago.
        assert_eq!(astray((100 + 9 * 17, 200), &path[..21]), 0);
        assert!(astray((100 + 9 * 20 + 1, 201), &path[..21]) <= 2);
        // Somebody has pulled it away.
        assert!(astray((100 + 9 * 20, 260), &path[..21]) == 60 && astray((300, 260), &path[..3]) > PULL);
        assert_eq!(astray((5, 5), &[]), 0);
    }

    #[test]
    fn knows_which_keys_change_a_text() {
        for k in ["Delete", "ctrl+backspace", "enter", "a", "shift+5", "Ctrl + V", "ctrl+x"] {
            assert!(changes_text(k), "{k}");
        }
        for k in ["ctrl+n", "ctrl+a", "ctrl+s", "alt+f4", "win+d", "down", "f5", "esc", "ctrl+home", ""] {
            assert!(!changes_text(k), "{k}");
        }
    }

    #[test]
    fn the_mouse_lands_on_the_exact_pixel() {
        for (from, len) in [(0, 1920), (0, 3440), (-1440, 3600), (-2560, 5800), (0, 7680)] {
            for v in from..from + len {
                assert_eq!(from + ((i64::from(part(v, from, len)) * i64::from(len)) >> 16) as i32, v);
            }
        }
    }

    #[test]
    fn the_users_pointer_comes_back() {
        let (home, left) = ((500, 500), (100, 900));
        let (soon, late) = (OPENING + Duration::from_millis(50), Duration::from_millis(900));
        assert_eq!((place((101, 899), home, left, soon), place((101, 899), home, left, late)), (home, home));
        // They were moving it all the time.
        assert_eq!(place((130, 890), home, left, soon), (530, 490));
        // They have looked for it and taken it from where it was.
        assert_eq!(place((400, 700), home, left, late), (400, 700));
    }

    #[test]
    fn scrolls_as_far_with_any_wheel() {
        let far = |n| [3, 1, 6, 15, 0, u32::MAX].map(|lines| same_distance(n, lines));
        assert_eq!(far(5), [5, 15, 3, 1, 15, 1]);
        assert_eq!(far(20), [20, 60, 10, 4, 60, 4]);
        assert_eq!(far(1), [1, 3, 1, 1, 3, 1]);
    }

    #[test]
    fn tells_one_shortcut_from_several() {
        let all = |k: &str| one_by_one(k).join("|");
        assert_eq!(all("ctrl+z ctrl+z  ctrl+z"), "ctrl+z|ctrl+z|ctrl+z");
        assert_eq!((all("ctrl+a delete").as_str(), all("ctrl+k, ctrl+s").as_str(), all("Ctrl + A Delete").as_str()), ("ctrl+a|delete", "ctrl+k|ctrl+s", "Ctrl+A|Delete"));
        for one in ["Ctrl + Shift+S", "page down", "Page Up", "ctrl+,", "ctrl++", "f5", "win", "volume up", "nonsense ctrl+z"] {
            assert_eq!(all(one), one);
        }
    }

    #[test]
    fn parses_shortcuts() {
        assert_eq!(parse_keys("Ctrl + Shift + S").unwrap(), vec![VK_CONTROL, VK_SHIFT, VIRTUAL_KEY(b'S' as u16)]);
        assert_eq!(parse_keys("alt+F4").unwrap(), vec![VK_MENU, VK_F4]);
        assert_eq!(parse_keys("ctrl++").unwrap(), vec![VK_CONTROL, VK_ADD]);
        assert_eq!((parse_keys("Print_Screen").unwrap(), parse_keys("volume_up").unwrap()), (vec![VK_SNAPSHOT], vec![VK_VOLUME_UP]));
        assert_eq!(parse_keys("Control+Escape").unwrap(), parse_keys("ctrl+esc").unwrap());
        assert!(parse_keys("ctrl+banana").is_err());
        assert!(parse_keys("f99").is_err());
        assert!(parse_keys("").is_err());
    }
}
