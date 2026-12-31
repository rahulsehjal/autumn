//! Turns the shapes Claude asks for into paths for the mouse.
use anyhow::{Result, ensure};
use serde::Deserialize;
use windows::Win32::Foundation::RECT;

/// Claude draws on a page this many units wide, whatever the real canvas is.
pub const WIDTH: f64 = 1000.0;

/// The colours that Paint has under these names.
pub const COLOURS: [&str; 20] = [
    "Black", "Gray", "Dark red", "Red", "Orange", "Yellow", "Green", "Turquoise", "Indigo", "Purple", "White", "Light gray", "Brown", "Rose", "Gold", "Light yellow",
    "Lime", "Light turquoise", "Blue-gray", "Lavender",
];

/// All positions are in page units, from the top-left corner.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shape {
    /// Straight lines from point to point.
    Line(Vec<[f64; 2]>),
    /// A smooth curve through the points.
    Curve(Vec<[f64; 2]>),
    /// Left, top, right, bottom.
    Rect([f64; 4]),
    Oval([f64; 4]),
    /// A single click, for example to fill a shape.
    Dot([f64; 2]),
    /// Something that Autumn knows by heart, such as "a red house", in this box.
    Known { of: String, at: [f64; 4] },
}

impl Shape {
    /// The points to visit. A single point means a click.
    pub fn path(&self) -> Result<Vec<[f64; 2]>> {
        let path = match self {
            Shape::Line(p) => p.clone(),
            Shape::Curve(p) => smooth(p),
            Shape::Rect([l, t, r, b]) => vec![[*l, *t], [*r, *t], [*r, *b], [*l, *b], [*l, *t]],
            Shape::Oval([l, t, r, b]) => {
                let (cx, cy, rx, ry) = ((l + r) / 2.0, (t + b) / 2.0, (r - l) / 2.0, (b - t) / 2.0);
                // A little more than one turn, so that no gap is left to leak paint.
                (0..=100)
                    .map(|i| (i as f64 / 96.0 * 360.0 - 90.0).to_radians())
                    .map(|a| [cx + rx * a.cos(), cy + ry * a.sin()])
                    .collect()
            }
            Shape::Dot(p) => return Ok(vec![*p]),
            Shape::Known { at: [l, t, r, b], .. } => vec![[*l, *t], [*r, *b]],
        };
        ensure!(path.len() >= 2, "a drawn shape needs at least two points");
        ensure!(path.iter().flatten().all(|v| v.is_finite()), "a drawn shape has an impossible position");
        Ok(path)
    }

    pub fn name(&self) -> &'static str {
        match self {
            Shape::Line(_) => "a line",
            Shape::Curve(_) => "a curve",
            Shape::Rect(_) => "a rectangle",
            Shape::Oval(_) => "an oval",
            Shape::Dot(_) => "a dot",
            Shape::Known { .. } => "something known by heart",
        }
    }
}

/// A curve through every point. A point that stands twice in a row is a corner.
fn smooth(p: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut out: Vec<[f64; 2]> = p.first().copied().into_iter().collect();
    // Corners cut the curve into pieces that are smooth by themselves.
    for part in p.chunk_by(|a, b| a != b).scan(None, |last: &mut Option<[f64; 2]>, part| {
        let from = last.replace(part[part.len() - 1]);
        Some(from.filter(|f| *f != part[0]).into_iter().chain(part.iter().copied()).collect::<Vec<_>>())
    }) {
        out.extend(piece(&part).into_iter().skip(1));
    }
    out
}

/// A Catmull-Rom curve. The time between two points grows with the root of
/// their distance: that makes no loops where points are close together.
fn piece(p: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let n = p.len();
    if n < 3 {
        return p.to_vec();
    }
    let closed = n > 3 && p[0] == p[n - 1];
    let time = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).hypot(a[1] - b[1]).max(1e-6).sqrt();
    let mut out = vec![p[0]];
    for i in 0..n - 1 {
        let (b, c) = (p[i], p[i + 1]);
        let a = if closed { Some(p[(i + n - 2) % (n - 1)]) } else { i.checked_sub(1).map(|i| p[i]) };
        let d = if closed { Some(p[(i + 2) % (n - 1)]) } else { p.get(i + 2).copied() };
        let long = time(b, c);
        let slope = |k: usize, u: [f64; 2], v: [f64; 2], w: [f64; 2]| {
            let (x, y) = (time(u, v), time(v, w));
            (v[k] - u[k]) / x - (w[k] - u[k]) / (x + y) + (w[k] - v[k]) / y
        };
        // At an open end it goes on like a parabola, so that three points make an arc.
        let ends = |k: usize| {
            let (from, to) = (a.map(|a| slope(k, a, b, c)), d.map(|d| slope(k, b, c, d)));
            let other = |s: f64| 2.0 * (c[k] - b[k]) / long - s;
            let (from, to) = (from.or(to.map(other)).unwrap_or(0.0), to.or(from.map(other)).unwrap_or(0.0));
            (from * long, to * long)
        };
        let ends = [ends(0), ends(1)];
        let steps = ((b[0] - c[0]).hypot(b[1] - c[1]) / 6.0).clamp(4.0, 24.0) as usize;
        for s in 1..steps {
            let t = s as f64 / steps as f64;
            let (t2, t3) = (t * t, t * t * t);
            let at = |k: usize| (2.0 * t3 - 3.0 * t2 + 1.0) * b[k] + (t3 - 2.0 * t2 + t) * ends[k].0 + (3.0 * t2 - 2.0 * t3) * c[k] + (t3 - t2) * ends[k].1;
            out.push([at(0), at(1)]);
        }
        out.push(c);
    }
    out
}

