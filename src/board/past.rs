//! The history as people read it: what was asked for, and what came of it.

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Entry {
    /// "2026-12-29" and "18:16".
    pub day: String,
    pub time: String,
    /// The words of the user. Empty if a timer rang by itself.
    pub asked: String,
    /// What she said in the end, or why it did not work.
    pub answer: String,
    pub failed: bool,
    /// Everything between.
    pub steps: Vec<String>,
}

/// "2026-12-29 18:16:02  > open Paint" is the day, the time and the rest.
fn stamped(line: &str) -> Option<(&str, &str, &str)> {
    let (day, time, rest) = (line.get(..10)?, line.get(11..19)?, line.get(21..)?);
    let digits = |s: &str, sign: char| s.chars().all(|c| c.is_ascii_digit() || c == sign);
    (digits(day, '-') && digits(time, ':') && line.get(19..21) == Some("  ")).then_some((day, &time[..5], rest))
}

/// Without the time that it took, as in "Done.  [1.2 s]".
fn bare(text: &str) -> &str {
    match text.rsplit_once("  [") {
        Some((before, time)) if time.ends_with("s]") => before.trim_end(),
        _ => text.trim_end(),
    }
}

/// All there is in the file, the newest first.
pub fn read(text: &str) -> Vec<Entry> {
    let mut all = Vec::new();
    go_on(&mut all, text);
    all.reverse();
    all
}

/// This has been written down since then.
pub fn add(all: &mut Vec<Entry>, text: &str) {
    let mut new = if all.is_empty() { Vec::new() } else { vec![all.remove(0)] };
    go_on(&mut new, text);
    new.into_iter().for_each(|e| all.insert(0, e));
}

/// Here, the newest is the last.
fn go_on(all: &mut Vec<Entry>, text: &str) {
    for line in text.lines() {
        let Some((day, time, rest)) = stamped(line) else {
            // The text above goes on.
            let more = line.trim();
            if let (Some(e), false) = (all.last_mut(), more.is_empty()) {
                let to = e.steps.last_mut().filter(|_| e.answer.is_empty()).unwrap_or(if e.answer.is_empty() { &mut e.asked } else { &mut e.answer });
                to.push('\n');
                to.push_str(bare(more));
            }
            continue;
        };
        let new = |asked: &str, answer: &str| Entry { day: day.into(), time: time.into(), asked: asked.trim().into(), answer: answer.trim().into(), ..Entry::default() };
        if let Some(asked) = rest.strip_prefix("> ") {
            all.push(new(asked, ""));
            continue;
        }
        if let Some(rang) = rest.strip_prefix("  * ") {
            all.push(new("", rang));
            continue;
        }
        if all.is_empty() {
            all.push(new("", "")); // its beginning has been cut off
        }
        let e = all.last_mut().expect("there is one now");
        match (rest.get(..4).unwrap_or_default(), rest.get(4..).unwrap_or_default()) {
            ("  = ", said) => {
                let said = bare(said).replace(" | ", "\n");
                e.answer = [e.answer.as_str(), said.as_str()].join("\n").trim().to_string();
                e.failed = false;
            }
            ("  ! ", why) if rest.ends_with(" s]") => (e.answer, e.failed) = (bare(why).to_string(), true),
            ("  ! ", why) => e.steps.push(format!("Not possible: {}", bare(why))),
            ("  ? ", asked) => e.steps.push(format!("Question: {asked}")),
            ("  > ", said) => e.steps.push(format!("You: {said}")),
            ("  - ", did) => {
                let did = bare(did);
                e.steps.push(did.chars().take(1).flat_map(char::to_uppercase).chain(did.chars().skip(1)).collect());
            }
            _ => e.steps.push(bare(rest).trim().to_string()),
        }
    }
}

/// A number for every day, so that one can count them.
fn count(day: &str) -> Option<i64> {
    let mut parts = day.split('-').map(|p| p.parse::<i64>().ok());
    let (y, m, d) = (parts.next()??, parts.next()??, parts.next()??);
    let (y, m) = if m > 2 { (y, m - 3) } else { (y - 1, m + 9) };
    Some(365 * y + y / 4 - y / 100 + y / 400 + (153 * m + 2) / 5 + d)
}

/// What people call this day.
pub fn title(day: &str, today: &str) -> String {
    const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    const DAYS: [&str; 7] = ["Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday", "Monday"];
    let (Some(then), now) = (count(day), count(today).unwrap_or(0)) else { return "Earlier".into() };
    let month = day.get(5..7).and_then(|m| m.parse::<usize>().ok()).and_then(|m| MONTHS.get(m.wrapping_sub(1))).unwrap_or(&"");
    let date = format!("{} {month}", day.get(8..).unwrap_or_default().trim_start_matches('0'));
    match now - then {
        0 => "Today".into(),
        1 => "Yesterday".into(),
        2..=6 => format!("{}, {date}", DAYS[then.rem_euclid(7) as usize]),
        _ if day.get(..4) == today.get(..4) => date,
        _ => format!("{date} {}", day.get(..4).unwrap_or_default()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_was_written_down() {
        let text = "2026-12-28 09:00:01    - a step whose beginning is gone  [35 ms]\n\
            2026-12-28 18:16:02  > open Paint\n2026-12-28 18:16:03    - opening Paint\n2026-12-28 18:16:03    ! no control e93\n2026-12-28 18:16:04    ? Which one?\n\
            2026-12-28 18:16:05    > the first\n2026-12-28 18:16:06    Here is\n                     more.\n2026-12-28 18:16:09    = Done. | It is open.  [6.8 s]\n\
            2026-12-29 07:30:00    * Your tea is ready.\n2026-12-29 07:31:00  > write\n                     two lines\n2026-12-29 07:31:05    ! Stopped.  [4.9 s]\n";
        let all = read(text);
        assert_eq!(all.iter().map(|e| (e.time.as_str(), e.asked.as_str(), e.answer.as_str(), e.failed)).collect::<Vec<_>>(), [
            ("07:31", "write\ntwo lines", "Stopped.", true), ("07:30", "", "Your tea is ready.", false),
            ("18:16", "open Paint", "Done.\nIt is open.", false), ("09:00", "", "", false),
        ]);
        assert_eq!(all[2].steps, ["Opening Paint", "Not possible: no control e93", "Question: Which one?", "You: the first", "Here is\nmore."]);
        assert_eq!(all[3].steps, ["A step whose beginning is gone"]);
        // It is the same if one line comes after the other.
        let mut one_by_one = Vec::new();
        text.split_inclusive('\n').for_each(|l| add(&mut one_by_one, l));
        assert_eq!(one_by_one, all);
        assert!(read("").is_empty() && read("\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9} no time\n").is_empty());
    }

    #[test]
    fn days_have_names() {
        for (day, name) in [
            ("2026-12-29", "Today"), ("2026-12-28", "Yesterday"), ("2026-12-27", "Sunday, 27 December"), ("2026-12-23", "Wednesday, 23 December"), ("2026-12-22", "22 December"),
            ("2026-03-01", "1 March"), ("2025-12-29", "29 December 2025"), ("nonsense", "Earlier"),
        ] {
            assert_eq!(title(day, "2026-12-29"), name, "{day}");
        }
        assert_eq!((title("2028-02-29", "2028-03-01"), title("2026-12-31", "2027-01-01")), ("Yesterday".into(), "Yesterday".into()));
    }
}
