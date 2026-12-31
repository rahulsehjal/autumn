//! The models that hear and speak. They are large, and not everybody needs all
//! of them, so Autumn gets them when they are wanted. Each file is known by its
//! length and its SHA-256, so nothing else can take its place, and a download
//! that broke off goes on where it was.
use crate::net::{self, Address, Part, Request};
use crate::store;
use crate::tongue::Tongue;
use anyhow::{Context, Result, bail, ensure};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::{Duration, Instant};
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows::core::HSTRING;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Pack {
    /// Her natural voices, for all languages but Punjabi.
    Voice,
    /// To hear English.
    English,
    /// To hear Hindi, Spanish and French.
    Many,
    /// To hear and to speak Punjabi.
    Punjabi,
}

/// How far one of them is.
#[derive(Clone, Debug, PartialEq)]
pub enum Load {
    There,
    Missing,
    /// So much of it is there, from 0 to 1.
    Runs(f32),
    Failed(String),
}

struct Piece {
    /// Whose it is, which state of it, and its name there.
    from: (&'static str, &'static str, &'static str),
    /// Its place in the folder of Autumn.
    to: &'static str,
    size: u64,
    sha: &'static str,
}

const fn piece(repo: &'static str, state: &'static str, name: &'static str, to: &'static str, size: u64, sha: &'static str) -> Piece {
    Piece { from: (repo, state, name), to, size, sha }
}

const KOKORO: (&str, &str) = ("csukuangfj/kokoro-multi-lang-v1_0", "8da34122463e59320677a45b8b86ff182ba07c82");
const ENGLISH: (&str, &str) = ("csukuangfj2/sherpa-onnx-nemotron-speech-streaming-en-0.6b-560ms-int8-2026-04-25", "52056fdc070914a48dcd68b31b44d6a6f5b85902");
const MANY: (&str, &str) = ("csukuangfj2/sherpa-onnx-nemotron-3.5-asr-streaming-0.6b-560ms-int8-2026-06-11", "ab43d895f5985b1bbab8b6eac8607fcdc05343f3");
const PUNJABI_EARS: (&str, &str) = ("parismitaglobalsolutions/indicconformer-sherpa-onnx", "9721eb71eea141fae0982cfcdb9dd2e3d4953c4a");
const PUNJABI_VOICE: (&str, &str) = ("sulabhkatiyar/indic-tiny-tts-punjabi", "0a5769ef4ff9ec823cd64ba6b216bd6c8f3c4ca3");

impl Pack {
    pub const ALL: [Self; 4] = [Self::Voice, Self::English, Self::Many, Self::Punjabi];

    /// What she needs to hear this language, and to speak it in the case of Punjabi.
    pub fn of(t: Tongue) -> Self {
        match t {
            Tongue::English => Self::English,
            Tongue::Punjabi => Self::Punjabi,
            Tongue::Hindi | Tongue::Spanish | Tongue::French => Self::Many,
        }
    }

