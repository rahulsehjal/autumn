//! How Spanish is written and spoken. `spoken` turns numbers, signs and short
//! forms into words, and `sounds` gives every word the phonemes that Kokoro has
//! learned: the IPA of a Spanish dictionary, with one letter for some diphthongs.
//! The accent is that of Latin America: "cena" begins like "sala", and "llama"
//! like "ya".
use super::Sound;

const MONTHS: [&str; 12] = ["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre"];

/// What stands behind a number: as it is written, for one, for several, and
/// whether it is a feminine word.
const UNITS: &[(&str, &str, &str, bool)] = &[
    ("km/h", "kilómetro por hora", "kilómetros por hora", false), ("kph", "kilómetro por hora", "kilómetros por hora", false), ("m/s", "metro por segundo", "metros por segundo", false),
    ("mph", "milla por hora", "millas por hora", true), ("km", "kilómetro", "kilómetros", false), ("m", "metro", "metros", false), ("cm", "centímetro", "centímetros", false),
    ("mm", "milímetro", "milímetros", false), ("ft", "pie", "pies", false), ("pulg", "pulgada", "pulgadas", true), ("m²", "metro cuadrado", "metros cuadrados", false),
    ("km²", "kilómetro cuadrado", "kilómetros cuadrados", false), ("m2", "metro cuadrado", "metros cuadrados", false), ("km2", "kilómetro cuadrado", "kilómetros cuadrados", false),
    ("m³", "metro cúbico", "metros cúbicos", false), ("kg", "kilo", "kilos", false), ("g", "gramo", "gramos", false), ("gr", "gramo", "gramos", false),
    ("mg", "miligramo", "miligramos", false), ("t", "tonelada", "toneladas", true), ("lb", "libra", "libras", true), ("lbs", "libra", "libras", true), ("oz", "onza", "onzas", true),
    ("l", "litro", "litros", false), ("L", "litro", "litros", false), ("ml", "mililitro", "mililitros", false), ("mL", "mililitro", "mililitros", false),
    ("cl", "centilitro", "centilitros", false), ("KB", "kilobyte", "kilobytes", false), ("kB", "kilobyte", "kilobytes", false), ("MB", "megabyte", "megabytes", false),
    ("GB", "gigabyte", "gigabytes", false), ("TB", "terabyte", "terabytes", false), ("Mbps", "megabit por segundo", "megabits por segundo", false),
    ("Mb/s", "megabit por segundo", "megabits por segundo", false), ("MB/s", "megabyte por segundo", "megabytes por segundo", false),
    ("Gbps", "gigabit por segundo", "gigabits por segundo", false), ("MP", "megapíxel", "megapíxeles", false), ("px", "píxel", "píxeles", false),
    ("ms", "milisegundo", "milisegundos", false), ("s", "segundo", "segundos", false), ("seg", "segundo", "segundos", false), ("min", "minuto", "minutos", false),
    ("mins", "minuto", "minutos", false), ("h", "hora", "horas", true), ("hs", "hora", "horas", true), ("hr", "hora", "horas", true), ("hrs", "hora", "horas", true),
    ("Hz", "hercio", "hercios", false), ("kHz", "kilohercio", "kilohercios", false), ("MHz", "megahercio", "megahercios", false), ("GHz", "gigahercio", "gigahercios", false),
    ("W", "vatio", "vatios", false), ("kW", "kilovatio", "kilovatios", false), ("kWh", "kilovatio hora", "kilovatios hora", false), ("V", "voltio", "voltios", false),
    ("mAh", "miliamperio hora", "miliamperios hora", false), ("hPa", "hectopascal", "hectopascales", false), ("dB", "decibelio", "decibelios", false),
    ("kcal", "kilocaloría", "kilocalorías", true), ("cal", "caloría", "calorías", true), ("°", "grado", "grados", false), ("°C", "grado", "grados", false), ("ºC", "grado", "grados", false),
    ("°F", "grado Fahrenheit", "grados Fahrenheit", false), ("ºF", "grado Fahrenheit", "grados Fahrenheit", false), ("%", "por ciento", "por ciento", false),
];

/// The sign, one, several, whether they are feminine, and the small coins.
const MONEY: &[(&str, &str, &str, bool, &str)] = &[
    ("US$", "dólar", "dólares", false, "centavos"), ("$", "dólar", "dólares", false, "centavos"), ("USD", "dólar", "dólares", false, "centavos"), ("€", "euro", "euros", false, "céntimos"),
    ("EUR", "euro", "euros", false, "céntimos"), ("£", "libra", "libras", true, "peniques"), ("GBP", "libra", "libras", true, "peniques"), ("₹", "rupia", "rupias", true, "paisas"),
    ("INR", "rupia", "rupias", true, "paisas"), ("¥", "yen", "yenes", false, "céntimos"), ("JPY", "yen", "yenes", false, "céntimos"),
    ("MXN", "peso mexicano", "pesos mexicanos", false, "centavos"), ("ARS", "peso argentino", "pesos argentinos", false, "centavos"),
    ("COP", "peso colombiano", "pesos colombianos", false, "centavos"),
];

/// Short forms with their dot. The last one is said, and the dot of the others
/// ends no sentence unless the text ends there, too.
const SHORT: &[(&str, &str)] = &[
    ("sr", "señor"), ("sra", "señora"), ("srta", "señorita"), ("sres", "señores"), ("dr", "doctor"), ("dra", "doctora"), ("prof", "profesor"), ("lic", "licenciado"), ("ing", "ingeniero"),
    ("ud", "usted"), ("uds", "ustedes"), ("vd", "usted"), ("vds", "ustedes"), ("etc", "etcétera"), ("aprox", "aproximadamente"), ("tel", "teléfono"), ("tfno", "teléfono"), ("pág", "página"),
    ("págs", "páginas"), ("av", "avenida"), ("avda", "avenida"), ("núm", "número"), ("nro", "número"), ("máx", "máximo"), ("mín", "mínimo"), ("ej", "ejemplo"), ("art", "artículo"),
    ("cap", "capítulo"), ("fig", "figura"), ("vol", "volumen"), ("dpto", "departamento"), ("depto", "departamento"), ("vs", "versus"), ("sto", "santo"), ("sta", "santa"),
];

/// Short forms that need no dot, and signs that stand alone.
const SIGNS: &[(&str, &str)] = &[
    ("&", "y"), ("+", "más"), ("=", "igual a"), ("@", "arroba"), ("%", "por ciento"), ("°", "grados"), ("º", "grados"), ("°C", "grados"), ("ºC", "grados"), ("×", "por"), ("÷", "entre"),
    ("−", "menos"), ("€", "euros"), ("$", "dólares"), ("£", "libras"), ("₹", "rupias"), ("nº", "número"), ("n.º", "número"), ("Nº", "número"), ("N.º", "número"), ("n°", "número"),
    ("N°", "número"), ("km", "kilómetros"), ("kg", "kilos"), ("km/h", "kilómetros por hora"), ("C++", "ce más más"), ("C#", "ce sharp"), ("EEUU", "Estados Unidos"),
    ("EE.UU", "Estados Unidos"), ("TV", "te ve"), ("WWW", "triple uve doble"), ("mp3", "eme pe tres"), ("mp4", "eme pe cuatro"), ("24/7", "veinticuatro siete"), ("p.ej", "por ejemplo"),
    ("Hmm", "mmm"), ("hmm", "mmm"), ("OK", "okey"), ("Ok", "okey"), ("ok", "okey"),
];

/// The accents keep the letters apart from the light words "a", "de" and "o".
const LETTERS: &[(char, &str)] = &[
    ('a', "á"), ('b', "be"), ('c', "ce"), ('d', "dé"), ('e', "é"), ('f', "efe"), ('g', "ge"), ('h', "hache"), ('i', "í"), ('j', "jota"), ('k', "ka"), ('l', "ele"), ('m', "eme"),
    ('n', "ene"), ('ñ', "eñe"), ('o', "ó"), ('p', "pe"), ('q', "cu"), ('r', "erre"), ('s', "ese"), ('t', "te"), ('u', "ú"), ('v', "uve"), ('w', "uve doble"), ('x', "equis"), ('y', "ye"),
    ('z', "zeta"),
];

/// Behind these words comes no thing that is counted.
const LITTLE: &[&str] = &[
    "a", "al", "ante", "bajo", "con", "contra", "de", "del", "desde", "durante", "e", "el", "en", "entre", "era", "es", "está", "están", "fue", "ha", "hacia", "hasta", "hay", "la", "las",
    "lo", "los", "más", "me", "menos", "ni", "no", "o", "para", "pero", "por", "porque", "que", "se", "según", "ser", "será", "si", "sin", "sobre", "son", "su", "también", "te", "tiene",
    "tras", "u", "y", "ya", "como", "cuando", "donde", "igual", "aproximadamente",
];

/// "nivel 1" is "nivel uno", whatever comes behind it.
const LABELS: &[&str] = &["número", "capítulo", "nivel", "opción", "página", "paso", "parte", "tema", "versión", "grupo", "canal", "sala", "puerta", "línea", "windows", "fase", "tipo", "zona", "vuelo", "tren", "el", "del", "al", "día"];

/// A number as it is said: "uno", "veintiuno", "dos mil veintiséis".
fn cardinal(n: u64) -> String {
    const SMALL: [&str; 30] = [
        "cero", "uno", "dos", "tres", "cuatro", "cinco", "seis", "siete", "ocho", "nueve", "diez", "once", "doce", "trece", "catorce", "quince", "dieciséis", "diecisiete", "dieciocho", "diecinueve", "veinte",
        "veintiuno", "veintidós", "veintitrés", "veinticuatro", "veinticinco", "veintiséis", "veintisiete", "veintiocho", "veintinueve",
    ];
    const TENS: [&str; 10] = ["", "", "", "treinta", "cuarenta", "cincuenta", "sesenta", "setenta", "ochenta", "noventa"];
    const HUNDREDS: [&str; 10] = ["", "ciento", "doscientos", "trescientos", "cuatrocientos", "quinientos", "seiscientos", "setecientos", "ochocientos", "novecientos"];
    let and = |head: String, rest: u64| if rest == 0 { head } else { format!("{head} {}", cardinal(rest)) };
    let many = |n: u64, one: &str, several: &str| if n == 1 { one.to_string() } else { format!("{} {several}", counting(cardinal(n), false)) };
    match n {
        0..30 => SMALL[n as usize].into(),
        30..100 if n % 10 == 0 => TENS[(n / 10) as usize].into(),
        30..100 => format!("{} y {}", TENS[(n / 10) as usize], SMALL[(n % 10) as usize]),
        100 => "cien".into(),
        101..1000 => and(HUNDREDS[(n / 100) as usize].into(), n % 100),
        1000..1_000_000 => and(many(n / 1000, "mil", "mil"), n % 1000),
        1_000_000..1_000_000_000_000 => and(many(n / 1_000_000, "un millón", "millones"), n % 1_000_000),
        _ => and(many(n / 1_000_000_000_000, "un billón", "billones"), n % 1_000_000_000_000),
    }
}

