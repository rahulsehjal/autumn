use anyhow::{Context, Result, bail};
use wingman::agent::{Agent, Event};
use wingman::company::{Company, Mind};
use wingman::helper::Helper;
use wingman::store::Settings;
use wingman::{brain, cancel, chatgpt, uia, win};
use std::io::{IsTerminal, Write};
use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext};

const HELP: &str = "Autumn: tell your PC what to do.

  wingman                      type commands one after another
  wingman \"open calculator\"    run one command
  wingman inspect [title]      show the controls Autumn can see in a window

Options:
  --ai <name>       who thinks: openai, claude, gemini, grok, openrouter,
                    deepseek, mistral, groq, here, ollama, lmstudio or other
                    (default: what is chosen in the settings of the desktop version,
                    which also takes the keys)
  --model <name>    the model to use
  --effort <name>   how hard it thinks, such as low or high
  --dry-run         show the first plan without doing anything

Press Esc at any time to stop.";

fn ask_user(question: &str, _more: bool) -> Option<String> {
    println!("? {question}");
    if !std::io::stdin().is_terminal() {
        return None;
    }
    read_line("answer> ").filter(|a| !a.is_empty())
}

fn show(mind: &Mind, event: Event) {
    match event {
        Event::Opening(what) => println!("  opening {what}"),
        Event::Say(s) | Event::Show(s) => println!("{s}"),
        Event::Title(_) => {}
        Event::Step { what, ms } => println!("  {what}  [{ms} ms]"),
        Event::Problem(p) => println!("  {p}"),
        Event::Approval(w) => println!("  waiting for your approval: {w}"),
        Event::Remember(f) => println!("  noted: {f}"),
        Event::Forget(f) => println!("  forgotten: {f}"),
        Event::Timer(t) => println!("  {t} (It rings in the desktop version.)"),
        Event::Wish(_) => println!("  Only the desktop version can change that. Here, use --model and --effort."),
        Event::Helper { web, task } => {
            let answer = Helper::start(mind, web).ask(&task, &|| !cancel::cancelled(), &mut |s| println!("{s}"));
            if let Err(e) = answer {
                println!("  {e:#}");
            }
        }
    }
}

fn run(agent: &mut Agent, request: &str) -> Result<()> {
    let start = std::time::Instant::now();
    cancel::reset();
    agent.begin(None);
    println!("{}  [{:.1} s in total]", agent.run(request)?.text(), start.elapsed().as_secs_f32());
    Ok(())
}

fn read_line(prompt: &str) -> Option<String> {
    print!("{prompt}");
    let _ = std::io::stdout().flush();
    let mut s = String::new();
    match std::io::stdin().read_line(&mut s) {
        Ok(n) if n > 0 => Some(s.trim().to_string()),
        _ => None,
    }
}

fn main() {
    let done = start();
    chatgpt::settle();
    if let Err(e) = done {
        eprintln!("Autumn: {e:#}");
        std::process::exit(1);
    }
}

fn start() -> Result<()> {
    let (mut company, mut model, mut effort, mut dry_run, mut words) = (None, None, None, false, Vec::new());
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "-h" | "--help" => {
                println!("{HELP}");
                return Ok(());
            }
            "--ai" => company = Some(args.next().as_deref().and_then(Company::from_id).with_context(|| format!("--ai needs one of these names:\n\n{HELP}"))?),
            "--model" => model = Some(args.next().context("--model needs a name")?),
            "--effort" => effort = Some(args.next().context("--effort needs a name")?),
            "--dry-run" => dry_run = true,
            o if o.starts_with("--") => bail!("unknown option {o}\n\n{HELP}"),
            _ => words.push(a),
        }
    }

    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) }?;
    let uia = uia::Uia::new()?;

    if words.first().is_some_and(|w| w == "inspect") {
        return inspect(&uia, &words[1..].join(" "));
    }

    let settings = Settings::load().0;
    let mut mind = company.map(|c| settings.mind_of(c)).or_else(|| settings.mind()).context("Please choose an AI in Autumn's settings first.")?;
    if let Some(m) = model {
        mind = mind.with(&m);
    }
    if let Some(e) = effort {
        anyhow::ensure!(mind.choices().contains(&e), "{} knows these efforts: {}", mind.title(), mind.choices().join(", "));
        mind.effort = e;
    }
    cancel::install()?;
    let interactive = std::io::stdin().is_terminal();
    let home = interactive.then(win::foreground).filter(|h| !h.is_invalid());
    let brain = brain::Brain::new(Some(mind.clone()));
    let mut agent = Agent::new(uia, brain, home, Box::new(move |e| show(&mind, e)), Box::new(ask_user))?;
    agent.dry_run = dry_run;

    if !words.is_empty() {
        return run(&mut agent, &words.join(" "));
    }
    println!("Autumn is ready. Type a command, \"new\" to start fresh, or \"exit\". Esc stops a task.");
    agent.warm_up();
    while let Some(line) = read_line("\nwingman> ") {
        match line.to_lowercase().as_str() {
            "" => {}
            "exit" | "quit" => break,
            "help" => println!("{HELP}"),
            "new" => {
                agent.forget();
                println!("Starting fresh.");
            }
            _ => {
                if let Err(e) = run(&mut agent, &line) {
                    println!("Stopped: {e:#}");
                }
            }
        }
    }
    Ok(())
}

fn inspect(uia: &uia::Uia, title: &str) -> Result<()> {
    let t = title.to_lowercase();
    let w = if t.is_empty() {
        win::describe(win::foreground())
    } else {
        win::list().into_iter().find(|w| w.title.to_lowercase().contains(&t)).context("no such window")?
    };
    let start = std::time::Instant::now();
    let s = uia.snapshot(&w)?;
    println!("{:?} ({}, {}) read in {} ms", w.title, w.process, w.class, start.elapsed().as_millis());
    print!("{}", s.render());
    Ok(())
}
