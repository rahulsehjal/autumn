//! Gets the models that hear and speak, while everything else goes on.
use crate::worker::{Link, Update};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use wingman::packs::{Load, Pack};
use wingman::store;
use wingman::tongue::Tongue;

struct Run {
    share: f32,
    stop: Arc<AtomicBool>,
}

/// She speaks this language as soon as it is there: the last one that the user
/// has chosen, also if the download needs a second try.
static WISH: Mutex<Option<Tongue>> = Mutex::new(None);

static RUNS: Mutex<BTreeMap<Pack, Run>> = Mutex::new(BTreeMap::new());
static FAILED: Mutex<BTreeMap<Pack, String>> = Mutex::new(BTreeMap::new());

fn runs() -> MutexGuard<'static, BTreeMap<Pack, Run>> {
    RUNS.lock().unwrap_or_else(|e| e.into_inner())
}

fn failed() -> MutexGuard<'static, BTreeMap<Pack, String>> {
    FAILED.lock().unwrap_or_else(|e| e.into_inner())
}

fn wish() -> MutexGuard<'static, Option<Tongue>> {
    WISH.lock().unwrap_or_else(|e| e.into_inner())
}

/// The user has chosen another language, which is here already.
pub fn forget() {
    *wish() = None;
}

pub fn states() -> BTreeMap<Pack, Load> {
    Pack::ALL.map(|p| (p, state(p))).into()
}

fn state(p: Pack) -> Load {
    if let Some(r) = runs().get(&p) {
        return Load::Runs(r.share);
    }
    if p.is_there() {
        return Load::There;
    }
    failed().get(&p).map_or(Load::Missing, |why| Load::Failed(why.clone()))
}

/// Begin with it, or go on after a break. `then`: what to speak after that.
pub fn get(p: Pack, then: Option<Tongue>, link: Link) {
    if then.is_some() {
        *wish() = then;
    }
    let stop = Arc::new(AtomicBool::new(false));
    {
        let mut runs = runs();
        if runs.get(&p).is_some_and(|r| !r.stop.load(Relaxed)) {
            return;
        }
        if runs.contains_key(&p) {
            // The one that was stopped is still putting its file away.
            drop(runs);
            std::thread::spawn(move || {
                for _ in 0..100 {
                    std::thread::sleep(Duration::from_millis(100));
                    if !self::runs().contains_key(&p) {
                        return get(p, None, link);
                    }
                }
            });
            return;
        }
        runs.insert(p, Run { share: 0.0, stop: stop.clone() });
    }
    failed().remove(&p);
    std::thread::spawn(move || {
        let mut told: Option<Instant> = None;
        let result = p.get(&stop, &mut |share| {
            if let Some(r) = runs().get_mut(&p) {
                r.share = share;
            }
            if told.is_none_or(|t| t.elapsed() > Duration::from_millis(400)) {
                told = Some(Instant::now());
                link.send(Update::Load);
            }
        });
        runs().remove(&p);
        match result {
            Ok(()) => {
                let mut wish = wish();
                let then = wish.take_if(|t| Pack::of(*t) == p);
                drop(wish);
                link.send(Update::Loaded(p, then));
            }
            Err(e) => {
                if !stop.load(Relaxed) {
                    store::note_error(&format!("a download failed: {e:#}"));
                    failed().insert(p, format!("{e:#}"));
                    link.send(Update::Broke);
                } else {
                    link.send(Update::Load);
                }
            }
        }
    });
}

/// What is there already stays, so that it can go on later.
pub fn stop(p: Pack) {
    if let Some(r) = runs().get(&p) {
        r.stop.store(true, Relaxed);
    }
    wish().take_if(|t| Pack::of(*t) == p);
    failed().remove(&p);
}