/// The same number before what is counted: "un día", "veintiún días",
/// "doscientas horas", "un millón de días".
fn counting(said: String, feminine: bool) -> String {
    let at = said.rfind("llones ").map(|i| i + 7).or_else(|| said.rfind("llón ").map(|i| i + 6)).unwrap_or(0);
    let (big, mut small) = (said.get(..at).unwrap_or(""), said.get(at..).unwrap_or(&said).to_string());
    if feminine {
        small = small.replace("cientos", "cientas").replace("quinientos", "quinientas");
    }
    if let Some(start) = small.strip_suffix("uno") {
        let one = if feminine { "una" } else if start.ends_with("veinti") { "ún" } else { "un" };
        small = format!("{start}{one}");
    }
    if small.ends_with("llones") || small.ends_with("llón") {
        small += " de";
    }
    format!("{big}{small}")
}

/// One digit after the other, as in "007".
fn digits(s: &str) -> String {
    s.chars().filter_map(|c| c.to_digit(10)).map(|d| cardinal(d.into())).collect::<Vec<_>>().join(" ")
}

/// A written number, and how it is said.
struct Number {
    said: String,
    one: bool,
    /// What is behind the comma, as it is written.
    rest: String,
    whole: String,
}

impl Number {
    /// "1.234.567", "1,234.5", "2,5", "-3" or "2026".
    fn new(s: &str) -> Option<Self> {
        let (sign, s) = match s.chars().next()? {
            '-' | '\u{2212}' => ("menos ", s.trim_start_matches(['-', '\u{2212}'])),
            '+' => ("más ", s.trim_start_matches('+')),
            '~' => ("unos ", s.trim_start_matches('~')),
            _ => ("", s),
        };
        if !s.starts_with(|c: char| c.is_ascii_digit()) || !s.ends_with(|c: char| c.is_ascii_digit()) || s.chars().any(|c| !(c.is_ascii_digit() || c == '.' || c == ',' || c == '\u{2019}')) {
            return None;
        }
        let groups: Vec<&str> = s.split(['.', ',', '\u{2019}']).collect();
        let marks: Vec<char> = s.chars().filter(|c| !c.is_ascii_digit()).collect();
        let thousands = |g: &[&str]| g.len() > 1 && (1..4).contains(&g[0].len()) && !g[0].starts_with('0') && g[1..].iter().all(|g| g.len() == 3);
        let same = marks.iter().all(|m| *m == marks[0]);
        let lakhs = |g: &[&str]| marks[..g.len() - 1].iter().all(|m| *m == ',') && crate::spoken::lakhs(g);
        let (whole, mark, rest) = if marks.is_empty() || (same && thousands(&groups)) || lakhs(&groups) {
            (groups.concat(), ' ', "")
        } else if marks.len() == 1 {
            (groups[0].to_string(), marks[0], groups[1])
        } else if let Some((rest, before)) = groups.split_last().filter(|(_, b)| (thousands(b) || lakhs(b)) && !same) {
            (before.concat(), marks[marks.len() - 1], *rest)
        } else {
            // The number of a version, or an address: every piece by itself.
            let all: Vec<String> = groups.iter().filter(|g| !g.is_empty()).map(|g| whole(g, false)).collect();
            return Some(Self { said: format!("{sign}{}", all.join(" punto ")), one: false, rest: "0".into(), whole: groups[0].into() });
        };
        let mut said = format!("{sign}{}", self::whole(&whole, marks.len() > 1 || (marks.len() == 1 && rest.is_empty())));
        if !rest.is_empty() {
            let small = if rest.len() < 3 { self::whole(rest, false) } else { digits(rest) };
            said += &format!(" {} {small}", if mark == '.' { "punto" } else { "coma" });
        }
        Some(Self { said, one: whole == "1" && rest.is_empty(), rest: rest.into(), whole })
    }

    /// Before one of these: "un kilómetro", "dos coma cinco kilómetros".
    fn of(&self, one: &str, many: &str, feminine: bool) -> String {
        let said = if self.rest.is_empty() { counting(self.said.clone(), feminine) } else { self.said.clone() };
        format!("{said} {}", if self.one { one } else { many })
    }

    fn of_money(&self, sign: &str) -> Option<String> {
        let (_, one, many, feminine, coins) = MONEY.iter().find(|m| m.0 == sign)?;
        if self.rest.len() != 2 {
            return Some(self.of(one, many, *feminine));
        }
        let Some(whole) = Number::new(&self.whole) else { return Some(self.of(one, many, *feminine)) };
        let whole = whole.of(one, many, *feminine);
        let sign = if self.said.starts_with("menos ") { "menos " } else { "" };
        Some(match self.rest.parse::<u64>().unwrap_or(0) {
            0 => format!("{sign}{whole}"),
            n => {
                let small = format!("{} {}", counting(cardinal(n), false), if n == 1 { coins.trim_end_matches('s') } else { coins });
                if self.whole == "0" { format!("{sign}{small}") } else { format!("{sign}{whole} con {small}") }
            }
        })
    }
}

/// A whole number, or its digits if it starts with a zero or is very long.
/// `grouped`: it was written with marks between the thousands.
fn whole(s: &str, grouped: bool) -> String {
    match s.parse::<u64>() {
        // Nobody says millions when it is the number of a telephone.
        Ok(n) if s.len() < 16 && (s.len() == 1 || !s.starts_with('0')) && (s.len() < 7 || grouped || s.ends_with("000")) => cardinal(n),
        _ => digits(s),
    }
}

/// "1.º", "2ª", "3er" and "4to". `None` if it is no such word.
fn ordinal(w: &str) -> Option<String> {
    const FIRST: [&str; 13] = ["", "primero", "segundo", "tercero", "cuarto", "quinto", "sexto", "séptimo", "octavo", "noveno", "décimo", "undécimo", "duodécimo"];
    const TENS: [&str; 10] = ["", "décimo", "vigésimo", "trigésimo", "cuadragésimo", "quincuagésimo", "sexagésimo", "septuagésimo", "octogésimo", "nonagésimo"];
    let end = w.trim_start_matches(|c: char| c.is_ascii_digit());
    let n: usize = w[..w.len() - end.len()].parse().ok()?;
    let (feminine, short) = match end.trim_start_matches('.') {
        "º" | "°" if end.starts_with('.') || end == "º" => (false, false),
        "ª" | "ra" | "da" | "ta" | "ma" | "va" | "na" => (true, false),
        "er" => (false, true),
        "ro" | "do" | "to" | "mo" | "vo" | "no" => (false, false),
        _ => return None,
    };
    let said = match n {
        1..13 => FIRST[n].to_string(),
        13..100 if n % 10 == 0 => TENS[n / 10].to_string(),
        13..20 => format!("decimo{}", FIRST[n % 10]).replace("oo", "o"),
        20..100 => format!("{} {}", TENS[n / 10], FIRST[n % 10]),
        _ => return Some(cardinal(n as u64)),
    };
    Some(match (feminine, short) {
        (true, _) => said.split(' ').map(|w| format!("{}a", w.trim_end_matches('o'))).collect::<Vec<_>>().join(" "),
        (_, true) => said.trim_end_matches('o').to_string(),
        _ => said,
    })
}

/// "4:30" or "16h30". Half is said if it stands behind the time.
fn time(w: &str, half: Option<bool>) -> Option<String> {
    let w = w.trim_end_matches('h');
    let (h, m) = w.split_once([':', 'h'])?;
    let two = |s: &str| (1..3).contains(&s.len()) && s.chars().all(|c| c.is_ascii_digit());
    if let Some((m, s)) = m.split_once(':')
        && let (true, Ok(h), Ok(m), Ok(s)) = (two(m) && two(s), h.parse::<u64>(), m.parse::<u64>(), s.parse::<u64>())
    {
        let part = |n: u64, one: &str, many: &str, f: bool| format!("{} {}", counting(cardinal(n), f), if n == 1 { one } else { many });
        return Some(format!("{}, {} y {}", part(h, "hora", "horas", true), part(m, "minuto", "minutos", false), part(s, "segundo", "segundos", false)));
    }
    if !two(h) || !two(m) {
        return None;
    }
    let (hour, minute): (u64, u64) = (h.parse().ok()?, m.parse().ok()?);
    if m.len() != 2 || hour > 24 || minute > 59 {
        // The result of a match.
        return Some(format!("{} a {}", cardinal(hour), cardinal(minute)));
    }
    Some(clock(hour, minute, half))
}

/// The article is in the text before it: "(a las) cuatro y media de la tarde".
fn clock(hour: u64, minute: u64, half: Option<bool>) -> String {
    let hours = counting(cardinal(hour), true);
    let part = match (half, hour) {
        (None, _) => "",
        (Some(false), 1..6) => " de la madrugada",
        (Some(false), 12) => " de la noche",
        (Some(false), _) => " de la mañana",
        (Some(true), 12) => " del mediodía",
        (Some(true), 1..8) => " de la tarde",
        (Some(true), 8..12) => " de la noche",
        // "16:30 PM"
        (Some(true), _) => "",
    };
    // Nobody says "y media" with the hours of a railway station.
    if hour == 0 || hour > 12 {
        return match minute {
            0 => format!("{hours} horas"),
            1..10 => format!("{hours} cero {}", cardinal(minute)),
            _ => format!("{hours} {}", cardinal(minute)),
        };
    }
    match minute {
        0 => format!("{hours}{part}"),
        15 => format!("{hours} y cuarto{part}"),
        30 => format!("{hours} y media{part}"),
        1..30 => format!("{hours} y {}{part}", cardinal(minute)),
        _ => format!("{hours} {}{part}", cardinal(minute)),
    }
}

