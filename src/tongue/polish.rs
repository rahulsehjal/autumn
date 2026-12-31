//! Small words that depend on what stands next to them: "une heure" and "deux
//! heures", "es la una" and "son las dos". The list of phrases cannot know them.
use super::Tongue;

const FRENCH_CLOCK: &str = "Mon horloge indique ";
const SPANISH_CLOCK: &str = "A ver: ";
const MOIS: &[&str] = &["janvier", "f\u{E9}vrier", "mars", "avril", "mai", "juin", "juillet", "ao\u{FB}t", "septembre", "octobre", "novembre", "d\u{E9}cembre"];

/// A text of the list, with the right small words.
pub fn polish(t: Tongue, text: String) -> String {
    match t {
        Tongue::Spanish => spanish(text),
        Tongue::French => french(text),
        // Two in the night is no morning, and four is no noon.
        Tongue::Hindi => hours(text, ["\u{938}\u{941}\u{92C}\u{939} \u{915}\u{947}", "\u{930}\u{93E}\u{924} \u{915}\u{947}", "\u{926}\u{94B}\u{92A}\u{939}\u{930} \u{915}\u{947}", "\u{936}\u{93E}\u{92E} \u{915}\u{947}"], ["\u{92C}\u{93E}\u{930}\u{939}", "\u{90F}\u{915}", "\u{926}\u{94B}", "\u{924}\u{940}\u{928}"], "\u{91A}\u{93E}\u{930}"),
        Tongue::Punjabi => hours(text, ["\u{A38}\u{A35}\u{A47}\u{A30} \u{A26}\u{A47}", "\u{A30}\u{A3E}\u{A24} \u{A26}\u{A47}", "\u{A26}\u{A41}\u{A2A}\u{A39}\u{A3F}\u{A30} \u{A26}\u{A47}", "\u{A38}\u{A3C}\u{A3E}\u{A2E} \u{A26}\u{A47}"], ["\u{A2C}\u{A3E}\u{A30}\u{A3E}\u{A02}", "\u{A07}\u{A71}\u{A15}", "\u{A26}\u{A4B}", "\u{A24}\u{A3F}\u{A70}\u{A28}"], "\u{A1A}\u{A3E}\u{A30}"),
        Tongue::English => text,
    }
}

/// `parts` are the morning, the night, the afternoon and the evening.
fn hours(mut s: String, parts: [&str; 4], early: [&str; 4], four: &str) -> String {
    // Something like "two o'clock" or "past two", and not two of anything.
    for clock in ["\u{92C}\u{91C}", "\u{A35}\u{A1C}", "\u{A35}\u{A71}\u{A1C}"] {
        for n in early {
            s = s.replace(&format!("{} {n} {clock}", parts[0]), &format!("{} {n} {clock}", parts[1]));
        }
        s = s.replace(&format!("{} {four} {clock}", parts[2]), &format!("{} {four} {clock}", parts[3]));
    }
    s
}

fn spanish(mut s: String) -> String {
    for (from, to) in [
        ("las una ", "la una "), (" y una de la ", " y uno de la "), ("de una minutos", "de un minuto"), ("de una horas", "de una hora"), ("de una segundos", "de un segundo"),
        ("veintiuno minutos", "veinti\u{FA}n minutos"), ("veintiuno segundos", "veinti\u{FA}n segundos"), (" y uno minutos", " y un minutos"), (" y uno segundos", " y un segundos"), ("a mediod\u{ED}a", "al mediod\u{ED}a"),
    ] {
        put(&mut s, from, to, |_| true);
    }
    lead(s, SPANISH_CLOCK, |rest| if rest.starts_with("las ") { "Son " } else if year(rest) { "Estamos en " } else { "Es " })
}

