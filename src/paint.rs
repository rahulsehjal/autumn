//! Paints text, and shapes with smooth edges, as the pill and the settings need
//! them.
use crate::glyph::Glyph;
use crate::mark::{self, Go};
use crate::reicon::{self, Part, Rule};
use anyhow::{Result, ensure};
use std::cell::RefCell;
use std::collections::HashMap;
use std::ptr::null_mut;
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::*;
use windows::core::{BOOL, HSTRING, Interface, w};
use windows_numerics::{Matrix3x2, Vector2};

/// Plus Jakarta Sans, by the Plus Jakarta Sans Project Authors, under the SIL
/// Open Font License 1.1, which lies next to it.
const FONT: &[u8] = include_bytes!("../assets/PlusJakartaSans.ttf");
const FONT_NAME: &str = "Plus Jakarta Sans";

/// Red, green, blue and opacity, from 0 to 1.
pub type Color = [f32; 4];
/// Left, top, width and height.
pub type Area = (f32, f32, f32, f32);

/// Opacity, red, green and blue of every point, with the colours already
/// multiplied by the opacity.
#[derive(Default)]
pub struct Picture {
    pub wide: usize,
    pub high: usize,
    pub points: Vec<u32>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Weight {
    /// For everything that is read.
    Plain,
    /// For names, buttons and what matters.
    Strong,
    /// For titles.
    Bold,
}

/// How a text is laid out.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Style {
    pub size: f32,
    pub weight: Weight,
    /// It is broken into lines of this width, or else it is one line.
    pub room: Option<f32>,
    /// What does not fit into so many lines ends with dots.
    pub lines: usize,
    /// So much closer together are the letters, as a part of their size.
    pub tight: f32,
    /// From one line to the next, as a part of the size.
    pub leading: f32,
}

impl Style {
    pub const fn line(size: f32) -> Self {
        // Large letters stand closer together, as in print.
        let tight = if size >= 20.0 { 0.022 } else if size >= 15.0 { 0.010 } else { 0.0 };
        Self { size, weight: Weight::Plain, room: None, lines: 1, tight, leading: 1.42 }
    }

    pub const fn bold(self) -> Self {
        Self { weight: Weight::Bold, ..self }
    }

    pub const fn strong(self) -> Self {
        Self { weight: Weight::Strong, ..self }
    }

    /// One line that ends with dots if it is wider than this.
    pub const fn within(self, room: f32) -> Self {
        Self { room: Some(room), ..self }
    }

    pub const fn wrapped(self, room: f32, lines: usize) -> Self {
        Self { room: Some(room), lines, ..self }
    }
}

/// A text that is ready to be painted, and how large it is.
pub struct Text {
    layout: IDWriteTextLayout,
    pub wide: f32,
    pub high: f32,
    pub lines: usize,
}

impl Text {
    /// How far to the right a place in the text is, counted in UTF-16.
    pub fn x(&self, at: usize) -> f32 {
        let (mut x, mut y, mut m) = (0.0, 0.0, DWRITE_HIT_TEST_METRICS::default());
        let _ = unsafe { self.layout.HitTestTextPosition(at as u32, false, &mut x, &mut y, &mut m) };
        x
    }

    /// Which place in the text is nearest to a point.
    pub fn at(&self, x: f32, y: f32) -> usize {
        let (mut after, mut inside, mut m) = (BOOL::default(), BOOL::default(), DWRITE_HIT_TEST_METRICS::default());
        let _ = unsafe { self.layout.HitTestPoint(x, y, &mut after, &mut inside, &mut m) };
        m.textPosition as usize + if after.as_bool() { m.length as usize } else { 0 }
    }
}

/// The small signs that have been painted already, each with how much wider its lines
/// were, in hundredths. To put one together takes longer than to paint it.
type Signs = RefCell<HashMap<(Glyph, u32), ID2D1Geometry>>;

