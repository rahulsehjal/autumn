//! Reads the icons of Reicon (<https://reicon.dev>, MIT License), which lie as SVG
//! paths in `assets/reicon.txt`. Each fills a box of 24 by 24.
use crate::glyph::Glyph;
use crate::mark::Go;
use std::sync::LazyLock;

/// A sign is one or more of these, and all that they cover is its shape.
#[derive(Debug, PartialEq)]
pub struct Part {
    pub rule: Rule,
    pub lines: Vec<Go>,
}

/// The lines go around what is painted. What of it is a hole?
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Rule {
    /// What is enclosed twice.
    EvenOdd,
    /// What is enclosed a second time the other way round.
    Winding,
    /// Nothing: the lines themselves are painted, with round ends.
    Line,
}

/// How wide the strokes of all these icons look in their box.
pub const WIDE: f32 = 1.5;

/// The parts of a sign.
pub fn parts(g: Glyph) -> &'static [Part] {
    static ALL: LazyLock<Vec<Vec<Part>>> = LazyLock::new(|| {
        let find = |g: Glyph| icons().find(|i| i.0 == format!("{g:?}")).and_then(|i| read(i.1)).unwrap_or_default();
        Glyph::ALL.into_iter().map(find).collect()
    });
    &ALL[g as usize]
}

/// What Autumn calls them, and the lines about them.
fn icons() -> impl Iterator<Item = (&'static str, &'static str)> {
    include_str!("../assets/reicon.txt").split("\n= ").skip(1).filter_map(|i| i.split_once(' '))
}

/// The first line has the name at Reicon, and how much larger and further on the icon
/// has to be, if it was not drawn in a box of 24. Each of the others is a path.
fn read(icon: &str) -> Option<Vec<Part>> {
    let mut lines = icon.lines();
    let mut moved = lines.next()?.split_whitespace().skip(1).map(|n| n.parse::<f32>().ok());
    let (size, x, y) = (moved.next().unwrap_or(Some(1.0))?, moved.next().unwrap_or(Some(0.0))?, moved.next().unwrap_or(Some(0.0))?);
    let part = |line: &str| {
        let (rule, path) = line.split_once(' ')?;
        let rule = match rule {
            "evenodd" => Rule::EvenOdd,
            "nonzero" => Rule::Winding,
            "line" => Rule::Line,
            _ => return None,
        };
        let at = |p: (f32, f32)| (x + p.0 * size, y + p.1 * size);
        let lines = path_of(path)?.into_iter().map(|l| match l {
            Go::Start(a, b) => { let p = at((a, b)); Go::Start(p.0, p.1) }
            Go::Line(a, b) => { let p = at((a, b)); Go::Line(p.0, p.1) }
            Go::Arc { to, radius, right, large } => Go::Arc { to: at(to), radius: radius * size, right, large },
            Go::Curve { one, two, to } => Go::Curve { one: at(one), two: at(two), to: at(to) },
            Go::Close => Go::Close,
        });
        Some(Part { rule, lines: lines.collect() })
    };
    lines.filter(|l| !l.is_empty()).map(part).collect()
}

/// The numbers of a path. They may touch each other, as in "0.5.5" and "1-2".
struct Numbers<'a>(&'a [u8]);

impl Numbers<'_> {
    /// The next sign that is not a gap.
    fn next(&mut self) -> Option<u8> {
        while let [b' ' | b',' | b'\t' | b'\n' | b'\r', rest @ ..] = self.0 {
            self.0 = rest;
        }
        self.0.first().copied()
    }

    fn one(&mut self) -> Option<f32> {
        self.next()?;
        let (mut dot, mut power) = (false, false);
        let mut more = |(i, c): (usize, &u8)| match c {
            b'0'..=b'9' => true,
            b'-' | b'+' => i == 0 || matches!(self.0[i - 1], b'e' | b'E'),
            b'.' if !dot && !power => { dot = true; true }
            b'e' | b'E' if !power => { power = true; true }
            _ => false,
        };
        let long = self.0.iter().enumerate().take_while(|c| more((c.0, c.1))).count();
        let (number, rest) = self.0.split_at(long);
        self.0 = rest;
        std::str::from_utf8(number).ok()?.parse().ok()
    }

    fn two(&mut self) -> Option<(f32, f32)> {
        Some((self.one()?, self.one()?))
    }

    /// Yes or no in an arc. It is one digit, and the next number may touch it.
    fn flag(&mut self) -> Option<bool> {
        let c = self.next()?;
        self.0 = &self.0[1..];
        matches!(c, b'0' | b'1').then_some(c == b'1')
    }
}

