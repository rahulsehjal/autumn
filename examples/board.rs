// The settings and the menu as pictures: board <folder> <scale> [small]
use wingman::board::menu::{Menu, Now};
use wingman::board::*;
use wingman::company::{Company, Mind};
use wingman::models::Model;
use wingman::packs::{Load, Pack};
use wingman::person::Person;
use wingman::store::Replies;
use wingman::theme::Look;

/// A desktop with a soft picture on it, so that one sees what the shadow does.
fn save(file: &str, (w, h): (usize, usize), out: &[u32], dark: bool) {
    let mut rgb = vec![0u8; w * h * 3];
    for (i, (to, c)) in rgb.chunks_mut(3).zip(out).enumerate() {
        let (x, y) = ((i % w) as f32 / w as f32, (i / w) as f32 / h as f32);
        let soft = ((x * 5.0 + y * 2.0).sin() + (y * 6.0 - x * 3.0).cos()) * 0.25 + 0.5;
        let (from, to_) = if dark { ([22.0, 26.0, 38.0], [84.0, 74.0, 96.0]) } else { ([186.0, 200.0, 214.0], [240.0, 232.0, 222.0]) };
        for (k, s) in [16, 8, 0].iter().enumerate() {
            let back = from[k] + (to_[k] - from[k]) * soft;
            to[k] = ((c >> s & 255) as f32 + back * (255 - (c >> 24)) as f32 / 255.0).min(255.0) as u8;
        }
    }
    let img = image::RgbImage::from_raw(w as u32, h as u32, rgb).unwrap();
    let mut f = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut f, 94).encode_image(&img).unwrap();
    std::fs::write(file, f).unwrap();
}

fn model(id: &str, name: &str, note: &str) -> Model {
    Model { id: id.into(), name: name.into(), note: note.into(), efforts: None, sees: true }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let scale: f32 = args[2].parse().unwrap();
    let small = args.get(3).is_some_and(|a| a == "small");
    for look in [Look::Dark, Look::Light] {
        paint(&args[1], scale, small, look);
    }
}

