//! Drawings that Autumn knows by heart, and the small scenes that it makes of them.
//! They are kept in stencils.txt; `cargo run --example stencils` paints them.
use crate::draw::{Shape, WIDTH};
use anyhow::{Context, Result, bail};
use std::collections::HashMap;
use std::sync::LazyLock;

type Pos = [f64; 2];

/// A drawing in an area of 1000 by 560.
#[derive(Clone, Debug, PartialEq)]
pub struct Stencil {
    /// What it is, such as "a hut".
    pub name: String,
    pub shapes: Vec<Shape>,
    pub fills: Vec<Fill>,
}

/// Fill the shape around this place with a colour.
#[derive(Clone, Debug, PartialEq)]
pub struct Fill {
    pub colour: String,
    pub at: [f64; 2],
}

/// The height of the area that the drawings are made for.
pub const HEIGHT: f64 = 560.0;
/// Where things stand when there are several.
const GROUND: f64 = 494.0;

/// Where a drawing belongs in a scene. A `Scene` has everything itself.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Place {
    Ground,
    Sky,
    Water,
    Thing,
    Scene,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Mark {
    Always,
    /// Left out next to other things: grass, clouds, a piece of the ground.
    Alone,
    /// Left out when the drawing gets small.
    Fine,
}

/// One drawing of the file.
#[derive(Clone, Debug)]
struct Art {
    /// The first one is its own.
    names: Vec<&'static str>,
    place: Place,
    /// Its height next to other things.
    high: f64,
    /// What it shows besides its coloured parts.
    shows: Vec<&'static str>,
    strokes: Vec<(Shape, Mark)>,
    dabs: Vec<Dab>,
    /// The part that is red in "a red car".
    main: &'static str,
}

/// A place to fill, with the name of the part.
#[derive(Clone, Debug)]
struct Dab {
    part: &'static str,
    colour: &'static str,
    at: Pos,
    alone: bool,
}

static BOOK: LazyLock<Vec<Art>> = LazyLock::new(|| read(include_str!("stencils.txt")).unwrap_or_default());

/// Every name, and what the microphone makes of some of them.
static NAMES: LazyLock<HashMap<&'static str, usize>> = LazyLock::new(|| {
    let mut all: HashMap<_, _> = BOOK.iter().enumerate().flat_map(|(i, a)| a.names.iter().map(move |n| (*n, i))).collect();
    // What it is called itself wins over what others are also called.
    all.extend(BOOK.iter().enumerate().map(|(i, a)| (a.names[0], i)));
    for (heard, name) in MISHEARD {
        if let Some(i) = all.get(name).copied() {
            all.entry(heard).or_insert(i);
        }
    }
    all
});

const MISHEARD: &[(&str, &str)] = &[
    ("hud", "hut"), ("hub", "hut"), ("hutt", "hut"), ("hurt", "hut"), ("hood", "hut"), ("huts", "hut"), ("huds", "hut"), ("hot", "hut"),
    ("can ray", "canary"), ("can array", "canary"), ("can a ray", "canary"), ("can airy", "canary"), ("can ary", "canary"), ("cannery", "canary"),
    ("canari", "canary"), ("kennery", "canary"), ("kanari", "canary"), ("canry", "canary"), ("can re", "canary"), ("can rey", "canary"),
    ("carr", "car"), ("kar", "car"), ("cars", "car"), ("cor", "car"), ("land scape", "landscape"), ("land escape", "landscape"), ("lens cape", "landscape"),
    ("lance cape", "landscape"), ("lands cape", "landscape"), ("landscaping", "landscape"), ("scenary", "landscape"), ("senary", "landscape"),
    ("cenery", "landscape"), ("scenario", "landscape"), ("scene", "landscape"), ("three", "tree"), ("tee", "tree"), ("son", "sun"), ("sunn", "sun"),
    ("plain", "plane"), ("bote", "boat"), ("vote", "boat"), ("hart", "heart"), ("mon", "moon"), ("start", "star"), ("stare", "star"), ("flour", "flower"),
    ("flowr", "flower"), ("burd", "bird"), ("byrd", "bird"), ("rabit", "rabbit"), ("kyte", "kite"), ("i", "eye"), ("dia", "diwali lamp"), ("diyah", "diwali lamp"),
    ("touch mahal", "taj mahal"), ("taj mahel", "taj mahal"), ("eyeful tower", "eiffel tower"), ("eiffle tower", "eiffel tower"), ("how s", "house"),
    ("hows", "house"), ("haus", "house"), ("buter fly", "butterfly"), ("elefant", "elephant"), ("gitar", "guitar"), ("robo", "robot"), ("rowboat", "boat"),
    ("roberts", "robot"), ("cricket pad", "cricket bat"), ("cricket but", "cricket bat"), ("smily", "smiley"), ("aroplane", "plane"), ("air plane", "plane"), ("rickshaw car", "car"),
];

/// Said together with something else, but it changes nothing.
const LOOKS: &[&str] = &[
    "nice", "good", "great", "cool", "simple", "basic", "easy", "cute", "sweet", "proper", "perfect", "happy", "smiling", "funny", "cartoon", "old", "new",
    "modern", "detailed", "realistic", "real", "quick", "rough", "normal", "regular", "typical", "tall", "indian", "traditional", "wooden", "lonely", "friendly",
    "single", "whole", "full", "complete", "tidy", "neat", "clean", "snowy", "snow capped", "snow covered", "high", "you like", "you want", "of your choice",
];
const LIVELY: &[&str] = &[
    "beautiful", "colourful", "coloured", "pretty", "lovely", "gorgeous", "amazing", "wonderful", "stunning", "bright", "awesome", "fantastic", "attractive",
    "multicoloured", "in colour", "in colours", "in full colour", "in bright colours", "in different colours", "with colour", "with colours", "with some colour",
    "with some colours", "with nice colours", "with beautiful colours", "with different colours", "with many colours", "with bright colours", "with full colours",
    "full of colour", "full of colours", "and colour it", "and colour it in", "and colour it too", "and colour it nicely", "and fill it with colour",
    "and fill it with colours", "and fill the colours", "and fill in the colours", "and fill colours", "and fill the colour", "and fill colour", "and fill it",
    "and add colour", "and add colours", "and add some colour", "and add some colours", "and put colours", "and put colour in it", "and make it colourful",
    "and make it beautiful", "colour it", "fill it with colours", "make it colourful",
];
const PLAIN: &[&str] = &[
    "in black and white", "black and white", "without colour", "without colours", "without any colour", "without any colours", "no colour", "no colours",
    "with no colour", "with no colours", "only lines", "only the lines", "only the outline", "only outline", "outline only", "outline of",
];
/// Before a colour that belongs to the thing before it.
const TINT: &[&str] = &[
    "and colour it", "and paint it", "and make it", "and fill it with", "and fill it in", "and fill it", "and colour it in", "and colour it with", "colour it",
    "make it", "paint it", "fill it with", "in the colour", "in colour", "of colour", "with the colour", "with colour", "in", "all in", "that is", "which is",
];
const COLOURS: &[(&str, &str)] = &[
    ("dark red", "Dark red"), ("light red", "Rose"), ("dark blue", "Indigo"), ("navy blue", "Indigo"), ("royal blue", "Indigo"), ("light blue", "Light turquoise"),
    ("sky blue", "Light turquoise"), ("light green", "Lime"), ("dark green", "Green"), ("light yellow", "Light yellow"), ("light grey", "Light gray"),
    ("light gray", "Light gray"), ("dark grey", "Gray"), ("dark gray", "Gray"), ("light purple", "Lavender"), ("light brown", "Brown"), ("dark brown", "Brown"),
    ("blue gray", "Blue-gray"), ("blue grey", "Blue-gray"), ("light pink", "Rose"), ("hot pink", "Rose"), ("light turquoise", "Light turquoise"), ("red", "Red"), ("maroon", "Dark red"),
    ("crimson", "Dark red"), ("orange", "Orange"), ("yellow", "Yellow"), ("gold", "Gold"), ("golden", "Gold"), ("green", "Green"), ("lime", "Lime"), ("blue", "Turquoise"),
    ("navy", "Indigo"), ("indigo", "Indigo"), ("turquoise", "Turquoise"), ("cyan", "Turquoise"), ("aqua", "Turquoise"), ("purple", "Purple"), ("violet", "Purple"),
    ("lavender", "Lavender"), ("pink", "Rose"), ("magenta", "Purple"), ("brown", "Brown"), ("grey", "Gray"), ("gray", "Gray"), ("silver", "Light gray"),
    ("black", "Black"), ("white", "White"), ("beige", "Light yellow"), ("cream", "Light yellow"),
];
const COUNTS: &[(&str, usize)] = &[
    ("a couple of", 2), ("a couple", 2), ("couple of", 2), ("a pair of", 2), ("pair of", 2), ("a few", 3), ("a group of", 4), ("a row of", 4), ("a bunch of", 4), ("lots of", 5),
    ("a lot of", 5), ("one more", 1), ("another", 1), ("a second", 1), ("a third", 1), ("a", 1), ("an", 1), ("one", 1), ("two", 2), ("three", 3), ("four", 4), ("five", 5), ("six", 6), ("seven", 7),
    ("eight", 8), ("nine", 9), ("ten", 10), ("1", 1), ("2", 2), ("3", 3), ("4", 4), ("5", 5), ("6", 6), ("7", 7), ("8", 8), ("9", 9), ("10", 10), ("several", 4), ("many", 5), ("some", 0),
    ("the", 0), ("my", 0), ("our", 0), ("his", 0), ("her", 0), ("its", 0), ("this", 0), ("that", 0),
];
const SIZES: &[(&str, f64)] =
    &[("small", 0.6), ("little", 0.6), ("smaller", 0.6), ("tiny", 0.4), ("mini", 0.45), ("short", 0.7), ("medium", 0.8), ("medium sized", 0.8), ("big", 1.3), ("large", 1.3), ("bigger", 1.3), ("huge", 1.5), ("giant", 1.5)];

/// The drawing that is meant by "a small hut with two trees". None if there is
/// none, or if it cannot do what the user wants.
pub fn find(words: &str) -> Option<Stencil> {
    Wish::hear(words)?.compose()
}

/// The names of all drawings.
pub fn names() -> impl Iterator<Item = &'static str> {
    BOOK.iter().map(|a| a.names[0])
}

// What the user wants

#[derive(Debug)]
struct Wish {
    items: Vec<Item>,
    /// Lines only, or with colours.
    colours: bool,
    /// It is for a page with other things on it.
    guest: bool,
}

/// Where a thing belongs on a page with other things.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Side {
    #[default]
    Any,
    /// Of the thing that is meant.
    Left,
    Right,
    Above,
    /// Of the whole page.
    PageLeft,
    PageRight,
}

/// One more thing for a page where she has drawn something already.
pub struct Guest {
    /// What it is without words such as "next to it".
    pub words: String,
    /// Without a piece of ground, or grass, of its own.
    pub drawing: Stencil,
    /// How high it is beside other things.
    pub high: f64,
    pub sky: bool,
    /// They have said where it belongs: beside this thing, or beside the last one.
    pub asked: bool,
    pub side: Side,
    pub beside: Option<&'static str>,
    /// "Add a cat", "and a cat": only clear while her picture is in front.
    pub loose: bool,
    /// "Put the cat on the left" may be about the cat that is there already.
    pub that_one: Option<&'static str>,
    /// If there are several: a wish for each of them alone.
    pub each: Vec<String>,
}

/// "A tree next to it", or just "a tree", or "two more trees". None for a scene.
pub fn guest(text: &str) -> Option<Guest> {
    let next = text.trim_start().get(..4).is_some_and(|t| t.eq_ignore_ascii_case("now "));
    let text = clean(text);
    let mut all: Vec<&str> = text.split_whitespace().collect();
    let mut w: &[&str] = &all;
    while skip(&mut w, POLITE) || skip(&mut w, &["now", "ok", "okay"]) {}
    let verb = longest(w, ["add", "add in", "put", "put in", "place", "plus", "we need", "it needs", "there should be", "how about"]);
    w = &w[verb.map_or(0, |v| v.0)..];
    // "A cat on the left" says enough by itself.
    let placed = || w.first() != Some(&"the") && (1..w.len()).any(|i| aside(without_after(&w[i..])).is_some());
    let loose = verb.is_some() || (choose(w, COUNTS).is_some() && (next || w.len() < all.len() || placed()));
    if loose && w.ends_with(&["on", "it"]) {
        return None;
    }
    if let Some(before) = w.strip_suffix(&["to", "it"]) && loose && !["next", "close", "near"].contains(before.last()?) {
        w = before;
    }
    let that = loose && w.first() == Some(&"the");
    if loose {
        skip(&mut w, &["in"]);
        all = ["draw"].iter().chain(w).copied().collect();
    }
    // "Two more trees", "some more flowers"
    if let Some(i) = (1..all.len()).find(|i| all[*i] == "more" && (["draw", "few", "some"].contains(&all[i - 1]) || COUNTS.iter().any(|c| c.1 > 1 && c.0 == all[i - 1]))) {
        all.remove(i);
    }
    let w = without_after(&all);
    let hint = (1..w.len()).find_map(|i| Some((i, aside(&w[i..])?)));
    let words = w[..hint.map_or(w.len(), |h| h.0)].join(" ");
    let wish = Wish::hear(&words)?.beside_others();
    // "An arrow to the left" says where it points. The one in the book points to the right.
    if wish.items.iter().any(|i| i.art.names[0] == "arrow") && hint.is_some_and(|h| w[h.0] == "to" && w.ends_with(&["left"])) {
        return None;
    }
    // The moon and a cat do not belong together.
    let sky = wish.items.iter().all(|i| i.art.place == Place::Sky);
    let placed = |words: [&str; 2]| hint.is_some_and(|h| w[h.0..].iter().any(|w| words.contains(w)));
    if wish.items.iter().any(|i| i.art.place == Place::Scene || (i.art.place == Place::Sky) != sky) || placed(if sky { ["bottom", "lower"] } else { ["top", "upper"] }) {
        return None;
    }
    let high = wish.things()?.iter().map(|t| t.0.high * t.1).fold(0.0, f64::max);
    let (side, beside) = hint.map(|h| h.1).unwrap_or_default();
    let that_one = wish.items.first().map(|i| i.art.names[0]).filter(|_| that);
    let number: usize = wish.items.iter().map(|i| i.count.max(1)).sum();
    let simple = wish.items.iter().all(|i| i.size == 1.0 && i.colour.is_none() && i.parts.is_empty() && i.dyed.is_none());
    let end = format!("{} {}", if wish.colours { " in colour" } else { "" }, hint.map_or(String::new(), |h| w[h.0..].join(" ")));
    let alone = |i: &Item| std::iter::repeat_n(format!("draw a {}{end}", i.art.names[0]).trim_end().to_string(), i.count.max(1));
    let each = if number > 1 && simple { wish.items.iter().flat_map(alone).collect() } else { vec![] };
    Some(Guest { words, drawing: wish.compose()?, high, sky, asked: hint.is_some(), side, beside, loose, that_one, each })
}

