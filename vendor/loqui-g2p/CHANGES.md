# What is different here

This is loqui-g2p 0.4.0 (https://crates.io/crates/loqui-g2p), shortened for one
program that speaks American English:

- Regular expressions, Unicode normalisation, `erff` and the error type are plain
  code, so that `fancy-regex`, `unicode-normalization`, `libm` and `thiserror`
  are not needed. spaCy's patterns are written out for text in Latin letters.
- British English, the option to spell unknown words, and misaki's inline markup
  are left out.
- Everything else, all data included, is unchanged.
