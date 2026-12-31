//! A conversation with an AI company, or with a model on this PC. Whoever
//! answers there forgets everything at once, so the whole conversation is sent
//! with every question.
use crate::brain::Piece;
use crate::chatgpt::{self, Soon};
use crate::company::{Company, Mind, rank};
use crate::net::{self, Address, Answer, Exchange, Part, Request};
use crate::trouble::{self, Kind, Trouble};
use crate::wire::{self, Ask, Reader, Shape, Sign, Source, Turn};
use crate::{keys, runner};
use crate::small::{self, Mend};
use anyhow::{Context, Result};
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Give up on an answer after this long without a sign of life. Models at home
/// and long thoughts take more time.
const SILENCE: Duration = Duration::from_secs(60);
const PATIENCE: Duration = Duration::from_secs(5 * 60);
/// Long conversations take longer and cost more, so a new one begins beyond
/// this many letters. At home there is less room.
const LONG: usize = 40_000;
const LONG_NEAR: usize = 24_000;
/// After this time a conversation is over.
const STALE: Duration = Duration::from_secs(45 * 60);
/// Servers close a connection that has not been used for a while, and Ollama
/// takes a model out of the memory. So does the server that Autumn starts, a
/// little later than this.
const IDLE: Duration = Duration::from_secs(20);
const UNLOADED: Duration = Duration::from_secs(25 * 60);
const ASLEEP: Duration = Duration::from_secs(14 * 60);
/// The user's own server was not there. Look again after this time.
const GONE: Duration = Duration::from_secs(10 * 60);
/// No answer has so many letters.
const ENDLESS: usize = 100_000;
/// Longer than this, nobody wants to wait for a second try.
const SOON: Duration = Duration::from_secs(8);
const NO_PICTURE: &str = "\n(There was a picture here, but this model cannot see any. Work with the text alone.)";
const NO_STEP: &str = "\n(You wrote that it is done, but you wrote no step, so nothing has happened. Write the step that does it, or say honestly that you cannot.)";
const SORRY: &str = "{\"done\":true,\"say\":\"Sorry, I did not find a way to do that.\"}\n";

pub struct Api {
    mind: Mind,
    /// Where to ask, if that is not where the company usually is.
    to: Option<Address>,
    key: String,
    /// What the last question was sent with, and whether it was refused. That
    /// is tried once with another one for each question.
    pass: String,
    pass_refused: bool,
    renewed: bool,
    /// It is being renewed, and the question waits for that.
    soon: Option<Soon>,
    prompt: String,
    search: bool,
    /// A small model writes steps: see small.rs. It gets everything that counts
    /// with each question, and nothing of what was said before.
    small: bool,
    /// It has to write lines by itself, or the user should know that it cannot.
    strict: bool,
    mend: Mend,
    /// It has been told once already that nothing has happened.
    doubted: bool,
    talk: String,
    turns: Vec<Turn>,
    shape: Shape,
    flight: Option<Flight>,
    /// An answer whose end nobody waits for, and what was heard of it.
    tail: Option<(String, Receiver<Option<Turn>>)>,
    /// What a server on this PC does beforehand, and how it calls the model.
    loading: Option<Loading>,
    /// What it has read last.
    read: String,
    served: Option<String>,
    /// Where the model runs that Autumn has started herself, the key for it, and
    /// since when; or why that was not possible.
    own: Option<(Address, String, Instant)>,
    refused: Option<Trouble>,
    last: Option<Instant>,
    /// When something was last said in this conversation.
    spoke: Option<Instant>,
    /// Where an answer from the web comes from, and what was searched for.
    pub sources: Vec<Source>,
    pub queries: Vec<String>,
}

/// Getting a model into the memory, or letting it read.
struct Loading {
    thread: JoinHandle<Loaded>,
    /// The beginning of the next question, as far as anybody knows.
    text: String,
    /// Nobody needs it any more.
    off: Arc<AtomicBool>,
}

/// What came of it.
#[derive(Default)]
struct Loaded {
    served: Option<String>,
    /// Where it is, if Autumn has started it.
    own: Option<(Address, String)>,
    refused: Option<Trouble>,
}

/// A question on its way, and what has come back.
struct Flight {
    /// None until it is time to ask.
    exchange: Option<Exchange>,
    at: Instant,
    tries: u32,
    status: u16,
    wait: Option<Duration>,
    /// The answer, if it is an error.
    body: Vec<u8>,
    reader: Reader,
    signs: VecDeque<Sign>,
    /// What has been passed on.
    text: String,
    raw: Vec<Value>,
    heard: Instant,
}

impl Flight {
    /// Read to the end. Nobody hears the rest, but it belongs to the conversation,
    /// and only then can the connection be used again.
    fn rest(mut self) -> Option<Turn> {
        let until = Instant::now() + Duration::from_secs(3);
        loop {
            while let Some(sign) = self.signs.pop_front() {
                match sign {
                    Sign::Text(t) => self.text += &t,
                    Sign::Raw(raw) => self.raw = raw,
                    Sign::End { .. } => {
                        self.exchange?.finish();
                        return Some(Turn { text: self.text, raw: self.raw, ..Default::default() });
                    }
                    Sign::Wrong(_) => return None,
                    Sign::Source(_) | Sign::Query(_) => {}
                }
            }
            match self.exchange.as_mut()?.next(until.saturating_duration_since(Instant::now())).ok()?? {
                Part::Data(d) => self.signs.extend(self.reader.feed(&d)),
                Part::End => self.signs.extend(self.reader.end()),
                Part::Head(_) => {}
            }
        }
    }
}

impl Api {
    pub fn new(mind: Mind, prompt: &str) -> Self {
        let key = if mind.company.may_have_key() { keys::load(mind.company.id(), &mind.place()).unwrap_or_default() } else { String::new() };
        Self::with(mind, prompt, key, None)
    }

    pub fn with(mind: Mind, prompt: &str, key: String, to: Option<Address>) -> Self {
        Self {
            mind, to, key, prompt: prompt.to_string(), search: false, small: false, strict: false, mend: Mend::default(), doubted: false, talk: random_id(), turns: Vec::new(), shape: Shape::default(),
            pass: String::new(), pass_refused: false, renewed: false, soon: None, flight: None, tail: None, loading: None, read: String::new(), served: None, own: None, refused: None, last: None, spoke: None, sources: Vec::new(), queries: Vec::new(),
        }
    }

