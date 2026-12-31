//! Autumn's sign: an A made of three equal circles, with a round hole and a
//! notch in its foot. The logo, her pointer and what sits in the capsule are all
//! this one shape.

/// The sign is 1 high and this wide, and its middle is at (0, 0).
pub const WIDE: f32 = 2.0 * (SIDE + ROUND);
/// The middle of the hole, and how large it is.
pub const HOLE: (f32, f32) = (0.0, -0.1033);
pub const HOLE_RADIUS: f32 = 0.1885;
/// The tip, where a pointer touches things.
pub const TIP: (f32, f32) = (0.0, -0.5);

/// The radius of the three circles, and where the two lower ones are.
const ROUND: f32 = 0.2161;
const SIDE: f32 = 0.3546;
const LOW: f32 = 0.5 - ROUND;
/// The circle that has bitten the notch out of the foot.
const BITE: (f32, f32) = (0.0, 0.6074);
const BITE_RADIUS: f32 = 0.2151;

/// The places where the lines of the right half meet the circles.
struct Joints {
    /// The side: where it leaves the upper circle and meets the lower one.
    top: (f32, f32),
    low: (f32, f32),
    /// The foot: where it leaves the lower circle and meets the notch.
    foot: (f32, f32),
    bite: (f32, f32),
}

const fn joints() -> Joints {
    // Worked out once by `the_joints_are_where_lines_touch_circles`, which also
    // proves them, because a constant cannot take a square root.
    Joints { top: (0.18329, -0.39837), low: (0.53789, 0.16943), foot: (0.27516, 0.48487), bite: (0.07907, 0.40736) }
}

fn far(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (e, w) = ((b.0 - a.0, b.1 - a.1), (p.0 - a.0, p.1 - a.1));
    let h = ((w.0 * e.0 + w.1 * e.1) / (e.0 * e.0 + e.1 * e.1)).clamp(0.0, 1.0);
    (w.0 - e.0 * h).hypot(w.1 - e.1 * h)
}

/// How far a point is from the edge, and less than 0 inside. `hole`: 1 as in the
/// logo, 0 if it is closed.
pub fn distance(x: f32, y: f32, hole: f32) -> f32 {
    let (x, j) = (x.abs(), joints());
    let p = (x, y);
    let round = |c: (f32, f32), r: f32| ((x - c.0).hypot(y - c.1) - r).abs();
    // A half circle is nearest only on the side where it is a part of the edge.
    let left_of = |a: (f32, f32), b: (f32, f32)| (b.0 - a.0) * (y - a.1) - (b.1 - a.1) * (x - a.0);
    let (up, low) = ((0.0, -LOW), (SIDE, LOW));
    let mut d = far(p, j.top, j.low).min(far(p, j.foot, j.bite));
    if left_of(up, j.top) < 0.0 {
        d = d.min(round(up, ROUND));
    }
    if left_of(low, j.low) > 0.0 && left_of(low, j.foot) < 0.0 {
        d = d.min(round(low, ROUND));
    }
    if left_of(BITE, j.bite) < 0.0 {
        d = d.min(round(BITE, BITE_RADIUS));
    }
    let within = |c: (f32, f32), r: f32| (x - c.0).hypot(y - c.1) < r;
    // The right half without its round corners, and the notch taken away again.
    let corners = [up, j.top, j.low, low, j.foot, j.bite, BITE];
    let crossed = |i: usize| {
        let (a, b) = (corners[i], corners[(i + 1) % corners.len()]);
        (a.1 > y) != (b.1 > y) && x < a.0 + (y - a.1) * (b.0 - a.0) / (b.1 - a.1)
    };
    let between = (0..corners.len()).filter(|&i| crossed(i)).count() % 2 == 1 && !within(BITE, BITE_RADIUS);
    let body = within(up, ROUND) || within(low, ROUND) || between;
    let body = if body { -d } else { d };
    if hole <= 0.0 {
        return body;
    }
    body.max(HOLE_RADIUS * hole - (x - HOLE.0).hypot(y - HOLE.1))
}

/// A line of a drawing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Go {
    Start(f32, f32),
    Line(f32, f32),
    /// Part of a circle to this point. `right`: it turns clockwise; `large`: it
    /// takes the longer way.
    Arc { to: (f32, f32), radius: f32, right: bool, large: bool },
    /// A curve to this point, which leaves towards `one` and comes in from `two`.
    Curve { one: (f32, f32), two: (f32, f32), to: (f32, f32) },
    Close,
}

/// The outline of the sign, and then its hole.
pub fn outline(hole: f32) -> Vec<Go> {
    let j = joints();
    let m = |p: (f32, f32)| (-p.0, p.1);
    let arc = |to, radius, right, large| Go::Arc { to, radius, right, large };
    let line = |p: (f32, f32)| Go::Line(p.0, p.1);
    let mut all = vec![
        Go::Start(m(j.top).0, j.top.1),
        arc(j.top, ROUND, true, false),
        line(j.low),
        arc(j.foot, ROUND, true, false),
        line(j.bite),
        arc(m(j.bite), BITE_RADIUS, false, false),
        line(m(j.foot)),
        arc(m(j.low), ROUND, true, false),
        Go::Close,
    ];
    let r = HOLE_RADIUS * hole;
    if r > 0.0 {
        all.extend([Go::Start(-r, HOLE.1), arc((r, HOLE.1), r, false, false), arc((-r, HOLE.1), r, false, false), Go::Close]);
    }
    all
}

