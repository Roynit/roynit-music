use anyhow::{Context, Result, ensure};
use base64::Engine as _;
use reqwest::blocking::Client;
use serde_json::{Value, json};
use std::time::Duration;
fn normalized(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}
fn matched(title: &str, artist: &str, t: &str, a: &str) -> bool {
    let artist = normalized(artist);
    normalized(title) == normalized(t)
        && (artist.is_empty()
            || normalized(a).contains(&artist)
            || artist.contains(&normalized(a)) && !a.is_empty())
}
/// Lower case, letters and digits only, Vietnamese accents taken off ("Sơn Tùng" and "Son Tung" match).
fn folded(s: &str) -> String {
    const FROM: &str = "àáảãạăằắẳẵặâầấẩẫậèéẻẽẹêềếểễệìíỉĩịòóỏõọôồốổỗộơờớởỡợùúủũụưừứửữựỳýỷỹỵđ";
    const TO: &str = "aaaaaaaaaaaaaaaaaeeeeeeeeeeeiiiiiooooooooooooooooouuuuuuuuuuuyyyyyd";
    normalized(s).chars().map(|c| FROM.chars().position(|f| f == c).and_then(|i| TO.chars().nth(i)).unwrap_or(c)).collect()
}

/// The timed lyrics of the lrclib search result that is this song: same title, the same lead artist, and (when the
/// length is known) no more than 4 seconds longer or shorter; the closest length wins.
fn pick_lrclib(results: &[Value], title: &str, lead: &str, duration: f64) -> Option<String> {
    let (want_title, want_artist) = (folded(title), folded(lead));
    results
        .iter()
        .filter(|r| r["syncedLyrics"].as_str().is_some_and(|s| !s.trim().is_empty()))
        .filter(|r| {
            let (t, a) = (folded(r["trackName"].as_str().unwrap_or("")), folded(r["artistName"].as_str().unwrap_or("")));
            let title_ok = !t.is_empty() && (t == want_title || t.contains(&want_title) || want_title.contains(&t));
            let artist_ok = want_artist.is_empty() || (!a.is_empty() && (a.contains(&want_artist) || want_artist.contains(&a)));
            title_ok && artist_ok
        })
        .map(|r| ((r["duration"].as_f64().unwrap_or(0.) - duration).abs(), r))
        .filter(|(off, r)| duration <= 0. || r["duration"].as_f64().unwrap_or(0.) <= 0. || *off <= 4.)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .and_then(|(_, r)| r["syncedLyrics"].as_str().map(str::to_owned))
}

#[cfg(test)]
mod lrclib_tests {
    use super::*;

    #[test]
    fn the_search_picks_the_timed_upload_of_the_same_song() {
        let results = serde_json::json!([
            {"trackName": "Nắng Ấm Xa Dần", "artistName": "Sơn Tùng M-TP", "duration": 192.0, "syncedLyrics": "", "plainLyrics": "a"},
            {"trackName": "Nắng Ấm Xa Dần (Remix)", "artistName": "Ai Khác", "duration": 192.0, "syncedLyrics": "[00:01.00]sai"},
            {"trackName": "Nắng Ấm Xa Dần", "artistName": "Sơn Tùng M-TP", "duration": 230.0, "syncedLyrics": "[00:01.00]dài quá"},
            {"trackName": "Nắng ấm xa dần", "artistName": "Son Tung M-TP, khác", "duration": 194.0, "syncedLyrics": "[00:01.00]đúng"}
        ]);
        let list = results.as_array().unwrap();
        assert_eq!(pick_lrclib(list, "Nắng Ấm Xa Dần", "Sơn Tùng M-TP", 192.).as_deref(), Some("[00:01.00]đúng"));
        assert_eq!(pick_lrclib(list, "Bài Khác", "Sơn Tùng M-TP", 192.), None);
    }
}

