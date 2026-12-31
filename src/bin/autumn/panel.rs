//! Where Autumn is on the screen, and what she shows at the moment.
use crate::face::{self, Kind, Line, State, Strip};
use crate::{Ears, Mode, Ui, pretty, save, ui};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Shell::{ABM_GETSTATE, ABS_AUTOHIDE, APPBARDATA, SHAppBarMessage};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::BOOL;
use wingman::wish::Spot;
use wingman::tongue::{self, Tongue};
use wingman::{runner, speech, win};

pub const BACK: COLORREF = rgb(11, 16, 23);
const TEXT: COLORREF = rgb(236, 242, 248);

/// How far the ring is above the taskbar when nobody has moved it.
const ABOVE: i32 = 52;

pub const fn rgb(r: u32, g: u32, b: u32) -> COLORREF {
    COLORREF(r | g << 8 | b << 16)
}

pub struct Screen {
    /// What Windows calls it.
    name: String,
    /// The part that is not the taskbar.
    pub work: RECT,
    /// How much larger things are there, in 96ths.
    pub dpi: i32,
}

fn measure(monitor: HMONITOR) -> Screen {
    let mut mi = MONITORINFOEXW::default();
    mi.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    let (mut dx, mut dy) = (96, 96);
    unsafe {
        let _ = GetMonitorInfoW(monitor, (&raw mut mi).cast());
        let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        // Windows does not count a taskbar that hides itself.
        let mut bar = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, ..Default::default() };
        let (work, whole) = (&mut mi.monitorInfo.rcWork, mi.monitorInfo.rcMonitor);
        if SHAppBarMessage(ABM_GETSTATE, &mut bar) as u32 & ABS_AUTOHIDE != 0 && work.bottom == whole.bottom {
            work.bottom -= 48 * dx as i32 / 96;
        }
    }
    let end = mi.szDevice.iter().position(|c| *c == 0).unwrap_or(mi.szDevice.len());
    Screen { name: String::from_utf16_lossy(&mi.szDevice[..end]), work: mi.monitorInfo.rcWork, dpi: dx as i32 }
}

/// The screen with the window `near` on it, or without a window the one with
/// this place.
pub fn screen(near: Option<HWND>, place: (i32, i32)) -> Screen {
    let mut monitor = near.map_or(HMONITOR::default(), |h| unsafe { MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) });
    // If the window has just closed, Windows names no screen at all.
    if monitor.is_invalid() {
        monitor = unsafe { MonitorFromPoint(POINT { x: place.0, y: place.1 }, MONITOR_DEFAULTTONEAREST) };
    }
    measure(monitor)
}

fn screens() -> Vec<Screen> {
    unsafe extern "system" fn collect(m: HMONITOR, _: HDC, _: *mut RECT, all: LPARAM) -> BOOL {
        unsafe { (*(all.0 as *mut Vec<HMONITOR>)).push(m) };
        BOOL(1)
    }
    let mut all: Vec<HMONITOR> = Vec::new();
    let _ = unsafe { EnumDisplayMonitors(None, None, Some(collect), LPARAM(&raw mut all as isize)) };
    all.into_iter().map(measure).collect()
}

/// Where the ring belongs while there is no pill: `place` is a part of the way
/// from the left to the right and from the top to the bottom.
fn home(work: &RECT, dpi: i32, place: Option<(f32, f32)>) -> (i32, i32) {
    let (w, h) = (work.right - work.left, work.bottom - work.top);
    let room = 26 * dpi / 96;
    let (x, y) = match place {
        Some((x, y)) => (work.left + (w as f32 * x) as i32, work.top + (h as f32 * y) as i32),
        None => (work.left + w / 2, work.bottom - ABOVE * dpi / 96),
    };
    // Not `clamp`, which ends the program if there is no room at all.
    (x.min(work.right - room).max(work.left + room), y.min(work.bottom - room).max(work.top + room))
}

/// Where a point is on the way from the left to the right and from the top to
/// the bottom.
fn part((x, y): (i32, i32), work: &RECT) -> (f32, f32) {
    let part = |at: i32, from: i32, to: i32| ((at - from) as f32 / (to - from).max(1) as f32).clamp(0.0, 1.0);
    (part(x, work.left, work.right), part(y, work.top, work.bottom))
}

/// The ring was dropped here, and here it stays.
pub fn dropped(at: (i32, i32)) {
    let on = screen(None, at);
    save(|s| (s.place, s.screen) = (Some(part(at, &on.work)), on.name));
    layout();
}

