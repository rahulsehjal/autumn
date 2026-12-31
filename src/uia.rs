//! Reads a window's controls through Windows UI Automation.
use crate::ground;
use crate::win::{self, Window};
use anyhow::{Result, bail};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::System::Com::*;
use windows::Win32::System::Ole::{SafeArrayAccessData, SafeArrayDestroy, SafeArrayGetLBound, SafeArrayGetUBound, SafeArrayUnaccessData};
use windows::Win32::System::Variant::{VARIANT, VT_BSTR};
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN};
use windows::core::{BSTR, Interface};

const MAX_CONTROLS: usize = 180;
const MAX_TEXTS: usize = 70;
/// So much of a window is looked at to find these, and so much of a whole page.
const MAX_READ: usize = 1500;
const MAX_PAGE: usize = 6000;
/// The kind of a line of text that was read from a picture. Windows knows no
/// control there, but it can be clicked.
pub const SEEN: &str = "seen";

/// The one drawing program Autumn knows, and the names it gives its page and
/// the scrolling area around it.
pub const PAINT: &str = "mspaint";
const CANVAS: &str = "image";
const CANVAS_VIEW: &str = "scrollViewer";
/// A list in Paint's box for editing colours. One of its items says that the
/// next item is itself, so a search through the whole window would never end.
/// It would freeze Paint for good, with the user's picture in it.
const ENDLESS: &str = "CustomColorGrid";

#[derive(Clone)]
pub struct Element {
    /// The number in its ID, such as 12 in "e12". The same control has the same
    /// number in every list of its window.
    pub id: usize,
    pub kind: &'static str,
    pub name: String,
    /// The heading in it or around it, such as the title of a search result. Its
    /// name often says more, such as the address and how long a video is.
    pub title: String,
    /// Where a link leads.
    pub address: String,
    pub value: String,
    pub state: String,
    pub rect: RECT,
    pub enabled: bool,
    pub focused: bool,
    pub password: bool,
    heading: bool,
    /// What Windows tells the control apart by. Zero if it does not.
    mark: u64,
    raw: Option<IUIAutomationElement>,
}

impl Element {
    /// Something that Windows knows nothing about: a line that was read from a
    /// picture, or a part of a window that somebody has made up.
    pub fn drawn(kind: &'static str, name: &str, rect: RECT) -> Self {
        let none = String::new;
        Self { id: NOWHERE, kind, name: name.into(), title: none(), address: none(), value: none(), state: none(), rect, enabled: true, focused: false, password: false, heading: false, mark: 0, raw: None }
    }
    pub fn center(&self) -> (i32, i32) {
        ((self.rect.left + self.rect.right) / 2, (self.rect.top + self.rect.bottom) / 2)
    }
    /// Its name and kind, by which the safety rules know it. Words in a picture
    /// may be on a button, so they count as one.
    pub fn label(&self) -> (String, String) {
        (self.name.clone(), if self.kind == SEEN { "button" } else { self.kind }.to_string())
    }
    /// What the user would call it.
    pub fn called(&self) -> &str {
        if self.title.is_empty() { &self.name } else { &self.title }
    }
    /// True for the buttons at the end of a box in newer Windows apps. Such a
    /// box fades away first, and only then does the button have its effect.
    pub fn ends_box(&self) -> bool {
        let id = self.raw.as_ref().and_then(|r| unsafe { r.CachedAutomationId() }.ok()).map(|id| utf8(&id)).unwrap_or_default();
        matches!(id.as_str(), "PrimaryButton" | "SecondaryButton" | "CloseButton")
    }
    /// The same control, whatever has become of it.
    pub fn is(&self, other: &Self) -> bool {
        self.mark != 0 && self.mark == other.mark && self.kind == other.kind
    }
}

/// The number of what is in no list.
const NOWHERE: usize = usize::MAX;

/// Gives a control the same number in every list of its window. So a number from
/// an earlier list never means another control, and often still the right one.
#[derive(Default)]
struct Numbers {
    next: usize,
    last: Option<Instant>,
    /// What was in the last lists: the mark, the looks and the number of each.
    lists: VecDeque<Vec<(u64, u64, usize)>>,
}

impl Numbers {
    /// `all`: a mark for each control, or zero, and what it looks like.
    fn give(&mut self, all: &[(u64, u64)]) -> Vec<usize> {
        // After so long nobody has them in mind, and short ones are easier to read.
        if self.next > 300 && self.last.is_some_and(|t| t.elapsed() > Duration::from_secs(600)) {
            *self = Self::default();
        }
        self.last = Some(Instant::now());
        let (mut marks, mut looks) = (HashMap::new(), HashMap::new());
        for &(mark, look, n) in self.lists.iter().flatten() {
            marks.insert(mark, n);
            looks.insert(look, n);
        }
        marks.remove(&0);
        let mut used = HashSet::new();
        let mut out: Vec<Option<usize>> = all.iter().map(|(mark, _)| marks.get(mark).copied().filter(|n| used.insert(*n))).collect();
        for (n, (_, look)) in out.iter_mut().zip(all) {
            // It was made anew, as many pages do all the time.
            *n = n.or_else(|| looks.get(look).copied().filter(|n| used.insert(*n)));
        }
        let mut fresh = || {
            self.next += 1;
            self.next - 1
        };
        let out: Vec<usize> = out.into_iter().map(|n| n.unwrap_or_else(&mut fresh)).collect();
        self.lists.push_back(all.iter().zip(&out).map(|(&(mark, look), &n)| (mark, look, n)).collect());
        if self.lists.len() > 3 {
            self.lists.pop_front();
        }
        out
    }
}

fn digest(what: impl Hash) -> u64 {
    let mut h = DefaultHasher::new();
    what.hash(&mut h);
    h.finish()
}

/// What a control looks like. Things of the same name are told apart by their place.
fn looks(all: &[Element]) -> Vec<u64> {
    let letters = |e: &Element| e.name.chars().filter(|c| !c.is_ascii_digit()).collect::<String>();
    let plain: Vec<u64> = all.iter().map(|e| digest((e.kind, letters(e), &e.address))).collect();
    let mut count: HashMap<u64, usize> = HashMap::new();
    plain.iter().for_each(|p| *count.entry(*p).or_default() += 1);
    all.iter().zip(&plain).map(|(e, p)| if count[p] == 1 { *p } else { digest((p, e.rect.left, e.rect.top)) }).collect()
}

/// A blank page to draw on, such as the picture in Paint.
pub struct Canvas {
    raw: IUIAutomationElement,
    /// The scrolling area around it.
    view: Option<RECT>,
}

impl Canvas {
    /// Where the canvas is now, even if part of it is scrolled out of sight.
    pub fn whole(&self) -> Option<RECT> {
        unsafe { self.raw.CurrentBoundingRectangle() }.ok().filter(|r| r.right > r.left && r.bottom > r.top)
    }

    /// The scrolling area around the canvas, or the canvas itself.
    pub fn view(&self) -> Option<RECT> {
        self.view.or_else(|| self.whole())
    }

