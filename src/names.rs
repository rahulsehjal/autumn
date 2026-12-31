//! Finds what the user means in what was heard. "Fire box" is Firefox: names are
//! compared by how they sound, as English is spoken in India as well, and as a
//! speech recogniser writes down what it does not know.

use std::sync::LazyLock;

/// How letters sound, the longest first. T is "th", S is "sh" and C is "ch".
const SPELLED: &[(&str, &str)] = &[
    ("ough", "o"), ("eigh", "e"), ("tion", "Sn"), ("sion", "Sn"), ("ture", "Cr"),
    ("tch", "C"), ("sch", "sk"), ("chr", "kr"), ("chor", "kor"), ("dge", "j"), ("igh", "a"), ("sci", "sa"),
    ("ch", "C"), ("ck", "k"), ("sh", "S"), ("ph", "f"), ("th", "T"), ("gh", ""), ("wh", "w"), ("qu", "kw"), ("mb", "m"), ("lk", "k"),
    ("ee", "i"), ("ea", "i"), ("ie", "i"), ("ei", "e"), ("ai", "e"), ("ay", "e"), ("ey", "e"), ("oo", "u"), ("ou", "u"), ("ow", "o"), ("oa", "o"), ("oe", "o"),
    ("au", "o"), ("aw", "o"), ("ew", "u"), ("ue", "u"), ("ui", "u"),
    ("c", "k"), ("q", "k"), ("x", "ks"), ("y", "i"),
];
/// The same at the beginning of a word. "Gmail" has the name of a letter in it.
const FIRST: &[(&str, &str)] = &[("gm", "jim"), ("kn", "n"), ("gn", "n"), ("wr", "r"), ("ps", "s"), ("x", "z"), ("y", "y")];
/// The names of the letters, for "VLC" and for "D drive".
const LETTERS: [&str; 26] = ["e", "bi", "si", "di", "i", "ef", "ji", "eC", "a", "je", "ke", "el", "em", "en", "o", "pi", "kiu", "ar", "es", "ti", "iu", "vi", "dabliu", "eks", "wa", "zi"];
const DIGITS: [&str; 10] = ["ziro", "wan", "tu", "Tri", "for", "faiv", "siks", "sevn", "et", "nain"];

/// Consonants that are easily taken for each other, and how much they differ.
/// Between "v" and "w", many people make no difference at all.
const NEAR: &[(&str, f32)] = &[
    ("vw", 0.1), ("sz", 0.15), ("Tt", 0.15), ("iy", 0.2), ("uw", 0.2), ("Td", 0.25), ("fv", 0.25),
    ("pb", 0.3), ("td", 0.3), ("kg", 0.3), ("Cj", 0.3), ("SC", 0.3), ("sS", 0.3), ("Tf", 0.3), ("bv", 0.3), ("mn", 0.3),
    ("pf", 0.35), ("bf", 0.35), ("zj", 0.35), ("Sj", 0.4), ("Sz", 0.4), ("Ts", 0.4), ("Tv", 0.4), ("jy", 0.4), ("jg", 0.4), ("bw", 0.5), ("lr", 0.5), ("rw", 0.5), ("jd", 0.5), ("Ct", 0.5), ("Cs", 0.5), ("js", 0.5),
    ("kt", 0.6), ("pt", 0.6), ("kp", 0.6), ("bd", 0.6), ("bm", 0.6), ("dg", 0.6), ("nd", 0.6), ("nl", 0.6), ("lw", 0.6), ("sf", 0.6), ("jv", 0.7), ("kh", 0.7), ("hf", 0.7),
];

/// What `NEAR` says, ready to be looked up.
static APART: LazyLock<[[f32; 128]; 128]> = LazyLock::new(|| {
    let mut all = [[1.0; 128]; 128];
    for (pair, much) in NEAR {
        let (a, b) = (usize::from(pair.as_bytes()[0]), usize::from(pair.as_bytes()[1]));
        (all[a][b], all[b][a]) = (*much, *much);
    }
    all
});

fn vowel(c: char) -> bool {
    matches!(c, 'a' | 'e' | 'i' | 'o' | 'u')
}