fn day(d: u64, m: u64) -> Option<String> {
    let month = MONTHS.get((m as usize).checked_sub(1)?)?;
    (1..32).contains(&d).then(|| format!("{} de {month}", if d == 1 { "primero".into() } else { cardinal(d) }))
}

/// "27/12/2026", "27-12-2026", "27.12.2026" and "2026-12-27". Without a year it
/// is a day only if the word before it says so.
fn date(w: &str, before: &str) -> Option<String> {
    let parts: Vec<&str> = w.split(['/', '-', '.']).collect();
    if parts.iter().any(|p| p.is_empty() || p.len() > 4 || !p.chars().all(|c| c.is_ascii_digit())) {
        return None;
    }
    let n: Vec<u64> = parts.iter().filter_map(|p| p.parse().ok()).collect();
    match n[..] {
        [y, m, d] if parts[0].len() == 4 => Some(format!("{} de {}", day(d, m)?, cardinal(y))),
        [d, m, y] if parts[2].len() == 4 || (parts[2].len() == 2 && w.contains('/')) => {
            let y = if y < 100 { 2000 + y } else { y };
            Some(format!("{} de {}", day(d, m).or_else(|| day(m, d))?, cardinal(y)))
        }
        [d, m] if w.contains('/') && ["el", "del", "al", "día", "fecha"].contains(&before) => day(d, m),
        _ => None,
    }
}

/// Two numbers with a sign between them.
fn pair(w: &str) -> Option<String> {
    let (a, b) = w.split_once(['-', '\u{2013}', 'x', '×', '/'])?;
    if a.is_empty() || !b.starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    let (x, y) = (Number::new(a)?, Number::new(b)?);
    Some(match (a, b) {
        // The number of a telephone.
        _ if w.contains('-') && a.len() == 3 && b.len() == 4 => format!("{} {}", digits(a), digits(b)),
        _ if w.contains(['x', '×']) => format!("{} por {}", x.said, y.said),
        ("1", "2") if w.contains('/') => "medio".into(),
        ("1", "3") if w.contains('/') => "un tercio".into(),
        ("2", "3") if w.contains('/') => "dos tercios".into(),
        ("1", "4") if w.contains('/') => "un cuarto".into(),
        ("3", "4") if w.contains('/') => "tres cuartos".into(),
        _ if w.contains('/') => format!("{} sobre {}", x.said, y.said),
        _ => format!("{} a {}", x.said, y.said),
    })
}

/// "XXI" and "IX", but no "CD" and no "IIIII".
fn roman(w: &str) -> Option<u64> {
    let value = |c| match c { 'I' => Some(1), 'V' => Some(5), 'X' => Some(10), _ => None };
    let all: Vec<u64> = w.chars().map(value).collect::<Option<_>>()?;
    let less = |i: usize| all.get(i + 1).is_some_and(|next| *next > all[i]);
    let (plus, minus) = (0..all.len()).fold((0, 0), |(p, m), i| if less(i) { (p, m + all[i]) } else { (p + all[i], m) });
    (all.len() < 8 && plus > minus).then(|| plus - minus)
}

fn letters(w: &str) -> String {
    w.to_lowercase().chars().filter_map(|c| LETTERS.iter().find(|l| l.0 == c)).map(|l| l.1).collect::<Vec<_>>().join(" ")
}

/// Whether a Spaniard can read these capital letters as one word: "ONU", "NASA"
/// and "RAM", but not "USB", "DNI" or "PC".
fn readable(w: &str) -> bool {
    const YES: &[&str] = &[
        "no", "si", "sí", "ya", "la", "el", "de", "en", "tu", "tú", "mi", "mí", "su", "un", "al", "se", "me", "te", "lo", "gif", "wifi", "es", "da", "ve", "que", "qué", "led", "stop",
        "spam", "test", "club", "del", "por", "con", "muy", "más", "los", "las",
    ];
    const NO: &[&str] = &["ceo", "iso", "eta", "apa", "aac", "oms", "ups", "ads"];
    let low = w.to_lowercase();
    if YES.contains(&low.as_str()) || low.chars().any(|c| "áéíóúñ".contains(c)) {
        return true;
    }
    let l: Vec<char> = low.chars().collect();
    let vowel = |c: char| "aeiou".contains(c);
    if l.len() < 3 || NO.contains(&low.as_str()) || !l.iter().copied().any(vowel) || !l.last().is_some_and(|c| vowel(*c) || "nslrdmyz".contains(*c)) || (l.len() < 5 && l.last() == Some(&'y')) {
        return false;
    }
    let pairs = |a: char, b: char| "lr".contains(b) && "bcdfgpt".contains(a) || matches!((a, b), ('c', 'h') | ('l', 'l') | ('q', 'u'));
    let first = l.iter().take_while(|c| !vowel(**c)).count();
    let last = l.iter().rev().take_while(|c| !vowel(**c)).count();
    let run = l.split(|c| vowel(*c)).map(<[char]>::len).max().unwrap_or(0);
    (first < 2 || (first == 2 && pairs(l[0], l[1]))) && last < 2 && run <= if l.len() > 5 { 4 } else { 2 }
}

/// One word of the text without its marks: "(¿Hola?)" has "(¿" before and "?)"
/// after it.
struct Word<'a> {
    before: &'a str,
    core: &'a str,
    after: &'a str,
}

impl<'a> Word<'a> {
    fn new(w: &'a str) -> Self {
        let core = w.trim_start_matches(|c: char| !c.is_alphanumeric() && !"$€£₹¥+-\u{2212}~@#%°&=×÷/\\".contains(c));
        let before = &w[..w.len() - core.len()];
        let end = core.trim_end_matches(|c: char| !c.is_alphanumeric() && !"$€£₹¥%°+#&=@×÷\u{2212}".contains(c));
        // A line between two words, and an arrow in the name of a menu.
        if end.is_empty() {
            return Self { before: "", core: "", after: w };
        }
        Self { before, core: end, after: &core[end.len()..] }
    }

    /// Whether the next word can belong to this one.
    fn open(&self) -> bool {
        self.after.is_empty()
    }
}

/// How a word is said, how many words of the text that takes, and whether its dot
/// belongs to it.
struct Said(String, usize, bool);

fn is_word(s: &str) -> bool {
    s.chars().next().is_some_and(char::is_alphabetic) && !LITTLE.contains(&s.to_lowercase().as_str())
}

/// "la hora" and "la foto", but "el día". Most words show it with their end.
fn feminine(noun: &str) -> bool {
    const HE: &[&str] = &[
        "día", "problema", "sistema", "programa", "tema", "mapa", "idioma", "planeta", "pijama", "poema", "diploma", "panorama", "sofá", "gorila", "drama", "esquema", "clima", "dilema",
        "síntoma", "avión", "camión", "guion",
    ];
    const SHE: &[&str] = &[
        "foto", "moto", "mano", "noche", "vez", "clase", "calle", "llave", "imagen", "parte", "mujer", "red", "tarde", "serie", "flor", "luz", "voz", "nube", "frase", "clave", "señal",
        "cárcel", "base", "fuente", "gente", "leche", "nave", "torre", "sangre", "app",
    ];
    let noun = noun.to_lowercase();
    let one = noun.strip_suffix('s').unwrap_or(&noun);
    let root = one.strip_suffix('e').unwrap_or(one);
    if HE.contains(&one) || HE.contains(&root) || noun == "aviones" || noun == "camiones" {
        return false;
    }
    one.ends_with('a') || SHE.contains(&one) || SHE.contains(&root) || noun == "veces" || noun == "imágenes" || ["ión", "ion", "dad", "tad", "tud"].iter().any(|e| root.ends_with(e))
}

