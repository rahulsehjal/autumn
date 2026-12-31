//! How Punjabi is written and spoken. Everything becomes words in Gurmukhi, the
//! only letters that the Punjabi voice can read.
pub use super::punjabi_voice::Voice;
use super::{Sound, english_sounds, hindi};

/// From 0 to 100. Each of them has its own name.
const NUMBERS: [&str; 101] = [
    "ਸਿਫ਼ਰ", "ਇੱਕ", "ਦੋ", "ਤਿੰਨ", "ਚਾਰ", "ਪੰਜ", "ਛੇ", "ਸੱਤ", "ਅੱਠ", "ਨੌਂ", "ਦਸ", "ਗਿਆਰਾਂ", "ਬਾਰਾਂ", "ਤੇਰਾਂ", "ਚੌਦਾਂ", "ਪੰਦਰਾਂ", "ਸੋਲਾਂ", "ਸਤਾਰਾਂ", "ਅਠਾਰਾਂ", "ਉੱਨੀ",
    "ਵੀਹ", "ਇੱਕੀ", "ਬਾਈ", "ਤੇਈ", "ਚੌਵੀ", "ਪੱਚੀ", "ਛੱਬੀ", "ਸਤਾਈ", "ਅਠਾਈ", "ਉਨੱਤੀ", "ਤੀਹ", "ਇਕੱਤੀ", "ਬੱਤੀ", "ਤੇਤੀ", "ਚੌਂਤੀ", "ਪੈਂਤੀ", "ਛੱਤੀ", "ਸੈਂਤੀ", "ਅਠੱਤੀ", "ਉਨਤਾਲੀ",
    "ਚਾਲੀ", "ਇਕਤਾਲੀ", "ਬਿਆਲੀ", "ਤਰਤਾਲੀ", "ਚੁਤਾਲੀ", "ਪੰਤਾਲੀ", "ਛਿਆਲੀ", "ਸੰਤਾਲੀ", "ਅਠਤਾਲੀ", "ਉਨੰਜਾ", "ਪੰਜਾਹ", "ਇਕਵੰਜਾ", "ਬਵੰਜਾ", "ਤਰਵੰਜਾ", "ਚੁਰੰਜਾ", "ਪਚਵੰਜਾ", "ਛਪੰਜਾ", "ਸਤਵੰਜਾ", "ਅਠਵੰਜਾ", "ਉਨਾਹਠ",
    "ਸੱਠ", "ਇਕਾਹਠ", "ਬਾਹਠ", "ਤਰੇਹਠ", "ਚੌਂਹਠ", "ਪੈਂਹਠ", "ਛਿਆਹਠ", "ਸਤਾਹਠ", "ਅਠਾਹਠ", "ਉਨੱਤਰ", "ਸੱਤਰ", "ਇਕਹੱਤਰ", "ਬਹੱਤਰ", "ਤਿਹੱਤਰ", "ਚੁਹੱਤਰ", "ਪੰਝੱਤਰ", "ਛਿਹੱਤਰ", "ਸਤੱਤਰ", "ਅਠੱਤਰ", "ਉਨਾਸੀ",
    "ਅੱਸੀ", "ਇਕਾਸੀ", "ਬਿਆਸੀ", "ਤਿਰਾਸੀ", "ਚੁਰਾਸੀ", "ਪਚਾਸੀ", "ਛਿਆਸੀ", "ਸਤਾਸੀ", "ਅਠਾਸੀ", "ਉਨਾਨਵੇਂ", "ਨੱਬੇ", "ਇਕਾਨਵੇਂ", "ਬਾਨਵੇਂ", "ਤਰਾਨਵੇਂ", "ਚੁਰਾਨਵੇਂ", "ਪਚਾਨਵੇਂ", "ਛਿਆਨਵੇਂ", "ਸਤਾਨਵੇਂ", "ਅਠਾਨਵੇਂ", "ਨੜਿੰਨਵੇਂ", "ਇੱਕ ਸੌ",
];
/// Digits beside a letter are said in English: "4G", "MP3".
const DIGITS: [&str; 10] = ["ਜ਼ੀਰੋ", "ਵਨ", "ਟੂ", "ਥ੍ਰੀ", "ਫ਼ੋਰ", "ਫ਼ਾਈਵ", "ਸਿਕਸ", "ਸੈਵਨ", "ਏਟ", "ਨਾਈਨ"];
const MONTHS: [&str; 12] = ["ਜਨਵਰੀ", "ਫ਼ਰਵਰੀ", "ਮਾਰਚ", "ਅਪ੍ਰੈਲ", "ਮਈ", "ਜੂਨ", "ਜੁਲਾਈ", "ਅਗਸਤ", "ਸਤੰਬਰ", "ਅਕਤੂਬਰ", "ਨਵੰਬਰ", "ਦਸੰਬਰ"];
const POINT: &str = "ਪੁਆਇੰਟ";
const DOT: &str = "ਡਾਟ";
const MINUS: &str = "ਮਾਈਨਸ";

