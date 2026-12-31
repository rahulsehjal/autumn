//! Signing in with ChatGPT, so that the user's own plan pays for what Autumn
//! thinks. OpenAI allows that for open programs that run on the user's PC:
//! https://developers.openai.com/siwc/token-sharing-open-source
//!
//! What proves who is asking lies in one file beside the settings, which Windows
//! encrypts with the user's own login. The Credential Manager has no room for it
//! in one entry, and these things belong together: a file is replaced in one go,
//! so nobody ever finds a half of the old and a half of the new.
use crate::company::Company;
use crate::net::{self, Address, Answer, Fault, Request};
use crate::trouble::{self, Kind, Trouble};
use crate::store;
use anyhow::{Context, Result, bail, ensure};
use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs::{File, TryLockError};
use std::io::{ErrorKind, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SendError, Sender, channel, sync_channel};
use std::sync::{LazyLock, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use windows::Win32::Foundation::{HLOCAL, LocalFree};
use windows::Win32::Networking::WinHttp::ERROR_WINHTTP_TIMEOUT;
use windows::Win32::Security::Cryptography::*;
use windows::core::w;

const ISSUER: &str = "https://auth.openai.com";
/// What all of this is for.
const RESOURCE: &str = "https://api.openai.com/v1";
const SCOPES: &str = "openid profile email offline_access resource.invoke chatgpt.tokens.use.direct";
/// The one that lets the plan pay.
const PERMISSION: &str = "chatgpt.tokens.use.direct";
/// Whoever has no number of their own yet signs in under this name.
const NEWCOMER: &str = "dynamic_agent_client";
/// Where the browser comes back to.
const PORT: u16 = 1455;
const PATH: &str = "/auth/callback";
/// Nobody needs longer than this to sign in.
const PATIENCE: Duration = Duration::from_secs(5 * 60);
/// The most for one question to OpenAI.
const LIMIT: Duration = Duration::from_secs(15);
/// Renewing gets more time, because the answer must not be lost: what was sent
/// is worth nothing after it.
const RENEWING: Duration = Duration::from_secs(30);
/// Another copy of Autumn may be renewing it just now. That takes no longer.
const TURN: Duration = Duration::from_secs(35);
/// Nobody waits longer than this for it. It goes on without them.
const WAIT: Duration = Duration::from_secs(20);
/// So many seconds before the end it is renewed, and in the last ones it is not
/// worth sending any more.
const EARLY: u64 = 5 * 60;
const LATE: u64 = 45;
/// The clocks of two computers are never quite the same.
const TOLERANCE: u64 = 5;
/// After it could not be renewed, the old one is used for so long before the
/// next try.
const PAUSE: Duration = Duration::from_secs(30);
/// So long Autumn stays when she ends, if it is being renewed.
const LAST: Duration = Duration::from_secs(3);
/// So many accounts are remembered.
const MOST: usize = 8;

const REFUSED: &str = "I need your permission to use your ChatGPT plan. Please try again and allow it.";
const TOO_LONG: &str = "Nobody has signed in for some minutes. Please try again.";
const EXPIRED: &str = "That took too long. Please sign in again.";
const UNSAVED: &str = "I could not save it on this PC. The disk may be full.";
const STUCK: &str = "Windows does not let me forget it. Please try again.";
const CLOSED: &str = "Windows does not let your browser come back to me.";
const UNTOLD: &str = "You are signed out on this PC, but I could not tell ChatGPT. You can disconnect Autumn there, in the settings.";

/// Whoever is signed in.
#[derive(Clone, Debug, PartialEq)]
pub struct Account {
    /// How they know it again: the address of their email, or their name.
    pub who: String,
}

/// Whoever is signed in and lets Autumn use their plan. Quick, and asks nobody.
pub fn account() -> Option<Account> {
    login().account()
}

/// What proves to OpenAI who is asking. This returns at once, but if it has come
/// to its end, there is a new one only after a moment.
pub fn token() -> Result<Soon> {
    login().token()
}

/// The same, after OpenAI has refused this one.
pub fn another_token(refused: &str) -> Soon {
    login().renew(refused)
}

/// Autumn is about to end. What is just being renewed gets a moment to be saved,
/// or nobody would be signed in any more the next time.
pub fn settle() {
    login().settle();
}

type Done = Result<String, Trouble>;

/// What proves who is asking, as soon as it is there. Whoever does not want to
/// wait any more just drops this.
pub struct Soon {
    until: Instant,
    done: Receiver<Done>,
}

impl Soon {
    fn ready(access: String) -> Self {
        let (tx, done) = channel();
        let _ = tx.send(Ok(access));
        Self { until: Instant::now(), done }
    }

    /// None if it has not come within `wait`.
    pub fn next(&self, wait: Duration) -> Result<Option<String>, Trouble> {
        let left = self.until.saturating_duration_since(Instant::now());
        match self.done.recv_timeout(wait.min(left)) {
            Ok(done) => done.map(Some),
            Err(RecvTimeoutError::Timeout) if wait < left => Ok(None),
            Err(_) => Err(Trouble::from_fault(Company::Plan, Fault(ERROR_WINHTTP_TIMEOUT))),
        }
    }

    /// Only for whoever has nothing else to do.
    pub fn wait(self) -> Result<String> {
        self.next(Duration::MAX)?.context("it did not come")
    }
}

/// Let the user sign in with their browser, and wait for them. `open` shows them
/// a page, and `stop` ends the waiting.
pub fn sign_in(stop: &AtomicBool, open: &dyn Fn(&str) -> Result<()>) -> Result<Account> {
    login().sign_in(stop, open)
}

/// Forget it. An error says that OpenAI could not be told, but it is gone from
/// this PC in any case.
pub fn sign_out() -> Result<()> {
    login().sign_out()
}

/// OpenAI says that the permission is missing. The next time somebody signs in,
/// they are asked for it again, which otherwise happens only once.
pub fn needs_permission() {
    let l = login();
    // Somebody else may be busy with the file, and nobody has to wait for this.
    std::thread::spawn(move || l.change(|s| {
        if let Some(client) = s.pass.as_ref().map(|p| p.client.clone())
            && let Some(k) = s.of(&client)
        {
            k.consent = true;
        }
    }));
}

/// Everything secret that this program has seen lately, so that it can be taken
/// out of texts.
static SECRETS: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn keep_secret(all: &[&str]) {
    let mut known = lock(&SECRETS);
    for s in all.iter().filter(|s| s.len() > 7) {
        // What is in use stays the longest.
        known.retain(|k| k != s);
        known.push(s.to_string());
    }
    // One account has a few of them. All tests together have many.
    let old = known.len().saturating_sub(if cfg!(test) { 5000 } else { 24 });
    known.drain(..old);
}

/// A text without any of that.
pub fn hide(text: &str) -> String {
    lock(&SECRETS).iter().fold(text.to_string(), |t, s| if t.contains(s.as_str()) { t.replace(s.as_str(), "\u{2026}") } else { t })
}

// ---- What is saved ----

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    /// Which PC this is, for OpenAI. It stays for ever, and says nothing else.
    host: String,
    /// Everybody who has signed in here, and first whoever will probably be the
    /// next one. They stay after signing out, or there would be another Autumn in
    /// ChatGPT every time.
    known: Vec<Known>,
    pass: Option<Pass>,
}

/// An account that Autumn has a number for.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Known {
    /// The number that OpenAI has given out. It belongs to this account only.
    client: String,
    /// Whose it is, or nothing if signing in did not come to its end.
    sub: String,
    /// Nothing after signing out.
    email: String,
    /// The permission has to be asked for again.
    consent: bool,
    /// How often the browser has not come back with this number.
    misses: u32,
}

impl Saved {
    fn of(&mut self, client: &str) -> Option<&mut Known> {
        self.known.iter_mut().find(|k| k.client == client)
    }

    /// OpenAI does not know this number any more.
    fn forget(&mut self, client: &str) {
        self.known.retain(|k| k.client != client);
    }

    /// The first one from now on. Nobody has two numbers.
    fn put(&mut self, new: Known) {
        self.known.retain(|k| k.client != new.client && k.sub != new.sub);
        self.known.insert(0, new);
        self.known.truncate(MOST);
    }
}

/// What proves who is asking.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Pass {
    /// It belongs to this number, and to no other one.
    client: String,
    who: String,
    sub: String,
    access: String,
    refresh: String,
    /// When `access` ends, in seconds since 1970.
    ends: u64,
}

impl std::fmt::Debug for Saved {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let known: Vec<_> = self.known.iter().map(|k| (&k.client, k.consent, k.misses)).collect();
        f.debug_struct("Saved").field("known", &known).field("signed_in", &self.pass.is_some()).finish_non_exhaustive()
    }
}

impl std::fmt::Debug for Pass {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.debug_struct("Pass").field("client", &self.client).field("ends", &self.ends).finish_non_exhaustive()
    }
}

/// How a file looks from outside: when it was written, and how long it is.
type Stamp = Option<(SystemTime, u64)>;

/// What was in the file.
#[derive(Default)]
struct Held {
    /// None if nobody has looked yet.
    stamp: Option<Stamp>,
    saved: Saved,
    /// This is newer than the file, which could not be written. What is there can
    /// only be renewed with this, and that has been used already.
    unsaved: Option<String>,
}

/// Renewing it runs on a thread of its own and always to its end, whoever waits
/// for it. If the answer was lost, nobody would be signed in any more.
#[derive(Default)]
struct Turn {
    busy: bool,
    /// Autumn ends, so nothing new begins.
    over: bool,
    /// When it has gone wrong, if that was the last time.
    failed: Option<Instant>,
    /// Who wants something else than what they have, which stands here too.
    waiting: Vec<(String, Sender<Done>)>,
}

struct Login {
    issuer: String,
    /// None for the one with the settings.
    folder: Option<PathBuf>,
    port: u16,
    patience: Duration,
    held: Mutex<Held>,
    turn: Mutex<Turn>,
}

fn login() -> &'static Login {
    #[cfg(test)]
    if let Some(one) = tests::HERE.get() {
        return one;
    }
    // A test must never find the user's own, and must not reach OpenAI.
    static ALL: LazyLock<Login> = LazyLock::new(|| match cfg!(test) {
        true => Login::new("http://127.0.0.1:9", Some(std::env::temp_dir().join(format!("autumn-test-{}", std::process::id())))),
        false => Login::new(ISSUER, None),
    });
    &ALL
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn told(words: &str) -> Trouble {
    Trouble::new(Company::Plan, Kind::Told, words)
}

fn odd(detail: &str) -> Trouble {
    Trouble::new(Company::Plan, Kind::Other, detail)
}

fn trouble(e: anyhow::Error) -> Trouble {
    Trouble::from_error(Company::Plan, e)
}

/// Seconds since 1970.
fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Nobody else changes the file while this is there, and no other program either.
/// Windows takes it back if a program dies.
struct Alone(File);

impl Drop for Alone {
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}

/// No file is no error.
fn missing<T>(e: std::io::Error) -> std::io::Result<Option<T>> {
    if e.kind() == ErrorKind::NotFound { Ok(None) } else { Err(e) }
}

impl Login {
    fn new(issuer: &str, folder: Option<PathBuf>) -> Self {
        Self { issuer: issuer.into(), folder, port: PORT, patience: PATIENCE, held: Mutex::default(), turn: Mutex::default() }
    }

    fn file(&self, name: &str) -> Result<PathBuf> {
        Ok(self.folder.clone().map_or_else(store::folder, Ok)?.join(name))
    }

