//! Autumn for the desktop: a ring of light that is always there and listens, a
//! pill with words that comes out of it, a tray icon and a history.
#![windows_subsystem = "windows"]
mod face;
mod guard;
mod history;
mod icon;
mod loads;
mod panel;
mod reader;
mod settings;
mod tray;
mod wishes;
mod worker;

use face::{Kind, Line, Strip, Tool, Touch};
use panel::layout;
use std::cell::RefCell;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};
use tray::Choice;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::RemoteDesktop::{NOTIFY_FOR_THIS_SESSION, WTSRegisterSessionNotification};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Controls::{EM_GETSEL, EM_SETSEL};
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, w};
use wingman::agent::{Event, Reply, Told};
use wingman::attention::{self, Attention, Level};
use wingman::board::Tab;
use wingman::chat::{self, Own};
use wingman::wish::{self, Wish};
use wingman::speech::{self, Heard, Listener};
use wingman::store::{self, Replies, Settings};
use wingman::helper::Found;
use wingman::packs::Pack;
use wingman::person::{self, Person, Mood};
use wingman::tongue::{self, Tongue};
use wingman::{apps, cancel, hand, ink, input, keys, local, mic, proof, runner, steer, timers, uia, voice, win};
use worker::{Command, Failure, Update, Worker};

const CLASS: PCWSTR = w!("WingmanBar");
const WM_WAKE: u32 = WM_APP + 1;
const WM_TRAY: u32 = WM_APP + 2;
const WM_SHOW_BAR: u32 = WM_APP + 3;
const WM_ESC: u32 = WM_APP + 4;
const WM_FACE: u32 = WM_APP + 5;

/// The pill goes away; the ring stays.
const HIDE_TIMER: usize = 1;
/// Once a second, see `look_around`.
const LOOK_TIMER: usize = 2;
/// A task takes a while.
const STATUS_TIMER: usize = 3;
/// A sentence broke off, and nothing more has come.
const MORE_TIMER: usize = 4;
/// Nobody has answered a question.
const ASK_TIMER: usize = 5;

/// After this long without any sign of progress, a word shows that the request
/// has been understood, and after this long, that it has not been forgotten.
const FIRST_WORD: Duration = Duration::from_millis(2500);
const NEXT_WORD: Duration = Duration::from_secs(10);
/// The same sentence within this time is the same request.
const AGAIN: Duration = Duration::from_secs(20);
/// So long, a few words more may still be about the last request.
const FOLLOWS: Duration = Duration::from_secs(60);
/// How long to wait for the rest of a sentence that broke off.
const MORE: u32 = 3500;
/// A question that nobody answers is dropped after this long.
const PATIENCE: u32 = 45_000;
/// Whoever has not touched the mouse or the keyboard for so long is not there.
const AWAY: Duration = Duration::from_secs(120);
/// How often to try to listen again when that was not possible.
const RETRY: Duration = Duration::from_secs(30);
/// An explanation is not given again sooner than this.
const HINT: Duration = Duration::from_secs(30 * 60);
/// A sentence without any new word for this long has ended somehow. And so long
/// the pill stays open for somebody who has clicked, and then says nothing.
const STUCK: Duration = Duration::from_secs(10);
/// For this long after a closing question, "Yes" and "No" answer it.
const OPEN_QUESTION: Duration = Duration::from_secs(60);
/// A reminder does not burst into a sentence or a task, but it waits no longer.
const HOLD_BACK: Duration = Duration::from_secs(60);
/// It is repeated until the user shows up, but not for ever.
const RING_AGAIN: Duration = Duration::from_secs(30);
const RINGS: u32 = 10;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Mode {
    /// Only the ring is there.
    Idle,
    /// The pill is open for a request; the user speaks or types.
    Input,
    /// The user is speaking to Autumn.
    Hearing,
    Working,
    Approval,
    Asking,
    Result { ok: bool },
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Ears {
    /// The user wants it so, or there is no speech model.
    Off,
    Starting,
    On,
    /// There is no microphone at the moment, or it is muted.
    Lost,
}

/// A timer that has run out, until the user shows that they know.
struct Ringing {
    text: String,
    /// When that was.
    at: String,
    began: Instant,
    /// How often it has been said, and when it was said last.
    times: u32,
    last: Instant,
    /// When the mouse or the keyboard was used last.
    used: u32,
    /// When Autumn may have used them herself.
    own: Instant,
}

/// What opens when somebody clicks on a name in the pill.
#[derive(Clone, PartialEq, Debug)]
enum Link {
    /// An address on the web.
    Page(String),
    Settings,
    Quit,
}

struct Ui {
    bar: HWND,
    edit: HWND,
    mode: Mode,
    /// Main text: words being heard, a question or an answer.
    text: String,
    /// What kind of answer it is, and what can be clicked on below it.
    kind: Kind,
    links: Vec<(String, Link)>,
    /// What has been done last for this request.
    step: Option<Line>,
    /// What there was to read while it was being done.
    card: String,
    /// What came of the first of two wishes, while the second is being done.
    earlier: String,
    /// The window the user is working in.
    window: Option<HWND>,
    /// Where the ring is while there is no pill.
    home: (i32, i32),
    settings: Settings,
    hotkey_ok: bool,
    taskbar_created: u32,
    worker: Worker,

    /// None when the speech model is not installed.
    listener: Option<Listener>,
    ears: Ears,
    /// The microphone was turned off by a word, and not in the settings.
    deaf: bool,
    /// It is off in the settings, but the user has clicked to say something.
    once: bool,
    /// Nobody can speak to Autumn while the PC is locked.
    locked: bool,
    /// The user knows that she cannot hear.
    warned: bool,
    /// Why she cannot hear, to be said after the call that is going on.
    owed: Option<String>,
    /// When listening was last tried.
    tried: Instant,
    /// Number of the current listening session; older results are ignored.
    session: u64,
    attention: Attention,
    /// Autumn has said that it is there.
    greeted: bool,
    /// The settings could be read.
    intact: bool,

    /// Number of the current turn. See `Command`.
    turn: u64,
    /// The request being worked on, what the task is called, and words heard in
    /// the meantime.
    request: String,
    title: String,
    heard: String,
    /// The user has said "Wait", and the task rests until they say "Go on".
    paused: bool,
    /// Nobody was there when she started. This was the last time that somebody
    /// touched the mouse or the keyboard.
    away: Option<u32>,
    missed_them: bool,
    /// They have told her to wait, but she was doing nothing.
    rests: bool,
    /// The user wants to type, so the keyboard is ours.
    keys: bool,
    /// They type while she works, and she was already waiting before that.
    waited: bool,
    /// What is in the field, and what is selected there. Old words may stay in
    /// it while nobody types.
    typed: String,
    caret: (usize, usize),
    /// When the last word was heard.
    word: Instant,
    /// The request was spoken, so it may have been meant for somebody else.
    overheard: bool,
    /// The last closing message was a question, such as "Shall I delete it?"
    /// Until then, "Yes" and "No" answer it.
    asks: Option<Instant>,
    /// That question was whether to end the program.
    leaving: bool,
    /// When the last request was made.
    since: Instant,
    /// The sentence being heard began before Claude's question was shown.
    halfway: bool,
    asked: Option<Instant>,
    /// Comes if the user does not finish the sentence.
    later: Option<String>,
    /// When the user last asked for a drawing. They may go on about it.
    drew: Option<Instant>,

    can_speak: bool,
    /// How she answered before she was told to be silent.
    spoke: Replies,
    /// What was said or shown last, for "Say that again".
    last: String,
    /// What was said since the last step of this request.
    said: String,
    /// When there was last something to see or to hear, and how often a few
    /// words have been said to fill the time.
    news: Instant,
    filled: u32,
    /// The helpers that are looking something up, and what they have answered.
    helping: Vec<u64>,
    answer: String,
    /// One of them belongs to the last request.
    helped: bool,
    /// The model has changed how she talks, and these are her own words for it, or
    /// it could not, and this is why.
    changed: Option<String>,
    refused: Option<String>,
    /// When the next timer rings, and what is ringing.
    due: Option<SystemTime>,
    ringing: Option<Ringing>,
    /// A film or a game fills the screen, so the ring hides.
    full_screen: bool,
    /// A game has the whole screen, and gets the graphics card to itself.
    game: bool,
    /// When the user was last told that the name is needed.
    hinted: Option<Instant>,
}

impl Ui {
    /// True while not every sentence counts.
    fn resting(&self) -> bool {
        self.attention.level(Instant::now(), speech::public()) != Level::Any
    }

    /// The last answer ended with a question, not long ago.
    fn asks(&self) -> bool {
        self.asks.is_some_and(|until| Instant::now() < until)
    }

    /// Nothing has been done yet but to hear what the user wants.
    fn waits(&self) -> bool {
        self.step.as_ref().is_none_or(|s| s.kind == Kind::Request)
    }

    /// "Shall I close myself?" is still to be answered.
    fn is_leaving(&self) -> bool {
        self.leaving && self.asks()
    }

    /// The user is typing, so what is being said is not for Autumn.
    fn types(&self) -> bool {
        self.keys && !self.typed.trim().is_empty()
    }

    /// How she answers at the moment. Without a voice, she has to write.
    fn replies(&self) -> Replies {
        if self.can_speak && voice::works() { self.settings.replies() } else { Replies::Text }
    }

    fn send(&self, c: Command) {
        let _ = self.worker.commands.send(c);
    }
}

thread_local! {
    static UI: RefCell<Option<Ui>> = const { RefCell::new(None) };
}

/// Borrow the state briefly. Never call into Windows from inside `f` in a way
/// that sends messages back to us: the state would already be borrowed.
fn ui<R>(f: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    UI.with(|u| u.try_borrow_mut().ok().and_then(|mut u| u.as_mut().map(f)))
}

fn main() {
    let guarded = guard::is_guarded();
    let result = if guarded { run() } else { guard::watch() };
    if let Err(e) = result {
        alert(&format!("{e:#}"));
    }
    if guarded {
        guard::leave();
    }
}

fn alert(text: &str) {
    unsafe { MessageBoxW(None, &HSTRING::from(text), w!("Autumn"), MB_OK | MB_ICONERROR | MB_SETFOREGROUND) };
}

fn run() -> anyhow::Result<()> {
    unsafe {
        // Only one copy at a time.
        let _only = CreateMutexW(None, false, w!("Local\\WingmanDesktop"))?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            guard::show_other();
            return Ok(());
        }
        guard::note_crashes();
        guard::hurry();
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)?;
        let (settings, intact) = Settings::load();
        let _ = store::shorten_history(); // another program may have it open

        let instance = GetModuleHandleW(None)?.into();
        let app_icon = icon::create(32)?;
        for (name, proc) in [(CLASS, bar_proc as _), (settings::CLASS, settings::proc as _), (tray::CLASS, tray::proc as _)] {
            let class = WNDCLASSW {
                style: CS_DBLCLKS,
                lpfnWndProc: Some(proc),
                hInstance: instance,
                lpszClassName: name,
                hCursor: LoadCursorW(None, IDC_ARROW)?,
                hIcon: app_icon,
                hbrBackground: CreateSolidBrush(panel::BACK),
                ..Default::default()
            };
            anyhow::ensure!(RegisterClassW(&class) != 0, "could not register the window");
        }
        // Nobody sees this window. It has the keyboard while the user types, and
        // the pill shows what is in its field.
        let bar = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT,
            CLASS, w!("Autumn"), WS_POPUP | WS_CLIPCHILDREN,
            0, 0, 40, 24, None, None, Some(instance), None,
        )?;
        SetLayeredWindowAttributes(bar, COLORREF(0), 1, LWA_ALPHA)?;
        let edit = CreateWindowExW(
            WINDOW_EX_STYLE(0), w!("EDIT"), None,
            WS_CHILD | WS_VISIBLE | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
            0, 0, 40, 24, Some(bar), None, Some(instance), None,
        )?;

        win::ask_with(worker::wait_for_click, || worker::click(false));
        let taskbar_created = RegisterWindowMessageW(w!("TaskbarCreated"));
        let worker = worker::start(bar, WM_WAKE, settings.mind(), settings.ahead);
        let link = worker.link.clone();
        let raw = bar.0 as isize;
        cancel::on_esc(move || {
            let _ = PostMessageW(Some(HWND(raw as *mut _)), WM_ESC, WPARAM(0), LPARAM(0));
        });
        let recording = guard::option("--listen-to").map(Into::into);
        person::choose(settings.person());
        person::choose_mood(settings.mood());
        tongue::choose(settings.tongue());
        let listener = speech::installed(settings.tongue()).then(|| listener(link, recording, &settings.microphone));
        let hotkey_ok = register_hotkey(bar, &settings.hotkey);
        voice::start(guard::is_back());
        face::start(bar, WM_FACE);
        hand::start();
        hand::on_away(|_| face::stir());
        ink::start();
        let now = Instant::now();
        UI.with(|u| {
            *u.borrow_mut() = Some(Ui {
                bar, edit,
                mode: Mode::Idle, text: String::new(), kind: Kind::Said, links: Vec::new(), step: None, card: String::new(), earlier: String::new(),
                window: None, home: (0, 0), settings, hotkey_ok, taskbar_created, worker,
                listener, ears: Ears::Off, deaf: false, once: false, locked: false, warned: false, owed: None, tried: now, session: 0, attention: Attention::default(), greeted: false, intact,
                turn: 1, request: String::new(), title: String::new(), heard: String::new(), paused: false, away: None, missed_them: false, rests: false, keys: false, waited: false, typed: String::new(), caret: (0, 0), word: now, overheard: false, asks: None, leaving: false, since: now, halfway: false,
                asked: None, later: None, drew: None,
                can_speak: true, spoke: Replies::Both, last: String::new(), said: String::new(), news: now, filled: 0,
                helping: Vec::new(), answer: String::new(), helped: false, changed: None, refused: None, due: None, ringing: None, full_screen: false, game: false, hinted: None,
            })
        });
        dress();
        tray::show(NIM_ADD);
        let _ = WTSRegisterSessionNotification(bar, NOTIFY_FOR_THIS_SESSION);
        set_due(); // some timers may have run out while Autumn was away
        look_around();
        SetTimer(Some(bar), LOOK_TIMER, 1000, None);
        // Nothing is heard before the user knows about it.
        if ui(|u| u.settings.agreed) == Some(true) {
            begin();
            if wishes::mind().is_none() && !guard::is_quiet() && !guard::is_back() {
                settings::show_steps();
            }
        } else {
            settings::show();
        }

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            if settings::key(&msg) {
                continue;
            }
            // Until an opened app appears, a hidden field may have the keyboard.
            let typing = msg.hwnd == edit && ui(|u| u.keys) == Some(true);
            if msg.message == WM_KEYDOWN && typing {
                match VIRTUAL_KEY(msg.wParam.0 as u16) {
                    VK_RETURN => {
                        submit();
                        continue;
                    }
                    VK_ESCAPE => {
                        dismiss();
                        continue;
                    }
                    _ => {}
                }
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
            if typing {
                read_edit();
            }
            settings::after(&msg);
        }
        Ok(())
    }
}

