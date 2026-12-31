//! Websites that people ask for by their name, and how to search on them.
use crate::names::Name;
use std::sync::LazyLock;

#[derive(Debug, PartialEq)]
pub struct Site {
    /// What people say, and what is often heard instead. The real name is first.
    pub names: &'static [&'static str],
    pub home: &'static str,
    /// The address of its results, up to the words. Empty if there is none.
    results: &'static str,
}

const fn site(names: &'static [&'static str], home: &'static str, results: &'static str) -> Site {
    Site { names, home, results }
}

/// This one is meant if nobody says where to search.
pub const GOOGLE: &Site = &site(&["Google", "google search", "googol", "gogle", "google.com"], "https://www.google.com", "https://www.google.com/search?q=");
pub const YOUTUBE: &Site = &site(&["YouTube", "you tube", "u tube", "utube", "the tube", "tube", "yt", "your tube", "you too", "youtub",
    "utub"], "https://www.youtube.com", "https://www.youtube.com/results?search_query=");

const OTHERS: &[Site] = &[
    // Google
    site(&["Gmail", "google mail", "g mail", "gmale", "jemail"], "https://mail.google.com", ""),
    site(&["Google Maps", "maps", "google map"], "https://maps.google.com", "https://www.google.com/maps/search/"),
    site(&["Google Drive", "my drive", "g drive"], "https://drive.google.com", "https://drive.google.com/drive/search?q="),
    site(&["Google Docs", "docs", "google doc", "google documents"], "https://docs.google.com/document/", ""),
    site(&["Google Sheets", "sheets", "google sheet", "google spreadsheets"], "https://docs.google.com/spreadsheets/", ""),
    site(&["Google Slides", "google slide"], "https://docs.google.com/presentation/", ""),
    site(&["Google Forms", "google form"], "https://docs.google.com/forms/", ""),
    site(&["Google Calendar", "calendar"], "https://calendar.google.com", ""),
    site(&["Google Photos", "google photo"], "https://photos.google.com", ""),
    site(&["Google Images", "google image"], "https://images.google.com", "https://www.google.com/search?tbm=isch&q="),
    site(&["Google Translate", "google translator", "translate"], "https://translate.google.com", ""),
    site(&["Google Meet", "meet"], "https://meet.google.com", ""),
    site(&["Google News"], "https://news.google.com", "https://news.google.com/search?q="),
    site(&["Google Keep"], "https://keep.google.com", ""),
    site(&["Google Classroom"], "https://classroom.google.com", ""),
    site(&["Google Scholar"], "https://scholar.google.com", "https://scholar.google.com/scholar?q="),
    site(&["Google Earth"], "https://earth.google.com/web/", ""),
    site(&["Google Play", "play store", "google play store"], "https://play.google.com/store", "https://play.google.com/store/search?q="),
    site(&["YouTube Music"], "https://music.youtube.com", "https://music.youtube.com/search?q="),
    site(&["YouTube Studio"], "https://studio.youtube.com", ""),
    // People
    site(&["Facebook", "face book", "fb"], "https://www.facebook.com", "https://www.facebook.com/search/top?q="),
    site(&["Messenger", "facebook messenger"], "https://www.messenger.com", ""),
    site(&["Instagram", "insta", "insta gram"], "https://www.instagram.com", ""),
    site(&["WhatsApp", "whatsapp web", "what's app", "whats app", "what's up web"], "https://web.whatsapp.com", ""),
    site(&["Telegram", "telegram web"], "https://web.telegram.org", ""),
    site(&["X", "twitter", "x.com"], "https://x.com", "https://x.com/search?q="),
    site(&["Threads"], "https://www.threads.com", ""),
    site(&["TikTok", "tick tock", "tik tok"], "https://www.tiktok.com", "https://www.tiktok.com/search?q="),
    site(&["Snapchat"], "https://web.snapchat.com", ""),
    site(&["Reddit", "read it", "red it"], "https://www.reddit.com", "https://www.reddit.com/search/?q="),
    site(&["Pinterest"], "https://www.pinterest.com", "https://www.pinterest.com/search/pins/?q="),
    site(&["LinkedIn", "linked in", "link din"], "https://www.linkedin.com", "https://www.linkedin.com/search/results/all/?keywords="),
    site(&["Quora"], "https://www.quora.com", "https://www.quora.com/search?q="),
    site(&["Discord"], "https://discord.com/app", ""),
    site(&["Slack"], "https://app.slack.com", ""),
    // Films and music
    site(&["Netflix", "net flix"], "https://www.netflix.com", "https://www.netflix.com/search?q="),
    site(&["Prime Video", "amazon prime", "amazon prime video", "amazon video"], "https://www.primevideo.com", "https://www.primevideo.com/search/?phrase="),
    site(&["Disney Plus", "disney+", "disney"], "https://www.disneyplus.com", ""),
    site(&["Hotstar", "hot star", "disney hotstar", "jio hotstar"], "https://www.hotstar.com", ""),
    site(&["Hulu"], "https://www.hulu.com", ""),
    site(&["Crunchyroll", "crunchy roll"], "https://www.crunchyroll.com", "https://www.crunchyroll.com/search?q="),
    site(&["Twitch", "twitch tv"], "https://www.twitch.tv", "https://www.twitch.tv/search?term="),
    site(&["Spotify", "spotify web"], "https://open.spotify.com", "https://open.spotify.com/search/"),
    site(&["SoundCloud", "sound cloud"], "https://soundcloud.com", "https://soundcloud.com/search?q="),
    site(&["IMDb", "i m d b"], "https://www.imdb.com", "https://www.imdb.com/find/?q="),
    // Shops and travel
    site(&["Amazon"], "https://www.amazon.com", "https://www.amazon.com/s?k="),
    site(&["eBay", "e bay"], "https://www.ebay.com", "https://www.ebay.com/sch/i.html?_nkw="),
    site(&["Walmart", "wal mart"], "https://www.walmart.com", "https://www.walmart.com/search?q="),
    site(&["Best Buy", "bestbuy"], "https://www.bestbuy.com", ""),
    site(&["Flipkart", "flip cart", "flip kart"], "https://www.flipkart.com", "https://www.flipkart.com/search?q="),
    site(&["Etsy"], "https://www.etsy.com", "https://www.etsy.com/search?q="),
    site(&["AliExpress", "ali express"], "https://www.aliexpress.com", ""),
    site(&["Kijiji"], "https://www.kijiji.ca", ""),
    site(&["Booking", "booking.com"], "https://www.booking.com", "https://www.booking.com/searchresults.html?ss="),
    site(&["Airbnb", "air b and b", "air bnb"], "https://www.airbnb.com", ""),
    site(&["PayPal", "pay pal"], "https://www.paypal.com", ""),
    // Knowledge and news
    site(&["Wikipedia", "wiki pedia"], "https://www.wikipedia.org", "https://en.wikipedia.org/w/index.php?search="),
    site(&["Yahoo Mail", "yahoo email", "ymail"], "https://mail.yahoo.com", ""),
    site(&["Yahoo", "ya hoo"], "https://www.yahoo.com", "https://search.yahoo.com/search?p="),
    site(&["Bing", "microsoft bing"], "https://www.bing.com", "https://www.bing.com/search?q="),
    site(&["DuckDuckGo", "duck duck go"], "https://duckduckgo.com", "https://duckduckgo.com/?q="),
    site(&["BBC", "bbc news"], "https://www.bbc.com", ""),
    site(&["CNN"], "https://www.cnn.com", ""),
    site(&["ESPN"], "https://www.espn.com", ""),
    site(&["Cricbuzz", "cric buzz", "cricket buzz"], "https://www.cricbuzz.com", ""),
    site(&["Cricinfo", "espn cricinfo", "cric info"], "https://www.espncricinfo.com", ""),
    site(&["Indeed"], "https://www.indeed.com", ""),
    site(&["Coursera"], "https://www.coursera.org", ""),
    site(&["Udemy", "you demy"], "https://www.udemy.com", ""),
    site(&["Khan Academy", "con academy"], "https://www.khanacademy.org", ""),
    site(&["Speedtest", "speed test"], "https://www.speedtest.net", ""),
    // Work
    site(&["Outlook", "hotmail", "outlook mail", "hot mail"], "https://outlook.live.com/mail/", ""),
    site(&["OneDrive", "one drive"], "https://onedrive.live.com", ""),
    site(&["Microsoft 365", "office 365", "microsoft office", "office.com"], "https://www.office.com", ""),
    site(&["GitHub", "git hub", "get hub", "github.com"], "https://github.com", "https://github.com/search?q="),
    site(&["GitLab", "git lab"], "https://gitlab.com", ""),
    site(&["Stack Overflow", "stackoverflow"], "https://stackoverflow.com", "https://stackoverflow.com/search?q="),
    site(&["Hugging Face", "huggingface"], "https://huggingface.co", "https://huggingface.co/models?search="),
    site(&["Kaggle"], "https://www.kaggle.com", ""),
    site(&["Notion"], "https://www.notion.so", ""),
    site(&["Canva", "canvas"], "https://www.canva.com", ""),
    site(&["Figma"], "https://www.figma.com", ""),
    site(&["Trello"], "https://trello.com", ""),
    site(&["Dropbox", "drop box"], "https://www.dropbox.com", ""),
    site(&["Excalidraw"], "https://excalidraw.com", ""),
    site(&["Zoom"], "https://zoom.us", ""),
    // Those that think
    site(&["ChatGPT", "charge gpt", "chat gbt", "chad gpt", "chat gtp", "chat jpt", "chat gp", "jet gpt", "chat gpt", "chat g p t", "chad gpt", "chatgpt.com", "chat gbt", "charge gpt",
        "chat gtp", "chat jpt", "jet gpt"], "https://chatgpt.com", ""),
    site(&["Claude", "claude ai", "clod", "claude.ai"], "https://claude.ai", ""),
    site(&["Gemini", "google gemini"], "https://gemini.google.com", ""),
    site(&["Perplexity"], "https://www.perplexity.ai", "https://www.perplexity.ai/search?q="),
    site(&["Copilot", "microsoft copilot", "co pilot"], "https://copilot.microsoft.com", ""),
    site(&["Grok", "grock"], "https://grok.com", ""),
    site(&["DeepSeek", "deep seek"], "https://chat.deepseek.com", ""),
    site(&["NotebookLM", "notebook lm"], "https://notebooklm.google.com", ""),
];