/// How a text sounds, with one letter for each sound.
fn sounds(text: &str) -> Vec<char> {
    let mut all = Vec::new();
    for word in text.to_lowercase().replace('+', " plus ").replace('&', " and ").split(|c: char| !c.is_alphanumeric() && c != '\'').filter(|w| !w.is_empty()) {
        let word: String = word.chars().filter(|c| *c != '\'').collect();
        // Nobody can say "vlc" but by its letters.
        if word.len() == 1 || !word.contains(|c| vowel(c) || c == 'y' || !c.is_ascii_alphabetic()) {
            all.extend(word.bytes().filter(u8::is_ascii_lowercase).flat_map(|b| LETTERS[usize::from(b - b'a')].chars()));
            continue;
        }
        let from = all.len();
        let mut rest = word.as_str();
        while let Some(c) = rest.chars().next() {
            let (begins, long) = (rest.len() == word.len(), c.len_utf8());
            // The "e" at the end is silent, as in "Chrome", but not in "me".
            if rest == "e" && all[from..].iter().any(|c| vowel(*c)) {
                break;
            }
            let soft = rest[long..].starts_with(['e', 'i', 'y']);
            let (long, sound) = match FIRST.iter().filter(|_| begins).chain(SPELLED).find(|(letters, _)| rest.starts_with(letters)) {
                _ if c == 'c' && soft => (1, "s"),
                _ if c == 'g' && soft => (1, "j"),
                _ if rest == "ng" => (2, "n"),
                Some((letters, sound)) => (letters.len(), *sound),
                None if c.is_ascii_digit() => (1, DIGITS[c as usize - '0' as usize]),
                None => (long, &rest[..long]),
            };
            all.extend(sound.chars());
            rest = &rest[long..];
        }
        // "Coffee" has one "f", but "bookcase" keeps both of its sounds.
        let word = all.split_off(from);
        for c in word {
            if all.len() == from || all.last() != Some(&c) {
                all.push(c);
            }
        }
    }
    all
}

/// How much it matters if this sound is missing. Vowels, "h" and "r" are often
/// swallowed, and so is what comes last.
fn weight(all: &[char], i: usize) -> f32 {
    let last = i + 1 == all.len();
    let after = i > 0 && !vowel(all[i - 1]);
    match all[i] {
        c if i > 0 && all[i - 1] == c => 0.2, // "ex cell"
        'e' => 0.25,
        c if vowel(c) => 0.4,
        'h' => 0.3,
        'r' => 0.6,
        // In "owl", it only ends the vowel.
        'w' if !after && i > 0 && all.get(i + 1).is_none_or(|c| !vowel(*c)) => 0.4,
        's' | 'z' if last => 0.4,
        't' | 'd' | 'k' if last && after => 0.5,
        'n' => 0.7,
        _ => 1.0,
    }
}

fn other(a: char, b: char) -> f32 {
    match (a, b) {
        _ if a == b => 0.0,
        ('i', 'e') | ('e', 'i') | ('o', 'u') | ('u', 'o') => 0.15,
        _ if vowel(a) && vowel(b) => 0.25,
        _ => APART.get(a as usize).and_then(|row| row.get(b as usize)).copied().unwrap_or(1.0),
    }
}

/// What it takes to make one of the other: what is `lost`, what is there
/// instead, and two that have changed places.
fn gap(a: &[char], b: &[char], lost: &dyn Fn(&[char], usize) -> f32, other: &dyn Fn(char, char) -> f32, swapped: f32) -> f32 {
    let mut rows = vec![vec![0.0f32; b.len() + 1]; a.len() + 1];
    for j in 1..=b.len() {
        rows[0][j] = rows[0][j - 1] + lost(b, j - 1);
    }
    for i in 1..=a.len() {
        let gone = lost(a, i - 1);
        rows[i][0] = rows[i - 1][0] + gone;
        for j in 1..=b.len() {
            let mut least = (rows[i - 1][j] + gone).min(rows[i][j - 1] + lost(b, j - 1)).min(rows[i - 1][j - 1] + other(a[i - 1], b[j - 1]));
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                least = least.min(rows[i - 2][j - 2] + swapped);
            }
            rows[i][j] = least;
        }
    }
    rows[a.len()][b.len()]
}

/// A name that is ready to be compared with many others.
#[derive(Clone, Debug)]
pub struct Name {
    letters: Vec<char>,
    sounds: Vec<char>,
    weight: f32,
}

impl Name {
    pub fn new(text: &str) -> Self {
        let sounds = sounds(text);
        let weight = (0..sounds.len()).map(|i| weight(&sounds, i)).sum();
        Self { letters: text.chars().filter(|c| c.is_alphanumeric() || *c == '+').flat_map(char::to_lowercase).collect(), sounds, weight }
    }

