//! The menu at the clock and at her own sign.
use super::parts::{AROUND, HEAD, INSET, On, SEGMENTS, Sheet, Skin, Touch, What};
use super::{Act, Item, Switch, Tab};
use crate::glyph::Glyph;
use crate::store::Replies;
use crate::theme::{Look, SECOND};
use anyhow::Result;

const WIDE: f32 = 292.0;
const ROW: f32 = 34.0;
const AIR: f32 = 6.0;

/// What has to be known for it.
#[derive(Clone, Debug)]
pub struct Now {
    pub can_listen: bool,
    pub listens: bool,
    pub replies: Replies,
    /// She has a voice.
    pub can_speak: bool,
    /// She is working on something.
    pub busy: bool,
    pub hotkey: String,
    pub look: Look,
}

pub struct Menu {
    pub items: Vec<Item>,
    /// Where the mouse or the keyboard is. There is only one such place.
    pub at: Option<Act>,
    pub pressed: Option<Act>,
    skin: Skin,
}

impl Menu {
    pub fn new(scale: f32, now: &Now) -> Result<Self> {
        let mut skin = Skin::new(scale, (WIDE, WIDE), 12.0)?;
        skin.tone = now.look.tone();
        let mut s = Sheet { p: &skin.painter, items: Vec::new(), clip: None };
        let high = fill(&mut s, now);
        let items = s.items;
        skin.fit(scale, (WIDE, high));
        Ok(Self { items, at: None, pressed: None, skin })
    }

    /// The size of the picture in points, with the shadow, which is so wide.
    pub fn points(&self) -> (usize, usize) {
        self.skin.points()
    }

    pub fn around(&self) -> i32 {
        (AROUND * self.skin.scale).round() as i32
    }

    /// Where something is in the picture, and whether it can be seen.
    pub fn spot(&self, i: &Item) -> ((i32, i32, i32, i32), bool) {
        self.skin.spot(i)
    }

    /// This is the menu, and not only its shadow.
    pub fn has(&self, x: i32, y: i32) -> bool {
        let ((x, y), (w, h)) = (self.skin.place(x, y), self.skin.size);
        super::has(&(0.0, 0.0, w, h), x, y)
    }

    pub fn act_at(&self, x: i32, y: i32) -> Option<Act> {
        let (x, y) = self.skin.place(x, y);
        self.items.iter().rev().find(|i| i.act.is_some() && i.has(x, y))?.act.clone()
    }

    /// Something else is under the mouse. False if it is still the same.
    pub fn touch(&mut self, act: Option<Act>) -> bool {
        let new = self.at != act;
        self.skin.stale |= new;
        self.at = act;
        for i in &mut self.items {
            if matches!(i.what, What::Row { .. }) {
                i.on = i.act.is_some() && i.act == self.at;
            }
        }
        new
    }

    /// An arrow key was pressed, or Home and End. The three ways to answer are
    /// beside each other.
    pub fn arrow(&mut self, side: bool, back: bool) {
        let is_answer = |a: &Act| matches!(a, Act::Replies(_));
        let all: Vec<Act> = self.items.iter().filter_map(|i| i.act.clone()).collect();
        let on = self.items.iter().find(|i| i.on && i.act.as_ref().is_some_and(is_answer)).and_then(|i| i.act.clone());
        let row: Vec<Act> = if side { all.into_iter().filter(is_answer).collect() } else { all.into_iter().filter(|a| !is_answer(a) || Some(a) == on.as_ref()).collect() };
        // From another of the three, one goes on as from the chosen one.
        let now = self.at.clone().map(|a| if !side && is_answer(&a) { on.clone().unwrap_or(a) } else { a });
        if side && !now.as_ref().is_some_and(is_answer) {
            return;
        }
        let n = row.len();
        let to = match now.and_then(|a| row.iter().position(|r| *r == a)) {
            Some(i) if side => if back { i.saturating_sub(1) } else { (i + 1).min(n - 1) },
            Some(i) => if back { (i + n - 1) % n } else { (i + 1) % n },
            None => if back { n - 1 } else { 0 },
        };
        self.touch(row.get(to).cloned());
    }

    /// She answers in another way, and the menu stays open to show it.
    pub fn choose(&mut self, r: Replies) {
        let area = self.items.iter().find(|i| i.act == Some(Act::Replies(r))).map(|i| i.area);
        for i in &mut self.items {
            match &i.what {
                What::Segment => i.on = i.act == Some(Act::Replies(r)),
                What::Thumb { .. } => i.area = area.unwrap_or(i.area),
                _ => {}
            }
        }
    }

    /// Go on by so many seconds. True while something moves.
    pub fn go_on(&mut self, passed: f32) -> bool {
        let answer = self.at.as_ref().filter(|a| matches!(a, Act::Replies(_)));
        self.skin.go_on(&self.items, &Touch { hover: answer, pressed: self.pressed.as_ref(), focus: None }, passed.min(0.1))
    }

    pub fn paint(&mut self, out: &mut [u32], stride: usize) -> Result<()> {
        self.skin.paint(&self.items, &Touch { hover: self.at.as_ref(), pressed: self.pressed.as_ref(), focus: None }, out, stride)
    }
}

