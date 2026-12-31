//! When does the silence after each sentence begin to be noticed, and is there any inside?
use wingman::ear::Ear;
fn main() {
    let dir = std::env::args().nth(1).unwrap();
    for k in ["clean", "phone", "wide", "soft", "babble", "worst"] {
        let w = sherpa_onnx::Wave::read(&format!("{dir}/{k}.wav")).unwrap();
        let t: Vec<(f32, f32)> = std::fs::read_to_string(format!("{dir}/{k}.txt")).unwrap().lines().map(|l| { let p: Vec<&str> = l.split('|').collect(); (p[1].parse().unwrap(), p[2].parse().unwrap()) }).collect();
        let mut e = Ear::default();
        let (mut late, mut never, mut cuts, mut pauses, mut i, mut ended) = (vec![], 0, 0, 0, 0, false);
        let (mut was_cut, mut was_pause) = (false, false);
        for (n, c) in w.samples().chunks(800).enumerate() {
            e.hear(c);
            let now = (n + 1) as f32 * 0.05;
            let Some(&(a, b)) = t.get(i) else { break };
            let q = e.quiet();
            if now > a + 0.3 && now < b {
                was_cut |= q.is_some_and(|q| q >= 0.8 && q < now - a);
                was_pause |= q.is_some_and(|q| q >= 0.3 && q < now - a);
            }
            if now > b && !ended && q.is_some_and(|q| q >= 0.8) { late.push(now - b); ended = true; }
            if now > b && now > t.get(i + 1).map_or(b + 2.0, |n| n.0) {
                never += usize::from(!ended); cuts += usize::from(was_cut); pauses += usize::from(was_pause);
                (ended, was_cut, was_pause) = (false, false, false); i += 1;
            }
        }
        late.sort_by(f32::total_cmp);
        println!("{k:<7} silence after {:.2} {:.2}, never {never}, cut {cuts}, paused inside {pauses}, of {}", late.get(late.len() / 2).unwrap_or(&9.0), late.get(late.len() * 9 / 10).unwrap_or(&9.0), t.len());
    }
}
