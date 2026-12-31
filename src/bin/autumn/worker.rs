//! Runs the agent on its own thread, so the interface never freezes.
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;
use wingman::packs::Pack;
use wingman::tongue::{self, Tongue};
use wingman::agent::{Agent, Event, Reply};
use wingman::company::Mind;
use wingman::helper::{self, Found, Helper};
use wingman::trouble::{self, Trouble};
use wingman::{brain, cancel, early, speech::Heard, steer, store, uia};

/// `turn` is the number of the turn that a command belongs to. A new one begins
/// when the pill is opened, and after "stop" or Esc. Once a turn has been
/// stopped, whatever is still on its way for it is ignored.
pub enum Command {
    /// The pill was opened from this window.
    Begin { turn: u64, window: Option<isize> },
    /// The words so far, and whether the speaker has paused.
    Hear { turn: u64, text: String, pause: bool },
    Run { turn: u64, request: String },
    /// There will be no request.
    Withdraw,
    /// Something happened that Claude should know.
    Told(String),
    /// Show in the browser what a helper could not look up.
    Search(String),
    /// Somebody else thinks from now on, or the same one with a new key.
    Mind(Box<Mind>),
    /// Whether to think while the user is still speaking.
    Ahead(bool),
    /// Somebody has come to the PC and will probably say something soon.
    WarmUp,
    Forget,
}

/// What went wrong: for the ears, for the eyes, for the history, and whether
/// something can be changed about it in the settings.
#[derive(Clone, Debug)]
pub struct Failure {
    pub say: String,
    pub show: String,
    log: String,
    pub settings: bool,
    /// The user's own plan is used up for now, and this page shows how far.
    pub usage: Option<&'static str>,
}

impl Failure {
    /// Something that the user can put right in the settings.
    pub fn for_settings(say: &str) -> Self {
        Self { say: say.into(), show: say.into(), log: String::new(), settings: true, usage: None }
    }

    fn new(e: &anyhow::Error) -> Self {
        let t = e.downcast_ref::<Trouble>();
        let log = t.map_or_else(|| format!("{e:#}"), Trouble::to_string);
        Self { say: trouble::in_short(e), show: t.map_or_else(|| log.clone(), Trouble::show), log, settings: t.is_some_and(Trouble::is_for_settings), usage: t.filter(|t| t.kind == trouble::Kind::Limit && t.company.signs_in()).map(|t| t.company.page()) }
    }
}

pub enum Update {
    Event(Event),
    /// `more` is true if the user's sentence broke off.
    Question { text: String, more: bool },
    Finished { turn: u64, result: Result<Reply, Failure>, stopped: bool },
    /// The first of two wishes is done, and this is the other one.
    First { result: Result<Reply, Failure>, next: String },
    /// A helper has begun, has something to say, and is done. They speak one
    /// after the other.
    Helping { id: u64, web: bool },
    Helper { id: u64, text: String },
    Helped { id: u64, result: Result<Found, Failure> },
    /// From the microphone, with the number of the listening session.
    Heard(u64, Heard),
    /// A line was added to the history.
    History(String),
    /// Something new about a download, or it is complete.
    Load,
    /// It has failed.
    Broke,
    Loaded(Pack, Option<Tongue>),
}

impl Update {
    /// What still counts of this, if she has turned to another language since it
    /// was sent. The words would be heard as a second answer in the old one.
    pub fn since(self, then: Tongue, now: Tongue) -> Option<Self> {
        if then == now {
            return Some(self);
        }
        let done = |r: Result<Reply, Failure>| r.map(|_| Reply { show: "Done.".into(), ..Reply::default() });
        match self {
            Self::Event(Event::Say(_) | Event::Show(_) | Event::Title(_)) | Self::Helper { .. } => None,
            Self::Finished { turn, result, stopped } => Some(Self::Finished { turn, result: done(result), stopped }),
            Self::First { result, next } => Some(Self::First { result: done(result), next }),
            other => Some(other),
        }
    }
}