impl Guest {
    /// It stands beside something, and not only on one side of the page.
    pub fn needs_another(&self) -> bool {
        self.asked && (self.beside.is_some() || matches!(self.side, Side::Any | Side::Left | Side::Right))
    }
}

/// "No, draw a cat", "a dog instead": this, and not what was drawn just now. The
/// wish as a sentence of its own.
pub fn instead(text: &str) -> Option<String> {
    const LEAD: &[&str] = &[
        ",", "wait", "sorry", "and", "but", "hey", "autumn", "i said", "i meant", "i mean", "i wanted", "i want", "i wanted you to", "i want you to", "id like", "i would like", "rather", "make it", "make that", "can you", "could you", "to",
    ];
    let text = clean(text);
    let all: Vec<&str> = text.split_whitespace().collect();
    let mut w: &[&str] = &all;
    let mut no = false;
    loop {
        if skip(&mut w, &["no", "nope", "not that", "not this", "wrong", "thats wrong", "that is wrong"]) {
            no = true;
        } else if !skip(&mut w, LEAD) {
            break;
        }
    }
    // "Not a hut, a cat"
    if w.first() == Some(&"not") {
        w = &w[w.iter().position(|w| [",", "but"].contains(w))? + 1..];
        no = true;
        skip(&mut w, LEAD);
    }
    while let Some((last @ (&"," | &"instead"), before)) = w.split_last() {
        no |= *last == "instead";
        w = before;
    }
    if !no {
        return None;
    }
    let wish = w.join(" ");
    let clear = |s: &str| find(s).is_some() || guest(s).is_some_and(|g| g.asked && !g.loose);
    if clear(&wish) {
        return Some(wish);
    }
    // "A cat", but not "the roof".
    let wish = format!("draw {wish}");
    (choose(w, COUNTS).is_some_and(|c| c.1 > 0) && clear(&wish)).then_some(wish)
}

/// "Next to it", "on the left of the hut".
fn aside(w: &[&str]) -> Option<(Side, Option<&'static str>)> {
    use Side::*;
    const ALONE: &[(&str, Side)] = &[
        ("on the left", PageLeft), ("on the left side", PageLeft), ("to the left", PageLeft), ("on its left", Left), ("to its left", Left), ("on the right", PageRight), ("on the right side", PageRight), ("to the right", PageRight),
        ("on its right", Right), ("to its right", Right), ("by its side", Any), ("at its side", Any), ("on the side", Any), ("in the sky", Above), ("at the top", Above),
        ("in the top left corner", PageLeft), ("at the top left", PageLeft), ("in the top left", PageLeft), ("to the top left corner", PageLeft), ("in the upper left corner", PageLeft),
        ("in the top right corner", PageRight), ("at the top right", PageRight), ("in the top right", PageRight), ("to the top right corner", PageRight), ("in the upper right corner", PageRight),
        ("in the bottom left corner", PageLeft), ("at the bottom left", PageLeft), ("in the lower left corner", PageLeft), ("in the bottom right corner", PageRight), ("at the bottom right", PageRight),
        ("in the lower right corner", PageRight), ("in the left corner", PageLeft), ("in the right corner", PageRight),
    ];
    const OF: &[(&str, Side)] = &[
        ("on the left side of", Left), ("on the left of", Left), ("to the left of", Left), ("left of", Left), ("on the right side of", Right), ("on the right of", Right), ("to the right of", Right), ("right of", Right),
        ("next to", Any), ("right next to", Any), ("beside", Any), ("besides", Any), ("near", Any), ("near to", Any), ("close to", Any), ("by the side of", Any), ("by", Any), ("in front of", Any), ("above", Above), ("over", Above),
    ];
    const IT: &[&str] = &["it", "that", "this", "them", "him", "her", "that one", "this one", "the other one", "the drawing", "the picture", "that drawing", "this drawing"];
    let all = w.join(" ");
    if let Some(a) = ALONE.iter().find(|a| a.0 == all) {
        return Some((a.1, None));
    }
    let (n, side) = OF.iter().filter_map(|(p, s)| starts(w, p).map(|n| (n, *s))).max_by_key(|f| f.0)?;
    let mut rest = &w[n..];
    if IT.contains(&rest.join(" ").as_str()) {
        return Some((side, None));
    }
    skip(&mut rest, &["the", "that", "this", "my", "your"]);
    let (m, i) = named(rest, 1)?;
    (m == rest.len()).then(|| (side, Some(BOOK[i].names[0])))
}

/// All that she has drawn.
pub const EVERYTHING: &str = "everything";

/// "Delete the tree", "erase it": the name of the thing, or none for "it".
pub fn erased(text: &str) -> Option<Option<&'static str>> {
    const PICTURE: &[&str] = &["the drawing", "the picture", "that drawing", "this drawing", "that picture", "this picture"];
    const IT: &[&str] = &["it", "that", "this", "it again", "that again", "the last drawing", "the last one", "the last thing", "what you drew", "the last thing you drew"];
    const LAST: &[&str] = &["it", "that", "this", "the last one", "the last thing"];
    let text = clean(text);
    let all: Vec<&str> = text.split_whitespace().collect();
    let mut w: &[&str] = &all;
    while skip(&mut w, POLITE) {}
    w = without_after(w);
    const ALL: &[&str] = &["everything", "it all", "all of it", "all of that", "the whole thing", "the whole picture", "the whole drawing", "everything you drew", "all the drawings", "all drawings", "everything on the page"];
    if ["start over", "start again", "clear the page", "clear the canvas", "clear the drawing", "clear the picture", "clean the page", "clean the canvas", "clear it", "clear everything"].contains(&w.join(" ").as_str()) {
        return Some(Some(EVERYTHING));
    }
    let (n, verb) = longest(w, ["delete", "remove", "erase", "rub out", "wipe out", "wipe away", "take away", "get rid of", "undo", "take back"])?;
    let mut rest = &w[n..];
    let (what, back) = (rest.join(" "), ["undo", "take back"].contains(&verb));
    if IT.contains(&what.as_str()) || (back && PICTURE.contains(&what.as_str())) {
        // "Undo that" is about whatever was done last.
        return (!back || !LAST.contains(&what.as_str())).then_some(None);
    }
    if ALL.contains(&what.as_str()) || PICTURE.contains(&what.as_str()) {
        return Some(Some(EVERYTHING));
    }
    skip(&mut rest, &["the", "that", "this", "your"]).then_some(())?;
    let (m, i) = named(rest, 1)?;
    (m == rest.len()).then(|| Some(BOOK[i].names[0]))
}

/// "Bring it back", after a drawing was taken away.
pub fn brought_back(text: &str) -> bool {
    let again = text.to_lowercase().contains("again");
    let text = clean(text);
    let all: Vec<&str> = text.split_whitespace().collect();
    let mut w: &[&str] = &all;
    while skip(&mut w, POLITE) {}
    let Some((n, verb)) = longest(without_after(w), ["bring", "bring back", "put", "get", "get back", "i want", "give me", "draw"]) else { return false };
    let rest = without_after(w)[n..].join(" ");
    let what = if verb.ends_with("back") || (verb == "draw" && again) { rest.strip_suffix(" again").unwrap_or(&rest) } else { rest.strip_suffix(" back").unwrap_or_default() };
    ["it", "that", "them", "this", "everything", "it all", "all of it", "the drawing", "the picture", "the drawings", "my drawing", "my picture"].contains(&what)
}

/// Nothing in the drawing of these words stands on the ground: the sun, a bird.
pub fn flies(drawn: &str, guest: bool) -> bool {
    Wish::hear(drawn).map(|w| if guest { w.beside_others() } else { w }).is_some_and(|w| w.items.iter().all(|i| i.art.place == Place::Sky))
}

/// Is this thing in the drawing of these words?
pub fn has(drawn: &str, name: &str) -> bool {
    Wish::hear(drawn).is_some_and(|w| w.items.iter().any(|i| i.art.names[0] == name))
}

/// Is this all that there is in the drawing of these words?
pub fn only(drawn: &str, name: &str) -> bool {
    Wish::hear(drawn).is_some_and(|w| w.items.iter().all(|i| i.art.names[0] == name))
}

/// How large things are in the drawing of these words, and the line on which
/// they stand. None for a scene, which fills the page.
pub fn measure(drawn: &str, guest: bool) -> Option<(f64, f64)> {
    let wish = Wish::hear(drawn)?;
    let things = if guest { wish.beside_others() } else { wish }.things()?;
    if things.iter().any(|t| t.0.place == Place::Scene) {
        return None;
    }
    if let [(look, size)] = things.as_slice() {
        let ([_, t, _, b], [_, _, _, low]) = (look.bounds(false), look.bounds(true));
        let ground = if guest || *size >= 1.0 { b } else { 300.0 + (low - 300.0) * size + (b - low) * size };
        return Some(((b - t) / look.high.max(1.0), ground));
    }
    let (_, unit, ground, _) = arrange(things, guest);
    Some((unit, ground))
}

/// Where this thing stands in the drawing of these words, if there are several.
pub fn spot(drawn: &str, name: &str) -> Option<f64> {
    let things = Wish::hear(drawn)?.things().filter(|t| t.len() > 1 && t.iter().all(|t| t.0.place != Place::Scene))?;
    arrange(things, false).3.iter().find(|s| s.0 == name).map(|s| s.1)
}

