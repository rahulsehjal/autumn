//! What the user changes about Autumn herself, by a word or in the settings.
use crate::{answer_with, guard, panel, quit, save, settings, ui};
use wingman::company::{Company, Mind, effort_name};
use wingman::store::{Replies, Settings};
use wingman::trouble::{Kind, Trouble};
use wingman::wish::{self, Meant, Wish};
use wingman::{brain, chatgpt, keys, runner};

/// Why nobody thinks at the moment.
pub fn nobody() -> String {
    match ui(|u| Company::from_id(&u.settings.company)).flatten() {
        Some(c) if c.signs_in() => Trouble::new(c, Kind::NoKey, "").say(),
        _ => "Nobody thinks for me yet. Please choose an AI in my settings.".into(),
    }
}

/// Whoever is signed in with ChatGPT. Tests know nobody, or it would be the user.
pub fn signed_in() -> Option<String> {
    if cfg!(test) { None } else { chatgpt::account().map(|a| a.who) }
}

/// What was chosen for this company, if nothing is missing to think with it.
fn ready(s: &Settings, c: Company) -> Option<Mind> {
    let mut mind = s.mind_of(c);
    if c == Company::Here && mind.model.is_empty() && let Some(best) = runner::models().first() {
        mind = mind.with(&best.name);
        mind.sees = best.eyes.is_some();
    }
    let there = match c {
        Company::Here => !mind.model.is_empty() && runner::program().is_some(),
        Company::Other => !mind.address.is_empty(),
        _ if c.signs_in() => signed_in().is_some(),
        _ if c.needs_key() => keys::load(c.id(), "").is_some(),
        _ => !mind.model.is_empty() && s.minds.contains_key(c.id()),
    };
    there.then_some(mind)
}

/// Who thinks at the moment, if somebody does.
pub fn mind() -> Option<Mind> {
    let s = ui(|u| u.settings.clone())?;
    ready(&s, s.mind()?.company)
}

/// From now on, this one thinks. The conversation so far is over then, unless
/// only the effort is another one.
pub fn think_with(mind: &Mind) {
    save(|s| s.set_mind(mind));
    brain::choose(mind);
    ui(|u| u.send(crate::Command::Mind(Box::new(mind.clone()))));
    if !matches!(mind.company, Company::Here | Company::Other) {
        // The model that Autumn has started herself gives its memory back.
        std::thread::spawn(runner::stop);
    }
}

/// "The nine billion one", "the bigger one": another model of the same company,
/// or one that lies on this PC.
fn by_size(name: &str, now: Option<&Mind>) -> Option<Mind> {
    let model = now.map_or("", |m| &m.model);
    let own = now.filter(|m| !m.stays_here()).and_then(|m| {
        let all: Vec<String> = m.company.models().iter().map(|id| id.to_string()).collect();
        wish::of_size(name, &all, model).map(|id| m.clone().with(id))
    });
    own.or_else(|| {
        let files = runner::models();
        let all: Vec<String> = files.iter().map(|m| m.name.clone()).collect();
        let id = wish::of_size(name, &all, model)?;
        let file = files.iter().find(|m| m.name == id).filter(|_| runner::program().is_some())?;
        Some(Mind { sees: file.eyes.is_some(), ..Mind::new(Company::Here).with(id) })
    })
}

/// Do it, and return what to say: what has changed, or why that is not possible.
pub fn grant(w: Wish) -> Result<String, String> {
    let now = mind();
    match w {
        Wish::Settings => {
            settings::show();
            Ok("Here are my settings.".into())
        }
        Wish::Who => now.map(|m| format!("I think with {}.", wish::who(&m))).ok_or_else(nobody),
        Wish::Model(name) => {
            let s = ui(|u| u.settings.clone()).unwrap_or_default();
            if let Some(m) = by_size(&name, now.as_ref()) {
                if now.as_ref().is_some_and(|n| (n.company, &n.model) == (m.company, &m.model)) {
                    return Ok(format!("I do that already. I think with {}.", wish::who(&m)));
                }
                think_with(&m);
                return Ok(format!("Okay. From now on, I think with {}.", wish::who(&m)));
            }
            let meant = wish::meant(&name, now.as_ref(), &|c| ready(&s, c));
            let plans: Vec<Company> = Company::ALL.into_iter().filter(|c| c.signs_in() && s.minds.contains_key(c.id())).collect();
            match wish::without_surprise(meant, &name, now.as_ref(), &plans) {
                Meant::Same => Ok(now.map_or(String::new(), |m| format!("I do that already. I think with {}.", wish::who(&m)))),
                Meant::New(m) => {
                    think_with(&m);
                    Ok(format!("Okay. From now on, I think with {}.", wish::who(&m)))
                }
                Meant::NotYet(c) => {
                    settings::show_company(c);
                    if c.signs_in() {
                        return Err("For ChatGPT, please sign in here. A key works, too.".into());
                    }
                    Err(format!("For {} I need a key first. You can put it in here.", c.name()))
                }
                Meant::Nobody => {
                    settings::show();
                    Err("I don't know which one you mean. You can choose it here.".into())
                }
            }
        }
        Wish::Effort(how) => {
            let Some(mut m) = now else { return Err(nobody()) };
            let Some(effort) = wish::effort(&m, &how) else { return Err(format!("With {}, there is no effort to choose.", m.title())) };
            let name = effort_name(&effort).to_lowercase();
            if m.effort().as_ref() == Some(&effort) {
                return Ok(format!("I use {name} effort already."));
            }
            m.effort = effort;
            think_with(&m);
            Ok(format!("Okay, {name} effort from now on."))
        }
        Wish::Place(spot) => panel::go(spot).map(|_| "Here I am.".into()),
        Wish::Replies(how) => {
            Ok(answer_with(Replies::from_id(how).unwrap_or(Replies::Both)).into())
        }
        Wish::Person(p) => Ok(crate::take_voice(p)),
        Wish::Mood(t) => Ok(crate::take_mood(t)),
        Wish::Tongue(t) => crate::take_tongue(t),
        Wish::Look(how) => {
            save(|s| s.look = how.into());
            Ok("Okay.".into())
        }
        // Nobody should do that by accident, because it sounds like "Close the window".
        Wish::Quit => Ok("Shall I close myself?".into()),
        Wish::Restart => {
            guard::come_back();
            quit();
            Ok(String::new())
        }
    }
}