fn listener(link: worker::Link, recording: Option<PathBuf>, microphone: &str) -> Listener {
    let l = Listener::new(recording, Box::new(move |session, heard| match heard {
        Heard::Sound => face::stir(),
        _ => link.send(Update::Heard(session, heard)),
    }));
    l.choose(microphone);
    l
}

fn register_hotkey(bar: HWND, keys: &str) -> bool {
    let Ok(codes) = input::parse_keys(keys) else { return false };
    let (mut mods, mut key) = (MOD_NOREPEAT, None);
    for k in codes {
        match k {
            VK_CONTROL => mods |= MOD_CONTROL,
            VK_SHIFT => mods |= MOD_SHIFT,
            VK_MENU => mods |= MOD_ALT,
            VK_LWIN => mods |= MOD_WIN,
            other => key = Some(other),
        }
    }
    key.is_some_and(|k| unsafe { RegisterHotKey(Some(bar), 1, mods, k.0 as u32) }.is_ok())
}

/// "ctrl+shift+space" -> "Ctrl+Shift+Space"
fn pretty(keys: &str) -> String {
    let word = |k: &str| k[..1].to_uppercase() + &k[1..];
    keys.split('+').map(str::trim).filter(|k| k.is_ascii() && !k.is_empty()).map(word).collect::<Vec<_>>().join("+")
}

fn timer(id: usize, ms: u32) {
    if let Some(bar) = ui(|u| u.bar) {
        unsafe { SetTimer(Some(bar), id, ms, None) };
    }
}

fn no_timer(id: usize) {
    if let Some(bar) = ui(|u| u.bar) {
        let _ = unsafe { KillTimer(Some(bar), id) };
    }
}

// ---- Speaking ----

/// How long it takes to say this.
fn length(text: &str) -> Duration {
    Duration::from_millis(text.chars().count() as u64 * 60)
}

/// Say something, after what is being said. A new request has made the voice
/// fall silent, so that can only be a reminder, or belongs to this.
fn speak(text: &str) {
    if text.trim().is_empty() {
        return;
    }
    let aloud = ui(|u| {
        let now = Instant::now();
        (u.last, u.news) = (text.to_string(), now);
        let aloud = u.can_speak && u.settings.replies().speaks();
        // What the user says next is probably an answer, unless there are
        // others who are talking.
        if !speech::public() {
            u.attention.spoke(now, if aloud { length(text) } else { Duration::ZERO });
        }
        aloud
    });
    if aloud == Some(true) {
        voice::add(text);
    }
}

/// The same for words that nobody wants to hear again.
fn speak_aside(text: &str) {
    let last = ui(|u| u.last.clone()).unwrap_or_default();
    speak(person::flavour(text));
    ui(|u| u.last = last);
}

/// The question before a step is still open.
fn insist(text: &str) {
    const HINT: &str = "Please click Allow or Don\u{2019}t.";
    speak_aside(text);
    ui(|u| {
        if !u.replies().speaks() && u.mode == Mode::Approval && !u.text.starts_with(HINT) {
            u.text = format!("{HINT}\n{}", u.text);
        }
    });
}

/// The same for `remark`.
fn remark_aside(text: &str) {
    let last = ui(|u| u.last.clone()).unwrap_or_default();
    remark(text);
    ui(|u| u.last = last);
}

/// The voice falls silent, because the user has something to say.
fn give_way() {
    let mut missed = voice::interrupt();
    let matters = ui(|u| {
        // A reminder comes again, and a question has been understood.
        missed.retain(|t| u.ringing.as_ref().is_none_or(|r| r.text != *t) && !chat::greets(t));
        !matches!(u.mode, Mode::Asking | Mode::Approval) && !u.asks()
    });
    if matters == Some(true) && !missed.is_empty() {
        voice::missed(missed.join(" "));
    }
}

/// She talks in another way from now on. What she has said and what she was about
/// to say in the old one is over, or it would sound as if two of her answered.
fn turn_over() {
    voice::forget();
    voice::changed();
    ui(|u| {
        [&mut u.last, &mut u.said, &mut u.card, &mut u.earlier, &mut u.answer].into_iter().for_each(String::clear);
        u.step.take_if(|s| s.kind != Kind::Request && s.kind != Kind::Step);
    });
}

/// What she answers by herself. "English" may be the answer to a question of hers,
/// or belong to the last request, and then it is no order.
fn own(text: &str) -> Option<Own> {
    let (open, busy) = ui(|u| (u.mode == Mode::Asking || u.asks(), u.mode == Mode::Working || !u.request.is_empty() && u.since.elapsed() < FOLLOWS)).unwrap_or_default();
    chat::own(text).filter(|o| !matches!(o, Own::Wish(_)) || !(open && wish::is_brief(text) || busy && wish::may_be_for_a_task(text)))
}

/// Say and show something that belongs to no task.
fn remark(text: &str) {
    #[cfg(test)]
    settings::tests::HEARD.with_borrow_mut(|h| h.push(text.into()));
    let text = person::flavour(text);
    speak(text);
    put(text, Kind::Said);
}

fn put(text: &str, kind: Kind) {
    let done = ui(|u| if is_busy(u) || u.mode == Mode::Input { aside(u, text) } else { result(u, text, kind, true) });
    if done.is_some() {
        layout();
        hide_later();
    }
}

/// Show something in the middle of a task, unless the user only wants to hear it.
fn aside(u: &mut Ui, text: &str) {
    if u.replies().writes() {
        u.step = Some(Line::new(Kind::Note, text));
    }
}

fn result(u: &mut Ui, text: &str, kind: Kind, ok: bool) {
    (u.mode, u.kind) = (Mode::Result { ok }, kind);
    u.text = text.to_string();
    (u.step, u.asks, u.leaving) = (None, None, false);
    u.links.clear();
}

/// Listen, and say hello as soon as that works.
fn begin() {
    // While nobody is there, perhaps at night, she neither listens nor speaks.
    if (guard::is_quiet() || guard::is_back()) && input::rest() > AWAY {
        ui(|u| u.away = Some(input::last_use()));
        return;
    }
    start_listening(true);
    // With a microphone, the greeting waits until it is open.
    if ui(|u| u.ears) == Some(Ears::Off) {
        greet();
    }
}

