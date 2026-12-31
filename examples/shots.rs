//! The real parts of Autumn as pictures with nothing behind them, for the
//! screenshots of GitHub and the Microsoft Store: shots <folder>
//! Every part becomes <name>.raw (blue, green, red, opacity, already multiplied), and
//! pieces.json says how large it is, where its sheet is without the shadow, and where
//! the things on it are. tools/shots/make.py puts them together, and starts this.
use anyhow::{Context, Result};
use serde_json::{Map, Value, json};
use windows::Win32::Foundation::RECT;
use wingman::board::{Board, Tab, past};
use wingman::company::{Company, Mind};
use wingman::draw::{COLOURS, WIDTH, thin, walk};
use wingman::glow::{Pointer, Pose};
use wingman::ink::note::{self, Ground, Note, Screen};
use wingman::ink::How;
use wingman::orb::State;
use wingman::paint::{Area, Painter};
use wingman::person::{self, Mood};
use wingman::show::{Input, Place, Show};
use wingman::stencils;
use wingman::theme::{Look, Tone};
use wingman::words::{Kind, Line, Press};

/// The screen in the pictures, without its frame, and how high its taskbar is. The
/// notes that she writes on it are laid out for it. make.py knows the same numbers.
const SCREEN: (f32, f32) = (2202.0, 858.0);
const TASKBAR: f32 = 63.0;
/// So high may a window of the settings be there, and so wide.
const PAGE: f32 = 759.0;
const PAGE_WIDE: f32 = 1300.0;
/// The corners of the window, as in board.rs.
const ROUND: f32 = 16.0;
/// Here is what she draws a line around, in the picture about writing.
const MARKED: Area = (893.0, 137.0, 168.0, 60.0);

/// The colours of Paint, in the order of `COLOURS`.
const RGB: [[u8; 3]; 20] = [
    [0, 0, 0], [127, 127, 127], [136, 0, 21], [237, 28, 36], [255, 127, 39], [255, 242, 0], [34, 177, 76], [0, 162, 232], [63, 72, 204], [163, 73, 164],
    [255, 255, 255], [195, 195, 195], [185, 122, 87], [255, 174, 201], [255, 201, 14], [239, 228, 176], [181, 230, 29], [153, 217, 234], [112, 146, 190], [200, 191, 231],
];

struct Out {
    folder: String,
    all: Map<String, Value>,
}

impl Out {
    /// `sheet` and `spots`: left, top, width and height in the picture. `round`: the
    /// radius of its corners.
    fn keep(&mut self, name: &str, (wide, high): (usize, usize), points: &[u32], sheet: [f32; 4], round: f32, spots: Map<String, Value>) -> Result<()> {
        println!("{name}: {wide} x {high}");
        std::fs::write(format!("{}/{name}.raw", self.folder), points.iter().flat_map(|c| c.to_le_bytes()).collect::<Vec<u8>>())?;
        self.all.insert(name.into(), json!({ "size": [wide, high], "sheet": sheet, "spots": spots, "round": round }));
        Ok(())
    }
}

/// Two things may have the same name. The second one is "name 2".
fn add(spots: &mut Map<String, Value>, name: &str, spot: [f32; 4]) {
    let name = (1..).map(|n| if n == 1 { name.to_string() } else { format!("{name} {n}") }).find(|n| !spots.contains_key(n));
    spots.insert(name.unwrap_or_default(), json!(spot));
}

// ---- The capsule ----

fn capsule(out: &mut Out, name: &str, scale: f32, state: State, line: &Line, loud: bool, away: bool) -> Result<()> {
    let mut show = Show::new()?;
    let mut p = Place::default();
    let work = (0.0, 0.0, 1400.0 * scale, 700.0 * scale);
    for i in 0..if loud { 170 } else { 200 } {
        let t = i as f32 / 60.0;
        let speech = (0.55 + 0.45 * (t * 11.0).sin()) * (0.55 + 0.45 * (t * 3.7).cos());
        p = show.go_on(&Input { loud: if loud { speech } else { 0.0 }, away, ..Input::new(state, line, (700.0 * scale, 500.0 * scale), work, scale) }, 1.0 / 60.0)?;
    }
    let mut points = vec![0u32; p.size.0 * p.size.1];
    show.paint(&mut points, p.size.0, &p);
    let inside = |a: Area| [a.0 - p.corner.0 as f32, a.1 - p.corner.1 as f32, a.2, a.3];
    let mut spots = Map::new();
    add(&mut spots, "seat", inside((p.sign.0, p.sign.1, 0.0, 0.0)));
    for (area, press) in &p.buttons {
        let name = match press {
            Press::Button(i) => format!("button {i}"),
            Press::Stop => "stop".into(),
            other => format!("{other:?}"),
        };
        add(&mut spots, &name, inside(*area));
    }
    out.keep(name, p.size, &points, inside(p.sheet), p.round, spots)
}

