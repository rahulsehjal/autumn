//! How much of a recording has the pitch of a voice, and how loud it is.
use wingman::ear::Ear;
fn main() {
    for p in std::env::args().skip(1) {
        let w = sherpa_onnx::Wave::read(&p).unwrap();
        let mut e = Ear::default();
        let (mut stirred, mut n, mut starts, mut was) = (0, 0, 0, false);
        let begin = std::time::Instant::now();
        for c in w.samples().chunks(320) {
            e.hear(c);
            n += 1;
            let s = e.stirred();
            stirred += usize::from(s);
            starts += usize::from(s && !was);
            was = s;
        }
        println!("{:<40} {:6.1} s, stirred {:5.1} s in {starts:3} pieces, voiced {:5.2} s   {:.0} us a second", p.rsplit('/').next().unwrap(), n as f32 * 0.02, stirred as f32 * 0.02, e.voiced(), begin.elapsed().as_micros() as f32 / (n as f32 * 0.02));
    }
}