    fn pieces(self) -> &'static [Piece] {
        match self {
            Self::Voice => const {
                &[
                    piece(KOKORO.0, KOKORO.1, "tokens.txt", "voice/tokens.txt", 687, "6ebb6bb288f20f3ae8d004d3c2ca27697da27c037d75e81a60e2a6a663f95425"),
                    piece(KOKORO.0, KOKORO.1, "voices.bin", "voice/voices.bin", 28_200_960, "1c5a5b983d3d50d8586d437a51f3faa2da7919ce76a013c081e65671a3447c29"),
                    piece(KOKORO.0, KOKORO.1, "model.onnx", "voice/model.onnx", 325_560_556, "b40f62b166ac8164b0627ef48a0b358eda0985e272fb03ef5252e7206305da11"),
                ]
            },
            Self::English => const {
                &[
                    piece(ENGLISH.0, ENGLISH.1, "tokens.txt", "speech/tokens.txt", 8_952, "dc0b4584ab2e4ddbf888425c076c61b736e7356a015250db7d307e6f1a8188ff"),
                    piece(ENGLISH.0, ENGLISH.1, "decoder.int8.onnx", "speech/decoder.int8.onnx", 7_257_753, "0be9702c2f427a2b6bb241d298e0d3836a558de1f5b9fd3018f1cce6e2b3fa98"),
                    piece(ENGLISH.0, ENGLISH.1, "joiner.int8.onnx", "speech/joiner.int8.onnx", 1_735_862, "a35eac38a22ebceb04d230ed7afe0d68f446ba6914a036b97f14fece95967e23"),
                    piece(ENGLISH.0, ENGLISH.1, "encoder.int8.onnx", "speech/encoder.int8.onnx", 652_916_849, "7d932213491ad355c6e5576705dc3494731a52af87d7a1b954559340147909d8"),
                ]
            },
            Self::Many => const {
                &[
                    piece(MANY.0, MANY.1, "tokens.txt", "speech-many/tokens.txt", 131_440, "729cc103155bafa785f9cd45746cd41cabe97eab7182fc04d594129587958f8a"),
                    piece(MANY.0, MANY.1, "decoder.int8.onnx", "speech-many/decoder.int8.onnx", 14_978_075, "19f9c98fc6d0a2c33a65a43b36fdb2e914c26c0aa9764be3aebc502a1e982fb0"),
                    piece(MANY.0, MANY.1, "joiner.int8.onnx", "speech-many/joiner.int8.onnx", 9_504_438, "4101c7c679a0bc30483794b27a059e34e79232aa2068d78d51231a22c8b0d7ce"),
                    piece(MANY.0, MANY.1, "encoder.int8.onnx", "speech-many/encoder.int8.onnx", 657_601_403, "012e9321373af99021415e0b0eb3ec827b4be3153be6f30d9b448fe65e896e68"),
                ]
            },
            Self::Punjabi => const {
                &[
                    piece(PUNJABI_VOICE.0, PUNJABI_VOICE.1, "config.json", "punjabi/config.json", 3_257, "60e8debacfc7cdd7e3f3005a27e189d4e52ab4757700b007cb7d80c8aa33a55a"),
                    piece(PUNJABI_VOICE.0, PUNJABI_VOICE.1, "onnx/text_encoder.onnx", "punjabi/text_encoder.onnx", 17_693_278, "b4ba056dc085d64d159edffcf4c48638786f78d5724e26bccdfe03f5c0504abc"),
                    piece(PUNJABI_VOICE.0, PUNJABI_VOICE.1, "onnx/flow_decoder.onnx", "punjabi/flow_decoder.onnx", 19_169_253, "3138e1ccd3d88dedcfee07633e574261c2735408eff23b7fac5e5c16e055af6a"),
                    piece(PUNJABI_VOICE.0, PUNJABI_VOICE.1, "onnx/vocoder.onnx", "punjabi/vocoder.onnx", 54_150_036, "44d36238a761750447038895ab194e2378f6f4ba2c2d089a4766fa52810ef353"),
                    piece(PUNJABI_EARS.0, PUNJABI_EARS.1, "tokens.txt", "punjabi/hear/tokens.txt", 67_605, "ee60967630213f31951817ac8b402b92ec18cce80718a24a49b388e56672dfb2"),
                    piece(PUNJABI_EARS.0, PUNJABI_EARS.1, "pa/model.int8.onnx", "punjabi/hear/model.int8.onnx", 197_595_548, "ccd02e5ae7e71b6719de517c2819ce570247c1d9e79b3348e76cfd5eb3e5dbbc"),
                ]
            },
        }
    }

    /// Everything is there.
    pub fn is_there(self) -> bool {
        store::folder().is_ok_and(|home| self.missing(&home) == 0)
    }

    /// So many bytes are still to be downloaded.
    fn missing(self, home: &Path) -> u64 {
        self.pieces().iter().filter(|p| !p.is_in(home)).map(|p| p.size - length(&p.part(home)).min(p.size)).sum()
    }

    /// The size as one says it: "682 MB".
    pub fn size(self) -> String {
        format!("{} MB", self.pieces().iter().map(|p| p.size).sum::<u64>().div_ceil(1_000_000))
    }

    /// Get what is missing. `tell` hears how much of it is there, from 0 to 1.
    pub fn get(self, stop: &AtomicBool, tell: &mut dyn FnMut(f32)) -> Result<()> {
        let home = store::folder()?;
        let from = Address::read("https://huggingface.co")?;
        fetch(self.pieces(), &home, &from, stop, tell)
    }
}