    /// What is saved right now. Another copy of Autumn may have changed it.
    fn read(&self) -> Result<Saved> {
        let mut held = lock(&self.held);
        let file = self.file("chatgpt.bin")?;
        let stamp = match std::fs::metadata(&file).and_then(|m| Ok(Some((m.modified()?, m.len())))).or_else(missing) {
            Err(_) if held.unsaved.is_some() => return Ok(held.saved.clone()),
            stamp => stamp?,
        };
        if held.stamp != Some(stamp) {
            // What another PC or another user has encrypted is of no use here.
            let bytes = std::fs::read(&file).map(Some).or_else(missing)?;
            let saved: Saved = bytes.and_then(|b| serde_json::from_slice(&unseal(&b)?).ok()).unwrap_or_default();
            held.stamp = Some(stamp);
            // What could not be written stays newer than the file, until somebody
            // has signed in or renewed it there.
            if held.unsaved.as_ref().is_none_or(|used| saved.pass.as_ref().is_some_and(|p| p.refresh != *used)) {
                (held.saved, held.unsaved) = (saved, None);
            }
            if let Some(p) = &held.saved.pass {
                keep_secret(&[&p.access, &p.refresh]);
            }
        }
        Ok(held.saved.clone())
    }

    /// Replace the file in one go. Only for whoever is alone with it.
    fn write(&self, saved: &Saved, _: &Alone) -> Result<()> {
        let (file, new) = (self.file("chatgpt.bin")?, self.file("chatgpt.new")?);
        let put = || -> Result<()> {
            let mut f = File::create(&new)?;
            f.write_all(&seal(&serde_json::to_vec(saved)?)?)?;
            f.sync_all()?;
            drop(f);
            // Something that looks for viruses may have it open for a moment.
            let mut tries = 0;
            while let Err(e) = std::fs::rename(&new, &file) {
                tries += 1;
                if tries > 20 {
                    return Err(e.into());
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            Ok(())
        };
        let done = put();
        if done.is_err() {
            let _ = std::fs::remove_file(&new);
        }
        let mut held = lock(&self.held);
        if done.is_ok() {
            *held = Held::default();
        }
        done
    }

    fn alone(&self, limit: Duration) -> Result<Alone> {
        if let Some(folder) = &self.folder {
            std::fs::create_dir_all(folder)?;
        }
        let file = File::options().create(true).truncate(false).write(true).open(self.file("chatgpt.lock")?)?;
        let until = Instant::now() + limit;
        loop {
            match file.try_lock() {
                Ok(()) => return Ok(Alone(file)),
                Err(TryLockError::WouldBlock) if Instant::now() < until => std::thread::sleep(Duration::from_millis(15)),
                Err(TryLockError::WouldBlock) => bail!(Trouble::new(Company::Plan, Kind::Busy, "Another copy of Autumn is still busy with it.")),
                Err(TryLockError::Error(e)) => return Err(e.into()),
            }
        }
    }

    /// Change what is saved, and tell how it is now.
    fn change(&self, how: impl FnOnce(&mut Saved)) -> Result<Saved> {
        let alone = self.alone(TURN)?;
        let mut saved = self.read()?;
        how(&mut saved);
        self.write(&saved, &alone)?;
        Ok(saved)
    }

    // ---- Being signed in ----

    fn account(&self) -> Option<Account> {
        let pass = self.read().ok()?.pass?;
        (!pass.refresh.is_empty() || pass.ends > now()).then_some(Account { who: pass.who })
    }

    fn token(&'static self) -> Result<Soon> {
        let saved = self.read()?;
        // Perhaps there is room on the disk again.
        if lock(&self.held).unsaved.is_some() && let Ok(alone) = self.alone(Duration::ZERO) {
            let _ = self.write(&self.read()?, &alone);
        }
        let Some(pass) = saved.pass else { bail!(Trouble::new(Company::Plan, Kind::NoKey, "")) };
        let left = pass.ends.saturating_sub(now());
        if left <= LATE {
            return Ok(self.renew(&pass.access));
        }
        // This one is still good, so nobody has to wait while it is renewed. If
        // that does not work, it is not tried all the time.
        if left <= EARLY && lock(&self.turn).failed.is_none_or(|at| at.elapsed() > PAUSE) {
            drop(self.renew(&pass.access));
        }
        Ok(Soon::ready(pass.access))
    }

    /// Something else than this one, which has come to its end or is no longer taken.
    fn renew(&'static self, old: &str) -> Soon {
        let (tx, done) = channel();
        let mut turn = lock(&self.turn);
        turn.waiting.push((old.into(), tx));
        if !turn.busy && !turn.over {
            turn.busy = true;
            std::thread::spawn(move || self.renew_for_all());
        }
        Soon { until: Instant::now() + WAIT, done }
    }

    /// Only one thread does this at a time. Whoever comes in the meantime gets the
    /// same answer.
    fn renew_for_all(&self) {
        loop {
            let old = {
                let mut turn = lock(&self.turn);
                match turn.waiting.first() {
                    Some((old, _)) if !turn.over => old.clone(),
                    _ => return turn.busy = false,
                }
            };
            let done = self.renew_now(&old).map_err(trouble);
            let mut turn = lock(&self.turn);
            turn.failed = done.is_err().then(Instant::now);
            // Somebody may have been refused with just this one. They are next.
            turn.waiting.retain(|(has, tx)| {
                let other = *has != old && done.as_ref() == Ok(has);
                if !other {
                    let _ = tx.send(done.clone());
                }
                other
            });
        }
    }

    fn settle(&self) {
        let until = Instant::now() + LAST;
        lock(&self.turn).over = true;
        while lock(&self.turn).busy && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn renew_now(&self, old: &str) -> Result<String> {
        let alone = self.alone(TURN)?;
        let mut saved = self.read()?;
        let out = || Trouble::new(Company::Plan, Kind::Key, "");
        let Some(mut pass) = saved.pass.take() else { bail!(out()) };
        // Somebody else was quicker.
        if pass.access != old && pass.ends > now() + LATE {
            return Ok(pass.access);
        }
        if pass.refresh.is_empty() {
            self.write(&saved, &alone)?;
            bail!(out());
        }
        let form = [("grant_type", "refresh_token"), ("client_id", &pass.client), ("refresh_token", &pass.refresh), ("resource", RESOURCE)];
        let a = ask(&format!("{}/api/accounts/oauth/token", self.issuer), Some(&form), RENEWING, &|| true)?;
        if a.status != 200 {
            let stranger = says(&a, &["invalid_client", "unauthorized_client"]);
            if !stranger && !says(&a, &["invalid_grant", "invalid_refresh_token", "token_expired", "refresh_token_expired", "refresh_token_invalidated", "refresh_token_reused"]) {
                bail!(problem(&a));
            }
            // This is over. If OpenAI does not even know the number, a new one is needed.
            if stranger {
                saved.forget(&pass.client);
            }
            self.write(&saved, &alone)?;
            bail!(out());
        }
        let v: Value = serde_json::from_slice(&a.body).map_err(|_| odd("The answer cannot be read."))?;
        let new = Grant::read(&v);
        let used = pass.refresh.clone();
        if let Some(r) = refresh(&v) {
            pass.refresh = r;
        }
        // Whoever could not wait any longer for the file has signed out.
        if self.file("chatgpt.bin").is_ok_and(|f| matches!(f.try_exists(), Ok(false))) {
            self.revoke(&pass);
            bail!(out());
        }
        // Without a word about it, the permission is the same as before.
        let allowed = new.is_err() || v["scope"].as_str().is_none_or(may_use);
        // It came straight from OpenAI, so only whose it is has to be looked at.
        let same = v["id_token"].as_str().is_none_or(|t| claims(t).is_ok_and(|c| c["sub"] == pass.sub.as_str() && c["iss"] == self.issuer.as_str() && is_for(&c, &pass.client)));
        if !allowed || !same {
            if let Some(k) = saved.of(&pass.client).filter(|_| !allowed) {
                k.consent = true;
            }
            let done = self.write(&saved, &alone);
            drop(alone);
            self.revoke(&pass);
            done?;
            bail!(if allowed { out() } else { told(REFUSED) });
        }
        // Even if the rest of the answer is of no use, the next try needs this.
        if let Ok(new) = &new {
            (pass.access, pass.ends) = (new.access.clone(), now() + new.seconds);
        }
        saved.pass = Some(pass);
        // The old one is worth nothing any more, so the new one has to be on the
        // disk before anybody works with it. If there is no room, it is at least
        // not lost while Autumn is running.
        if self.write(&saved, &alone).is_err() {
            let mut held = lock(&self.held);
            let used = held.unsaved.take().unwrap_or(used);
            *held = Held { stamp: None, saved, unsaved: Some(used) };
        }
        Ok(new?.access)
    }

    fn sign_out(&self) -> Result<()> {
        let alone = self.alone(TURN);
        let mut saved = self.read().unwrap_or_default();
        let gone = saved.pass.take();
        // The numbers stay for the next time, but not who it was. Whoever has
        // several accounts and signs out probably wants another one now.
        saved.known.iter_mut().for_each(|k| k.email.clear());
        saved.known.sort_by_key(|k| k.sub.is_empty() || gone.as_ref().is_some_and(|p| p.client == k.client));
        // First here, because Autumn may be closed while OpenAI is being told.
        let mut stuck = false;
        if !alone.is_ok_and(|a| self.write(&saved, &a).is_ok()) {
            stuck = self.file("chatgpt.bin").is_ok_and(|f| std::fs::remove_file(f).is_err_and(|e| e.kind() != ErrorKind::NotFound));
            *lock(&self.held) = Held::default();
        }
        let heard = gone.is_none_or(|p| p.refresh.is_empty() || self.revoke(&p));
        ensure!(!stuck, told(STUCK));
        if heard { Ok(()) } else { Err(told(UNTOLD).into()) }
    }

    /// Tell OpenAI that nobody needs this any more. False if it did not hear that.
    fn revoke(&self, pass: &Pass) -> bool {
        const SHORT: Duration = Duration::from_secs(7);
        let to = self.places(SHORT, &|| true).map_or_else(|_| format!("{}/api/accounts/oauth/revoke", self.issuer), |p| p.revoke);
        let form = [("token", pass.refresh.as_str()), ("token_type_hint", "refresh_token"), ("client_id", &pass.client)];
        for last in [false, true] {
            match ask(&to, Some(&form), SHORT, &|| true) {
                Ok(a) if a.status == 200 => return true,
                Ok(a) if a.status < 500 => return false,
                _ if !last => std::thread::sleep(Duration::from_millis(400)),
                _ => {}
            }
        }
        false
    }

    // ---- Signing in ----

    /// Where everything is at OpenAI.
    fn places(&self, limit: Duration, go_on: &dyn Fn() -> bool) -> Result<Places> {
        let a = ask(&format!("{}/.well-known/openid-configuration", self.issuer), None, limit, go_on)?;
        if a.status != 200 {
            bail!(problem(&a));
        }
        let v: Value = serde_json::from_slice(&a.body).unwrap_or_default();
        // Nothing is sent to anybody else, whatever it says there.
        let place = |name: &str| v[name].as_str().filter(|p| p.starts_with(&format!("{}/", self.issuer))).map(str::to_string);
        let all = || Some(Places { authorize: place("authorization_endpoint")?, token: place("token_endpoint")?, keys: place("jwks_uri")?, revoke: place("revocation_endpoint")? });
        Ok(all().filter(|_| v["issuer"] == self.issuer.as_str()).ok_or_else(|| odd("The way to sign in cannot be read."))?)
    }

    fn sign_in(&'static self, stop: &AtomicBool, open: &dyn Fn(&str) -> Result<()>) -> Result<Account> {
        let go_on = || !stop.load(Relaxed);
        let places = self.places(LIMIT, &go_on)?;
        let other = match self.attempt(&places, None, &go_on, open)? {
            Ok(account) => return Ok(account),
            Err(sub) => sub,
        };
        // It was somebody else than expected. A number belongs to one account, so
        // this goes on with theirs, or with a new one.
        self.attempt(&places, Some(&other), &go_on, open)?.map_err(|_| odd("The account is not the one that was asked for.").into())
    }

    /// `who` wants to sign in, or whoever probably does. If somebody else has done
    /// it, only their name at OpenAI comes back.
    fn attempt(&'static self, places: &Places, who: Option<&str>, go_on: &dyn Fn() -> bool, open: &dyn Fn(&str) -> Result<()>) -> Result<Result<Account, String>> {
        let (state, nonce, verifier) = (random()?, random()?, random()?);
        let (new, mut before) = (host()?, None);
        let host = self.change(|s| {
            if s.host.is_empty() {
                s.host = new;
            }
            // A number that nobody has got to the end with can still be used.
            let at = who.map_or(Some(0), |who| [who, ""].iter().find_map(|sub| s.known.iter().position(|k| k.sub == *sub)));
            let Some(k) = at.and_then(|i| s.known.get_mut(i)) else { return };
            // OpenAI may have forgotten the number. Then it shows an error in the
            // browser, and nobody comes back.
            k.misses += 1;
            let k = k.clone();
            if k.misses > 2 { s.forget(&k.client) } else { before = Some(k) }
        })?.host;
        let door = Door::open(self.port)?;
        let back = format!("http://127.0.0.1:{}{PATH}", door.port);
        let challenge = URL_SAFE_NO_PAD.encode(sha256(verifier.as_bytes())?);
        let mut query = vec![
            ("response_type", "code"), ("redirect_uri", &back), ("scope", SCOPES), ("resource", RESOURCE), ("state", &state), ("nonce", &nonce),
            ("code_challenge_method", "S256"), ("code_challenge", &challenge), ("ext_agent_host_id", &host),
        ];
        if let Some(k) = &before {
            query.push(("client_id", &k.client));
            // An id_token_hint would save one more click, but other programs can see
            // which address a browser is started with. The email is enough.
            if !k.email.is_empty() {
                query.push(("login_hint", &k.email));
            }
            if k.consent {
                query.push(("prompt", "consent"));
            }
        } else {
            query.extend([("client_id", NEWCOMER), ("agent_name_hint", "Autumn")]);
        }
        let mark = if places.authorize.contains('?') { '&' } else { '?' };
        open(&format!("{}{mark}{}", places.authorize, encoded(&query)))?;
        let call = door.wait(&state, &self.issuer, self.patience, go_on)?;
        drop(door);

        let ours = before.as_ref().map(|k| k.client.as_str());
        let get = |name: &str| call.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str()).filter(|v| !v.is_empty());
        if let Some(why) = get("error") {
            if let Some(client) = ours {
                self.change(|s| {
                    if matches!(why, "invalid_client" | "unauthorized_client" | "invalid_request") {
                        s.forget(client);
                    } else if let Some(k) = s.of(client) {
                        (k.misses, k.consent) = (0, k.consent || why == "access_denied");
                    }
                })?;
            }
            let why: String = why.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').take(60).collect();
            bail!(match why.as_str() {
                "access_denied" => told(REFUSED),
                "server_error" | "temporarily_unavailable" => Trouble::new(Company::Plan, Kind::Busy, why),
                _ => odd(&why),
            });
        }
        let fits = |c: &&str| c.len() <= 200 && c.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b)) && *c != NEWCOMER && ours.is_none_or(|o| o == *c);
        let client = get("client_id").or(ours).filter(fits).ok_or_else(|| odd("ChatGPT did not say who Autumn is."))?.to_string();
        let code = get("code").ok_or_else(|| odd("ChatGPT did not send what is needed to sign in."))?;
        keep_secret(&[code, &verifier]);
        // It counts from now on, even if the rest goes wrong.
        self.change(|s| match s.of(&client) {
            Some(k) => k.misses = 0,
            None => {
                s.known.retain(|k| !k.sub.is_empty());
                s.known.push(Known { client: client.clone(), ..Default::default() });
            }
        })?;

        let form = [("grant_type", "authorization_code"), ("client_id", &client), ("code", code), ("code_verifier", &verifier), ("redirect_uri", &back), ("resource", RESOURCE)];
        let a = self.exchange(&places.token, &client, form.map(|(n, v)| (n, v.to_string())), go_on)?;
        if a.status != 200 {
            if says(&a, &["invalid_client", "unauthorized_client"]) {
                self.change(|s| s.forget(&client))?;
            }
            bail!(if says(&a, &["invalid_grant"]) { told(EXPIRED) } else { problem(&a) });
        }
        let v: Value = serde_json::from_slice(&a.body).map_err(|_| odd("The answer cannot be read."))?;
        let done = self.take_in(&v, &client, before.as_ref().map_or("", |k| &k.sub), &nonce, a.now.unwrap_or_else(now), &places.keys, go_on);
        if !matches!(done, Ok(Ok(_))) {
            self.give_back(&client, &v);
        }
        done
    }