/// What stands behind a number: as it is written, for one, and for several.
const UNITS: &[(&str, &str, &str)] = &[
    ("%", "ਫ਼ੀਸਦੀ", "ਫ਼ੀਸਦੀ"), ("°", "ਡਿਗਰੀ", "ਡਿਗਰੀ"), ("°C", "ਡਿਗਰੀ", "ਡਿਗਰੀ"), ("°F", "ਡਿਗਰੀ ਫਾਰਨਹਾਈਟ", "ਡਿਗਰੀ ਫਾਰਨਹਾਈਟ"), ("℃", "ਡਿਗਰੀ", "ਡਿਗਰੀ"),
    ("km/h", "ਕਿਲੋਮੀਟਰ ਪ੍ਰਤੀ ਘੰਟਾ", "ਕਿਲੋਮੀਟਰ ਪ੍ਰਤੀ ਘੰਟਾ"), ("kmph", "ਕਿਲੋਮੀਟਰ ਪ੍ਰਤੀ ਘੰਟਾ", "ਕਿਲੋਮੀਟਰ ਪ੍ਰਤੀ ਘੰਟਾ"), ("mph", "ਮੀਲ ਪ੍ਰਤੀ ਘੰਟਾ", "ਮੀਲ ਪ੍ਰਤੀ ਘੰਟਾ"), ("m/s", "ਮੀਟਰ ਪ੍ਰਤੀ ਸਕਿੰਟ", "ਮੀਟਰ ਪ੍ਰਤੀ ਸਕਿੰਟ"),
    ("km", "ਕਿਲੋਮੀਟਰ", "ਕਿਲੋਮੀਟਰ"), ("m", "ਮੀਟਰ", "ਮੀਟਰ"), ("cm", "ਸੈਂਟੀਮੀਟਰ", "ਸੈਂਟੀਮੀਟਰ"), ("mm", "ਮਿਲੀਮੀਟਰ", "ਮਿਲੀਮੀਟਰ"), ("ft", "ਫੁੱਟ", "ਫੁੱਟ"), ("mi", "ਮੀਲ", "ਮੀਲ"),
    ("kg", "ਕਿਲੋ", "ਕਿਲੋ"), ("g", "ਗ੍ਰਾਮ", "ਗ੍ਰਾਮ"), ("mg", "ਮਿਲੀਗ੍ਰਾਮ", "ਮਿਲੀਗ੍ਰਾਮ"), ("lb", "ਪੌਂਡ", "ਪੌਂਡ"), ("lbs", "ਪੌਂਡ", "ਪੌਂਡ"), ("oz", "ਔਂਸ", "ਔਂਸ"), ("L", "ਲੀਟਰ", "ਲੀਟਰ"), ("l", "ਲੀਟਰ", "ਲੀਟਰ"), ("ml", "ਮਿਲੀਲੀਟਰ", "ਮਿਲੀਲੀਟਰ"),
    ("KB", "ਕੇ ਬੀ", "ਕੇ ਬੀ"), ("kB", "ਕੇ ਬੀ", "ਕੇ ਬੀ"), ("MB", "ਐੱਮ ਬੀ", "ਐੱਮ ਬੀ"), ("GB", "ਜੀ ਬੀ", "ਜੀ ਬੀ"), ("TB", "ਟੀ ਬੀ", "ਟੀ ਬੀ"), ("Mbps", "ਐੱਮ ਬੀ ਪੀ ਐੱਸ", "ਐੱਮ ਬੀ ਪੀ ਐੱਸ"), ("MB/s", "ਐੱਮ ਬੀ ਪ੍ਰਤੀ ਸਕਿੰਟ", "ਐੱਮ ਬੀ ਪ੍ਰਤੀ ਸਕਿੰਟ"),
    ("ms", "ਮਿਲੀਸਕਿੰਟ", "ਮਿਲੀਸਕਿੰਟ"), ("s", "ਸਕਿੰਟ", "ਸਕਿੰਟ"), ("sec", "ਸਕਿੰਟ", "ਸਕਿੰਟ"), ("min", "ਮਿੰਟ", "ਮਿੰਟ"), ("mins", "ਮਿੰਟ", "ਮਿੰਟ"), ("h", "ਘੰਟਾ", "ਘੰਟੇ"), ("hr", "ਘੰਟਾ", "ਘੰਟੇ"), ("hrs", "ਘੰਟਾ", "ਘੰਟੇ"),
    ("Hz", "ਹਰਟਜ਼", "ਹਰਟਜ਼"), ("kHz", "ਕਿਲੋਹਰਟਜ਼", "ਕਿਲੋਹਰਟਜ਼"), ("MHz", "ਮੈਗਾਹਰਟਜ਼", "ਮੈਗਾਹਰਟਜ਼"), ("GHz", "ਗੀਗਾਹਰਟਜ਼", "ਗੀਗਾਹਰਟਜ਼"), ("W", "ਵਾਟ", "ਵਾਟ"), ("kW", "ਕਿਲੋਵਾਟ", "ਕਿਲੋਵਾਟ"), ("kWh", "ਯੂਨਿਟ", "ਯੂਨਿਟ"),
    ("px", "ਪਿਕਸਲ", "ਪਿਕਸਲ"), ("ਕਿ.ਮੀ", "ਕਿਲੋਮੀਟਰ", "ਕਿਲੋਮੀਟਰ"), ("ਕਿ.ਗ੍ਰਾ", "ਕਿਲੋ", "ਕਿਲੋ"), ("ਮਿ", "ਮਿੰਟ", "ਮਿੰਟ"),
];
/// Money: its sign, for one, for several, and the hundredth of it.
const MONEY: &[(&str, &str, &str, &str)] = &[
    ("₹", "ਰੁਪਇਆ", "ਰੁਪਏ", "ਪੈਸੇ"), ("Rs", "ਰੁਪਇਆ", "ਰੁਪਏ", "ਪੈਸੇ"), ("Rs.", "ਰੁਪਇਆ", "ਰੁਪਏ", "ਪੈਸੇ"), ("INR", "ਰੁਪਇਆ", "ਰੁਪਏ", "ਪੈਸੇ"), ("$", "ਡਾਲਰ", "ਡਾਲਰ", "ਸੈਂਟ"), ("USD", "ਡਾਲਰ", "ਡਾਲਰ", "ਸੈਂਟ"), ("CAD", "ਡਾਲਰ", "ਡਾਲਰ", "ਸੈਂਟ"),
    ("€", "ਯੂਰੋ", "ਯੂਰੋ", "ਸੈਂਟ"), ("EUR", "ਯੂਰੋ", "ਯੂਰੋ", "ਸੈਂਟ"), ("£", "ਪੌਂਡ", "ਪੌਂਡ", "ਪੈਂਸ"), ("GBP", "ਪੌਂਡ", "ਪੌਂਡ", "ਪੈਂਸ"), ("¥", "ਯੇਨ", "ਯੇਨ", "ਯੇਨ"),
];
/// Words for large numbers, which come before the money.
const LARGE: &[(&str, &str)] = &[
    ("ਹਜ਼ਾਰ", "ਹਜ਼ਾਰ"), ("ਲੱਖ", "ਲੱਖ"), ("ਕਰੋੜ", "ਕਰੋੜ"), ("ਅਰਬ", "ਅਰਬ"), ("ਮਿਲੀਅਨ", "ਮਿਲੀਅਨ"), ("ਬਿਲੀਅਨ", "ਬਿਲੀਅਨ"),
    ("thousand", "ਹਜ਼ਾਰ"), ("lakh", "ਲੱਖ"), ("crore", "ਕਰੋੜ"), ("million", "ਮਿਲੀਅਨ"), ("billion", "ਬਿਲੀਅਨ"), ("K", "ਹਜ਼ਾਰ"), ("k", "ਹਜ਼ਾਰ"), ("M", "ਮਿਲੀਅਨ"), ("B", "ਬਿਲੀਅਨ"),
];
const LETTERS: [&str; 26] = [
    "ਏ", "ਬੀ", "ਸੀ", "ਡੀ", "ਈ", "ਐੱਫ", "ਜੀ", "ਐੱਚ", "ਆਈ", "ਜੇ", "ਕੇ", "ਐੱਲ", "ਐੱਮ", "ਐੱਨ", "ਓ", "ਪੀ", "ਕਿਊ", "ਆਰ", "ਐੱਸ", "ਟੀ", "ਯੂ", "ਵੀ", "ਡਬਲਯੂ", "ਐਕਸ", "ਵਾਈ", "ਜ਼ੈੱਡ",
];
/// Names and words of the computer, as they are said in Punjab.
const WORDS: &[(&str, &str)] = &[
    ("autumn", "ਔਟਮ"), ("jarvis", "ਜਾਰਵਿਸ"), ("henry", "ਹੈਨਰੀ"), ("claude", "ਕਲੌਡ"), ("anthropic", "ਐਂਥਰੋਪਿਕ"), ("chatgpt", "ਚੈਟ ਜੀ ਪੀ ਟੀ"), ("openai", "ਓਪਨ ਏ ਆਈ"), ("gemini", "ਜੈਮਿਨਾਈ"), ("copilot", "ਕੋ ਪਾਇਲਟ"),
    ("youtube", "ਯੂਟਿਊਬ"), ("google", "ਗੂਗਲ"), ("chrome", "ਕ੍ਰੋਮ"), ("gmail", "ਜੀਮੇਲ"), ("whatsapp", "ਵਟਸਐਪ"), ("facebook", "ਫੇਸਬੁੱਕ"), ("instagram", "ਇੰਸਟਾਗ੍ਰਾਮ"), ("twitter", "ਟਵਿੱਟਰ"), ("telegram", "ਟੈਲੀਗ੍ਰਾਮ"), ("snapchat", "ਸਨੈਪਚੈਟ"),
    ("tiktok", "ਟਿਕਟੌਕ"), ("linkedin", "ਲਿੰਕਡਇਨ"), ("reddit", "ਰੈਡਿਟ"), ("spotify", "ਸਪੌਟੀਫਾਈ"), ("netflix", "ਨੈੱਟਫਲਿਕਸ"), ("amazon", "ਐਮਾਜ਼ੋਨ"), ("wikipedia", "ਵਿਕੀਪੀਡੀਆ"), ("github", "ਗਿੱਟ ਹੱਬ"), ("discord", "ਡਿਸਕੌਰਡ"),
    ("microsoft", "ਮਾਈਕ੍ਰੋਸਾਫਟ"), ("windows", "ਵਿੰਡੋਜ਼"), ("edge", "ਐੱਜ"), ("firefox", "ਫਾਇਰਫੌਕਸ"), ("word", "ਵਰਡ"), ("excel", "ਐਕਸਲ"), ("powerpoint", "ਪਾਵਰਪੁਆਇੰਟ"), ("outlook", "ਆਊਟਲੁੱਕ"), ("onedrive", "ਵਨ ਡਰਾਈਵ"), ("onenote", "ਵਨ ਨੋਟ"),
    ("teams", "ਟੀਮਜ਼"), ("zoom", "ਜ਼ੂਮ"), ("skype", "ਸਕਾਈਪ"), ("notepad", "ਨੋਟਪੈਡ"), ("paint", "ਪੇਂਟ"), ("explorer", "ਐਕਸਪਲੋਰਰ"), ("calculator", "ਕੈਲਕੂਲੇਟਰ"), ("photoshop", "ਫੋਟੋਸ਼ੌਪ"), ("adobe", "ਅਡੋਬੀ"), ("steam", "ਸਟੀਮ"), ("vlc", "ਵੀ ਐੱਲ ਸੀ"),
    ("apple", "ਐਪਲ"), ("antivirus", "ਐਂਟੀਵਾਇਰਸ"), ("cricket", "ਕ੍ਰਿਕਟ"), ("football", "ਫੁੱਟਬਾਲ"), ("processor", "ਪ੍ਰੋਸੈਸਰ"), ("android", "ਐਂਡਰੌਇਡ"), ("iphone", "ਆਈਫੋਨ"), ("ipad", "ਆਈਪੈਡ"), ("samsung", "ਸੈਮਸੰਗ"), ("python", "ਪਾਈਥਨ"), ("java", "ਜਾਵਾ"), ("linux", "ਲਿਨਕਸ"), ("nvidia", "ਐਨਵਿਡੀਆ"), ("intel", "ਇੰਟੈੱਲ"),
    ("bluetooth", "ਬਲੂਟੂਥ"), ("wifi", "ਵਾਈ ਫਾਈ"), ("wi-fi", "ਵਾਈ ਫਾਈ"), ("internet", "ਇੰਟਰਨੈੱਟ"), ("network", "ਨੈੱਟਵਰਕ"), ("hotspot", "ਹੌਟਸਪੌਟ"), ("router", "ਰਾਊਟਰ"), ("online", "ਔਨਲਾਈਨ"), ("offline", "ਔਫ਼ਲਾਈਨ"), ("website", "ਵੈੱਬਸਾਈਟ"), ("web", "ਵੈੱਬ"),
    ("email", "ਈਮੇਲ"), ("mail", "ਮੇਲ"), ("message", "ਮੈਸੇਜ"), ("password", "ਪਾਸਵਰਡ"), ("login", "ਲੌਗਇਨ"), ("account", "ਅਕਾਊਂਟ"), ("link", "ਲਿੰਕ"), ("browser", "ਬ੍ਰਾਊਜ਼ਰ"), ("search", "ਸਰਚ"), ("tab", "ਟੈਬ"), ("server", "ਸਰਵਰ"), ("cloud", "ਕਲਾਊਡ"),
    ("computer", "ਕੰਪਿਊਟਰ"), ("laptop", "ਲੈਪਟਾਪ"), ("mobile", "ਮੋਬਾਈਲ"), ("phone", "ਫ਼ੋਨ"), ("keyboard", "ਕੀਬੋਰਡ"), ("mouse", "ਮਾਊਸ"), ("screen", "ਸਕ੍ਰੀਨ"), ("monitor", "ਮੌਨੀਟਰ"), ("printer", "ਪ੍ਰਿੰਟਰ"), ("scanner", "ਸਕੈਨਰ"), ("camera", "ਕੈਮਰਾ"),
    ("speaker", "ਸਪੀਕਰ"), ("headphone", "ਹੈੱਡਫੋਨ"), ("headphones", "ਹੈੱਡਫੋਨ"), ("headset", "ਹੈੱਡਸੈੱਟ"), ("microphone", "ਮਾਈਕ੍ਰੋਫੋਨ"), ("battery", "ਬੈਟਰੀ"), ("charger", "ਚਾਰਜਰ"), ("volume", "ਵਾਲਿਊਮ"), ("brightness", "ਬ੍ਰਾਈਟਨੈੱਸ"), ("mute", "ਮਿਊਟ"),
    ("file", "ਫਾਈਲ"), ("files", "ਫਾਈਲਾਂ"), ("folder", "ਫੋਲਡਰ"), ("desktop", "ਡੈਸਕਟੌਪ"), ("window", "ਵਿੰਡੋ"), ("app", "ਐਪ"), ("apps", "ਐਪਸ"), ("software", "ਸੌਫਟਵੇਅਰ"), ("program", "ਪ੍ਰੋਗਰਾਮ"), ("update", "ਅੱਪਡੇਟ"), ("updates", "ਅੱਪਡੇਟਸ"), ("upload", "ਅੱਪਲੋਡ"),
    ("download", "ਡਾਊਨਲੋਡ"), ("downloads", "ਡਾਊਨਲੋਡਸ"), ("install", "ਇੰਸਟਾਲ"), ("setting", "ਸੈਟਿੰਗ"), ("settings", "ਸੈਟਿੰਗਜ਼"), ("screenshot", "ਸਕ੍ਰੀਨਸ਼ੌਟ"), ("document", "ਡੌਕੂਮੈਂਟ"), ("documents", "ਡੌਕੂਮੈਂਟਸ"), ("print", "ਪ੍ਰਿੰਟ"), ("copy", "ਕਾਪੀ"),
    ("paste", "ਪੇਸਟ"), ("delete", "ਡਿਲੀਟ"), ("save", "ਸੇਵ"), ("open", "ਓਪਨ"), ("close", "ਕਲੋਜ਼"), ("click", "ਕਲਿੱਕ"), ("button", "ਬਟਨ"), ("menu", "ਮੈਨਿਊ"), ("start", "ਸਟਾਰਟ"), ("shutdown", "ਸ਼ੱਟਡਾਊਨ"), ("restart", "ਰੀਸਟਾਰਟ"), ("error", "ਐਰਰ"),
    ("task", "ਟਾਸਕ"), ("ctrl", "ਕੰਟਰੋਲ"), ("alt", "ਔਲਟ"), ("shift", "ਸ਼ਿਫਟ"), ("enter", "ਐਂਟਰ"), ("esc", "ਐਸਕੇਪ"), ("del", "ਡਿਲੀਟ"), ("backspace", "ਬੈਕਸਪੇਸ"), ("visual", "ਵਿਜ਼ੁਅਲ"), ("language", "ਲੈਂਗੁਏਜ"), ("resolution", "ਰੈਜ਼ੋਲਿਊਸ਼ਨ"),
    ("presentation", "ਪ੍ਰੈਜ਼ੈਂਟੇਸ਼ਨ"), ("clipboard", "ਕਲਿੱਪਬੋਰਡ"), ("dashboard", "ਡੈਸ਼ਬੋਰਡ"), ("device", "ਡਿਵਾਈਸ"), ("devices", "ਡਿਵਾਈਸਿਜ਼"), ("system", "ਸਿਸਟਮ"), ("bin", "ਬਿਨ"), ("maps", "ਮੈਪਸ"), ("map", "ਮੈਪ"), ("play", "ਪਲੇ"), ("store", "ਸਟੋਰ"), ("page", "ਪੇਜ"),
    ("timer", "ਟਾਈਮਰ"), ("alarm", "ਅਲਾਰਮ"), ("reminder", "ਰਿਮਾਈਂਡਰ"), ("calendar", "ਕੈਲੰਡਰ"), ("note", "ਨੋਟ"), ("notes", "ਨੋਟਸ"), ("music", "ਮਿਊਜ਼ਿਕ"), ("video", "ਵੀਡੀਓ"), ("videos", "ਵੀਡੀਓਜ਼"), ("photo", "ਫੋਟੋ"), ("photos", "ਫੋਟੋਆਂ"), ("game", "ਗੇਮ"),
    ("playlist", "ਪਲੇਲਿਸਟ"), ("movie", "ਮੂਵੀ"), ("channel", "ਚੈਨਲ"), ("report", "ਰਿਪੋਰਟ"), ("project", "ਪ੍ਰੋਜੈਕਟ"), ("meeting", "ਮੀਟਿੰਗ"), ("office", "ਔਫਿਸ"), ("model", "ਮਾਡਲ"), ("control", "ਕੰਟਰੋਲ"), ("default", "ਡਿਫ਼ੌਲਟ"), ("dark", "ਡਾਰਕ"), ("mode", "ਮੋਡ"),
    ("hello", "ਹੈਲੋ"), ("ok", "ਓਕੇ"), ("okay", "ਓਕੇ"), ("yes", "ਯੈੱਸ"), ("no", "ਨੋ"), ("please", "ਪਲੀਜ਼"), ("thanks", "ਥੈਂਕਸ"), ("sorry", "ਸੌਰੀ"), ("the", "ਦ"), ("a", "ਏ"), ("of", "ਔਫ਼"), ("and", "ਐਂਡ"), ("to", "ਟੂ"), ("in", "ਇਨ"), ("on", "ਔਨ"), ("for", "ਫ਼ੌਰ"), ("i", "ਆਈ"),
    ("com", "ਕਾਮ"), ("org", "ਔਰਗ"), ("net", "ਨੈੱਟ"), ("exe", "ਈ ਐਕਸ ਈ"), ("doc", "ਡੌਕ"), ("jpeg", "ਜੇਪੈੱਗ"), ("jpg", "ਜੇ ਪੀ ਜੀ"), ("ram", "ਰੈਮ"), ("rom", "ਰੌਮ"), ("sim", "ਸਿਮ"), ("zip", "ਜ਼ਿੱਪ"), ("nasa", "ਨਾਸਾ"), ("isro", "ਇਸਰੋ"), ("covid", "ਕੋਵਿਡ"),
    ("punjab", "ਪੰਜਾਬ"), ("punjabi", "ਪੰਜਾਬੀ"), ("hindi", "ਹਿੰਦੀ"), ("english", "ਅੰਗਰੇਜ਼ੀ"), ("india", "ਇੰਡੀਆ"), ("pakistan", "ਪਾਕਿਸਤਾਨ"), ("delhi", "ਦਿੱਲੀ"), ("amritsar", "ਅੰਮ੍ਰਿਤਸਰ"), ("ludhiana", "ਲੁਧਿਆਣਾ"), ("chandigarh", "ਚੰਡੀਗੜ੍ਹ"), ("jalandhar", "ਜਲੰਧਰ"),
    ("canada", "ਕੈਨੇਡਾ"), ("singh", "ਸਿੰਘ"), ("kaur", "ਕੌਰ"), ("diljit", "ਦਿਲਜੀਤ"), ("dosanjh", "ਦੋਸਾਂਝ"), ("berlin", "ਬਰਲਿਨ"), ("germany", "ਜਰਮਨੀ"), ("london", "ਲੰਡਨ"), ("europe", "ਯੂਰਪ"), ("america", "ਅਮਰੀਕਾ"),
    ("monday", "ਸੋਮਵਾਰ"), ("tuesday", "ਮੰਗਲਵਾਰ"), ("wednesday", "ਬੁੱਧਵਾਰ"), ("thursday", "ਵੀਰਵਾਰ"), ("friday", "ਸ਼ੁੱਕਰਵਾਰ"), ("saturday", "ਸ਼ਨੀਵਾਰ"), ("sunday", "ਐਤਵਾਰ"), ("am", "ਏ ਐੱਮ"), ("pm", "ਪੀ ਐੱਮ"), ("vs", "ਬਨਾਮ"), ("etc", "ਵਗੈਰਾ"),
];
/// Gurmukhi words that are cut short in writing.
const SHORT: &[(&str, &str)] = &[
    ("ਡਾ.", "ਡਾਕਟਰ"), ("ਸ.", "ਸਰਦਾਰ"), ("ਸ੍ਰ.", "ਸਰਦਾਰ"), ("ਪ੍ਰੋ.", "ਪ੍ਰੋਫੈਸਰ"), ("ਕਿ.ਮੀ.", "ਕਿਲੋਮੀਟਰ"), ("ਨੰ.", "ਨੰਬਰ"), ("ਰੁ.", "ਰੁਪਏ"), ("'ਚ", "ਵਿੱਚ"), ("'ਚੋਂ", "ਵਿੱਚੋਂ"), ("'ਤੇ", "ਉੱਤੇ"), ("'ਤੋਂ", "ਤੋਂ"), ("Dr.", "ਡਾਕਟਰ"), ("Mr.", "ਮਿਸਟਰ"), ("Mrs.", "ਮਿਸਿਜ਼"), ("Ms.", "ਮਿਸ"), ("No.", "ਨੰਬਰ"), ("e.g.", "ਜਿਵੇਂ"), ("i.e.", "ਯਾਨੀ"),
];
/// Signs between words.
const SIGNS: &[(char, &str)] = &[('&', "ਅਤੇ"), ('+', "ਪਲੱਸ"), ('=', "ਬਰਾਬਰ"), ('@', "ਐਟ"), ('%', "ਫ਼ੀਸਦੀ"), ('°', "ਡਿਗਰੀ"), ('₹', "ਰੁਪਏ"), ('$', "ਡਾਲਰ"), ('€', "ਯੂਰੋ"), ('£', "ਪੌਂਡ"), ('×', "ਗੁਣਾ"), ('÷', "ਭਾਗ")];
/// The other letters and signs of Gurmukhi that the voice knows, besides those
/// from ਅ to ਹ.
const KNOWN: &str = "ਂਃ਼ਾਿੀੁੂੇੈੋੌ੍ੜੰੱ";
const MARKS: &str = ".,!?;:।॥…";
/// The dot under a letter, and the sign that joins two letters.
const NUKTA: char = '\u{A3C}';
const JOIN: char = '\u{A4D}';