/// The nearest of these screens in this direction.
fn towards(from: &RECT, all: &[RECT], (dx, dy): (i8, i8)) -> Option<usize> {
    let middle = |r: &RECT| ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
    let from = middle(from);
    let far = |r: &RECT| (middle(r).0 - from.0, middle(r).1 - from.1);
    let there = all.iter().enumerate().filter(|(_, r)| far(r).0 * i32::from(dx) + far(r).1 * i32::from(dy) > 0);
    there.min_by_key(|(_, r)| i64::from(far(r).0).pow(2) + i64::from(far(r).1).pow(2)).map(|(i, _)| i)
}

/// The user wants the ring to be somewhere else. Fails with the reason.
pub fn go(to: Spot) -> Result<(), String> {
    let (home, old) = ui(|u| (u.home, u.settings.place)).unwrap_or_default();
    let now = screen(None, home);
    let all = screens();
    let (place, name) = match to {
        Spot::Home => (None, String::new()),
        Spot::Here(x, y) => {
            let (px, py) = part(home, &now.work);
            let edge = |d: i8, now: f32, low: f32| match d {
                -1 => low,
                1 => 1.0 - low,
                _ => now,
            };
            (Some((edge(x, px, 0.04), edge(y, py, 0.07))), now.name)
        }
        Spot::Screen(..) | Spot::OtherScreen if all.len() < 2 => return Err("There is only one screen.".into()),
        Spot::Screen(x, y) => {
            let works: Vec<RECT> = all.iter().map(|s| s.work).collect();
            let words = match (x, y) {
                (-1, _) => "to the left of",
                (1, _) => "to the right of",
                (_, -1) => "above",
                _ => "below",
            };
            let i = towards(&now.work, &works, (x, y)).ok_or_else(|| format!("There is no screen {words} this one."))?;
            (old, all[i].name.clone())
        }
        Spot::OtherScreen => {
            let i = all.iter().position(|s| s.name == now.name).unwrap_or(0);
            (old, all[(i + 1) % all.len()].name.clone())
        }
    };
    save(|s| (s.place, s.screen) = (place, name));
    layout();
    Ok(())
}

/// What the ring shows.
fn state(u: &Ui) -> State {
    match u.mode {
        // They have begun to answer.
        Mode::Asking if !u.heard.is_empty() => State::Listening,
        Mode::Approval | Mode::Asking => State::Asking,
        Mode::Input | Mode::Hearing if u.ears == Ears::On => State::Listening,
        Mode::Working if u.paused => State::Resting,
        Mode::Working if u.step.is_none() => State::Thinking,
        Mode::Working => State::Working,
        Mode::Result { ok: false } => State::Failed,
        _ if !u.helping.is_empty() => State::Working,
        _ => match u.ears {
            Ears::Starting => State::Starting,
            Ears::Off | Ears::Lost => State::Deaf,
            Ears::On if u.resting() => State::Resting,
            Ears::On => State::Listening,
        },
    }
}

/// What was heard, as one would write it.
fn written(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map_or(String::new(), |first| first.to_uppercase().chain(letters).collect())
}

/// Autumn's own words are English up to here.
fn in_their_language(mut l: Line) -> Line {
    if tongue::current() == Tongue::English {
        return l;
    }
    if !matches!(l.kind, Kind::Typing | Kind::Heard | Kind::Request) {
        l.text = l.text.split('\n').map(tongue::show).collect::<Vec<_>>().join("\n");
    }
    l.title = tongue::show(&l.title);
    l.links = l.links.iter().map(|t| tongue::show(t)).collect();
    l
}

/// What the pill says.
fn line(u: &Ui) -> Line {
    let typed = u.keys && !u.typed.is_empty();
    match u.mode {
        Mode::Approval => Line::new(Kind::Approval, &u.text),
        Mode::Input | Mode::Asking | Mode::Working if !typed && !u.heard.is_empty() => Line::new(Kind::Heard, written(&tongue::as_said(&u.heard))),
        Mode::Input | Mode::Asking if typed || (u.keys && u.mode == Mode::Input) => Line { caret: u.caret, ..Line::new(Kind::Typing, &u.typed) },
        Mode::Working if u.keys => Line { caret: u.caret, ..Line::new(Kind::Typing, &u.typed).titled(if u.title.is_empty() { "At work" } else { &u.title }) },
        Mode::Input => Line::new(Kind::Ear, ""),
        Mode::Asking => Line::new(Kind::Question, &u.text),
        Mode::Hearing => Line::new(Kind::Heard, written(&tongue::as_said(&u.text))),
        Mode::Working if u.paused => Line::new(Kind::Note, "Paused. Say \u{201C}go on\u{201D} when you're ready."),
        Mode::Working => working(u),
        // The user may have been away when it rang.
        Mode::Result { .. } if let Some(r) = &u.ringing => Line::new(Kind::Note, format!("{} ({})", r.text, r.at)),
        Mode::Result { .. } => {
            let links = u.links.iter().map(|l| l.0.clone()).collect::<Vec<_>>();
            match u.kind {
                Kind::Said if !u.replies().speaks() => Line::new(Kind::Note, &u.text).with(links),
                // It was only heard, so where it is from is left to be read.
                Kind::Said if !u.replies().writes() && !links.is_empty() => Line::new(Kind::Note, "From").with(links),
                kind => Line::new(kind, &u.text).with(links),
            }
        }
        Mode::Idle => Line::default(),
    }
}

