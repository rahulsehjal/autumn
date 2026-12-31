//! English sentences, spoken as somebody from India may say them:
//! accent <out folder> <speaker> <speed> <0, 1 or 2: how strong> < lines "name|text"
//! With TONGUE=<hi|pa|es|fr>, they are sentences of that language instead.
use std::io::BufRead;
use wingman::person::{Person, Tuning};
use wingman::tongue::{self, Tongue, english_sounds};
use wingman::voice::Studio;

/// In the letters of the voice: "ʈ" is a hard t, "t" one at the teeth, and "ʋ" is
/// both v and w.
fn indian(sounds: &str, much: u32) -> String {
    if much == 0 {
        return sounds.to_string();
    }
    let mut s = sounds.to_string();
    for (from, to) in [("t", "ʈ"), ("d", "ɖ"), ("ɾ", "ʈ"), ("θ", "tʰ"), ("ð", "d"), ("v", "ʋ"), ("w", "ʋ"), ("ᵊ", "ə"), ("A", "e"), ("O", "o"), ("ʒ", "ʤ"), ("ɹ", "ɾ")] {
        s = s.replace(from, to);
    }
    if much > 1 {
        for (from, to) in [("ɜ", "ə"), ("æ", "ɛ"), ("ʌ", "ə"), ("z", "s"), ("ɔ", "ɒ"), ("ɑ", "a"), ("W", "aʊ"), ("ˌ", ""), ("ʧ", "ʧʰ"), ("ʊ", "u"), ("ɪ", "i")] {
            s = s.replace(from, to);
        }
        // "Iskool", "istep"
        for c in ["ʈ", "k", "p"] {
            for before in [" s", " ˈs"] {
                s = s.replace(&format!("{before}{c}"), &format!(" is{c}"));
            }
        }
    }
    s
}

fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (speaker, speed, much) = (a[1].parse()?, a[2].parse()?, a[3].parse()?);
    let studio = Studio::new()?;
    let tongue = std::env::var("TONGUE").ok().and_then(|t| Tongue::from_id(&t)).unwrap_or_default();
    tongue::choose(tongue);
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        let Some((name, text)) = line.split_once('|') else { continue };
        let text = text.replace("OWWL", "owl");
        let said: String = english_sounds(&text).iter().map(|s| format!("{}{}", s.phonemes, if s.whitespace { " " } else { "" })).collect();
        let said = if tongue == Tongue::English { indian(&format!(" {said}"), much) } else { studio.parts(&text, Person::Autumn).join(" ") };
        let sound = studio.hum(said.trim(), Tuning { speaker, speed, pitch: 1.0, gain: 1.0 })?;
        println!("{name}: {said}");
        let mut b: Vec<u8> = Vec::new();
        let n = sound.len() as u32 * 2;
        b.extend(b"RIFF"); b.extend((36 + n).to_le_bytes()); b.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0"); b.extend(24_000u32.to_le_bytes()); b.extend(48_000u32.to_le_bytes()); b.extend([2, 0, 16, 0]); b.extend(b"data"); b.extend(n.to_le_bytes());
        b.extend(sound.iter().flat_map(|s| ((s * 32767.0) as i16).to_le_bytes()));
        std::fs::write(format!("{}/{name}.wav", a[0]), b)?;
    }
    Ok(())
}