fn capsules(out: &mut Out) -> Result<()> {
    let heard = |t: &str| Line::new(Kind::Heard, t);
    capsule(out, "say-video", 2.5, State::Listening, &heard("Play the second video in a new tab"), true, false)?;
    capsule(out, "say-early", 2.5, State::Listening, &heard("Open the browser and find travel videos"), true, false)?;
    capsule(out, "say-social", 1.75, State::Listening, &heard("Play the second video in a new tab"), true, false)?;
    capsule(out, "step-table", 2.2, State::Working, &Line::new(Kind::Step, "Clicking \u{201C}19:00\u{201D}").titled("Book a table").stoppable(), false, true)?;
    capsule(out, "say-draw", 2.0, State::Listening, &heard("Draw a landscape, in colour"), true, false)?;
    capsule(out, "say-list", 1.8, State::Listening, &heard("Make a checklist for the trip"), true, false)?;
    for (name, text) in [
        ("say-english", "What's the weather in Berlin?"),
        ("say-hindi", "पाँच मिनट का टाइमर लगाओ"),
        ("say-punjabi", "ਕੈਲਕੁਲੇਟਰ ਖੋਲ੍ਹੋ"),
        ("say-spanish", "Abre el bloc de notas"),
        ("say-french", "Dessine une maison avec un arbre"),
    ] {
        capsule(out, name, 2.3, State::Listening, &heard(text), true, false)?;
    }
    // What safety.rs and agent.rs ask before a click on "Send", with the few words of the AI below it.
    let mail = "Click \"Send\" in New message\nSends the mail about dinner on Friday to Andrew";
    capsule(out, "ask-send", 2.35, State::Asking, &Line::new(Kind::Approval, mail), false, false)?;
    for mood in [Mood::Butler, Mood::Sarcastic, Mood::Hype] {
        capsule(out, &format!("mood-{}", mood.id()), 1.7, State::Listening, &Line::new(Kind::Note, person::changed_to(mood)), false, false)?;
    }
    capsule(out, "remind", 1.75, State::Listening, &Line::new(Kind::Note, "A reminder: call Sam. (5:00 pm)").stoppable(), false, false)?;
    capsule(out, "ear", 2.4, State::Listening, &Line::new(Kind::Ear, ""), true, false)?;
    capsule(out, "seat", 2.4, State::Listening, &Line::default(), false, false)
}

// ---- Her pointer ----

/// Its tip is in the middle of each picture.
fn pointers(out: &mut Out) -> Result<()> {
    let still = Pose { glow: 0.85, ..Pose::default() };
    for (name, scale, pose, ring) in [
        ("pointer", 2.5, still, None),
        ("pointer-click", 2.5, Pose { press: 0.35, ..still }, Some(0.55)),
        ("pointer-fly", 2.5, Pose { lean: 9.0, glow: 0.4, ..still }, None),
    ] {
        let art = Pointer::new(scale);
        let mut points = vec![0u32; art.side * art.side];
        art.draw(&mut points, &pose, Tone::Dark);
        if let Some(t) = ring {
            let mut below = vec![0u32; points.len()];
            art.ring(&mut below, t);
            points = points.iter().zip(&below).map(|(p, b)| wingman::pill::over(*p, 256, *b)).collect();
        }
        let middle = art.side as f32 / 2.0;
        let mut spots = Map::new();
        add(&mut spots, "tip", [middle, middle, 0.0, 0.0]);
        out.keep(name, (art.side, art.side), &points, [0.0, 0.0, art.side as f32, art.side as f32], 0.0, spots)?;
    }
    Ok(())
}

// ---- The settings ----

