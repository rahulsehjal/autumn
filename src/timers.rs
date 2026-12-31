//! Timers, alarms and reminders. They are kept on the disk, so that they
//! outlive a restart.
use crate::pc;
use crate::store::{read, set_aside, write};
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use windows::Win32::Foundation::SYSTEMTIME;

const FILE: &str = "timers.json";
const DAY: u64 = 24 * 3600;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Timer {
    /// What Claude calls it. The numbers of timers that have ended are used again.
    pub number: u64,
    /// In seconds since 1970.
    pub due: u64,
    /// What it is for, if the user has said so.
    pub text: String,
    /// How many seconds it runs, unless it was set for a time of day.
    pub length: Option<u64>,
}

/// Only one thread at a time may change the file.
static BUSY: Mutex<()> = Mutex::new(());

fn lock() -> MutexGuard<'static, ()> {
    BUSY.lock().unwrap_or_else(|e| e.into_inner())
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn load() -> Result<Vec<Timer>> {
    let text = read(FILE)?;
    if text.trim().is_empty() {
        return Ok(Vec::new());
    }
    Ok(numbered(serde_json::from_str(&text).unwrap_or_else(|e| {
        set_aside(FILE, &e.to_string());
        Vec::new()
    })))
}

/// Files of an older version have no numbers.
fn numbered(mut all: Vec<Timer>) -> Vec<Timer> {
    for i in 0..all.len() {
        let n = all[i].number;
        if n == 0 || all[..i].iter().any(|t| t.number == n) {
            all[i].number = free(&all);
        }
    }
    all
}

fn free(all: &[Timer]) -> u64 {
    (1..).find(|n| all.iter().all(|t| t.number != *n)).unwrap_or_default()
}

fn save(all: &[Timer]) -> Result<()> {
    write(FILE, &serde_json::to_string_pretty(all)?)
}

/// "19:30", "7:30 pm" or "2026-12-28 09:00": the date, if there is one, and the
/// time.
fn read_time(at: &str) -> Option<(Option<[u16; 3]>, u16, u16)> {
    let at = at.trim().to_lowercase().replace('t', " ");
    let (date, time) = at.split_once(' ').filter(|(d, _)| d.contains('-')).map_or((None, at.as_str()), |(d, t)| (Some(d), t));
    let date = match date {
        Some(d) => Some(d.split('-').map(|n| n.parse().ok()).collect::<Option<Vec<u16>>>()?.try_into().ok()?),
        None => None,
    };
    let (time, half) = match (time.strip_suffix("am"), time.strip_suffix("pm")) {
        (Some(t), _) => (t, Some(0)),
        (_, Some(t)) => (t, Some(12)),
        _ => (time, None),
    };
    let mut parts = time.trim().split(':').map(|n| n.parse::<u16>().ok());
    let (h, m) = (parts.next()??, parts.next()??);
    let h = match half {
        Some(half) if (1..=12).contains(&h) => h % 12 + half,
        Some(_) => return None,
        None => h,
    };
    (h < 24 && m < 60).then_some((date, h, m))
}

/// The next time that a clock here shows this.
fn next_time(at: &str, now: u64) -> Option<u64> {
    let (date, hour, minute) = read_time(at)?;
    let on = |[y, m, d]: [u16; 3]| pc::seconds(&SYSTEMTIME { wYear: y, wMonth: m, wDay: d, wHour: hour, wMinute: minute, ..Default::default() });
    let day = |t: SYSTEMTIME| [t.wYear, t.wMonth, t.wDay];
    match date {
        Some(d) => on(d).filter(|t| *t > now),
        // A day can have 25 hours.
        None => (0..3).filter_map(|days| on(day(pc::local(now + days * DAY)))).find(|t| *t > now),
    }
}

/// "10 minutes", "an hour and 5 minutes"
fn span(seconds: u64) -> String {
    let (h, m, s) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    let parts: Vec<String> = [(h, "hour"), (m, "minute"), (if h > 0 { 0 } else { s }, "second")]
        .iter()
        .filter(|(n, _)| *n > 0)
        .map(|(n, what)| if *n == 1 { format!("1 {what}") } else { format!("{n} {what}s") })
        .collect();
    parts.join(" and ")
}

/// "ten-minute timer"
fn kind(length: u64) -> String {
    let one = |n: u64, unit: &str| format!("{}-{unit} timer", if n < 100 { pc::number(n as u32) } else { n.to_string() });
    match length {
        s if s % 3600 == 0 => one(s / 3600, "hour"),
        s if s % 60 == 0 && s < 3600 => one(s / 60, "minute"),
        s if s < 60 => one(s, "second"),
        s => format!("timer for {}", span(s)),
    }
}