/// Numbers, units, signs and Latin words become Gurmukhi words.
pub fn spoken(text: &str) -> String {
    let text = tidy(&crate::spoken::plain(&crate::spoken::signs(text, true)));
    let words: Vec<Word> = text.split(' ').filter(|w| !w.is_empty()).map(Word::new).collect();
    let mut out = Out(String::new());
    let mut i = 0;
    while i < words.len() {
        let (said, used) = say(&words[i..], i.checked_sub(1).map_or("", |j| words[j].core));
        let used = used.clamp(1, words.len() - i);
        if words[i].opens {
            out.mark(',');
        }
        out.word(&said);
        let last = &words[i + used - 1];
        match last.mark {
            // "1. Milk" in a list.
            Some('.') if used == 1 && last.core.len() < 3 && last.core.bytes().all(|b| b.is_ascii_digit()) && !last.core.is_empty() && i + 1 < words.len() => out.mark(','),
            // "J.K. Rowling"
            Some('.') if i + used < words.len() && last.core.is_ascii() && !last.core.is_empty() && last.core.split('.').all(|p| p.len() == 1 && p.bytes().all(|b| b.is_ascii_uppercase())) => {}
            Some('.' | '।' | '॥') => out.mark('।'),
            Some(m @ ('!' | '?')) => out.mark(m),
            Some(_) => out.mark(','),
            None if last.closes || said.is_empty() => out.mark(','),
            None => {}
        }
        i += used;
    }
    out.end()
}

/// The words with the phonemes of a Hindi speaker, for those who do not have the
/// Punjabi voice.
pub fn sounds(text: &str) -> Vec<Sound> {
    let mut all = Vec::new();
    for piece in text.split_inclusive(' ') {
        let word = piece.trim_end_matches(' ');
        let (core, marks) = word.split_at(word.trim_end_matches(|c| MARKS.contains(c)).len());
        let mut add = |part: &str, whitespace| {
            let phonemes = hindi::sounds(&super::hindi::from_gurmukhi(part)).iter().map(|s| s.phonemes.as_str()).collect::<Vec<_>>().concat();
            all.push(Sound { text: part.into(), phonemes, whitespace });
        };
        let space = piece.len() > word.len();
        if !core.is_empty() || marks.is_empty() {
            add(core, space && marks.is_empty());
        }
        if !marks.is_empty() {
            add(marks, space);
        }
    }
    all
}

/// What has been written so far.
struct Out(String);

impl Out {
    fn word(&mut self, said: &str) {
        for w in said.split_whitespace() {
            let w: String = w.chars().filter(|c| known(*c)).collect();
            if w.chars().any(char::is_alphabetic) {
                if !self.0.is_empty() {
                    self.0.push(' ');
                }
                self.0 += &w;
            }
        }
    }

    /// A stronger mark takes the place of a comma.
    fn mark(&mut self, m: char) {
        if self.0.ends_with(',') && m != ',' {
            self.0.pop();
        }
        if self.0.ends_with(|c| !MARKS.contains(c)) {
            self.0.push(m);
        }
    }

    /// The voice needs a mark at the end, or it swallows the last word.
    fn end(mut self) -> String {
        self.mark('।');
        self.0
    }
}

fn known(c: char) -> bool {
    // The vowels ਅ-ਔ and the consonants; the places between them are empty.
    matches!(c, 'ਅ'..='ਹ' if !matches!(c, '\u{A33}' | '\u{A36}')) || KNOWN.contains(c)
}

fn gurmukhi(c: char) -> bool {
    matches!(c, '\u{A00}'..='\u{A7F}')
}

