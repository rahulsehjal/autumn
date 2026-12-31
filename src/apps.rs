//! Finds and opens installed apps, folders and links.
use crate::local::At;
use crate::names::Name;
use anyhow::{Result, bail};
use std::process::{Command, Stdio};
use std::sync::{Arc, LazyLock, Mutex};
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, w};

#[derive(Debug, Clone)]
pub struct App {
    pub name: String,
    id: String,
    /// Its name, and shorter forms of it.
    called: Vec<Called>,
}

/// What people call an app, in lower case. It is compared with every word that
/// is heard, so everything that takes time is done before.
#[derive(Debug, Clone)]
struct Called {
    name: String,
    norm: String,
    sound: Name,
    /// The same without the kind of program: "file" of "file explorer".
    bare: Name,
}

impl App {
    fn new(name: String, id: String) -> Self {
        let one = |c: String| Called { norm: norm(&c), sound: Name::new(&c), bare: Name::new(split(&c).0), name: c };
        Self { called: called(&name).into_iter().map(one).collect(), name, id }
    }
}

/// "Adobe Premiere Pro 2026" is "Premiere Pro" and "Premiere" for most people.
fn called(name: &str) -> Vec<String> {
    const FIRMS: &[&str] = &["microsoft ", "google ", "adobe ", "mozilla ", "apple ", "autodesk "];
    const ENDS: &[&str] = &[" browser", " media player", " player", " studio", " desktop", " launcher", " workplace", " pro", " for windows"];
    let mut all = vec![name.to_lowercase()];
    let mut add = |s: Option<&str>| {
        if let Some(s) = s.map(str::trim).filter(|s| s.len() > 1) && !all.iter().any(|a| a == s) {
            all.push(s.to_string());
        }
        all.last().cloned().unwrap_or_default()
    };
    let mut now = add(None);
    for firm in FIRMS {
        now = add(now.clone().strip_prefix(firm));
    }
    let bare = now.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.');
    now = add(bare.ends_with(' ').then_some(bare));
    for end in ENDS {
        now = add(now.clone().strip_suffix(end));
    }
    all
}

static KNOWN: LazyLock<Mutex<Arc<Vec<App>>>> = LazyLock::new(Default::default);

/// The programs as they were found last, for whoever only listens for their names.
pub fn known() -> Arc<Vec<App>> {
    KNOWN.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// The programs in the Start menu, including Microsoft Store apps.
pub fn installed() -> Result<Vec<App>> {
    let apps = in_start_menu()?;
    *KNOWN.lock().unwrap_or_else(|e| e.into_inner()) = Arc::new(apps.clone());
    Ok(apps)
}

fn in_start_menu() -> Result<Vec<App>> {
    unsafe {
        let folder: IShellItem = SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)?;
        let items: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
        let mut apps = Vec::new();
        loop {
            let mut one = [None];
            let mut got = 0;
            if items.Next(&mut one, Some(&mut got)).is_err() || got == 0 {
                break;
            }
            let Some(item) = one[0].take() else { break };
            let text = |kind| {
                item.GetDisplayName(kind).ok().map(|p| {
                    let s = p.to_string().unwrap_or_default();
                    CoTaskMemFree(Some(p.0 as *const _));
                    s
                })
            };
            if let (Some(name), Some(id)) = (text(SIGDN_NORMALDISPLAY), text(SIGDN_PARENTRELATIVEPARSING)) {
                if is_program(&id) {
                    apps.push(App::new(name, id));
                }
            }
        }
        Ok(apps)
    }
}

/// Programs also put links to their websites and manuals into the Start menu.
fn is_program(id: &str) -> bool {
    let id = id.to_lowercase();
    let ending = id.rsplit(['.', '\\']).next().unwrap_or_default();
    !id.starts_with("http") && !matches!(ending, "url" | "txt" | "htm" | "html" | "chm" | "pdf" | "rtf")
}

