//! A window that is nothing but a picture. Most lie on top of everything, the
//! apps below shine through, and clicks go to them.
use anyhow::{Result, ensure};
use std::ptr::null_mut;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::DirectComposition::DCompositionWaitForCompositorClock;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{CreateEventW, INFINITE, SetEvent, WaitForSingleObject};
use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForMonitor, MDT_EFFECTIVE_DPI, SetThreadDpiAwarenessContext};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

const CLASS: PCWSTR = w!("WingmanLayer");

pub struct Layer {
    hwnd: HWND,
    dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    points: *mut u32,
    /// How large the bitmap is, and the picture in its top left corner.
    room: (i32, i32),
    size: (i32, i32),
    shown: bool,
    /// Clicks go through it, and it stays on top.
    ghost: bool,
}

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // Nobody closes it from outside, and the picture already has the right size
    // for the screen it goes to.
    if matches!(m, WM_CLOSE | WM_DPICHANGED) { LRESULT(0) } else { unsafe { DefWindowProcW(h, m, wp, lp) } }
}

impl Layer {
    /// Belongs to the thread that makes it, which must look after its messages.
    pub fn new() -> Result<Self> {
        unsafe {
            SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let instance = GetModuleHandleW(None)?.into();
            // Fails if it is there already, which does not matter.
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: instance, lpszClassName: CLASS, ..Default::default() });
            // Clicks, and whoever asks what is at some place, look through this.
            let through = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST;
            let hwnd = CreateWindowExW(through, CLASS, None, WS_POPUP | WS_DISABLED, 0, 0, 1, 1, None, None, Some(instance), None)?;
            // Otherwise the taskbar could take it for a full-screen program.
            let _ = SetPropW(hwnd, w!("NonRudeHWND"), Some(HANDLE(1 as _)));
            Ok(Self::of(hwnd, true))
        }
    }

    /// A picture in the taskbar that can be clicked, and has the keyboard like
    /// any other window. The class of the window says what happens then.
    pub fn window(class: PCWSTR, title: PCWSTR) -> Result<Self> {
        unsafe {
            let instance = GetModuleHandleW(None)?.into();
            let hwnd = CreateWindowExW(WS_EX_LAYERED | WS_EX_APPWINDOW, class, title, WS_POPUP | WS_SYSMENU | WS_MINIMIZEBOX, 0, 0, 1, 1, None, None, Some(instance), None)?;
            Ok(Self::of(hwnd, false))
        }
    }

    fn of(hwnd: HWND, ghost: bool) -> Self {
        let dc = unsafe { CreateCompatibleDC(None) };
        Self { hwnd, dc, bitmap: HBITMAP::default(), old: HGDIOBJ::default(), points: null_mut(), room: (0, 0), size: (0, 0), shown: false, ghost }
    }

    pub fn handle(&self) -> HWND {
        self.hwnd
    }

    /// The points of a square picture, line by line: opacity, red, green and
    /// blue, with the colours already multiplied by the opacity.
    pub fn canvas(&mut self, side: usize) -> Result<&mut [u32]> {
        let n = side as i32;
        self.reserve((n, n))?;
        self.size = (n, n);
        Ok(unsafe { std::slice::from_raw_parts_mut(self.points, side * side) })
    }

    /// The same for a picture whose size changes all the time, and how many
    /// points there are in a line.
    pub fn wide_canvas(&mut self, wide: usize, high: usize) -> Result<(&mut [u32], usize)> {
        let size = (wide as i32, high as i32);
        if size.0 > self.room.0 || size.1 > self.room.1 {
            self.reserve((size.0.max(self.room.0) + 160, size.1.max(self.room.1) + 40))?;
        }
        self.size = size;
        let stride = self.room.0 as usize;
        Ok((unsafe { std::slice::from_raw_parts_mut(self.points, stride * self.room.1 as usize) }, stride))
    }

    /// Have a bitmap of exactly this size.
    fn reserve(&mut self, room: (i32, i32)) -> Result<()> {
        if self.room != room {
            let head = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: room.0, biHeight: -room.1, biPlanes: 1, biBitCount: 32, ..Default::default() };
            let mut points = null_mut();
            unsafe {
                let new = CreateDIBSection(Some(self.dc), &BITMAPINFO { bmiHeader: head, ..Default::default() }, DIB_RGB_COLORS, &mut points, None, 0)?;
                ensure!(!points.is_null(), "no memory for a picture");
                let old = SelectObject(self.dc, new.into());
                if self.bitmap.is_invalid() {
                    self.old = old;
                } else {
                    let _ = DeleteObject(self.bitmap.into());
                }
                self.bitmap = new;
            }
            (self.points, self.room) = (points.cast(), room);
        }
        Ok(())
    }

    /// Show the picture as it is now, with its middle at `at`. `seen` runs from
    /// 0 to 1.
    pub fn show(&mut self, at: (i32, i32), seen: f32) -> Result<()> {
        self.show_from(self.corner(at), seen)
    }

    /// The same with its top left corner there.
    pub fn show_from(&mut self, to: POINT, seen: f32) -> Result<()> {
        let (size, from) = (SIZE { cx: self.size.0, cy: self.size.1 }, POINT::default());
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: (seen.clamp(0.0, 1.0) * 255.0) as u8, AlphaFormat: AC_SRC_ALPHA as u8 };
        unsafe { UpdateLayeredWindow(self.hwnd, None, Some(&to), Some(&size), Some(self.dc), Some(&from), COLORREF(0), Some(&blend), ULW_ALPHA) }?;
        if !self.shown {
            if self.ghost {
                self.raise();
            } else {
                let _ = unsafe { ShowWindow(self.hwnd, SW_SHOW) };
                self.shown = true;
            }
        }
        Ok(())
    }

    /// Move the picture that is there already, which takes next to no time.
    pub fn place(&self, at: (i32, i32)) {
        let to = self.corner(at);
        let _ = unsafe { SetWindowPos(self.hwnd, None, to.x, to.y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) };
    }

    fn corner(&self, at: (i32, i32)) -> POINT {
        POINT { x: at.0 - self.size.0 / 2, y: at.1 - self.size.1 / 2 }
    }

    /// Menus that opened later, and the taskbar, would cover it.
    pub fn raise(&mut self) {
        let _ = unsafe { SetWindowPos(self.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_SHOWWINDOW) };
        self.shown = true;
    }

    pub fn hide(&mut self) {
        if std::mem::take(&mut self.shown) {
            let _ = unsafe { ShowWindow(self.hwnd, SW_HIDE) };
        }
    }

    pub fn shown(&self) -> bool {
        self.shown
    }
}