impl Piece {
    fn is_in(&self, home: &Path) -> bool {
        length(&home.join(self.to)) == self.size
    }

    /// Where it lies until it is complete.
    fn part(&self, home: &Path) -> PathBuf {
        home.join(format!("{}.part", self.to))
    }
}

fn length(file: &Path) -> u64 {
    fs::metadata(file).map_or(0, |m| m.len())
}

/// So much stays free on the drive.
const SPARE: u64 = 300_000_000;

/// The free bytes on the drive of this folder.
fn free(folder: &Path) -> u64 {
    let mut free = u64::MAX;
    let known = unsafe { GetDiskFreeSpaceExW(&HSTRING::from(folder), Some(&mut free), None, None) }.is_ok();
    if known { free } else { u64::MAX }
}

fn fetch(all: &[Piece], home: &Path, from: &Address, stop: &AtomicBool, tell: &mut dyn FnMut(f32)) -> Result<()> {
    /// So often in a row it may break off without a single byte.
    const TRIES: u32 = 4;
    let whole: u64 = all.iter().map(|p| p.size).sum();
    let missing: u64 = all.iter().filter(|p| !p.is_in(home)).map(|p| p.size - length(&p.part(home)).min(p.size)).sum();
    ensure!(free(home) > missing + SPARE, "there is not enough room on this drive. I need {} MB", (missing + SPARE) / 1_000_000);
    let mut before = 0;
    for p in all {
        if !p.is_in(home) {
            let mut tries = 0;
            loop {
                let had = length(&p.part(home));
                match get_one(p, home, from, stop, &mut |n| tell((before + n) as f32 / whole as f32)) {
                    Ok(()) => break,
                    Err(e) if stop.load(Relaxed) || e.is::<Wrong>() => return Err(e),
                    Err(e) => {
                        tries = if length(&p.part(home)) > had { 0 } else { tries + 1 };
                        if tries >= TRIES {
                            return Err(e);
                        }
                        let until = Instant::now() + Duration::from_secs(1 << tries);
                        while Instant::now() < until && !stop.load(Relaxed) {
                            std::thread::sleep(Duration::from_millis(100));
                        }
                    }
                }
            }
        }
        before += p.size;
        tell(before as f32 / whole as f32);
    }
    Ok(())
}

/// To try it again would not help.
#[derive(Debug)]
struct Wrong(String);

impl std::error::Error for Wrong {}