/// The path of an SVG picture. None if there is something in it that is not known here.
pub fn path_of(path: &str) -> Option<Vec<Go>> {
    let mut n = Numbers(path.trim().as_bytes());
    let mut all = Vec::new();
    // Where the pen is, where its line has begun, and from where the last curve came in.
    let (mut at, mut first, mut bend) = ((0.0, 0.0), (0.0, 0.0), None);
    let (mut what, mut open) = (0u8, false);
    while let Some(c) = n.next() {
        if c.is_ascii_alphabetic() {
            what = c;
            n.0 = &n.0[1..];
        }
        let from = if what.is_ascii_lowercase() { at } else { (0.0, 0.0) };
        let on = |p: (f32, f32)| (from.0 + p.0, from.1 + p.1);
        let kind = what.to_ascii_uppercase();
        if kind == b'M' {
            at = on(n.two()?);
            first = at;
            all.push(Go::Start(at.0, at.1));
            // More places after the first one are lines.
            (what, open, bend) = (if what == b'M' { b'L' } else { b'l' }, true, None);
            continue;
        }
        if kind == b'Z' {
            all.push(Go::Close);
            (at, what, open, bend) = (first, 0, false, None);
            continue;
        }
        if !open {
            all.push(Go::Start(at.0, at.1));
            open = true;
        }
        let before = at;
        let mirrored = |b: Option<(f32, f32)>| b.map_or(before, |b| (2.0 * before.0 - b.0, 2.0 * before.1 - b.1));
        let mut next = None;
        match kind {
            b'L' | b'H' | b'V' => {
                at = match kind {
                    b'L' => on(n.two()?),
                    b'H' => (from.0 + n.one()?, at.1),
                    _ => (at.0, from.1 + n.one()?),
                };
                all.push(Go::Line(at.0, at.1));
            }
            b'C' | b'S' => {
                let one = if kind == b'C' { on(n.two()?) } else { mirrored(bend) };
                let two = on(n.two()?);
                at = on(n.two()?);
                next = Some(two);
                all.push(Go::Curve { one, two, to: at });
            }
            b'Q' => {
                let mid = on(n.two()?);
                at = on(n.two()?);
                let near = |p: (f32, f32)| (p.0 + (mid.0 - p.0) * 2.0 / 3.0, p.1 + (mid.1 - p.1) * 2.0 / 3.0);
                all.push(Go::Curve { one: near(before), two: near(at), to: at });
            }
            b'A' => {
                let (radius, high) = n.two()?;
                let (_turn, large, right) = (n.one()?, n.flag()?, n.flag()?);
                at = on(n.two()?);
                // Only parts of circles, and not of ellipses.
                if radius != high {
                    return None;
                }
                all.push(Go::Arc { to: at, radius, right, large });
            }
            _ => return None,
        }
        bend = next;
    }
    Some(all)
}

#[cfg(test)]
mod tests {
    use super::*;
    use Go::{Close, Line, Start};

    fn curve(one: (f32, f32), two: (f32, f32), to: (f32, f32)) -> Go {
        Go::Curve { one, two, to }
    }