/// Everything in its place. Returns how high it is.
fn fill(s: &mut Sheet, now: &Now) -> f32 {
    let mut y = AIR;
    let row = |s: &mut Sheet, y: &mut f32, sign: Glyph, name: &str, note: &str, act: Option<Act>| {
        s.put((AIR, *y, WIDE - 2.0 * AIR, ROW), What::Row { lead: Some(sign), note: note.into(), sign: None, on: On::Menu }, name, act);
        *y += ROW;
    };
    let line = |s: &mut Sheet, y: &mut f32| {
        s.put((INSET, *y + 4.0, WIDE - 2.0 * INSET, 1.0), What::Line, "", None);
        *y += 9.0;
    };
    let (sign, name) = if now.listens { (Glyph::MicOff, "Pause listening") } else { (Glyph::Mic, "Listen") };
    row(s, &mut y, sign, name, if now.can_listen { "" } else { "no speech model" }, Some(Act::Switch(Switch::Listen)).filter(|_| now.can_listen));
    if now.busy {
        row(s, &mut y, Glyph::Stop, "Stop the current task", "Esc", Some(Act::Stop));
    } else {
        row(s, &mut y, Glyph::Keyboard, "Type a request", &now.hotkey, Some(Act::Open));
    }
    row(s, &mut y, Glyph::Plus, "Start a new conversation", "", Some(Act::Forget).filter(|_| !now.busy));
    line(s, &mut y);
    if now.can_speak {
        s.text_in("Answer with", (AIR + 12.0, y, WIDE, 26.0), HEAD, SECOND);
        y += 28.0;
        let all = [("Voice", Replies::Voice), ("Text", Replies::Text), ("Both", Replies::Both)].map(|(n, r)| (n, Act::Replies(r), r == now.replies));
        s.segments_in(&all, (AIR + 8.0, y, WIDE - 2.0 * AIR - 16.0, SEGMENTS));
        y += SEGMENTS + 6.0;
        line(s, &mut y);
    }
    row(s, &mut y, Glyph::Clock, "History", "", Some(Act::Tab(Tab::Past)));
    row(s, &mut y, Glyph::Gear, "Settings\u{2026}", "", Some(Act::Settings));
    line(s, &mut y);
    row(s, &mut y, Glyph::Close, "Quit Autumn", "", Some(Act::Quit));
    y + AIR
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now() -> Now {
        Now { can_listen: true, listens: true, replies: Replies::Both, can_speak: true, busy: false, hotkey: "Ctrl+Shift+Space".into(), look: Look::Dark }
    }

    #[test]
    fn everything_in_the_menu_can_be_reached() {
        for (can_listen, can_speak, busy) in [(true, true, false), (false, false, true), (true, true, true), (false, true, false)] {
            let mut m = Menu::new(1.0, &Now { can_listen, can_speak, busy, ..now() }).unwrap();
            let all: Vec<_> = m.items.iter().filter(|i| i.is_solid()).collect();
            for (n, a) in all.iter().enumerate() {
                let (x, y, w, h) = a.area;
                assert!(x >= AIR && x + w <= WIDE - AIR + 0.1 && y >= AIR && y + h <= m.skin.size.1 - AIR + 0.1, "{a:?}");
                assert!(all[n + 1..].iter().all(|b| x + w <= b.area.0 + 0.1 || b.area.0 + b.area.2 <= x + 0.1 || y + h <= b.area.1 + 0.1 || b.area.1 + b.area.3 <= y + 0.1), "{a:?}");
            }
            let acts: Vec<Act> = m.items.iter().filter_map(|i| i.act.clone()).collect();
            let mut seen = Vec::new();
            for _ in 0..acts.len() {
                m.arrow(false, false);
                seen.extend(m.at.clone());
            }
            assert!(acts.iter().all(|a| seen.contains(a) || matches!(a, Act::Replies(_))), "{seen:?}");
            assert!(seen.contains(&Act::Quit) && seen.contains(&Act::Stop) == busy && seen.contains(&Act::Forget) != busy && seen.contains(&Act::Replies(Replies::Both)) == can_speak);
        }
    }

    #[test]
    fn the_ways_to_answer_are_beside_each_other() {
        let mut m = Menu::new(1.5, &now()).unwrap();
        m.touch(Some(Act::Replies(Replies::Both)));
        m.arrow(true, true);
        assert_eq!(m.at, Some(Act::Replies(Replies::Text)));
        m.choose(Replies::Text);
        assert_eq!(m.items.iter().filter(|i| i.on).map(|i| i.name.as_str()).collect::<Vec<_>>(), ["Text"]);
        m.arrow(false, true);
        assert_eq!(m.at, Some(Act::Forget));
        m.arrow(true, false);
        assert_eq!(m.at, Some(Act::Forget));
        let (w, h) = m.points();
        let mut out = vec![0; w * h];
        assert!((0..60).any(|_| !m.go_on(0.05)));
        m.paint(&mut out, w).unwrap();
        assert!(out[(h / 2) * w + w / 2] >> 24 == 255 && out[0] == 0);
    }
}
