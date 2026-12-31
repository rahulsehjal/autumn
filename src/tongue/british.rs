//! English as it is spoken in the south of England. The dictionary only knows how
//! Americans speak, and a British voice that says "wadder" sounds like nobody at
//! all. So this makes the one out of the other: most of it follows rules, if one
//! looks at how a word is written, and the rest stands in a list.
use super::Sound;

/// What no rule can know.
const OWN: &[(&str, &str)] = &[
    // Small words.
    ("what", "wˌɒt"), ("whatever", "wɒtˈɛvə"), ("was", "wɒz"), ("wasn't", "wˈɒzᵊnt"), ("of", "ɒv"), ("from", "fɹɒm"), ("because", "bɪkˈɒz"), ("been", "bˌiːn"), ("the", ""), ("a", ""), ("to", ""), ("your", "jɔː"), ("yours", "jˈɔːz"),
    ("yourself", "jɔːsˈɛlf"), ("you're", "jɔː"), ("sure", "ʃˈɔː"), ("either", "ˈIðə"), ("neither", "nˈIðə"), ("somebody", "sˈʌmbədi"), ("anybody", "ˈɛnibˌɒdi"), ("nobody", "nˈQbədi"), ("everybody", "ˈɛvɹibˌɒdi"), ("our", "ˌWə"), ("hour", "ˈWə"),
    ("hours", "ˈWəz"), ("ours", "ˈWəz"), ("are", "ɑː"), ("aren't", "ˈɑːnt"), ("can't", "kˈɑːnt"), ("shan't", "ʃˈɑːnt"), ("sir", "sˈɜː"), ("yes", "jˈɛs"), ("were", "wɜː"), ("weren't", "wˈɜːnt"), ("ate", "ˈɛt"),
    // Words of the computer and of the day.
    ("water", "wˈɔːtə"), ("schedule", "ʃˈɛdjuːl"), ("schedules", "ʃˈɛdjuːlz"), ("scheduled", "ʃˈɛdjuːld"), ("tomato", "təmˈɑːtQ"), ("tomatoes", "təmˈɑːtQz"), ("vase", "vˈɑːz"), ("leisure", "lˈɛʒə"), ("privacy", "pɹˈɪvəsi"),
    ("mobile", "mˈQbIl"), ("fragile", "fɹˈaʤIl"), ("missile", "mˈɪsIl"), ("missiles", "mˈɪsIlz"), ("route", "ɹˈuːt"), ("router", "ɹˈuːtə"), ("herb", "hˈɜːb"), ("herbs", "hˈɜːbz"), ("garage", "ɡˈaɹɑːʒ"), ("advertisement", "ədvˈɜːtɪsmənt"),
    ("address", "ədɹˈɛs"), ("addresses", "ədɹˈɛsɪz"), ("detail", "dˈiːtAl"), ("details", "dˈiːtAlz"), ("laboratory", "ləbˈɒɹətɹi"), ("library", "lˈIbɹəɹi"), ("data", "dˈAtə"), ("status", "stˈAtəs"), ("process", "pɹˈQsɛs"),
    ("processes", "pɹˈQsɛsɪz"), ("processing", "pɹˈQsɛsɪŋ"), ("processor", "pɹˈQsɛsə"), ("progress", "pɹˈQɡɹɛs"), ("project", "pɹˈɒʤɛkt"), ("projects", "pɹˈɒʤɛkts"), ("clerk", "klˈɑːk"), ("figure", "fˈɪɡə"), ("figures", "fˈɪɡəz"),
    ("medicine", "mˈɛdsᵊn"), ("z", "zˈɛd"), ("yacht", "jˈɒt"), ("yoghurt", "jˈɒɡət"), ("yogurt", "jˈɒɡət"), ("vitamin", "vˈɪtəmɪn"), ("vitamins", "vˈɪtəmɪnz"), ("lieutenant", "lɛftˈɛnənt"), ("direct", "dəɹˈɛkt"), ("directly", "dəɹˈɛktli"),
    ("pasta", "pˈastə"), ("australia", "ɒstɹˈAliə"), ("sausage", "sˈɒsɪʤ"), ("sausages", "sˈɒsɪʤɪz"), ("laurel", "lˈɒɹəl"), ("record", "ɹˈɛkɔːd"), ("records", "ɹˈɛkɔːdz"), ("semi", "sˈɛmi"), ("multi", "mˈʌlti"), ("anti", "ˈanti"),
    ("weekend", "wˌiːkˈɛnd"), ("adult", "ˈadʌlt"), ("adults", "ˈadʌlts"), ("café", "kˈafA"), ("cafe", "kˈafA"), ("ballet", "bˈalA"), ("salon", "sˈalɒn"), ("brochure", "bɹˈQʃə"), ("massage", "mˈasɑːʒ"), ("tuesday", "tjˈuːzdA"),
    ("february", "fˈɛbɹʊəɹi"), ("thorough", "θˈʌɹə"), ("borough", "bˈʌɹə"), ("dynasty", "dˈɪnəsti"), ("evolution", "ˌiːvəlˈuːʃᵊn"), ("patent", "pˈAtᵊnt"), ("shone", "ʃˈɒn"), ("squirrel", "skwˈɪɹəl"), ("stirrup", "stˈɪɹəp"), ("syrup", "sˈɪɹəp"),
    ("temporary", "tˈɛmpəɹəɹi"), ("temporarily", "tˈɛmpəɹəɹəli"), ("necessarily", "nˌɛsəsˈɛɹəli"), ("zebra", "zˈɛbɹə"), ("batman", "bˈatman"), ("jarvis", "ʤˈɑːvɪs"), ("autumn", "ˈɔːtəm"), ("software", "sˈɒftwɛː"), ("hardware", "hˈɑːdwɛː"),
    ("avocado", "ˌavəkˈɑːdQ"), ("avocados", "ˌavəkˈɑːdQz"), ("colorado", "kˌɒləɹˈɑːdQ"), ("macho", "mˈaʧQ"), ("hindu", "hˈɪnduː"), ("hindus", "hˈɪnduːz"),
    ("issue", "ˈɪʃuː"), ("issues", "ˈɪʃuːz"), ("tissue", "tˈɪʃuː"), ("version", "vˈɜːʃᵊn"), ("versions", "vˈɜːʃᵊnz"), ("asia", "ˈAʒə"), ("resource", "ɹɪzˈɔːs"), ("resources", "ɹɪzˈɔːsɪz"), ("research", "ɹɪsˈɜːʧ"), ("harass", "hˈaɹəs"), ("during", "djˈʊəɹɪŋ"), ("minute", "mˈɪnɪt"), ("minutes", "mˈɪnɪts"),
];

