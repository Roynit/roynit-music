//! "Dang's" shelf: songs the admin account hosts for everyone. Plays straight from the link, no extraction needed.
use crate::{lyrics, model::Track};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::path::Path;

const PROD: &str = "https://roynit.dangz.org/api/dang";

/// The shelf's address. Only a debug build can be pointed at a local test Worker.
pub fn base() -> String {
    match std::env::var("ROYNIT_DANG_BASE") {
        Ok(url) if cfg!(debug_assertions) && url.starts_with("http://127.0.0.1:") => url,
        _ => PROD.into(),
    }
}

/// A shelf song must play from our own host and nowhere else, so a poisoned reply can't point the player elsewhere.
pub fn is_shelf_track(track: &Track) -> bool {
    track.platform == "dang" && track.source.starts_with(&format!("{}/audio/", base())) && track.id.starts_with("dang:")
}

pub fn shelf(client: &reqwest::blocking::Client, root: &Path) -> Result<Value> {
    let reply: Value = client.get(format!("{}/tracks", base())).send()?.error_for_status()?.json()?;
    let mut tracks = Vec::new();
    for item in reply["tracks"].as_array().context("Bad shelf reply")? {
        let (Some(id), Some(title), Some(audio)) = (item["id"].as_str(), item["title"].as_str(), item["audio"].as_str()) else { continue };
        let track = Track {
            id: format!("dang:{id}"),
            title: title.into(),
            artist: item["artist"].as_str().unwrap_or_default().into(),
            album: item["album"].as_str().unwrap_or_default().into(),
            duration: item["duration"].as_f64().unwrap_or(0.),
            source: audio.into(),
            platform: "dang".into(),
            cover: item["cover"].as_str().map(str::to_string),
            local_path: None,
            cache_path: None,
        };
        if !is_shelf_track(&track) {
            continue;
        }
        // The lyrics the admin typed in are saved like any custom lyrics, so the player finds them by title and artist.
        if let Some(text) = item["lyrics"].as_str().filter(|t| !t.trim().is_empty()) {
            let _ = lyrics::save(root, &track.title, &track.artist, text);
        }
        tracks.push(json!({"track": track, "scene": item["scene"], "effect": item["effect"]}));
    }
    Ok(json!({"tracks": tracks}))
}

/// Which event look the admin has switched on for everyone ("" for none).
pub fn event(client: &reqwest::blocking::Client) -> Result<Value> {
    Ok(client.get(format!("{}/event", base())).send()?.error_for_status()?.json()?)
}

pub fn validate(value: &Value) -> Result<Vec<Track>> {
    let tracks: Vec<Track> = serde_json::from_value(value.clone())?;
    ensure!((1..=200).contains(&tracks.len()) && tracks.iter().all(is_shelf_track), "Invalid shelf track");
    Ok(tracks)
}

/// Accounts that get the blue tick next to their name. By account id, so a changed name or username cannot take it over.
pub const VERIFIED: [&str; 1] = ["9aca9c93-df43-4f74-b0b9-93e864af78c6"];

pub fn verified(id: &str) -> bool {
    VERIFIED.contains(&id)
}