/// What people do not want to lose by going to another page in the same tab.
const KEPT: &[&str] = &["Gmail", "Yahoo Mail", "WhatsApp", "Messenger", "Telegram", "Outlook", "Google Docs", "Google Sheets", "Google Slides", "Google Forms", "Google Meet", "Discord",
    "Slack", "Notion", "Canva", "Figma", "Excalidraw", "ChatGPT", "Claude", "Gemini"];
/// Where a search without a place is about what is there.
const SEARCHED: &[&str] = &["YouTube", "YouTube Music", "Amazon", "Netflix", "Prime Video", "Spotify", "SoundCloud", "Twitch", "eBay", "Walmart", "Flipkart", "Etsy", "Google Maps",
    "Google Images", "Pinterest", "Wikipedia", "Bing", "DuckDuckGo", "Yahoo", "Reddit", "IMDb"];

pub fn all() -> impl Iterator<Item = &'static Site> {
    [GOOGLE, YOUTUBE].into_iter().chain(OTHERS)
}

fn squeezed(name: &str) -> String {
    name.chars().filter(|c| c.is_alphanumeric() || *c == '+').flat_map(char::to_lowercase).collect()
}

/// One of the names of a site, ready to be compared.
struct Known {
    site: &'static Site,
    squeezed: String,
    sound: Name,
}