fn page(out: &mut Out, name: &str, b: &mut Board) -> Result<()> {
    b.lay();
    for _ in 0..120 {
        b.go_on(0.03);
    }
    let (wide, high) = b.points();
    let mut points = vec![0u32; wide * high];
    b.paint(&mut points, wide)?;
    let mut spots = Map::new();
    for i in &b.items {
        let ((left, top, right, bottom), seen) = b.spot(i);
        if seen && !i.name.is_empty() {
            add(&mut spots, &i.name, [left as f32, top as f32, (right - left) as f32, (bottom - top) as f32]);
        }
    }
    let (s, size) = (b.scale(), b.size());
    let edge = ((wide as f32 - size.0 * s) / 2.0).round();
    out.keep(name, (wide, high), &points, [edge, edge, size.0 * s, size.1 * s], ROUND * s, spots)
}

/// The window so high that all of the page is seen, but no higher, and then as large as
/// it fits into the picture. So nothing has to be cut off, whatever is added to a page.
fn fitting(out: &mut Out, name: &str, wide: f32, make: impl Fn(f32, f32) -> Result<Board>) -> Result<()> {
    let mut high = 440.0;
    while high < 600.0 {
        let mut b = make(1.0, high)?;
        b.lay();
        if b.items.iter().all(|i| b.spot(i).0.3 as f32 - (b.points().1 as f32 - b.size().1) / 2.0 <= high - 14.0 || i.area.3 > 0.9 * high) {
            break;
        }
        high += 4.0;
    }
    println!("{name} is {wide} x {high}");
    page(out, name, &mut make((PAGE / high).min(PAGE_WIDE / wide), high)?)
}

fn pages(out: &mut Out) -> Result<()> {
    // The company with the plan has the first place in the settings, so it is the one
    // that thinks here.
    let mind = Mind { effort: "low".into(), ..Mind::new(Company::Plan) };
    let board = |scale: f32, wide: f32, high: f32, tab: Tab| -> Result<Board> {
        let mut b = Board::new(scale, (wide + 24.0, high + 24.0), mind.clone())?;
        b.set_look(Look::Dark);
        b.now = Some(mind.clone());
        b.page_mut(Company::Plan).account = Some("sam@example.com".into());
        b.today = "2026-12-30".into();
        b.notes = ["You live in Lisbon.", "Sam is your brother.", "You like short answers.", "You drink tea without sugar."].map(String::from).to_vec();
        b.set_past(past::read(PAST));
        b.turn(tab);
        Ok(b)
    };
    for (name, wide, tab) in [("page-model", 820.0, Tab::Mind), ("page-voice", 760.0, Tab::Voice), ("page-memory", 730.0, Tab::Memory)] {
        fitting(out, name, wide, |scale, high| board(scale, wide, high, tab))?;
    }
    Ok(())
}

// ---- What she writes on the screen ----

fn notes(out: &mut Out) -> Result<()> {
    let p = Painter::new()?;
    // The window in the picture is white, and everything around it is pale.
    let ground = Ground::unknown(Tone::Light);
    let scale = 1.9;
    let screen = Screen { whole: (0.0, 0.0, SCREEN.0, SCREEN.1), work: (0.0, 0.0, SCREEN.0, SCREEN.1 - TASKBAR), scale, taken: Vec::new() };
    let m = MARKED;
    let place = RECT { left: m.0 as i32, top: m.1 as i32, right: (m.0 + m.2) as i32, bottom: (m.1 + m.3) as i32 };
    let mut keep = |name: &str, n: Note| -> Result<()> {
        // Everything is written, and every tick is made.
        let mut points = vec![0u32; n.size.0 * n.size.1];
        n.paint(&mut points, n.size.0, 99.0);
        let (x, y) = (n.corner.0 as f32, n.corner.1 as f32);
        let mut spots = Map::new();
        // The place on the screen, for which it has been laid out.
        add(&mut spots, "corner", [x, y, 0.0, 0.0]);
        add(&mut spots, "close", [n.button().0 - x, n.button().1 - y, 0.0, 0.0]);
        out.keep(name, n.size, &points, [n.area.0 - x, n.area.1 - y, n.area.2, n.area.3], 0.0, spots)
    };
    keep("note-mark", note::mark(&p, note::area(&place), "Here is Export", How::Circle, &screen, &ground)?)?;
    let items = ["Passports", "Phone charger", "Rain jacket", "Water the plants"].map(|t| (t.to_string(), false));
    let mut list = note::list(&p, "For the trip", &items, 0, Tone::Light, None, &screen, &ground)?;
    [0, 1].iter().for_each(|i| list.tick(*i, 3.0));
    keep("note-list", list)?;
    let b = note::button(&p, Tone::Light, false, scale)?;
    out.keep("note-close", (b.wide, b.high), &b.points, [0.0, 0.0, b.wide as f32, b.high as f32], 0.0, Map::new())
}