/// The letters as the voice has learned them: one way for each, digits of
/// Europe, and a space between a digit and a Gurmukhi word.
fn tidy(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        let before = out.chars().next_back().unwrap_or(' ');
        match c {
            '੦'..='੯' => out.push((b'0' + (c as u32 - '੦' as u32) as u8) as char),
            '०'..='९' => out.push((b'0' + (c as u32 - '०' as u32) as u8) as char),
            '\u{A33}' => out.extend(['ਲ', NUKTA]),
            '\u{A36}' => out.extend(['ਸ', NUKTA]),
            '\u{A59}' => out.extend(['ਖ', NUKTA]),
            '\u{A5A}' => out.extend(['ਗ', NUKTA]),
            '\u{A5B}' => out.extend(['ਜ', NUKTA]),
            '\u{A5E}' => out.extend(['ਫ', NUKTA]),
            // ੜ may be written with a dot as well.
            NUKTA if before == 'ਡ' => {
                out.pop();
                out.push('ੜ');
            }
            'ਁ' => out.push('ਂ'),
            'ੲ' => out.push('ਇ'),
            'ੳ' => out.push('ਉ'),
            'ੵ' => out.extend([JOIN, 'ਯ']),
            'ੴ' => out += " ਇੱਕ ਓਂਕਾਰ ",
            '’' | '‘' | '´' | 'ʼ' => out.push('\''),
            '−' => out.push('-'),
            '—' | '|' | '>' | '→' | '•' | '·' => out += " , ",
            '…' => out.push(','),
            '\u{200B}'..='\u{200F}' | '\u{FEFF}' | '\u{AD}' | '\u{2060}' => {}
            c if c.is_whitespace() || c.is_control() => out.push(' '),
            // Twice the same vowel sign is a slip.
            c if c == before && KNOWN.contains(c) => {}
            c => {
                if c == '\'' && gurmukhi(before) {
                    out.push(' '); // "ਘਰ'ਚ"
                }
                out.push(c);
            }
        }
    }
    apart(&out)
}