impl Drop for Layer {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
            if !self.bitmap.is_invalid() {
                SelectObject(self.dc, self.old);
                let _ = DeleteObject(self.bitmap.into());
            }
            let _ = DeleteDC(self.dc);
        }
    }
}

/// How much larger things are shown on the screen with this point.
pub fn scale_at((x, y): (i32, i32)) -> f32 {
    let (mut dx, mut dy) = (96, 96);
    unsafe {
        let monitor = MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST);
        let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
    }
    dx as f32 / 96.0
}

/// Wakes up the thread of a picture when there is something new to show.
pub struct Bell(HANDLE);

unsafe impl Send for Bell {}
unsafe impl Sync for Bell {}

impl Bell {
    pub fn new() -> Self {
        Self(unsafe { CreateEventW(None, false, false, None) }.unwrap_or_default())
    }

    pub fn ring(&self) {
        let _ = unsafe { SetEvent(self.0) };
    }

    /// Wait until the screen shows its next picture, or until somebody rings.
    pub fn next_frame(&self) {
        // Other timers of Windows are too coarse for even movements.
        if unsafe { DCompositionWaitForCompositorClock(Some(&[self.0]), 100) } > 1 {
            // The screen is off.
            unsafe { WaitForSingleObject(self.0, 100) };
        }
    }

    /// Wait until somebody rings or a window of this thread gets a message.
    pub fn sleep(&self, most: Option<u32>) {
        unsafe { MsgWaitForMultipleObjectsEx(Some(&[self.0]), most.unwrap_or(INFINITE), QS_ALLINPUT, MWMO_INPUTAVAILABLE) };
    }
}

/// Deal with the messages for this thread's windows.
pub fn pump() {
    let mut m = MSG::default();
    while unsafe { PeekMessageW(&mut m, None, 0, 0, PM_REMOVE) }.as_bool() {
        unsafe { DispatchMessageW(&m) };
    }
}
