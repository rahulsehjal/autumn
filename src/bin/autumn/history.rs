//! Everything Autumn was asked and did. It is a page of the settings.
use crate::settings;
use wingman::board::Tab;
use wingman::board::past::{self, Entry};
use wingman::store;

pub fn show() {
    settings::show_tab(Tab::Past);
}

/// All of it, the newest first.
pub fn read() -> Vec<Entry> {
    past::read(&store::history())
}

/// This line has just been written down.
pub fn append(line: &str) {
    settings::note_past(line);
}

/// As in the first column of the history.
pub fn today() -> String {
    store::now().split([' ', ',']).nth(1).unwrap_or_default().to_string()
}