// ---- What she draws ----

/// As Paint shows it, on a page that is `wide`, with the lines that she really draws.
fn drawing(out: &mut Out, name: &str, wish: &str, wide: usize) -> Result<()> {
    // Drawn larger and then made smaller, so that it looks smooth.
    const FINE: usize = 3;
    let s = stencils::find(wish).with_context(|| format!("no drawing for {wish}"))?;
    let (w, h) = (wide * FINE, (wide as f64 * stencils::HEIGHT / WIDTH) as usize * FINE);
    let scale = w as f64 / WIDTH;
    let mut dots = vec![[255u8; 3]; w * h];
    let r = (scale * 1.7).round() as i32;
    for path in s.shapes.iter().filter_map(|s| s.path().ok()) {
        let path: Vec<_> = path.iter().map(|p| ((p[0] * scale).round() as i32, (p[1] * scale).round() as i32)).collect();
        for (x, y) in walk(&walk(&thin(&path, 0.8), 60.0), 1.0) {
            for (dx, dy) in (-r..=r).flat_map(|dx| (-r..=r).map(move |dy| (dx, dy))).filter(|(dx, dy)| dx * dx + dy * dy <= r * r + 1) {
                let (x, y) = (x + dx, y + dy);
                if (0..w as i32).contains(&x) && (0..h as i32).contains(&y) {
                    dots[y as usize * w + x as usize] = [0; 3];
                }
            }
        }
    }
    for f in s.fills_at(scale) {
        let colour = COLOURS.iter().position(|c| *c == f.colour).map(|i| RGB[i]).context("a colour of Paint")?;
        let first = (f.at[1] * scale) as usize * w + (f.at[0] * scale) as usize;
        let (old, mut next) = (dots[first], vec![first]);
        while let Some(at) = next.pop() {
            if dots[at] == old && old != colour {
                dots[at] = colour;
                let x = at % w;
                next.extend([(x > 0).then(|| at - 1), (x + 1 < w).then(|| at + 1), at.checked_sub(w), Some(at + w).filter(|a| *a < dots.len())].into_iter().flatten());
            }
        }
    }
    let (w, h) = (w / FINE, h / FINE);
    let points: Vec<u32> = (0..w * h).map(|i| {
        let all = (0..FINE * FINE).map(|k| dots[(i / w * FINE + k / FINE) * w * FINE + i % w * FINE + k % FINE]);
        let sum = all.fold([0usize; 3], |a, d| [a[0] + d[0] as usize, a[1] + d[1] as usize, a[2] + d[2] as usize]).map(|v| (v / (FINE * FINE)) as u32);
        255 << 24 | sum[0] << 16 | sum[1] << 8 | sum[2]
    }).collect();
    out.keep(name, (w, h), &points, [0.0, 0.0, w as f32, h as f32], 0.0, Map::new())
}

fn main() -> Result<()> {
    let folder = std::env::args().nth(1).context("a folder")?;
    let mut out = Out { folder, all: Map::new() };
    capsules(&mut out)?;
    pointers(&mut out)?;
    pages(&mut out)?;
    notes(&mut out)?;
    drawing(&mut out, "drawing", "draw a beautiful landscape in colour", 1000)?;
    for what in ["cat", "castle", "rocket", "horse", "car", "dragon"] {
        drawing(&mut out, &format!("small-{what}"), &format!("draw a {what} in colour"), 300)?;
    }
    println!("{} drawings by heart", stencils::names().count());
    out.all.insert("marked".into(), json!(MARKED));
    std::fs::write(format!("{}/pieces.json", out.folder), serde_json::to_string_pretty(&out.all)?)?;
    Ok(())
}

const PAST: &str = "2026-12-29 18:16:02  > remind me at five to call Sam\n2026-12-29 18:16:03    = I will, at five.  [0.4 s]\n\
2026-12-30 08:30:00    * Your tea is ready.\n\
2026-12-30 09:12:01  > what's the weather in Berlin\n2026-12-30 09:12:03    = It is cloudy in Berlin, with nine degrees.  [1.9 s]\n\
2026-12-30 09:20:40  > draw a landscape, in colour\n2026-12-30 09:20:41    - starting Paint  [180 ms]\n2026-12-30 09:20:44    - drawing 68 lines  [2900 ms]\n2026-12-30 09:20:49    = Here is your landscape.  [8.6 s]\n";
