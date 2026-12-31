//! How Hindi is written and spoken: numbers and signs become words, and words
//! become the letters of Kokoro. Devanagari writes nearly every sound, but not
//! which of the short a's nobody says.
use super::Sound;

/// 0 to 99: nobody can work them out, one has to know them.
const NUMBERS: [&str; 100] = [
    "शून्य", "एक", "दो", "तीन", "चार", "पाँच", "छह", "सात", "आठ", "नौ", "दस", "ग्यारह", "बारह", "तेरह", "चौदह", "पंद्रह", "सोलह", "सत्रह", "अठारह", "उन्नीस",
    "बीस", "इक्कीस", "बाईस", "तेईस", "चौबीस", "पच्चीस", "छब्बीस", "सत्ताईस", "अट्ठाईस", "उनतीस", "तीस", "इकतीस", "बत्तीस", "तैंतीस", "चौंतीस", "पैंतीस", "छत्तीस", "सैंतीस", "अड़तीस", "उनतालीस",
    "चालीस", "इकतालीस", "बयालीस", "तैंतालीस", "चौवालीस", "पैंतालीस", "छियालीस", "सैंतालीस", "अड़तालीस", "उनचास", "पचास", "इक्यावन", "बावन", "तिरपन", "चौवन", "पचपन", "छप्पन", "सत्तावन", "अट्ठावन", "उनसठ",
    "साठ", "इकसठ", "बासठ", "तिरसठ", "चौंसठ", "पैंसठ", "छियासठ", "सड़सठ", "अड़सठ", "उनहत्तर", "सत्तर", "इकहत्तर", "बहत्तर", "तिहत्तर", "चौहत्तर", "पचहत्तर", "छिहत्तर", "सतहत्तर", "अठहत्तर", "उन्यासी",
    "अस्सी", "इक्यासी", "बयासी", "तिरासी", "चौरासी", "पचासी", "छियासी", "सत्तासी", "अट्ठासी", "नवासी", "नब्बे", "इक्यानवे", "बानवे", "तिरानवे", "चौरानवे", "पचानवे", "छियानवे", "सत्तानवे", "अट्ठानवे", "निन्यानवे",
];
/// Digits next to a Latin letter are said in English: "4K", "MP3", "F11".
const DIGITS: [&str; 13] = ["ज़ीरो", "वन", "टू", "थ्री", "फ़ोर", "फ़ाइव", "सिक्स", "सेवन", "एट", "नाइन", "टेन", "इलेवन", "ट्वेल्व"];
const MONTHS: [&str; 12] = ["जनवरी", "फ़रवरी", "मार्च", "अप्रैल", "मई", "जून", "जुलाई", "अगस्त", "सितंबर", "अक्टूबर", "नवंबर", "दिसंबर"];
const LETTERS: [&str; 26] = [
    "ए", "बी", "सी", "डी", "ई", "एफ़", "जी", "एच", "आई", "जे", "के", "एल", "एम", "एन", "ओ", "पी", "क्यू", "आर", "एस", "टी", "यू", "वी", "डब्ल्यू", "एक्स", "वाई", "ज़ेड",
];

/// What stands behind a number, the longer ones first.
const UNITS: &[(&str, &str)] = &[
    ("km/h", "किलोमीटर प्रति घंटा"), ("kmph", "किलोमीटर प्रति घंटा"), ("km/s", "किलोमीटर प्रति सेकंड"), ("m/s", "मीटर प्रति सेकंड"), ("mph", "मील प्रति घंटा"), ("किमी/घंटा", "किलोमीटर प्रति घंटा"), ("किमी/घं", "किलोमीटर प्रति घंटा"),
    ("km²", "वर्ग किलोमीटर"), ("m²", "वर्ग मीटर"), ("km", "किलोमीटर"), ("cm", "सेंटीमीटर"), ("mm", "मिलीमीटर"), ("m", "मीटर"), ("ft", "फ़ीट"),
    ("kg", "किलो"), ("mg", "मिलीग्राम"), ("g", "ग्राम"), ("lbs", "पाउंड"), ("lb", "पाउंड"), ("oz", "औंस"), ("ml", "मिलीलीटर"), ("mL", "मिलीलीटर"), ("l", "लीटर"), ("L", "लीटर"),
    ("Mbps", "एम बी पी एस"), ("Gbps", "जी बी पी एस"), ("MB/s", "एम बी प्रति सेकंड"), ("GB/s", "जी बी प्रति सेकंड"),
    ("KB", "के बी"), ("kB", "के बी"), ("MB", "एम बी"), ("GB", "जी बी"), ("TB", "टी बी"),
    ("ms", "मिलीसेकंड"), ("sec", "सेकंड"), ("secs", "सेकंड"), ("s", "सेकंड"), ("mins", "मिनट"), ("min", "मिनट"), ("hrs", "घंटे"), ("hr", "घंटे"), ("h", "घंटे"),
    ("GHz", "गीगाहर्ट्ज़"), ("MHz", "मेगाहर्ट्ज़"), ("Hz", "हर्ट्ज़"), ("kWh", "किलोवाट घंटे"), ("kW", "किलोवाट"), ("W", "वाट"), ("mAh", "एम ए एच"), ("V", "वोल्ट"),
    ("°C", "डिग्री"), ("℃", "डिग्री"), ("°F", "डिग्री फ़ारेनहाइट"), ("℉", "डिग्री फ़ारेनहाइट"), ("°", "डिग्री"), ("%", "प्रतिशत"), ("px", "पिक्सल"),
    ("डिग्री सेल्सियस", "डिग्री सेल्सियस"), ("किमी", "किलोमीटर"), ("सेमी", "सेंटीमीटर"), ("मिमी", "मिलीमीटर"), ("मी", "मीटर"), ("किग्रा", "किलोग्राम"),
];
/// The sign, one of them, several of them, and a hundredth.
const MONEY: &[(&str, &str, &str, &str)] = &[
    ("₹", "रुपया", "रुपये", "पैसे"), ("$", "डॉलर", "डॉलर", "सेंट"), ("€", "यूरो", "यूरो", "सेंट"), ("£", "पाउंड", "पाउंड", "पेंस"), ("¥", "येन", "येन", "सेन"),
    ("Rs", "रुपया", "रुपये", "पैसे"), ("INR", "रुपया", "रुपये", "पैसे"), ("USD", "डॉलर", "डॉलर", "सेंट"), ("EUR", "यूरो", "यूरो", "सेंट"), ("GBP", "पाउंड", "पाउंड", "पेंस"), ("रु", "रुपया", "रुपये", "पैसे"),
];
/// Between a number and its currency there may be one of these.
const SCALES: &[(&str, &str)] = &[
    ("हज़ार", "हज़ार"), ("हजार", "हज़ार"), ("लाख", "लाख"), ("करोड़", "करोड़"), ("अरब", "अरब"), ("खरब", "खरब"), ("मिलियन", "मिलियन"), ("बिलियन", "बिलियन"),
    ("thousand", "हज़ार"), ("lakh", "लाख"), ("crore", "करोड़"), ("million", "मिलियन"), ("billion", "बिलियन"), ("trillion", "ट्रिलियन"),
];
/// With these, one says "one and a half" and not "one point five".
const HALVES: &[&str] = &["घंटे", "घंटा", "घंटों", "साल", "महीने", "दिन", "किलो", "गुना", "बजे", "h", "hr", "hrs", "kg"];
const SHORT: &[(&str, &str)] = &[
    ("e.g", "जैसे"), ("i.e", "यानी"), ("etc", "वगैरह"), ("vs", "वर्सेस"), ("mr", "मिस्टर"), ("mrs", "मिसेज़"), ("ms", "मिस"), ("dr", "डॉक्टर"), ("no", "नंबर"), ("approx", "लगभग"),
    ("श्री", "श्री"), ("डॉ", "डॉक्टर"), ("डा", "डॉक्टर"), ("प्रो", "प्रोफ़ेसर"), ("नं", "नंबर"), ("रु", "रुपये"), ("कि.मी", "किलोमीटर"), ("कि.ग्रा", "किलोग्राम"), ("से.मी", "सेंटीमीटर"), ("मि.मी", "मिलीमीटर"), ("मि", "मिनट"), ("पृ", "पृष्ठ"), ("ई.पू", "ईसा पूर्व"), ("ई", "ईस्वी"),
];
/// Parts of web addresses and file names. All others are read as words.
const ENDINGS: &[(&str, &str)] = &[
    ("com", "कॉम"), ("org", "ऑर्ग"), ("net", "नेट"), ("in", "इन"), ("io", "आई ओ"), ("gov", "गव"), ("edu", "ई डी यू"), ("co", "को"), ("ai", "ए आई"), ("uk", "यू के"), ("tv", "टी वी"),
    ("pdf", "पी डी एफ़"), ("txt", "टी एक्स टी"), ("doc", "डॉक"), ("docx", "डॉक एक्स"), ("xls", "एक्स एल एस"), ("xlsx", "एक्स एल एस एक्स"), ("ppt", "पी पी टी"), ("pptx", "पी पी टी एक्स"), ("jpg", "जे पी जी"), ("jpeg", "जे पेग"),
    ("png", "पी एन जी"), ("gif", "गिफ़"), ("svg", "एस वी जी"), ("mp", "एम पी"), ("wav", "वेव"), ("zip", "ज़िप"), ("exe", "ई एक्स ई"), ("html", "एच टी एम एल"), ("css", "सी एस एस"), ("js", "जे एस"), ("json", "जेसन"), ("csv", "सी एस वी"), ("md", "एम डी"), ("py", "पाई"), ("rs", "आर एस"), ("dll", "डी एल एल"), ("bat", "बैट"),
];

