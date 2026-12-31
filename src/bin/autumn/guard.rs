//! Keeps Autumn running. The program that the user starts only watches over a
//! second copy of itself, which does everything. Should that one ever crash, it
//! is started again. If the user wants, Windows starts it as well.
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use windows::ApplicationModel::{Package, StartupTask, StartupTaskState as State};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, w};
use wingman::{chatgpt, store, win};

const GUARDED: &str = "--guarded";
/// It was started again after a crash.
const BACK: &str = "--back";
/// The first words are only written. For a start that nobody has asked for just
/// now.
const QUIET: &str = "--quiet";
/// How it ends if the user wants it to start again.
const AGAIN: i32 = 64;
/// So many crashes within this time cannot be helped by another start.
const CRASHES: usize = 3;
const TIME: Duration = Duration::from_secs(120);

fn has(option: &str) -> bool {
    std::env::args().any(|a| a == option)
}

pub fn is_guarded() -> bool {
    has(GUARDED)
}

pub fn is_back() -> bool {
    has(BACK)
}

pub fn is_quiet() -> bool {
    has(QUIET)
}

/// What follows an option on the command line.
pub fn option(name: &str) -> Option<String> {
    std::env::args().skip_while(|a| a != name).nth(1)
}

/// Autumn is running already: open its panel.
pub fn show_other() -> bool {
    let Ok(other) = (unsafe { FindWindowW(crate::CLASS, None) }) else { return false };
    let (its, own) = (win::program(win::pid_of(other)), std::env::current_exe().ok());
    if let (Some(its), Some(own)) = (its, own)
        && !own.as_os_str().eq_ignore_ascii_case(&its)
        && !is_quiet()
    {
        let text = "Another version of me is already running. Please end it first, with a right click on its icon near the clock, and then start this one again.";
        unsafe { MessageBoxW(None, &HSTRING::from(text), w!("Autumn"), MB_OK | MB_ICONINFORMATION | MB_SETFOREGROUND) };
        return true;
    }
    unsafe {
        let _ = AllowSetForegroundWindow(win::pid_of(other));
        PostMessageW(Some(other), crate::WM_SHOW_BAR, WPARAM(0), LPARAM(0)).is_ok()
    }
}

/// True if the program did not end because somebody wanted it to. The Task
/// Manager ends programs with 1, and Windows with the other number when the user
/// signs out.
fn crashed(code: Option<i32>) -> bool {
    !matches!(code, Some(0 | 1 | 0x4001_0004)) && unsafe { GetSystemMetrics(SM_SHUTTINGDOWN) } == 0
}

pub fn watch() -> anyhow::Result<()> {
    if show_other() {
        return Ok(());
    }
    let me = std::env::current_exe()?;
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut crashes = VecDeque::new();
    loop {
        let mut c = std::process::Command::new(&me);
        c.arg(GUARDED).args(&args);
        if !crashes.is_empty() {
            c.arg(BACK);
        }
        let end = c.status()?;
        args.retain(|a| a != QUIET);
        if end.code() == Some(AGAIN) {
            crashes.clear();
            continue;
        }
        if !crashed(end.code()) {
            return Ok(());
        }
        store::note_error(&format!("Autumn ended unexpectedly ({end})"));
        crashes.push_back(Instant::now());
        crashes.retain(|t| t.elapsed() < TIME);
        if crashes.len() >= CRASHES {
            anyhow::bail!("Autumn crashed {CRASHES} times in a row, so it was not started again. What happened is in errors.txt in the folder .wingman in your user folder.");
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}

static COMES_BACK: AtomicBool = AtomicBool::new(false);

/// After the end, there is another start.
pub fn come_back() {
    COMES_BACK.store(true, Ordering::Relaxed);
}

/// End at once, because the user wants it. While everything is being taken
/// apart, something may still break, and that must not start it again.
pub fn leave() -> ! {
    chatgpt::settle();
    let code = if COMES_BACK.load(Ordering::Relaxed) { AGAIN } else { 0 };
    let _ = unsafe { TerminateProcess(GetCurrentProcess(), code as u32) };
    std::process::exit(code)
}

/// Listen and answer without delay, even if other programs keep the PC busy.
/// What Autumn starts does not inherit this.
pub fn hurry() {
    let quick = PROCESS_POWER_THROTTLING_STATE { Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION, ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED, StateMask: 0 };
    unsafe {
        let _ = SetPriorityClass(GetCurrentProcess(), ABOVE_NORMAL_PRIORITY_CLASS);
        let _ = SetProcessInformation(GetCurrentProcess(), ProcessPowerThrottling, (&raw const quick).cast(), size_of_val(&quick) as u32);
    }
}

/// An error in the program ends all of it, so that it can be started again. A
/// part that no longer works would be worse.
pub fn note_crashes() {
    std::panic::set_hook(Box::new(|info| {
        store::note_error(&info.to_string());
        let _ = unsafe { TerminateProcess(GetCurrentProcess(), 101) };
    }));
}

/// The list of programs that Windows starts for this user. They can also be
/// switched off in the Task Manager.
const AUTOSTART: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const NAME: PCWSTR = w!("Autumn");

/// The copy from the Microsoft Store has a private registry that Windows does not
/// look into. Its package names a task instead (tools/msix.py), which can also be
/// switched off in the Task Manager.
fn task() -> Option<windows::core::Result<StartupTask>> {
    Package::Current().is_ok().then(|| StartupTask::GetAsync(&HSTRING::from("AutumnStartup"))?.join())
}

/// Whether Windows starts this Autumn, and not one that lies in another folder.
pub fn starts_with_windows() -> bool {
    if let Some(task) = task() {
        return task.and_then(|t| t.State()).is_ok_and(|s| matches!(s, State::Enabled | State::EnabledByPolicy));
    }
    let mut line = [0u16; 1024];
    let mut size = size_of_val(&line) as u32;
    let there = unsafe { RegGetValueW(HKEY_CURRENT_USER, AUTOSTART, NAME, RRF_RT_REG_SZ, None, Some(line.as_mut_ptr().cast()), Some(&mut size)) }.is_ok();
    let line = String::from_utf16_lossy(&line[..size as usize / 2]).to_lowercase();
    there && std::env::current_exe().is_ok_and(|me| line.contains(&format!("\"{}\"", me.display()).to_lowercase()))
}

pub fn start_with_windows(yes: bool) -> anyhow::Result<()> {
    if let Some(task) = task() {
        let task = task?;
        if !yes {
            return Ok(task.Disable()?);
        }
        // What the user has switched off there, only the user can switch on again.
        let state = task.RequestEnableAsync()?.join()?;
        anyhow::ensure!(matches!(state, State::Enabled | State::EnabledByPolicy), "it is switched off in the Windows Settings, under Apps, Startup");
        return Ok(());
    }
    unsafe {
        if yes {
            let me = HSTRING::from(format!("\"{}\" {QUIET}", std::env::current_exe()?.display()));
            let bytes = (me.len() + 1) * 2; // with the end mark
            RegSetKeyValueW(HKEY_CURRENT_USER, AUTOSTART, NAME, REG_SZ.0, Some(me.as_ptr().cast()), bytes as u32).ok()?;
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, AUTOSTART, NAME).ok()?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_crash_starts_it_again() {
        assert!(!crashed(Some(0)) && !crashed(Some(1)));
        // The speech engine, a panic, a forbidden access and an abort.
        for code in [-1, 101, 0xC000_0005u32 as i32, 0xC000_0409u32 as i32] {
            assert!(crashed(Some(code)), "{code}");
        }
    }
}