fn french(mut s: String) -> String {
    // "Vingt et une heures" are many.
    let one = |before: &str| !before.ends_with("et ");
    for (from, to) in [("une heures", "une heure"), ("une minutes", "une minute"), ("une secondes", "une seconde")] {
        put(&mut s, from, to, one);
    }
    for (from, to) in [("de une ", "d'une "), ("douze heures du matin", "minuit"), ("douze heures de l'apr\u{E8}s-midi", "midi")] {
        put(&mut s, from, to, |_| true);
    }
    // "Douze heures cinq du matin" is five past midnight.
    for (part, name) in [(" du matin", "minuit "), (" de l'apr\u{E8}s-midi", "midi ")] {
        if let Some(at) = s.find("douze heures ")
            && let Some(end) = s[at..].find(part).map(|n| at + n)
            && !s[at..end].contains(['.', ','])
        {
            s = format!("{}{name}{}{}", &s[..at], &s[at + "douze heures ".len()..end], &s[end + part.len()..]);
        }
    }
    for m in MOIS {
        put(&mut s, &format!(" 1 {m}"), &format!(" 1er {m}"), |_| true);
    }
    let clock = |rest: &str| ["heure", "midi", "minuit"].iter().any(|w| rest.split('.').next().is_some_and(|r| r.contains(w)));
    lead(s, FRENCH_CLOCK, |rest| if clock(rest) { "Il est " } else if year(rest) { "Nous sommes en " } else if rest.starts_with("le ") { "Nous sommes " } else { "Nous sommes le " })
}

/// "2026."
fn year(rest: &str) -> bool {
    rest.len() >= 4 && rest.bytes().take(4).all(|b| b.is_ascii_digit())
}

/// Another beginning, which depends on what follows.
fn lead(s: String, old: &str, new: impl Fn(&str) -> &'static str) -> String {
    let Some(at) = s.find(old) else { return s };
    let rest = &s[at + old.len()..];
    format!("{}{}{rest}", &s[..at], new(rest))
}

/// Replace whole words, if what stands before them is right.
fn put(s: &mut String, from: &str, to: &str, fits: impl Fn(&str) -> bool) {
    let mut start = 0;
    while let Some(at) = s.get(start..).and_then(|r| r.find(from)).map(|n| start + n) {
        let (before, after) = (&s[..at], &s[at + from.len()..]);
        let whole = (from.starts_with(' ') || !before.ends_with(char::is_alphanumeric)) && (from.ends_with(' ') || !after.starts_with(char::is_alphanumeric));
        if whole && fits(before) {
            s.replace_range(at..at + from.len(), to);
            start = at + to.len();
        } else {
            start = at + from.len();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_the_small_words_right() {
        for (t, from, to) in [
            (Tongue::Spanish, "A ver: las una y cinco de la tarde.", "Es la una y cinco de la tarde."),
            (Tongue::Spanish, "A ver: las siete y una de la noche.", "Son las siete y uno de la noche."),
            (Tongue::Spanish, "A ver: domingo, 27 de diciembre.", "Es domingo, 27 de diciembre."),
            (Tongue::Spanish, "A ver: 2026.", "Estamos en 2026."),
            (Tongue::Spanish, "Tu temporizador de una minutos ya son\u{F3}.", "Tu temporizador de un minuto ya son\u{F3}."),
            (Tongue::Spanish, "temporizador de veintiuno minutos", "temporizador de veinti\u{FA}n minutos"),
            (Tongue::French, "Bonjour. Mon horloge indique une heures cinq du matin.", "Bonjour. Il est une heure cinq du matin."),
            (Tongue::French, "Mon horloge indique douze heures cinq du matin.", "Il est minuit cinq."),
            (Tongue::French, "Mon horloge indique douze heures trente de l'apr\u{E8}s-midi.", "Il est midi trente."),
            (Tongue::French, "Mon horloge indique vendredi 1 janvier.", "Nous sommes le vendredi 1er janvier."),
            (Tongue::French, "Mon horloge indique 2026.", "Nous sommes en 2026."),
            (Tongue::Hindi, "जी, सुबह के बारह बजकर तीस मिनट।", "जी, रात के बारह बजकर तीस मिनट।"),
            (Tongue::Hindi, "जी, दोपहर के चार बजे।", "जी, शाम के चार बजे।"),
            (Tongue::Hindi, "जी, सुबह के नौ बजे।", "जी, सुबह के नौ बजे।"),
            (Tongue::Punjabi, "ਸਵੇਰ ਦੇ ਦੋ ਵਜੇ।", "ਰਾਤ ਦੇ ਦੋ ਵਜੇ।"),
            (Tongue::Punjabi, "ਦੁਪਹਿਰ ਦੇ ਚਾਰ ਵਜੇ।", "ਸ਼ਾਮ ਦੇ ਚਾਰ ਵਜੇ।"),
            (Tongue::Hindi, "सुबह के दो सेशन", "सुबह के दो सेशन"),
            (Tongue::French, "minuteur de une minutes", "minuteur d'une minute"),
            (Tongue::French, "minuteur de vingt et une minutes", "minuteur de vingt et une minutes"),
        ] {
            assert_eq!(polish(t, from.into()), to);
        }
    }
}