#[derive(Debug, Clone)]
struct Item {
    art: &'static Art,
    /// 0 if the user said no number.
    count: usize,
    size: f64,
    /// For the main part, and for others by name.
    colour: Option<&'static str>,
    parts: Vec<(&'static str, &'static str)>,
    /// Only this gets a colour now.
    dyed: Option<Dyed>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Dyed {
    /// It stays as it is.
    Not,
    /// Its usual colours, for the whole of it or for one part.
    Usual(Option<&'static str>),
    /// This part gets a colour that is chosen later.
    Part(&'static str),
}

/// What a name means in a drawing.
#[derive(Debug, PartialEq)]
enum Meant {
    /// The thing itself. Part of it may be called so, too: the river in the
    /// picture of a river.
    Itself(Option<&'static str>),
    Part(&'static str),
}

/// Stands for the colour that is chosen later.
const CHOSEN: &str = "?";

/// New colours for a drawing that is there already: "colour it in", "make the
/// roof blue".
#[derive(Clone, Debug, PartialEq)]
pub struct Dye {
    /// The thing or the part that is meant. Empty for all of it.
    pub name: String,
    /// What Paint calls the colour, and what the user calls it. None for the
    /// usual colours.
    pub colour: Option<(&'static str, String)>,
}

impl Dye {
    /// What the user wants with these words. None if it is something else.
    pub fn hear(text: &str) -> Option<Self> {
        const ALL: &[&str] = &[
            "in colour", "in colours", "in full colour", "in bright colours", "with colour", "with colours", "with some colour", "with some colours", "with nice colours", "with bright colours", "use colour",
            "use colours", "add colour", "add colours", "add some colour", "add some colours", "add colour to it", "add colours to it", "add some colour to it", "add some colours to it", "put colour in it",
            "put colours in it", "put some colour in it", "put some colours in it", "fill it with colour", "fill it with colours", "fill the colour", "fill the colours", "fill in the colour", "fill in the colours",
            "fill in colours", "fill colour", "fill colours", "make it colourful", "make it coloured", "make it in colour", "give it colour", "give it colours", "give it some colour", "give it some colours",
            "make this colourful", "make this picture colourful", "make this drawing colourful", "make the picture colourful", "make the drawing colourful", "make it look colourful", "more colour", "more colours", "add more colour",
            "add more colours", "colours",
        ];
        const IT: &[&str] = &["it", "this", "that", "them", "drawing", "picture", "the drawing", "the picture", "this drawing", "this picture", "the whole thing", "whole thing", "everything", "it all", "all of it", "it nicely"];
        let text = clean(text).replace("more colourful", "colourful");
        let all: Vec<&str> = text.split_whitespace().collect();
        let mut w: &[&str] = &all;
        while skip(&mut w, POLITE) {}
        w = without_after(w);
        let whole = |name: &[&str]| if name.is_empty() || IT.contains(&name.join(" ").as_str()) { String::new() } else { name.join(" ") };
        if ALL.contains(&w.join(" ").as_str()) {
            return Some(Self { name: String::new(), colour: None });
        }
        // "The roof should be blue"
        let should = (1..w.len()).find_map(|i| longest(&w[i..], ["should be", "must be", "has to be", "needs to be"]).map(|(n, _)| (i, i + n)));
        // "Give it a red roof", "add a red roof". What else is added is another thing.
        let wanted;
        let given = longest(w, ["give it a", "give the", "it needs a", "add a", "put a", "i want a", "it should have a", "with a"]).and_then(|(n, verb)| {
            let n = if verb == "give the" { n + 1 + w[n..].iter().skip(1).position(|w| *w == "a")? + 1 } else { n };
            let (m, colour) = tint(&w[n..])?;
            (w.len() == n + m + 1 && named(&w[n + m..], 1).is_none()).then(|| (&w[n + m..], Some((colour, w[n..n + m].join(" ")))))
        });
        if w.first() == Some(&"i") && given.is_none() {
            // "I want the roof red"
            skip(&mut w, &["i want", "i would like", "id like"]);
            if !["it", "the", "its", "this"].contains(w.first()?) {
                return None;
            }
            wanted = ["make"].iter().chain(w).copied().collect::<Vec<_>>();
            w = &wanted;
        }
        let (name, colour) = if let Some(given) = given {
            given
        } else if let Some((i, end)) = should {
            let (n, colour) = tint(&w[end..]).filter(|(n, _)| end + n == w.len())?;
            (&w[..i], Some((colour, w[end..end + n].join(" "))))
        } else {
            let (n, verb) = longest(w, ["make", "paint", "colour", "color in", "colour in", "change", "turn", "fill", "dye"])?;
            w = &w[n..];
            skip(&mut w, &["the colour of"]);
            // The colour is the end of it.
            // "The light yellow" is the light, and not something that is light yellow.
            match (0..w.len()).find_map(|i| tint(&w[i..]).filter(|(n, _)| i + n == w.len() && w[..i] != ["the"]).map(|(_, c)| (i, c))) {
                Some((i, colour)) => {
                    let mut name = &w[..i];
                    while let Some((last, before)) = name.split_last() && ["to", "in", "into", "with", "all", "completely"].contains(last) {
                        name = before;
                    }
                    (name, Some((colour, w[i..].join(" "))))
                }
                // "Paint a house" is a new one.
                None if verb.starts_with("colour") || (verb == "paint" && w.first().is_some_and(|f| ["the", "it", "this", "that"].contains(f))) => (w.strip_suffix(&["in"][..]).unwrap_or(w), None),
                None => return None,
            }
        };
        let mut name = name;
        if name.iter().any(|w| ["and", ",", "or"].contains(w)) {
            return None;
        }
        if !whole(name).is_empty() {
            skip(&mut name, &["the", "its", "his", "her", "their", "my"]);
        }
        let name = whole(name);
        // Nothing that has a name here is so long.
        (name.split(' ').count() <= 3 && !(name.is_empty() && w.is_empty())).then_some(Self { name, colour })
    }

    /// The drawing of these words, with nothing to fill but what gets a colour
    /// now. None if there is no such thing in it.
    pub fn of(&self, drawn: &str, guest: bool) -> Option<Stencil> {
        let mut wish = Wish::hear(drawn)?;
        if guest {
            wish = wish.beside_others();
        }
        wish.colours = true;
        let words: Vec<&str> = self.name.split_whitespace().collect();
        if words.is_empty() {
            if self.colour.is_some() {
                // "Make it blue" says nothing if there are several things.
                let [one] = wish.items.as_mut_slice() else { return None };
                one.dyed = Some(Dyed::Part(one.art.itself()?));
            }
        } else {
            let meant = |i: &Item| {
                Some(match (i.art.meant(&words)?, &self.colour) {
                    (Meant::Itself(_), None) => Dyed::Usual(None),
                    (Meant::Part(p), None) => Dyed::Usual(Some(p)),
                    (Meant::Part(p) | Meant::Itself(Some(p)), _) => Dyed::Part(p),
                    (Meant::Itself(None), _) => Dyed::Part(i.art.itself()?),
                })
            };
            let all: Vec<Option<Dyed>> = wish.items.iter().map(meant).collect();
            if all.iter().all(Option::is_none) {
                return None;
            }
            wish.items.iter_mut().zip(all).for_each(|(i, d)| i.dyed = Some(d.unwrap_or(Dyed::Not)));
        }
        let mut drawing = wish.compose()?;
        if let Some((colour, _)) = &self.colour {
            drawing.fills.iter_mut().filter(|f| f.colour == CHOSEN).for_each(|f| f.colour = (*colour).into());
        }
        (!drawing.fills.is_empty()).then_some(drawing)
    }
}

/// All wishes for colours in a sentence: "make the roof blue and the door green".
/// None if a part of it is something else.
#[derive(Clone, Debug, PartialEq)]
pub struct Dyes(pub Vec<Dye>);

impl Dyes {
    pub fn hear(text: &str) -> Option<Self> {
        if let Some(one) = Dye::hear(text) {
            return Some(Self(vec![one]));
        }
        let text = clean(text);
        let mut all = vec![];
        for part in text.split(" and ").flat_map(|p| p.split(',')).map(str::trim).filter(|p| !p.is_empty()) {
            let more = || Some(format!("make {part}")).filter(|_| !all.is_empty());
            // "Black and white" is one wish, and "red, actually blue" another one.
            all.push(Dye::hear(part).or_else(|| Dye::hear(&more()?).filter(|d| !d.name.is_empty()))?);
        }
        (all.len() > 1).then_some(Self(all))
    }

    /// The drawing of these words with nothing to fill but what gets a colour now.
    pub fn of(&self, drawn: &str, guest: bool) -> Option<Stencil> {
        let mut all = self.0.iter().map(|d| d.of(drawn, guest)).collect::<Option<Vec<_>>>()?.into_iter();
        let mut first = all.next()?;
        first.fills.extend(all.flat_map(|s| s.fills));
        Some(first)
    }

    /// Each of them alone, because they may be about different drawings.
    pub fn each(&self) -> impl Iterator<Item = Self> {
        self.0.iter().map(|d| Self(vec![d.clone()]))
    }

    /// The words of a drawing after it has got these colours, so that it keeps
    /// them when the rest is coloured.
    pub fn add_to(&self, drawn: &str) -> String {
        let main = Wish::hear(drawn).and_then(|w| w.items.first().map(|i| i.art.names[0])).unwrap_or_default();
        let one = |d: &Dye| Some(format!(" and make the {} {}", if d.name.is_empty() { main } else { &d.name }, d.colour.as_ref()?.1));
        let new = format!("{drawn}{}", self.0.iter().filter_map(one).collect::<String>());
        if Wish::hear(&new).is_some() { new } else { drawn.into() }
    }

    /// They want the whole of it in its usual colours, or in one other colour.
    pub fn whole(&self) -> bool {
        self.0.iter().any(|d| d.name.is_empty())
    }

    pub fn usual(&self) -> bool {
        self.0.iter().all(|d| d.colour.is_none())
    }
}

impl std::fmt::Display for Dyes {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let mut verb = String::new();
        for (i, d) in self.0.iter().enumerate() {
            let text = d.to_string();
            let (own, rest) = text.split_once(' ').unwrap_or((&text, ""));
            f.write_str(if i > 0 { " and " } else { "" })?;
            f.write_str(if own == verb { rest } else { &text })?;
            verb = own.into();
        }
        Ok(())
    }
}

/// "And make the roof blue", after the thing itself: the number of words, the
/// name and the colour.
fn dyed_later<'a, 'b>(words: &'b [&'a str]) -> Option<(usize, &'b [&'a str], &'static str)> {
    let (n, _) = longest(words, ["make the", "make its", "paint the", "paint its", "colour the", "colour its", "fill the"])?;
    (1..=3).find_map(|k| {
        let (name, rest) = (words.get(n..n + k)?, &words[n + k..]);
        let to = longest(rest, ["in", "with", "to"]).map_or(0, |t| t.0);
        tint(&rest[to..]).map(|(m, c)| (n + k + to + m, name, c))
    })
}

/// "Colour the hut", "make the roof blue".
impl std::fmt::Display for Dye {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let what = if self.name.is_empty() { "it".to_string() } else { format!("the {}", self.name) };
        match &self.colour {
            Some((_, said)) => write!(f, "make {what} {said}"),
            None => write!(f, "colour {what}"),
        }
    }
}

/// How many words of the phrase are at the start, if all are.
fn starts(words: &[&str], phrase: &str) -> Option<usize> {
    let n = phrase.split(' ').count();
    (words.len() >= n && phrase.split(' ').zip(words).all(|(a, b)| a == *b)).then_some(n)
}

/// The longest phrase that the words start with.
fn longest<'a>(words: &[&str], phrases: impl IntoIterator<Item = &'a str>) -> Option<(usize, &'a str)> {
    phrases.into_iter().filter_map(|p| starts(words, p).map(|n| (n, p))).max_by_key(|m| m.0)
}

/// A colour, also as "red colour".
fn tint(words: &[&str]) -> Option<(usize, &'static str)> {
    choose(words, COLOURS).map(|(n, c)| (n + usize::from(words.get(n).is_some_and(|w| ["colour", "colours", "coloured"].contains(w))), c))
}

fn choose<T: Copy>(words: &[&str], table: &[(&str, T)]) -> Option<(usize, T)> {
    table.iter().filter_map(|(p, v)| starts(words, p).map(|n| (n, *v))).max_by_key(|m| m.0)
}

/// Drop these phrases from the start as long as there are any.
fn skip(words: &mut &[&str], phrases: &[&str]) -> bool {
    let before = words.len();
    while let Some((n, _)) = longest(words, phrases.iter().copied()) {
        *words = &words[n..];
    }
    words.len() < before
}

/// The words of "open paint and", which every wish for a drawing may start with.
fn skip_paint(words: &mut &[&str]) -> bool {
    let mut w = *words;
    if !skip(&mut w, &["open up", "open", "start", "launch", "run", "go to", "go into", "use", "switch to", "in", "on", "with", "using"]) {
        return false;
    }
    skip(&mut w, &["up", "the", "my", "ms", "microsoft", "a", "new"]);
    let found = skip(&mut w, &["paint", "paints", "pane", "pain", "ms paint"]);
    skip(&mut w, &["app", "application", "program", "window"]);
    if found {
        *words = w;
    }
    found
}

/// Said after a wish, or in the middle of it.
const AFTER: &[&str] = &[
    "for me", "for us", "in paint", "on paint", "in ms paint", "in microsoft paint", "in the paint", "in the paint app", "in paint app", "on the paint", "using paint", "with paint",
    "in the canvas", "on the canvas", "on canvas", "on the page", "on this page", "on the paper", "on paper", "there", "here", "in it", "on it", "as well", "too", "thanks", "thank you", ",",
    "to the picture", "to the drawing", "to this picture", "to this drawing", "to the page", "to the scene", "in the picture", "in the drawing", "in this picture", "in this drawing", "into the picture",
    "into the drawing", "on the drawing", "on the picture",
];

/// What is wanted, without the polite words around it: "a hut" for "can you
/// please open paint and draw a hut for me". None if nothing is to be drawn.
fn wanted<'a>(all: &'a [&'a str]) -> Option<&'a [&'a str]> {
    let mut w = all;
    while skip(&mut w, POLITE) || skip_paint(&mut w) {}
    // "Paint. Draw a hut."
    if w.len() > 2 && w[0] == "paint" && w[1..].iter().take(2).any(|w| *w == "draw") {
        w = &w[1 + usize::from(w[1] == ",")..];
    }
    if skip(&mut w, &["draw", "draws", "drawer", "drawl", "drawn", "drawing", "dro", "sketch", "paint", "doodle", "illustrate"]) {
        skip(&mut w, &["me", "us", "for me", "for us", "up", "out", "there", "here", "of", ","]);
    } else if let Some((n, verb)) = longest(w, ["make", "create", "do", "design", "give", "show"]) {
        w = &w[n..];
        skip(&mut w, &["me", "us", "for me", "for us"]);
        // "Make a table" may mean a table in a letter, and "show me a picture" one from the internet.
        let kind = w[picture(w)? - 2];
        if ["give", "show"].contains(&verb) && !["drawing", "sketch", "doodle"].contains(&kind) {
            return None;
        }
    } else {
        return None;
    }
    if let Some(n) = picture(w) {
        // "a colourful picture of a hut" is "colourful a hut"
        let looks: Vec<&str> = w[..n].iter().copied().filter(|x| LIVELY.contains(x)).collect();
        w = if looks.is_empty() { &w[n..] } else { Vec::leak([looks.as_slice(), &w[n..]].concat()) };
    }
    w = without_after(w);
    (!w.is_empty()).then_some(w)
}

/// Without what is only said after a wish.
fn without_after<'a>(mut w: &'a [&'a str]) -> &'a [&'a str] {
    while let Some(n) = AFTER.iter().filter_map(|p| (0..w.len()).rev().find(|i| starts(&w[*i..], p) == Some(w.len() - i)).map(|i| w.len() - i)).max() {
        w = &w[..w.len() - n];
    }
    w
}

/// Said before a wish.
const POLITE: &[&str] = &[
    "can you", "can u", "could you", "would you", "will you", "i want you to", "i want to", "i would like you to", "i would like to", "id like you to", "id like to",
    "i need you to", "lets", "let us", "go ahead", "hey", "hi", "hello", "autumn", "and", "then", ",", "so", "well", "try to", "help me", "help me to", "also", "next", "after that", "to",
    "good ,", "great ,", "nice ,", "cool ,", "perfect ,", "right ,", "lovely ,", "wonderful ,", "beautiful ,", "awesome ,", "amazing ,", "very good ,", "very nice ,", "excellent ,", "brilliant ,", "that looks good ,", "that looks great ,", "looks good ,", "looks great ,", "thats good ,", "thats great ,", "thats nice ,", "well done ,", "no ,", "thanks ,", "thank you ,", "yes", "yeah", "yep", "alright",
    "all right", "ok", "okay", "now", "wait ,", "actually", "oh",
];

/// The words of a sentence, without those that only take time, and with one
/// spelling of "colour".
fn clean(text: &str) -> String {
    let text = text.to_lowercase().replace("colorful", "colourful").replace("colored", "coloured").replace("color", "colour");
    let text: String = text
        .chars()
        .filter(|c| !matches!(c, '\'' | '\u{2019}'))
        .flat_map(|c| match c {
            '&' => " and ".chars().collect::<Vec<_>>(),
            ',' | '.' | ';' | ':' | '!' => " , ".chars().collect(),
            c if c.is_alphanumeric() => vec![c],
            _ => vec![' '],
        })
        .collect();
    const FILLERS: &[&str] = &["uh", "um", "uhm", "umm", "hmm", "er", "erm", "ah", "oh", "please", "kindly", "just", "okay", "ok", "really", "very", "actually", "basically", "simply", "quickly", "now", "again", "maybe"];
    text.split_whitespace().filter(|w| !FILLERS.contains(w)).collect::<Vec<_>>().join(" ")
}

/// The number of words in "a nice picture of".
fn picture(words: &[&str]) -> Option<usize> {
    let at = words.iter().take(6).position(|w| ["picture", "drawing", "sketch", "painting", "image", "pic", "illustration", "doodle", "art"].contains(w))?;
    let known = |w: &&str| ["a", "an", "the", "one", "some"].contains(w) || LOOKS.contains(w) || LIVELY.contains(w) || SIZES.iter().any(|s| s.0 == *w);
    (words[..at].iter().all(|w| known(w)) && words.get(at + 1) == Some(&"of")).then_some(at + 2)
}

impl Wish {
    /// It is for a page with other things on it, and there several birds fly.
    fn beside_others(mut self) -> Self {
        self.guest = true;
        if let Some(gull) = known("gull") {
            self.items.iter_mut().filter(|i| i.art.names[0] == "bird" && i.count != 1 && i.colour.is_none()).for_each(|i| i.art = &BOOK[gull]);
        }
        self
    }

    fn hear(text: &str) -> Option<Self> {
        let text = clean(text);
        let all: Vec<&str> = text.split_whitespace().collect();
        let mut words = wanted(&all)?;
        let (mut items, mut lively, mut plain) = (Vec::<Item>::new(), false, false);
        // What was said about the next thing.
        let (mut count, mut size, mut colour, mut open) = (0, 1.0, None, false);
        // Between two things: is the next one under or over the one before?
        let mut under = None;
        // "A tree with leaves" has them, and "a hut in the village" is a village.
        let (mut with, mut inside) = (false, false);
        // A hot dog is neither a hut nor a dog.
        let mut before = 0;
        while !words.is_empty() {
            let had = items.len();
            let n = if let Some((n, _)) = longest(words, PLAIN.iter().copied()) {
                plain = true;
                n
            } else if let Some((n, colour)) = longest(words, TINT.iter().copied()).and_then(|(n, _)| tint(&words[n..]).map(|(m, c)| (n + m, c))) {
                items.last_mut().filter(|i| i.colour.is_none())?.colour = Some(colour);
                n
            } else if let Some((n, name, c)) = dyed_later(words) {
                let i = items.iter_mut().rev().find(|i| i.art.meant(name).is_some())?;
                match i.art.meant(name)? {
                    Meant::Part(p) | Meant::Itself(Some(p)) => i.parts.push((p, c)),
                    Meant::Itself(None) => {
                        // The latest wish counts.
                        let main = i.art.itself()?;
                        i.parts.retain(|p| p.0 != main);
                        i.colour = Some(c);
                    }
                }
                n
            } else if let Some((n, _)) = longest(words, LIVELY.iter().copied()) {
                lively = true;
                n
            } else if let Some(n) = items.last().and_then(|i| i.art.setting(words)) {
                // Birds in the sky have their wings spread.
                if let (Some(i), Some(gull)) = (items.last_mut().filter(|i| i.art.names[0] == "bird"), known("gull")) {
                    i.art = &BOOK[gull];
                }
                n
            } else if let Some((n, art)) = named(words, 2) {
                items.push(Item::new(art, std::mem::take(&mut count), std::mem::replace(&mut size, 1.0), colour.take(), &words[..n]));
                open = false;
                n
            } else if let Some((n, link)) = longest(words, ["and", ",", "with", "and then", "then", "and draw", "and then draw", "then draw", "and also draw", "and add", "and also", "plus", "along with", "together with", "as well as", "next to", "beside", "besides", "near", "near to", "close to", "by", "behind", "in front of", "also", "that has", "which has", "having", "has"]) {
                with = ["with", "that has", "which has", "having", "has"].contains(&link);
                // "A hut and a tree next to it"
                if ["next to", "beside", "near", "close to", "by"].contains(&link) && items.len() > 1 && words[n..] == ["it"] {
                    break;
                }
                if ["next to", "beside", "besides", "near", "near to", "close to", "behind", "in front of"].contains(&link) && is_there(&words[n..]) {
                    return None;
                }
                n
            } else if let Some(n) = AFTER.iter().filter_map(|p| starts(words, p)).max().filter(|_| !items.is_empty() && !open) {
                n
            } else if let Some((n, _)) = longest(words, ["at", "in", "on", "inside", "over", "across"]).filter(|_| !items.is_empty() && !open && !on_top(&items)) {
                inside = true;
                n
            } else if let Some((n, up)) = choose(words, &[("under", true), ("below", true), ("beneath", true), ("underneath", true), ("above", false), ("over", false), ("on top of", false)]) {
                // Only things in the sky are above the others anyway.
                if is_there(&words[n..]) || (!up && items.last()?.art.place != Place::Sky) {
                    return None;
                }
                under = up.then_some(items.len());
                n
            } else if let Some((n, c)) = tint(words) {
                if colour.replace(c).is_some() {
                    return None;
                }
                open = true;
                n
            } else if let Some((n, c)) = choose(words, COUNTS).filter(|_| count != 1 || words[0] != "three") {
                (count, open) = (if c > 0 { c } else { count }, true);
                n
            } else if let Some((n, s)) = choose(words, SIZES) {
                (size, open) = (s, true);
                n
            } else if let Some((n, _)) = longest(words, LOOKS.iter().copied()) {
                n
            } else if let Some((n, art)) = named(words, 1).filter(|_| !with || items.last().and_then(|i| i.art.part(words[0])).is_none()) {
                items.push(Item::new(art, std::mem::take(&mut count), std::mem::replace(&mut size, 1.0), colour.take(), &words[..n]));
                open = false;
                n
            } else if let Some(part) = items.last().and_then(|i| i.art.part(words[0])) {
                // "with a red roof"
                let i = items.last_mut()?;
                match (colour.take(), i.art.dabs.iter().any(|d| d.part == part)) {
                    (Some(c), true) => i.parts.push((part, c)),
                    (Some(_), false) => return None,
                    (None, _) => {}
                }
                (count, size, open) = (0, 1.0, false);
                1
            } else {
                return None;
            };
            words = &words[n..];
            if items.len() > had && before > 0 {
                return None;
            }
            before = items.len() - had;
            if under.is_some_and(|i| items.len() > i) {
                let i = &items[under.take()?];
                if i.art.place != Place::Sky && i.art.high < 300.0 {
                    return None;
                }
            }
        }
        if open || items.is_empty() || under.is_some() || (inside && items.iter().all(|i| i.art.place != Place::Scene)) {
            return None;
        }
        // Birds next to other things are in the air.
        if let Some(gull) = known("gull").filter(|_| items.len() > 1) {
            items.iter_mut().filter(|i| i.art.names[0] == "bird" && i.count != 1 && i.colour.is_none()).for_each(|i| i.art = &BOOK[gull]);
        }
        // A thing without coloured parts cannot have a colour.
        if items.iter().any(|i| i.colour.is_some() && i.art.dabs.is_empty()) {
            return None;
        }
        let colours = !plain && (lively || items.iter().any(|i| i.colour.is_some() || !i.parts.is_empty()));
        Some(Self { items, colours, guest: false })
    }
}

/// "Next to the tree" means one that is on the page already. But there is only
/// one sun.
fn is_there(words: &[&str]) -> bool {
    const ONLY_ONE: &[&str] = &["sun", "moon", "sky", "stars", "clouds", "sea", "ocean", "river", "lake", "road", "beach", "water", "grass", "mountains"];
    words.first().is_some_and(|w| ["the", "that", "this", "my"].contains(w)) && !words.iter().skip(1).take(2).any(|w| ONLY_ONE.contains(w))
}

/// Things in the sky may be over others.
fn on_top(items: &[Item]) -> bool {
    items.last().is_some_and(|i| i.art.place == Place::Sky)
}

/// The drawing that is called so.
fn known(name: &str) -> Option<usize> {
    NAMES.get(name).copied()
}

/// The drawing whose name starts here, with at least this many words.
fn named(words: &[&str], least: usize) -> Option<(usize, usize)> {
    if words.is_empty() {
        return None;
    }
    let most = words.len().min(5);
    let exact = (least..=most).rev().find_map(|n| {
        let name = words[..n].join(" ");
        // "draw something nice"
        let name = if ["something", "anything"].contains(&name.as_str()) { "landscape" } else { &name };
        known(name).map(|i| (n, i))
    });
    // Long names are found in spite of a wrong letter: "butter fly", "elephent".
    exact.or_else(|| {
        // "Light blue car" is no light bulb.
        if choose(words, COUNTS).is_some() || choose(words, COLOURS).is_some() || words[0].len() < 3 || known(words[0]).is_some() {
            return None;
        }
        let like = |n: usize, name: &str| crate::names::alike(&words[..n].concat(), name);
        (least..=most.min(3)).rev().find_map(|n| {
            let close = |name: &str| {
                let long = name.chars().filter(|c| *c != ' ').count();
                // Every word must make it better: "in" does not belong to "butterfly in".
                long >= 7 && name.as_bytes()[0] == words[0].as_bytes()[0] && like(n, name) >= if long >= 9 { 0.77 } else { 0.85 } && (n == 1 || like(n, name) > like(n - 1, name))
            };
            BOOK.iter().position(|a| a.names.iter().any(|x| close(x))).map(|i| (n, i))
        })
    })
}

impl Item {
    fn new(art: usize, count: usize, size: f64, colour: Option<&'static str>, name: &[&str]) -> Self {
        let art = &BOOK[art];
        let name = name.join(" ");
        let plural = art.names.iter().any(|one| {
            let many = plural(one);
            many == name && many != *one
        });
        // "trees" are three trees, but "mountains" are one drawing.
        let count = if plural && count == 0 && art.place != Place::Scene && art.names[0] != "mountain" { if ["eye", "hand"].contains(&art.names[0]) { 2 } else { 3 } } else { count };
        Self { art, count, size, colour, parts: vec![], dyed: None }
    }
}

fn plural(one: &str) -> String {
    let (start, last) = one.rsplit_once(' ').map_or(("", one), |(a, b)| (a, b));
    let last = match last {
        "person" => "people".into(),
        "man" => "men".into(),
        "snowman" => "snowmen".into(),
        "child" => "children".into(),
        "fish" | "scenery" => last.into(),
        "leaf" => "leaves".into(),
        l if l.ends_with('y') && !l.ends_with("ey") && !l.ends_with("oy") && !l.ends_with("ay") => format!("{}ies", &l[..l.len() - 1]),
        l if ["s", "x", "ch", "sh"].iter().any(|e| l.ends_with(e)) => format!("{l}es"),
        l => format!("{l}s"),
    };
    format!("{start} {last}").trim().into()
}

impl Art {
    /// The number of words that only say where such a thing is anyway.
    fn setting(&self, words: &[&str]) -> Option<usize> {
        let phrases: &[&str] = match (self.place, self.names[0]) {
            (_, "cat" | "dog" | "rabbit") => &["sitting", "sitting down", "that is sitting", "on the ground", "on the floor", "on the grass"],
            (_, "boy" | "girl" | "person" | "horse" | "elephant") => &["standing", "standing up", "that is standing", "on the ground", "on the grass"],
            (_, "bird" | "canary" | "butterfly") => &["in the sky", "in sky", "in the air", "flying", "flying in the sky", "flying in the air"],
            (Place::Sky, _) => &["in the sky", "in sky", "up in the sky", "in the air", "in the background", "in the night sky", "flying in the sky", "flying", "in space", "at the top", "on top"],
            (_, "boat" | "ship" | "fish") => &["in the water", "in water", "on the water", "on water", "in the sea", "on the sea", "at sea", "in the ocean", "on the ocean", "in the river", "on the river", "on the lake", "swimming", "on the waves"],
            (Place::Ground, _) => &["on the road", "on a road", "on the street", "on the ground", "on the grass", "on the floor", "on the track", "on the tracks", "on rails", "in the snow", "in snow", "in the garden", "in a garden", "in the background", "in the field", "in a field", "standing"],
            (Place::Scene, _) => &["view", "scene", "picture", "in the background"],
            _ => &[],
        };
        longest(words, phrases.iter().copied()).map(|p| p.0)
    }

    /// What gets the colour if they want the whole thing in another one. The
    /// first part of a scene is only its sky.
    fn itself(&self) -> Option<&'static str> {
        Some(self.main).filter(|m| !m.is_empty() && self.place != Place::Scene)
    }

    /// "The front door", "the river". None if it is not here, or if it is only
    /// one of several: "the left window".
    fn meant(&self, name: &[&str]) -> Option<Meant> {
        const ONE: &[&str] = &["left", "right", "one", "other", "first", "second", "third", "last", "upper", "lower", "top", "bottom", "middle"];
        const ALSO: &[(&str, &str)] = &[("lake", "river"), ("stream", "river"), ("water", "river"), ("water", "sea"), ("ocean", "sea")];
        let (last, before) = name.split_last()?;
        if before.iter().any(|w| ONE.contains(w)) {
            return None;
        }
        let dab = |word: &str| self.part(word).filter(|p| self.dabs.iter().any(|d| d.part == *p));
        let part = dab(last).or_else(|| ALSO.iter().filter(|a| a.0 == *last).find_map(|a| dab(a.1)));
        let called = |words: &[&str]| named(words, 1).filter(|(n, _)| *n == words.len()).map(|(_, i)| BOOK[i].names[0]);
        if called(name).is_some_and(|t| t == self.names[0] || (t == "bird" && self.names[0] == "gull")) {
            return Some(Meant::Itself(part.filter(|_| before.is_empty())));
        }
        // The door of the car is not that of the house.
        let mine = called(before).is_none_or(|o| o == self.names[0] || self.shows.contains(&o));
        part.filter(|_| mine).map(Meant::Part)
    }

    /// The part of the drawing that is called so: "windows".
    fn part(&self, word: &str) -> Option<&'static str> {
        let called = |p: &&'static str| *p == word || plural(p) == word;
        self.dabs.iter().map(|d| d.part).chain(self.shows.iter().copied()).find(|p| !p.is_empty() && called(p))
    }

    /// Does the scene show this already?
    fn has(&self, i: &Item) -> bool {
        i.count <= 1 + usize::from(i.art.high < 100.0) * 2 && i.art.names.iter().any(|n| self.shows.contains(n) || *n == self.names[0]) && i.colour.is_none() && i.parts.is_empty()
    }

    fn bounds(&self, whole: bool) -> [f64; 4] {
        bounds(self.strokes.iter().filter(|s| whole || s.1 != Mark::Alone).map(|s| &s.0))
    }

    /// The colour of a part after the wishes of the user.
    fn tint(&self, d: &Dab, i: &Item) -> &'static str {
        match i.dyed {
            Some(Dyed::Part(p)) if p == d.part => return CHOSEN,
            Some(Dyed::Not | Dyed::Part(_)) => return "White",
            Some(Dyed::Usual(Some(p))) if p != d.part => return "White",
            _ => {}
        }
        i.parts.iter().rev().find(|p| p.0 == d.part).map(|p| p.1).or(i.colour.filter(|_| d.part == self.main)).unwrap_or(d.colour)
    }