    /// The part that can be seen and drawn on.
    pub fn visible(&self) -> Option<RECT> {
        let (c, v) = (self.whole()?, self.view()?);
        // Beyond the edge of the screen, no pointer gets anywhere.
        let [x, y, w, h] = [SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN].map(|i| unsafe { GetSystemMetrics(i) });
        let r = RECT { left: c.left.max(v.left).max(x), top: c.top.max(v.top).max(y), right: c.right.min(v.right).min(x + w), bottom: c.bottom.min(v.bottom).min(y + h) };
        (r.right - r.left > 20 && r.bottom - r.top > 20).then_some(r)
    }
}

#[derive(Debug, PartialEq)]
pub enum Hit {
    /// The control or a part of it.
    Itself,
    /// Something it is a part of, or nobody knows. Many apps tell no more.
    Around,
    /// Something else, with its name and kind.
    Other(String, String),
}

#[derive(Default)]
pub struct Snapshot {
    /// The window this is about. Null if Claude was told nothing about it.
    pub window: HWND,
    pub elements: Vec<Element>,
    pub truncated: bool,
    pub canvas: Option<Canvas>,
    /// What is in its lists opens with a double click, as in the File Explorer.
    pub files: bool,
    /// The part of a whole page that is in sight now, if this is one.
    pub view: Option<RECT>,
}

/// The number in an ID such as "e12". Anything else is the name of a control,
/// even "12", which may be a day in a calendar.
pub fn id_number(on: &str) -> Option<usize> {
    on.strip_prefix('e').filter(|n| n.bytes().all(|b| b.is_ascii_digit())).and_then(|n| n.parse().ok())
}

impl Snapshot {
    /// A list with nothing but this in it, as "e0".
    pub fn only(window: HWND, e: &Element) -> Self {
        Self { window, elements: vec![Element { id: 0, ..e.clone() }], ..Default::default() }
    }

    pub fn get(&self, id: &str) -> Result<&Element> {
        id_number(id).and_then(|n| self.elements.iter().find(|e| e.id == n)).ok_or_else(|| anyhow::anyhow!("there is no control {id} in the latest list"))
    }

    /// The area of the largest page in it.
    pub fn page(&self) -> Option<RECT> {
        let size = |r: &RECT| i64::from(r.right - r.left) * i64::from(r.bottom - r.top);
        self.elements.iter().filter(|e| e.kind == "document").map(|e| e.rect).max_by_key(size)
    }

    pub fn contains(&self, text: &str) -> bool {
        let t = text.to_lowercase();
        self.elements.iter().any(|e| e.name.to_lowercase().contains(&t) || e.value.to_lowercase().contains(&t))
    }

    /// True if a browser does not tell what is on its page, because the page is
    /// still loading or nobody has asked before.
    pub fn no_page(&self) -> bool {
        let size = |e: &&Element| i64::from(e.rect.right - e.rect.left) * i64::from(e.rect.bottom - e.rect.top);
        let Some(page) = self.elements.iter().filter(|e| e.kind == "document").max_by_key(size) else { return !self.truncated };
        let on_page = |e: &&Element| {
            let ((x, y), r) = (e.center(), page.rect);
            e.kind != "document" && (r.left..r.right).contains(&x) && (r.top..r.bottom).contains(&y)
        };
        self.elements.iter().filter(on_page).take(5).count() < 5
    }

    /// True if a window tells nothing about what is in it, as games and some
    /// older programs do. Above `top`, they all have a title and perhaps a menu.
    pub fn is_silent(&self, top: i32) -> bool {
        self.elements.iter().filter(|e| e.center().1 > top && !(e.name.is_empty() && e.value.is_empty())).count() < 2
    }

    /// What tells whether a page has settled: its controls, without texts,
    /// values and digits, which a clock, a game or an advert changes for ever.
    pub fn bones(&self) -> String {
        let name = |e: &Element| e.name.chars().filter(|c| !c.is_ascii_digit()).collect::<String>();
        self.elements.iter().filter(|e| e.kind != "text").map(|e| format!("{} {}\n", e.kind, name(e))).collect()
    }

    /// All that can be read in it, down to the last digit.
    pub fn looks(&self) -> String {
        self.elements.iter().map(|e| format!("{} {} {} {}\n", e.kind, e.name, e.value, e.state)).collect()
    }

    /// The list for a model that should not read much: at most so many controls,
    /// first those that fit the request, and short names.
    pub fn render_for(&self, request: &str, most: usize) -> String {
        let (likely, rest) = ground::choose(request, self, most);
        let left = self.elements.len() - likely.len() - rest.len();
        let mut s = ground::numbered(self, 8, 60);
        for (what, part) in [("FITS THE REQUEST:\n", &likely), ("OTHERS:\n", &rest)] {
            if !part.is_empty() && !likely.is_empty() {
                s += what;
            }
            part.iter().for_each(|&i| s += &line(&self.elements[i], 60, 120));
        }
        if left > 0 || self.truncated {
            s += "(more controls exist; anything you can name can be clicked by its name)\n";
        }
        s
    }

    pub fn render(&self) -> String {
        let mut s = ground::numbered(self, 12, 80);
        for (i, e) in self.elements.iter().enumerate() {
            if !self.repeats(i) {
                s += &line(e, 100, 400);
            }
        }
        if self.truncated {
            s += "(more controls exist; scroll or take a screenshot)\n";
        }
        s
    }

    /// True for a link that says nothing more than another one to the same page:
    /// a picture without a name, or with how long the video is, or the name again.
    pub fn repeats(&self, i: usize) -> bool {
        let e = &self.elements[i];
        if e.address.is_empty() {
            return false;
        }
        let (to, says) = (ground::destination(&e.address), |e: &Element| e.name.contains(char::is_alphabetic));
        self.elements.iter().enumerate().any(|(j, o)| {
            let more = says(o) && (!says(e) && (e.name.is_empty() || e.name.contains(':')));
            let again = o.name == e.name && (!o.title.is_empty(), i) > (!e.title.is_empty(), j) && !e.name.is_empty();
            j != i && !o.address.is_empty() && (more || again) && ground::destination(&o.address) == to
        })
    }
}

/// A control as the model reads about it.
fn line(e: &Element, name: usize, value: usize) -> String {
    let mut s = format!("e{} {} {}", e.id, e.kind, quoted(&clip(&e.name, name)));
    if e.name.is_empty() && !e.address.is_empty() {
        s += &format!(" to {:?}", clip(e.address.split_once("://").map_or(&e.address, |a| a.1), 60));
    }
    if !e.value.is_empty() && e.value != e.name {
        s += &format!(" value={}", quoted(&clip(&e.value, value)));
    }
    if e.password {
        s += " password";
    }
    if !e.state.is_empty() {
        s += &format!(" {}", e.state);
    }
    if !e.enabled {
        s += " disabled";
    }
    if e.focused {
        s += " FOCUSED";
    }
    s.push('\n');
    s
}