/// The "a" in them is that of "father". So it is in these with a usual ending.
const BATH: &[&str] = &[
    "advance", "advantage", "after", "afternoon", "afterwards", "answer", "ask", "aunt", "basket", "bath", "blast", "branch", "brass", "broadcast", "calf", "calves", "cast", "castle", "chance", "chant", "class", "classroom", "command", "craft", "aircraft", "dance", "demand", "disaster",
    "draft", "enhance", "example", "fast", "fasten", "forecast", "france", "giraffe", "glance", "glass", "graph", "paragraph", "photograph", "autograph", "grant", "grasp", "grass", "half", "halfway", "halves", "headmaster", "last", "laugh", "laughter", "mask", "mast", "master", "nasty",
    "pass", "passport", "password", "past", "path", "plant", "plaster", "raft", "rafter", "rascal", "raspberry", "rather", "sample", "shaft", "slant", "staff", "surpass", "task", "taskbar", "telegraph", "trance", "vast", "bypass", "overcast", "newcastle", "contrast", "bathroom", "auntie", "classmate", "grandmaster", "webmaster", "grassy", "everlasting", "fastest",
];
const ENDS: &[&str] = &["", "s", "es", "d", "ed", "r", "er", "ers", "ing", "y", "ly", "'s", "est", "n", "en", "ful"];

/// Here "or" before a vowel is short.
const SHORT_OR: &[&str] = &["orang", "forest", "foreign", "horr", "florid", "origin", "histor", "majorit", "priorit", "authorit", "minorit", "coral", "moral", "warran", "warrior", "quarrel", "tomorrow", "sorry", "borrow", "sorrow", "corrid", "torrent", "lorry", "porridg", "correlat", "corres", "categoric", "metaphoric", "oracle"];
/// And here "ar" is that of "carry".
const SHORT_AR: &[&str] = &["arr", "charact", "paris", "parall", "charit", "clarit", "parach", "paradi", "parad", "parag", "comparis", "arab", "arid", "guarant", "carica", "caramel", "marath", "sarah", "popularit", "similarit", "solidarit", "barit", "barac", "karaok", "tariff", "paras", "apparat", "paraly"];

const VOWELS: &str = "əiuɑɔɛɜɪʊʌAIWYOQæaɒᵊᵻɐ";

fn is_bath(w: &str) -> bool {
    BATH.iter().any(|b| w.strip_prefix(b).is_some_and(|e| ENDS.contains(&e)) || b.ends_with('e') && w.strip_prefix(&b[..b.len() - 1]).is_some_and(|e| ["ing", "ed", "er", "ers"].contains(&e)))
}

