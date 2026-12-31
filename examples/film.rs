//! How one thing turns into the next, picture by picture: film <folder> <scale>
//! <dark|light> [name of a scene]. The files are as those of `states`, and their
//! names are the scene and the time in milliseconds.
use wingman::orb::State;
use wingman::show::{Input, Place, Show};
use wingman::theme::Tone;
use wingman::voice::Caption;
use wingman::words::{Kind, Line, Strip};

/// What there is at some moment.
struct Now {
    state: State,
    line: Line,
    /// How much of the answer has been said.
    said: Option<f32>,
    loud: f32,
    voice: f32,
    away: bool,
    over: bool,
    hover: Option<usize>,
    down: bool,
}

fn now(state: State, line: Line) -> Now {
    Now { state, line, said: None, loud: 0.0, voice: 0.0, away: false, over: false, hover: None, down: false }
}

const ANSWER: &str = "I opened Paint and drew a little house for you. Do you want a tree next to it, or a big sun over the roof?";

/// Something as loud as a voice.
fn wave(t: f32) -> f32 {
    (0.5 + 0.5 * (t * 10.0).sin()) * (0.6 + 0.4 * (t * 3.1).cos())
}

type Scene = (&'static str, f32, f32, bool, fn(f32) -> Now);

fn scenes() -> Vec<Scene> {
    vec![
        // The name, how long it takes, the time from one picture to the next, and
        // whether her words are written.
        ("talk", 11.5, 0.1, true, |t| {
            let wave = wave(t);
            let heard = ["Open", "Open Paint", "Open Paint and draw", "Open Paint and draw a little house", "Open Paint and draw a little house."];
            let task = |s: &str| Line::new(Kind::Step, s).titled("Draw a house").stoppable();
            match t {
                t if t < 0.3 => now(State::Listening, Line::default()),
                t if t < 0.8 => Now { loud: wave, voice: 0.4, ..now(State::Listening, Line::default()) },
                t if t < 2.0 => Now { loud: wave, voice: 0.4, ..now(State::Listening, Line::new(Kind::Heard, heard[((t - 0.8) / 0.3) as usize])) },
                t if t < 2.2 => now(State::Listening, Line::new(Kind::Heard, heard[4])),
                t if t < 3.4 => now(State::Thinking, Line::new(Kind::Request, heard[4]).stoppable()),
                t if t < 4.2 => now(State::Working, task("Opening Paint")),
                t if t < 5.0 => Now { away: true, ..now(State::Working, task("Clicking \u{201C}Pencil\u{201D}")) },
                t if t < 5.8 => Now { away: t < 5.6, ..now(State::Working, task("Drawing")) },
                t if t < 10.0 => Now { loud: wave, said: Some((t - 5.8) / 4.2), ..now(State::Listening, Line::new(Kind::Said, ANSWER)) },
                _ => now(State::Listening, Line::new(Kind::Said, ANSWER)),
            }
        }),
        ("open", 0.6, 0.0167, true, |t| now(State::Listening, if t < 0.05 { Line::default() } else { Line::new(Kind::Note, "Nine degrees and rain in the afternoon.") })),
        ("close", 0.6, 0.0167, true, |t| now(State::Listening, if t < -0.05 { Line::new(Kind::Note, "Nine degrees and rain in the afternoon.") } else { Line::default() })),
        ("card", 2.6, 0.05, true, |t| {
            let card = Line::new(Kind::Card, "Milk\nBread and butter\nTwelve eggs\nSomething nice for the evening, for example a cake with strawberries").titled("Your shopping list").stoppable();
            now(State::Listening, if t < 0.05 { Line::new(Kind::Step, "Reading your notes").titled("Shopping list").stoppable() } else if t < 2.0 { card } else { Line::default() })
        }),
        ("voice", 3.4, 0.1, false, |t| {
            if t < 2.6 { Now { loud: wave(t), said: Some(t / 2.6), ..now(State::Listening, Line::new(Kind::Said, ANSWER)) } } else { now(State::Listening, Line::new(Kind::Said, ANSWER)) }
        }),
        ("strip", 3.2, 0.05, true, |t| {
            let line = |mic| Line { strip: Some(Strip { mic, voice: true, letters: true }), ..Line::default() };
            // The mouse comes, goes to the microphone, presses it, and leaves.
            Now { over: t > 0.1 && t < 2.0, hover: (t > 0.8 && t < 1.9).then_some(0), down: t > 1.1 && t < 1.25, ..now(if t < 1.25 { State::Listening } else { State::Deaf }, line(t < 1.25)) }
        }),
        ("fail", 1.4, 0.033, true, |t| {
            let line = Line::new(Kind::Card, "I can't reach the internet. Is it working on this PC?").stoppable();
            if t < 0.1 { now(State::Thinking, Line::new(Kind::Request, "Open Paint and draw a little house").stoppable()) } else { now(State::Failed, line) }
        }),
        ("ask", 2.2, 0.05, true, |t| now(State::Asking, if t < 0.05 { Line::new(Kind::Step, "Closing the window").titled("Close Paint").stoppable() } else { Line::new(Kind::Approval, "Close the window \u{201C}Untitled \u{2013} Paint\u{201D}. What has not been saved may be lost.") })),
        ("start", 4.0, 0.2, true, |t| now(if t < 3.0 { State::Starting } else { State::Listening }, Line::default())),
    ]
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let scale: f32 = args[2].parse().unwrap();
    let tone = if args[3] == "light" { Tone::Light } else { Tone::Dark };
    let work = (0.0, 0.0, 760.0 * scale, 420.0 * scale);
    let home = (380.0 * scale, 340.0 * scale);
    for (name, long, every, captions, at) in scenes().into_iter().filter(|s| args.get(4).is_none_or(|n| n == s.0)) {
        let mut show = Show::new().unwrap();
        let (mut t, mut next, mut slowest, mut all, mut n_all, mut failed) = (-1.0f32, 0.0, 0.0f32, 0.0f32, 0.0f32, false);
        while t <= long {
            let n = at(t);
            if n.state == State::Failed && !std::mem::replace(&mut failed, true) {
                show.fail();
            }
            let caption = n.said.map(|f| Caption { id: 1, text: ANSWER.into(), said: f * ANSWER.len() as f32 });
            let begin = std::time::Instant::now();
            let i = Input { speaks: n.said.is_some(), caption, captions, loud: n.loud, voice: n.voice, away: n.away, over: n.over, hover: n.hover, down: n.down, tone, ..Input::new(n.state, &n.line, home, work, scale) };
            let p: Place = show.go_on(&i, 1.0 / 60.0).unwrap();
            let mut out = vec![0u32; p.size.0 * p.size.1];
            show.paint(&mut out, p.size.0, &p);
            let took = begin.elapsed().as_secs_f32() * 1000.0;
            (slowest, all, n_all) = (slowest.max(took), all + took, n_all + 1.0);
            if t >= next - 0.001 {
                let head = [p.size.0 as i32, p.size.1 as i32, p.corner.0, p.corner.1];
                let all: Vec<u8> = head.iter().flat_map(|v| v.to_le_bytes()).chain(out.iter().flat_map(|c| c.to_le_bytes())).collect();
                std::fs::write(format!("{}/{name}-{:05}.raw", args[1], (t * 1000.0).round() as i32), all).unwrap();
                next += every;
            }
            t += 1.0 / 60.0;
        }
        println!("{name}: {:.2} ms for a picture, {slowest:.1} ms for the slowest", all / n_all);
    }
}