fn get(client: &Client, url: &str, query: &[(&str, String)]) -> Result<Value> {
    crate::jobs::check_cancelled()?;
    let v = client
        .get(url)
        .timeout(Duration::from_secs(10))
        .query(query)
        .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64)")
        .send()?
        .error_for_status()?
        .json()?;
    crate::jobs::check_cancelled()?;
    Ok(v)
}
fn result(source: &str, text: &str) -> Result<Value> {
    ensure!(!text.trim().is_empty(), "{source} returned empty lyrics");
    Ok(json!({"source":source,"text":text,"lines":crate::lyrics::parse(text)}))
}
pub fn fetch(
    client: &Client,
    source: &str,
    title: &str,
    artist: &str,
    duration: f64,
) -> Result<Value> {
    match source {
        "lrclib" => {
            let mut q = vec![("track_name", title.into()), ("artist_name", artist.into())];
            if duration.is_finite() && duration > 0. {
                q.push(("duration", duration.round().to_string()));
            }
            // The exact match first; it can miss (another artist spelling, a few seconds off) or be untimed.
            let exact = get(client, "https://lrclib.net/api/get", &q).ok();
            if let Some(v) = &exact {
                if v["instrumental"] == true {
                    return Ok(json!({"source":"lrclib","instrumental":true,"text":"","lines":[]}));
                }
                if let Some(synced) = v["syncedLyrics"].as_str().filter(|s| !s.trim().is_empty()) {
                    return result(source, synced);
                }
            }
            // Then lrclib's search, for another upload of the same song that has timings.
            let lead = artist.split([',', '&']).next().unwrap_or(artist).trim();
            let found = get(client, "https://lrclib.net/api/search", &[("track_name", title.into()), ("artist_name", lead.into())])
                .ok()
                .and_then(|list| pick_lrclib(list.as_array()?, title, lead, duration));
            if let Some(synced) = found {
                return result(source, &synced);
            }
            result(source, exact.as_ref().and_then(|v| v["plainLyrics"].as_str()).unwrap_or(""))
        }
        "netease" => {
            let search = get(
                client,
                "https://music.163.com/api/search/get/web",
                &[
                    ("s", format!("{title} {artist}")),
                    ("type", "1".into()),
                    ("limit", "10".into()),
                ],
            )?;
            let song = search["result"]["songs"]
                .as_array()
                .and_then(|songs| {
                    songs.iter().find(|song| {
                        let names = song
                            .get("artists")
                            .or(song.get("ar"))
                            .and_then(Value::as_array)
                            .into_iter()
                            .flatten()
                            .filter_map(|a| a["name"].as_str())
                            .collect::<Vec<_>>()
                            .join(" ");
                        let length = song["duration"]
                            .as_f64()
                            .or(song["dt"].as_f64())
                            .unwrap_or(0.)
                            / 1000.;
                        matched(title, artist, song["name"].as_str().unwrap_or(""), &names)
                            && (duration <= 0. || length <= 0. || (length - duration).abs() < 5.)
                    })
                })
                .context("No matching NetEase lyrics")?;
            let id = song["id"].as_u64().context("Missing NetEase song ID")?;
            let v = get(
                client,
                "https://music.163.com/api/song/lyric",
                &[
                    ("id", id.to_string()),
                    ("lv", "1".into()),
                    ("kv", "1".into()),
                    ("tv", "-1".into()),
                    ("yv", "1".into()),
                ],
            )?;
            if let Some(yrc) = v["yrc"]["lyric"].as_str() {
                let lines = crate::lyrics::parse_yrc(yrc);
                if !lines.is_empty() {
                    return Ok(
                        json!({"source":source,"text":v["lrc"]["lyric"].as_str().unwrap_or(""),"lines":lines}),
                    );
                }
            }
            result(source, v["lrc"]["lyric"].as_str().unwrap_or(""))
        }
        "kugou" => {
            let v = get(
                client,
                "https://lyrics.kugou.com/search",
                &[
                    ("ver", "1".into()),
                    ("man", "yes".into()),
                    ("client", "pc".into()),
                    ("keyword", format!("{artist} - {title}")),
                    ("duration", (duration * 1000.).round().to_string()),
                ],
            )?;
            let candidate = v["candidates"]
                .as_array()
                .and_then(|a| {
                    a.iter().find(|c| {
                        matched(
                            title,
                            artist,
                            c["songname"].as_str().unwrap_or(""),
                            c["singername"].as_str().unwrap_or(""),
                        )
                    })
                })
                .context("No matching Kugou lyrics")?;
            let id = candidate["id"]
                .as_str()
                .map(str::to_string)
                .or_else(|| candidate["id"].as_u64().map(|n| n.to_string()))
                .context("Missing Kugou song ID")?;
            let v = get(
                client,
                "https://lyrics.kugou.com/download",
                &[
                    ("ver", "1".into()),
                    ("client", "pc".into()),
                    ("id", id),
                    (
                        "accesskey",
                        candidate["accesskey"]
                            .as_str()
                            .context("Missing access key")?
                            .into(),
                    ),
                    ("fmt", "lrc".into()),
                    ("charset", "utf8".into()),
                ],
            )?;
            let bytes = base64::engine::general_purpose::STANDARD.decode(
                v["content"]
                    .as_str()
                    .context("Kugou did not return lyrics")?,
            )?;
            result(source, &String::from_utf8(bytes)?)
        }
        "musixmatch" => {
            let token = get(
                client,
                "https://apic-desktop.musixmatch.com/ws/1.1/token.get",
                &[("app_id", "web-desktop-app-v1.0".into())],
            )?;
            let token = token["message"]["body"]["user_token"]
                .as_str()
                .context("Musixmatch did not issue a token")?;
            let v = get(
                client,
                "https://apic-desktop.musixmatch.com/ws/1.1/macro.subtitles.get",
                &[
                    ("app_id", "web-desktop-app-v1.0".into()),
                    ("usertoken", token.into()),
                    ("q_track", title.into()),
                    ("q_artist", artist.into()),
                ],
            )?;
            let calls = &v["message"]["body"]["macro_calls"];
            let track = &calls["matcher.track.get"]["message"]["body"]["track"];
            ensure!(
                matched(
                    title,
                    artist,
                    track["track_name"].as_str().unwrap_or(""),
                    track["artist_name"].as_str().unwrap_or("")
                ),
                "Musixmatch returned a different song"
            );
            let synced=calls["track.subtitles.get"]["message"]["body"]["subtitle_list"][0]["subtitle"]["subtitle_body"].as_str().unwrap_or("");
            let plain = calls["track.lyrics.get"]["message"]["body"]["lyrics"]["lyrics_body"]
                .as_str()
                .unwrap_or("");
            result(source, if synced.is_empty() { plain } else { synced })
        }
        "genius" => {
            let v = get(
                client,
                "https://genius.com/api/search/multi",
                &[("q", format!("{title} {artist}")), ("per_page", "5".into())],
            )?;
            let song = v["response"]["sections"]
                .as_array()
                .into_iter()
                .flatten()
                .flat_map(|s| s["hits"].as_array().into_iter().flatten())
                .map(|h| &h["result"])
                .find(|s| {
                    matched(
                        title,
                        artist,
                        s["title"].as_str().unwrap_or(""),
                        s["primary_artist"]["name"].as_str().unwrap_or(""),
                    )
                })
                .context("No matching Genius lyrics")?;
            let url = url::Url::parse(song["url"].as_str().context("Missing Genius song URL")?)?;
            ensure!(
                url.scheme() == "https"
                    && url
                        .host_str()
                        .is_some_and(|h| h == "genius.com" || h == "www.genius.com"),
                "Unexpected Genius URL"
            );
            let html = client
                .get(url)
                .timeout(Duration::from_secs(10))
                .send()?
                .error_for_status()?
                .text()?;
            result(source, &genius_text(&html))
        }
        _ => anyhow::bail!("Unknown lyric provider"),
    }
}

