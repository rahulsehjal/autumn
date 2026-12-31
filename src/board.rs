//! The settings as one sees them: a calm window with a few pages, and what a
//! click there means. What is on which page stands in `pages`, and how it looks
//! in `parts`. This knows no windows, and changes nothing but itself.
pub mod menu;
mod pages;
mod parts;
pub mod past;

use crate::packs::{Load, Pack};
use crate::person::{Person, Mood};
use crate::tongue::Tongue;
use crate::company::{Company, Mind};
use crate::glyph::Glyph;
use crate::hand::Pace;
use crate::models::{self, Model};
use crate::paint::Area;
use crate::store::Replies;
use crate::theme::{Look, Tone};
use anyhow::Result;
pub use pages::{COFFEE, MADE_WITH, PAGE, SITE, report};
use pages::{ROW, TOP};
pub use parts::{BLINK, Item, Role};
use parts::{Sheet, Skin, Touch, WINDOW, has};
use past::Entry;
use std::cell::Cell;
use std::collections::BTreeMap;

/// How large the window is at most and at least, at a scaling of 100 %, as
/// everything here.
const MOST: (f32, f32) = (860.0, 600.0);
const LEAST: (f32, f32) = (700.0, 440.0);

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Tab {
    #[default]
    Mind,
    /// Who she is: her voice, her humour and her language.
    Voice,
    Replies,
    General,
    Memory,
    About,
    /// The history. One gets there from `Memory`, and back again.
    Past,
    /// What goes where, and what she is made with: both belong to `About`.
    Privacy,
    Licences,
}

impl Tab {
    pub const ALL: [Self; 6] = [Self::Mind, Self::Voice, Self::Replies, Self::General, Self::Memory, Self::About];

    /// What it is called, and its sign in the bar at the left.
    pub fn looks(self) -> (&'static str, Glyph) {
        match self {
            Self::Mind => ("Model", Glyph::Chip),
            Self::Voice => ("Voice", Glyph::Voice),
            Self::Replies => ("Talk", Glyph::Letters),
            Self::General => ("General", Glyph::Gear),
            Self::Memory => ("Memory", Glyph::Book),
            Self::About => ("About", Glyph::Info),
            Self::Past => ("History", Glyph::Clock),
            Self::Privacy => ("Privacy", Glyph::Shield),
            Self::Licences => ("Licences", Glyph::File),
        }
    }

