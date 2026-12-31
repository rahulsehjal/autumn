//! Top-level windows: listing, focusing, describing and capturing.
use anyhow::{Result, bail};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow};
use windows::Win32::System::DataExchange::IsClipboardFormatAvailable;
use windows::Win32::System::Ole::CF_HDROP;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::HiDpi::{GetDpiForWindow, GetWindowDpiAwarenessContext, SetThreadDpiAwarenessContext};
use windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, HSTRING, PWSTR};

#[derive(Debug, Clone)]
pub struct Window {
    pub hwnd: HWND,
    pub pid: u32,
    pub title: String,
    pub class: String,
    /// Executable name, lowercase, without ".exe".
    pub process: String,
}

impl Window {
    /// A browser, or an app that is built like one, such as WhatsApp.
    pub fn is_browser(&self) -> bool {
        self.class.starts_with("Chrome_WidgetWin") || self.class == "MozillaWindowClass"
    }

    /// A browser in the usual sense, which shows web pages from anywhere.
    pub fn is_web(&self) -> bool {
        self.is_browser() && is_web(&self.process)
    }
}

/// True for the programs that show web pages.
pub fn is_web(process: &str) -> bool {
    matches!(process, "chrome" | "msedge" | "firefox" | "brave" | "opera" | "vivaldi" | "chromium" | "arc" | "zen" | "librewolf")
}

pub fn foreground() -> HWND {
    unsafe { GetForegroundWindow() }
}

pub fn pid_of(hwnd: HWND) -> u32 {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    pid
}

/// True for windows that belong to Autumn itself.
pub fn ours(hwnd: HWND) -> bool {
    pid_of(hwnd) == unsafe { GetCurrentProcessId() }
}

/// The program file that a process runs.
pub fn program(pid: u32) -> Option<String> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
        let _ = CloseHandle(h);
        ok.then(|| String::from_utf16_lossy(&buf[..len as usize]))
    }
}

fn process_name(pid: u32) -> String {
    let path = program(pid).unwrap_or_default().to_lowercase();
    path.rsplit('\\').next().unwrap_or("").trim_end_matches(".exe").to_string()
}

pub fn describe(hwnd: HWND) -> Window {
    let mut t = [0u16; 512];
    let mut c = [0u16; 256];
    let (tl, cl) = unsafe { (GetWindowTextW(hwnd, &mut t), GetClassNameW(hwnd, &mut c)) };
    let pid = pid_of(hwnd);
    Window {
        hwnd,
        pid,
        title: String::from_utf16_lossy(&t[..tl.max(0) as usize]),
        class: String::from_utf16_lossy(&c[..cl.max(0) as usize]),
        process: process_name(pid),
    }
}

fn visible(hwnd: HWND) -> bool {
    unsafe {
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, &mut cloaked as *mut _ as *mut _, 4);
        IsWindowVisible(hwnd).as_bool() && cloaked == 0
    }
}

unsafe extern "system" fn collect(hwnd: HWND, out: LPARAM) -> BOOL {
    unsafe { (*(out.0 as *mut Vec<HWND>)).push(hwnd) };
    BOOL(1)
}

fn top_level() -> Vec<HWND> {
    let mut v: Vec<HWND> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(collect), LPARAM(&mut v as *mut _ as isize));
    }
    v
}

/// Normal application windows, front to back.
pub fn list() -> Vec<Window> {
    top_level()
        .into_iter()
        .filter(|&h| {
            let ex = unsafe { GetWindowLongPtrW(h, GWL_EXSTYLE) } as u32;
            !ours(h) && visible(h) && ex & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) == 0
        })
        .map(describe)
        .filter(|w| !w.title.is_empty() && w.class != "Progman")
        .collect()
}