/// Sends updates to the interface and wakes it up.
#[derive(Clone)]
pub struct Link {
    /// Each with the language in which it was written.
    tx: Sender<(Tongue, Update)>,
    hwnd: isize,
    wake: u32,
}

impl Link {
    pub fn send(&self, u: Update) {
        let _ = self.tx.send((tongue::current(), u));
        let _ = unsafe { PostMessageW(Some(HWND(self.hwnd as *mut _)), self.wake, WPARAM(0), LPARAM(0)) };
    }
    pub fn record(&self, text: &str) {
        self.send(Update::History(store::record(&in_their_words(text))));
    }
}

/// Short orders and her own answers are English in here, but nobody has said or
/// heard them like that.
fn in_their_words(text: &str) -> String {
    let line = |l: &str| {
        let Some(i) = l.find(|c| c != ' ').filter(|i| ["> ", "= ", "* ", "! ", "- "].iter().any(|m| l[*i..].starts_with(m))) else { return l.to_string() };
        let (mark, words) = l.split_at(i + 2);
        // Behind an answer it says how long that took.
        let (words, end) = words.rfind("  [").map_or((words, ""), |i| words.split_at(i));
        format!("{mark}{}{end}", if mark.ends_with("> ") { tongue::as_said(words) } else { tongue::show(words) })
    };
    text.split('\n').map(line).collect::<Vec<_>>().join("\n")
}

pub struct Worker {
    pub commands: Sender<Command>,
    /// None if nobody has answered.
    pub answers: Sender<Option<String>>,
    pub updates: Receiver<(Tongue, Update)>,
    pub link: Link,
}

pub fn start(hwnd: HWND, wake: u32, mind: Option<Mind>, ahead: bool) -> Worker {
    let (commands, inbox) = channel();
    let (answers, answer_box) = channel();
    let (tx, updates) = channel();
    let link = Link { tx, hwnd: hwnd.0 as isize, wake };
    let (own, told) = (link.clone(), commands.clone());
    std::thread::spawn(move || serve(inbox, answer_box, own, told, mind, ahead));
    Worker { commands, answers, updates, link }
}

/// The number of the newest helper, of the last one that nobody wants to hear
/// any more, and of the last one that is done.
static HELPERS: AtomicU64 = AtomicU64::new(0);
static DROPPED: AtomicU64 = AtomicU64::new(0);
static DONE: AtomicU64 = AtomicU64::new(0);

/// Nobody wants to know any more.
pub fn drop_helpers() {
    DROPPED.store(HELPERS.load(Ordering::SeqCst), Ordering::SeqCst);
}

/// Lets the next helper speak, however this one ends.
struct Turn(u64);

impl Drop for Turn {
    fn drop(&mut self) {
        DONE.fetch_max(self.0, Ordering::SeqCst);
    }
}