/// Latin words as Hindi speakers say them, written in Devanagari.
const LATIN: &[(&str, &str)] = &[
    ("youtube", "यूट्यूब"), ("google", "गूगल"), ("chrome", "क्रोम"), ("spotify", "स्पॉटिफ़ाई"), ("whatsapp", "वॉट्सऐप"), ("paint", "पेंट"), ("notepad", "नोटपैड"), ("bluetooth", "ब्लूटूथ"), ("wi-fi", "वाई फ़ाई"), ("wifi", "वाई फ़ाई"),
    ("jarvis", "जार्विस"), ("henry", "हेनरी"), ("autumn", "ऑटम"), ("windows", "विंडोज़"), ("microsoft", "माइक्रोसॉफ़्ट"), ("facebook", "फ़ेसबुक"), ("instagram", "इंस्टाग्राम"), ("twitter", "ट्विटर"), ("telegram", "टेलीग्राम"), ("gmail", "जीमेल"),
    ("netflix", "नेटफ़्लिक्स"), ("amazon", "अमेज़न"), ("firefox", "फ़ायरफ़ॉक्स"), ("edge", "एज"), ("word", "वर्ड"), ("excel", "एक्सेल"), ("powerpoint", "पावरपॉइंट"), ("outlook", "आउटलुक"), ("teams", "टीम्स"), ("zoom", "ज़ूम"),
    ("skype", "स्काइप"), ("discord", "डिस्कॉर्ड"), ("steam", "स्टीम"), ("photoshop", "फ़ोटोशॉप"), ("android", "एंड्रॉइड"), ("iphone", "आईफ़ोन"), ("apple", "ऐपल"), ("samsung", "सैमसंग"), ("linkedin", "लिंक्डइन"), ("reddit", "रेडिट"),
    ("wikipedia", "विकिपीडिया"), ("claude", "क्लॉड"), ("anthropic", "ऐंथ्रोपिक"), ("chatgpt", "चैट जी पी टी"), ("gemini", "जेमिनाई"), ("github", "गिटहब"), ("onedrive", "वनड्राइव"), ("dropbox", "ड्रॉपबॉक्स"), ("explorer", "एक्सप्लोरर"), ("calculator", "कैलकुलेटर"),
    ("computer", "कंप्यूटर"), ("laptop", "लैपटॉप"), ("internet", "इंटरनेट"), ("email", "ईमेल"), ("e-mail", "ईमेल"), ("mail", "मेल"), ("file", "फ़ाइल"), ("files", "फ़ाइल्स"), ("folder", "फ़ोल्डर"), ("download", "डाउनलोड"),
    ("downloads", "डाउनलोड्स"), ("upload", "अपलोड"), ("browser", "ब्राउज़र"), ("password", "पासवर्ड"), ("screen", "स्क्रीन"), ("screenshot", "स्क्रीनशॉट"), ("desktop", "डेस्कटॉप"), ("settings", "सेटिंग्स"), ("setting", "सेटिंग"), ("app", "ऐप"),
    ("apps", "ऐप्स"), ("video", "वीडियो"), ("music", "म्यूज़िक"), ("online", "ऑनलाइन"), ("offline", "ऑफ़लाइन"), ("software", "सॉफ़्टवेयर"), ("update", "अपडेट"), ("error", "एरर"), ("link", "लिंक"), ("website", "वेबसाइट"),
    ("phone", "फ़ोन"), ("mobile", "मोबाइल"), ("keyboard", "कीबोर्ड"), ("mouse", "माउस"), ("printer", "प्रिंटर"), ("microphone", "माइक्रोफ़ोन"), ("camera", "कैमरा"), ("volume", "वॉल्यूम"), ("battery", "बैटरी"), ("search", "सर्च"),
    ("tab", "टैब"), ("button", "बटन"), ("click", "क्लिक"), ("window", "विंडो"), ("document", "डॉक्यूमेंट"), ("documents", "डॉक्यूमेंट्स"), ("photo", "फ़ोटो"), ("photos", "फ़ोटोज़"), ("message", "मैसेज"), ("play", "प्ले"),
    ("store", "स्टोर"), ("drive", "ड्राइव"), ("maps", "मैप्स"), ("translate", "ट्रांसलेट"), ("copilot", "कोपायलट"), ("python", "पाइथन"), ("ok", "ओके"), ("okay", "ओके"), ("hello", "हेलो"), ("hi", "हाय"),
    ("sorry", "सॉरी"), ("please", "प्लीज़"), ("thanks", "थैंक्स"), ("mb", "एम बी"), ("gb", "जी बी"), ("nasa", "नासा"), ("ram", "रैम"), ("jpg", "जे पी जी"), ("jpeg", "जे पेग"), ("pdf", "पी डी एफ़"),
    ("january", "जनवरी"), ("february", "फ़रवरी"), ("march", "मार्च"), ("april", "अप्रैल"), ("may", "मई"), ("june", "जून"), ("july", "जुलाई"), ("august", "अगस्त"), ("september", "सितंबर"), ("october", "अक्टूबर"),
    ("ctrl", "कंट्रोल"), ("alt", "ऑल्ट"), ("shift", "शिफ़्ट"), ("enter", "एंटर"), ("esc", "एस्केप"), ("escape", "एस्केप"), ("delete", "डिलीट"), ("space", "स्पेस"), ("save", "सेव"), ("as", "ऐज़"), ("office", "ऑफ़िस"), ("libreoffice", "लिब्रे ऑफ़िस"),
    ("openai", "ओपन ए आई"), ("studio", "स्टूडियो"), ("code", "कोड"), ("tech", "टेक"), ("meeting", "मीटिंग"), ("schedule", "शेड्यूल"), ("covid", "कोविड"), ("pro", "प्रो"), ("project", "प्रोजेक्ट"),
    ("november", "नवंबर"), ("december", "दिसंबर"), ("million", "मिलियन"), ("billion", "बिलियन"), ("india", "इंडिया"), ("delhi", "दिल्ली"), ("mumbai", "मुंबई"), ("namaste", "नमस्ते"), ("cursor", "कर्सर"), ("wordpad", "वर्डपैड"),
];

/// Words that are not said as they are written. "ऽ" after a consonant means that
/// its short a is heard.
const RESPELT: &[(&str, &str)] = &[
    ("यह", "ये"), ("वह", "वो"), ("छह", "छे"), ("छः", "छे"), ("जनवरी", "जन्वरी"), ("फ़रवरी", "फ़र्वरी"), ("फरवरी", "फ़र्वरी"), ("भारतीय", "भारऽतीय"), ("अनुमति", "अनुमऽति"), ("जन्म", "जनम"), ("ख़त्म", "ख़तम"), ("खत्म", "ख़तम"),
    ("चिह्न", "चिन्ह"), ("दुःख", "दुख"), ("संतरा", "संत्रा"), ("संतरे", "संत्रे"), ("अहमदाबाद", "अहमऽदाबाद"), ("व्हाट्सएप", "वॉट्सऐप"), ("व्हाट्सऐप", "वॉट्सऐप"), ("व्हाट्सअप", "वॉट्सऐप"), ("वॉट्सएप", "वॉट्सऐप"), ("एप", "ऐप"), ("ब्राह्मण", "ब्राम्हण"),
    ("कंपनी", "कंप्नी"), ("कम्पनी", "कंप्नी"), ("ताजमहल", "ताज्महल"), ("शाहजहाँ", "शाजहाँ"), ("शाहजहां", "शाजहाँ"), ("बैटरी", "बैटऽरी"), ("रुपया", "रुपऽया"), ("रुपयों", "रुपऽयों"), ("मनपसंद", "मन्पसंद"), ("असफल", "असऽफल"), ("असफलता", "असऽफलता"), ("ॐ", "ओम"),
];
/// Many write no dot under the letter of these, but say it.
const ZED: &[&str] = &[
    "ज़्यादा", "ज़रूर", "ज़रा", "हज़ार", "तेज़", "चीज़", "आवाज़", "रोज़", "मेज़", "अंग्रेज़", "नाराज़", "बाज़ार", "दरवाज़", "मज़ा", "मज़े", "ताज़ा", "ताज़ी", "ताज़े", "ब्राउज़र", "साइज़", "विंडोज़", "अंदाज़", "ज़मीन", "ज़िंदगी", "ज़िन्दगी", "नज़र", "कागज़", "काग़ज़", "ज़िप", "ज़ूम", "म्यूज़", "डिज़ाइन",
    "ज़ोर", "मज़बूत", "मज़ेदार", "इज़ाज़त", "ज़िम्मेदार", "रिलीज़", "न्यूज़", "प्लीज़", "अमेज़न", "ज़ीरो", "वज़न", "नज़दीक", "गुज़र", "सब्ज़ी", "सब्ज़ियां", "क्विज़",
];
/// फ is an f nowadays, except in these.
const NO_F: &[&str] = &["फिर", "फल", "फूल", "फैल", "फट", "फाड़", "फेंक", "फेर", "फोड़", "फूट", "फंस", "फँस", "फिसल", "फीका", "फाटक", "फुसफुस", "सफल", "असफल", "विफल", "फुला", "गुफा", "फड़"];
/// Little words that carry no stress.
const WEAK: &[&str] = &["का", "की", "के", "को", "से", "में", "है", "हैं", "ने", "पर", "तो", "ही", "भी", "कि", "था", "थी", "थे", "हूँ", "हूं", "हो", "और", "या", "जो", "ये", "वो", "तक", "एक"];

// ---------------------------------------------------------------- words