/// What the word at this place becomes.
fn word(all: &[Word], i: usize) -> Said {
    let w = all[i].core;
    let next = all.get(i + 1).filter(|n| all[i].open() && n.before.is_empty()).map_or("", |n| n.core);
    let before = i.checked_sub(1).map_or(String::new(), |j| all[j].core.to_lowercase());
    let said = |s: &str| Said(s.to_string(), 1, false);
    let half = |s: &str| match s.to_lowercase().replace('.', "").as_str() { "am" => Some(false), "pm" => Some(true), _ => None };
    if let Some((_, long)) = SIGNS.iter().find(|s| s.0 == w) {
        return said(long);
    }
    let low = w.to_lowercase();
    if all[i].after.starts_with('.') || matches!(low.as_str(), "aprox" | "etc" | "vs") {
        if let Some((_, long)) = SHORT.iter().find(|s| s.0 == low) {
            // "Hay pan, leche, etc." is the end, but "el Sr. Pérez" is not.
            let title = low != "etc";
            let goes_on = all.get(i + 1).is_some_and(|n| title || n.core.starts_with(char::is_lowercase));
            return Said(long.to_string(), 1, goes_on);
        }
        let month = MONTHS.iter().find(|m| low.len() >= 3 && low.len() < 5 && m.starts_with(&low));
        let number = |i: usize| all.get(i).is_some_and(|w| w.core.ends_with(|c: char| c.is_ascii_digit()));
        if let (Some(m), true) = (month, (i > 0 && number(i - 1)) || (i > 1 && before == "de" && number(i - 2))) {
            return Said(m.to_string(), 1, all.get(i + 1).is_some_and(|n| !n.core.starts_with(char::is_uppercase)));
        }
    }
    // "J. R. R. Tolkien"
    if all[i].after == "." && w.chars().count() == 1 && w.chars().all(char::is_uppercase) && all.get(i + 1).is_some_and(|n| n.core.starts_with(char::is_uppercase)) && LETTERS.iter().any(|l| low.starts_with(l.0)) {
        return Said(letters(w), 1, true);
    }
    // Times, with AM or PM right behind them or as the next word.
    let number_end = w.len() - w.trim_start_matches(|c: char| c.is_ascii_digit() || c == ':').len();
    let (joined, apart) = (half(&w[number_end..]), half(next));
    let digits_first = w.starts_with(|c: char| c.is_ascii_digit());
    if digits_first && w[..number_end].contains(':') || (digits_first && w.contains('h') && w.ends_with(|c: char| c.is_ascii_digit())) {
        let clean = if joined.is_some() { &w[..number_end] } else { w };
        if let Some(t) = time(clean, joined.or(apart)) {
            let used = joined.is_none() && (apart.is_some() || matches!(next, "h" | "hs" | "hrs" | "horas"));
            return Said(t, 1 + usize::from(used), false);
        }
    }
    if let Some((a, b)) = w.split_once(['-', '\u{2013}']).filter(|_| digits_first && w.contains(':'))
        && let (Some(a), Some(b)) = (time(a, None), time(b, apart))
    {
        return Said(format!("{a} a {b}"), 1 + usize::from(apart.is_some()), false);
    }
    if let (Ok(h @ 0..=24), Some(half)) = (w[..number_end].parse::<u64>(), joined.or(apart.filter(|_| number_end == w.len()))) {
        return Said(clock(h, 0, Some(half)), 1 + usize::from(joined.is_none()), false);
    }
    if let Some(d) = date(w, &before) {
        return said(&d);
    }
    if let Some(n) = Number::new(w) {
        let first = w == "1" && next == "de" && all.get(i + 2).is_some_and(|m| MONTHS.contains(&m.core.to_lowercase().as_str()));
        return if first { said("primero") } else { number(&n, w, next, &before) };
    }
    if let Some(o) = ordinal(w) {
        return said(&o);
    }
    if let Some(p) = pair(w) {
        return match UNITS.iter().find(|u| u.0 == next) {
            Some(u) => Said(format!("{p} {}", u.2), 2, false),
            None => said(if p == "medio" && feminine(next) { "media" } else { &p }),
        };
    }
    if let Some((price, used)) = money(w, next).or_else(|| money_span(w, next)) {
        return Said(price, used, false);
    }
    // "5€/kg" and "20€-30€/noche"
    if let Some((price, thing)) = w.split_once('/').filter(|(_, thing)| !thing.is_empty())
        && let Some((price, _)) = money(price, "").or_else(|| money_span(price, ""))
    {
        return said(&each(&price, thing));
    }
    // "5km", "-3°C" and "50%", but not "5G".
    let number_end = w.rfind(|c: char| c.is_ascii_digit()).map_or(0, |i| i + 1);
    if let (Some((_, one, many, f)), Some(n)) = (UNITS.iter().find(|u| u.0 == &w[number_end..]), Number::new(&w[..number_end])) {
        return said(&n.of(one, many, *f));
    }
    if let (Some((_, _, many, _)), Some(p)) = (UNITS.iter().find(|u| u.0 == &w[number_end..]), pair(&w[..number_end])) {
        return said(&format!("{p} {many}"));
    }
    if let Some(n) = w.strip_prefix('#') {
        return said(&match Number::new(n) { Some(n) => format!("número {}", n.said), None => format!("hashtag {}", other(n)).trim().to_string() });
    }
    if let Some(n) = roman(w).filter(|_| w.len() > 1 || before == "siglo") {
        return said(&reign(n, &before).unwrap_or_else(|| cardinal(n)));
    }
    said(&other(w))
}

/// Money, with the sign on either side, and how many words that takes.
fn money(w: &str, next: &str) -> Option<(String, usize)> {
    let (sign, bare) = match w.strip_prefix(['-', '\u{2212}']) { Some(b) => ("-", b), None => ("", w) };
    for m in MONEY {
        let Some(n) = bare.strip_prefix(m.0).or_else(|| bare.strip_suffix(m.0)) else { continue };
        let big = n.trim_end_matches(['M', 'm', 'K', 'k', 'B']);
        let Some(number) = Number::new(&format!("{sign}{big}")) else { continue };
        let millions = match (&n[big.len()..], next) { ("M", _) => "millones", ("B", _) => "mil millones", ("K" | "k", _) => "mil", (_, "millones" | "millón" | "mil" | "billones") => next, _ => "" };
        if millions.is_empty() {
            return Some((number.of_money(m.0).unwrap_or(number.said), 1));
        }
        let millions = if number.one && millions == "millones" { "millón" } else { millions };
        let of = if millions == "mil" { "" } else { "de " };
        return Some((format!("{} {millions} {of}{}", counting(number.said, false), m.2), 1 + usize::from(millions == next)));
    }
    None
}

/// "$20-$30" and "20-30€": the money is said once, behind both numbers.
fn money_span(w: &str, next: &str) -> Option<(String, usize)> {
    let (a, b) = w.split_once(['-', '\u{2013}'])?;
    let split = |s: &str| MONEY.iter().find_map(|m| s.strip_prefix(m.0).or_else(|| s.strip_suffix(m.0)).map(|n| (m, n.to_string())));
    let (x, y) = (split(a), split(b));
    let m = x.as_ref().or(y.as_ref())?.0;
    let (x, y) = (x.unwrap_or((m, a.into())), y.unwrap_or((m, b.into())));
    let (second, used) = money(&format!("{}{}", y.0.0, y.1), next)?;
    // "$4.50-$6" and "$20-€30" need both.
    let first = match Number::new(&x.1).filter(|n| x.0.1 == y.0.1 && n.rest.len() != 2) {
        Some(n) if m.3 => counting(n.said, true).trim_end_matches(" de").to_string(),
        Some(n) => n.said,
        None => money(&format!("{}{}", x.0.0, x.1), "")?.0,
    };
    Some((format!("{first} a {second}"), used))
}

/// "Cinco euros por kilo"
fn each(price: &str, thing: &str) -> String {
    format!("{price} por {}", UNITS.iter().find(|u| u.0 == thing).map_or_else(|| other(thing), |u| u.1.to_string()))
}

/// "Felipe VI" is the sixth, and "Rocky IV" is the four.
fn reign(n: u64, before: &str) -> Option<String> {
    const KINGS: &[&str] = &["felipe", "carlos", "alfonso", "fernando", "enrique", "luis", "pablo", "juan", "pío", "jorge", "francisco"];
    match before {
        "isabel" if n < 11 => ordinal(&format!("{n}ª")),
        _ if n < 11 && KINGS.contains(&before) => ordinal(&format!("{n}º")),
        _ => None,
    }
}

/// A number with what is counted.
fn number(n: &Number, w: &str, next: &str, before: &str) -> Said {
    if let Some((_, one, many, f)) = UNITS.iter().find(|u| u.0 == next) {
        return Said(n.of(one, many, *f), 2, false);
    }
    if let Some(m) = n.of_money(next) {
        return Said(m, 2, false);
    }
    if let Some((sign, thing)) = next.split_once('/').filter(|(_, thing)| !thing.is_empty())
        && let Some(m) = n.of_money(sign)
    {
        return Said(each(&m, thing), 2, false);
    }
    let low = next.to_lowercase();
    let month = MONTHS.iter().find(|m| **m == low || (low.len() >= 3 && low.len() < 5 && m.starts_with(&low)));
    if let (Some(m), Ok(d @ 1..32)) = (month, w.parse::<u64>()) {
        return Said(format!("{} {m}", if d == 1 { "primero".into() } else { cardinal(d) }), 2, false);
    }
    let counted = is_word(next) && n.rest.is_empty() && !(n.one && LABELS.contains(&before)) && (n.one || next.to_lowercase().ends_with('s') || next == "mil");
    // "En 2021 muchos..." is a year.
    let year = w.len() == 4 && (w.starts_with("19") || w.starts_with("20"));
    Said(if counted && !year { counting(n.said.clone(), feminine(next)) } else { n.said.clone() }, 1, false)
}

/// Everything that is no number: addresses, files, short forms, and words.
fn other(w: &str) -> String {
    // Of an address only the name of the site matters, and of a path the file.
    let site = w.split_once("://").map(|(_, rest)| rest).or_else(|| w.starts_with("www.").then_some(w));
    let w = match site {
        Some(s) => s.trim_start_matches("www.").split(['/', '?', '#']).next().unwrap_or_default(),
        None if w.contains('\\') || w.starts_with('/') || w.matches('/').count() > 2 => w.trim_end_matches(['/', '\\']).rsplit(['\\', '/']).next().unwrap_or_default(),
        None => w,
    };
    let mut out: Vec<String> = Vec::new();
    // "y/o" and "Wi-Fi/Bluetooth"
    for w in w.split(['/', '|', '_', '~']) {
        let short = w.split('.').all(|p| p.chars().count() < 2);
        if short && w.contains('.') {
            out.push(piece(&w.replace('.', "")));
            continue;
        }
        let mail = w.contains('@') || w.contains('.');
        for (i, w) in w.split('@').enumerate() {
            if i > 0 {
                out.push("arroba".into());
            }
            for (i, p) in w.split('.').filter(|p| !p.is_empty()).enumerate() {
                if i > 0 {
                    out.push("punto".into());
                }
                // Names of files have lines between the words.
                if mail { out.extend(p.split('-').map(|p| piece(p))) } else { out.push(piece(p)) }
            }
        }
    }
    out.retain(|p| !p.is_empty());
    out.join(" ")
}

