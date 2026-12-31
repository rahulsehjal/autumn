//! What a small model may look up on the web, and who decides that. What
//! everybody could want to know is searched at once. What may be about somebody
//! whom the user knows is searched if they say yes. Their own things are never
//! searched unless they ask for it. Large models judge that themselves.
use crate::{local, proof};
use proof::plain;

/// Words for what is in the news and in every encyclopedia.
const WORLD: &[&str] = &[
    "world cup", "champions league", "premier league", "super bowl", "stanley cup", "world series", "world championship", "wimbledon", "us open", "tour de france", "olympics", "olympic games", "grand prix", "formula 1", "formula one", "playoffs",
    "nba", "nfl", "nhl", "mlb", "ufc", "fifa", "uefa", "ipl", "oscars", "grammys", "emmys", "golden globes", "eurovision", "nobel prize", "box office", "government", "parliament", "election", "elections", "population", "inhabitants", "people live in",
    "capital of", "currency of", "inflation", "eclipse", "earthquake", "hurricane", "nasa", "spacex", "new iphone", "next iphone",
];
/// The same, unless they are about something of the user's.
const COMMON: &[&str] = &[
    "president", "prime minister", "chancellor", "ceo", "mayor", "governor", "king", "queen", "pope", "oscar", "grammy", "gold medal", "movie", "movies", "film", "films", "tv series", "release date", "concert", "concerts", "festival", "festivals", "flights", "trains",
    "restaurants", "hotels", "holiday", "easter", "christmas", "halloween", "ramadan", "eid", "diwali", "hanukkah", "thanksgiving", "price of", "how much does a", "how much does an", "how much is a", "how much is an",
];
/// Only the web knows these, whoever asks for them.
const FRESH: &[&str] = &["weather", "forecast", "rain", "raining", "snow", "snowing", "sunny", "exchange rate", "stock price"];
/// The user and the people they know, and then what they have written or kept.
const HOME: &[&str] = &[
    "my", "mine", "myself", "our", "ours", "mom", "mum", "mommy", "mama", "mother", "dad", "daddy", "papa", "father", "parents", "wife", "husband", "brother", "sister", "son", "daughter", "baby", "kid", "kids", "grandma", "grandpa", "grandmother", "grandfather",
    "uncle", "aunt", "cousin", "nephew", "niece", "family", "friend", "friends", "boyfriend", "girlfriend", "partner", "boss", "colleague", "colleagues", "neighbor", "neighbour", "neighbors", "neighbours", "landlord", "roommate", "doctor", "dentist", "therapist",
];
const KEPT: &[&str] = &[
    "password", "passcode", "pin", "file", "files", "folder", "document", "documents", "letter", "letters", "note", "notes", "clipboard", "mail", "mails", "email", "emails", "message", "messages", "chat", "calendar", "photo", "photos",
];
/// The same, in more than one word.
const SELF: &[&str] = &["am i", "do i have", "did i", "have i", "i have", "do i owe", "i owe", "do i earn", "i earn", "i spend", "i spent", "i weigh"];
/// Words that mean something else for everybody, and what is in front of the user.
const HERE: &[&str] = &[
    "i", "i'm", "i've", "i'd", "i'll", "me", "we", "we're", "we've", "we'll", "you", "you're", "you've", "your", "yours", "he", "he's", "he'll", "him", "his", "she", "she's", "she'll", "her", "hers", "they", "they're", "they've", "their", "them", "it", "it's", "its",
    "this", "that", "that's", "these", "those", "here", "here's", "there", "there's", "screen", "page", "article", "window", "tab", "tabs", "sheet", "row", "column", "cell", "chart", "button", "link", "error", "wifi", "bluetooth", "printer", "volume", "disk", "drive",
    "battery", "microphone", "cart", "basket", "autumn",
];
/// These have presidents and elections as well.
const CIRCLES: &[&str] = &["class", "club", "school", "office", "committee", "church", "department", "board", "association", "union", "raffle"];
/// What is perhaps about somebody's own life.
const LIFE: &[&str] = &[
    "company", "team", "group", "party", "wedding", "birthday", "teacher", "lawyer", "dr", "manager", "phone", "number", "address", "account", "bank", "salary", "rent", "house", "apartment", "street", "job", "divorce", "credit", "appointment", "meeting", "session",
    "surgery", "hospital", "insurance", "medicine", "bill", "bills", "invoice", "order", "delivery", "parcel", "contract", "report", "windows", "app", "computer", "pc", "laptop", "picture", "table", "list", "shipping", "one", "ones", "child", "children",
    "joke", "story", "poem", "riddle", "rhyme", "rap",
];
const DAYS: &[&str] = &["today", "tonight", "tomorrow", "yesterday", "night", "evening", "afternoon", "morning", "day", "week", "weekend", "month", "year", "season", "spring", "summer", "winter", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday", "world"];

/// The words of a question with a space around each, without some that only look
/// as if they spoke of something near.
fn spread(question: &str) -> String {
    let mut t = format!(" {} ", plain(question));
    for day in DAYS {
        t = t.replace(&format!(" this {day} "), " ").replace(&format!(" this {day}'s "), " ");
    }
    for day in ["mother's day", "father's day", "valentine's day", "new year's eve", "new year's day", "new year's"] {
        t = t.replace(&format!(" {day} "), " holiday ");
    }
    t.replace(" are there ", " ").replace(" is there ", " ")
}

fn has(t: &str, list: &[&str]) -> bool {
    list.iter().any(|w| t.contains(&format!(" {w} ")))
}

/// It is about the user, somebody close to them, or what belongs to them.
fn is_theirs(t: &str) -> bool {
    /// After these it is "us", and else it is the country.
    const TO_US: &[&str] = &["tell", "for", "with", "of", "to", "let", "give", "show", "between", "about", "around", "near", "send", "help", "get", "and", "both", "from", "ask", "call", "owe", "owes", "than"];
    let words: Vec<&str> = t.split_whitespace().collect();
    words.iter().any(|w| HOME.contains(&w.strip_suffix("'s").unwrap_or(w)) || KEPT.contains(w)) || words.windows(2).any(|w| w[1] == "us" && TO_US.contains(&w[0]))
}

/// "Tom's". Nobody can tell who that is.
fn is_somebodys(t: &str) -> bool {
    /// Whoever has one of these is no friend.
    const HELD: &[&str] = &[
        "president", "prime minister", "chancellor", "king", "queen", "mayor", "ceo", "population", "capital", "currency", "government", "parliament", "election", "elections", "economy", "stock price", "net worth", "revenue", "gdp",
    ];
    const HOW: &[&str] = &["current", "latest", "new", "next", "first", "last", "vice", "deputy", "total"];
    let words: Vec<&str> = t.split_whitespace().collect();
    words.iter().enumerate().any(|(i, w)| {
        let owner = w.strip_suffix("'s").filter(|w| !matches!(*w, "who" | "what" | "when" | "where" | "how" | "it" | "that" | "there" | "here" | "let" | "he" | "she") && !DAYS.contains(w));
        let what = words[i + 1..].iter().skip_while(|w| HOW.contains(w)).copied().collect::<Vec<_>>().join(" ") + " ";
        owner.is_some() && !HELD.iter().any(|h| what.starts_with(&format!("{h} ")))
    })
}

/// A name that may be a friend's, such as in "did Tom win" and "Tom's number".
fn names_somebody(question: &str) -> bool {
    /// After a verb these are no names.
    const PLAIN: &[&str] = &[
        "the", "a", "an", "any", "all", "some", "more", "most", "next", "new", "best", "better", "good", "wrong", "open", "closed", "playing", "coming", "running", "going", "showing", "happening", "winning", "won", "called", "considered", "not", "in", "on", "at", "for",
        "to", "of", "from", "up", "still", "now",
    ];
    let t = spread(question);
    let words: Vec<&str> = t.split_whitespace().collect();
    let verb = |w: &str| matches!(w, "did" | "is" | "does" | "was" | "has" | "will" | "can" | "who's" | "what's" | "when's" | "where's" | "how's");
    let known = |w: &&str| w.ends_with("'s") || [PLAIN, HERE, WORLD, COMMON, DAYS].iter().any(|l| l.contains(w));
    is_somebodys(&t) || words.windows(2).any(|w| verb(w[0]) && !known(&w[1]))
}

/// The meaning depends on who asks, and on what they see.
pub fn is_own(question: &str) -> bool {
    let t = spread(question);
    is_theirs(&t) || has(&t, HERE)
}

/// It may be nobody's business, so a small model does not take it to the web by itself.
pub fn is_delicate(question: &str) -> bool {
    let t = spread(question);
    is_theirs(&t) || has(&t, SELF) || names_somebody(question)
}

/// It may be about somebody's own life, as far as words tell.
pub fn is_private(question: &str) -> bool {
    let t = spread(question);
    is_own(question) || has(&t, CIRCLES) || has(&t, LIFE)
}

/// Everybody could want to know this. In doubt it is not so.
pub fn is_public(question: &str) -> bool {
    let t = spread(question);
    !is_own(question) && !has(&t, CIRCLES) && !names_somebody(question) && (has(&t, WORLD) || has(&t, COMMON) && !has(&t, LIFE))
}

/// The user wants the web to be asked, or something that nobody else knows.
pub fn wants_the_web(request: &str) -> bool {
    let t = spread(request);
    has(&t, FRESH) || has(&t, &["look up", "look it up", "look that up", "look this up", "google", "search the web", "search the internet", "search online", "search on the internet", "find online"])
}

/// A small model wants to look up this `question` for a request of the user.
pub fn may_look_up(request: &str, question: &str) -> bool {
    /// "Find a hotel near my office" wants just that.
    const SEEKS: &[&str] = &["find", "search", "look", "check", "book", "show", "get", "compare", "give"];
    if wants_the_web(request) {
        return true;
    }
    let (q, t) = (spread(question), plain(request));
    if self::question(request).is_none() && (proof::wants_deed(request) || local::without_lead(&t).split(' ').next().is_some_and(|w| SEEKS.contains(&w))) {
        return !has(&q, KEPT) && !is_somebodys(&q);
    }
    !(is_theirs(&q) || is_delicate(request) && !is_public(question) || is_own(request) && is_somebodys(&q))
}

/// A question, without the words around it: "who won" of "Can you tell me who won".
fn question(request: &str) -> Option<String> {
    const LEADS: &[&str] = &["tell me ", "do you know ", "find out ", "i want to know "];
    let t = plain(request);
    let mut core = local::without_lead(&t);
    while let Some(rest) = LEADS.iter().find_map(|l| core.strip_prefix(l)) {
        core = local::without_lead(rest);
    }
    core.split(' ').next().is_some_and(|w| proof::ASKS.contains(&w)).then(|| core.to_string())
}

/// The model says that it does not know the answer. If it says so about
/// something of the user's, nobody else knows it either.
fn is_ignorant(reply: &str) -> bool {
    reply.split(['.', '!', '?', '\n']).any(|s| {
        let s = format!(" {} ", plain(s));
        let lacks = has(&s, &["i don't have", "i do not have", "i currently don't have", "i currently do not have", "i can't", "i cannot", "i'm unable to", "i am unable to", "i'm not able to", "i am not able to", "and cannot", "and can't", "no access to"]);
        !has(&s, &["your", "yours", "personal", "private"])
            && (has(&s, &["i don't know", "i do not know", "i'm not sure", "i am not sure", "no information", "my knowledge", "my training", "my last update"])
                || lacks && has(&s, &["information", "access", "data", "details", "knowledge", "real time", "provide", "browse", "answer"]))
    })
}

/// The model does not know something about the world, and the web would know it.
pub fn wants_a_search(request: &str, reply: &str) -> bool {
    question(request).is_some_and(|q| is_public(&q)) && is_ignorant(reply)
}

/// The model does not know something that may be nobody's business, so the user decides.
pub fn needs_an_offer(request: &str, reply: &str) -> bool {
    question(request).is_some_and(|q| stands_alone(&q)) && is_ignorant(reply)
}

pub const OFFER: &str = "Shall I search the web for it?";

/// "Look it up", and "yes" if a search was `offered`.
pub fn accepts(request: &str, offered: bool) -> bool {
    const ORDERS: &[&str] = &["look it up", "look that up", "look this up", "google it", "google that", "search it up", "search the web", "search the internet"];
    /// Without an offer they may mean something on the PC.
    const PERHAPS: &[&str] = &["search", "search it", "search that", "search for it", "search for that", "find it out", "find out"];
    const PLACES: &[&str] = &["please", "then", "now", "for me", "online", "on google", "on the web", "on the internet", "for it", "for that", "thanks", "thank you"];
    const YES: &[&str] = &["yes", "yeah", "yep", "yup", "sure", "please", "do", "ahead", "course", "okay", "ok", "alright"];
    const BESIDE: &[&str] = &["it", "that", "go", "of", "autumn", "thanks", "thank", "you"];
    let t = plain(request);
    let mut core = local::without_lead(&t);
    let known = |s: &str| ORDERS.contains(&s) || offered && PERHAPS.contains(&s);
    while let Some(rest) = PLACES.iter().find_map(|w| core.strip_suffix(w)?.strip_suffix(' ')).filter(|_| !known(core)) {
        core = rest;
    }
    let yes = || t.split(' ').any(|w| YES.contains(&w)) && t.split(' ').all(|w| YES.contains(&w) || BESIDE.contains(&w));
    known(core) || offered && yes()
}

/// "No, thanks" after an offer, and nothing else that is wanted.
pub fn declines(request: &str) -> bool {
    const NO: &[&str] = &["no", "nope", "nah", "not", "never", "don't", "it's", "that's"];
    const BESIDE: &[&str] = &[
        "thanks", "thank", "you", "it", "that", "is", "fine", "okay", "ok", "now", "needed", "necessary", "need", "to", "mind", "alright", "all", "right", "good", "please", "bother", "do", "look", "search", "up", "autumn", "i", "oh",
    ];
    let t = plain(request);
    t.split(' ').any(|w| NO.contains(&w)) && t.split(' ').all(|w| NO.contains(&w) || BESIDE.contains(&w))
}

/// It means the same to somebody who has not heard what was said before.
fn stands_alone(question: &str) -> bool {
    question.split(' ').count() > 2 && !is_own(question)
}

/// "Look it up" after this request can only mean the web.
pub fn is_for_the_web(request: &str) -> bool {
    question(request).is_some_and(|q| stands_alone(&q) && !is_private(&q))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_everybody_could_want_to_know_is_searched() {
        for (request, reply) in [
            ("who won the football world cup in 2026", "I do not have that information."), ("Can you tell me when the next solar eclipse is?", "I don't know."), ("How much does a Tesla cost", "I cannot provide real-time prices."),
            ("when does the new Avatar movie come out", "I'm not sure about the date."), ("What's the population of Dublin", "My knowledge does not include that."), ("who won the Oscars this year", "I don't have access to that."),
            ("what concerts are there in Toronto this weekend", "I do not have real-time access to local event listings."), ("Do you know who the president of France is", "I am not sure."), ("What's the population of Trinidad and Tobago?", "I don't have that information."),
            ("Who is the US president?", "I do not have that information."), ("Who is the president of the US?", "I'm not sure."), ("Who won the US Open?", "I don't know."), ("What's the price of an iPhone in the US?", "I do not have that information."), ("Who is Canada's prime minister?", "I don't know."),
            ("When is the next solar eclipse?", "I don't have access to real-time information. Please check your local news."), ("Who won the Super Bowl?", "I currently do not have access to real-time data. You can check your favorite sports website."),
            ("Which team won the Super Bowl?", "I am a language model and cannot access real-time data."), ("Which party won the election?", "I do not have that information."), ("Who won this year's Super Bowl?", "I don't know."), ("When is Mother's Day this year?", "I am not sure."),
            ("What is Canada's current population?", "I do not have that information."),
        ] {
            assert!(wants_a_search(request, reply), "{request}");
        }
        // The model knows it, or it is about the user after all.
        for (request, reply) in [
            ("who won the world cup in 1998", "France won."), ("What does the president do", "The president cannot make laws alone, but has access to the army."), ("When does the movie begin", "I don't have access to your calendar."),
            ("How did the government protect its data", "They encrypt it so that others can't access it."),
        ] {
            assert!(!wants_a_search(request, reply), "{request}");
        }
    }

    #[test]
    fn what_may_be_private_is_not() {
        let unsure = "I don't have that information, and I'm not sure.";
        for request in [
            "When is Mom's birthday?", "What's Tom's phone number?", "What's Priya's address?", "When is dad's surgery?", "What did the doctor say?", "When did Sarah call?", "Where does Sarah live?", "Did Tom pay the rent?", "How is grandma doing?",
            "What's the wifi password?", "When is the next appointment with Sarah?", "What's the total in cell B12?", "How much is shipping?", "How much does the blue one cost?", "Is the document saved?", "What song is playing?", "What's in the clipboard?",
            "What does the error mean?", "How many files are there", "is there a file for the concert", "who's the president of our book club", "Who is the CEO of my company?", "Who is the president of the student club", "Which movie did my sister like", "What's my sister's name", "what is this", "who are you", "what did he say",
            "Did Sarah book the hotels?", "Is Tom going to the concert?", "Who is Sarah bringing for Thanksgiving?", "Is Sarah coming for Easter?", "How much is a session with Dr Patel?", "Who is the president of the condo board?", "What is the price of the house on Maple Street?",
            "What does the latest letter from the hospital say?", "Tell us who won", "Which of us is the president", "Can you show us the movie", "When does Emma have soccer?", "Is Tom going to the World Cup?", "Did Dave get the Super Bowl tickets?", "Who is the CEO of the company?",
            "open the file from Tom", "What movie is Sarah's favourite", "When did Tom come out", "what's on the screen", "tell me a joke about the president", "What's the population of cell B12", "",
        ] {
            assert!(!wants_a_search(request, unsure), "{request}");
        }
        // Nor does a small model take it there by itself.
        for (request, question) in [
            ("When is Mom's birthday?", "When is Mom's birthday?"), ("what does the latest letter from the hospital say", "latest letter from the hospital"), ("What's Tom's phone number", "Tom's phone number"), ("When is it?", "When is Tom's birthday?"),
            ("Open my calendar and tell me when Tom's birthday is", "When is Tom's birthday?"), ("Search my notes for Tom's phone number", "Tom's phone number"), ("Is there any news from the hospital about my dad?", "news about dad in the hospital"), ("do I have diabetes", "diabetes"),
            ("read the message from the doctor", "message from the doctor"), ("Is Sarah pregnant?", "Is Sarah pregnant?"), ("What's my internet password?", "internet password"), ("What did my wife search for yesterday?", "wife search yesterday"),
        ] {
            assert!(!may_look_up(request, question), "{request}");
        }
        for (request, question) in [
            ("Who is Canada's prime minister?", "Who is Canada's current prime minister?"), ("Open my calendar and tell me who won the Super Bowl", "Who won the Super Bowl?"), ("Find a hotel near my office", "hotels near my office"), ("What's Apple's current stock price?", "What is Apple's current stock price?"),
            ("will it rain at my mom's place", "weather in Leeds"), ("Google when Tom's birthday is", "Tom's birthday"), ("look it up", "Tom's phone number"), ("How old is he?", "How old is Lionel Messi?"), ("what can I do in Toronto this weekend", "events in Toronto"), ("who won the match", "Toronto's match"),
            ("what's the exchange rate for my trip to India", "exchange rate Canadian dollar to rupee"),
        ] {
            assert!(may_look_up(request, question), "{request}");
        }
    }

    #[test]
    fn the_user_decides_about_the_rest() {
        for request in [
            "What time does the British Museum close?", "What time does McDonald's close?", "When does the bank close today?", "When does school start in Bavaria?", "What's the phone number of Pizza Hut in Dublin?", "Which company is worth the most?", "Did Canada win last night?",
            "When is Taylor Swift's next concert?", "What is Bitcoin's current price?", "Who won the hockey game on Saturday?", "Is Wendy's open now?",
        ] {
            assert!(needs_an_offer(request, "I do not have that information.") && !wants_a_search(request, "I do not have that information."), "{request}");
        }
        assert!(!needs_an_offer("What time does the British Museum close?", "At nine."));
        for (request, reply) in [("When is Mom's birthday?", "I don't know."), ("Why?", "I don't know."), ("When does my bank close?", "I do not have access to your data."), ("Did Tom call?", "I do not have access to your calls."), ("open Paint", "I don't know.")] {
            assert!(!needs_an_offer(request, reply), "{request}");
        }
        assert!(OFFER.ends_with('?'));
        for s in ["look it up", "Google it.", "can you look that up please", "Yes, look it up", "search the web for it", "Okay, look it up on Google", "please search it up", "Look it up online for me", "look it up now", "Look it up, thanks", "Can you google it for me please?"] {
            assert!(accepts(s, false) && accepts(s, true), "{s}");
        }
        // "Search for it" may mean a file, as long as nothing was offered.
        for s in ["Yes.", "yes please", "Sure, go ahead", "please do", "Yeah, do that", "Yes, thanks", "Yes, thank you", "Okay", "Alright", "Search for it", "Can you search for that please", "find it out"] {
            assert!(accepts(s, true) && !accepts(s, false) && !declines(s), "{s}");
        }
        for s in ["No.", "no thanks", "No, thank you", "never mind", "Nah, it's fine", "don't look it up", "not now", "Oh no, that's okay", "It's okay"] {
            assert!(declines(s) && !accepts(s, true), "{s}");
        }
        for s in ["", "no, open Paint", "No, the Pacific Mall", "yes, open Paint", "look up the weather", "open Paint", "it", "look at it", "don't close the window"] {
            assert!(!declines(s) && !accepts(s, true), "{s}");
        }
        assert!(is_for_the_web("Do you know who built the Eiffel Tower?") && is_for_the_web("Did Canada win last night?"));
        // Whoever says "look it up" after these may mean their own things.
        for s in ["how tall is it", "open Paint", "who", "Where is the contract?", "What's the phone number of Tom Miller?", "Where did I save the letter?"] {
            assert!(!is_for_the_web(s), "{s}");
        }
    }
}