/// The part of a name that counts. The signs tell Notepad++ from Notepad.
pub fn norm(s: &str) -> String {
    let s = s.to_lowercase().replace(" plus", "+").replace('&', "and");
    let s = s.trim().trim_start_matches("the ").trim_end_matches(" app").trim_end_matches(".exe");
    s.chars().filter(|c| c.is_alphanumeric() || matches!(c, '+' | '#')).collect()
}

/// Other names for well-known apps, and what they sound like in fast speech.
/// Nobody would ask to open a pain, but a soft "t" is easily missed.
fn alias(n: &str) -> &str {
    match n {
        "calc" | "calculators" | "calculate" => "calculator",
        "chrome" | "crome" | "krome" | "googlecrome" => "googlechrome",
        "edge" => "microsoftedge",
        "paintthreed" => "paint3d",
        "vscode" | "code" | "visualcode" => "visualstudiocode",
        "explorer" | "files" | "windowsexplorer" => "fileexplorer",
        "mspaint" | "paints" | "painted" | "pain" | "pains" | "payne" | "pane" | "panes" | "pent" | "pint" | "mspain" | "mspane" => "paint",
        "notepads" | "notebad" | "notpad" | "notbad" | "nopad" | "notebed" | "notepet" | "notepat" => "notepad",
        "store" => "microsoftstore",
        "word" => "microsoftword",
        "excel" => "microsoftexcel",
        "powerpoint" => "microsoftpowerpoint",
        other => other,
    }
}

/// How the ID of a program of Windows begins. That is the same in every
/// language, and its name is not: the calculator is also called "Rechner".
fn own_id(name: &str) -> Option<&'static str> {
    Some(match name {
        "calculator" => "microsoft.windowscalculator_",
        "notepad" => "microsoft.windowsnotepad_",
        "paint" => "microsoft.paint_",
        "fileexplorer" => "microsoft.windows.explorer",
        "settings" => "windows.immersivecontrolpanel_",
        "clock" => "microsoft.windowsalarms_",
        "camera" => "microsoft.windowscamera_",
        "microsoftstore" => "microsoft.windowsstore_",
        "snippingtool" => "microsoft.screensketch_",
        "controlpanel" => "microsoft.windows.controlpanel",
        _ => return None,
    })
}

/// An app with exactly this name, or a well-known short form of it.
pub fn exact<'a>(apps: &'a [App], wanted: &str) -> Option<&'a App> {
    let n = norm(wanted);
    let named = |q: &str| apps.iter().find(|a| !q.is_empty() && a.called[0].norm == q);
    let short = n.trim_end_matches("browser"); // "Chrome browser"
    let own = || own_id(alias(&n)).and_then(|id| apps.iter().find(|a| a.id.to_lowercase().starts_with(id)));
    // "Teams" is Microsoft Teams, and "VLC" is not one of its extras.
    let called = |q: &str| apps.iter().filter(|a| !q.is_empty() && a.called.iter().any(|c| c.norm == q)).min_by_key(|a| a.name.len());
    named(&n).or_else(|| named(alias(&n))).or_else(|| named(alias(short))).or_else(own).or_else(|| called(&n)).or_else(|| called(short)).or_else(|| n.strip_prefix("microsoft").and_then(called))
}

/// Programs of one kind, which is often said with the name. Then there are only
/// a few to choose from, and "the bridge browser" can only be Brave.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind { Browser, Player, Editor, Explorer, Any }

const KINDS: &[(Kind, &[&str], &[&str])] = &[
    (
        Kind::Browser, &["web browser", "internet browser", "browser", "browsers", "bowser", "browse", "browzer", "brouser", "brother", "robert"],
        &["chrome", "edge", "firefox", "brave", "opera", "opera gx", "duckduckgo", "vivaldi", "arc", "chromium", "tor", "safari", "comet", "zen", "librewolf", "waterfox", "chatgpt atlas", "dia"],
    ),
    (Kind::Player, &["media player", "video player", "music player", "player", "players"], &["vlc", "media", "windows media", "windows media player legacy", "spotify", "itunes", "music",
    "movies & tv", "mpv", "potplayer", "winamp", "aimp", "kmplayer", "gom"]),
    (Kind::Editor, &["text editor", "code editor", "editor"], &["visual studio code", "notepad", "notepad++", "cursor", "sublime text", "windsurf", "zed", "vim", "gvim"]),
    (Kind::Explorer, &["explorer", "explore", "manager"], &["file explorer", "task manager", "device manager"]),
    (Kind::Any, &["application", "app", "program", "software"], &[]),
];