/// Belongs to the thread that makes it.
pub struct Painter {
    write: IDWriteFactory,
    shapes: ID2D1Factory,
    target: ID2D1DCRenderTarget,
    brush: ID2D1SolidColorBrush,
    round: ID2D1StrokeStyle,
    signs: Signs,
    font: HSTRING,
    /// The fonts that Autumn brings along. None if Windows cannot use them.
    fonts: Option<IDWriteFontCollection>,
}

/// The font of the program, which does not have to be installed.
fn own_fonts(write: &IDWriteFactory) -> windows::core::Result<IDWriteFontCollection> {
    unsafe {
        let write: IDWriteFactory5 = write.cast()?;
        let loader = write.CreateInMemoryFontFileLoader()?;
        write.RegisterFontFileLoader(&loader)?;
        // The bytes are a part of the program, so they stay where they are.
        let file = loader.CreateInMemoryFontFileReference(&write, FONT.as_ptr().cast(), FONT.len() as u32, None)?;
        let set = write.CreateFontSetBuilder()?;
        set.AddFontFile(&file)?;
        write.CreateFontCollectionFromFontSet(&set.CreateFontSet()?)?.cast()
    }
}

impl Painter {
    pub fn new() -> Result<Self> {
        unsafe {
            let write: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_ISOLATED)?;
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            // The pictures are small. The graphics card is left to others.
            let target = factory.CreateDCRenderTarget(&D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                dpiX: 96.0,
                dpiY: 96.0,
                ..Default::default()
            })?;
            target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let brush = target.CreateSolidColorBrush(&D2D1_COLOR_F { r: 1.0, g: 1.0, b: 1.0, a: 1.0 }, None)?;
            let ends = D2D1_STROKE_STYLE_PROPERTIES { startCap: D2D1_CAP_STYLE_ROUND, endCap: D2D1_CAP_STYLE_ROUND, dashCap: D2D1_CAP_STYLE_ROUND, lineJoin: D2D1_LINE_JOIN_ROUND, miterLimit: 1.0, ..Default::default() };
            let round = factory.CreateStrokeStyle(&ends, None)?;
            if let Ok(own) = own_fonts(&write) {
                return Ok(Self { write, shapes: factory, target, brush, round, signs: Signs::default(), font: FONT_NAME.into(), fonts: Some(own) });
            }
            // Windows 11 has a finer one.
            let mut fonts = None;
            write.GetSystemFontCollection(&mut fonts, false)?;
            let there = |name| fonts.as_ref().is_some_and(|f| {
                let (mut i, mut yes) = (0, BOOL::default());
                f.FindFamilyName(name, &mut i, &mut yes).is_ok() && yes.as_bool()
            });
            let font = if there(w!("Segoe UI Variable Text")) { "Segoe UI Variable Text" } else { "Segoe UI" };
            Ok(Self { write, shapes: factory, target, brush, round, signs: Signs::default(), font: font.into(), fonts: None })
        }
    }

    pub fn text(&self, text: &str, style: Style) -> Result<Text> {
        self.text_in(text, style, &self.font, self.fonts.as_ref())
    }

    /// Signs such as arrows and ticks, which Windows keeps in a font.
    pub fn sign(&self, sign: char, size: f32) -> Result<Text> {
        self.text_in(&sign.to_string(), Style::line(size), &"Segoe MDL2 Assets".into(), None)
    }

    fn text_in(&self, text: &str, style: Style, font: &HSTRING, fonts: Option<&IDWriteFontCollection>) -> Result<Text> {
        const ENDLESS: f32 = 100_000.0;
        let letters: Vec<u16> = text.encode_utf16().collect();
        let weight = match style.weight {
            // Thin letters are hard to read on a dark ground.
            Weight::Plain if fonts.is_some() => DWRITE_FONT_WEIGHT_MEDIUM,
            Weight::Plain => DWRITE_FONT_WEIGHT_NORMAL,
            Weight::Strong => DWRITE_FONT_WEIGHT_SEMI_BOLD,
            Weight::Bold => DWRITE_FONT_WEIGHT_BOLD,
        };
        unsafe {
            let format = self.write.CreateTextFormat(font, fonts, weight, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, style.size, w!("en-us"))?;
            format.SetWordWrapping(if style.lines > 1 { DWRITE_WORD_WRAPPING_WRAP } else { DWRITE_WORD_WRAPPING_NO_WRAP })?;
            // Every line is as high as another, whatever letters are in it.
            let high = (style.size * style.leading).round();
            format.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, high, (high + style.size * 0.72) / 2.0)?;
            let layout = self.write.CreateTextLayout(&letters, &format, style.room.unwrap_or(ENDLESS), ENDLESS)?;
            // In Hindi and Punjabi, a line runs through each word. The narrow spaces of
            // this font would let it run on.
            if text.contains(|c| ('\u{900}'..='\u{A7F}').contains(&c)) {
                let l = layout.cast::<IDWriteTextLayout1>()?;
                for (i, _) in letters.iter().enumerate().filter(|(_, c)| **c == u16::from(b' ')) {
                    l.SetCharacterSpacing(0.0, 0.14 * style.size, 0.0, DWRITE_TEXT_RANGE { startPosition: i as u32, length: 1 })?;
                }
            } else if style.tight != 0.0 && let Ok(l) = layout.cast::<IDWriteTextLayout1>() {
                l.SetCharacterSpacing(0.0, -style.tight * style.size, 0.0, DWRITE_TEXT_RANGE { startPosition: 0, length: letters.len() as u32 })?;
            }
            let mut m = DWRITE_TEXT_METRICS::default();
            layout.GetMetrics(&mut m)?;
            let one = m.height / m.lineCount.max(1) as f32;
            let lines = (m.lineCount as usize).min(style.lines).max(1);
            if let Some(room) = style.room {
                let dots = self.write.CreateEllipsisTrimmingSign(&format)?;
                layout.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, ..Default::default() }, &dots)?;
                // Whatever is below this is not shown.
                layout.SetMaxHeight(one * lines as f32 + 0.5)?;
                m.width = m.width.min(room);
            }
            Ok(Text { wide: m.width, high: one * lines as f32, lines, layout })
        }
    }

    /// Paint something into a picture of its own. It is `scale` times as large
    /// as `paint` thinks.
    pub fn picture(&self, wide: usize, high: usize, scale: f32, paint: impl FnOnce(&Brush)) -> Result<Picture> {
        let (w, h) = (wide.max(1), high.max(1));
        let head = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w as i32, biHeight: -(h as i32), biPlanes: 1, biBitCount: 32, ..Default::default() };
        let mut points = null_mut();
        unsafe {
            let dc = CreateCompatibleDC(None);
            let bitmap = CreateDIBSection(Some(dc), &BITMAPINFO { bmiHeader: head, ..Default::default() }, DIB_RGB_COLORS, &mut points, None, 0)?;
            let old = SelectObject(dc, bitmap.into());
            let done = self.on(dc, w as i32, h as i32, scale, None, paint);
            let picture = (!points.is_null() && done.is_ok()).then(|| {
                let _ = GdiFlush();
                Picture { wide: w, high: h, points: std::slice::from_raw_parts(points.cast::<u32>(), w * h).to_vec() }
            });
            SelectObject(dc, old);
            let _ = DeleteObject(bitmap.into());
            let _ = DeleteDC(dc);
            done?;
            ensure!(picture.is_some(), "no memory for a picture");
            Ok(picture.unwrap_or_default())
        }
    }

    /// Paint on something of Windows, such as a bitmap for a window.
    pub fn on(&self, dc: HDC, wide: i32, high: i32, scale: f32, back: Option<Color>, paint: impl FnOnce(&Brush)) -> Result<()> {
        unsafe {
            self.target.BindDC(dc, &RECT { left: 0, top: 0, right: wide, bottom: high })?;
            self.target.BeginDraw();
            self.target.SetTransform(&Matrix3x2::scale(scale, scale));
            self.target.Clear(Some(&color(back.unwrap_or_default())));
            paint(&Brush { target: &self.target, brush: &self.brush, shapes: &self.shapes, round: &self.round, signs: &self.signs });
            Ok(self.target.EndDraw(None, None)?)
        }
    }
}