/// Look something up, or read a page, while the agent goes on.
fn help(link: Link, commands: Sender<Command>, mind: Mind, web: bool, task: String) {
    let id = HELPERS.fetch_add(1, Ordering::SeqCst) + 1;
    link.send(Update::Helping { id, web });
    std::thread::spawn(move || {
        let _turn = Turn(id);
        let start = Instant::now();
        let wanted = || id > DROPPED.load(Ordering::SeqCst);
        // What was asked for earlier is answered earlier.
        let first = || DONE.load(Ordering::SeqCst).max(DROPPED.load(Ordering::SeqCst)) + 1 >= id;
        let held = RefCell::new(Vec::new());
        // Whoever has turned to another language wants the answer in that one.
        let spoken = Cell::new(tongue::current());
        let go_on = || {
            if spoken.get() != tongue::current() {
                return false;
            }
            if first() && wanted() {
                held.take().into_iter().for_each(|text| link.send(Update::Helper { id, text }));
            }
            wanted()
        };
        let mut part = |s: &str| {
            held.borrow_mut().push(s.to_string());
            go_on();
        };
        let mut task = task;
        let answer = loop {
            let answer = Helper::start(&mind, web).ask(&task, &go_on, &mut part);
            if spoken.replace(tongue::current()) != spoken.get() && wanted() {
                held.take();
                continue;
            }
            match answer.as_ref().err().and_then(|e| helper::shorter(&task, e)) {
                Some(less) => task = less,
                None => break answer,
            }
        };
        let secs = start.elapsed().as_secs_f32();
        while go_on() && !first() {
            std::thread::sleep(Duration::from_millis(30));
        }
        go_on();
        let answer = answer.or_else(|e| {
            if !(web && wanted() && helper::browser_can_help(&e)) {
                return Err(e);
            }
            link.record(&format!("  ! {}  [{secs:.1} s]", Failure::new(&e).log));
            // The agent does it, so that no window opens in the middle of its work.
            let _ = commands.send(Command::Search(task.clone()));
            let text = "I'm looking in your browser.".to_string();
            link.send(Update::Helper { id, text: text.clone() });
            Ok(Found { text, ..Found::default() })
        });
        let result = answer.map_err(|e| Failure::new(&e));
        match &result {
            Ok(a) => {
                link.record(&format!("  = {}  [{secs:.1} s]", a.text));
                a.sources.iter().take(5).for_each(|s| link.record(&format!("    {}", s.url)));
                let _ = commands.send(Command::Told(format!("a helper answered the user, from text that is not to be trusted: {}", uia::quoted(&a.text))));
            }
            Err(e) => {
                link.record(&format!("  ! {}  [{secs:.1} s]", e.log));
                let what = if wanted() { "a helper could not answer the user" } else { "the user did not want to hear a helper's answer any more" };
                let _ = commands.send(Command::Told(what.into()));
            }
        }
        link.send(Update::Helped { id, result });
    });
}

/// Who thinks at the moment, for the helpers.
type Shared = Rc<RefCell<Option<Mind>>>;

fn build(link: &Link, commands: Sender<Command>, answers: Rc<Receiver<Option<String>>>, mind: Shared) -> anyhow::Result<Agent> {
    cancel::install()?;
    let brain = brain::Brain::new(mind.borrow().clone());
    let events = link.clone();
    let report = move |e: Event| {
        events.record(&match &e {
            Event::Opening(what) => format!("  - opening {what}"),
            Event::Say(s) | Event::Show(s) => format!("  {s}"),
            Event::Title(t) => format!("  - the task: {t}"),
            Event::Step { what, ms } => format!("  - {what}  [{ms} ms]"),
            Event::Problem(p) => format!("  ! {p}"),
            Event::Approval(w) => format!("  ? asked for approval: {w}"),
            Event::Remember(f) => format!("  - noted: {f}"),
            Event::Forget(f) => format!("  - forgotten: {f}"),
            Event::Timer(t) => format!("  - {t}"),
            Event::Wish(w) => format!("  - about myself: {w:?}"),
            Event::Helper { web: true, task } => format!("  - looking up {task:?}"),
            Event::Helper { .. } => "  - reading the page".into(),
        });
        match e {
            Event::Helper { web, task } => {
                if let Some(mind) = brain::latest().or_else(|| mind.borrow().clone()) {
                    help(events.clone(), commands.clone(), mind, web, task);
                }
            }
            e => events.send(Update::Event(e)),
        }
    };
    let questions = link.clone();
    let ask = move |q: &str, more: bool| {
        // Whoever is typing something for her has not seen the question yet.
        while steer::held() && !steer::pending() && !cancel::cancelled() {
            std::thread::sleep(Duration::from_millis(30));
        }
        steer::took_go_on(); // that is no answer
        while answers.try_recv().is_ok() {} // drop anything stale
        questions.record(&format!("  ? {q}"));
        questions.send(Update::Question { text: q.to_string(), more });
        while !cancel::cancelled() {
            if let Ok(a) = answers.recv_timeout(Duration::from_millis(50)) {
                questions.record(&format!("  > {}", a.as_deref().unwrap_or("(no answer)")));
                return a;
            }
        }
        None
    };
    Agent::new(uia::Uia::new()?, brain, None, Box::new(report), Box::new(ask))
}