/// The name without the kind of program that was said with it.
fn split(name: &str) -> (&str, Option<Kind>) {
    let ends = KINDS.iter().flat_map(|(k, said, _)| said.iter().map(move |s| (*k, *s)));
    let found = ends.filter_map(|(k, s)| Some((name.strip_suffix(s).filter(|r| r.is_empty() || r.ends_with(' '))?.trim(), k))).min_by_key(|(r, _)| r.len());
    found.map_or((name, None), |(r, k)| (r, Some(k)))
}

pub fn kind(name: &str) -> Option<Kind> {
    split(name).1
}

fn is_kind(app: &App, kind: Kind) -> bool {
    let all = KINDS.iter().find(|k| k.0 == kind).map_or(&[][..], |k| k.2);
    kind == Kind::Any || app.called.iter().any(|c| all.contains(&c.name.as_str()))
}

pub fn is_browser(app: &App) -> bool {
    is_kind(app, Kind::Browser)
}

/// Things that nobody would call an app, though some sound like one.
const PLAIN: &[&str] = &[
    "", "web", "internet", "default", "my", "this", "that", "same", "current", "other", "another", "new", "second", "first", "last", "next", "media", "music", "video", "text", "code",
    "any", "some", "good", "better", "main", "favourite", "favorite", "private", "old", "right", "left",
    "file", "files", "photo", "note", "notes", "game", "image", "page", "print", "point", "world", "work", "team", "chat", "call", "phone", "map", "link", "menu", "door", "light", "lights",
    "window", "windows", "report", "project", "book", "box", "bag", "site", "picture", "message", "messages",
    "sheet", "chart", "folder", "table", "presentation", "document", "song", "movie", "movies", "list", "button", "tab", "tabs", "screen", "door", "gate", "eyes", "mind", "store", "shop",
    "news", "terms", "it up", "me", "us", "you", "them", "calendar", "mails", "email", "clock", "camera",
];

/// True for a word that needs an app of exactly that name.
pub fn is_plain(name: &str) -> bool {
    PLAIN.contains(&name)
}

/// The app that is meant by what was heard, and how certain that is, from 0
/// to 1. None if it may as well be something else.
pub fn heard<'a>(apps: &'a [App], name: &str) -> Option<(&'a App, f32)> {
    if let Some(a) = exact(apps, name) {
        return Some((a, 1.0));
    }
    let (bare, kind) = split(name);
    // "File explore" is no such thing.
    if PLAIN.contains(&bare) && !(kind == Some(Kind::Explorer) && bare.starts_with("file")) {
        return None;
    }
    let least = match kind {
        None => 0.86,
        Some(Kind::Any) => 0.75,
        Some(Kind::Explorer) => 0.4,
        Some(_) => 0.5,
    };
    // The kind itself says nothing: a weather browser is not Opera Browser.
    let bare = Name::new(bare);
    let how = |a: &App| a.called.iter().map(|c| bare.alike(if kind.is_some() { &c.bare } else { &c.sound })).fold(0.0, f32::max);
    let all = apps.iter().filter(|a| kind.is_none_or(|k| is_kind(a, k))).map(|a| (a, how(a)));
    all.filter(|(_, how)| *how >= least).max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.name.len().cmp(&a.0.name.len())))
}

