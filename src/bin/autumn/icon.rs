//! Icons for windows, and for the place next to the clock.
use crate::{Ears, tray, ui};
use std::sync::Mutex;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
use windows::Win32::UI::Shell::NIM_MODIFY;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, Result, w};
use wingman::icon;
use wingman::theme::Tone;

/// The icon of the program, for its windows. Windows takes other sizes out of the
/// program file by itself if it comes from there.
pub fn create(size: i32) -> Result<HICON> {
    let file = unsafe { GetModuleHandleW(None).and_then(|m| LoadIconW(Some(m.into()), PCWSTR(1 as _))) };
    file.or_else(|_| make(size, &icon::picture(size.max(1) as usize)))
}

/// What the icon next to the clock looks like: its size, the taskbar, and whether
/// she hears the user.
type Look = (i32, Tone, bool);
static SHOWN: Mutex<Option<Look>> = Mutex::new(None);

fn look(hears: bool) -> Look {
    // The taskbar can have another scale than the program was started with.
    let dpi = unsafe { FindWindowW(w!("Shell_TrayWnd"), None).map_or(0, |bar| GetDpiForWindow(bar)) };
    let size = unsafe { if dpi == 0 { GetSystemMetrics(SM_CXSMICON) } else { GetSystemMetricsForDpi(SM_CXSMICON, dpi) } };
    (size.clamp(16, 256), icon::taskbar_tone(), hears)
}

/// The one next to the clock. It is full while she hears the user, and has the colour
/// that can be seen on the taskbar.
pub fn tray(hears: bool) -> Result<HICON> {
    let (size, tone, _) = *SHOWN.lock().unwrap().insert(look(hears));
    make(size, &icon::tray(size as usize, tone, hears))
}

/// Whether the one next to the clock should look different by now.
fn is_old(hears: bool) -> bool {
    SHOWN.lock().unwrap().is_some_and(|shown| shown != look(hears))
}

/// Both her hearing and the taskbar can change at any time, so this is worth a look
/// every second.
pub fn keep_up() {
    if ui(|u| is_old(u.ears == Ears::On)) == Some(true) {
        tray::show(NIM_MODIFY);
    }
}

fn make(size: i32, points: &[[u8; 4]]) -> Result<HICON> {
    let points: Vec<u8> = points.iter().flat_map(|p| [p[2], p[1], p[0], p[3]]).collect();
    unsafe {
        let color = CreateBitmap(size, size, 1, 32, Some(points.as_ptr().cast()));
        let mask = CreateBitmap(size, size, 1, 1, None);
        let icon = CreateIconIndirect(&ICONINFO { fIcon: true.into(), hbmMask: mask, hbmColor: color, ..Default::default() });
        let _ = DeleteObject(color.into());
        let _ = DeleteObject(mask.into());
        icon
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_icon_next_to_the_clock_grows_old() {
        assert!(!is_old(true), "there is none yet");
        let icons = [tray(true), create(32)].map(Result::unwrap);
        assert!(!is_old(true) && is_old(false));
        unsafe { DestroyIcon(icons[0]) }.unwrap();
        assert_eq!(make(16, &icon::picture(16)).map(|i| unsafe { DestroyIcon(i) }.is_ok()), Ok(true));
    }
}