/// A word without marks inside: letters, digits, or both.
fn piece(w: &str) -> String {
    let known = |w: &str| WORDS.iter().any(|k| k.0 == w.to_lowercase());
    if known(w) {
        return w.to_string();
    }
    if let Some((_, long)) = SIGNS.iter().find(|s| s.0 == w) {
        return long.to_string();
    }
    if w.contains(['-', '\u{2013}', '\u{2014}', '+', '&', '=', ':']) {
        let sign = |c: char| match c { '+' => " más ", '&' => " y ", '=' => " igual a ", '\u{2014}' | '\u{2013}' | ':' => ", ", _ => " " };
        let mut out = String::new();
        let mut rest = w;
        while let Some(at) = rest.find(['-', '\u{2013}', '\u{2014}', '+', '&', '=', ':']) {
            let c = rest[at..].chars().next().unwrap_or(' ');
            out += &piece(&rest[..at]);
            out += sign(c);
            rest = &rest[at + c.len_utf8()..];
        }
        return (out + &piece(rest)).split_whitespace().collect::<Vec<_>>().join(" ").replace(" ,", ",").trim_matches([',', ' ']).to_string();
    }
    // "MP3", "PS5", "4K" and "covid19"
    let mut runs: Vec<String> = Vec::new();
    let kind = |c: char| if c.is_ascii_digit() { 0 } else if c.is_alphabetic() || c == '\'' || c == '\u{2019}' || ('\u{300}'..='\u{36F}').contains(&c) { 1 } else { 2 };
    let mut last = 2;
    for c in w.chars() {
        if kind(c) != 2 {
            match runs.last_mut() {
                Some(r) if last == kind(c) => r.push(c),
                _ => runs.push(c.to_string()),
            }
        }
        last = kind(c);
    }
    let mixed = runs.len() > 1;
    let run = |r: &String| {
        if r.starts_with(|c: char| c.is_ascii_digit()) {
            return whole(r, false);
        }
        let l: Vec<char> = r.chars().collect();
        let latin = l.iter().all(|c| LETTERS.iter().any(|k| c.to_lowercase().eq([k.0])));
        let vowels = r.to_lowercase().chars().any(|c| "aeiouyáéíóúü".contains(c));
        let capitals = l.len() > 1 && l.iter().all(|c| c.is_uppercase());
        // The end of a file has no capitals: "informe.pdf".
        let consonants = latin && !vowels && !r.to_lowercase().starts_with("mm") && r.to_lowercase() != "shh";
        match l.len() {
            1 if latin && (consonants || mixed) => letters(r),
            _ if latin && !known(r) && ((capitals && !readable(r)) || consonants || ["exe", "xlsx", "docx", "pptx", "iso", "html"].contains(&r.as_str())) => letters(r),
            _ => r.clone(),
        }
    };
    runs.iter().map(run).collect::<Vec<_>>().join(" ")
}

/// Numbers, units and signs become words.
pub fn spoken(text: &str) -> String {
    let text = crate::spoken::plain(&crate::spoken::signs(&tidy(text), true));
    let all: Vec<Word> = text.split_whitespace().map(Word::new).collect();
    let (mut out, mut i) = (String::new(), 0);
    while i < all.len() {
        let w = &all[i];
        if w.core.is_empty() {
            // "7 - 3" is a calculation, but "15 - 20" can be a span.
            let whole = |w: Option<&Word>| w.and_then(|w| Number::new(w.core)).and_then(|n| n.whole.parse::<u64>().ok());
            let last = i.checked_sub(1).and_then(|j| all.get(j)).filter(|w| w.open());
            if matches!(w.after, "-" | "\u{2013}") && whole(last).zip(whole(all.get(i + 1))).is_some_and(|(a, b)| a > b) {
                out += " menos";
                i += 1;
                continue;
            }
            // Alone between two words: a mark, a line, an arrow, or a picture.
            match w.after.chars().find(|c| ".,!?;:\u{2026}".contains(*c)) {
                Some(m) => mark(&mut out, m),
                None if w.after.contains(['-', '\u{2013}', '\u{2014}', '>', '\u{2192}', '|', '\u{2022}', '\u{B7}', '/', '(']) => mark(&mut out, ','),
                None => {}
            }
            i += 1;
            continue;
        }
        let Said(said, used, dot) = word(&all, i);
        let end = &all[(i + used.max(1) - 1).min(all.len() - 1)];
        i += used.max(1);
        if w.before.contains(['(', '[', '{', '\u{2014}', '\u{2013}']) {
            mark(&mut out, ',');
        }
        if !said.is_empty() {
            if !out.is_empty() {
                out.push(' ');
            }
            out.extend(w.before.chars().filter(|c| "¿¡".contains(*c)));
            out += &said;
        }
        let after = if dot { end.after.trim_start_matches('.') } else { end.after };
        if after.starts_with("..") {
            mark(&mut out, '\u{2026}');
        }
        for c in after.chars() {
            match c {
                '.' | ',' | '!' | '?' | ';' | ':' | '\u{2026}' => mark(&mut out, c),
                ')' | ']' | '}' | '\u{2014}' | '\u{2013}' if i < all.len() => mark(&mut out, ','),
                _ => {}
            }
        }
    }
    if out.ends_with(',') {
        out.pop();
    }
    out
}

/// One mark is enough: "¡¿Qué?!" is a question.
fn mark(out: &mut String, m: char) {
    match out.chars().next_back() {
        Some(c) if c.is_alphanumeric() || ('\u{300}'..='\u{36F}').contains(&c) => out.push(m),
        // "(sí)." is the end of the sentence, and no pause in it.
        Some(',') if m != ',' => {
            out.pop();
            out.push(m);
        }
        _ => {}
    }
}

/// Short forms and numbers with a space inside.
fn tidy(text: &str) -> String {
    // "10 000" is one number.
    let c: Vec<char> = text.chars().collect();
    let digit = |i: Option<usize>| i.and_then(|i| c.get(i)).is_some_and(char::is_ascii_digit);
    let zeros = |i: usize| (1..4).all(|k| c.get(i + k) == Some(&'0')) && !digit(Some(i + 4)) && !digit(i.checked_sub(4));
    let thin = |c: char| matches!(c, '\u{A0}' | '\u{202F}' | '\u{2009}');
    let joined = |i: usize| digit(i.checked_sub(1)) && ((thin(c[i]) && digit(Some(i + 1))) || (c[i] == ' ' && zeros(i)));
    let mut text: String = (0..c.len()).filter(|i| !joined(*i)).map(|i| if thin(c[i]) { ' ' } else { c[i] }).collect();
    for (from, to) in [
        ("a. m.", "am"), ("p. m.", "pm"), ("a. M.", "am"), ("p. M.", "pm"), ("A. M.", "am"), ("P. M.", "pm"), ("a.m.", "am"), ("p.m.", "pm"), ("A.M.", "am"), ("P.M.", "pm"), ("EE. UU.", "Estados Unidos"), ("EE.UU.", "Estados Unidos"),
        ("p. ej.", "por ejemplo"), ("P. ej.", "Por ejemplo"), ("p.ej.", "por ejemplo"), ("a. C.", "antes de Cristo"), ("d. C.", "después de Cristo"), ("a.C.", "antes de Cristo"), ("d.C.", "después de Cristo"),
    ] {
        // The dot is also the end of the sentence if nothing comes behind it, or a
        // capital letter.
        while let Some(at) = text.find(from) {
            let own = !text[..at].ends_with(char::is_alphabetic);
            let rest = &text[at + from.len()..];
            let ends = rest.is_empty() || rest.starts_with('\n') || rest.trim_start().starts_with(|c: char| c.is_uppercase() || c == '¿' || c == '¡');
            let new = format!("{}{}{}{rest}", &text[..at], if own { to } else { from.trim_end_matches('.') }, if ends || !own { "." } else { "" });
            // The word before may end in "a", and then nothing changes.
            if new.len() >= text.len() && !own {
                break;
            }
            text = new;
        }
    }
    text
}

/// These have no stress of their own: they lean on the word behind them.
const LIGHT: &[&str] = &[
    "a", "al", "ante", "aunque", "con", "cuando", "como", "de", "del", "desde", "donde", "e", "el", "en", "entre", "hacia", "hasta", "la", "las", "le", "les", "lo", "los", "me", "mi", "mis",
    "mientras", "ni", "nos", "o", "os", "para", "pero", "por", "porque", "pues", "que", "quien", "se", "si", "sin", "sobre", "su", "sus", "te", "tu", "tus", "u", "un", "y",
];

/// Names and computer words as Spanish speakers say them.
const WORDS: &[(&str, &str)] = &[
    ("youtube", "jutˈub"), ("chrome", "kɾˈom"), ("google", "ɡˈuɡel"), ("spotify", "espˈotifI"), ("whatsapp", "wˈatsap"), ("paint", "pˈAnt"), ("notepad", "nˈOtpad"), ("bluetooth", "blˈutuθ"),
    ("wi-fi", "wˈifi"), ("wifi", "wˈifi"), ("jarvis", "ʤˈaɾβis"), ("henry", "xˈɛnri"), ("autumn", "ˈɔtum"), ("windows", "wˈindoʊs"), ("microsoft", "mˈIkɾosoft"), ("facebook", "fˈAsbuk"),
    ("instagram", "ˈinstaɡɾam"), ("twitter", "twˈiteɾ"), ("tiktok", "tˈiktok"), ("netflix", "nˈetfliks"), ("amazon", "ˈamason"), ("gmail", "ʤˈimAl"), ("outlook", "ˈWtluk"),
    ("word", "wˈoɾd"), ("excel", "eksˈel"), ("powerpoint", "pˈaweɾpoInt"), ("onedrive", "wˈandɾIβ"), ("teams", "tˈims"), ("zoom", "sˈum"), ("skype", "eskˈIp"), ("discord", "dˈiskoɾd"),
    ("telegram", "tˈeleɡɾam"), ("edge", "ˈeʤ"), ("firefox", "fˈIɾfoks"), ("steam", "estˈim"), ("apple", "ˈapel"), ("iphone", "ˈIfon"), ("ipad", "ˈIpad"), ("android", "ˈandɾoɪd"),
    ("github", "ɡˈitxab"), ("chatgpt", "ʧˈat ʤˈi pˈi tˈi"), ("openai", "ˈopen ˈA ˈI"), ("claude", "klˈod"), ("ios", "ˈi ˈo ˈese"), ("macos", "mˈak ˈo ˈese"), ("online", "ˈonlIn"),
    ("software", "sˈoftweɾ"), ("hardware", "xˈaɾdweɾ"), ("email", "ˈimAl"), ("e-mail", "ˈimAl"), ("mail", "mˈAl"), ("click", "klˈik"), ("clic", "klˈik"), ("link", "lˈink"), ("web", "wˈeb"),
    ("browser", "bɾˈWseɾ"), ("router", "rˈuteɾ"), ("mouse", "mˈWs"), ("smartphone", "esmˈaɾtfon"), ("streaming", "estɾˈimin"), ("byte", "bˈIt"), ("bytes", "bˈIts"), ("kilobyte", "kiloβˈIt"),
    ("kilobytes", "kiloβˈIts"), ("megabyte", "meɣaβˈIt"), ("megabytes", "meɣaβˈIts"), ("gigabyte", "ɡiɣaβˈIt"), ("gigabytes", "ɡiɣaβˈIts"), ("terabyte", "teɾaβˈIt"),
    ("terabytes", "teɾaβˈIts"), ("update", "ˈapdAt"), ("updates", "ˈapdAts"), ("password", "pˈaswoɾd"), ("studio", "estˈuðjo"), ("code", "kˈOd"), ("firewall", "fˈIɾwol"),
    ("keyboard", "kˈiboɾd"), ("jazz", "ʤˈas"), ("rock", "rˈok"), ("hello", "xˈelO"), ("ctrl", "kontɾˈol"), ("dropbox", "dɾˈopboks"), ("photoshop", "fˈotoʃop"), ("linkedin", "lˈinkedin"),
    ("reddit", "ɹˈedit"), ("shakira", "ʃakˈiɾa"), ("twitch", "twˈiʧ"), ("slack", "eslˈak"), ("notion", "nˈoʃon"), ("safari", "safˈaɾi"), ("siri", "sˈiɾi"), ("nvidia", "embˈiðja"), ("playstation", "plAstˈAʃon"),
    ("xbox", "ˈeksboks"), ("minecraft", "mˈAnkɾaft"), ("fortnite", "fˈoɾnIt"), ("disney", "dˈisni"), ("prime", "pɾˈIm"), ("play", "plˈA"), ("store", "estˈoɾ"), ("laptop", "lˈaptop"),
    ("tablet", "tˈaβlet"), ("app", "ˈap"), ("apps", "ˈaps"), ("screenshot", "eskɾˈinʃot"), ("playlist", "plˈAlist"), ("podcast", "pˈodkast"), ("podcasts", "pˈodkasts"), ("backup", "bakˈap"),
    ("login", "lˈoɡin"), ("spam", "espˈam"), ("stop", "estˈop"), ("whisky", "wˈiski"), ("show", "ʃˈow"), ("copilot", "kopˈIlot"), ("gemini", "ʤˈemini"),
];

