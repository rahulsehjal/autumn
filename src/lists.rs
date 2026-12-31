//! Orders about the checklist on the screen that need no model: "make a checklist
//! with milk, bread and eggs", "tick off the milk", "add butter to the list".

use crate::{local, names, pc};

#[derive(Clone, PartialEq, Debug)]
pub enum Rows {
    New { title: String, items: Vec<String> },
    Add(Vec<String>),
    /// These lines, from 1, are done, or not.
    Tick(Vec<usize>, bool),
    Drop(Vec<usize>),
}

/// The end of what somebody says, which changes nothing.
const TAIL: &[&str] = &[" please", " for me", " thanks", " thank you", " now", " on my screen", " on the screen", " on screen", " autumn", " too", " as well", " okay", " ok"];
const LISTS: &[(&str, &str)] = &[
    ("shopping list", "Shopping list"), ("grocery list", "Grocery list"), ("groceries list", "Grocery list"), ("to-do list", "To-do list"), ("to do list", "To-do list"), ("todo list", "To-do list"),
    ("packing list", "Packing list"), ("checklist", "Checklist"), ("check list", "Checklist"), ("list", "List"),
];
const THE_LIST: &[&str] = &["the list", "my list", "this list", "that list", "our list", "the checklist", "my checklist", "the check list", "the shopping list", "my shopping list", "the to-do list", "my to-do list",
    "the to do list", "my to do list", "the grocery list", "my grocery list", "the packing list", "my packing list"];

/// What is wanted, if there can be no doubt. `there` is what the list on the
/// screen says, with what is done. Without a list, only a new one can be meant.
pub fn heard(request: &str, there: &[(String, bool)]) -> Option<Rows> {
    let text = request.replace('\u{2019}', "'");
    let mut text = text.trim().trim_end_matches(['.', '?', '!', ',', ' ']);
    while let Some(end) = TAIL.iter().find(|t| text.len() > t.len() && text.is_char_boundary(text.len() - t.len()) && text[text.len() - t.len()..].eq_ignore_ascii_case(t)) {
        text = text[..text.len() - end.len()].trim_end_matches([',', ' ', '.']);
    }
    let low = text.to_ascii_lowercase();
    let low = local::without_lead(&low);
    // The same words, as they were written.
    let text = text.get(text.len() - low.len()..)?;
    new(low, text).or_else(|| if there.is_empty() { None } else { about(low, text, there) })
}

fn new(low: &str, text: &str) -> Option<Rows> {
    let verb = ["make me ", "make ", "create ", "start ", "write me ", "write ", "give me ", "show me ", "show ", "put up ", "put ", "set up "].iter().find_map(|v| low.strip_prefix(v))?;
    let rest = ["a new ", "a ", "another ", "my ", "up a "].iter().find_map(|a| verb.strip_prefix(a)).unwrap_or(verb);
    let (rest, title) = LISTS.iter().find_map(|(l, title)| Some((rest.strip_prefix(l)?, *title)))?;
    let rest = [" on my screen", " on the screen", " on screen"].iter().find_map(|p| rest.strip_prefix(p)).unwrap_or(rest);
    let rest = [" with the items ", " with items ", " with these things: ", " with ", ": ", " saying ", ", "].iter().find_map(|w| rest.strip_prefix(w))?;
    let items = parts(&text[text.len() - rest.len()..]);
    // "With five things that I need" has to be thought up by somebody.
    const MADE: &[&str] = &["all", "everything", "some", "things", "steps", "ideas", "items", "stuff", "whatever", "my", "what", "your", "the things", "the steps", "random", "something", "tasks", "names", "it", "that", "them"];
    const PLACES: &[&str] = &["word", "notepad", "excel", "document", "file", "doc", "docs", "sheet", "paint", "onenote", "keep", "notes", "email", "mail", "folder", "page"];
    let made = |i: &String| {
        let l = i.to_ascii_lowercase();
        let first = l.split(' ').next().unwrap_or_default();
        MADE.iter().any(|m| l == *m || l.starts_with(&format!("{m} "))) || (pc::as_number(first).is_some() && l.contains(" things")) || l.split(' ').count() > 6
    };
    let elsewhere = items.last().is_some_and(|i| {
        let l = i.to_ascii_lowercase();
        [" in ", " into ", " to "].iter().any(|w| l.rsplit_once(w).is_some_and(|(_, place)| PLACES.contains(&place.rsplit(' ').next().unwrap_or_default())))
    });
    (items.len() > 1 && !items.iter().any(made) && !elsewhere).then(|| Rows::New { title: title.into(), items })
}