fn holds(a: &RECT, b: &RECT) -> bool {
    a.left <= b.left && a.top <= b.top && a.right >= b.right && a.bottom >= b.bottom
}

/// Texts that only repeat a part of the control they are in are left out, and so
/// are headings around a link. The control takes the heading as its title.
fn tidy(all: Vec<Element>) -> Vec<Element> {
    const PARTS: &[&str] = &["link", "button", "splitbutton", "menuitem", "tab", "checkbox", "radio", "listitem", "treeitem"];
    let letters = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>();
    let mut out: Vec<Element> = Vec::with_capacity(all.len());
    for mut e in all {
        if e.kind == "text" {
            let around = out.iter_mut().rev().take(12).find(|o| PARTS.contains(&o.kind) && holds(&o.rect, &e.rect));
            if let Some(o) = around && letters(&o.name).contains(&letters(&e.name)) {
                if e.heading && o.title.is_empty() {
                    (o.title, o.heading) = (e.name, true);
                }
                continue;
            }
            if out.last().is_some_and(|p| p.name == e.name) {
                continue;
            }
        } else if e.kind == "link" && let Some(h) = out.last().filter(|h| h.kind == "text" && h.heading && within(&h.rect, e.center())) {
            let (there, here) = (letters(&h.name), letters(&e.name));
            if !here.is_empty() && (here.contains(&there) || there == here) {
                (e.title, e.heading) = (h.name.clone(), true);
                out.pop();
            }
        }
        out.push(e);
    }
    out
}

fn within(r: &RECT, (x, y): (i32, i32)) -> bool {
    r.left <= x && x < r.right && r.top <= y && y < r.bottom
}

fn utf8(b: &BSTR) -> String {
    String::from_utf16_lossy(b)
}

/// The text inside a VARIANT, if it holds text.
fn text_of(v: &VARIANT) -> Option<String> {
    unsafe {
        let inner = &v.Anonymous.Anonymous;
        (inner.vt == VT_BSTR).then(|| utf8(&inner.Anonymous.bstrVal))
    }
}

pub fn clip(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        s.chars().take(n).collect::<String>() + "..."
    }
}

/// A text between marks, as `{:?}` writes it. But that would turn every vowel of a
/// Hindi or Punjabi word into a number, and a model has to read this.
pub fn quoted(s: &str) -> String {
    let one = |c: char| match c {
        '\'' | '\u{900}'..='\u{DFF}' | '\u{200C}' | '\u{200D}' => c.to_string(),
        c => c.escape_debug().to_string(),
    };
    format!("\"{}\"", s.chars().map(one).collect::<String>())
}

fn kind_of(id: UIA_CONTROLTYPE_ID) -> Option<&'static str> {
    #[allow(non_upper_case_globals)]
    Some(match id {
        UIA_ButtonControlTypeId => "button",
        UIA_SplitButtonControlTypeId => "splitbutton",
        UIA_CheckBoxControlTypeId => "checkbox",
        UIA_RadioButtonControlTypeId => "radio",
        UIA_ComboBoxControlTypeId => "combobox",
        UIA_EditControlTypeId => "edit",
        UIA_DocumentControlTypeId => "document",
        UIA_HyperlinkControlTypeId => "link",
        UIA_ListItemControlTypeId => "listitem",
        UIA_DataItemControlTypeId => "row",
        UIA_TreeItemControlTypeId => "treeitem",
        UIA_MenuItemControlTypeId => "menuitem",
        UIA_TabItemControlTypeId => "tab",
        UIA_SliderControlTypeId => "slider",
        UIA_SpinnerControlTypeId => "spinner",
        UIA_TextControlTypeId => "text",
        _ => return None,
    })
}

pub struct Uia {
    auto: IUIAutomation,
    cache: IUIAutomationCacheRequest,
    /// Only what is needed to find something on a whole page. Each property takes
    /// its time there.
    slim: IUIAutomationCacheRequest,
    /// Only what tells the parts of a window apart.
    outline: IUIAutomationCacheRequest,
    any: IUIAutomationCondition,
    on_screen: IUIAutomationCondition,
    filter: IUIAutomationCondition,
    /// The same with what is out of sight.
    everything: IUIAutomationCondition,
    /// When each browser window was last asked about its page.
    asked: RefCell<HashMap<isize, Instant>>,
    numbers: RefCell<HashMap<isize, Numbers>>,
}