/// Numbers, units and signs become words.
pub fn spoken(text: &str) -> String {
    let text: String = crate::spoken::plain(&crate::spoken::signs(text, true)).chars().map(ascii_digit).collect();
    // A minus that stands alone is the one of a calculation, and "-" may be a span.
    let text = text.split(' ').map(|w| if w == "\u{2212}" { w.to_string() } else { w.replace('\u{2212}', "-") }).collect::<Vec<_>>().join(" ");
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while let Some(w) = words.get(i) {
        let begin = w.trim_start_matches(['(', '[', '{', '\'', '\u{2018}', '<', '>', '|']);
        let core = begin.trim_end_matches(|c: char| ".,!?;:)]}'>|\u{2019}\u{2026}\u{964}\u{965}".contains(c));
        let next = words.get(i + 1).map_or("", |n| n.trim_end_matches(|c: char| ".,!?;:)]}\u{964}\u{965}".contains(c)));
        if w.starts_with(['(', '[']) || (core.is_empty() && mark(w).is_none()) || !core.is_empty() && core.chars().all(|c| "\u{2013}\u{2014}-\u{2212}\u{2192}~|\u{2022}".contains(c)) {
            pause(&mut out);
        }
        // "9 - 5" is a sum or a span.
        let sum = core == "\u{2212}" && next.contains(|c: char| c.is_ascii_digit());
        if (sum || matches!(core, "-" | "\u{2013}") && next.starts_with(|c: char| c.is_ascii_digit())) && i.checked_sub(1).is_some_and(|b| words[b].ends_with(|c: char| c.is_ascii_digit()) || half(words[b]).is_some()) {
            if let Some(l) = out.last_mut().filter(|l| l.ends_with(',')) {
                l.pop();
            }
            out.push(if sum || words.get(i + 2) == Some(&"=") { "माइनस" } else { "से" }.to_string());
            i += 1;
            continue;
        }
        if matches!(core, "-" | "\u{2013}" | "\u{2014}" | "\u{2212}") || core.is_empty() {
            // A mark that stands alone belongs to the word before it.
            if let (Some(m), Some(last)) = (mark(w), out.last_mut().filter(|l| l.ends_with(is_letter))) {
                last.push(m);
            }
            i += 1;
            continue;
        }
        // The dot of "डॉ." ends no sentence, and brings the short form out.
        let dotted = begin[core.len()..].starts_with('.');
        let short = SHORT.iter().find(|s| s.0 == core.to_lowercase() && (dotted || matches!(s.0, "e.g" | "i.e" | "etc" | "डॉ" | "नं") || core == "vs") && (s.0 != "ई" || out.last().is_some_and(|l| NUMBERS.contains(&l.as_str()))));
        let used = match short {
            Some((_, long)) => {
                out.push(long.to_string());
                0
            }
            None => one(core, next, words.get(i + 2).copied().unwrap_or_default(), &mut out),
        };
        let last = words.get(i + used).copied().unwrap_or(w);
        let ends = i + used + 1 >= words.len();
        // The dot of "500 रु." and "U.S." neither.
        let short = short.is_some() || abbreviation(core) || used > 0 && matches!(last.trim_end_matches('.'), "रु" | "Rs" | "a.m" | "p.m");
        let mark = if short && !ends { mark(w).filter(|m| *m != '.') } else { mark(last) };
        if let (Some(m), Some(l)) = (mark, out.last_mut().filter(|l| l.ends_with(is_letter))) {
            l.push(m);
        } else if last.ends_with([')', ']']) {
            pause(&mut out);
        }
        i += 1 + used;
    }
    if let Some(l) = out.last_mut().filter(|l| l.ends_with(',')) {
        l.pop();
    }
    out.join(" ")
}

fn ascii_digit(c: char) -> char {
    match c {
        '\u{966}'..='\u{96F}' => char::from(b'0' + (c as u32 - 0x966) as u8),
        '\u{A0}' | '\u{202F}' => ' ',
        c => c,
    }
}

/// Also the signs of Devanagari that stand above, below or behind a letter.
fn is_letter(c: char) -> bool {
    c.is_alphabetic() || c.is_ascii_digit() || is_hindi(c)
}

fn is_hindi(c: char) -> bool {
    matches!(c, '\u{900}'..='\u{963}' | '\u{971}'..='\u{97F}')
}

fn pause(out: &mut [String]) {
    if let Some(l) = out.last_mut().filter(|l| l.ends_with(is_letter)) {
        l.push(',');
    }
}

/// The mark at the end of a word.
fn mark(w: &str) -> Option<char> {
    let end = w.trim_end_matches([')', ']', '}', '\'', '\u{2019}']);
    match end.chars().next_back()? {
        c @ ('.' | ',' | '!' | '?' | ';' | ':' | '\u{964}') => Some(c),
        '\u{965}' => Some('\u{964}'),
        '\u{2026}' => Some(','),
        _ => None,
    }
}

fn say(out: &mut Vec<String>, words: &str) {
    out.extend(words.split_whitespace().map(String::from));
}

fn digits(s: &str) -> String {
    s.chars().filter_map(|c| c.to_digit(10)).filter_map(|d| NUMBERS.get(d as usize).copied()).collect::<Vec<_>>().join(" ")
}

/// In lakhs and crores.
fn number(n: u64) -> String {
    let mut out = Vec::new();
    let mut rest = n;
    for (size, name) in [(100_000_000_000, "खरब"), (1_000_000_000, "अरब"), (10_000_000, "करोड़"), (100_000, "लाख"), (1000, "हज़ार"), (100, "सौ")] {
        if rest >= size {
            out.push(number(rest / size));
            out.push(name.to_string());
            rest %= size;
        }
    }
    if rest > 0 || out.is_empty() {
        out.push(NUMBERS.get(rest as usize).copied().unwrap_or_default().to_string());
    }
    out.join(" ")
}

/// "1947" is nineteen hundred forty seven.
fn year(n: u64) -> String {
    match n {
        1100..=1999 if n % 100 == 0 => format!("{} सौ", number(n / 100)),
        1100..=1999 => format!("{} सौ {}", number(n / 100), number(n % 100)),
        _ => number(n),
    }
}

/// "3.5" and "1,00,000". Without a digit at the end, a dot is not a part of it.
fn amount(s: &str) -> String {
    let s = s.replace(',', "");
    let (whole, part) = s.split_once('.').unwrap_or((&s, ""));
    let long = whole.len() > 12 || (whole.len() > 1 && whole.starts_with('0'));
    let mut said = if long { digits(whole) } else { number(whole.parse().unwrap_or(0)) };
    if !part.is_empty() {
        said += &format!(" दशमलव {}", digits(part));
    }
    said
}

/// "2.5" is two and a half, and Hindi has a word for that.
fn halves(s: &str) -> Option<String> {
    let whole: u64 = s.strip_suffix(".5")?.parse().ok()?;
    Some(match whole {
        0 => "आधा".to_string(),
        1 => "डेढ़".to_string(),
        2 => "ढाई".to_string(),
        n => format!("साढ़े {}", number(n)),
    })
}

/// How long the number at the beginning is: digits with dots and commas inside.
fn number_len(s: &str) -> usize {
    let mut end = 0;
    let mut dot = false;
    let b = s.as_bytes();
    while end < b.len() {
        match b[end] {
            b'0'..=b'9' => end += 1,
            b',' if !dot && end > 0 && b.get(end + 1..end + 3).is_some_and(|n| n.iter().all(u8::is_ascii_digit)) => end += 1,
            b'.' if !dot && end > 0 && b.get(end + 1).is_some_and(u8::is_ascii_digit) => {
                dot = true;
                end += 1;
            }
            _ => break,
        }
    }
    end
}

/// A clock at the beginning: hour, minute, and how many bytes that were.
fn clock(s: &str) -> Option<(u32, u32, usize)> {
    let h = s.bytes().take_while(u8::is_ascii_digit).count();
    let sign = s[h..].chars().next().filter(|c| matches!(c, ':' | 'h' | 'H'))?;
    let m = s[h + 1..].bytes().take_while(u8::is_ascii_digit).count();
    let (hour, minute): (u32, u32) = (s[..h].parse().ok()?, s[h + 1..h + 1 + m].parse().ok()?);
    let after = s[h + 1 + m..].chars().next();
    (m == 2 && hour < 24 && minute < 60 && !(sign == ':' && after == Some(':'))).then_some((hour, minute, h + 1 + m))
}

/// "4:30" is "half past four", and the part of the day is said before it.
/// `after` is what is said behind: "बजे", or nothing in "4:30-5:30".
fn time(hour: u32, minute: u32, half: Option<bool>, out: &mut Vec<String>, after: &str) {
    let hour24 = match half {
        Some(true) if hour < 12 => hour + 12,
        Some(false) if hour == 12 => 0,
        _ => hour,
    };
    let part = match hour24 {
        4..12 => "सुबह",
        12..16 => "दोपहर",
        16..20 => "शाम",
        _ => "रात",
    };
    let there = out.iter().rev().take(2).any(|w| ["सुबह", "दोपहर", "शाम", "रात", "सवेरे"].contains(&w.as_str())) || (out.last().is_some_and(|l| l == "से") && out.iter().rev().take(6).any(|w| w == part));
    if (half.is_some() || hour24 > 12 || hour24 == 0) && !there {
        say(out, &format!("{part} के"));
    }
    let n = |h: u32| number(u64::from((h + 11) % 12 + 1));
    say(out, &match minute {
        0 => format!("{} {after}", n(hour)),
        15 => format!("सवा {} {after}", n(hour)),
        30 if n(hour) == "एक" => format!("डेढ़ {after}"),
        30 if n(hour) == "दो" => format!("ढाई {after}"),
        30 => format!("साढ़े {} {after}", n(hour)),
        45 if n(hour) == "बारह" => format!("पौन {after}"),
        45 => format!("पौने {} {after}", n(hour + 1)),
        _ => format!("{} बजकर {} मिनट", n(hour), number(u64::from(minute))),
    });
}

/// AM or PM, however it is written.
fn half(s: &str) -> Option<bool> {
    match s.to_lowercase().replace('.', "").as_str() {
        "am" => Some(false),
        "pm" => Some(true),
        _ => None,
    }
}

/// "27/12/2026" or "2026-12-27", and how long it is.
fn date(s: &str) -> Option<(String, usize)> {
    let len = s.bytes().take_while(|b| b.is_ascii_digit() || matches!(b, b'/' | b'-' | b'.')).count();
    let all = s[..len].trim_end_matches(['/', '-', '.']);
    let sign = ['/', '-', '.'].into_iter().find(|c| all.contains(*c))?;
    let parts: Vec<&str> = all.split(sign).collect();
    let [a, b, c] = parts[..] else { return None };
    let (d, m, y) = if a.len() == 4 { (c, b, a) } else { (a, b, c) };
    if y.len() != 4 || d.len() > 2 || m.len() > 2 {
        return None;
    }
    let (mut d, mut m, y): (u64, usize, u64) = (d.parse().ok()?, m.parse().ok()?, y.parse().ok()?);
    if m > 12 && d <= 12 {
        (d, m) = (m as u64, d as usize);
    }
    if d == 0 || d > 31 {
        return None;
    }
    Some((format!("{} {} {}", number(d), MONTHS.get(m.checked_sub(1)?)?, year(y)), all.len()))
}

