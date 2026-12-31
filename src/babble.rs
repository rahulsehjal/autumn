//! Nothing that anybody says may make her crash. Sentences of random words go
//! through everything that reads what was said.
use crate::{action, apps, attention, chat, facts, ground, lists, local, lookup, proof, sites, small, speech, spoken, steer, stencils, store, wire, wish};
use std::panic::{AssertUnwindSafe, catch_unwind};

const WORDS: &str = "a an the my your his her its their this that these those it him them me you she he we they everything all both each \
    and or but then so because if when while after before until with without in on at to from of off for by into onto over under above below next beside near behind between \
    please can could would will should may might must do does did don't doesn't didn't is are was were isn't be been being have has had i i'm i'd i'll i've it's that's what's let's \
    open close start stop launch quit exit switch show hide minimize maximize move drag drop resize snap put place take give get bring go come scroll click double right left tap press hit push hold type write \
    draw sketch paint colour color fill make create add plus remove delete erase undo redo clear cut copy paste select find search look google play pause resume skip mute unmute turn volume louder quieter up down \
    save send reply email message call remind reminder timer alarm set cancel wait continue stop never mind forget remember repeat again once twice more less another other same last first second third fourth fifth \
    one two three four five six seven eight nine ten eleven twelve fifteen twenty thirty forty fifty hundred thousand half quarter percent degrees minutes minute hours hour seconds second days day week tomorrow today tonight noon midnight o'clock am pm \
    chrome firefox edge browser youtube gmail spotify notepad word excel paint calculator settings explorer folder file files document downloads desktop window windows tab tabs page screen button menu link video videos song music picture photo image list checklist note notes text line title letter paragraph \
    red blue green yellow black white dark light bright big small tiny huge bold italic colourful colorful coloured colored \
    hut house roof door window windows wall tree trees flower flowers sun moon star stars cloud clouds bird birds cat cats dog dogs horse car cars boat fish man boy girl person heart flag rainbow mountain mountains river sea landscape village city scenery castle \
    who what where when why how which whose weather time date news price capital president meaning \
    autumn wingman hey hi hello okay ok yes no nope yeah uh um well oh thanks thank sorry oops wrong right left good bad nice \
    use model claude gemini opus sonnet haiku effort high low medium voice only both answer listening sleep wake quiet hear \
    0 1 2 3 5 10 14 57 99 100 1000 3.5 1,000,000 99999999999999999999999 -5 2/3 5:30 17:45 10% $5 £20 c++ c# 8am 5pm x * + - / = % ( ) \
    . , ! ? ; : \u{2026} \u{2013} \u{2019} ' \" & @ # www.example.com example.com https://example.com/a?b=c a@b.co c:\\users\\me \
    \u{e9} caf\u{e9} \u{df} \u{130}stanbul \u{fb01}x \u{1f600} \u{4f60}\u{597d} \u{663}\u{664} \u{bd} \u{200b} na\u{ef}ve \u{1e9e} \u{feff} x\u{301}";

/// Small, quick and always the same.
struct Dice(u64);
impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 33) as usize) % sides
    }
}

