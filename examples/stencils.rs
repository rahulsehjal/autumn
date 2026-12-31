//! Paints the drawings that Autumn knows by heart as Paint would show them, to
//! be looked at: `stencils sheet.jpg [-w 480] [-n 4] [-l] ["draw a hut with two trees" ...]`.
//! -l: lines only. -v: says which closed areas stayed white. Without wishes: every drawing in colour. Says how many lines and mouse positions each one takes.
use wingman::draw::{COLOURS, WIDTH, thin, walk};
use wingman::stencils::{self, HEIGHT as HIGH, Stencil};

/// The colours of Paint, in the order of `COLOURS`.
const RGB: [[u8; 3]; 20] = [
    [0, 0, 0], [127, 127, 127], [136, 0, 21], [237, 28, 36], [255, 127, 39], [255, 242, 0], [34, 177, 76], [0, 162, 232], [63, 72, 204], [163, 73, 164],
    [255, 255, 255], [195, 195, 195], [185, 122, 87], [255, 174, 201], [255, 201, 14], [239, 228, 176], [181, 230, 29], [153, 217, 234], [112, 146, 190], [200, 191, 231],
];
/// Drawn larger and then made smaller, so that it looks as smooth as Paint.
const FINE: usize = 2;

struct Page {
    w: usize,
    h: usize,
    dots: Vec<[u8; 3]>,
}

impl Page {
    fn spot(&mut self, x: i32, y: i32, r: i32) {
        for dy in -r..=r {
            for dx in -r..=r {
                let (x, y) = (x + dx, y + dy);
                if dx * dx + dy * dy <= r * r + 1 && x >= 0 && y >= 0 && x < self.w as i32 && y < self.h as i32 {
                    self.dots[y as usize * self.w + x as usize] = [0; 3];
                }
            }
        }
    }

    /// As Paint does it: everything of the same colour that is connected.
    fn fill(&mut self, x: usize, y: usize, colour: [u8; 3]) {
        let old = self.dots[y * self.w + x];
        let mut next = vec![y * self.w + x];
        while let Some(at) = next.pop() {
            if self.dots[at] != old || old == colour {
                continue;
            }
            self.dots[at] = colour;
            let x = at % self.w;
            next.extend([(x > 0).then(|| at - 1), (x + 1 < self.w).then(|| at + 1), at.checked_sub(self.w), Some(at + self.w).filter(|a| *a < self.dots.len())].into_iter().flatten());
        }
    }
}

fn paint(s: &Stencil, wide: usize) -> (Page, usize) {
    let (w, h) = (wide * FINE, (wide as f64 * HIGH / WIDTH) as usize * FINE);
    let scale = w as f64 / WIDTH;
    let (mut page, mut places) = (Page { w, h, dots: vec![[255; 3]; w * h] }, 0);
    for path in s.shapes.iter().filter_map(|s| s.path().ok()) {
        let path: Vec<_> = path.iter().map(|p| ((p[0] * scale).round() as i32, (p[1] * scale).round() as i32)).collect();
        // What Paint would get on a page of 1400 pixels.
        let real: Vec<_> = path.iter().map(|p| ((f64::from(p.0) * 1.4 / scale).round() as i32, (f64::from(p.1) * 1.4 / scale).round() as i32)).collect();
        places += walk(&thin(&real, 0.8), 60.0).len();
        for (x, y) in walk(&walk(&thin(&path, 0.8), 60.0), 1.0) {
            page.spot(x, y, (scale * 1.7).round() as i32);
        }
    }
    for f in s.fills_at(scale) {
        let c = COLOURS.iter().position(|c| *c == f.colour).map_or([255, 0, 255], |i| RGB[i]);
        page.fill((f.at[0] * scale) as usize, (f.at[1] * scale) as usize, c);
    }
    (page, places)
}

/// Middle and size of the closed areas that have no colour, in units of the drawing.
fn white(page: &mut Page) -> Vec<[usize; 3]> {
    let (scale, mut out) = (page.w as f64 / WIDTH, vec![]);
    page.fill(0, 0, [254; 3]);
    for at in 0..page.dots.len() {
        if page.dots[at] == [255; 3] {
            page.fill(at % page.w, at / page.w, [253; 3]);
            let all: Vec<usize> = page.dots.iter().enumerate().filter(|d| *d.1 == [253; 3]).map(|d| d.0).collect();
            let unit = |v: usize| (v as f64 / scale) as usize;
            let middle = all[all.len() / 2];
            if all.len() as f64 / scale / scale > 120.0 {
                out.push([unit(middle % page.w), unit(middle / page.w), (all.len() as f64 / scale / scale) as usize]);
            }
            all.iter().for_each(|a| page.dots[*a] = [254; 3]);
        }
    }
    page.dots.iter_mut().filter(|d| **d == [254; 3]).for_each(|d| *d = [255; 3]);
    out
}

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let to = args.next().expect("a file");
    let (mut wide, mut cols, mut lines, mut check, mut wishes) = (480, 4, false, false, vec![]);
    while let Some(a) = args.next() {
        match a.as_str() {
            "-w" => wide = args.next().unwrap_or_default().parse()?,
            "-n" => cols = args.next().unwrap_or_default().parse()?,
            "-l" => lines = true,
            "-v" => check = true,
            _ => wishes.push(a),
        }
    }
    let start = std::time::Instant::now();
    let names: Vec<_> = stencils::names().collect();
    let read = start.elapsed();
    let places = stencils::find("draw a beautiful landscape").map_or(0, |s| s.fills_at(1.4).len());
    println!("{} drawings read in {read:.1?}; a landscape found and its {places} colours placed in {:.1?}", names.len(), start.elapsed() - read);
    if wishes.is_empty() {
        wishes = names.iter().map(|n| format!("draw a {n}{}", if lines { "" } else { " in colour" })).collect();
    }
    let gap = 6;
    let (cell_w, cell_h) = (wide + gap, (wide as f64 * HIGH / WIDTH) as usize + gap);
    let rows = wishes.len().div_ceil(cols);
    let mut sheet = image::RgbImage::from_pixel((cols * cell_w + gap) as u32, (rows * cell_h + gap) as u32, image::Rgb([150, 150, 155]));
    for (i, wish) in wishes.iter().enumerate() {
        let Some(s) = stencils::find(wish) else {
            println!("{}: {wish}: NONE", i + 1);
            continue;
        };
        let (mut page, places) = paint(&s, wide);
        println!("{}: {wish}: {}, {} lines, {places} positions, {} fills", i + 1, s.name, s.shapes.len(), s.fills.len());
        if check && !s.fills.is_empty() {
            println!("   white: {:?}", white(&mut page));
        }
        let big = image::RgbImage::from_raw(page.w as u32, page.h as u32, page.dots.concat()).expect("the size fits");
        let small = image::imageops::resize(&big, wide as u32, (cell_h - gap) as u32, image::imageops::FilterType::Triangle);
        image::imageops::replace(&mut sheet, &small, (gap + i % cols * cell_w) as i64, (gap + i / cols * cell_h) as i64);
    }
    sheet.save(to)?;
    Ok(())
}
