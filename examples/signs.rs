//! All small signs with their names, as large as they are used, and how long one takes:
//! signs <folder> <scale>
use wingman::glyph::Glyph;
use wingman::paint::{Painter, Style};
use wingman::theme::{FIRST, SECOND, Tone};

const COLUMNS: usize = 4;
/// From one name to the next, and from one line to the next.
const CELL: (f32, f32) = (290.0, 64.0);

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let scale: f32 = args[2].parse()?;
    let p = Painter::new()?;
    let rows = Glyph::ALL.len().div_ceil(COLUMNS);
    let (w, h) = ((COLUMNS as f32 * CELL.0 * scale) as usize, (rows as f32 * CELL.1 * scale) as usize);
    for tone in [Tone::Dark, Tone::Light] {
        let picture = p.picture(w, h, scale, |b| {
            b.fill((0.0, 0.0, w as f32, h as f32), 0.0, tone.paper(1.0));
            for (i, g) in Glyph::ALL.into_iter().enumerate() {
                let (x, y) = ((i % COLUMNS) as f32 * CELL.0, (i / COLUMNS) as f32 * CELL.1 + CELL.1 / 2.0);
                let name = p.text(&format!("{g:?}"), Style::line(12.0)).unwrap();
                b.text(&name, x + 14.0, y - name.high / 2.0, tone.ink(SECOND));
                for (at, size) in [(100.0, 16.0), (132.0, 20.0), (168.0, 24.0), (222.0, 48.0)] {
                    b.glyph(g, x + at, y, size, tone.ink(FIRST));
                }
            }
        })?;
        let rgb: Vec<u8> = picture.points.iter().flat_map(|c| [(c >> 16) as u8, (c >> 8) as u8, *c as u8]).collect();
        let mut jpeg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 97).encode(&rgb, w as u32, h as u32, image::ExtendedColorType::Rgb8)?;
        std::fs::write(format!("{}/signs-{}-{}.jpg", args[1], if matches!(tone, Tone::Dark) { "dark" } else { "light" }, args[2]), jpeg)?;
    }
    // Direct2D does its work when the picture ends, so all of the picture is timed.
    let time = |p: &Painter, size: f32, rounds: usize| -> anyhow::Result<f32> {
        let start = std::time::Instant::now();
        p.picture(200, 200, scale, |b| (0..rounds).for_each(|_| Glyph::ALL.into_iter().for_each(|g| b.glyph(g, 50.0, 50.0, size, Tone::Dark.ink(FIRST)))))?;
        Ok(start.elapsed().as_secs_f32() * 1e6 / (rounds * Glyph::ALL.len()) as f32)
    };
    for size in [16.0, 20.0, 28.0] {
        let p = Painter::new()?;
        let first = time(&p, size, 1)?;
        println!("size {size}: {first:.1} us for a sign at first, {:.1} us later", (0..20).map(|_| time(&p, size, 50)).collect::<anyhow::Result<Vec<_>>>()?.into_iter().fold(f32::MAX, f32::min));
    }
    Ok(())
}
