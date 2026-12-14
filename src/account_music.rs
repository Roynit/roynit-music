use crate::{
    model::{Library, PlayEvent, Playlist, Track},
    provider,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

const BASE_KEY: &str = "cloud_base";

/// What the cloud library held the last time this device synced: a song or playlist that is in it but gone from
/// here was deleted here, and one that is in it but gone from the cloud was deleted elsewhere.
#[derive(Default, Serialize, Deserialize)]
struct Base {
    favorites: Vec<String>,
    playlists: BTreeMap<String, Vec<String>>,
}
impl Base {
    fn of(snapshot: &Snapshot) -> Self {
        Self {
            favorites: snapshot.favorites.clone(),
            playlists: snapshot
                .playlists
                .iter()
                .map(|(id, p)| (id.clone(), p.tracks.clone()))
                .collect(),
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Snapshot {
    pub tracks: BTreeMap<String, Track>,
    pub playlists: BTreeMap<String, Playlist>,
    pub favorites: Vec<String>,
    #[serde(default)]
    pub dislikes: Vec<String>,
    pub history: Vec<PlayEvent>,
    /// The skin picked in Settings → Custom, so every device signed in to the account looks the same.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prefs: Option<Prefs>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Prefs {
    pub skin: String,
    pub effects: bool,
    /// The interface's language, absent from versions that did not have one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lang: Option<String>,
    /// When the skin was picked (seconds); the newest choice wins on every device.
    pub at: i64,
}

impl Prefs {
    fn of(library: &Library) -> Option<Self> {
        let at = library.settings.get("skin_at").and_then(|v| v.as_i64()).filter(|at| *at > 0)?;
        let appearance = library.settings.get("appearance")?;
        Some(Self {
            skin: appearance["skin"].as_str().unwrap_or("original").to_owned(),
            effects: appearance["effects"].as_bool().unwrap_or(true),
            lang: Some(appearance["lang"].as_str().unwrap_or("").to_owned()),
            at,
        })
    }
}

impl Snapshot {
    fn online(track: &Track) -> bool {
        let Ok(url) = url::Url::parse(&track.source) else {
            return false;
        };
        if url.scheme() != "https"
            || !url.username().is_empty()
            || url.password().is_some()
            || url.port().is_some()
        {
            return false;
        }
        match track.platform.as_str() {
            "spotify" => {
                url.host_str() == Some("open.spotify.com") && url.path().starts_with("/track/")
            }
            "youtube" | "ytmusic" | "soundcloud" => provider::validate_url(&track.source).is_ok(),
            _ => false,
        }
    }

    fn portable(mut track: Track) -> Track {
        track.local_path = None;
        track.cache_path = None;
        if let Ok(mut url) = url::Url::parse(&track.source) {
            let video = url
                .query_pairs()
                .find(|(key, _)| key == "v")
                .map(|(_, value)| value.into_owned());
            url.set_query(None);
            url.set_fragment(None);
            if matches!(track.platform.as_str(), "youtube" | "ytmusic")
                && let Some(video) = video
            {
                url.query_pairs_mut().append_pair("v", &video);
            }
            track.source = url.into();
        }
        track.cover = track.cover.filter(|address| {
            let Ok(url) = url::Url::parse(address) else {
                return false;
            };
            url.scheme() == "https"
                && url.query().is_none()
                && url.port().is_none()
                && url.username().is_empty()
                && url.password().is_none()
                && url.host_str().is_some_and(|host| {
                    [
                        "ytimg.com",
                        "googleusercontent.com",
                        "scdn.co",
                        "sndcdn.com",
                    ]
                    .iter()
                    .any(|domain| {
                        host == *domain
                            || host
                                .strip_suffix(domain)
                                .is_some_and(|prefix| prefix.ends_with('.'))
                    })
                })
        });
        track
    }

    pub fn from_library(library: &Library) -> Self {
        let history: Vec<_> = library
            .history
            .iter()
            .rev()
            .filter(|event| {
                library
                    .tracks
                    .get(&event.track_id)
                    .is_some_and(Self::online)
            })
            .take(1600)
            .cloned()
            .collect();
        let mut snapshot = Self {
            favorites: library.favorites.clone(),
            dislikes: library.dislikes.clone(),
            playlists: library.playlists.clone(),
            history: history.into_iter().rev().collect(),
            prefs: Prefs::of(library),
            ..Self::default()
        };
        for id in snapshot
            .favorites
            .iter()
            .chain(
                snapshot
                    .playlists
                    .values()
                    .flat_map(|playlist| &playlist.tracks),
            )
            .chain(snapshot.history.iter().map(|event| &event.track_id))
            .chain(&snapshot.dislikes)
        {
            if let Some(track) = library.tracks.get(id).filter(|track| Self::online(track)) {
                snapshot
                    .tracks
                    .entry(id.to_owned())
                    .or_insert_with(|| Self::portable(track.clone()));
            }
        }
        snapshot.retain_references();
        snapshot
    }

    /// Drops songs the snapshot has no details for, and repeats: an older phone app added some songs twice on every
    /// sync, until a playlist passed the server's size limit and the library stopped syncing.
    fn retain_references(&mut self) {
        let tracks = &self.tracks;
        let keep = |list: &mut Vec<String>| {
            let mut seen = HashSet::new();
            list.retain(|id| tracks.contains_key(id) && seen.insert(id.clone()));
        };
        keep(&mut self.favorites);
        keep(&mut self.dislikes);
        for playlist in self.playlists.values_mut() {
            keep(&mut playlist.tracks);
        }
        self.history
            .retain(|event| self.tracks.contains_key(&event.track_id));
    }

    /// Remembers a snapshot as what the cloud holds, after uploading it.
    pub fn remember(&self, library: &mut Library) {
        library.settings.insert(
            BASE_KEY.into(),
            serde_json::to_value(Base::of(self)).unwrap_or_default(),
        );
    }

    pub fn merge_into(mut self, library: &mut Library) {
        self.tracks
            .retain(|id, track| id == &track.id && Self::online(track));
        self.retain_references();
        let synced = Base::of(&self);
        // A skin picked later on another device replaces this one.
        if let Some(prefs) = self.prefs.take().filter(|p| p.at > Prefs::of(library).map_or(0, |mine| mine.at) && !p.skin.is_empty()) {
            let mut appearance = library.settings.get("appearance").cloned().unwrap_or_else(|| serde_json::json!({}));
            appearance["skin"] = serde_json::json!(prefs.skin);
            appearance["effects"] = serde_json::json!(prefs.effects);
            if let Some(lang) = prefs.lang {
                appearance["lang"] = serde_json::json!(lang);
            }
            library.settings.insert("appearance".into(), appearance);
            library.settings.insert("skin_at".into(), serde_json::json!(prefs.at));
        }
        let base: Option<Base> = library
            .settings
            .get(BASE_KEY)
            .and_then(|v| serde_json::from_value(v.clone()).ok());
        if let Some(base) = &base {
            // Deleted elsewhere: it was in the last synced copy and the cloud no longer has it.
            let cloud: HashSet<_> = self.favorites.iter().collect();
            let gone: HashSet<_> = base.favorites.iter().filter(|id| !cloud.contains(id)).collect();
            library.favorites.retain(|id| !gone.contains(id));
            library
                .playlists
                .retain(|id, _| !base.playlists.contains_key(id) || self.playlists.contains_key(id));
            for (id, was) in &base.playlists {
                if let (Some(now), Some(local)) = (self.playlists.get(id), library.playlists.get_mut(id)) {
                    let now: HashSet<_> = now.tracks.iter().collect();
                    local.tracks.retain(|t| !was.contains(t) || now.contains(t));
                }
            }
            // Deleted here: it was in the last synced copy and is missing now, so do not bring it back.
            let mine: HashSet<_> = library.favorites.iter().cloned().collect();
            self.favorites.retain(|id| mine.contains(id) || !base.favorites.contains(id));
            self.playlists.retain(|id, _| library.playlists.contains_key(id) || !base.playlists.contains_key(id));
            for (id, playlist) in self.playlists.iter_mut() {
                if let (Some(was), Some(local)) = (base.playlists.get(id), library.playlists.get(id)) {
                    playlist.tracks.retain(|t| local.tracks.contains(t) || !was.contains(t));
                }
            }
        }
        for (id, track) in self.tracks {
            library
                .tracks
                .entry(id)
                .or_insert_with(|| Self::portable(track));
        }
        for (id, playlist) in self.playlists {
            if id == playlist.id {
                let version = playlist.cover;
                let local = library.playlists.entry(id).or_insert(playlist);
                // The newest change to the picture wins, whichever device made it.
                if version.abs() > local.cover.abs() {
                    local.cover = version;
                }
            }
        }
        let mut favorites: HashSet<_> = library.favorites.iter().cloned().collect();
        library.favorites.extend(
            self.favorites
                .into_iter()
                .filter(|id| favorites.insert(id.clone())),
        );
        let mut disliked: HashSet<_> = library.dislikes.iter().cloned().collect();
        library.dislikes.extend(
            self.dislikes
                .into_iter()
                .filter(|id| disliked.insert(id.clone())),
        );
        library.favorites.retain(|id| !disliked.contains(id));
        let mut seen: HashSet<_> = library
            .history
            .iter()
            .map(|event| (event.track_id.clone(), event.started_at))
            .collect();
        library.history.extend(
            self.history
                .into_iter()
                .filter(|event| seen.insert((event.track_id.clone(), event.started_at))),
        );
        library.history.sort_by_key(|event| event.started_at);
        library
            .settings
            .insert(BASE_KEY.into(), serde_json::to_value(synced).unwrap_or_default());
    }
}