/// The ending of "5वीं", with the words that are irregular.
fn ordinal(n: u64, ending: &str) -> String {
    let (stem, short) = match n {
        1 => ("पहल", true),
        2 => ("दूसर", true),
        3 => ("तीसर", true),
        4 => ("चौथ", true),
        6 => ("छठ", true),
        _ => ("", false),
    };
    let short_ending = if ending.contains('ी') { "ी" } else if ending.contains('े') { "े" } else { "ा" };
    if short { format!("{stem}{short_ending}") } else if n == 100 { format!("सौ{ending}") } else { format!("{}{ending}", number(n)) }
}

/// The unit that a text begins with, and how long it is there.
fn unit(s: &str) -> Option<(&'static str, usize)> {
    UNITS.iter().find(|u| s.starts_with(u.0) && !s[u.0.len()..].starts_with(|c: char| is_letter(c) || c == '/')).map(|u| (u.1, u.0.len()))
}

/// A word without the marks around it. It gives how many of the following words
/// have been said with it.
fn one(w: &str, next: &str, third: &str, out: &mut Vec<String>) -> usize {
    if let Some(m) = crate::pc::MONTHS.iter().position(|m| w.len() >= 3 && m.starts_with(w)).filter(|_| w.len() > 4 || next.starts_with(|c: char| c.is_ascii_digit()) || out.last().is_some_and(|l| NUMBERS.contains(&l.as_str()))) {
        out.push(MONTHS[m].to_string());
        return 0;
    }
    // Of an address only the name of the site matters, and of a path the file.
    let site = w.split_once("://").map(|(_, rest)| rest).or_else(|| w.starts_with("www.").then_some(w));
    let w = match site {
        Some(s) => s.trim_start_matches("www.").split(['/', '?', '#']).next().unwrap_or_default(),
        None => w.rsplit('\\').next().unwrap_or_default(),
    };
    let w = match w.split_once('/') {
        Some((site, _)) if site.rsplit_once('.').is_some_and(|(_, e)| ENDINGS.iter().take(11).any(|x| x.0 == e)) => site,
        _ => w,
    };
    if w == "x" && next.starts_with(|c: char| c.is_ascii_digit()) && !out.is_empty() {
        out.push("गुणा".to_string());
        return 0;
    }
    let mut rest = w;
    let mut used = 0;
    while let Some(c) = rest.chars().next() {
        let before = w[..w.len() - rest.len()].chars().next_back();
        // A sign of money before its number.
        if let Some(m) = MONEY.iter().find(|m| rest.starts_with(m.0) && before.is_none_or(|b| !is_letter(b))) {
            let tail = rest[m.0.len()..].trim_start_matches('.');
            let len = number_len(tail);
            // "$20-30" is twenty to thirty dollars.
            if let Some(more) = tail[len..].strip_prefix(['-', '\u{2013}']).filter(|_| len > 0).map(|t| t.strip_prefix(m.0).unwrap_or(t))
                && number_len(more) > 0
            {
                say(out, &format!("{} से", amount(&tail[..len])));
                money(&more[..number_len(more)], m, None, out);
                rest = &more[number_len(more)..];
                continue;
            }
            if len > 0 {
                let after = &tail[len..];
                let scale = if after.is_empty() { scale(next) } else { None };
                money(&tail[..len], m, scale.or(match after { "K" | "k" => Some("हज़ार"), "M" => Some("मिलियन"), "B" => Some("बिलियन"), _ => None }), out);
                used = usize::from(scale.is_some());
                rest = if scale.is_none() && matches!(after, "K" | "k" | "M" | "B") { "" } else { after };
                continue;
            }
            // "Rs 500"
            let len = number_len(next);
            if tail.is_empty() && before.is_none() && len > 0 && len == next.len() {
                let scale = scale(third.trim_end_matches(|c: char| ".,!?;:)\u{964}".contains(c)));
                money(next, m, scale, out);
                return 1 + usize::from(scale.is_some());
            }
        }
        if c.is_ascii_digit() {
            let (more, len) = figures(rest, before, next, out);
            used = more;
            rest = &rest[len.max(1)..];
            continue;
        }
        if is_letter(c) {
            let len = rest.find(|c: char| !is_letter(c) && !"'\u{2019}\u{200C}\u{200D}".contains(c)).unwrap_or(rest.len());
            // The number behind it is a word of its own.
            let len = rest[..len].find(|c: char| c.is_ascii_digit()).unwrap_or(len);
            let joined = LATIN.iter().filter(|l| l.0.contains('-')).find(|l| rest.get(..l.0.len()).is_some_and(|r| r.eq_ignore_ascii_case(l.0)));
            if let Some((name, _)) = joined {
                out.push(rest[..name.len()].to_string());
                rest = &rest[name.len()..];
                continue;
            }
            letters(&rest[..len], before == Some('.'), w, out);
            rest = &rest[len..];
            continue;
        }
        let after = rest[c.len_utf8()..].chars().next();
        let (inside, figure) = (before.is_some() && after.is_some(), |c: Option<char>| c.is_some_and(|c| c.is_ascii_digit()));
        let word = match c {
            // "B.Tech" has a dot that nobody says.
            '.' if inside && !abbreviation(w) && !(after.is_some_and(char::is_uppercase) && rest.len() + 1 == w.len()) => "डॉट",
            '@' => "ऐट",
            '&' => "और",
            '%' => "प्रतिशत",
            '+' => "प्लस",
            '=' => "बराबर",
            '\u{D7}' => "गुणा",
            '\u{F7}' => "भाग",
            '\u{BD}' => "आधा",
            '\u{BC}' => "पाव",
            '\u{BE}' => "पौन",
            '#' if figure(after) => "नंबर",
            '#' if after.is_some() => "हैशटैग",
            '~' | '\u{2248}' if figure(after) => "लगभग",
            '-' if (figure(after) || MONEY.iter().any(|m| rest[1..].strip_prefix(m.0).is_some_and(|n| figure(n.chars().next())))) && before.is_none_or(|b| "=+(\u{D7}*".contains(b)) => "माइनस",
            '-' | '\u{2013}' if figure(before) && figure(after) => "से",
            '/' if figure(before) && figure(after) => "बटा",
            '\u{20B9}' => "रुपये",
            '$' => "डॉलर",
            '\u{20AC}' => "यूरो",
            '\u{A3}' => "पाउंड",
            '\u{B0}' => "डिग्री",
            _ => "",
        };
        if word.is_empty() && inside && matches!(c, ',' | ';' | ':' | '!' | '?' | '\u{2013}' | '\u{2014}' | '(' | '\u{964}' | '\u{2026}') {
            if let Some(l) = out.last_mut().filter(|l| l.ends_with(is_letter)) {
                l.push(if matches!(c, '\u{2013}' | '\u{2014}' | '(' | '\u{2026}') { ',' } else { c });
            }
        }
        // "धीरे-धीरे" stays one word.
        if c == '-' && word.is_empty() && inside && before.is_some_and(is_hindi) && after.is_some_and(is_hindi) {
            let len = rest[1..].find(|c: char| !is_hindi(c)).map_or(rest.len(), |l| l + 1);
            if let Some(l) = out.last_mut() {
                l.push_str(&rest[..len]);
            }
            rest = &rest[len..];
            continue;
        }
        say(out, word);
        rest = &rest[c.len_utf8()..];
    }
    used
}

/// "U.S" or "ए.पी.जे" has only single letters.
fn abbreviation(w: &str) -> bool {
    let short = |p: &str| p.chars().count() < 2 || (p.chars().count() < 4 && p.chars().all(is_hindi));
    w.contains('.') && w.starts_with(char::is_alphabetic) && w.split('.').all(short)
}

fn scale(next: &str) -> Option<&'static str> {
    SCALES.iter().find(|s| s.0 == next.to_lowercase()).map(|s| s.1)
}

fn money(n: &str, m: &(&str, &str, &str, &str), scale: Option<&str>, out: &mut Vec<String>) {
    if let Some(scale) = scale {
        say(out, &format!("{} {scale} {}", halves(n).unwrap_or_else(|| amount(n)), m.2));
        return;
    }
    match n.split_once('.') {
        Some((whole, cents)) if cents.len() == 2 && cents != "00" => say(out, &format!("{} {} {} {}", amount(whole), if whole == "1" { m.1 } else { m.2 }, number(cents.parse().unwrap_or(0)), m.3)),
        _ => {
            let n = n.strip_suffix(".00").unwrap_or(n);
            say(out, &format!("{} {}", amount(n), if n == "1" { m.1 } else { m.2 }));
        }
    }
}