    /// Add another drawing that stands here and is so high. It hides what is behind it.
    fn put(&mut self, other: &Art, feet: Pos, high: f64, flip: bool, whole: bool, alone: bool) {
        let [l, t, r, b] = other.bounds(whole);
        let k = high / (b - t).max(1.0);
        let place = |p: Pos| [feet[0] + (p[0] - (l + r) / 2.0) * if flip { -k } else { k }, feet[1] + (p[1] - b) * k];
        for (s, mark) in &other.strokes {
            if (*mark == Mark::Alone && !whole) || (*mark == Mark::Fine && k < 0.45) {
                continue;
            }
            self.strokes.push((moved(s, true, &place), if alone { Mark::Alone } else if *mark == Mark::Fine { Mark::Fine } else { Mark::Always }));
        }
        self.dabs.extend(other.dabs.iter().filter(|d| whole || !d.alone).map(|d| Dab { at: place(d.at), alone, ..d.clone() }));
    }

    /// Hide what is behind the strokes and the colours from here on.
    fn cut(&mut self, from: usize, dabs: usize) {
        let (front, colours) = (self.strokes.split_off(from), self.dabs.split_off(dabs));
        let loops: Vec<Loop> = front.iter().filter_map(|s| Loop::of(&s.0)).collect();
        self.dabs.retain(|d| !loops.iter().any(|l| l.around(d.at)));
        self.dabs.extend(colours);
        self.strokes = self.strokes.drain(..).flat_map(|(s, mark)| hide(s, &loops).into_iter().map(move |s| (s, mark))).chain(front).collect();
    }
}

