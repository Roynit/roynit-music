use crate::store;
use anyhow::{Result, ensure};
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Word {
    pub time: f64,
    pub text: String,
    #[serde(default)]
    pub end: Option<f64>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Line {
    pub time: f64,
    pub text: String,
    pub words: Vec<Word>,
}

pub fn parse(text: &str) -> Vec<Line> {
    let time = Regex::new(r"\[(\d+):(\d{2})(?:[.:](\d{1,3}))?\]").unwrap();
    let word = Regex::new(r"<(\d+):(\d{2})(?:[.:](\d{1,3}))?>").unwrap();
    let offset = Regex::new(r"(?i)\[offset:([+-]?\d+)\]")
        .unwrap()
        .captures(text)
        .and_then(|c| c[1].parse::<f64>().ok())
        .unwrap_or(0.)
        / 1000.;
    let seconds = |c: &regex::Captures<'_>| -> f64 {
        c[1].parse::<f64>().unwrap_or(0.) * 60.
            + c[2].parse::<f64>().unwrap_or(0.)
            + c.get(3)
                .map(|m| m.as_str().parse::<f64>().unwrap_or(0.) / 10_f64.powi(m.len() as i32))
                .unwrap_or(0.)
            + offset
    };
    let mut lines = Vec::new();
    for row in text.lines() {
        let stamps: Vec<_> = time.captures_iter(row).collect();
        if stamps.is_empty() {
            continue;
        }
        let body = time.replace_all(row, "");
        let captures: Vec<_> = word.captures_iter(&body).collect();
        let words = captures
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let end = captures
                    .get(i + 1)
                    .map(|c| c.get(0).unwrap().start())
                    .unwrap_or(body.len());
                Word {
                    time: seconds(c).max(0.),
                    text: body[c.get(0).unwrap().end()..end].to_string(),
                    end: captures.get(i + 1).map(|c| seconds(c).max(0.)),
                }
            })
            .collect::<Vec<_>>();
        let plain = word.replace_all(&body, "").trim().to_string();
        for stamp in stamps {
            lines.push(Line {
                time: seconds(&stamp).max(0.),
                text: plain.clone(),
                words: words.clone(),
            });
        }
    }
    lines.sort_by(|a, b| a.time.total_cmp(&b.time));
    lines
}

pub fn parse_yrc(text: &str) -> Vec<Line> {
    let row = Regex::new(r"^\[(\d+),(\d+)\](.*)$").unwrap();
    let stamp = Regex::new(r"\((\d+),(\d+)(?:,\d+)?\)([^\(]*)").unwrap();
    let mut lines = Vec::new();
    for raw in text.lines() {
        let Some(c) = row.captures(raw.trim()) else {
            continue;
        };
        let words: Vec<_> = stamp
            .captures_iter(&c[3])
            .map(|w| {
                let time = w[1].parse::<f64>().unwrap_or(0.) / 1000.;
                Word {
                    time,
                    end: Some(time + w[2].parse::<f64>().unwrap_or(0.) / 1000.),
                    text: w[3].into(),
                }
            })
            .collect();
        if words.is_empty() {
            continue;
        }
        lines.push(Line {
            time: c[1].parse::<f64>().unwrap_or(0.) / 1000.,
            text: words.iter().map(|w| w.text.as_str()).collect(),
            words,
        });
    }
    lines.sort_by(|a, b| a.time.total_cmp(&b.time));
    lines
}