fn paint(folder: &str, scale: f32, small: bool, look: Look) {
    let dark = look == Look::Dark;
    let save = |b: &mut Board, name: &str| {
        b.lay();
        for _ in 0..90 {
            b.go_on(0.03);
        }
        let (w, h) = b.points();
        let mut out = vec![0u32; w * h];
        let start = std::time::Instant::now();
        b.paint(&mut out, w).unwrap();
        println!("{name}: {w} x {h}, {:.1} ms", start.elapsed().as_secs_f32() * 1000.0);
        save(&format!("{folder}/{}-{name}.jpg", look.id()), (w, h), &out, dark);
    };
    let room = if small { (740.0, 480.0) } else { (1920.0, 1032.0) };
    let claude = Mind { effort: "low".into(), ..Mind::new(Company::Claude) };
    let mut b = Board::new(scale, room, claude.clone()).unwrap();
    b.set_look(look);
    b.switches = [true, true, false];
    b.hotkey = "Ctrl+Shift+Space".into();
    b.notes = ["You live in Lisbon.", "You like short answers, and no questions that are not needed.", "The folder \u{201C}Scans\u{201D} on drive D has the papers for the taxes, and everything from the bank goes there as well, sorted by year and month."].map(String::from).to_vec();
    b.microphones = [("", "The best one (Headset (Headphones))"), ("a", "Headset (Headphones)"), ("b", "Microphone Array (Realtek(R) Audio)")].map(|(a, b)| (a.to_string(), b.to_string())).to_vec();
    b.welcome = true;
    b.hover = Some(Act::Company(Company::Claude));
    save(&mut b, "01-hello");
    b.hover = None;
    b.sheet = true;
    first_plan(&mut b, &save);
    b.view = Mind::new(Company::OpenAi);
    b.field = Some(Field::Key);
    save(&mut b, "02-key");
    b.typed[Field::Key as usize] = "sk-proj-0123456789012345678901234567890123456789012345678901234567890123456789".into();
    b.caret = (78, 78);
    b.page_mut(Company::OpenAi).news = News::Busy("Checking the key\u{2026}".into());
    save(&mut b, "02-key-checks");
    b.page_mut(Company::OpenAi).news = News::Bad("There is no credit left at OpenAI. Sign in with your ChatGPT plan instead, or add credit at platform.openai.com, under Billing.".into());
    save(&mut b, "02-key-fails");
    b.page_mut(Company::OpenAi).news = News::Nothing;
    b.typed[Field::Key as usize].clear();
    (b.field, b.caret) = (None, (0, 0));
    b.page_mut(Company::Claude).key = Some("\u{2022}\u{2022}\u{2022}\u{2022}x7Qk".into());
    b.view = Mind::new(Company::Claude);
    save(&mut b, "02-key-saved");
    b.page_mut(Company::Claude).key = None;
    b.view = Mind::new(Company::Ollama);
    b.page_mut(Company::Ollama).listed = true;
    b.view.model.clear();
    save(&mut b, "02-ollama");
    b.view = Mind::new(Company::Other);
    save(&mut b, "02-other");
    b.sheet = false;
    b.now = Some(Mind::new(Company::OpenAi));
    save(&mut b, "03-hello-chosen");
    b.go_to_step(1);
    b.packs = [(Pack::Voice, Load::Missing), (Pack::English, Load::Missing), (Pack::Many, Load::Missing), (Pack::Punjabi, Load::Missing)].into();
    save(&mut b, "03-hello-voice");
    b.packs.clear();
    b.go_to_step(2);
    save(&mut b, "03-hello-replies");
    b.go_to_step(3);
    save(&mut b, "03-hello-know");
    b.welcome = false;
    b.now = Some(claude.clone());
    b.view = claude.clone();
    save(&mut b, "04-models");
    b.now = Some(Mind::new(Company::Gemini));
    b.view = Mind::new(Company::Gemini);
    b.hover = Some(Act::Company(Company::Grok));
    save(&mut b, "04-models-gemini");
    (b.now, b.view, b.hover) = (Some(claude.clone()), claude, None);
    b.page_mut(Company::Claude).key = Some("\u{2022}\u{2022}\u{2022}\u{2022}x7Qk".into());
    b.look_closer();
    save(&mut b, "04-claude");
    b.page_mut(Company::Gemini).key = Some("\u{2022}\u{2022}\u{2022}\u{2022}x7Qk".into());
    b.view = Mind::new(Company::OpenAi);
    b.field = Some(Field::Key);
    b.hover = Some(Act::Page);
    save(&mut b, "05-chatgpt-new");
    b.typed[Field::Key as usize] = "sk-proj-0123456789012345678901234567890123456789012345678901234567890123456789".into();
    b.caret = (78, 78);
    b.page_mut(Company::OpenAi).news = News::Busy("Checking the key\u{2026}".into());
    save(&mut b, "06-chatgpt-checks");
    b.page_mut(Company::OpenAi).news = News::Bad("There is no credit left at OpenAI. Sign in with your ChatGPT plan instead, or add credit at platform.openai.com, under Billing.".into());
    b.hover = Some(Act::Use);
    save(&mut b, "07-chatgpt-fails");
    b.field = None;
    b.view = Mind { effort: "high".into(), ..Mind::new(Company::OpenRouter) };
    b.now = Some(b.view.clone());
    let p = b.page_mut(Company::OpenRouter);
    p.key = Some("\u{2022}\u{2022}\u{2022}\u{2022}9f3b".into());
    p.listed = true;
    p.models = ["Anthropic: Claude Sonnet 5.6", "xAI: Grok 4.3", "Google: Gemini Helium", "OpenAI: GPT-6 Sol", "Anthropic: Claude Haiku 5.5", "MoonshotAI: Kimi K3", "Qwen: Qwen3.8 27B", "Meta: Llama 4 Maverick with a very long name that does not fit", "DeepSeek: V4.1 Flash", "Mistral: Large 5", "OpenAI: gpt-oss-120b (free)"]
        .iter().enumerate().map(|(i, n)| Model { sees: i != 8, ..model(&if i == 0 { "anthropic/claude-sonnet-5.6".into() } else { format!("x/{i}") }, n, "$2 / $10") }).collect();
    p.news = News::Good("It works. The first word came after 0.8 seconds.".into());
    b.hover = Some(Act::Model("x/2".into()));
    b.focus = Some(Act::Effort("high".into()));
    b.keyboard = true;
    save(&mut b, "08-openrouter");
    b.keyboard = false;
    b.view = Mind::new(Company::Ollama);
    let p = b.page_mut(Company::Ollama);
    p.listed = true;
    p.models.clear();
    b.view.model.clear();
    save(&mut b, "09-ollama-empty");
    b.page_mut(Company::Ollama).models = vec![model("qwen3.5:4b", "qwen3.5:4b", "3.3 GB"), Model { sees: false, ..model("llama3.2:3b", "llama3.2:3b", "2 GB") }];
    b.view = Mind::new(Company::Ollama).with("qwen3.5:4b");
    save(&mut b, "10-ollama");
    b.view = Mind::new(Company::LmStudio);
    b.page_mut(Company::LmStudio).news = News::Bad("LM Studio is not running. Please start it. In LM Studio, the server is switched on under Developer.".into());
    save(&mut b, "11-lmstudio");
    b.turn(Tab::Voice);
    b.hover = Some(Act::Person(Person::Jarvis));
    save(&mut b, "12-voice");
    b.packs = [(Pack::Many, Load::Runs(0.34)), (Pack::Punjabi, Load::Failed("the server does not answer".into()))].into();
    b.wheel(500.0, 300.0, -99.0);
    save(&mut b, "12-voice-end");
    b.packs.clear();
    b.turn(Tab::Replies);
    b.hover = Some(Act::Replies(Replies::Text));
    save(&mut b, "12-replies");
    b.unfolded = true;
    save(&mut b, "12-replies-open");
    b.turn(Tab::General);
    b.hover = Some(Act::Quit);
    save(&mut b, "13-general");
    b.turn(Tab::Memory);
    b.sure = Some(Act::Note(b.notes[1].clone()));
    b.hover = Some(Act::Note(b.notes[0].clone()));
    save(&mut b, "14-memory");
    b.sure = None;
    let notes = std::mem::take(&mut b.notes);
    save(&mut b, "14-memory-empty");
    b.notes = notes;
    b.turn(Tab::About);
    b.hover = Some(Act::Coffee);
    save(&mut b, "15-about");
    b.hover = None;
    b.turn(Tab::Privacy);
    save(&mut b, "18-privacy");
    b.turn(Tab::Licences);
    b.hover = Some(Act::Part(1));
    save(&mut b, "19-licences");
    b.hover = None;
    b.today = "2026-12-29".into();
    b.set_past(past::read(PAST));
    b.turn(Tab::Past);
    b.unfold(1);
    b.hover = Some(Act::Past(2));
    save(&mut b, "16-history");
    b.set_past(Vec::new());
    save(&mut b, "17-history-empty");

    plan(&mut b, &save);

    for (name, busy, replies) in [("20-menu", false, Replies::Both), ("21-menu-busy", true, Replies::Voice)] {
        let mut m = Menu::new(scale, &Now { can_listen: true, listens: !busy, replies, can_speak: true, busy, hotkey: "Ctrl+Shift+Space".into(), look }).unwrap();
        m.touch(Some(if busy { Act::Quit } else { Act::Open }));
        (0..60).for_each(|_| { m.go_on(0.03); });
        let (w, h) = m.points();
        let mut out = vec![0u32; w * h];
        m.paint(&mut out, w).unwrap();
        self::save(&format!("{folder}/{}-{name}.jpg", look.id()), (w, h), &out, dark);
    }

    // How long a picture takes while something moves.
    let (w, h) = b.points();
    let mut out = vec![0u32; w * h];
    let mut time = |b: &mut Board, what: &str, scrolls: bool| {
        let (mut all, mut most) = (0.0f32, 0.0f32);
        for i in 0..60 {
            if scrolls {
                b.wheel(500.0, 340.0, if i < 30 { -0.3 } else { 0.3 });
            } else if i % 12 == 0 {
                b.turn(if i % 24 == 0 { Tab::General } else { Tab::Replies });
                b.lay();
            }
            b.go_on(0.016);
            let start = std::time::Instant::now();
            b.paint(&mut out, w).unwrap();
            let t = start.elapsed().as_secs_f32() * 1000.0;
            (all, most) = (all + t, most.max(t));
        }
        println!("{what}: {:.1} ms for a picture, {most:.1} ms at most", all / 60.0);
    };
    time(&mut b, "while one page goes over into another", false);
    b.view = Mind::new(Company::OpenRouter);
    b.look_closer();
    b.lay();
    time(&mut b, "while a list moves", true);
}