/// How page units map to the screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Page {
    /// Height in units; the width is always `WIDTH`.
    pub height: f64,
}

impl Page {
    /// A page with the same proportions as this part of the screen.
    pub fn of(area: &RECT) -> Self {
        let (w, h) = (f64::from(area.right - area.left), f64::from(area.bottom - area.top));
        Self { height: (WIDTH * h / w.max(1.0)).round() }
    }

    /// A picture of the page with one pixel per unit.
    pub fn sketch(self, p: &image::RgbImage) -> Result<image::RgbImage> {
        let size = (WIDTH as u32, self.height.clamp(1.0, 2.0 * WIDTH) as u32);
        Ok(image::imageops::resize(p, size.0, size.1, image::imageops::FilterType::Triangle))
    }

    /// Place the page inside `area` without stretching it. Positions outside
    /// the page are moved to its edge, so a stroke can never leave the canvas.
    pub fn to_screen(self, area: &RECT, [x, y]: [f64; 2]) -> (i32, i32) {
        let (w, h) = (f64::from(area.right - area.left - 1), f64::from(area.bottom - area.top - 1));
        let scale = (w / WIDTH).min(h / self.height.max(1.0));
        let left = f64::from(area.left) + (w - WIDTH * scale) / 2.0;
        let top = f64::from(area.top) + (h - self.height * scale) / 2.0;
        (
            (left + x.clamp(0.0, WIDTH) * scale).round() as i32,
            (top + y.clamp(0.0, self.height) * scale).round() as i32,
        )
    }
}

/// Points along the path no more than `step` pixels apart. Every corner stays.
pub fn walk(corners: &[(i32, i32)], step: f64) -> Vec<(i32, i32)> {
    let mut out: Vec<(i32, i32)> = corners.first().copied().into_iter().collect();
    for w in corners.windows(2) {
        let (a, b) = (w[0], w[1]);
        let (dx, dy) = (f64::from(b.0 - a.0), f64::from(b.1 - a.1));
        let n = (dx.hypot(dy) / step).ceil().max(1.0) as i32;
        for i in 1..=n {
            let t = f64::from(i) / f64::from(n);
            let p = (a.0 + (dx * t).round() as i32, a.1 + (dy * t).round() as i32);
            if out.last() != Some(&p) {
                out.push(p);
            }
        }
    }
    out
}

