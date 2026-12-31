//! Makes all files in assets/logo out of the sign itself, so that none of them can
//! differ from the others:     icons logo assets/logo
//! And the small icons as raw points, to be looked at:     icons raw <file>
use anyhow::{Context, Result};
use std::cell::RefCell;
use std::ffi::c_void;
use std::mem::ManuallyDrop;
use std::path::Path;
use windows::Win32::Foundation::{E_NOTIMPL, S_OK};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::core::{BOOL, GUID, HRESULT, IUnknown_Vtbl, Interface, w};
use windows_numerics::Vector2;
use wingman::glow::{Pointer, Pose};
use wingman::glyph::Glyph;
use wingman::icon;
use wingman::mark::{self, Go, HOLE_RADIUS, WIDE};
use wingman::paint::{Brush, Color, Painter, Picture, Style, Text};
use wingman::theme::{FIRST, GROUP, INK, LINE, PAPER, SECOND, THIRD, Tone};

// ---- Pictures as files ----

/// Writes bits as the format of ZIP wants them, with the codes that are part of it.
#[derive(Default)]
struct Bits {
    out: Vec<u8>,
    hold: u64,
    count: u32,
}

impl Bits {
    fn put(&mut self, bits: u32, count: u32) {
        self.hold |= u64::from(bits) << self.count;
        self.count += count;
        while self.count >= 8 {
            self.out.push(self.hold as u8);
            (self.hold, self.count) = (self.hold >> 8, self.count - 8);
        }
    }

    /// These begin with their highest bit.
    fn code(&mut self, code: u32, count: u32) {
        self.put(code.reverse_bits() >> (32 - count), count);
    }

    fn letter(&mut self, l: u32) {
        match l {
            0..=143 => self.code(0x30 + l, 8),
            144..=255 => self.code(0x190 + l - 144, 9),
            256..=279 => self.code(l - 256, 7),
            _ => self.code(0xC0 + l - 280, 8),
        }
    }

    /// So many bytes again that were there so far back.
    fn again(&mut self, long: usize, back: usize) {
        const LONG: [u16; 29] = [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258];
        const BACK: [u16; 30] = [1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577];
        let i = LONG.partition_point(|b| *b as usize <= long) - 1;
        self.letter(257 + i as u32);
        self.put(long as u32 - u32::from(LONG[i]), if i < 8 || i == 28 { 0 } else { (i as u32 - 4) / 4 });
        let i = BACK.partition_point(|b| *b as usize <= back) - 1;
        self.code(i as u32, 5);
        self.put(back as u32 - u32::from(BACK[i]), if i < 4 { 0 } else { (i as u32 - 2) / 2 });
    }
}

/// Makes whatever repeats itself small, which is all that these pictures need.
fn deflate(data: &[u8]) -> Vec<u8> {
    let mut b = Bits::default();
    b.put(0b011, 3);
    let (mut seen, mut i) = (vec![usize::MAX; 1 << 15], 0);
    while i < data.len() {
        let mut best = (0, 0);
        if i + 3 < data.len() {
            let key = (u32::from_le_bytes([data[i], data[i + 1], data[i + 2], 0]).wrapping_mul(0x9E37_79B1) >> 17) as usize;
            for from in [seen[key], i.wrapping_sub(1)] {
                if from < i && i - from <= 1 << 15 {
                    let same = (0..258.min(data.len() - i)).take_while(|k| data[from + k] == data[i + k]).count();
                    best = best.max((same, i - from));
                }
            }
            seen[key] = i;
        }
        if best.0 >= 4 {
            b.again(best.0, best.1);
        } else {
            b.letter(u32::from(data[i]));
        }
        i += if best.0 >= 4 { best.0 } else { 1 };
    }
    b.letter(256);
    b.put(0, 7);
    b.out
}