    /// Get what the code is good for. If the user stops this, the answer comes
    /// nevertheless, and is given back.
    fn exchange(&'static self, to: &str, client: &str, form: [(&'static str, String); 6], go_on: &dyn Fn() -> bool) -> Result<Answer> {
        // Without room in between, nothing can be left lying there.
        let (tx, rx) = sync_channel(0);
        let (to, client) = (to.to_string(), client.to_string());
        std::thread::spawn(move || {
            let form = form.each_ref().map(|(n, v)| (*n, v.as_str()));
            if let Err(SendError(Ok(a))) = tx.send(ask(&to, Some(&form), LIMIT, &|| true)) {
                self.give_back(&client, &serde_json::from_slice(&a.body).unwrap_or_default());
            }
        });
        loop {
            match rx.recv_timeout(Duration::from_millis(20)) {
                Err(RecvTimeoutError::Timeout) => ensure!(go_on(), "stopped by you"),
                done => return done?,
            }
        }
    }

    /// See who it is, and keep what they have allowed. `expected` is empty if it
    /// can be anybody.
    #[allow(clippy::too_many_arguments)]
    fn take_in(&self, v: &Value, client: &str, expected: &str, nonce: &str, now_there: u64, keys: &str, go_on: &dyn Fn() -> bool) -> Result<Result<Account, String>> {
        let token = v["id_token"].as_str().ok_or_else(|| odd("ChatGPT did not say who has signed in."))?;
        keep_secret(&[token]);
        let who = self.identity(token, client, nonce, now_there, keys, go_on)?;
        let sub = who["sub"].as_str().unwrap_or_default().to_string();
        let email = who["email"].as_str().unwrap_or_default().trim().to_string();
        let name = [&email, who["name"].as_str().unwrap_or_default().trim(), "ChatGPT"].into_iter().find(|n| !n.is_empty()).unwrap_or_default().to_string();
        // Nothing of theirs may be mixed with this number.
        if !expected.is_empty() && expected != sub {
            return Ok(Err(sub));
        }
        let known = Known { client: client.into(), sub: sub.clone(), email, ..Default::default() };
        if !may_use(v["scope"].as_str().unwrap_or_default()) {
            // Who it is stays known, and the next time they are asked again.
            self.change(|s| s.put(Known { consent: true, ..known }))?;
            bail!(told(REFUSED));
        }
        let new = Grant::read(v)?;
        let pass = Pass { client: client.into(), who: name.clone(), sub, access: new.access, refresh: new.refresh, ends: now() + new.seconds };
        ensure!(go_on(), "stopped by you");
        self.change(|s| {
            s.put(known);
            s.pass = Some(pass);
        }).map_err(|_| told(UNSAVED))?;
        Ok(Ok(Account { who: name }))
    }

    /// Nobody keeps this, so it must not go on at OpenAI either.
    fn give_back(&self, client: &str, v: &Value) {
        if let Some(refresh) = refresh(v) {
            keep_secret(&[&refresh]);
            self.revoke(&Pass { client: client.into(), refresh, ..Default::default() });
        }
    }

    /// Who has signed in, if OpenAI itself has written that, for Autumn and for
    /// this time. `now` is what the clock of OpenAI shows.
    fn identity(&self, token: &str, client: &str, nonce: &str, now: u64, keys: &str, go_on: &dyn Fn() -> bool) -> Result<Value> {
        let a = ask(keys, None, LIMIT, go_on)?;
        let all: Value = serde_json::from_slice(&a.body).unwrap_or_default();
        if a.status != 200 || !all["keys"].is_array() {
            bail!(problem(&a));
        }
        let wrong = |what: &str| odd(&format!("I cannot be sure who has signed in ({what})."));
        let (signed, signature) = token.rsplit_once('.').ok_or_else(|| wrong("form"))?;
        let head = signed.split('.').next().and_then(json).ok_or_else(|| wrong("form"))?;
        if head["alg"] != "RS256" || !head["kid"].is_string() {
            bail!(wrong("kind"));
        }
        let key = all["keys"].as_array().into_iter().flatten().find(|k| k["kid"] == head["kid"] && k["kty"] == "RSA" && (k["use"].is_null() || k["use"] == "sig") && (k["alg"].is_null() || k["alg"] == "RS256"));
        let part = |name: &str| URL_SAFE_NO_PAD.decode(key?[name].as_str()?.trim_end_matches('=')).ok();
        let (Some(n), Some(e)) = (part("n"), part("e")) else { bail!(wrong("key")) };
        let signature = URL_SAFE_NO_PAD.decode(signature).map_err(|_| wrong("form"))?;
        if !is_signed(signed.as_bytes(), &signature, &n, &e) {
            bail!(wrong("signature"));
        }
        let c = claims(token).map_err(|_| wrong("form"))?;
        let time = |name: &str| c[name].as_f64().filter(|t| *t > 0.0).map(|t| t as u64);
        let several = c["aud"].as_array().is_some_and(|a| a.len() > 1);
        for (what, right) in [
            ("issuer", c["iss"] == self.issuer.as_str()),
            ("audience", is_for(&c, client)),
            ("party", c["azp"] == client || c["azp"].is_null() && !several),
            ("end", time("exp").is_some_and(|t| now < t + TOLERANCE)),
            ("time", time("iat").is_some_and(|t| t <= now + TOLERANCE)),
            ("nonce", c["nonce"].as_str().is_some_and(|n| same(n, nonce))),
            ("name", c["sub"].as_str().is_some_and(|s| !s.is_empty())),
        ] {
            if !right {
                bail!(wrong(what));
            }
        }
        Ok(c)
    }
}

/// The addresses at OpenAI.
struct Places {
    authorize: String,
    token: String,
    keys: String,
    revoke: String,
}

/// What OpenAI has given out.
struct Grant {
    access: String,
    refresh: String,
    seconds: u64,
}

/// What it can be renewed with the next time.
fn refresh(v: &Value) -> Option<String> {
    v["refresh_token"].as_str().filter(|t| !t.is_empty() && t.bytes().all(|b| b.is_ascii_graphic())).map(str::to_string)
}