/// What is in the visible fields of a classic box, in their order. Windows
/// itself does not tell what is in one for a password.
pub fn fields(hwnd: HWND) -> Vec<String> {
    let mut all: Vec<HWND> = Vec::new();
    unsafe {
        let _ = EnumChildWindows(Some(hwnd), Some(collect), LPARAM(&mut all as *mut _ as isize));
    }
    let is_field = |h: &HWND| {
        let mut c = [0u16; 32];
        let n = unsafe { GetClassNameW(*h, &mut c) }.max(0) as usize;
        String::from_utf16_lossy(&c[..n]) == "Edit" && unsafe { IsWindowVisible(*h) }.as_bool()
    };
    let text = |h: HWND| {
        let (mut buf, mut n) = (vec![0u16; 2048], 0usize);
        unsafe { SendMessageTimeoutW(h, WM_GETTEXT, WPARAM(buf.len()), LPARAM(buf.as_mut_ptr() as isize), SMTO_ABORTIFHUNG, 300, Some(&mut n)) };
        String::from_utf16_lossy(&buf[..n.min(buf.len())])
    };
    all.into_iter().filter(is_field).map(text).collect()
}

/// True if files have been copied, which can be pasted somewhere.
pub fn files_copied() -> bool {
    unsafe { IsClipboardFormatAvailable(CF_HDROP.0 as u32) }.is_ok()
}

/// Menus, drop-downs and dialogs that belong to the same app as `w`.
pub fn popups_of(w: &Window) -> Vec<HWND> {
    top_level()
        .into_iter()
        .filter(|&h| h != w.hwnd && pid_of(h) == w.pid && visible(h))
        .filter(|&h| {
            let r = rect(h);
            let owned = unsafe { GetWindow(h, GW_OWNER) }.is_ok_and(|o| o == w.hwnd);
            let class = describe(h).class;
            r.right - r.left > 8
                && r.bottom - r.top > 8
                && (owned || class == "#32768" || class.contains("Popup"))
        })
        .take(3)
        .collect()
}

pub fn rect(hwnd: HWND) -> RECT {
    let mut r = RECT::default();
    let _ = unsafe { GetWindowRect(hwnd, &mut r) };
    r
}

/// Bring a window to the front, and prove that it got there.
pub fn activate(hwnd: HWND) -> Result<()> {
    if foreground() != hwnd {
        after_typing()?;
    }
    let before = foreground();
    unsafe {
        if !IsWindow(Some(hwnd)).as_bool() {
            bail!("that window has closed");
        }
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }
        for _ in 0..4 {
            if foreground() == hwnd {
                return Ok(());
            }
            after_typing()?;
            // Windows only lets the process with the latest input change focus.
            // An unassigned key earns that right without side effects.
            let _ = crate::input::tap(VIRTUAL_KEY(0xE8));
            let _ = SetForegroundWindow(hwnd);
            crate::cancel::sleep(80)?;
            let fg = foreground();
            // A box of the app may go first. But one of its other windows that
            // was in front all the time is not what was wanted.
            if fg == hwnd || (!fg.is_invalid() && pid_of(fg) == pid_of(hwnd) && (fg != before || related(fg, hwnd))) {
                return Ok(());
            }
        }
    }
    bail!("Windows would not bring that window to the front")
}

/// Whoever types something for her, or has told her to wait, keeps the keyboard
/// until they are done.
fn after_typing() -> Result<()> {
    while crate::steer::held() && !crate::steer::pending() {
        crate::cancel::sleep(40)?;
    }
    Ok(())
}

/// While somebody types something for her, no program can take the keyboard away,
/// such as one that has just been started. Their own click still can.
pub fn keep_front(yes: bool) {
    let _ = unsafe { LockSetForegroundWindow(if yes { LSFW_LOCK } else { LSFW_UNLOCK }) };
}

/// True if these are the same window, or if one is a box that belongs to the
/// other. Two windows of the same app are not.
pub fn related(a: HWND, b: HWND) -> bool {
    let root = |h| unsafe { GetAncestor(h, GA_ROOTOWNER) };
    a == b || (!root(a).is_invalid() && root(a) == root(b))
}

/// Wait until the app has dealt with what it is doing, for up to half a second.
pub fn catch_up(hwnd: HWND) {
    unsafe { SendMessageTimeoutW(hwnd, WM_NULL, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 500, None) };
}