/// "Ten minutes" and "timer" say nothing about what a timer is for.
fn purpose(text: &str) -> &str {
    const EMPTY: &[&str] = &[
        "a", "an", "the", "my", "for", "in", "of", "and", "at", "is", "it's", "up", "over", "done", "time", "time's", "timer", "alarm", "reminder", "countdown", "half", "one", "two", "three", "four",
        "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve", "fifteen", "twenty", "thirty", "forty", "forty-five", "fifty", "sixty", "ninety", "second", "seconds", "sec", "minute",
        "minutes", "min", "hour", "hours", "am", "pm",
    ];
    let empty = |w: &str| {
        let w = w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
        w.is_empty() || EMPTY.contains(&w.as_str()) || w.starts_with(|c: char| c.is_ascii_digit()) || w.split('-').all(|p| EMPTY.contains(&p))
    };
    if text.split_whitespace().all(empty) { "" } else { text.trim().trim_end_matches('.') }
}

/// Returns what was set, in words.
pub fn set(seconds: Option<u64>, at: Option<&str>, text: &str) -> Result<String> {
    let (text, now) = (purpose(text), now());
    let due = match (seconds, at) {
        (Some(s), _) => now.saturating_add(s),
        (None, Some(at)) => next_time(at, now).with_context(|| format!("\"{at}\" is not a time to come; write it like 19:30 or 2026-12-31 19:30"))?,
        _ => bail!("a timer needs \"seconds\" or \"at\""),
    };
    if due <= now || due > now + 366 * DAY {
        bail!("a timer can run for a second up to a year");
    }
    let _lock = lock();
    let mut all = load()?;
    if all.len() >= 50 {
        bail!("there are 50 timers already");
    }
    all.push(Timer { number: free(&all), due, text: text.chars().take(200).collect(), length: seconds });
    save(&all)?;
    let when = seconds.map_or_else(|| pc::when(due, now), |s| format!("in {}", span(s)));
    Ok(match (text, seconds) {
        ("", Some(s)) => format!("Timer: {}.", span(s)),
        ("", None) => format!("Alarm: {when}."),
        (text, _) => format!("Reminder {when}: {text}."),
    })
}

/// Which timers are meant by a number, by "all", or by what they are for.
fn meant(all: &[Timer], which: &Value, text: &str) -> Result<Vec<u64>> {
    let text = text.trim().to_lowercase();
    let those = |f: &dyn Fn(&Timer) -> bool| all.iter().filter(|t| f(t)).map(|t| t.number).collect::<Vec<_>>();
    let found = match which {
        Value::Number(n) => those(&|t| n.as_u64() == Some(t.number)),
        Value::String(s) if s == "all" => return Ok(those(&|_| true)),
        Value::String(s) if s.trim().parse::<u64>().is_ok() => those(&|t| s.trim() == t.number.to_string()),
        _ if text.is_empty() => those(&|_| all.len() == 1),
        _ => Some(those(&|t| t.text.to_lowercase() == text)).filter(|f| !f.is_empty()).unwrap_or_else(|| those(&|t| t.text.to_lowercase().contains(&text))),
    };
    match found.len() {
        1 => Ok(found),
        _ => bail!("give the number of the timer to end, as it stands in TIMERS, or \"all\""),
    }
}

/// End a timer, or all of them. Returns what has been done, in words.
pub fn cancel(which: &Value, text: &str) -> Result<String> {
    let _lock = lock();
    let mut all = load()?;
    let ended = meant(&all, which, text)?;
    all.retain(|t| !ended.contains(&t.number));
    save(&all)?;
    Ok(match ended.len() {
        0 => "There was no timer.".into(),
        1 => "The timer is off.".into(),
        n => format!("{n} timers are off."),
    })
}

/// The time of day now, as it is written.
pub fn clock() -> String {
    let t = pc::local(now());
    let (hour, half) = (t.wHour % 12, if t.wHour < 12 { "am" } else { "pm" });
    format!("{}:{:02} {half}", if hour == 0 { 12 } else { hour }, t.wMinute)
}

/// Take out the timers that have run out.
pub fn due() -> Vec<Timer> {
    let _lock = lock();
    let now = now();
    let (over, left): (Vec<_>, Vec<_>) = load().unwrap_or_default().into_iter().partition(|t| t.due <= now);
    if !over.is_empty() && save(&left).is_err() {
        return Vec::new(); // or they would ring for ever
    }
    over
}

/// How long until the next one.
pub fn next() -> Option<Duration> {
    let _lock = lock();
    load().ok()?.iter().map(|t| Duration::from_secs(t.due.saturating_sub(now()))).min()
}

/// For Claude, so that it can answer questions about them, and end one.
pub fn list() -> String {
    let _lock = lock();
    let now = now();
    let one = |t: &Timer| {
        let what = match t.length {
            _ if !t.text.is_empty() => crate::uia::quoted(&t.text),
            Some(s) => kind(s),
            None => "alarm".into(),
        };
        format!("{} = {what} {}, {} left", t.number, pc::when(t.due, now), span(t.due.saturating_sub(now).max(1)))
    };
    load().unwrap_or_default().iter().map(one).collect::<Vec<_>>().join("; ")
}

