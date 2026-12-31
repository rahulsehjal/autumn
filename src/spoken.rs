//! Turns written text into words that can be read aloud: "20 °C" becomes
//! "20 degrees", and "www.example.com" becomes "example dot com".
use crate::pc::{self, MONTHS};

/// What stands behind a number: as it is written, for one, and for several.
const UNITS: &[(&str, &str, &str)] = &[
    ("km/h", "kilometer per hour", "kilometers per hour"), ("mph", "mile per hour", "miles per hour"), ("km", "kilometer", "kilometers"),
    ("m", "meter", "meters"), ("cm", "centimeter", "centimeters"), ("mm", "millimeter", "millimeters"), ("ft", "foot", "feet"),
    ("kg", "kilogram", "kilograms"), ("g", "gram", "grams"), ("lb", "pound", "pounds"), ("lbs", "pound", "pounds"), ("oz", "ounce", "ounces"),
    ("KB", "kilobyte", "kilobytes"), ("kB", "kilobyte", "kilobytes"), ("MB", "megabyte", "megabytes"), ("GB", "gigabyte", "gigabytes"), ("TB", "terabyte", "terabytes"),
    ("ms", "millisecond", "milliseconds"), ("sec", "second", "seconds"), ("min", "minute", "minutes"), ("h", "hour", "hours"), ("hrs", "hour", "hours"),
    ("MHz", "megahertz", "megahertz"), ("GHz", "gigahertz", "gigahertz"), ("Mbps", "megabit per second", "megabits per second"),
    ("kWh", "kilowatt hour", "kilowatt hours"), ("W", "watt", "watts"), ("°", "degree", "degrees"), ("°C", "degree", "degrees"),
    ("°F", "degree Fahrenheit", "degrees Fahrenheit"), ("am", "AM", "AM"), ("pm", "PM", "PM"), ("a.m", "AM", "AM"), ("p.m", "PM", "PM"),
];
const SHORT: &[(&str, &str)] = &[
    ("e.g", "for example"), ("i.e", "that is"), ("etc", "et cetera"), ("approx", "about"), ("a.m", "AM"), ("p.m", "PM"), ("=", "equals"), ("w/", "with"), ("w/o", "without"),
];

pub fn spoken(text: &str) -> String {
    let mut out = String::new();
    for line in without_links(text).lines() {
        let line = line.trim_start_matches(|c: char| c.is_whitespace() || matches!(c, '#' | '*' | '-' | '\u{2022}' | '>'));
        let words: Vec<&str> = line.split_whitespace().collect();
        let mut i = 0;
        while i < words.len() {
            // What closes a sentence stays, and brackets become short pauses.
            let end = words[i].trim_end_matches(|c: char| "\"'\u{201C}\u{201D}\u{2019}*`)]}".contains(c));
            let mark = end.chars().next_back().filter(|c| ".,!?;:\u{2026}".contains(*c));
            let mark = mark.filter(|_| words[i].len() < 2 || words[i].contains(char::is_alphanumeric)); // no ":)"
            let core = words[i].trim_matches(|c: char| !c.is_alphanumeric() && !"$\u{20AC}\u{A3}%\u{B0}+=&@/".contains(c)).trim_end_matches(['/', '\'']);
            let next = words.get(i + 1).map_or("", |w| w.trim_end_matches(|c: char| ".,!?;:)".contains(c)));
            let (said, used) = word(core, next, i.checked_sub(1).map_or("", |j| words[j]));
            if words[i].starts_with('(') || (core.is_empty() && mark.is_none()) {
                pause(&mut out);
            }
            if !said.is_empty() {
                if !out.is_empty() {
                    out.push(' ');
                }
                out += &said;
            }
            // A word that was used up as well may be the end of the sentence.
            let last = if used { words[i + 1].chars().next_back().filter(|c| ".,!?;:".contains(*c)) } else { mark };
            // The dot of "e.g." or "Dec." ends no sentence.
            let after = words.get(i + 1 + usize::from(used)).and_then(|w| w.chars().next());
            let short = after.is_some_and(|c| c.is_lowercase() || (c.is_ascii_digit() && said != core && !used));
            match last {
                Some('.') if short => {}
                Some('\u{2026}') => pause(&mut out),
                Some(m) if out.ends_with(char::is_alphanumeric) || out.ends_with(['%', '+']) => out.push(m),
                None if words[i].ends_with(')') => pause(&mut out),
                _ => {}
            }
            i += 1 + usize::from(used);
        }
        // Every line of a list is a sentence.
        if out.ends_with(',') {
            out.pop();
        }
        if out.ends_with(char::is_alphanumeric) {
            out.push('.');
        }
    }
    out
}

