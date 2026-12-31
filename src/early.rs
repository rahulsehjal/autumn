//! What was done while the user was still speaking, and what is left of a step
//! once more words have changed it. Nothing is done twice, and nothing is left out.
use crate::apps::{self, App};
use crate::local::{self, At, Instant, Page, Ripe, What};
use crate::sites;
use crate::tongue::{self, Tongue};
use std::sync::atomic::{AtomicBool, Ordering};

/// Whether she may think, and act, while the user still speaks.
static ON: AtomicBool = AtomicBool::new(true);

pub fn allow(yes: bool) {
    ON.store(yes, Ordering::Relaxed);
}

/// True if every word of a request is understood and nothing in it is open, so
/// nobody has to wait long for more.
pub fn is_complete(request: &str) -> bool {
    let known = in_english(tongue::current(), request, true);
    ON.load(Ordering::Relaxed) && local::is_whole(known.as_deref().unwrap_or(request), &apps::known())
}

/// In these languages, "not" may come after the verb: "क्रोम खोलो मत".
fn not_comes_last(t: Tongue) -> bool {
    matches!(t, Tongue::Hindi | Tongue::Punjabi)
}

/// True if this is a single order that became an English one, and the next word may
/// still take it back.
pub fn may_be_taken_back(text: &str) -> bool {
    let said = tongue::as_said(text);
    not_comes_last(tongue::current()) && said != text && !said.is_ascii()
}

/// "क्रोम खोलो और ...": the orders at the beginning of a sentence in
/// another language, in English, if she knows them. The rest stays as it was said.
/// None if the first of them is not known. The last one counts only if the words have
/// `ended`, or if nothing can take it back.
pub fn in_english(t: Tongue, text: &str, ended: bool) -> Option<String> {
    let joints: &[&str] = match t {
        Tongue::English => return None,
        Tongue::Hindi => &["और", "फिर"],
        Tongue::Punjabi => &["ਅਤੇ", "ਤੇ", "ਫਿਰ", "ਫੇਰ"],
        Tongue::Spanish => &["y", "e", "luego", "despu\u{e9}s"],
        Tongue::French => &["et", "puis", "ensuite"],
    };
    let words: Vec<&str> = text.split_whitespace().collect();
    let is_joint = |i: usize| joints.contains(&words[i].to_lowercase().trim_matches(','));
    // "और यूट्यूब खोलो" goes on after a pause.
    let (mut out, mut from) = (Vec::new(), (0..words.len()).find(|&i| !is_joint(i)).unwrap_or(0));
    let open = !ended && not_comes_last(t);
    while from < words.len() {
        // The shortest part that is an order: what is searched can have an "and" in it.
        let ends = (from + 1..=words.len()).filter(|&i| i == words.len() || is_joint(i) || words[i - 1].ends_with([',', '\u{964}']));
        let order = ends.filter_map(|i| {
            let part = words[from..i].join(" ");
            let part = part.trim_end_matches([',', '\u{964}']);
            Some((tongue::heard(t, part), i)).filter(|(e, _)| e != part)
        }).next();
        let Some((english, end)) = order.filter(|(_, i)| !open || *i < words.len()) else { break };
        out.push(english);
        from = (end..words.len()).find(|&i| !is_joint(i)).unwrap_or(words.len());
    }
    if out.is_empty() {
        return None;
    }
    out.extend((from < words.len()).then(|| words[from..].join(" ")));
    // A new sentence, because nobody knows what the rest begins with.
    Some(out.join(". "))
}

/// A step that was done before the request was over.
#[derive(Debug)]
struct Done {
    step: Instant,
    /// A program has started for it, and was not only brought to the front.
    new: bool,
    /// Something before it was put right since then, and is in front of it now.
    behind: bool,
}

/// These steps, each at its place in the plan. The plan only grows while the user
/// speaks, but the last of its steps can still change.
#[derive(Debug, Default)]
pub struct Early(Vec<Done>);