const LIMIT: &str = "The limit of your ChatGPT plan is reached. You can also use a key, or another AI.";

/// ChatGPT with the user's own plan at the first start.
fn first_plan(b: &mut Board, save: &dyn Fn(&mut Board, &str)) {
    b.view = Mind::new(Company::Plan);
    save(b, "30-first-plan");
    let page = b.page_mut(Company::Plan);
    (page.waits, page.news) = (true, News::Busy("Finish in your browser\u{2026}".into()));
    save(b, "31-first-waits");
    let page = b.page_mut(Company::Plan);
    (page.waits, page.news) = (false, News::Bad("You did not finish signing in. Please try again.".into()));
    save(b, "32-first-fails");
    let page = b.page_mut(Company::Plan);
    (page.account, page.news) = (Some("sam@example.com".into()), News::Busy("Saying hello to GPT-6.2 Sol\u{2026}".into()));
    save(b, "33-first-tries");
    let page = b.page_mut(Company::Plan);
    (page.limit, page.news) = (true, News::Bad(LIMIT.into()));
    save(b, "34-first-limit");
    b.greets = true;
    save(b, "35-first-done");
    b.greets = false;
    *b.page_mut(Company::Plan) = Default::default();
}

/// The same in the settings.
fn plan(b: &mut Board, save: &dyn Fn(&mut Board, &str)) {
    (b.hover, b.now, b.view) = (None, Some(Mind::new(Company::Claude)), Mind::new(Company::Plan));
    *b.page_mut(Company::OpenAi) = Page { models: wingman::models::known(Company::OpenAi), ..Default::default() };
    *b.page_mut(Company::Plan) = Page { models: wingman::models::known(Company::Plan), ..Default::default() };
    b.typed[Field::Key as usize].clear();
    b.look_closer();
    save(b, "40-plan");
    let page = b.page_mut(Company::Plan);
    (page.waits, page.news) = (true, News::Busy("Finish in your browser\u{2026}".into()));
    save(b, "41-plan-waits");
    let page = b.page_mut(Company::Plan);
    (page.waits, page.news) = (false, News::Bad("I could not reach OpenAI. Please check the internet, and then try it once more.".into()));
    save(b, "42-plan-fails");
    let page = b.page_mut(Company::Plan);
    (page.account, page.news) = (Some("sam@example.com".into()), News::Busy("Saying hello to GPT-6.2 Sol\u{2026}".into()));
    save(b, "43-plan-tries");
    b.page_mut(Company::Plan).news = News::Nothing;
    save(b, "44-plan-signed-in");
    (b.now, b.greets) = (Some(b.view.clone()), true);
    b.page_mut(Company::Plan).news = News::Good("It works. The first word came after 0.8 seconds.".into());
    save(b, "45-plan-greets");
    b.greets = false;
    save(b, "46-plan-in-use");
    b.sure = Some(Act::SignOut);
    let page = b.page_mut(Company::Plan);
    (page.limit, page.news) = (true, News::Bad(LIMIT.into()));
    save(b, "47-plan-limit");
    b.sure = None;
    b.view = Mind::new(Company::OpenAi);
    save(b, "48-key-way");
    b.page_mut(Company::OpenAi).key = Some("\u{2022}\u{2022}\u{2022}\u{2022}x7Qk".into());
    save(b, "49-key-saved");
    let page = b.page_mut(Company::Plan);
    (page.limit, page.news) = (false, News::Nothing);
    b.view = b.now.clone().unwrap();
    b.look_at_all();
    save(b, "50-models-plan");
    (b.now, b.view) = (Some(Mind::new(Company::Claude)), Mind::new(Company::Claude));
    save(b, "51-models-signed-in");
    b.turn(Tab::Privacy);
    save(b, "52-privacy");
}