impl Grant {
    fn read(v: &Value) -> Result<Self, Trouble> {
        let text = |name: &str| v[name].as_str().filter(|t| t.bytes().all(|b| b.is_ascii_graphic())).unwrap_or_default().to_string();
        let new = Self { access: text("access_token"), refresh: refresh(v).unwrap_or_default(), seconds: v["expires_in"].as_f64().unwrap_or_default().clamp(0.0, 1e8) as u64 };
        keep_secret(&[&new.access, &new.refresh]);
        // Whatever was granted for longer has to be renewable.
        let lasting = v["scope"].as_str().is_some_and(|s| s.split_whitespace().any(|s| s == "offline_access"));
        let whole = !new.access.is_empty() && new.seconds > 0 && text("token_type").eq_ignore_ascii_case("bearer") && !(lasting && new.refresh.is_empty());
        if whole { Ok(new) } else { Err(odd("ChatGPT did not send everything that is needed.")) }
    }
}

fn may_use(scope: &str) -> bool {
    scope.split_whitespace().any(|s| s == PERMISSION)
}

/// Ask OpenAI for something, or send it a form.
fn ask(to: &str, form: Option<&[(&str, &str)]>, limit: Duration, go_on: &dyn Fn() -> bool) -> Result<Answer> {
    let mut headers = vec![("accept", "application/json".to_string())];
    if form.is_some() {
        headers.push(("content-type", "application/x-www-form-urlencoded".into()));
    }
    let r = Request { to: Address::read(to)?, path: String::new(), headers, body: form.map(|f| encoded(f).into_bytes()) };
    net::fetch_while(r, limit, go_on).map_err(|e| if go_on() { trouble(e).into() } else { anyhow::anyhow!("stopped by you") })
}

/// The answer is an error with one of these names.
fn says(a: &Answer, names: &[&str]) -> bool {
    let v: Value = serde_json::from_slice(&a.body).unwrap_or_default();
    let e = &v["error"];
    (400..500).contains(&a.status) && [e, &e["code"], &e["type"], &v["code"], &v["error_code"]].into_iter().filter_map(Value::as_str).any(|m| names.contains(&m))
}

/// Any other error. It says nothing about whether somebody is signed in.
fn problem(a: &Answer) -> Trouble {
    let t = trouble::read(Company::Plan, a.status, &a.body, "");
    let known = matches!(t.kind, Kind::Slow | Kind::Busy | Kind::Region | Kind::Denied);
    Trouble { kind: if known { t.kind } else { Kind::Other }, ..t }
}

fn json(part: &str) -> Option<Value> {
    serde_json::from_slice(&URL_SAFE_NO_PAD.decode(part).ok()?).ok()
}

/// What is written in it, whoever may have written that.
fn claims(token: &str) -> Result<Value> {
    let parts: Vec<&str> = token.split('.').collect();
    ensure!(parts.len() == 3, "it does not have three parts");
    json(parts[1]).filter(Value::is_object).context("it cannot be read")
}

fn is_for(claims: &Value, client: &str) -> bool {
    let aud = &claims["aud"];
    aud == client || aud.as_array().is_some_and(|a| a.iter().any(|a| a == client))
}

/// Compare without telling by the time it takes how much of it was right.
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |all, (a, b)| all | (a ^ b)) == 0
}

/// Names and values as they stand in an address or in a form.
fn encoded(all: &[(&str, &str)]) -> String {
    let safe = |text: &str| text.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { char::from(b).to_string() } else { format!("%{b:02X}") }).collect::<String>();
    all.iter().map(|(n, v)| format!("{}={}", safe(n), safe(v))).collect::<Vec<_>>().join("&")
}