/// The window at the top of a spot on the screen.
pub fn at((x, y): (i32, i32)) -> HWND {
    unsafe { GetAncestor(WindowFromPoint(POINT { x, y }), GA_ROOT) }
}

pub fn show(hwnd: HWND, how: SHOW_WINDOW_CMD) {
    unsafe {
        let _ = ShowWindow(hwnd, how);
    }
}

/// Somebody who asks the user in another way than with a box. The first waits
/// for the answer, and the second says "no" for the user.
static ASKER: std::sync::OnceLock<(fn() -> bool, fn())> = std::sync::OnceLock::new();

pub fn ask_with(ask: fn() -> bool, decline: fn()) {
    let _ = ASKER.set((ask, decline));
}

const APPROVAL: windows::core::PCWSTR = windows::core::w!("Autumn needs your approval");

/// Answer "no" to a waiting question, because the user said "stop".
pub fn decline() {
    if let Some((_, decline)) = ASKER.get() {
        return decline();
    }
    unsafe {
        if let Ok(h) = FindWindowW(None, APPROVAL) {
            if ours(h) {
                let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        }
    }
}

/// Ask the user. Defaults to "no"; Esc also means no.
pub fn confirm(text: &str) -> bool {
    if let Some((ask, _)) = ASKER.get() {
        return ask() && !crate::cancel::cancelled();
    }
    let body = HSTRING::from(format!("{text}\n\nOK to continue?"));
    let answer = unsafe {
        MessageBoxW(
            None,
            &body,
            APPROVAL,
            MB_OKCANCEL | MB_ICONWARNING | MB_DEFBUTTON2 | MB_TOPMOST | MB_SETFOREGROUND,
        )
    };
    answer == IDOK && !crate::cancel::cancelled()
}

pub struct Shot {
    pub jpeg: Vec<u8>,
    /// The window, and where it was at that time.
    pub hwnd: HWND,
    pub rect: RECT,
    /// Screen position of the image's top-left corner.
    pub origin: (i32, i32),
    /// Screen pixels per image pixel.
    pub scale: f64,
    pub size: (u32, u32),
}

impl Shot {
    pub fn to_screen(&self, x: i32, y: i32) -> Option<(i32, i32)> {
        if x < 0 || y < 0 || x as u32 >= self.size.0 || y as u32 >= self.size.1 {
            return None;
        }
        Some((
            self.origin.0 + ((x as f64 + 0.5) * self.scale) as i32,
            self.origin.1 + ((y as f64 + 0.5) * self.scale) as i32,
        ))
    }
}

/// How far down a title with a menu below it goes in a window.
pub fn below_menu(hwnd: HWND) -> i32 {
    rect(hwnd).top + 72 * unsafe { GetDpiForWindow(hwnd) }.max(96) as i32 / 96
}

/// The pixels of one window only, so nothing else on screen is seen.
pub fn pixels(hwnd: HWND) -> Result<image::RgbImage> {
    let r = rect(hwnd);
    let (w, h) = ((r.right - r.left).max(0) as u32, (r.bottom - r.top).max(0) as u32);
    // Older apps draw themselves smaller than they appear, and Windows enlarges
    // them. See the window as the app itself does.
    let own = unsafe { SetThreadDpiAwarenessContext(GetWindowDpiAwarenessContext(hwnd)) };
    let img = print(hwnd);
    unsafe { SetThreadDpiAwarenessContext(own) };
    let img = img?;
    if img.dimensions() == (w, h) || w == 0 || h == 0 {
        return Ok(img);
    }
    Ok(image::imageops::resize(&img, w, h, image::imageops::FilterType::Triangle))
}

fn print(hwnd: HWND) -> Result<image::RgbImage> {
    let r = rect(hwnd);
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    if w <= 0 || h <= 0 {
        bail!("the window has no visible area");
    }
    // A program that hangs would hold us up for as long as it does.
    if unsafe { SendMessageTimeoutW(hwnd, WM_NULL, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 4000, None) }.0 == 0 {
        bail!("the window is not responding");
    }
    from_screen(w, h, |dc, _| unsafe { PrintWindow(hwnd, dc, PRINT_WINDOW_FLAGS(2)) }.as_bool())
}

/// A picture of this size, into which `paint` copies something.
pub(crate) fn from_screen(w: i32, h: i32, paint: impl FnOnce(HDC, HDC) -> bool) -> Result<image::RgbImage> {
    let mut px = vec![0u8; w as usize * h as usize * 4];
    let ok = unsafe {
        let screen = GetDC(None);
        let dc = CreateCompatibleDC(Some(screen));
        let bmp = CreateCompatibleBitmap(screen, w, h);
        let old = SelectObject(dc, bmp.into());
        let printed = paint(dc, screen);
        SelectObject(dc, old);
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        let lines = GetDIBits(dc, bmp, 0, h as u32, Some(px.as_mut_ptr().cast()), &mut info, DIB_RGB_COLORS);
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(dc);
        ReleaseDC(None, screen);
        printed && lines == h
    };
    if !ok {
        bail!("the window could not be captured");
    }
    let rgb: Vec<u8> = px.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0]]).collect();
    Ok(image::RgbImage::from_raw(w as u32, h as u32, rgb).expect("buffer matches size"))
}