static NAMES: LazyLock<Vec<Known>> = LazyLock::new(|| all().flat_map(|site| site.names.iter().map(move |n| Known { site, squeezed: squeezed(n), sound: Name::new(n) })).collect());

impl Site {
    pub fn name(&self) -> &'static str {
        self.names[0]
    }

    /// The results for some words, if there is an address for that.
    pub fn search(&self, words: &str) -> Option<String> {
        if self.name() == "Google Maps" && let Some(to) = words.strip_prefix("the way to ") {
            return Some(format!("https://www.google.com/maps/dir/?api=1&destination={}", crate::local::encode(to)));
        }
        let words = crate::local::encode(words);
        // In the path of an address, a plus is only a plus.
        let words = if self.results.ends_with('/') { words.replace('+', "%20") } else { words };
        (!self.results.is_empty()).then(|| format!("{}{words}", self.results))
    }

    pub fn is_searched(&self) -> bool {
        !self.results.is_empty()
    }

    /// Somebody may be in the middle of something there.
    pub fn keeps(&self) -> bool {
        KEPT.contains(&self.name())
    }

    /// A search belongs to this site while it is in front.
    pub fn takes_searches(&self) -> bool {
        SEARCHED.contains(&self.name())
    }
}

/// The site with this name, as in "YouTube" or "facebook.com".
pub fn named(name: &str) -> Option<&'static Site> {
    let name = name.trim();
    let bare = [" website", " app", " web site", " site", " web page", " homepage", " home page", " page", " dot com", ".com", ".org", ".tv",
        ".net"].iter().find_map(|end| name.strip_suffix(end)).unwrap_or(name);
    let (whole, bare) = (squeezed(name), squeezed(bare.strip_prefix("www.").unwrap_or(bare)));
    NAMES.iter().find(|n| n.squeezed == whole || n.squeezed == bare).map(|n| n.site)
}