/// A closed outline and the box around it.
struct Loop([f64; 4], Vec<Pos>);

impl Loop {
    fn of(s: &Shape) -> Option<Self> {
        let mut p = s.path().ok().filter(|p| p.len() > 2)?;
        let long: f64 = p.windows(2).map(|w| far(w[0], w[1])).sum();
        // A trunk that is open at the top hides things as well.
        if far(p[0], p[p.len() - 1]) > long * 0.18 {
            return None;
        }
        p.push(p[0]);
        Some(Self(around(p.iter().copied()), p))
    }

    fn around(&self, [x, y]: Pos) -> bool {
        let Self([l, t, r, b], p) = self;
        let crosses = |w: &&[Pos]| (w[0][1] > y) != (w[1][1] > y) && x < w[0][0] + (w[1][0] - w[0][0]) * (y - w[0][1]) / (w[1][1] - w[0][1]);
        *l < x && x < *r && *t < y && y < *b && p.windows(2).filter(crosses).count() % 2 == 1
    }
}

/// What is left of a stroke behind these outlines.
fn hide(s: Shape, loops: &[Loop]) -> Vec<Shape> {
    let Ok(path) = s.path() else { return vec![s] };
    let mut p = vec![path[0]];
    for w in path.windows(2) {
        let n = (far(w[0], w[1]) / 4.0).ceil().max(1.0);
        p.extend((1..=n as usize).map(|i| between(w[0], w[1], i as f64 / n)));
    }
    let hidden = |p: Pos| loops.iter().any(|l| l.around(p));
    let hid: Vec<bool> = p.iter().map(|p| hidden(*p)).collect();
    if !hid.contains(&true) {
        return vec![s];
    }
    // The last free place on the way from a free one to a hidden one.
    let edge = |mut a: Pos, mut b: Pos| {
        for _ in 0..8 {
            let m = between(a, b, 0.5);
            *(if hidden(m) { &mut b } else { &mut a }) = m;
        }
        a
    };
    let (mut out, mut run) = (vec![], Vec::<Pos>::new());
    for i in 0..p.len() {
        match (hid[i], i > 0 && hid[i - 1]) {
            (true, false) if i > 0 => {
                run.push(edge(p[i - 1], p[i]));
                out.push(std::mem::take(&mut run));
            }
            (true, _) => {}
            (false, true) => run.extend([edge(p[i], p[i - 1]), p[i]]),
            (false, false) => run.push(p[i]),
        }
    }
    out.push(run);
    out.into_iter().filter(|r| r.windows(2).map(|w| far(w[0], w[1])).sum::<f64>() > 3.0).map(Shape::Line).collect()
}

fn bounds<'a>(shapes: impl Iterator<Item = &'a Shape>) -> [f64; 4] {
    around(shapes.flat_map(|s| s.path().unwrap_or_default()))
}

/// The box around these points.
fn around(points: impl Iterator<Item = Pos>) -> [f64; 4] {
    points.fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, p| [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])])
}

fn far(a: Pos, b: Pos) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

fn between(a: Pos, b: Pos, t: f64) -> Pos {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}

fn turned(p: Pos, c: Pos, angle: f64) -> Pos {
    let ((sin, cos), x, y) = (angle.to_radians().sin_cos(), p[0] - c[0], p[1] - c[1]);
    [c[0] + x * cos - y * sin, c[1] + x * sin + y * cos]
}

/// The shape at another place. Boxes and ovals stay what they are if they stay upright.
fn moved(s: &Shape, upright: bool, f: &dyn Fn(Pos) -> Pos) -> Shape {
    let all = |p: &[Pos]| p.iter().map(|p| f(*p)).collect::<Vec<_>>();
    let ends = |&[l, t, r, b]: &[f64; 4]| {
        let (p, q) = (f([l, t]), f([r, b]));
        [p[0].min(q[0]), p[1].min(q[1]), p[0].max(q[0]), p[1].max(q[1])]
    };
    match s {
        Shape::Line(p) => Shape::Line(all(p)),
        Shape::Curve(p) => Shape::Curve(all(p)),
        Shape::Dot(p) => Shape::Dot(f(*p)),
        Shape::Known { of, at } => Shape::Known { of: of.clone(), at: ends(at) },
        Shape::Rect(b) if upright => Shape::Rect(ends(b)),
        Shape::Oval(b) if upright => Shape::Oval(ends(b)),
        Shape::Rect([l, t, r, b]) => Shape::Line(all(&[[*l, *t], [*r, *t], [*r, *b], [*l, *b], [*l, *t]])),
        Shape::Oval([l, t, r, b]) => Shape::Curve(all(&arc([(l + r) / 2.0, (t + b) / 2.0], ((r - l) / 2.0, (b - t) / 2.0), 0.0, 360.0, 12))),
    }
}

fn arc(c: Pos, r: (f64, f64), from: f64, to: f64, n: usize) -> Vec<Pos> {
    let mut p: Vec<Pos> = (0..=n).map(|i| (from + (to - from) * i as f64 / n as f64).to_radians()).map(|a| [c[0] + r.0 * a.cos(), c[1] + r.1 * a.sin()]).collect();
    if to - from == 360.0 {
        p[n] = p[0];
    }
    p
}

// Scenes

impl Wish {
    fn compose(&self) -> Option<Stencil> {
        // "Scenery with mountains and a river", "a hut near the river"
        let scene = |a: &&Art| a.place == Place::Scene && self.items.iter().all(|i| a.has(i) || i.art.names[0] == a.names[0]);
        if self.items.iter().any(|i| i.art.place == Place::Scene) {
            let whole = self.items.iter().map(|i| i.art).find(scene).or_else(|| BOOK.iter().find(scene))?;
            let own = self.items.iter().find(|i| i.art.names[0] == whole.names[0]);
            if own.is_some_and(|i| i.count > 1 || i.colour.is_some()) {
                return None;
            }
            // The wish may be about something that belongs to the scene.
            let look = match self.items.iter().find(|i| i.dyed.is_some_and(|d| d != Dyed::Not)) {
                Some(i) => Art { dabs: whole.dabs.iter().map(|d| Dab { colour: whole.tint(d, i), ..d.clone() }).collect(), ..whole.clone() },
                None => whole.clone(),
            };
            return Some(look.stencil(format!("a {}", whole.names[0]), self.colours));
        }
        let one = |i: &Item| if i.art.names[0] == "rain" { "some" } else if i.art.names[0] == "sun" || i.art.names[0] == "moon" || i.art.names[0].contains(" mahal") || i.art.names[0].contains("tower") { "the" } else if "aeiou".contains(i.art.names[0].chars().next().unwrap_or(' ')) { "an" } else { "a" };
        let said = |i: &Item| match (i.count, i.art.names[0]) {
            (0 | 1, "gull") => "a bird".to_string(),
            (_, "gull") => "birds".to_string(),
            (0 | 1, n) => format!("{} {n}", one(i)),
            (c, n) => format!("{} {}", ["two", "three", "four", "five", "six", "seven", "eight", "nine", "ten"][c.min(10) - 2], plural(n)),
        };
        let name = match self.items.iter().map(said).collect::<Vec<_>>().as_slice() {
            [all @ .., last] if !all.is_empty() => format!("{} and {last}", all.join(", ")),
            only => only.concat(),
        };
        let all = self.things()?;
        if let [(look, size)] = all.as_slice() {
            if self.guest {
                let mut bare = look.clone();
                bare.strokes.retain(|s| s.1 != Mark::Alone);
                bare.dabs.retain(|d| !d.alone);
                return Some(bare.stencil(name, self.colours));
            }
            if *size >= 1.0 {
                return Some(look.stencil(name, self.colours));
            }
            let [l, t, r, b] = look.bounds(true);
            let mut page = Art::empty();
            page.put(look, [500.0 + ((l + r) / 2.0 - 500.0) * size, 300.0 + (b - 300.0) * size], (b - t) * size, false, true, false);
            return Some(page.stencil(name, self.colours));
        }
        Some(arrange(all, self.guest).0.stencil(name, self.colours))
    }

    /// Everything that was asked for, and how large it is among others.
    fn things(&self) -> Option<Vec<(Art, f64)>> {
        let art = |of: &Item| {
            let dabs = of.art.dabs.iter().map(|d| Dab { colour: of.art.tint(d, of), ..d.clone() }).collect();
            Art { dabs, ..of.art.clone() }
        };
        let mut all: Vec<(Art, f64)> = vec![];
        for i in &self.items {
            // No crowds: they would only be a mess.
            if i.count > if i.art.high <= 130.0 { 10 } else { 6 } {
                return None;
            }
            let look = art(i);
            all.extend((0..i.count.max(1)).map(|n| {
                // No two trees are the same, but two cups are.
                let vary = if i.art.place == Place::Thing { 1.0 } else { [1.0, 0.8, 0.92, 0.74, 0.96, 0.84][n % 6] };
                (look.clone(), i.size * vary)
            }));
        }
        (all.len() <= 14).then_some(all)
    }
}