/// The first words, once it can hear.
fn greet() {
    // Somebody who has just come back should hear that the microphone is on.
    let quiet = guard::is_quiet() && ui(|u| u.missed_them) != Some(true);
    let remark = |text: &str| if quiet { put(text, Kind::Note) } else { remark(text) };
    let Some(can_listen) = ui(|u| {
        u.greeted = true;
        u.attention.wake(Instant::now());
        u.listener.is_some()
    }) else { return };
    if guard::is_back() {
        remark("I'm back. Something inside me broke, so I had to start again.");
    } else if !can_listen {
        remark("I can't listen, because my speech model is not installed. Click me to type.");
    } else if ui(|u| u.ears) == Some(Ears::On) {
        let first = ui(|u| !std::mem::replace(&mut u.settings.introduced, true)) == Some(true);
        remark(&chat::hello(first));
        if first {
            save(|_| ());
        }
    } else {
        remark("My microphone is off. Click me when you want to say something.");
    }
    tell_troubles(&remark);
}

/// Say that she cannot hear the user.
fn tell_deaf(why: &str) {
    let text = format!("I can't hear you: {}. But you can click me and type.", why.trim_end_matches('.'));
    let first = ui(|u| !std::mem::replace(&mut u.greeted, true)) == Some(true);
    let quiet = first && guard::is_quiet() && ui(|u| u.missed_them) != Some(true);
    // A room without any sound at all is possible as well, so she does not call into it.
    let unsure = why == speech::SILENCE;
    ui(|u| u.warned |= !unsure);
    let remark = |text: &str| if quiet { put(text, Kind::Note) } else { remark(text) };
    if unsure { put(&text, Kind::Note) } else { remark(&text) }
    if first {
        tell_troubles(&remark);
    }
}

/// What the user has to know at every start.
fn tell_troubles(remark: &dyn Fn(&str)) {
    if ui(|u| u.intact) == Some(false) {
        remark("My settings file was damaged, so I'm using the usual settings.");
    }
    // Whoever is just choosing somebody does not have to be told.
    if wishes::mind().is_none() && !settings::is_open() {
        remark(&wishes::nobody());
    }
}

// ---- Listening ----

/// Words that are being spoken at the moment count, unless this is a `fresh`
/// start.
fn start_listening(fresh: bool) {
    ui(|u| {
        // Only the user, or the end of the lock, begins afresh.
        u.locked &= !fresh;
        let Some(l) = u.listener.as_ref().filter(|_| (u.once || u.settings.listen && !u.deaf) && !u.locked && u.away.is_none() && u.settings.agreed) else { return };
        u.session += 1;
        if matches!(u.ears, Ears::Off) {
            u.ears = Ears::Starting;
        }
        u.tried = Instant::now();
        u.heard.clear();
        l.start(u.session, fresh);
    });
}

/// Listen to what comes after the sentence that is being said.
fn skip_sentence() {
    start_listening(true);
    ui(|u| {
        if let Some(l) = &u.listener {
            l.skip();
        }
    });
}

/// Turn the microphone off.
fn stop_listening() {
    let mode = ui(|u| {
        u.session += 1;
        (u.ears, u.once) = (Ears::Off, false);
        u.heard.clear();
        if let Some(l) = &u.listener {
            l.stop();
        }
        u.mode
    });
    if mode == Some(Mode::Hearing) {
        withdraw(); // the sentence would never end
    }
    layout();
}

/// The user turns to Autumn, so it listens again, even if it was told not to.
/// If that was in the settings, it does so for one request.
fn hear_again() -> bool {
    let was_deaf = ui(|u| {
        let off = !u.settings.listen && !std::mem::replace(&mut u.once, !u.settings.listen);
        std::mem::take(&mut u.deaf) || off
    }) == Some(true);
    if was_deaf {
        start_listening(true);
        settings::refresh();
    }
    was_deaf
}

fn on_heard(session: u64, heard: Heard) {
    let Some(Some(mode)) = ui(|u| (u.session == session).then_some(u.mode)) else { return };
    let asked = |u: &Ui| mode == Mode::Asking && u.text.to_lowercase().contains("draw");
    let drawing = |u: &mut Ui| asked(u) || u.drew.is_some_and(|t| t.elapsed() < Duration::from_secs(180));
    let right = |t: String| local::as_heard(&t, ui(drawing) == Some(true));
    match heard {
        Heard::Started(halfway) => {
            let warned = ui(|u| {
                (u.halfway, u.ears, u.owed) = (halfway, Ears::On, None);
                std::mem::take(&mut u.warned)
            });
            if ui(|u| u.greeted) == Some(false) {
                return greet();
            }
            if warned == Some(true) {
                remark("I can hear you again.");
            }
        }
        Heard::Partial(t) => {
            // Words appear a little late: these were spoken before the question.
            let late = |u: &Ui| mode == Mode::Asking && u.asked.is_some_and(|t| t.elapsed() < Duration::from_millis(500));
            ui(|u| u.halfway |= late(u));
            return on_words(right(t), false);
        }
        Heard::Sound => {}
        Heard::Nothing => match mode {
            Mode::Hearing if ui(|u| u.later.is_some()) == Some(true) => timer(MORE_TIMER, MORE),
            Mode::Hearing => withdraw(),
            _ => {
                ui(|u| u.heard.clear());
                let_go();
            }
        },
        Heard::Pause(t) => return on_words(right(t), true),
        Heard::Final(t) => return on_sentence(right(t)),
        Heard::Lost(why) | Heard::Failed(why) => {
            let_go();
            let warn = ui(|u| {
                u.heard.clear();
                let new = std::mem::replace(&mut u.ears, Ears::Lost) != Ears::Lost;
                // Once is enough, until she can hear again.
                new && !u.warned
            });
            if mode == Mode::Hearing {
                withdraw(); // the rest of the sentence will never come
            }
            if warn == Some(true) && mic::in_call() {
                // The user may have muted it for that, and knows it.
                ui(|u| u.owed = Some(why));
            } else if warn == Some(true) {
                tell_deaf(&why);
            }
        }
    }
    layout();
}

/// The words without Autumn's name, if they are meant for Autumn.
fn admit(text: &str) -> Option<String> {
    ui(|u| {
        let (now, public) = (Instant::now(), speech::public());
        // "Stop" always counts while there is something to stop.
        if steer::means_stop(text) && (is_busy(u) || !u.helping.is_empty() || u.ringing.is_some() || voice::speaking()) {
            return Some(text.to_string());
        }
        // Autumn waits for these words. A sentence that goes on slowly counts to
        // its end, even if other people are being heard.
        let open = u.later.is_some() || (u.asks() && steer::replies(text));
        let goes_on = u.later.is_some() && u.attention.level(now, public) == Level::Any;
        if goes_on || (!public && (matches!(u.mode, Mode::Input | Mode::Asking) || open)) {
            u.attention.expect(now);
        }
        u.attention.admit(text, now, public)
    })
    .flatten()
}

/// Words that ask for nothing. While the pill is open for a request, nearly
/// everything is meant for Autumn, such as "Is this right?"
fn is_idle(mode: Mode, text: &str) -> bool {
    // "No" and "That's right" answer a question that is still open.
    if steer::replies(text) && ui(|u| u.asks()) == Some(true) {
        return false;
    }
    let idle = if mode == Mode::Input { steer::says_nothing(text) } else { steer::is_chatter(text) };
    idle || steer::objects(text)
}

/// The sentence so far. A pause may be its end.
fn on_words(whole: String, pause: bool) {
    let Some((mode, waits, typing)) = ui(|u| (u.mode, u.later.is_some(), u.types())) else { return };
    let named = attention::called(&whole).is_some();
    // Somebody else is speaking while the user types, unless it has the name.
    if typing && !named {
        return;
    }
    let Some(text) = admit(&whole) else {
        // At first it seemed to be for Autumn, as in "Autumn is a good film".
        if mode == Mode::Hearing && !waits {
            withdraw();
            layout();
        }
        return;
    };
    let stop = steer::means_stop(&text);
    ui(|u| {
        u.word = Instant::now();
        // A television cannot end this. A request does once it gets anywhere.
        u.ringing.take_if(|_| stop || named);
    });
    // Whoever speaks to Autumn wants to be listened to.
    if voice::speaking() {
        if stop || named || steer::objects(&text) {
            voice::stop();
        } else if !steer::is_chatter(&text) && text.split_whitespace().count() > 1 {
            give_way();
        }
    }
    match mode {
        Mode::Working | Mode::Approval if pause && stop => return stop_by_voice(),
        // Already before the sentence is over, because every step may be one too many.
        Mode::Working if pause && steer::waits(&text) => {
            steer::hold(true);
            ui(|u| u.heard = text);
        }
        Mode::Working | Mode::Approval => {
            ui(|u| u.heard = text);
        }
        Mode::Asking => {
            timer(ASK_TIMER, PATIENCE);
            ui(|u| u.heard = text);
        }
        Mode::Hearing if waits => {
            timer(MORE_TIMER, MORE * 3); // never without an end
            ui(|u| u.text = local::join(&u.request, &text));
        }
        // Not a request, or not yet.
        Mode::Result { .. } | Mode::Idle if stop || text.is_empty() || is_idle(mode, &text) => return,
        Mode::Input | Mode::Hearing | Mode::Result { .. } | Mode::Idle => {
            ui(|u| {
                // So far there may be only her name.
                let shown = if text.is_empty() { whole.clone() } else { text.clone() };
                if mode == Mode::Input {
                    u.heard = shown;
                } else {
                    if mode != Mode::Hearing {
                        u.step = None;
                    }
                    (u.mode, u.text) = (Mode::Hearing, shown);
                }
                // What Autumn answers by itself is nothing for Claude.
                if !text.is_empty() && !u.is_leaving() && chat::own(&whole).is_none() && chat::own(&text).is_none() {
                    u.send(Command::Hear { turn: u.turn, text, pause });
                }
            });
        }
    }
    layout();
}