    /// Answers come from the web.
    pub fn searching(mut self) -> Self {
        self.search = true;
        self
    }

    /// The answers are steps, and not a text for the user.
    pub fn driving(mut self) -> Self {
        self.small = self.mind.small();
        self
    }

    /// Whoever is on trial gets no help with an answer that is no line at all.
    pub fn strict(mut self) -> Self {
        self.strict = true;
        self
    }

    fn trouble(&self, kind: Kind, detail: &str) -> anyhow::Error {
        Trouble::new(self.mind.company, kind, detail).into()
    }

    fn address(&self) -> Result<Address> {
        let address = match &self.to {
            _ if let Some((a, ..)) = &self.own => a.clone(),
            Some(a) => a.clone(),
            None if let Some(t) = &self.refused => return Err(t.clone().into()),
            None => self.mind.address().map_err(|e| self.trouble(Kind::Away, &format!("{e:#}")))?,
        };
        if !address.is_private() {
            return Err(self.trouble(Kind::Told, "The address has to begin with https://, or others could read along."));
        }
        Ok(address)
    }

    fn key(&self) -> &str {
        self.own.as_ref().map_or(&self.key, |o| &o.1)
    }

    /// There is nothing that proves to the company who is asking.
    fn is_locked(&self) -> bool {
        let c = self.mind.company;
        self.key.is_empty() && if c.signs_in() { chatgpt::account().is_none() } else { c.needs_key() }
    }

    /// The effort may only change how the next question is asked.
    pub fn set_effort(&mut self, mind: &Mind) {
        self.mind = mind.clone();
        self.shape = Shape::default();
    }

    // ---- Between two questions ----

    /// The user is about to say something. Open the connection, so that it is
    /// there when it is needed.
    pub fn warm_up(&mut self) {
        self.settle();
        let near = self.is_near();
        let fresh = if self.own.is_some() { ASLEEP } else if near { UNLOADED } else { IDLE };
        if self.flight.is_some() || self.last.is_some_and(|l| l.elapsed() < fresh) || self.is_loading() {
            return;
        }
        if near {
            return self.load("Hello");
        }
        let Ok(to) = self.address() else { return };
        if self.is_locked() {
            return;
        }
        self.last = Some(Instant::now());
        if self.mind.company.signs_in() {
            // This also renews what proves who is asking, before it is needed.
            let (key, soon) = (self.key.clone(), if self.key.is_empty() { chatgpt::token().ok() } else { None });
            std::thread::spawn(move || {
                let Ok(key) = soon.map_or(Ok(key), Soon::wait) else { return };
                let ping = Request { to, path: "/models".into(), headers: wire::headers(Company::Plan, &key), body: None };
                let _ = net::fetch(ping, Duration::from_secs(10));
            });
            return;
        }
        let path = match self.mind.company {
            Company::OpenRouter => "/key".into(),
            Company::Claude => "/models?limit=1".into(),
            Company::Gemini => "/models?pageSize=1".into(),
            Company::OpenAi | Company::Grok => format!("/models/{}", self.mind.model),
            _ => "/models".into(),
        };
        let ping = Request { to, path, headers: wire::headers(self.mind.company, &self.key), body: None };
        std::thread::spawn(move || net::fetch(ping, Duration::from_secs(10)).map(|a: Answer| a.status));
    }

    /// The model is on this PC and small, so it can read the screen while the
    /// user is still speaking. That costs nothing here.
    pub fn reads_ahead(&self) -> bool {
        self.small && self.mind.stays_here()
    }

    /// The next question will begin like this. Whatever the server has read by
    /// then need not be read again.
    pub fn read_ahead(&mut self, about: &str, screen: &str) {
        self.settle();
        let text = small::early(about, screen);
        let known = self.read == text && self.last.is_some_and(|l| l.elapsed() < UNLOADED);
        if known || !self.reads_ahead() || self.flight.is_some() || self.is_loading() && !self.give_way(&text) {
            return;
        }
        self.load(&text);
    }

    /// Stop reading what will not be asked. False if that is still needed, and
    /// it always is if the server is only getting ready.
    fn give_way(&mut self, text: &str) -> bool {
        let Some(l) = &self.loading else { return true };
        let same = l.text.bytes().zip(text.bytes()).take_while(|(a, b)| a == b).count();
        if same * 2 >= l.text.len() || l.text == "Hello" {
            return false;
        }
        l.off.store(true, Relaxed);
        self.read.clear();
        // Only this thread knows where her own model is to be found. It ends soon.
        if self.own.is_none() && matches!(self.mind.company, Company::Here | Company::Other) {
            return false;
        }
        self.loading = None;
        true
    }

    fn load(&mut self, text: &str) {
        let company = self.mind.company;
        // Her own model has to be started first, and so has the one on another
        // server of this PC, if that does not answer.
        let own = self.own.as_ref().is_some_and(|o| company == Company::Here || o.2.elapsed() < GONE);
        if !own {
            self.own = None;
        }
        let to = match self.address() {
            Ok(to) => Some(to),
            Err(_) if company == Company::Here => None,
            Err(_) => return,
        };
        self.refused = None;
        self.last = Some(Instant::now());
        self.read = text.into();
        let turns = [Turn { user: true, text: text.into(), ..Default::default() }];
        let shape = Shape { whole: true, loose: true, ..self.shape.clone() };
        let ask = Ask { mind: &self.mind, prompt: &self.prompt, turns: &turns, search: false, small: self.small, talk: &self.talk, shape: &shape };
        let place = to.clone().unwrap_or_else(runner::nowhere);
        let (mut hello, headers) = (wire::request(&ask, &place, self.key()), wire::headers(company, self.key()));
        let (model, served, room) = (self.mind.model.clone(), self.served.clone(), wire::context(&self.mind));
        let off = Arc::new(AtomicBool::new(false));
        let stop = off.clone();
        let thread = std::thread::spawn(move || {
            let mut all = Loaded::default();
            let alone = company == Company::Other && !own && to.as_ref().is_some_and(|t| t.is_here() && !net::answers(t));
            if company == Company::Here || own || alone {
                match runner::wake(&model, company) {
                    Ok(Some((at, key))) => {
                        (hello.to, hello.headers) = (at.clone(), wire::headers(company, &key));
                        all.own = Some((at, key));
                    }
                    // It is not on this PC, so the other server is asked after all.
                    Ok(None) => {}
                    Err(t) => {
                        all.refused = Some(t);
                        return all;
                    }
                }
            } else if company == Company::Other && to.as_ref().is_some_and(Address::is_here) {
                runner::stop(); // the user's own server is back
            }
            let name = served.or_else(|| if company == Company::LmStudio { make_room(to.as_ref()?, &headers, &model, room) } else { None });
            // Reading the long beginning takes a small model some seconds.
            let until = Instant::now() + Duration::from_secs(180);
            if let Ok(mut x) = net::send(one_word(hello, name.as_deref())) {
                while Instant::now() < until && !stop.load(Relaxed) {
                    match x.next(Duration::from_millis(20)) {
                        Ok(Some(Part::End)) => {
                            x.finish();
                            break;
                        }
                        Err(_) => break,
                        _ => {}
                    }
                }
            }
            all.served = name;
            all
        });
        self.loading = Some(Loading { thread, text: text.into(), off });
    }