/// A text that begins with a digit: how many of the following words are said with
/// it, and how many bytes have been read.
fn figures(s: &str, before: Option<char>, next: &str, out: &mut Vec<String>) -> (usize, usize) {
    if let Some((said, len)) = date(s) {
        say(out, &said);
        return (0, len);
    }
    if let Some((h, m, len)) = clock(s) {
        let rest = &s[len..];
        let joined = half(rest);
        if joined.is_some() || !rest.starts_with(is_letter) {
            let apart = if rest.is_empty() { half(next) } else { None };
            // In "4:30-5:30 PM", both are in the afternoon.
            let second = rest.strip_prefix(['-', '\u{2013}']).and_then(|r| clock(r).map(|c| &r[c.2..]));
            let joined = joined.or(second.and_then(|r| half(r).or(half(next).filter(|_| r.is_empty()))));
            let lasts = rest.is_empty() && next.starts_with("घंट");
            let again = rest.is_empty() && next == "बजे";
            time(h, m, joined.or(apart), out, if rest.starts_with(['-', '\u{2013}']) || lasts { "" } else { "बजे" });
            let at = rest.is_empty() && next == "पर"; // "at half past four" needs no word for "at"
            return (usize::from(apart.is_some() || again || at), if half(rest).is_some() { s.len() } else { len });
        }
    }
    let plain = s.bytes().take_while(u8::is_ascii_digit).count();
    // A clock with seconds is how long something takes.
    let parts: Vec<&str> = s.split(':').collect();
    if let [h, m, sec] = parts[..]
        && [h, m, sec].iter().all(|p| !p.is_empty() && p.len() <= 2 && p.bytes().all(|b| b.is_ascii_digit()))
    {
        for (n, name) in [(h, "घंटे"), (m, "मिनट"), (sec, "सेकंड")] {
            if n.bytes().any(|b| b != b'0') {
                say(out, &format!("{} {name}", number(n.parse().unwrap_or(0))));
            }
        }
        return (0, s.len());
    }
    let len = number_len(s);
    let (n, rest) = (&s[..len], &s[len..]);
    // A version or an address of a PC: "1.2.3".
    let dots = s.bytes().take_while(|b| b.is_ascii_digit() || *b == b'.').count();
    if s[..dots].trim_end_matches('.').matches('.').count() > 1 {
        let all = s[..dots].trim_end_matches('.');
        let said: Vec<String> = all.split('.').map(|p| if p.len() > 4 { digits(p) } else { number(p.parse().unwrap_or(0)) }).collect();
        say(out, &said.join(" पॉइंट "));
        return (0, all.len());
    }
    // "3-5 km" and "+91 98765 43210": the digits of a telephone one by one.
    let whole = plain == len;
    if whole && (len >= 10 || before == Some('+') && len == 2 && next.starts_with(|c: char| c.is_ascii_digit()) || rest.is_empty() && len == 5 && (next.len() == 5 && next.bytes().all(|b| b.is_ascii_digit()) || out.iter().rev().take(5).all(|l| l.len() > 2 && NUMBERS[..10].contains(&l.as_str())) && out.len() > 4)) {
        // In two halves, so that somebody can write them down.
        match n.len() {
            10 => say(out, &format!("{}, {}", digits(&n[..5]), digits(&n[5..]))),
            _ => say(out, &digits(n)),
        }
        return (0, len);
    }
    let value: u64 = n.replace(',', "").parse().unwrap_or(0);
    if before.is_some_and(|b| b.is_ascii_alphabetic()) || (len == 1 && matches!(rest, "K" | "D" | "G" | "k" | "d")) {
        // "F5" and "4K"
        match DIGITS.get(value as usize).filter(|_| whole) {
            Some(d) => say(out, d),
            None => say(out, &amount(n)),
        }
        return (0, len);
    }
    if whole && let Some(l) = ["वां", "वाँ", "वीं", "वी", "वें", "वे", "st", "nd", "rd", "th"].iter().find(|l| **l == rest || (rest.is_empty() && **l == next && !l.is_ascii())) {
        let month = l.is_ascii() && (crate::pc::MONTHS.iter().any(|m| *m == next) || MONTHS.contains(&next));
        say(out, &if month { number(value) } else { ordinal(value, if l.is_ascii() { "वाँ" } else { l }) });
        return (usize::from(rest.is_empty()), s.len());
    }
    // "2रा" and "6ठी"
    if whole && rest.chars().count() == 2 && matches!((value, rest.chars().next()), (1, Some('ल')) | (2 | 3, Some('र')) | (4, Some('थ')) | (6, Some('ठ'))) {
        say(out, &ordinal(value, rest));
        return (0, s.len());
    }
    // "1920x1080", but "5×3" is a sum.
    if let Some(by) = rest.chars().next().filter(|c| matches!(c, 'x' | 'X' | '\u{D7}'))
        && rest[by.len_utf8()..].starts_with(|c: char| c.is_ascii_digit())
        && (by != '\u{D7}' || len > 2)
    {
        say(out, &format!("{} बाय", amount(n)));
        return (0, len + by.len_utf8());
    }
    if s == "24/7" {
        say(out, "चौबीसों घंटे");
        return (0, s.len());
    }
    if s == "1/2" {
        say(out, "आधा");
        return (0, s.len());
    }
    // What follows, joined to it or as the next word.
    let what = if rest.is_empty() { next } else { rest };
    let took = |l: usize| if rest.is_empty() { (1, len) } else { (0, len + l) };
    if whole && (1..=12).contains(&value) && let Some(h) = half(what) {
        time(value as u32, 0, Some(h), out, "बजे");
        return took(rest.len());
    }
    if let Some(m) = MONEY.iter().find(|m| m.0 == what || (rest.is_empty() && next.strip_suffix('.') == Some(m.0))) {
        money(n, m, None, out);
        return took(rest.len());
    }
    if let Some(scale) = scale(what).or_else(|| (rest == "K" || rest == "k").then_some("हज़ार")) {
        say(out, &format!("{} {scale}", halves(n).unwrap_or_else(|| amount(n))));
        return took(rest.len());
    }
    if let Some(u) = unit(what).filter(|u| !rest.is_empty() || u.1 == next.len()) {
        let n = halves(n).filter(|_| HALVES.contains(&u.0)).unwrap_or_else(|| amount(n));
        say(out, &format!("{n} {}", if n == "एक" && u.0 == "घंटे" { "घंटा" } else { u.0 }));
        return took(u.1);
    }
    let years = ["सन", "सन्", "साल", "वर्ष"].iter().chain(&MONTHS).any(|m| out.last().is_some_and(|l| l.trim_end_matches(',') == *m)) || ["में", "से", "तक", "ई", "का", "की", "के"].contains(&next);
    let span = (1900..2000).contains(&value) && (rest.starts_with(['-', '\u{2013}']) || before == Some('-'));
    if len == 4 && whole && (years && rest.is_empty() || span) {
        say(out, &year(value));
        return (0, len);
    }
    let half = halves(n).filter(|_| rest.is_empty() && HALVES.contains(&next));
    say(out, &half.unwrap_or_else(|| amount(n)));
    (0, len)
}

/// Letters without anything between them.
fn letters(l: &str, after_dot: bool, whole: &str, out: &mut Vec<String>) {
    let low = l.to_lowercase();
    if let Some((_, said)) = ENDINGS.iter().find(|e| after_dot && e.0 == low) {
        return say(out, said);
    }
    if l == "किमी" {
        return say(out, "किलोमीटर");
    }
    if LATIN.iter().any(|e| e.0 == low) || !is_acronym(l) && !(abbreviation(whole) && l.is_ascii()) {
        return out.push(l.to_string());
    }
    say(out, &spell(l));
}

/// "PC" and "USBs", but not "I" or a word that is shouted.
fn is_acronym(l: &str) -> bool {
    let caps = l.strip_suffix('s').unwrap_or(l);
    let sounds = |c: char| "AEIOUY".contains(c);
    // Nobody can say "HDMI" as a word.
    let hard = matches!(caps.as_bytes(), [a, b, ..] if !sounds(char::from(*a)) && *a != b'S' && !b"AEIOUYRLHW".contains(b));
    (1..=5).contains(&caps.len()) && l != "As" && l != "Is" && l != "Us" && caps.bytes().all(|b| b.is_ascii_uppercase()) && !(caps.len() >= 4 && caps.chars().any(sounds) && !caps.contains("PI") && !hard)
}

fn spell(l: &str) -> String {
    l.chars().filter_map(|c| LETTERS.get((c.to_ascii_lowercase() as usize).checked_sub(97)?).copied()).collect::<Vec<_>>().join(" ")
}

// ---------------------------------------------------------------- phonemes

/// The words with their phonemes, in the letters that Kokoro knows.
pub fn sounds(text: &str) -> Vec<Sound> {
    let mut out: Vec<Sound> = Vec::new();
    // Alone, "ठीक है" needs its second word, too, and "हाँ, ज़रूर" is said without
    // a pause. Otherwise the men's voices swallow such short answers.
    let short = text.split_whitespace().count() <= 3;
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let run = |f: fn(char) -> bool| rest.find(|c| !f(c)).unwrap_or(rest.len());
        let joiner = |c: char| matches!(c, '\u{200C}' | '\u{200D}');
        let (len, phonemes) = if is_hindi(c) {
            let len = rest.find(|c| !is_hindi(c) && !joiner(c)).unwrap_or(rest.len());
            (len, word(&rest[..len], short))
        } else if matches!(c, '\u{A00}'..='\u{A65}' | '\u{A70}'..='\u{A7F}') {
            let len = run(|c| matches!(c, '\u{A00}'..='\u{A65}' | '\u{A70}'..='\u{A7F}' | '\u{200C}' | '\u{200D}'));
            (len, words(&from_gurmukhi(&rest[..len])))
        } else if ascii_digit(gurmukhi_letter(c)).is_ascii_digit() {
            let len = run(|c| ascii_digit(gurmukhi_letter(c)).is_ascii_digit());
            let plain: String = rest[..len].chars().map(|c| ascii_digit(gurmukhi_letter(c))).collect();
            (len, words(&amount(&plain)))
        } else if c.is_alphabetic() {
            let len = rest.find(|c: char| !c.is_alphabetic() && !matches!(c, '\'' | '\u{2019}' | '\u{300}'..='\u{36F}')).unwrap_or(rest.len());
            let joined = LATIN.iter().find(|l| l.0.contains('-') && rest.get(..l.0.len()).is_some_and(|r| r.eq_ignore_ascii_case(l.0)));
            let len = joined.map_or(len, |l| l.0.len());
            (len, latin(&rest[..len]))
        } else {
            let said = match c {
                '\u{964}' | '\u{965}' => ".",
                '.' => ".",
                ',' if short && out.last().is_some_and(|l| matches!(l.text.as_str(), "हाँ" | "हां" | "जी")) => "",
                ',' => ",",
                '!' => "!",
                '?' => "?",
                ':' => ":",
                ';' => ";",
                '\u{2026}' => "\u{2026}",
                '\u{2014}' | '\u{2013}' => "\u{2014}",
                '-' | '/' | '_' => " ",
                c if c.is_whitespace() => " ",
                _ => "",
            };
            (c.len_utf8(), said.to_string())
        };
        // A space belongs to what is before it.
        if c == ' ' && let Some(last) = out.last_mut().filter(|l| !l.whitespace) {
            last.whitespace = true;
        } else {
            out.push(Sound { text: rest[..len].to_string(), phonemes, whitespace: false });
        }
        rest = &rest[len..];
    }
    out
}