/// The words with their phonemes, in the letters that Kokoro knows.
pub fn sounds(text: &str) -> Vec<Sound> {
    let c: Vec<char> = text.chars().collect();
    let letter = |i: usize| c.get(i).is_some_and(|c| c.is_alphanumeric() || ('\u{300}'..='\u{36F}').contains(c));
    let (mut out, mut i) = (Vec::<Sound>::new(), 0);
    while i < c.len() {
        if c[i].is_whitespace() {
            match out.last_mut() {
                Some(last) => last.whitespace = true,
                None => out.push(Sound { whitespace: true, ..Default::default() }),
            }
            i += 1;
            continue;
        }
        let from = i;
        while letter(i) || (i > from && "'\u{2019}-".contains(c[i.min(c.len() - 1)]) && i < c.len() && letter(i + 1)) {
            i += 1;
        }
        if i == from {
            let phonemes = match c[i] {
                m if ";:,.!?\u{2026}\u{2014}()".contains(m) => m.to_string(),
                '\u{2013}' => "\u{2014}".into(),
                _ => String::new(),
            };
            out.push(Sound { text: c[i].to_string(), phonemes, whitespace: false });
            i += 1;
            continue;
        }
        let word: String = c[from..i].iter().collect();
        out.push(Sound { phonemes: pronounce(&word, false), text: word, whitespace: false });
    }
    // The last word of a sentence is never light: "¿Para qué? Para mí."
    for i in 0..out.len() {
        let ends = out.get(i + 1).is_none_or(|n| ".,!?;:\u{2026}".contains(n.text.as_str()));
        if ends && out[i].text.starts_with(char::is_alphabetic) && !out[i].phonemes.contains('ˈ') {
            out[i].phonemes = pronounce(&out[i].text, true);
        }
    }
    out
}

/// The phonemes of one word. `heavy`: with stress, whichever word it is.
fn pronounce(word: &str, heavy: bool) -> String {
    let low = join(&word.to_lowercase());
    if let Some((_, p)) = WORDS.iter().find(|w| w.0 == low) {
        return p.to_string();
    }
    if low.contains(['-', '\'', '\u{2019}']) && !low.chars().any(|c| c.is_ascii_digit()) && foreign(&low.replace(['-', '\'', '\u{2019}'], "")) {
        return english(&low);
    }
    if low.contains(['-', '\'', '\u{2019}']) {
        return low.split(['-', '\'', '\u{2019}']).map(|w| pronounce(w, heavy)).filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" ");
    }
    if low.chars().any(|c| c.is_ascii_digit()) {
        return piece(&low).split_whitespace().filter(|w| !w.chars().any(|c| c.is_ascii_digit())).map(|w| pronounce(w, true)).collect::<Vec<_>>().join(" ");
    }
    if foreign(&low) {
        let p = english(&low);
        if !p.is_empty() {
            return p;
        }
    }
    read(&low, heavy || !LIGHT.contains(&low.as_str()))
}

/// Letters whose accent is a character of its own become one again.
fn join(w: &str) -> String {
    let mut out = String::new();
    for c in w.chars() {
        let both = match (out.chars().next_back(), c) {
            (Some('a'), '\u{301}') => 'á',
            (Some('e'), '\u{301}') => 'é',
            (Some('i'), '\u{301}') => 'í',
            (Some('o'), '\u{301}') => 'ó',
            (Some('u'), '\u{301}') => 'ú',
            (Some('n'), '\u{303}') => 'ñ',
            (Some('u'), '\u{308}') => 'ü',
            (_, '\u{300}'..='\u{36F}') => continue,
            _ => {
                out.push(c);
                continue;
            }
        };
        out.pop();
        out.push(both);
    }
    out
}

/// Whether a word is written as no Spanish one is: "spreadsheet", "night".
fn foreign(w: &str) -> bool {
    if w.len() < 3 || !w.bytes().all(|c| c.is_ascii_lowercase()) || w.starts_with("kilo") {
        return false;
    }
    // They came from elsewhere, and are read like the others by now.
    const HOME: &[&str] = &[
        "club", "clubs", "chef", "bistec", "zinc", "robot", "robots", "chat", "chats", "bit", "bits", "test", "internet", "kit", "set", "debut", "complot", "tictac", "frac", "boicot", "argot", "vermut", "mamut", "chalet", "carnet", "ballet", "bufet", "pop", "rap",
        "blog", "zigzag", "anorak", "vals", "rock", "karaoke", "karate", "nokia", "tokio", "vikingo", "sandwich", "record", "bloc", "lic", "cómic", "comic", "comics", "confort", "biceps", "triceps", "forceps", "golf", "surf", "wasap", "wasaps",
    ];
    if HOME.contains(&w) {
        return false;
    }
    const PARTS: &[&str] = &[
        "sh", "th", "ck", "oo", "ee", "ph", "tt", "pp", "ss", "ff", "mm", "gg", "dd", "bb", "zz", "gh", "kn", "ou", "eam", "each", "eak", "earch", "tch", "dg", "sk", "ym", "yp", "yst", "feed", "need",
    ];
    // "leer", "coordinar" and "estadounidense" are Spanish.
    let own = |p: &str| match p {
        "ee" => ["eer", "eem", "eed", "reen", "reel", "rees", "lees", "leen", "seen"].iter().any(|o| w.contains(o)),
        "oo" => ["coop", "coor", "zoo", "loor"].iter().any(|o| w.contains(o)),
        "ou" => w.contains("doun"),
        _ => false,
    };
    if PARTS.iter().any(|p| w.contains(p) && !own(p)) {
        return true;
    }
    let l: Vec<char> = w.chars().collect();
    let vowel = |c: char| "aeiouy".contains(c);
    let start = l[0] == 's' && !vowel(l[1]) && !matches!(l[1], 'r');
    let (last, before) = (l[l.len() - 1], l[l.len() - 2]);
    let end = !vowel(last) && (!"nslrdzxjm".contains(last) || !vowel(before) && !(last == 's' && "aeiou".contains(before)));
    start || end || (last == 'y' && !vowel(before)) || w.contains('w') || (w.contains('k') && !w.starts_with("k"))
}

/// An English word in the mouth of somebody who speaks Spanish: "settings" is
/// "sétins". A sudden change to the sounds of English is harder to understand.
fn english(w: &str) -> String {
    const SAME: &[(&str, &str)] = &[
        ("ɜɹ", "eɾ"), ("əɹ", "eɾ"), ("ɚ", "eɾ"), ("ŋz", "ns"), ("ᵊ", "e"), ("T", "t"), ("ɪ", "i"), ("ᵻ", "i"), ("ɛ", "e"), ("ɜ", "e"), ("æ", "a"), ("ʌ", "a"), ("ɐ", "a"), ("ɑ", "o"), ("ɒ", "o"), ("ɔ", "o"), ("ʊ", "u"),
        ("Y", "oɪ"), ("Q", "O"), ("ː", ""), ("ˌ", ""), ("ʔ", "t"), ("z", "s"), ("v", "β"), ("ʒ", "ʃ"), ("h", "x"), ("θ", "t"), ("ð", "d"),
    ];
    let one = |p: String| {
        let mut p = SAME.iter().fold(p, |p, (from, to)| p.replace(from, to));
        for (end, own) in [("ŋ", "n"), ("ə", "a")] {
            if let Some(root) = p.strip_suffix(end) {
                p = format!("{root}{own}");
            }
        }
        let mut p = p.replace('ə', "e");
        if let Some(rest) = p.strip_prefix('ɹ') {
            p = format!("r{rest}");
        }
        // Nobody begins with "st": it is "estart".
        if p.starts_with('s') && p.chars().nth(1).is_some_and(|c| "ptkmnlfɡbd".contains(c)) {
            p = format!("e{p}");
        }
        p.replace('ɹ', "ɾ")
    };
    super::english_sounds(w).into_iter().map(|s| one(s.phonemes)).filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" ")
}

