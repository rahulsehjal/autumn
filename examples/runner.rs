//! Lists the models on this PC, or starts one and asks it something, twice:
//!   runner            runner <model> <question>
use std::time::Instant;
use wingman::{net, runner};
fn main() -> anyhow::Result<()> {
    let t = Instant::now();
    println!("program {:?}, card {:?} after {:?}", runner::program(), runner::card(), t.elapsed());
    let all = runner::models();
    println!("{} models after {:?}", all.len(), t.elapsed());
    for m in &all { println!("  {:<44} {:>8}  sees {} quick {}  {}", m.name, m.size(), m.eyes.is_some(), m.quick, m.file.display()); }
    let mut args = std::env::args().skip(1);
    let (Some(id), Some(q)) = (args.next(), args.next()) else { return Ok(()) };
    let m = runner::find(&id, &all).ok_or_else(|| anyhow::anyhow!("no such model"))?;
    for round in 0..2 {
        let t = Instant::now();
        let (to, key) = runner::ready(&m, &|| true)?;
        println!("round {round}: {to} is ready after {:?}, running {:?}", t.elapsed(), runner::running());
        let body = serde_json::json!({"messages": [{"role": "user", "content": q}], "max_tokens": 60, "chat_template_kwargs": {"enable_thinking": false}});
        let t = Instant::now();
        let ask = |key: &str| net::fetch(net::Request { to: to.clone(), path: "/chat/completions".into(), headers: vec![("Authorization", format!("Bearer {key}")), ("Content-Type", "application/json".into())], body: Some(body.to_string().into_bytes()) }, std::time::Duration::from_secs(100));
        let a = ask(&key)?;
        let v: serde_json::Value = serde_json::from_slice(&a.body)?;
        println!("  {} after {:?}: {}", a.status, t.elapsed(), v["choices"][0]["message"]["content"]);
        println!("  with a wrong key: {}", ask("wrong")?.status);
    }
    runner::stop();
    println!("stopped, running {:?}", runner::running());
    Ok(())
}