const PAST: &str = "2026-12-22 09:12:01  > how long do I have to boil an egg\n2026-12-22 09:12:03    = Six minutes for a soft one, and nine for a hard one.  [1.4 s]\n\
2026-12-28 17:02:11  > book a table for two at eight\n2026-12-28 17:02:12    - opening https://example.com/tables  [212 ms]\n2026-12-28 17:02:19    ? Shall I send the booking for two people at 20:00?\n2026-12-28 17:02:24    > yes\n2026-12-28 17:02:25    - clicking Send  [61 ms]\n2026-12-28 17:02:26    = Done. The table is booked for eight.  [14.8 s]\n\
2026-12-29 08:30:00    * Your tea is ready.\n\
2026-12-29 18:16:02  > open Paint and draw a house with a tree beside it\n2026-12-29 18:16:03    - starting Paint  [180 ms]\n2026-12-29 18:16:04    - choosing the brush  [40 ms]\n2026-12-29 18:16:06    - drawing 14 lines  [1900 ms]\n2026-12-29 18:16:08    ! no control e93  [3 ms]\n2026-12-29 18:16:11    = Here is your house, with a tree on its right side. I left some room above it, if you want a sun as well.  [9.1 s]\n\
2026-12-29 18:20:40  > what's the weather\n2026-12-29 18:20:41    ! The weather service did not answer.  [4.0 s]\n";