impl Uia {
    pub fn new() -> Result<Self> {
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
            let auto: IUIAutomation = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
            if let Ok(a2) = auto.cast::<IUIAutomation2>() {
                // Never hang on an app that has stopped responding.
                a2.SetConnectionTimeout(2000)?;
                a2.SetTransactionTimeout(4000)?;
            }
            let cache = auto.CreateCacheRequest()?;
            for p in [
                UIA_NamePropertyId,
                UIA_ControlTypePropertyId,
                UIA_BoundingRectanglePropertyId,
                UIA_IsEnabledPropertyId,
                UIA_HasKeyboardFocusPropertyId,
                UIA_IsPasswordPropertyId,
                UIA_ValueValuePropertyId,
                UIA_ToggleToggleStatePropertyId,
                UIA_ExpandCollapseExpandCollapseStatePropertyId,
                UIA_SelectionItemIsSelectedPropertyId,
                UIA_IsTogglePatternAvailablePropertyId,
                UIA_IsExpandCollapsePatternAvailablePropertyId,
                UIA_AutomationIdPropertyId,
            ] {
                cache.AddProperty(p)?;
            }
            let _ = cache.AddProperty(UIA_HeadingLevelPropertyId); // an older Windows does not know it
            let slim = auto.CreateCacheRequest()?;
            for p in [UIA_NamePropertyId, UIA_ControlTypePropertyId, UIA_BoundingRectanglePropertyId, UIA_IsEnabledPropertyId, UIA_IsPasswordPropertyId, UIA_ValueValuePropertyId] {
                slim.AddProperty(p)?;
            }
            let _ = slim.AddProperty(UIA_HeadingLevelPropertyId);
            let outline = auto.CreateCacheRequest()?;
            outline.AddProperty(UIA_AutomationIdPropertyId)?;
            outline.AddProperty(UIA_ClassNamePropertyId)?;
            let any = auto.CreateTrueCondition()?;
            let on_screen = auto.CreatePropertyCondition(UIA_IsOffscreenPropertyId, &VARIANT::from(false))?;
            let everything = auto.ControlViewCondition()?;
            let filter = auto.CreateAndCondition(&everything, &on_screen)?;
            Ok(Self { auto, cache, slim, outline, any, on_screen, filter, everything, asked: RefCell::default(), numbers: RefCell::default() })
        }
    }

    pub fn snapshot(&self, w: &Window) -> Result<Snapshot> {
        let mut snap = self.read(w)?;
        // Browsers and apps built like them describe their pages only after the
        // first question, and stop when nobody has asked for a while.
        if w.is_browser() {
            let now = Instant::now();
            let before = self.asked.borrow_mut().insert(w.hwnd.0 as isize, now);
            if snap.no_page() && before.is_none_or(|t| t.elapsed() > Duration::from_secs(20)) {
                let mut last = usize::MAX;
                while now.elapsed() < Duration::from_millis(1200) && (snap.no_page() || snap.elements.len() != last) {
                    last = snap.elements.len();
                    crate::cancel::sleep(60)?;
                    snap = self.read(w)?;
                }
            }
        }
        Ok(snap)
    }

    fn read(&self, w: &Window) -> Result<Snapshot> {
        let mut out = Snapshot { window: w.hwnd, files: w.process == "explorer" || w.class == "#32770", ..Default::default() };
        let (mut picture, mut view) = (None, None);
        let mut found = Vec::new();
        // Open menus first: they are what the next click is about.
        for h in win::popups_of(w).into_iter().chain([w.hwnd]) {
            let bounds = win::rect(h);
            let list = match self.search(w, h, &self.filter) {
                Ok(l) => l,
                Err(_) if h != w.hwnd => continue,
                Err(e) => bail!("could not read the window's controls: {e}"),
            };
            for el in list {
                crate::cancel::check()?;
                if w.process == PAINT {
                    match unsafe { el.CachedAutomationId() }.map(|b| utf8(&b)).unwrap_or_default().as_str() {
                        CANVAS => picture = Some(el.clone()),
                        CANVAS_VIEW => view = unsafe { el.CachedBoundingRectangle() }.ok(),
                        _ => {}
                    }
                }
                if found.len() < MAX_READ {
                    found.extend(convert(el, &bounds));
                } else {
                    out.truncated = true;
                }
            }
        }
        let (mut controls, mut texts) = (0, 0);
        for e in tidy(found) {
            let (count, most) = if e.kind == "text" { (&mut texts, MAX_TEXTS) } else { (&mut controls, MAX_CONTROLS) };
            *count += 1;
            if *count > most {
                out.truncated = true;
            } else {
                out.elements.push(e);
            }
        }
        self.number(w, &mut out.elements);
        out.canvas = picture.map(|raw| Canvas { raw, view });
        Ok(out)
    }

    /// Give every control its number.
    fn number(&self, w: &Window, all: &mut [Element]) {
        let marks: Vec<(u64, u64)> = all.iter().map(|e| e.mark).zip(looks(all)).collect();
        let numbers = self.numbers.borrow_mut().entry(w.hwnd.0 as isize).or_default().give(&marks);
        all.iter_mut().zip(numbers).for_each(|(e, n)| e.id = n);
    }

    /// Add lines that were read from a picture of the window to its controls.
    pub fn add_seen(&self, w: &Window, snap: &mut Snapshot, lines: Vec<Element>) {
        snap.elements.extend(lines);
        self.number(w, &mut snap.elements);
    }

    /// All that is on the page of a browser window, also what is out of sight
    /// now. It has no numbers.
    pub fn whole(&self, w: &Window) -> Result<Snapshot> {
        let read = || unsafe {
            let doc = self.auto.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_DocumentControlTypeId.0))?;
            let docs = self.auto.ElementFromHandle(w.hwnd)?.FindAllBuildCache(TreeScope_Descendants, &self.auto.CreateAndCondition(&doc, &self.on_screen)?, &self.slim)?;
            let area = |e: &IUIAutomationElement| e.CachedBoundingRectangle().map_or(0, |r| i64::from(r.right - r.left) * i64::from(r.bottom - r.top));
            let Some(page) = all(docs).into_iter().max_by_key(area) else { return Ok((Vec::new(), None)) };
            Ok::<_, windows::core::Error>((all(page.FindAllBuildCache(TreeScope_Subtree, &self.everything, &self.slim)?), page.CachedBoundingRectangle().ok()))
        };
        let (found, view) = steady(read).map_err(|e| anyhow::anyhow!("could not read the page: {e}"))?;
        crate::cancel::check()?;
        let anywhere = RECT { left: i32::MIN, top: i32::MIN, right: i32::MAX, bottom: i32::MAX };
        let truncated = found.len() > MAX_PAGE;
        let elements = tidy(found.into_iter().take(MAX_PAGE).filter_map(|el| convert(el, &anywhere)).collect());
        Ok(Snapshot { window: w.hwnd, elements, truncated, view, ..Default::default() })
    }

    /// Scroll until a control is in sight, wherever it is on the page or in the
    /// list. Returns it as it is then.
    pub fn bring(&self, e: &Element) -> Option<Element> {
        let raw = e.raw.as_ref()?;
        unsafe { raw.GetCurrentPatternAs::<IUIAutomationScrollItemPattern>(UIA_ScrollItemPatternId).and_then(|p| p.ScrollIntoView()) }.ok()?;
        // Many pages glide there.
        let (start, mut last) = (Instant::now(), None);
        while start.elapsed() < Duration::from_millis(1500) {
            crate::cancel::sleep(60).ok()?;
            let now = self.now(e);
            if let Some(n) = &now && last == Some(n.rect) {
                return now;
            }
            last = now.map(|n| n.rect);
        }
        None
    }

    /// Everything in a window that fits, in reading order.
    fn search(&self, w: &Window, h: HWND, what: &IUIAutomationCondition) -> Found {
        steady(|| self.search_once(w, h, what))
    }

    fn search_once(&self, w: &Window, h: HWND, what: &IUIAutomationCondition) -> Found {
        let root = unsafe { self.auto.ElementFromHandle(h) }?;
        if w.process != PAINT {
            return unsafe { root.FindAllBuildCache(TreeScope_Descendants, what, &self.cache) }.map(all);
        }
        let mut out = Vec::new();
        for piece in self.pieces(&root)? {
            out.extend(unless_closed(unsafe { piece.FindAllBuildCache(TreeScope_Subtree, what, &self.cache) }.map(all))?);
        }
        Ok(out)
    }

    /// A window of Paint in pieces, without the list that a search would never
    /// leave. The list is a direct part of its box, and boxes are taken apart
    /// here, so it cannot be reached even if the box opens during a search.
    fn pieces(&self, e: &IUIAutomationElement) -> Found {
        let mut out = Vec::new();
        for p in all(unsafe { e.FindAllBuildCache(TreeScope_Children, &self.any, &self.outline) }?) {
            let text = |t: windows::core::Result<BSTR>| t.map(|t| utf8(&t)).unwrap_or_default();
            if text(unsafe { p.CachedAutomationId() }) == ENDLESS {
                continue;
            }
            match text(unsafe { p.CachedClassName() }).as_str() {
                "Popup" | "InputSiteWindowClass" => out.extend(unless_closed(self.pieces(&p))?),
                c if c.starts_with("Microsoft.UI.Content.") => out.extend(unless_closed(self.pieces(&p))?),
                _ => out.push(p),
            }
        }
        Ok(out)
    }

    /// Matches a name exactly, but for upper and lower case, and for the kind
    /// of apostrophe, dots and degree sign that an app happens to use.
    fn called(&self, name: &str) -> windows::core::Result<IUIAutomationCondition> {
        let one = |n: &str| unsafe {
            self.auto.CreatePropertyConditionEx(UIA_NamePropertyId, &VARIANT::from(BSTR::from(n)), PropertyConditionFlags_IgnoreCase)
        };
        let simple = name.replace('\u{2019}', "'").replace('\u{2026}', "...").replace('\u{ba}', "\u{b0}");
        let printed = simple.replace('\'', "\u{2019}").replace("...", "\u{2026}").replace('\u{b0}', "\u{ba}");
        let mut any: IUIAutomationCondition = one(name)?.cast()?;
        for other in [simple, printed] {
            if other != name {
                any = unsafe { self.auto.CreateOrCondition(&any, &one(&other)?) }?.cast()?;
            }
        }
        Ok(any)
    }

    /// The control with this name that is somewhere on the page or in the list
    /// but out of sight, if there is only one.
    pub fn hidden(&self, w: &Window, name: &str) -> Option<Element> {
        let what = unsafe { self.auto.CreateAndCondition(&self.called(name).ok()?, &self.everything) }.ok()?;
        let anywhere = RECT { left: i32::MIN, top: i32::MIN, right: i32::MAX, bottom: i32::MAX };
        let mut found: Vec<Element> = self.search(w, w.hwnd, &what).ok()?.into_iter().filter_map(|el| convert(el, &anywhere)).filter(|e| e.kind != "text" && e.enabled).collect();
        one_thing(&found).map(|i| found.swap_remove(i))
    }

    /// Visible controls with this name.
    pub fn named(&self, w: &Window, name: &str) -> Result<Vec<Element>> {
        let mut out: Vec<Element> = Vec::new();
        for h in win::popups_of(w).into_iter().chain([w.hwnd]) {
            let bounds = win::rect(h);
            let found = unsafe { self.called(name).and_then(|named| self.auto.CreateAndCondition(&named, &self.on_screen)) };
            let list = match found.and_then(|both| self.search(w, h, &both)) {
                Ok(l) => l,
                Err(_) if h != w.hwnd => continue,
                Err(e) => bail!("could not read the window's controls: {e}"),
            };
            for el in list {
                let Some(e) = convert(el, &bounds) else { continue };
                // A list item and the button inside it are one thing to the user.
                if !out.iter().any(|o| o.center() == e.center()) {
                    out.push(e);
                }
            }
        }
        Ok(out)
    }

    /// The page to draw on, if this window has one. Quicker than a snapshot.
    pub fn canvas(&self, w: &Window) -> Option<Canvas> {
        if w.process != PAINT {
            return None;
        }
        let with = |id: &str| unsafe { self.auto.CreatePropertyCondition(UIA_AutomationIdPropertyId, &VARIANT::from(BSTR::from(id))) };
        let either = unsafe { self.auto.CreateOrCondition(&with(CANVAS).ok()?, &with(CANVAS_VIEW).ok()?) }.ok()?;
        let found = self.search(w, w.hwnd, &either).ok()?;
        let part = |id: &str| found.iter().find(|e| unsafe { e.CachedAutomationId() }.is_ok_and(|b| utf8(&b) == id));
        let view = part(CANVAS_VIEW).and_then(|v| unsafe { v.CachedBoundingRectangle() }.ok());
        Some(Canvas { raw: part(CANVAS)?.clone(), view })
    }

    /// True if a click here would land on the page itself, and not on a menu
    /// or a question that covers it.
    pub fn on_canvas(&self, (x, y): (i32, i32)) -> bool {
        unsafe { self.auto.ElementFromPoint(POINT { x, y }).and_then(|e| e.CurrentAutomationId()) }.is_ok_and(|id| utf8(&id) == CANVAS)
    }

    /// A control from an earlier list as it is now. None if it has gone.
    pub fn now(&self, e: &Element) -> Option<Element> {
        let raw = e.raw.as_ref()?;
        let look = || match unsafe { raw.BuildUpdatedCache(&self.cache) } {
            Err(e) if e.code().0 as u32 == UIA_E_ELEMENTNOTAVAILABLE => Ok(None), // it does not come back
            other => other.map(Some),
        };
        let el = steady(look).ok()??;
        let hidden = unsafe { el.CurrentIsOffscreen() }.is_ok_and(|b| b.as_bool());
        let anywhere = RECT { left: i32::MIN, top: i32::MIN, right: i32::MAX, bottom: i32::MAX };
        convert(el, &anywhere).filter(|_| !hidden)
    }

    fn live(&self, el: IUIAutomationElement) -> Option<(String, String, bool)> {
        unsafe {
            let kind = kind_of(el.CurrentControlType().ok()?).unwrap_or("control");
            let name = el.CurrentName().map(|n| utf8(&n)).unwrap_or_default();
            let password = el.CurrentIsPassword().map(|b| b.as_bool()).unwrap_or(false);
            Some((name, kind.to_string(), password))
        }
    }

    /// Name, kind and password flag of the control with keyboard focus.
    pub fn focused(&self) -> Option<(String, String, bool)> {
        self.live(unsafe { self.auto.GetFocusedElement() }.ok()?)
    }

    /// The text of the largest page or document in a window, and whether there is
    /// more than that.
    pub fn page_text(&self, w: &Window, most: i32) -> Result<(bool, String)> {
        unsafe {
            let doc = self.auto.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_DocumentControlTypeId.0))?;
            let all = self.auto.ElementFromHandle(w.hwnd)?.FindAll(TreeScope_Descendants, &self.auto.CreateAndCondition(&doc, &self.on_screen)?)?;
            let size = |e: &IUIAutomationElement| e.CurrentBoundingRectangle().map_or(0, |r| i64::from(r.right - r.left) * i64::from(r.bottom - r.top));
            let Some(page) = (0..all.Length()?).filter_map(|i| all.GetElement(i).ok()).max_by_key(size) else { bail!("this window shows no page or document") };
            let text = page.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId)?.DocumentRange()?.GetText(most)?;
            let text = utf8(&text);
            // It may be a file with somebody's keys in it.
            Ok((text.encode_utf16().count() + 100 > most as usize, crate::keys::scrub(&text.replace('\u{FFFC}', ""), "")))
        }
    }

    /// The text in the field or document that has the keyboard, up to `most`
    /// characters. None for password boxes and everything that holds no text.
    pub fn text_here(&self, most: i32) -> Option<String> {
        self.text_in(most, &["edit", "document"])
    }

    /// The same for some kinds of controls.
    pub fn text_in(&self, most: i32, kinds: &[&str]) -> Option<String> {
        unsafe {
            let e = self.auto.GetFocusedElement().ok()?;
            let kind = kind_of(e.CurrentControlType().ok()?)?;
            if !kinds.contains(&kind) || e.CurrentIsPassword().map_or(true, |b| b.as_bool()) {
                return None;
            }
            let all = e.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId).and_then(|p| p.DocumentRange()?.GetText(most));
            let all = all.or_else(|_| e.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)?.CurrentValue());
            // Browsers put this sign into empty fields.
            all.ok().map(|t| utf8(&t).replace('\u{FFFC}', ""))
        }
    }

    /// True if typing now cannot harm a text that is already there: the
    /// keyboard is in an empty document, a short field, or on something that
    /// holds no text at all.
    pub fn safe_to_type(&self) -> bool {
        let Ok(e) = (unsafe { self.auto.GetFocusedElement() }) else { return false };
        let text = || self.text_here(200);
        match unsafe { e.CurrentControlType() }.ok().and_then(kind_of) {
            None => false, // an app that does not tell what it is showing
            Some("document") => text().is_some_and(|t| t.trim().is_empty()),
            Some("edit") => text().is_some_and(|t| t.chars().count() < 100 && !t.trim().contains(['\n', '\r'])),
            Some(_) => true,
        }
    }

    /// The control at this spot. Browsers only guess when they are asked for the
    /// first time, and know the answer a moment later.
    fn element_at(&self, (x, y): (i32, i32)) -> Option<IUIAutomationElement> {
        let look = || unsafe { self.auto.ElementFromPoint(POINT { x, y }) }.ok();
        let first = look()?;
        let maker = unsafe { first.CurrentFrameworkId() }.map(|f| utf8(&f)).unwrap_or_default();
        if !matches!(maker.as_str(), "Chrome" | "Gecko") {
            return Some(first);
        }
        std::thread::sleep(Duration::from_millis(25));
        look()
    }

    /// The web page that holds a control, or else the keyboard: its title and
    /// address, and those of the frames in between. The title of the window can
    /// still be that of the page before.
    pub fn page_of(&self, e: Option<&Element>) -> String {
        const LEVELS: usize = 100;
        let part = |n: IUIAutomationElement| unsafe {
            if n.CachedControlType().ok()? != UIA_DocumentControlTypeId {
                return None;
            }
            let title = n.CachedName().map(|t| utf8(&t)).unwrap_or_default();
            let address = n.GetCachedPropertyValue(UIA_ValueValuePropertyId).ok().and_then(|v| text_of(&v)).unwrap_or_default();
            let site = address.split_once("://").and_then(|(_, rest)| rest.split('/').next()).unwrap_or_default();
            Some(if site.is_empty() { title } else { format!("{title} ({site})") })
        };
        let look = || unsafe {
            let start = e.and_then(|e| e.raw.clone()).map_or_else(|| self.auto.GetFocusedElement(), Ok)?.BuildUpdatedCache(&self.cache)?;
            let walker = self.auto.ControlViewWalker()?;
            let parents = std::iter::successors(Some(start), |n| walker.GetParentElementBuildCache(n, &self.cache).ok());
            windows::core::Result::Ok(parents.take(LEVELS).filter_map(part).collect::<Vec<_>>())
        };
        let mut pages = look().unwrap_or_default();
        pages.reverse();
        pages.join(", ")
    }

    /// What a click at this spot would hit, seen from the control `e`.
    pub fn hit(&self, e: &Element, spot: (i32, i32)) -> Hit {
        const LEVELS: usize = 30;
        let look = || unsafe {
            let raw = e.raw.as_ref()?;
            let hit = self.element_at(spot)?;
            let walker = self.auto.RawViewWalker().ok()?;
            let is_within = |inner: &IUIAutomationElement, outer: &IUIAutomationElement| {
                let parents = std::iter::successors(Some(inner.clone()), |n| walker.GetParentElement(n).ok());
                parents.take(LEVELS).any(|n| self.auto.CompareElements(&n, outer).is_ok_and(|b| b.as_bool()))
            };
            if is_within(&hit, raw) {
                return Some(Hit::Itself);
            }
            if is_within(raw, &hit) {
                return Some(Hit::Around);
            }
            self.live(hit).map(|(name, kind, _)| Hit::Other(name, kind))
        };
        look().unwrap_or(Hit::Around)
    }

    pub fn at_point(&self, x: i32, y: i32) -> Option<(String, String, bool)> {
        self.live(self.element_at((x, y))?)
    }

    /// Give the keyboard to a control. False if it takes a click instead.
    pub fn focus(&self, e: &Element) -> bool {
        let Some(raw) = &e.raw else { return false };
        // Browsers pass this on to the page and hear from it a moment later.
        let web = unsafe { raw.CurrentFrameworkId() }.is_ok_and(|f| matches!(utf8(&f).as_str(), "Chrome" | "Gecko"));
        let has_it = |turn: u32| {
            if turn > 0 {
                std::thread::sleep(Duration::from_millis(15));
            }
            unsafe { raw.CurrentHasKeyboardFocus() }.is_ok_and(|b| b.as_bool())
        };
        unsafe { raw.SetFocus() }.is_ok() && (0..if web { 12 } else { 1 }).any(has_it)
    }

    /// Set a field's whole value directly; true only if the app kept it.
    pub fn set_value(&self, e: &Element, text: &str) -> bool {
        unsafe {
            let Some(Ok(p)) = e.raw.as_ref().map(|r| r.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)) else {
                return false;
            };
            p.SetValue(&BSTR::from(text)).is_ok()
                && p.CurrentValue().map(|v| utf8(&v) == text).unwrap_or(false)
        }
    }
}

