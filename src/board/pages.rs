//! What is on each page of the settings, and where.
use super::parts::*;
use super::{Act, Board, Field, List, News, Page, Switch, Tab, past, tile};
use crate::company::{Company, effort_name};
use crate::glyph::Glyph;
use crate::hand::Pace;
use crate::packs::{Load, Pack};
use crate::person::{self, Person, Mood};
use crate::tongue::Tongue;
use crate::paint::{Area, Style};
use crate::store::Replies;
use crate::theme::{FIRST, Look, SECOND, THIRD};
use std::mem::discriminant;

/// Below the title of a page.
pub(super) const TOP: f32 = 68.0;
/// Here is the middle of what stands above it.
const LINE: f32 = 30.0;
/// A line in a long list.
pub(super) const ROW: f32 = 36.0;
/// A line in the bar at the left, and the air between two of them.
const SIDE_ROW: f32 = 38.0;
const SIDE_AIR: f32 = 4.0;
/// Between two cards.
const AIR: f32 = 10.0;
/// Around a page, and between two groups on it.
const PAD: f32 = 12.0;
const GAP: f32 = 20.0;
/// The time stands so far before what happened then.
const TIME: f32 = 52.0;
/// From the last control of a row to the end of the row.
const END: f32 = 14.0;

/// Both lead to ChatGPT.
const WAYS: [(&str, Company); 2] = [("Your plan", Company::Plan), ("API key", Company::OpenAi)];
/// The button that begins it, by the rules of OpenAI. It is higher than others.
const CONTINUE: &str = "Continue with ChatGPT";
const BIG: f32 = 44.0;

pub(super) const PACES: [(&str, Pace); 3] = [("Calm", Pace::Calm), ("Normal", Pace::Normal), ("Fast", Pace::Fast)];

/// Models that are worth a download, with their size.
const HOME: [(&str, &str); 2] = [("qwen3.5:4b", "3.3 GB"), ("nemotron-3.5-bolt:e4b", "7.9 GB, needs a strong graphics card")];

/// What Autumn is made with, its licence, and where it is from.
pub const MADE_WITH: [(&str, &str, &str); 11] = [
    ("Nemotron", "Licensed by NVIDIA Corporation under the NVIDIA Open Model License", "https://www.nvidia.com/en-us/agreements/enterprise-software/nvidia-open-model-license/"),
    ("Nemotron 3.5", "By NVIDIA, under the OpenMDW License 1.1", "https://huggingface.co/nvidia/nemotron-3.5-asr-streaming-0.6b"),
    ("IndicConformer", "By AI4Bharat, MIT License. Converted under Apache License 2.0", "https://huggingface.co/parismitaglobalsolutions/indicconformer-sherpa-onnx"),
    ("Indic Tiny TTS", "By Sulabh Katiyar, CC BY 4.0. Made with Rasa by AI4Bharat", "https://huggingface.co/sulabhkatiyar/indic-tiny-tts-punjabi"),
    ("Vocos", "MIT License", "https://github.com/gemelo-ai/vocos"),
    ("Kokoro", "Apache License 2.0", "https://huggingface.co/hexgrad/Kokoro-82M"),
    ("sherpa-onnx", "Apache License 2.0", "https://github.com/k2-fsa/sherpa-onnx"),
    ("ONNX Runtime", "MIT License", "https://github.com/microsoft/onnxruntime"),
    ("loqui-g2p", "MIT License, with parts under Apache License 2.0", "https://github.com/Awakened-Labs/loqui"),
    ("Plus Jakarta Sans", "SIL Open Font License 1.1", "https://github.com/tokotype/PlusJakartaSans"),
    ("Reicon", "MIT License", "https://reicon.dev"),
];

/// Who has made Autumn, their page, and where one can thank them.
pub const MAKER: &str = "Rahul Sehjal";
pub const SITE: &str = "https://rahulsehjal.com";
/// The page of Autumn herself.
pub const PAGE: &str = "https://autumnbot.site";
/// The pages of the project for that, if the one who has built her has said where they are.
pub fn report() -> Option<String> {
    match env!("CARGO_PKG_REPOSITORY") {
        r if r.is_empty() || r.contains("/OWNER/") => None,
        r => Some(format!("{r}/issues/new/choose")),
    }
}
pub const COFFEE: &str = "https://buymeacoffee.com/rahulsehjal";

/// Two of them have a sign of their own here.
fn sign_of(c: Company) -> Glyph {
    match c {
        Company::Plan | Company::OpenAi => Glyph::OpenAi,
        Company::Claude => Glyph::Claude,
        Company::Other => Glyph::Server,
        c if c.is_local() => Glyph::Computer,
        _ => Glyph::Chip,
    }
}

impl Board {
    pub(super) fn fill(&self, s: &mut Sheet) {
        let (w, h) = self.size();
        if self.welcome {
            self.first_start(s, h - 68.0);
        } else {
            self.side(s);
            self.heading(s);
            match self.tab {
                Tab::Mind if self.detail => self.one_company(s, h),
                Tab::Mind => self.roll(s, h, |s, y| self.minds(s, y)),
                Tab::Voice => self.roll(s, h, |s, y| self.voice(s, y)),
                Tab::Replies => self.roll(s, h, |s, y| self.replies(s, y)),
                Tab::General => self.roll(s, h, |s, y| self.general(s, y)),
                Tab::Memory => self.roll(s, h, |s, y| self.memory(s, y)),
                Tab::About => self.roll(s, h, |s, y| self.about(s, y)),
                Tab::Privacy => self.roll(s, h, |s, y| self.privacy(s, y)),
                Tab::Licences => self.roll(s, h, |s, y| self.licences(s, y)),
                Tab::Past => self.roll(s, h, |s, y| self.history(s, y)),
            }
        }
        s.put((w - 44.0, LINE - 14.0, 28.0, 28.0), What::Sign(Glyph::Close), "Close", Some(Act::Close));
        if self.greets || self.welcome && self.sheet {
            s.items.iter_mut().for_each(|i| i.behind = true);
            self.on_a_sheet(s);
        }
    }

    /// How wide the bar at the left is.
    pub(super) fn side_wide(&self) -> f32 {
        match self.size().0 {
            _ if self.welcome => 0.0,
            w if w < 800.0 => 156.0,
            _ => 188.0,
        }
    }

    /// Her sign, and all pages below it.
    fn side(&self, s: &mut Sheet) {
        let (wide, h) = (self.side_wide(), self.size().1);
        s.put((0.0, 0.0, wide, h), What::Side, "", None);
        s.put((22.0, LINE - 12.0, 26.0, 22.0), What::Mark(1.0), "", None);
        s.text_in("Autumn", (58.0, 0.0, wide - 68.0, 2.0 * LINE), STRONG, FIRST);
        let place = |i: usize| (10.0, TOP + i as f32 * (SIDE_ROW + SIDE_AIR), wide - 20.0, SIDE_ROW);
        let shown = self.shown_tab();
        if let Some(i) = Tab::ALL.iter().position(|t| *t == shown) {
            s.put(place(i), What::Thumb { kind: discriminant(&Act::Tab(shown)), track: (0.0, 0.0, wide, h), solid: false }, "", None);
        }
        for (i, tab) in Tab::ALL.into_iter().enumerate() {
            let (name, sign) = tab.looks();
            s.put(place(i), What::Tab(sign), name, Some(Act::Tab(tab))).on = tab == shown;
        }
    }

    /// The name of the page, and the way back if it belongs to another one.
    fn heading(&self, s: &mut Sheet) {
        let (mut x, w) = self.column();
        let mut end = (x + w).min(self.size().0 - 56.0);
        if self.is_inner() {
            s.put((x, LINE - 14.0, 28.0, 28.0), What::Sign(Glyph::Left), "Back", Some(Act::Back));
            x += 40.0;
        }
        let name = if self.tab == Tab::Mind && self.detail { self.view.company.name() } else { self.tab.looks().0 };
        if self.tab == Tab::Mind && self.detail && self.view.company.twin().is_some() {
            let all = WAYS.map(|(name, c)| (name, Act::Way(c), c == self.view.company));
            end -= s.segments(&all, end, LINE, true, 220.0) + 16.0;
        }
        let used = s.text_in(name, (x, 0.0, end - x - 30.0, 2.0 * LINE), TITLE, FIRST);
        if self.tab == Tab::Mind && self.detail && self.in_use() {
            s.put((x + used + 12.0, LINE - 9.0, 18.0, 18.0), What::Glyph(Glyph::Check, 18.0, SECOND), "In use", None);
        }
    }

    /// The question of a step of the first start.
    fn title(&self, s: &mut Sheet, name: &str, room: f32) {
        s.text_in(name, (28.0, 0.0, room, 2.0 * LINE), TITLE, FIRST);
    }