    pub fn is_near(&self) -> bool {
        self.mind.company.is_local() || self.mind.company == Company::Other && self.address().is_ok_and(|a| a.is_near())
    }

    fn is_loading(&mut self) -> bool {
        if let Some(l) = self.loading.take_if(|l| l.thread.is_finished()) {
            let all = l.thread.join().unwrap_or_default();
            (self.served, self.refused) = (all.served, all.refused);
            let since = self.own.as_ref().map_or_else(Instant::now, |o| o.2);
            self.own = all.own.map(|(at, key)| (at, key, since));
        }
        self.loading.is_some()
    }

    /// Get ready to ask. True if nothing has been said yet.
    pub fn open(&mut self) -> bool {
        self.stop();
        self.settle();
        if self.small || self.spoke.is_some_and(|l| l.elapsed() > STALE) {
            self.turns.clear();
        }
        // Every round of a task adds a whole screen.
        self.keep_below(match self.mind.company {
            _ if self.is_near() => LONG_NEAR,
            // Nobody knows how much room there is.
            Company::Other => LONG * 3 / 2,
            _ => 4 * LONG,
        });
        self.turns.is_empty()
    }

    /// Between tasks: begin again if the conversation has become long.
    pub fn tidy(&mut self) {
        self.keep_below(if self.is_near() { LONG_NEAR } else { LONG });
    }

    fn keep_below(&mut self, most: usize) {
        let size: usize = self.turns.iter().map(|t| t.text.len() + if t.jpeg.is_some() { 4_000 } else { 0 }).sum();
        if size > most {
            self.reset();
        }
    }

    pub fn reset(&mut self) {
        (self.flight, self.tail) = (None, None);
        self.turns.clear();
        self.talk = random_id();
    }

    /// Wait for the end of an answer that nobody listens to any more. It has
    /// normally arrived long ago.
    fn settle(&mut self) {
        if let Some((said, rest)) = self.tail.take() {
            let turn = rest.recv_timeout(Duration::from_secs(1)).ok().flatten().unwrap_or(Turn { text: said, ..Default::default() });
            if !turn.text.trim().is_empty() {
                self.turns.push(turn);
            }
        }
    }

    // ---- A question ----

    pub fn send(&mut self, text: &str, jpeg: Option<&[u8]>) -> Result<()> {
        use base64::Engine;
        self.open();
        if self.is_locked() {
            return Err(self.trouble(Kind::NoKey, ""));
        }
        if self.mind.model.is_empty() {
            return Err(self.trouble(Kind::Model, "No model has been chosen yet."));
        }
        let mut turn = Turn { user: true, text: text.to_string(), ..Default::default() };
        match jpeg {
            Some(j) if self.mind.sees => turn.jpeg = Some(base64::engine::general_purpose::STANDARD.encode(j)),
            Some(_) => turn.text += NO_PICTURE,
            None => {}
        }
        self.turns.push(turn);
        // Another model may run there now.
        if self.own.as_ref().is_some_and(|o| !runner::serves(&o.0)) {
            (self.own, self.last) = (None, None);
        }
        let first = match self.mind.company {
            // Without being told, it would give the model too little room.
            Company::LmStudio | Company::Here => true,
            Company::Other => self.address().is_ok_and(|a| a.is_here() && !net::answers(&a)),
            _ => false,
        };
        if self.last.is_none() && first {
            self.warm_up();
        }
        self.sources.clear();
        self.queries.clear();
        (self.doubted, self.renewed) = (false, false);
        self.give_way(text);
        let gone = self.fly(Instant::now(), 0);
        if gone.is_err() {
            self.turns.pop();
            (self.own, self.last) = (None, None);
        }
        gone
    }

    /// Put the question on its way, now or when the time has come.
    fn fly(&mut self, at: Instant, tries: u32) -> Result<()> {
        let now = Instant::now();
        self.soon = None;
        if self.small {
            self.mend = Mend::new(self.turns.last().map_or("", |t| &t.text));
        }
        let exchange = if at <= now && !self.is_loading() { self.exchange()? } else { None };
        self.flight = Some(Flight {
            exchange, at, tries, status: 0, wait: None, body: Vec::new(), reader: Reader::new(self.mind.company, self.search), signs: VecDeque::new(),
            text: String::new(), raw: Vec::new(), heard: now,
        });
        Ok(())
    }

    /// None as long as there is nothing yet that proves who is asking. Whoever
    /// asks for the answer can stop this at any time.
    fn exchange(&mut self) -> Result<Option<Exchange>> {
        // Somebody who has signed in proves it with something that soon ends.
        self.pass = if self.mind.company.signs_in() && self.key.is_empty() {
            let soon = match self.soon.take() {
                Some(soon) => soon,
                None if self.pass_refused => chatgpt::another_token(&self.pass),
                None => chatgpt::token()?,
            };
            let Some(pass) = soon.next(Duration::ZERO)? else {
                self.soon = Some(soon);
                return Ok(None);
            };
            pass
        } else {
            self.key().to_string()
        };
        self.pass_refused = false;
        let mut mind = self.mind.clone();
        if let Some(name) = &self.served {
            mind.model = name.clone();
        }
        let ask = Ask { mind: &mind, prompt: &self.prompt, turns: &self.turns, search: self.search, small: self.small, talk: &self.talk, shape: &self.shape };
        net::send(wire::request(&ask, &self.address()?, &self.pass)).map(Some).map_err(|e| Trouble::from_error(self.mind.company, e).into())
    }

