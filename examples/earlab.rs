//! For measurements: earlab <folder of a streaming model> <language or -> < lines with paths of WAV files
//! HOT=<file> SCORE=<n> PATHS=<n>: beam search with hot words. PRIME=<pcm file>. FRONT=<gain|...>. SHIFT=<ms of silence first>.
use sherpa_onnx::{OnlineRecognizer, OnlineRecognizerConfig, Wave};
use std::io::BufRead;
use std::time::Instant;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let var = |n: &str| std::env::var(n).ok();
    let mut c = OnlineRecognizerConfig::default();
    let f = |n: &str| Some(format!("{}/{n}", a[0]));
    c.model_config.transducer.encoder = f("encoder.int8.onnx");
    c.model_config.transducer.decoder = f("decoder.int8.onnx");
    c.model_config.transducer.joiner = f("joiner.int8.onnx");
    c.model_config.tokens = f("tokens.txt");
    c.model_config.num_threads = var("THREADS").map_or(3, |n| n.parse().unwrap());
    c.blank_penalty = var("BLANK").map_or(0.0, |n| n.parse().unwrap());
    c.enable_endpoint = false;
    if let Some(p) = var("PATHS") {
        c.decoding_method = Some("modified_beam_search".into());
        c.max_active_paths = p.parse().unwrap();
        c.hotwords_score = var("SCORE").map_or(1.5, |n| n.parse().unwrap());
        if let Some(h) = var("HOT") {
            c.hotwords_buf = Some(std::fs::read(h).unwrap());
        }
    }
    let r = OnlineRecognizer::create(&c).expect("load");
    let prime: Vec<f32> = var("PRIME").map_or(vec![], |p| std::fs::read(p).unwrap().chunks_exact(2).map(|b| f32::from(i16::from_le_bytes([b[0], b[1]])) / 32768.0).collect());
    let shift: usize = var("SHIFT").map_or(8000, |n| n.parse::<usize>().unwrap() * 16);
    let loud: Option<f32> = var("LOUD").map(|n| n.parse().unwrap());
    let (mut sound, mut took) = (0.0, 0.0);
    for p in std::io::stdin().lock().lines().map_while(Result::ok) {
        let p = p.trim();
        let Some(w) = Wave::read(p) else { continue };
        let mut x = w.samples().to_vec();
        if let Some(to) = loud {
            // The usual loudness of the loudest tenth.
            let mut e: Vec<f32> = x.chunks(320).map(|c| (c.iter().map(|s| s * s).sum::<f32>() / c.len() as f32).sqrt()).collect();
            e.sort_by(f32::total_cmp);
            let g = (10f32.powf(to / 20.0) / e[e.len() * 85 / 100].max(1e-5)).clamp(0.1, 200.0);
            x.iter_mut().for_each(|s| *s = (*s * g).clamp(-1.0, 1.0));
        }
        let begin = Instant::now();
        let s = r.create_stream();
        if a[1] != "-" {
            s.set_option("language", &a[1]);
        }
        s.accept_waveform(16000, &vec![0.0; shift]);
        let mut skip = 0;
        if !prime.is_empty() {
            let mut q = prime.clone();
            q.resize(q.len() + 20800, 0.0);
            s.accept_waveform(16000, &q);
            while r.is_ready(&s) { r.decode(&s); }
            skip = r.get_result(&s).map_or(0, |r| r.text.len());
        }
        for c in x.chunks(800) {
            s.accept_waveform(16000, c);
            while r.is_ready(&s) { r.decode(&s); }
        }
        s.accept_waveform(16000, &[0.0; 10400]);
        while r.is_ready(&s) { r.decode(&s); }
        let t = r.get_result(&s).map(|r| r.text).unwrap_or_default();
        took += begin.elapsed().as_secs_f32();
        sound += x.len() as f32 / 16000.0;
        let name = p.rsplit(['/', '\\']).next().unwrap().trim_end_matches(".wav");
        println!("{name}|{}", t.get(skip..).unwrap_or_default().trim().replace('\n', " "));
    }
    println!("# {sound:.0} s of sound in {took:.0} s, {:.3} of the time", took / sound);
}