/// Several words in Devanagari.
fn words(text: &str) -> String {
    text.split_whitespace().map(|w| word(w, false)).collect::<Vec<_>>().join(" ")
}

/// A Latin word in a Hindi sentence.
fn latin(w: &str) -> String {
    let low = w.to_lowercase();
    if let Some((_, said)) = LATIN.iter().find(|l| l.0 == low) {
        return words(said);
    }
    if is_acronym(w) || (w.is_ascii() && !low.contains(['a', 'e', 'i', 'o', 'u', 'y'])) {
        return words(&spell(w));
    }
    let english: String = super::english_sounds(w).iter().map(|s| s.phonemes.as_str()).collect();
    accent(&english)
}

/// English phonemes as somebody from Delhi says them.
fn accent(english: &str) -> String {
    let mut out = String::new();
    let all: Vec<char> = english.chars().collect();
    let mut i = 0;
    while let Some(&c) = all.get(i) {
        let next = all.get(i + 1).copied();
        i += 1;
        let said = match c {
            'A' => "eː",
            'O' | 'Q' => "oː",
            'I' => "aːɪ",
            'W' => "aːʊ",
            'Y' => "ɔːɪ",
            'ɹ' => "ɾ",
            't' | 'T' | 'ɾ' => "ʈ",
            'd' => "ɖ",
            'θ' => "tʰ",
            'ð' => "d",
            'w' => "ʋ",
            'ʧ' => "c",
            'ʤ' => "ɟ",
            'v' => "ʋ",
            'æ' => "ɛː",
            'ɑ' => "aː",
            'ɔ' => "ɔː",
            'ɜ' | 'ɚ' => "əɾ",
            'ə' if next.is_none() => "aː",
            'ᵊ' | 'ᵻ' | 'ɐ' => "ə",
            'i' if next != Some('ː') => "iː",
            'u' if next != Some('ː') => "uː",
            'ː' if out.ends_with('ː') => "",
            '\u{201C}' | '\u{201D}' | '"' | '(' | ')' => "",
            _ => {
                out.push(c);
                continue;
            }
        };
        if matches!(c, 'ɜ' | 'ɚ') && next == Some('ɹ') {
            i += 1;
        }
        out += said;
    }
    out
}

/// One sound of a word.
#[derive(Clone, Copy, Debug)]
struct Seg {
    ipa: &'static str,
    kind: Kind,
    long: bool,
    nasal: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Consonant,
    Vowel,
    /// The short a that is not written. It may be silent.
    Hidden,
}

fn consonant(c: char, dot: bool) -> Option<&'static str> {
    Some(match (c, dot) {
        ('क', false) => "k",
        ('क', true) | ('\u{958}', _) => "k",
        ('ख', _) | ('\u{959}', _) => "kʰ",
        ('ग', _) | ('\u{95A}', _) => "ɡ",
        ('घ', _) => "ɡʰ",
        ('ङ', _) => "ŋ",
        // Not ʧ and ʤ, which are English: with these, "भेजने" became "भरने".
        ('च', _) => "c",
        ('छ', _) => "cʰ",
        ('ज', false) => "ɟ",
        ('ज', true) | ('\u{95B}', _) => "z",
        ('झ', false) => "ɟʰ",
        ('झ', true) => "ʒ",
        ('ञ', _) => "n",
        ('ट', _) => "ʈ",
        ('ठ', _) => "ʈʰ",
        ('ड', false) => "ɖ",
        ('ड', true) | ('\u{95C}', _) => "ɽ",
        ('ढ', false) => "ɖʰ",
        ('ढ', true) | ('\u{95D}', _) => "ɻʰ",
        ('ण', _) => "ɳ",
        ('त', _) => "t",
        ('थ', _) => "tʰ",
        ('द', _) => "d",
        ('ध', _) => "dʰ",
        ('न', _) | ('\u{929}', _) => "n",
        ('प', _) => "p",
        ('फ', false) => "pʰ",
        ('फ', true) | ('\u{95E}', _) => "f",
        ('ब', _) => "b",
        ('भ', _) => "bʰ",
        ('म', _) => "m",
        ('य', _) | ('\u{95F}', _) => "j",
        ('र', _) | ('\u{931}', _) => "ɾ",
        ('ल', _) | ('ळ', _) | ('\u{934}', _) => "l",
        ('व', _) => "ʋ",
        ('श', _) => "ʃ",
        ('ष', _) => "ʃ",
        ('स', _) => "s",
        ('ह', _) => "h",
        ('\u{978}'..='\u{97F}', _) => "",
        _ => return None,
    })
}

/// A vowel, as a letter or as a sign on a consonant, and whether it is long.
fn vowel(c: char) -> Option<(&'static str, bool)> {
    Some(match c {
        'अ' => ("ə", false),
        'आ' | 'ा' => ("a", true),
        'इ' | 'ि' => ("ɪ", false),
        'ई' | 'ी' => ("i", true),
        'उ' | 'ु' => ("ʊ", false),
        'ऊ' | 'ू' => ("u", true),
        'ए' | 'े' | '\u{90E}' | '\u{946}' => ("e", true),
        'ऐ' | 'ै' | 'ऍ' | 'ॅ' | 'ॲ' => ("ɛ", true),
        'ओ' | 'ो' | '\u{912}' | '\u{94A}' => ("o", true),
        'औ' | 'ौ' | 'ऑ' | 'ॉ' => ("ɔ", true),
        _ => return None,
    })
}

/// Letters with a dot are one letter, and signs that nobody hears are gone.
fn composed(w: &str) -> String {
    let mut out = String::new();
    for c in w.chars() {
        let dotted = match (c, out.chars().next_back()) {
            ('\u{93C}', Some('क')) => '\u{958}',
            ('\u{93C}', Some('ख')) => '\u{959}',
            ('\u{93C}', Some('ग')) => '\u{95A}',
            ('\u{93C}', Some('ज')) => '\u{95B}',
            ('\u{93C}', Some('ड')) => '\u{95C}',
            ('\u{93C}', Some('ढ')) => '\u{95D}',
            ('\u{93C}', Some('फ')) => '\u{95E}',
            ('\u{93C}', _) | ('\u{200C}' | '\u{200D}', _) => continue,
            _ => {
                out.push(c);
                continue;
            }
        };
        out.pop();
        out.push(dotted);
    }
    out
}

/// The word as it is said, but still in Devanagari.
fn respelt(w: &str) -> String {
    let w = composed(w);
    if let Some((_, said)) = RESPELT.iter().find(|r| composed(r.0) == w) {
        return composed(said);
    }
    let undotted = |s: &str| s.replace('\u{95B}', "ज");
    if w.contains('ज') && let Some(z) = ZED.iter().map(|z| composed(z)).find(|z| w.starts_with(&undotted(z))) {
        return z.clone() + &w[undotted(&z).len()..];
    }
    if w.contains('फ') && !NO_F.iter().any(|n| w.starts_with(&composed(n))) {
        return w.replace('फ', "\u{95E}");
    }
    without_y(&w)
}

/// "गयी" and "गई" are one word, and so are "चाहिये" and "चाहिए".
fn without_y(w: &str) -> String {
    let all: Vec<char> = w.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while let Some(&c) = all.get(i) {
        let sign = all.get(i + 1).copied();
        let inside = i > 0 && !matches!(all.get(i - 1), Some('\u{94D}' | 'ं' | 'ँ'));
        match (c, sign) {
            ('य', Some('ी')) if inside => out.push('ई'),
            ('य', Some('े')) if inside => out.push('ए'),
            _ => {
                out.push(c);
                i += 1;
                continue;
            }
        }
        i += 2;
    }
    out
}

/// The sounds of a word that is written as it is said.
fn segments(w: &str) -> Vec<Seg> {
    let all: Vec<char> = w.chars().collect();
    let mut out: Vec<Seg> = Vec::new();
    let seg = |ipa, kind, long| Seg { ipa, kind, long, nasal: false };
    let mut i = 0;
    while let Some(&c) = all.get(i) {
        i += 1;
        let next = all.get(i).copied();
        if let Some(ipa) = consonant(c, false) {
            // ज्ञ is said as "gy".
            if c == 'ज' && next == Some('\u{94D}') && all.get(i + 1) == Some(&'ञ') {
                out.push(seg("ɡ", Kind::Consonant, false));
                out.push(seg("j", Kind::Consonant, false));
                i += 2;
            } else {
                out.push(seg(ipa, Kind::Consonant, false));
            }
            match all.get(i).copied() {
                Some('\u{94D}') => i += 1,
                Some('ऽ') => {
                    out.push(seg("ə", Kind::Vowel, false));
                    i += 1;
                }
                Some('ृ' | 'ॄ') | Some('ऺ'..='ऻ') => {}
                Some(s) if vowel(s).is_some() && !matches!(s, '\u{904}'..='\u{914}' | '\u{972}'..='\u{977}') => {}
                _ => out.push(seg("ə", Kind::Hidden, false)),
            }
        } else if let Some((ipa, long)) = vowel(c) {
            out.push(seg(ipa, Kind::Vowel, long));
        } else if matches!(c, 'ऋ' | 'ृ' | 'ॠ' | 'ॄ') {
            out.push(seg("ɾ", Kind::Consonant, false));
            out.push(seg("ɪ", Kind::Vowel, false));
        } else if matches!(c, 'ं' | 'ँ') {
            let Some(last) = out.last_mut().filter(|l| l.kind != Kind::Consonant) else { continue };
            last.kind = Kind::Vowel;
            // A long vowel goes through the nose, and so does a short one with a moon.
            // Otherwise the nose has a sound of its own, made where the next one is.
            let nose = match next {
                _ if last.long || c == 'ँ' => "",
                Some('क'..='ङ' | '\u{958}'..='\u{95A}' | 'ह') => "ŋ",
                Some('ट'..='ण' | '\u{95C}' | '\u{95D}') => "ɳ",
                Some('प'..='म' | '\u{95E}' | 'व') => "m",
                Some(n) if consonant(n, false).is_some() => "n",
                _ => "",
            };
            last.nasal = nose.is_empty();
            if !nose.is_empty() {
                out.push(seg(nose, Kind::Consonant, false));
            }
        } else if c == 'ः' && next.is_none() {
            out.push(seg("h", Kind::Consonant, false));
        }
    }
    out
}