    /// How much it sounds like the name, from 0 to 1. With 0.86 or more it is the
    /// same name in another spelling. With 0.5 it can be meant, if there is hardly
    /// anything else to choose from.
    pub fn alike(&self, name: &Name) -> f32 {
        let (a, b) = (&self.letters, &name.letters);
        if a == b {
            return if a.is_empty() { 0.0 } else { 1.0 };
        }
        let (few, many) = (a.len().min(b.len()) as f32, a.len().max(b.len()) as f32);
        // It takes a while to compare a word with a whole title. But "H" is as
        // long as "Edge" if it is spoken.
        let (short, long) = (self.sounds.len().min(name.sounds.len()) as f32, self.sounds.len().max(name.sounds.len()) as f32);
        if few / many < 0.3 && short / long < 0.6 {
            return few / many;
        }
        let letters = 1.0 - gap(a, b, &|_, _| 1.0, &|a, b| if a == b { 0.0 } else { 1.0 }, 0.75) / many;
        let sound = 1.0 - gap(&self.sounds, &name.sounds, &weight, &other, 0.6) / self.weight.max(name.weight).max(2.0);
        letters.max(sound).clamp(0.0, 0.99)
    }
}

/// The same for a single name.
pub fn alike(heard: &str, name: &str) -> f32 {
    Name::new(heard).alike(&Name::new(name))
}

/// The name that it sounds like most, and how much.
pub fn best(heard: &str, names: &[&str]) -> Option<(usize, f32)> {
    let heard = Name::new(heard);
    names.iter().enumerate().map(|(i, n)| (i, heard.alike(&Name::new(n)))).max_by(|a, b| a.1.total_cmp(&b.1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_compared() {
        assert_eq!(alike("Fire Fox", "firefox"), 1.0);
        assert!(alike("firebox", "firefox") > 0.8 && alike("paint", "firefox") < 0.4);
        assert_eq!(best("crome", &["Edge", "Chrome"]).unwrap().0, 1);
    }

    #[test]
    fn the_same_name_in_another_spelling() {
        for (heard, name) in [
            ("fire box", "Firefox"), ("firebox", "Firefox"), ("fire folks", "Firefox"), ("crome", "Chrome"), ("krome", "Chrome"), ("chorme", "Chrome"), ("brev", "Brave"), ("age", "Edge"),
            ("gmale", "Gmail"), ("g mail", "Gmail"), ("jee mail", "Gmail"),
            ("note pad", "Notepad"), ("not pad", "Notepad"), ("we LC", "VLC"), ("VL C", "VLC"), ("XL", "Excel"), ("excell", "Excel"), ("this cord", "Discord"), ("spot if I", "Spotify"),
            ("cloud", "Claude"), ("clod", "Claude"), ("you tube", "YouTube"),
            ("what's app", "WhatsApp"), ("vhatsapp", "WhatsApp"), ("wisual studio", "Visual Studio"), ("calender", "Calendar"), ("photo", "Photos"), ("one drive", "OneDrive"),
            ("power point", "PowerPoint"), ("ex cell", "Excel"), ("this chord", "Discord"), ("face book", "Facebook"), ("paint three D", "Paint 3D"), ("net flicks", "Netflix"),
            ("sneaky nodes", "Sneaky Notes"),
        ] {
            assert!(alike(heard, name) >= 0.86, "{heard} / {name}: {}", alike(heard, name));
        }
        for (heard, name) in [
            ("print", "Paint"), ("point", "Paint"), ("world", "Word"), ("work", "Word"), ("file", "Files"), ("egg", "Edge"), ("steam", "Teams"), ("notes", "Notepad"),
            ("window", "Windows Tools"), ("report", "Reddit"), ("bridge", "Brave"), ("page", "Paint"), ("team", "Steam"),
            ("chat", "ChatGPT"), ("image", "Edge"), ("door", "Word"), ("", "Edge"), ("news", "Nightly"), ("game", "Gmail"), ("map", "Snap"),
        ] {
            assert!(alike(heard, name) < 0.86, "{heard} / {name}: {}", alike(heard, name));
        }
    }

    #[test]
    fn among_a_few_the_nearest_is_meant() {
        let browsers = ["Google Chrome", "Chrome", "Microsoft Edge", "Edge", "Firefox", "Brave", "Opera", "DuckDuckGo"];
        for (heard, name) in [
            ("bridge", "Brave"), ("breath", "Brave"), ("brev", "Brave"), ("rave", "Brave"), ("grave", "Brave"), ("brief", "Brave"), ("iron box", "Firefox"), ("fire box", "Firefox"),
            ("fair fox", "Firefox"), ("hedge", "Edge"), ("age", "Edge"), ("home", "Chrome"),
            ("from", "Chrome"), ("chrono", "Chrome"), ("google home", "Google Chrome"), ("operah", "Opera"), ("duck duck go", "DuckDuckGo"),
        ] {
            let (i, how) = best(heard, &browsers).unwrap();
            assert!(browsers[i] == name && how >= 0.5, "{heard}: {} {how}", browsers[i]);
        }
        for heard in ["same", "fast", "good", "banana", "weather", "music"] {
            let (i, how) = best(heard, &browsers).unwrap();
            assert!(how < 0.5, "{heard}: {} {how}", browsers[i]);
        }
    }
}