pub fn words_online(
    client: &reqwest::blocking::Client,
    title: &str,
    artist: &str,
    duration: f64,
) -> Result<Value> {
    let search: Value = client
        .get("https://music.163.com/api/search/get/web")
        .header("Referer", "https://music.163.com")
        .query(&[
            ("s", format!("{title} {artist}")),
            ("type", "1".into()),
            ("limit", "10".into()),
        ])
        .send()?
        .error_for_status()?
        .json()?;
    let normalize = |s: &str| {
        s.chars()
            .filter(|c| c.is_alphanumeric())
            .flat_map(char::to_lowercase)
            .collect::<String>()
    };
    let title_norm = normalize(title);
    let artist_norm = normalize(artist);
    let song = search["result"]["songs"]
        .as_array()
        .and_then(|songs| {
            songs.iter().find(|s| {
                let name = s["name"].as_str().unwrap_or("");
                let artists = s.get("artists").or_else(|| s.get("ar"));
                let names: String = artists
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(|a| a["name"].as_str())
                    .collect();
                let length = s["duration"].as_f64().or(s["dt"].as_f64()).unwrap_or(0.) / 1000.;
                normalize(name) == title_norm
                    && (artist_norm.is_empty() || normalize(&names).contains(&artist_norm))
                    && (duration <= 0. || (length - duration).abs() <= 3.)
            })
        })
        .ok_or_else(|| anyhow::anyhow!("No matching word-synced lyrics"))?;
    let id = song["id"]
        .as_u64()
        .ok_or_else(|| anyhow::anyhow!("Missing song ID"))?;
    let value: Value = client
        .get("https://music.163.com/api/song/lyric")
        .header("Referer", "https://music.163.com")
        .query(&[
            ("id", id.to_string()),
            ("lv", "1".into()),
            ("kv", "1".into()),
            ("tv", "-1".into()),
            ("yv", "1".into()),
        ])
        .send()?
        .error_for_status()?
        .json()?;
    let text = value["yrc"]["lyric"]
        .as_str()
        .ok_or_else(|| anyhow::anyhow!("Word timing is unavailable for this song"))?;
    let lines = parse_yrc(text);
    ensure!(!lines.is_empty(), "Word timing is empty");
    Ok(json!({"source":"netease","lines":lines}))
}
/// Attach provider word timings to matching lines of the selected transcription.
/// Which characters stay once the parts in brackets are taken out: "(này nè)", "（ad-lib）". A bracket that is never
/// closed is kept as it is, so a stray "(" does not swallow the rest of the line.
fn outside_brackets(text: &str) -> Vec<bool> {
    let chars: Vec<char> = text.chars().collect();
    let mut keep = vec![true; chars.len()];
    let mut open: Vec<usize> = Vec::new();
    for (i, c) in chars.iter().enumerate() {
        match c {
            '(' | '（' => open.push(i),
            ')' | '）' => {
                if let Some(start) = open.pop()
                    && open.is_empty()
                {
                    keep[start..=i].iter_mut().for_each(|k| *k = false);
                }
            }
            _ => {}
        }
    }
    keep
}

/// Spaces tidied after something was taken out: no doubles, none before punctuation, none at the ends.
fn tidy(text: &str) -> String {
    let joined = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut out = String::with_capacity(joined.len());
    for c in joined.chars() {
        if matches!(c, ',' | '.' | '!' | '?' | ';' | ':') && out.ends_with(' ') {
            out.pop();
        }
        out.push(c);
    }
    out.trim().to_owned()
}

/// Lyrics without the parts in brackets (backing vocals, ad-libs, notes): from each line's text and its timed words.
/// A line that was only brackets goes away.
pub fn without_brackets(lines: Vec<Line>) -> Vec<Line> {
    lines
        .into_iter()
        .filter_map(|mut line| {
            if !line.text.contains(['(', '（']) {
                return Some(line);
            }
            let keep = outside_brackets(&line.text);
            line.text = tidy(&line.text.chars().zip(&keep).filter(|(_, k)| **k).map(|(c, _)| c).collect::<String>());
            if !line.words.is_empty() {
                // The words may split a bracket ("(này", "nè)"), so they are cut on the whole line, then given back.
                let all: String = line.words.iter().map(|w| w.text.as_str()).collect();
                let keep = outside_brackets(&all);
                let mut at = 0;
                line.words = line
                    .words
                    .into_iter()
                    .filter_map(|mut word| {
                        let count = word.text.chars().count();
                        word.text = word.text.chars().zip(&keep[at..at + count]).filter(|(_, k)| **k).map(|(c, _)| c).collect();
                        at += count;
                        (!word.text.trim().is_empty()).then_some(word)
                    })
                    .collect();
            }
            (!line.text.is_empty()).then_some(line)
        })
        .collect()
}