/// Several drawings on one page: things stand side by side on the ground, with
/// the sky above them. With it come their size and the line of the ground, which
/// is not drawn if they are guests.
fn arrange(all: Vec<(Art, f64)>, guests: bool) -> (Art, f64, f64, Vec<(&'static str, f64)>) {
    let (sky, low): (Vec<_>, Vec<_>) = all.into_iter().partition(|a| a.0.place == Place::Sky);
    let lonely = low.is_empty();
    // Nothing on the ground: then they are the picture themselves.
    let (mut sky, row) = if lonely { (vec![], sky) } else { (sky, low) };
    // The large ones choose their place first.
    sky.sort_by(|a, b| (b.0.high * b.1).total_cmp(&(a.0.high * a.1)));
    // The first thing is in the middle, the others go to its sides.
    let mut line = std::collections::VecDeque::new();
    for (i, a) in row.into_iter().enumerate() {
        if i % 2 == 0 && i > 0 { line.push_front(a) } else { line.push_back(a) }
    }
    let turned = |i: usize, art: &Art| i % 2 == 1 && art.names[0] != "star" && !art.names[0].contains("flag");
    // They stand as near to each other as their outlines allow: a flower fits under a tree.
    let form: Vec<Vec<[f64; 2]>> = line.iter().enumerate().map(|(i, a)| sides(&a.0, a.0.high * a.1, turned(i, &a.0))).collect();
    let mut at = vec![0.0; line.len()];
    for i in 1..line.len() {
        let need = |j: usize| at[j] + 26.0 + form[j].iter().zip(&form[i]).map(|(a, b)| a[1] - b[0]).fold(0.0, f64::max);
        at[i] = (0..i).map(need).fold(f64::MIN, f64::max);
    }
    let edge = |side: usize, best: fn(f64, f64) -> f64| at.iter().zip(&form).flat_map(|(x, f)| f.iter().map(move |f| x + f[side])).reduce(best).unwrap_or(0.0);
    let (left, right) = (edge(0, f64::min), edge(1, f64::max));
    let tall = line.iter().map(|a| a.0.high * a.1).fold(1.0, f64::max);
    let above = if sky.is_empty() { 0.0 } else { 140.0 };
    let k = (930.0 / (right - left)).min((GROUND - 26.0 - above) / tall).min(5.0);
    let mut page = Art::empty();
    let ground = line.iter().any(|a| a.0.place == Place::Ground);
    // Everything together is in the middle of the page.
    let base = (280.0 + (tall * k + above) / 2.0 + if ground { 8.0 } else { 0.0 }).min(GROUND);
    if guests {
        // They stand on what is there.
    } else if ground {
        page.strokes.push((Shape::Line(vec![[24.0, base], [976.0, base]]), Mark::Always));
    } else if line.iter().any(|a| a.0.place == Place::Water) {
        for (y, from) in [(base - 12.0, 30.0), (base + 14.0, 90.0)] {
            page.strokes.push((Shape::Curve((0..=16).map(|i| [from + i as f64 * 53.0, y + if i % 2 == 0 { 6.0 } else { -6.0 }]).collect()), Mark::Always));
        }
    }
    // The places that are taken.
    let mut full: Vec<[f64; 4]> = vec![];
    // A rainbow is behind the others if their outlines are closed all around.
    let solid = |a: &(Art, f64)| ["house", "hut", "tree", "pine", "flower", "cat"].contains(&a.0.names[0]);
    if let Some(i) = sky.iter().position(|a| a.0.names[0] == "rainbow").filter(|_| line.iter().all(solid)) {
        page.put(&sky.remove(i).0, [500.0, base - 30.0], (base - 54.0).min(420.0), false, false, false);
        full.push([180.0, 0.0, 820.0, base]);
    }
    for (i, (art, size)) in line.iter().enumerate() {
        let (high, [l, _, r, _]) = (art.high * size * k, art.bounds(false));
        // Things in the sky do not stand in a line.
        let y = if lonely { base + if i % 2 == 0 { -30.0 } else { 30.0 } } else { base };
        let (from, dabs, x) = (page.strokes.len(), page.dabs.len(), 500.0 + (at[i] - (left + right) / 2.0) * k);
        page.put(art, [x, y.min(HEIGHT - 12.0)], high, turned(i, art), false, false);
        page.cut(from, dabs);
        let half = (r - l) / (art.bounds(false)[3] - art.bounds(false)[1]).max(1.0) * high / 2.0;
        full.push([x - half, y - high, x + half, y]);
    }
    // The sky: as large as there is room for it, in a corner if possible.
    for (i, (art, size)) in sky.iter().enumerate() {
        let [l, t, r, b] = art.bounds(false);
        let ratio = (r - l) / (b - t).max(1.0);
        let mut high = (art.high * size * 1.1).min(420.0 / ratio);
        let place = |x: f64, high: f64| {
            let (half, top) = (high * ratio / 2.0, (base - tall * k - above).max(20.0) + [0.0, 18.0, 6.0, 26.0][i % 4]);
            let x = x.clamp(half + 14.0, 986.0 - half);
            [x - half, top, x + half, top + high]
        };
        while high > 24.0 {
            let free = |p: &[f64; 4]| full.iter().all(|f| p[0] > f[2] + 14.0 || p[2] < f[0] - 14.0 || p[1] > f[3] + 14.0 || p[3] < f[1] - 14.0);
            if let Some(p) = [868.0, 140.0, 500.0, 320.0, 680.0, 230.0, 410.0, 590.0, 770.0, 60.0, 950.0].iter().map(|x| place(*x, high)).find(free) {
                page.put(art, [(p[0] + p[2]) / 2.0, p[3]], high, false, false, false);
                full.push(p);
                break;
            }
            high *= 0.88;
        }
    }
    let spots = line.iter().enumerate().map(|(i, a)| (a.0.names[0], 500.0 + (at[i] - (left + right) / 2.0) * k)).collect();
    (page, k, base, spots)
}

/// How far a drawing of this height reaches to the left and right of its
/// middle, for every 12 units from the ground up.
fn sides(art: &Art, high: f64, flip: bool) -> Vec<[f64; 2]> {
    let [l, t, r, b] = art.bounds(false);
    let k = high / (b - t).max(1.0);
    let mut out = vec![[f64::MAX, f64::MIN]; (high / 12.0) as usize + 1];
    for path in art.strokes.iter().filter(|s| s.1 != Mark::Alone).filter_map(|s| s.0.path().ok()) {
        for w in path.windows(2) {
            let n = (far(w[0], w[1]) * k / 6.0).ceil().max(1.0) as usize;
            for p in (0..=n).map(|i| between(w[0], w[1], i as f64 / n as f64)) {
                let (x, row) = ((p[0] - (l + r) / 2.0) * if flip { -k } else { k }, ((b - p[1]) * k / 12.0) as usize);
                let side = &mut out[row.min((high / 12.0) as usize)];
                *side = [side[0].min(x), side[1].max(x)];
            }
        }
    }
    // Where nothing is, nothing is in the way.
    out.into_iter().map(|s| if s[0] > s[1] { [0.0; 2] } else { s }).collect()
}

/// Ends that nearly touch another line do touch it, or paint would run out there.
fn weld(art: &mut Art) {
    const NEAR: f64 = 4.5;
    let boxed = |s: &Shape| s.path().map(|p| (around(p.iter().copied()), p)).unwrap_or_default();
    let mut paths: Vec<([f64; 4], Vec<Pos>)> = art.strokes.iter().map(|s| boxed(&s.0)).collect();
    for i in 0..paths.len() {
        let (Shape::Line(p) | Shape::Curve(p)) = &mut art.strokes[i].0 else { continue };
        for end in [0, p.len() - 1] {
            let old = p[end];
            if p[0] == p[p.len() - 1] {
                break;
            }
            let near = |w: &[Pos]| {
                let (d, e) = ([w[1][0] - w[0][0], w[1][1] - w[0][1]], [old[0] - w[0][0], old[1] - w[0][1]]);
                between(w[0], w[1], ((d[0] * e[0] + d[1] * e[1]) / (d[0] * d[0] + d[1] * d[1]).max(0.001)).clamp(0.0, 1.0))
            };
            let close = |b: &[f64; 4]| old[0] > b[0] - NEAR && old[0] < b[2] + NEAR && old[1] > b[1] - NEAR && old[1] < b[3] + NEAR;
            let best = paths.iter().enumerate().filter(|(j, q)| *j != i && close(&q.0)).flat_map(|(_, q)| q.1.windows(2)).map(near).min_by(|a, b| far(*a, old).total_cmp(&far(*b, old)));
            if let Some(new) = best.filter(|q| far(*q, old) < NEAR) {
                p.iter_mut().filter(|q| **q == old).for_each(|q| *q = new);
            }
        }
        paths[i] = boxed(&art.strokes[i].0);
    }
}

impl Art {
    fn empty() -> Self {
        Self { names: vec![""], place: Place::Scene, high: 0.0, shows: vec![], strokes: vec![], dabs: vec![], main: "" }
    }

    fn stencil(&self, name: String, colours: bool) -> Stencil {
        // White is the paper itself.
        let fills = self.dabs.iter().filter(|d| colours && d.colour != "White").map(|d| Fill { colour: d.colour.into(), at: d.at }).collect();
        Stencil { name, shapes: self.strokes.iter().map(|s| s.0.clone()).collect(), fills }
    }
}

impl Stencil {
    /// Left, top, right, bottom of what is drawn.
    pub fn bounds(&self) -> [f64; 4] {
        bounds(self.shapes.iter())
    }

    /// Where to click to fill the areas when a page unit is this many pixels:
    /// in the widest place of each area, once. Areas that are open or too
    /// narrow are left out, because the paint would run over the whole page.
    pub fn fills_at(&self, scale: f64) -> Vec<Fill> {
        // Nobody knows how thick the brush is. Paint must not run out between
        // thin lines, and it should get everywhere between thick ones.
        let (mut thin, mut thick) = (Map::new(&self.shapes, scale, 2), Map::new(&self.shapes, scale, 6));
        let mut done = vec![];
        self.fills
            .iter()
            .filter_map(|f| {
                let all = thin.area(f.at).filter(|a| !a.open)?;
                let at = match thick.area(f.at).filter(|a| a.room >= 2 * 3) {
                    Some(a) => thick.spot(a.at),
                    None if all.room >= 4 * 3 => thin.spot(all.at),
                    None => return None,
                };
                (!done.contains(&at)).then(|| {
                    done.push(at);
                    Fill { at, ..f.clone() }
                })
            })
            .collect()
    }
}

/// The page in pixels, to see how paint would run.
struct Map {
    scale: f64,
    wide: usize,
    /// The distance to the next line in thirds of a pixel; 0 is a line.
    far: Vec<u16>,
    /// The number of the area that each pixel belongs to, once that is known.
    part: Vec<u16>,
    areas: Vec<Area>,
}

/// What paint would fill at once.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Area {
    /// The pixel with the most room around it, and how much that is.
    at: usize,
    room: u16,
    /// It would run over the whole page.
    open: bool,
}

impl Map {
    /// The lines are drawn with a brush of so many pixels.
    fn new(shapes: &[Shape], scale: f64, brush: usize) -> Self {
        // One pixel of paper around the page, to notice what runs out.
        let (wide, high) = ((WIDTH * scale) as usize + 3, (HEIGHT * scale) as usize + 3);
        let mut far = vec![u16::MAX / 2; wide * high];
        let half = (brush as f64 - 1.0) / 2.0;
        for path in shapes.iter().filter_map(|s| s.path().ok()) {
            for w in path.windows(2) {
                let n = (self::far(w[0], w[1]) * scale * 2.0).ceil().max(1.0);
                for i in 0..=n as usize {
                    let p = between(w[0], w[1], i as f64 / n);
                    let start = |v: f64, most: usize| (v * scale + 1.5 - half).clamp(1.0, (most - brush - 1) as f64) as usize;
                    let (x, y) = (start(p[0], wide), start(p[1], high));
                    for row in y..y + brush {
                        far[row * wide + x..row * wide + x + brush].fill(0);
                    }
                }
            }
        }
        let mut near = |at: usize, from: [(usize, u16); 4]| far[at] = from.iter().map(|(b, d)| far[*b] + d).min().map_or(0, |d| d.min(far[at]));
        for y in 1..high - 1 {
            for x in 1..wide - 1 {
                let at = y * wide + x;
                near(at, [(at - 1, 3), (at - wide, 3), (at - wide - 1, 4), (at - wide + 1, 4)]);
            }
        }
        for y in (1..high - 1).rev() {
            for x in (1..wide - 1).rev() {
                let at = y * wide + x;
                near(at, [(at + 1, 3), (at + wide, 3), (at + wide + 1, 4), (at + wide - 1, 4)]);
            }
        }
        Self { scale, wide, part: vec![0; far.len()], far, areas: vec![] }
    }

    /// The area around this place, None on a line.
    fn area(&mut self, at: Pos) -> Option<Area> {
        let start = (at[1] * self.scale + 1.0) as usize * self.wide + (at[0] * self.scale + 1.0) as usize;
        if *self.far.get(start)? == 0 {
            return None;
        }
        if self.part[start] == 0 {
            let mark = self.areas.len() as u16 + 1;
            let (mut next, mut area) = (vec![start], Area { at: start, room: self.far[start], open: false });
            self.part[start] = mark;
            while let Some(at) = next.pop() {
                if self.far[at] > area.room {
                    area = Area { at, room: self.far[at], ..area };
                }
                let x = at % self.wide;
                if x == 0 || x == self.wide - 1 || at < self.wide || at + self.wide >= self.far.len() {
                    area.open = true;
                    continue;
                }
                for b in [at - 1, at + 1, at - self.wide, at + self.wide] {
                    if self.far[b] > 0 && self.part[b] == 0 {
                        self.part[b] = mark;
                        next.push(b);
                    }
                }
            }
            self.areas.push(area);
        }
        Some(self.areas[self.part[start] as usize - 1])
    }

    /// The middle of a pixel on the page.
    fn spot(&self, at: usize) -> Pos {
        [((at % self.wide) as f64 - 0.5) / self.scale, ((at / self.wide) as f64 - 0.5) / self.scale]
    }
}

// The file

fn read(text: &'static str) -> Result<Vec<Art>> {
    let (mut book, mut groups) = (Vec::<Art>::new(), vec![]);
    for (i, line) in text.lines().enumerate().map(|(i, l)| (i + 1, l.trim())).filter(|(_, l)| !l.is_empty() && !l.starts_with('#')) {
        if let Some(head) = line.strip_prefix('=') {
            book.last_mut().map(weld);
            book.push(title(head).with_context(|| format!("line {i}: {line}"))?);
            continue;
        }
        let mut art = book.pop().context("the file starts without a name")?;
        stroke(&mut art, &book, line, &mut groups).with_context(|| format!("line {i}: {line}"))?;
        book.push(art);
    }
    if !groups.is_empty() {
        bail!("a [ is open");
    }
    book.last_mut().map(weld);
    Ok(book)
}

fn title(head: &'static str) -> Result<Art> {
    let fields: Vec<&str> = head.split('|').map(str::trim).collect();
    let list = |i: usize| fields.get(i).copied().unwrap_or("").split(',').map(str::trim).filter(|n| !n.is_empty());
    let (place, high) = fields.get(2).context("no place")?.split_once(' ').unwrap_or((fields[2], "0"));
    let place = match place {
        "ground" => Place::Ground,
        "sky" => Place::Sky,
        "water" => Place::Water,
        "thing" => Place::Thing,
        "scene" => Place::Scene,
        p => bail!("unknown place {p}"),
    };
    Ok(Art { names: list(0).chain(list(1)).collect(), place, high: high.parse()?, shows: list(3).collect(), strokes: vec![], dabs: vec![], main: "" })
}

fn pair(s: &str) -> Result<Pos> {
    let (x, y) = s.split_once(',').with_context(|| format!("{s} is no place"))?;
    Ok([x.parse()?, y.parse()?])
}

/// One number for a circle, two for an oval.
fn radii(s: &str) -> Result<(f64, f64)> {
    let [x, y] = if s.contains(',') { pair(s)? } else { [s.parse()?; 2] };
    Ok((x, y))
}

fn points(words: &[&str]) -> Result<Vec<Pos>> {
    let mut out: Vec<Pos> = vec![];
    for w in words {
        let p = if *w == "z" { *out.first().context("nothing to close")? } else { pair(w.trim_end_matches('*'))? };
        // A curve has a corner where a point stands twice.
        out.extend(std::iter::repeat_n(p, 1 + usize::from(w.ends_with('*'))));
    }
    Ok(out)
}