fn color(c: Color) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: c[0], g: c[1], b: c[2], a: c[3] }
}

/// What can be done while something is being painted.
pub struct Brush<'a> {
    target: &'a ID2D1DCRenderTarget,
    brush: &'a ID2D1SolidColorBrush,
    shapes: &'a ID2D1Factory,
    round: &'a ID2D1StrokeStyle,
    signs: &'a Signs,
}

impl Brush<'_> {
    fn ink(&self, c: Color) -> &ID2D1SolidColorBrush {
        unsafe { self.brush.SetColor(&color(c)) };
        self.brush
    }

    pub fn text(&self, t: &Text, x: f32, y: f32, c: Color) {
        unsafe { self.target.DrawTextLayout(Vector2 { x: x, y: y }, &t.layout, self.ink(c), D2D1_DRAW_TEXT_OPTIONS_CLIP | D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT) };
    }

    /// A filled area with round corners.
    pub fn fill(&self, a: Area, radius: f32, c: Color) {
        unsafe { self.target.FillRoundedRectangle(&round(a, 0.0, radius), self.ink(c)) };
    }

    /// A line along the inside of its edge.
    pub fn edge(&self, a: Area, radius: f32, wide: f32, c: Color) {
        unsafe { self.target.DrawRoundedRectangle(&round(a, wide / 2.0, radius - wide / 2.0), self.ink(c), wide, None) };
    }

    pub fn dot(&self, x: f32, y: f32, radius: f32, c: Color) {
        unsafe { self.target.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { x: x, y: y }, radiusX: radius, radiusY: radius }, self.ink(c)) };
    }

    pub fn line(&self, from: (f32, f32), to: (f32, f32), wide: f32, c: Color) {
        unsafe { self.target.DrawLine(Vector2 { x: from.0, y: from.1 }, Vector2 { x: to.0, y: to.1 }, self.ink(c), wide, None) };
    }

    fn shape(&self, lines: &[Go], place: impl Fn(f32, f32) -> (f32, f32), size: f32) -> windows::core::Result<ID2D1PathGeometry> {
        self.shape_in(lines, place, size, D2D1_FILL_MODE_ALTERNATE)
    }

    fn shape_in(&self, lines: &[Go], place: impl Fn(f32, f32) -> (f32, f32), size: f32, fill: D2D1_FILL_MODE) -> windows::core::Result<ID2D1PathGeometry> {
        let at = |x, y| {
            let p = place(x, y);
            Vector2 { x: p.0, y: p.1 }
        };
        unsafe {
            let shape = self.shapes.CreatePathGeometry()?;
            let sink = shape.Open()?;
            sink.SetFillMode(fill);
            let mut open = false;
            for l in lines {
                match *l {
                    Go::Start(x, y) => {
                        if open {
                            sink.EndFigure(D2D1_FIGURE_END_OPEN);
                        }
                        sink.BeginFigure(at(x, y), D2D1_FIGURE_BEGIN_FILLED);
                        open = true;
                    }
                    Go::Line(x, y) => sink.AddLine(at(x, y)),
                    Go::Arc { to, radius, right, large } => sink.AddArc(&D2D1_ARC_SEGMENT {
                        point: at(to.0, to.1),
                        size: D2D_SIZE_F { width: radius * size, height: radius * size },
                        rotationAngle: 0.0,
                        sweepDirection: if right { D2D1_SWEEP_DIRECTION_CLOCKWISE } else { D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE },
                        arcSize: if large { D2D1_ARC_SIZE_LARGE } else { D2D1_ARC_SIZE_SMALL },
                    }),
                    Go::Curve { one, two, to } => sink.AddBezier(&D2D1_BEZIER_SEGMENT { point1: at(one.0, one.1), point2: at(two.0, two.1), point3: at(to.0, to.1) }),
                    Go::Close => {
                        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                        open = false;
                    }
                }
            }
            if open {
                sink.EndFigure(D2D1_FIGURE_END_OPEN);
            }
            sink.Close()?;
            Ok(shape)
        }
    }

    /// All parts of a sign as one shape in a box of 24 by 24. Painted one after the
    /// other, they would be darker where they overlap, because most ink is thin.
    /// `more`: its lines are so much wider than they were drawn.
    fn solid(&self, parts: &[Part], more: f32) -> windows::core::Result<ID2D1Geometry> {
        // How far the curves may be from where they belong. A sign is never larger than
        // 200 points of the screen.
        const NEAR: f32 = 0.01;
        let made = |make: &dyn Fn(&ID2D1GeometrySink) -> windows::core::Result<()>| unsafe {
            let shape = self.shapes.CreatePathGeometry()?;
            let sink = shape.Open()?;
            make(&sink)?;
            sink.Close()?;
            shape.cast::<ID2D1Geometry>()
        };
        let mut all = Vec::new();
        for part in parts {
            let fill = if part.rule == Rule::Winding { D2D1_FILL_MODE_WINDING } else { D2D1_FILL_MODE_ALTERNATE };
            let shape: ID2D1Geometry = self.shape_in(&part.lines, |x, y| (x, y), 1.0, fill)?.cast()?;
            if part.rule == Rule::Line {
                all.push(made(&|sink| unsafe { shape.Widen(reicon::WIDE + more, self.round, None, NEAR, sink) })?);
                continue;
            }
            if more > 0.0 {
                all.push(made(&|sink| unsafe { shape.Widen(more, self.round, None, NEAR, sink) })?);
            }
            all.push(shape);
        }
        let mut sum = all.pop().ok_or_else(windows::core::Error::empty)?;
        for part in all {
            sum = made(&|sink| unsafe { sum.CombineWithGeometry(&part, D2D1_COMBINE_MODE_UNION, None, NEAR, sink) })?;
        }
        Ok(sum)
    }

    /// One of the small signs, with its middle at `x`, `y`.
    pub fn glyph(&self, g: Glyph, x: f32, y: f32, size: f32, c: Color) {
        let s = size / 24.0;
        // The lines are 1.5 wide at a size of 24. Small signs keep lines that can be seen:
        // 1.36 at 20, and 1.2 at 16.
        let more = if g.dense() { 0.0 } else { ((0.56 + 0.04 * size) / s - reicon::WIDE).clamp(0.0, 0.8) };
        let more = (more * 100.0).round() as u32;
        if !self.signs.borrow().contains_key(&(g, more)) {
            let Ok(shape) = self.solid(reicon::parts(g), more as f32 / 100.0) else { return };
            self.signs.borrow_mut().insert((g, more), shape);
        }
        let signs = self.signs.borrow();
        let Some(shape) = signs.get(&(g, more)) else { return };
        unsafe {
            let mut old = Matrix3x2::default();
            self.target.GetTransform(&mut old);
            self.target.SetTransform(&(Matrix3x2 { m11: s, m12: 0.0, m21: 0.0, m22: s, m31: x - 12.0 * s, m32: y - 12.0 * s } * old));
            self.target.FillGeometry(shape, self.ink(c), None);
            self.target.SetTransform(&old);
        }
    }

    /// Her own sign, with its middle at `x`, `y`. `hole` is 1 as in the logo.
    /// `line`: only its outline, so wide.
    pub fn mark(&self, x: f32, y: f32, high: f32, turn: f32, hole: f32, line: Option<f32>, c: Color) {
        let place = |a, b| {
            let p = mark::turned((a, b), turn);
            (x + p.0 * high, y + p.1 * high)
        };
        let Ok(shape) = self.shape(&mark::outline(hole), place, high) else { return };
        unsafe {
            match line {
                Some(wide) => self.target.DrawGeometry(&shape, self.ink(c), wide, self.round),
                None => self.target.FillGeometry(&shape, self.ink(c), None),
            }
        }
    }

    /// Lines through these places, one after the other, with round ends.
    pub fn stroke(&self, places: &[(f32, f32)], wide: f32, c: Color) {
        let Some((first, rest)) = places.split_first() else { return };
        let lines: Vec<Go> = std::iter::once(Go::Start(first.0, first.1)).chain(rest.iter().map(|p| Go::Line(p.0, p.1))).collect();
        if let Ok(shape) = self.shape(&lines, |x, y| (x, y), 1.0) {
            unsafe { self.target.DrawGeometry(&shape, self.ink(c), wide, self.round) };
        }
    }

    /// Soft light around an area with round corners.
    pub fn glow(&self, a: Area, radius: f32, wide: f32, c: Color) {
        const STEPS: usize = 6;
        for i in 0..STEPS {
            let far = wide * (i as f32 + 0.5) / STEPS as f32;
            let part = (1.0 - far / wide).powi(2) * c[3];
            self.edge((a.0 - far, a.1 - far, a.2 + 2.0 * far, a.3 + 2.0 * far), radius + far, wide / STEPS as f32 + 0.3, [c[0], c[1], c[2], part]);
        }
    }

    /// Paint only in this area.
    pub fn within(&self, a: Area, paint: impl FnOnce(&Self)) {
        unsafe {
            self.target.PushAxisAlignedClip(&round(a, 0.0, 0.0).rect, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            paint(self);
            self.target.PopAxisAlignedClip();
        }
    }
}