    /// The next part of the answer, or None if nothing arrived within `wait`.
    pub fn next(&mut self, wait: Duration) -> Result<Option<Piece>> {
        let mut piece = self.step(wait);
        if let Err(e) = &piece
            && self.own.is_some()
            && e.downcast_ref::<Trouble>().is_some_and(|t| matches!(t.kind, Kind::Away | Kind::Broken))
        {
            piece = Err(self.trouble(Kind::Told, "The model on this PC does not answer. Something else may be using your graphics card."));
        }
        if piece.is_err() {
            // The question itself may be the reason, so it must not come again.
            self.reset();
            // What was ready may be gone, or was never there.
            (self.own, self.last) = (None, None);
        }
        piece
    }

    fn step(&mut self, wait: Duration) -> Result<Option<Piece>> {
        let until = Instant::now() + wait;
        let company = self.mind.company;
        let slow = self.is_near() || self.mind.effort().is_some_and(|e| rank(&e) > 2);
        loop {
            let loading = self.is_loading();
            let f = self.flight.as_mut().context("nothing was asked")?;
            if let Some(sign) = f.signs.pop_front() {
                match sign {
                    Sign::Text(t) => {
                        let t = if self.small { self.mend.feed(&t) } else { t };
                        if t.is_empty() {
                            continue;
                        }
                        f.text += &t;
                        // A small model can repeat itself for ever, and not
                        // every server stops it.
                        if f.text.len() > ENDLESS {
                            return Err(self.trouble(Kind::Broken, "The answer did not come to an end."));
                        }
                        return Ok(Some(Piece::Text(t)));
                    }
                    Sign::Raw(raw) => f.raw = raw,
                    Sign::Source(s) if !self.sources.iter().any(|o| o.url == s.url) => self.sources.push(s),
                    Sign::Source(_) => {}
                    Sign::Query(q) => self.queries.push(q),
                    Sign::End { cut } if self.small && !self.mend.over => {
                        let rest = self.mend.end(cut || self.strict);
                        if !self.mend.lied() {
                            f.signs.push_front(Sign::End { cut });
                            f.text += &rest;
                            return Ok(Some(Piece::Text(rest)));
                        }
                        if std::mem::replace(&mut self.doubted, true) {
                            // It does it again, and the user must not believe it.
                            f.signs.push_front(Sign::End { cut });
                            return Ok(Some(Piece::Text(SORRY.into())));
                        }
                        let tries = f.tries;
                        if let Some(x) = self.flight.take().and_then(|f| f.exchange) {
                            x.finish();
                        }
                        if let Some(t) = self.turns.last_mut() {
                            t.text += NO_STEP;
                        }
                        self.fly(Instant::now(), tries)?;
                    }
                    Sign::End { .. } => {
                        let f = self.flight.take().expect("looked at above");
                        // Claude refuses a conversation with an empty answer in it.
                        if !f.text.trim().is_empty() {
                            self.turns.push(Turn { text: f.text, raw: f.raw, ..Default::default() });
                        }
                        if let Some(x) = f.exchange {
                            x.finish();
                        }
                        (self.last, self.spoke) = (Some(Instant::now()), Some(Instant::now()));
                        return Ok(Some(Piece::End));
                    }
                    Sign::Wrong(t) => self.again(t)?,
                }
                continue;
            }
            let now = Instant::now();
            let Some(exchange) = f.exchange.as_mut() else {
                if now >= f.at && !loading && let Some(exchange) = self.exchange()? {
                    let f = self.flight.as_mut().expect("looked at above");
                    (f.exchange, f.heard) = (Some(exchange), Instant::now());
                } else if now >= until {
                    return Ok(None);
                } else {
                    std::thread::sleep(Duration::from_millis(10).min(until - now));
                }
                continue;
            };
            let part = match exchange.next(until.saturating_duration_since(now)) {
                Ok(Some(part)) => part,
                Ok(None) if f.reader.done && f.heard.elapsed() > Duration::from_secs(1) => Part::End,
                Ok(None) if f.heard.elapsed() > if slow { PATIENCE } else { SILENCE } => return Err(self.trouble(Kind::Broken, "There was no answer for too long.")),
                Ok(None) => return Ok(None),
                Err(e) => {
                    self.again(Trouble::from_error(company, e))?;
                    continue;
                }
            };
            f.heard = Instant::now();
            let fine = (200..300).contains(&f.status);
            match part {
                Part::Head(status) => (f.status, f.wait) = (status, pause(exchange)),
                Part::Data(d) if fine => f.signs.extend(f.reader.feed(&d)),
                Part::End if fine => f.signs.extend(f.reader.end()),
                Part::Data(d) => f.body.extend(d.iter().take(100_000_usize.saturating_sub(f.body.len()))),
                Part::End => {
                    let mut t = trouble::read(company, f.status, &f.body, &self.pass);
                    if company.signs_in() && self.key.is_empty() && String::from_utf8_lossy(&f.body).contains("chatpass_v2_scope") {
                        chatgpt::needs_permission();
                    }
                    // Some say it only in words.
                    t.wait = f.wait.or(t.wait);
                    self.again(t)?;
                }
            }
        }
    }

