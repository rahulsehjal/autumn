//! The user's keys for the AI companies. Windows keeps them, encrypted with the
//! user's own login, and Autumn writes them nowhere else.
use anyhow::{Context, Result, ensure};
use windows::Win32::Foundation::ERROR_NOT_FOUND;
use windows::Win32::Security::Credentials::*;
use windows::core::{HSTRING, PWSTR};

/// The name under which Windows shows a key in its Credential Manager.
fn name(company: &str) -> HSTRING {
    HSTRING::from(format!("Autumn: key for {company}"))
}

/// What somebody has pasted, without what often comes along with a key.
pub fn clean(typed: &str) -> Result<String> {
    let mut key = typed.trim().trim_matches(['"', '\'', '`', ',', ';']).trim();
    // It may come out of a file with settings, or out of an example.
    for before in ["Authorization:", "Bearer ", "x-api-key:"] {
        if key.get(..before.len()).is_some_and(|k| k.eq_ignore_ascii_case(before)) {
            key = key[before.len()..].trim();
        }
    }
    if let Some((left, right)) = key.split_once('=') {
        if left.trim_end().ends_with("KEY") && !right.is_empty() {
            key = right.trim().trim_matches(['"', '\'']);
        }
    }
    ensure!(!key.is_empty(), "there is no key");
    ensure!(key.chars().all(|c| c.is_ascii_graphic()), "this does not look like a key, because there is a space or a line break in it");
    ensure!(key.len() <= CRED_MAX_CREDENTIAL_BLOB_SIZE as usize, "this is too long for a key");
    Ok(key.to_string())
}

/// What stands beside a key. Beside one for a server of the user's own choice
/// stands which server that is, and no other server gets it.
fn owner(place: &str) -> &str {
    if place.is_empty() { "API key" } else { place }
}

pub fn save(company: &str, place: &str, key: &str) -> Result<()> {
    let mut key = clean(key)?.into_bytes();
    let (name, user) = (name(company), HSTRING::from(owner(place)));
    let entry = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: PWSTR(name.as_ptr().cast_mut()),
        UserName: PWSTR(user.as_ptr().cast_mut()),
        CredentialBlobSize: key.len() as u32,
        CredentialBlob: key.as_mut_ptr(),
        // On this PC only, and not on others with the same login.
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        ..Default::default()
    };
    unsafe { CredWriteW(&entry, 0) }.context("Windows did not save the key")
}

pub fn load(company: &str, place: &str) -> Option<String> {
    unsafe {
        let mut entry = std::ptr::null_mut();
        CredReadW(&name(company), CRED_TYPE_GENERIC, None, &mut entry).ok()?;
        let e = &*entry;
        let bytes = if e.CredentialBlob.is_null() { &[][..] } else { std::slice::from_raw_parts(e.CredentialBlob, e.CredentialBlobSize as usize) };
        let fits = !e.UserName.is_null() && e.UserName.to_string().is_ok_and(|u| u == owner(place));
        let key = String::from_utf8(bytes.to_vec()).ok().filter(|k| fits && !k.is_empty());
        CredFree(entry.cast());
        key
    }
}

pub fn remove(company: &str) -> Result<()> {
    match unsafe { CredDeleteW(&name(company), CRED_TYPE_GENERIC, None) } {
        Err(e) if e.code() != ERROR_NOT_FOUND.to_hresult() => Err(e).context("Windows did not remove the key"),
        _ => Ok(()),
    }
}

/// The end of a key, by which its owner knows it again.
pub fn hint(key: &str) -> String {
    let end: String = if key.len() < 16 { String::new() } else { key[key.len() - 4..].to_string() };
    format!("\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}{end}")
}