/// What she does at the moment, below the name of the whole task.
fn working(u: &Ui) -> Line {
    // It may take half a minute until the first word.
    if u.waits() && let Some(model) = runner::starting() {
        return Line::new(Kind::Step, format!("Waking up {model}\u{2026}"));
    }
    match &u.step {
        Some(l) if l.kind == Kind::Step && !u.title.is_empty() => l.clone().titled(&u.title),
        Some(l) => l.clone(),
        None => Line::new(Kind::Request, written(&tongue::as_said(&u.request))),
    }
}

/// The controls beside her sign.
fn strip(u: &Ui) -> Strip {
    let r = u.replies();
    Strip { mic: u.ears == Ears::On, voice: r.speaks(), letters: r.writes() }
}

/// What she is doing, in words for the user: "open Paint" is "Opening Paint".
/// None for what tells them nothing.
pub fn doing(what: &str) -> Option<String> {
    let clean = what.split_whitespace().collect::<Vec<_>>().join(" ");
    let (verb, rest) = clean.split_once(' ').unwrap_or((&clean, ""));
    // What stands in quotation marks, unless it is long or looks like code.
    let quoted = || rest.split('"').nth(1).filter(|q| !q.is_empty() && q.chars().count() <= 40 && !q.contains('\\'));
    let with = |word: &str| quoted().map_or(word.to_string(), |q| format!("{word} \u{201C}{q}\u{201D}"));
    let host = |url: &str| url.split("://").nth(1).and_then(|r| r.split(['/', '?', '#']).next()).map(|h| h.trim_start_matches("www.").to_string());
    Some(match (verb, rest.split(' ').next().unwrap_or_default()) {
        // A timer has its own words.
        ("wait", _) | ("set" | "end", "a") if clean.starts_with("wait") || clean.contains(" a timer") => return None,
        ("open" | "opening", _) => format!("Opening {}", host(rest).unwrap_or_else(|| rest.to_string())),
        ("click", "at") => "Clicking".into(),
        ("click", _) => with("Clicking"),
        ("type", _) => with("Typing"),
        ("press", _) => format!("Pressing {}", rest.split(' ').map(pretty).collect::<Vec<_>>().join(" ")),
        ("scroll", _) => format!("Scrolling {rest}"),
        ("draw", _) => "Drawing".into(),
        ("write", _) => with("Writing"),
        ("show", "the" | "a") if clean.contains(" list") => "Writing a list".into(),
        ("show", _) => with("Showing"),
        ("tick" | "untick", _) => "Ticking it off".into(),
        ("add" | "take", _) if clean.ends_with(" the list") => "Changing the list".into(),
        ("wipe", _) => "Clearing the screen".into(),
        ("switch", _) => with("Switching to"),
        ("take", _) => "Looking at the window".into(),
        ("change", _) => format!("Changing {rest}"),
        ("window", "close") => "Closing the window".into(),
        ("window", "maximize") => "Enlarging the window".into(),
        ("window", "minimize") => "Putting the window away".into(),
        ("window", "otherscreen") => "Moving it to the other screen".into(),
        ("window", _) => "Moving the window".into(),
        _ => clean[..clean.chars().next()?.len_utf8()].to_uppercase() + &clean[clean.chars().next()?.len_utf8()..],
    })
}

