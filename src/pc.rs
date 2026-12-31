//! What there is to know about this PC without asking anybody, and its sound.
use anyhow::{Context, Result, bail};
use std::os::windows::process::CommandExt;
use windows::Media::Control::GlobalSystemMediaTransportControlsSessionPlaybackStatus as Playback;
use windows::Media::Control::{GlobalSystemMediaTransportControlsSession, GlobalSystemMediaTransportControlsSessionManager};
use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToFileTime, SystemTimeToTzSpecificLocalTime, TzSpecificLocalTimeToSystemTime};

const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
pub const MONTHS: [&str; 12] = [
    "January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December",
];

/// Numbers below a hundred as they are spoken.
pub fn number(n: u32) -> String {
    const SMALL: [&str; 20] = [
        "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve", "thirteen", "fourteen", "fifteen",
        "sixteen", "seventeen", "eighteen", "nineteen",
    ];
    const TENS: [&str; 10] = ["", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];
    match n {
        0..20 => SMALL[n as usize].into(),
        100 => "a hundred".into(),
        _ if n % 10 == 0 => TENS[(n / 10 % 10) as usize].into(),
        _ => format!("{}-{}", TENS[(n / 10 % 10) as usize], SMALL[(n % 10) as usize]),
    }
}

/// The other way round: "thirty", "thirty five" or "35".
pub fn as_number(words: &str) -> Option<u32> {
    let plain = words.trim().trim_end_matches('%').replace('-', " ");
    if let Ok(n) = plain.trim().parse() {
        return Some(n);
    }
    let same = |n: &u32| number(*n).replace('-', " ") == plain.trim();
    (0..100).find(same).or_else(|| matches!(plain.trim(), "a hundred" | "one hundred" | "hundred").then_some(100))
}

/// A time of day as it is spoken: "seven oh five in the evening".
pub fn clock(hour: u32, minute: u32) -> String {
    let part = match hour {
        0..12 => "in the morning",
        12..17 => "in the afternoon",
        17..21 => "in the evening",
        _ => "at night",
    };
    let h = number(if hour % 12 == 0 { 12 } else { hour % 12 });
    match minute {
        0 if hour == 0 => "midnight".into(),
        0 if hour == 12 => "noon".into(),
        0 => format!("{h} o'clock {part}"),
        1..10 => format!("{h} oh {} {part}", number(minute)),
        _ => format!("{h} {} {part}", number(minute)),
    }
}

pub fn time() -> String {
    let t = unsafe { GetLocalTime() };
    clock(t.wHour.into(), t.wMinute.into())
}

/// "Sunday, the 27th of December"
pub fn date() -> String {
    day(&unsafe { GetLocalTime() })
}

/// The date and the time here, so many seconds after the beginning of 1970.
pub fn local(seconds: u64) -> SYSTEMTIME {
    let ticks = seconds * TICKS + EPOCH;
    let ticks = FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 };
    let (mut utc, mut here) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    unsafe {
        let _ = FileTimeToSystemTime(&ticks, &mut utc);
        let _ = SystemTimeToTzSpecificLocalTime(None, &utc, &mut here);
    }
    here
}

/// Windows counts tenths of a microsecond since 1601.
const TICKS: u64 = 10_000_000;
const EPOCH: u64 = 116_444_736_000_000_000;

/// The other way round. None if there is no such date.
pub fn seconds(here: &SYSTEMTIME) -> Option<u64> {
    let (mut utc, mut ticks) = (SYSTEMTIME::default(), FILETIME::default());
    unsafe {
        TzSpecificLocalTimeToSystemTime(None, here, &mut utc).ok()?;
        SystemTimeToFileTime(&utc, &mut ticks).ok()?;
    }
    (u64::from(ticks.dwHighDateTime) << 32 | u64::from(ticks.dwLowDateTime)).checked_sub(EPOCH).map(|t| t / TICKS)
}

/// "at noon", "tomorrow at noon" or "on Friday, the 1st of January, at noon".
pub fn when(then: u64, now: u64) -> String {
    let (t, date) = (local(then), |t: SYSTEMTIME| (t.wYear, t.wMonth, t.wDay));
    let clock = clock(t.wHour.into(), t.wMinute.into());
    match date(t) {
        d if d == date(local(now)) => format!("at {clock}"),
        d if d == date(local(now + 24 * 3600)) => format!("tomorrow at {clock}"),
        _ => format!("on {}, at {clock}", day(&t)),
    }
}

fn day(t: &SYSTEMTIME) -> String {
    let ending = match (t.wDay % 10, t.wDay / 10) {
        (_, 1) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{}, the {}{ending} of {}", DAYS[usize::from(t.wDayOfWeek) % 7], t.wDay, MONTHS[usize::from(t.wMonth.max(1) - 1) % 12])
}

/// "Good morning", as it fits the time of day.
pub fn greeting() -> &'static str {
    match unsafe { GetLocalTime() }.wHour {
        4..12 => "Good morning",
        12..18 => "Good afternoon",
        _ => "Good evening",
    }
}

/// How full the battery is in percent, and whether it is being charged. None
/// if there is none.
pub fn battery() -> Option<(u8, bool)> {
    let mut s = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut s) }.ok()?;
    let there = s.BatteryFlag & 128 == 0 && s.BatteryLifePercent <= 100;
    there.then_some((s.BatteryLifePercent, s.ACLineStatus == 1))
}

/// The volume control of the device that is used for playing.
fn loudness() -> Result<IAudioEndpointVolume> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        Ok(all.GetDefaultAudioEndpoint(eRender, eConsole)?.Activate(CLSCTX_ALL, None)?)
    }
}