fn read_all(s: &str, apps: &[apps::App], drawn: &str) {
    let plan = local::plan(s, apps);
    let _ = (plan.early(true).len(), plan.first(true).len(), plan.steps.iter().map(|s| (s.repeats(), s.to_string())).collect::<Vec<_>>());
    let _ = (local::is_quick(s), local::encode(s), local::without_lead(s).len(), local::join(s, drawn), local::as_heard(s, true), local::only_lead(s), local::more(s), local::may_open(s));
    for of in [stencils::find(s).map(|d| d.name), stencils::guest(s).map(|g| g.words)].into_iter().flatten() {
        let _ = (stencils::measure(&of, true), stencils::spot(&of, "hut"), stencils::has(&of, "tree"), stencils::flies(&of, true));
    }
    let _ = (stencils::instead(s), stencils::measure(s, false), stencils::erased(s), stencils::brought_back(s), stencils::flies(s, false), stencils::has(s, "tree"));
    if let Some(d) = stencils::Dyes::hear(s) {
        let _ = (d.to_string(), d.of(drawn, false).is_some(), d.of(drawn, true).is_some(), d.add_to(drawn), d.each().count(), d.whole(), d.usual());
    }
    let rows = [("Milk".to_string(), false), ("two eggs".to_string(), true), (s.to_string(), false)];
    let _ = (lists::heard(s, &rows).is_some(), lists::heard(s, &[]).is_some());
    let _ = [steer::means_stop, steer::objects, steer::waits, steer::goes_on, steer::is_chatter, steer::orders, steer::sounds_like_one, steer::agrees, steer::says_nothing, steer::hesitates, steer::replies, steer::refuses, steer::corrects, steer::allows].map(|f| f(s));
    let _ = (chat::own(s).is_some(), chat::greets(s), chat::greeted(s), chat::thanks(s), wish::heard(s).is_some(), wish::names(s).len(), wish::is_brief(s), wish::may_be_for_a_task(s), proof::is_repeated(s, drawn), crate::tongue::hints::agrees(s), attention::called(s), speech::unfinished(s));
    let screen = "Window: \"Letter - Word\"\ne1 button \"Save\"\ne2 edit \"Text\" = \"abc\"";
    let _ = (small::message(s, screen), small::early(s, screen), small::mended(s), small::claims(s), action::parse_line(s).is_ok(), action::Scanner::default().feed(s).len());
    let _ = (small::mended(&format!("{{\"action\":\"type\",\"text\":{}", serde_json::json!(s))), wire::complete(s, true), wire::complete(s, false));
    let _ = (proof::wants_deed(s), proof::admits(s), proof::is_empty_promise(s, drawn), proof::reminder(s), proof::after_opening(s), proof::title(s), proof::is_one_wish(s));
    let _ = (lookup::wants_a_search(s, s), lookup::needs_an_offer(s, s), lookup::accepts(s, true), lookup::declines(s), lookup::is_for_the_web(s), lookup::may_look_up(s, s), lookup::is_private(s));
    let _ = (ground::words(s), ground::destination(s), ground::is_place(s), sites::named(s).is_some(), sites::heard(s).is_some(), sites::in_front(s).is_some());
    let _ = (spoken::spoken(s), facts::answer(s), store::may_remember(s, drawn), crate::safety::excerpt(s), crate::names::alike(s, drawn));
}

/// Somebody hesitates, and she looks at what she has heard so far.
#[test]
fn half_a_sentence_is_harmless() {
    let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED) };
    let apps = apps::installed().unwrap_or_default();
    let said = [
        "delete the last paragraph", "remove the second row", "undo the last two steps", "get rid of the tree", "insert a row above", "who is this song by", "start over", "sort by", "translate the text above", "is there a gas station near",
        "draw a tree over there", "draw a hut and then draw two trees next to it in colour, please", "make the roof blue and the door green", "make the left window of the house yellow", "add two more trees to the picture", "bring it back again",
        "open the third video in a new tab", "search YouTube for lofi music and play the first video", "write this down: milk, eggs and bread", "remind me in ten minutes to call my mother", "what is the weather like in Paris tomorrow",
        "check off milk and add two eggs to the list", "scroll down a bit and click the link at the top", "set the volume to thirty percent", "move this window to the other monitor", "Autumn, wait until I say continue", "only answer with your voice from now on",
    ];
    for s in said {
        for (i, _) in s.char_indices().skip(1).chain([(s.len(), ' ')]) {
            read_all(&s[..i], &apps, "draw a hut");
        }
    }
}

#[test]
fn nothing_makes_her_crash() {
    let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED) };
    let apps = apps::installed().unwrap_or_default();
    let words: Vec<&str> = WORDS.split_whitespace().chain(stencils::names()).collect();
    let many = std::env::var("SENTENCES").ok().and_then(|n| n.parse().ok()).unwrap_or(6000);
    let tasks = std::thread::available_parallelism().map_or(4, |n| n.get()).min(12);
    std::panic::set_hook(Box::new(|_| {}));
    let bad: Vec<String> = std::thread::scope(|scope| {
        let all: Vec<_> = (0..tasks)
            .map(|t| {
                let (words, apps) = (&words, &apps);
                scope.spawn(move || {
                    let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED) };
                    let (mut dice, mut bad) = (Dice(t as u64 * 7919 + 1), vec![]);
                    for _ in 0..many / tasks {
                        let mut s = String::new();
                        for i in 0..1 + dice.roll(9) {
                            if i > 0 && dice.roll(12) > 0 {
                                s.push(' ');
                            }
                            let w = words[dice.roll(words.len())];
                            match dice.roll(15) {
                                0 => s.push_str(&w.to_uppercase()),
                                1 => s.extend(w.chars().rev()),
                                _ => s.push_str(w),
                            }
                        }
                        let drawn = ["draw a hut", "draw a hut and two trees", "draw the sun", ""][dice.roll(4)];
                        if catch_unwind(AssertUnwindSafe(|| read_all(&s, apps, drawn))).is_err() && bad.len() < 20 {
                            bad.push(s);
                        }
                    }
                    bad
                })
            })
            .collect();
        all.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    let _ = std::panic::take_hook();
    assert!(bad.is_empty(), "{} sentences make her crash:\n{}", bad.len(), bad.join("\n"));
}