fn pause(out: &mut String) {
    if out.ends_with(char::is_alphanumeric) {
        out.push(',');
    }
}

/// "[the page](https://...)" is "the page".
/// The text without links and signs that nobody says, with one space between two
/// words. This is where every language begins.
pub fn plain(text: &str) -> String {
    let text = without_links(text);
    let line = |l: &str| l.trim_start_matches(|c: char| c.is_whitespace() || matches!(c, '#' | '*' | '-' | '\u{2022}' | '>')).replace(['*', '`', '_', '"', '\u{201C}', '\u{201D}', '\u{AB}', '\u{BB}'], " ").split_whitespace().collect::<Vec<_>>().join(" ");
    let lines: Vec<String> = text.lines().map(line).filter(|l| !l.is_empty()).collect();
    // Every line of a list is a sentence.
    let ended = |l: &String| if l.ends_with(['.', '!', '?', ':', ',', ';', '\u{964}', '\u{2026}']) { l.clone() } else { format!("{l}.") };
    match lines.split_last() {
        Some((last, before)) => before.iter().map(ended).chain([last.clone()]).collect::<Vec<_>>().join(" "),
        None => String::new(),
    }
}

/// The other languages call this before `plain`, which takes a "-" at the start of
/// a line for a list, and drops a "*". A minus before a number becomes "−",
/// and with `sums`, the signs of a calculation become "×", "÷" and "−".
pub fn signs(text: &str, sums: bool) -> String {
    let all: Vec<char> = text.chars().collect();
    let digit = |i: Option<usize>| i.and_then(|i| all.get(i)).is_some_and(|c| is_figure(*c));
    let sign = |(i, &c): (usize, &char)| {
        let before = i.checked_sub(1);
        match c {
            '-' | '\u{2013}' if before.is_none_or(|j| all[j].is_whitespace() || all[j] == '(') && (digit(Some(i + 1)) || (all.get(i + 1).is_some_and(|c| COINS.contains(c)) && digit(Some(i + 2)))) => '\u{2212}',
            '*' if sums && digit(before) && digit(Some(i + 1)) => '×',
            c => c,
        }
    };
    let text: String = all.iter().enumerate().map(sign).collect();
    if sums { text.split('\n').map(calculation).collect::<Vec<_>>().join("\n") } else { text }
}

/// The signs of money that are one character.
const COINS: [char; 5] = ['$', '\u{20AC}', '\u{A3}', '\u{20B9}', '\u{A5}'];

/// A digit of Europe, of Hindi or of Punjabi.
fn is_figure(c: char) -> bool {
    matches!(c, '0'..='9' | '\u{966}'..='\u{96F}' | '\u{A66}'..='\u{A6F}')
}