/// Show everything as it is now.
pub fn layout() {
    let Some((bar, near, place, name, hidden)) = ui(|u| (u.bar, u.window, u.settings.place, u.settings.screen.clone(), u.full_screen && u.mode == Mode::Idle)) else { return };
    // The desktop is one window on all screens, so it does not tell where the
    // user is. Then the ring stays where it is.
    let tells = |&h: &HWND| unsafe { IsWindow(Some(h)) }.as_bool() && !matches!(win::describe(h).class.as_str(), "Progman" | "WorkerW");
    let chosen = if name.is_empty() { None } else { screens().into_iter().find(|s| s.name == name) };
    let Screen { work, dpi, .. } = chosen.unwrap_or_else(|| screen(near.filter(tells), ui(|u| u.home).unwrap_or_default()));
    let home = home(&work, dpi, place);
    let Some((state, line, solid, keys)) = ui(|u| {
        u.home = home;
        let line = in_their_language(line(u));
        // She can be stopped while she works or speaks, and what is there to be
        // read can be closed.
        let stop = match u.mode {
            Mode::Working => true,
            Mode::Result { .. } => !line.text.is_empty(),
            Mode::Asking => line.links.is_empty(),
            _ => false,
        };
        // While a task runs, clicks on the capsule are for what is below, except
        // on this button.
        (state(u), Line { stop, strip: Some(strip(u)), ..line }, u.mode != Mode::Working || u.keys, u.keys)
    }) else { return };
    unsafe {
        if keys {
            // Nobody sees it, but it is where Windows puts what helps with typing.
            let _ = SetWindowPos(bar, Some(HWND_TOPMOST), home.0, home.1, 40 * dpi / 96, 24 * dpi / 96, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        } else {
            let _ = ShowWindow(bar, SW_HIDE);
        }
    }
    speech::expect(matches!(state, State::Asking | State::Thinking | State::Working));
    if hidden { face::hide() } else { face::show(state, home, work, line, solid) }
}

pub fn edit_colors(wp: WPARAM) -> LRESULT {
    unsafe {
        let dc = HDC(wp.0 as *mut _);
        SetTextColor(dc, TEXT);
        SetBkColor(dc, BACK);
        SetDCBrushColor(dc, BACK);
        LRESULT(GetStockObject(DC_BRUSH).0 as isize)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ring_is_always_on_the_screen() {
        for (work, dpi) in [(RECT { left: 0, top: 0, right: 3440, bottom: 1392 }, 96), (RECT { left: -400, top: 1440, right: 1520, bottom: 2436 }, 168)] {
            let room = 26 * dpi / 96;
            for x in [0.0, 0.2, 0.5, 0.9, 1.0] {
                for y in [0.0, 0.4, 1.0] {
                    let h = home(&work, dpi, Some((x, y)));
                    assert!(h.0 >= work.left + room && h.0 <= work.right - room && h.1 >= work.top + room && h.1 <= work.bottom - room, "{h:?}");
                    let nowhere = home(&RECT::default(), dpi, Some((x, y)));
                    assert!(nowhere.0.abs() < 100, "even if there is no screen");
                }
            }
            let h = home(&work, dpi, None);
            assert_eq!(h, ((work.left + work.right) / 2, work.bottom - ABOVE * dpi / 96));
        }
    }

    #[test]
    fn finds_the_next_screen() {
        let of = |left, top, w, h| RECT { left, top, right: left + w, bottom: top + h };
        // A wide one, a smaller one below it, and one on the right.
        let all = [of(0, 0, 3440, 1392), of(-400, 1440, 1920, 1032), of(3440, 0, 1920, 1032)];
        assert_eq!([(0, 1), (1, 0), (0, -1)].map(|d| towards(&all[0], &all, d)), [Some(1), Some(2), Some(2)]);
        assert_eq!([(0, -1), (0, 1), (-1, 0)].map(|d| towards(&all[1], &all, d)), [Some(0), None, None]);
        assert_eq!(part((860, 696), &all[0]), (0.25, 0.5));
        assert_eq!(part((-900, 9999), &all[1]), (0.0, 1.0));
    }

    #[test]
    fn tells_what_she_does_in_plain_words() {
        for (what, words) in [
            ("open Paint", "Opening Paint"), ("opening https://www.google.com/search?q=2048+game", "Opening google.com"), ("press ctrl+shift+n", "Pressing Ctrl+Shift+N"),
            ("press ctrl+z ctrl+z", "Pressing Ctrl+Z Ctrl+Z"), ("click button \"Text\"", "Clicking \u{201C}Text\u{201D}"), ("click at 560,410", "Clicking"), ("type \"12\" into combobox \"Font size\"", "Typing \u{201C}12\u{201D}"),
            ("type \" /\\\\\\n / \\\\\"", "Typing"), ("draw 6 shapes", "Drawing"), ("window close untitled - paint", "Closing the window"), ("window left brave", "Moving the window"),
            ("take a screenshot of the window", "Looking at the window"), ("change the volume", "Changing the volume"), ("switch to \"YouTube - Brave\"", "Switching to \u{201C}YouTube - Brave\u{201D}"),
            ("noted: likes tea", "Noted: likes tea"), ("\u{E9}t\u{E9}", "\u{C9}t\u{E9}"), ("scroll down", "Scrolling down"),
        ] {
            assert_eq!(doing(what).as_deref(), Some(words), "{what}");
        }
        assert_eq!((doing("wait 500 ms"), doing("set a timer tea"), doing("")), (None, None, None));
    }
}