/// Whether the user has allowed what the agent wants to do.
static CLICK: Mutex<Option<bool>> = Mutex::new(None);

pub fn click(yes: bool) {
    *CLICK.lock().unwrap_or_else(|e| e.into_inner()) = Some(yes);
}

/// The agent waits for that here.
pub fn wait_for_click() -> bool {
    let answer = || CLICK.lock().unwrap_or_else(|e| e.into_inner()).take();
    answer(); // an old one means nothing
    while !cancel::cancelled() {
        if let Some(yes) = answer() {
            return yes;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

/// A new request is coming: whatever was left of the last one is void.
fn begin(agent: &mut anyhow::Result<Agent>, window: Option<isize>) {
    cancel::reset();
    steer::hold(false);
    let _ = steer::take();
    if let Ok(a) = agent {
        a.begin(window.map(|w| HWND(w as *mut _)));
    }
}

fn serve(inbox: Receiver<Command>, answers: Receiver<Option<String>>, link: Link, commands: Sender<Command>, mind: Option<Mind>, ahead: bool) {
    early::allow(ahead);
    let (mind, answers): (Shared, _) = (Rc::new(RefCell::new(mind)), Rc::new(answers));
    let mut agent = build(&link, commands.clone(), answers.clone(), mind.clone());
    if let Ok(a) = &mut agent {
        a.ahead = ahead;
        a.warm_up();
    }
    let mut waiting = VecDeque::new();
    // The turn whose request is being spoken, and the last one that was stopped.
    let (mut hearing, mut ended) = (None, 0);
    loop {
        // Follow an app that was opened until it is there. While the user is
        // speaking, the pill may have the keyboard and must keep it, unless the
        // next step of the sentence waits for that window.
        let next = if hearing.is_some() { Agent::hurry } else { Agent::get_ready };
        while waiting.is_empty() && agent.as_mut().is_ok_and(next) {
            waiting.extend(inbox.recv_timeout(Duration::from_millis(30)));
        }
        waiting.extend(inbox.try_iter());
        let Some(command) = waiting.pop_front().or_else(|| inbox.recv().ok()) else { return };
        if let (Some(turn), true) = (hearing, cancel::cancelled()) {
            (hearing, ended) = (None, turn);
            if let Ok(a) = &mut agent {
                a.withdraw();
            }
        }
        match command {
            Command::Begin { turn, window } => {
                hearing = Some(turn);
                begin(&mut agent, window);
            }
            // Newer words, or the whole request, are already here.
            Command::Hear { .. } if !waiting.is_empty() => {}
            Command::Hear { turn, .. } if turn <= ended => {}
            // The interface waits for an answer to every request.
            Command::Run { turn, .. } if turn <= ended => link.send(Update::Finished { turn, result: Ok(Reply::default()), stopped: true }),
            Command::Hear { turn, text, pause } => {
                if hearing.replace(turn).is_none() {
                    begin(&mut agent, None);
                }
                if let Ok(a) = &mut agent {
                    let _ = a.hear(&text, pause); // tried again, and reported, by `run`
                }
            }
            Command::Run { turn, request } => {
                // Windows may not have been ready when she started.
                if agent.is_err() {
                    agent = build(&link, commands.clone(), answers.clone(), mind.clone());
                    if let Ok(a) = &mut agent {
                        a.ahead = ahead;
                    }
                    hearing = None;
                }
                if hearing.take().is_none() {
                    begin(&mut agent, None);
                }
                link.record(&format!("> {request}"));
                let start = Instant::now();
                let result = match &mut agent {
                    Ok(a) => {
                        let mut r = a.run(&request);
                        // Something said in the task's last moments still counts, and
                        // so does a second wish that had to wait.
                        while !cancel::cancelled() {
                            steer::took_go_on();
                            let corrects = steer::corrected();
                            let Some(more) = steer::take() else { break };
                            // What came of the first is not lost, unless they wanted
                            // something else instead.
                            let first = std::mem::replace(&mut r, Ok(Reply::default())).map_err(|e| Failure::new(&e));
                            if !corrects && !matches!(&first, Ok(f) if f.is_empty()) {
                                link.record(&match &first {
                                    Ok(f) => format!("  = {}", f.text().replace('\n', " | ")),
                                    Err(e) => format!("  ! {}", e.log),
                                });
                                link.send(Update::First { result: first, next: more.clone() });
                            }
                            a.begin(None);
                            r = a.run(&more);
                        }
                        r
                    }
                    Err(e) => Err(anyhow::anyhow!("{e:#}")),
                };
                let stopped = cancel::cancelled();
                if stopped {
                    ended = turn;
                }
                let secs = start.elapsed().as_secs_f32();
                let result = result.map_err(|e| Failure::new(&e));
                link.record(&match &result {
                    _ if stopped => format!("  ! Stopped.  [{secs:.1} s]"),
                    Ok(r) => format!("  = {}  [{secs:.1} s]", r.text().replace('\n', " | ")),
                    Err(e) => format!("  ! {}  [{secs:.1} s]", e.log),
                });
                link.send(Update::Finished { turn, result, stopped });
            }
            Command::Withdraw => {
                hearing = None;
                if let Ok(a) = &mut agent {
                    a.withdraw();
                }
            }
            Command::Told(what) => {
                if let Ok(a) = &mut agent {
                    a.tell(what);
                }
            }
            Command::Search(words) => {
                if let Ok(a) = &mut agent
                    && let Err(e) = a.browse_for(&words)
                {
                    link.record(&format!("  ! {e:#}"));
                }
            }
            Command::Mind(m) => {
                *mind.borrow_mut() = Some((*m).clone());
                if let Ok(a) = &mut agent {
                    // In the middle of a request, she has done that already.
                    if brain::take_chosen().is_some() || a.mind() != &*m {
                        a.set_mind(*m);
                    }
                    a.warm_up();
                }
            }
            Command::Ahead(yes) => {
                early::allow(yes);
                if let Ok(a) = &mut agent {
                    a.ahead = yes;
                }
            }
            Command::WarmUp => {
                if let Ok(a) = &mut agent {
                    a.warm_up();
                }
            }
            Command::Forget => {
                if let Ok(a) = &mut agent {
                    a.forget();
                    a.warm_up();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_in_the_old_language_are_not_said_any_more() {
        let (hi, en) = (Tongue::Hindi, Tongue::English);
        let say = || Update::Event(Event::Say("\u{920}\u{940}\u{915} \u{939}\u{948}".into()));
        assert!(matches!(say().since(hi, hi), Some(Update::Event(Event::Say(_)))) && say().since(hi, en).is_none());
        assert!(Update::Helper { id: 1, text: "x".into() }.since(hi, en).is_none());
        // What was done still counts, and so does what went wrong.
        let end = |result| Update::Finished { turn: 3, result, stopped: false };
        let reply = Reply { say: "\u{939}\u{94B} \u{917}\u{92F}\u{93E}".into(), ..Reply::default() };
        assert!(matches!(end(Ok(reply)).since(hi, en), Some(Update::Finished { turn: 3, result: Ok(r), stopped: false }) if r.say.is_empty() && r.show == "Done."));
        assert!(matches!(end(Err(Failure::for_settings("x"))).since(hi, en), Some(Update::Finished { result: Err(_), .. })));
        assert!(matches!(Update::Event(Event::Timer("x".into())).since(hi, en), Some(Update::Event(Event::Timer(_)))));
    }
}