fn on_sentence(whole: String) {
    let Some((mode, waits, halfway, typing)) = ui(|u| {
        u.heard.clear();
        (u.mode, u.later.is_some(), std::mem::take(&mut u.halfway), u.types())
    }) else { return };
    let named = attention::called(&whole).is_some();
    if typing && !named {
        return;
    }
    let Some(text) = admit(&whole) else {
        let_go();
        if mode == Mode::Hearing && !waits {
            withdraw();
        }
        // The question that was held back is still waiting.
        if waits {
            timer(MORE_TIMER, MORE);
        }
        // The user may not know why nothing happens.
        let public = speech::public();
        let shown = ui(|u| {
            let ignored = match u.attention.level(Instant::now(), public) {
                Level::Any => false,
                Level::Order => steer::sounds_like_one(&whole),
                Level::Name => steer::orders(&whole),
            };
            let tell = ignored && mode == Mode::Idle && !u.full_screen && u.hinted.is_none_or(|t| t.elapsed() > HINT);
            if tell {
                u.hinted = Some(Instant::now());
                result(u, "If you mean me, please say \u{201C}Autumn\u{201D} first.", Kind::Note, true);
            }
            tell
        });
        layout();
        if shown == Some(true) {
            hide_later();
        }
        return;
    };
    let stop = steer::means_stop(&text);
    ui(|u| {
        if named {
            u.attention.expect(Instant::now());
        }
        u.ringing.take_if(|_| stop || named || steer::is_chatter(&text)); // "Okay, thanks"
    });
    if leaves(&text) {
        return;
    }
    // "Close Autumn" says something else without the name.
    let own = [&whole, &text].into_iter().find_map(|s| Some((s.clone(), self::own(s)?)));
    // This is about Autumn, and not the answer that she is waiting for.
    let aside = match own {
        Some((_, Own::Sleep | Own::Deaf | Own::Voice(_) | Own::Wish(_))) => true,
        Some((_, Own::Hush)) => waits,
        _ => self::own(&text).is_none(),
    };
    match mode {
        Mode::Working | Mode::Approval if stop => return stop_by_voice(),
        Mode::Working if steer::waits(&text) => return rest(),
        Mode::Working if steer::objects(&text) => return stop_by_voice(),
        Mode::Working if steer::goes_on(&text) => return go_ahead(),
        Mode::Approval if let Some((said, own)) = own => return answer_myself(&said, own),
        // A voice can refuse, but not approve: it might be somebody else's.
        Mode::Approval if steer::refuses(&text) => {
            answered(false);
            if !steer::objects(&text) {
                steer::push(&text); // perhaps what to do instead
            }
        }
        Mode::Approval if steer::allows(&text) => insist("Please click Allow, so that I know it's you."),
        // This has to be answered first.
        Mode::Approval if named || steer::sounds_like_one(&text) => insist("Please click Allow, or say no."),
        Mode::Approval => {}
        Mode::Hearing if waits && stop => return stop_by_voice(),
        Mode::Asking | Mode::Hearing if (waits || mode == Mode::Asking) && !stop && aside && let Some((said, own)) = own.clone() => {
            if matches!(own, Own::Sleep | Own::Deaf | Own::Hush | Own::Wish(Wish::Quit)) {
                stop_by_voice(); // nobody will answer the question
            } else if waits {
                timer(MORE_TIMER, MORE);
            }
            return answer_myself(&said, own);
        }
        // They are still thinking.
        Mode::Hearing if waits && steer::hesitates(&text) => timer(MORE_TIMER, MORE),
        Mode::Hearing if waits => return go_on(text),
        Mode::Asking if stop => return dismiss(),
        Mode::Input | Mode::Hearing if stop => {
            dismiss();
            return hush(); // a look-up, and her closing question, end as well
        }
        Mode::Idle | Mode::Result { .. } if stop => return hush(),
        // There is nothing to hold, so she only keeps still until they go on.
        Mode::Idle | Mode::Result { .. } | Mode::Hearing if steer::waits(&text) && !steer::objects(&text) => {
            if mode == Mode::Hearing {
                withdraw();
            }
            ui(|u| u.rests = true);
            remark_aside("Okay, I'm waiting.");
        }
        Mode::Idle | Mode::Result { .. } | Mode::Hearing if steer::goes_on(&text) && ui(|u| std::mem::take(&mut u.rests)) == Some(true) => {
            if mode == Mode::Hearing {
                withdraw();
            }
            remark_aside("I'm listening.");
        }
        // "Wait" ends a look-up, too. She may have heard "Hold" first.
        Mode::Idle | Mode::Result { .. } | Mode::Hearing if steer::objects(&text) && ui(|u| !u.helping.is_empty() && !u.asks()) == Some(true) => {
            if mode == Mode::Hearing {
                withdraw();
            }
            return hush();
        }
        Mode::Asking if text.is_empty() || matches!(own, Some((_, Own::Again))) => {
            let question = ui(|u| u.text.clone()).unwrap_or_default();
            voice::stop();
            speak(&question);
        }
        // Somebody only called her name.
        _ if text.is_empty() => {
            if mode == Mode::Hearing {
                withdraw();
            }
            match ui(|u| u.paused) {
                Some(true) => speak_aside("I'm waiting. Say go on when you're ready."),
                _ if mode == Mode::Working => speak_aside("Still working on it."),
                _ => remark_aside("Yes?"),
            }
        }
        // A remark that began before the question was there does not answer it.
        Mode::Asking if halfway && steer::is_chatter(&text) => {}
        Mode::Asking if matches!(own, Some((_, Own::Hush))) => voice::stop(),
        Mode::Asking if !steer::hesitates(&text) => return answer(text),
        Mode::Asking => {} // the sentence has not really begun
        _ if let Some((said, own)) = own => return answer_myself(&said, own),
        // She is doing exactly that. It was heard twice, or they have lost patience.
        Mode::Working if ui(|u| u.since.elapsed() < AGAIN && proof::is_same(&text, &u.request)) == Some(true) => pause(false),
        Mode::Working if !steer::is_chatter(&text) => {
            ui(|u| {
                u.worker.link.record(&format!("  > {text}"));
                u.step = Some(Line::new(Kind::Request, &text));
            });
            steer::push(&text);
            pause(false);
        }
        // "Wait, wow": it was no order to rest after all.
        Mode::Working => steer::hold(ui(|u| u.paused) == Some(true)),
        _ if !is_idle(mode, &text) => return run_request(text, mode != Mode::Input && !named),
        Mode::Input => {}
        _ => {
            if mode == Mode::Hearing {
                withdraw();
            }
            if steer::objects(&text) {
                voice::stop();
            } else if chat::thanks(&text) && !steer::refuses(&text) {
                remark_aside("Any time.");
            } else if named && steer::says_nothing(&text) {
                remark_aside("Yes?");
            } else if named && !steer::agrees(&text) {
                remark_aside("Thank you.");
            }
        }
    }
    layout();
}

/// Something that needs no Claude.
fn answer_myself(question: &str, own: Own) {
    // Claude need not think about it.
    match ui(|u| (u.mode, u.later.is_some())) {
        Some((Mode::Input, _)) => close(),
        Some((Mode::Hearing, false)) => withdraw(),
        _ => {}
    }
    let said = match own {
        Own::Say(t) => t,
        Own::Again => {
            let _ = voice::unheard(); // now it will be
            ui(|u| u.last.clone()).filter(|t| !t.is_empty()).unwrap_or_else(|| "I haven't said anything yet.".into())
        }
        Own::Hush => return hush(),
        Own::Sleep => "I'm here when you call me by my name.".into(),
        Own::Deaf => "My microphone is off now. Click me to turn it on again.".into(),
        Own::Voice(yes) => {
            let now = ui(|u| (u.settings.replies(), u.spoke)).unwrap_or((Replies::Both, Replies::Both));
            answer_with(match yes {
                true if now.0.speaks() => now.0,
                true => now.1,
                false => Replies::Text,
            })
            .into()
        }
        Own::Wish(w) => wishes::grant(w).unwrap_or_else(|why| why),
    };
    ui(|u| {
        u.worker.link.record(&format!("> {question}\n  = {said}"));
        u.send(Command::Told(format!("the user said {} and you answered {}", uia::quoted(question), uia::quoted(&said))));
        // This may be the beginning of a conversation.
        u.attention.overheard(Instant::now(), speech::public());
    });
    remark(&said);
    match own_after(question) {
        Some(Own::Sleep) => drop(ui(|u| u.attention.sleep())),
        Some(Own::Deaf) => {
            ui(|u| u.deaf = true);
            stop_listening();
            settings::refresh();
        }
        Some(Own::Wish(Wish::Quit)) => {
            ui(|u| {
                (u.asks, u.leaving) = (Some(Instant::now() + length(&said) + OPEN_QUESTION), true);
                u.links = vec![("Close Autumn".into(), Link::Quit)];
            });
            layout();
            hide_later();
        }
        _ => {}
    }
}

/// True if this answers "Shall I close myself?"
fn leaves(text: &str) -> bool {
    let Some(Some(mode)) = ui(|u| u.is_leaving().then_some(u.mode)) else { return false };
    let (yes, no) = (steer::allows(text), steer::refuses(text));
    if yes {
        quit();
    } else if no {
        match mode {
            Mode::Input => close(),
            Mode::Hearing => withdraw(),
            _ => {}
        }
        hush();
    }
    yes || no
}

/// What is still to be done once the answer has been given.
fn own_after(question: &str) -> Option<Own> {
    chat::own(question).filter(|o| matches!(o, Own::Sleep | Own::Deaf | Own::Wish(Wish::Quit)))
}

/// Be silent, stop looking things up, and close the pill.
fn hush() {
    voice::stop();
    worker::drop_helpers();
    ui(|u| {
        u.helping.clear();
        // "Never mind" is an answer to her question as well.
        (u.ringing, u.asks) = (None, None);
        if matches!(u.mode, Mode::Result { .. }) {
            u.mode = Mode::Idle;
        }
    });
    layout();
}

/// What was heard is no request after all.
fn withdraw() {
    ui(|u| {
        // But a task that waits for the rest of a sentence must go on without it.
        if u.later.take().is_some() {
            let _ = u.worker.answers.send(None);
            return working(u);
        }
        u.send(Command::Withdraw);
        u.turn += 1;
        u.mode = Mode::Idle;
        u.text.clear();
        u.heard.clear();
    });
}

/// What sounded like "Wait" at first was something else, or is over.
fn let_go() {
    steer::hold(ui(|u| u.paused) == Some(true));
}

fn pause(yes: bool) {
    ui(|u| (u.paused, u.news) = (yes, Instant::now()));
    steer::hold(yes);
}

/// "Wait" was said while a task is running.
fn rest() {
    let new = ui(|u| !u.paused) == Some(true);
    pause(true);
    if new {
        ui(|u| u.worker.link.record("  - the user asked to wait"));
        speak_aside("Okay, I'll wait.");
    }
    layout();
}

/// "Go on" was said after that. The agent then looks at the screen again,
/// because the user may have done something there.
fn go_ahead() {
    steer::push(steer::GO_ON); // first, or a drawing would not know why it may go on
    pause(false);
    ui(|u| {
        u.worker.link.record("  - the user said that it may go on");
        u.step = None;
    });
    layout();
}

/// "Stop" was said while a task is running. Whatever is said next, perhaps in
/// the same breath, is a new request.
fn stop_by_voice() {
    cancel::request();
    end_task();
}

/// "Stop the current task" was chosen in the menu, or the round button pressed.
fn stop_task() {
    cancel::request();
    on_escape();
}

/// The worker notices by itself that it has to stop, and reports the end.
fn end_task() {
    let _ = steer::take(); // nothing said so far is wanted any more
    ink::fresh();
    voice::stop();
    worker::drop_helpers();
    no_timer(MORE_TIMER);
    pause(false);
    if ui(|u| u.keys) == Some(true) {
        set_edit(""); // it was for this task
        give_back();
    }
    ui(|u| {
        u.turn += 1;
        (u.ringing, u.later) = (None, None);
        u.helping.clear();
        u.heard.clear();
        if u.mode == Mode::Hearing {
            u.mode = Mode::Working; // until the end is reported
        }
    });
    win::decline();
    layout();
}