/// One line with the signs between its numbers.
fn calculation(line: &str) -> String {
    let line = line.split(' ').map(apart).collect::<Vec<_>>().join(" ");
    let words: Vec<&str> = line.split(' ').collect();
    let number = |i: usize| {
        let w = words.get(i).map_or("", |w| w.trim_start_matches(['(', '-', '\u{2212}', '+']).trim_end_matches([')', '!', '?', ';', ':', '\u{964}']).trim_matches(COINS).trim_end_matches('%'));
        w.starts_with(is_figure) && w.chars().all(|c| is_figure(c) || c == '.' || c == ',')
    };
    // "15 - 20" may be a span, but not with "= " behind it.
    let equals = |i: usize| (i + 1..words.len()).find(|j| !number(*j) && !matches!(words[*j], "+" | "-" | "\u{2013}" | "\u{2212}" | "*" | "/" | "×" | "÷" | "x")).is_some_and(|j| words[j].starts_with('='));
    let sign = |(i, &w): (usize, &&str)| {
        let between = i > 0 && number(i - 1) && !words[i - 1].ends_with(['.', ',', '!', '?', ';', ':', '\u{964}']) && number(i + 1);
        match w {
            "*" if between => "×",
            // "27 / 12 / 2026" is a day.
            "/" if between && (equals(i) || (words.get(i + 2) != Some(&"/") && (i < 2 || words[i - 2] != "/"))) => "÷",
            "-" | "\u{2013}" if between && equals(i) => "\u{2212}",
            _ => w,
        }
        .to_string()
    };
    words.iter().enumerate().map(sign).collect::<Vec<_>>().join(" ")
}

/// "7-3=4" is "7 − 3 = 4". Without a "=" it may be a span, a day or a part.
fn apart(w: &str) -> String {
    const SIGNS: [char; 9] = ['+', '-', '\u{2013}', '\u{2212}', '*', '/', '×', '÷', '='];
    let figures = w.chars().all(|c| is_figure(c) || SIGNS.contains(&c) || COINS.contains(&c) || ".,()%!?;:\u{964}".contains(c));
    if !figures || !w.split_once('=').is_some_and(|(a, _)| a.contains(is_figure)) {
        return w.to_string();
    }
    let mut out = String::new();
    for c in w.chars() {
        let said = match c { '-' | '\u{2013}' => '\u{2212}', '*' => '×', '/' => '÷', c => c };
        // The minus of "= -4" belongs to its number.
        if SIGNS.contains(&c) && (c == '=' || !(out.is_empty() || out.ends_with([' ', '(']))) {
            out += &format!(" {said} ");
        } else {
            out.push(said);
        }
    }
    out.split(' ').filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
}

/// "1,00,000" and "12,34,567", as they are written in India.
pub fn lakhs(groups: &[&str]) -> bool {
    let [first, middle @ .., last] = groups else { return false };
    !middle.is_empty() && (1..3).contains(&first.len()) && !first.starts_with('0') && middle.iter().all(|g| g.len() == 2) && last.len() == 3
}

fn without_links(text: &str) -> String {
    let (mut out, mut rest) = (String::new(), text);
    while let Some((before, after)) = rest.split_once("](") {
        match (before.rfind('['), after.find(')')) {
            (Some(from), Some(to)) => {
                out += &before[..from];
                out += &before[from + 1..];
                rest = &after[to + 1..];
            }
            _ => {
                out += before;
                rest = after;
            }
        }
    }
    out + rest
}

fn is_number(s: &str) -> bool {
    s.starts_with(|c: char| c.is_ascii_digit()) && s.ends_with(|c: char| c.is_ascii_digit()) && s.chars().all(|c| c.is_ascii_digit() || c == '.' || c == ',')
}

fn unit(number: &str, name: &str) -> Option<String> {
    let (_, one, many) = UNITS.iter().find(|u| u.0 == name)?;
    Some(format!("{number} {}", if number == "1" { one } else { many }))
}

