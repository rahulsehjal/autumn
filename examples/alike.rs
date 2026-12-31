//! How much alike two names sound: lines "heard|name, name, ..."
use std::io::BufRead;
fn main() {
    for l in std::io::stdin().lock().lines().map_while(Result::ok) {
        let Some((h, all)) = l.split_once('|') else { continue };
        let mut found: Vec<(f32, &str)> = all.split(',').map(|n| (wingman::names::alike(h.trim(), n.trim()), n.trim())).collect();
        found.sort_by(|a, b| b.0.total_cmp(&a.0));
        println!("{h:<28} {}", found.iter().take(4).map(|(a, n)| format!("{n} {a:.2}")).collect::<Vec<_>>().join(" | "));
    }
}