/// One word. `linked`: the next one begins with a vowel, without a pause before it.
fn word(text: &str, sounds: &str, linked: bool) -> String {
    let w = text.to_lowercase().replace('\u{2019}', "'");
    let r = |s: &str| if linked && w.ends_with(['r', 'e']) && s.ends_with(['ə', 'ː']) && (w.ends_with('r') || w.ends_with("re")) { format!("{s}ɹ") } else { s.to_string() };
    let (bare, belongs) = w.strip_suffix("'s").map_or((w.as_str(), false), |b| (b, true));
    match OWN.iter().find(|o| o.0 == bare) {
        Some((_, "")) => return sounds.to_string(),
        // A weak form is weaker here, too.
        Some(_) if matches!(bare, "of" | "was" | "from") && sounds.contains('ə') => return sounds.to_string(),
        // "I record it" is not "a record": only the noun begins strongly.
        Some(_) if matches!(bare, "record" | "records" | "project" | "projects" | "progress") && sounds.split('ˈ').next().is_some_and(|s| s.contains(|c| VOWELS.contains(c))) => {}
        Some((_, own)) if belongs => return format!("{own}{}", if own.ends_with(['t', 'k', 'p', 'f']) { "s" } else { "z" }),
        Some((_, own)) => return r(own),
        None => {}
    }
    let has = |some: &[&str]| some.iter().any(|s| w.contains(s));
    let c: Vec<char> = sounds.chars().collect();
    let stress = |c: char| c == 'ˈ' || c == 'ˌ';
    let after = |i: usize| c[i + 1..].iter().copied().find(|c| !stress(*c));
    let vowel = |c: Option<char>| c.is_some_and(|c| VOWELS.contains(c));
    let bath = is_bath(&w);
    // "Secretary" and "category" have no second stress.
    let light = (w.ends_with("ary") || w.ends_with("ery") || w.ends_with("ory") || w.ends_with("aries") || w.ends_with("ories") || w.ends_with("eries")) && (sounds.contains("ˌɛɹi") || sounds.contains("ˌɔɹi"));
    let mut out = String::new();
    let mut i = 0;
    while i < c.len() {
        // "Report", "begin", "degrees".
        if i == 1 && c[1] == 'ə' && c.get(2) != Some(&'ɹ') && ((c[0] == 'ɹ' && w.starts_with("re")) || (c[0] == 'b' && w.starts_with("be")) || (c[0] == 'd' && w.starts_with("de"))) {
            out.push('ɪ');
            i += 1;
            continue;
        }
        let next = c.get(i + 1).copied();
        // An "r" after a vowel is only heard before the next vowel.
        let ar = next == Some('ɹ');
        let kept = ar && (vowel(c.get(i + 1).and_then(|_| after(i + 1))) || i + 2 == c.len() && linked);
        let mut take = 1;
        match c[i] {
            'ˌ' if light && matches!(next, Some('ɛ' | 'ɔ')) && c.get(i + 2) == Some(&'ɹ') => {
                out.push('ə');
                take = 2;
            }
            'T' | 'ɾ' | 'ʔ' => out.push('t'),
            'O' => {
                out.push('Q');
                take += usize::from(ar && !kept);
            }
            'ᵻ' => out.push('ɪ'),
            'ɚ' => out.push_str(if vowel(after(i)) || i + 1 == c.len() && linked { "əɹ" } else { "ə" }),
            'æ' if bath => out.push_str("ɑː"),
            'æ' => out.push('a'),
            'ɑ' | 'ɔ' if ar && kept && i + 2 < c.len() && has(SHORT_OR) => out.push('ɒ'),
            'ɑ' if ar => {
                out.push_str("ɑː");
                take += usize::from(!kept);
            }
            'ɑ' => out.push_str(if w.trim_end_matches('o').contains('o') || has(&["wa", "qua", "wha"]) || !w.contains('a') { "ɒ" } else { "ɑː" }),
            'ɔ' if ar => {
                out.push_str("ɔː");
                take += usize::from(!kept);
            }
            'ɔ' => {
                let l = matches!(next, Some('l' | 'k')) && w.contains("al") && !w.contains("alo") && !w.contains("alcohol");
                out.push_str(if next != Some('ŋ') && (has(&["au", "aw", "ough", "oad"]) || l) { "ɔː" } else { "ɒ" });
            }
            // "Hurry", but "stirring".
            'ɜ' if ar && kept && i + 2 < c.len() && has(&["urr", "our", "orr"]) && !w.ends_with("rring") && !w.ends_with("rred") => out.push('ʌ'),
            'ɜ' => {
                out.push_str("ɜː");
                take += usize::from(ar && !kept);
            }
            'ə' if ar && !kept => {
                out.push('ə');
                take = 2;
            }
            'ɛ' if ar && kept && i + 2 < c.len() && has(SHORT_AR) => out.push('a'),
            'ɛ' if ar && kept && i + 2 < c.len() && has(&["er", "bury", "buri"]) && !has(&["where", "there"]) => out.push('ɛ'),
            'ɛ' if ar => {
                out.push_str("ɛː");
                take += usize::from(!kept);
            }
            'ɪ' if ar && kept && i + 2 < c.len() && has(&["irr", "iri", "ira", "yri", "irit"]) => out.push('ɪ'),
            'ɪ' if ar => {
                out.push_str("ɪə");
                take += usize::from(!kept);
            }
            'ʊ' if ar => {
                out.push_str("ʊə");
                take += usize::from(!kept);
            }
            'I' | 'W' | 'A' | 'Y' if ar && !kept => {
                out.push(c[i]);
                out.push('ə');
                take = 2;
            }
            'i' => {
                // The last one in "happy" is short, and so is one before a vowel.
                let strong = i > 0 && stress(c[i - 1]);
                let one = c.iter().filter(|c| VOWELS.contains(**c)).count() == 1;
                out.push_str(if (matches!(next, None | Some(' ')) || vowel(after(i))) && !strong && !one { "i" } else { "iː" });
            }
            'u' => {
                // "New" has a "y" in it.
                let before = out.chars().rev().find(|c| !stress(*c));
                if matches!(before, Some('t' | 'd' | 'n')) && w.strip_prefix("un").unwrap_or(&w).contains(['u', 'w']) && !has(&["oo", "ou", "two", "tou"]) {
                    let mark = out.pop().filter(|c| stress(*c)).or_else(|| { out.push(before.unwrap_or('t')); None });
                    out.push('j');
                    out.extend(mark);
                }
                out.push_str("uː");
            }
            other => out.push(other),
        }
        i += take;
    }
    out
}