/// A Spanish word, letter by letter.
fn read(w: &str, stressed: bool) -> String {
    // "rápidamente" has two: that of "rápida", and that of "mente".
    if let Some(root) = w.strip_suffix("mente").filter(|r| r.chars().count() > 3 && r.ends_with(['a', 'e', 'l', 'r', 'z', 's', 'n']) && r.chars().filter(|c| "aeiouáéíóú".contains(*c)).count() > 1) {
        return format!("{}mˈente", read(root, true).replace('ˈ', "ˌ"));
    }
    let l: Vec<(char, bool)> = w.chars().filter_map(|c| Some(match c {
        'á' => ('a', true),
        'é' => ('e', true),
        'í' => ('i', true),
        'ó' => ('o', true),
        'ú' => ('u', true),
        'à' | 'â' | 'ä' | 'ã' | 'å' => ('a', false),
        'è' | 'ê' | 'ë' => ('e', false),
        'ì' | 'î' | 'ï' => ('i', false),
        'ò' | 'ô' | 'ö' | 'õ' | 'ø' => ('o', false),
        'ù' | 'û' => ('u', false),
        'ç' => ('z', false),
        'a'..='z' | 'ñ' | 'ü' => (c, false),
        _ => return None,
    })).collect();
    let at = |i: usize| l.get(i).map_or(' ', |c| c.0);
    let vowel = |i: usize| "aeiouü".contains(at(i));
    // This letter is an "i": "y", "muy" and "Nancy", but not "ya".
    let as_i = |i: usize| at(i) == 'y' && !vowel(i + 1);
    let weak = |i: usize| (matches!(at(i), 'i' | 'u' | 'ü') && !l[i].1) || as_i(i);
    let sung = |i: usize| vowel(i) || as_i(i);
    let mexican = ["méxic", "mexic", "texas", "texan", "oaxac"].iter().any(|x| w.contains(x));
    let (mut out, mut centres, mut accent) = (String::new(), Vec::<usize>::new(), None);
    let mut i = 0;
    while i < l.len() {
        let (c, n) = (at(i), at(i + 1));
        let first = i == 0;
        let before = if first { ' ' } else { at(i - 1) };
        if sung(i) {
            // "i" and "u" before another vowel are short: "bien", "agua".
            if weak(i) && sung(i + 1) && !(n == c) && !(as_i(i + 1) && i + 2 < l.len()) {
                out.push(if c == 'u' || c == 'ü' { 'w' } else { 'j' });
                i += 1;
                if !sung(i) {
                    continue;
                }
            }
            let (c, accented) = l[i];
            if accented {
                accent = Some(centres.len());
            }
            centres.push(out.len());
            let glide = sung(i + 1) && weak(i + 1) && !sung(i + 2) && !matches!(c, 'i' | 'y' | 'u' | 'ü');
            let i_like = at(i + 1) != 'u' && at(i + 1) != 'ü';
            let sound = match (c, glide, i_like) {
                ('a', true, true) => "I",
                ('a', true, false) => "W",
                ('e', true, true) => "A",
                ('e', true, false) => "eʊ",
                ('o', true, true) => "oɪ",
                ('o', true, false) => "O",
                ('y', ..) => "i",
                ('ü', ..) => "u",
                ('a', ..) => "a",
                ('e', ..) => "e",
                ('i', ..) => "i",
                ('o', ..) => "o",
                _ => "u",
            };
            out += sound;
            i += 1 + usize::from(glide);
            continue;
        }
        let front = matches!(n, 'e' | 'i' | 'y');
        // Behind a vowel, "b", "d" and "g" are soft, and behind "n" they are not.
        let hard = first || matches!(before, 'n' | 'm');
        let mut used = 1;
        let sound = match c {
            'b' | 'v' => if hard { "b" } else { "β" },
            'c' if n == 'h' => { used = 2; "ʧ" }
            'c' if n == 'c' && matches!(at(i + 2), 'e' | 'i') => { used = 2; "kθ" }
            'c' if front => "θ",
            'c' if n == 'k' || n == 'c' => { used = 2; "k" }
            'c' | 'k' => "k",
            'd' => if hard || before == 'l' { "d" } else { "ð" },
            'f' => "f",
            'g' if front => "x",
            'g' if n == 'u' && matches!(at(i + 2), 'e' | 'i') => { used = 2; if hard { "ɡ" } else { "ɣ" } }
            'g' => if hard { "ɡ" } else { "ɣ" },
            'h' => "",
            'j' => "x",
            'l' if n == 'l' => { used = 2; if i + 2 < l.len() { "ʎ" } else { "l" } }
            'l' => "l",
            'm' => "m",
            'n' => match n { 'b' | 'v' | 'p' | 'm' => "m", 'c' | 'k' | 'q' | 'g' | 'j' if !(n == 'c' && matches!(at(i + 2), 'e' | 'i' | 'h')) => "ŋ", _ => "n" },
            'ñ' => "ɲ",
            'p' if n == 'h' => { used = 2; "f" }
            'p' if first && n == 's' => "",
            'p' => "p",
            'q' if n == 'u' => { used = 2; if matches!(at(i + 2), 'e' | 'i') { "k" } else { "kw" } }
            'q' => "k",
            // Twice as long. Otherwise "zorro" is heard as "Zoro".
            'r' if n == 'r' => { used = 2; "rr" }
            'r' => if first || matches!(before, 'n' | 'l' | 's') { "r" } else { "ɾ" },
            's' if n == 'h' => { used = 2; "ʃ" }
            's' if n == 's' => { used = 2; "s" }
            // "escena" has one sound there.
            's' if n == 'c' && matches!(at(i + 2), 'e' | 'i') => { used = 2; "sθ" }
            's' => "s",
            't' if n == 'z' => { used = 2; "ʦ" }
            't' if n == 't' || n == 'h' => { used = 2; "t" }
            't' => "t",
            'w' => "w",
            'x' if mexican => "x",
            'x' if first => "s",
            'x' => "ks",
            'y' => "ʝ",
            'z' => { if n == 'z' { used = 2 }; "θ" }
            _ => "",
        };
        out += sound;
        i += used;
    }
    if centres.is_empty() || !stressed {
        return latin(&out);
    }
    // Without an accent it is the last but one, or the last if the word ends in a
    // consonant other than "n" and "s".
    let end = at(l.len() - 1);
    let open = vowel(l.len() - 1) || matches!(end, 'n' | 's') || (end == 'y' && l.len() > 1 && !vowel(l.len() - 2));
    let place = accent.unwrap_or(if open { centres.len().saturating_sub(2) } else { centres.len() - 1 });
    out.insert(centres[place.min(centres.len() - 1)], 'ˈ');
    latin(&out)
}