/// "5ਵਜੇ" are two words, but "5ਵਾਂ" is one.
fn apart(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for (i, c) in text.char_indices() {
        let before = out.chars().next_back().unwrap_or(' ');
        if before.is_ascii_digit() && gurmukhi(c) {
            let rest = &text[i..];
            let word = &rest[..rest.find(|c| !gurmukhi(c)).unwrap_or(rest.len())];
            if form(word).is_none() && !word.starts_with("ਜੀ") {
                out.push(' ');
            }
        } else if gurmukhi(before) && c.is_ascii_digit() {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

/// One word without its marks.
#[derive(Debug)]
struct Word<'a> {
    core: &'a str,
    mark: Option<char>,
    opens: bool,
    closes: bool,
}

impl<'a> Word<'a> {
    fn new(whole: &'a str) -> Self {
        let inner = whole.trim_start_matches(['(', '[', '{', '<']);
        let body = inner.trim_end_matches([')', ']', '}', '\'', '>']);
        if SHORT.iter().any(|s| s.0 == body) || body == "Rs." {
            return Self { core: body, mark: None, opens: inner.len() < whole.len(), closes: body.len() < inner.len() };
        }
        let cut = body.trim_end_matches(|c| MARKS.contains(c));
        // The strongest of several marks.
        let mark = body[cut.len()..].chars().max_by_key(|c| "?!।॥.".find(*c).map_or(0, |i| 100 - i));
        let core = cut.trim_end_matches([')', ']', '}', '\'']);
        let core = if SHORT.iter().any(|s| s.0 == core) { core } else { core.trim_start_matches(|c| MARKS.contains(c) && c != '.').trim_start_matches(|c| c == '\'' ) };
        Self { core, mark, opens: inner.len() < whole.len(), closes: core.len() < cut.len() || body.len() < inner.len() }
    }

    /// Nothing comes between this word and the next one.
    fn goes_on(&self) -> bool {
        self.mark.is_none() && !self.closes
    }
}

/// How the first of these words is said, and how many of them that includes.
fn say(words: &[Word], before: &str) -> (String, usize) {
    let w = words[0].core;
    // The words after it, as long as no mark comes between them.
    let next = |n: usize| (words.len() > n && words[..n].iter().all(Word::goes_on)).then(|| words[n].core).unwrap_or("");
    if w.is_empty() {
        return (String::new(), 1);
    }
    if let Some((_, long)) = SHORT.iter().find(|s| s.0 == w) {
        return (long.to_string(), 1);
    }
    // "December 27, 2026"
    let year = words.get(2).filter(|_| words[0].goes_on() && !words[1].closes && matches!(words[1].mark, None | Some(','))).map_or("", |w| w.core);
    if let Some(said) = date(w, next(1), year).or_else(|| time(w, [next(1), next(2), next(3)], before)).or_else(|| telephone(words)).or_else(|| amount(w, next(1), next(2), before)) {
        return said;
    }
    let figure = |s: &str| is_number(s.trim_start_matches(['₹', '$', '€', '£']));
    if w == "-" && figure(next(1)) && figure(before) {
        return (MINUS.into(), 1);
    }
    (pieces(w), 1)
}

fn is_number(s: &str) -> bool {
    s.starts_with(|c: char| c.is_ascii_digit()) && s.ends_with(|c: char| c.is_ascii_digit()) && s.bytes().all(|b| b.is_ascii_digit() || b == b'.' || b == b',')
}

fn digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

fn whole(n: u64) -> String {
    let small = |n: u64| NUMBERS.get(n as usize).copied().unwrap_or_default().to_string();
    let (size, name) = match n {
        0..=100 => return small(n),
        101..=999 => (100, "ਸੌ"),
        1_000..=99_999 => (1_000, "ਹਜ਼ਾਰ"),
        100_000..=9_999_999 => (100_000, "ਲੱਖ"),
        10_000_000..=999_999_999 => (10_000_000, "ਕਰੋੜ"),
        _ => (1_000_000_000, "ਅਰਬ"),
    };
    match n % size {
        0 => format!("{} {name}", whole(n / size)),
        rest => format!("{} {name} {}", whole(n / size), whole(rest)),
    }
}

/// This number and a half.
fn half_more(n: u64) -> String {
    match n {
        1 => "ਡੇਢ".into(),
        2 => "ਢਾਈ".into(),
        _ => format!("ਸਾਢੇ {}", whole(n)),
    }
}

fn one_by_one(s: &str) -> String {
    s.bytes().filter(u8::is_ascii_digit).map(|b| NUMBERS[usize::from(b - b'0')]).collect::<Vec<_>>().join(" ")
}

/// The year 1999 has nineteen hundreds.
fn year(n: u64) -> String {
    match n {
        1_100..=1_999 if n % 100 == 0 => format!("{} ਸੌ", whole(n / 100)),
        1_100..=1_999 => format!("{} ਸੌ {}", whole(n / 100), whole(n % 100)),
        _ => whole(n),
    }
}

/// "2,50,000", "3.5" or "1.2.3".
fn number(s: &str) -> String {
    let parts: Vec<&str> = s.split('.').collect();
    let first = parts[0].replace(',', "");
    let long = first.len() > 1 && first.starts_with('0') || first.len() > 12;
    let mut out = match first.parse() {
        Ok(n) if !long => whole(n),
        _ => one_by_one(&first),
    };
    for p in parts.iter().skip(1).filter(|p| !p.is_empty()) {
        // "2.10.15" has numbers behind the dots, and "3.14" has digits.
        let said = if parts.len() > 2 && p.len() < 4 { p.parse().map_or_else(|_| one_by_one(p), whole) } else { one_by_one(p) };
        out += &format!(" {POINT} {said}");
    }
    out
}

fn month(name: &str) -> Option<&'static str> {
    if let Some(m) = MONTHS.iter().find(|m| **m == name || m.replace(NUKTA, "") == name) {
        return Some(m);
    }
    let i = crate::pc::MONTHS.iter().position(|m| name.len() >= 3 && name.is_ascii() && m.get(..name.len()).is_some_and(|m| m.eq_ignore_ascii_case(name)))?;
    MONTHS.get(i).copied()
}

fn date(w: &str, next: &str, then: &str) -> Option<(String, usize)> {
    let day = |s: &str| s.trim_end_matches(char::is_alphabetic).parse::<u64>().ok().filter(|d| (1..=31).contains(d) && s.len() < 5);
    let full = |s: &str| (s.len() == 4 && digits(s)).then(|| s.parse::<u64>().ok()).flatten().filter(|y| (1000..2200).contains(y));
    // "27 ਦਸੰਬਰ 2026", "December 27 2026" and "ਦਸੰਬਰ 2026".
    if let Some(d) = day(w) {
        let m = month(next)?;
        return Some(match full(then) {
            Some(y) => (format!("{} {m} {}", whole(d), year(y)), 3),
            None => (format!("{} {m}", whole(d)), 2),
        });
    }
    if let Some(m) = month(w) {
        return match (day(next), full(next), full(then)) {
            (Some(d), _, Some(y)) => Some((format!("{} {m} {}", whole(d), year(y)), 3)),
            (Some(d), ..) => Some((format!("{} {m}", whole(d)), 2)),
            (_, Some(y), _) => Some((format!("{m} {}", year(y)), 2)),
            // "May" and "March" are other words, too.
            _ => (!w.is_ascii() || w.len() > 5).then(|| (m.to_string(), 1)),
        };
    }
    let parts: Vec<&str> = w.split(['/', '-', '.']).collect();
    if !parts.iter().all(|p| digits(p) && p.len() <= 4) {
        return None;
    }
    let n: Vec<u64> = parts.iter().filter_map(|p| p.parse().ok()).collect();
    let name = |m: u64| MONTHS.get((m as usize).checked_sub(1)?).copied();
    let (d, m, y) = match n[..] {
        [y, m, d] if parts[0].len() == 4 => (d, name(m)?, year(y)),
        [d, m, y] if parts[2].len() == 4 => (d, name(m)?, year(y)),
        [d, m, y] if w.contains('/') && parts[2].len() == 2 => (d, name(m)?, whole(2000 + y)),
        // "05/12", but "1/2" is a half.
        [d, m] if w.contains('/') && parts.iter().all(|p| p.len() == 2) => (d, name(m)?, String::new()),
        _ => return None,
    };
    (1..=31).contains(&d).then(|| (format!("{} {m} {y}", whole(d)), 1))
}

fn time(w: &str, [next, then, last]: [&str; 3], before: &str) -> Option<(String, usize)> {
    let half = |s: &str| match s.to_ascii_lowercase().replace('.', "").as_str() {
        "am" => Some(false),
        "pm" => Some(true),
        _ => None,
    };
    let number = w.trim_end_matches(|c: char| c.is_ascii_alphabetic() || c == '.');
    let (joined, apart) = (half(&w[number.len()..]), half(next));
    if joined.is_none() && number.len() < w.len() {
        return None;
    }
    let parts: Vec<&str> = number.split(':').collect();
    if !parts.iter().all(|p| digits(p) && p.len() < 3) {
        return None;
    }
    let n: Vec<u64> = parts.iter().filter_map(|p| p.parse().ok()).collect();
    let (hour, minute) = match n[..] {
        [h, m, s] if parts[1].len() == 2 && m < 60 && s < 60 => {
            let several = |n: u64| if n == 1 { "ਘੰਟਾ" } else { "ਘੰਟੇ" };
            let all = [(h, several(h)), (m, "ਮਿੰਟ"), (s, "ਸਕਿੰਟ")];
            return Some((all.iter().filter(|p| p.0 > 0).map(|(n, name)| format!("{} {name}", whole(*n))).collect::<Vec<_>>().join(" "), 1));
        }
        [h, m] if parts[1].len() == 2 && h < 25 && m < 60 => (h, m),
        [h] if joined.or(apart).is_some() && (1..13).contains(&h) => (h, 0),
        _ => return None,
    };
    let half = joined.or(apart);
    let mut used = 1 + usize::from(joined.is_none() && apart.is_some());
    // The part of the day is said if it is known, but not twice.
    let of_day = |h: u64| match h % 24 {
        4..=11 => "ਸਵੇਰੇ",
        12..=15 => "ਦੁਪਹਿਰ",
        16..=19 => "ਸ਼ਾਮ",
        _ => "ਰਾਤ",
    };
    let exact = match half {
        Some(pm) => Some(hour % 12 + if pm { 12 } else { 0 }),
        None => (hour > 12 || hour == 0).then_some(hour),
    };
    let told = ["ਸਵੇਰ", "ਦੁਪਹਿਰ", "ਸ਼ਾਮ", "ਰਾਤ", "ਦੇ", "ਤੜਕੇ"].iter().any(|d| before.starts_with(d));
    let day = exact.filter(|_| !told).map_or(String::new(), |h| format!("{} ", of_day(h)));
    let h = if hour % 12 == 0 { 12 } else { hour % 12 };
    let after = whole(h % 12 + 1);
    let (clock, minutes) = match minute {
        0 => (whole(h), false),
        15 => (format!("ਸਵਾ {}", whole(h)), false),
        30 => (half_more(h), false),
        45 => (format!("ਪੌਣੇ {after}"), false),
        m => (format!("{} ਵੱਜ ਕੇ {} ਮਿੰਟ", whole(h), whole(m)), true),
    };
    // What the text says itself about the hour is not said twice.
    let (more, after) = if used == 1 { (next, then) } else { (then, last) };
    let end = match more {
        "ਵਜੇ" => {
            used += 1;
            // "11:20 ਵਜੇ ਸ਼ੁਰੂ" happens at these minutes, but "11:20 ਵਜੇ ਤੋਂ" has its own word.
            let bound = ["", "ਤੋਂ", "ਤੱਕ", "ਤਕ", "ਤੇ", "ਉੱਤੇ", "ਲਈ", "ਦਾ", "ਦੀ", "ਦੇ", "ਨੂੰ", "ਹਨ", "ਹੈ", "ਸੀ", "ਸਨ", "ਅਤੇ", "ਜਾਂ", "ਵਾਲਾ", "ਵਾਲੀ", "ਵਾਲੇ"].contains(&after);
            match (minutes, bound) {
                (false, _) => " ਵਜੇ",
                (_, true) => "",
                _ => " ਤੇ",
            }
        }
        "ਵੱਜੇ" if minutes => { used += 1; " ਹੋਏ" }
        "ਵੱਜ" if minutes => { used += 1; " ਹੋ" }
        "ਵੱਜੇ" | "ਵੱਜ" => "",
        _ if minutes => "",
        _ => " ਵਜੇ",
    };
    Some((format!("{day}{clock}{end}"), used))
}

/// "98765 43210", "+91 98765-43210" and other long rows of digits.
fn telephone(words: &[Word]) -> Option<(String, usize)> {
    let row = |s: &str| s.trim_start_matches('+').split('-').all(digits);
    let mut used = 0;
    let mut all = String::new();
    for w in words {
        if !row(w.core) || (used > 0 && w.core.starts_with('+')) {
            break;
        }
        used += 1;
        all += w.core;
        if !w.goes_on() {
            break;
        }
    }
    let count = all.bytes().filter(u8::is_ascii_digit).count();
    // Two years beside each other are no telephone number.
    let one = used == 1 && all.contains('-') && all.split('-').count() > 2;
    let enough = if used == 1 && !one { 10 } else { 9 };
    let plus = if all.starts_with('+') { "ਪਲੱਸ " } else { "" };
    let digits = || all.split(['-', '+']).filter(|p| !p.is_empty()).map(one_by_one).collect::<Vec<_>>().join(" ");
    (count >= enough || (!plus.is_empty() && count > 5)).then(|| (format!("{plus}{}", digits()), used))
}

/// A number with what belongs to it: "₹500", "5 km", "3-5", "50%", "5ਵਾਂ".
fn amount(w: &str, next: &str, then: &str, before: &str) -> Option<(String, usize)> {
    let sign = |s: &str| MONEY.iter().find(|m| m.0 == s);
    // "-₹500"
    let digit_first = |s: &str| s.starts_with(|c: char| c.is_ascii_digit());
    if let Some(rest) = w.strip_prefix('-').filter(|r| MONEY.iter().any(|m| r.strip_prefix(m.0).is_some_and(digit_first))) {
        return amount(rest, next, then, before).map(|(said, used)| (format!("{MINUS} {said}"), used));
    }
    // "Rs 500", "₹500", "$2 million", "₹5K".
    if let Some(m) = sign(w) && is_number(next) {
        return Some(money(next, m, then, 2));
    }
    if let Some((m, rest)) = MONEY.iter().filter_map(|m| Some((m, w.strip_prefix(m.0)?))).find(|(_, r)| r.starts_with(|c: char| c.is_ascii_digit())) {
        let n = rest.trim_end_matches(|c: char| !c.is_ascii_digit());
        if is_number(n) {
            let tail = &rest[n.len()..];
            if tail.is_empty() {
                return Some(money(n, m, next, 1));
            }
            // "₹5K", "₹45,000/ਮਹੀਨਾ", and "₹250/-", where nobody says the end.
            let (large, thing) = tail.split_once('/').unwrap_or((tail, ""));
            let thing = match thing {
                "" | "-" => String::new(),
                _ => format!(" ਪ੍ਰਤੀ {}", UNITS.iter().find(|u| u.0 == thing).map_or_else(|| pieces(thing), |u| u.1.to_string())),
            };
            let more = if large.is_empty() || LARGE.iter().any(|l| l.0 == large) { String::new() } else { format!(" {}", pieces(large)) };
            return Some((money(n, m, large, 1).0 + &more + &thing, 1));
        }
    }
    let (minus, w) = match w.strip_prefix('-') {
        Some(rest) if rest.starts_with(|c: char| c.is_ascii_digit()) => (format!("{MINUS} "), rest),
        _ => (String::new(), w),
    };
    let n = w.trim_end_matches(|c: char| !c.is_ascii_digit());
    let rest = &w[n.len()..];
    let unit = |name: &str| UNITS.iter().find(|u| u.0 == name);
    let measured = |n: &str, u: &(&str, &str, &str)| format!("{minus}{} {}", number(n), if n == "1" { u.1 } else { u.2 });
    if is_number(n) {
        if rest.is_empty() {
            if let Some(m) = sign(next) {
                return Some((minus + &money(n, m, "", 1).0, 2));
            }
            // Two and a half has a word of its own, and "ਸਾਢੇ" is "and a half".
            if let Some(a) = n.strip_suffix(".5").and_then(|a| a.parse::<u64>().ok()).filter(|a| (1..100).contains(a))
                && (next.starts_with("ਘੰਟ") || LARGE.iter().any(|l| l.0 == next && !next.is_ascii()))
            {
                return Some((minus + &half_more(a), 1));
            }
            if let Some(u) = unit(next) {
                return Some((measured(n, u), 2));
            }
            if matches!(next, "×" | "x") && then.starts_with(|c: char| c.is_ascii_digit()) {
                return Some((format!("{} ਗੁਣਾ", number(n)), 2));
            }
            let year_like = n.len() == 4 && digits(n) && (1500..2000).contains(&n.parse().unwrap_or(0)) || before.starts_with("ਸਾਲ") || before == "ਸੰਨ";
            return Some((minus.clone() + &if year_like && digits(n) { n.parse().map_or_else(|_| number(n), year) } else { number(n) }, 1));
        }
        if let Some(u) = unit(rest) {
            return Some((measured(n, u), 1));
        }
        if let Some(m) = sign(rest) {
            return Some((minus + &money(n, m, "", 1).0, 1));
        }
        if let Some(said) = ordinal(n, rest) {
            return Some((said, 1));
        }
        if rest.starts_with(gurmukhi) {
            return Some((format!("{} {}", number(n), pieces(rest)), 1));
        }
    }
    // Two numbers and what is between them.
    let (a, b) = w.split_once(['-', '–', 'x', '×', '/', '+', '='])?;
    let between = w[a.len()..].chars().next()?;
    let (b, rest) = b.split_at(b.trim_end_matches(|c: char| !c.is_ascii_digit()).len());
    if !is_number(a) || !is_number(b) {
        return None;
    }
    let (u, used) = match (unit(rest), unit(next)) {
        (Some(u), _) => (format!(" {}", u.2), 1),
        (_, Some(u)) if rest.is_empty() => (format!(" {}", u.2), 2),
        _ if rest.is_empty() => (String::new(), 1),
        _ => return None,
    };
    let word = match (between, a, b) {
        ('/', "1", "2") => return Some((format!("ਅੱਧਾ{u}"), used)),
        ('/', "24", "7") => "",
        ('/', ..) => "ਬਟਾ",
        ('x' | '×', ..) => "ਗੁਣਾ",
        ('+', ..) => "ਪਲੱਸ",
        ('=', ..) => "ਬਰਾਬਰ",
        _ => "ਤੋਂ",
    };
    Some((format!("{minus}{} {word} {}{u}", number(a), number(b)), used))
}

fn money(n: &str, m: &(&str, &str, &str, &str), next: &str, used: usize) -> (String, usize) {
    if let Some((_, large)) = LARGE.iter().find(|l| l.0 == next) {
        return (format!("{} {large} {}", number(n), m.2), used + 1);
    }
    // "$4.50" is four dollars and fifty cents.
    if let Some((a, b)) = n.split_once('.')
        && b.len() == 2
        && let Ok(cents) = b.parse::<u64>()
        && let Ok(first) = a.replace(',', "").parse::<u64>()
    {
        let name = if first == 1 { m.1 } else { m.2 };
        let (first, small) = (format!("{} {name}", whole(first)), format!("{} {}", whole(cents), m.3));
        return (if cents == 0 { first } else { format!("{first} {small}") }, used);
    }
    (format!("{} {}", number(n), if n == "1" { m.1 } else { m.2 }), used)
}

/// What makes an ordinal number: male, female, and before "ਦਾ" or for several.
fn form(ending: &str) -> Option<usize> {
    match ending {
        "st" | "nd" | "rd" | "th" | "ਵਾਂ" | "ਲਾ" | "ਜਾ" | "ਥਾ" => Some(0),
        "ਵੀਂ" | "ਲੀ" | "ਜੀ" | "ਥੀ" => Some(1),
        "ਵੇਂ" | "ਲੇ" | "ਜੇ" | "ਥੇ" => Some(2),
        _ => None,
    }
}

/// "1st", "5ਵਾਂ" and "2ਜੀ".
fn ordinal(n: &str, ending: &str) -> Option<String> {
    if !digits(n) {
        return None;
    }
    let form = form(ending)?;
    if ending == "ਜੀ" && n != "2" && n != "3" {
        return None; // 4G and 5G
    }
    let n: u64 = n.parse().ok()?;
    let (a, b) = (["ਾ", "ੀ", "ੇ"][form], ["ਵਾਂ", "ਵੀਂ", "ਵੇਂ"][form]);
    let said = match n {
        1 => format!("ਪਹਿਲ{a}"),
        2 => format!("ਦੂਜ{a}"),
        3 => format!("ਤੀਜ{a}"),
        4 => format!("ਚੌਥ{a}"),
        _ => {
            let all = whole(n);
            let stem = all.strip_suffix("ਾਂ").or_else(|| all.strip_suffix('ਂ')).unwrap_or(&all);
            format!("{stem}{b}")
        }
    };
    Some(said)
}

/// A word of any kind: a name, an address, a file, or several joined by signs.
fn pieces(w: &str) -> String {
    // Of an address only the name of the site matters, and of a path the file.
    let site = w.split_once("://").map(|(_, rest)| rest).or_else(|| w.starts_with("www.").then_some(w));
    let w = match site {
        Some(s) => s.trim_start_matches("www.").split(['/', '?', '#']).next().unwrap_or_default(),
        None => w.rsplit('\\').next().unwrap_or_default(),
    };
    let lower = w.to_lowercase();
    if let Some((_, said)) = WORDS.iter().find(|x| x.0 == lower) {
        return said.to_string();
    }
    let all: Vec<char> = w.chars().collect();
    // "example.com" and "report.pdf", but not "U.S" or "ਐਮ.ਏ".
    let named = w.split('.').any(|p| p.chars().filter(|c| c.is_ascii_alphanumeric()).count() > 1);
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < all.len() {
        let kind = kind(all[i]);
        let mut end = i + 1;
        while end < all.len() && (self::kind(all[end]) == kind && kind != Kind::Sign || (kind == Kind::Latin && all[end] == '\'' && all.get(end + 1).is_some_and(|c| c.is_ascii_alphabetic()))) {
            end += 1;
        }
        // "45,000" and "2.5" are one number here, too.
        let digit = |at: usize| all.get(at).is_some_and(char::is_ascii_digit);
        while kind == Kind::Digit && (digit(end) || (digit(end + 1) && (all.get(end) == Some(&'.') || (all.get(end) == Some(&',') && digit(end + 2))))) {
            end += 1;
        }
        let run: String = all[i..end].iter().collect();
        let near = |at: Option<usize>| at.and_then(|at| all.get(at)).map(|c| self::kind(*c));
        match kind {
            Kind::Latin => out.extend(humps(&run).iter().map(|w| latin(w))),
            Kind::Digit => {
                // "MP3" and "4K"
                let beside = near(i.checked_sub(1)) == Some(Kind::Latin) || near(Some(end)) == Some(Kind::Latin);
                match run.parse::<usize>().ok().filter(|_| beside && run.len() == 1).and_then(|n| DIGITS.get(n)) {
                    Some(d) => out.push(d.to_string()),
                    None => out.push(number(&run)),
                }
            }
            Kind::Gurmukhi => out.push(run),
            Kind::Devanagari => out.push(from_devanagari(&run)),
            Kind::Sign => {
                let inside = i > 0 && end < all.len();
                if all[i] == '.' && inside && named && near(Some(end)).is_some_and(|k| k == Kind::Latin || k == Kind::Digit) {
                    out.push(if all[i - 1].is_ascii_digit() && all[end].is_ascii_digit() { POINT } else { DOT }.into());
                } else if all[i] == '#' && near(Some(end)) == Some(Kind::Digit) {
                    out.push("ਨੰਬਰ".into());
                } else if let Some((_, said)) = SIGNS.iter().find(|s| s.0 == all[i]) {
                    out.push(said.to_string());
                }
            }
        }
        i = end;
    }
    out.join(" ")
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Latin,
    Digit,
    Gurmukhi,
    Devanagari,
    Sign,
}

fn kind(c: char) -> Kind {
    match c {
        '0'..='9' => Kind::Digit,
        '\u{A00}'..='\u{A7F}' => Kind::Gurmukhi,
        '\u{900}'..='\u{97F}' if c != '।' && c != '॥' => Kind::Devanagari,
        c if c.is_ascii_alphabetic() || (c.is_alphabetic() && c < '\u{250}') => Kind::Latin,
        _ => Kind::Sign,
    }
}

/// "PlayStation" is two words, "USB" and "iPhone" are one.
fn humps(w: &str) -> Vec<String> {
    let all: Vec<char> = w.chars().collect();
    let mut out = vec![String::new()];
    for (i, c) in all.iter().enumerate() {
        let starts = c.is_uppercase() && i > 1 && all[i - 1].is_lowercase();
        // "PDFReader"
        let ends = c.is_uppercase() && i > 1 && all[i - 1].is_uppercase() && all.get(i + 1).is_some_and(|n| n.is_lowercase()) && all.len() > i + 2;
        if starts || ends {
            out.push(String::new());
        }
        if let Some(last) = out.last_mut() {
            last.push(*c);
        }
    }
    out
}

/// A Latin word in Gurmukhi letters.
fn latin(w: &str) -> String {
    let plain: String = w.chars().map(fold).collect();
    let lower = plain.to_lowercase();
    if let Some((_, said)) = WORDS.iter().find(|x| x.0 == lower) {
        return said.to_string();
    }
    let count = plain.chars().filter(char::is_ascii_alphabetic).count();
    let vowels = lower.chars().any(|c| "aeiouy".contains(c));
    // "PDF", "CEO" and "Mbps", but "HELLO" is a word that is shouted.
    let shouted = count > 1 && !plain.chars().any(|c| c.is_ascii_lowercase());
    if count == 1 || !vowels || (shouted && count < 5) {
        return lower.bytes().filter(u8::is_ascii_lowercase).filter_map(|b| LETTERS.get(usize::from(b - b'a'))).copied().collect::<Vec<_>>().join(" ");
    }
    let heard: String = english_sounds(&if shouted { lower.clone() } else { plain }).iter().map(|s| s.phonemes.as_str()).collect::<Vec<_>>().concat();
    from_phonemes(&heard)
}

fn fold(c: char) -> char {
    match c {
        'à'..='å' | 'ā' | 'ă' | 'ą' => 'a',
        'À'..='Å' => 'A',
        'ç' | 'ć' | 'č' => 'c',
        'è'..='ë' | 'ē' | 'ę' | 'ě' => 'e',
        'È'..='Ë' => 'E',
        'ì'..='ï' | 'ī' | 'ı' => 'i',
        'ñ' | 'ń' | 'ň' => 'n',
        'ò'..='ö' | 'ø' | 'ō' => 'o',
        'Ò'..='Ö' | 'Ø' => 'O',
        'ù'..='ü' | 'ū' => 'u',
        'Ù'..='Ü' => 'U',
        'š' | 'ś' | 'ş' | 'ß' => 's',
        'ž' | 'ź' | 'ż' => 'z',
        'ý' | 'ÿ' => 'y',
        'ł' => 'l',
        'ř' => 'r',
        _ => c,
    }
}

/// The nasal sound before a consonant: which sign it is depends on the vowel.
fn nasal(out: &str) -> char {
    match out.chars().next_back() {
        Some(c) if "ਿੁੂਅਇ".contains(c) || ('ਕ'..='ਹ').contains(&c) || c == NUKTA || c == 'ੜ' => 'ੰ',
        _ => 'ਂ',
    }
}

/// English phonemes, in the letters of Kokoro, become Gurmukhi letters as they
/// are heard in Punjab: "t" is ਟ, and "th" is ਥ.
fn from_phonemes(heard: &str) -> String {
    let mut all: Vec<char> = Vec::new();
    // The vowels that are said strongly.
    let mut strong = Vec::new();
    for c in heard.chars() {
        match c {
            'ˈ' | 'ˌ' => strong.push(all.len()),
            'ː' => {}
            c => all.push(c),
        }
    }
    let mut out = String::new();
    // A vowel after a consonant is a sign, and otherwise a letter.
    let mut open = false;
    for (i, &c) in all.iter().enumerate() {
        let (before, next, last) = (i.checked_sub(1).map(|i| all[i]), all.get(i + 1).copied(), i + 1 == all.len());
        let vowel = match c {
            'A' => Some(("ੇ", "ਏ")),
            'ɛ' | 'æ' => Some(("ੈ", "ਐ")),
            'ɑ' | 'a' => Some(("ਾ", "ਆ")),
            'ɔ' => Some(("ੌ", "ਔ")),
            'i' => Some(("ੀ", "ਈ")),
            'ɪ' if last => Some(("ੀ", "ਈ")),
            // "message", "manager"
            'ɪ' if next == Some('ʤ') && !strong.contains(&i) => Some(("ੇ", "ਏ")),
            'ɪ' => Some(("ਿ", "ਇ")),
            // "document"
            'ə' if next == Some('n') && all.get(i + 2) == Some(&'t') => Some(("ੈ", "ਐ")),
            // "devices"
            'ə' if next == Some('z') && i + 2 == all.len() => Some(("ਿ", "ਇ")),
            // "virus", "lion": the vowel before it is enough.
            'ə' | 'ᵊ' if before == Some('I') && !last => Some(("", "")),
            'u' if before == Some('j') && i > 1 => Some(("ਿਊ", "ਯੂ")),
            'u' => Some(("ੂ", "ਊ")),
            'ʊ' if before == Some('j') && i > 1 => Some(("ਿਊ", "ਯੂ")),
            'ʊ' => Some(("ੁ", "ਉ")),
            'ə' if last && i > 0 => Some(("ਾ", "ਆ")),
            'ʌ' | 'ə' | 'ɜ' | 'ᵊ' | 'ɐ' => Some(("", "ਅ")),
            'I' if matches!(next, Some('ə' | 'ᵊ' | 'ɹ')) => Some(("ਾਇ", "ਆਇ")),
            'I' => Some(("ਾਈ", "ਆਈ")),
            'W' => Some(("ਾਊ", "ਆਊ")),
            'O' => Some(("ੋ", "ਓ")),
            'Y' if next == Some('n') => Some(("ੁਆਇ", "ਔਇ")),
            'Y' => Some(("ੌਇ", "ਔਇ")),
            _ => None,
        };
        if let Some((sign, letter)) = vowel {
            out += if open { sign } else { letter };
            open = false;
            // A short vowel before the last consonant is cut off: "click", "net".
            let short = matches!(c, 'ɛ' | 'ɪ' | 'ʌ' | 'ʊ') && i + 2 == all.len() && strong.contains(&i);
            if short && next.is_some_and(|n| "ptkbdɡʧʤʃ".contains(n)) {
                out.push('ੱ');
            }
            continue;
        }
        let stop = |n: Option<char>| n.is_some_and(|n| "ptTkbdɡʧʤszʃʒ".contains(n));
        let letter = match c {
            'n' if stop(next) && !out.is_empty() => {
                out.push(nasal(&out));
                continue;
            }
            'm' if matches!(next, Some('p' | 'b')) && !out.is_empty() => {
                out.push(nasal(&out));
                continue;
            }
            'ŋ' => {
                out.push(nasal(&out));
                if matches!(next, Some('k' | 'ɡ')) {
                    continue;
                }
                "ਗ"
            }
            'p' => "ਪ",
            'b' => "ਬ",
            't' | 'T' | 'ɾ' | 'ʔ' => "ਟ",
            'd' => "ਡ",
            'k' => "ਕ",
            'ɡ' | 'g' => "ਗ",
            'f' => "ਫ",
            'v' | 'w' => "ਵ",
            'θ' => "ਥ",
            'ð' => "ਦ",
            's' => "ਸ",
            'z' | 'ʒ' => "ਜ਼",
            'ʃ' => "ਸ਼",
            'h' => "ਹ",
            'm' => "ਮ",
            'n' => "ਨ",
            'l' => "ਲ",
            // It hangs below the consonant before it: "print".
            'ɹ' | 'r' if open && before.is_some_and(|b| "ptkbdɡfθʃ".contains(b)) => "੍ਰ",
            'ɹ' | 'r' => "ਰ",
            'ʧ' => "ਚ",
            'ʤ' => "ਜ",
            // "computer": the vowel after it already has it.
            'j' if i > 0 && matches!(next, Some('u' | 'ʊ')) => continue,
            'j' => "ਯ",
            _ => continue,
        };
        out += letter;
        open = true;
    }
    out
}

/// A Hindi word in Gurmukhi letters.
fn from_devanagari(w: &str) -> String {
    let all: Vec<char> = w.chars().filter(|c| !matches!(c, '\u{200B}'..='\u{200F}')).collect();
    let mut out = String::new();
    let mut i = 0;
    while i < all.len() {
        let c = all[i];
        let next = all.get(i + 1).copied();
        // Two blocks of the same order: most letters are only some places away.
        let same = char::from_u32(c as u32 + 0x100).filter(|g| known(*g));
        match c {
            'ँ' | 'ं' => out.push(nasal(&out)),
            'ऋ' => out += "ਰਿ",
            'ृ' => out += "੍ਰਿ",
            'ऑ' | 'ऍ' => out.push('ਆ'),
            'ॉ' | 'ॅ' => out.push('ਾ'),
            'ऎ' => out.push('ਏ'),
            'ऒ' => out.push('ਓ'),
            'ॆ' => out.push('ੇ'),
            'ॊ' => out.push('ੋ'),
            'श' | 'ष' => out.extend(['ਸ', NUKTA]),
            // These have a dot that is part of the letter.
            '\u{958}' => out.push('ਕ'),
            '\u{959}' => out.extend(['ਖ', NUKTA]),
            '\u{95A}' => out.extend(['ਗ', NUKTA]),
            '\u{95B}' => out.extend(['ਜ', NUKTA]),
            '\u{95C}' => out.push('ੜ'),
            '\u{95D}' => out.extend(['ੜ', JOIN, 'ਹ']),
            '\u{95E}' => out.extend(['ਫ', NUKTA]),
            '\u{95F}' => out.push('ਯ'),
            '\u{929}' => out.push('ਨ'),
            '\u{931}' => out.push('ਰ'),
            // "हिन्दी", but "उन्हें"
            'न' | 'म' | 'ङ' | 'ञ' | 'ण' if next == Some('\u{94D}') && all.get(i + 2).is_some_and(|a| ('क'..='भ').contains(a) && *a != 'न') && !out.is_empty() => {
                out.push(nasal(&out));
                i += 1;
            }
            // Nobody hears that it is short at the end.
            'ि' if next.is_none() && i > 1 => out.push('ੀ'),
            'ळ' | '\u{934}' => out.push('ਲ'),
            '\u{93C}' => match out.chars().next_back() {
                Some('ਡ') => {
                    out.pop();
                    out.push('ੜ');
                }
                Some('ਢ') => {
                    out.pop();
                    out.extend(['ੜ', JOIN, 'ਹ']);
                }
                Some('ਖ' | 'ਗ' | 'ਜ' | 'ਫ' | 'ਸ' | 'ਲ') => out.push(NUKTA),
                _ => {}
            },
            // "प्यार" is ਪਿਆਰ, and "व्यक्ति" is ਵਿਅਕਤੀ.
            '\u{94D}' if next == Some('य') => {
                let vowel = all.get(i + 2).copied().and_then(|v| "ा ि ी ु ू े ै ो ौ".split(' ').position(|s| s.starts_with(v)));
                out.push('ਿ');
                out.push(vowel.and_then(|v| "ਆਇਈਉਊਏਐਓਔ".chars().nth(v)).unwrap_or('ਅ'));
                i += 1 + usize::from(vowel.is_some());
            }
            // Only ਰ and ਹ are written below another letter.
            '\u{94D}' => {
                if matches!(next, Some('र' | 'ह')) {
                    out.push(JOIN);
                }
            }
            'ज' if next == Some('\u{94D}') && all.get(i + 2) == Some(&'ञ') => {
                out += "ਗਿਆ";
                i += 2;
                // "ज्ञान" has a long vowel of its own.
                if all.get(i + 1) == Some(&'ा') {
                    i += 1;
                }
            }
            _ => {
                if let Some(g) = same {
                    // A consonant that is held gets a sign before it: "पक्का", "अच्छा".
                    let twin = |c: char| match c {
                        'ख' => 'क', 'घ' => 'ग', 'छ' => 'च', 'झ' => 'ज', 'ठ' => 'ट', 'ढ' => 'ड', 'थ' => 'त', 'ध' => 'द', 'फ' => 'प', 'भ' => 'ब',
                        c => c,
                    };
                    let after = all.get(i + 2).copied();
                    if next == Some('\u{94D}') && after.is_some_and(|a| a == c || twin(a) == c) && ('क'..='ह').contains(&c) {
                        out.push(if matches!(c, 'न' | 'म') { nasal(&out) } else { 'ੱ' });
                        i += 2;
                        continue;
                    }
                    out.push(g);
                }
            }
        }
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_say(list: &[(&str, &str)]) {
        for (written, said) in list {
            assert_eq!(&spoken(written), said, "{written}");
        }
    }

    #[test]
    fn says_numbers_and_units() {
        all_say(&[
            ("0, 5, 29, 75, 99, 100, 105", "ਸਿਫ਼ਰ, ਪੰਜ, ਉਨੱਤੀ, ਪੰਝੱਤਰ, ਨੜਿੰਨਵੇਂ, ਇੱਕ ਸੌ, ਇੱਕ ਸੌ ਪੰਜ।"),
            ("1234567 ਜਾਂ 2,50,000 ਜਾਂ 15000000", "ਬਾਰਾਂ ਲੱਖ ਚੌਂਤੀ ਹਜ਼ਾਰ ਪੰਜ ਸੌ ਸਤਾਹਠ ਜਾਂ ਦੋ ਲੱਖ ਪੰਜਾਹ ਹਜ਼ਾਰ ਜਾਂ ਇੱਕ ਕਰੋੜ ਪੰਜਾਹ ਲੱਖ।"),
            ("3.5, 0.25, 2.10.15, 007, ੧੨", "ਤਿੰਨ ਪੁਆਇੰਟ ਪੰਜ, ਸਿਫ਼ਰ ਪੁਆਇੰਟ ਦੋ ਪੰਜ, ਦੋ ਪੁਆਇੰਟ ਦਸ ਪੁਆਇੰਟ ਪੰਦਰਾਂ, ਸਿਫ਼ਰ ਸਿਫ਼ਰ ਸੱਤ, ਬਾਰਾਂ।"),
            ("2.5 ਘੰਟੇ, 1.5 ਲੱਖ, 3.5 ਕਰੋੜ", "ਢਾਈ ਘੰਟੇ, ਡੇਢ ਲੱਖ, ਸਾਢੇ ਤਿੰਨ ਕਰੋੜ।"),
            ("20 °C, -5°C, 65%, 12 km/h, 8GB", "ਵੀਹ ਡਿਗਰੀ, ਮਾਈਨਸ ਪੰਜ ਡਿਗਰੀ, ਪੈਂਹਠ ਫ਼ੀਸਦੀ, ਬਾਰਾਂ ਕਿਲੋਮੀਟਰ ਪ੍ਰਤੀ ਘੰਟਾ, ਅੱਠ ਜੀ ਬੀ।"),
            ("₹500, ₹1, Rs. 250, $4.50, 12 €, ₹5 ਲੱਖ, $2 million, ₹5K", "ਪੰਜ ਸੌ ਰੁਪਏ, ਇੱਕ ਰੁਪਇਆ, ਦੋ ਸੌ ਪੰਜਾਹ ਰੁਪਏ, ਚਾਰ ਡਾਲਰ ਪੰਜਾਹ ਸੈਂਟ, ਬਾਰਾਂ ਯੂਰੋ, ਪੰਜ ਲੱਖ ਰੁਪਏ, ਦੋ ਮਿਲੀਅਨ ਡਾਲਰ, ਪੰਜ ਹਜ਼ਾਰ ਰੁਪਏ।"),
            ("3-5 ਮਿੰਟ, 5-10 km, 1/2, 1920x1080", "ਤਿੰਨ ਤੋਂ ਪੰਜ ਮਿੰਟ, ਪੰਜ ਤੋਂ ਦਸ ਕਿਲੋਮੀਟਰ, ਅੱਧਾ, ਇੱਕ ਹਜ਼ਾਰ ਨੌਂ ਸੌ ਵੀਹ ਗੁਣਾ ਇੱਕ ਹਜ਼ਾਰ ਅੱਸੀ।"),
            ("98765 43210", "ਨੌਂ ਅੱਠ ਸੱਤ ਛੇ ਪੰਜ ਚਾਰ ਤਿੰਨ ਦੋ ਇੱਕ ਸਿਫ਼ਰ।"),
            ("5ਵਾਂ, 1ਲੀ, 21ਵੀਂ, 2nd, 9ਵਾਂ, 5ਵਜੇ", "ਪੰਜਵਾਂ, ਪਹਿਲੀ, ਇੱਕੀਵੀਂ, ਦੂਜਾ, ਨੌਵਾਂ, ਪੰਜ ਵਜੇ।"),
        ]);
    }

    #[test]
    fn says_prices_and_calculations() {
        all_say(&[
            ("₹45,000/ਮਹੀਨਾ, ₹45,000.00/ਮਹੀਨਾ", "ਪੰਤਾਲੀ ਹਜ਼ਾਰ ਰੁਪਏ ਪ੍ਰਤੀ ਮਹੀਨਾ, ਪੰਤਾਲੀ ਹਜ਼ਾਰ ਰੁਪਏ ਪ੍ਰਤੀ ਮਹੀਨਾ।"),
            ("₹250/- ਵਿੱਚ", "ਦੋ ਸੌ ਪੰਜਾਹ ਰੁਪਏ ਵਿੱਚ।"), ("$1,299/ਸਾਲ, ₹45K/ਮਹੀਨਾ, ₹60/kg", "ਇੱਕ ਹਜ਼ਾਰ ਦੋ ਸੌ ਨੜਿੰਨਵੇਂ ਡਾਲਰ ਪ੍ਰਤੀ ਸਾਲ, ਪੰਤਾਲੀ ਹਜ਼ਾਰ ਰੁਪਏ ਪ੍ਰਤੀ ਮਹੀਨਾ, ਸੱਠ ਰੁਪਏ ਪ੍ਰਤੀ ਕਿਲੋ।"),
            ("-$1,234.56", "ਮਾਈਨਸ ਇੱਕ ਹਜ਼ਾਰ ਦੋ ਸੌ ਚੌਂਤੀ ਡਾਲਰ ਛਪੰਜਾ ਸੈਂਟ।"), ("ਬੈਲੇਂਸ -$1,234.56", "ਬੈਲੇਂਸ ਮਾਈਨਸ ਇੱਕ ਹਜ਼ਾਰ ਦੋ ਸੌ ਚੌਂਤੀ ਡਾਲਰ ਛਪੰਜਾ ਸੈਂਟ।"),
            ("-5°C ਹੈ।", "ਮਾਈਨਸ ਪੰਜ ਡਿਗਰੀ ਹੈ।"), ("–5°C, -₹500, -12 €", "ਮਾਈਨਸ ਪੰਜ ਡਿਗਰੀ, ਮਾਈਨਸ ਪੰਜ ਸੌ ਰੁਪਏ, ਮਾਈਨਸ ਬਾਰਾਂ ਯੂਰੋ।"),
            ("- 5 ਸੇਬ", "ਪੰਜ ਸੇਬ।"), ("₹45,000~₹50,000, GPT-4.5", "ਰੁਪਏ ਪੰਤਾਲੀ ਹਜ਼ਾਰ ਰੁਪਏ ਪੰਜਾਹ ਹਜ਼ਾਰ, ਜੀ ਪੀ ਟੀ ਚਾਰ ਪੁਆਇੰਟ ਪੰਜ।"),
            ("7 - 3 = 4", "ਸੱਤ ਮਾਈਨਸ ਤਿੰਨ ਬਰਾਬਰ ਚਾਰ।"), ("10 / 2 = 5", "ਦਸ ਭਾਗ ਦੋ ਬਰਾਬਰ ਪੰਜ।"), ("5 * 3 = 15", "ਪੰਜ ਗੁਣਾ ਤਿੰਨ ਬਰਾਬਰ ਪੰਦਰਾਂ।"),
            ("7-3=4, 10/2=5, 5*3=15", "ਸੱਤ ਮਾਈਨਸ ਤਿੰਨ ਬਰਾਬਰ ਚਾਰ, ਦਸ ਭਾਗ ਦੋ ਬਰਾਬਰ ਪੰਜ, ਪੰਜ ਗੁਣਾ ਤਿੰਨ ਬਰਾਬਰ ਪੰਦਰਾਂ।"),
            // Spans and parts are no calculation.
            ("3-5, 2/5", "ਤਿੰਨ ਤੋਂ ਪੰਜ, ਦੋ ਬਟਾ ਪੰਜ।"),
        ]);
    }

    #[test]
    fn says_times_and_dates() {
        all_say(&[
            ("ਹੁਣ 10:30 ਵਜੇ ਹਨ।", "ਹੁਣ ਸਾਢੇ ਦਸ ਵਜੇ ਹਨ।"),
            ("1:30, 2:30 ਵਜੇ, 9:15 ਵਜੇ, 12:45", "ਡੇਢ ਵਜੇ, ਢਾਈ ਵਜੇ, ਸਵਾ ਨੌਂ ਵਜੇ, ਪੌਣੇ ਇੱਕ ਵਜੇ।"),
            ("9:05 AM ਤੋਂ 5 PM ਤੱਕ", "ਸਵੇਰੇ ਨੌਂ ਵੱਜ ਕੇ ਪੰਜ ਮਿੰਟ ਤੋਂ ਸ਼ਾਮ ਪੰਜ ਵਜੇ ਤੱਕ।"),
            ("ਸ਼ਾਮ ਦੇ 5:30 ਵਜੇ, 15:30 ਵਜੇ, 0:10", "ਸ਼ਾਮ ਦੇ ਸਾਢੇ ਪੰਜ ਵਜੇ, ਦੁਪਹਿਰ ਸਾਢੇ ਤਿੰਨ ਵਜੇ, ਰਾਤ ਬਾਰਾਂ ਵੱਜ ਕੇ ਦਸ ਮਿੰਟ।"),
            ("11:20 ਵਜੇ ਸ਼ੁਰੂ, 11:20 ਵਜੇ ਤੱਕ, 10:35 ਵੱਜ ਗਏ ਹਨ", "ਗਿਆਰਾਂ ਵੱਜ ਕੇ ਵੀਹ ਮਿੰਟ ਤੇ ਸ਼ੁਰੂ, ਗਿਆਰਾਂ ਵੱਜ ਕੇ ਵੀਹ ਮਿੰਟ ਤੱਕ, ਦਸ ਵੱਜ ਕੇ ਪੈਂਤੀ ਮਿੰਟ ਹੋ ਗਏ ਹਨ।"),
            ("30/12/2026, 2026-12-30, 05/12", "ਤੀਹ ਦਸੰਬਰ ਦੋ ਹਜ਼ਾਰ ਛੱਬੀ, ਤੀਹ ਦਸੰਬਰ ਦੋ ਹਜ਼ਾਰ ਛੱਬੀ, ਪੰਜ ਦਸੰਬਰ।"),
            ("December 27, 2026 ਨੂੰ", "ਸਤਾਈ ਦਸੰਬਰ ਦੋ ਹਜ਼ਾਰ ਛੱਬੀ ਨੂੰ।"),
            ("15 ਅਗਸਤ 1947", "ਪੰਦਰਾਂ ਅਗਸਤ ਉੱਨੀ ਸੌ ਸੰਤਾਲੀ।"),
        ]);
    }

    #[test]
    fn says_foreign_words() {
        all_say(&[
            ("YouTube ਅਤੇ Chrome ਖੋਲ੍ਹ ਦਿੱਤੇ ਹਨ।", "ਯੂਟਿਊਬ ਅਤੇ ਕ੍ਰੋਮ ਖੋਲ੍ਹ ਦਿੱਤੇ ਹਨ।"),
            ("WhatsApp 'ਤੇ, ਘਰ'ਚ, ਘਰ ’ਚੋਂ", "ਵਟਸਐਪ ਉੱਤੇ, ਘਰ ਵਿੱਚ, ਘਰ ਵਿੱਚੋਂ।"),
            ("PC, USB, Wi-Fi, MP3, 5G, GPT-5", "ਪੀ ਸੀ, ਯੂ ਐੱਸ ਬੀ, ਵਾਈ ਫਾਈ, ਐੱਮ ਪੀ ਥ੍ਰੀ, ਫ਼ਾਈਵ ਜੀ, ਜੀ ਪੀ ਟੀ ਪੰਜ।"),
            ("https://www.youtube.com/watch?v=1 ਵੇਖੋ", "ਯੂਟਿਊਬ ਡਾਟ ਕਾਮ ਵੇਖੋ।"),
            ("C:\\Users\\me\\report.pdf", "ਰਿਪੋਰਟ ਡਾਟ ਪੀ ਡੀ ਐੱਫ।"),
            ("Settings > Bluetooth", "ਸੈਟਿੰਗਜ਼, ਬਲੂਟੂਥ।"),
            ("Dr. ਗਿੱਲ, J.K. Rowling", "ਡਾਕਟਰ ਗਿੱਲ, ਜੇ ਕੇ ਰੋਲਿੰਗ।"),
            ("weather manager click birthday", "ਵੈਦਰ ਮੈਨੇਜਰ ਕਲਿੱਕ ਬਰਥਡੇ।"),
            ("नमस्ते, अच्छा, हिन्दी, प्यार, ज्ञान, पढ़ाई, दिल्ली", "ਨਮਸਤੇ, ਅੱਛਾ, ਹਿੰਦੀ, ਪਿਆਰ, ਗਿਆਨ, ਪੜ੍ਹਾਈ, ਦਿੱਲੀ।"),
        ]);
    }

    #[test]
    fn leaves_out_what_nobody_says() {
        all_say(&[
            ("", ""), ("...", ""), ("\u{1F600}", ""), (":) (", ""), ("ਹਾਂ", "ਹਾਂ।"), ("ਹਾਂ।", "ਹਾਂ।"), ("ਸੱਚ?!", "ਸੱਚ?"),
            ("ਉਸਨੇ ਕਿਹਾ \"ਠੀਕ ਹੈ\" … ਫਿਰ — ਹੌਲੀ-ਹੌਲੀ! \u{1F600}", "ਉਸਨੇ ਕਿਹਾ ਠੀਕ ਹੈ, ਫਿਰ, ਹੌਲੀ ਹੌਲੀ!"),
            ("**ਦੋ ਚੀਜ਼ਾਂ:**\n- ਦੁੱਧ\n- ਬਰੈੱਡ (ਚਿੱਟੀ)", "ਦੋ ਚੀਜ਼ਾਂ, ਦੁੱਧ। ਬਰੈੱਡ, ਚਿੱਟੀ।"),
            ("1. ਦੁੱਧ\n2. ਰੋਟੀ", "ਇੱਕ, ਦੁੱਧ। ਦੋ, ਰੋਟੀ।"),
        ]);
    }

    #[test]
    fn every_table_has_letters_that_the_voice_knows() {
        let said = WORDS.iter().map(|w| w.1).chain(SHORT.iter().map(|w| w.1)).chain(UNITS.iter().flat_map(|u| [u.1, u.2])).chain(MONEY.iter().flat_map(|m| [m.1, m.2, m.3])).chain(LARGE.iter().map(|l| l.1));
        for w in said.chain(NUMBERS).chain(DIGITS).chain(MONTHS).chain(LETTERS).chain(SIGNS.iter().map(|s| s.1)).chain([POINT, DOT, MINUS]) {
            assert!(w.chars().all(|c| c == ' ' || known(c)), "{w}");
        }
    }

    /// Anything can be on a page that is read aloud.
    #[test]
    fn no_text_is_too_strange() {
        let signs: Vec<char> = "aeiouTHESLkmGBx0123456789  \n\t.,:;!?-–—/\\%°₹$€@#&+='\"()[]<>*_`’…।॥ਅਆਇਈਕਖਗਜਤਵਸਹਂੰੱ਼੍ਾਿੀੁੇੈੋ੧੯ੴਸ਼ਜ਼ਲ਼ੲੳਁकखज्ञप्यंिाड़़०९éñüß漢字Жع\u{200D}\u{FEFF}😀🇮🇳\u{301}×√".chars().collect();
        let mut state = 7u64;
        let mut next = |n: usize| {
            state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (state >> 33) as usize % n
        };
        let mut texts: Vec<String> = (0..600).map(|_| (0..next(40)).map(|_| signs[next(signs.len())]).collect()).collect();
        texts.extend(["99999999999999999999999999", "0:00", "24:00 PM", "1::2", "-", "-5-5-5", "5/0/0", "00/00/0000", "₹", "₹.", "Rs. Rs.", "...5...", "::", "''ਚ''", "्", "़़़", "ੱੱੱ", "1.1.1.1.", "+", "+1", "5x5x5"].map(String::from));
        for t in texts {
            let said = spoken(&t);
            assert!(said.chars().all(|c| c == ' ' || ",।!?".contains(c) || known(c)), "{t:?} is {said:?}");
            assert!(!said.starts_with([' ', ',']) && !said.contains("  "), "{t:?} is {said:?}");
            let whole = |t: &str| sounds(t).iter().map(|s| format!("{}{}", s.text, if s.whitespace { " " } else { "" })).collect::<String>();
            assert_eq!(whole(&said), said);
            assert_eq!(whole(&t), t);
        }
    }
}
