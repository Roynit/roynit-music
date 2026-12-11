//! Groups (like Discord servers) with text channels and voice channels, kept on the Roynit ID server.
//!
//! A voice channel is a listening room: the first one in hosts and picks the music, and everyone hears it in step. The
//! room is followed with a long poll on its own thread; the playback in step is worked out by the app from the room's
//! clock (see `groups_ui`).
use riff_core::i18n::{tr, trf};
use super::friends::Person;
use reqwest::blocking::Client;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub struct Member {
    #[serde(flatten)]
    pub person: Person,
    pub joined_at: i64,
    pub host: bool,
}

#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub struct VoiceUser {
    pub id: String,
    pub host: bool,
}

#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub struct Channel {
    pub id: String,
    pub kind: String,
    pub name: String,
    /// The newest message id, to tell when there is something new.
    pub last: i64,
    pub voice: Option<Vec<VoiceUser>>,
}

#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub struct Group {
    pub id: String,
    pub name: String,
    pub owner: String,
    pub mine: bool,
    pub members: Vec<Member>,
    pub channels: Vec<Channel>,
}

/// A song in a room: always a YouTube Music video, which both the PC and the phone can play.
#[derive(Clone, Default, Deserialize, serde::Serialize, PartialEq)]
#[serde(default)]
pub struct RoomTrack {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub cover: Option<String>,
    pub duration: f64,
    pub source: String,
    pub platform: String,
}

#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub struct Request {
    pub id: i64,
    pub from: Person,
    pub track: RoomTrack,
}

#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub struct RoomState {
    pub version: i64,
    pub now_ms: i64,
    pub host: Option<String>,
    pub host_left_at: Option<i64>,
    pub grace: i64,
    pub present: bool,
    pub replaced: Option<Value>,
    pub members: Vec<Member>,
    pub track: Option<RoomTrack>,
    pub queue: Vec<RoomTrack>,
    pub started_ms: i64,
    pub paused_at_ms: Option<i64>,
    pub requests: Vec<Request>,
}

/// The voice channel this device is in.
pub struct Room {
    pub channel: String,
    pub group: String,
    pub state: Option<RoomState>,
    /// Server clock minus this PC's clock, in ms, measured on every answer.
    pub offset_ms: f64,
    stop: Arc<AtomicBool>,
    updates: mpsc::Receiver<Result<RoomState, String>>,
}

impl Room {
    /// Where the room's song is now, in seconds.
    pub fn position(&self) -> f64 {
        let Some(state) = &self.state else { return 0. };
        let now = state.paused_at_ms.map_or_else(|| now_ms() + self.offset_ms, |p| p as f64);
        ((now - state.started_ms as f64) / 1000.).max(0.)
    }

    pub fn is_host(&self, me: &str) -> bool {
        self.state.as_ref().and_then(|s| s.host.as_deref()) == Some(me)
    }
}

impl Drop for Room {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn now_ms() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0., |d| d.as_secs_f64() * 1000.)
}

enum Tag {
    Overview,
    Action,
    Voice(String),
}

type Reply = Result<Value, String>;

pub struct Groups {
    client: Client,
    endpoint: String,
    token: Option<String>,
    /// This install's id, so the server can tell this PC from the phone on the same account.
    pub device: String,
    pub list: Vec<Group>,
    pub loaded: bool,
    /// The voice channel this account is in on any device, as the server last said.
    pub elsewhere: Option<String>,
    pub room: Option<Room>,
    /// Set when another device of this account took over the voice channel.
    pub replaced: bool,
    pub notice: Option<(String, bool)>,
    /// Set when a group was just created, so the page can open it.
    pub created: Option<String>,
    calls: Vec<(Tag, mpsc::Receiver<Reply>)>,
    next_overview: Instant,
    /// Woken when the room changes, so the app redraws (and follows the music) at once.
    pub ctx: Option<eframe::egui::Context>,
}

impl Groups {
    pub fn new(device: String) -> Self {
        let client = Client::builder().timeout(Duration::from_secs(25)).redirect(reqwest::redirect::Policy::none()).build().expect("groups HTTP client");
        Self {
            client,
            endpoint: String::new(),
            token: None,
            device,
            list: Vec::new(),
            loaded: false,
            elsewhere: None,
            room: None,
            replaced: false,
            notice: None,
            created: None,
            calls: Vec::new(),
            next_overview: Instant::now(),
            ctx: None,
        }
    }

    pub fn follow(&mut self, endpoint: &str, token: Option<&str>) {
        if self.token.as_deref() == token && self.endpoint == endpoint {
            return;
        }
        let device = std::mem::take(&mut self.device);
        let ctx = self.ctx.take();
        *self = Self::new(device);
        self.ctx = ctx;
        self.endpoint = endpoint.to_owned();
        self.token = token.map(str::to_owned);
    }