/// The same, if it only sounds like it, and how much.
pub fn heard(name: &str) -> Option<(&'static Site, f32)> {
    let name = Name::new(name);
    let long = NAMES.iter().filter(|n| n.squeezed.len() > 3); // "X" sounds like everything
    long.map(|n| (n.site, name.alike(&n.sound))).max_by(|a, b| a.1.total_cmp(&b.1))
}

/// The site of the page that a browser shows, by the title of its window.
pub fn in_front(title: &str) -> Option<&'static Site> {
    let title = title.replace('\u{200b}', "").replace(['\u{2013}', '\u{2014}', '|', '\u{2022}'], "-");
    let mut parts: Vec<&str> = title.split(" - ").map(str::trim).collect();
    if parts.len() > 1 {
        let edge = parts.pop().is_some_and(|b| b.ends_with("Edge"));
        // Edge names its profile, too, and how many pages there are.
        if edge && parts.len() > 1 {
            parts.pop();
        }
    }
    let last = parts.last()?.split(" and ").next()?;
    // "(3) YouTube" has news.
    let last = last.trim_start_matches(|c: char| c == '(' || c == ')' || c.is_ascii_digit() || c == ' ');
    let first = parts.first()?.split([':', '.']).next()?.trim();
    named(last).filter(|s| s.name().len() > 1).or_else(|| named(first).filter(|s| s.name() == "Amazon" && (parts.len() == 1 || title.contains(':'))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sites_are_known_by_many_names() {
        for (name, home) in [
            ("youtube", "https://www.youtube.com"), ("You Tube", "https://www.youtube.com"), ("YouTube.com", "https://www.youtube.com"), ("facebook.com", "https://www.facebook.com"),
            ("facebook website", "https://www.facebook.com"), ("x", "https://x.com"),
            ("twitter", "https://x.com"), ("whatsapp web", "https://web.whatsapp.com"), ("docs", "https://docs.google.com/document/"), ("stack overflow.com", "https://stackoverflow.com"),
            ("www.netflix.com", "https://www.netflix.com"),
        ] {
            assert_eq!(named(name).map(|s| s.home), Some(home), "{name}");
        }
        assert!(named("").is_none() && named("bank").is_none() && named("com").is_none());
        assert!(heard("face buk").is_some_and(|(s, how)| s.name() == "Facebook" && how > 0.86) && heard("banana").is_some_and(|h| h.1 < 0.86));
        let names: Vec<String> = all().flat_map(|s| s.names).map(|n| squeezed(n)).collect();
        assert!(all().count() > 60 && all().all(|s| s.home.starts_with("https://") && (s.results.is_empty() || s.results.starts_with("https://"))));
        assert!(KEPT.iter().chain(SEARCHED).all(|n| all().any(|s| s.name() == *n)) && names.iter().all(|n| !n.is_empty()));
    }

    #[test]
    fn a_search_becomes_an_address() {
        assert_eq!(YOUTUBE.search("c++ tips").as_deref(), Some("https://www.youtube.com/results?search_query=c%2B%2B+tips"));
        assert_eq!(named("spotify").unwrap().search("lo fi").as_deref(), Some("https://open.spotify.com/search/lo%20fi"));
        assert_eq!(named("gmail").unwrap().search("x"), None);
    }

    #[test]
    fn knows_the_site_in_front() {
        for (title, name) in [
            ("lo-fi beats - YouTube - Brave", "YouTube"), ("(3) YouTube - Google Chrome", "YouTube"), ("YouTube \u{2014} Mozilla Firefox", "YouTube"),
            ("cats - YouTube and 2 more pages - Personal - Microsoft\u{200b} Edge", "YouTube"), ("youtube - Google Search - Google Chrome", "Google"),
            ("Amazon.ca : shoes - Brave", "Amazon"),
            ("Amazon.com. Spend less. Smile more. - Google Chrome", "Amazon"), ("pizza - Google Maps - Google Chrome", "Google Maps"), ("Inbox (3) - me - Gmail - Brave", "Gmail"),
            ("Cat - Wikipedia - Opera", "Wikipedia"),
        ] {
            assert_eq!(in_front(title).map(Site::name), Some(name), "{title}");
        }
        for title in ["New Tab - Brave", "", "Mozilla Firefox", "How YouTube works: a talk - Medium - Brave", "x - Brave"] {
            assert_eq!(in_front(title).map(Site::name), None, "{title}");
        }
    }
}
