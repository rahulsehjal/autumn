//! The misaki 0.9.4 lexicons for American English, exactly as hexgrad ships
//! them (Apache-2.0).
//!
//! Kokoro was trained on phonemes from these files, so they define the
//! alphabet its voices expect: `O` for the American GOAT vowel, rhotic `ɜɹ`,
//! and part-of-speech variants for heteronyms (`record` as noun and verb).

use std::collections::HashMap;

use crate::Error;
use crate::en::{Entry, Lexicon};

pub(crate) fn load() -> Result<Lexicon, Error> {
    let parse = |json: &str| serde_json::from_str::<HashMap<String, Entry>>(json).map_err(|e| Error::Weights(format!("lexicon: {e}")));
    Ok(Lexicon::new(parse(include_str!("../data/misaki-us_gold.json"))?, parse(include_str!("../data/misaki-us_silver.json"))?))
}