/// Esc was pressed anywhere.
fn on_escape() {
    match ui(|u| (u.mode, u.later.is_some())) {
        Some((Mode::Hearing, false)) => {
            withdraw();
            hush();
            skip_sentence(); // not even the rest of it counts
        }
        Some((Mode::Hearing | Mode::Working | Mode::Approval | Mode::Asking, _)) => end_task(),
        Some((Mode::Idle | Mode::Result { .. }, _)) => {
            ink::fresh();
            hush();
        }
        // The field gets the key as well and closes. But the worker must not take
        // this for the end of the next task.
        Some((Mode::Input, _)) if ui(|u| u.bar) == Some(win::foreground()) => {
            ui(|u| {
                u.turn += 1;
                u.send(Command::Begin { turn: u.turn, window: u.window.map(|h| h.0 as isize) });
            });
        }
        Some((Mode::Input, _)) => dismiss(),
        None => {}
    }
}

// ---- Requests ----

fn run_request(text: String, overheard: bool) {
    ui(|u| u.rests = false);
    let draws = ["draw", "paint"].iter().any(|w| text.to_lowercase().contains(w));
    ink::fresh();
    give_way();
    if steer::corrects(&text) && ui(|u| !u.helping.is_empty()) == Some(true) {
        worker::drop_helpers(); // that answer is not wanted any more
        ui(|u| u.helping.clear());
    }
    ui(|u| {
        let now = Instant::now();
        if u.mode != Mode::Hearing {
            u.step = None;
        }
        if draws {
            u.drew = Some(now);
        }
        // Whether it was meant for Autumn at all shows when it is done.
        if overheard { u.attention.overheard(now, speech::public()) } else { u.attention.wake(now) }
        u.send(Command::Run { turn: u.turn, request: text.clone() });
        u.title = proof::title(&text);
        (u.request, u.asks, u.overheard, u.paused) = (text, None, overheard, false);
        (u.since, u.news, u.filled, u.helped) = (now, now, 0, false);
        (u.changed, u.refused) = (None, None);
        u.said.clear();
        u.card.clear();
        u.earlier.clear();
        u.answer.clear();
        working(u);
    });
    give_back(); // before the agent starts
    timer(STATUS_TIMER, 250);
    layout();
}

fn working(u: &mut Ui) {
    u.mode = Mode::Working;
    u.text = u.request.clone();
}

/// The agent then goes back to its own window by itself.
fn answer(text: String) {
    no_timer(ASK_TIMER);
    voice::stop();
    pause(false); // whoever answers wants it to go on
    ui(|u| {
        u.attention.wake(Instant::now());
        (u.news, u.filled) = (Instant::now(), 0);
        u.said.clear();
        u.step = Some(Line::new(Kind::Request, &text));
        working(u);
        let _ = u.worker.answers.send(Some(text));
    });
    give_back();
    timer(STATUS_TIMER, 250);
    layout();
}

/// The rest of a sentence that broke off.
fn go_on(text: String) {
    no_timer(MORE_TIMER);
    ui(|u| {
        u.later = None;
        u.request = local::join(&u.request, &text);
        u.title = proof::title(&u.request);
    });
    answer(text);
    ui(|u| u.step = None); // the whole request is seen, and not only its end
    layout();
}

fn ask(question: String) {
    let told = ui(|u| {
        let now = Instant::now();
        (u.mode, u.asked, u.later) = (Mode::Asking, Some(now), None);
        u.text = question.clone();
        let told = proof::is_told(&question, &u.said);
        if told {
            (u.last, u.news) = (question.clone(), now);
        }
        told
    });
    set_edit("");
    if told != Some(true) {
        speak(&question);
    }
    start_listening(false); // tells whether somebody is in the middle of a sentence
    timer(ASK_TIMER, PATIENCE);
    layout();
    // Nobody has to type while Autumn can hear.
    if ui(|u| u.ears) != Some(Ears::On) {
        take_keyboard();
    }
}

/// Tell the user that a task goes on, if there is no other sign of it.
fn status() {
    let words = ui(|u| {
        let quiet = u.news.elapsed();
        if u.mode != Mode::Working || cancel::cancelled() {
            return Err(());
        }
        // A long answer is a sign as well.
        if u.paused || steer::waits_for_them() || voice::caption().is_some() {
            u.news = Instant::now();
            return Ok(None);
        }
        let nothing = u.waits() && u.said.is_empty();
        let words = match u.filled {
            _ if !u.helping.is_empty() || !u.heard.is_empty() => None,
            0 if nothing && quiet > FIRST_WORD => Some("One moment."),
            // Less and less often.
            n if quiet > NEXT_WORD * (n + 1) => Some("Still working on it."),
            _ => None,
        };
        u.filled += u32::from(words.is_some());
        Ok(words)
    });
    match words {
        Some(Ok(Some(t))) => speak_aside(t),
        Some(Ok(None)) => {}
        _ => no_timer(STATUS_TIMER),
    }
}

/// A few words are only a remark. More than that is there to be read.
fn to_read(show: &str) -> Kind {
    if show.contains('\n') || show.chars().count() > 60 { Kind::Card } else { Kind::Note }
}

/// What of a reply is to be heard. With the voice alone, that is a short note
/// as well. What was done can be seen anyway.
fn aloud(reply: &Reply) -> &str {
    let only_voice = ui(|u| !u.replies().writes()) == Some(true);
    let note = to_read(&reply.show) == Kind::Note && !reply.show.contains("://") && reply.show != "Done.";
    if only_voice && reply.say.trim().is_empty() && note { &reply.show } else { &reply.say }
}

/// What of a reply is new to the user, and what of that is to be heard. A change of
/// hers is told in her own words if the model has none, or only some in the old
/// language.
fn once(reply: Reply) -> (Reply, String) {
    let (new, heard) = ui(|u| {
        let (change, refused) = (u.changed.take(), u.refused.take());
        let more = !proof::is_one_wish(&u.request);
        let new = reply.clone().once(Told { said: &u.said, change: change.clone(), refused: refused.clone(), helped: u.helped && !more, more });
        if change.as_ref() == Some(&new.say) {
            u.worker.link.record(&format!("  = {}", new.say));
        }
        // Why it could not be done, she has said at once.
        let heard = refused.as_ref() == Some(&new.show);
        (new, heard)
    })
    .unwrap_or((reply, false));
    let words = if heard { &new.say } else { aloud(&new) }.to_string();
    (new, words)
}

/// The first of two wishes is done. What came of it can be read until the other
/// one is done as well, and together with that.
fn first_done(first: &Result<Reply, Failure>, next: String) {
    let first = &first.clone().map(once);
    speak(match first {
        Ok((_, words)) => words,
        Err(why) => &why.say,
    });
    ui(|u| {
        u.said.clear();
        let card = std::mem::take(&mut u.card);
        let text = match first {
            Ok((r, _)) => Reply { say: r.say.clone(), show: both(&card, &r.show) }.text(),
            Err(why) => why.show.clone(),
        };
        u.earlier = both(&u.earlier, &text);
        u.step = Some(Line::new(Kind::Card, &u.earlier));
        u.title = proof::title(&next);
        u.request = next;
        u.text = u.request.clone();
    });
    layout();
}