type Found = windows::core::Result<Vec<IUIAutomationElement>>;

/// While a window or a page is just changing, Windows may say for a moment that
/// something is not there, or that nobody answers. So this tries up to three times.
fn steady<T>(mut ask: impl FnMut() -> windows::core::Result<T>) -> windows::core::Result<T> {
    for wait in [40, 120] {
        match ask() {
            Err(e) if passes(e.code().0 as u32) => std::thread::sleep(Duration::from_millis(wait)),
            other => return other,
        }
    }
    ask()
}

fn passes(code: u32) -> bool {
    const NOBODY: u32 = 0x800706BA;
    const FAILED: u32 = 0x800706BE;
    const LEFT: u32 = 0x80010108;
    const REJECTED: u32 = 0x80010001;
    const LATER: u32 = 0x8001010A;
    matches!(code, UIA_E_ELEMENTNOTAVAILABLE | NOBODY | FAILED | LEFT | REJECTED | LATER)
}

/// A menu or a hint may close while it is being read. Then nothing is in it.
fn unless_closed(found: Found) -> Found {
    match found {
        Err(e) if e.code().0 as u32 == UIA_E_ELEMENTNOTAVAILABLE => Ok(Vec::new()),
        other => other,
    }
}

fn all(l: IUIAutomationElementArray) -> Vec<IUIAutomationElement> {
    unsafe { (0..l.Length().unwrap_or(0)).filter_map(|i| l.GetElement(i).ok()).collect() }
}