/// Take out the short a's that are written but not said.
fn without_silent(all: &mut Vec<Seg>) {
    let vowel = |s: Option<&Seg>| s.is_some_and(|s| s.kind != Kind::Consonant);
    // At the end of a word, except after sounds that need one to be heard.
    if all.iter().filter(|s| s.kind != Kind::Consonant).count() > 1 && all.last().is_some_and(|l| l.kind == Kind::Hidden) {
        let n = all.len();
        let hard = |s: &Seg| s.kind == Kind::Consonant && !matches!(s.ipa, "ɾ" | "l" | "j" | "ʋ" | "m" | "n" | "ɳ" | "ŋ");
        let soft = |s: &Seg| matches!(s.ipa, "ɾ" | "l" | "j" | "ʋ" | "m" | "n" | "ɳ");
        if !(n >= 3 && soft(&all[n - 2]) && (hard(&all[n - 3]) || (all[n - 2].ipa == "j" && all[n - 3].kind == Kind::Consonant))) {
            all.pop();
        } else if let Some(l) = all.last_mut() {
            l.kind = Kind::Vowel;
        }
    }
    // In the middle from right to left, between one consonant on each side.
    let mut i = all.len();
    while i > 0 {
        i -= 1;
        let single = |i: usize| all.get(i).is_some_and(|s| s.kind == Kind::Consonant);
        if all[i].kind != Kind::Hidden || i < 2 || !single(i - 1) || !single(i + 1) || !vowel(all.get(i + 2)) {
            continue;
        }
        // Two consonants before it need it, except where an English word ends: "डेस्कटॉप".
        let english = matches!((all[i - 2].ipa, all[i - 1].ipa), (_, "ʈ" | "ɖ") | ("s", "k")) && all[i + 2].kind == Kind::Vowel;
        if vowel(all.get(i - 2)) || (english && i >= 3) {
            all.remove(i);
        }
    }
}

/// Where the stress is: on the heaviest syllable, and the last one counts less.
fn stressed(all: &[Seg]) -> Option<usize> {
    let vowels: Vec<usize> = (0..all.len()).filter(|i| all[*i].kind != Kind::Consonant).collect();
    let weight = |k: usize| {
        let from = vowels[k];
        let to = vowels.get(k + 1).copied();
        let between = to.unwrap_or(all.len()) - from - 1;
        let coda = if to.is_some() { between.saturating_sub(1) } else { between };
        1 + usize::from(all[from].long) + usize::from(coda > 0)
    };
    let last = vowels.len().checked_sub(1)?;
    let of = |k: usize| if k == last { weight(k).saturating_sub(1) } else { weight(k) };
    let most = (0..=last).map(of).max()?;
    let best = if of(last) == most && weight(last) == 3 {
        last
    } else if most <= 1 {
        0
    } else {
        (0..last).rev().find(|k| of(*k) == most).unwrap_or(last)
    };
    Some(vowels[best])
}

/// The phonemes of a word in Devanagari. If it is `strong`, a little word is
/// stressed as well.
fn word(w: &str, strong: bool) -> String {
    let said = respelt(w);
    let mut all = segments(&said);
    without_silent(&mut all);
    let stress = stressed(&all).filter(|_| strong || !WEAK.contains(&said.as_str()));
    let mut out = String::new();
    for (i, s) in all.iter().enumerate() {
        if s.kind != Kind::Consonant && stress == Some(i) {
            out.push('ˈ');
        }
        // An a before an h that ends the syllable is an open e: "रहना", "शहर".
        let h = all.get(i + 1).is_some_and(|n| n.ipa == "h") && all.get(i + 2).is_none_or(|n| n.kind == Kind::Consonant || n.ipa == "ə");
        out += match s.ipa {
            // Kokoro has the letter ɽ, but has never learned it: one hears an s. Best
            // are ɖ, and ɻ in "उड़ान", which became "उदान" otherwise.
            "ɽ" if i > 0 && all[i - 1].ipa == "ʊ" => "ɻ",
            "ɽ" => "ɖ",
            "ə" if h => "ɛ",
            "ə" if stress == Some(i) => "ʌ",
            ipa => ipa,
        };
        if s.nasal {
            out.push('\u{303}');
        }
        if s.long {
            out.push('ː');
        }
    }
    out
}

// ---------------------------------------------------------------- Gurmukhi

/// The letter of Devanagari at the same place. Both alphabets have one plan.
fn gurmukhi_letter(c: char) -> char {
    match c {
        '\u{A5C}' => '\u{95C}',
        '\u{A01}'..='\u{A39}' | '\u{A3C}'..='\u{A4D}' | '\u{A59}'..='\u{A5B}' | '\u{A5E}' | '\u{A66}'..='\u{A6F}' => char::from_u32(c as u32 - 0x100).unwrap_or(c),
        c => c,
    }
}