fn decoded(text: &str) -> String {
    let (bytes, mut out, mut i) = (text.as_bytes(), Vec::new(), 0);
    while i < bytes.len() {
        let hex = |n: usize| bytes.get(i + n).and_then(|b| char::from(*b).to_digit(16));
        match (bytes[i], hex(1), hex(2)) {
            (b'%', Some(a), Some(b)) => {
                out.push((a * 16 + b) as u8);
                i += 2;
            }
            (b'+', ..) => out.push(b' '),
            (b, ..) => out.push(b),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

// ---- The way back from the browser ----

/// What has been said when a browser comes back.
type Call = Vec<(String, String)>;

/// Waits on this PC for the browser. It is closed when this goes.
struct Door {
    listener: TcpListener,
    port: u16,
}

/// Somebody at the door who has not finished speaking.
struct Visitor {
    stream: TcpStream,
    said: Vec<u8>,
    since: Instant,
}

/// More than this is no browser: the cookies of other programs on this PC may
/// come along, but nothing else is long.
const LONGEST: usize = 64 * 1024;
const CROWD: usize = 32;
/// Browsers open connections before they need them, and then say nothing.
const SILENT: Duration = Duration::from_secs(10);

impl Door {
    fn open(port: u16) -> Result<Self> {
        // Another program may be there. OpenAI takes any port on this PC.
        let listener = TcpListener::bind(("127.0.0.1", port)).or_else(|_| TcpListener::bind(("127.0.0.1", 0))).map_err(|_| told(CLOSED))?;
        listener.set_nonblocking(true)?;
        Ok(Self { port: listener.local_addr()?.port(), listener })
    }

    /// Wait for the browser that knows `state`. Nobody else ends the waiting.
    fn wait(&self, state: &str, issuer: &str, patience: Duration, go_on: &dyn Fn() -> bool) -> Result<Call> {
        let until = Instant::now() + patience;
        let mut all: Vec<Visitor> = Vec::new();
        loop {
            ensure!(go_on(), "stopped by you");
            if Instant::now() > until {
                bail!(told(TOO_LONG));
            }
            while let Ok((stream, _)) = self.listener.accept() {
                if all.len() >= CROWD {
                    all.remove(0);
                }
                if stream.set_nonblocking(true).is_ok() {
                    all.push(Visitor { stream, said: Vec::new(), since: Instant::now() });
                }
            }
            let mut found = None;
            all.retain_mut(|v| match v.listen() {
                Some(true) if found.is_none() => {
                    let (status, call) = self.judge(&v.said, state, issuer);
                    v.answer(status);
                    found = call;
                    false
                }
                Some(_) => false,
                None => v.since.elapsed() < SILENT,
            });
            if let Some(call) = found {
                return Ok(call);
            }
            std::thread::sleep(Duration::from_millis(15));
        }
    }

    /// How to answer, and what was said if this is the right one.
    fn judge(&self, said: &[u8], state: &str, issuer: &str) -> (u16, Option<Call>) {
        let text = String::from_utf8_lossy(said);
        let mut lines = text.split("\r\n");
        let first: Vec<&str> = lines.next().unwrap_or_default().split(' ').collect();
        let hosts: Vec<&str> = lines.filter_map(|l| l.split_once(':')).filter(|(n, _)| n.eq_ignore_ascii_case("host")).map(|(_, v)| v.trim()).collect();
        let [method, target, version] = first[..] else { return (400, None) };
        let (path, query) = target.split_once('?').unwrap_or((target, ""));
        // A page somewhere on the web could send a browser here under another name.
        if method != "GET" || !version.starts_with("HTTP/1.") || path != PATH || hosts != [format!("127.0.0.1:{}", self.port)] {
            return (404, None);
        }
        let call: Call = query.split('&').map(|p| p.split_once('=').unwrap_or((p, ""))).map(|(n, v)| (decoded(n), decoded(v))).collect();
        let values = |name: &str| call.iter().filter(|(n, _)| n == name).map(|(_, v)| v.as_str()).collect::<Vec<_>>();
        let twice = ["state", "code", "client_id", "error", "iss"].iter().any(|n| values(n).len() > 1);
        let right = values("state").first().is_some_and(|s| same(s, state)) && values("iss").first().is_none_or(|i| *i == issuer);
        if right && !twice { (200, Some(call)) } else { (400, None) }
    }
}

impl Visitor {
    /// Whether all has been said, or nothing more will come. None for later.
    fn listen(&mut self) -> Option<bool> {
        let mut room = [0; 4096];
        loop {
            match self.stream.read(&mut room) {
                Ok(0) => return Some(false),
                Ok(n) => self.said.extend(&room[..n]),
                Err(e) if e.kind() == ErrorKind::WouldBlock => return None,
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(_) => return Some(false),
            }
            if self.said.windows(4).rev().take(4100).any(|w| w == b"\r\n\r\n") {
                return Some(true);
            }
            if self.said.len() > LONGEST {
                return Some(false);
            }
        }
    }

    fn answer(&mut self, status: u16) {
        let (word, page) = match status {
            200 => ("OK", page()),
            404 => ("Not Found", "Not found".into()),
            _ => ("Bad Request", "This does not belong to a sign-in that Autumn is waiting for.".into()),
        };
        let hash = |s: &str| sha256(s.as_bytes()).map(|h| STANDARD.encode(h)).unwrap_or_default();
        let kind = if status == 200 { "text/html" } else { "text/plain" };
        let text = format!(
            "HTTP/1.1 {status} {word}\r\nContent-Type: {kind}; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nX-Content-Type-Options: nosniff\r\n\
            Content-Security-Policy: default-src 'none'; style-src 'sha256-{}'; script-src 'sha256-{}'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'\r\n\r\n{page}",
            page.len(), hash(STYLE), hash(SCRIPT),
        );
        let _ = self.stream.set_nonblocking(false);
        let _ = self.stream.set_write_timeout(Some(Duration::from_secs(2)));
        let _ = self.stream.write_all(text.as_bytes());
        let _ = self.stream.shutdown(Shutdown::Write);
    }
}

const STYLE: &str = "html{color-scheme:light dark;background:#f4f1ed;color:#121110;font:17px 'Plus Jakarta Sans','Segoe UI',sans-serif}\
body{min-height:100vh;margin:0;display:grid;place-content:center;justify-items:center;text-align:center}\
svg{width:56px}h1{font-size:28px;font-weight:600;margin:28px 0 8px}p{margin:0;opacity:.62}\
@media(prefers-color-scheme:dark){html{background:#121110;color:#f4f1ed}}";
/// What stands in the address is not for the history of the browser.
const SCRIPT: &str = "history.replaceState(null,'','/')";
const MARK: &str = "M100.87 60.04A31.98 31.98 0 0 1 155.13 60.04L207.61 144.08A31.98 31.98 0 0 1 168.72 190.76L139.7 179.29A31.83 31.83 0 0 0 116.3 179.29L87.28 190.76A31.98 31.98 0 0 1 48.39 144.08ZM100.1 103.71A27.89 27.89 0 0 0 155.9 103.71A27.89 27.89 0 0 0 100.1 103.71Z";

/// What the user sees when they are done in the browser. Whether it has worked is
/// not known yet, and Autumn says it herself.
fn page() -> String {
    format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width\"><title>Autumn</title><style>{STYLE}</style></head>\
        <body><svg viewBox=\"43 44 170 150\" aria-hidden=\"true\"><path fill=\"currentColor\" fill-rule=\"evenodd\" d=\"{MARK}\"/></svg><h1>Back to Autumn</h1><p>You can close this page.</p><script>{SCRIPT}</script></body></html>"
    )
}

// ---- What Windows calculates ----

/// So many random bytes that nobody can guess them, as text.
fn random() -> Result<String> {
    let mut bytes = [0; 32];
    unsafe { BCryptGenRandom(None, &mut bytes, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }.ok()?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

/// A name for this PC that means nothing.
fn host() -> Result<String> {
    let mut b = [0u8; 16];
    unsafe { BCryptGenRandom(None, &mut b, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }.ok()?;
    (b[6], b[8]) = (b[6] & 0x0F | 0x40, b[8] & 0x3F | 0x80);
    let hex: String = b.iter().map(|b| format!("{b:02x}")).collect();
    Ok(format!("urn:uuid:{}-{}-{}-{}-{}", &hex[..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..]))
}

fn sha256(data: &[u8]) -> Result<[u8; 32]> {
    let mut out = [0; 32];
    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, data, &mut out) }.ok()?;
    Ok(out)
}

/// Whether the owner of this key has signed that (RS256).
fn is_signed(data: &[u8], signature: &[u8], n: &[u8], e: &[u8]) -> bool {
    let n = &n[n.iter().take_while(|b| **b == 0).count()..];
    if n.len() < 256 || n.len() > 1024 || e.is_empty() || e.len() > 8 || signature.len() != n.len() {
        return false;
    }
    let Ok(hash) = sha256(data) else { return false };
    let head = [BCRYPT_RSAPUBLIC_MAGIC.0, n.len() as u32 * 8, e.len() as u32, n.len() as u32, 0, 0];
    let blob: Vec<u8> = head.iter().flat_map(|n| n.to_le_bytes()).chain(e.iter().copied()).chain(n.iter().copied()).collect();
    let how = BCRYPT_PKCS1_PADDING_INFO { pszAlgId: BCRYPT_SHA256_ALGORITHM };
    unsafe {
        let mut key = BCRYPT_KEY_HANDLE::default();
        if BCryptImportKeyPair(BCRYPT_RSA_ALG_HANDLE, None, BCRYPT_RSAPUBLIC_BLOB, &mut key, &blob, 0).is_err() {
            return false;
        }
        let right = BCryptVerifySignature(key, Some((&raw const how).cast()), &hash, signature, BCRYPT_PAD_PKCS1).is_ok();
        let _ = BCryptDestroyKey(key);
        right
    }
}

/// Another program of the same user that finds the file has to know this too.
const SALT: &[u8] = b"Autumn: ChatGPT";

fn blob(data: &[u8]) -> CRYPT_INTEGER_BLOB {
    CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr().cast_mut() }
}

/// Take over what Windows has made.
unsafe fn taken(out: CRYPT_INTEGER_BLOB) -> Vec<u8> {
    unsafe {
        let all = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        LocalFree(Some(HLOCAL(out.pbData.cast())));
        all
    }
}

/// Encrypt it so that only this user can read it, and only on this PC.
fn seal(data: &[u8]) -> Result<Vec<u8>> {
    let mut out = CRYPT_INTEGER_BLOB::default();
    unsafe {
        CryptProtectData(&blob(data), w!("Autumn"), Some(&blob(SALT)), None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out).context("Windows did not encrypt it")?;
        Ok(taken(out))
    }
}

fn unseal(data: &[u8]) -> Option<Vec<u8>> {
    let mut out = CRYPT_INTEGER_BLOB::default();
    unsafe {
        CryptUnprotectData(&blob(data), None, Some(&blob(SALT)), None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out).ok()?;
        Some(taken(out))
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::net::tests::{request, server};
    use serde_json::json;
    use std::cell::{Cell, RefCell};
    use std::collections::HashMap;
    use std::io::BufReader;
    use std::sync::atomic::AtomicU32;
    use std::sync::{Arc, OnceLock};

    thread_local! {
        /// Who is asked on this thread instead of the real one.
        pub(super) static HERE: Cell<Option<&'static Login>> = const { Cell::new(None) };
    }

    /// A pretend OpenAI, and what it knows.
    pub struct World {
        issuer: String,
        sub: &'static str,
        scope: String,
        /// How long the next one is good for.
        lasts: u64,
        /// What was asked for with each code.
        codes: HashMap<String, HashMap<String, String>>,
        given: u32,
        refresh: String,
        pub access: String,
        /// The next answers instead of the right ones, and how long they take.
        answers: Vec<(u16, String)>,
        slow: Duration,
        revoke: Vec<u16>,
        /// Nothing can be saved here any more once something was given out.
        full: Option<PathBuf>,
        /// What it lies about in the next proof of who somebody is.
        lie: Value,
        head: Value,
        /// Every form that came.
        pub log: Vec<HashMap<String, String>>,
    }

    pub type Shared = Arc<Mutex<World>>;

    struct Signer {
        key: usize,
        n: Vec<u8>,
        e: Vec<u8>,
    }

    /// A key that is made for these tests, and is gone with them.
    fn signer() -> &'static Signer {
        static ONE: OnceLock<Signer> = OnceLock::new();
        ONE.get_or_init(|| unsafe {
            let (mut key, mut size, mut blob) = (BCRYPT_KEY_HANDLE::default(), 0, vec![0; 2000]);
            BCryptGenerateKeyPair(BCRYPT_RSA_ALG_HANDLE, &mut key, 2048, 0).ok().unwrap();
            BCryptFinalizeKeyPair(key, 0).ok().unwrap();
            BCryptExportKey(key, None, BCRYPT_RSAPUBLIC_BLOB, Some(&mut blob), &mut size, 0).ok().unwrap();
            let long = |at: usize| u32::from_le_bytes(blob[at..at + 4].try_into().unwrap()) as usize;
            let (e, n) = (long(8), long(12));
            Signer { key: key.0 as usize, e: blob[24..24 + e].to_vec(), n: blob[24 + e..24 + e + n].to_vec() }
        })
    }

    fn signed(head: &Value, claims: &Value) -> String {
        let text = format!("{}.{}", URL_SAFE_NO_PAD.encode(head.to_string()), URL_SAFE_NO_PAD.encode(claims.to_string()));
        let how = BCRYPT_PKCS1_PADDING_INFO { pszAlgId: BCRYPT_SHA256_ALGORITHM };
        let (mut out, mut size) = (vec![0; 256], 0);
        unsafe { BCryptSignHash(BCRYPT_KEY_HANDLE(signer().key as _), Some((&raw const how).cast()), &sha256(text.as_bytes()).unwrap(), Some(&mut out), &mut size, BCRYPT_PAD_PKCS1) }.ok().unwrap();
        format!("{text}.{}", URL_SAFE_NO_PAD.encode(&out[..size as usize]))
    }

    fn fields(text: &str) -> HashMap<String, String> {
        text.split('&').filter_map(|p| p.split_once('=')).map(|(n, v)| (decoded(n), decoded(v))).collect()
    }

    impl World {
        fn proof(&self, client: &str, nonce: &str) -> String {
            let mut c = json!({"iss": self.issuer, "aud": [client], "sub": self.sub, "email": format!("{}@example.com", self.sub), "iat": now(), "exp": now() + 3600, "nonce": nonce});
            for (name, v) in self.lie.as_object().into_iter().flatten() {
                c[name] = v.clone();
            }
            signed(&self.head, &c)
        }

        /// The answer to a form that asks for something new.
        fn give(&mut self, form: &HashMap<String, String>) -> (u16, String) {
            self.log.push(form.clone());
            if !self.answers.is_empty() {
                return self.answers.remove(0);
            }
            assert_eq!(form["resource"], RESOURCE);
            let no = |why: &str| (400, json!({"error": why}).to_string());
            let nonce = if form["grant_type"] == "refresh_token" {
                if form["refresh_token"] != self.refresh || form.contains_key("scope") {
                    return no("refresh_token_reused");
                }
                String::new()
            } else {
                let Some(asked) = self.codes.remove(&form["code"]) else { return no("invalid_grant") };
                let challenge = URL_SAFE_NO_PAD.encode(sha256(form["code_verifier"].as_bytes()).unwrap());
                assert!(challenge == asked["code_challenge"] && form["redirect_uri"] == asked["redirect_uri"] && form["client_id"] == asked["issued"]);
                asked["nonce"].clone()
            };
            if let Some(home) = &self.full {
                let _ = std::fs::create_dir(home.join("chatgpt.new"));
            }
            self.given += 1;
            (self.access, self.refresh) = (format!("access-{}-{}", self.sub, self.given), format!("refresh-{}-{}", self.sub, self.given));
            let v = json!({"access_token": self.access, "refresh_token": self.refresh, "id_token": self.proof(&form["client_id"], &nonce), "token_type": "Bearer", "expires_in": self.lasts, "scope": self.scope, "earliest_refresh_at": 1});
            (200, v.to_string())
        }

        fn count(&self, what: &str) -> usize {
            self.log.iter().filter(|f| f.get("grant_type").is_some_and(|g| g == what)).count()
        }

        /// What was given back.
        fn returned(&self) -> Vec<&str> {
            self.log.iter().filter_map(|f| f.get("token")).map(String::as_str).collect()
        }
    }

    impl Login {
        /// The same as `token`, for whoever can wait.
        fn pass(&'static self) -> Result<String> {
            self.token()?.wait()
        }

        /// Until nothing is being renewed.
        fn rest(&self) {
            until(|| !lock(&self.turn).busy);
        }

        fn ends_in(&self, seconds: u64) {
            self.change(|s| s.pass.as_mut().unwrap().ends = now() + seconds).unwrap();
        }
    }

    pub fn until(done: impl Fn() -> bool) {
        let start = Instant::now();
        while !done() {
            assert!(start.elapsed() < Duration::from_secs(15), "that does not happen");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn leak(l: Login) -> &'static Login {
        Box::leak(Box::new(l))
    }

    /// For the tests of others: what this thread has signed in with has come to
    /// its end, and a new one takes so long.
    pub fn is_over(world: &Shared, slow: Duration) {
        HERE.get().unwrap().ends_in(0);
        lock(world).slow = slow;
    }

    /// For the tests of others: what was renewed has been saved.
    pub fn is_saved(access: &str) -> bool {
        HERE.get().unwrap().read().unwrap().pass.is_some_and(|p| p.access == access)
    }

    /// A folder for one test, which goes with it.
    pub struct Home(PathBuf);

    impl Drop for Home {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    impl Home {
        /// Another copy of Autumn on the same PC.
        fn login(&self, world: &Shared) -> &'static Login {
            leak(Login { port: 0, ..Login::new(&lock(world).issuer, Some(self.0.clone())) })
        }
    }

    pub fn world() -> (Home, Shared) {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let world: Shared = Arc::new(Mutex::new(World {
            issuer: String::new(), sub: "anna", scope: SCOPES.into(), lasts: 3600, codes: HashMap::new(), given: 0, refresh: String::new(), access: String::new(), answers: Vec::new(), slow: Duration::ZERO, revoke: Vec::new(), full: None,
            lie: Value::Null, head: json!({"alg": "RS256", "kid": "k1", "typ": "JWT"}), log: Vec::new(),
        }));
        let w = world.clone();
        let to = server(move |c| {
            let w = w.clone();
            std::thread::spawn(move || {
                let (mut from, mut to) = (BufReader::new(c.try_clone().unwrap()), c);
                while let Some((head, body)) = request(&mut from) {
                    let issuer = lock(&w).issuer.clone();
                    let at = |path: &str| format!("{issuer}{path}");
                    let (status, body) = match head.split(' ').nth(1).unwrap() {
                        "/.well-known/openid-configuration" => (200, json!({
                            "issuer": issuer, "authorization_endpoint": at("/api/accounts/authorize"), "token_endpoint": at("/api/accounts/oauth/token"), "revocation_endpoint": at("/api/accounts/oauth/revoke"), "jwks_uri": at("/.well-known/jwks.json"),
                        }).to_string()),
                        "/.well-known/jwks.json" => {
                            let (n, e) = (URL_SAFE_NO_PAD.encode(&signer().n), URL_SAFE_NO_PAD.encode(&signer().e));
                            (200, json!({"keys": [{"kty": "RSA", "kid": "k0", "use": "sig", "alg": "RS256", "n": "AQAB", "e": e}, {"kty": "RSA", "kid": "k1", "use": "sig", "alg": "RS256", "n": n, "e": e}]}).to_string())
                        }
                        "/api/accounts/oauth/token" => {
                            assert!(head.contains("content-type: application/x-www-form-urlencoded"));
                            let slow = lock(&w).slow;
                            std::thread::sleep(slow);
                            lock(&w).give(&fields(&body))
                        }
                        "/api/accounts/oauth/revoke" => {
                            let mut w = lock(&w);
                            w.log.push(fields(&body));
                            (if w.revoke.is_empty() { 200 } else { w.revoke.remove(0) }, String::new())
                        }
                        other => panic!("{other}"),
                    };
                    if write!(to, "HTTP/1.1 {status} x\r\nContent-Length: {}\r\n\r\n{body}", body.len()).is_err() {
                        return;
                    }
                }
            });
        });
        lock(&world).issuer = to.to_string();
        let home = Home(std::env::temp_dir().join(format!("autumn-test-{}-{}", std::process::id(), COUNT.fetch_add(1, Relaxed))));
        (home, world)
    }

    /// What a browser gets for this address.
    fn visit(to: &str, host: Option<&str>) -> String {
        let (place, path) = to.strip_prefix("http://").unwrap().split_once('/').unwrap();
        let mut c = TcpStream::connect(place).unwrap();
        write!(c, "GET /{path} HTTP/1.1\r\nHost: {}\r\nAccept: */*\r\n\r\n", host.unwrap_or(place)).unwrap();
        let mut all = String::new();
        let _ = c.read_to_string(&mut all);
        all
    }

    /// Somebody who allows it in their browser. `last` hears what Autumn has asked for.
    fn browser(world: &Shared, last: &RefCell<HashMap<String, String>>, url: &str) -> String {
        let (to, query) = url.split_once('?').unwrap();
        let mut asked = fields(query);
        let mut w = lock(world);
        assert_eq!(to, format!("{}/api/accounts/authorize", w.issuer));
        last.replace(asked.clone());
        let new = asked["client_id"] == NEWCOMER;
        let client = if new { format!("oaiapp_{}", w.codes.len() + w.log.len()) } else { asked["client_id"].clone() };
        asked.insert("issued".into(), client.clone());
        let code = format!("code-{}+/ {}", w.log.len(), asked["state"]);
        let back = encoded(&[("code", &code), ("scope", SCOPES), ("state", &asked["state"]), ("client_id", &client)]);
        let back = format!("{}?{back}", asked["redirect_uri"]);
        w.codes.insert(code, asked);
        back
    }

    fn sign_in(l: &'static Login, world: &Shared) -> Result<(Account, HashMap<String, String>)> {
        let last = RefCell::default();
        let account = l.sign_in(&AtomicBool::new(false), &|url| {
            let back = browser(world, &last, url);
            std::thread::spawn(move || visit(&back, None));
            Ok(())
        })?;
        Ok((account, last.take()))
    }

    /// For the tests of others: this thread is signed in, at a pretend OpenAI.
    pub fn signed_in() -> (Home, Shared) {
        let (home, w) = world();
        let l = home.login(&w);
        sign_in(l, &w).unwrap();
        HERE.set(Some(l));
        (home, w)
    }

    fn why(e: anyhow::Error) -> (Kind, String) {
        let t = trouble(e);
        (t.kind, t.detail)
    }

    #[test]
    fn signs_in_and_stays_signed_in() {
        let (home, w) = world();
        let l = home.login(&w);
        assert_eq!((l.account(), why(l.pass().unwrap_err()).0), (None, Kind::NoKey));
        let (who, asked) = sign_in(l, &w).unwrap();
        assert_eq!(who.who, "anna@example.com");
        for (name, value) in [("client_id", NEWCOMER), ("agent_name_hint", "Autumn"), ("response_type", "code"), ("scope", SCOPES), ("resource", RESOURCE), ("code_challenge_method", "S256")] {
            assert_eq!(asked[name], value);
        }
        assert!(asked["redirect_uri"].starts_with("http://127.0.0.1:") && asked["redirect_uri"].ends_with("/auth/callback"));
        let host = &asked["ext_agent_host_id"];
        assert!(host.starts_with("urn:uuid:") && host.len() == 45 && host.as_bytes()[23] == b'4' && b"89ab".contains(&host.as_bytes()[28]), "{host}");
        assert!(asked["state"].len() == 43 && asked["nonce"] != asked["state"] && !asked.contains_key("prompt"));
        assert_eq!(l.pass().unwrap(), "access-anna-1");

        // Nobody can read it in the file, and another copy of Autumn knows it at once.
        let file = std::fs::read(home.0.join("chatgpt.bin")).unwrap();
        assert!(!String::from_utf8_lossy(&file).contains("anna") && !home.0.join("chatgpt.new").exists());
        let other = home.login(&w);
        assert_eq!((other.account(), other.pass().unwrap().as_str()), (Some(who.clone()), "access-anna-1"));
        other.sign_out().unwrap();
        assert_eq!((l.account(), other.account()), (None, None));
        assert_eq!(why(l.pass().unwrap_err()).0, Kind::NoKey);
        let told = lock(&w).log.last().unwrap().clone();
        assert_eq!((told["token"].as_str(), told["token_type_hint"].as_str(), told["client_id"].as_str()), ("refresh-anna-1", "refresh_token", "oaiapp_0"));

        // The next time it is the same Autumn on the same PC.
        let (_, again) = sign_in(l, &w).unwrap();
        assert_eq!((again["client_id"].as_str(), &again["ext_agent_host_id"]), ("oaiapp_0", host));
        assert!(!again.contains_key("agent_name_hint") && !again.contains_key("login_hint") && again["state"] != asked["state"]);
        assert_eq!(other.pass().unwrap(), "access-anna-2");
    }

    #[test]
    fn renews_only_once_for_everybody() {
        let (home, w) = world();
        let (a, b) = (home.login(&w), home.login(&w));
        lock(&w).lasts = 20;
        sign_in(a, &w).unwrap();
        (lock(&w).lasts, lock(&w).slow) = (3600, Duration::from_millis(200));
        let all: Vec<_> = (0..12).map(|i| std::thread::spawn(move || if i % 2 == 0 { a } else { b }.pass().unwrap())).collect();
        assert!(all.into_iter().all(|t| t.join().unwrap() == "access-anna-2"));
        assert_eq!(lock(&w).count("refresh_token"), 1);
        // The new one was saved with it.
        assert_eq!(home.login(&w).read().unwrap().pass.unwrap().refresh, "refresh-anna-2");
        // One that was refused is replaced, but only if nobody has done that yet.
        assert_eq!((b.renew("access-anna-2").wait().unwrap().as_str(), a.renew("access-anna-2").wait().unwrap().as_str()), ("access-anna-3", "access-anna-3"));
        assert_eq!(lock(&w).count("refresh_token"), 2);
        // Two wait at the same time, and one of them has been refused with just what
        // the other one gets.
        let (first, second, third) = (a.renew("access-anna-3"), a.renew("access-anna-4"), a.renew("access-anna-3"));
        assert_eq!([first, second, third].map(|s| s.wait().unwrap()), ["access-anna-4", "access-anna-5", "access-anna-4"]);
        a.rest();
        assert_eq!(home.login(&w).read().unwrap().pass.unwrap().refresh, "refresh-anna-5");
        assert_eq!(lock(&w).count("refresh_token"), 4);
    }

    #[test]
    fn nobody_waits_while_the_old_one_is_still_good() {
        let (home, w) = world();
        let l = home.login(&w);
        lock(&w).lasts = 200;
        sign_in(l, &w).unwrap();
        (lock(&w).lasts, lock(&w).slow) = (3600, Duration::from_millis(1500));
        let start = Instant::now();
        assert!((0..3).all(|_| l.pass().unwrap() == "access-anna-1"), "the first one does not wait either");
        assert!(start.elapsed() < Duration::from_millis(1000));
        l.rest();
        assert_eq!((l.pass().unwrap().as_str(), lock(&w).count("refresh_token")), ("access-anna-2", 1));
        // It cannot be renewed right now, and that is not tried all the time.
        l.ends_in(200);
        (lock(&w).answers, lock(&w).slow) = (vec![(503, "{}".into()); 9], Duration::ZERO);
        for _ in 0..3 {
            assert_eq!(l.pass().unwrap(), "access-anna-2");
            l.rest();
        }
        assert_eq!(lock(&w).answers.len(), 8);
    }

    #[test]
    fn a_new_one_is_never_lost() {
        let (home, w) = world();
        let l = home.login(&w);
        let refresh = |l: &Login| l.read().unwrap().pass.unwrap().refresh;
        sign_in(l, &w).unwrap();
        // Whoever has asked does not wait any more, and it comes nevertheless.
        l.ends_in(0);
        lock(&w).slow = Duration::from_millis(1500);
        let soon = l.token().unwrap();
        assert!(soon.next(Duration::from_millis(20)).unwrap().is_none());
        drop(soon);
        l.rest();
        assert_eq!((refresh(l).as_str(), l.pass().unwrap().as_str()), ("refresh-anna-2", "access-anna-2"));
        // The rest of the answer is of no use.
        l.ends_in(0);
        (lock(&w).refresh, lock(&w).answers) = ("refresh-anna-x".into(), vec![(200, json!({"refresh_token": "refresh-anna-x"}).to_string())]);
        assert_eq!(why(l.pass().unwrap_err()).0, Kind::Other);
        assert_eq!((refresh(l).as_str(), l.pass().unwrap().as_str()), ("refresh-anna-x", "access-anna-3"));
        // They have signed out in the meantime, and could not wait for the file.
        l.ends_in(0);
        let soon = l.token().unwrap();
        let begun = || until(|| home.login(&w).alone(Duration::ZERO).is_err());
        begun();
        std::fs::remove_file(home.0.join("chatgpt.bin")).unwrap();
        assert_eq!(why(soon.wait().unwrap_err()).0, Kind::Key);
        assert!(l.account().is_none() && lock(&w).returned() == ["refresh-anna-4"]);
        // Autumn ends in the middle of it.
        sign_in(l, &w).unwrap();
        l.ends_in(0);
        drop(l.token().unwrap());
        begun();
        l.settle();
        assert_eq!(refresh(home.login(&w)), "refresh-anna-6");
        l.ends_in(0);
        assert!(l.token().unwrap().next(Duration::from_millis(700)).unwrap().is_none());
        assert_eq!(refresh(l), "refresh-anna-6", "nothing new begins");
    }

    #[test]
    fn knows_when_it_is_over() {
        let (home, w) = world();
        let l = home.login(&w);
        let ended = || {
            sign_in(l, &w).unwrap();
            l.ends_in(0);
        };
        for code in ["invalid_grant", "invalid_refresh_token", "token_expired", "refresh_token_expired", "refresh_token_invalidated", "refresh_token_reused"] {
            for body in [json!({"error": code, "error_description": "x"}), json!({"error": {"code": code, "message": "x", "type": "invalid_request_error"}})] {
                ended();
                lock(&w).answers = vec![(if code == "invalid_grant" { 400 } else { 401 }, body.to_string())];
                assert_eq!(why(l.pass().unwrap_err()).0, Kind::Key, "{code}");
                assert_eq!((l.account(), why(l.pass().unwrap_err()).0), (None, Kind::NoKey));
                assert_eq!(l.read().unwrap().known[0].client, "oaiapp_0", "the number stays");
            }
        }
        // Everything else may pass.
        ended();
        for (status, body, kind) in [(500, "", Kind::Busy), (503, "<html>", Kind::Busy), (429, "{}", Kind::Slow), (401, "{\"error\":\"something_new\"}", Kind::Other), (403, "<html>", Kind::Denied), (200, "<html>", Kind::Other), (200, "{\"access_token\":\"x\"}", Kind::Other)] {
            lock(&w).answers = vec![(status, body.into())];
            assert_eq!(why(l.pass().unwrap_err()).0, kind, "{status} {body}");
            assert!(l.account().is_some(), "{status} {body}");
        }
        let far = leak(Login::new("http://127.0.0.1:9", Some(home.0.clone())));
        assert_eq!(why(far.pass().unwrap_err()).0, Kind::Away);
        assert!(far.account().is_some() && l.pass().is_ok());
        // OpenAI does not know this Autumn any more, so the next time there is a new one.
        ended();
        lock(&w).answers = vec![(401, json!({"error": "invalid_client"}).to_string())];
        assert_eq!(why(l.pass().unwrap_err()).0, Kind::Key);
        assert_eq!(sign_in(l, &w).unwrap().1["client_id"], NEWCOMER);
        // The permission has been taken back.
        l.ends_in(0);
        lock(&w).scope = "openid profile email offline_access".into();
        assert_eq!(why(l.pass().unwrap_err()), (Kind::Told, REFUSED.into()));
        assert_eq!(lock(&w).returned().len(), 1, "nobody keeps what is of no use");
        lock(&w).scope = SCOPES.into();
        let (_, asked) = sign_in(l, &w).unwrap();
        assert_eq!((asked["prompt"].as_str(), asked["login_hint"].as_str()), ("consent", "anna@example.com"));
    }

    #[test]
    fn believes_only_what_openai_has_signed() {
        let (home, w) = world();
        let l = home.login(&w);
        let old = now() - 7200;
        for (lie, word) in [
            (json!({"iss": "https://evil.example"}), "issuer"), (json!({"aud": "oaiapp_other"}), "audience"), (json!({"aud": ["oaiapp_0", "x"]}), "party"), (json!({"azp": "x"}), "party"), (json!({"exp": old}), "end"), (json!({"exp": null}), "end"),
            (json!({"exp": now() - 6}), "end"), (json!({"iat": now() + 60}), "time"), (json!({"iat": null}), "time"), (json!({"nonce": "x"}), "nonce"), (json!({"nonce": null}), "nonce"), (json!({"sub": ""}), "name"), (json!({"sub": null}), "name"),
        ] {
            lock(&w).lie = lie.clone();
            let _ = l.change(|s| s.known = vec![Known { client: "oaiapp_0".into(), ..Default::default() }]);
            let (kind, detail) = why(sign_in(l, &w).unwrap_err());
            assert!(kind == Kind::Other && detail.contains(&format!("({word})")), "{lie}: {detail}");
            assert_eq!(l.account(), None);
            let w = lock(&w);
            assert!(w.returned().last().unwrap().ends_with(&format!("-{}", w.given)), "it is given back");
        }
        lock(&w).lie = Value::Null;
        for (head, word) in [(json!({"alg": "none", "kid": "k1"}), "kind"), (json!({"alg": "HS256", "kid": "k1"}), "kind"), (json!({"alg": "RS256"}), "kind"), (json!({"alg": "RS256", "kid": "k9"}), "key"), (json!({"alg": "RS256", "kid": "k0"}), "signature")] {
            lock(&w).head = head;
            assert!(why(sign_in(l, &w).unwrap_err()).1.contains(&format!("({word})")));
        }
        // A letter that somebody has changed on the way.
        let (n, e) = (&signer().n, &signer().e);
        let token = signed(&json!({"alg": "RS256"}), &json!({"sub": "a"}));
        let (text, signature) = token.rsplit_once('.').unwrap();
        let mut signature = URL_SAFE_NO_PAD.decode(signature).unwrap();
        assert!(is_signed(text.as_bytes(), &signature, n, e) && !is_signed(format!("{text}x").as_bytes(), &signature, n, e));
        assert!(!is_signed(text.as_bytes(), &signature[1..], n, e) && !is_signed(text.as_bytes(), &[], n, e) && !is_signed(text.as_bytes(), &signature, &n[1..], e));
        signature[100] ^= 1;
        assert!(!is_signed(text.as_bytes(), &signature, n, e));
        // Within the tolerance it is fine, also if there is a party.
        (lock(&w).head, lock(&w).lie) = (json!({"alg": "RS256", "kid": "k1"}), json!({"iat": now() + 3, "azp": "oaiapp_0", "aud": "oaiapp_0", "email": null, "name": "Anna"}));
        assert_eq!(sign_in(l, &w).unwrap().0.who, "Anna");
    }

    #[test]
    fn lets_only_the_right_browser_in() {
        let (home, w) = world();
        let l = home.login(&w);
        let (last, seen) = (RefCell::default(), Arc::new(Mutex::new(Vec::new())));
        let kept = seen.clone();
        l.sign_in(&AtomicBool::new(false), &|url| {
            let (back, seen) = (browser(&w, &last, url), kept.clone());
            std::thread::spawn(move || {
                let root = back.split("/auth").next().unwrap().to_string();
                let place = root.strip_prefix("http://").unwrap();
                // Connections that nobody uses, and one that never comes to an end.
                let spare: Vec<_> = (0..5).map(|_| TcpStream::connect(place).unwrap()).collect();
                (&spare[0]).write_all(b"GET /auth/callback?state=").unwrap();
                drop(TcpStream::connect(place).unwrap());
                let mut long = TcpStream::connect(place).unwrap();
                let _ = long.write_all(&vec![b'a'; LONGEST + 9000]);
                let state = back.split("state=").nth(1).unwrap().split('&').next().unwrap().to_string();
                let wrong = back.replace(&state, &"A".repeat(43));
                for (to, host) in [
                    (format!("{root}/favicon.ico"), None), (back.clone(), Some("localhost:1455")), (back.clone(), Some("evil.example")), (back.replace("/callback", "/callback/"), None), (back.replace("/auth", "/x"), None),
                    (wrong, None), (format!("{back}&state={state}"), None), (format!("{back}&iss=https%3A%2F%2Fevil.example"), None), (back.split('?').next().unwrap().to_string(), None), (back, None),
                ] {
                    lock(&seen).push(visit(&to, host));
                }
            });
            Ok(())
        }).unwrap();
        // The last answer may still be on its way.
        let until = Instant::now() + Duration::from_secs(3);
        while lock(&seen).len() < 10 && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(10));
        }
        let seen = lock(&seen);
        let status: Vec<&str> = seen.iter().map(|s| s.get(9..12).unwrap_or(s)).collect();
        assert_eq!(status, ["404", "404", "404", "404", "404", "400", "400", "400", "400", "200"]);
        let page = seen.last().unwrap();
        assert!(page.contains("Back to Autumn") && page.contains("Cache-Control: no-store") && page.contains("default-src 'none'") && !page.contains("code-"), "{page}");
        assert!(!page.contains("text-decoration") && !page.split("\r\n\r\n").nth(1).unwrap().contains("http"), "nothing comes from elsewhere");
    }

    #[test]
    fn stops_waiting() {
        let (home, w) = world();
        let l = home.login(&w);
        let hasty = leak(Login { port: 0, patience: Duration::from_millis(100), ..Login::new(&lock(&w).issuer, Some(home.0.clone())) });
        let (stop, door) = (AtomicBool::new(false), RefCell::new(String::new()));
        let open = |url: &str| {
            door.replace(fields(url.split_once('?').unwrap().1)["redirect_uri"].strip_prefix("http://").unwrap().split('/').next().unwrap().to_string());
            Ok(())
        };
        let start = Instant::now();
        std::thread::scope(|s| {
            s.spawn(|| {
                std::thread::sleep(Duration::from_millis(300));
                stop.store(true, Relaxed);
            });
            assert_eq!(l.sign_in(&stop, &open).unwrap_err().to_string(), "stopped by you");
        });
        assert!(start.elapsed() < Duration::from_secs(8));
        // For a moment, another test may have got the same door.
        let free = || (0..40).any(|_| TcpListener::bind(door.borrow().as_str()).is_ok() || { std::thread::sleep(Duration::from_millis(50)); false });
        assert!(free(), "nobody listens there any more");
        assert_eq!(why(hasty.sign_in(&AtomicBool::new(false), &open).unwrap_err()), (Kind::Told, TOO_LONG.into()));
        assert!(free());
        // The browser cannot be opened.
        assert_eq!(l.sign_in(&AtomicBool::new(false), &|_| bail!("no browser")).unwrap_err().to_string(), "no browser");
        // Nobody comes back with this number, so there is a new one after two times.
        l.change(|s| s.known = vec![Known { client: "oaiapp_dead".into(), sub: "anna".into(), ..Default::default() }]).unwrap();
        let clients: Vec<String> = (0..3).map(|_| {
            let asked = RefCell::new(String::new());
            let _ = hasty.sign_in(&AtomicBool::new(false), &|url| Ok(drop(asked.replace(fields(url.split_once('?').unwrap().1)["client_id"].clone()))));
            asked.take()
        }).collect();
        assert_eq!(clients, ["oaiapp_dead", "oaiapp_dead", NEWCOMER]);
        // Also while OpenAI does not answer.
        lock(&w).slow = Duration::from_secs(10);
        let (stop, last, start) = (AtomicBool::new(false), RefCell::default(), Instant::now());
        std::thread::scope(|s| {
            s.spawn(|| {
                std::thread::sleep(Duration::from_millis(800));
                stop.store(true, Relaxed);
            });
            let e = l.sign_in(&stop, &|url| {
                let back = browser(&w, &last, url);
                std::thread::spawn(move || visit(&back, None));
                Ok(())
            });
            assert_eq!(e.unwrap_err().to_string(), "stopped by you");
        });
        assert!(start.elapsed() < Duration::from_secs(8));
        // What it has given out after that is given back.
        until(|| lock(&w).returned() == ["refresh-anna-1"]);
        assert!(l.account().is_none());
    }

    #[test]
    fn two_at_once_do_not_disturb_each_other() {
        let (home, w) = world();
        let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        // Both want the same port, and the first one gets it.
        let [l, other] = [(), ()].map(|_| leak(Login { port, ..Login::new(&lock(&w).issuer, Some(home.0.clone())) }));
        let (last, inner) = (RefCell::default(), RefCell::default());
        l.sign_in(&AtomicBool::new(false), &|url| {
            other.sign_in(&AtomicBool::new(false), &|url| {
                let back = browser(&w, &inner, url);
                std::thread::spawn(move || visit(&back, None));
                Ok(())
            })?;
            let back = browser(&w, &last, url);
            std::thread::spawn(move || visit(&back, None));
            Ok(())
        }).unwrap();
        let (a, b) = (last.take(), inner.take());
        assert!(a["redirect_uri"].contains(&format!(":{port}/")) && a["redirect_uri"] != b["redirect_uri"] && a["state"] != b["state"]);
        // The later one counts, with a number and a pass that belong together.
        let saved = other.read().unwrap();
        assert_eq!((saved.pass.as_ref().unwrap().access.as_str(), &saved.known[0].client), ("access-anna-2", &saved.pass.as_ref().unwrap().client));
        assert_eq!(saved.known.len(), 1);
    }

    #[test]
    fn hears_a_no() {
        let (home, w) = world();
        let l = home.login(&w);
        let answer = |what: &'static str| {
            let last = RefCell::default();
            let e = l.sign_in(&AtomicBool::new(false), &|url| {
                browser(&w, &last, url);
                let asked = last.borrow();
                let back = format!("{}?{}", asked["redirect_uri"], encoded(&[("error", what), ("error_description", "secret words"), ("state", &asked["state"])]));
                std::thread::spawn(move || visit(&back, None));
                Ok(())
            }).unwrap_err();
            why(e)
        };
        assert_eq!(answer("access_denied"), (Kind::Told, REFUSED.into()));
        assert_eq!(answer("temporarily_unavailable").0, Kind::Busy);
        assert_eq!(answer("odd <b>"), (Kind::Other, "oddb".into()));
        assert_eq!(lock(&w).log.len(), 0, "there was nothing to exchange");
        // They have signed in, but the plan may not be used.
        lock(&w).scope = "openid profile email".into();
        assert_eq!(why(sign_in(l, &w).unwrap_err()), (Kind::Told, REFUSED.into()));
        assert!(l.account().is_none() && l.read().unwrap().known[0].client.starts_with("oaiapp_"));
        assert_eq!(lock(&w).returned(), ["refresh-anna-1"]);
        // The next time they are asked again, and only then.
        lock(&w).scope = SCOPES.into();
        assert_eq!(sign_in(l, &w).unwrap().1["prompt"], "consent");
        assert!(!sign_in(l, &w).unwrap().1.contains_key("prompt"));
        lock(&w).answers = vec![(400, json!({"error": "invalid_grant"}).to_string())];
        assert_eq!(why(sign_in(l, &w).unwrap_err()), (Kind::Told, EXPIRED.into()));
        assert_eq!(l.pass().unwrap(), "access-anna-3", "who was signed in still is");
    }

    #[test]
    fn every_account_has_a_number_of_its_own() {
        let (home, w) = world();
        let l = home.login(&w);
        // Who has signed in, and the number in each page that has been opened.
        let comes = |who: &'static str| {
            lock(&w).sub = who;
            let all = RefCell::new(Vec::new());
            let account = l.sign_in(&AtomicBool::new(false), &|url| {
                let last = RefCell::default();
                let back = browser(&w, &last, url);
                all.borrow_mut().push(last.take()["client_id"].clone());
                std::thread::spawn(move || visit(&back, None));
                Ok(())
            });
            let saved = l.read().unwrap();
            assert_eq!((account.unwrap().who, saved.known[0].sub.as_str(), &saved.pass.unwrap().client), (format!("{who}@example.com"), who, &saved.known[0].client));
            all.take()
        };
        assert_eq!(comes("anna"), [NEWCOMER]);
        l.sign_out().unwrap();
        // Ben does not get to the end, and Anna has lost nothing.
        lock(&w).sub = "ben";
        let count = Cell::new(0);
        let e = l.sign_in(&AtomicBool::new(false), &|url| {
            if count.replace(count.get() + 1) == 1 {
                bail!("no second page");
            }
            let back = browser(&w, &RefCell::default(), url);
            std::thread::spawn(move || visit(&back, None));
            Ok(())
        });
        assert_eq!(e.unwrap_err().to_string(), "no second page");
        // What was not wanted is given back.
        assert_eq!(lock(&w).returned(), ["refresh-anna-1", "refresh-ben-2"]);
        assert_eq!(comes("anna"), ["oaiapp_0"]);
        l.sign_out().unwrap();
        assert_eq!(comes("ben"), ["oaiapp_0", NEWCOMER]);
        let ben = l.read().unwrap().known[0].client.clone();
        // From now on, going back and forth takes one page and no new number.
        for (who, number) in [("anna", "oaiapp_0"), ("ben", &ben), ("anna", "oaiapp_0")] {
            l.sign_out().unwrap();
            assert!(l.read().unwrap().known.iter().all(|k| k.email.is_empty()));
            assert_eq!(comes(who), [number]);
        }
        // The same one again is not what was expected, but there is nothing new either.
        l.sign_out().unwrap();
        assert_eq!(comes("anna"), [&ben, "oaiapp_0"]);
        // It has only come to its end, so it is probably the same one.
        l.change(|s| s.pass = None).unwrap();
        assert_eq!(comes("anna"), ["oaiapp_0"]);
        // A number that nobody knows any more goes, and the others stay.
        l.ends_in(0);
        lock(&w).answers = vec![(401, json!({"error": "invalid_client"}).to_string())];
        assert_eq!(why(l.pass().unwrap_err()).0, Kind::Key);
        assert_eq!(l.read().unwrap().known.iter().map(|k| k.client.as_str()).collect::<Vec<_>>(), [&ben]);
        let all: Vec<_> = (0..20).map(|i| Known { client: format!("c{i}"), sub: format!("s{i}"), ..Default::default() }).collect();
        assert_eq!(l.change(|s| all.into_iter().for_each(|k| s.put(k))).unwrap().known.len(), MOST);
    }

    #[test]
    fn signs_out_in_any_case() {
        let (home, w) = world();
        let l = home.login(&w);
        sign_in(l, &w).unwrap();
        lock(&w).revoke = vec![503];
        l.sign_out().unwrap(); // the second try has worked
        sign_in(l, &w).unwrap();
        lock(&w).revoke = vec![503, 503];
        assert_eq!(why(l.sign_out().unwrap_err()), (Kind::Told, UNTOLD.into()));
        let saved = l.read().unwrap();
        assert!(l.account().is_none() && saved.known[0].email.is_empty() && saved.known[0].client == "oaiapp_0" && saved.host.starts_with("urn:uuid:"));
        l.sign_out().unwrap(); // nothing left to say
        sign_in(l, &w).unwrap();
        let far = leak(Login::new("http://127.0.0.1:9", Some(home.0.clone())));
        assert!(far.sign_out().is_err() && far.account().is_none() && l.account().is_none());
    }

    #[test]
    fn keeps_whole_things_only() {
        let (home, w) = world();
        let l = home.login(&w);
        sign_in(l, &w).unwrap();
        // It stopped in the middle of writing.
        std::fs::write(home.0.join("chatgpt.new"), "half").unwrap();
        assert!(home.login(&w).account().is_some() && l.change(|_| ()).is_ok() && !home.0.join("chatgpt.new").exists());
        // There is no room for the new one, but it is not lost, and it is saved later.
        l.ends_in(0);
        std::fs::create_dir(home.0.join("chatgpt.new")).unwrap();
        assert_eq!((l.pass().unwrap(), l.pass().unwrap()), ("access-anna-2".into(), "access-anna-2".into()));
        assert_eq!(home.login(&w).read().unwrap().pass.unwrap().refresh, "refresh-anna-1");
        std::fs::remove_dir(home.0.join("chatgpt.new")).unwrap();
        l.pass().unwrap();
        assert_eq!(home.login(&w).read().unwrap().pass.unwrap().refresh, "refresh-anna-2");
        // Somebody has signed in again in another copy, and that is newer than what
        // could not be saved here.
        l.ends_in(0);
        std::fs::create_dir(home.0.join("chatgpt.new")).unwrap();
        assert_eq!(l.pass().unwrap(), "access-anna-3");
        std::fs::remove_dir(home.0.join("chatgpt.new")).unwrap();
        sign_in(home.login(&w), &w).unwrap();
        assert_eq!((l.pass().unwrap(), l.read().unwrap().pass.unwrap().refresh), ("access-anna-4".into(), "refresh-anna-4".into()));
        // There is no room in the middle of signing in.
        l.sign_out().unwrap();
        lock(&w).full = Some(home.0.clone());
        assert_eq!(why(sign_in(l, &w).unwrap_err()), (Kind::Told, UNSAVED.into()));
        assert!(l.account().is_none() && lock(&w).returned() == ["refresh-anna-4", "refresh-anna-5"]);
        lock(&w).full = None;
        std::fs::remove_dir(home.0.join("chatgpt.new")).unwrap();
        // One of another time, and one that was damaged.
        let put = |v: Value| std::fs::write(home.0.join("chatgpt.bin"), seal(v.to_string().as_bytes()).unwrap()).unwrap();
        put(json!({"host": "urn:uuid:x", "client": "oaiapp_0", "sub": "anna", "consent": true, "misses": 1, "pass": {"client": "oaiapp_0", "who": "Anna", "access": "access-old", "ends": now() + 3600}}));
        assert_eq!((l.account().unwrap().who.as_str(), l.pass().unwrap().as_str(), l.read().unwrap().known.len()), ("Anna", "access-old", 0));
        put(json!({"known": [{"client": 7}], "pass": []}));
        assert!(l.account().is_none() && l.sign_out().is_ok());
        // A broken file is as good as none.
        std::fs::write(home.0.join("chatgpt.bin"), "nonsense").unwrap();
        assert_eq!((l.account(), why(l.pass().unwrap_err()).0), (None, Kind::NoKey));
        assert_eq!(sign_in(l, &w).unwrap().1["client_id"], NEWCOMER);
    }

    #[test]
    fn shows_nothing_secret() {
        let (home, w) = world();
        let l = home.login(&w);
        sign_in(l, &w).unwrap();
        let saved = l.read().unwrap();
        let shown = format!("{saved:?} {:?}", saved.pass);
        assert!(!shown.contains("access-") && !shown.contains("refresh-") && !shown.contains("@"), "{shown}");
        assert_eq!(crate::keys::scrub("bad access-anna-1, refresh-anna-1.", ""), "bad \u{2026}, \u{2026}.");
        // OpenAI repeats what it did not like.
        l.ends_in(0);
        lock(&w).answers = vec![(400, json!({"error": {"code": "odd", "message": "cannot use refresh-anna-1"}}).to_string())];
        assert_eq!(why(l.pass().unwrap_err()).1, "cannot use \u{2026}");
    }

    #[test]
    fn says_it_in_every_language() {
        use crate::tongue::{Tongue, phrases};
        for words in [REFUSED, TOO_LONG, EXPIRED, UNSAVED, STUCK, CLOSED, UNTOLD] {
            for t in [Tongue::Hindi, Tongue::Punjabi, Tongue::Spanish, Tongue::French] {
                assert_ne!(phrases::to(t, words, false), words, "{t:?}");
            }
        }
    }

    #[test]
    fn reads_and_writes_addresses() {
        let text = "a b+c/d=e&f%\u{E4}\u{65E5}";
        assert_eq!(encoded(&[("x", text)]), "x=a%20b%2Bc%2Fd%3De%26f%25%C3%A4%E6%97%A5");
        assert_eq!(decoded(&encoded(&[("x", text)])[2..]), text);
        assert_eq!(decoded("a+b%2"), "a b%2");
        assert!(same("abc", "abc") && !same("abc", "abd") && !same("abc", "ab") && same("", ""));
        // The example of the standard (RFC 7636).
        assert_eq!(URL_SAFE_NO_PAD.encode(sha256(b"dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk").unwrap()), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
    }
}