/// Controls with the same name are still one thing for the user if they lie
/// within each other, or if they are links to the same page.
pub fn one_thing(all: &[Element]) -> Option<usize> {
    same_thing(&all.iter().map(|e| (e.rect, e.address.clone())).collect::<Vec<_>>())
}

/// The control `old` in a new list, if it was made anew. That must be certain,
/// so there may be only one of its name and kind: where there are more, such as
/// a "Delete" in every line, another one may have taken its place.
pub fn again(old: &Element, all: &[Element]) -> Option<usize> {
    if old.name.trim().is_empty() {
        return None;
    }
    let mut same = (0..all.len()).filter(|&i| all[i].kind == old.kind && all[i].name == old.name && all[i].password == old.password);
    let first = same.next()?;
    let rest: Vec<usize> = same.collect();
    let one = |i: &usize| !old.address.is_empty() && all[*i].address == old.address && all[first].address == old.address;
    rest.iter().all(one).then_some(first)
}

fn same_thing(all: &[(RECT, String)]) -> Option<usize> {
    let first = all.first()?;
    if !first.1.is_empty() && all.iter().all(|o| o.1 == first.1) {
        return Some(0);
    }
    all.iter().position(|inner| all.iter().all(|o| holds(&o.0, &inner.0)))
}

fn convert(el: IUIAutomationElement, bounds: &RECT) -> Option<Element> {
    unsafe {
        let kind = kind_of(el.CachedControlType().ok()?)?;
        let rect = el.CachedBoundingRectangle().ok()?;
        let (cx, cy) = ((rect.left + rect.right) / 2, (rect.top + rect.bottom) / 2);
        if rect.right <= rect.left
            || rect.bottom <= rect.top
            || cx < bounds.left
            || cx > bounds.right
            || cy < bounds.top
            || cy > bounds.bottom
        {
            return None;
        }
        let name = el.CachedName().map(|n| utf8(&n)).unwrap_or_default();
        let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
        if kind == "text" && name.is_empty() {
            return None;
        }
        let password = el.CachedIsPassword().map(|b| b.as_bool()).unwrap_or(false);
        let flag = |p| el.GetCachedPropertyValue(p).ok().and_then(|v| bool::try_from(&v).ok()).unwrap_or(false);
        let num = |p| el.GetCachedPropertyValue(p).ok().and_then(|v| i32::try_from(&v).ok());
        // A password box's contents never leave this function.
        let text = || el.GetCachedPropertyValue(UIA_ValueValuePropertyId).ok().and_then(|v| text_of(&v)).unwrap_or_default();
        let value = if password || !matches!(kind, "edit" | "document" | "combobox" | "spinner" | "slider") { String::new() } else { text() };
        let address = if kind == "link" { text() } else { String::new() };
        let heading = num(UIA_HeadingLevelPropertyId).is_some_and(|l| l > HeadingLevel_None.0);
        let mut state = Vec::new();
        if flag(UIA_IsTogglePatternAvailablePropertyId) {
            state.push(match num(UIA_ToggleToggleStatePropertyId) {
                Some(1) => "on",
                Some(0) => "off",
                _ => "mixed",
            });
        }
        if flag(UIA_IsExpandCollapsePatternAvailablePropertyId) {
            match num(UIA_ExpandCollapseExpandCollapseStatePropertyId) {
                Some(0) => state.push("collapsed"),
                Some(1) => state.push("expanded"),
                _ => {}
            }
        }
        if flag(UIA_SelectionItemIsSelectedPropertyId) {
            state.push("selected");
        }
        Some(Element {
            id: NOWHERE,
            kind,
            title: if heading { name.clone() } else { String::new() },
            heading,
            mark: mark(&el, kind, &name),
            name,
            address,
            value,
            state: state.join(" "),
            rect,
            enabled: el.CachedIsEnabled().map(|b| b.as_bool()).unwrap_or(true),
            focused: el.CachedHasKeyboardFocus().map(|b| b.as_bool()).unwrap_or(false),
            password,
            raw: Some(el),
        })
    }
}