/// From the sounds of Castile to those of Latin America.
fn latin(p: &str) -> String {
    p.replace('ʎ', "ʝ").replace("sθ", "s").replace('θ', "s")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_what_is_meant() {
        for (written, said) in [
            ("Son las 4:30.", "Son las cuatro y media."),
            ("A las 16h30, o a las 9:05 PM.", "A las dieciséis treinta, o a las nueve y cinco de la noche."),
            ("La cita es a las 8 a. m. El tren sale a las 16:00 h.", "La cita es a las ocho de la mañana. El tren sale a las dieciséis horas."),
            ("Hoy es 27/12/2026, y el 1 de mayo es fiesta.", "Hoy es veintisiete de diciembre de dos mil veintiséis, y el primero de mayo es fiesta."),
            ("Hay 21 archivos, 1 carpeta, 21 fotos y 200 páginas.", "Hay veintiún archivos, una carpeta, veintiuna fotos y doscientas páginas."),
            ("Son 1.234.567 personas y 3.000.000 habitantes.", "Son un millón doscientas treinta y cuatro mil quinientas sesenta y siete personas y tres millones de habitantes."),
            ("Cuesta $4.50, 12 € o 1.299,99 €.", "Cuesta cuatro dólares con cincuenta centavos, doce euros o mil doscientos noventa y nueve euros con noventa y nueve céntimos."),
            ("El 50 % de 2,5 km a 80 km/h", "El cincuenta por ciento de dos coma cinco kilómetros a ochenta kilómetros por hora"),
            ("-5 °C, 1 GB y 3,14", "menos cinco grados, un gigabyte y tres coma catorce"),
            ("Abro youtube.com e informe.pdf.", "Abro youtube punto com e informe punto pe dé efe."),
            ("Escribe a ana@gmail.com o ve a https://www.example.com/a/b?c=1", "Escribe a ana arroba gmail punto com o ve a example punto com"),
            ("Tu PC tiene un USB, y la ONU usa IA.", "Tu pe ce tiene un ú ese be, y la ONU usa í á."),
            ("El Sr. Pérez vive en EE. UU. desde 1998.", "El señor Pérez vive en Estados Unidos desde mil novecientos noventa y ocho."),
            ("Pan, leche, etc.", "Pan, leche, etcétera."),
            ("El siglo XXI y Felipe VI", "El siglo veintiuno y Felipe sexto"),
            ("Es el 1.º, la 2ª, el 3er intento y el 4to.", "Es el primero, la segunda, el tercer intento y el cuarto."),
            ("Configuración > Bluetooth (activado) & sonido", "Configuración, Bluetooth, activado, y sonido"),
            ("**Lista:**\n- Pan\n- Leche", "Lista: Pan. Leche"),
            ("5 + 3 = 8, 10-15 minutos, 1920x1080", "cinco más tres igual a ocho, diez a quince minutos, mil novecientos veinte por mil ochenta"),
            ("¡Listo! 😀 ¿Algo más?", "¡Listo! ¿Algo más?"),
            ("Guardado en C:\\Usuarios\\ana\\foto.png", "Guardado en foto punto pe ene ge"),
            ("La versión 1.2.3 usa 5G y MP3", "La versión uno punto dos punto tres usa cinco ge y eme pe tres"),
            ("$5 millones y €2B", "cinco millones de dólares y dos mil millones de euros"),
            ("Llama al 612345678 en 2021 muchas veces.", "Llama al seis uno dos tres cuatro cinco seis siete ocho en dos mil veintiuno muchas veces."),
            ("El 18º piso, 3 B", "El decimoctavo piso, tres be"),
            ("Tengo 1 mensaje, 1 de cada 3, y 10 000 km.", "Tengo un mensaje, uno de cada tres, y diez mil kilómetros."),
            ("De 10:30-11:30, llama al 555-1234.", "De diez y media a once y media, llama al cinco cinco cinco uno dos tres cuatro."),
            ("J. K. Rowling vs. el Dr. No, $0.99", "jota ka Rowling versus el doctor No, noventa y nueve centavos"),
            ("Usa 1/2 taza, el 27 de dic. no.", "Usa media taza, el veintisiete de diciembre no."),
            ("El agua de mar. Son las 13:05 y la 1:00.", "El agua de mar. Son las trece cero cinco y la una."),
            ("", ""), ("...", ""), ("😀", ""),
        ] {
            assert_eq!(spoken(written), said, "{written}");
        }
    }

    #[test]
    fn says_money_and_calculations() {
        for (written, said) in [
            ("₹1,00,000 y ₹12,34,567", "cien mil rupias y un millón doscientas treinta y cuatro mil quinientas sesenta y siete rupias"),
            ("₹1,00,000.50, $12,345, 1,2,3, 1.10.100", "cien mil rupias con cincuenta paisas, doce mil trescientos cuarenta y cinco dólares, uno punto dos punto tres, uno punto diez punto cien"),
            ("–5 °C", "menos cinco grados"), ("Saldo: -$500.50, €-20 (-£2)", "Saldo: menos quinientos dólares con cincuenta centavos, menos veinte euros, menos dos libras"),
            ("- 5 manzanas", "cinco manzanas"),
            ("Manzanas a 2,50€/kg.", "Manzanas a dos euros con cincuenta céntimos por kilo."), ("a 5€/kg", "a cinco euros por kilo"), ("a 5 €/kg.", "a cinco euros por kilo."),
            ("Alquiler 900€/mes", "Alquiler novecientos euros por mes"), ("$20/mes", "veinte dólares por mes"), ("$2M/h, 80 km/h, y/o", "dos millones de dólares por hora, ochenta kilómetros por hora, y o"),
            ("Precio: $20-$30", "Precio: veinte a treinta dólares"), ("Precio: 20€-30€", "Precio: veinte a treinta euros"),
            ("$20-30, 20–30€, £200-£300, $1.000.000-$2.000.000, 20€-30€/noche", "veinte a treinta dólares, veinte a treinta euros, doscientas a trescientas libras, un millón a dos millones de dólares, veinte a treinta euros por noche"),
            ("$4.50-$6, $5-10M, $1-2 millones", "cuatro dólares con cincuenta centavos a seis dólares, cinco a diez millones de dólares, uno a dos millones de dólares"),
            ("7 - 3 = 4", "siete menos tres igual a cuatro"), ("10 / 2 = 5", "diez entre dos igual a cinco"), ("5 * 3 = 15", "cinco por tres igual a quince"),
            ("7-3=4, 5*3=15, 10/2=5", "siete menos tres igual a cuatro, cinco por tres igual a quince, diez entre dos igual a cinco"), ("7 – 3 es 4", "siete menos tres es cuatro"),
            // Spans, days and parts are no calculation.
            ("15 - 20 minutos, 2019 - 2021, 9:00 - 17:00, 3-5, 2/5", "quince, veinte minutos, dos mil diecinueve, dos mil veintiuno, nueve, diecisiete horas, tres a cinco, dos sobre cinco"),
        ] {
            assert_eq!(spoken(written), said, "{written}");
        }
    }

    #[test]
    fn counts() {
        for (n, said) in [
            (0, "cero"), (16, "dieciséis"), (31, "treinta y uno"), (100, "cien"), (101, "ciento uno"), (555, "quinientos cincuenta y cinco"), (1000, "mil"), (21_000, "veintiún mil"), (1_000_000, "un millón"),
            (2_000_001, "dos millones uno"), (1_000_000_000, "mil millones"), (3_200_000_000, "tres mil doscientos millones"),
        ] {
            assert_eq!(cardinal(n), said);
        }
        assert_eq!([roman("XXI"), roman("IV"), roman("IX"), roman("XIX"), roman("CD")], [Some(21), Some(4), Some(9), Some(19), None]);
    }

    fn phonemes(text: &str) -> String {
        sounds(text).iter().map(|s| s.phonemes.clone() + if s.whitespace { " " } else { "" }).collect()
    }

    #[test]
    fn reads_words() {
        for (text, said) in [
            ("Hola, ¿cómo estás?", "ˈola, kˈomo estˈas?"), ("la guitarra roja", "la ɡitˈarra rˈoxa"), ("pingüino", "piŋɡwˈino"), ("ciudad", "sjuðˈað"), ("La llave y el niño", "la ʝˈaβe i el nˈiɲo"),
            ("bueno", "bwˈeno"), ("muy bien", "mwˈi bjˈen"), ("aire, causa, reina, hoy", "ˈIɾe, kˈWsa, rˈAna, ˈoɪ"), ("había", "aβˈia"), ("país", "paˈis"), ("rápidamente", "rˌapiðamˈente"), ("México", "mˈexiko"),
            ("examen extra", "eksˈamen ˈekstɾa"), ("un hueso", "un wˈeso"), ("acción", "aksjˈon"), ("escena", "esˈena"), ("honrado", "onrˈaðo"), ("alrededor", "alreðeðˈoɾ"), ("¿Para qué?", "paɾa kˈe?"), ("chico", "ʧˈiko"),
            ("Uruguay", "uɾuɣwˈI"), ("envío", "embˈio"), ("banco", "bˈaŋko"), ("queso", "kˈeso"), ("sé que se va", "sˈe ke se bˈa"), ("yo", "ʝˈo"), ("cafe\u{301}", "kafˈe"), ("vergüenza", "beɾɣwˈensa"),
        ] {
            assert_eq!(phonemes(text), said, "{text}");
        }
        // English words come with sounds that are known in Spanish.
        for (text, said) in [("Abro YouTube", "ˈaβɾo jutˈub"), ("settings", "sˈetins"), ("Wi-Fi", "wˈifi")] {
            assert_eq!(phonemes(text), said, "{text}");
        }
    }

    #[test]
    fn knows_english_words() {
        let words = |s: &'static str, yes: bool| s.split_whitespace().filter(|w| foreign(w) != yes).collect::<Vec<_>>();
        let english = "spreadsheet night book settings download firewall startup github party windows notebook screenshot desktop playlist thunderbird slack stream meeting search speed weather keyboard update";
        let spanish = "crear leer creer poseer área asamblea rey ley hay estoy ayuda ayer mayo playa ensayo proyecto trayecto reloj club usted verdad feliz mes tres además lunes virus crisis dos entonces instante transporte construir abstracto \
            obstáculo kilo álbum zoológico cooperar coordinar idea ideas línea océano real ideal teatro pasear deseas pelea leemos empleado empleo sea sean vea aéreo oeste poeta cruel cliente viaje chat bar bien quien paz luz red pared actitud \
            examen texto taxi sexto exacto gracias bíceps innovar connotación perenne ennegrecer acceso lección diccionario ascensor sistema símbolo tipo típico olimpo tempo hipnosis psicología neumonía ritmo atmósfera aritmética asma mismo isla \
            israel desde esbelto arroyo leyes reyes bueyes convoy muy jersey yate proveedor creencia estadounidense sur sol mil gas plan sin también ningún algún joven orden control motor color hotel";
        assert_eq!((words(english, true), words(spanish, false)), (vec!["update"], vec![]));
    }

    /// Whatever somebody writes: no panic, only letters that Kokoro knows, and the
    /// sounds together are the text.
    #[test]
    fn takes_any_text() {
        const KNOWN: &str = ";:,.!?\u{2014}\u{2026}\"()\u{201C}\u{201D} \u{303}ʣʥʦʨᵝꭧAIOQSTWYᵊabcdefhijklmnopqrstuvwxyzɑɐɒæβɔɕçɖðʤəɚɛɜɟɡɥɨɪʝɯɰŋɳɲɴøɸθœɹɾɻʁɽʂʃʈʧʊʋʌɣɤχʎʒʔˈˌːʰʲ↓→↗↘ᵻ";
        const PIECES: &[&str] = &[
            "a", "b", "c", "e", "h", "i", "u", "y", "q", "g", "gü", "ü", "ñ", "Á", "é", "í", "x", "LL", "rr", "Z", "ß", "İ", "ﬁ", "0", "1", "7", "20", "100", "99999999999999999999", ".", ",", ":", ";", "-", "\u{2212}", "/", "\\", "@", "#", "&", "+", "=", "%", "°", "º", "ª", "°C", "$", "€", "₹",
            "(", ")", "¿", "¡", "?", "!", "\u{2026}", "\u{2014}", "'", "\u{2019}", "\"", "«", "~", "|", "_", "*", " ", " ", " ", " ", "\n", "\t", "\u{A0}", "\u{301}", "\u{303}", "\u{200D}", "😀", "👨\u{200D}👩", "न", "ਪ", "Ж", "中", "km", "h", "am", "p. m.", "a. m.", "p.m.", "EE. UU.", "uno", "mente", "Sr.",
            "etc.", "dic", "XXI", "USB", "www.", "http://", "](", "[", "x", ".com", "1.º", "4:30", "27/12", "1/2", "US$", "-5", "millones", "II",
        ];
        let mut seed = 7u64;
        let mut random = |n: usize| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as usize % n
        };
        for _ in 0..2_000 {
            let text: String = (0..random(14)).map(|_| PIECES[random(PIECES.len())]).collect();
            let said = spoken(&text);
            for t in [&text, &said] {
                let all = sounds(t);
                let again: String = all.iter().map(|s| s.text.clone() + if s.whitespace { " " } else { "" }).collect();
                let single = t.split_whitespace().collect::<Vec<_>>().join(" ");
                assert_eq!(again.split_whitespace().collect::<Vec<_>>().join(" "), single);
                assert!(t != &single || again == single, "{t:?}");
                let strange: String = all.iter().flat_map(|s| s.phonemes.chars()).filter(|c| !KNOWN.contains(*c)).collect();
                assert!(strange.is_empty(), "{t:?}: {strange}");
            }
            assert!(!said.chars().any(|c| c.is_ascii_digit()), "{text:?}: {said:?}");
        }
    }
}