/// Two texts below each other, if there are two.
fn both(a: &str, b: &str) -> String {
    [a.trim(), b.trim()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n")
}

fn finish(reply: &Reply) {
    let (reply, words) = &once(reply.clone());
    speak(words);
    ui(|u| {
        let (before, card, earlier) = (std::mem::take(&mut u.said), std::mem::take(&mut u.card), std::mem::take(&mut u.earlier));
        let said = [before.as_str(), reply.say.as_str()].join(" ").trim().to_string();
        let show = both(&card, &reply.show);
        let kind = if show.is_empty() { Kind::Said } else { to_read(&show) };
        let text = both(&earlier, &Reply { say: said.clone(), show }.text());
        let kind = if earlier.is_empty() { kind } else { to_read(&text) };
        let said = if earlier.is_empty() { said } else { text.clone() };
        // A helper gives the answer, or has given it already.
        let (text, kind) = match text.is_empty() {
            true if u.answer.is_empty() => (u.text.clone(), Kind::Note),
            true => (u.answer.clone(), Kind::Said),
            false => (text, kind),
        };
        result(u, &text, kind, true);
        u.asks = text.trim_end().ends_with('?').then(|| Instant::now() + length(&said) + OPEN_QUESTION);
        // "Say that again" means the whole answer.
        match (said.is_empty(), text.is_empty()) {
            (false, _) => u.last = said,
            (true, false) => u.last = text,
            _ => {}
        }
    });
    at_the_end();
}

/// Somebody who is typing keeps the keyboard: that becomes the next request.
fn at_the_end() {
    if ui(|u| u.keys) != Some(true) {
        give_back();
    }
    layout();
    hide_later();
}

fn failed(why: &Failure) {
    speak(&why.say);
    ui(|u| {
        let text = both(&std::mem::take(&mut u.earlier), &why.show);
        u.last = text.clone();
        result(u, &text, Kind::Card, false);
        if why.settings {
            u.links = vec![("Open my settings".into(), Link::Settings)];
        }
        if let Some(page) = why.usage {
            u.links.insert(0, ("Manage usage".into(), Link::Page(page.into())));
        }
    });
    at_the_end();
}

/// The keyboard is for the user's own window again.
fn give_back() {
    win::keep_front(false);
    let Some((bar, window)) = ui(|u| {
        u.keys = false;
        (u.bar, u.window)
    }) else { return };
    if let (true, Some(h)) = (win::foreground() == bar, window) {
        let _ = unsafe { SetForegroundWindow(h) };
    }
}

/// Longer texts stay for longer.
fn hide_later() {
    let time = ui(|u| {
        let n = u.text.chars().count() as u32 + 100 * u.links.len().min(2) as u32;
        // What nobody says can only be read.
        let silent = u.kind == Kind::Card || !u.replies().speaks();
        matches!(u.mode, Mode::Result { .. }).then(|| if silent { (6000 + n * 70).min(60_000) } else { (2500 + n * 60).min(25_000) })
    });
    if let Some(Some(ms)) = time {
        timer(HIDE_TIMER, ms);
    }
}

fn hide() {
    // Somebody who points at it is still reading.
    let reads = face::is_below_mouse();
    let waits = ui(|u| matches!(u.mode, Mode::Result { .. }) && (!u.helping.is_empty() || u.ringing.is_some() || voice::speaking() || (reads && (u.kind != Kind::Said || !u.links.is_empty() || !u.replies().speaks()))));
    if waits == Some(true) {
        return timer(HIDE_TIMER, 1500);
    }
    no_timer(HIDE_TIMER);
    ui(|u| {
        if matches!(u.mode, Mode::Result { .. }) {
            u.mode = Mode::Idle;
        }
    });
    layout();
}

// ---- The keyboard ----

/// True while a request is being spoken or done, or waits for the user.
fn is_busy(u: &Ui) -> bool {
    matches!(u.mode, Mode::Hearing | Mode::Working | Mode::Approval | Mode::Asking)
}

/// A click on her, or on her icon. A double click is only one.
fn clicked() {
    thread_local!(static LAST: std::cell::Cell<Option<Instant>> = const { std::cell::Cell::new(None) });
    let twice = LAST.replace(Some(Instant::now())).is_some_and(|t| t.elapsed().as_millis() < u128::from(unsafe { GetDoubleClickTime() }));
    if !twice {
        open(false);
    }
}

/// The user wants to say something, or to type it. Once more, and they have
/// changed their mind.
fn open(keys: bool) {
    if ui(|u| u.settings.agreed) != Some(true) {
        return settings::show();
    }
    let fg = win::foreground();
    // Whoever types does not ask for the microphone.
    let typed = keys;
    // Without ears, there is only the keyboard.
    let keys = keys || ui(|u| u.listener.is_none() || u.ears == Ears::Lost) == Some(true);
    if ui(|u| u.mode == Mode::Input && (u.keys || !keys)) == Some(true) {
        return dismiss();
    }
    if ui(|u| u.mode == Mode::Working && u.keys) == Some(true) {
        set_edit("");
        give_back();
        typed_aside();
        return layout();
    }
    let was_deaf = !typed && hear_again();
    // Perhaps she has misheard something, or somebody else is speaking.
    let hears = ui(|u| u.mode == Mode::Hearing && u.later.is_none()) == Some(true);
    let Some(busy) = ui(|u| {
        u.attention.expect(Instant::now());
        u.ringing = None;
        if is_busy(u) && !hears {
            return Some(u.mode);
        }
        if !fg.is_invalid() && !win::ours(fg) {
            u.window = Some(fg);
        }
        make_ready(u);
        None
    }) else { return };
    match busy {
        None => {
            voice::stop();
            if hears {
                skip_sentence();
            } else if !was_deaf {
                start_listening(true);
            }
            if keys {
                select_edit(); // what was typed but not sent can be replaced
                take_keyboard();
            }
            layout();
        }
        Some(Mode::Asking) => take_keyboard(),
        // There is only one keyboard, so she rests while they add something.
        Some(Mode::Working) if keys => {
            ui(|u| {
                u.waited = u.paused;
                if !fg.is_invalid() && !win::ours(fg) {
                    u.window = Some(fg); // the one she is working in
                }
            });
            pause(true);
            select_edit();
            take_keyboard();
        }
        _ => layout(),
    }
}

/// The user is about to say something, or to type it.
fn make_ready(u: &mut Ui) {
    u.turn += 1;
    u.send(Command::Begin { turn: u.turn, window: u.window.map(|h| h.0 as isize) });
    u.mode = Mode::Input;
    u.word = Instant::now();
    u.text.clear();
    u.heard.clear();
    u.step = None;
}

/// They have added nothing to the task that is running, so it goes on, unless it
/// was waiting before.
fn typed_aside() {
    pause(ui(|u| std::mem::take(&mut u.waited)) == Some(true));
}

/// The pill shows what is in the field.
fn read_edit() {
    let Some(edit) = ui(|u| u.edit) else { return };
    let mut buf = vec![0u16; unsafe { GetWindowTextLengthW(edit) } as usize + 1];
    let n = unsafe { GetWindowTextW(edit, &mut buf) } as usize;
    let text = String::from_utf16_lossy(&buf[..n]);
    let (mut from, mut to) = (0u32, 0u32);
    unsafe { SendMessageW(edit, EM_GETSEL, Some(WPARAM(&raw mut from as usize)), Some(LPARAM(&raw mut to as isize))) };
    let caret = ((from as usize).min(n), (to as usize).min(n));
    let new = ui(|u| {
        let new = u.typed != text || u.caret != caret;
        (u.typed, u.caret) = (text, caret);
        new
    });
    if new == Some(true) {
        layout();
    }
}

fn set_edit(text: &str) {
    if let Some(edit) = ui(|u| u.edit) {
        unsafe {
            let _ = SetWindowTextW(edit, &HSTRING::from(text));
            let end = GetWindowTextLengthW(edit) as usize;
            SendMessageW(edit, EM_SETSEL, Some(WPARAM(end)), Some(LPARAM(end as isize)));
        }
    }
    read_edit();
}

fn select_edit() {
    if let Some(edit) = ui(|u| u.edit) {
        unsafe { SendMessageW(edit, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1))) };
    }
    read_edit();
}

/// From now on, what is typed is for Autumn.
fn take_keyboard() {
    ui(|u| u.keys = true);
    layout(); // a window has to be there to be typed into
    if let Some((bar, edit)) = ui(|u| (u.bar, u.edit)) {
        unsafe {
            if !SetForegroundWindow(bar).as_bool() {
                // See win::activate: an unassigned key earns the right to focus.
                let _ = input::tap(VIRTUAL_KEY(0xE8));
                let _ = SetForegroundWindow(bar);
            }
            let _ = SetFocus(Some(edit));
        }
        win::keep_front(true);
    }
}

/// Enter was pressed.
fn submit() {
    let Some((text, mode)) = ui(|u| (u.typed.trim().to_string(), u.mode)) else { return };
    // There is a question first. The text stays until it can be used.
    if matches!(mode, Mode::Approval | Mode::Hearing) {
        return;
    }
    if text.is_empty() {
        // They have nothing to add after all.
        if mode == Mode::Working {
            give_back();
            typed_aside();
            layout();
        }
        return;
    }
    set_edit("");
    // A key is nothing for a conversation, which goes to a company.
    if keys::scrub(&text, "") != text {
        const WHY: &str = "This looks like a key. Please put it into my settings. I have not sent it to anybody.";
        match mode {
            Mode::Working => {
                give_back();
                typed_aside();
                remark(WHY);
            }
            Mode::Asking => remark(WHY),
            _ => {
                close();
                failed(&Failure::for_settings(WHY));
            }
        }
        return;
    }
    start_listening(true); // the same words may have been spoken
    let text = tongue::hear(&text);
    match mode {
        Mode::Input if leaves(&text) => {}
        Mode::Input => match own(&text) {
            Some(own) => answer_myself(&text, own),
            None if chat::greeted(&text) => answer_myself(&text, Own::Say("Hello. What can I do for you?".into())),
            None => run_request(text, false),
        },
        Mode::Asking => answer(text),
        // As if it had been said. She waits until it is clear what it means.
        Mode::Working => {
            give_back();
            ui(|u| {
                u.paused = std::mem::take(&mut u.waited);
                u.attention.expect(Instant::now());
            });
            on_sentence(text);
            let_go();
        }
        _ => {}
    }
}

/// Close the pill without a request. The ring stays, and goes on listening.
fn close() {
    ui(|u| u.asks = None);
    withdraw();
    give_back();
    layout();
}

/// Esc while the user types, or "never mind". (Esc elsewhere is `on_escape`.)
fn dismiss() {
    match ui(|u| u.mode) {
        Some(Mode::Asking) => {
            cancel::request();
            end_task();
        }
        Some(Mode::Input | Mode::Hearing) => {
            set_edit("");
            close();
        }
        _ => {}
    }
}

/// Another window got the keyboard. That ends typing, but nothing else.
fn lost_keyboard() {
    drain(); // an app that is being opened may be the reason
    if ui(|u| is_busy(u) && u.keys) == Some(true) {
        typed_aside();
    }
    let over = ui(|u| {
        if !std::mem::take(&mut u.keys) || u.mode != Mode::Input {
            return false;
        }
        // Speaking needs no keyboard.
        if !u.heard.is_empty() {
            (u.mode, u.text) = (Mode::Hearing, std::mem::take(&mut u.heard));
        }
        u.mode == Mode::Input
    });
    if over == Some(true) {
        withdraw();
    }
    layout();
}

// ---- What the worker reports ----

fn drain() {
    while let Some(Some((then, update))) = ui(|u| u.worker.updates.try_recv().ok()) {
        let Some(update) = update.since(then, tongue::current()) else { continue };
        match update {
            Update::Event(e) => on_event(e),
            Update::Question { text, more } => {
                if let Some(said) = steer::urgent().then(steer::take).flatten() {
                    answer(said); // given before the question arrived
                } else if more && ui(|u| u.ears) == Some(Ears::On) {
                    // The user is probably still thinking.
                    ui(|u| {
                        (u.mode, u.later) = (Mode::Hearing, Some(text));
                        u.text = format!("{}\u{2026}", u.request.trim_end_matches('.'));
                    });
                    timer(MORE_TIMER, MORE);
                    layout();
                } else {
                    ask(text);
                }
            }
            Update::First { result, next } => first_done(&result, next),
            Update::Finished { turn, result, stopped } => on_finished(turn, result, stopped),
            Update::Helping { id, web } => {
                let more = ui(|u| {
                    let more = !u.helping.is_empty();
                    u.helping.push(id);
                    u.helped = true;
                    if !more {
                        u.answer.clear();
                    }
                    u.text = if web { "Looking it up\u{2026}" } else { "Reading it\u{2026}" }.into();
                    // The model has just said something like that itself.
                    u.said.is_empty().then_some(more)
                });
                if let Some(Some(more)) = more {
                    speak(match (more, web) {
                        (true, _) => "I'll check that too.",
                        (_, true) => "Let me check.",
                        _ => "Reading it.",
                    });
                }
                layout();
            }
            Update::Helper { id, text } if ui(|u| u.helping.contains(&id)) == Some(true) => {
                ui(|u| {
                    u.answer = format!("{} {text}", u.answer).trim().to_string();
                    let answer = u.answer.clone();
                    if is_busy(u) || u.mode == Mode::Input { aside(u, &text) } else { result(u, &answer, Kind::Said, true) }
                });
                speak(&text);
                ui(|u| u.last = u.answer.clone());
                layout();
                hide_later();
            }
            Update::Helper { .. } => {}
            Update::Helped { id, result } => {
                if ui(|u| u.helping.extract_if(.., |h| *h == id).count() > 0) == Some(true) {
                    match result {
                        Ok(found) => {
                            ui(|u| {
                                // Another task may have begun.
                                if matches!(u.mode, Mode::Result { .. }) && !u.answer.is_empty() {
                                    u.links = links(&found);
                                }
                            });
                        }
                        Err(why) => remark(&why.say),
                    }
                    layout();
                    hide_later();
                }
            }
            Update::Heard(session, h) => on_heard(session, h),
            Update::History(line) => history::append(&line),
            Update::Load => settings::progress(),
            Update::Broke => {
                settings::progress();
                if !settings::is_open() {
                    remark("A download broke off. You can go on with it in my settings, under Voice.");
                }
            }
            Update::Loaded(p, then) => loaded(p, then),
        }
    }
}