/// The colours are not multiplied by the opacity.
fn png(wide: usize, points: &[[u8; 4]]) -> Vec<u8> {
    let rows: Vec<&[u8]> = points.chunks(wide).map(|r| r.as_flattened()).collect();
    let mut data = Vec::with_capacity(points.len() * 4 + rows.len());
    for (y, row) in rows.iter().enumerate() {
        // Every line says how it differs from the one above.
        data.push(if y == 0 { 0 } else { 2 });
        data.extend(row.iter().enumerate().map(|(x, v)| if y == 0 { *v } else { v.wrapping_sub(rows[y - 1][x]) }));
    }
    let sum = data.iter().fold((1u32, 0u32), |(a, b), v| ((a + u32::from(*v)) % 65521, (b + a + u32::from(*v)) % 65521));
    let mut packed = vec![0x78, 0x01];
    packed.extend(deflate(&data));
    packed.extend((sum.1 << 16 | sum.0).to_be_bytes());
    let mut head = Vec::new();
    head.extend((wide as u32).to_be_bytes());
    head.extend((rows.len() as u32).to_be_bytes());
    head.extend([8, 6, 0, 0, 0]);
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    for (name, part) in [(b"IHDR", &head), (b"IDAT", &packed), (b"IEND", &Vec::new())] {
        out.extend((part.len() as u32).to_be_bytes());
        let from = out.len();
        out.extend(name);
        out.extend(part);
        let check = out[from..].iter().fold(!0u32, |c, v| (0..8).fold(c ^ u32::from(*v), |c, _| if c & 1 == 1 { c >> 1 ^ 0xEDB8_8320 } else { c >> 1 }));
        out.extend((!check).to_be_bytes());
    }
    out
}

/// All sizes of the program icon in one file. The large ones are packed.
fn ico() -> Vec<u8> {
    let images: Vec<(usize, Vec<u8>)> = icon::SIZES
        .map(|n| {
            let points = icon::picture(n);
            if n > 64 {
                return (n, png(n, &points));
            }
            // Of the old kind: from the bottom to the top, and then a mask.
            let line = n.div_ceil(32) * 4;
            let mut b = Vec::new();
            for v in [40, n as u32, 2 * n as u32, 1 | 32 << 16, 0, (n * n * 4 + n * line) as u32, 0, 0, 0, 0] {
                b.extend(v.to_le_bytes());
            }
            b.extend(points.chunks(n).rev().flatten().flat_map(|p| [p[2], p[1], p[0], p[3]]));
            for row in points.chunks(n).rev() {
                let mut bits = vec![0u8; line];
                row.iter().enumerate().filter(|(_, p)| p[3] == 0).for_each(|(x, _)| bits[x / 8] |= 0x80 >> (x % 8));
                b.extend(bits);
            }
            (n, b)
        })
        .into();
    let mut out: Vec<u8> = [0, 1, images.len() as u16].iter().flat_map(|v| v.to_le_bytes()).collect();
    let mut at = 6 + 16 * images.len();
    for (n, b) in &images {
        out.extend([*n as u8, *n as u8, 0, 0, 1, 0, 32, 0]); // 256 is written as 0
        out.extend((b.len() as u32).to_le_bytes());
        out.extend((at as u32).to_le_bytes());
        at += b.len();
    }
    images.iter().for_each(|(_, b)| out.extend(b));
    out
}

// ---- Outlines ----

fn number(v: f32) -> String {
    format!("{v:.2}").trim_end_matches('0').trim_end_matches('.').to_string()
}

fn place(command: char, at: &[(f32, f32)]) -> String {
    let all: Vec<String> = at.iter().map(|p| format!("{} {}", number(p.0), number(p.1))).collect();
    format!("{command}{}", all.join(" "))
}

/// The sign with its middle there.
fn sign(x: f32, y: f32, high: f32) -> String {
    let at = |a: f32, b: f32| (x + a * high, y + b * high);
    let mut from = (0.0, 0.0);
    let parts = mark::outline(1.0).into_iter().map(|g| match g {
        Go::Start(a, b) | Go::Line(a, b) => {
            let command = if matches!(g, Go::Start(..)) { 'M' } else { 'L' };
            from = (a, b);
            place(command, &[at(a, b)])
        }
        Go::Arc { to, radius, right, large } => {
            // Half a circle would become flat if its radius were rounded up. If it is too
            // small, it grows until it fits.
            let half = (to.0 - from.0).hypot(to.1 - from.1) > 1.99 * radius;
            from = to;
            let r = number(radius * high - if half { 0.01 } else { 0.0 });
            format!("A{r} {r} 0 {} {}{}", u8::from(large), u8::from(right), place(' ', &[at(to.0, to.1)]))
        }
        Go::Curve { one, two, to } => {
            from = to;
            place('C', &[at(one.0, one.1), at(two.0, two.1), at(to.0, to.1)])
        }
        Go::Close => "Z".into(),
    });
    parts.collect()
}