/// "9:05", with what follows it, if that is "AM" or "PM".
fn time(word: &str, next: &str) -> Option<(String, bool)> {
    let digits = word.trim_end_matches(|c: char| c.is_alphabetic() || c == '.');
    let half = |s: &str| match s.to_lowercase().replace('.', "").as_str() {
        "am" => Some("AM"),
        "pm" => Some("PM"),
        _ => None,
    };
    let (h, m) = digits.split_once(':')?;
    let (hour, minute): (u32, u32) = (h.parse().ok()?, m.parse().ok()?);
    if m.len() != 2 || hour > 23 || minute > 59 {
        return None;
    }
    let (joined, apart) = (half(&word[digits.len()..]), half(next));
    if joined.is_none() && digits.len() < word.len() {
        return None;
    }
    let Some(half) = joined.or(apart) else {
        let exact = (1..=12).contains(&hour).then(|| match minute {
            0 => format!("{} o'clock", pc::number(hour)),
            1..10 => format!("{} oh {}", pc::number(hour), pc::number(minute)),
            _ => format!("{} {}", pc::number(hour), pc::number(minute)),
        });
        return Some((exact.unwrap_or_else(|| pc::clock(hour, minute)), false));
    };
    let minutes = match minute {
        0 => String::new(),
        1..10 => format!(" oh {}", pc::number(minute)),
        _ => format!(" {}", pc::number(minute)),
    };
    Some((format!("{}{minutes} {half}", pc::number(hour)), joined.is_none()))
}