/// A browser by its name alone, as in "search for cats in Chrome".
pub fn browser<'a>(apps: &'a [App], name: &str) -> Option<&'a App> {
    if kind(name) == Some(Kind::Browser) {
        return heard(apps, name).map(|h| h.0);
    }
    let sound = Name::new(name);
    let near = || apps.iter().filter(|a| is_browser(a)).find(|a| a.called.iter().any(|c| sound.alike(&c.sound) >= 0.9));
    exact(apps, name).filter(|a| is_browser(a)).or_else(near)
}

/// The file of a browser that is installed, whether it runs or not.
pub fn program(app: &App) -> Option<String> {
    const FILES: &[(&str, &str)] = &[("chrome", "chrome.exe"), ("edge", "msedge.exe"), ("brave", "brave.exe"), ("firefox", "firefox.exe"), ("opera", "opera.exe"), ("opera gx", "opera.exe"),
        ("vivaldi", "vivaldi.exe"), ("duckduckgo", "DuckDuckGo.exe"), ("arc", "Arc.exe"), ("chromium", "chromium.exe")];
    let file = FILES.iter().find(|(name, _)| app.called.iter().any(|c| c.name == *name))?.1;
    let key = format!("Software\\Microsoft\\Windows\\CurrentVersion\\App Paths\\{file}");
    let path = registry(HKEY_CURRENT_USER, &key, "").or_else(|| registry(HKEY_LOCAL_MACHINE, &key, ""))?;
    Some(path.trim_matches('"').to_string()).filter(|p| std::path::Path::new(p).is_file())
}

/// The browser that Windows opens pages with, or else the first one there is.
pub fn default_browser(apps: &[App]) -> Option<&App> {
    let id = registry(HKEY_CURRENT_USER, "Software\\Microsoft\\Windows\\Shell\\Associations\\UrlAssociations\\https\\UserChoice", "ProgId").unwrap_or_default().to_lowercase();
    let chosen = |a: &&App| a.called.iter().any(|c| c.name.len() > 2 && id.contains(&c.name.replace(' ', "")));
    let all = || apps.iter().filter(|a| is_browser(a));
    all().filter(chosen).min_by_key(|a| a.name.len()).or_else(|| all().next())
}

fn registry(root: HKEY, key: &str, name: &str) -> Option<String> {
    let mut text = [0u16; 1024];
    let mut size = size_of_val(&text) as u32;
    let read = unsafe { RegGetValueW(root, &HSTRING::from(key), &HSTRING::from(name), RRF_RT_REG_SZ, None, Some(text.as_mut_ptr().cast()), Some(&mut size)) };
    read.is_ok().then(|| String::from_utf16_lossy(&text[..(size as usize / 2).saturating_sub(1)])).filter(|t| !t.is_empty())
}

/// An exact name wins; otherwise a prefix that only one app has, apart from
/// extras such as "VLC media player skinned".
pub fn find<'a>(apps: &'a [App], wanted: &str) -> Option<&'a App> {
    exact(apps, wanted).or_else(|| {
        let n = norm(wanted);
        let hits: Vec<&App> = apps.iter().filter(|a| n.len() >= 3 && a.called[0].norm.starts_with(&n)).collect();
        let main = *hits.iter().min_by_key(|a| a.name.len())?;
        hits.iter().all(|a| a.called[0].norm.starts_with(&main.called[0].norm)).then_some(main)
    })
}

pub fn similar(apps: &[App], wanted: &str) -> Vec<String> {
    let q = wanted.to_lowercase();
    let q = q.split_whitespace().next().unwrap_or("").to_string();
    apps.iter()
        .filter(|a| !q.is_empty() && a.name.to_lowercase().contains(&q))
        .take(8)
        .map(|a| a.name.clone())
        .collect()
}

fn shell_open(target: &str) -> Result<()> {
    let code = unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(target), None, None, SW_SHOWNORMAL) };
    if code.0 as isize <= 32 {
        bail!("Windows could not open {target}");
    }
    Ok(())
}

pub fn launch(app: &App) -> Result<()> {
    shell_open(&format!("shell:AppsFolder\\{}", app.id))
}