/// Add one line of the file to a drawing. The earlier drawings can be used in it.
fn stroke(art: &mut Art, book: &[Art], line: &'static str, groups: &mut Vec<(usize, usize)>) -> Result<()> {
    let (mark, line) = match line.as_bytes()[0] {
        b'~' => (Mark::Alone, &line[1..]),
        b'^' => (Mark::Fine, &line[1..]),
        _ => (Mark::Always, line),
    };
    let words: Vec<&'static str> = line.split_whitespace().collect();
    let (op, a) = words.split_first().context("empty")?;
    let get = |i: usize| a.get(i).copied().context("something is missing");
    let number = |i: usize| -> Result<f64> { Ok(get(i)?.parse()?) };
    let shape = match *op {
        "L" => Shape::Line(points(a)?),
        "C" => Shape::Curve(points(a)?),
        "D" => Shape::Dot(pair(get(0)?)?),
        "O" => {
            let (c, r) = (pair(get(0)?)?, radii(get(1)?)?);
            let oval = Shape::Oval([c[0] - r.0, c[1] - r.1, c[0] + r.0, c[1] + r.1]);
            match a.get(2).map_or(Ok(0.0), |g| g.parse())? {
                0.0 => oval,
                angle => moved(&oval, false, &|p| turned(p, c, angle)),
            }
        }
        "A" => {
            let (from, to) = (number(2)?, number(3)?);
            Shape::Curve(arc(pair(get(0)?)?, radii(get(1)?)?, from, to, ((to - from).abs() / 22.5).ceil().max(3.0) as usize))
        }
        "B" => {
            // A spiral, which the brush makes solid.
            let (c, r) = (pair(get(0)?)?, radii(get(1)?)?);
            let turns = (r.0.max(r.1) / 2.6).max(1.0);
            let n = (turns * 9.0).max(8.0) as usize;
            let at = |k: f64, turn: f64| [c[0] + r.0 * k * (turn * std::f64::consts::TAU).cos(), c[1] + r.1 * k * (turn * std::f64::consts::TAU).sin()];
            let spiral = (0..=n).map(|i| (i as f64 / n as f64).sqrt()).map(|k| at(k, turns * k));
            Shape::Curve(spiral.chain((1..=10).map(|i| at(1.0, turns + i as f64 / 10.0))).collect())
        }
        "R" => {
            let ([l, t], [r, b]) = (pair(get(0)?)?, pair(get(1)?)?);
            match a.get(2).map_or(Ok(0.0), |g| g.parse())? {
                0.0 => Shape::Rect([l, t, r, b]),
                q => {
                    let k: f64 = q * (1.0 - std::f64::consts::FRAC_1_SQRT_2);
                    let mut p = vec![];
                    for (x, y, sx, sy) in [(r, t, -1.0, 1.0), (r, b, -1.0, -1.0), (l, b, 1.0, -1.0), (l, t, 1.0, 1.0)] {
                        let (flat, steep): (Pos, Pos) = ([x + sx * q, y], [x, y + sy * q]);
                        let (first, last) = if sx == sy { (steep, flat) } else { (flat, steep) };
                        p.extend([first, first, [x + sx * k, y + sy * k], last, last]);
                    }
                    p.push(p[0]);
                    Shape::Curve(p)
                }
            }
        }
        "[" => {
            groups.push((art.strokes.len(), art.dabs.len()));
            return Ok(());
        }
        "]" => {
            let (from, dabs) = groups.pop().context("no [ before")?;
            return group(art, from, dabs, a);
        }
        "+" => {
            let other = book.iter().find(|b| b.names[0] == get(0).unwrap_or("").replace('_', " ")).context("not drawn yet")?;
            let (from, dabs) = (art.strokes.len(), art.dabs.len());
            art.put(other, pair(get(1)?)?, number(2)?, a.contains(&"flip"), false, mark == Mark::Alone);
            if groups.is_empty() {
                art.cut(from, dabs);
            }
            return Ok(());
        }
        "F" => {
            let at = a.iter().position(|w| w.contains(',')).context("no place to fill")?;
            let name = line[1..line.find(a[at]).unwrap_or(1)].trim();
            let (part, colour) = name.split_once('=').unwrap_or(("", name));
            if !crate::draw::COLOURS.contains(&colour) {
                bail!("{colour} is not in Paint");
            }
            let (main, part) = (part.starts_with('*'), part.trim_start_matches('*'));
            if main || (art.main.is_empty() && groups.is_empty()) {
                art.main = part;
            }
            for w in &a[at..] {
                art.dabs.push(Dab { part, colour, at: pair(w)?, alone: mark == Mark::Alone });
            }
            return Ok(());
        }
        _ => bail!("unknown stroke"),
    };
    art.strokes.push((shape, mark));
    Ok(())
}