    pub fn group(&self, id: &str) -> Option<&Group> {
        self.list.iter().find(|g| g.id == id)
    }

    fn call(&mut self, tag: Tag, method: reqwest::Method, path: String, body: Option<Value>) {
        let Some(token) = self.token.clone() else { return };
        let (client, address) = (self.client.clone(), format!("{}{path}", self.endpoint));
        let (tx, rx) = mpsc::channel();
        self.calls.push((tag, rx));
        std::thread::spawn(move || {
            let _ = tx.send(request(&client, &token, method, &address, body));
        });
    }

    pub fn refresh(&mut self) {
        self.next_overview = Instant::now();
    }

    /// Once a frame: collect answers and keep the group list fresh (every few seconds while the page is open).
    pub fn tick(&mut self, watching: bool) {
        if self.token.is_none() {
            return;
        }
        let mut finished = Vec::new();
        let mut i = 0;
        while i < self.calls.len() {
            match self.calls[i].1.try_recv() {
                Ok(result) => finished.push((self.calls.remove(i).0, result)),
                Err(mpsc::TryRecvError::Empty) => i += 1,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.calls.remove(i);
                }
            }
        }
        for (tag, result) in finished {
            match (tag, result) {
                (Tag::Overview | Tag::Action, Ok(data)) if data.get("groups").is_some() => self.take_overview(&data),
                (Tag::Voice(_), Ok(data)) => {
                    if let Ok(state) = serde_json::from_value::<RoomState>(data) {
                        self.take_room(state);
                    }
                }
                (_, Ok(_)) => {}
                (_, Err(error)) => self.notice = Some((error, true)),
            }
        }
        if let Some(room) = &mut self.room {
            let mut updates = Vec::new();
            while let Ok(update) = room.updates.try_recv() {
                updates.push(update);
            }
            for update in updates {
                match update {
                    Ok(state) => self.take_room(state),
                    Err(error) => self.notice = Some((error, true)),
                }
            }
        }
        let busy = self.calls.iter().any(|(t, _)| matches!(t, Tag::Overview));
        if Instant::now() >= self.next_overview && !busy {
            self.next_overview = Instant::now() + Duration::from_secs(if watching { 5 } else { 30 });
            self.call(Tag::Overview, reqwest::Method::GET, "/groups".into(), None);
        }
    }

    fn take_overview(&mut self, data: &Value) {
        self.list = serde_json::from_value(data["groups"].clone()).unwrap_or_default();
        self.elsewhere = data["voice"]["channel"].as_str().map(str::to_owned);
        self.loaded = true;
        if let Some(id) = data["created"].as_str() {
            self.created = Some(id.to_owned());
        }
    }

    fn take_room(&mut self, state: RoomState) {
        let Some(room) = &mut self.room else { return };
        if state.replaced.is_some() && !state.present {
            // This account joined from another device: this PC steps out.
            self.replaced = true;
            self.room = None;
            self.notice = Some((tr("You joined the voice channel from another device.").into(), false));
            self.refresh();
            return;
        }
        if state.version < room.state.as_ref().map_or(-1, |s| s.version) {
            return;
        }
        room.offset_ms = state.now_ms as f64 - now_ms();
        room.state = Some(state);
    }

    // ---- groups and channels ----

    pub fn create(&mut self, name: &str) {
        self.call(Tag::Action, reqwest::Method::POST, "/groups".into(), Some(json!({"name":name})));
    }
    pub fn rename(&mut self, group: &str, name: &str) {
        self.call(Tag::Action, reqwest::Method::PATCH, format!("/groups/{group}"), Some(json!({"name":name})));
    }
    pub fn delete(&mut self, group: &str) {
        self.call(Tag::Action, reqwest::Method::DELETE, format!("/groups/{group}"), None);
    }
    pub fn add_member(&mut self, group: &str, person: &str) {
        self.call(Tag::Action, reqwest::Method::POST, format!("/groups/{group}/members"), Some(json!({"id":person})));
    }
    pub fn remove_member(&mut self, group: &str, person: &str) {
        self.call(Tag::Action, reqwest::Method::DELETE, format!("/groups/{group}/members/{person}"), None);
    }
    pub fn add_channel(&mut self, group: &str, kind: &str, name: &str) {
        self.call(Tag::Action, reqwest::Method::POST, format!("/groups/{group}/channels"), Some(json!({"kind":kind,"name":name})));
    }
    pub fn delete_channel(&mut self, channel: &str) {
        self.call(Tag::Action, reqwest::Method::DELETE, format!("/channels/{channel}"), None);
    }

    // ---- voice ----

    pub fn join(&mut self, group: &str, channel: &str) {
        if self.room.as_ref().is_some_and(|r| r.channel == channel) {
            return;
        }
        self.leave();
        let Some(token) = self.token.clone() else { return };
        let (tx, rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let (client, endpoint, device, id, flag) = (self.client.clone(), self.endpoint.clone(), self.device.clone(), channel.to_owned(), stop.clone());
        let ctx = self.ctx.clone();
        let wake = move || {
            if let Some(ctx) = &ctx {
                ctx.request_repaint();
            }
        };
        // One thread joins, then follows the room with long polls until told to stop or the place is taken over.
        std::thread::spawn(move || {
            let join = request(&client, &token, reqwest::Method::POST, &format!("{endpoint}/voice/{id}/join?device={device}"), Some(json!({})));
            let mut version = -1;
            match join.and_then(|v| serde_json::from_value::<RoomState>(v).map_err(|_| tr("Roynit ID is unavailable right now.").to_owned())) {
                Ok(state) => {
                    version = state.version;
                    if tx.send(Ok(state)).is_err() {
                        return;
                    }
                    wake();
                }
                Err(error) => {
                    let _ = tx.send(Err(error));
                    wake();
                    return;
                }
            }
            let mut failures = 0;
            while !flag.load(Ordering::Relaxed) {
                let poll = request(&client, &token, reqwest::Method::GET, &format!("{endpoint}/voice/{id}?device={device}&version={version}"), None);
                if flag.load(Ordering::Relaxed) {
                    return;
                }
                match poll.and_then(|v| serde_json::from_value::<RoomState>(v).map_err(|_| "bad answer".to_owned())) {
                    Ok(state) => {
                        failures = 0;
                        version = state.version;
                        let done = state.replaced.is_some() && !state.present;
                        if tx.send(Ok(state)).is_err() {
                            return;
                        }
                        wake();
                        if done {
                            return;
                        }
                    }
                    Err(_) => {
                        failures += 1;
                        std::thread::sleep(Duration::from_secs(if failures > 3 { 5 } else { 1 }));
                    }
                }
            }
        });
        self.replaced = false;
        self.room = Some(Room { channel: channel.to_owned(), group: group.to_owned(), state: None, offset_ms: 0., stop, updates: rx });
        self.refresh();
    }

    pub fn leave(&mut self) {
        if let Some(room) = self.room.take() {
            let channel = room.channel.clone();
            drop(room);
            self.call(Tag::Action, reqwest::Method::POST, format!("/voice/{channel}/leave?device={}", self.device), Some(json!({})));
            self.refresh();
        }
    }

    /// Host controls: "play", "enqueue", "next", "pause", "resume", "seek", "remove".
    pub fn control(&mut self, action: &str, tracks: &[RoomTrack], extra: Value) {
        let Some(channel) = self.room.as_ref().map(|r| r.channel.clone()) else { return };
        let mut body = json!({"action":action,"tracks":tracks});
        if let (Some(map), Some(more)) = (body.as_object_mut(), extra.as_object()) {
            map.extend(more.clone());
        }
        self.call(Tag::Voice(channel.clone()), reqwest::Method::POST, format!("/voice/{channel}/control?device={}", self.device), Some(body));
    }

    /// Ask the host for a song.
    pub fn request_song(&mut self, track: &RoomTrack) {
        let Some(channel) = self.room.as_ref().map(|r| r.channel.clone()) else { return };
        self.call(Tag::Voice(channel.clone()), reqwest::Method::POST, format!("/voice/{channel}/requests?device={}", self.device), Some(json!({"track":track})));
        self.notice = Some((trf("Asked the host to play {}.", &[&track.title]), false));
    }

    pub fn answer(&mut self, request: i64, accept: bool) {
        let Some(channel) = self.room.as_ref().map(|r| r.channel.clone()) else { return };
        self.call(Tag::Voice(channel.clone()), reqwest::Method::POST, format!("/voice/{channel}/requests/{request}?device={}", self.device), Some(json!({"accept":accept})));
    }
}

fn request(client: &Client, token: &str, method: reqwest::Method, address: &str, body: Option<Value>) -> Reply {
    let mut request = client.request(method, address).bearer_auth(token);
    if let Some(body) = body {
        request = request.json(&body);
    }
    let response = request.send().map_err(|_| tr("Could not reach Roynit ID.").to_owned())?;
    let status = response.status();
    let data: Value = response.json().map_err(|_| tr("Roynit ID is unavailable right now.").to_owned())?;
    if status.is_success() { Ok(data) } else { Err(data["error"].as_str().unwrap_or(tr("That did not work.")).to_owned()) }
}