impl Early {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }

    pub fn did(&mut self, i: usize, step: Instant, new: bool) {
        let done = Done { step, new, behind: false };
        match self.0.get_mut(i) {
            Some(d) => *d = done,
            None => self.0.push(done),
        }
        self.0.iter_mut().skip(i + 1).for_each(|d| d.behind = true);
    }

    /// What was done at this place.
    pub fn at(&self, i: usize) -> Option<&Instant> {
        self.0.get(i).map(|d| &d.step)
    }

    /// This one, and what came after it, has not worked and may be tried again.
    pub fn lose(&mut self, which: impl Fn(&Instant) -> bool) {
        if let Some(i) = self.0.iter().position(|d| which(&d.step)) {
            self.0.truncate(i);
        }
    }

    pub fn steps(&self) -> impl Iterator<Item = &Instant> {
        self.0.iter().map(|d| &d.step)
    }

    /// True if nothing is left of these steps.
    pub fn covers(&self, steps: &[Instant]) -> bool {
        self.next(steps).is_none()
    }

    /// The first of these steps that has not been done, or what is left of it.
    pub fn next(&self, steps: &[Instant]) -> Option<(usize, Instant)> {
        steps.iter().enumerate().find_map(|(i, s)| Some((i, self.left(i, s)?)))
    }

    /// "On this page" and "in a new tab" can still follow a pause, and then the page in
    /// front has to stay. So a search gets a tab of its own, unless there is only a list
    /// of results, and any other page waits. `front` is the title of what a browser
    /// shows there.
    pub fn keep_page(&self, plan: &local::Plan, steps: &mut Vec<Instant>, front: Option<&str>) {
        let Some(i) = steps.iter().position(|s| matches!(s, Instant::Page(_))).filter(|i| self.at(*i).is_none()) else { return };
        let Instant::Page(p) = &mut steps[i] else { return };
        // "Go to YouTube and search ..." has said already that it is to go.
        let certain = plan.ripe.get(i) == Some(&Ripe::Now) || plan.base.get(i).is_some_and(Option::is_some);
        if p.at != At::Here || certain || front.is_none_or(may_go) {
            return;
        }
        match p.what {
            What::Search(..) => p.at = At::Tab,
            _ => steps.truncate(i),
        }
    }

    /// What is still to be done for step `i` of the plan, if anything.
    pub fn left(&self, i: usize, step: &Instant) -> Option<Instant> {
        let Some(d) = self.0.get(i) else { return Some(step.clone()) };
        let more = |a: u32, b: u32| b.checked_sub(a).filter(|n| *n > 0);
        match (&d.step, step) {
            // While they still speak, only "open YouTube" may be certain again of
            // what she has gone on with at a pause. Nobody wants to go back there.
            (Instant::Page(old), Instant::Launch(a)) if old.browser.as_ref().is_some_and(|b| b.name == a.name) => None,
            (Instant::Page(_), Instant::Browser) => None,
            (Instant::Page(old), Instant::Page(new)) if has_been_on(old, new) => None,
            (Instant::Page(old), Instant::Page(new)) => {
                let (there, browser) = (is_same(&old.what, &new.what), fits(old.browser.as_ref(), new.browser.as_ref()));
                let apart = new.at != old.at && matches!(new.at, At::Window | At::Private);
                match () {
                    _ if there && browser && !apart => None,
                    // "Search for flights" was not all of it. Nobody needs the first
                    // page any more, unless something else was opened after it.
                    _ if browser && !apart && i + 1 == self.0.len() => Some(Instant::Page(Page { at: At::Here, ..new.clone() })),
                    _ => Some(step.clone()),
                }
            }
            // A browser that has just started shows an empty page anyway.
            (Instant::Launch(_) | Instant::Browser, Instant::Page(Page { what: What::Blank, at: At::Here | At::Tab | At::Window, browser })) if d.new && fits(app(&d.step), browser.as_ref()) => None,
            (Instant::Launch(a) | Instant::Switch(a), Instant::Launch(b) | Instant::Switch(b)) if a.name == b.name => d.behind.then(|| Instant::Switch(b.clone())),
            (Instant::Scroll(a, n), Instant::Scroll(b, m)) if a == b => (m > n).then(|| Instant::Scroll(*b, m - n)),
            (Instant::Louder(a), Instant::Louder(b)) => (a != b).then(|| Instant::Louder(b - a)),
            (Instant::Keys(a, n), Instant::Keys(b, m)) if a == b => more(*n, *m).map(|n| Instant::Keys(b, n)),
            (Instant::Tab(a, n), Instant::Tab(b, m)) if a == b => more(*n, *m).map(|n| Instant::Tab(b, n)),
            (a, b) => (a.to_string() != b.to_string()).then(|| step.clone()),
        }
    }
}