fn on_event(e: Event) {
    let spoken = match &e {
        Event::Say(s) => Some(s.clone()),
        Event::Approval(_) => Some("May I do that? Please click Allow, or say no.".into()),
        _ => None,
    };
    let timers_changed = matches!(e, Event::Timer(_));
    if let Event::Wish(w) = e {
        let manner = w.is_manner();
        match wishes::grant(w) {
            // The model may say it itself, in the new language. If it does not, she does.
            Ok(said) => ui(|u| u.changed = Some(said).filter(|_| manner).or(u.changed.take())),
            Err(why) => {
                remark(&why);
                ui(|u| u.refused = Some(why))
            }
        };
        return layout();
    }
    ui(|u| {
        u.news = Instant::now();
        // So it was meant for Autumn.
        u.attention.proved(Instant::now());
        u.ringing.take_if(|r| r.began < u.since);
        if u.mode == Mode::Approval {
            working(u);
        }
        // She has begun already, and hears the rest of the sentence without the keyboard.
        if u.mode == Mode::Input && matches!(e, Event::Opening(_) | Event::Step { .. }) {
            (u.mode, u.text, u.keys) = (Mode::Hearing, std::mem::take(&mut u.heard), false);
        }
        // What tells the user nothing leaves the words before it.
        let step = |u: &mut Ui, what: &str| u.step = panel::doing(what).map(|t| Line::new(Kind::Step, t)).or(u.step.take());
        match e {
            Event::Opening(what) => step(u, &format!("open {what}")),
            Event::Say(s) => {
                u.changed = None; // this is the model's own word for it
                u.said = format!("{} {s}", u.said).trim().to_string();
                let said = u.said.clone();
                aside(u, &said);
            }
            Event::Show(s) if to_read(&s) == Kind::Card => {
                u.card = format!("{}\n{s}", u.card).trim().to_string();
                u.step = Some(Line::new(Kind::Card, &u.card));
            }
            Event::Show(s) => step(u, s.trim_end_matches('\u{2026}')),
            Event::Step { what, .. } => {
                u.said.clear();
                step(u, &what);
            }
            Event::Remember(f) => step(u, &format!("noted: {f}")),
            Event::Forget(f) => step(u, &format!("forgotten: {f}")),
            Event::Timer(t) => step(u, &t),
            Event::Title(t) => u.title = t,
            Event::Problem(p) if p.contains("did NOT approve") => step(u, "Okay, I won't do that"),
            Event::Problem(_) => step(u, "That didn't work, so I'm trying something else"),
            Event::Helper { .. } | Event::Wish(_) => {} // the worker starts it, and that one is done already
            Event::Approval(w) => (u.mode, u.text) = (Mode::Approval, w),
        }
    });
    // Nobody may be there to answer.
    if ui(|u| u.mode) == Some(Mode::Approval) {
        timer(ASK_TIMER, 5 * 60_000);
    }
    if let Some(text) = spoken {
        speak(&text);
    }
    if timers_changed {
        set_due();
    }
    layout();
}

/// The names of the pages that an answer is from, and what was searched for if
/// the company wants that to be seen.
fn links(found: &Found) -> Vec<(String, Link)> {
    let mut all: Vec<(String, Link)> = Vec::new();
    for s in &found.sources {
        // The name that the page gives itself may promise something else.
        if let Some(site) = apps::site(&s.url).filter(|site| all.len() < 3 && all.iter().all(|(name, _)| name != site)) {
            all.push((site, Link::Page(s.url.clone())));
        }
    }
    for q in found.queries.iter().take(2) {
        all.push((format!("\u{201C}{q}\u{201D}"), Link::Page(apps::search_page(q))));
    }
    all
}

/// Somebody has clicked on a button in the pill.
fn pressed(n: usize) {
    if ui(|u| u.mode) == Some(Mode::Approval) {
        return answered(n == 0);
    }
    match ui(|u| u.links.get(n).map(|l| l.1.clone())) {
        Some(Some(Link::Page(url))) => {
            if let Err(e) = apps::open_page(&url) {
                remark(&format!("I could not open it: {e:#}."));
            }
        }
        Some(Some(Link::Settings)) => settings::show(),
        Some(Some(Link::Quit)) => return quit(),
        _ => return,
    }
    hush();
}

/// One of the quiet controls beside her sign.
fn use_tool(t: Tool) {
    match t {
        // The button does what it shows.
        Tool::Mic => match ui(|u| (u.ears != Ears::Off && u.ears != Ears::Lost, u.settings.listen && !u.deaf)).unwrap_or_default() {
            (true, false) => stop_listening(),
            (false, true) => start_listening(true),
            _ => choose(Choice::Listen),
        },
        Tool::Settings => settings::show(),
        Tool::Voice | Tool::Letters => {
            let Some(r) = ui(|u| u.settings.replies()) else { return };
            let on = Strip { mic: true, voice: r.speaks(), letters: r.writes() }.press(t);
            answer_with(Replies::of(on.voice, on.letters));
        }
    }
    layout();
}

/// The user has allowed what she wants to do, or has not.
fn answered(yes: bool) {
    let waits = ui(|u| {
        let waits = u.mode == Mode::Approval;
        if waits {
            u.news = Instant::now();
            working(u);
        }
        waits
    });
    if waits == Some(true) {
        let_go();
        no_timer(ASK_TIMER);
        voice::stop();
        worker::click(yes);
        timer(STATUS_TIMER, 250);
        layout();
    }
}

fn on_finished(turn: u64, result: Result<Reply, Failure>, stopped: bool) {
    pause(false);
    no_timer(STATUS_TIMER);
    no_timer(ASK_TIMER);
    let empty = |r: &Reply| r.is_empty() && ui(|u| u.said.is_empty() && u.earlier.is_empty() && !u.helped) == Some(true);
    // Said after the worker last looked, or after "stop".
    let after_stop = ui(|u| turn < u.turn) == Some(true);
    // An error comes whatever was said, so it does not show that the words were
    // meant for her.
    let guess = result.is_err() && ui(|u| u.overheard) == Some(true);
    if !stopped && !guess && !matches!(&result, Ok(r) if empty(r)) {
        ui(|u| {
            u.attention.proved(Instant::now());
            u.ringing.take_if(|r| r.began < u.since);
        });
    }
    match result {
        _ if stopped => {
            ui(|u| {
                u.turn = u.turn.max(turn + 1); // nothing more can come of this one
                let text = both(&std::mem::take(&mut u.earlier), "Stopped.");
                self::result(u, &text, to_read(&text), true);
            });
            at_the_end();
        }
        Err(why) => {
            failed(&why);
            if guess {
                ui(|u| u.attention.stranger()); // after her words, which expect an answer
            }
        }
        Ok(r) if empty(&r) && ui(|u| u.overheard) == Some(true) => {
            // It was not meant for Autumn, so leave the user in peace, unless
            // they are saying something else already.
            let next = ui(|u| {
                // A look-up from before still goes on, or has just ended.
                let shown = if u.answer.is_empty() { "Looking it up\u{2026}".to_string() } else { u.answer.clone() };
                if u.helping.is_empty() && u.answer.is_empty() { u.mode = Mode::Idle } else { self::result(u, &shown, Kind::Note, true) }
                u.attention.stranger();
                std::mem::take(&mut u.heard)
            });
            match next.filter(|t| !t.is_empty()) {
                Some(t) => on_words(t, false),
                None => {
                    layout();
                    hide_later();
                }
            }
        }
        Ok(r) if empty(&r) => finish(&Reply { show: "There was nothing to do.".into(), ..r }),
        Ok(r) => finish(&r),
    }
    steer::took_go_on(); // said in the last moment, it is no wish of its own
    if let Some(more) = steer::take().filter(|_| after_stop || !cancel::cancelled()) {
        run_request(more, true);
    } else if ui(|u| u.keys && !is_busy(u) && u.mode != Mode::Input) == Some(true) {
        // It is over, so what they are typing is something new.
        ui(make_ready);
        layout();
    }
}

// ---- Once a second ----

fn set_due() {
    let next = timers::next().map(|d| SystemTime::now() + d);
    ui(|u| u.due = next);
}

/// Say which timers have run out.
fn ring_timers() {
    let over = timers::due();
    set_due();
    if over.is_empty() {
        return;
    }
    let text = over.iter().map(timers::ring).collect::<Vec<_>>().join(" ");
    ui(|u| {
        u.worker.link.record(&format!("  * {text}"));
        u.send(Command::Told(format!("a timer ran out, and you said {}", uia::quoted(&text))));
        // The user may not have heard of the one before.
        let text = u.ringing.take().map_or(text.clone(), |r| format!("{} {text}", r.text));
        let now = Instant::now();
        u.ringing = Some(Ringing { text, at: timers::clock(), began: now, times: 0, last: now, used: input::last_use(), own: now });
    });
    ring();
}

fn ring() {
    let Some(Some(text)) = ui(|u| {
        let r = u.ringing.as_mut()?;
        (r.times, r.last) = (r.times + 1, Instant::now());
        Some(r.text.clone())
    }) else { return };
    let _ = unsafe { windows::Win32::System::Diagnostics::Debug::MessageBeep(MB_ICONINFORMATION) };
    remark(&text);
}

/// Ring again, unless the user has come back in the meantime.
fn go_on_ringing(busy: bool) {
    let used = input::last_use();
    let (back, again) = ui(|u| {
        let works = matches!(u.mode, Mode::Working | Mode::Approval);
        let Some(r) = &mut u.ringing else { return (false, false) };
        if works {
            r.own = Instant::now();
        }
        // She puts the user's pointer back a moment after her last click.
        if r.own.elapsed() < Duration::from_millis(3500) {
            r.used = used;
        }
        let back = r.used != used;
        let again = !back && r.times < RINGS && r.last.elapsed() > if busy { HOLD_BACK } else { RING_AGAIN };
        if back {
            u.ringing = None;
        }
        (back, again)
    })
    .unwrap_or_default();
    if back {
        hide_later();
    }
    if again {
        ring();
    }
}

/// Whether something fills the whole screen that must not be covered, and
/// whether that is a game.
fn is_full_screen() -> (bool, bool) {
    let state = unsafe { SHQueryUserNotificationState() }.unwrap_or(QUNS_ACCEPTS_NOTIFICATIONS);
    (matches!(state, QUNS_BUSY | QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE), state == QUNS_RUNNING_D3D_FULL_SCREEN)
}

