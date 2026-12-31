// Words as an American and as an Englishman says them: british <file with texts>
fn main() {
    for l in std::fs::read_to_string(std::env::args().nth(1).unwrap()).unwrap().lines() {
        let a = wingman::tongue::english_sounds(l);
        let join = |s: &[wingman::tongue::Sound]| s.iter().map(|s| format!("{}{}", s.phonemes, if s.whitespace { " " } else { "" })).collect::<String>();
        println!("{l}\n  US {}", join(&a));
        println!("  GB {}", join(&wingman::tongue::british_sounds(l)));
    }
}