fn round((x, y, w, h): Area, inset: f32, radius: f32) -> D2D1_ROUNDED_RECT {
    let rect = D2D_RECT_F { left: x + inset, top: y + inset, right: x + w - inset, bottom: y + h - inset };
    D2D1_ROUNDED_RECT { rect, radiusX: radius.max(0.0), radiusY: radius.max(0.0) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measures_and_paints_text() {
        let p = Painter::new().unwrap();
        let (one, two) = (p.text("Open", Style::line(16.0)).unwrap(), p.text("Open Paint", Style::line(16.0)).unwrap());
        assert!(one.wide > 25.0 && one.wide < 60.0 && two.wide > 1.8 * one.wide && one.high > 16.0 && one.high < 30.0);
        assert!((two.x(4) - one.wide).abs() < 1.0 && two.x(0) == 0.0 && (two.x(10) - two.wide).abs() < 1.0);
        assert_eq!((two.at(two.x(5) + 1.0, 5.0), two.at(-9.0, 5.0), two.at(999.0, 5.0)), (5, 0, 10));
        let long = "Open Paint and draw a hut with a tree next to it, please. ".repeat(20);
        let card = p.text(&long, Style::line(16.0).wrapped(300.0, 4)).unwrap();
        assert!(card.lines == 4 && card.wide <= 300.0 && card.wide > 250.0 && (card.high / one.high - 4.0).abs() < 0.1);
        assert!(p.text(&long, Style::line(16.0).within(200.0)).unwrap().wide <= 200.0);
        for scale in [1.0, 2.0] {
            let (w, h) = ((one.wide * scale) as usize + 2, (one.high * scale) as usize);
            let picture = p.picture(w, h, scale, |b| b.text(&one, 0.0, 0.0, [1.0, 1.0, 1.0, 1.0])).unwrap();
            let ink = picture.points.iter().filter(|c| **c >> 24 > 128).count() as f32 / picture.points.len() as f32;
            assert!(ink > 0.08 && ink < 0.4, "{ink}");
            assert!(picture.points.iter().all(|c| [c >> 16 & 255, c >> 8 & 255, c & 255].iter().all(|v| *v <= c >> 24)));
        }
    }

    #[test]
    fn paints_shapes() {
        let p = Painter::new().unwrap();
        let picture = p.picture(40, 20, 1.0, |b| b.fill((0.0, 0.0, 40.0, 20.0), 10.0, [1.0, 0.5, 0.0, 1.0])).unwrap();
        assert_eq!((picture.points[0], picture.points[10 * 40 + 20]), (0, 0xFF_FF_80_00));
        let empty = p.picture(0, 0, 1.0, |_| ()).unwrap();
        assert_eq!((empty.wide, empty.points[0]), (1, 0));
    }

    /// How dark each point is that this paints with half of the ink, and with all of it.
    fn half_and_all(p: &Painter, paint: impl Fn(&Brush, Color)) -> Vec<(u32, u32)> {
        let all = [0.5, 1.0].map(|k| p.picture(48, 48, 1.0, |b| paint(b, [1.0, 1.0, 1.0, k])).unwrap().points);
        all[0].iter().zip(&all[1]).map(|(a, b)| (a >> 24, b >> 24)).collect()
    }

    #[test]
    fn thin_ink_is_nowhere_darker_where_a_sign_overlaps_itself() {
        let p = Painter::new().unwrap();
        for g in Glyph::ALL {
            for size in [14.0, 16.0, 20.0, 24.0, 44.0] {
                let points = half_and_all(&p, |b, c| b.glyph(g, 24.0, 24.0, size, c));
                assert!(points.iter().any(|p| p.1 > 200), "{g:?} at {size} cannot be seen");
                assert!(points.iter().all(|p| p.0.abs_diff(p.1 / 2) <= 2), "{g:?} at {size}");
            }
        }
        // Painted as two shapes, these would be darker in the middle.
        let part = |path: &str| Part { rule: Rule::Winding, lines: reicon::path_of(path).unwrap() };
        let parts = [part("M4 4H16V16H4Z"), part("M8 8H20V20H8Z")];
        let points = half_and_all(&p, |b, c| {
            let shape = b.solid(&parts, 1.0).unwrap();
            unsafe { b.target.FillGeometry(&shape, b.ink(c), None) };
        });
        let at = |x: usize, y: usize| points[y * 48 + x];
        assert!(at(12, 12) == at(6, 6) && at(6, 6) == at(18, 18) && at(12, 12).1 == 255 && at(18, 6).1 == 0, "{:?} {:?}", at(12, 12), at(6, 6));
    }

    #[test]
    fn signs_stay_in_their_box_and_have_their_holes() {
        let p = Painter::new().unwrap();
        p.picture(1, 1, 1.0, |b| {
            let bounds = |parts: &[Part]| {
                let r = unsafe { b.solid(parts, 0.0).unwrap().GetBounds(None).unwrap() };
                [r.left, r.top, r.right, r.bottom]
            };
            for g in Glyph::ALL {
                let r = bounds(reicon::parts(g));
                assert!(r.iter().all(|v| (0.0..=24.0).contains(v)) && (r[2] - r[0]).max(r[3] - r[1]) > 8.0, "{g:?} {r:?}");
            }
        }).unwrap();
        // Two boxes, one in the other, both drawn the same way round, and then not.
        let middle = |rule, path: &str| {
            let parts = [Part { rule, lines: reicon::path_of(path).unwrap() }];
            half_and_all(&p, |b, c| unsafe { b.target.FillGeometry(&b.solid(&parts, 0.0).unwrap(), b.ink(c), None) })[12 * 48 + 12].1
        };
        let (same, other) = ("M2 2H22V22H2ZM8 8H16V16H8Z", "M2 2H22V22H2ZM8 8V16H16V8Z");
        assert_eq!([middle(Rule::EvenOdd, same), middle(Rule::Winding, same), middle(Rule::EvenOdd, other), middle(Rule::Winding, other)], [0, 255, 0, 0]);
    }
}