/// A picture of a window for Claude, no more than 1280 pixels wide or high.
pub fn capture(hwnd: HWND) -> Result<Shot> {
    let r = rect(hwnd);
    let mut img = pixels(hwnd)?;
    let (w, h) = img.dimensions();
    let scale = (f64::from(w.max(h)) / 1280.0).max(1.0);
    if scale > 1.0 {
        let (nw, nh) = ((f64::from(w) / scale) as u32, (f64::from(h) / scale) as u32);
        img = image::imageops::resize(&img, nw.max(1), nh.max(1), image::imageops::FilterType::Triangle);
    }
    Ok(Shot { jpeg: jpeg(&img)?, hwnd, rect: r, origin: (r.left, r.top), scale, size: img.dimensions() })
}

/// A screen and its place. The main one is where both begin at 0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    pub rect: RECT,
    pub main: bool,
}

/// All screens, the main one first, and then from left to right.
pub fn screens() -> Vec<Screen> {
    unsafe extern "system" fn add(m: HMONITOR, _: HDC, _: *mut RECT, out: LPARAM) -> BOOL {
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if unsafe { GetMonitorInfoW(m, &mut i) }.as_bool() {
            unsafe { (*(out.0 as *mut Vec<Screen>)).push(Screen { rect: i.rcMonitor, main: i.dwFlags & 1 != 0 }) };
        }
        BOOL(1)
    }
    let mut all: Vec<Screen> = Vec::new();
    let _ = unsafe { EnumDisplayMonitors(None, None, Some(add), LPARAM(&mut all as *mut _ as isize)) };
    all.sort_by_key(|s| (!s.main, s.rect.left, s.rect.top));
    all
}

/// "SCREENS: 2 (1 main 2560x1600, 2 left 1920x1080)"
pub fn screens_line(all: &[Screen]) -> String {
    let main = all.first().map(|s| s.rect).unwrap_or_default();
    let place = |s: &Screen| match s.rect {
        _ if s.main => "main",
        r if r.right <= main.left => "left",
        r if r.left >= main.right => "right",
        r if r.bottom <= main.top => "above",
        r if r.top >= main.bottom => "below",
        _ => "beside",
    };
    let one = |(n, s): (usize, &Screen)| format!("{} {} {}x{}", n + 1, place(s), s.rect.right - s.rect.left, s.rect.bottom - s.rect.top);
    format!("SCREENS: {} ({})", all.len(), all.iter().enumerate().map(one).collect::<Vec<_>>().join(", "))
}