/// The same line with as few points as it needs: none is more than `slack`
/// pixels away from what is left. Every point costs time in Paint.
pub fn thin(points: &[(i32, i32)], slack: f64) -> Vec<(i32, i32)> {
    let [first, .., last] = points else { return points.to_vec() };
    let (dx, dy) = (f64::from(last.0 - first.0), f64::from(last.1 - first.1));
    let long = dx.hypot(dy);
    let away = |p: &(i32, i32)| {
        let (x, y) = (f64::from(p.0 - first.0), f64::from(p.1 - first.1));
        // A line back to its start has no direction.
        if long < 1.0 { x.hypot(y) } else { (x * dy - y * dx).abs().max(-(x * dx + y * dy)).max((x - dx) * dx + (y - dy) * dy) / long }
    };
    let (at, most) = points.iter().map(away).enumerate().fold((0, slack), |m, p| if p.1 > m.1 { p } else { m });
    if at == 0 || at == points.len() - 1 || most <= slack {
        return vec![*first, *last];
    }
    let mut out = thin(&points[..=at], slack);
    out.pop();
    out.extend(thin(&points[at..], slack));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: RECT = RECT { left: 100, top: 50, right: 2101, bottom: 1051 };

    #[test]
    fn page_keeps_proportions_and_stays_inside() {
        let p = Page::of(&AREA);
        assert_eq!(p.height, 500.0);
        assert_eq!(p.to_screen(&AREA, [0.0, 0.0]), (100, 50));
        assert_eq!(p.to_screen(&AREA, [1000.0, 500.0]), (2100, 1050));
        assert_eq!(p.to_screen(&AREA, [-900.0, 9999.0]), (100, 1050));
        // A page planned before the canvas was known is centred, not stretched.
        let square = Page { height: 1000.0 };
        assert_eq!(square.to_screen(&AREA, [0.0, 0.0]), (600, 50));
        assert_eq!(square.to_screen(&AREA, [1000.0, 1000.0]), (1600, 1050));
    }

    #[test]
    fn shapes_close_and_curves_pass_through_their_points() {
        let r = Shape::Rect([1.0, 2.0, 3.0, 4.0]).path().unwrap();
        assert_eq!((r.len(), r[0]), (5, r[4]));
        let o = Shape::Oval([0.0, 0.0, 10.0, 20.0]).path().unwrap();
        assert!((o[0][0] - 5.0).abs() < 1e-9 && o[0][1].abs() < 1e-9);
        assert!((o[96][0] - o[0][0]).abs() < 1e-9 && o.len() == 101);
        let pts = [[0.0, 0.0], [10.0, 5.0], [20.0, 0.0]];
        let c = Shape::Curve(pts.to_vec()).path().unwrap();
        assert_eq!((c[0], c[4], c[8]), (pts[0], pts[1], pts[2]));
        // Three points make an arc, not a tent.
        assert!((c[2][1] - 3.75).abs() < 0.1, "{c:?}");
    }

    #[test]
    fn a_point_that_stands_twice_is_a_corner() {
        let (a, b, c) = ([0.0, 0.0], [100.0, 0.0], [100.0, 100.0]);
        let sides = Shape::Curve(vec![a, a, b, b, c, c, a, a]).path().unwrap();
        // The sides stay straight, and it goes round once.
        assert!(sides.iter().all(|p| p[1] == 0.0 || p[0] == 100.0 || (p[0] - p[1]).abs() < 1e-9), "{sides:?}");
        assert!((sides.windows(2).map(|w| (w[0][0] - w[1][0]).hypot(w[0][1] - w[1][1])).sum::<f64>() - 341.4).abs() < 0.1);
        assert_eq!(Shape::Curve(vec![a, a, b]).path().unwrap(), vec![a, b]);
        assert!(Shape::Curve(vec![a, a]).path().is_err());
    }

    #[test]
    fn thinning_keeps_the_form() {
        assert_eq!(thin(&[(0, 0), (10, 0), (20, 0), (20, 9), (20, 30)], 0.6), vec![(0, 0), (20, 0), (20, 30)]);
        // There and back again: the turning point stays.
        assert_eq!(thin(&[(0, 0), (50, 0), (90, 0), (30, 0)], 0.6), vec![(0, 0), (90, 0), (30, 0)]);
        assert_eq!(thin(&[(5, 5)], 0.6), vec![(5, 5)]);
        let circle: Vec<_> = Shape::Oval([0.0, 0.0, 60.0, 60.0]).path().unwrap().iter().map(|p| (p[0].round() as i32, p[1].round() as i32)).collect();
        let few = thin(&circle, 0.8);
        assert!(few.len() < 24 && few.len() > 12 && few.first() == circle.first() && few.last() == circle.last(), "{}", few.len());
    }

    #[test]
    fn useless_shapes_are_refused() {
        assert!(Shape::Line(vec![[1.0, 1.0]]).path().is_err());
        assert!(Shape::Curve(vec![]).path().is_err());
        assert!(Shape::Line(vec![[f64::NAN, 1.0], [2.0, 2.0]]).path().is_err());
    }

    #[test]
    fn a_known_drawing_takes_a_box() {
        let tree: Shape = serde_json::from_str(r#"{"known":{"of":"a green tree","at":[100,50,400,300]}}"#).unwrap();
        assert_eq!(tree, Shape::Known { of: "a green tree".into(), at: [100.0, 50.0, 400.0, 300.0] });
        assert_eq!(tree.path().unwrap(), [[100.0, 50.0], [400.0, 300.0]]);
    }

    #[test]
    fn walking_keeps_corners() {
        let w = walk(&[(0, 0), (100, 0), (100, 30)], 40.0);
        assert_eq!(w, vec![(0, 0), (33, 0), (67, 0), (100, 0), (100, 30)]);
        assert_eq!(walk(&[(5, 5), (5, 5)], 10.0), vec![(5, 5)]);
    }
}