fn about(low: &str, text: &str, there: &[(String, bool)]) -> Option<Rows> {
    let list = |end: &[&str]| end.iter().find_map(|e| THE_LIST.iter().find_map(|l| low.strip_suffix(&format!(" {e} {l}"))));
    let all = |words: &str| lines(words, there);
    // "Add butter and jam to the list"
    if let Some(what) = low.strip_prefix("add ").and_then(|_| list(&["to", "on", "in"])).or_else(|| low.strip_prefix("put ").and_then(|_| list(&["on", "to"]))) {
        let items = parts(&text["add ".len()..what.len()]);
        let vague = items.iter().any(|i| matches!(i.to_ascii_lowercase().as_str(), "it" | "this" | "that" | "them" | "these" | "those" | "something" | "one" | "another" | "one more" | "more"));
        return (!items.is_empty() && !vague).then_some(Rows::Add(items));
    }
    if let Some(what) = ["remove ", "delete ", "take ", "drop "].iter().find_map(|v| list(&["from", "off", "out of"])?.strip_prefix(v)) {
        return all(what).map(Rows::Drop);
    }
    let end = [" as done", " as complete", " as completed", " as finished", " as ticked", " done", " off"];
    let tidy = |w: &str| {
        let w = list(&["from", "off", "on", "in"]).filter(|l| l.len() < low.len()).map_or(w.to_string(), |l| l[low.len() - w.len()..].to_string());
        end.iter().find_map(|e| w.strip_suffix(e)).unwrap_or(&w).to_string()
    };
    if let Some(what) = ["untick ", "uncheck ", "un tick "].iter().find_map(|v| low.strip_prefix(v)) {
        return all(&tidy(what)).map(|n| Rows::Tick(n, false));
    }
    if let Some(what) = ["tick off ", "tick ", "check off ", "check ", "cross off ", "cross out ", "cross ", "mark off ", "mark "].iter().find_map(|v| low.strip_prefix(v)) {
        return all(&tidy(what)).map(|n| Rows::Tick(n, true));
    }
    // "I've got the milk", "the bread is done"
    let got = ["i've got ", "i have got ", "i got ", "i have ", "got ", "i'm done with ", "i am done with ", "done with ", "i finished ", "i've finished ", "finished ", "i bought ", "i've bought ", "i did ", "i've done ",
        "i've packed ", "i packed "].iter().find_map(|v| low.strip_prefix(v));
    let is = [" is done", " are done", " is finished", " are finished", " is ready", " done", " is ticked"].iter().find_map(|v| low.strip_suffix(v));
    all(got.or(is)?).map(|n| Rows::Tick(n, true))
}

/// "Milk, bread and eggs" are three.
fn parts(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for part in text.split([',', ';']) {
        let mut rest = part;
        while let Some(i) = rest.to_ascii_lowercase().find(" and ") {
            out.push(rest[..i].to_string());
            rest = &rest[i + 5..];
        }
        out.push(rest.to_string());
    }
    let clean = |s: &String| {
        let s = s.trim().trim_matches(['.', '"', '\'', ':']).trim();
        let and = s.get(..4).filter(|a| a.eq_ignore_ascii_case("and ")).map_or(s, |_| &s[4..]);
        let filler = ["uh ", "um ", "also ", "then "].iter().find(|f| and.get(..f.len()).is_some_and(|a| a.eq_ignore_ascii_case(f))).map_or(and, |f| &and[f.len()..]);
        filler.trim().to_string()
    };
    out.iter().map(clean).filter(|s| !s.is_empty()).collect()
}