impl std::fmt::Display for Wrong {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

fn get_one(p: &Piece, home: &Path, from: &Address, stop: &AtomicBool, tell: &mut dyn FnMut(u64)) -> Result<()> {
    let (to, part) = (home.join(p.to), p.part(home));
    fs::create_dir_all(to.parent().context("no folder")?)?;
    let mut sum = Sha::default();
    let mut there = length(&part);
    if there > p.size {
        there = 0;
    }
    if there > 0 {
        let mut file = File::open(&part)?;
        let mut room = vec![0; 1 << 20];
        loop {
            match file.read(&mut room)? {
                0 => break,
                n => sum.add(&room[..n]),
            }
            ensure!(!stop.load(Relaxed), "stopped");
        }
    }
    if there < p.size {
        let path = format!("/{}/resolve/{}/{}", p.from.0, p.from.1, p.from.2);
        let mut answer = ask(from, &path, there, stop)?;
        let mut file = if answer.1 && there > 0 {
            OpenOptions::new().append(true).open(&part)?
        } else {
            (sum, there) = (Sha::default(), 0);
            File::create(&part)?
        };
        let mut news = Instant::now();
        let mut silent = Instant::now();
        while there < p.size {
            ensure!(!stop.load(Relaxed), "stopped");
            match answer.0.next(Duration::from_millis(250))? {
                Some(Part::Data(data)) => {
                    silent = Instant::now();
                    there += data.len() as u64;
                    if there > p.size {
                        drop(file);
                        let _ = fs::remove_file(&part);
                        bail!(Wrong("this file is not the one that I know. So I did not take it".into()));
                    }
                    file.write_all(&data).context("it could not be saved")?;
                    sum.add(&data);
                }
                Some(Part::End) => break,
                Some(Part::Head(_)) => {}
                None => ensure!(silent.elapsed() < Duration::from_secs(40), "the server sends nothing more"),
            }
            if news.elapsed() > Duration::from_millis(200) {
                news = Instant::now();
                tell(there);
                // Another download can need the same room.
                if free(home) < SPARE {
                    bail!(Wrong("there is not enough room on this drive".into()));
                }
            }
        }
        file.sync_all()?;
        ensure!(there == p.size, "the download broke off");
    }
    if sum.done() != p.sha {
        let _ = fs::remove_file(&part);
        bail!(Wrong("this file is not the one that I know. So I did not take it".into()));
    }
    fs::rename(&part, &to).context("it could not be put in its place")?;
    tell(p.size);
    Ok(())
}

/// Ask for a file from this byte on. The large ones lie on another server, which
/// the first one names. True, if it really begins at that byte.
fn ask(from: &Address, path: &str, begin: u64, stop: &AtomicBool) -> Result<(net::Exchange, bool)> {
    let (mut to, mut path) = (from.clone(), path.to_string());
    for _ in 0..6 {
        let headers = if begin > 0 { vec![("Range", format!("bytes={begin}-"))] } else { Vec::new() };
        let mut exchange = net::send(Request { to: to.clone(), path: path.clone(), headers, body: None })?;
        let until = Instant::now() + Duration::from_secs(40);
        let status = loop {
            ensure!(!stop.load(Relaxed), "stopped");
            ensure!(Instant::now() < until, "the server does not answer");
            if let Some(Part::Head(status)) = exchange.next(Duration::from_millis(250))? {
                break status;
            }
        };
        match status {
            200 | 206 => return Ok((exchange, status == 206)),
            301 | 302 | 303 | 307 | 308 => {
                let next = exchange.header("location").context("the server does not say where the file is")?;
                if next.starts_with('/') {
                    path = next;
                    continue;
                }
                let place = next.find("://").and_then(|i| next[i + 3..].find('/').map(|k| i + 3 + k)).unwrap_or(next.len());
                let new = Address::read(&next[..place])?;
                // What is private must not go on in the open.
                ensure!(new.is_private() && (new.is_near() == from.is_near()), "the server names a place that is not safe");
                (to, path) = (new, if place < next.len() { next[place..].to_string() } else { "/".into() });
            }
            404 | 410 => bail!(Wrong("this file is no longer there. A newer version of me may know another place".into())),
            other => bail!("the server answers with {other}"),
        }
    }
    bail!("the server names one place after the other")
}

/// SHA-256, as FIPS 180-4 describes it.
#[derive(Clone)]
struct Sha {
    state: [u32; 8],
    rest: Vec<u8>,
    all: u64,
}

impl Default for Sha {
    fn default() -> Self {
        Self { state: [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19], rest: Vec::new(), all: 0 }
    }
}

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786,
    0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13,
    0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a,
    0x5b9cca4f, 0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

impl Sha {
    fn add(&mut self, mut data: &[u8]) {
        self.all += data.len() as u64;
        if !self.rest.is_empty() {
            let n = (64 - self.rest.len()).min(data.len());
            self.rest.extend(&data[..n]);
            data = &data[n..];
            if self.rest.len() < 64 {
                return;
            }
            let block = std::mem::take(&mut self.rest);
            self.block(&block);
        }
        let mut blocks = data.chunks_exact(64);
        for b in &mut blocks {
            self.block(b);
        }
        self.rest = blocks.remainder().to_vec();
    }

    fn block(&mut self, b: &[u8]) {
        let mut w = [0u32; 64];
        for (w, b) in w.iter_mut().zip(b.chunks_exact(4)) {
            *w = u32::from_be_bytes([b[0], b[1], b[2], b[3]]);
        }
        for i in 16..64 {
            let (a, e) = (w[i - 15], w[i - 2]);
            let (s0, s1) = (a.rotate_right(7) ^ a.rotate_right(18) ^ (a >> 3), e.rotate_right(17) ^ e.rotate_right(19) ^ (e >> 10));
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = self.state;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let one = h.wrapping_add(s1).wrapping_add((e & f) ^ (!e & g)).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let two = s0.wrapping_add((a & b) ^ (a & c) ^ (b & c));
            (h, g, f, e, d, c, b, a) = (g, f, e, d.wrapping_add(one), c, b, a, one.wrapping_add(two));
        }
        for (s, v) in self.state.iter_mut().zip([a, b, c, d, e, f, g, h]) {
            *s = s.wrapping_add(v);
        }
    }