pub fn set_volume(percent: u8) -> Result<()> {
    let v = loudness()?;
    unsafe { v.SetMasterVolumeLevelScalar(f32::from(percent.min(100)) / 100.0, std::ptr::null()) }?;
    if percent > 0 { set_mute(false) } else { Ok(()) }
}

/// Louder, or quieter if it is negative, by so many percent of the whole range.
pub fn change_volume(by: i32) -> Result<()> {
    let now = unsafe { loudness()?.GetMasterVolumeLevelScalar() }?;
    set_volume(((now * 100.0).round() as i32 + by).clamp(0, 100) as u8)
}

pub fn set_mute(on: bool) -> Result<()> {
    Ok(unsafe { loudness()?.SetMute(on, std::ptr::null()) }?)
}

/// Let the music or the film go on, or pause it. False if no program that could
/// do so has told Windows about itself.
pub fn play(on: bool) -> Result<bool> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let all = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()?.join()?;
    let list = all.GetSessions()?;
    let players: Vec<GlobalSystemMediaTransportControlsSession> = (0..list.Size()?).filter_map(|i| list.GetAt(i).ok()).collect();
    let plays = |p: &&GlobalSystemMediaTransportControlsSession| p.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()).is_ok_and(|s| s == Playback::Playing);
    if players.is_empty() || players.iter().any(|p| plays(&p)) == on {
        return Ok(!players.is_empty()); // there is nothing to do
    }
    let done = if on {
        // The one that was used last.
        all.GetCurrentSession().or_else(|_| list.GetAt(0))?.TryPlayAsync()?.join()?
    } else {
        players.iter().filter(plays).map(|p| p.TryPauseAsync().and_then(|t| t.join())).fold(true, |all, one| all && one.unwrap_or(false))
    };
    if !done {
        bail!("the program that plays did not react");
    }
    Ok(true)
}

/// What can be done with the PC itself.
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Power { Lock, Sleep, SignOut, Restart, ShutDown }

impl Power {
    pub fn words(self) -> &'static str {
        match self {
            Self::Lock => "lock the PC",
            Self::Sleep => "put the PC to sleep",
            Self::SignOut => "sign out",
            Self::Restart => "restart the PC",
            Self::ShutDown => "shut down the PC",
        }
    }

    pub fn run(self) -> Result<()> {
        // Without "/f", and with no waiting time, programs still get to ask
        // about what has not been saved.
        let shutdown = |how: &[&str]| -> Result<()> {
            let windows = std::env::var_os("SystemRoot").context("Windows has no folder")?;
            let done = std::process::Command::new(std::path::Path::new(&windows).join("System32").join("shutdown.exe")).args(how).creation_flags(0x0800_0000 /* no window */).status()?;
            if !done.success() {
                bail!("Windows did not agree");
            }
            Ok(())
        };
        match self {
            Self::Lock => Ok(unsafe { windows::Win32::System::Shutdown::LockWorkStation() }?),
            Self::Sleep => match unsafe { windows::Win32::System::Power::SetSuspendState(0, 0, 0) } {
                0 => bail!("Windows did not agree"),
                _ => Ok(()),
            },
            Self::SignOut => shutdown(&["/l"]),
            Self::Restart => shutdown(&["/r", "/t", "0"]),
            Self::ShutDown => shutdown(&["/s", "/t", "0"]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speaks_of_time_as_people_do() {
        assert_eq!(clock(19, 5), "seven oh five in the evening");
        assert_eq!(clock(8, 46), "eight forty-six in the morning");
        assert_eq!(clock(12, 30), "twelve thirty in the afternoon");
        assert_eq!((clock(0, 0), clock(12, 0), clock(15, 0)), ("midnight".into(), "noon".into(), "three o'clock in the afternoon".into()));
    }

    #[test]
    fn dates_go_both_ways() {
        // Noon on days in winter and in summer, which no time zone skips.
        for (y, m, d) in [(2026, 12, 28), (2027, 1, 1), (2027, 7, 14)] {
            let t = SYSTEMTIME { wYear: y, wMonth: m, wDay: d, wHour: 12, ..Default::default() };
            let s = seconds(&t).unwrap();
            let back = local(s);
            assert_eq!((back.wYear, back.wMonth, back.wDay, back.wHour, back.wMinute), (y, m, d, 12, 0));
            assert_eq!((when(s, s - 60), when(s, s - 24 * 3600)), ("at noon".into(), "tomorrow at noon".into()));
        }
        let new_year = seconds(&SYSTEMTIME { wYear: 2027, wMonth: 1, wDay: 1, wHour: 9, ..Default::default() }).unwrap();
        assert_eq!(when(new_year, new_year - 5 * 24 * 3600), "on Friday, the 1st of January, at nine o'clock in the morning");
        assert_eq!(seconds(&SYSTEMTIME { wYear: 2027, wMonth: 2, wDay: 30, ..Default::default() }), None);
    }

    #[test]
    fn numbers_go_both_ways() {
        assert_eq!((number(7), number(40), number(99), number(100)), ("seven".into(), "forty".into(), "ninety-nine".into(), "a hundred".into()));
        for (s, n) in [("30", 30), ("30%", 30), ("thirty", 30), ("thirty five", 35), ("thirty-five", 35), ("a hundred", 100), ("zero", 0)] {
            assert_eq!(as_number(s), Some(n), "{s}");
        }
        assert_eq!((as_number("loud"), as_number("")), (None, None));
    }
}