/// Punjabi in the letters of Hindi, for a voice that has only learned these.
pub fn from_gurmukhi(text: &str) -> String {
    let mut out = String::new();
    let all: Vec<char> = text.chars().collect();
    let mut i = 0;
    while let Some(&c) = all.get(i) {
        i += 1;
        match c {
            '\u{A70}' => out.push('ं'),
            // The next consonant is said twice, the first time without a breath.
            '\u{A71}' => {
                let next = all.get(i).map(|c| gurmukhi_letter(*c));
                let first = match next {
                    Some('ख') => 'क',
                    Some('घ') => 'ग',
                    Some('छ') => 'च',
                    Some('झ') => 'ज',
                    Some('ठ') => 'ट',
                    Some('ढ') => 'ड',
                    Some('थ') => 'त',
                    Some('ध') => 'द',
                    Some('फ') => 'प',
                    Some('भ') => 'ब',
                    Some(n) if consonant(n, false).is_some() => n,
                    _ => continue,
                };
                out.push(first);
                out.push('\u{94D}');
            }
            '\u{A72}' => out.push('इ'),
            '\u{A73}' => out.push('उ'),
            '\u{A74}' => out += "इक ओंकार",
            '\u{A75}' => out += "\u{94D}य",
            '\u{A51}' => {}
            c => out.push(gurmukhi_letter(c)),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(text: &str) -> String {
        sounds(text).iter().map(|s| s.phonemes.clone() + if s.whitespace { " " } else { "" }).collect()
    }

    /// Every letter that Kokoro has learned and that is used here.
    const KNOWN: &str = ";:,.!?\u{2014}\u{2026} \u{303}ʣʤʧʦAIOQSTWYᵊabcdefhijklmnopqrstuvwxyzɑɐɒæβɔɕçɖðəɚɛɜɟɡɥɨɪʝɯɰŋɳɲɴøɸθœɹɾɻʁɽʂʃʈʊʋʌɣɤχʎʒʔˈˌːʰʲᵻ";

    #[test]
    fn says_what_is_meant() {
        for (written, said) in [
            ("अभी 4:30 बजे हैं।", "अभी साढ़े चार बजे हैं।"),
            ("मीटिंग 16h30 पर है, 9:05 PM को कॉल।", "मीटिंग शाम के साढ़े चार बजे है, रात के नौ बजकर पाँच मिनट को कॉल।"),
            ("शाम 7:45 बजे से रात 10 बजे तक, 6 AM", "शाम पौने आठ बजे से रात दस बजे तक, सुबह के छह बजे"),
            ("4:30-5:30 बजे, 2:30 बजे, 1:30 घंटे", "साढ़े चार से साढ़े पाँच बजे, ढाई बजे, डेढ़ घंटे"),
            ("तापमान -5°C से 32 °C तक, 28°", "तापमान माइनस पाँच डिग्री से बत्तीस डिग्री तक, अट्ठाईस डिग्री"),
            ("₹500, Rs. 1,50,000 या $4.50, €20 और £1.", "पाँच सौ रुपये, एक लाख पचास हज़ार रुपये या चार डॉलर पचास सेंट, बीस यूरो और एक पाउंड."),
            ("₹2.5 करोड़ और $3 million, 500 रु. में", "ढाई करोड़ रुपये और तीन मिलियन डॉलर, पाँच सौ रुपये में"),
            ("27/12/2026 को, 2026-12-30, 5 जनवरी 1998", "सत्ताईस दिसंबर दो हज़ार छब्बीस को, तीस दिसंबर दो हज़ार छब्बीस, पाँच जनवरी उन्नीस सौ अट्ठानवे"),
            ("1947 में, 1500 लोग, 1,23,45,678 और 1,000,000", "उन्नीस सौ सैंतालीस में, एक हज़ार पाँच सौ लोग, एक करोड़ तेईस लाख पैंतालीस हज़ार छह सौ अठहत्तर और दस लाख"),
            ("3.14 और 12.75%, 50 %", "तीन दशमलव एक चार और बारह दशमलव सात पाँच प्रतिशत, पचास प्रतिशत"),
            ("5वीं कक्षा, 21वीं सदी, 3rd, 10 वें, 1ली बार, 2रा", "पाँचवीं कक्षा, इक्कीसवीं सदी, तीसरा, दसवें, पहली बार, दूसरा"),
            ("60 km/h, 5km दूर, 2.5 किलो, 16GB, 5 min.", "साठ किलोमीटर प्रति घंटा, पाँच किलोमीटर दूर, ढाई किलो, सोलह जी बी, पाँच मिनट."),
            ("2+2=4, 5 × 3 = 15", "दो प्लस दो बराबर चार, पाँच गुणा तीन बराबर पंद्रह"),
            ("report.pdf और https://www.google.com/search?q=1 देखो", "report डॉट पी डी एफ़ और google डॉट कॉम देखो"),
            ("me@gmail.com, C:\\Users\\me\\my_file.docx", "me ऐट gmail डॉट कॉम, my file डॉट डॉक एक्स"),
            ("PC, USB और AI. MP3, 4K, F5 और Windows 11", "पी सी, यू एस बी और ए आई. एम पी थ्री, फ़ोर के, एफ़ फ़ाइव और Windows ग्यारह"),
            ("डॉ. शर्मा और श्री. वर्मा", "डॉक्टर शर्मा और श्री वर्मा"),
            ("+91 98765 43210", "प्लस नौ एक नौ आठ सात छह पाँच चार तीन दो एक शून्य"),
            ("9876543210", "नौ आठ सात छह पाँच, चार तीन दो एक शून्य"),
            ("\"नमस्ते\" (हैलो) – कैसे हो ?", "नमस्ते, हैलो, कैसे हो?"),
            ("धीरे-धीरे, 3-5 मिनट, Wi-Fi & Bluetooth", "धीरे-धीरे, तीन से पाँच मिनट, Wi-Fi और Bluetooth"),
            ("५ सेब और १२:३० बजे", "पाँच सेब और साढ़े बारह बजे"),
            ("Dec 25 को, 1.2.3, 12:05:30", "दिसंबर पच्चीस को, एक पॉइंट दो पॉइंट तीन, बारह घंटे पाँच मिनट तीस सेकंड"),
            ("$20-$30, ₹500-₹1,000", "बीस से तीस डॉलर, पाँच सौ से एक हज़ार रुपये"),
            ("$20-30, 4:30-5:30 PM, 9 AM - 5 PM", "बीस से तीस डॉलर, शाम के साढ़े चार से साढ़े पाँच बजे, सुबह के नौ बजे से शाम के पाँच बजे"),
            ("U.S. और ए.पी.जे. कलाम, B.Tech, 1998-2004", "यू एस और ए पी जे कलाम, बी Tech, उन्नीस सौ अट्ठानवे से दो हज़ार चार"),
            ("1st January, 100वीं, 3 x 4, VS Code, Save As", "एक जनवरी, सौवीं, तीन गुणा चार, वी एस Code, Save As"),
            ("example.com/path, 5 - 3 = 2", "example डॉट कॉम, पाँच माइनस तीन बराबर दो"),
            ("नमस्ते 🙂!", "नमस्ते!"), ("", ""), ("...", ""), ("🙂", ""),
        ] {
            assert_eq!(spoken(written), said, "{written}");
        }
    }

    #[test]
    fn says_what_is_below_zero_and_calculations() {
        for (written, said) in [
            ("-5°C है।", "माइनस पाँच डिग्री है।"), ("–५°C है।", "माइनस पाँच डिग्री है।"), ("बैलेंस -₹500 है।", "बैलेंस माइनस पाँच सौ रुपये है।"),
            ("शेयर ₹2,345.60 (-₹12.40, -0.53%) पर बंद", "शेयर दो हज़ार तीन सौ पैंतालीस रुपये साठ पैसे, माइनस बारह रुपये चालीस पैसे, माइनस शून्य दशमलव पाँच तीन प्रतिशत, पर बंद"),
            ("- 5 सेब\n- दूध", "पाँच सेब. दूध"),
            ("7 - 3 = 4", "सात माइनस तीन बराबर चार"), ("10 / 2 = 5", "दस भाग दो बराबर पाँच"), ("5 * 3 = 15", "पाँच गुणा तीन बराबर पंद्रह"),
            ("7-3=4, 7 \u{2212} 3, 12 - 3 - 4 = 5", "सात माइनस तीन बराबर चार, सात माइनस तीन, बारह माइनस तीन माइनस चार बराबर पाँच"),
            ("5*3=15, 10/2=5, 5*3", "पाँच गुणा तीन बराबर पंद्रह, दस भाग दो बराबर पाँच, पाँच गुणा तीन"),
            // Spans and parts are no calculation.
            ("9 - 5 बजे, 3-5 मिनट, 2/5", "नौ से पाँच बजे, तीन से पाँच मिनट, दो बटा पाँच"),
        ] {
            assert_eq!(spoken(written), said, "{written}");
        }
    }

    #[test]
    fn counts_in_lakhs() {
        for (n, said) in [(0, "शून्य"), (100, "एक सौ"), (100_000, "एक लाख"), (9_99_99_999, "नौ करोड़ निन्यानवे लाख निन्यानवे हज़ार नौ सौ निन्यानवे"), (7_000_000_000, "सात अरब")] {
            assert_eq!(number(n), said);
        }
        assert_eq!(year(1900), "उन्नीस सौ");
    }

    #[test]
    fn leaves_silent_vowels_out() {
        for (written, heard) in [
            ("बोलना", "bˈoːlnaː"), ("समझना", "səmˈʌɟʰnaː"), ("नमकीन", "nəmkˈiːn"), ("कमल", "kˈʌməl"), ("कमला", "kˈʌmlaː"), ("नमस्ते", "nəmˈʌsteː"), ("मित्र", "mˈɪtɾə"), ("शब्द", "ʃˈʌbd"),
            ("जनवरी", "ɟˈʌnʋəɾiː"), ("नई", "nˈʌiː"), ("नयी", "nˈʌiː"), ("रुपये", "ɾˈʊpəeː"), ("डेस्कटॉप", "ɖˈeːskʈɔːp"), ("इंटरनेट", "ɪɳʈəɾnˈeːʈ"), ("यह", "jˈeː"), ("वह", "ʋˈoː"), ("ज्ञान", "ɡjˈaːn"), ("शहर", "ʃˈɛhəɾ"), ("में", "mˈe\u{303}ː"), ("मैं घर में सोता हूँ", "mˈɛ\u{303}ː ɡʰˈʌɾ me\u{303}ː sˈoːtaː hu\u{303}ː"), ("न", "nˈʌ"), ("उड़ान", "ʊɻˈaːn"), ("लड़का", "lˈʌɖkaː"), ("सत्रह", "sˈʌtɾɛh"),
            ("फिर", "pʰˈɪɾ"), ("फोन", "fˈoːn"), ("फ़ोन", "fˈoːn"), ("चीज", "cˈiːz"), ("मैंने", "mˈɛ\u{303}ːneː"), ("बच्चा", "bˈʌccaː"),
        ] {
            assert_eq!(all(written), heard, "{written}");
        }
        // A dot under a letter is a sign of its own, or not.
        assert_eq!(all("ज\u{93C}रा"), all("\u{95B}रा"));
        assert_eq!(all("सड\u{93C}क"), all("स\u{95C}क"));
    }

    #[test]
    fn reads_latin_words() {
        assert_eq!(all("YouTube"), all("यूट्यूब"));
        assert_eq!(all("Wi-Fi"), all("वाई फ़ाई"));
        assert_eq!(all("USB"), all("यू एस बी"));
        assert!(!all("strawberry").is_empty() && !all("Xqzt").is_empty());
        assert_eq!(all("ठीक है।"), "ʈʰˈiːk hˈɛː.");
        assert_eq!(all("हाँ, ज़रूर।"), "hˈa\u{303}ː zəɾˈuːɾ.");
        assert_eq!(all("धीरे-धीरे"), "dʰˈiːɾeː dʰˈiːɾeː");
    }

    #[test]
    fn writes_gurmukhi_in_devanagari() {
        for (pa, hi) in [("ਪੰਜਾਬੀ", "पंजाबी"), ("ਵਿੱਚ", "विच्च"), ("ਅੱਖ", "अक्ख"), ("ਸਤਿ ਸ੍ਰੀ ਅਕਾਲ", "सति स्री अकाल"), ("ਨੂੰ ੫", "नूं ५"), ("ਲੜਕਾ", "ल\u{95C}का"), ("abc।", "abc।")] {
            assert_eq!(from_gurmukhi(pa), hi);
        }
        assert_eq!(all("ਗੱਲ"), all("गल्ल"));
    }

    /// Whatever comes, nothing is lost, and there are only sounds that are known.
    #[test]
    fn survives_anything() {
        const PARTS: &[&str] = &[
            "क", "ख़", "ज", "\u{93C}", "ड़", "ा", "ि", "ी", "्", "ं", "ँ", "ः", "ृ", "ऋ", "अ", "ए", "ॐ", "ऽ", "।", "॥", "९", "४", "ਪ", "ੱ", "ੰ", "ਿ", "੫", "a", "Z", "PC", "Wi-Fi", "é", "ß", "漢", "ي", "🙂", "👩‍💻", "\u{200D}", "\u{200C}", "\u{301}",
            "0", "1", "5", "12", "30", "2026", ".", ",", ":", ";", "-", "/", "\\", "+", "=", "%", "°", "°C", "₹", "$", "€", "£", "@", "#", "&", "(", ")", "[", "]", "\"", "'", "’", "…", "–", "×", "½", "²", "~", "_", "*", " ", " ", " ", "\n", "\t", "km/h", "Rs", "रु", "h", "x", "K", "PM", "बजे", "वीं", "लाख", "www.", "://", ".5", "th", "24/7",
        ];
        let mut seed = 7u64;
        let mut dice = |n: usize| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) as usize % n
        };
        for _ in 0..500 {
            let text: String = (0..dice(14)).map(|_| PARTS[dice(PARTS.len())]).collect();
            for text in [text.clone(), spoken(&text), from_gurmukhi(&text)] {
                let all = sounds(&text);
                assert_eq!(all.iter().map(|s| s.text.clone() + if s.whitespace { " " } else { "" }).collect::<String>(), text);
                let unknown: String = all.iter().flat_map(|s| s.phonemes.chars()).filter(|c| !KNOWN.contains(*c)).collect();
                assert!(unknown.is_empty(), "{text}: {unknown}");
            }
        }
    }
}