/// The square with soft corners, a superellipse with the exponent 5. Two curves for
/// each quarter miss it by 0.03 %.
fn plate(x: f32, y: f32, half: f32) -> String {
    // They meet on the diagonal, and there they run at a right angle to it.
    const D: f32 = 0.870_55;
    const E: f32 = 0.140_68;
    let quarter = [(0.483_65, -1.0), (D - E, -D - E), (D, -D), (D + E, E - D), (1.0, -0.483_65), (1.0, 0.0)];
    let mut out = place('M', &[(x, y - half)]);
    for turn in 0..4 {
        let at = |p: &(f32, f32)| {
            let p = (0..turn).fold(*p, |p, _| (-p.1, p.0));
            (x + p.0 * half, y + p.1 * half)
        };
        quarter.chunks(3).for_each(|c| out += &place('C', &c.iter().map(at).collect::<Vec<_>>()));
    }
    out + "Z"
}

/// Writes down the outlines that Windows makes of letters. A class of COM by hand,
/// because the crate can only help with that if it is a dependency by itself.
#[repr(C)]
struct Pen {
    table: *const ID2D1SimplifiedGeometrySink_Vtbl,
    lines: RefCell<String>,
}

unsafe fn pen<'a>(this: *mut c_void) -> &'a Pen {
    unsafe { &*this.cast::<Pen>() }
}
unsafe extern "system" fn query(_: *mut c_void, _: *const GUID, out: *mut *mut c_void) -> HRESULT {
    unsafe { *out = std::ptr::null_mut() };
    E_NOTIMPL
}
unsafe extern "system" fn count(_: *mut c_void) -> u32 {
    1
}
unsafe extern "system" fn mode(_: *mut c_void, _: D2D1_FILL_MODE) {}
unsafe extern "system" fn flags(_: *mut c_void, _: D2D1_PATH_SEGMENT) {}
unsafe extern "system" fn begin(this: *mut c_void, p: Vector2, _: D2D1_FIGURE_BEGIN) {
    *unsafe { pen(this) }.lines.borrow_mut() += &place('M', &[(p.x, p.y)]);
}
unsafe extern "system" fn lines(this: *mut c_void, p: *const Vector2, n: u32) {
    for p in unsafe { std::slice::from_raw_parts(p, n as usize) } {
        let (to, mut all) = (place('L', &[(p.x, p.y)]), unsafe { pen(this) }.lines.borrow_mut());
        // Some lines lead to where the pen is already.
        if !all.strip_suffix(&to[1..]).is_some_and(|s| s.ends_with([' ', 'M', 'L'])) {
            *all += &to;
        }
    }
}
unsafe extern "system" fn curves(this: *mut c_void, p: *const D2D1_BEZIER_SEGMENT, n: u32) {
    for c in unsafe { std::slice::from_raw_parts(p, n as usize) } {
        *unsafe { pen(this) }.lines.borrow_mut() += &place('C', &[(c.point1.x, c.point1.y), (c.point2.x, c.point2.y), (c.point3.x, c.point3.y)]);
    }
}
unsafe extern "system" fn end(this: *mut c_void, _: D2D1_FIGURE_END) {
    *unsafe { pen(this) }.lines.borrow_mut() += "Z";
}
unsafe extern "system" fn close(_: *mut c_void) -> HRESULT {
    S_OK
}
static TABLE: ID2D1SimplifiedGeometrySink_Vtbl = ID2D1SimplifiedGeometrySink_Vtbl {
    base__: IUnknown_Vtbl { QueryInterface: query, AddRef: count, Release: count },
    SetFillMode: mode, SetSegmentFlags: flags, BeginFigure: begin, AddLines: lines, AddBeziers: curves, EndFigure: end, Close: close,
};

/// The bold letters of the program's own font, and how high its capitals are.
struct Letters {
    face: IDWriteFontFace,
    shapes: ID2D1Factory,
    capital: f32,
}

