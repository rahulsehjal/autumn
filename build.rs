use std::path::Path;
use std::{env, fs};

const ICON: &str = "assets/logo/autumn.ico";
/// What Windows shows about the program file.
const ABOUT: [(&str, &str); 8] = [
    ("CompanyName", "Rahul Sehjal"), ("LegalCopyright", "\u{A9} 2026 Rahul Sehjal"), ("FileDescription", "Autumn"), ("FileVersion", env!("CARGO_PKG_VERSION")), ("InternalName", "autumn"),
    ("OriginalFilename", "autumn.exe"), ("ProductName", "Autumn"), ("ProductVersion", env!("CARGO_PKG_VERSION")),
];

fn main() {
    // Modern Windows controls for the desktop version.
    println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
    println!(
        "cargo:rustc-link-arg-bins=/MANIFESTDEPENDENCY:type='win32' name='Microsoft.Windows.Common-Controls' \
         version='6.0.0.0' processorArchitecture='*' publicKeyToken='6595b64144ccf1df' language='*'"
    );
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={ICON}");
    // An example of this package makes it, so there may be none yet.
    let Ok(ico) = fs::read(ICON) else {
        println!("cargo:warning={ICON} is missing, so autumn.exe has no icon: cargo run --example icons logo assets/logo");
        return;
    };
    let to = Path::new(&env::var("OUT_DIR").unwrap()).join("autumn.res");
    fs::write(&to, resources(&ico)).unwrap();
    println!("cargo:rustc-link-arg-bin=autumn={}", to.display());
}

/// The icon and the version in the form that a resource compiler would give to the
/// linker, so that nobody needs one.
fn resources(ico: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    add(&mut out, 0, 0, &[]); // tells the linker that the numbers have 32 bits
    let count = u16::from_le_bytes([ico[4], ico[5]]);
    let mut group = ico[..6].to_vec();
    for i in 0..count {
        // Each has 16 bytes, and the last four say where its picture is. In a program
        // file it is the number of the picture.
        let entry = &ico[6 + 16 * usize::from(i)..][..16];
        let [size, from] = [8, 12].map(|k| u32::from_le_bytes(entry[k..k + 4].try_into().unwrap()) as usize);
        add(&mut out, 3, i + 1, &ico[from..from + size]);
        group.extend(&entry[..12]);
        group.extend((i + 1).to_le_bytes());
    }
    add(&mut out, 14, 1, &group);
    add(&mut out, 16, 1, &version());
    out
}

fn add(out: &mut Vec<u8>, kind: u16, name: u16, data: &[u8]) {
    const ENGLISH: u16 = 0x409;
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(32u32.to_le_bytes());
    let language = if kind == 0 { 0 } else { ENGLISH };
    for v in [0xFFFF, kind, 0xFFFF, name, 0, 0, 0, language, 0, 0, 0, 0] {
        out.extend(v.to_le_bytes());
    }
    out.extend(data);
    fill(out);
}

fn fill(out: &mut Vec<u8>) {
    out.resize(out.len().next_multiple_of(4), 0);
}

fn version() -> Vec<u8> {
    let [a, b, c, d] = ["CARGO_PKG_VERSION_MAJOR", "CARGO_PKG_VERSION_MINOR", "CARGO_PKG_VERSION_PATCH", ""].map(|n| env::var(n).map_or(0, |v| v.parse::<u32>().unwrap()));
    let number = [a << 16 | b, c << 16 | d];
    // For Windows NT, and it is a program.
    let fixed = [0xFEEF_04BD, 0x1_0000, number[0], number[1], number[0], number[1], 0x3F, 0, 0x4_0004, 1, 0, 0, 0];
    let fixed: Vec<u8> = fixed.iter().flat_map(|v: &u32| v.to_le_bytes()).collect();
    let texts = ABOUT.map(|(name, text)| {
        let text: Vec<u8> = text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
        node(name, true, &text, &[])
    });
    // English, in Unicode.
    let strings = node("StringFileInfo", true, &[], &[node("040904b0", true, &[], &texts)]);
    let language = node("VarFileInfo", true, &[], &[node("Translation", false, &[0x09, 0x04, 0xB0, 0x04], &[])]);
    node("VS_VERSION_INFO", false, &fixed, &[strings, language])
}

/// One part of the version, with those that are in it. All begin at a multiple of 4.
fn node(name: &str, text: bool, value: &[u8], parts: &[Vec<u8>]) -> Vec<u8> {
    let count = if text { value.len() / 2 } else { value.len() };
    let mut out: Vec<u8> = [0, count as u16, u16::from(text)].iter().flat_map(|v| v.to_le_bytes()).collect();
    out.extend(name.encode_utf16().chain([0]).flat_map(u16::to_le_bytes));
    fill(&mut out);
    out.extend(value);
    for part in parts {
        fill(&mut out);
        out.extend(part);
    }
    let long = out.len() as u16;
    out[..2].copy_from_slice(&long.to_le_bytes());
    out
}