    /// The part of a list that can be seen. Returns how far it has been moved.
    fn list(&self, s: &mut Sheet, which: List, place: Area, high: f32) -> f32 {
        let cell = &self.scroll[which as usize];
        let mut c = cell.get();
        (c.most, c.place) = ((high - place.3).max(0.0), place);
        (c.now, c.to) = (c.now.clamp(0.0, c.most), c.to.clamp(0.0, c.most));
        cell.set(c);
        if c.most > 0.0 {
            // It stays clear of the round corners of the window.
            let end = if place.1 + place.3 > self.size().1 - 1.0 { WINDOW - 2.0 } else { 4.0 };
            let room = place.3 - 4.0 - end;
            let size = (room * place.3 / high).max(32.0);
            let y = place.1 + 4.0 + (room - size) * c.now / c.most;
            s.put((place.0 + place.2 - 7.0, y, 4.0, size), What::Bar, "", None);
        }
        s.clip = Some(place);
        c.now
    }

    /// Nothing here is in this list, so the wheel must not move it.
    fn no_list(&self, which: List) {
        self.scroll[which as usize].set(Default::default());
    }

    /// A page that is moved as a whole if it is too high for its place, which
    /// ends at `bottom`. `put` gets where it begins, and returns where it ends.
    fn roll(&self, s: &mut Sheet, bottom: f32, put: impl Fn(&mut Sheet, f32) -> f32) {
        let side = self.side_wide();
        let place = (side, TOP, self.size().0 - side, bottom - TOP);
        let before = s.items.len();
        self.no_list(List::Models);
        loop {
            s.items.truncate(before);
            let now = self.scroll[List::Page as usize].get().now;
            s.clip = Some(place);
            let end = put(s, TOP + PAD - now);
            s.clip = None;
            // Only now it is known how far it can be moved at all.
            let moved = self.list(s, List::Page, place, end + PAD - TOP + now);
            s.clip = None;
            if moved == now {
                return;
            }
        }
    }

    /// Where the groups of a page are, and how wide.
    fn column(&self) -> (f32, f32) {
        let side = self.side_wide();
        let all = self.size().0 - side;
        let w = (all - 2.0 * 28.0).min(620.0);
        ((side + (all - w) / 2.0).round(), w)
    }

    /// Cards of one size, so many beside each other. Returns their places, and how
    /// high all of them are.
    fn cards(&self, (x, y, w): (f32, f32, f32), count: usize, across: usize, high: f32) -> (Vec<Area>, f32) {
        let wide = (w + AIR) / across as f32 - AIR;
        let all = (0..count).map(|i| (x + (i % across) as f32 * (wide + AIR), y + (i / across) as f32 * (high + AIR), wide, high)).collect();
        (all, count.div_ceil(across) as f32 * (high + AIR) - AIR)
    }

    // ---- Model ----