    /// The page in the bar that leads there.
    pub fn parent(self) -> Self {
        match self {
            Self::Past => Self::Memory,
            Self::Privacy | Self::Licences => Self::About,
            other => other,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Field {
    Key,
    Address,
    /// To find a model, or to name one that is not in the list.
    Find,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Switch {
    Listen,
    Ahead,
    Autostart,
}

/// What somebody wants who clicks on something.
#[derive(Clone, PartialEq, Debug)]
pub enum Act {
    Close,
    /// The first start has some steps, and one can go on and back.
    Step(usize),
    /// All of them have been read and understood, so she may begin.
    Agree,
    /// Put the sheet away again.
    Cancel,
    Tab(Tab),
    /// Look at what there is for this company, or for the one that thinks now.
    Company(Company),
    Current,
    /// The other way to the same models: the user's own plan, or a key.
    Way(Company),
    /// Sign in with the browser, stop waiting for that, or sign out.
    SignIn,
    GiveUp,
    SignOut,
    /// The page where one sees how much of the plan is left.
    Usage,
    /// It was read that the plan pays from now on.
    GotIt,
    Field(Field),
    Paste,
    /// Enter another key, or forget the one that is saved.
    Change,
    Remove,
    /// Open the page where one gets a key, or the program.
    Page,
    Model(String),
    Effort(String),
    /// Think with this from now on, or try out whether it works.
    Use,
    /// Ask for the models once more.
    Again,
    /// Let Ollama download a model.
    Fetch(String),
    Switch(Switch),
    Microphone(String),
    /// Show all microphones, or only the one that is used.
    Microphones,
    Replies(Replies),
    Person(Person),
    Mood(Mood),
    Tongue(Tongue),
    /// Download something that hears or speaks, or stop that.
    Load(Pack),
    Halt(Pack),
    Look(Look),
    Pace(Pace),
    Hotkey,
    Middle,
    /// Delete one of her notes, or look at all of them as a text.
    Note(String),
    Memory,
    /// Open or close one thing in the history, or copy it.
    Past(usize),
    Copy(usize),
    Clear,
    Forget,
    /// All of the history as a text, and the way back from there.
    File,
    Back,
    /// The page of something that Autumn is made with, by its place in `MADE_WITH`.
    Part(usize),
    /// The page of the one who has made her, and where one can thank them.
    Home,
    Site,
    Coffee,
    /// Where one can say that something is wrong with her, or with what she has said.
    Report,
    /// These are only in the menu.
    Open,
    Stop,
    Settings,
    Quit,
}

/// What came of the last thing that was tried.
#[derive(Clone, PartialEq, Debug, Default)]
pub enum News {
    #[default]
    Nothing,
    Busy(String),
    Good(String),
    Bad(String),
}

impl News {
    fn words(&self) -> &str {
        match self {
            Self::Nothing => "",
            Self::Busy(t) | Self::Good(t) | Self::Bad(t) => t,
        }
    }
}

/// What is known about a company while the settings are open.
#[derive(Clone, Default, Debug)]
pub struct Page {
    /// The end of the key that is saved, by which its owner knows it again.
    pub key: Option<String>,
    /// Who is signed in, for a company that wants that instead of a key.
    pub account: Option<String>,
    /// The user is signing in with their browser.
    pub waits: bool,
    /// What went wrong is that the plan is used up for now.
    pub limit: bool,
    /// Another one is to be entered.
    pub change: bool,
    pub models: Vec<Model>,
    /// The company itself has sent this list.
    pub listed: bool,
    pub news: News,
}

impl Page {
    /// The plan is used up for now, and nothing else has happened since.
    pub fn at_limit(&self) -> bool {
        self.limit && matches!(self.news, News::Bad(_))
    }

    /// Before the company has said anything. What there is at home, nobody can
    /// know before that.
    fn new(c: Company) -> Self {
        Self { models: if c.is_local() { Vec::new() } else { models::known(c) }, ..Self::default() }
    }
}

/// Two ways to the same models share one place in the settings, by this name.
pub fn tile(c: Company) -> Company {
    c.twin().map_or(c, |t| c.min(t))
}

/// What may be longer than its place: a list, and a whole page.
#[derive(Clone, Copy, PartialEq, Debug)]
enum List {
    Models,
    Page,
}

impl List {
    const ALL: [Self; 2] = [Self::Models, Self::Page];
}

/// How far a list has been moved: now, in a moment, and at most.
#[derive(Clone, Copy, Default)]
struct Scroll {
    now: f32,
    to: f32,
    most: f32,
    place: Area,
}

pub struct Board {
    pub tab: Tab,
    /// On the page of the models, one company is on show, and not all of them.
    pub detail: bool,
    /// The first start, or nobody thinks for her yet: some steps, one after the
    /// other, and nothing else.
    pub welcome: bool,
    pub step: usize,
    /// The user knows what she hears and does, so she may listen already.
    pub agreed: bool,
    /// There, everything about the company on show is on a sheet over the page.
    pub sheet: bool,
    /// The user has just signed in for the first time, and is told once what that
    /// means.
    pub greets: bool,
    /// Who thinks at the moment, if anybody.
    pub now: Option<Mind>,
    /// What is on show. For another company, it is only what might be chosen.
    pub view: Mind,
    pub pages: BTreeMap<Company, Page>,
    /// What has been typed, and what is selected of it, counted in UTF-16.
    pub typed: [String; 3],
    pub caret: (usize, usize),
    /// The field that has the keyboard.
    pub field: Option<Field>,
    /// By the order in `Switch`.
    pub switches: [bool; 3],
    pub replies: Replies,
    pub person: Person,
    pub mood: Mood,
    pub tongue: Tongue,
    /// How far the models are that hear and speak. Whatever is not in it is there.
    pub packs: BTreeMap<Pack, Load>,
    pub pace: Pace,
    look: Look,
    pub can_listen: bool,
    /// Their IDs and names. The first one stands for the best.
    pub microphones: Vec<(String, String)>,
    pub microphone: String,
    /// All of them are on show.
    pub unfolded: bool,
    pub hotkey: String,
    /// The next keys that are pressed are the new shortcut.
    pub recording: bool,
    pub hotkey_news: News,
    /// What she has noted about the user, the newest first.
    pub notes: Vec<String>,
    /// What has happened, the newest first, how much of it is laid out, which
    /// one is open, and how high each of them is.
    past: Vec<Entry>,
    laid: usize,
    open: Option<usize>,
    highs: Vec<f32>,
    pub today: String,
    /// Something that has to be clicked twice, and was clicked once.
    pub sure: Option<Act>,
    /// What came of a click, shown beside the button.
    pub note: Option<(Act, String)>,
    /// What the keyboard would press, and whether that has to be seen.
    pub focus: Option<Act>,
    pub keyboard: bool,
    pub hover: Option<Act>,
    pub pressed: Option<Act>,
    pub items: Vec<Item>,
    /// The user has switched off the effects of Windows, so nothing glides.
    pub still: bool,
    scroll: [Cell<Scroll>; 2],
    skin: Skin,
}

/// So much of the history is laid out at first, and so much more each time
/// somebody gets near its end.
const SOME: usize = 60;

impl Board {
    /// `room`: how much there is on the screen.
    pub fn new(scale: f32, room: (f32, f32), view: Mind) -> Result<Self> {
        let mut board = Self {
            tab: Tab::Mind, detail: false, welcome: false, step: 0, agreed: false, sheet: false, greets: false, now: None, view, pages: BTreeMap::new(), typed: Default::default(), caret: (0, 0), field: None, switches: [false; 3], replies: Replies::Both, person: Person::Autumn, mood: Mood::Classic, tongue: Tongue::English, packs: BTreeMap::new(), pace: Pace::Normal,
            look: Look::Dark, can_listen: true, microphones: Vec::new(), microphone: String::new(), unfolded: false, hotkey: String::new(), recording: false, hotkey_news: News::Nothing, notes: Vec::new(), past: Vec::new(),
            laid: 0, open: None, highs: Vec::new(), today: String::new(), sure: None, note: None, focus: None, keyboard: false, hover: None, pressed: None, items: Vec::new(), still: false, scroll: Default::default(),
            skin: Skin::new(scale, MOST, WINDOW)?,
        };
        board.fit(scale, room);
        Ok(board)
    }

    /// Another screen, or another size of things on it.
    pub fn fit(&mut self, scale: f32, room: (f32, f32)) {
        self.skin.fit(scale, ((room.0 - 24.0).clamp(LEAST.0, MOST.0), (room.1 - 24.0).clamp(LEAST.1, MOST.1)));
        self.measure();
        self.lay();
    }

    pub fn scale(&self) -> f32 {
        self.skin.scale
    }

    pub fn size(&self) -> (f32, f32) {
        self.skin.size
    }

    /// The size of the picture in points, with the shadow around the window.
    pub fn points(&self) -> (usize, usize) {
        self.skin.points()
    }

    /// A point of the picture, as a place in the window.
    pub fn place(&self, x: i32, y: i32) -> (f32, f32) {
        self.skin.place(x, y)
    }

    /// Where something is in the picture, from the left, top, right and bottom,
    /// and whether it can be seen at all.
    pub fn spot(&self, i: &Item) -> ((i32, i32, i32, i32), bool) {
        self.skin.spot(i)
    }

    /// This is only the shadow, and clicks there are for what is below.
    pub fn is_outside(&self, x: f32, y: f32) -> bool {
        let (w, h) = self.size();
        !has(&(0.0, 0.0, w, h), x, y)
    }

    /// The window can be moved here.
    pub fn is_head(&self, x: f32, y: f32) -> bool {
        y < TOP && !self.is_outside(x, y) && self.act_at(x, y).is_none()
    }

    pub fn page(&self, c: Company) -> Page {
        self.pages.get(&c).cloned().unwrap_or_else(|| Page::new(c))
    }

    pub fn page_mut(&mut self, c: Company) -> &mut Page {
        self.pages.entry(c).or_insert_with(|| Page::new(c))
    }

    /// The company on show is the one that thinks.
    pub fn in_use(&self) -> bool {
        self.now.as_ref().is_some_and(|n| n.company == self.view.company)
    }

    /// What shows this company who is asking is there, if it wants that at all.
    pub fn has_access(&self, c: Company) -> bool {
        let page = self.pages.get(&c);
        !c.needs_key() || page.is_some_and(|p| if c.signs_in() { p.account.is_some() } else { p.key.is_some() && !p.change })
    }

    /// Of two ways to the same models, the one that is in use, or else the one
    /// that could be.
    pub fn way_of(&self, c: Company) -> Company {
        let Some(twin) = c.twin() else { return c };
        let ways = [tile(c), if tile(c) == c { twin } else { c }];
        let used = |w: &Company| self.now.as_ref().is_some_and(|n| n.company == *w);
        ways.into_iter().find(used).or_else(|| ways.into_iter().find(|w| self.has_access(*w))).unwrap_or(ways[0])
    }

    /// The user is signing in to the company on show.
    pub fn waits(&self) -> bool {
        self.pages.get(&self.view.company).is_some_and(|p| p.waits)
    }

    pub fn typed(&self, f: Field) -> &str {
        &self.typed[f as usize]
    }

    /// Something was touched.
    pub fn stir(&mut self) {
        self.skin.stale = true;
    }

    /// Show how something went. A thing that failed shakes its head.
    pub fn flash(&mut self, good: bool) {
        if !good {
            self.skin.shake();
        }
    }

    /// Light or dark. Windows may have changed as well, if this follows it.
    pub fn set_look(&mut self, look: Look) {
        self.look = look;
        let tone = look.tone();
        if tone != self.skin.tone {
            self.skin.cross(0.0);
            self.skin.tone = tone;
        }
    }

    pub fn tone(&self) -> Tone {
        self.skin.tone
    }

    /// What comes next is another page, and this one goes over into it.
    pub fn cross(&mut self) {
        self.skin.cross(self.side_wide());
    }

    pub fn turn(&mut self, tab: Tab) {
        if self.tab != tab {
            self.cross();
            self.scroll[List::Page as usize].set(Scroll::default());
        }
        (self.tab, self.unfolded) = (tab, false);
    }

    /// Show the company in `view` on a page of its own.
    pub fn look_closer(&mut self) {
        self.turn(Tab::Mind);
        self.cross();
        self.detail = true;
    }

    /// Show all of them again.
    pub fn look_at_all(&mut self) {
        self.cross();
        self.scroll[List::Page as usize].set(Scroll::default());
        self.detail = false;
    }

    /// One gets here from another page, and back to it.
    pub fn is_inner(&self) -> bool {
        self.detail && self.tab == Tab::Mind || self.tab.parent() != self.tab
    }

    pub fn go_to_step(&mut self, step: usize) {
        self.cross();
        self.scroll[List::Page as usize].set(Scroll::default());
        (self.step, self.sheet) = (step, false);
    }

    /// Open the sheet for the company on show, or put it away.
    pub fn set_sheet(&mut self, there: bool) {
        self.cross();
        self.sheet = there;
    }

    /// What is written in the history.
    pub fn set_past(&mut self, all: Vec<Entry>) {
        (self.past, self.laid, self.open) = (all, SOME, None);
        self.measure();
    }

    /// This line is new there. What was open stays open.
    pub fn add_past(&mut self, line: &str) {
        let before = self.past.len();
        past::add(&mut self.past, line);
        self.open = self.open.map(|i| i + self.past.len() - before);
        self.measure();
    }

    pub fn past(&self, i: usize) -> Option<&Entry> {
        self.past.get(i)
    }

    /// Show everything about one thing in the history, or no longer.
    pub fn unfold(&mut self, i: usize) {
        self.open = Some(i).filter(|_| self.open != Some(i));
        self.cross();
        self.measure();
    }

    pub fn busy(&self) -> bool {
        matches!(self.pages.get(&self.view.company).map(|p| &p.news), Some(News::Busy(_)))
    }

    /// The models that fit what has been typed. If there is none of that name,
    /// it can be used all the same.
    pub fn found(&self) -> Vec<Model> {
        let c = self.view.company;
        let mut all = self.page(c).models;
        let chosen = &self.view.model;
        if !chosen.is_empty() && !c.is_local() && !all.iter().any(|m| m.id == *chosen) {
            let v = &self.view;
            all.insert(0, Model { id: chosen.clone(), name: v.title(), note: v.company.note(chosen).into(), efforts: v.efforts.clone(), sees: v.sees });
        }
        let wanted = self.typed(Field::Find).trim().to_lowercase();
        if wanted.is_empty() {
            return all;
        }
        let exact = all.iter().any(|m| m.id.to_lowercase() == wanted);
        all.retain(|m| {
            let whole = format!("{} {}", m.id, m.name).to_lowercase();
            wanted.split_whitespace().all(|w| whole.contains(w))
        });
        let typed = self.typed(Field::Find).trim();
        // Ollama gets it from the web, and LM Studio only by hand.
        let (verb, note) = if c == Company::Ollama { ("Download", "from ollama.com") } else { ("Use", "as you typed it") };
        if !exact && !typed.contains(char::is_whitespace) && c != Company::LmStudio {
            all.push(Model { id: typed.into(), name: format!("{verb} \u{201C}{typed}\u{201D}"), note: note.into(), efforts: None, sees: true });
        }
        all
    }

    /// Whether there is all that is needed to think with the company on show.
    pub fn is_ready(&self) -> bool {
        let (c, page) = (self.view.company, self.page(self.view.company));
        let key = self.has_access(c) || !c.signs_in() && !self.typed(Field::Key).trim().is_empty();
        let address = c != Company::Other || !self.typed(Field::Address).trim().is_empty();
        // Another server may not say what it has, and then finds something itself.
        let model = if c.is_local() { page.models.iter().any(|m| m.id == self.view.model) } else { c == Company::Other || !self.view.model.is_empty() };
        key && address && model && !self.busy()
    }

    /// Put everything in its place. Needed after every change.
    pub fn lay(&mut self) {
        let mut s = Sheet { p: &self.skin.painter, items: Vec::new(), clip: None };
        self.fill(&mut s);
        (self.items, self.skin.stale) = (s.items, true);
    }

    // ---- Mouse and keyboard ----

    pub fn at(&self, x: f32, y: f32) -> Option<&Item> {
        self.items.iter().rev().find(|i| i.act.is_some() && !i.behind && i.has(x, y))
    }

    /// It is on show, and nothing lies over it.
    pub fn has(&self, act: &Act) -> bool {
        self.items.iter().any(|i| !i.behind && i.act.as_ref() == Some(act))
    }

    pub fn act_at(&self, x: f32, y: f32) -> Option<Act> {
        self.at(x, y).and_then(|i| i.act.clone())
    }

    /// Turn the wheel over a list. True if there was one.
    pub fn wheel(&mut self, x: f32, y: f32, by: f32) -> bool {
        for cell in &self.scroll {
            let mut c = cell.get();
            if has(&c.place, x, y) && c.most > 0.0 {
                c.to = (c.to - by * 3.0 * ROW).clamp(0.0, c.most);
                cell.set(c);
                return true;
            }
        }
        false
    }

    /// Everything that belongs together, in its order: the arrow keys go from
    /// one to the next.
    fn group(&self, act: &Act) -> Vec<Act> {
        match act {
            Act::Tab(t) if Tab::ALL.contains(t) => Tab::ALL.map(Act::Tab).to_vec(),
            Act::Company(_) => self.companies().into_iter().flat_map(|a| a.1).map(Act::Company).collect(),
            Act::Way(c) => [tile(*c)].into_iter().chain(tile(*c).twin()).map(Act::Way).collect(),
            Act::Model(_) => self.found().into_iter().map(|m| Act::Model(m.id)).collect(),
            Act::Effort(_) => self.view.choices().into_iter().map(Act::Effort).collect(),
            Act::Microphone(_) => self.microphones.iter().map(|m| Act::Microphone(m.0.clone())).collect(),
            Act::Replies(_) => Replies::ALL.map(Act::Replies).to_vec(),
            Act::Person(_) => Person::ALL.map(Act::Person).to_vec(),
            Act::Mood(_) => Mood::ALL.map(Act::Mood).to_vec(),
            Act::Tongue(_) => Tongue::ALL.map(Act::Tongue).to_vec(),
            Act::Look(_) => Look::ALL.map(Act::Look).to_vec(),
            Act::Pace(_) => pages::PACES.map(|p| Act::Pace(p.1)).to_vec(),
            Act::Past(_) => (0..self.laid.min(self.past.len())).map(Act::Past).collect(),
            other => vec![other.clone()],
        }
    }

    fn is_chosen(&self, act: &Act) -> bool {
        match act {
            Act::Tab(t) => *t == self.shown_tab(),
            Act::Company(c) => *c == tile(self.view.company),
            Act::Way(c) => *c == self.view.company,
            Act::Model(m) => *m == self.view.model,
            Act::Effort(e) => self.view.effort().as_deref() == Some(e),
            Act::Microphone(m) => *m == self.microphone,
            Act::Replies(r) => *r == self.replies,
            Act::Person(p) => *p == self.person,
            Act::Mood(t) => *t == self.mood,
            Act::Tongue(t) => *t == self.tongue,
            Act::Look(l) => *l == self.look,
            Act::Pace(p) => *p == self.pace,
            Act::Past(i) => self.open == Some(*i),
            _ => false,
        }
    }

    fn shown_tab(&self) -> Tab {
        self.tab.parent()
    }

    /// Where the Tab key stops: once in every group, at what is chosen there.
    pub fn stops(&self) -> Vec<Act> {
        let mut all: Vec<Act> = Vec::new();
        for act in self.items.iter().filter(|i| !i.behind).filter_map(|i| i.act.clone()) {
            let group = self.group(&act);
            if !all.iter().any(|a| group.contains(a)) {
                all.push(group.iter().find(|a| self.is_chosen(a)).unwrap_or(&group[0]).clone());
            }
        }
        all
    }

    /// The Tab key was pressed.
    pub fn next(&mut self, back: bool) {
        let stops = self.stops();
        let n = stops.len();
        let now = self.focus.as_ref().and_then(|f| {
            let group = self.group(f);
            stops.iter().position(|s| group.contains(s))
        });
        let to = match (now, back) {
            (None, false) => 0,
            (None, true) => n - 1,
            (Some(i), false) => (i + 1) % n,
            (Some(i), true) => (i + n - 1) % n,
        };
        self.look_at(stops[to].clone());
    }

    /// An arrow key was pressed. Returns what is chosen by that.
    pub fn arrow(&mut self, back: bool) -> Option<Act> {
        let group = self.group(self.focus.as_ref()?);
        let i = group.iter().position(|a| Some(a) == self.focus.as_ref())?;
        let to = if back { i.checked_sub(1)? } else { i + 1 };
        let act = group.get(to)?.clone();
        self.look_at(act.clone());
        Some(act)
    }

    /// The keyboard goes there, and it can be seen.
    pub fn look_at(&mut self, act: Act) {
        self.keyboard = true;
        self.show(&act);
        self.focus = Some(act);
    }

    /// Move a list so that this is in sight.
    pub fn show(&mut self, act: &Act) {
        // Of a long list, only what can be seen has a place already.
        let find = || self.group(act).iter().position(|a| a == act);
        let (list, y, high) = match act {
            Act::Model(_) => match find() {
                Some(i) => (List::Models, i as f32 * ROW, ROW),
                None => return,
            },
            Act::Past(i) => (List::Page, self.past_place(*i), self.highs.get(*i).copied().unwrap_or(ROW)),
            _ => {
                let Some(item) = self.items.iter().find(|i| i.act.as_ref() == Some(act) && i.clip.is_some()) else { return };
                let c = self.scroll[List::Page as usize].get();
                (List::Page, item.area.1 - c.place.1 + c.now, item.area.3)
            }
        };
        let mut c = self.scroll[list as usize].get();
        // A little of what comes next is seen as well.
        let air = if list == List::Models { 4.0 } else { 40.0 };
        c.to = c.to.max(y + high + air - c.place.3).min((y - air).max(0.0)).clamp(0.0, c.most);
        self.scroll[list as usize].set(c);
    }

    /// What was just typed is seen at once.
    pub fn begin_blink(&mut self) {
        (self.skin.blink, self.skin.stale) = (0.0, true);
    }

    /// Put the models back to their beginning.
    pub fn to_top(&mut self) {
        self.scroll[List::Models as usize].set(Scroll::default());
    }

    /// Which place in the text of a field somebody has clicked on.
    pub fn letter(&self, f: Field, x: f32) -> usize {
        self.items.iter().find(|i| i.act == Some(Act::Field(f))).map_or(0, |i| self.skin.letter(i, x))
    }

    // ---- How it looks ----

    /// Go on by so many seconds. True while something moves.
    pub fn go_on(&mut self, passed: f32) -> bool {
        // After a rest, nothing jumps.
        let step = if self.still { 1.0 } else { passed.min(0.1) };
        let mut moves = false;
        for cell in &self.scroll {
            let mut c = cell.get();
            let far = c.to - c.now;
            c.now = if far.abs() < 0.4 { c.to } else { c.now + far * (1.0 - (-step / 0.06).exp()) };
            moves |= far != 0.0;
            cell.set(c);
        }
        // The end of the history comes near, so there is more of it.
        let page = self.scroll[List::Page as usize].get();
        if self.tab == Tab::Past && self.laid < self.past.len() && page.to + 400.0 > page.most {
            self.laid += SOME;
            (self.highs, moves) = (Vec::new(), true);
            self.measure();
        }
        if moves || self.skin.shaken() != 0.0 {
            self.lay();
        }
        let blink = (self.skin.blink + passed) % (2.0 * BLINK);
        self.skin.stale |= self.field.is_some() && (blink < BLINK) != (self.skin.blink < BLINK);
        self.skin.blink = blink;
        let touch = Touch { hover: self.hover.as_ref(), pressed: self.pressed.as_ref(), focus: self.focus.as_ref().filter(|_| self.keyboard) };
        self.skin.go_on(&self.items, &touch, step) || moves
    }

    /// Paint all of it. There are `stride` points in a line of `out`.
    pub fn paint(&mut self, out: &mut [u32], stride: usize) -> Result<()> {
        let touch = Touch { hover: self.hover.as_ref(), pressed: self.pressed.as_ref(), focus: self.focus.as_ref().filter(|_| self.keyboard) };
        self.skin.paint(&self.items, &touch, out, stride)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(id: &str) -> Model {
        Model { id: id.into(), name: id.into(), note: "quick".into(), efforts: None, sees: true }
    }

    fn long(words: &str, times: usize) -> String {
        words.repeat(times)
    }

    /// Every page in every state, on large and small screens.
    fn all(check: impl Fn(&mut Board, &str)) {
        for (scale, room) in [(1.0, (1920.0, 1032.0)), (1.5, (1280.0, 680.0)), (1.25, (1092.0, 576.0)), (1.0, (720.0, 460.0))] {
            let mut b = Board::new(scale, room, Mind::new(Company::Claude)).unwrap();
            b.microphones = (0..9).map(|i| (i.to_string(), format!("Microphone number {i} of a very long name that never ends (High Definition Audio)"))).collect();
            (b.hotkey, b.today) = ("Ctrl+Shift+Space".into(), "2026-12-29".into());
            b.welcome = true;
            for (step, can_listen, now) in [(0, true, None), (0, true, Some(b.view.clone())), (1, true, None), (1, false, Some(b.view.clone())), (2, true, None), (2, false, Some(b.view.clone())), (3, true, None), (3, false, Some(b.view.clone()))] {
                (b.step, b.can_listen, b.now) = (step, can_listen, now);
                b.lay();
                check(&mut b, &format!("step {step} at {room:?}"));
            }
            (b.step, b.sheet) = (0, true);
            companies(&mut b, room, &check);
            (b.welcome, b.sheet) = (false, false);
            for tab in Tab::ALL.into_iter().chain([Tab::Past, Tab::Privacy, Tab::Licences]) {
                for full in [false, true] {
                    let line = |i: usize| format!("2026-12-{:02} 08:00:{:02}  > {}\n2026-12-29 08:01:00    - a step\n2026-12-29 08:01:00    {} {}  [1.0 s]\n", 28 + i / 9, i, long("open that ", i), ['=', '!'][i % 2], long("Here it is. ", i));
                    b.notes = (0..if full { 12 } else { 0 }).map(|i| format!("{i} {}", long("You like tea. ", i))).collect();
                    b.set_past(if full { past::read(&(0..16).map(line).collect::<String>()) } else { Vec::new() });
                    b.unfold(3);
                    (b.recording, b.sure) = (full, full.then_some(Act::Clear));
                    b.packs = if full { [(Pack::Voice, Load::Failed(long("It went wrong. ", 9))), (Pack::English, Load::Missing), (Pack::Many, Load::Runs(0.34)), (Pack::Punjabi, Load::Failed("No.".into()))].into() } else { BTreeMap::new() };
                    b.now = full.then(|| b.view.clone());
                    b.turn(tab);
                    b.unfolded = full;
                    b.lay();
                    check(&mut b, &format!("{tab:?} full {full} at {room:?}"));
                    // Also at the end of the page.
                    b.wheel(500.0, 300.0, -99.0);
                    (0..60).for_each(|_| { b.go_on(0.05); });
                    b.lay();
                    check(&mut b, &format!("the end of {tab:?} full {full} at {room:?}"));
                }
            }
            b.look_closer();
            companies(&mut b, room, &check);
            b.look_at_all();
        }
    }

    /// Every company in every state, on its page or on a sheet.
    fn companies(b: &mut Board, room: (f32, f32), check: &impl Fn(&mut Board, &str)) {
        for c in Company::ALL {
            for key in [None, Some("\u{2022}\u{2022}\u{2022}\u{2022}abcd".to_string())] {
                for many in [false, true] {
                    b.greets = many && key.is_some() && c.signs_in();
                    for news in [News::Nothing, News::Busy("Checking the key\u{2026}".into()), News::Bad(long("This went wrong, and there is a lot to say about it. ", 9))] {
                        b.view = Mind::new(c);
                        b.now = many.then(|| b.view.clone());
                        let page = b.page_mut(c);
                        (page.key, page.news, page.listed) = (key.clone(), news.clone(), many);
                        if c.signs_in() {
                            page.account = page.key.take().map(|_| "somebody.with.a.very.long.name@a-company-with-a-long-name.example.com".into());
                            (page.limit, page.waits) = (many, page.account.is_none() && matches!(news, News::Busy(_)));
                        }
                        page.models = if many { (0..60).map(|i| model(&format!("model-{i}"))).collect() } else { models::known(c) };
                        b.lay();
                        check(b, &format!("{c:?} sheet {} key {} many {many} {news:?} at {room:?}", b.sheet, key.is_some()));
                    }
                    b.greets = false;
                }
            }
        }
    }

    /// The names of everything that can be clicked, by what it does.
    fn button(b: &Board, act: &Act) -> Option<(String, bool)> {
        b.items.iter().find(|i| !i.behind && i.act.as_ref() == Some(act)).map(|i| (i.name.clone(), matches!(i.what, parts::What::Button { main: true, .. })))
    }

    /// The words and buttons that OpenAI wants to be there.
    #[test]
    fn a_plan_or_a_key_leads_to_chatgpt() {
        let mut b = Board::new(1.0, (1920.0, 1032.0), Mind::new(Company::Plan)).unwrap();
        let says = |b: &Board, words: &str| b.items.iter().any(|i| !i.behind && i.name == words);
        b.lay();
        // It is one tile, whichever way is in use.
        let tiles = |b: &Board| b.items.iter().filter(|i| matches!(i.act, Some(Act::Company(_))) && i.name == "ChatGPT").count();
        assert_eq!(tiles(&b), 1);
        b.now = Some(Mind::new(Company::OpenAi));
        b.lay();
        assert!(tiles(&b) == 1 && b.items.iter().any(|i| i.act == Some(Act::Company(Company::Plan)) && i.on) && b.way_of(Company::Plan) == Company::OpenAi);
        b.now = Some(Mind::new(Company::Plan));
        b.lay();
        assert!(says(&b, "Using ChatGPT plan"));
        b.now = None;
        b.look_closer();
        b.lay();
        assert_eq!(button(&b, &Act::SignIn), Some(("Continue with ChatGPT".into(), true)));
        assert!(button(&b, &Act::Way(Company::OpenAi)).is_some() && !b.is_ready() && button(&b, &Act::Use).is_none());
        // While the browser is open, there is a way back, and no second page.
        let page = b.page_mut(Company::Plan);
        (page.waits, page.news) = (true, News::Busy("Finish in your browser\u{2026}".into()));
        b.lay();
        assert!(button(&b, &Act::SignIn).is_none() && button(&b, &Act::GiveUp).is_some());
        let page = b.page_mut(Company::Plan);
        (page.waits, page.news, page.account) = (false, News::Nothing, Some("sam@example.com".into()));
        b.lay();
        assert!(says(&b, "sam@example.com") && b.is_ready() && b.way_of(Company::Plan) == Company::Plan);
        assert_eq!(button(&b, &Act::Usage), Some(("Manage usage".into(), false)));
        b.now = Some(b.view.clone());
        let page = b.page_mut(Company::Plan);
        (page.limit, page.news) = (true, News::Bad("The limit is reached.".into()));
        b.lay();
        assert!(says(&b, "Using ChatGPT plan"));
        assert_eq!((button(&b, &Act::Usage), button(&b, &Act::Use)), (Some(("Manage usage".into(), true)), Some(("Try it".into(), false))));
        b.greets = true;
        b.lay();
        assert!(says(&b, "You're using your ChatGPT plan") && button(&b, &Act::Way(Company::OpenAi)).is_none());
        assert_eq!((button(&b, &Act::GotIt), b.stops()), (Some(("Got it".into(), true)), vec![Act::Usage, Act::GotIt]));
        b.greets = false;
        // A key that has been typed is nothing for the plan.
        b.page_mut(Company::Plan).account = None;
        b.typed[Field::Key as usize] = "sk-1".into();
        assert!(!b.is_ready());
        b.view = Mind::new(Company::OpenAi);
        assert!(b.is_ready() && !b.has_access(Company::OpenAi));
        // A key costs credit. That stands there until it is in use, saved or not.
        b.typed[Field::Key as usize].clear();
        for (key, now, shown) in [(None, None, true), (Some("abcd"), None, true), (Some("abcd"), Some(Company::Plan), true), (Some("abcd"), Some(Company::OpenAi), false)] {
            (b.page_mut(Company::OpenAi).key, b.now) = (key.map(String::from), now.map(Mind::new));
            for news in [News::Nothing, News::Bad("ChatGPT is too busy right now.".into())] {
                b.page_mut(Company::OpenAi).news = news;
                b.lay();
                assert_eq!(b.items.iter().any(|i| i.name.starts_with("Needs API credit.")), shown, "{key:?} {now:?}");
            }
        }
        // There is always a way to tell what is wrong.
        b.turn(Tab::About);
        b.lay();
        assert!(button(&b, &Act::Report).is_some());
    }

    #[test]
    fn everything_has_its_own_place() {
        all(|b, what| {
            let (w, h) = b.size();
            let seen = |i: &Item| {
                let (a, c) = (i.area, i.clip.unwrap_or((0.0, 0.0, w, h)));
                let (x, y) = (a.0.max(c.0), a.1.max(c.1));
                (x, y, (a.0 + a.2).min(c.0 + c.2) - x, (a.1 + a.3).min(c.1 + c.3) - y)
            };
            let shown: Vec<(&Item, Area)> = b.items.iter().map(|i| (i, seen(i))).filter(|(i, a)| a.2 > 0.0 && a.3 > 0.0 && i.is_solid() && !i.behind).collect();
            for (i, a) in &shown {
                assert!(a.0 >= 10.0 && a.1 >= 8.0 && a.0 + a.2 <= w - 10.0 && (a.1 + a.3 <= h - 8.0 || i.clip.is_some()), "{what}: {:?} is outside: {a:?} in {w} x {h}", i.name);
            }
            let solid: Vec<_> = shown.iter().filter(|(i, _)| i.act != Some(Act::Paste)).collect();
            for (n, (i, a)) in solid.iter().enumerate() {
                for (j, c) in &solid[n + 1..] {
                    let apart = a.0 + a.2 <= c.0 + 0.6 || c.0 + c.2 <= a.0 + 0.6 || a.1 + a.3 <= c.1 + 0.6 || c.1 + c.3 <= a.1 + 0.6;
                    assert!(apart, "{what}: {:?} {a:?} covers {:?} {c:?}", i.name, j.name);
                }
            }
        });
    }

    /// For those who hear the window instead of seeing it.
    #[test]
    fn everything_has_a_name() {
        all(|b, what| {
            b.typed[Field::Key as usize] = "sk-secret".into();
            b.lay();
            for i in &b.items {
                assert!(i.act.is_none() || i.behind || i.role().is_some() && !i.name.trim().is_empty(), "{what}: {:?}", i.act);
                assert!(!i.note().contains("secret") && !i.name.contains("secret"), "{what}: nobody gets the key");
            }
        });
        let now = menu::Now { can_listen: true, listens: true, replies: Replies::Both, can_speak: true, busy: true, hotkey: "F9".into(), look: Look::Dark };
        let m = menu::Menu::new(1.0, &now).unwrap();
        assert!(m.items.iter().filter(|i| i.act.is_some()).all(|i| i.role().is_some() && !i.name.is_empty()));
    }

    #[test]
    fn the_keyboard_reaches_everything() {
        all(|b, what| {
            b.focus = None;
            let wanted = b.stops();
            let mut seen = Vec::new();
            for _ in 0..wanted.len() {
                b.next(false);
                seen.push(b.focus.clone().unwrap());
            }
            assert_eq!(seen, wanted, "{what}");
            b.next(true);
            assert_eq!(b.focus, wanted.iter().rev().nth(1).cloned().or(wanted.first().cloned()), "{what}");
            // Whatever can be clicked is a stop, or in the group of one.
            for act in b.items.iter().filter(|i| !i.behind).filter_map(|i| i.act.clone()) {
                assert!(wanted.iter().any(|s| b.group(s).contains(&act)), "{what}: {act:?}");
            }
        });
    }

    #[test]
    fn arrows_move_through_a_long_list() {
        let mut b = Board::new(1.0, (1920.0, 1032.0), Mind::new(Company::OpenRouter)).unwrap();
        b.page_mut(Company::OpenRouter).models = (0..60).map(|i| model(&format!("model-{i}"))).collect();
        b.view = b.view.clone().with("model-0");
        b.look_closer();
        b.lay();
        b.look_at(Act::Model("model-0".into()));
        for i in 1..60 {
            assert_eq!(b.arrow(false), Some(Act::Model(format!("model-{i}"))));
            (0..60).for_each(|_| { b.go_on(0.03); });
            let item = b.items.iter().find(|x| x.act == b.focus).expect("it can be seen");
            let clip = item.clip.unwrap();
            assert!(item.area.1 >= clip.1 && item.area.1 + item.area.3 <= clip.1 + clip.3, "{i}: {:?} {clip:?}", item.area);
        }
        assert_eq!(b.arrow(false), None);
        assert!(b.wheel(500.0, 400.0, 99.0) && !b.wheel(500.0, 20.0, 1.0));
        (0..60).for_each(|_| { b.go_on(0.03); });
        assert_eq!(b.act_at(400.0, b.scroll[0].get().place.1 + 12.0), Some(Act::Model("model-0".into())));
    }

    #[test]
    fn finds_a_model_or_takes_the_name() {
        let mut b = Board::new(1.0, (1920.0, 1032.0), Mind::new(Company::OpenAi)).unwrap();
        let names = |b: &Board| b.found().into_iter().map(|m| m.id).collect::<Vec<_>>();
        assert_eq!(names(&b)[0], "gpt-6.2-sol");
        b.typed[Field::Find as usize] = "LUNA".into();
        assert_eq!(names(&b), ["gpt-6-luna", "LUNA"]);
        b.typed[Field::Find as usize] = "gpt-6-luna".into();
        assert_eq!(names(&b), ["gpt-6-luna"]);
        b.typed[Field::Find as usize].clear();
        // One that the company no longer lists stays visible as long as it is chosen.
        b.view = b.view.clone().with("gpt-3");
        assert_eq!(names(&b)[0], "gpt-3");
        assert!(!b.is_ready());
        b.typed[Field::Key as usize] = "sk-1".into();
        assert!(b.is_ready());
    }

    #[test]
    fn it_is_painted_and_comes_to_rest() {
        for scale in [1.0, 1.5] {
            let mut b = Board::new(scale, (1280.0, 700.0), Mind::new(Company::Claude)).unwrap();
            let (w, h) = b.points();
            let mut out = vec![7; (w + 3) * h];
            b.paint(&mut out, w + 3).unwrap();
            let at = |x: usize, y: usize| out[y * (w + 3) + x];
            assert!((0..w).all(|x| at(x, 0) >> 24 < 4 && at(x, h - 1) >> 24 < 4) && (0..h).all(|y| at(0, y) >> 24 < 4 && at(w - 1, y) >> 24 < 4));
            assert!((0..h).all(|y| at(w + 1, y) == 7), "only the picture is painted");
            assert!(at(w / 2, h / 2) >> 24 > 240);
            assert!((0..h).all(|y| (0..w).all(|x| [16, 8, 0].iter().all(|s| at(x, y) >> s & 255 <= at(x, y) >> 24))));
            assert!((0..1000).any(|_| !b.go_on(0.05)), "it costs nothing while nobody touches it");
            b.flash(false);
            assert!(b.go_on(0.05));
        }
    }
}