/// Text of one lyrics block: `<br>` is a line break, and Genius' own extras (contributors, translations,
/// "Read More", ads) are marked `data-exclude-from-selection` and left out.
fn block_text(el: scraper::ElementRef, out: &mut String) {
    for child in el.children() {
        if let Some(text) = child.value().as_text() {
            out.push_str(text);
        } else if let Some(inner) = scraper::ElementRef::wrap(child) {
            let tag = inner.value().name();
            if inner.value().attr("data-exclude-from-selection") == Some("true")
                || matches!(tag, "script" | "style")
            {
                continue;
            }
            if tag == "br" {
                out.push('\n');
            } else {
                block_text(inner, out);
            }
        }
    }
}

/// Drops the page header Genius puts before the words ("39 Contributors", the list of translations, a
/// blurb ending in "Read More") when it slipped through.
pub fn strip_genius_header(text: &str) -> String {
    let head: String = text.chars().take(2500).collect();
    let starts_like_header = head.lines().take(3).any(|line| {
        let line = line.trim();
        line.ends_with("Contributors") || line.ends_with("Contributor") || line == "Translations"
    });
    if starts_like_header && let Some(at) = head.find("Read More") {
        return text[at + "Read More".len()..].trim().to_owned();
    }
    text.trim().to_owned()
}

pub fn genius_text(html: &str) -> String {
    let doc = scraper::Html::parse_document(html);
    let selector = scraper::Selector::parse("[data-lyrics-container='true']").unwrap();
    let blocks: Vec<String> = doc
        .select(&selector)
        .map(|el| {
            let mut out = String::new();
            block_text(el, &mut out);
            out.trim().to_owned()
        })
        .collect();
    strip_genius_header(&blocks.join("\n\n"))
}

#[cfg(test)]
mod genius_tests {
    use super::*;

    #[test]
    fn the_page_header_is_not_part_of_the_lyrics() {
        let html = r#"<div data-lyrics-container="true"><div data-exclude-from-selection="true">
            <div>39 Contributors</div><div>Translations</div><div>Deutsch</div>
            <div>FALLEN ANGEL Lyrics</div><div>A blurb about the song... <button>Read More</button></div></div>
            [Verse 1]<br/>Feel the breeze in my <a href="/x"><span>fingers</span></a><br/>Second line</div>"#;
        assert_eq!(genius_text(html), "[Verse 1]\nFeel the breeze in my fingers\nSecond line");
    }

    #[test]
    fn a_header_without_the_marker_is_cut_at_read_more() {
        let text = "39 Contributors\nTranslations\nDeutsch\nTitle Lyrics\nA blurb\nRead More\n\n[Verse 1]\nWords here";
        assert_eq!(strip_genius_header(text), "[Verse 1]\nWords here");
        let plain = "[Verse 1]\nNo header, Read More is a lyric";
        assert_eq!(strip_genius_header(plain), plain);
    }
}
