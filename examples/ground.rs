// Looks at pages in a Chrome of its own and writes down what Autumn finds there.
// It sends no input and needs no network. Start it only on a desktop that nobody
// sees, because it opens windows. With a copy of the folder examples/ground, in
// which it writes log.txt, the lists and pictures of the windows:
//   AUTUMN_HIDDEN=1 python hidden.py some_name 100 ground.exe chrome.exe <the folder> [part of a page's name]
// All paths have to be complete. says.txt has "page|what is said|part of the right name".
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use wingman::uia::{Snapshot, Uia};
use wingman::{ground, ocr, win};

fn browser(chrome: &str, folder: &str, page: &str) -> std::io::Result<Child> {
    let profile = format!("--user-data-dir={folder}\\profile");
    let args = [
        &profile, "--no-first-run", "--no-default-browser-check", "--disable-sync", "--disable-extensions", "--disable-component-update", "--disable-background-networking", "--disable-client-side-phishing-detection", "--mute-audio",
        "--host-resolver-rules=MAP * ~NOTFOUND , EXCLUDE localhost", "--window-size=1700,1100", "--window-position=20,20", "--new-window", page,
    ];
    Command::new(chrome).args(args).stdout(Stdio::null()).stderr(Stdio::null()).spawn()
}

fn ms(t: Instant) -> u128 {
    t.elapsed().as_millis()
}

fn look(uia: &Uia, folder: &str, page: &str, says: &str) -> anyhow::Result<String> {
    use std::fmt::Write;
    let mut s = String::new();
    let Some(w) = win::list().into_iter().find(|w| w.process == "chrome") else { anyhow::bail!("no window") };
    let t = Instant::now();
    uia.snapshot(&w)?;
    let first = ms(t);
    let t = Instant::now();
    let mut snap = uia.snapshot(&w)?;
    let again = ms(t);
    let t = Instant::now();
    let list = snap.render();
    let render = t.elapsed().as_micros();
    let t = Instant::now();
    let whole = uia.whole(&w)?;
    writeln!(s, "\n=== {page}: {:?}, {} controls in {first} ms, again {again} ms, list {render} us with {} letters; the whole page {} in {} ms, no page: {}", w.title, snap.elements.len(), list.len(), whole.elements.len(), ms(t), snap.no_page())?;
    // The same controls must have the same numbers.
    let old: Vec<(usize, String)> = snap.elements.iter().map(|e| (e.id, e.name.clone())).collect();
    snap = uia.snapshot(&w)?;
    let new: Vec<(usize, String)> = snap.elements.iter().map(|e| (e.id, e.name.clone())).collect();
    let lost: Vec<_> = old.iter().filter(|o| !new.contains(o)).chain(new.iter().filter(|n| !old.contains(n))).collect();
    writeln!(s, "numbers kept: {}, up to {:?}, other: {lost:?}", old == new, new.iter().map(|n| n.0).max())?;
    std::fs::write(format!("{folder}/{page}.list.txt"), &list)?;
    std::fs::write(format!("{folder}/{page}.short.txt"), snap.render_for("open the third video", 40))?;
    let name = |snap: &Snapshot, all: &[usize]| all.iter().map(|&i| snap.elements[i].called().chars().take(40).collect::<String>()).collect::<Vec<_>>().join(" | ");
    writeln!(s, "main items in sight: {}", name(&snap, &ground::main_items(&snap)))?;
    let t = Instant::now();
    let all = ground::main_items(&whole);
    writeln!(s, "main items of the page ({}, {} ms): {}", all.len(), ms(t), name(&whole, &all))?;
    for line in says.lines().filter(|l| l.split('|').next() == Some(page)) {
        let part: Vec<&str> = line.split('|').collect();
        let t = Instant::now();
        let (mut p, mut from, mut far) = (ground::pick_after(part[1], &snap, None, 1), &snap, false);
        let took = ms(t);
        if p.hits.is_empty() {
            (p, from, far) = (ground::pick_after(part[1], &whole, None, 1), &whole, true);
        }
        let names: Vec<&str> = p.hits.iter().map(|&i| from.elements[i].called()).collect();
        let want: Vec<&str> = part[2].split(';').filter(|w| !w.is_empty()).collect();
        let good = if want.is_empty() { "  ? " } else if p.sure && names.len() == want.len() && names.iter().zip(&want).all(|(n, w)| n.contains(w)) { " ok " } else { "BAD " };
        writeln!(s, "{good} {:?} {}{:?} {names:?} ({took} ms, {} ms with the page)", part[1], if far { "far, " } else { "" }, (p.how, p.sure), ms(t))?;
        // Scroll there, and see whether a click would land on it.
        if far && let Some(&i) = p.hits.first() {
            let t = Instant::now();
            let e = &from.elements[i];
            let there = uia.bring(e);
            let hit = there.as_ref().map(|n| (n.rect.top, n.rect.bottom, uia.hit(n, n.center())));
            writeln!(s, "       brought into sight in {} ms: {hit:?} (page {:?})", ms(t), whole.view.map(|v| (v.top, v.bottom)))?;
        }
    }
    let t = Instant::now();
    let img = win::pixels(w.hwnd)?;
    let shot = ms(t);
    std::fs::write(format!("{folder}/{page}.jpg"), win::jpeg(&img)?)?;
    let t = Instant::now();
    let r = win::rect(w.hwnd);
    let lines = ocr::controls(&img, (r.left, r.top), 80);
    writeln!(s, "picture {}x{} in {shot} ms, {} lines read in {} ms: {:?}", img.width(), img.height(), lines.len(), ms(t), lines.iter().take(14).map(|l| (l.name.as_str(), l.center())).collect::<Vec<_>>())?;
    Ok(s)
}

fn main() -> anyhow::Result<()> {
    unsafe { windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)? };
    if std::env::var("AUTUMN_HIDDEN").is_err() {
        anyhow::bail!("this opens windows, so it runs only on a hidden desktop; set AUTUMN_HIDDEN there");
    }
    let a: Vec<String> = std::env::args().collect();
    let log = format!("{}/log.txt", a[2]);
    let (chrome, folder, only) = (&a[1], &a[2], a.get(3).cloned().unwrap_or_default());
    let uia = Uia::new()?;
    let says = std::fs::read_to_string(format!("{folder}/says.txt"))?;
    let mut out = format!("OCR: {}, {}\n", ocr::ready(), win::screens_line(&win::screens()));
    let mut pages: Vec<_> = std::fs::read_dir(format!("{folder}/pages"))?.flatten().map(|f| f.path()).collect();
    pages.sort();
    for p in pages {
        let page = p.file_stem().unwrap_or_default().to_string_lossy().to_string();
        if !page.contains(&only) {
            continue;
        }
        let mut child = browser(chrome, folder, &format!("file:///{}", p.to_string_lossy().replace('\\', "/")))?;
        let begun = Instant::now();
        while begun.elapsed() < Duration::from_secs(12) && !win::list().iter().any(|w| w.process == "chrome" && !w.title.is_empty() && !w.title.starts_with("Untitled")) {
            std::thread::sleep(Duration::from_millis(50));
        }
        std::thread::sleep(Duration::from_millis(1200));
        out += &look(&uia, folder, &page, &says).unwrap_or_else(|e| format!("\n=== {page}: FAILED {e:#}\n"));
        let _ = child.kill();
        let _ = child.wait();
        std::fs::write(&log, &out)?;
        std::thread::sleep(Duration::from_millis(500));
    }
    std::fs::write(&log, &out)?;
    Ok(())
}
