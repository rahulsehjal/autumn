//! getpack <voice|english|many|punjabi>: downloads what is missing in the folder of Autumn
use wingman::packs::Pack;
fn main() {
    let p = match std::env::args().nth(1).as_deref() { Some("voice") => Pack::Voice, Some("english") => Pack::English, Some("many") => Pack::Many, _ => Pack::Punjabi };
    println!("there: {}", p.is_there());
    let t = std::time::Instant::now();
    let mut last = -1;
    let r = p.get(&std::sync::atomic::AtomicBool::new(false), &mut |s| { let n = (s * 20.0) as i32; if n != last { last = n; println!("{:.0} % after {:.1?}", s * 100.0, t.elapsed()); } });
    println!("{r:?}, there: {}", p.is_there());
}