impl Letters {
    fn new() -> Result<Self> {
        static FONT: &[u8] = include_bytes!("../assets/PlusJakartaSans.ttf");
        unsafe {
            let write: IDWriteFactory5 = DWriteCreateFactory::<IDWriteFactory>(DWRITE_FACTORY_TYPE_ISOLATED)?.cast()?;
            let loader = write.CreateInMemoryFontFileLoader()?;
            write.RegisterFontFileLoader(&loader)?;
            let file = loader.CreateInMemoryFontFileReference(&write, FONT.as_ptr().cast(), FONT.len() as u32, None)?;
            let set = write.CreateFontSetBuilder()?;
            set.AddFontFile(&file)?;
            let fonts = write.CreateFontCollectionFromFontSet(&set.CreateFontSet()?)?;
            let (mut i, mut there) = (0, BOOL::default());
            fonts.FindFamilyName(w!("Plus Jakarta Sans"), &mut i, &mut there)?;
            let font = fonts.cast::<IDWriteFontCollection>()?.GetFontFamily(i)?.GetFirstMatchingFont(DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL)?;
            let (face, mut m) = (font.CreateFontFace()?, DWRITE_FONT_METRICS::default());
            face.GetMetrics(&mut m);
            let shapes = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            Ok(Self { face, shapes, capital: f32::from(m.capHeight) / f32::from(m.designUnitsPerEm) })
        }
    }

    /// `at`: where each letter begins, as the painter has laid them out.
    fn outline(&self, text: &str, size: f32, at: impl Fn(usize) -> f32, x: f32, line: f32) -> Result<String> {
        let mut out = String::new();
        for (i, c) in text.chars().enumerate() {
            let mut glyph = 0u16;
            let pen = Pen { table: &TABLE, lines: RefCell::default() };
            unsafe {
                self.face.GetGlyphIndices(&(c as u32), 1, &mut glyph)?;
                let shape = self.shapes.CreatePathGeometry()?;
                let sink = shape.Open()?;
                self.face.GetGlyphRunOutline(size, &glyph, None, None, 1, false, false, &sink)?;
                sink.Close()?;
                // Where the parts of a letter overlap, only their common outline is left.
                let sink = ManuallyDrop::new(ID2D1SimplifiedGeometrySink::from_raw((&raw const pen).cast_mut().cast()));
                let to = windows_numerics::Matrix3x2::translation(x + at(i), line);
                shape.Outline(Some(&to), 0.01, &*sink)?;
            }
            out += &pen.lines.into_inner();
        }
        Ok(out)
    }
}

fn hex(c: [f32; 3]) -> String {
    format!("#{}", c.map(|v| format!("{:02x}", (v * 255.0 + 0.5) as u8)).concat())
}

fn svg(wide: f32, high: f32, title: &str, parts: &[(String, [f32; 3])]) -> String {
    let parts: String = parts.iter().map(|(d, c)| format!("  <path fill=\"{}\" fill-rule=\"evenodd\" d=\"{d}\"/>\n", hex(*c))).collect();
    format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {} {}\" role=\"img\">\n  <title>{title}</title>\n{parts}</svg>\n", number(wide), number(high))
}

// ---- The sign with the name ----

/// Sizes of the lockup when the sign is 1 high.
struct Lockup {
    size: f32,
    gap: f32,
    /// The line on which the letters stand, below the middle of the sign.
    line: f32,
}

fn lockup(l: &Letters) -> Lockup {
    // The letters begin and end on whole points if the sign has 176.
    Lockup { size: 109.0 / 176.0 / l.capital, gap: 1.64 * HOLE_RADIUS, line: 60.0 / 176.0 }
}

fn name(p: &Painter, size: f32) -> Result<Text> {
    p.text("Autumn", Style::line(size).bold())
}

/// Paints it with the middle of its left edge there.
fn write(b: &Brush, p: &Painter, l: &Letters, (x, y): (f32, f32), high: f32, c: Color) {
    let k = lockup(l);
    b.mark(x + WIDE * high / 2.0, y, high, 0.0, 1.0, None, c);
    if let Ok(t) = name(p, k.size * high) {
        // In the painter's lines, letters stand 0.36 of their size below the middle.
        b.text(&t, x + (WIDE + k.gap) * high, y + (k.line - 0.36 * k.size) * high - t.high / 2.0, c);
    }
}

fn plain(p: &Picture) -> Vec<[u8; 4]> {
    // The other way round: colours that are not multiplied by the opacity.
    let part = |c: u32, s: u32| if c >> 24 == 0 { 0 } else { (((c >> s & 255) * 255 + (c >> 25)) / (c >> 24)).min(255) as u8 };
    p.points.iter().map(|&c| [part(c, 16), part(c, 8), part(c, 0), (c >> 24) as u8]).collect()
}