    pub(super) fn companies(&self) -> [(&'static str, Vec<Company>); 2] {
        let own = |c: &Company| c.is_local() || *c == Company::Other;
        let all = Company::ALL.into_iter().filter(|c| tile(*c) == *c);
        [("Online", all.clone().filter(|c| !own(c)).collect()), ("Your own PC or server", all.filter(own).collect())]
    }

    /// Who thinks at the moment, and all others who could.
    fn minds(&self, s: &mut Sheet, mut y: f32) -> f32 {
        let (x, w) = self.column();
        if let Some(m) = &self.now {
            let choices = if self.in_use() { self.view.choices() } else { Vec::new() };
            let mut rows = vec![84.0];
            rows.extend((choices.len() > 1).then_some(52.0));
            let areas = s.group((x, y, w), &rows);
            let (a, c) = (areas[0], m.company);
            let name = m.title();
            s.put(a, What::Ground, &format!("{name}, {}", c.name()), Some(Act::Current));
            s.put((x + INSET + 2.0, a.1 + 24.0, 36.0, 36.0), What::Glyph(sign_of(c), 34.0, FIRST), "", None);
            let (left, room) = (x + INSET + 56.0, w - INSET - 56.0 - 48.0);
            let (one, two) = (s.size("H", NAME).1, s.size("H", SMALL).1);
            let top = a.1 + (a.3 - one - two) / 2.0;
            s.text(&name, (left, top), NAME.within(room), FIRST);
            s.text(if m.stays_here() { "On this PC" } else if c.signs_in() { "Using ChatGPT plan" } else if c.firm().is_empty() || c == Company::Other { c.name() } else { c.firm() }, (left, top + one), SMALL.within(room), SECOND);
            s.put((x + w - INSET - 18.0, a.1 + a.3 / 2.0 - 9.0, 18.0, 18.0), What::Glyph(Glyph::Right, 18.0, SECOND), "", None);
            if let Some(a) = areas.get(1) {
                self.effort(s, *a, &choices);
            }
            y += rows.iter().sum::<f32>() + GAP;
        }
        for (name, some) in self.companies() {
            y += s.head(name, (x, y));
            let (areas, high) = self.cards((x, y, w), some.len(), 4, 48.0);
            for (c, a) in some.into_iter().zip(areas) {
                let used = self.now.as_ref().is_some_and(|n| tile(n.company) == c);
                // Behind one of them there are two ways.
                let any = |f: &dyn Fn(&Page) -> bool| [Some(c), c.twin()].into_iter().flatten().filter_map(|c| self.pages.get(&c)).any(f);
                let (state, note) = match c {
                    _ if any(&|p| matches!(p.news, News::Busy(_))) => (Some(Glyph::Clock), "one moment"),
                    _ if used => (Some(Glyph::Check), "in use"),
                    _ if any(&|p| matches!(p.news, News::Bad(_))) => (Some(Glyph::Warning), "there is a problem"),
                    _ if any(&|p| p.account.is_some()) => (Some(Glyph::Person), "signed in"),
                    _ if any(&|p| p.key.is_some()) => (Some(Glyph::Key), "key saved"),
                    _ => (None, ""),
                };
                s.put(a, What::Tile { sign: None, note: note.into(), state }, c.name(), Some(Act::Company(c))).on = used;
            }
            y += high + GAP;
        }
        y - GAP
    }

    fn one_company(&self, s: &mut Sheet, bottom: f32) {
        self.no_list(List::Page);
        let (x, w) = self.column();
        self.company(s, (x, TOP, w), bottom);
    }

    /// Who gets what the user says.
    fn goes(&self) -> String {
        let c = self.view.company;
        match c.firm() {
            _ if c == Company::Other => "This server gets what I hear, the window in front, window names and my notes.".into(),
            "" if self.view.stays_here() => "Everything stays on this PC.".into(),
            "" => "What I hear, the window in front, window names and my notes go to that PC.".into(),
            firm => format!("{firm} gets what I hear, the window in front, window names and my notes."),
        }
    }

    fn company(&self, s: &mut Sheet, (x, top, wide): (f32, f32, f32), bottom: f32) {
        let (c, page) = (self.view.company, self.page(self.view.company));
        let roomy = bottom - top > 460.0;
        let (pad, gap, row) = if roomy { (PAD + 8.0, 16.0, 48.0) } else { (12.0, 10.0, 44.0) };
        // At the bottom, there is always the button with what came of it.
        let end = bottom - pad - MAIN;
        let bad = matches!(page.news, News::Bad(_));
        let choices = self.view.choices();
        let mut y = top + PAD;
        if c.signs_in() && page.account.is_none() {
            self.no_list(List::Models);
            let at = s.items.len();
            s.put((x, y, wide, 0.0), What::Group, "", None);
            let air = if roomy { 34.0 } else { 20.0 };
            let high = self.invite(s, (x, y + air, wide)) + air - 10.0 - y;
            s.items[at].area.3 = high;
            s.lines_mid(&self.goes(), (x + wide / 2.0, y + high + 12.0), SMALL, wide - 2.0 * INSET);
            return;
        }
        // On its own page, the name stands above.
        if self.sheet {
            y = top + pad;
            y += s.text(c.name(), (x, y), NAME, FIRST).1 + 10.0;
        }

        // The address, and the key.
        let saved = page.key.as_ref().filter(|_| !page.change);
        let rows = usize::from(c.may_move()) + usize::from(c.may_have_key());
        if let Some(who) = &page.account {
            let a = s.group((x, y, wide), &[Self::MORE])[0];
            self.account(s, a, who);
            y += a.3;
        } else if rows > 0 {
            let areas = s.group((x, y, wide), &vec![row; rows]);
            if c.may_move() {
                self.address(s, areas[0]);
            }
            if c.may_have_key() {
                self.key(s, areas[rows - 1], saved);
            }
            y += areas.iter().map(|a| a.3).sum::<f32>();
        }
        // Whoever is new here learns what it costs and who gets what. Later, this
        // is on the page about privacy. With a plan as the other way, one must know
        // that a key costs more, until it is in use.
        let new = saved.is_none() && page.account.is_none() && !(c.is_local() && page.listed);
        let costs = c.twin().is_some() && !c.signs_in();
        let words = match (new, self.in_use()) {
            (false, true) => String::new(),
            (_, false) if costs => format!("{} {}", c.hint(), self.goes()),
            // What went wrong says it better.
            (true, _) if !bad => format!("{} {}", c.hint(), self.goes()),
            _ => self.goes(),
        };
        if !words.is_empty() {
            // Without anything above it, it begins at the top.
            let up = if rows > 0 { 0.0 } else { 8.0 };
            y += s.foot(&words, (x, y - up, wide), 2) - up;
        }
        y += if y > top + PAD { gap } else { 0.0 };

        self.result(s, (x, end, wide, MAIN), if roomy { SMALL } else { Style::line(12.0) });
        let models = self.found();
        let known = page.models.len();
        let free = known > 8 || c == Company::Other || (c == Company::Ollama && page.listed) || !self.typed(Field::Find).is_empty();
        s.text_in("Model", (x + 4.0, y, 80.0, 30.0), HEAD, SECOND);
        if free {
            let example = match c {
                Company::Ollama => "Get another one".into(),
                _ if known > 8 => format!("Search {known} models"),
                _ => "Type a name".into(),
            };
            let w = 270.0f32.min(wide * 0.6);
            self.field(s, Field::Find, (x + wide - w, y, w, 30.0), &example, "Find a model");
        }
        y += if free || !roomy { 36.0 } else { 28.0 };
        if models.is_empty() {
            self.no_list(List::Models);
            return self.no_models(s, c, &page, (x, y, wide));
        }

        // The models get what is left by what comes below them.
        // What went wrong may need a line more.
        let mut left = end - gap - y - if bad && !roomy { 12.0 } else { 0.0 };
        let thinks = choices.len() > 1 && !self.view.model.is_empty() && (!self.sheet || left - gap - row > 3.0 * ROW);
        left -= if thinks { gap + row } else { 0.0 };
        let whole = models.len() as f32 * ROW + 8.0;
        let high = whole.min(left.max(ROW + 8.0));
        s.put((x, y, wide, high), What::Group, "", None);
        let place = (x, y + 4.0, wide, high - 8.0);
        let begin = place.1 - self.list(s, List::Models, place, whole - 8.0);
        for (i, m) in models.iter().enumerate() {
            let y = begin + i as f32 * ROW;
            if y + ROW < place.1 || y > place.1 + place.3 {
                continue;
            }
            if i > 0 {
                s.put((x + INSET, y, wide - 2.0 * INSET, 1.0), What::Line, "", None);
            }
            let note = [m.note.as_str(), if m.sees { "" } else { "no pictures" }].into_iter().filter(|n| !n.is_empty()).collect::<Vec<_>>().join(", ");
            let new = c == Company::Ollama && !page.models.iter().any(|p| p.id == m.id);
            let act = if new { Act::Fetch(m.id.clone()) } else { Act::Model(m.id.clone()) };
            let sign = Some(if new { Glyph::Plus } else { Glyph::Check });
            s.put((x, y, wide, ROW), What::Row { lead: None, note, sign, on: On::Group }, &m.name, Some(act)).on = m.id == self.view.model;
        }
        s.clip = None;
        y += high;
        if thinks {
            let a = s.group((x, y + gap, wide), &[row])[0];
            self.effort(s, a, &choices);
        }
    }

    /// How long the model thinks before it answers.
    fn effort(&self, s: &mut Sheet, a: Area, choices: &[String]) {
        let chosen = self.view.effort().unwrap_or_default();
        let all: Vec<_> = choices.iter().map(|e| (effort_name(e), Act::Effort(e.clone()), *e == chosen)).collect();
        let label = s.size("Thinking", LABEL).0;
        let used = s.segments(&all, a.0 + a.2 - 10.0, a.1 + a.3 / 2.0, true, a.2 - label - 2.0 * INSET - 12.0);
        s.label("Thinking", "", a, a.0 + a.2 - 10.0 - used);
    }

    fn field(&self, s: &mut Sheet, f: Field, area: Area, example: &str, name: &str) {
        let caret = (self.field == Some(f)).then_some(self.caret);
        let sign = (f == Field::Find).then_some(Glyph::Search);
        s.put(area, What::Field { example: example.into(), text: self.typed(f).into(), hidden: f == Field::Key, sign, caret }, name, Some(Act::Field(f)));
    }

    /// Where the fields of a row begin.
    const FIELDS: f32 = 84.0;

    fn address(&self, s: &mut Sheet, (x, y, w, h): Area) {
        let c = self.view.company;
        s.text_in("Address", (x + INSET, y, Self::FIELDS - INSET, h), LABEL, FIRST);
        let mut end = x + w - 8.0;
        if !c.page().is_empty() {
            end -= s.link(&format!("Get {}", c.name()), end - 8.0, y + h / 2.0, Act::Page) + 20.0;
        }
        let example = if c == Company::Other { "http://127.0.0.1:8080/v1" } else { c.address() };
        self.field(s, Field::Address, (x + Self::FIELDS, y + (h - 32.0) / 2.0, end - x - Self::FIELDS, 32.0), example, "Address");
    }

    fn key(&self, s: &mut Sheet, (x, y, w, h): Area, saved: Option<&String>) {
        let (c, middle) = (self.view.company, y + h / 2.0);
        s.text_in("Key", (x + INSET, y, Self::FIELDS - INSET, h), LABEL, FIRST);
        let (left, mut end) = (x + Self::FIELDS, x + w - 10.0);
        if let Some(key) = saved {
            let small = What::Button { main: false, sign: None };
            end -= s.button(if self.sure == Some(Act::Remove) { "Really?" } else { "Remove" }, end, middle, true, small.clone(), Some(Act::Remove)) + 8.0;
            end -= s.button("Change", end, middle, true, small, Some(Act::Change)) + 12.0;
            let words = format!("{key}  saved");
            let words = if s.size(&words, Style::line(14.0)).0 <= end - left { &words } else { key };
            s.text_in(words, (left, y, end - left, h), Style::line(14.0), SECOND);
            return;
        }
        if c.needs_key() {
            end -= s.link("Get a key", end - 6.0, middle, Act::Page) + 18.0;
        } else {
            end += 2.0;
        }
        let area = (left, y + (h - 32.0) / 2.0, end - left, 32.0);
        self.field(s, Field::Key, area, if c.needs_key() { "Paste your key here" } else { "Only if it needs one" }, "Key");
        if self.typed(Field::Key).is_empty() && area.2 > 200.0 {
            let paste = s.size("Paste", HEAD).0 + 22.0;
            s.put((end - paste - 4.0, middle - 12.0, paste, 24.0), What::Button { main: false, sign: None }, "Paste", Some(Act::Paste));
        }
    }

    /// How one begins to use the plan, and what becomes of that. Returns where it
    /// ends. Nothing in it moves while one waits.
    fn invite(&self, s: &mut Sheet, (x, mut y, w): (f32, f32, f32)) -> f32 {
        let (page, middle) = (self.page(self.view.company), x + w / 2.0);
        s.put((middle - 22.0, y, 44.0, 44.0), What::Glyph(Glyph::OpenAi, 44.0, FIRST), "", None);
        y += 44.0 + 14.0;
        y += s.text_mid("Use your ChatGPT plan", (middle, y), NAME, FIRST) + 16.0;
        let line = y + BIG / 2.0;
        if let News::Busy(t) = &page.news {
            let used = s.size(t, LABEL).0;
            let left = middle - (used + 30.0) / 2.0;
            s.put((left, line - 9.0, 18.0, 18.0), What::Busy, "", None);
            s.text_in(t, (left + 30.0, y, used + 1.0, BIG), LABEL, FIRST);
        } else {
            let wide = s.size(CONTINUE, STRONG).0 + 85.0;
            s.put((middle - wide / 2.0, y, wide, BIG), What::Button { main: true, sign: Some(Glyph::OpenAi) }, CONTINUE, Some(Act::SignIn));
        }
        y += BIG + 10.0;
        // Here is what it needs, what went wrong, or the way back.
        let style = SMALL.wrapped(w.min(460.0) - 60.0, 4);
        match &page.news {
            News::Busy(_) if page.waits && !self.sheet => {
                let small = What::Button { main: false, sign: None };
                let used = s.button("Cancel", 0.0, 0.0, false, small.clone(), None);
                s.items.pop();
                s.button("Cancel", middle - used / 2.0, y + 14.0, false, small, Some(Act::GiveUp));
            }
            News::Bad(t) => {
                let (used, high) = s.size(t, style);
                let left = middle - (used + 28.0) / 2.0 + self.skin.shaken();
                s.put((left, y + 5.0, 18.0, 18.0), What::Glyph(Glyph::Warning, 20.0, FIRST), "", None);
                s.text(t, (left + 28.0, y + 5.0), style, FIRST);
                return y + (high + 5.0).max(28.0);
            }
            News::Busy(_) => {}
            _ => _ = s.text_mid("Plus or Pro plan. No key needed.", (middle, y + 5.0), SMALL, SECOND),
        }
        y + 28.0
    }

    /// Who is signed in, and what they can do about that.
    fn account(&self, s: &mut Sheet, a: Area, who: &str) {
        let (page, middle, mut end) = (self.page(self.view.company), a.1 + a.3 / 2.0, a.0 + a.2 - 10.0);
        // The next word is as wide as this one, so that nothing moves.
        let wide = s.size("Sign out", HEAD).0.ceil() + 30.0;
        s.put((end - wide, middle - PLAIN_BUTTON / 2.0, wide, PLAIN_BUTTON), What::Button { main: false, sign: None }, if self.sure == Some(Act::SignOut) { "Really?" } else { "Sign out" }, Some(Act::SignOut).filter(|_| !self.busy()));
        end -= wide + 8.0;
        // At the limit, this is what matters most, and stands below.
        if !page.at_limit() {
            end -= s.button("Manage usage", end, middle, true, What::Button { main: false, sign: Some(Glyph::Out) }, Some(Act::Usage)) + 4.0;
        }
        s.label(who, if self.in_use() { "Using ChatGPT plan" } else { "ChatGPT plan" }, a, end);
    }

    /// The button that matters, and what came of it.
    fn result(&self, s: &mut Sheet, (x, y, w, h): Area, style: Style) {
        let (c, page) = (self.view.company, self.page(self.view.company));
        let middle = y + h / 2.0;
        // To try it once more is no longer what matters most.
        let limit = page.at_limit();
        let again = self.in_use() && !page.change || limit;
        let name = match c {
            _ if self.sheet => "Next".to_string(),
            _ if again => "Try it".to_string(),
            Company::Other => "Use this server".into(),
            Company::Here => "Use this model".into(),
            _ => format!("Use {}", c.name()),
        };
        let mut end = x + w;
        let gone = matches!(page.news, News::Bad(_)) && c.is_local();
        if limit {
            end -= s.button("Manage usage", end, middle, true, What::Button { main: true, sign: Some(Glyph::Out) }, Some(Act::Usage)) + 10.0;
        }
        if !gone || self.is_ready() {
            end -= s.button(&name, end, middle, true, What::Button { main: !again || self.sheet, sign: None }, Some(Act::Use).filter(|_| self.is_ready())) + 10.0;
        }
        if gone {
            end -= s.button("Look again", end, middle, true, What::Button { main: !self.is_ready(), sign: None }, Some(Act::Again)) + 10.0;
        }
        if self.sheet {
            end -= s.button("Cancel", end, middle, true, What::Button { main: false, sign: None }, Some(Act::Cancel)) + 10.0;
        }
        let (sign, words) = match &page.news {
            News::Nothing => return,
            News::Busy(t) => (What::Busy, t.as_str()),
            News::Good(t) => (What::Glyph(Glyph::Check, 20.0, FIRST), t.as_str()),
            News::Bad(t) => (What::Glyph(Glyph::Warning, 20.0, FIRST), t.as_str()),
        };
        let x = x + self.skin.shaken();
        s.put((x + 2.0, middle - 9.0, 18.0, 18.0), sign, "", None);
        let x = x + INSET + 14.0;
        let room = end - x - 4.0;
        // Up to three lines are a little higher than the button.
        let (style, most) = (style.wrapped(room, 3), y + h + 3.0);
        let high = s.size(words, style).1;
        s.text(words, (x, (middle - high / 2.0).min(most - high)), style, FIRST);
    }

    fn no_models(&self, s: &mut Sheet, c: Company, page: &Page, (x, y, wide): (f32, f32, f32)) {
        let words = match c {
            Company::Here if page.listed => "No model yet. I find those from Hugging Face, LM Studio, Unsloth and llama.cpp.",
            Company::Here if matches!(page.news, News::Bad(_)) => "For this I need llama.cpp, which is free.",
            Company::Here => "Looking for models\u{2026}",
            Company::Ollama if page.listed => "No model yet. Two good ones:",
            _ if page.listed => "No model yet.",
            Company::LmStudio | Company::Ollama if !matches!(page.news, News::Bad(_)) => "Looking for models\u{2026}",
            Company::LmStudio | Company::Ollama => "No model yet.",
            _ => "I find its models as soon as it answers.",
        };
        let style = SMALL.wrapped(wide - 2.0 * INSET, 2);
        let mut rows = vec![s.size(words, style).1 + 20.0];
        if c == Company::Ollama && page.listed {
            rows.extend(HOME.map(|_| 44.0));
        }
        let areas = s.group((x, y, wide), &rows);
        s.text_in(words, (x + INSET, y, wide - 2.0 * INSET, rows[0]), style, SECOND);
        if c == Company::Here && matches!(page.news, News::Bad(_)) {
            s.link("Get llama.cpp", x + wide - END, y + rows[0] + 20.0, Act::Page);
        }
        for ((id, size), a) in HOME.into_iter().zip(areas.into_iter().skip(1)) {
            let w = s.button("Download", x + wide - END, a.1 + a.3 / 2.0, true, What::Button { main: false, sign: None }, Some(Act::Fetch(id.into())).filter(|_| !self.busy()));
            let name = s.text_in(id, (x + INSET, a.1, wide - w - 44.0, a.3), LABEL, FIRST);
            s.text_in(size, (x + INSET + name + 12.0, a.1, wide - w - name - 60.0, a.3), SMALL, SECOND);
        }
    }

    // ---- Voice ----

    fn load(&self, p: Pack) -> &Load {
        self.packs.get(&p).unwrap_or(&Load::There)
    }

    /// What there is to say about a download. The row is there only for that.
    fn loading(&self, s: &mut Sheet, p: Pack, what: &str, a: Area) {
        match self.load(p) {
            Load::Runs(share) => self.row(s, what, &format!("{:.0} % of {}", share * 100.0, p.size()), &[("Stop", Act::Halt(p))], a),
            Load::Failed(why) => self.row(s, what, &format!("The download broke off: {}.", why.trim_end_matches('.')), &[("Try again", Act::Load(p))], a),
            Load::Missing => self.row(s, what, &if p == Pack::Voice { p.size() } else { format!("{}, so that I can hear you", p.size()) }, &[("Download", Act::Load(p))], a),
            Load::There => {}
        }
    }

    fn voice(&self, s: &mut Sheet, y: f32) -> f32 {
        // Whoever is new here chooses the language first.
        if self.welcome {
            let y = self.languages(s, y) + GAP;
            let y = self.persons(s, y) + GAP;
            self.moods(s, y)
        } else {
            let y = self.persons(s, y) + GAP;
            let y = self.moods(s, y) + GAP;
            self.languages(s, y)
        }
    }

    /// The height of a row with buttons.
    const MORE: f32 = 56.0;

    fn persons(&self, s: &mut Sheet, mut y: f32) -> f32 {
        let (x, w) = self.column();
        if self.welcome {
            y += s.head("Voice", (x, y));
        }
        let (areas, high) = self.cards((x, y, w), Person::ALL.len(), 2, 92.0);
        for (p, a) in Person::ALL.into_iter().zip(areas) {
            s.put(a, What::Voice { note: person::sounds_like(p).into(), deep: p.masculine() }, p.name(), Some(Act::Person(p))).on = p == self.person;
        }
        y += high;
        if *self.load(Pack::Voice) != Load::There {
            let a = s.group((x, y + AIR, w), &[Self::MORE])[0];
            self.loading(s, Pack::Voice, "Natural voices", a);
            y += AIR + Self::MORE;
        }
        y
    }

    fn moods(&self, s: &mut Sheet, mut y: f32) -> f32 {
        let (x, w) = self.column();
        y += s.head("Humour", (x, y));
        let (areas, high) = self.cards((x, y, w), Mood::ALL.len(), 3, 50.0);
        for (m, a) in Mood::ALL.into_iter().zip(areas) {
            let sign = match m {
                Mood::Classic => Glyph::Smile,
                Mood::Professional => Glyph::Briefcase,
                Mood::Butler => Glyph::Coffee,
                Mood::Sarcastic => Glyph::Masks,
                Mood::Hype => Glyph::Rocket,
                Mood::Unhinged => Glyph::Ghost,
            };
            s.put(a, What::Pick { sign: Some(sign), note: String::new() }, m.name(), Some(Act::Mood(m))).on = m == self.mood;
        }
        y + high
    }

    fn languages(&self, s: &mut Sheet, mut y: f32) -> f32 {
        let (x, w) = self.column();
        y += s.head("Language", (x, y));
        let (areas, high) = self.cards((x, y, w), Tongue::ALL.len(), Tongue::ALL.len(), 54.0);
        for (t, a) in Tongue::ALL.into_iter().zip(areas) {
            let p = Pack::of(t);
            // What has to be downloaded says how large it is.
            let note = match self.load(p) {
                Load::There => String::new(),
                Load::Runs(share) => format!("{:.0} %", share * 100.0),
                Load::Missing | Load::Failed(_) => p.size().into(),
            };
            s.put(a, What::Pick { sign: None, note }, t.own_name(), Some(Act::Tongue(t))).on = t == self.tongue;
        }
        y += high;
        // One download is for three of them, so it is told only once. Without the one
        // for the chosen language, she hears nothing.
        let mine = Pack::of(self.tongue);
        let busy: Vec<Pack> = [Pack::English, Pack::Many, Pack::Punjabi].into_iter().filter(|p| match self.load(*p) { Load::There => false, Load::Missing => *p == mine, _ => true }).collect();
        if !busy.is_empty() {
            let rows = vec![Self::MORE; busy.len()];
            for (p, a) in busy.iter().zip(s.group((x, y + AIR, w), &rows)) {
                let what = match p {
                    Pack::Many => "Hindi, Spanish and French",
                    Pack::Punjabi => "Punjabi",
                    _ => "English",
                };
                self.loading(s, *p, what, a);
            }
            y += AIR + rows.iter().sum::<f32>();
        }
        let words = match self.tongue {
            t if !matches!(t, Tongue::English | Tongue::Punjabi) && *self.load(Pack::Voice) != Load::There => "To speak this language, I also need the natural voices.",
            _ => return y,
        };
        y + s.foot(words, (x - INSET + 4.0, y, w), 2)
    }

    // ---- Talk ----

    fn replies(&self, s: &mut Sheet, mut y: f32) -> f32 {
        let (x, w) = self.column();
        let r = self.replies;
        let high = if self.welcome { 84.0 } else { 112.0 };
        let rows = s.group((x, y, w), &[high, 56.0]);
        s.put(rows[0], What::Answer { voice: r.speaks(), text: r.writes() }, "", None);
        let all = [("Voice", Replies::Voice), ("Text", Replies::Text), ("Voice and text", Replies::Both)].map(|(n, i)| (n, Act::Replies(i), i == r));
        let used = s.segments(&all, x + w - END, rows[1].1 + 28.0, true, w * 0.7);
        s.label("Answers", "", rows[1], x + w - END - used);
        y += high + 56.0 + GAP;

        let name = self.microphones.iter().find(|m| m.0 == self.microphone).or(self.microphones.first()).map_or("", |m| m.1.as_str());
        let mut rows = vec![56.0];
        rows.extend((!name.is_empty()).then_some(48.0));
        rows.extend(self.microphones.iter().filter(|_| self.unfolded).map(|_| 44.0));
        let areas = s.group((x, y, w), &rows);
        self.switch(s, Switch::Listen, "Listen", if self.can_listen { "" } else { "First choose your language, under Voice." }, areas[0], self.can_listen);
        if let Some(&a) = areas.get(1) {
            s.put(a, What::Ground, &format!("Microphone: {name}"), Some(Act::Microphones));
            let label = s.text_in("Microphone", (x + INSET, a.1, 140.0, a.3), LABEL, FIRST);
            s.put((x + w - INSET - 18.0, a.1 + a.3 / 2.0 - 9.0, 18.0, 18.0), What::Glyph(if self.unfolded { Glyph::Up } else { Glyph::Down }, 18.0, SECOND), "", None);
            let (left, end) = (x + INSET + label + 20.0, x + w - INSET - 28.0);
            let used = s.size(name, SMALL.within(end - left)).0;
            s.text_in(name, (end - used, a.1, used + 1.0, a.3), SMALL, SECOND);
        }
        for ((id, name), a) in self.microphones.iter().zip(areas.iter().skip(2)) {
            s.put(*a, What::Row { lead: None, note: String::new(), sign: Some(Glyph::Check), on: On::Group }, name, Some(Act::Microphone(id.clone()))).on = *id == self.microphone;
        }
        y += rows.iter().sum::<f32>();
        y + s.foot(&self.stays(), (x, y, w), 1)
    }

    /// What becomes of what the user says. The sound and the words are not the same.
    fn stays(&self) -> String {
        match &self.now {
            Some(m) if m.stays_here() => "Everything you say stays on this PC.".into(),
            Some(m) if !m.company.firm().is_empty() && m.company != Company::Other => format!("The sound stays on this PC. The words go to {}.", m.company.firm()),
            _ => "The sound stays on this PC. The words go to your model.".into(),
        }
    }

    fn switch(&self, s: &mut Sheet, which: Switch, name: &str, hint: &str, area: Area, works: bool) {
        s.put(area, What::Switch(hint.into()), name, Some(Act::Switch(which)).filter(|_| works)).on = self.switches[which as usize];
    }

    /// A row with a few words about it, and buttons at its end. What came of the
    /// last click on one of them is told in the place of these words.
    fn row(&self, s: &mut Sheet, name: &str, hint: &str, buttons: &[(&str, Act)], area: Area) {
        let hint = self.note.as_ref().filter(|(act, _)| buttons.iter().any(|b| b.1 == *act)).map_or(hint, |(_, text)| text);
        let mut end = area.0 + area.2 - END;
        for (name, act) in buttons.iter().rev() {
            end -= s.button(name, end, area.1 + area.3 / 2.0, true, What::Button { main: false, sign: None }, Some(act.clone())) + 8.0;
        }
        s.label(name, hint, area, end);
    }

    /// A row that leads to another page.
    fn way(&self, s: &mut Sheet, name: &str, sign: Glyph, act: Act, a: Area) {
        s.put(a, What::Ground, name, Some(act));
        let middle = a.1 + a.3 / 2.0;
        s.put((a.0 + INSET, middle - 10.0, 20.0, 20.0), What::Glyph(sign, 20.0, FIRST), "", None);
        s.text_in(name, (a.0 + INSET + 32.0, a.1, a.2 - INSET - 80.0, a.3), LABEL, FIRST);
        s.put((a.0 + a.2 - INSET - 18.0, middle - 9.0, 18.0, 18.0), What::Glyph(Glyph::Right, 18.0, SECOND), "", None);
    }

    // ---- General ----

    fn general(&self, s: &mut Sheet, mut y: f32) -> f32 {
        const HIGH: f32 = 52.0;
        let (x, w) = self.column();
        // Small screens show what is meant.
        const SAMPLE: (f32, f32) = (82.0, 56.0 + NAMED);
        let a = s.group((x, y, w), &[SAMPLE.1 + END + 8.0])[0];
        let mut left = x + w - END - 3.0 * SAMPLE.0 - 2.0 * 16.0;
        s.label("Look", "", a, left);
        for (look, name) in [(Look::Auto, "Auto"), (Look::Light, "Light"), (Look::Dark, "Dark")] {
            s.put((left, y + END, SAMPLE.0, SAMPLE.1), What::Sample(look), name, Some(Act::Look(look))).on = look == self.look;
            left += SAMPLE.0 + 16.0;
        }
        y += a.3 + GAP;

        let rows = s.group((x, y, w), &[HIGH; 3]);
        let all = PACES.map(|(n, p)| (n, Act::Pace(p), p == self.pace));
        let used = s.segments(&all, x + w - END, rows[0].1 + HIGH / 2.0, true, w * 0.6);
        s.label("Autumn's pointer", "", rows[0], x + w - END - used);
        self.switch(s, Switch::Ahead, "Think ahead", "Faster, but costs more.", rows[1], true);
        self.switch(s, Switch::Autostart, "Start with Windows", "", rows[2], true);
        y += 3.0 * HIGH + GAP;

        let rows = s.group((x, y, w), &[HIGH; 3]);
        let keys = if self.recording { "Press the new keys\u{2026}".to_string() } else { self.hotkey.clone() };
        let hint = match &self.hotkey_news {
            News::Nothing if self.recording => "Hold Ctrl, Alt or Shift, and press a key.",
            News::Nothing => "",
            other => other.words(),
        };
        self.row(s, "Type a request", hint, &[(&keys, Act::Hotkey)], rows[0]);
        self.row(s, "Place on the screen", "", &[("Reset", Act::Middle)], rows[1]);
        self.row(s, "Autumn", "", &[("Quit", Act::Quit)], rows[2]);
        y + 3.0 * HIGH
    }

    // ---- Memory ----

    fn memory(&self, s: &mut Sheet, mut y: f32) -> f32 {
        let (x, w) = self.column();
        if self.notes.is_empty() {
            let a = s.group((x, y, w), &[72.0])[0];
            s.label("Nothing yet", "Say \u{201C}Remember that I like tea\u{201D}.", a, x + w);
            y += 72.0 + GAP;
        } else {
            let high = s.head("Notes about you", (x, y));
            s.link("Open as text", x + w - 4.0, y + 8.0, Act::Memory);
            y += high;
            let style = LABEL.wrapped(w - 2.0 * INSET - 90.0, 3);
            let rows: Vec<f32> = self.notes.iter().map(|n| (s.size(n, style).1 + 22.0).max(44.0)).collect();
            let areas = s.group((x, y, w), &rows);
            for (n, a) in self.notes.iter().zip(areas) {
                s.text_in(n, (x + INSET, a.1, w - 2.0 * INSET - 90.0, a.3), style, FIRST);
                let (act, middle) = (Act::Note(n.clone()), a.1 + a.3 / 2.0);
                if self.sure.as_ref() == Some(&act) {
                    s.button("Delete", x + w - END, middle, true, What::Button { main: false, sign: None }, Some(act));
                } else {
                    s.put((x + w - END - PLAIN_BUTTON, middle - PLAIN_BUTTON / 2.0, PLAIN_BUTTON, PLAIN_BUTTON), What::Bare(Glyph::Trash), &format!("Delete: {n}"), Some(act));
                }
            }
            y += rows.iter().sum::<f32>() + GAP;
        }
        let rows = s.group((x, y, w), &[52.0, 52.0]);
        self.way(s, "History", Glyph::Clock, Act::Tab(Tab::Past), rows[0]);
        let a = rows[1];
        s.put((x + INSET, a.1 + 16.0, 20.0, 20.0), What::Glyph(Glyph::Letters, 20.0, FIRST), "", None);
        self.row(s, "This conversation", "", &[("Forget", Act::Forget)], (a.0 + 32.0, a.1, a.2 - 32.0, a.3));
        y + 104.0
    }

    // ---- About ----

    fn about(&self, s: &mut Sheet, mut y: f32) -> f32 {
        let (x, w) = self.column();
        let middle = x + w / 2.0;
        s.put((middle - 40.0, y + 10.0, 80.0, 66.0), What::Mark(1.0), "Autumn", None);
        y += 88.0;
        y += s.text_mid("Autumn", (middle, y), Style::line(28.0).bold(), FIRST);
        y += s.text_mid(&format!("Version {} by {MAKER}", env!("CARGO_PKG_VERSION")), (middle, y), SMALL, SECOND) + 18.0;

        let all = [("autumnbot.site", Glyph::Globe, Act::Home), ("rahulsehjal.com", Glyph::Person, Act::Site), ("Buy Rahul a coffee", Glyph::Coffee, Act::Coffee)];
        let wide = [0, 1, 2].map(|i: usize| {
            let wide = s.button(all[i].0, 0.0, 0.0, false, What::Button { main: false, sign: Some(all[i].1) }, None);
            s.items.pop();
            wide
        });
        let mut left = middle - (wide.iter().sum::<f32>() + 2.0 * AIR) / 2.0;
        for ((name, sign, act), wide) in all.into_iter().zip(wide) {
            s.button(name, left, y + 14.0, false, What::Button { main: false, sign: Some(sign) }, Some(act));
            left += wide + AIR;
        }
        y += 28.0 + 28.0;

        let rows = s.group((x, y, w), &[52.0; 3]);
        self.way(s, "Privacy", Glyph::Shield, Act::Tab(Tab::Privacy), rows[0]);
        self.way(s, "Licences", Glyph::File, Act::Tab(Tab::Licences), rows[1]);
        self.way(s, "Report a problem", Glyph::Warning, Act::Report, rows[2]);
        y += 156.0 + 14.0;
        y + s.text_mid("I am an AI, and I can be wrong.", (middle, y), SMALL, SECOND)
    }

    /// What goes where, in a few words.
    fn privacy(&self, s: &mut Sheet, mut y: f32) -> f32 {
        let (x, w) = self.column();
        let to = match &self.now {
            Some(m) if m.stays_here() => "Stays on this PC",
            Some(m) if !m.company.firm().is_empty() => m.company.firm(),
            _ => "To the model you choose",
        };
        let all = [
            (Glyph::Mic, "The sound of your voice", "Stays on this PC"),
            (Glyph::Clock, "History", "Stays on this PC"),
            (Glyph::Key, "Keys", "Only to their own company"),
            (Glyph::Person, "Your ChatGPT sign-in", "Encrypted on this PC, only for OpenAI"),
            (Glyph::Letters, "What you say or type to me", to),
            (Glyph::Computer, "The window in front, and window names", to),
            (Glyph::Book, "My notes about you", to),
            (Glyph::Globe, "What I look up or open for you", "To that website"),
        ];
        let rows = s.group((x, y, w), &all.map(|_| 48.0));
        for ((sign, what, to), a) in all.into_iter().zip(rows) {
            s.put((x + INSET, a.1 + 14.0, 20.0, 20.0), What::Glyph(sign, 20.0, FIRST), "", None);
            let used = s.size(to, SMALL).0;
            s.text_in(to, (x + w - INSET - used, a.1, used + 1.0, a.3), SMALL, SECOND);
            s.text_in(what, (x + INSET + 32.0, a.1, w - 2.0 * INSET - 32.0 - used - 14.0, a.3), LABEL, FIRST);
        }
        y += 48.0 * all.len() as f32;
        y + s.foot("If you sign in with ChatGPT, OpenAI learns my name and a random number for this PC. I learn your name and email.", (x, y, w), 3)
    }

    fn licences(&self, s: &mut Sheet, mut y: f32) -> f32 {
        let (x, w) = self.column();
        let rows = s.group((x, y, w), &[56.0; MADE_WITH.len()]);
        for (i, ((name, licence, _), a)) in MADE_WITH.into_iter().zip(rows).enumerate() {
            s.put(a, What::Ground, &format!("{name}, {licence}"), Some(Act::Part(i)));
            s.put((a.0 + a.2 - INSET - 16.0, a.1 + 20.0, 16.0, 16.0), What::Glyph(Glyph::Out, 16.0, SECOND), "", None);
            s.label(name, licence, a, a.0 + a.2 - 40.0);
        }
        y += 56.0 * MADE_WITH.len() as f32;
        y + s.foot("And many free Rust crates, most of them under the MIT or Apache License 2.0.", (x, y, w), 2)
    }

    // ---- History ----

    /// The words of one thing that has happened, how they look, and how much air
    /// there is above them.
    fn entry(&self, i: usize) -> Vec<(String, Style, f32, f32)> {
        let e = &self.past[i];
        // At the end there are up to two signs.
        let room = self.column().1 - 2.0 * INSET - TIME - 52.0;
        let open = self.open == Some(i);
        let (first, second) = if e.asked.is_empty() { (if e.answer.is_empty() { "Earlier" } else { &e.answer }, "") } else { (e.asked.as_str(), e.answer.as_str()) };
        let mut all = vec![(first.to_string(), STRONG.wrapped(room, if open { 40 } else { 2 }), FIRST, 0.0)];
        if open {
            all.extend(e.steps.iter().map(|t| (t.clone(), SMALL.wrapped(room, 12), SECOND, 4.0)));
        }
        if !second.is_empty() {
            let answer = if open { second.to_string() } else { second.replace('\n', " ") };
            all.push((answer, if open { LABEL.wrapped(room, 60) } else { SMALL.wrapped(room, 2) }, if open { FIRST } else { SECOND }, if open { 8.0 } else { 2.0 }));
        }
        all
    }

    /// Find out how high everything is that has not been measured yet.
    pub(super) fn measure(&mut self) {
        let n = self.laid.min(self.past.len());
        self.highs = (0..n)
            .map(|i| {
                let words: f32 = self.entry(i).iter().map(|(t, style, _, air)| air + self.skin.painter.text(t, *style).map_or(0.0, |t| t.high)).sum();
                (words + 24.0 + if self.open == Some(i) { 40.0 } else { 0.0 }).round()
            })
            .collect();
    }

    /// The places of the days, and of everything that happened on them, from the
    /// beginning of the page.
    fn places(&self) -> Vec<(f32, Option<f32>)> {
        const DAY: f32 = 27.0;
        let mut y = PAD;
        let mut all = Vec::new();
        for (i, high) in self.highs.iter().enumerate() {
            let day = (i == 0 || self.past[i].day != self.past[i - 1].day).then(|| {
                y += if i > 0 { GAP + 4.0 } else { 0.0 };
                y += DAY;
                y - DAY
            });
            all.push((y, day));
            y += high;
        }
        all
    }

    pub(super) fn past_place(&self, i: usize) -> f32 {
        self.places().get(i).map_or(0.0, |p| p.0)
    }

    fn history(&self, s: &mut Sheet, top: f32) -> f32 {
        let (x, w) = self.column();
        if self.highs.is_empty() {
            let (middle, y) = (x + w / 2.0, top + 120.0);
            s.put((middle - 20.0, y, 40.0, 40.0), What::Glyph(Glyph::Clock, 36.0, SECOND), "", None);
            return y + 52.0 + s.text_mid("Nothing has happened yet.", (middle, y + 52.0), LABEL, SECOND);
        }
        let small = What::Button { main: false, sign: None };
        let gone = s.button(if self.sure == Some(Act::Clear) { "Really?" } else { "Delete all" }, x + w, top + 8.0, true, small, Some(Act::Clear));
        s.link("Open as text", x + w - gone - 12.0, top + 8.0, Act::File);

        let (places, from) = (self.places(), top - PAD);
        let seen = |y: f32, h: f32| from + y + h > TOP - 60.0 && from + y < self.size().1 + 60.0;
        for (i, (y, day)) in places.iter().enumerate() {
            if let Some(d) = day {
                let last = (i..places.len()).take_while(|k| self.past[*k].day == self.past[i].day).last().unwrap_or(i);
                let high = places[last].0 + self.highs[last] - y;
                if seen(*d, high + 27.0) {
                    s.head(&past::title(&self.past[i].day, &self.today), (x, from + d));
                    s.put((x, from + y, w, high), What::Group, "", None);
                }
            }
            if !seen(*y, self.highs[i]) {
                continue;
            }
            if day.is_none() {
                s.put((x + INSET, from + y, w - 2.0 * INSET, 1.0), What::Line, "", None);
            }
            let (e, a, all) = (&self.past[i], (x, from + y, w, self.highs[i]), self.entry(i));
            s.put(a, What::Ground, &all[0].0, Some(Act::Past(i))).on = self.open == Some(i);
            s.text(&e.time, (x + INSET, a.1 + 14.0), SMALL, SECOND);
            let sign = (x + w - INSET - 16.0, a.1 + 14.0, 16.0, 16.0);
            s.put(sign, What::Glyph(if self.open == Some(i) { Glyph::Up } else { Glyph::Down }, 16.0, THIRD), "", None);
            if e.failed {
                s.put((sign.0 - 24.0, sign.1, 16.0, 16.0), What::Glyph(Glyph::Warning, 16.0, SECOND), "It did not work", None);
            }
            let mut at = a.1 + 12.0;
            for (words, style, strength, air) in all {
                at += air;
                at += s.text(&words, (x + INSET + TIME, at), style, strength).1;
            }
            if self.open == Some(i) {
                let copied = self.note.as_ref().is_some_and(|n| n.0 == Act::Copy(i));
                s.button(if copied { "Copied" } else { "Copy" }, x + INSET + TIME, at + 26.0, false, What::Button { main: false, sign: Some(if copied { Glyph::Check } else { Glyph::Copy }) }, Some(Act::Copy(i)));
            }
        }
        from + places.last().map_or(0.0, |p| p.0) + self.highs.last().unwrap_or(&0.0)
    }

    // ---- The first start ----

    /// Below everything it says how far one is, and there is the way on.
    fn first_start(&self, s: &mut Sheet, bottom: f32) {
        let (w, middle) = (self.size().0, bottom + 34.0);
        let button = |main| What::Button { main, sign: None };
        s.put((w / 2.0 - 21.0, middle - 5.0, 42.0, 10.0), What::Dots(4, self.step), &format!("Step {} of 4", self.step + 1), None);
        if self.step > 0 {
            s.button("Back", 24.0, middle, false, button(false), Some(Act::Step(self.step - 1)));
            for y in [TOP - 1.0, bottom] {
                s.put((0.0, y, w, 1.0), What::Line, "", None);
            }
        }
        match self.step {
            0 => {
                self.who_thinks(s, bottom);
                let there = self.now.is_some();
                s.button(if there { "Next" } else { "Later" }, w - 24.0, middle, true, button(there), Some(Act::Step(1)));
            }
            1 => {
                self.title(s, "Who shall I be?", w - 100.0);
                self.roll(s, bottom, |s, y| self.voice(s, y));
                s.button("Next", w - 24.0, middle, true, button(true), Some(Act::Step(2)));
            }
            2 => {
                self.title(s, "How shall we talk?", w - 100.0);
                self.roll(s, bottom, |s, y| self.replies(s, y));
                s.button("Next", w - 24.0, middle, true, button(true), Some(Act::Step(3)));
            }
            _ => {
                self.title(s, "Before we begin", w - 100.0);
                self.roll(s, bottom, |s, y| self.to_know(s, y));
                let used = s.button("I understand, start", w - 24.0, middle, true, button(true), Some(Act::Agree));
                s.button("No, thank you", w - 36.0 - used, middle, true, button(false), Some(Act::Quit));
            }
        }
    }

    /// The first thing that anybody sees: who she is, and all who can think for her.
    fn who_thinks(&self, s: &mut Sheet, bottom: f32) {
        List::ALL.into_iter().for_each(|l| self.no_list(l));
        const BEST: [(Company, Glyph); 2] = [(Company::Plan, Glyph::OpenAi), (Company::Claude, Glyph::Claude)];
        let w = self.size().0;
        let wide = (w - 96.0).min(720.0);
        let left = ((w - wide) / 2.0).round();
        let roomy = bottom > 480.0;
        let (mark, large, small, gap) = if roomy { (52.0, 84.0, 48.0, 20.0) } else { (0.0, 64.0, 38.0, 10.0) };
        let title = if roomy { Style::line(28.0).bold() } else { TITLE };
        let lead = "Which AI shall think for me?";
        let head = s.size("H", HEAD).1 + 8.0;
        let high = mark + s.size("H", title).1 + s.size(lead, LABEL).1 + 3.0 * (head + gap) + large + 2.0 * small + if roomy { 14.0 } else { 2.0 };
        let mut y = ((bottom - high) / 2.0).max(10.0);
        if roomy {
            s.put((w / 2.0 - mark * 0.6, y, mark * 1.2, mark), What::Mark(1.0), "Autumn", None);
            y += mark + 10.0;
        }
        y += s.text_mid("Hello, I'm Autumn.", (w / 2.0, y), title, FIRST) + 2.0;
        y += s.text_mid(lead, (w / 2.0, y), LABEL, SECOND) + gap;

        let [online, near] = self.companies().map(|a| a.1);
        let more = online.into_iter().filter(|c| !BEST.iter().any(|b| b.0 == *c)).map(|c| (c, None)).collect();
        let near = near.into_iter().map(|c| (c, None)).collect();
        let best = BEST.map(|(c, g)| (c, Some(g))).to_vec();
        for (name, some, high) in [("Recommended", best, large), ("More", more, small), ("Your own PC or server", near, small)] {
            y += s.head(name, (left, y));
            let one = (wide + AIR) / some.len() as f32 - AIR;
            for (i, (c, sign)) in some.into_iter().enumerate() {
                let note = if sign.is_none() { "" } else if self.way_of(c).signs_in() { "With your plan" } else { "With a key" };
                let used = self.now.as_ref().is_some_and(|n| tile(n.company) == c);
                s.put((left + i as f32 * (one + AIR), y, one, high), What::Tile { sign, note: note.into(), state: used.then_some(Glyph::Check) }, c.name(), Some(Act::Company(c))).on = used;
            }
            y += high + gap;
        }
    }

    /// What is needed before the company on show can think. Everything below it
    /// waits.
    fn on_a_sheet(&self, s: &mut Sheet) {
        let (w, h) = self.size();
        s.put((0.0, 0.0, w, h), What::Veil, "", None);
        let ground = |s: &mut Sheet, wide: f32, high: f32| {
            let a = (((w - wide) / 2.0).round(), ((h - high) / 2.0).round(), wide, high);
            s.put(a, What::Sheet, "", None);
            a
        };
        if !self.greets && !self.view.company.needs_key() {
            // Here, a model has to be chosen as well.
            let a = ground(s, (w - 80.0).min(640.0), (h - 32.0).min(540.0));
            return self.company(s, (a.0 + 28.0, a.1, a.2 - 56.0), a.1 + a.3);
        }
        List::ALL.into_iter().for_each(|l| self.no_list(l));
        let wide = if h > 520.0 { 500.0 } else { 580.0f32.min(w - 80.0) };
        // Only once it has been laid out is it known how high it is.
        let before = s.items.len();
        let put = if self.greets { Self::greeting } else { Self::ask_for_key };
        let high = put(self, s, (0.0, 0.0, wide));
        s.items.truncate(before);
        let a = ground(s, wide, high);
        put(self, s, (a.0, a.1, wide));
    }

    /// Whose plan pays from now on. It is told once, as OpenAI wants it.
    fn greeting(&self, s: &mut Sheet, (left, top, wide): (f32, f32, f32)) -> f32 {
        let (middle, mut y) = (left + wide / 2.0, top + 30.0);
        s.put((middle - 22.0, y, 44.0, 44.0), What::Glyph(Glyph::OpenAi, 44.0, FIRST), "", None);
        y += 44.0 + 14.0;
        y += s.text_mid("You're using your ChatGPT plan", (middle, y), NAME.within(wide - 40.0), FIRST) + 4.0;
        y += s.text_mid("What I do counts toward its limits.", (middle, y), LABEL, SECOND) + 22.0;
        let usage = What::Button { main: false, sign: Some(Glyph::Out) };
        let one = s.button("Manage usage", 0.0, 0.0, false, usage.clone(), None);
        s.items.pop();
        let wide = s.size("Got it", HEAD).0.ceil() + 60.0;
        let x = middle - (one + 10.0 + wide) / 2.0;
        s.put((x, y, one, MAIN), usage, "Manage usage", Some(Act::Usage));
        s.put((x + one + 10.0, y, wide, MAIN), What::Button { main: true, sign: None }, "Got it", Some(Act::GotIt));
        y + MAIN + 28.0 - top
    }

    /// Returns how high it is.
    fn ask_for_key(&self, s: &mut Sheet, (left, top, wide): (f32, f32, f32)) -> f32 {
        let (c, page) = (self.view.company, self.page(self.view.company));
        let roomy = self.size().1 > 520.0;
        let (pad, gap) = if roomy { (26.0, 16.0) } else { (16.0, 8.0) };
        let (x, w) = (left + 28.0, wide - 56.0);
        let mut y = top + pad;
        // Whoever has to sign in first sees nothing but that.
        let invites = c.signs_in() && page.account.is_none();
        if invites {
            y = self.invite(s, (x, y, w)) + 6.0;
            y += s.lines_mid(&self.goes(), (left + wide / 2.0, y), SMALL, w - 40.0) + if roomy { 0.0 } else { 6.0 };
        } else {
            let sign = if c.twin().is_some() || c == Company::Claude { sign_of(c) } else { Glyph::Key };
            s.put((x, y, 40.0, 40.0), What::Glyph(sign, 36.0, FIRST), "", None);
            let one = s.text(&format!("Connect {}", c.name()), (x + 54.0, y - 4.0), NAME.within(w - 54.0), FIRST).1;
            s.text(if c.signs_in() { "You are signed in." } else { "A key is like a password for apps." }, (x + 54.0, y - 4.0 + one), SMALL.within(w - 54.0), SECOND);
            y += 40.0 + gap;
        }

        let saved = page.key.as_ref().filter(|_| !page.change);
        if invites {
        } else if let Some(who) = &page.account {
            let a = s.group((x, y, w), &[Self::MORE])[0];
            self.account(s, a, who);
            y += a.3;
        } else if saved.is_some() {
            let a = s.group((x, y, w), &[52.0])[0];
            self.key(s, a, saved);
            y += 52.0;
        } else {
            let rows = s.group((x, y, w), &[56.0, 52.0]);
            let used = s.button("Get a key", x + w - END, rows[0].1 + 28.0, true, What::Button { main: false, sign: Some(Glyph::Out) }, Some(Act::Page));
            s.label("1. Create a key and copy it", "", rows[0], x + w - END - used);
            let (a, middle) = (rows[1], rows[1].1 + 26.0);
            let name = s.text_in("2.", (x + INSET, a.1, 30.0, a.3), LABEL, FIRST);
            let area = (x + INSET + name + 8.0, middle - 17.0, w - INSET - name - 8.0 - END, 34.0);
            self.field(s, Field::Key, area, "Paste your key here", "Key");
            if self.typed(Field::Key).is_empty() {
                let paste = s.size("Paste", HEAD).0 + 22.0;
                s.put((area.0 + area.2 - paste - 5.0, middle - 12.0, paste, 24.0), What::Button { main: false, sign: None }, "Paste", Some(Act::Paste));
            }
            y += 108.0;
        }
        let words = if c.signs_in() { self.goes() } else { format!("{} {}", c.hint(), self.goes()) };
        y += if invites { 0.0 } else { s.foot(&words, (x, y, w), 3) + gap };

        // What came of it has a line of its own, so that nothing jumps about.
        let style = SMALL.wrapped(w - 28.0, if roomy { 4 } else { 3 });
        let shown = match &page.news {
            _ if invites => None,
            News::Nothing => None,
            News::Busy(t) => Some((What::Busy, t)),
            News::Good(t) => Some((What::Glyph(Glyph::Check, 20.0, FIRST), t)),
            News::Bad(t) => Some((What::Glyph(Glyph::Warning, 20.0, FIRST), t)),
        };
        let line = s.size("H", SMALL).1;
        let high = shown.as_ref().map_or(if invites { 0.0 } else { line }, |n| s.size(n.1, style).1);
        if let Some((sign, words)) = shown {
            let x = x + self.skin.shaken();
            s.put((x, y + (line - 18.0) / 2.0, 18.0, 18.0), sign, "", None);
            s.text(words, (x + 28.0, y), style, FIRST);
        }
        y += high + gap;
        let middle = y + MAIN / 2.0;
        let (plain, mut end) = (What::Button { main: false, sign: None }, x + w);
        let limit = page.at_limit();
        if limit {
            end -= s.button("Manage usage", end, middle, true, What::Button { main: true, sign: Some(Glyph::Out) }, Some(Act::Usage)) + 10.0;
            end -= s.button("Try it", end, middle, true, plain.clone(), Some(Act::Use)) + 10.0;
        } else if !invites {
            end -= s.button("Next", end, middle, true, What::Button { main: true, sign: None }, Some(Act::Use).filter(|_| self.is_ready())) + 10.0;
        }
        s.button("Cancel", end, middle, true, plain.clone(), Some(if page.waits { Act::GiveUp } else { Act::Cancel }));
        if let Some(twin) = c.twin() {
            s.button(if !c.signs_in() { "Use your plan instead" } else if limit { "Use a key" } else { "Use a key instead" }, x, middle, false, plain, Some(Act::Way(twin)));
        }
        y + MAIN + pad - 4.0 - top
    }

    /// What one has to know before she begins.
    fn to_know(&self, s: &mut Sheet, mut y: f32) -> f32 {
        let (x, w) = self.column();
        let sound = "Your voice becomes text on this PC. The sound is not saved, and not sent.";
        let hears = if !self.can_listen {
            format!("Not yet: my language is missing. Until then, press {} and type.", self.hotkey)
        } else if !self.switches[Switch::Listen as usize] {
            format!("Not now: the microphone is off. {sound}")
        } else if self.agreed {
            format!("The microphone is on. {sound}")
        } else {
            format!("The microphone goes on when you click on start. {sound}")
        };
        const GOES: &str = "What I hear, the window in front as text or picture, window names and my notes";
        let thinks = match &self.now {
            Some(m) if m.stays_here() => "It runs on this PC, so everything stays here. Only what I open or look up goes to the web.".into(),
            Some(m) if !m.company.firm().is_empty() => format!("{GOES} go to {}.", m.company.firm()),
            _ => format!("{GOES} go to the model that you choose."),
        };
        let all = [
            (Glyph::Mic, "I listen.", hears.as_str()),
            (Glyph::Chip, "An AI model thinks for me.", &thinks),
            (Glyph::Hand, "I click and type for you.", "I ask before I send, delete, buy or install something. An AI can be wrong, so keep an eye on me. Esc stops me."),
        ];
        let style = SMALL.wrapped(w - INSET - 52.0 - INSET, 4);
        let highs = all.map(|(_, name, words)| s.size(name, STRONG).1 + 2.0 + s.size(words, style).1 + 32.0);
        let rows = s.group((x, y, w), &highs);
        for ((sign, name, words), a) in all.into_iter().zip(rows) {
            s.put((x + INSET, a.1 + 16.0, 28.0, 28.0), What::Glyph(sign, 28.0, FIRST), "", None);
            let one = s.text(name, (x + INSET + 48.0, a.1 + 15.0), STRONG, FIRST).1;
            s.text(words, (x + INSET + 48.0, a.1 + 17.0 + one), style, SECOND);
        }
        y += highs.iter().sum::<f32>() + GAP;
        let end = s.link("rahulsehjal.com", x + w - END + 6.0, y + 9.0, Act::Site);
        s.text_in(&format!("Autumn is made by {MAKER}."), (x + INSET, y, w - INSET - end - 20.0, 18.0), SMALL, SECOND);
        y + 20.0
    }
}