/// Plain (untimed) lyrics without the parts in brackets, line by line.
pub fn text_without_brackets(text: &str) -> String {
    text.lines()
        .filter_map(|row| {
            // Section labels from Genius ("[Chorus]", "[Lời bài hát …]") are not lyrics.
            let trimmed = row.trim();
            if trimmed.starts_with('[') && trimmed.ends_with(']') {
                return None;
            }
            if !row.contains(['(', '（']) {
                return Some(row.to_owned());
            }
            let keep = outside_brackets(row);
            let kept = tidy(&row.chars().zip(&keep).filter(|(_, k)| **k).map(|(c, _)| c).collect::<String>());
            // A line that was only a bracket goes; a blank line between verses stays.
            (!kept.is_empty()).then_some(kept)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn merge_word_timings(lines: &mut [Line], timed: &[Line]) {
    use std::collections::HashMap;
    let key = |text: &str| -> String {
        text.chars()
            .filter(|c| c.is_alphanumeric())
            .flat_map(char::to_lowercase)
            .collect()
    };
    let mut by_text: HashMap<_, Vec<_>> = HashMap::new();
    for line in timed.iter().filter(|line| !line.words.is_empty()) {
        by_text.entry(key(&line.text)).or_default().push(line);
    }
    for line in lines.iter_mut().filter(|line| line.words.is_empty()) {
        let Some(candidates) = by_text.get(&key(&line.text)) else {
            continue;
        };
        let Some(best) = candidates
            .iter()
            .copied()
            .min_by(|a, b| {
                (a.time - line.time)
                    .abs()
                    .total_cmp(&(b.time - line.time).abs())
            })
            .filter(|candidate| (candidate.time - line.time).abs() <= 2.5)
        else {
            continue;
        };
        let mut remaining = line.text.as_str();
        if !best.words.iter().all(|word| {
            let text = word.text.trim();
            if let Some(index) = remaining.find(text) {
                remaining = &remaining[index + text.len()..];
                true
            } else {
                false
            }
        }) {
            continue;
        }
        let shift = line.time - best.time;
        line.words = best
            .words
            .iter()
            .cloned()
            .map(|mut word| {
                word.time = (word.time + shift).max(line.time);
                word.end = word.end.map(|end| (end + shift).max(word.time));
                word
            })
            .collect();
    }
}

pub fn estimate_word_timings(line: &Line, next: Option<&Line>, duration: f64) -> Vec<Word> {
    static TOKEN: std::sync::LazyLock<Regex> = std::sync::LazyLock::new(|| {
        Regex::new(r"[\p{Han}\p{Hiragana}\p{Katakana}\p{Hangul}]\p{M}*|[^\s\p{Han}\p{Hiragana}\p{Katakana}\p{Hangul}]+").unwrap()
    });
    let tokens: Vec<_> = TOKEN
        .find_iter(&line.text)
        .map(|token| token.as_str())
        .collect();
    let weights: Vec<_> = tokens
        .iter()
        .enumerate()
        .map(|(i, token)| {
            let count = token.chars().filter(|c| c.is_alphanumeric()).count() as f64;
            let pause = if token.contains(['.', '!', '?', '。', '！', '？', '…']) {
                3.2
            } else if token.contains(['-', '–', '—']) {
                2.8
            } else if token.contains([',', ';', ':', '、', '，', '；']) {
                2.0
            } else {
                0.
            };
            (count * 0.55).max(1.4) + pause + if i + 1 == tokens.len() { 1.2 } else { 0. }
        })
        .collect();
    let raw = next
        .map(|next| next.time - line.time)
        .unwrap_or_else(|| {
            if duration > line.time {
                (duration - line.time).min(5.)
            } else {
                3.
            }
        })
        .max(0.45);
    let breath = if raw > 2.2 {
        (raw * 0.03).min(0.12)
    } else {
        0.
    };
    let total: f64 = weights.iter().sum();
    // A line followed by an instrumental break is sung at its usual pace, not stretched over the break.
    let span = (raw - breath).min(total * 0.24).max(0.4);
    let mut time = line.time;
    tokens
        .into_iter()
        .zip(weights)
        .map(|(text, weight)| {
            let end = time + span * weight / total;
            let word = Word {
                time,
                text: text.to_owned(),
                end: Some(end),
            };
            time = end;
            word
        })
        .collect()
}

pub fn active(lines: &[Line], position: f64, offset: f64) -> Option<usize> {
    let count = lines.partition_point(|line| line.time <= position + offset);
    count.checked_sub(1)
}
pub fn cache_path(root: &Path, title: &str, artist: &str) -> std::path::PathBuf {
    root.join("lyrics").join(format!(
        "{}.json",
        store::key(&format!("{title}\0{artist}"))
    ))
}
pub fn save(root: &Path, title: &str, artist: &str, text: &str) -> Result<Value> {
    ensure!(text.len() <= 2 * 1024 * 1024, "Lyrics exceed 2 MB");
    let value = json!({"source":"custom","text":text,"lines":parse(text)});
    store::write_json(&cache_path(root, title, artist), &value)?;
    Ok(value)
}
pub fn fetch(
    client: &reqwest::blocking::Client,
    root: &Path,
    title: &str,
    artist: &str,
    duration: f64,
    online: bool,
) -> Result<Value> {
    fetch_source(client, root, title, artist, duration, online, "auto")
}
pub fn fetch_source(
    client: &reqwest::blocking::Client,
    root: &Path,
    title: &str,
    artist: &str,
    duration: f64,
    online: bool,
    source: &str,
) -> Result<Value> {
    let path = cache_path(root, title, artist);
    if path.is_file() {
        let cached: Value = serde_json::from_reader(std::fs::File::open(&path)?)?;
        // Genius lyrics saved with the page header ("39 Contributors ... Read More") are fetched again.
        let stale = cached["source"] == "genius"
            && cached["text"]
                .as_str()
                .is_some_and(|t| crate::lyric_providers::strip_genius_header(t) != t.trim());
        // Untimed lyrics found earlier are looked up again now and then: a timed version may exist by now.
        let untimed = cached["source"] != "custom"
            && cached["instrumental"] != true
            && cached["lines"].as_array().is_none_or(|lines| lines.is_empty());
        let checked_long_ago = path
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|at| at.elapsed().ok())
            .is_some_and(|age| age > std::time::Duration::from_secs(12 * 3600));
        let retry = source == "auto" && online && untimed && checked_long_ago;
        if !stale
            && !retry
            && (source == "auto" || !online || cached["source"] == source || cached["source"] == "custom")
        {
            return Ok(cached);
        }
        if retry {
            if let Some(timed) = timed_lyrics(client, title, artist, duration) {
                store::write_json(&path, &timed)?;
                return Ok(timed);
            }
            // Still none: keep the words, and wait a while before asking again.
            store::write_json(&path, &cached)?;
            return Ok(cached);
        }
    }
    ensure!(online, "No cached lyrics; online lookup disabled");
    if source != "auto" {
        let value = crate::lyric_providers::fetch(client, source, title, artist, duration)?;
        store::write_json(&path, &value)?;
        return Ok(value);
    }
    // Every provider that can have timings is asked before settling for words without them.
    let mut plain = None;
    for provider in TIMED_PROVIDERS {
        crate::jobs::check_cancelled()?;
        if let Ok(value) = crate::lyric_providers::fetch(client, provider, title, artist, duration) {
            crate::jobs::check_cancelled()?;
            if value["instrumental"] == true || value["lines"].as_array().is_some_and(|lines| !lines.is_empty()) {
                store::write_json(&path, &value)?;
                return Ok(value);
            }
            plain.get_or_insert(value);
        }
    }
    // Genius never has timings, so it is only the last resort for the words.
    if plain.is_none() {
        plain = crate::lyric_providers::fetch(client, "genius", title, artist, duration).ok();
    }
    if let Some(value) = plain {
        store::write_json(&path, &value)?;
        return Ok(value);
    }
    anyhow::bail!("No matching lyrics available from the requested providers")
}

/// The providers that can give lyrics with line timings, in the order they are asked.
const TIMED_PROVIDERS: [&str; 4] = ["lrclib", "musixmatch", "kugou", "netease"];

/// The first timed lyrics any provider has, or None.
fn timed_lyrics(client: &reqwest::blocking::Client, title: &str, artist: &str, duration: f64) -> Option<Value> {
    TIMED_PROVIDERS.iter().find_map(|provider| {
        crate::lyric_providers::fetch(client, provider, title, artist, duration)
            .ok()
            .filter(|v| v["lines"].as_array().is_some_and(|lines| !lines.is_empty()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(time: f64, text: &str) -> Word {
        Word { time, text: text.into(), end: None }
    }

    #[test]
    fn parts_in_brackets_are_left_out() {
        let lines = vec![
            Line { time: 1., text: "Thích thích em đã thích (này nè ) anh cơ".into(), words: vec![] },
            Line { time: 2., text: "(Instrumental)".into(), words: vec![] },
            Line { time: 3., text: "Một ngày (ooh) mới (yeah)!".into(), words: vec![] },
            Line { time: 4., text: "Mở ngoặc ( mà không đóng".into(), words: vec![] },
            Line {
                time: 5.,
                text: "Em ơi (này nè) đi".into(),
                words: vec![word(5., "Em "), word(5.3, "ơi "), word(5.6, "(này "), word(5.9, "nè) "), word(6.2, "đi")],
            },
        ];
        let out = without_brackets(lines);
        let texts: Vec<_> = out.iter().map(|l| l.text.as_str()).collect();
        assert_eq!(texts, ["Thích thích em đã thích anh cơ", "Một ngày mới!", "Mở ngoặc ( mà không đóng", "Em ơi đi"]);
        let words: Vec<_> = out[3].words.iter().map(|w| w.text.trim()).collect();
        assert_eq!(words, ["Em", "ơi", "đi"]);
        assert_eq!(out[3].words[2].time, 6.2);
        assert_eq!(text_without_brackets("Một (hai) ba\n\n(Chorus)\nbốn"), "Một ba\n\nbốn");
    }
}