    #[test]
    fn reads_the_paths_of_svg_pictures() {
        let arc = |to, radius, right, large| Go::Arc { to, radius, right, large };
        let all: [(&str, Vec<Go>); 16] = [
            ("M1 2L3 4Z", vec![Start(1.0, 2.0), Line(3.0, 4.0), Close]),
            // More places after the first one are lines.
            ("M1,2 3,4", vec![Start(1.0, 2.0), Line(3.0, 4.0)]),
            ("m1 2 3 4-1-1", vec![Start(1.0, 2.0), Line(4.0, 6.0), Line(3.0, 5.0)]),
            // Numbers that touch each other.
            ("M.5.5L1-2-.5+3", vec![Start(0.5, 0.5), Line(1.0, -2.0), Line(-0.5, 3.0)]),
            ("M1e1-2E-1", vec![Start(10.0, -0.2)]),
            ("M1 2H5V6h-1v-1 2", vec![Start(1.0, 2.0), Line(5.0, 2.0), Line(5.0, 6.0), Line(4.0, 6.0), Line(4.0, 5.0), Line(4.0, 7.0)]),
            // After its end, a line goes on from where it has begun.
            ("m2 2h4v4zm1 1h1z", vec![Start(2.0, 2.0), Line(6.0, 2.0), Line(6.0, 6.0), Close, Start(3.0, 3.0), Line(4.0, 3.0), Close]),
            ("M2 2h4zv5", vec![Start(2.0, 2.0), Line(6.0, 2.0), Close, Start(2.0, 2.0), Line(2.0, 7.0)]),
            ("M1 1C2 2 3 3 4 1", vec![Start(1.0, 1.0), curve((2.0, 2.0), (3.0, 3.0), (4.0, 1.0))]),
            ("M1 1c1 1 2 2 3 0 1 1 2 2 3 0", vec![Start(1.0, 1.0), curve((2.0, 2.0), (3.0, 3.0), (4.0, 1.0)), curve((5.0, 2.0), (6.0, 3.0), (7.0, 1.0))]),
            // It leaves as the one before came in, or else from where it is.
            ("M1 1C2 2 3 3 4 1S6 0 7 1", vec![Start(1.0, 1.0), curve((2.0, 2.0), (3.0, 3.0), (4.0, 1.0)), curve((5.0, -1.0), (6.0, 0.0), (7.0, 1.0))]),
            ("M1 1s1 2 3 3", vec![Start(1.0, 1.0), curve((1.0, 1.0), (2.0, 3.0), (4.0, 4.0))]),
            ("M0 0Q3 3 6 0", vec![Start(0.0, 0.0), curve((2.0, 2.0), (4.0, 2.0), (6.0, 0.0))]),
            ("M1 1q3 3 6 0", vec![Start(1.0, 1.0), curve((3.0, 3.0), (5.0, 3.0), (7.0, 1.0))]),
            ("M2 2A3 3 0 1 0 5 5", vec![Start(2.0, 2.0), arc((5.0, 5.0), 3.0, false, true)]),
            // Its two flags may touch what comes next.
            ("M2 2a.5.5 0 01.5.5.5.5 0 10-1-1", vec![Start(2.0, 2.0), arc((2.5, 2.5), 0.5, true, false), arc((1.5, 1.5), 0.5, false, true)]),
        ];
        for (path, lines) in all {
            assert_eq!(path_of(path), Some(lines), "{path}");
        }
        for wrong in ["M1", "M1 2L", "1 2", "M1 2T3 4", "M1 2A3 4 0 0 0 5 5", "M1 2A3 3 0 2 0 5 5", "M1 2Z3 4", "M1 2Lx 3", "M1 2\u{e4}"] {
            assert_eq!(path_of(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn every_sign_has_its_icon_and_every_icon_its_sign() {
        for (i, g) in Glyph::ALL.into_iter().enumerate() {
            assert_eq!(g as usize, i, "{g:?}");
            assert!(!parts(g).is_empty() && parts(g).iter().all(|p| matches!(p.lines[0], Start(..)) && p.lines.len() > 1), "{g:?}");
        }
        let named: Vec<&str> = icons().map(|i| i.0).collect();
        assert_eq!(named, Glyph::ALL.map(|g| format!("{g:?}")));
        assert!(icons().all(|i| read(i.1).is_some()));
        assert_eq!(read("Some.Outline 0.5 6 1\nnonzero M2 2H4a1 1 0 0 1 1 1\n").unwrap(), [Part { rule: Rule::Winding, lines: vec![Start(7.0, 2.0), Line(8.0, 2.0), Go::Arc { to: (8.5, 2.5), radius: 0.5, right: true, large: false }] }]);
        assert_eq!(read("Some.Outline\nline M2 2L4 4\n").unwrap(), [Part { rule: Rule::Line, lines: vec![Start(2.0, 2.0), Line(4.0, 4.0)] }]);
        assert_eq!((read("Some.Outline\nother M1 1"), read("Some.Outline 1 x\n")), (None, None));
    }
}