    /// Ask in another way, or once more, if that may help. But once somebody has
    /// heard a part of the answer, it must not come again: every line of it may
    /// have been carried out.
    fn again(&mut self, t: Trouble) -> Result<()> {
        let mut f = self.flight.take().context("nothing was asked")?;
        if !f.text.is_empty() {
            // Gemini wrote its lines as if they were a program, and stopped in
            // the middle. What has arrived counts, and from now on it is asked
            // in the other way.
            let framed = wire::simpler(&self.shape, &self.mind, &t).filter(|s| s.framed && !self.shape.framed);
            let Some(shape) = framed else { return Err(t.into()) };
            self.shape = shape;
            (f.signs, f.raw) = ([Sign::End { cut: true }].into(), Vec::new());
            self.flight = Some(f);
            return Ok(());
        }
        let mut at = Instant::now();
        match t.kind {
            _ if self.mind.company == Company::OpenAi && self.to.is_none() && region(&t.detail).is_some() => self.to = region(&t.detail),
            // It may have been taken back before its time.
            Kind::Key if self.mind.company.signs_in() && self.key.is_empty() && !self.renewed => (self.pass_refused, self.renewed) = (true, true),
            // A new one did not help, so nobody has signed the user out.
            Kind::Key if self.mind.company.signs_in() && self.key.is_empty() => return Err(Trouble { kind: Kind::Denied, ..t }.into()),
            Kind::Blind if self.turns.iter().any(|t| t.jpeg.is_some()) => {
                self.mind.sees = false;
                for turn in self.turns.iter_mut().filter(|t| t.jpeg.is_some()) {
                    turn.jpeg = None;
                    turn.text += NO_PICTURE;
                }
            }
            // It has been taken out of the memory again.
            Kind::Model if f.tries < 2 && self.served.take().is_some() => {
                self.last = None;
                self.warm_up();
            }
            Kind::Field => match wire::simpler(&self.shape, &self.mind, &t).filter(|_| f.tries < 6) {
                Some(shape) => self.shape = shape,
                None => {
                    // It was not the way of asking, so that need not change.
                    self.shape = Shape::default();
                    return Err(t.into());
                }
            },
            // Her own server has come to its end, as it can if somebody else
            // needs the graphics card. A new one takes what is left of it.
            Kind::Away | Kind::Broken if f.tries < 2 && self.own.is_some() && runner::has_died() => {
                (self.own, self.last) = (None, None);
                self.warm_up();
            }
            // A limit for a minute is not over after a second, but some count
            // the questions in each second.
            Kind::Slow if t.wait.is_none() && (f.tries > 0 || self.mind.company == Company::Gemini) => return Err(t.into()),
            _ if t.may_pass() && f.tries < 2 => {
                let wait = t.wait.unwrap_or(if t.kind == Kind::Broken { Duration::ZERO } else { Duration::from_secs(1 + u64::from(f.tries)) });
                if wait > SOON {
                    return Err(t.into());
                }
                at += wait;
            }
            _ => return Err(t.into()),
        }
        self.fly(at, f.tries + 1)
    }

    /// Give up the answer that is being written. The conversation goes on, with
    /// the lines that were complete.
    pub fn stop(&mut self) {
        if let Some(mut f) = self.flight.take() {
            let text = wire::complete(&f.text, self.shape.framed);
            if !text.is_empty() {
                let raw = f.reader.so_far(&text);
                self.turns.push(Turn { text, raw, ..Default::default() });
            }
        }
    }

    /// Nobody waits for the rest of the answer, which is about to end by itself.
    pub fn leave(&mut self) {
        if let Some(f) = self.flight.take() {
            let (tx, rest) = channel();
            self.tail = Some((f.text.clone(), rest));
            (self.last, self.spoke) = (Some(Instant::now()), Some(Instant::now()));
            std::thread::spawn(move || tx.send(f.rest()));
        }
    }

    /// Take back the last question, as if it had never been asked.
    pub fn undo(&mut self) {
        self.flight = None;
        self.tail = None;
        if let Some(i) = self.turns.iter().rposition(|t| t.user) {
            self.turns.truncate(i);
        }
    }
}

/// When the company wants to be asked again.
fn pause(x: &Exchange) -> Option<Duration> {
    if x.header("x-should-retry").as_deref() == Some("false") {
        return Some(Duration::MAX);
    }
    let number = |name: &str| x.header(name)?.parse::<f64>().ok();
    let short = |name: &str| number(name).filter(|n| (0.0..1e6).contains(n));
    // OpenRouter tells the moment when it goes on.
    let until = || {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs_f64();
        number("x-ratelimit-reset").map(|n| n / 1000.0 - now).filter(|n| (0.0..1e6).contains(n))
    };
    short("retry-after-ms").map(|n| n / 1000.0).or_else(|| short("retry-after")).or_else(until).map(Duration::from_secs_f64)
}

/// OpenAI has servers for some regions, and the keys that belong to them work
/// nowhere else. The error says which one it is.
fn region(why: &str) -> Option<Address> {
    let end = why.find(".api.openai.com")?;
    let name: String = why[..end].chars().rev().take_while(|c| c.is_ascii_alphanumeric()).collect::<Vec<_>>().into_iter().rev().collect();
    if name.is_empty() { None } else { Address::read(&format!("https://{name}.api.openai.com/v1")).ok() }
}

/// Only the beginning has to be read, and nobody needs the answer. `name` is
/// what the server calls the model, if that is something else.
fn one_word(mut r: Request, name: Option<&str>) -> Request {
    let body = r.body.take().unwrap_or_default();
    if let Ok(mut v) = serde_json::from_slice::<Value>(&body) {
        if let Some(name) = name {
            v["model"] = name.into();
        }
        if v["options"].is_object() {
            v["options"]["num_predict"] = 1.into();
        } else {
            v["max_tokens"] = 1.into();
        }
        r.body = Some(v.to_string().into_bytes());
    }
    r
}