/// The same words, spoken by an Englishman.
pub fn british(all: Vec<Sound>) -> Vec<Sound> {
    let begins: Vec<bool> = all.iter().map(|s| s.phonemes.chars().find(|c| !"ˈˌ".contains(*c)).is_some_and(|c| VOWELS.contains(c))).collect();
    all.into_iter().enumerate().map(|(i, s)| {
        let linked = s.whitespace && begins.get(i + 1) == Some(&true);
        Sound { phonemes: word(&s.text, &s.phonemes, linked), ..s }
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn say(text: &str) -> String {
        british(super::super::english_sounds(text)).iter().map(|s| format!("{}{}", s.phonemes, if s.whitespace { " " } else { "" })).collect()
    }

    #[test]
    fn speaks_like_an_englishman() {
        for (text, sounds) in [
            ("hello", "həlˈQ"), ("car", "kˈɑː"), ("water", "wˈɔːtə"), ("bird", "bˈɜːd"), ("dog", "dˈɒɡ"), ("doctor", "dˈɒktə"), ("father", "fˈɑːðə"), ("half past", "hˈɑːf pˈɑːst"), ("can't", "kˈɑːnt"), ("cat", "kˈat"), ("new", "njˈuː"),
            ("beer", "bˈɪə"), ("begin", "bɪɡˈɪn"), ("city", "sˈɪti"), ("forty two", "fˈɔːti tˈuː"), ("very", "vˈɛɹi"), ("carry", "kˈaɹi"), ("tomorrow", "təmˈɒɹQ"), ("orange", "ˈɒɹᵊnʤ"), ("talk", "tˈɔːk"), ("long", "lˈɒŋ"), ("story", "stˈɔːɹi"), ("happy", "hˈapi"), ("computer", "kəmpjˈuːtə"), ("serious", "sˈɪəɹiəs"),
            ("hurry", "hˈʌɹi"), ("secretary", "sˈɛkɹətəɹi"), ("dance", "dˈɑːns"), ("dancing", "dˈɑːnsɪŋ"), ("passenger", "pˈasᵊnʤə"), ("moon", "mˈuːn"), ("noon", "nˈuːn"), ("undo", "ˌʌndˈuː"), ("student", "stjˈuːdᵊnt"), ("Chicago", "ʃɪkˈɑːɡQ"), ("paragraph", "pˈaɹəɡɹˌɑːf"), ("a record", "ɐ ɹˈɛkɔːd"), ("I will record it", "ˌI wɪl ɹɪkˈɔːd ɪt"),
        ] {
            assert_eq!(say(text), sounds, "{text}");
        }
    }
}