/// The lines that are meant, from 1. None if a part of it is no line at all.
fn lines(words: &str, there: &[(String, bool)]) -> Option<Vec<usize>> {
    let bare = |s: &str| ["the ", "a ", "an ", "my ", "some "].iter().find_map(|a| s.strip_prefix(a)).unwrap_or(s).to_string();
    let whole = bare(words.trim());
    if matches!(whole.as_str(), "all" | "everything" | "all of them" | "all of it" | "them all" | "it all" | "whole list" | "whole thing" | "all lines" | "all items" | "every line") {
        return Some((1..=there.len()).collect());
    }
    let one = |s: &str| {
        let s = bare(s);
        let place = s.strip_prefix("number ").or(s.strip_prefix("line ")).or(s.strip_prefix("item ")).and_then(pc::as_number).map(|n| n as usize);
        let named = ["", " one", " line", " item", " thing", " point"].iter().find_map(|end| match s.strip_suffix(end)? {
            "first" => Some(1),
            "second" => Some(2),
            "third" => Some(3),
            "fourth" => Some(4),
            "fifth" => Some(5),
            "last" => Some(there.len()),
            "next" => there.iter().position(|t| !t.1).map(|i| i + 1),
            _ => None,
        });
        if let Some(n) = place.or(named) {
            return (1..=there.len()).contains(&n).then_some(n);
        }
        let rate = |item: &str| {
            let item = bare(&item.to_lowercase());
            let has = |w: &str| item.split(' ').any(|i| i == w);
            // "The party" is enough for "Call Anna about the party".
            let part = s.split(' ').all(|w| has(w)) && s.len() > 2;
            if item == s { 1.0 } else if part { 0.95 } else { names::alike(&s, &item) }
        };
        let mut rated: Vec<(usize, f32)> = there.iter().enumerate().map(|(i, t)| (i + 1, rate(&t.0))).filter(|r| r.1 >= 0.86).collect();
        rated.sort_by(|a, b| b.1.total_cmp(&a.1));
        // Two lines that fit as well are a question.
        (!rated.get(1).is_some_and(|b| b.1 >= rated[0].1)).then(|| rated.first().map(|r| r.0)).flatten()
    };
    // "Bread and butter" may be one line.
    one(&whole).map(|n| vec![n]).or_else(|| parts(&whole).iter().map(|p| one(p)).collect::<Option<Vec<_>>>()).filter(|n| !n.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(items: &[&str]) -> Vec<(String, bool)> {
        items.iter().map(|i| (i.to_string(), false)).collect()
    }

    #[test]
    fn makes_a_list_only_from_what_was_named() {
        let new = |s: &str| match heard(s, &[]) {
            Some(Rows::New { title, items }) => format!("{title}: {}", items.join("|")),
            None => "?".into(),
            other => format!("{other:?}"),
        };
        for (said, is) in [
            ("Make a checklist with milk, bread and eggs", "Checklist: milk|bread|eggs"),
            ("Can you make a shopping list with milk, bread, and eggs please?", "Shopping list: milk|bread|eggs"),
            ("Okay, create a to-do list with call Anna, pay the rent and go to the gym.", "To-do list: call Anna|pay the rent|go to the gym"),
            ("make a checklist on my screen with passport and tickets", "Checklist: passport|tickets"),
            ("write me a list: apples, pears", "List: apples|pears"),
            ("make a checklist for a birthday party", "?"),
            ("make a list of animals and plants", "?"),
            ("make a checklist with five things to do in Paris", "?"),
            ("make a checklist with all the steps and tools", "?"),
            ("make a shopping list with milk and bread in Notepad", "?"),
            ("make a checklist with milk", "?"),
            ("make a list", "?"),
            ("tick off the milk", "?"),
            ("add butter to the list", "?"),
        ] {
            assert_eq!(new(said), is, "{said}");
        }
    }

    #[test]
    fn knows_its_lines() {
        let there = list(&["Milk", "Bread and butter", "Call Anna about the party", "Eggs"]);
        let ticks = |n: &[usize]| Some(Rows::Tick(n.to_vec(), true));
        for (said, is) in [
            ("Tick off the milk", ticks(&[1])), ("Okay, check off milk and eggs please", ticks(&[1, 4])), ("cross the eggs off the list", ticks(&[4])), ("I've got the eggs.", ticks(&[4])),
            ("tick the bread and butter", ticks(&[2])), ("mark the party as done", ticks(&[3])), ("the milk is done", ticks(&[1])), ("tick the second one", ticks(&[2])), ("check the last one", ticks(&[4])),
            ("tick everything", ticks(&[1, 2, 3, 4])), ("tick number three", ticks(&[3])), ("tick the next one", ticks(&[1])), ("Untick the milk", Some(Rows::Tick(vec![1], false))),
            ("remove the eggs from the list", Some(Rows::Drop(vec![4]))), ("take milk off my list", Some(Rows::Drop(vec![1]))),
            ("Add jam to the list", Some(Rows::Add(vec!["jam".into()]))), ("add jam and Greek yoghurt to my shopping list", Some(Rows::Add(vec!["jam".into(), "Greek yoghurt".into()]))),
            ("put honey on the list", Some(Rows::Add(vec!["honey".into()]))),
            ("check the weather", None), ("check my mail", None), ("tick off the honey", None), ("I got a new phone", None), ("add it to the list", None), ("add a new slide", None),
            ("delete the eggs", None), ("remove the page from the document", None), ("what is on the list", None), ("i'm done", None), ("tick number nine", None),
        ] {
            assert_eq!(heard(said, &there), is, "{said}");
        }
        // Two lines that fit are a question.
        assert_eq!(heard("tick the paper", &list(&["Toilet paper", "Printer paper"])), None);
    }
}