fn logo(to: &Path) -> Result<()> {
    std::fs::create_dir_all(to)?;
    let save = |name: &str, data: &[u8]| std::fs::write(to.join(name), data).with_context(|| format!("{name} cannot be written"));
    let (p, l) = (Painter::new()?, Letters::new()?);
    for (name, c) in [("ink", INK), ("paper", PAPER)] {
        save(&format!("autumn-mark-{name}.svg"), svg(256.0, 256.0, "Autumn", &[(sign(128.0, 128.0, 192.0), c)]).as_bytes())?;
        let full: Color = [c[0], c[1], c[2], 1.0];
        let one = p.picture(1024, 1024, 4.0, |b| b.mark(128.0, 128.0, 192.0, 0.0, 1.0, None, full))?;
        save(&format!("autumn-mark-{name}-1024.png"), &png(1024, &plain(&one)))?;

        let (k, high, room) = (lockup(&l), 176.0, 40.0);
        let t = self::name(&p, k.size * high)?;
        let from = room + (WIDE + k.gap) * high;
        // The last letter has some room of its own.
        let wide = (from + t.wide - 4.9 + room).ceil();
        let word = l.outline("Autumn", k.size * high, |i| t.x(i), from, 128.0 + k.line * high)?;
        save(&format!("autumn-lockup-{name}.svg"), svg(wide, 256.0, "Autumn", &[(sign(room + WIDE * high / 2.0, 128.0, high), c), (word, c)]).as_bytes())?;
        let both = p.picture(wide as usize * 2, 512, 2.0, |b| write(b, &p, &l, (room, 128.0), high, full))?;
        save(&format!("autumn-lockup-{name}.png"), &png(both.wide, &plain(&both)))?;
    }
    // The numbers of `icon::picture`.
    let parts = [(plate(128.0, 128.0, 118.0), INK), (sign(128.0, 45.0 + 148.0 / 2.0, 148.0), PAPER)];
    save("autumn-icon.svg", svg(256.0, 256.0, "Autumn", &parts).as_bytes())?;
    for n in [1024, 512, 256, 64] {
        save(&format!("autumn-icon-{n}.png"), &png(n, &icon::picture(n)))?;
    }
    save("autumn.ico", &ico())?;
    let sheet = sheet(&p, &l)?;
    save("autumn-brand-sheet.png", &png(sheet.wide, &plain(&sheet)))
}

// ---- The sheet ----

fn over(ink: u32, below: u32) -> u32 {
    let through = 255 - (ink >> 24);
    [24, 16, 8, 0].iter().fold(0, |all, &s| all | ((ink >> s & 255) + ((below >> s & 255) * through + 127) / 255).min(255) << s)
}

fn lay(to: &mut Picture, wide: usize, points: &[u32], (left, top): (i32, i32)) {
    for (i, &ink) in points.iter().enumerate() {
        let (x, y) = (left + (i % wide) as i32, top + (i / wide) as i32);
        if x >= 0 && y >= 0 && x < to.wide as i32 && y < to.high as i32 {
            let out = &mut to.points[y as usize * to.wide + x as usize];
            *out = over(ink, *out);
        }
    }
}

fn whole(p: &[u8; 4]) -> u32 {
    let part = |i: usize| u32::from(p[i]) * u32::from(p[3]) / 255;
    u32::from(p[3]) << 24 | part(0) << 16 | part(1) << 8 | part(2)
}