/// Open a web page in this browser or, without one, in the default browser.
/// The caller must have passed `url` through `safety::judge`.
pub fn open_url(url: &str, browser: Option<&str>) -> Result<()> {
    let started = browser.is_some_and(|b| {
        Command::new(b).arg(url).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().is_ok()
    });
    if started { Ok(()) } else { shell_open(url) }
}

/// Open a new window of this browser, or pages in it. The caller must have
/// passed them through `safety::judge`.
pub fn open_in(program: &str, urls: &[String], at: At) -> Result<()> {
    let file = program.rsplit(['\\', '/']).next().unwrap_or_default().to_lowercase();
    let how = match (at, file.as_str()) {
        (At::Private, "msedge.exe") => Some("--inprivate"),
        (At::Private, "firefox.exe") => Some("-private-window"),
        (At::Private, "opera.exe") => Some("--private"),
        (At::Private, _) => Some("--incognito"),
        // Firefox wants a page with the other one.
        (At::Window, "firefox.exe") if urls.is_empty() => Some("-browser"),
        (At::Window, _) => Some("--new-window"),
        _ => None,
    };
    Command::new(program).args(how).args(urls).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;
    Ok(())
}

/// The site that a web address belongs to, such as "bbc.com". None for what is
/// no plain address of a page.
pub fn site(url: &str) -> Option<String> {
    let rest = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"))?;
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host = host.split(':').next().unwrap_or_default().trim_start_matches("www.").to_lowercase();
    // "https://bank.com@other.com" leads to the other one.
    let plain = host.contains('.') && host.chars().all(|c| c.is_alphanumeric() || "-.".contains(c));
    (plain && !url.contains(|c: char| c.is_control() || c.is_whitespace() || c == '"')).then_some(host)
}

/// The results for some words.
pub fn search_page(words: &str) -> String {
    format!("https://www.google.com/search?q={}", crate::local::encode(words))
}

/// Open a page that the user has clicked on.
pub fn open_page(url: &str) -> Result<()> {
    if site(url).is_none() {
        bail!("this is not the address of a page");
    }
    shell_open(url)
}

/// A new mail to the makers of Autumn, in the program that this person uses for it.
pub fn open_mail() -> Result<()> {
    shell_open("mailto:contact@autumnbot.site")
}

/// The caller must have passed `path` through `safety::judge`.
pub fn open_path(path: &str) -> Result<()> {
    if path != RECYCLE_BIN && path != THIS_PC && !std::path::Path::new(path).exists() {
        bail!("{path} does not exist");
    }
    shell_open(path)
}

pub const RECYCLE_BIN: &str = "shell:RecycleBinFolder";
pub const THIS_PC: &str = "shell:MyComputerFolder";

pub fn known_folder(name: &str) -> Option<String> {
    let id = match name {
        "recycle bin" | "recycling bin" | "trash" | "trash bin" | "trash can" => return Some(RECYCLE_BIN.into()),
        "my computer" | "this pc" | "computer" | "my pc" | "drives" => return Some(THIS_PC.into()),
        "screenshots" => &FOLDERID_Screenshots,
        "downloads" | "download" => &FOLDERID_Downloads,
        "documents" => &FOLDERID_Documents,
        "desktop" => &FOLDERID_Desktop,
        "pictures" => &FOLDERID_Pictures,
        "music" => &FOLDERID_Music,
        "videos" => &FOLDERID_Videos,
        "home" => &FOLDERID_Profile,
        _ => return None,
    };
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s
    }
}

/// Made-up apps for tests.
#[cfg(test)]
pub fn pretend(names: &[&str]) -> Vec<App> {
    names.iter().map(|n| App::new(n.to_string(), String::new())).collect()
}