/// Windows gives every control a list of numbers of its own. Long lists use the
/// same few controls again and again while they are scrolled, each time for
/// something else, so there the name counts as well.
fn mark(el: &IUIAutomationElement, kind: &str, name: &str) -> u64 {
    let numbers = unsafe {
        let Ok(list) = el.GetRuntimeId() else { return 0 };
        let mut data = std::ptr::null_mut();
        let n = SafeArrayGetUBound(list, 1).unwrap_or(-1) - SafeArrayGetLBound(list, 1).unwrap_or(0) + 1;
        let numbers = if n > 0 && SafeArrayAccessData(list, &mut data).is_ok() {
            let numbers = std::slice::from_raw_parts(data as *const i32, n as usize).to_vec();
            let _ = SafeArrayUnaccessData(list);
            numbers
        } else {
            Vec::new()
        };
        let _ = SafeArrayDestroy(list);
        numbers
    };
    let used_again = matches!(kind, "listitem" | "row" | "treeitem" | "link" | "text");
    if numbers.is_empty() { 0 } else { digest((numbers, kind, if used_again { name } else { "" })).max(1) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_controls_can_be_one_thing() {
        let at = |left, top, right, bottom, page: &str| (RECT { left, top, right, bottom }, page.to_string());
        // The heading and the picture of a search result lead to the same page.
        assert_eq!(same_thing(&[at(0, 0, 300, 20, "https://a"), at(400, 0, 500, 90, "https://a")]), Some(0));
        assert_eq!(same_thing(&[at(0, 0, 300, 20, "https://a"), at(400, 0, 500, 90, "https://b")]), None);
        // A row with a button in it.
        assert_eq!(same_thing(&[at(0, 0, 300, 40, ""), at(10, 5, 90, 35, "")]), Some(1));
        // Two tabs of the same page.
        assert_eq!(same_thing(&[at(0, 0, 100, 40, ""), at(100, 0, 200, 40, "")]), None);
        assert_eq!(same_thing(&[]), None);
    }

    fn at(kind: &'static str, name: &str, (left, top, w, h): (i32, i32, i32, i32)) -> Element {
        Element::drawn(kind, name, RECT { left, top, right: left + w, bottom: top + h })
    }

    #[test]
    fn a_name_can_be_read_in_every_language() {
        for s in ["Save", "It's \"new\"", "a\nb\\c", "caf\u{E9} \u{200B}\u{202E}", "x\u{301}", ""] {
            assert_eq!(quoted(s), format!("{s:?}"));
        }
        assert_eq!(quoted("मुझे \"हिंदी\" ਵਿੱਚ"), "\"मुझे \\\"हिंदी\\\" ਵਿੱਚ\"");
        assert!(line(&at("link", "मुझे सुनो", (0, 0, 9, 9)), 80, 80).contains("link \"मुझे सुनो\""));
    }

    #[test]
    fn the_same_control_keeps_its_number() {
        let mut n = Numbers::default();
        assert_eq!(n.give(&[(11, 1), (12, 2), (0, 3)]), [0, 1, 2]);
        // One was made anew, one has another name, one has no mark, and one is new.
        assert_eq!(n.give(&[(12, 9), (0, 3), (21, 1), (22, 4)]), [1, 2, 0, 3]);
        // What was gone for a while comes back with its number, and two never share one.
        assert_eq!(n.give(&[(22, 4)]), [3]);
        assert_eq!(n.give(&[(11, 1), (22, 4), (22, 4), (0, 0)])[1..], [3, 4, 5]);
        for i in 0..5 {
            n.give(&[(100 + i, 100 + i)]);
        }
        assert_eq!(n.give(&[(12, 2)]), [11], "too long ago");
        // After a long pause they begin again.
        (n.next, n.last) = (301, Instant::now().checked_sub(Duration::from_secs(700)));
        assert_eq!(n.give(&[(12, 2)]), if n.last.is_some() && n.next < 300 { [0] } else { [301] });
    }

    #[test]
    fn equal_names_are_told_apart_by_their_place() {
        let one = [at("button", "Save", (0, 0, 9, 9)), at("button", "Delete", (0, 50, 9, 9)), at("button", "Delete", (0, 90, 9, 9)), at("link", "Inbox (3)", (0, 130, 9, 9))];
        let mut other = one.clone();
        (other[0].rect.left, other[1].rect.top, other[3].name) = (70, 60, "Inbox (4)".into());
        let (a, b) = (looks(&one), looks(&other));
        assert!(a[0] == b[0] && a[1] != b[1] && a[2] == b[2] && a[3] == b[3] && a[1] != a[2], "{a:?} {b:?}");
    }

    #[test]
    fn a_control_that_was_made_anew_is_found_only_if_it_is_certain() {
        let all = [at("button", "Save", (0, 0, 9, 9)), at("button", "Delete", (0, 50, 9, 9)), at("button", "Delete", (0, 90, 9, 9)), at("button", "", (0, 130, 9, 9))];
        assert_eq!(again(&at("button", "Save", (300, 400, 9, 9)), &all), Some(0));
        for (kind, name) in [("button", "Delete"), ("link", "Save"), ("button", ""), ("button", "Save as")] {
            assert_eq!(again(&at(kind, name, (0, 50, 9, 9)), &all), None, "{name}");
        }
        let link = |page: &str| Element { address: page.into(), ..at("link", "More", (0, 0, 9, 9)) };
        assert_eq!(again(&link("https://a"), &[link("https://a"), link("https://a")]), Some(0));
        assert_eq!(again(&link("https://a"), &[link("https://a"), link("https://b")]), None);
    }

    #[test]
    fn headings_become_titles_and_repeated_texts_go() {
        let heading = |name: &str, place| Element { heading: true, title: name.into(), ..at("text", name, place) };
        let all = vec![
            // A heading around a link, as on YouTube, and one in a link, as on Google.
            heading("A Second Moon", (0, 0, 300, 20)), at("link", "A Second Moon 12 minutes", (0, 0, 280, 20)),
            at("link", "Cheap Flights site.com", (0, 40, 300, 50)), heading("Cheap Flights", (0, 60, 200, 20)),
            at("button", "Save", (0, 100, 60, 20)), at("text", "Save", (10, 102, 40, 16)),
            at("text", "Clock", (0, 130, 60, 20)), at("text", "Clock", (0, 130, 60, 20)), at("link", "Read more", (0, 160, 60, 20)), heading("News", (0, 200, 60, 20)),
        ];
        let tidy: Vec<(String, String)> = tidy(all).into_iter().map(|e| (e.name, e.title)).collect();
        let want = [("A Second Moon 12 minutes", "A Second Moon"), ("Cheap Flights site.com", "Cheap Flights"), ("Save", ""), ("Clock", ""), ("Read more", ""), ("News", "News")];
        assert_eq!(tidy.iter().map(|t| (t.0.as_str(), t.1.as_str())).collect::<Vec<_>>(), want);
    }

    #[test]
    fn passing_errors_are_tried_again() {
        let error = |code: u32| windows::core::Error::from(windows::core::HRESULT(code as i32));
        let ask = |code: u32, times: usize| {
            let mut n = 0;
            let r = steady(|| {
                n += 1;
                if n <= times { Err(error(code)) } else { Ok(n) }
            });
            (r.ok(), n)
        };
        assert_eq!(ask(UIA_E_ELEMENTNOTAVAILABLE, 2), (Some(3), 3));
        assert_eq!(ask(UIA_E_ELEMENTNOTAVAILABLE, 3), (None, 3));
        assert_eq!(ask(0x80070005, 1), (None, 1)); // no access, which will not change
    }

    #[test]
    fn a_window_may_say_nothing() {
        let mut s = Snapshot { elements: vec![at("button", "Minimize", (700, 0, 40, 30)), at("button", "Close", (740, 0, 40, 30)), at("menuitem", "File", (0, 32, 40, 20))], ..Default::default() };
        assert!(s.is_silent(72) && !s.is_silent(10) && Snapshot::default().is_silent(72));
        s.elements.extend([at("text", "Delete this file?", (50, 200, 200, 20)), at("button", "OK", (50, 300, 80, 30))]);
        assert!(!s.is_silent(72));
    }

    #[test]
    fn a_short_list_keeps_its_numbers() {
        let mut s = Snapshot::default();
        for i in 0..30 {
            s.elements.push(Element { id: 100 + i, ..at("button", &format!("Tool {i} {}", "x".repeat(80)), (0, 40 * i as i32, 60, 30)) });
        }
        s.elements.push(Element { id: 7, ..at("edit", "Search", (0, 1300, 200, 30)) });
        let short = s.render_for("search for shoes", 10);
        assert!(short.starts_with("FITS THE REQUEST:\ne7 edit \"Search\"\nOTHERS:\ne100 button \"Tool 0 xxx"), "{short}");
        assert!(short.contains("(more controls exist") && short.lines().filter(|l| l.starts_with('e')).count() == 10 && short.lines().all(|l| l.len() < 90), "{short}");
        assert!(s.get("e7").is_ok_and(|e| e.name == "Search") && s.get("e0").is_err());
        assert_eq!(s.render().lines().count(), 31);
    }

    #[test]
    fn links_that_say_nothing_new_are_left_out() {
        let link = |name: &str, page: &str, title: &str| Element { address: format!("https://a.com/{page}"), title: title.into(), ..at("link", name, (0, 0, 9, 9)) };
        let s = Snapshot { elements: vec![link("", "watch?v=1&pp=x", ""), link("A Song", "watch?v=1", "A Song"), link("3:07", "watch?v=1", ""), link("A Song", "watch?v=1", ""), link("$9", "watch?v=1", ""), link("", "watch?v=2", ""), link("A Song", "watch?v=3", ""), at("button", "A Song", (0, 0, 9, 9))], ..Default::default() };
        assert_eq!((0..8).filter(|&i| s.repeats(i)).collect::<Vec<_>>(), [0, 2, 3]);
    }

    #[test]
    fn only_ids_are_ids() {
        assert_eq!((id_number("e0"), id_number("e12")), (Some(0), Some(12)));
        for name in ["12", "e", "ee1", "e-1", "e1a", "edit", "E12", ""] {
            assert_eq!(id_number(name), None, "{name}");
        }
    }
}
