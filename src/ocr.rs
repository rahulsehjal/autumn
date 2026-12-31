//! Reads the words in a picture, with the reader that comes with Windows. It is
//! for windows that do not tell what is in them, and for AI models that cannot
//! see. Nothing leaves this PC.
use crate::uia::{Element, SEEN};
use image::RgbImage;
use image::imageops::{FilterType, resize};
use std::sync::OnceLock;
use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::DataWriter;
use windows::Win32::Foundation::RECT;

#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    pub text: String,
    /// In points of the picture.
    pub rect: RECT,
    /// Words with the same number stand in one line.
    pub line: usize,
}

/// The reader for the user's language, or for any other that is installed.
fn engine() -> Option<&'static OcrEngine> {
    static ENGINE: OnceLock<Option<OcrEngine>> = OnceLock::new();
    let any = || {
        let all = OcrEngine::AvailableRecognizerLanguages().ok()?;
        all.into_iter().find_map(|l| OcrEngine::TryCreateFromLanguage(&l).ok())
    };
    ENGINE.get_or_init(|| OcrEngine::TryCreateFromUserProfileLanguages().ok().or_else(any)).as_ref()
}

/// True if there is a reader. Windows brings it along with most languages.
pub fn ready() -> bool {
    engine().is_some()
}

/// All words in a picture in reading order. None if Windows cannot read here.
pub fn read(img: &RgbImage) -> Vec<Word> {
    let Some(engine) = engine() else { return Vec::new() };
    let most = OcrEngine::MaxImageDimension().unwrap_or(2600);
    let (w, h) = img.dimensions();
    if w.max(h) == 0 {
        return Vec::new();
    }
    let found = |by: f32| -> Vec<Word> {
        let by = by.min(most as f32 / w.max(h) as f32);
        let words = if (by - 1.0).abs() < 0.01 {
            recognise(engine, img)
        } else {
            recognise(engine, &resize(img, (w as f32 * by) as u32, (h as f32 * by) as u32, FilterType::Triangle))
        };
        let back = |v: i32| (v as f32 / by).round() as i32;
        let place = |r: RECT| RECT { left: back(r.left), top: back(r.top), right: back(r.right), bottom: back(r.bottom) };
        words.unwrap_or_default().into_iter().map(|w| Word { rect: place(w.rect), ..w }).collect()
    };
    let first = found(1.0);
    let mut heights: Vec<i32> = first.iter().map(|w| w.rect.bottom - w.rect.top).collect();
    heights.sort_unstable();
    // It misses a lot of what is as small as text on an ordinary screen.
    match heights.get(heights.len() / 2) {
        Some(h) if *h >= SMALL => first,
        _ if w.max(h) as f32 * 2.0 > most as f32 => first,
        _ => Some(found(2.0)).filter(|again| again.len() >= first.len()).unwrap_or(first),
    }
}

/// Letters of this height are read well.
const SMALL: i32 = 18;

fn recognise(engine: &OcrEngine, img: &RgbImage) -> windows::core::Result<Vec<Word>> {
    let grey: Vec<u8> = img.pixels().map(|p| ((u32::from(p.0[0]) * 77 + u32::from(p.0[1]) * 150 + u32::from(p.0[2]) * 29) >> 8) as u8).collect();
    let writer = DataWriter::new()?;
    writer.WriteBytes(&grey)?;
    let picture = SoftwareBitmap::CreateCopyFromBuffer(&writer.DetachBuffer()?, BitmapPixelFormat::Gray8, img.width() as i32, img.height() as i32)?;
    let mut out = Vec::new();
    for (line, l) in engine.RecognizeAsync(&picture)?.join()?.Lines()?.into_iter().enumerate() {
        for w in l.Words()? {
            let r = w.BoundingRect()?;
            let rect = RECT { left: r.X as i32, top: r.Y as i32, right: (r.X + r.Width).ceil() as i32, bottom: (r.Y + r.Height).ceil() as i32 };
            out.push(Word { text: String::from_utf16_lossy(&w.Text()?), rect, line });
        }
    }
    Ok(out)
}