/// LM Studio gives a model less room than a conversation needs, unless it is
/// told so when the model is loaded. Returns the name of the loaded one.
fn make_room(to: &Address, headers: &[(&'static str, String)], model: &str, room: u32) -> Option<String> {
    let ask = |path: &str, body: Option<Value>, limit| {
        let r = Request { to: to.clone(), path: path.into(), headers: headers.to_vec(), body: body.map(|b| b.to_string().into_bytes()) };
        net::fetch(r, limit).ok().and_then(|a| serde_json::from_slice::<Value>(&a.body).ok())
    };
    let all = ask("/api/v1/models", None, Duration::from_secs(5))?;
    let model = all["models"].as_array()?.iter().find(|m| m["key"] == model)?;
    let room = model["max_context_length"].as_u64().unwrap_or(u64::MAX).min(room.into());
    let there = model["loaded_instances"].as_array().into_iter().flatten().find(|i| i["config"]["context_length"].as_u64().unwrap_or(0) >= room);
    let name = match there {
        Some(i) => i["id"].clone(),
        None => ask("/api/v1/models/load", Some(json!({"model": model["key"], "context_length": room, "echo_load_config": true})), Duration::from_secs(180))?["instance_id"].clone(),
    };
    Some(name.as_str()?.to_string())
}

/// A name for a conversation, which says nothing about anybody.
fn random_id() -> String {
    use std::hash::{BuildHasher, Hasher};
    let part = || std::collections::hash_map::RandomState::new().build_hasher().finish();
    format!("{:016x}{:016x}", part(), part())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::helper::Helper;
    use crate::net::tests::{request, server};
    use std::io::{BufReader, Write};
    use std::sync::{Arc, Mutex};

    type Log = Arc<Mutex<Vec<Value>>>;

    /// A server that answers each question with the next of these: a number for
    /// an error, and the words of the reply or of the error.
    fn answers(all: &[(u16, &str)]) -> (Address, Log) {
        let (log, all) = (Log::default(), Mutex::new(all.iter().map(|(n, t)| (*n, t.to_string())).collect::<VecDeque<_>>()));
        let kept = log.clone();
        let address = server(move |c| {
            let (mut from, mut to) = (BufReader::new(c.try_clone().unwrap()), c);
            while let Some((_, body)) = request(&mut from) {
                kept.lock().unwrap().push(serde_json::from_str(&body).unwrap());
                let (status, text) = all.lock().unwrap().pop_front().expect("asked too often");
                let chunk = |text: &str| json!({"choices": [{"delta": {"content": text}, "finish_reason": null}]});
                let body = match status {
                    200 => format!("data: {}\n\ndata: {}\n\ndata: [DONE]\n\n", chunk(&text), json!({"choices": [{"delta": {}, "finish_reason": "stop"}]})),
                    // Nothing more comes, and nobody knows whether it will.
                    0 => format!("data: {}\n\n", chunk(&text)),
                    _ => json!({"error": {"message": text}}).to_string(),
                };
                let length = if status == 0 { 100_000 } else { body.len() };
                // The question may have been taken back in the meantime.
                if write!(to, "HTTP/1.1 {} x\r\nContent-Length: {length}\r\n\r\n{body}", if status == 0 { 200 } else { status }).is_err() {
                    return;
                }
            }
        });
        (address, log)
    }

    fn api(all: &[(u16, &str)]) -> (Api, Log) {
        let (to, log) = answers(all);
        (Api::with(Mind::new(Company::Other).with("m"), "RULES", String::new(), Some(to)), log)
    }

    fn hear(api: &mut Api) -> Result<String> {
        let mut all = String::new();
        loop {
            match api.next(Duration::from_secs(5))? {
                Some(Piece::Text(t)) => all += &t,
                Some(Piece::End) => return Ok(all),
                None => anyhow::bail!("nothing"),
            }
        }
    }

    fn roles(log: &Log) -> String {
        let last = log.lock().unwrap().last().unwrap().clone();
        last["messages"].as_array().unwrap().iter().map(|m| format!("{}:{} ", &m["role"].as_str().unwrap()[..1], m["content"].as_str().unwrap_or("[picture]"))).collect::<String>().trim().to_string()
    }

    #[test]
    fn keeps_the_conversation() {
        let (mut a, log) = api(&[(200, "eins"), (200, "zwei"), (200, "drei"), (200, "vier")]);
        assert!(a.open());
        a.send("one", None).unwrap();
        assert_eq!(hear(&mut a).unwrap(), "eins");
        assert!(!a.open());
        a.send("two", None).unwrap();
        a.undo(); // the user has changed their mind
        a.send("three", None).unwrap();
        hear(&mut a).unwrap();
        assert_eq!(roles(&log), "s:RULES u:one a:eins u:three");
        a.reset();
        assert!(a.open());
        a.send("four", None).unwrap();
        hear(&mut a).unwrap();
        assert_eq!(roles(&log), "s:RULES u:four");
    }

    #[test]
    fn goes_on_after_an_answer_was_stopped() {
        let (mut a, log) = api(&[(0, "one\ntwo\nthr"), (200, "x"), (200, "last"), (200, "y")]);
        a.send("a", None).unwrap();
        assert_eq!(a.next(Duration::from_secs(5)).unwrap(), Some(Piece::Text("one\ntwo\nthr".into())));
        assert_eq!(a.next(Duration::from_millis(20)).unwrap(), None);
        a.stop();
        a.send("b", None).unwrap();
        hear(&mut a).unwrap();
        assert_eq!(roles(&log), "s:RULES u:a a:one\ntwo u:b");
        a.send("c", None).unwrap();
        a.next(Duration::from_secs(5)).unwrap();
        a.leave(); // the rest is on its way
        a.send("d", None).unwrap();
        hear(&mut a).unwrap();
        assert_eq!(roles(&log), "s:RULES u:a a:one\ntwo u:b a:x u:c a:last u:d");
    }

    #[test]
    fn asks_again_only_if_that_can_help() {
        // Once in a simpler way, and then without a picture.
        let (mut a, log) = api(&[(400, "unknown field: x"), (400, "this model does not support image input"), (200, "fine")]);
        a.mind.effort = "low".into();
        a.send("look", Some(&[1, 2, 3])).unwrap();
        assert_eq!(hear(&mut a).unwrap(), "fine");
        assert!(roles(&log).starts_with("s:RULES u:look\n(There was a picture here"), "{}", roles(&log));
        let log = log.lock().unwrap();
        assert!(log[0]["reasoning_effort"] == "low" && log[1].get("reasoning_effort").is_none());
        drop(log);

        let (mut a, log) = api(&[(503, "overloaded"), (200, "fine")]);
        a.send("x", None).unwrap();
        assert_eq!(hear(&mut a).unwrap(), "fine");
        assert_eq!(log.lock().unwrap().len(), 2);

        // A wrong key stays wrong. The next question begins from the start.
        let (mut a, log) = api(&[(401, "invalid api key"), (200, "fine")]);
        a.key = "wrong".into();
        a.send("x", None).unwrap();
        let e = hear(&mut a).unwrap_err();
        assert_eq!(e.downcast_ref::<Trouble>().unwrap().kind, Kind::Key);
        assert_eq!(log.lock().unwrap().len(), 1);
        assert!(a.open());
    }

    /// What proves who is asking can be taken back before its time.
    #[test]
    fn proves_it_once_more_for_a_plan() {
        let (_home, world) = chatgpt::tests::signed_in();
        let (log, access) = (Arc::new(Mutex::new(Vec::new())), world.clone());
        let kept = log.clone();
        // It takes only the one that is good, and none at all for "never".
        let to = server(move |c| {
            let (mut from, mut to) = (BufReader::new(c.try_clone().unwrap()), c);
            while let Some((head, body)) = request(&mut from) {
                let good = format!("bearer {}", access.lock().unwrap().access);
                let pass = head.lines().find_map(|l| l.strip_prefix("authorization: ")).unwrap().to_string();
                let v: Value = serde_json::from_str(&body).unwrap_or_default();
                kept.lock().unwrap().push(pass.clone());
                let (status, body) = match () {
                    _ if body.contains("never") || pass != good => (401, json!({"error": {"code": "subscription_sharing_invalid_user", "message": format!("no: {}", good.to_lowercase())}}).to_string()),
                    _ if head.starts_with("get /models ") => (200, json!({"models": [{"slug": "gpt-x", "display_name": "X", "visibility": "list"}]}).to_string()),
                    _ => {
                        assert!(v["stream"] == true && v["store"] == false);
                        (200, "data: {\"type\":\"response.output_text.delta\",\"delta\":\"fine\"}\n\ndata: {\"type\":\"response.completed\",\"response\":{\"status\":\"completed\",\"output\":[]}}\n\n".to_string())
                    }
                };
                let _ = write!(to, "HTTP/1.1 {status} x\r\nContent-Length: {}\r\n\r\n{body}", body.len());
            }
        });
        let mut a = Api::with(Mind::new(Company::Plan), "RULES", String::new(), Some(to.clone()));
        a.send("x", None).unwrap();
        assert_eq!(hear(&mut a).unwrap(), "fine");
        world.lock().unwrap().access = "bearer-of-another-time".into();
        a.send("x", None).unwrap();
        assert_eq!(hear(&mut a).unwrap(), "fine");
        assert_eq!(log.lock().unwrap().drain(..).collect::<Vec<_>>(), ["bearer access-anna-1", "bearer access-anna-1", "bearer access-anna-2"]);
        // It does not help, so it is not tried for ever.
        a.send("never", None).unwrap();
        let t = hear(&mut a).unwrap_err().downcast::<Trouble>().unwrap();
        assert!(t.kind == Kind::Denied && log.lock().unwrap().len() == 2 && !t.to_string().contains("access-anna"), "{t}");
        // It is over. Nothing is sent any more.
        chatgpt::sign_out().unwrap();
        let kind = a.send("x", None).unwrap_err().downcast::<Trouble>().unwrap().kind;
        assert!(kind == Kind::NoKey && log.lock().unwrap().len() == 2);
    }

    /// The user need not wait until it has been renewed.
    #[test]
    fn can_be_stopped_while_it_waits_for_a_plan() {
        let (_home, world) = chatgpt::tests::signed_in();
        let asked = Arc::new(AtomicBool::new(false));
        let kept = asked.clone();
        let to = server(move |c| {
            while let Some((head, _)) = request(&mut BufReader::new(c.try_clone().unwrap())) {
                kept.fetch_or(head.starts_with("post"), Relaxed);
            }
        });
        chatgpt::tests::is_over(&world, Duration::from_millis(1500));
        let api = || Api::with(Mind::new(Company::Plan), "RULES", String::new(), Some(to.clone()));
        let (mut a, start) = (api(), Instant::now());
        a.send("x", Some(&[1, 2, 3])).unwrap();
        assert_eq!(a.next(Duration::from_millis(10)).unwrap(), None);
        a.stop();
        // A helper looks all the time whether it is still wanted.
        let helper = Helper::with(api(), true);
        let e = helper.ask("x", &|| start.elapsed() < Duration::from_millis(100), &mut |_| {}).unwrap_err();
        assert!(e.to_string() == "stopped by you" && start.elapsed() < Duration::from_millis(1000), "{e:#}");
        // It has been renewed all the same, and the question was never sent.
        chatgpt::tests::until(|| chatgpt::tests::is_saved("access-anna-2"));
        assert!(a.next(Duration::ZERO).is_err() && !asked.load(Relaxed));
    }

    /// The same for a small model on this PC that writes steps.
    fn small(all: &[(u16, &str)]) -> (Api, Log) {
        let (to, log) = answers(all);
        let mind = Mind { address: to.to_string(), ..Mind::new(Company::Other).with("tiny-4b") };
        (Api::with(mind, "RULES", String::new(), Some(to)).driving(), log)
    }

    /// After Hindi, Jarvis and "unhinged", the old answers were still in the
    /// conversation, and nothing said that they are over: so she went on like that.
    #[test]
    fn talks_as_she_has_been_told_last() {
        use crate::brain::Brain;
        use crate::person::{self, Mood, Person};
        use crate::tongue::{self, Tongue};
        let _alone = person::ALONE.lock().unwrap_or_else(|e| e.into_inner());
        let be = |t, p, m| {
            tongue::choose(t);
            person::choose(p);
            person::choose_mood(m);
        };
        for near in [false, true] {
            let (a, log) = if near { small(&[(200, "ha"), (200, "one"), (200, "two")]) } else { api(&[(200, "ha"), (200, "one"), (200, "two")]) };
            let mut b = Brain::with(a.mind.clone(), a);
            assert_eq!(b.mind().small(), near);
            let ask = |b: &mut Brain, words: &str| {
                let new = b.open().unwrap();
                b.ask(&format!("USER REQUEST: {words}"), "CONTROLS", None).unwrap();
                while !matches!(b.next(Duration::from_secs(5)).unwrap(), Some(Piece::End)) {}
                new
            };
            be(Tongue::Hindi, Person::Jarvis, Mood::Unhinged);
            assert!(ask(&mut b, "\u{928}\u{92E}\u{938}\u{94D}\u{924}\u{947}"));
            let text = last(&log).1;
            assert!([crate::person::MAN, "absurd", "Devanagari", "masculine"].iter().all(|w| text.contains(w)), "{text}");
            assert!(!b.is_dated());
            be(Tongue::English, Person::Autumn, Mood::Classic);
            assert!(b.is_dated() && b.manner().tongue == Tongue::Hindi);
            // Nothing of it is left, and what she is now is told in so many words.
            assert!(ask(&mut b, "Can you hear"), "a new conversation");
            let text = last(&log).1;
            let whole = log.lock().unwrap().last().unwrap()["messages"].to_string();
            assert!(["Autumn", "in English", "calm"].iter().all(|w| text.contains(w)), "{text}");
            assert!(!whole.contains('\u{928}') && !whole.contains(crate::person::MAN) && !whole.contains("Devanagari") && !whole.contains("\"ha\""), "{whole}");
            // It stays like that, and the conversation goes on. A small one always begins anew.
            assert_eq!(ask(&mut b, "Thanks"), near);
            assert!(last(&log).1.contains("in English") && !b.is_dated());
        }
        // What was asked ahead in another language is no answer any more.
        let (a, _) = api(&[]);
        let b = Brain::with(a.mind.clone(), a);
        be(Tongue::English, Person::Autumn, Mood::Butler);
        assert!(b.is_dated() && b.manner().tongue == Tongue::English);
        be(Tongue::English, Person::Autumn, Mood::Classic);
        assert!(!b.is_dated());
    }

    fn last(log: &Log) -> (usize, String) {
        let last = log.lock().unwrap().last().unwrap().clone();
        let all = last["messages"].as_array().unwrap().clone();
        (all.len(), all.last().unwrap()["content"].as_str().unwrap().to_string())
    }

    #[test]
    fn asks_a_small_model_afresh_every_time() {
        const STEP: &str = r#"{"action":"key","keys":"esc"}"#;
        let (mut a, log) = small(&[(200, STEP), (200, "{'action':'press','key':'esc',}"), (400, "response_format json_schema is not supported"), (200, STEP)]);
        a.send("one", None).unwrap();
        assert_eq!(hear(&mut a).unwrap().trim(), STEP);
        let shown = last(&log).0;
        assert!(a.open());
        a.send("two", None).unwrap();
        assert_eq!(hear(&mut a).unwrap().trim(), STEP);
        assert_eq!(last(&log), (shown, "two".into()));
        // Without the form, if the server does not know such things.
        a.send("three", None).unwrap();
        assert_eq!(hear(&mut a).unwrap().trim(), STEP);
        let log = log.lock().unwrap();
        assert!(log[2]["response_format"].is_object() && log[3].get("response_format").is_none() && log[3]["max_tokens"] == 700);
    }

    #[test]
    fn does_not_believe_a_deed_without_a_step() {
        const LIE: &str = r#"{"lines":[{"done":true,"show":"Opened the first video."}]}"#;
        let (mut a, log) = small(&[(200, LIE), (200, r#"{"lines":[{"action":"click","on":"e3"},{"done":true,"show":"Playing it."}]}"#), (200, LIE), (200, LIE), (200, LIE)]);
        a.send("USER REQUEST: open the first video", None).unwrap();
        assert_eq!(hear(&mut a).unwrap(), "{\"action\":\"click\",\"on\":\"e3\"}\n{\"done\":true,\"show\":\"Playing it.\"}\n");
        assert!(last(&log).1.contains("nothing has happened"));
        // If it goes on like that, the user hears the truth.
        a.send("USER REQUEST: open the first video", None).unwrap();
        assert_eq!(hear(&mut a).unwrap(), SORRY);
        // But after a step it is right.
        a.send("USER REQUEST: open the first video\nRESULTS:\nok: click", None).unwrap();
        assert!(hear(&mut a).unwrap().contains("Opened"));
    }

    #[test]
    fn reads_while_the_user_is_speaking() {
        const STEP: &str = r#"{"action":"key","keys":"esc"}"#;
        let (mut a, log) = small(&[(200, "x"), (200, STEP)]);
        a.read_ahead("", "CURRENT WINDOW: \"A\" (a)\ne1 button \"B\"");
        a.read_ahead("", "CURRENT WINDOW: \"A\" (a)\ne1 button \"B\""); // once is enough
        a.send(&small::message("USER REQUEST: x", "CURRENT WINDOW: \"A\" (a)\ne1 button \"B\""), None).unwrap();
        assert_eq!(hear(&mut a).unwrap().trim(), STEP);
        let log = log.lock().unwrap();
        let text = |n: usize| log[n]["messages"].as_array().unwrap().last().unwrap()["content"].as_str().unwrap().to_string();
        assert!(log.len() == 2 && log[0]["max_tokens"] == 1 && text(1).starts_with(&text(0)) && text(1).len() > text(0).len());
        // Nobody is paid for reading, and nobody else is told what is on the screen.
        let mut far = Api::with(Mind { address: "https://example.com/v1".into(), ..Mind::new(Company::Other).with("tiny-4b") }, "", String::new(), None).driving();
        far.read_ahead("", "secret");
        assert!(far.small && !far.reads_ahead() && far.loading.is_none());
        // Ollama itself is here, but it would pass this on.
        assert!(!Api::with(Mind::new(Company::Ollama).with("tiny:4b-cloud"), "", String::new(), None).driving().reads_ahead());
    }

    #[test]
    fn needs_a_key_and_a_safe_address() {
        let kind = |c, address: &str| {
            let mind = Mind { address: address.into(), ..Mind::new(c).with("m") };
            Api::with(mind, "", String::new(), None).send("x", None).unwrap_err().downcast::<Trouble>().unwrap().kind
        };
        assert_eq!(kind(Company::Claude, ""), Kind::NoKey);
        assert_eq!(kind(Company::Other, "http://example.com/v1"), Kind::Told);
        assert_eq!(kind(Company::Other, "not an address"), Kind::Away);
    }

    #[test]
    fn finds_the_server_for_a_region() {
        let to = region("Your key is for the EU. Please use https://eu.api.openai.com/v1 instead.").unwrap();
        assert_eq!(to.to_string(), "https://eu.api.openai.com/v1");
        assert!(region("go to https://evil.example/.api.openai.com").is_none() && region("nothing").is_none());
    }
}