/// What to say when it has run out.
pub fn ring(t: &Timer) -> String {
    let now = now();
    let said = match t.length {
        _ if !t.text.is_empty() => format!("A reminder: {}.", t.text.trim_end_matches('.')),
        Some(s) => format!("Your {} is done.", kind(s)),
        None => {
            let here = pc::local(t.due);
            format!("It's {}. This is your alarm.", pc::clock(here.wHour.into(), here.wMinute.into()))
        }
    };
    // The PC was asleep, or Autumn was not running.
    let late = now.saturating_sub(t.due) > 120 && (t.length.is_some() || !t.text.is_empty());
    match late {
        true => format!("{said} It was due {}.", pc::when(t.due, now)),
        false if now.saturating_sub(t.due) > 120 => format!("You had an alarm {}, but I could not ring then.", pc::when(t.due, now)),
        false => said,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_times_of_day() {
        for (s, h, m) in [("19:30", 19, 30), ("07:00", 7, 0), ("7:05 pm", 19, 5), ("12:10 AM", 0, 10), ("12:10pm", 12, 10), ("9:15:00", 9, 15)] {
            assert_eq!(read_time(s), Some((None, h, m)), "{s}");
        }
        for s in ["2026-12-28 09:00", "2026-12-28T09:00", "2026-12-28T09:00:00"] {
            assert_eq!(read_time(s), Some((Some([2026, 12, 28]), 9, 0)), "{s}");
        }
        for s in ["25:00", "7", "7:60", "", "seven", "13:00 pm", "12-28 09:00", "0:30 am"] {
            assert_eq!(read_time(s), None, "{s}");
        }
    }

    #[test]
    fn waits_for_the_right_time() {
        let noon = pc::seconds(&SYSTEMTIME { wYear: 2027, wMonth: 1, wDay: 13, wHour: 12, ..Default::default() }).unwrap();
        assert_eq!((next_time("12:30", noon), next_time("11:00", noon), next_time("12:00", noon)), (Some(noon + 1800), Some(noon + 23 * 3600), Some(noon + DAY)));
        assert_eq!((next_time("2027-01-15 12:00", noon), next_time("2027-01-12 12:00", noon)), (Some(noon + 2 * DAY), None));
    }

    #[test]
    fn ends_only_the_timer_that_is_meant() {
        let timer = |number: u64, text: &str| Timer { number, text: text.into(), ..Default::default() };
        let all = [timer(1, "five minutes"), timer(2, "twenty five minutes"), timer(3, "call the teacher"), timer(4, "")];
        let end = |which: Value, text: &str| meant(&all, &which, text).ok();
        assert_eq!((end(true.into(), "Five minutes"), end(true.into(), "teacher"), end(4.into(), "")), (Some(vec![1]), Some(vec![3]), Some(vec![4])));
        assert_eq!((end(true.into(), "minutes"), end(true.into(), ""), end(9.into(), ""), end(true.into(), "tea bags")), (None, None, None, None));
        let old = numbered(vec![timer(0, "tea"), timer(2, "eggs"), timer(0, "call mum"), timer(2, "")]);
        assert_eq!(old.iter().map(|t| t.number).collect::<Vec<_>>(), [1, 2, 3, 4]);
        assert_eq!((end("2".into(), ""), end("7".into(), "")), (Some(vec![2]), None));
        assert_eq!((end("all".into(), "").map(|a| a.len()), meant(&all[..1], &true.into(), "").ok()), (Some(4), Some(vec![1])));
    }

    #[test]
    fn knows_what_a_timer_is_for() {
        for t in ["ten seconds", "10-minute timer", "Timer", "Your 5 minutes are up".replace("Your ", "").replace(" are", "").as_str(), "", "Time is up!", "twenty-five minutes", "15 min"] {
            assert_eq!(purpose(t), "", "{t}");
        }
        for t in ["tea", "Pizza timer", "Call mum at 5", "Take the ten books back"] {
            assert_eq!(purpose(t), t);
        }
    }

    #[test]
    fn speaks_of_time_that_is_left() {
        assert_eq!((span(600), span(61), span(3900)), ("10 minutes".into(), "1 minute and 1 second".into(), "1 hour and 5 minutes".into()));
        assert_eq!(span(3605), "1 hour");
        assert_eq!((kind(600), kind(3600), kind(45), kind(3900), kind(90)), ("ten-minute timer".into(), "one-hour timer".into(), "forty-five-second timer".into(), "timer for 1 hour and 5 minutes".into(), "timer for 1 minute and 30 seconds".into()));
        let just = |t: Timer| ring(&Timer { due: now(), ..t });
        assert_eq!(just(Timer { text: "take the pizza out".into(), ..Default::default() }), "A reminder: take the pizza out.");
        assert_eq!(just(Timer { length: Some(600), ..Default::default() }), "Your ten-minute timer is done.");
        assert!(just(Timer::default()).ends_with(". This is your alarm."));
        // The PC was asleep.
        assert!(ring(&Timer { due: now() - 7200, text: "call mum".into(), ..Default::default() }).starts_with("A reminder: call mum. It was due "));
    }
}