/// One word as it is said, and whether that includes the next one.
fn word(w: &str, next: &str, before: &str) -> (String, bool) {
    if let Some(time) = time(w, next) {
        return time;
    }
    if is_number(w) {
        if let Some(said) = unit(w, next) {
            return (said, true);
        }
        if matches!(next, "$" | "\u{20AC}" | "\u{A3}") {
            return (format!("{next}{w}"), true);
        }
    }
    // "5km", but not "the 90s".
    let number = w.trim_end_matches(|c: char| !c.is_ascii_digit());
    if is_number(number)
        && let Some(said) = unit(number, &w[number.len()..])
    {
        return (said, false);
    }
    if let Some((_, long)) = SHORT.iter().find(|s| s.0 == w.to_lowercase()) {
        return (long.to_string(), false);
    }
    let near = [next, before].iter().any(|n| n.starts_with(|c: char| c.is_ascii_digit()));
    if near
        && w.len() >= 3
        && w.len() <= 4
        && let Some(month) = MONTHS.iter().find(|m| m.starts_with(w) || (w == "Sept" && **m == "September"))
    {
        return (month.to_string(), false);
    }
    // Of an address only the name of the site matters, and of a path the file.
    let site = w.split_once("://").map(|(_, rest)| rest).or_else(|| w.starts_with("www.").then_some(w));
    let w = match site {
        Some(s) => s.trim_start_matches("www.").split(['/', '?', '#']).next().unwrap_or_default(),
        None => w.rsplit('\\').next().unwrap_or_default(),
    };
    if let Some((a, b)) = w.split_once(['-', '\u{2013}', 'x', '\u{D7}'])
        && is_number(a)
        && is_number(b)
        && a.len().max(b.len()) <= 4
    {
        return (format!("{a} {} {b}", if w.contains(['x', '\u{D7}']) { "by" } else { "to" }), false);
    }
    let all: Vec<char> = w.chars().collect();
    let (letter, digit) = (|i: usize| all.get(i).is_some_and(|c| c.is_alphabetic()), |i: usize| all.get(i).is_some_and(|c| c.is_ascii_digit()));
    // "example.com" and "report.pdf", but not "U.S" or "2.5".
    let short = w.split('.').all(|p| p.chars().count() < 2);
    let mut said = String::new();
    for (i, &c) in all.iter().enumerate() {
        let inside = i > 0 && i + 1 < all.len();
        match c {
            '.' if inside && !short && letter(i + 1) => said += " dot ",
            '/' | '_' | '|' | '~' if inside && !(digit(i - 1) && digit(i + 1)) => said.push(' '),
            '\u{2019}' => said.push('\''),
            '\u{2013}' | '\u{2014}' if inside => said += ", ",
            c if c.is_alphanumeric() || ".,:'-$\u{20AC}\u{A3}%&+@/".contains(c) || ('\u{300}'..='\u{36F}').contains(&c) => said.push(c),
            _ => {}
        }
    }
    (said.trim().to_string(), false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_signs_between_numbers() {
        for (written, wanted) in [
            ("-5\n- 5 a\n\u{2013}5 (-$5) a-5 -a \u{2013} -$a", "\u{2212}5\n- 5 a\n\u{2212}5 (\u{2212}$5) a-5 -a \u{2013} -$a"),
            ("7 - 3 = 4, 7 - 3 - 1 = 3. 10 / 2, 5 * 3, 5*3", "7 \u{2212} 3 = 4, 7 \u{2212} 3 \u{2212} 1 = 3. 10 ÷ 2, 5 × 3, 5×3"),
            ("7-3=4 (7-3)*2=8? 1-5=-4", "7 \u{2212} 3 = 4 (7 \u{2212} 3) × 2 = 8? 1 \u{2212} 5 = \u{2212}4"),
            // Spans, days, parts, marks and addresses stay as they are.
            ("15 - 20, 3-5, 1/2, 27/12/2026, 27 / 12 / 2026, **a** * b, a = 5-3", "15 - 20, 3-5, 1/2, 27/12/2026, 27 / 12 / 2026, **a** * b, a = 5-3"),
            ("https://a.b/c?d=5-3 a=5 9:00 - 17:00", "https://a.b/c?d=5-3 a=5 9:00 - 17:00"),
        ] {
            assert_eq!(signs(written, true), wanted, "{written}");
        }
        assert_eq!(signs("-5 7 - 3 = 4, 5 * 3", false), "\u{2212}5 7 - 3 = 4, 5 * 3");
    }

    #[test]
    fn says_what_is_meant() {
        for (written, said) in [
            ("I opened Paint and drew a hut.", "I opened Paint and drew a hut."),
            ("It's 3:05 PM, and it's 15:30 there.", "It's three oh five PM, and it's three thirty in the afternoon there."),
            ("At 9:00 or 10am. Until 5:30pm!", "At nine o'clock or 10 AM. Until five thirty PM!"),
            ("It ends at 9:00 a.m. on Dec 27.", "It ends at nine AM on December 27."),
            ("It's 20 °C, 5°F or 1 °C.", "It's 20 degrees, 5 degrees Fahrenheit or 1 degree."),
            ("5 MB, 12km away, 80 km/h, 1 kg", "5 megabytes, 12 kilometers away, 80 kilometers per hour, 1 kilogram."),
            ("The 90s, 3rd place, 2.5 percent, 50% off", "The 90s, 3rd place, 2.5 percent, 50% off."),
            ("It costs 12 € or $4.50.", "It costs \u{20AC}12 or $4.50."),
            ("See https://www.example.com/a/b?c=1 for more", "See example dot com for more."),
            ("See [the page](https://example.com/x) now.", "See the page now."),
            ("Saved C:\\Users\\me\\my_report.pdf in \"Downloads\".", "Saved my report dot pdf in Downloads."),
            ("**Two things:**\n- Milk\n- Bread (white)", "Two things: Milk. Bread, white."),
            ("Settings > Bluetooth & devices", "Settings, Bluetooth & devices."),
            ("Wait\u{2026} It's 3-5 minutes, 1920x1080", "Wait, It's 3 to 5 minutes, 1920 by 1080."),
            ("On Dec. 27 it was 5 MB. Then Mr. Smith left.", "On December 27 it was 5 megabytes. Then Mr. Smith left."),
            ("Fruit, e.g. apples, etc.", "Fruit, for example apples, et cetera."),
            ("The U.S. and/or C++ \u{1F600}", "The U.S and or C++"),
            ("Z\u{FC}rich \u{2013} S\u{E3}o Paulo", "Z\u{FC}rich, S\u{E3}o Paulo."),
            ("In May 2026, the Mar report", "In May 2026, the Mar report."),
            ("", ""), ("...", ""), ("\u{1F600}", ""), ("1:99 :) (", "1:99."),
        ] {
            assert_eq!(spoken(written), said, "{written}");
        }
    }
}