/// Repeat what was drawn since the bracket, with its colours.
fn group(art: &mut Art, from: usize, dabs: usize, a: &[&str]) -> Result<()> {
    let get = |i: usize| a.get(i).copied().context("something is missing");
    let (strokes, fills) = (art.strokes[from..].to_vec(), art.dabs[dabs..].to_vec());
    let mut again = |upright: bool, f: &dyn Fn(Pos) -> Pos| {
        art.strokes.extend(strokes.iter().map(|(s, m)| (moved(s, upright, f), *m)));
        art.dabs.extend(fills.iter().map(|d| Dab { at: f(d.at), ..d.clone() }));
    };
    match get(0)? {
        "mirror" => {
            let x: f64 = get(1)?.parse()?;
            again(true, &|p| [2.0 * x - p[0], p[1]]);
        }
        "spin" => {
            let (c, n) = (pair(get(1)?)?, get(2)?.parse::<usize>()?);
            let step = a.get(3).map_or(Ok(360.0 / n as f64), |s| s.parse())?;
            for i in 1..n {
                again(false, &|p| turned(p, c, step * i as f64));
            }
        }
        "shift" => {
            let ([x, y], n) = (pair(get(1)?)?, get(2)?.parse::<usize>()?);
            for i in 1..n {
                again(true, &|p| [p[0] + x * i as f64, p[1] + y * i as f64]);
            }
        }
        "turn" => {
            let (c, angle) = (pair(get(1)?)?, get(2)?.parse()?);
            again(false, &|p| turned(p, c, angle));
            art.strokes.drain(from..from + strokes.len());
            art.dabs.drain(dabs..dabs + fills.len());
        }
        "front" => art.cut(from, dabs),
        g => bail!("unknown group {g}"),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_more_thing_has_its_place() {
        let hears = |s: &str| guest(s).map(|g| (g.drawing.name.clone(), g.asked, g.side, g.beside));
        for (s, name, side, beside) in [
            ("draw me a tree next to it", "a tree", Side::Any, None), ("Now draw a tree next to it.", "a tree", Side::Any, None), ("draw a cat on the left of the hut please", "a cat", Side::Left, Some("hut")),
            ("draw a dog beside the cat", "a dog", Side::Any, Some("cat")), ("draw a red flower to the right", "a flower", Side::PageRight, None), ("draw the sun above it", "the sun", Side::Above, None),
            ("draw a bird in the sky", "a bird", Side::Above, None), ("draw a tree near the house too", "a tree", Side::Any, Some("house")),
        ] {
            assert_eq!(hears(s), Some((name.into(), true, side, beside)), "{s}");
        }
        assert_eq!(hears("draw a tree"), Some(("a tree".into(), false, Side::Any, None)));
        // Without "draw" it is only clear while her picture is in front.
        for (s, name, that) in [
            ("now add a tree", "a tree", None), ("add two more trees", "two trees", None), ("put a cat next to the hut", "a cat", None), ("and a cat", "a cat", None), ("Put the cat on the left.", "a cat", Some("cat")),
            ("add some clouds", "three clouds", None), ("plus a rainbow", "a rainbow", None), ("and the sun", "the sun", Some("sun")), ("add a tree and a flower next to it", "a tree and a flower", None), ("now a dog please", "a dog", None),
            ("add a tree to the picture", "a tree", None), ("add a dog to it", "a dog", None), ("add a sun to the top right corner", "the sun", None), ("and a second cat", "a cat", None),
        ] {
            let g = guest(s).unwrap_or_else(|| panic!("{s}"));
            assert_eq!((g.drawing.name.as_str(), g.loose, g.that_one), (name, true, that), "{s}");
        }
        let several = guest("draw two more trees next to it").unwrap();
        assert_eq!(several.each, ["draw a tree next to it", "draw a tree next to it"]);
        assert_eq!(guest("add a tree and a flower in colour").unwrap().each, ["draw a tree in colour", "draw a flower in colour"]);
        assert!(guest("draw a tree").unwrap().each.is_empty() && guest("add two red flowers").unwrap().each.is_empty());
        assert!(flies("draw some birds", true) && flies("draw the sun", false) && !flies("draw a bird", true));
        assert!(guest("add some birds").unwrap().each.iter().all(|w| guest(w).is_some_and(|g| g.sky)), "{:?}", guest("add some birds").unwrap().each);
        assert!(!several.loose && several.asked && several.drawing.shapes.len() < find("draw two trees").unwrap().shapes.len());
        assert_eq!(find("draw a hut and a tree next to it").map(|d| d.name), Some("a hut and a tree".into()));
        for s in ["add a comment", "add a new slide", "add a person to the meeting", "put a flag on it", "put a house on the market", "add a red roof", "and then", "add the moon and a cat", "add a cat in the top right corner", "a dog please"] {
            assert!(guest(s).is_none(), "{s}: {:?}", hears(s));
        }
        for s in ["draw a landscape", "draw a line under it", "draw a tree next to the chart of our sales", "next to it", "draw a circle around it"] {
            assert!(hears(s).is_none(), "{s}: {:?}", hears(s));
        }
        // The same lines in the same places, only without the ground.
        let (own, beside) = (find("draw a hut").unwrap(), guest("draw a hut").unwrap().drawing);
        assert!(beside.shapes.len() < own.shapes.len() && beside.shapes.iter().all(|s| own.shapes.contains(s)));
        assert!(Dye::hear("make the roof blue").unwrap().of("draw a hut", true).unwrap().fills.iter().all(|f| f.colour == "Turquoise"));
        for (s, name) in [("delete the tree", Some("tree")), ("erase it", None), ("remove the last thing", None), ("undo everything", Some(EVERYTHING)), ("clear the page please", Some(EVERYTHING)), ("delete everything", Some(EVERYTHING)), ("Remove that, please.", None), ("take away the cat", Some("cat")), ("undo the drawing", None)] {
            assert_eq!(erased(s), Some(name), "{s}");
        }
        for (s, name) in [("delete the drawing", Some(EVERYTHING)), ("Erase the picture, please.", Some(EVERYTHING)), ("take back the drawing", None), ("delete the last drawing", None)] {
            assert_eq!(erased(s), Some(name), "{s}");
        }
        for s in ["bring it back", "Bring everything back, please.", "can you bring back the drawing", "I want it back", "draw it again"] {
            assert!(brought_back(s), "{s}");
        }
        for s in ["bring me back", "go back", "bring the window back", "put it on the left", "draw it", "bring back the tab", "back", "it back"] {
            assert!(!brought_back(s), "{s}");
        }
        for s in ["delete the file", "delete the second paragraph", "remove the tree from the list", "undo", "undo that", "undo the last thing", "take that back", "erase", "delete tree house plans"] {
            assert_eq!(erased(s), None, "{s}");
        }
    }

    #[test]
    fn colours_can_come_later() {
        for s in ["give it a red roof", "add a red roof", "give the hut a red roof", "I want the roof red", "it needs a red roof"] {
            assert_eq!(Dyes::hear(s).map(|d| d.to_string()).as_deref(), Some("make the roof red"), "{s}");
        }
        for s in ["can you make it more colorful", "add more colour please", "make this picture more colourful", "add some colour to the picture"] {
            assert_eq!(Dyes::hear(s).map(|d| d.to_string()).as_deref(), Some("colour it"), "{s}");
        }
        for s in ["I want a coffee", "I want the blue one", "add a red flower", "give the man a red flower", "give it a name", "I want red"] {
            assert!(Dyes::hear(s).is_none(), "{s}: {:?}", Dyes::hear(s).map(|d| d.to_string()));
        }
        let hears = |s: &str| Dye::hear(s).map(|d| (d.name, d.colour.map_or("", |c| c.0)));
        for s in ["In colour, please.", "in color please", "Colour it in", "now color it", "Can you colour it for me?", "add some colours", "make it colorful", "and fill it with colour", "colour the picture", "colour everything"] {
            assert_eq!(hears(s), Some((String::new(), "")), "{s}");
        }
        for (s, name, colour) in [
            ("make the roof blue", "roof", "Turquoise"), ("Paint the door dark green.", "door", "Green"), ("the roof should be yellow", "roof", "Yellow"), ("change the colour of the roof to light blue", "roof", "Light turquoise"),
            ("fill the walls with pink please", "walls", "Rose"), ("colour the cat black", "cat", "Black"), ("make it red", "", "Red"), ("turn the sun orange", "sun", "Orange"), ("colour the cat", "cat", ""), ("colour the dog in", "dog", ""),
        ] {
            assert_eq!(hears(s), Some((name.to_string(), colour)), "{s}");
        }
        for s in ["make it bigger", "colour settings", "draw a red hut", "what colour is it", "make the text in the second paragraph of the letter red", "open paint", "make a red car", "fill in the form", "turn it off", "make", "red"] {
            assert!(hears(s).is_none_or(|(n, c)| c.is_empty() && !n.is_empty()), "{s}: {:?}", hears(s));
        }
        let fills = |drawn: &str, s: &str| Dye::hear(s).unwrap().of(drawn, false).map(|d| d.fills.iter().map(|f| f.colour.clone()).collect::<Vec<_>>());
        let all = find("draw a hut in colour").unwrap();
        assert_eq!(Dye::hear("colour it").unwrap().of("draw a hut", false).unwrap(), all, "it is the same picture");
        assert!(fills("draw a hut", "make the roof blue").unwrap().iter().all(|c| c == "Turquoise"));
        assert!(fills("draw a hut", "make the roof blue").unwrap().len() < all.fills.len());
        assert_eq!(fills("draw a hut", "make the wheel blue"), None);
        // One thing of several, and where it stands in the picture of all.
        let two = "draw a cat and a dog";
        let both = find("draw a cat and a dog in colour").unwrap();
        let cat = Dye::hear("make the cat black").unwrap().of(two, false).unwrap();
        assert!(cat.shapes == both.shapes && !cat.fills.is_empty() && cat.fills.iter().all(|f| f.colour == "Black" && both.fills.iter().any(|b| b.at == f.at)));
        let dog = Dye::hear("colour the dog").unwrap().of(two, false).unwrap();
        assert!(dog.fills.len() > 1 && dog.fills.len() < both.fills.len() && dog.fills.iter().all(|f| both.fills.contains(f)));
        assert_eq!(fills(two, "make it red"), None, "which one?");
        assert!(fills("draw a red car", "make it green").unwrap().iter().all(|c| c == "Green"));
        assert!(fills("draw a landscape", "make the sun red").unwrap().iter().all(|c| c == "Red"));
        for (s, len) in [("make the roof blue and the door green", 2), ("Make the roof blue, the door green, and the walls yellow.", 3), ("colour the cat black and make the dog brown", 2), ("in colour please", 1)] {
            assert_eq!(Dyes::hear(s).unwrap().0.len(), len, "{s}");
        }
        for s in ["make the roof blue and open YouTube", "make a list and buy milk", "make the text bold and red"] {
            assert_eq!(Dyes::hear(s), None, "{s}");
        }
        let three = Dyes::hear("make the roof blue and the door green").unwrap();
        assert_eq!(three.to_string(), "make the roof blue and the door green");
        let hut = three.of("draw a hut", false).unwrap();
        assert!(hut.fills.iter().any(|f| f.colour == "Green") && hut.fills.iter().any(|f| f.colour == "Turquoise") && hut.fills.iter().all(|f| f.colour == "Green" || f.colour == "Turquoise"));
        let drawn = Dyes::hear("make the roof red and the door blue").unwrap().add_to("draw a hut");
        assert_eq!(Dye::hear("colour it").unwrap().of(&drawn, false), find("draw a hut in colour with a red roof and a blue door"), "{drawn}");
        assert_eq!(find("draw a hut and make the roof blue"), find("draw a hut with a blue roof"));
        assert_eq!(find("Draw a hut. Then make the roof blue and make the door green."), find("draw a hut with a blue roof and a green door"));
        assert_eq!((Dye::hear("make the roof blue").unwrap().to_string(), Dye::hear("color it").unwrap().to_string()), ("make the roof blue".into(), "colour it".into()));
    }

    #[test]
    fn something_else_instead() {
        for (s, wish) in [
            ("No, draw a cat.", "draw a cat"), ("No, a cat instead.", "draw a cat"), ("Draw a cat instead.", "draw a cat"), ("Wait, no, draw a dog instead, please.", "draw a dog"), ("No, I meant a cat", "draw a cat"), ("No, I said draw a cat!", "draw a cat"),
            ("Actually, draw a dog instead.", "draw a dog"), ("a dog instead", "draw a dog"), ("Not a hut, a cat.", "draw a cat"), ("No, not a hut, but a cat", "draw a cat"), ("No, two trees", "draw two trees"), ("No, make it a bigger hut", "draw a bigger hut"),
            ("No, draw a cat next to the hut.", "draw a cat next to the hut"), ("No, draw a cat on the left", "draw a cat on the left"),
        ] {
            assert_eq!(instead(s).as_deref(), Some(wish), "{s}");
        }
        for s in ["draw a cat", "No, make it blue", "No, the roof", "No.", "No, thanks", "No, I don't want a cat", "open Chrome instead", "No, open Paint", "No, a red roof", "not now", "no, delete the cat", "Now draw a cat", "instead", "not", "not a cat"] {
            assert_eq!(instead(s), None, "{s}");
        }
        let needs = |s: &str| guest(s).unwrap().needs_another();
        assert!(needs("draw a cat next to it") && needs("draw a cat on the left of the hut") && !needs("draw a cat on the left") && !needs("draw the sun in the sky") && !needs("draw a cat"));
    }

    #[test]
    fn a_colour_finds_its_place() {
        // The parts that get a colour, and which.
        let fills = |drawn: &str, s: &str| {
            let mut all: Vec<String> = Dyes::hear(s)?.of(drawn, false)?.fills.iter().map(|f| f.colour.clone()).collect();
            all.dedup();
            Some(all.join(" "))
        };
        let places = |drawn: &str, s: &str| Dyes::hear(s).and_then(|d| d.of(drawn, false)).map(|d| d.fills.iter().map(|f| f.at).collect::<Vec<_>>());
        let usual = |drawn: &str, colour: &str| find(&format!("{drawn} in colour")).map(|d| d.fills.iter().filter(|f| f.colour == colour).map(|f| f.at).collect::<Vec<_>>());
        // The river in the picture of a river, and not the sky.
        for (drawn, s) in [("draw a river", "make the river blue"), ("draw a lake", "make the lake blue"), ("draw a river", "make the water blue"), ("draw the sea", "make the sea blue"), ("draw the ocean", "make the ocean blue"), ("draw a landscape", "make the river blue")] {
            assert_eq!(fills(drawn, s).as_deref(), Some("Turquoise"), "{s}");
            assert_eq!(places(drawn, s), usual(drawn, "Turquoise"), "{s}");
        }
        // The bridge is brown, and so are the trunks of the trees.
        assert!(places("draw a river", "make the bridge red").is_some_and(|b| b.len() == 1 && usual("draw a river", "Brown").unwrap().contains(&b[0])));
        // A scene has no colour of its own, and one of two windows is for the AI to find.
        for (drawn, s) in [("draw a river", "make it blue"), ("draw a city", "make the city yellow"), ("draw a hut", "make the left window yellow"), ("draw a cat", "make the left eye green"), ("draw a hut", "make one window yellow"), ("draw a house and a car", "make the car door red"), ("draw a hut", "make the chimney red")] {
            assert_eq!(places(drawn, s), None, "{drawn}, {s}");
        }
        for (drawn, s) in [("draw a hut", "make the front door red"), ("draw a hut", "make all windows yellow"), ("draw a house and a car", "make the house roof blue"), ("draw a landscape", "make the hut roof blue"), ("draw a cat", "make it black")] {
            assert!(places(drawn, s).is_some_and(|f| !f.is_empty()), "{drawn}, {s}");
        }
        // Not one colour over the other.
        for s in ["make the cat black and white", "make it red and white", "make the door red, actually blue", "make the door red, dark red"] {
            assert!(Dyes::hear(s).is_none(), "{s}: {:?}", Dyes::hear(s).map(|d| d.to_string()));
        }
        assert_eq!(Dyes::hear("make the roof blue and the door green").map(|d| d.to_string()).as_deref(), Some("make the roof blue and the door green"));
        // "Paint the house" is about the one that is there.
        assert!(["now paint the house", "Paint the house, please.", "paint it"].iter().all(|s| Dyes::hear(s).is_some_and(|d| d.usual())) && Dyes::hear("paint a house").is_none());
        // The latest wish counts, also when the rest is coloured.
        let after = |drawn: &str, wishes: &[&str]| {
            let words = wishes.iter().fold(drawn.to_string(), |words, w| Dyes::hear(w).unwrap().add_to(&words));
            find(&format!("{words} in colour")).unwrap().fills.iter().map(|f| f.colour.clone()).collect::<Vec<_>>()
        };
        let red = |wishes: &[&str]| after("draw a hut", wishes).iter().filter(|c| *c == "Red").count();
        assert!(red(&["make the roof blue", "make the roof red"]) > 0 && red(&["make the roof red", "make the roof blue"]) == 0);
        assert!(red(&["make the front door red"]) > 0 && after("draw a cat", &["make it black", "make it red"]).contains(&"Red".to_string()));
        // An arrow that points to the left is not in the book.
        assert!(guest("draw an arrow to the left").is_none() && find("draw an arrow to the left").is_none() && guest("draw an arrow on the left").is_some());
    }

    /// The name and whether there are colours.
    fn named(words: &str) -> Option<(String, bool)> {
        find(words).map(|s| (s.name, !s.fills.is_empty()))
    }

    #[test]
    fn the_file_is_sound() {
        let book = read(include_str!("stencils.txt")).unwrap();
        assert!(book.len() >= 80, "{}", book.len());
        let mut names = std::collections::HashSet::new();
        for a in &book {
            assert!(a.names.iter().all(|n| names.insert(*n) && *n == n.to_lowercase() && !n.contains(['-', '\''])), "{:?}", a.names);
            assert!(a.dabs.is_empty() || a.dabs.iter().any(|d| d.part == a.main), "{}", a.names[0]);
            assert!(!a.strokes.is_empty() && a.strokes.len() <= 100, "{}: {} strokes", a.names[0], a.strokes.len());
            let b = a.bounds(true);
            assert!(b[0] >= 4.0 && b[1] >= 4.0 && b[2] <= WIDTH - 4.0 && b[3] <= HEIGHT - 4.0, "{} is at {b:?}", a.names[0]);
        }
        for (heard, name) in MISHEARD {
            assert!(known(heard).is_some() && names.contains(name), "{heard}: {name}");
        }
    }

    #[test]
    fn paint_stays_inside_the_lines() {
        let mut wrong = vec![];
        for a in BOOK.iter() {
            let shapes: Vec<Shape> = a.strokes.iter().map(|s| s.0.clone()).collect();
            for scale in [0.5, 1.0, 1.9] {
                let mut thin = Map::new(&shapes, scale, 2);
                let mut thick = (scale == 1.0 && a.place != Place::Scene).then(|| Map::new(&shapes, scale, 6));
                let mut done: Vec<(usize, &str)> = vec![];
                for d in a.dabs.iter().filter(|d| d.colour != "White") {
                    let mut fault = |what: &str| wrong.push(format!("{} at {scale}: {} {:.0?}: {what}", a.names[0], d.colour, d.at));
                    match thin.area(d.at) {
                        Some(area) if area.open => fault("runs out"),
                        // Two colours in one area: a line between them is open.
                        Some(area) if done.iter().any(|(at, c)| *at == area.at && *c != d.colour) => fault("shares its place"),
                        Some(area) => done.push((area.at, d.colour)),
                        None => fault("is on a line"),
                    }
                    if thick.as_mut().is_some_and(|t| !t.area(d.at).is_some_and(|t| t.room >= 6)) {
                        fault("is too narrow");
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    fn drawings_are_found() {
        let mut wrong = vec![];
        for (words, name, colours) in [
            ("draw a hut", "a hut", false),
            ("draw a HUD", "a hut", false),
            ("can you open up uh paint and draw uh small can ray for me", "a canary", false),
            ("Open Paint and draw a small canary for me.", "a canary", false),
            ("draw a carr", "a car", false),
            ("Draw a red car, please.", "a car", true),
            ("draw a car in red", "a car", true),
            ("draw a hut and colour it", "a hut", true),
            ("draw a colorful butterfly", "a butterfly", true),
            ("draw me a beautiful scenery landscape", "a landscape", true),
            ("draw a landscape with mountains, a river and a hut", "a landscape", false),
            ("draw a hut near the river", "a landscape", false),
            ("draw a boat in the sea", "a boat", false),
            ("draw a boat and the sea", "a beach", false),
            ("draw a boat on the water", "a boat", false),
            ("draw two trees", "two trees", false),
            ("draw a house with a tree and the sun", "a house, a tree and the sun", false),
            ("draw a house with a red roof", "a house", true),
            ("draw the sun and the moon", "the sun and the moon", false),
            ("could you make a drawing of an elephant", "an elephant", false),
            ("paint a colourful picture of a flower", "a flower", true),
            ("in paint draw a cat and a dog", "a cat and a dog", false),
            ("draw birds in the sky", "birds", false),
            ("draw a christmas tree with colours", "a christmas tree", true),
            ("draw the taj mahal", "the taj mahal", false),
            ("draw a butter fly", "a butterfly", false),
            ("draw an elephent", "an elephant", false),
            ("draw a rainbow over a house", "a rainbow and a house", false),
            ("draw a cat under a tree", "a cat and a tree", false),
            ("draw three stars and a moon", "three stars and the moon", false),
            ("draw something nice", "a landscape", false),
            ("draw another hut", "a hut", false),
            ("sketch a yellow bird", "a canary", false),
            ("draw a circle", "a circle", false),
            ("draw a hot air balloon", "a hot air balloon", false),
            ("draw a tree with a brown trunk", "a tree", true),
            ("draw a balloon in colour", "a balloon", true),
            ("draw an umbrella with colours", "an umbrella", true),
            ("draw a tree with birds", "a tree and birds", false),
            ("draw a mountain in black and white", "a mountain", false),
            ("draw rain in colour", "some rain", true),
            ("draw a three and the son", "a tree and the sun", false),
            ("draw a heart in red colour", "a heart", true),
            ("Paint. Draw a red color car.", "a car", true),
            ("draw a tree with green leaves", "a tree", true),
            ("draw a hut in the village", "a village", false),
            ("draw a bridge over a river", "a river", false),
            ("draw a sunset at the beach in paint with colours", "a beach", true),
            ("draw a cat sitting", "a cat", false),
            ("draw anything you like", "a landscape", false),
            ("show me a drawing of a cat", "a cat", false),
        ] {
            if named(words) != Some((name.to_string(), colours)) {
                wrong.push(format!("{words}: {:?}", named(words)));
            }
        }
        for words in [
            "", "draw", "draw a", "open paint", "draw a unicorn", "make a table", "create a house", "draw a hut and write my name below it", "draw a cat on a table", "draw a man riding a horse",
            "draw a hut on my screen", "draw a line from left to right", "draw a red", "hut", "what is a hut", "draw a circle around the button", "draw a car with five wheels and wings", "draw a brain",
            "draw a mouse", "draw a planet", "draw a fountain", "draw a plant", "draw twenty trees", "draw a red spider web", "draw a graph of the sales", "open notepad and draw a hut", "draw it bigger",
            "draw a bird under a car", "do not draw a hut", "draw a table with three columns", "draw a floor plan of a house",
            "draw a hut on a hill", "draw an elephant in a car", "draw a hot dog", "draw a house boat", "draw a star fish", "show me a picture of a cat", "give me an image of the taj mahal", "can you show me some art of a dog",
        ] {
            if let Some(s) = named(words) {
                wrong.push(format!("{words}: {s:?} instead of none"));
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    fn wishes_for_colours_are_met() {
        let colours = |words: &str| find(words).unwrap().fills.into_iter().map(|f| f.colour).collect::<Vec<_>>();
        let (red, blue) = (colours("draw a red car"), colours("draw a light blue car"));
        let reds = |all: &[String]| all.iter().filter(|c| *c == "Red").count();
        assert!(reds(&red) > reds(&blue) && red.len() == blue.len(), "{red:?} {blue:?}");
        assert!(colours("draw a purple butterfly").iter().filter(|c| *c == "Purple").count() >= 4);
        let roof = colours("draw a hut with a green roof");
        assert!(roof.contains(&"Green".into()) && !roof.contains(&"Gold".into()), "{roof:?}");
        assert!(colours("draw a colourful cat and a red car").len() > 6);
        assert!(colours("draw a beautiful house in black and white").is_empty());
    }

    #[test]
    fn scenes_stay_on_the_page_and_nothing_runs_out() {
        for words in [
            "draw a house with a tree and the sun", "draw two trees", "draw six flowers", "draw three huts and two trees", "draw a small car", "draw a tiny cat", "draw a big house and a small tree",
            "draw the sun, the moon and stars", "draw a boat and birds", "draw two boats and the sun", "draw a cup and an apple", "draw a boy, a girl, a dog and a balloon", "draw a rainbow over a house",
            "draw a train and a bus and the sun and clouds", "draw ten stars", "draw a castle"
        ] {
            let Some(s) = find(&format!("{words} with colours")) else {
                assert!(words.contains("castle"), "{words}");
                continue;
            };
            let all: Vec<Pos> = s.shapes.iter().flat_map(|s| s.path().unwrap()).collect();
            assert!(all.iter().all(|p| (4.0..=996.0).contains(&p[0]) && (4.0..=556.0).contains(&p[1])), "{words}: {:?}", Art { strokes: s.shapes.iter().map(|s| (s.clone(), Mark::Always)).collect(), ..Art::empty() }.bounds(true));
            let mut map = Map::new(&s.shapes, 1.0, 2);
            for f in &s.fills {
                assert!(!map.area(f.at).is_some_and(|a| a.open), "{words}: {f:?}");
            }
            assert!(s.fills_at(1.0).len() >= 1, "{words}");
        }
    }
}