/// Everything that is on all screens now, in one picture. It can only be looked
/// at, so it has no window.
pub fn capture_all() -> Result<Shot> {
    let all = screens();
    let whole = all.iter().map(|s| s.rect).reduce(|a, b| RECT { left: a.left.min(b.left), top: a.top.min(b.top), right: a.right.max(b.right), bottom: a.bottom.max(b.bottom) });
    let Some(r) = whole.filter(|r| r.right > r.left && r.bottom > r.top) else { bail!("there is no screen") };
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    let mut img = from_screen(w, h, |dc, screen| {
        // What lies between two screens of different sizes stays black.
        all.iter().map(|s| s.rect).all(|s| unsafe { BitBlt(dc, s.left - r.left, s.top - r.top, s.right - s.left, s.bottom - s.top, Some(screen), s.left, s.top, SRCCOPY | CAPTUREBLT) }.is_ok())
    })?;
    // Each screen gets as much of it as a window would.
    let scale = (f64::from(w.max(h)) / 1920.0).max(1.0);
    if scale > 1.0 {
        img = image::imageops::resize(&img, (f64::from(w) / scale) as u32, ((f64::from(h) / scale) as u32).max(1), image::imageops::FilterType::Triangle);
    }
    Ok(Shot { jpeg: jpeg(&img)?, hwnd: HWND::default(), rect: r, origin: (r.left, r.top), scale, size: img.dimensions() })
}

pub fn jpeg(img: &image::RgbImage) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 80).encode_image(img)?;
    Ok(out)
}

pub fn place(h: HWND, how: crate::action::Place) -> Result<()> {
    use crate::action::Place::*;
    use windows::Win32::Graphics::Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
    use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow};
    use windows::Win32::UI::WindowsAndMessaging::*;
    match how {
        Close => return Ok(unsafe { PostMessageW(Some(h), WM_CLOSE, Default::default(), Default::default()) }?), // the app asks about unsaved text
        Maximize => return Ok(show(h, SW_MAXIMIZE)),
        Minimize => return Ok(show(h, SW_MINIMIZE)),
        Restore => return Ok(show(h, SW_RESTORE)),
        OtherScreen => return crate::input::press("win+shift+right"),
        Left | Right => show(h, SW_RESTORE),
    }
    unsafe {
        let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut m).ok()?;
        let (mut want, mid) = (m.rcWork, (m.rcWork.left + m.rcWork.right) / 2);
        if how == Left { want.right = mid } else { want.left = mid }
        // Windows have invisible borders of 7 px or so.
        let (mut outer, mut seen) = (RECT::default(), RECT::default());
        GetWindowRect(h, &mut outer)?;
        DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, (&raw mut seen).cast(), size_of::<RECT>() as u32)?;
        let (x, y) = (want.left - (seen.left - outer.left), want.top - (seen.top - outer.top));
        let (r, b) = (want.right + (outer.right - seen.right), want.bottom + (outer.bottom - seen.bottom));
        Ok(SetWindowPos(h, None, x, y, r - x, b - y, SWP_NOZORDER | SWP_NOACTIVATE)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screenshot_coordinates_map_back() {
        let s = Shot { jpeg: vec![], hwnd: HWND::default(), rect: RECT::default(), origin: (-100, 50), scale: 2.0, size: (640, 360) };
        assert_eq!(s.to_screen(0, 0), Some((-99, 51)));
        assert_eq!(s.to_screen(100, 10), Some((101, 71)));
        assert_eq!(s.to_screen(640, 0), None);
        assert_eq!(s.to_screen(-1, 0), None);
    }

    #[test]
    fn screens_are_described_from_the_main_one() {
        let screen = |left, top, w, h, main| Screen { rect: RECT { left, top, right: left + w, bottom: top + h }, main };
        let main = screen(0, 0, 2560, 1600, true);
        assert_eq!(screens_line(&[main]), "SCREENS: 1 (1 main 2560x1600)");
        assert_eq!(screens_line(&[main, screen(-1920, 200, 1920, 1080, false)]), "SCREENS: 2 (1 main 2560x1600, 2 left 1920x1080)");
        assert_eq!(screens_line(&[main, screen(300, -1080, 1920, 1080, false), screen(2560, 0, 1080, 1920, false)]), "SCREENS: 3 (1 main 2560x1600, 2 above 1920x1080, 3 right 1080x1920)");
    }
}
