//! The interface's language. English is the source: each `assets/i18n/<lang>.json` maps the English text to its
//! translation, and text without one stays English. The Android app reads the same files.
use std::{
    collections::HashMap,
    fmt::Display,
    sync::{
        LazyLock,
        atomic::{AtomicUsize, Ordering},
    },
};

type Table = HashMap<String, String>;

/// Code and own name of each language; the first is the source and has no table.
pub const LANGUAGES: [(&str, &str); 6] =
    [("en", "English"), ("vi", "Tiếng Việt"), ("de", "Deutsch (Beta)"), ("ko", "한국어 (Beta)"), ("ja", "日本語 (Beta)"), ("zh", "简体中文 (Beta)")];

/// Where a wrong translation is reported; the language's code goes at the end.
pub const REPORT: &str = "https://github.com/Roynit/roynit-music/issues/new?title=Wrong%20translation%20-%20";

static TABLES: LazyLock<[Table; LANGUAGES.len()]> = LazyLock::new(|| {
    let read = |text| serde_json::from_str(text).expect("a translation file is not valid JSON");
    [
        Table::new(),
        read(include_str!("../assets/i18n/vi.json")),
        read(include_str!("../assets/i18n/de.json")),
        read(include_str!("../assets/i18n/ko.json")),
        read(include_str!("../assets/i18n/ja.json")),
        read(include_str!("../assets/i18n/zh.json")),
    ]
});
static CURRENT: AtomicUsize = AtomicUsize::new(0);

/// Switches the interface. An empty or unknown code follows Windows.
pub fn set_language(code: &str) {
    let find = |code: &str| LANGUAGES.iter().position(|(id, _)| *id == code);
    let index = find(code).or_else(|| find(&system_language())).unwrap_or(0);
    CURRENT.store(index, Ordering::Relaxed);
}

/// The code of the language in use.
pub fn language() -> &'static str {
    LANGUAGES[CURRENT.load(Ordering::Relaxed)].0
}

/// The first part of the Windows display language ("vi" for "vi-VN").
#[cfg(windows)]
fn system_language() -> String {
    let mut name = [0u16; 85];
    let len = unsafe { windows_sys::Win32::Globalization::GetUserDefaultLocaleName(name.as_mut_ptr(), 85) };
    let name = String::from_utf16_lossy(&name[..(len.max(1) - 1) as usize]);
    name.split('-').next().unwrap_or("").to_owned()
}
#[cfg(not(windows))]
fn system_language() -> String {
    String::new()
}

fn table() -> &'static Table {
    &TABLES[CURRENT.load(Ordering::Relaxed)]
}

/// The text in the chosen language.
pub fn tr(text: &'static str) -> &'static str {
    table().get(text).map_or(text, String::as_str)
}

/// Like [`tr`], with each `{}` filled in. A translation may use `{1}`, `{2}` to change the order.
pub fn trf(text: &'static str, args: &[&dyn Display]) -> String {
    let args: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
    fill(tr(text), &args)
}

fn fill(template: &str, args: &[String]) -> String {
    let mut out = String::with_capacity(template.len() + 16);
    let (mut rest, mut next) = (template, 0);
    while let Some(open) = rest.find('{') {
        let Some(close) = rest[open..].find('}') else { break };
        out.push_str(&rest[..open]);
        let index = rest[open + 1..open + close].parse::<usize>().map_or(next, |n| n.saturating_sub(1));
        next += 1;
        out.push_str(args.get(index).map_or("", String::as_str));
        rest = &rest[open + close + 1..];
    }
    out + rest
}

/// Text that only exists while running (from the engine or the server): matched whole, or against a key's `{}`s.
/// Only for the app's own messages; never pass it a song, a name or a chat message.
pub fn tr_dyn(text: &str) -> String {
    let table = table();
    if let Some(found) = table.get(text) {
        return found.clone();
    }
    table
        .iter()
        // A key that starts with its blank matches too freely to be trusted.
        .filter(|(key, _)| key.contains("{}") && !key.starts_with('{'))
        .find_map(|(key, value)| Some(fill(value, &capture(key, text)?)))
        .unwrap_or_else(|| text.to_owned())
}

fn capture(key: &str, text: &str) -> Option<Vec<String>> {
    let mut parts = key.split("{}");
    let mut rest = text.strip_prefix(parts.next()?)?;
    let parts: Vec<&str> = parts.collect();
    let mut found = Vec::new();
    for (i, part) in parts.iter().enumerate() {
        let at = if i + 1 == parts.len() { rest.len().checked_sub(part.len()).filter(|&at| rest.is_char_boundary(at) && rest.ends_with(part))? } else { rest.find(part)? };
        found.push(rest[..at].to_owned());
        rest = &rest[at + part.len()..];
    }
    Some(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translations_fill_their_blanks_and_unknown_text_stays() {
        set_language("vi");
        assert_eq!(tr("Settings"), "Cài đặt");
        assert_eq!(tr("not in the table"), "not in the table");
        assert_eq!(trf("{} songs", &[&3]), "3 bài");
        assert_eq!(fill("{2} trước {1}", &["a".into(), "b".into()]), "b trước a");
        assert_eq!(tr_dyn("Listen for 10 minutes on 4 days this week"), "Nghe nhạc 10 phút trong 4 ngày của tuần này");
        assert_eq!(tr_dyn("Đường về nhà"), "Đường về nhà");
        set_language("ko");
        assert_eq!(tr_dyn("Listen for 10 minutes on 4 days this week"), "이번 주에 4일 동안 10분씩 듣기");
        set_language("en");
        assert_eq!(tr("Settings"), "Settings");
    }

    #[test]
    fn every_translation_keeps_the_blanks_of_its_key() {
        for table in TABLES.iter() {
            for (key, value) in table {
                let blanks = |text: &str| text.matches('{').count();
                assert!(!value.is_empty() && (blanks(key) == blanks(value) || value.contains("{1}")), "{key} -> {value}");
            }
        }
    }
}