/// A text without this key, or anything else that looks like one.
pub fn scrub(text: &str, key: &str) -> String {
    let text = crate::chatgpt::hide(text);
    let text = if key.is_empty() { text } else { text.replace(key, "\u{2026}") };
    // Companies repeat a key in their answer, with stars in the middle or whole.
    // The last two are what ChatGPT gives to somebody who has signed in.
    const STARTS: &[&str] = &["sk-", "sk_", "AIza", "AQ.", "xai-", "gsk_", "Bearer ", "eyJ", "rt_", "ghp_", "gho_", "github_pat_", "hf_", "AKIA"];
    let mut out = String::new();
    let mut rest = text.as_str();
    while let Some(at) = STARTS.iter().filter_map(|s| rest.find(s)).min() {
        let word = rest[at..].strip_prefix("Bearer ").map_or(0, |_| 7);
        let end = rest[at + word..].find(|c: char| !(c.is_ascii_alphanumeric() || "-_.*\u{2022}".contains(c))).map_or(rest.len(), |n| at + word + n);
        // "sk-" may stand in the middle of a word, such as "task-based".
        let inside = rest[..at].chars().next_back().is_some_and(char::is_alphanumeric);
        // The names of programs begin like the keys of some websites, but are shorter.
        let least = if ["ghp_", "gho_", "github_pat_", "hf_", "AKIA"].iter().any(|s| rest[at..].starts_with(s)) { 20 } else { 10 };
        if inside || end - at < least {
            out += &rest[..end.max(at + 1)];
        } else {
            out += &rest[..at];
            out.push('\u{2026}');
        }
        rest = &rest[end.max(at + 1)..];
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_only_the_key() {
        for typed in ["sk-abc_123", " sk-abc_123\r\n", "\"sk-abc_123\"", "Bearer sk-abc_123", "OPENAI_API_KEY=sk-abc_123", "ANTHROPIC_API_KEY = 'sk-abc_123'", "Authorization: Bearer sk-abc_123"] {
            assert_eq!(clean(typed).unwrap(), "sk-abc_123", "{typed}");
        }
        assert_eq!(clean("AQ.abc=").unwrap(), "AQ.abc=");
        for bad in ["", "  ", "my key", "sk-abc\nsk-def", "schl\u{00FC}ssel", &"a".repeat(3000)] {
            assert!(clean(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn hides_keys_in_texts() {
        let hidden = |t: &str| scrub(t, "mysecretkey123456");
        assert_eq!(hidden("Incorrect API key provided: sk-proj-ab*****xyz. See https://x"), "Incorrect API key provided: \u{2026} See https://x");
        assert_eq!(hidden("consumer 'api_key:AIzaSyA1234567890' denied"), "consumer 'api_key:\u{2026}' denied");
        assert_eq!(hidden("bad mysecretkey123456!"), "bad \u{2026}!");
        assert_eq!(hidden("a task-based risk-free plan"), "a task-based risk-free plan");
        assert_eq!(hidden("bad token eyJhbGciOi.J9-x_y.zz, or rt_0123456789"), "bad token \u{2026}, or \u{2026}");
        assert_eq!(hidden("press start_button or read chart_overview"), "press start_button or read chart_overview");
        assert_eq!(hint("sk-1234567890abcdwxyz").chars().skip(8).collect::<String>(), "wxyz");
        assert_eq!(hint("short").chars().count(), 8);
    }

    #[test]
    fn windows_keeps_a_key() {
        let company = format!("a test {}", std::process::id());
        assert_eq!(load(&company, ""), None);
        save(&company, "", " key-for-a-test\n").unwrap();
        assert_eq!(load(&company, "").as_deref(), Some("key-for-a-test"));
        // A key for one server is nothing for another one.
        save(&company, "http://192.168.0.7:8080", "another-one").unwrap();
        assert_eq!(load(&company, "http://192.168.0.7:8080").as_deref(), Some("another-one"));
        assert_eq!((load(&company, "https://x.example"), load(&company, "")), (None, None));
        remove(&company).unwrap();
        remove(&company).unwrap(); // nothing left to remove
        assert_eq!(load(&company, "http://192.168.0.7:8080"), None);
    }
}