/// Turn a point around (0, 0), clockwise as it looks on the screen.
pub fn turned((x, y): (f32, f32), degrees: f32) -> (f32, f32) {
    let (s, c) = degrees.to_radians().sin_cos();
    (x * c - y * s, x * s + y * c)
}

/// The sign as an SVG path in a square of this size.
pub fn svg_path(size: f32, high: f32) -> String {
    let at = |x: f32, y: f32| format!("{:.3} {:.3}", size / 2.0 + x * high, size / 2.0 + y * high);
    let parts = outline(1.0).into_iter().map(|g| match g {
        Go::Start(x, y) => format!("M{}", at(x, y)),
        Go::Line(x, y) => format!("L{}", at(x, y)),
        Go::Arc { to, radius, right, large } => format!("A{r:.3} {r:.3} 0 {} {} {}", u8::from(large), u8::from(right), at(to.0, to.1), r = radius * high),
        Go::Curve { one, two, to } => format!("C{} {} {}", at(one.0, one.1), at(two.0, two.1), at(to.0, to.1)),
        Go::Close => "Z".into(),
    });
    parts.collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where a line touches two circles. `cross`: they lie on different sides.
    fn touch(a: (f32, f32), ra: f32, b: (f32, f32), rb: f32, cross: bool, side: f32) -> ((f32, f32), (f32, f32)) {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let (d, along) = (dx.hypot(dy), dy.atan2(dx));
        let sum = if cross { ra + rb } else { ra - rb };
        let turn = along + side * (sum / d).acos();
        let n = (turn.cos(), turn.sin());
        let s = if cross { -1.0 } else { 1.0 };
        ((a.0 + n.0 * ra, a.1 + n.1 * ra), (b.0 + s * n.0 * rb, b.1 + s * n.1 * rb))
    }

    #[test]
    fn the_joints_are_where_lines_touch_circles() {
        let j = joints();
        let (top, low) = touch((0.0, -LOW), ROUND, (SIDE, LOW), ROUND, false, -1.0);
        let (foot, bite) = touch((SIDE, LOW), ROUND, BITE, BITE_RADIUS, true, -1.0);
        for (name, is, should) in [("top", j.top, top), ("low", j.low, low), ("foot", j.foot, foot), ("bite", j.bite, bite)] {
            assert!((is.0 - should.0).hypot(is.1 - should.1) < 2e-4, "{name}: {is:?}, but it should be ({:.5}, {:.5})", should.0, should.1);
        }
    }

    #[test]
    fn the_shape_is_that_of_the_picture() {
        // Measured in the picture: 592.2 points high, its middle at (595.8, 593.5).
        let inside = |x: f32, y: f32| distance((x - 595.8) / 592.2, (y - 593.5) / 592.2, 1.0) < 0.0;
        for (y, x) in [(360, 486), (420, 449), (480, 411), (540, 374), (600, 336), (660, 299), (720, 265), (780, 259), (840, 285)] {
            assert!(!inside(x as f32 - 4.0, y as f32) && inside(x as f32 + 4.0, y as f32), "left side at {y}");
        }
        for (x, y) in [(330, 877), (390, 891), (450, 875), (510, 851), (570, 828), (600, 826), (660, 841), (720, 866), (780, 888), (840, 886)] {
            assert!(inside(x as f32, y as f32 - 5.0) && !inside(x as f32, y as f32 + 5.0), "foot at {x}");
        }
        assert!(!inside(596.0, 532.0) && !inside(596.0, 532.0 + 108.0) && inside(596.0, 532.0 + 116.0) && inside(596.0, 310.0) && !inside(596.0, 292.0));
    }

    #[test]
    fn the_distance_is_even_everywhere() {
        // It changes by as much as one moves, and never jumps.
        let step = 0.004;
        for i in 0..360 {
            for k in 0..300 {
                let (x, y) = (i as f32 * step - 0.72, k as f32 * step - 0.6);
                let d = distance(x, y, 1.0);
                for (a, b) in [(step, 0.0), (0.0, step)] {
                    assert!((distance(x + a, y + b, 1.0) - d).abs() < step * 1.02, "at {x:.3}, {y:.3}");
                }
            }
        }
        assert!(distance(0.0, HOLE.1, 0.0) < 0.0 && (distance(0.0, HOLE.1, 1.0) - HOLE_RADIUS).abs() < 1e-4);
        assert!(distance(0.0, -0.5, 1.0).abs() < 1e-3 && (distance(0.0, -0.8, 1.0) - 0.3).abs() < 1e-3);
    }

    #[test]
    fn it_can_be_written_as_svg() {
        let p = svg_path(100.0, 80.0);
        assert!(p.starts_with('M') && p.matches('A').count() == 6 && p.matches('Z').count() == 2, "{p}");
        assert_eq!(turned((0.0, -1.0), 90.0).0.round(), 1.0);
    }
}
