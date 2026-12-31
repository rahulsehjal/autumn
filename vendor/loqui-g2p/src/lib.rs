//! English grapheme-to-phoneme conversion for Kokoro, GPL-free.
//!
//! Kokoro's voices were trained on phonemes from misaki, hexgrad's G2P, so
//! this crate reproduces misaki's English pipeline: spaCy's tokenization,
//! Penn Treebank tags, the misaki gold and silver lexicons, heteronym
//! selection, stress rules, morphology, and number, currency and year
//! reading.
//!
//! Where upstream hands unknown words to eSpeak NG (GPL-3.0), this crate
//! uses a small embedded neural model trained on the same lexicons. It
//! links no GPL code.
//!
//! ```
//! let g2p = loqui_g2p::G2p::new()?;
//! assert_eq!(g2p.phonemize("Hello world."), "həlˈO wˈɜɹld.");
//! # Ok::<(), loqui_g2p::Error>(())
//! ```

mod en;
mod lexicon;
mod neural;
pub mod numbers;
pub mod tagger;
pub mod tokenize;

pub use neural::{MAX_WORD_CHARS, NeuralG2p};

use en::{Lexicon, MToken};
use tagger::Tagger;
use tokenize::Tokenizer;

/// What misaki writes for a word it could not phonemize at all.
pub const UNKNOWN: &str = "❓";

/// One spoken word and its phonemes, as Kokoro's chunker consumes them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhonemeToken {
    /// The source text of the word.
    pub text: String,
    /// Its phonemes; empty for silent tokens (currency signs, `#`) and for
    /// anything nothing could phonemize.
    pub phonemes: String,
    /// Whether whitespace followed the word in the source.
    pub whitespace: bool,
}

#[derive(Debug)]
pub enum Error {
    /// Embedded data (model weights, lexicons, tokenizer rules) could not
    /// be read. This is a build defect, never a runtime condition.
    Weights(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Self::Weights(why) = self;
        write!(f, "embedded G2P data is malformed: {why}")
    }
}

impl std::error::Error for Error {}

/// A ready-to-use phonemizer. Construction parses the lexicons (tens of
/// megabytes of JSON), so build one and share it: it is `Send + Sync`.
pub struct G2p {
    tokenizer: Tokenizer,
    tagger: Tagger,
    lexicon: Lexicon,
    neural: NeuralG2p,
}

impl std::fmt::Debug for G2p {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("G2p").finish_non_exhaustive()
    }
}

impl G2p {
    pub fn new() -> Result<Self, Error> {
        Ok(Self { tokenizer: Tokenizer::english()?, tagger: Tagger::english()?, lexicon: lexicon::load()?, neural: NeuralG2p::load()? })
    }

    /// Converts `text` to Kokoro phonemes. Punctuation is kept, because
    /// Kokoro uses it for prosody.
    pub fn phonemize(&self, text: &str) -> String {
        self.run(text, UNKNOWN).into_iter().map(|tk| tk.phonemes.unwrap_or_else(|| UNKNOWN.to_owned()) + &tk.whitespace).collect()
    }

    /// The same conversion, one token per spoken word, with nothing marked
    /// unknown: a word that cannot be phonemized is simply silent. This is
    /// what Kokoro's own pipeline feeds its chunker (misaki with `unk=''`).
    pub fn tokens(&self, text: &str) -> Vec<PhonemeToken> {
        self.run(text, "")
            .into_iter()
            .map(|tk| PhonemeToken { phonemes: tk.phonemes.unwrap_or_default(), whitespace: !tk.whitespace.is_empty(), text: tk.text })
            .collect()
    }

    fn run(&self, text: &str, unk: &str) -> Vec<MToken> {
        let word_fallback = |word: &str| -> Option<String> {
            // A short word with no vowel letter ("kg", "mph", "SQL" in
            // lowercase) is an abbreviation; eSpeak spells those out too.
            let vowelless = !word.chars().any(|c| "aeiouyAEIOUY".contains(c));
            if vowelless
                && word.chars().count() <= 5
                && let Some(spelled) = self.lexicon.spell(word)
            {
                return Some(spelled);
            }
            // A word the model cannot encode at all ("日本") is dropped
            // rather than read as an unknown marker.
            Some(self.neural.phonemize(word).unwrap_or_default())
        };
        let fallback = |word: &str| self.lexicon.compose_fallback(word, &word_fallback);
        en::g2p(&self.lexicon, text, |t| self.tag(t), &fallback, unk)
    }

    fn tag(&self, text: &str) -> Vec<MToken> {
        let tokens = self.tokenizer.tokenize(text);
        let words: Vec<&str> = tokens.iter().map(|t| t.text.as_str()).collect();
        let tags = self.tagger.tag(&words);
        tokens
            .into_iter()
            .zip(tags)
            // spaCy tags URLs and e-mail addresses ADD, and misaki then reads
            // their "." as "dot" and "/" as "slash". The pattern decides
            // that more reliably than the statistical tagger does.
            .map(|(t, tag)| {
                let tag = if self.tokenizer.is_url(&t.text) {
                    "ADD".to_owned()
                } else if is_numeral(&t.text) {
                    // A numeral is CD whatever its neighbours say, and misaki
                    // reads money and plain numbers only from CD tokens.
                    "CD".to_owned()
                } else {
                    tag
                };
                (t, tag)
            })
            .map(|(t, tag)| MToken {
                whitespace: if t.space_after { " ".to_owned() } else { String::new() },
                text: t.text,
                tag,
                is_head: true,
                ..MToken::default()
            })
            .collect()
    }
}

/// Digits with optional thousands separators, a decimal point and a leading
/// minus: "12", "1,234,567.89", "-5", "4.7".
fn is_numeral(text: &str) -> bool {
    let body = text.strip_prefix('-').unwrap_or(text);
    body.starts_with(|c: char| c.is_ascii_digit()) && body.chars().all(|c| c.is_ascii_digit() || c == ',' || c == '.')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_send_sync<T: Send + Sync>() {}

    #[test]
    fn g2p_is_shareable_across_threads() {
        assert_send_sync::<G2p>();
    }

    #[test]
    fn neural_fallback_pronounces_unknown_words_as_words() {
        assert_eq!(G2p::new().unwrap().phonemize("zorbulate"), "zˈɔɹbjəlˌAt");
    }

    #[test]
    fn tokens_carry_phonemes_and_spacing_per_word() {
        let tokens = G2p::new().unwrap().tokens("It costs $5.");
        let shown: Vec<(&str, &str, bool)> = tokens.iter().map(|t| (t.text.as_str(), t.phonemes.as_str(), t.whitespace)).collect();
        assert_eq!(
            shown,
            [("It", "ˌɪt", true), ("costs", "kˈɔsts", true), ("$", "", false), ("5", "fˈIv dˈɑləɹz", false), (".", ".", false)]
        );
    }
}