/// The words of a line as one. Where there is a wide gap, as between the names
/// of two menus, something else begins.
pub fn lines(words: &[Word]) -> Vec<Word> {
    let mut out: Vec<Word> = Vec::new();
    for w in words {
        let tall = w.rect.bottom - w.rect.top;
        match out.last_mut().filter(|l| l.line == w.line && w.rect.left - l.rect.right <= tall.max(l.rect.bottom - l.rect.top)) {
            Some(l) => {
                l.text += &format!(" {}", w.text);
                let r = &mut l.rect;
                (r.top, r.right, r.bottom) = (r.top.min(w.rect.top), r.right.max(w.rect.right), r.bottom.max(w.rect.bottom));
            }
            None => out.push(w.clone()),
        }
    }
    // Icons are taken for single signs.
    out.retain(|l| l.text.chars().filter(|c| c.is_alphanumeric()).count() > 1 || l.text.chars().all(|c| c.is_ascii_digit()));
    out
}

/// The lines in a picture of the window whose corner is at `origin`, as things
/// that can be clicked.
pub fn controls(img: &RgbImage, origin: (i32, i32), most: usize) -> Vec<Element> {
    let place = |r: &RECT| RECT { left: r.left + origin.0, top: r.top + origin.1, right: r.right + origin.0, bottom: r.bottom + origin.1 };
    lines(&read(img)).iter().take(most).map(|l| Element::drawn(SEEN, &l.text, place(&l.rect))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_picture() {
        use windows::Win32::Foundation::COLORREF;
        use windows::Win32::Graphics::Gdi::{DEFAULT_GUI_FONT, GetStockObject, SelectObject, SetBkColor, SetTextColor, TextOutW};
        if !ready() {
            return; // this Windows has no reader
        }
        // The font of old dialogs is as small as letters get.
        let picture = crate::win::from_screen(600, 200, |dc, _| unsafe {
            SelectObject(dc, GetStockObject(DEFAULT_GUI_FONT));
            SetBkColor(dc, COLORREF(0));
            SetTextColor(dc, COLORREF(0x00FF_FFFF));
            let write = |x, y, text: &str| TextOutW(dc, x, y, &text.encode_utf16().collect::<Vec<_>>()).as_bool();
            write(40, 30, "New Game") && write(300, 30, "Load Game") && write(40, 120, "Press any key to begin")
        }).unwrap();
        let found = controls(&picture, (1000, 500), 10);
        let place = |name: &str| found.iter().find(|e| e.name == name).map(|e| e.center()).unwrap_or_else(|| panic!("no {name}: {:?}", found.iter().map(|e| &e.name).collect::<Vec<_>>()));
        let ((x, y), right, below) = (place("New Game"), place("Load Game"), place("Press any key to begin"));
        assert!((1040..1120).contains(&x) && (525..550).contains(&y) && right.0 > 1300 && right.1 == y && below.1 > 615, "{x} {y} {right:?} {below:?}");
        assert_eq!(found[0].kind, SEEN);
        assert!(read(&RgbImage::new(0, 0)).is_empty() && read(&RgbImage::new(50, 50)).is_empty());
    }

    #[test]
    fn words_become_lines() {
        let word = |text: &str, left: i32, right: i32, line: usize| Word { text: text.into(), rect: RECT { left, top: 10 + 30 * line as i32, right, bottom: 30 + 30 * line as i32 }, line };
        let all = [word("New", 10, 40, 0), word("game", 46, 90, 0), word("Options", 160, 230, 0), word("|", 5, 7, 1), word("Best:", 10, 60, 2), word("2048", 66, 100, 2), word("7", 10, 20, 3)];
        let lines = lines(&all);
        assert_eq!(lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), ["New game", "Options", "Best: 2048", "7"]);
        assert_eq!((lines[0].rect.left, lines[0].rect.right), (10, 90));
        assert!(super::lines(&[]).is_empty());
    }
}