/// Clear space, sizes, the sign at work, and what is wrong.
fn sheet(p: &Painter, l: &Letters) -> Result<Picture> {
    const S: f32 = 1.5;
    let (light, dark) = (Tone::Light, Tone::Dark);
    let say = |b: &Brush, t: &str, style: Style, x: f32, y: f32, c: Color| {
        if let Ok(t) = p.text(t, style) {
            b.text(&t, x, y, c);
        }
    };
    let note = Style::line(13.0);
    let head = Style::line(15.0).strong();
    let wrong = ["Stretched", "Without its hole", "In other colours", "With shadows or gradients", "On a ground like itself"];
    let tile = |i: usize| (872.0 + i as f32 * 134.4, 968.0, 126.4, 112.0);
    let mut out = p.picture(2400, 1800, S, |b| {
        b.fill((0.0, 0.0, 1600.0, 1200.0), 0.0, light.paper(1.0));
        write(b, p, l, (64.0, 60.0), 40.0, light.ink(FIRST));
        if let Ok(t) = p.text("Ink on paper, paper on ink. There is no third colour.", Style::line(15.0)) {
            b.text(&t, 1536.0 - t.wide, 49.0, light.ink(SECOND));
        }

        b.fill((64.0, 112.0, 736.0, 504.0), 24.0, dark.paper(1.0));
        b.mark(432.0, 356.0, 300.0, 0.0, 1.0, None, dark.ink(FIRST));
        say(b, "The sign", head, 92.0, 134.0, dark.ink(FIRST));
        say(b, "An A of three equal circles. The hole looks, listens and blinks.", note, 92.0, 572.0, dark.ink(SECOND));

        b.fill((824.0, 112.0, 712.0, 504.0), 24.0, light.ink(GROUP));
        let (x, y, high, unit) = (1180.0, 364.0, 204.0, 2.0 * HOLE_RADIUS * 204.0);
        let (w, fine) = (WIDE * high, light.ink(THIRD));
        b.mark(x, y, high, 0.0, 1.0, None, light.ink(FIRST));
        b.edge((x - w / 2.0 - unit, y - high / 2.0 - unit, w + 2.0 * unit, high + 2.0 * unit), 0.0, 1.0, fine);
        b.edge((x - w / 2.0, y - high / 2.0, w, high), 0.0, 1.0, light.ink(LINE));
        for (a, c) in [(-w / 2.0 - unit / 2.0, 0.0), (w / 2.0 + unit / 2.0, 0.0), (0.0, -high / 2.0 - unit / 2.0), (0.0, high / 2.0 + unit / 2.0)] {
            b.edge((x + a - unit / 2.0, y + c - unit / 2.0, unit, unit), unit / 2.0, 1.0, fine);
        }
        // The circles it is made of.
        for (a, c, r) in [(0.0, -0.2839, 0.2161), (-0.3546, 0.2839, 0.2161), (0.3546, 0.2839, 0.2161)] {
            b.edge((x + (a - r) * high, y + (c - r) * high, 2.0 * r * high, 2.0 * r * high), r * high, 1.0, dark.ink(0.35));
        }
        say(b, "Clear space", head, 852.0, 134.0, light.ink(FIRST));
        say(b, "One hole on every side", note, 852.0, 572.0, light.ink(SECOND));

        b.fill((64.0, 640.0, 356.0, 212.0), 24.0, light.ink(GROUP));
        b.fill((444.0, 640.0, 356.0, 212.0), 24.0, dark.paper(1.0));
        let (k, high) = (lockup(l), 62.0);
        let wide = (WIDE + k.gap) * high + name(p, k.size * high).map_or(0.0, |t| t.wide);
        for (x, tone) in [(64.0, light), (444.0, dark)] {
            write(b, p, l, (x + (356.0 - wide) / 2.0, 746.0), high, tone.ink(FIRST));
        }
        b.fill((824.0, 640.0, 712.0, 212.0), 24.0, light.ink(GROUP));
        say(b, "The program, and next to the clock", head, 852.0, 660.0, light.ink(FIRST));
        b.fill((1296.0, 716.0, 216.0, 40.0), 12.0, dark.paper(1.0));
        b.fill((1296.0, 768.0, 216.0, 40.0), 12.0, light.paper(1.0));

        b.fill((64.0, 876.0, 736.0, 260.0), 24.0, light.ink(GROUP));
        b.fill((64.0, 1006.0, 736.0, 130.0), 24.0, dark.paper(1.0));
        b.fill((64.0, 1006.0, 736.0, 40.0), 0.0, dark.paper(1.0));
        for (i, t) in ["Waiting", "At work", "A click", "Writing", "Coming home"].iter().enumerate() {
            say(b, t, note, 92.0 + i as f32 * 142.0, 1100.0, dark.ink(SECOND));
        }
        say(b, "The sign is the pointer", head, 92.0, 892.0, light.ink(FIRST));

        b.fill((824.0, 876.0, 712.0, 260.0), 24.0, light.ink(GROUP));
        say(b, "Never", head, 852.0, 892.0, light.ink(FIRST));
        for (i, t) in wrong.iter().enumerate() {
            let a = tile(i);
            b.fill((a.0 - 24.0, a.1 - 34.0, a.2, a.3), 14.0, if i == 4 { [0.17, 0.165, 0.16, 1.0] } else { light.paper(1.0) });
            b.glyph(Glyph::Close, a.0 - 16.0, a.1 + 95.0, 14.0, light.ink(SECOND));
            if let Ok(t) = p.text(t, Style::line(12.0).wrapped(a.2 - 20.0, 2)) {
                b.text(&t, a.0 - 4.0, a.1 + 86.0, light.ink(SECOND));
            }
        }
    })?;

    let at = |x: f32, y: f32| ((x * S).round() as i32, (y * S).round() as i32);
    // The icons in their true sizes.
    let mut x = 852.0;
    for n in [128, 64, 48, 32, 24, 16] {
        let points: Vec<u32> = icon::picture(n).iter().map(whole).collect();
        let wide = n as f32 / S;
        lay(&mut out, n, &points, at(x, 762.0 - wide / 2.0));
        x += wide + 28.0;
    }
    for (y, tone) in [(736.0, dark), (788.0, light)] {
        let mut x = 1322.0;
        for (n, listens) in [(32, true), (24, true), (20, true), (16, true), (32, false), (16, false)] {
            let points: Vec<u32> = icon::tray(n, tone, listens).iter().map(whole).collect();
            lay(&mut out, n, &points, at(x, y - n as f32 / S / 2.0));
            x += n as f32 / S + 14.0;
        }
    }
    let art = Pointer::new(2.0);
    let still = Pose::default();
    let poses = [still, Pose { glow: 1.0, ..still }, Pose { glow: 1.0, hole: 0.0, press: 0.8, ..still }, Pose { glow: 1.0, dot: 1.0, ..still }, Pose { seat: 0.6, ..still }];
    let mut points = vec![0; art.side * art.side];
    for (i, pose) in poses.iter().enumerate() {
        for y in [940.0, 1040.0] {
            let to = at(108.0 + i as f32 * 142.0, y);
            let to = (to.0 - art.side as i32 / 2, to.1 - art.side as i32 / 2);
            if pose.press > 0.0 {
                art.ring(&mut points, 0.3);
                lay(&mut out, art.side, &points, to);
            }
            art.draw(&mut points, pose, dark);
            lay(&mut out, art.side, &points, to);
        }
    }
    // Nobody should have a tool that makes these, so they are drawn here.
    for (i, _) in wrong.iter().enumerate() {
        let a = tile(i);
        let (w, h) = ((a.2 * S) as usize, (a.3 * S) as usize);
        let high = 56.0 * S;
        let points: Vec<u32> = (0..w * h)
            .map(|k| {
                let (x, y) = (((k % w) as f32 + 0.5 - w as f32 / 2.0) / high, ((k / w) as f32 + 0.5 - h as f32 / 2.0) / high);
                let x = if i == 0 { x / 1.45 } else { x };
                let d = mark::distance(x, y, if i == 1 { 0.0 } else { 1.0 }) * high;
                let a = (0.5 - d).clamp(0.0, 1.0);
                let c = match i {
                    2 => [0.16, 0.42, 0.90],
                    3 => std::array::from_fn(|j| 0.62 * (0.5 - y) + INK[j] * (0.5 + y)),
                    _ => INK,
                };
                let shade = if i == 3 { 0.45 * (1.0 - mark::distance(x - 0.07, y - 0.10, 1.0).max(0.0) * 4.0).clamp(0.0, 1.0).powi(2) } else { 0.0 };
                let q = |v: f32| (v * 255.0 + 0.5) as u32;
                q(a + shade * (1.0 - a)) << 24 | q(c[0] * a) << 16 | q(c[1] * a) << 8 | q(c[2] * a)
            })
            .collect();
        lay(&mut out, w, &points, at(a.0 - 24.0, a.1 - 34.0));
    }
    Ok(out)
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let to = args.get(1).context("icons logo <folder>, or icons raw <file>")?;
    if args[0] == "logo" {
        return logo(Path::new(to));
    }
    let mut out: Vec<u8> = Vec::new();
    let mut add = |name: &str, size: usize, points: Vec<[u8; 4]>| {
        out.push(name.len() as u8);
        out.extend(name.as_bytes());
        out.extend((size as u32).to_le_bytes());
        out.extend(points.as_flattened());
    };
    for size in [16, 20, 24, 28, 32, 36, 40, 48] {
        add("tray-dark", size, icon::tray(size, Tone::Dark, true));
        add("deaf-dark", size, icon::tray(size, Tone::Dark, false));
        add("tray-light", size, icon::tray(size, Tone::Light, true));
        add("deaf-light", size, icon::tray(size, Tone::Light, false));
    }
    for size in icon::SIZES {
        add("app", size, icon::picture(size));
    }
    Ok(std::fs::write(to, out)?)
}