/// Some of what is on the PC of somebody who tries everything.
#[cfg(test)]
pub const MANY: &[&str] = &[
    "Paint", "Paint 3D", "Google Chrome", "Brave", "Firefox", "Firefox Private Browsing", "Microsoft Edge", "Opera Browser", "DuckDuckGo", "Respondus LockDown Browser",
    "DB Browser (SQLite)", "Notepad", "Notepad++", "Spotify", "Settings", "Visual Studio Code", "VLC media player",
    "VLC media player skinned", "File Explorer", "Files", "Calculator", "Command Prompt", "Terminal", "Word", "Excel", "PowerPoint", "Microsoft Teams", "Discord", "ChatGPT", "Claude",
    "Outlook", "Outlook (classic)", "Mail", "Calendar", "Photos", "Sticky Notes", "Movies & TV", "Media Player",
    "Windows Media Player Legacy", "OBS Studio", "Adobe Premiere Pro 2026", "Uninstall Foo", "Task Manager", "Control Panel", "Snipping Tool", "Microsoft To Do", "Camera", "Clock",
    "Microsoft Store", "OneNote", "Copilot", "Perplexity", "Zoom Workplace", "Steam", "Blender 4.5",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_addresses_are_pages() {
        for (url, name) in [
            ("https://www.bbc.com/sport/1?x=2#a", "bbc.com"), ("http://example.org", "example.org"), ("https://EN.wikipedia.org:443/wiki/A_(b)", "en.wikipedia.org"), ("https://m\u{FC}nchen.de/", "m\u{FC}nchen.de"),
        ] {
            assert_eq!(site(url).as_deref(), Some(name));
        }
        for url in ["", "file:///C:/x.exe", "C:\\x.exe", "javascript:alert(1)", "https://bank.com@evil.com/", "https://", "https://a b.com", "ms-settings:x", "https://x.com/\" --y", "shell:startup", "https://localhost/x"] {
            assert_eq!(site(url), None, "{url}");
            assert!(open_page(url).is_err());
        }
        assert_eq!(search_page("a & b"), "https://www.google.com/search?q=a+%26+b");
    }

    #[test]
    fn links_and_manuals_are_not_programs() {
        for id in ["Microsoft.Paint_8wekyb3d8bbwe!App", "{6D809377-6AF0-444B-8957-A3773F02200E}\\VLC\\vlc.exe", "steam://rungameid/10", "Chrome"] {
            assert!(is_program(id), "{id}");
        }
        for id in ["https://nodejs.org/", "D:\\Kits\\Samples.url", "{6D809377-6AF0-444B-8957-A3773F02200E}\\WinRAR\\Rar.txt", "C:\\Doc\\index.html"] {
            assert!(!is_program(id), "{id}");
        }
    }

    #[test]
    fn matches_exact_alias_and_unique_prefix() {
        let a = pretend(&["Calculator", "Google Chrome", "Paint", "Paint 3D", "Spotify", "Word Pad", "Word Game"]);
        let f = |q| find(&a, q).map(|x| x.name.as_str());
        assert_eq!(f("calc"), Some("Calculator"));
        assert_eq!(f("the Chrome app"), Some("Google Chrome"));
        assert_eq!(f("paint"), Some("Paint"));
        assert_eq!(f("spot"), Some("Spotify"));
        assert_eq!(f("word"), None); // ambiguous
        assert_eq!(f("photoshop"), None);
        let vlc = pretend(&["VLC media player - reset preferences", "VLC media player", "VLC media player skinned"]);
        assert_eq!(find(&vlc, "vlc").map(|x| x.name.as_str()), Some("VLC media player"));
        assert_eq!(f(""), None);
        assert_eq!(exact(&a, "Chrome").map(|x| x.name.as_str()), Some("Google Chrome"));
        assert!(exact(&a, "spot").is_none() && exact(&a, "").is_none());
        assert_eq!(exact(&a, "Chrome browser").map(|x| x.name.as_str()), Some("Google Chrome"));
        assert!(exact(&a, "browser").is_none());
        // An app of that name comes first; otherwise the word is a misheard one.
        let b = pretend(&["Paint", "Pain Diary", "Pent"]);
        assert_eq!(["pane", "pain", "pent", "paint"].map(|n| exact(&b, n).unwrap().name.as_str()), ["Paint", "Paint", "Pent", "Paint"]);
        let a = pretend(&["Notepad++", "Notepad"]);
        let f = |q| exact(&a, q).map(|x| x.name.as_str());
        assert_eq!((f("notepad"), f("Notepad plus plus"), f("notepad++")), (Some("Notepad"), Some("Notepad++"), Some("Notepad++")));
        assert_eq!(find(&a[..1], "notepad").map(|x| x.name.as_str()), Some("Notepad++"));
    }

    #[test]
    fn misheard_names_are_understood() {
        let apps = pretend(MANY);
        let mut wrong = Vec::new();
        for (name, meant) in [
            ("bridge browser", "Brave"), ("breath browser", "Brave"), ("brev browser", "Brave"), ("rave browser", "Brave"), ("iron box browser", "Firefox"), ("fire box browser", "Firefox"),
            ("firebox", "Firefox"), ("fire box", "Firefox"), ("fire fox", "Firefox"), ("chrome browser", "Google Chrome"),
            ("crome", "Google Chrome"), ("edge browser", "Microsoft Edge"), ("age browser", "Microsoft Edge"), ("hedge browser", "Microsoft Edge"), ("opera", "Opera Browser"),
            ("opera robert", "Opera Browser"), ("duck duck go browser", "DuckDuckGo"), ("vlc player", "VLC media player"), ("vlc", "VLC media player"),
            ("we lc player", "VLC media player"), ("vlc media player", "VLC media player"), ("note pad", "Notepad"), ("notepad editor", "Notepad"), ("notepad plus plus", "Notepad++"),
            ("file explorer", "File Explorer"), ("fight explorer", "File Explorer"), ("five explorer", "File Explorer"), ("file explore", "File Explorer"),
            ("files explorer", "File Explorer"), ("H browser", "Microsoft Edge"), ("pile explorer", "File Explorer"), ("task manager", "Task Manager"),
            ("teams", "Microsoft Teams"), ("premiere pro", "Adobe Premiere Pro 2026"), ("premier", "Adobe Premiere Pro 2026"), ("obs", "OBS Studio"), ("zoom", "Zoom Workplace"),
            ("blender", "Blender 4.5"), ("to do", "Microsoft To Do"), ("spotty fi", "Spotify"), ("this cord", "Discord"), ("cloud app", "Claude"), ("clod", "Claude"), ("excell", "Excel"),
            ("power point", "PowerPoint"), ("calculater", "Calculator"),
            ("chat gpt", "ChatGPT"), ("one note", "OneNote"), ("visual studio code", "Visual Studio Code"), ("outlook", "Outlook"),
        ] {
            let found = heard(&apps, name).map(|(a, how)| (a.name.as_str(), how));
            if found.map(|f| f.0) != Some(meant) {
                wrong.push(format!("{name}: {found:?}"));
            }
        }
        for name in ["browser", "web browser", "my browser", "internet explorer", "world", "work", "the report", "spreadsheet", "video editor", "image viewer", "music player",
            "weather app", "print", "banking app", "pdf", "preview pane", "file", "lights", "garage door", "tetris", "first video", "email"] {
            if let Some((a, how)) = heard(&apps, name) {
                wrong.push(format!("{name}: {} {how}", a.name));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
        let one = |n| browser(&apps, n).map(|a| a.name.as_str());
        assert_eq!((one("chrome"), one("the brave browser"), one("toronto"), one("spotify"), one("paint")), (Some("Google Chrome"), Some("Brave"), None, None, None));
        // Only the browsers that people browse with.
        assert_eq!(apps.iter().filter(|a| is_browser(a)).map(|a| a.name.as_str()).collect::<Vec<_>>(), ["Google Chrome", "Brave", "Firefox", "Microsoft Edge", "Opera Browser", "DuckDuckGo"]);
        let _ = (default_browser(&apps), apps.iter().filter_map(program).count());
    }
}