/// True if this page can be replaced without a question: an empty one, or one where
/// people only look for something.
fn may_go(title: &str) -> bool {
    local::is_blank(title) || sites::in_front(title).is_some_and(|s| s.takes_searches() || s.name() == sites::GOOGLE.name())
}

fn app(step: &Instant) -> Option<&App> {
    if let Instant::Launch(a) = step { Some(a) } else { None }
}

/// True if the browser that was used is the one that is wanted, or any will do.
fn fits(used: Option<&App>, wanted: Option<&App>) -> bool {
    wanted.is_none_or(|w| used.is_some_and(|u| u.name == w.name))
}

/// True if the way to this page led through that one: the site that was searched, or
/// the empty tab that it is in now.
fn has_been_on(old: &Page, new: &Page) -> bool {
    let through = match (&old.what, &new.what) {
        (What::Search(_, Some(s)), What::Url(u)) => s.home == u,
        (What::Search(..) | What::Url(_), What::Blank) => true,
        _ => false,
    };
    through && fits(old.browser.as_ref(), new.browser.as_ref()) && (new.at == old.at || matches!(new.at, At::Here | At::Tab))
}

fn is_same(old: &What, new: &What) -> bool {
    match (old, new) {
        (What::Search(a, s), What::Search(b, t)) => apps::norm(a) == apps::norm(b) && s.map(|s| s.name()) == t.map(|t| t.name()),
        _ => old == new,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{local, speech};

    const APPS: &[&str] = &["Paint", "Paint 3D", "Google Chrome", "Microsoft Edge", "Brave", "Notepad", "Notepad++", "Spotify", "Settings", "Calculator", "Word", "WordPad", "Visual Studio Code", "File Explorer", "ChatGPT", "Excel"];

    /// What she does, and at which word, while a sentence is heard word by word.
    /// "|" is a pause, and "end" the end of it. What comes last is for the AI.
    fn acts(sentence: &str) -> String {
        let apps = apps::pretend(APPS);
        let (mut done, mut out, mut so_far) = (Early::default(), Vec::new(), String::new());
        let mut act = |ready: &[Instant], when: &str| {
            while let Some((i, step)) = done.next(ready) {
                out.push(format!("{when}: {step}"));
                done.did(i, ready[i].clone(), true);
            }
        };
        for word in sentence.split(' ') {
            if word != "|" {
                so_far = format!("{so_far} {word}").trim().to_string();
            }
            act(&local::plan(&so_far, &apps).early(word == "|" && !speech::unfinished(&so_far)), word);
        }
        let p = local::plan(&so_far, &apps);
        act(&p.steps, "end");
        if !p.rest.is_empty() {
            out.push(format!("> {}", p.rest));
        }
        out.join("; ")
    }

    fn check(table: &[(&str, &str)]) {
        let wrong: Vec<String> = table.iter().filter_map(|(s, wanted)| Some(acts(s)).filter(|t| t != wanted).map(|t| format!("{s}\n      is: {t}\n  wanted: {wanted}"))).collect();
        assert!(wrong.is_empty(), "{} of {} are wrong:\n{}", wrong.len(), table.len(), wrong.join("\n"));
    }

    #[test]
    fn she_acts_while_the_sentence_goes_on() {
        check(&[
            ("Open a Chrome and play a song of the weekend on YouTube",
                "Chrome: open Google Chrome; YouTube: search YouTube for \"The Weeknd song\" in a new tab in Google Chrome; end: on the screen: play the first video"),
            ("Open Chrome and search for cheap flights to Delhi |", "Chrome: open Google Chrome; |: search for \"cheap flights to Delhi\" in a new tab in Google Chrome"),
            ("Uh, open up a Chrome and, uh, go to YouTube |", "Chrome: open Google Chrome; |: open https://www.youtube.com in a new tab in Google Chrome"),
            ("Open YouTube and play Blinding Lights |", "and: open https://www.youtube.com in a new tab; |: search YouTube for \"Blinding Lights\"; end: on the screen: play the first video"),
            ("Go to YouTube, search for lofi music and play the first one", "YouTube,: open https://www.youtube.com; the: search YouTube for \"lofi music\"; end: on the screen: play the first one"),
            ("Open Notepad and write a short poem about rain", "and: open Notepad; > write a short poem about rain"),
            ("Scroll down a little and click the third video", "and: scroll down 2; end: on the screen: click the third video"),
            ("Turn the volume up and open Spotify |", "and: turn the volume up by 10; |: open Spotify"),
            ("Can you please open the calculator and tell me 12 times 34", "calculator: open Calculator; > tell me 12 times 34"),
            ("Open two Chrome windows and put them side by side", "and: open a new window in Google Chrome; and: open a new window in Google Chrome; > put them side by side"),
            ("Open a new tab and search for the weather in Toronto |", "and: open a new tab; |: search for \"the weather in Toronto\""),
            ("Open Chrome and then open Notepad and then open the calculator", "Chrome: open Google Chrome; and: open Notepad; calculator: open Calculator"),
            ("Next song and turn the volume down |", "and: press nexttrack; end: turn the volume down by 10"),
            ("Open Google Maps and show me the way to Toronto |", "and: open https://maps.google.com in a new tab; |: search Google Maps for \"the way to Toronto\""),
        ]);
    }

    #[test]
    fn songs_are_searched_at_once() {
        let first = |s: &str| acts(&format!("{s} |")).replace("; end: on the screen: play the first video", " +");
        for (s, wanted) in [
            ("Play a song by The Weeknd on YouTube", "YouTube: search YouTube for \"The Weeknd song\" in a new tab +"),
            ("Play some music by Drake", "|: search YouTube for \"Drake music\" in a new tab +"),
            ("Can you play the song Yellow on YouTube", "YouTube: search YouTube for \"Yellow\" in a new tab +"),
            ("Play a song by Adele called Hello on YouTube", "YouTube: search YouTube for \"Hello Adele\" in a new tab +"),
            ("Play some Punjabi songs on YouTube", "YouTube: search YouTube for \"Punjabi songs\" in a new tab +"),
            ("Play Don't Stop Me Now on YouTube", "YouTube: search YouTube for \"Don't Stop Me Now\" in a new tab +"),
            ("Open YouTube and play a song of Arijit Singh", "and: open https://www.youtube.com in a new tab; |: search YouTube for \"Arijit Singh song\" +"),
            ("Play a video about cats on YouTube", "YouTube: search YouTube for \"cats\" in a new tab +"),
            ("Search for lofi beats on YouTube", "YouTube: search YouTube for \"lofi beats\""),
            // What is on the screen, or in another player, is not searched.
            ("Play the second video on YouTube", "end: on the screen: Play the second video on YouTube"),
            ("Play the first one", "end: on the screen: Play the first one"),
            ("Play it on YouTube", "> Play it on YouTube"),
            ("Open Spotify and play some music by Drake", "and: open Spotify; end: on the screen: play some music by Drake"),
        ] {
            assert_eq!(first(s), wanted, "{s}");
        }
    }

    #[test]
    fn a_complete_request_is_known() {
        let apps = apps::pretend(APPS);
        for s in ["Open Chrome and play a song by Drake on YouTube", "Open Spotify and turn the volume up", "Go to YouTube, search for lofi and play the first one", "Close this tab and open Gmail"] {
            assert!(local::is_whole(s, &apps), "{s}");
        }
        // More of the text may come, or it closes something, or it is not for her alone. Or
        // all of it was done at the first pause.
        for s in ["", "Open", "Open Chrome", "Turn the volume up and open Spotify", "Open settings", "Search for cheap flights", "Open Chrome and tell me a joke", "Type hello", "Close Chrome", "Close this tab", "Open two tabs", "Search YouTube", "Open Chrome, no, Edge", "Play some music by Drake", "What is Chrome"] {
            assert!(!local::is_whole(s, &apps), "{s}");
        }
    }

    #[test]
    fn orders_in_another_language_are_known_one_by_one() {
        let hindi = |s: &str| in_english(Tongue::Hindi, s, true);
        assert_eq!(hindi("क्रोम खोलो और यूट्यूब पर पंजाबी गाने चलाओ").as_deref(), Some("open Chrome. play पंजाबी गाने on YouTube"));
        assert_eq!(hindi("कैलकुलेटर खोलो और फिर पेंट खोलो").as_deref(), Some("open Calculator. open Paint"));
        assert_eq!(hindi("नोटपैड खोलो और एक कविता लिखो").as_deref(), Some("open Notepad. एक कविता लिखो"));
        assert_eq!((hindi("क्रोम मत खोलो और यूट्यूब खोलो"), hindi("एक कविता लिखो"), in_english(Tongue::English, "Open Chrome and Paint", true)), (None, None, None));
        // What comes after a pause, as a sentence of its own
        assert_eq!((hindi("और यूट्यूब खोलो").as_deref(), hindi("और"), in_english(Tongue::Spanish, "y abre Chrome", true).as_deref()), (Some("open YouTube"), None, Some("open Chrome")));
        let p = local::plan(&hindi("क्रोम खोलो और यूट्यूब पर पंजाबी").unwrap(), &apps::pretend(APPS));
        assert_eq!((p.early(false).len(), p.rest.as_str()), (1, "यूट्यूब पर पंजाबी"));
    }

    #[test]
    fn not_can_come_after_the_verb() {
        let so_far = |t: Tongue, s: &str| in_english(t, s, false);
        assert_eq!((so_far(Tongue::Hindi, "क्रोम खोलो"), so_far(Tongue::Hindi, "क्रोम खोलो मत"), so_far(Tongue::Punjabi, "ਕਰੋਮ ਖੋਲੋ")), (None, None, None));
        assert_eq!(so_far(Tongue::Hindi, "क्रोम खोलो और").as_deref(), Some("open Chrome"));
        assert_eq!(so_far(Tongue::Hindi, "क्रोम खोलो और पेंट खोलो").as_deref(), Some("open Chrome. पेंट खोलो"));
        assert_eq!(so_far(Tongue::Spanish, "abre Chrome").as_deref(), Some("open Chrome"));
        // Alone, it arrives in English.
        let _alone = crate::person::ALONE.lock().unwrap_or_else(|e| e.into_inner());
        for (t, said, waits) in [(Tongue::Hindi, "क्रोम खोलो", true), (Tongue::Hindi, "Open Chrome", false), (Tongue::Hindi, "क्रोम खोलो और पेंट", false), (Tongue::Spanish, "abre Chrome", false)] {
            tongue::choose(t);
            let got = may_be_taken_back(&tongue::hear(said));
            tongue::choose(Tongue::English);
            assert_eq!(got, waits, "{said}");
        }
    }

    #[test]
    fn a_name_that_can_go_on_waits_for_more() {
        check(&[
            ("Open Paint 3D", "3D: open Paint 3D"), ("Okay, open paint three D and Spotify |", "and: open Paint 3D; |: open Spotify"), ("Open Paint |", "|: open Paint"), ("Open Paint and draw a hut", "and: open Paint; > draw a hut"),
            ("Open Notepad plus plus", "plus: open Notepad++"), ("Open WordPad", "WordPad: open WordPad"), ("Open Word |", "|: open Word"), ("Open YouTube Music |", "|: open https://music.youtube.com in a new tab"), ("Open Google Drive |", "|: open https://drive.google.com in a new tab"),
            ("Open visual studio code", "code: open Visual Studio Code"),
            // A site has the same name, or it can be another thing altogether.
            ("Open ChatGPT in Chrome", "end: open https://chatgpt.com in a new tab in Google Chrome"), ("Open my ChatGPT account", "> Open my ChatGPT account"), ("Open the pane to the left", "> Open the pane to the left"), ("Open Excel |", "|: open Excel"),
            ("Open the Excel file from yesterday", "> Open the Excel file from yesterday"),
            ("Op", "> Op"), ("Open Chro", "> Open Chro"), ("Open Note", "> Open Note"), ("Open YouT", "> Open YouT"),
        ]);
    }

    /// What follows makes something else of it, and it cannot simply be put right.
    #[test]
    fn a_pause_is_not_enough_for_everything() {
        check(&[
            ("Mute | the microphone", "> Mute the microphone"), ("Mute, the microphone", "> Mute, the microphone"), ("Play,", "end: play"), ("Scroll | up", "end: scroll up 5"), ("Scroll down | a lot", "end: scroll down 15"), ("Turn the volume up | to 50", "end: set the volume to 50 percent"),
            ("Turn the volume up | a little", "end: turn the volume up by 5"), ("Minimize | all windows", "end: press win+d"), ("Pause | listening", "> Pause listening"), ("Play the first | video", "end: on the screen: Play the first video"),
            ("Search YouTube | for cats", "end: search YouTube for \"cats\""), ("Open two tabs | of YouTube |", "|: open https://www.youtube.com in a new tab; |: open https://www.youtube.com in a new tab"),
        ]);
    }

    #[test]
    fn what_is_no_order_does_nothing() {
        check(&[
            ("Open Chrome settings", "Chrome: open Google Chrome; > Open Chrome settings"), ("Don't open Chrome |", "> Don't open Chrome"), ("Do not open Chrome |", "> Do not open Chrome"), ("Open the door metaphor song", "> Open the door metaphor song"),
            ("How do I open Chrome |", "> How do I open Chrome"), ("I opened Chrome yesterday and it was slow |", "> I opened Chrome yesterday and it was slow"),
            ("Close Chrome |", "end: close: Google Chrome"), ("Close Chrome and open Paint |", "end: close: Google Chrome; end: open Paint"), ("Open Chrome, no, Edge", "Chrome,: open Google Chrome; > Open Chrome, no, Edge"), ("When I say go open Chrome |", "> When I say go open Chrome"),
            ("If it rains open Chrome |", "> If it rains open Chrome"), ("After lunch open Chrome |", "> After lunch open Chrome"), ("Should I open Chrome |", "> Should I open Chrome"), ("Close this tab and open Gmail |", "end: press ctrl+w in the browser; end: open https://mail.google.com in a new tab"),
            ("Type hello and open Chrome |", "end: type \"hello\"; end: open Google Chrome"), ("Delete this file and open Chrome |", "> Delete this file and open Chrome"), ("Open Chrome when I say go |", "Chrome: open Google Chrome; > Open Chrome when I say go"), ("Chrome is slow |", "> Chrome is slow"), ("Open settings |", "end: open Settings"),
        ]);
    }

    #[test]
    fn what_was_done_too_soon_is_put_right() {
        check(&[
            ("Search for flights | to Delhi | on Google |", "|: search for \"flights\"; |: search for \"flights to Delhi\"; Google: search Google for \"flights to Delhi\""), ("Open Chrome and search for cheap | flights | to Delhi", "Chrome: open Google Chrome; |: search for \"cheap\" in a new tab in Google Chrome; |: search for \"cheap flights\" in Google Chrome; end: search for \"cheap flights to Delhi\" in Google Chrome"),
            ("Open Google | Drive", "|: open https://www.google.com in a new tab; end: open https://drive.google.com"), ("Open Facebook and Instagram in Brave", "and: open https://www.facebook.com in a new tab; Brave: open https://www.facebook.com in a new tab in Brave; end: open https://www.instagram.com in a new tab in Brave"), ("Open YouTube | in a new window", "|: open https://www.youtube.com in a new tab; end: open https://www.youtube.com in a new window"), ("Open Chrome in a new window", "Chrome: open Google Chrome"),
            ("Open two tabs of YouTube |", "|: open https://www.youtube.com in a new tab; |: open https://www.youtube.com in a new tab"), ("Open Notepad | and Notepad", "|: open Notepad; end: open Notepad"),
        ]);
    }

    /// What is open on a PC that only exists here, and what else was done there.
    #[derive(Debug, Default, Clone, PartialEq)]
    struct Pc {
        /// Every tab with its browser, and the programs.
        tabs: Vec<(String, String)>,
        programs: Vec<String>,
        front: (String, String),
        louder: i32,
        other: Vec<String>,
    }

    impl Pc {
        /// The browser that this was done in. It follows what the agent does.
        fn act(&mut self, step: &Instant) -> Option<String> {
            let show = |pc: &mut Self, browser: &str, page: String| {
                pc.tabs.push((browser.into(), page));
                pc.front = pc.tabs.last().cloned().expect("just put there");
            };
            match step {
                Instant::Launch(a) | Instant::Switch(a) if apps::is_browser(a) => match self.tabs.iter().rfind(|t| t.0 == a.name).cloned() {
                    Some(t) => self.front = t,
                    None => show(self, &a.name, "empty".into()),
                },
                Instant::Launch(a) | Instant::Switch(a) => {
                    if !(matches!(step, Instant::Switch(_)) && self.programs.contains(&a.name)) {
                        self.programs.push(a.name.clone());
                    }
                    self.front = (a.name.clone(), String::new());
                }
                Instant::Page(p) => {
                    let used = if self.front.1.is_empty() { "Google Chrome".to_string() } else { self.front.0.clone() };
                    let browser = p.browser.as_ref().map_or(used, |b| b.name.clone());
                    let page = match &p.what {
                        What::Blank => "empty".to_string(),
                        What::Url(u) => u.clone(),
                        What::Search(w, site) => format!("{}: {w}", site.map_or("Google", |s| s.name())),
                    };
                    let here = self.front.0 == browser && !self.front.1.is_empty() && p.what != What::Blank && (p.at == At::Here || (p.at == At::Tab && self.front.1 == "empty"));
                    match self.tabs.iter().rposition(|t| *t == self.front).filter(|_| here) {
                        Some(i) => {
                            self.tabs[i].1 = page;
                            self.front = self.tabs[i].clone();
                        }
                        None => show(self, &browser, page),
                    }
                    return Some(browser);
                }
                Instant::Louder(n) => self.louder += n,
                Instant::Scroll(d, n) => (0..*n).for_each(|_| self.other.push(format!("{d:?}"))),
                Instant::Keys(k, n) | Instant::Tab(k, n) => (0..*n).for_each(|_| self.other.push(k.to_string())),
                other => self.other.push(other.to_string()),
            }
            None
        }

        /// True if nothing is missing here that is there, and the same is in front.
        fn has_all(&self, wanted: &Self) -> bool {
            let holds = |all: &[(String, String)], few: &[(String, String)]| few.iter().all(|t| all.iter().filter(|a| *a == t).count() >= few.iter().filter(|a| *a == t).count());
            holds(&self.tabs, &wanted.tabs) && wanted.programs.iter().all(|p| self.programs.contains(p)) && (&self.front, self.louder, &self.other) == (&wanted.front, wanted.louder, &wanted.other)
        }
    }

    /// The PC after this sentence, with a pause behind some of its words. Without
    /// `ahead`, everything waits for the end.
    fn after(sentence: &str, apps: &[App], ahead: bool, pause: impl Fn(usize) -> bool) -> Pc {
        let (mut pc, mut done, mut so_far) = (Pc::default(), Early::default(), String::new());
        let act = |pc: &mut Pc, done: &mut Early, ready: &[Instant]| {
            while let Some((i, step)) = done.next(ready) {
                let (before, mut whole) = (pc.programs.len() + pc.tabs.len(), ready[i].clone());
                let browser = pc.act(&step);
                if let Instant::Page(p) = &mut whole {
                    p.browser = apps.iter().find(|a| Some(&a.name) == browser.as_ref()).cloned();
                }
                done.did(i, whole, pc.programs.len() + pc.tabs.len() > before);
            }
        };
        for (n, word) in sentence.split(' ').enumerate() {
            so_far = format!("{so_far} {word}").trim().to_string();
            if ahead {
                act(&mut pc, &mut done, &local::plan(&so_far, apps).early(false));
            }
            if ahead && pause(n) && !speech::unfinished(&so_far) {
                act(&mut pc, &mut done, &local::plan(&so_far, apps).early(true));
            }
        }
        act(&mut pc, &mut done, &local::plan(&so_far, apps).steps);
        pc
    }

    /// Where pauses lead to something else than the same sentence without any.
    fn differences(sentence: &str, apps: &[App]) -> Vec<String> {
        let wanted = after(sentence, apps, false, |_| false);
        let words = sentence.split(' ').count();
        let all = std::iter::once((after(sentence, apps, true, |_| true), "everywhere".to_string()));
        let one = (0..words).map(|i| (after(sentence, apps, true, |n| n == i), format!("after word {}", i + 1)));
        all.chain(one).filter(|(pc, _)| !pc.has_all(&wanted)).map(|(pc, at)| format!("{sentence}, with a pause {at}\n      is: {pc:?}\n  wanted: {wanted:?}")).collect()
    }

    #[test]
    fn pauses_change_nothing() {
        let apps = apps::pretend(apps::MANY);
        let all = [
            "Open a Chrome and play a song of the weekend on YouTube", "Open Chrome and search for cheap flights to Delhi", "Open YouTube and play Blinding Lights", "Go to YouTube, search for lofi music and play the first one",
            "open up two tabs one for google and one for youtube", "Open up two tabs of YouTube", "open three taps one with facebook one with instagram and one with twitter", "Open Chrome and three tabs: Google, Facebook and YouTube",
            "Open a new tab and search for the weather in Toronto", "Open two Chrome windows and put them side by side", "I want you to open up a new tab in a Brave browser and I want you to search for tech events happening in Toronto",
            "Open Google Maps and show me the way to Toronto", "Scroll down a little and click the third video", "Scroll all the way up", "Turn the volume up by 20 and open Spotify", "Can you turn the volume down to twenty five percent",
            "minimize all windows", "mute the microphone", "Pause listening", "Play some music by Drake", "Play a song by Adele called Hello on YouTube", "Search YouTube for how to make butter chicken and play the first video",
            "Search on Google for the best laptop", "Next song and turn the volume down", "Open Paint 3D and Notepad plus plus", "Open Facebook in Brave and Instagram in Chrome", "Open Notepad and Spotify and the calculator",
            "Go to Amazon and search for wireless headphones under 100 dollars and open the first one", "Open Chrome and go to github.com slash rust-lang", "Close this tab and open Gmail",
        ];
        let wrong: Vec<String> = all.iter().flat_map(|s| differences(s, &apps)).collect();
        assert!(wrong.is_empty(), "{}:\n{}", wrong.len(), wrong.join("\n"));
    }

    #[test]
    fn a_pause_does_not_cost_the_page_in_front() {
        let apps = apps::pretend(APPS);
        let ready = |s: &str, front: &str| {
            let (words, pause) = s.strip_suffix(" |").map_or((s, false), |w| (w, true));
            let p = local::plan(words, &apps);
            let mut steps = p.early(pause);
            Early::default().keep_page(&p, &mut steps, Some(front));
            steps.iter().map(Instant::to_string).collect::<Vec<_>>().join("; ")
        };
        for page in ["Application form - Google Chrome", "Inbox (3) - Gmail - Google Chrome"] {
            assert_eq!(ready("Search for invoices |", page), "search for \"invoices\" in a new tab");
            assert_eq!((ready("Go to YouTube |", page), ready("Go to YouTube and search for cats", page)), (String::new(), "open https://www.youtube.com".into()));
            assert_eq!(ready("Search for cats on YouTube and play the first one", page), "search YouTube for \"cats\"");
        }
        for page in ["New Tab - Google Chrome", "cheap flights - Google Search - Google Chrome", "lofi - YouTube - Brave"] {
            assert_eq!((ready("Search for invoices |", page), ready("Go to YouTube |", page)), ("search for \"invoices\"".into(), "open https://www.youtube.com".into()));
        }
    }

    #[test]
    fn what_lies_behind_a_corrected_step_comes_to_the_front_again() {
        let apps = apps::pretend(APPS);
        let steps = |s: &str| local::plan(s, &apps).steps;
        let (old, new) = (steps("Search for tech event and open Notepad"), steps("Search for tech events and open Notepad"));
        let mut done = Early::default();
        old.iter().enumerate().for_each(|(i, s)| done.did(i, s.clone(), true));
        assert!(done.covers(&old));
        let mut out = Vec::new();
        while let Some((i, step)) = done.next(&new) {
            out.push(step.to_string());
            done.did(i, new[i].clone(), false);
        }
        assert_eq!(out, ["search for \"tech events\"", "switch to Notepad"]);
    }
}
