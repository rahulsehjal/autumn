//! Emergency stop. A low-level keyboard hook watches for Esc. Only the presses
//! that Autumn makes herself are ignored: those of a screen keyboard, or of a key
//! that somebody has turned into Esc, come from a program as well.
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
use windows::Win32::UI::WindowsAndMessaging::*;

static CANCELLED: AtomicBool = AtomicBool::new(false);
static ON_ESC: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();

/// Also call `f` whenever Esc is pressed. It must return at once, because the
/// whole PC's keyboard waits for it. Only the first call counts.
pub fn on_esc(f: impl Fn() + Send + Sync + 'static) {
    let _ = ON_ESC.set(Box::new(f));
}

pub fn cancelled() -> bool {
    CANCELLED.load(Ordering::SeqCst)
}

/// Stop the current task, as if Esc had been pressed.
pub fn request() {
    CANCELLED.store(true, Ordering::SeqCst);
}

pub fn reset() {
    CANCELLED.store(false, Ordering::SeqCst);
}

/// Error out if the user pressed Esc.
pub fn check() -> anyhow::Result<()> {
    if cancelled() {
        anyhow::bail!("stopped by you");
    }
    Ok(())
}

/// Sleep that ends early (with an error) when the user presses Esc.
pub fn sleep(ms: u64) -> anyhow::Result<()> {
    let end = Instant::now() + Duration::from_millis(ms);
    loop {
        check()?;
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Ok(());
        }
        std::thread::sleep(left.min(Duration::from_millis(15)));
    }
}

unsafe extern "system" fn hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        if code >= 0 && matches!(wparam.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN) {
            let key = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
            if key.vkCode == VK_ESCAPE.0 as u32 && key.dwExtraInfo != crate::input::TAG {
                CANCELLED.store(true, Ordering::SeqCst);
                if let Some(f) = ON_ESC.get() {
                    f();
                }
            }
        }
        CallNextHookEx(None, code, wparam, lparam)
    }
}

/// Install the hook. Fails if Windows refuses, because running without a
/// working stop key is not acceptable.
pub fn install() -> anyhow::Result<()> {
    static DONE: AtomicBool = AtomicBool::new(false);
    if DONE.load(Ordering::Relaxed) {
        return Ok(());
    }
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || unsafe {
        match SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), None, 0) {
            Ok(mut last) => {
                let _ = tx.send(Ok(()));
                // Windows takes it away without a word if the PC was once too
                // busy to answer in time. So there is a new one every few seconds.
                SetTimer(None, 0, 10_000, None);
                let mut msg = MSG::default();
                while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                    if msg.message == WM_TIMER
                        && let Ok(new) = SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), None, 0)
                    {
                        let _ = UnhookWindowsHookEx(last);
                        last = new;
                    }
                }
            }
            Err(e) => {
                let _ = tx.send(Err(e));
            }
        }
    });
    rx.recv()?.map_err(|e| anyhow::anyhow!("could not install the Esc stop key: {e}"))?;
    DONE.store(true, Ordering::Relaxed);
    Ok(())
}