fn look_around() {
    if ui(|u| u.away.is_some_and(|t| t != input::last_use())) == Some(true) {
        ui(|u| {
            (u.away, u.missed_them) = (None, true);
            u.send(Command::WarmUp);
        });
        begin();
    }
    if let Some(Some(why)) = ui(|u| u.owed.take_if(|_| u.ears == Ears::Lost && !mic::in_call())) {
        tell_deaf(&why);
    }
    let fg = win::foreground();
    let front = win::describe(fg);
    let own = fg.is_invalid() || win::ours(fg) || front.title.is_empty();
    let (full_screen, game) = is_full_screen();
    let speaking = voice::speaking();
    let (ring, again, stuck, busy, over) = ui(|u| {
        if !own && !u.keys && u.mode != Mode::Asking {
            u.window = Some(fg);
        }
        u.full_screen = full_screen;
        // Her own model is started again as soon as somebody needs it. One that
        // was started beside a game has only got what was left of the graphics card.
        if game != u.game && matches!(u.mode, Mode::Idle) && u.helping.is_empty() {
            std::thread::spawn(runner::stop);
        }
        u.game = game;
        // The speech model or the microphone may be all right by now.
        let again = u.ears == Ears::Lost && u.tried.elapsed() > RETRY;
        let silent = u.mode == Mode::Hearing && u.later.is_none() || u.mode == Mode::Input && !u.keys;
        let stuck = silent && u.word.elapsed() > STUCK;
        // The microphone was only on for one request.
        let over = u.once && u.mode == Mode::Idle && !u.asks() && !speaking;
        // It need not wait for the end of a task, only for the user's words.
        let writes = u.mode == Mode::Input && (u.types() || u.word.elapsed() < STUCK);
        let busy = matches!(u.mode, Mode::Hearing | Mode::Asking) || writes || !u.heard.is_empty() || speaking;
        let late = u.due.and_then(|d| SystemTime::now().duration_since(d).ok());
        // If she only writes, there must be a place to write it.
        let mute = !u.replies().speaks() && (matches!(u.mode, Mode::Hearing | Mode::Asking) || u.mode == Mode::Input && u.types());
        let ring = u.greeted && !mute && late.is_some_and(|late| !busy || late > HOLD_BACK);
        (ring, again, stuck, busy, over)
    })
    .unwrap_or_default();
    if stuck {
        withdraw();
        layout();
    }
    if over {
        stop_listening();
    }
    if again {
        start_listening(false);
    }
    if ring {
        if ui(|u| u.mode == Mode::Input && !u.replies().speaks()) == Some(true) {
            dismiss(); // nothing is in the field
        }
        ring_timers();
    }
    go_on_ringing(busy);
    icon::keep_up();
    if let Some(news) = runner::news() {
        remark_aside(&news);
    }
    // She follows the user from screen to screen, and a model that is being
    // started can be seen as well.
    if ui(|u| u.mode == Mode::Idle || u.mode == Mode::Working && u.waits()) == Some(true) {
        layout();
    }
}

// ---- Messages from Windows ----

unsafe extern "system" fn bar_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_HOTKEY => open(true),
        WM_SHOW_BAR => settings::show(), // it was started once more
        WM_WAKE => drain(),
        WM_ESC => on_escape(),
        WM_FACE => match Touch::read(wp, lp) {
            Touch::Click => clicked(),
            Touch::Menu => menu(hwnd, Some(face::area())),
            Touch::Dropped(x, y) => panel::dropped((x, y)),
            Touch::Button(n) => pressed(n),
            Touch::Stop => stop_task(),
            Touch::Enter => submit(),
            Touch::Strip(t) => use_tool(t),
        },
        WM_TIMER => match wp.0 {
            HIDE_TIMER => hide(),
            LOOK_TIMER => look_around(),
            STATUS_TIMER => status(),
            MORE_TIMER => {
                no_timer(MORE_TIMER);
                if let Some(Some(q)) = ui(|u| u.later.take()) {
                    ask(q);
                }
            }
            ASK_TIMER if ui(|u| u.mode) == Some(Mode::Approval) => answered(false),
            ASK_TIMER => {
                let over = ui(|u| {
                    // Somebody who is typing gets the same time once more.
                    let over = u.mode == Mode::Asking && !u.types();
                    if over {
                        working(u);
                        let _ = u.worker.answers.send(None);
                    }
                    over
                });
                if over == Some(true) {
                    no_timer(ASK_TIMER);
                    give_back();
                    layout();
                }
            }
            _ => {}
        },
        WM_ACTIVATE if wp.0 & 0xFFFF == 0 => lost_keyboard(),
        WM_SETFOCUS => {
            if let Some(Some(edit)) = ui(|u| u.keys.then_some(u.edit)) {
                let _ = unsafe { SetFocus(Some(edit)) };
            }
        }
        // Some help with typing changes the field without any key.
        WM_COMMAND if ui(|u| u.keys) == Some(true) => read_edit(),
        // Alt+F4 closes the pill. Only "Quit" ends Autumn.
        WM_CLOSE => dismiss(),
        WM_CTLCOLOREDIT => return panel::edit_colors(wp),
        WM_DISPLAYCHANGE | WM_SETTINGCHANGE => {
            dress();
            layout();
            return unsafe { DefWindowProcW(hwnd, msg, wp, lp) };
        }
        WM_WTSSESSION_CHANGE => match wp.0 as u32 {
            WTS_SESSION_LOCK => {
                ui(|u| u.locked = true);
                stop_listening();
            }
            WTS_SESSION_UNLOCK => start_listening(true),
            _ => {}
        },
        // The user signs out, or the PC goes off. That is no crash.
        WM_ENDSESSION if wp.0 != 0 => {
            tray::show(NIM_DELETE);
            guard::leave();
        }
        WM_TRAY => match lp.0 as u32 {
            WM_LBUTTONUP => clicked(),
            WM_RBUTTONUP => menu(hwnd, None),
            _ => {}
        },
        WM_DESTROY => {
            tray::show(NIM_DELETE);
            unsafe { PostQuitMessage(0) };
        }
        _ if ui(|u| u.taskbar_created) == Some(msg) => tray::show(NIM_ADD), // Explorer restarted
        _ => return unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
    LRESULT(0)
}

/// Change the settings, for good.
fn save(change: impl FnOnce(&mut Settings)) {
    let saved = ui(|u| {
        change(&mut u.settings);
        u.settings.save()
    });
    if let Some(Err(e)) = saved {
        alert(&format!("The setting could not be saved: {e:#}"));
    }
    dress();
    settings::refresh();
}

/// Everything in the light or dark look that the user has chosen, and her hand
/// as quick as they like it.
fn dress() {
    let Some((look, pace, replies)) = ui(|u| (u.settings.look(), u.settings.pace(), u.settings.replies())) else { return };
    let tone = look.tone();
    face::set_tone(tone);
    hand::set_tone(tone);
    ink::set_tone(tone);
    hand::set_pace(pace);
    face::captions(replies.writes());
}

fn quit() {
    choose(Choice::Quit);
}

/// From now on, she speaks, writes, or does both. Returns what to say about it.
fn answer_with(replies: Replies) -> &'static str {
    let before = ui(|u| u.settings.replies()).unwrap_or(replies);
    if !replies.speaks() {
        voice::stop();
    }
    ui(|u| {
        if replies.speaks() {
            u.spoke = replies;
        }
    });
    if before != replies {
        save(|s| s.set_replies(replies));
        layout();
    }
    match replies {
        Replies::Voice => "Okay, from now on I only speak.",
        Replies::Text => "Okay, from now on I only write.",
        Replies::Both if before == Replies::Both => "I'm speaking already.",
        Replies::Both => "Okay, I speak and write.",
    }
}

/// Have this voice from now on. Returns the first words with it.
fn take_voice(p: Person) -> String {
    save(|s| s.person = p.id().into());
    person::choose(p);
    turn_over();
    format!("Okay, {} here.", p.name())
}

fn take_mood(t: Mood) -> String {
    save(|s| s.tone = t.id().into());
    person::choose_mood(t);
    turn_over();
    person::changed_to(t).into()
}

/// Hear and speak this language from now on, if there is what that needs.
fn take_tongue(t: Tongue) -> Result<String, String> {
    if !speech::installed(t) {
        settings::show_tab(Tab::Voice);
        return Err(format!("For {}, I need to download {} first. You can start that here.", t.name(), Pack::of(t).size()));
    }
    loads::forget();
    if tongue::current() != t {
        save(|s| s.tongue = t.id().into());
        tongue::choose(t);
        turn_over();
        hear_with(t);
    } else {
        voice::stop(); // she would only say the same twice
    }
    Ok(format!("Okay. I speak {} now.", t.name()))
}

/// The listener needs another model for this, or can begin only now.
fn hear_with(t: Tongue) {
    let new = ui(|u| {
        if !speech::installed(t) {
            u.listener = None;
            u.ears = Ears::Off;
            return false;
        }
        match &u.listener {
            Some(l) => {
                // After a failure she waits for the order to begin again.
                let lost = u.ears == Ears::Lost;
                l.another_tongue();
                if u.ears != Ears::Off {
                    u.ears = Ears::Starting;
                }
                lost
            }
            None => {
                u.listener = Some(listener(u.worker.link.clone(), None, &u.settings.microphone));
                true
            }
        }
    });
    if new == Some(true) {
        // Not "fresh": the PC may be locked meanwhile.
        start_listening(false);
    }
    layout();
}

/// A download is complete.
fn loaded(p: Pack, then: Option<Tongue>) {
    voice::changed();
    if let Some(t) = then.filter(|t| speech::installed(*t) && *t != tongue::current()) {
        if let Ok(said) = take_tongue(t) {
            remark(&said);
        }
    } else if p == Pack::of(tongue::current()) {
        hear_with(tongue::current());
    }
    settings::refresh();
}

/// Listen with this one, or with the best one if there is no ID.
fn use_microphone(id: &str) {
    save(|s| s.microphone = id.to_string());
    ui(|u| {
        if let Some(l) = &u.listener {
            l.choose(id);
        }
    });
}

/// `of` is what it belongs to, if that must not be covered.
fn menu(bar: HWND, of: Option<RECT>) {
    look_around(); // the keyboard goes back to where it is now
    if let Some(choice) = tray::menu(bar, of) {
        choose(choice);
    }
    // The menu has taken the keyboard.
    if ui(|u| u.keys) != Some(true) {
        give_back();
    }
    layout();
}

fn choose(choice: Choice) {
    match choice {
        Choice::Settings => settings::show(),
        Choice::History => history::show(),
        Choice::Open => open(true),
        Choice::Stop => stop_task(),
        Choice::Fresh => {
            ui(|u| u.send(Command::Forget));
        }
        Choice::Listen => {
            let deaf = ui(|u| std::mem::take(&mut u.deaf)) == Some(true);
            save(|s| s.listen = deaf || !s.listen);
            if ui(|u| u.settings.listen) == Some(true) { start_listening(true) } else { stop_listening() }
        }
        Choice::Replies(r) => {
            answer_with(r);
        }
        Choice::Quit => {
            cancel::request();
            if let Some(bar) = ui(|u| u.bar) {
                let _ = unsafe { DestroyWindow(bar) };
            }
        }
    }
}
