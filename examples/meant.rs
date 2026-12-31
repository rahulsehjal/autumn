//! Sentences as the rest of the program gets them: meant <language> < lines "name|text"
use std::io::BufRead;
use wingman::tongue::{self, Tongue};
fn main() {
    tongue::choose(Tongue::from_id(&std::env::args().nth(1).unwrap()).unwrap());
    for l in std::io::stdin().lock().lines().map_while(Result::ok) {
        if let Some((n, t)) = l.split_once('|') {
            println!("{n}|{}", tongue::hear(t));
        }
    }
}