    fn done(mut self) -> String {
        let bits = self.all * 8;
        let mut end = vec![0x80u8];
        end.resize(1 + (119 - self.rest.len()) % 64, 0);
        end.extend(bits.to_be_bytes());
        self.add(&end);
        self.state.iter().map(|s| format!("{s:08x}")).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::BufReader;
    use std::sync::{Arc, Mutex};

    fn sha(data: &[u8]) -> String {
        let mut s = Sha::default();
        // In pieces of all lengths, as they come from the net.
        let (mut at, mut n) = (0, 1);
        while at < data.len() {
            let to = (at + n).min(data.len());
            s.add(&data[at..to]);
            (at, n) = (to, n * 3 % 101 + 1);
        }
        s.done()
    }

    #[test]
    fn knows_files_by_their_sum() {
        assert_eq!(sha(b""), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert_eq!(sha(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(sha(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"), "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1");
        assert_eq!(sha(&[b'a'; 1_000_000]), "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0");
    }

    #[test]
    fn is_complete() {
        for p in Pack::ALL {
            assert!(p.pieces().iter().all(|p| p.sha.len() == 64 && p.from.1.len() == 40 && p.size > 0));
        }
        assert_eq!((Pack::Voice.size(), Pack::English.size(), Pack::Many.size(), Pack::Punjabi.size()), ("354 MB".into(), "662 MB".into(), "683 MB".into(), "289 MB".into()));
    }

    #[test]
    fn goes_on_after_a_break() {
        let data: Arc<Vec<u8>> = Arc::new((0..300_000u32).map(|i| (i * 7 % 251) as u8).collect());
        let sum = sha(&data);
        let asked = Arc::new(Mutex::new(Vec::new()));
        let (all, seen) = (data.clone(), asked.clone());
        let server = net::tests::server(move |mut stream| {
            let mut from = BufReader::new(stream.try_clone().unwrap());
            let Some((head, _)) = net::tests::request(&mut from) else { return };
            let begin = head.lines().find_map(|l| l.to_lowercase().strip_prefix("range: bytes=").and_then(|r| r.trim().trim_end_matches('-').parse::<usize>().ok()));
            let path = head.split(' ').nth(1).unwrap_or_default().to_string();
            seen.lock().unwrap().push((path.clone(), begin));
            if path.contains("resolve") {
                let _ = write!(stream, "HTTP/1.1 302 Found\r\nLocation: /store/file?key={}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n", "x".repeat(1500));
                return;
            }
            let at = begin.unwrap_or(0);
            let state = if begin.is_some() { "206 Partial Content" } else { "200 OK" };
            let _ = write!(stream, "HTTP/1.1 {state}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", all.len() - at);
            // The first time, it breaks off in the middle.
            let to = if begin.is_none() { 100_000 } else { all.len() };
            let _ = stream.write_all(&all[at..to]);
        });
        let home = std::env::temp_dir().join(format!("autumn-packs-{}", std::process::id()));
        fs::create_dir_all(&home).unwrap();
        let one = |sha: String| [Piece { from: ("a/b", "main", "file"), to: "x/file", size: 300_000, sha: Box::leak(sha.into_boxed_str()) }];
        let mut last = 0.0;
        fetch(&one(sum), &home, &server, &AtomicBool::new(false), &mut |n| last = n).unwrap();
        assert_eq!((fs::read(home.join("x/file")).unwrap() == *data, last), (true, 1.0));
        let asked = asked.lock().unwrap().clone();
        assert!(asked.iter().any(|a| a.1.is_some_and(|b| b > 0)), "it began again from the start: {:?}", asked.iter().map(|a| a.1).collect::<Vec<_>>());
        // Another file in its place is not taken.
        fs::remove_file(home.join("x/file")).unwrap();
        let e = fetch(&one("0".repeat(64)), &home, &server, &AtomicBool::new(false), &mut |_| ()).unwrap_err();
        assert!(e.is::<Wrong>(), "{e:#}");
        assert!(!home.join("x/file").exists() && !home.join("x/file.part").exists());
        let _ = fs::remove_dir_all(&home);
    }
}
