//! Everything that the capsule can show, each as a picture of its own with what
//! shines through it: states <folder> <scale> <dark|light> [right]. A file begins
//! with the width, the height and the place of the picture on a screen of 760 by
//! 420. With `right`, her seat is at the right edge of the screen.
use wingman::orb::State;
use wingman::show::{Input, Place, Show};
use wingman::theme::Tone;
use wingman::voice::Caption;
use wingman::words::{Kind, Line, Strip};

fn save(folder: &str, name: &str, p: &Place, points: &[u32]) {
    let head = [p.size.0 as i32, p.size.1 as i32, p.corner.0, p.corner.1];
    let all: Vec<u8> = head.iter().flat_map(|v| v.to_le_bytes()).chain(points.iter().flat_map(|c| c.to_le_bytes())).collect();
    std::fs::write(format!("{folder}/{name}.raw"), all).unwrap();
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let scale: f32 = args[2].parse().unwrap();
    let tone = if args[3] == "light" { Tone::Light } else { Tone::Dark };
    let l = |k, t: &str| Line::new(k, t);
    let names = |n: &[&str]| n.iter().map(|n| n.to_string()).collect::<Vec<_>>();
    let on = |mic, voice, letters| Line { strip: Some(Strip { mic, voice, letters }), ..l(Kind::Strip, "") };
    let typed = |t: &str, caret| Line { caret, ..l(Kind::Typing, t) };
    let all: Vec<(&str, State, Line)> = vec![
        ("seat-starting", State::Starting, Line::default()),
        ("seat-deaf", State::Deaf, Line::default()),
        ("seat-resting", State::Resting, Line::default()),
        ("seat-listening", State::Listening, Line::default()),
        ("seat-thinking", State::Thinking, Line::default()),
        ("ear", State::Listening, l(Kind::Ear, "")),
        ("ear-loud", State::Listening, l(Kind::Ear, "")),
        ("heard-short", State::Listening, l(Kind::Heard, "Open")),
        ("heard", State::Listening, l(Kind::Heard, "Open Paint and draw a little house")),
        ("heard-long", State::Listening, l(Kind::Heard, "Write a long letter to my grandmother and tell her about the summer, the garden, the new house and everything that")),
        ("request", State::Thinking, l(Kind::Request, "Open Paint and draw a little house").stoppable()),
        ("request-title", State::Thinking, l(Kind::Request, "").titled("Draw a house").stoppable()),
        ("step", State::Working, l(Kind::Step, "Opening Paint").stoppable()),
        ("step-title", State::Working, l(Kind::Step, "Clicking \u{201C}Pencil\u{201D}").titled("Draw a house").stoppable()),
        ("step-long", State::Working, l(Kind::Step, "Typing \u{201C}Dear Andrew, thank you for the lovely evening at the lake\u{201D} into the message").titled("Write to Andrew").stoppable()),
        ("said", State::Listening, l(Kind::Said, "")),
        ("note", State::Listening, l(Kind::Note, "It's ten past nine.")),
        ("note-stop", State::Listening, l(Kind::Note, "A reminder: drink some water. (7:23 am)").stoppable()),
        ("note-long", State::Listening, l(Kind::Note, "Tomorrow it will be cloudy in Dublin, with nine degrees in the afternoon and some rain in the evening.").stoppable()),
        ("card", State::Listening, l(Kind::Card, "Milk\nBread and butter\nTwelve eggs\nSomething nice for the evening, for example a cake with strawberries").titled("Your shopping list").stoppable()),
        ("card-plain", State::Listening, l(Kind::Card, "The Eiffel Tower is 330 metres high. It was finished in 1889 and was the tallest building in the world for 41 years. About seven million people visit it every year.")),
        ("links", State::Listening, l(Kind::Note, "From").with(names(&["bbc.com", "uefa.com", "en.wikipedia.org"]))),
        ("links-below", State::Listening, l(Kind::Note, "Spain won against England, two to one, in the final in Berlin.").with(names(&["bbc.com", "uefa.com", "\u{201C}who won the final\u{201D}"])).stoppable()),
        ("failed", State::Failed, l(Kind::Card, "ChatGPT does not accept the key. Please check it in my settings.\n\u{201C}Incorrect API key provided.\u{201D}").with(names(&["Open my settings"])).stoppable()),
        ("question", State::Asking, l(Kind::Question, "Which colour do you want for the roof?")),
        ("question-long", State::Asking, l(Kind::Question, "I found two people with this name, Andrew Miller and Andrew Stone. Which of them do you want to write to?")),
        ("typing-empty", State::Listening, typed("", (0, 0))),
        ("typing", State::Listening, typed("Open Paint and draw a h", (23, 23))),
        ("typing-selected", State::Listening, typed("Open Paint and draw a house", (5, 10))),
        ("approval", State::Asking, l(Kind::Approval, "Close the window \u{201C}Untitled \u{2013} Paint\u{201D}. What has not been saved may be lost.")),
        ("approval-short", State::Asking, l(Kind::Approval, "Press Delete in \u{201C}Documents\u{201D}, which removes 3 files.")),
        ("approval-long", State::Asking, l(Kind::Approval, "Send an e-mail to Andrew Miller with this text: \u{201C}Dear Andrew, thank you for the lovely evening at the lake. I'd like to invite you and Susan for dinner next Friday at seven. There will be fish, and Tom brings the wine that you liked so much last year. Please tell me whether you can come, and whether there is anything that you don't eat. Yours, Rosa\u{201D}")),
        ("strip-on", State::Listening, on(true, true, true)),
        ("strip-off", State::Deaf, on(false, false, false)),
        ("strip-mixed", State::Listening, on(true, true, false)),
    ];
    let work = (0.0, 0.0, 760.0 * scale, 420.0 * scale);
    for (name, state, line) in &all {
        let mut show = Show::new().unwrap();
        let answer = "I opened Paint and drew a little house for you.";
        let mut p = Place::default();
        let steps = match *name { "seat-starting" => 100, "request" | "request-title" => 40, "said" => 80, _ => 170 };
        for i in 0..steps {
            let t = i as f32 / 60.0;
            let speech = (0.55 + 0.45 * (t * 11.0).sin()) * (0.55 + 0.45 * (t * 3.7).cos());
            let loud = if name.starts_with("heard") || *name == "ear-loud" || *name == "said" { speech } else { 0.0 };
            let said = (*name == "said").then(|| Caption { id: 1, text: answer.into(), said: i as f32 * 0.42 });
            let away = *name == "step-title" || *name == "step-long";
            // The mouse is on something that can be pressed.
            let hover = match *name { "links" => Some(1), "approval-short" => Some(1), "strip-on" => Some(3), "note-stop" => Some(0), _ => None };
            let home = (if args.len() > 4 { 726.0 } else { 380.0 } * scale, 340.0 * scale);
            p = show.go_on(&Input { speaks: said.is_some(), caption: said, loud, hover, away, tone, ..Input::new(*state, line, home, work, scale) }, 1.0 / 60.0).unwrap();
        }
        let mut out = vec![0u32; p.size.0 * p.size.1];
        show.paint(&mut out, p.size.0, &p);
        save(&args[1], name, &p, &out);
    }
}
