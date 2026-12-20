//! Friends, what each friend is listening to, and direct messages, all kept on the Roynit ID server.
//! Everything runs on short-lived worker threads; the UI only reads the latest snapshot.
use reqwest::blocking::Client;
use riff_core::model::Track;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, mpsc},
    time::{Duration, Instant},
};

#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub struct Person {
    pub id: String,
    pub username: String,
    pub display_name: String,
    pub bio: String,
    pub avatar_version: u64,
    pub banner_version: u64,
    /// Friends you have in common; only filled in for suggestions.
    pub mutual: u32,
    /// What they wear from the shop: kind -> "item:variant".
    pub equipped: HashMap<String, String>,
}

#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub struct Listening {
    pub title: String,
    pub artist: String,
    pub cover: Option<String>,
    pub duration: f64,
    pub position: f64,
    pub playing: bool,
    pub at: i64,
}

#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub struct Friend {
    #[serde(flatten)]
    pub person: Person,
    pub online: bool,
    pub listening: Option<Listening>,
    pub last_seen: Option<i64>,
    /// The quick icon the two of you share (None = the thumbs up).
    pub quick: Option<String>,
}

#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub struct Message {
    pub id: i64,
    pub mine: bool,
    pub body: String,
    pub at: i64,
    /// The message this one answers.
    pub reply: Option<Quote>,
    /// A photo or voice message, when this is one.
    pub media: Option<Media>,
    /// Who wrote it, in a group channel (a direct message is between the two of you).
    pub sender: Option<Person>,
}

/// Where a conversation lives on the server: a friend's id for direct messages, or "ch:" and a channel id for a group
/// channel. Answers the address for its messages and the one for its photos and voice messages.
fn paths(key: &str) -> (String, String) {
    match key.strip_prefix("ch:") {
        Some(channel) => (format!("/channels/{channel}/messages"), format!("/channels/{channel}/media")),
        None => (format!("/messages/{key}"), format!("/messages/{key}/media")),
    }
}

/// A photo or a voice message in a conversation. The file is kept for 30 days; after that it is shown as expired.
#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub struct Media {
    pub kind: String,
    pub url: String,
    pub seconds: i64,
    pub expired: bool,
    /// The copy of a photo kept on this PC from when it was sent, so it shows at once and never has to be fetched back.
    #[serde(skip)]
    pub local: Option<Arc<[u8]>>,
    /// Still being sent.
    #[serde(skip)]
    pub pending: bool,
}

/// What to send as a photo or voice message.
pub enum Outgoing {
    Photo(std::path::PathBuf),
    Voice(super::voice::Clip),
}

#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub struct Quote {
    pub id: i64,
    pub mine: bool,
    pub body: String,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Snapshot {
    now: i64,
    friends: Vec<Friend>,
    incoming: Vec<Person>,
    outgoing: Vec<Person>,
    blend_requests: Vec<Person>,
    unread: HashMap<String, u32>,
    #[serde(default)]
    latest: HashMap<String, String>,
}

#[derive(Default)]
pub struct Chat {
    pub messages: Vec<Message>,
    pub draft: String,
    /// Reactions by message id: (emoji, whether it is mine).
    pub reactions: HashMap<i64, Vec<(String, bool)>>,
    /// The message the next one will answer.
    pub replying: Option<Message>,
    /// Scroll to the newest message on the next frame.
    pub stick: bool,
    loaded: bool,
}

/// The song this person is playing right now, as it is shared with friends.
#[derive(Clone, PartialEq, Default)]
pub struct Playing {
    pub title: String,
    pub artist: String,
    pub cover: Option<String>,
    pub duration: f64,
    pub playing: bool,
}

fn now_seconds() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

enum Tag {
    Social,
    Suggest,
    Presence,
    Chat(String),
    Send(String),
    /// A photo or voice message on its way: the chat and the negative id of the placeholder shown meanwhile.
    Media(String, i64),
    Act(String),
    Taste(String),
    Person(String),
    Shop,
    Quests,
    ShopAct,
    React,
    /// The lyric looks of the account (GET), or saving them (PUT).
    Lyrics,
}

type Reply = Result<Value, String>;

/// Messages already announced: friend id to (how many were unread, a mark of the newest text).
pub type Rung = HashMap<String, (u32, u32)>;

pub struct Social {
    client: Client,
    endpoint: String,
    token: Option<String>,
    calls: Vec<(Tag, mpsc::Receiver<Reply>)>,
    pub friends: Vec<Friend>,
    pub incoming: Vec<Person>,
    pub outgoing: Vec<Person>,
    /// Friends who asked to Blend with your music, waiting for your answer.
    pub blend_requests: Vec<Person>,
    /// People you may know: friends of your friends.
    pub suggestions: Vec<Person>,
    /// A friend's favourite songs, fetched for Blend: the friend's name and the songs. The app takes it once.
    pub taste: Option<(String, Vec<Track>)>,
    pub unread: HashMap<String, u32>,
    /// Profile details (friends you share, join dates) by person id, fetched once when a profile card opens.
    pub people: HashMap<String, Value>,
    /// The Orbs shop (balance, what you own and wear, prices) and today's quests, as the server last said.
    pub shop: Option<Value>,
    shop_asked: Option<Instant>,
    pub quests: Option<Value>,
    pub shop_notice: Option<(String, bool)>,
    /// Set when a buy or equip answered, so the app can update what the account wears.
    pub equipped_changed: Option<Value>,
    people_asked: std::collections::HashSet<String>,
    /// The newest unread message of each friend, for the notification text.
    latest: HashMap<String, String>,
    /// How many unread messages each friend already rang for.
    pub chats: HashMap<String, Chat>,
    /// Seconds the server clock was ahead of the sender's last heartbeat when the snapshot arrived.
    server_now: i64,
    snapshot_at: Instant,
    pub loaded: bool,
    pub notice: Option<(String, bool)>,
    pub invisible: bool,
    next_social: Instant,
    next_suggest: Instant,
    next_lyrics: Instant,
    /// The account's lyric looks as the server last sent them; the app takes them from here.
    pub lyric_styles: Option<Value>,
    next_presence: Instant,
    next_chat: Instant,
    shared: Option<Playing>,
    shared_position: f64,
    send_presence: bool,
    /// Photos prepared on worker threads, as the placeholder they belong to and the bytes to show at once.
    previews: Arc<Mutex<Vec<(i64, Arc<[u8]>)>>>,
    placeholder: i64,
}

impl Social {
    pub fn new() -> Self {
        let client = Client::builder()
            .timeout(Duration::from_secs(12))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .expect("friends HTTP client");
        let now = Instant::now();
        Self {
            client,
            endpoint: String::new(),
            token: None,
            calls: Vec::new(),
            friends: Vec::new(),
            incoming: Vec::new(),
            outgoing: Vec::new(),
            blend_requests: Vec::new(),
            suggestions: Vec::new(),
            taste: None,
            unread: HashMap::new(),
            people: HashMap::new(),
            shop: None,
            shop_asked: None,
            quests: None,
            shop_notice: None,
            equipped_changed: None,
            people_asked: Default::default(),
            latest: HashMap::new(),
            chats: HashMap::new(),
            server_now: 0,
            snapshot_at: now,
            loaded: false,
            notice: None,
            invisible: false,
            next_social: now,
            next_suggest: now,
            next_lyrics: now,
            lyric_styles: None,
            next_presence: now,
            next_chat: now,
            shared: None,
            shared_position: 0.,
            send_presence: true,
            previews: Arc::default(),
            placeholder: -1,
        }
    }

    /// Follows the signed-in account; a different (or no) session clears everything from the old one.
    pub fn follow(&mut self, endpoint: &str, token: Option<&str>) {
        if self.token.as_deref() == token && self.endpoint == endpoint {
            return;
        }
        let client = self.client.clone();
        *self = Self::new();
        self.client = client;
        self.endpoint = endpoint.to_owned();
        self.token = token.map(str::to_owned);
    }

    pub fn signed_in(&self) -> bool {
        self.token.is_some()
    }

    pub fn avatar_uri(&self, person: &Person) -> Option<String> {
        (person.avatar_version > 0)
            .then(|| format!("{}/avatar/{}?v={}", self.endpoint, person.id, person.avatar_version))
    }

    pub fn banner_uri(&self, person: &Person) -> Option<String> {
        (person.banner_version > 0)
            .then(|| format!("{}/banner/{}?v={}", self.endpoint, person.id, person.banner_version))
    }

    pub fn requests(&self) -> usize {
        self.incoming.len() + self.blend_requests.len()
    }

    /// Messages not announced yet, as (friend's name, text), skipping the chat being read. `rung` is what was
    /// announced before, per friend: how many were unread and a mark of the newest one.
    pub fn fresh_messages(&self, reading: Option<&str>, rung: &mut Rung) -> Vec<(String, String)> {
        // Nothing is known before the first answer; an empty list then does not mean everything was read.
        if !self.loaded {
            return Vec::new();
        }
        // FNV-1a: the text itself is not written to disk.
        let mark = |id: &str| self.latest.get(id).map_or("", String::as_str).bytes().fold(2166136261_u32, |h, b| (h ^ b as u32).wrapping_mul(16777619));
        let mut out = Vec::new();
        for (id, count) in &self.unread {
            let (seen, newest) = rung.get(id).copied().unwrap_or_default();
            // The same count with another text: those were read on another device and a new one came.
            if (*count > seen || (*count == seen && newest != mark(id))) && reading != Some(id.as_str()) {
                let name = self.friends.iter().find(|f| &f.person.id == id).map(|f| f.person.display_name.clone()).unwrap_or_else(|| "New message".into());
                let mut text = self.latest.get(id).cloned().filter(|t| !t.is_empty()).unwrap_or_else(|| "Sent you a message".into());
                if *count > 1 {
                    text.push_str(&format!("  (+{})", count - 1));
                }
                out.push((name, text));
            }
        }
        // Friends whose messages were read drop out, so their next message rings again.
        *rung = self.unread.iter().map(|(id, count)| (id.clone(), (*count, mark(id)))).collect();
        out
    }

    pub fn unread_total(&self) -> u32 {
        self.unread.values().sum()
    }

    pub fn friend(&self, id: &str) -> Option<&Friend> {
        self.friends.iter().find(|f| f.person.id == id)
    }

    /// Seconds into the song a friend is on now, moving forward while it plays.
    pub fn position_of(&self, listening: &Listening) -> f64 {
        if !listening.playing {
            return listening.position;
        }
        let behind = (self.server_now - listening.at).max(0) as f64 + self.snapshot_at.elapsed().as_secs_f64();
        (listening.position + behind).min(listening.duration.max(listening.position))
    }

    fn call(&mut self, tag: Tag, method: reqwest::Method, path: String, body: Option<Value>) {
        let Some(token) = self.token.clone() else {
            return;
        };
        let (client, address) = (self.client.clone(), format!("{}{path}", self.endpoint));
        let (tx, rx) = mpsc::channel();
        self.calls.push((tag, rx));
        std::thread::spawn(move || {
            let result = (|| {
                let mut request = client.request(method, address).bearer_auth(token);
                if matches!(path.as_str(), "/shop" | "/shop/buy" | "/me/equip") {
                    request = request.header("X-Roy-Lyric-Renderer", "frost-bell-1");
                }
                if let Some(body) = body {
                    request = request.json(&body);
                }
                let response = request.send().map_err(|_| "Could not reach Roynit ID.".to_owned())?;
                let status = response.status();
                let data: Value = response
                    .json()
                    .map_err(|_| "Roynit ID is unavailable right now.".to_owned())?;
                if status.is_success() {
                    Ok(data)
                } else {
                    Err(data["error"].as_str().unwrap_or("That did not work.").to_owned())
                }
            })();
            let _ = tx.send(result);
        });
    }

    pub fn add_friend(&mut self, username: &str) {
        let body = json!({"username":username});
        self.call(Tag::Act("request".into()), reqwest::Method::POST, "/friends/request".into(), Some(body));
    }

    pub fn answer(&mut self, id: &str, accept: bool) {
        let path = if accept { "/friends/accept" } else { "/friends/decline" };
        let note = if accept { "accepted" } else { "declined" };
        self.call(Tag::Act(note.into()), reqwest::Method::POST, path.into(), Some(json!({"id":id})));
    }

    /// Lets a friend (or not) blend with your music.
    pub fn answer_blend(&mut self, id: &str, accept: bool) {
        let note = if accept { "blend-allowed" } else { "blend-declined" };
        self.call(Tag::Act(note.into()), reqwest::Method::POST, format!("/blend/{id}/answer"), Some(json!({"accept":accept})));
    }

    /// Asks for what a friend loves most, so the app can blend it with your own music.
    pub fn fetch_taste(&mut self, id: &str, name: &str) {
        self.call(Tag::Taste(name.to_owned()), reqwest::Method::GET, format!("/friends/{id}/taste"), None);
    }

    /// Saves the lyric looks for the account, so the other devices pick them up.
    pub fn put_lyrics(&mut self, styles: Value) {
        self.call(Tag::Lyrics, reqwest::Method::PUT, "/me/lyrics".into(), Some(styles));
    }

    /// Asks for the shop once when nothing is known yet (again after a while if that failed).
    pub fn want_shop(&mut self) {
        if self.shop.is_none() && self.token.is_some() && self.shop_asked.is_none_or(|at| at.elapsed() > Duration::from_secs(30)) {
            self.shop_asked = Some(Instant::now());
            self.refresh_shop();
        }
    }

    pub fn refresh_shop(&mut self) {
        self.call(Tag::Shop, reqwest::Method::GET, "/shop".into(), None);
        self.call(Tag::Quests, reqwest::Method::GET, "/quests".into(), None);
    }

    /// A buy, an equip or a quest claim.
    pub fn shop_act(&mut self, path: &str, body: Value) {
        self.call(Tag::ShopAct, reqwest::Method::POST, path.into(), Some(body));
    }

    /// Fetches someone's profile details the first time their card is shown.
    pub fn want_person(&mut self, id: &str) {
        if self.people_asked.insert(id.to_owned()) {
            self.call(Tag::Person(id.to_owned()), reqwest::Method::GET, format!("/people/{id}"), None);
        }
    }

    pub fn remove(&mut self, id: &str) {
        self.chats.remove(id);
        self.call(Tag::Act("removed".into()), reqwest::Method::DELETE, format!("/friends/{id}"), None);
    }

    pub fn send(&mut self, id: &str) {
        let Some(chat) = self.chats.get_mut(id) else {
            return;
        };
        let body = chat.draft.trim().to_owned();
        if body.is_empty() {
            return;
        }
        chat.draft.clear();
        // Show it at once; the server's answer replaces this placeholder (its id is negative).
        let reply = chat.replying.take();
        let quote = reply.as_ref().map(|m| Quote { id: m.id, mine: m.mine, body: m.body.chars().take(120).collect() });
        chat.messages.push(Message { id: -1, mine: true, body: body.clone(), at: now_seconds(), reply: quote, media: None, sender: None });
        chat.stick = true;
        let mut payload = json!({"body":body});
        if let Some(target) = reply.filter(|m| m.id > 0) {
            payload["reply_to"] = json!(target.id);
        }
        self.call(Tag::Send(id.to_owned()), reqwest::Method::POST, paths(id).0, Some(payload));
    }

    /// Reacts to a message with an emoji (None takes your reaction back). Shown at once; the server catches up.
    pub fn react(&mut self, id: &str, message: i64, emoji: Option<&str>) {
        if message <= 0 {
            return;
        }
        if let Some(chat) = self.chats.get_mut(id) {
            let list = chat.reactions.entry(message).or_default();
            list.retain(|(_, mine)| !mine);
            if let Some(e) = emoji {
                list.push((e.to_owned(), true));
            }
        }
        self.call(Tag::React, reqwest::Method::POST, format!("/messages/{id}/{message}/react"), Some(json!({"emoji": emoji})));
    }

    /// Sets the quick icon for you and this friend: shown at once, saved on the server for both of you.
    pub fn set_quick(&mut self, id: &str, emoji: &str) {
        if let Some(friend) = self.friends.iter_mut().find(|f| f.person.id == id) {
            friend.quick = Some(emoji.to_owned());
        }
        self.call(Tag::React, reqwest::Method::PUT, format!("/messages/{id}/quick"), Some(json!({"emoji": emoji})));
    }

    /// Sends a photo or a voice message. A placeholder shows in the chat at once (a photo shows itself as soon as it is
    /// shrunk) and the server's answer replaces it.
    pub fn send_media(&mut self, id: &str, what: Outgoing, reply: Option<i64>) {
        let Some(token) = self.token.clone() else {
            return;
        };
        let photo = matches!(what, Outgoing::Photo(_));
        let seconds = match &what {
            Outgoing::Voice(clip) => (clip.samples.len() as f32 / clip.rate as f32).round() as i64,
            Outgoing::Photo(_) => 0,
        };
        self.placeholder -= 1;
        let mark = self.placeholder;
        let chat = self.chats.entry(id.to_owned()).or_default();
        let quote = reply.filter(|r| *r > 0).and_then(|r| chat.messages.iter().find(|m| m.id == r)).map(|m| Quote { id: m.id, mine: m.mine, body: m.body.chars().take(120).collect() });
        chat.messages.push(Message {
            id: mark,
            mine: true,
            body: if photo { "\u{1F4F7} Photo" } else { "\u{1F3A4} Voice message" }.into(),
            at: now_seconds(),
            reply: quote,
            media: Some(Media { kind: if photo { "image" } else { "voice" }.into(), seconds, pending: true, ..Default::default() }),
            sender: None,
        });
        chat.stick = true;
        let mut address = format!("{}{}?kind={}", self.endpoint, paths(id).1, if photo { "image" } else { "voice" });
        if seconds > 0 {
            address.push_str(&format!("&seconds={seconds}"));
        }
        if let Some(target) = reply.filter(|r| *r > 0) {
            address.push_str(&format!("&reply_to={target}"));
        }
        let (client, previews) = (self.client.clone(), self.previews.clone());
        let (tx, rx) = mpsc::channel();
        self.calls.push((Tag::Media(id.to_owned(), mark), rx));
        std::thread::spawn(move || {
            let result = (|| {
                let (bytes, kind) = match what {
                    Outgoing::Photo(path) => {
                        let picture = image::open(&path).map_err(|_| "That file is not a supported picture.".to_owned())?;
                        let picture = if picture.width().max(picture.height()) > 1080 { picture.resize(1080, 1080, image::imageops::FilterType::Lanczos3) } else { picture };
                        let rgb = picture.to_rgb8();
                        let mut bytes = Vec::new();
                        for quality in [80, 70, 60, 50, 40] {
                            bytes.clear();
                            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, quality).encode_image(&rgb).map_err(|_| "Could not prepare that picture.".to_owned())?;
                            if bytes.len() <= 260_000 {
                                break;
                            }
                        }
                        if bytes.len() > 440_000 {
                            return Err("That picture is too detailed. Try a simpler one.".to_owned());
                        }
                        if let Ok(mut list) = previews.lock() {
                            list.push((mark, Arc::from(bytes.as_slice())));
                        }
                        (bytes, "image/jpeg")
                    }
                    Outgoing::Voice(clip) => (super::voice::encode(clip)?.0, "audio/mp4"),
                };
                let response = client
                    .post(address)
                    .timeout(Duration::from_secs(60))
                    .bearer_auth(token)
                    .header("content-type", kind)
                    .body(bytes)
                    .send()
                    .map_err(|_| "Could not reach Roynit ID.".to_owned())?;
                let status = response.status();
                let data: Value = response.json().map_err(|_| "Roynit ID is unavailable right now.".to_owned())?;
                if status.is_success() { Ok(data) } else { Err(data["error"].as_str().unwrap_or("That did not work.").to_owned()) }
            })();
            let _ = tx.send(result);
        });
    }

    /// Plays a voice message (or stops it, when it is the one playing).
    pub fn play_voice(&self, url: &str) {
        super::voice::toggle(self.client.clone(), url.to_owned());
    }

    pub fn open_chat(&mut self, id: &str) {
        let chat = self.chats.entry(id.to_owned()).or_default();
        chat.stick = true;
        self.next_chat = Instant::now();
    }

    pub fn set_invisible(&mut self, invisible: bool) {
        self.invisible = invisible;
        self.send_presence = true;
    }

    /// Once a frame: collect replies, then start whichever refreshes are due.
    /// `watching` is true while the Friends page is open; `open` is the chat on screen.
    pub fn tick(&mut self, watching: bool, open: Option<&str>, now_playing: Option<(Playing, f64)>) {
        if self.token.is_none() {
            return;
        }
        self.drain();
        let now = Instant::now();
        let busy = |calls: &[(Tag, mpsc::Receiver<Reply>)], f: fn(&Tag) -> bool| calls.iter().any(|(t, _)| f(t));
        if now >= self.next_social && !busy(&self.calls, |t| matches!(t, Tag::Social)) {
            self.next_social = now + Duration::from_secs(if watching { 4 } else { 20 });
            self.call(Tag::Social, reqwest::Method::GET, "/social".into(), None);
        }
        if now >= self.next_lyrics && !busy(&self.calls, |t| matches!(t, Tag::Lyrics)) {
            self.next_lyrics = now + Duration::from_secs(120);
            self.call(Tag::Lyrics, reqwest::Method::GET, "/me/lyrics".into(), None);
        }
        if now >= self.next_suggest && !busy(&self.calls, |t| matches!(t, Tag::Suggest)) {
            self.next_suggest = now + Duration::from_secs(90);
            self.call(Tag::Suggest, reqwest::Method::GET, "/friends/suggestions".into(), None);
        }
        if let Some(id) = open.map(str::to_owned)
            && now >= self.next_chat
            && !busy(&self.calls, |t| matches!(t, Tag::Chat(_)))
        {
            self.next_chat = now + Duration::from_millis(1200);
            let chat = self.chats.entry(id.clone()).or_default();
            let after = if chat.loaded { chat.messages.iter().map(|m| m.id).max().unwrap_or(0).max(0) } else { 0 };
            self.call(
                Tag::Chat(id.clone()),
                reqwest::Method::GET,
                format!("{}?after={after}&read=1", paths(&id).0),
                None,
            );
        }
        let (playing, position) = now_playing.map_or((None, 0.), |(p, pos)| (Some(p), pos));
        // Heartbeat: right away when the song or its play/pause state changes, otherwise every 25 s.
        if playing != self.shared {
            self.send_presence = true;
        }
        if (self.send_presence || now >= self.next_presence)
            && !busy(&self.calls, |t| matches!(t, Tag::Presence))
        {
            self.send_presence = false;
            self.next_presence = now + Duration::from_secs(25);
            self.shared = playing.clone();
            self.shared_position = position;
            let listening = playing.map(|p| {
                json!({"title":p.title,"artist":p.artist,"cover":p.cover,"duration":p.duration,
                    "position":position,"playing":p.playing})
            });
            let body = json!({"invisible":self.invisible,"listening":listening});
            self.call(Tag::Presence, reqwest::Method::PUT, "/presence".into(), Some(body));
        }
    }

    fn drain(&mut self) {
        let ready: Vec<_> = self.previews.lock().map(|mut l| std::mem::take(&mut *l)).unwrap_or_default();
        for (mark, bytes) in ready {
            for chat in self.chats.values_mut() {
                if let Some(media) = chat.messages.iter_mut().find(|m| m.id == mark).and_then(|m| m.media.as_mut()) {
                    media.local = Some(bytes.clone());
                    chat.stick = true;
                }
            }
        }
        let mut finished = Vec::new();
        let mut index = 0;
        while index < self.calls.len() {
            match self.calls[index].1.try_recv() {
                Ok(result) => {
                    let (tag, _) = self.calls.remove(index);
                    finished.push((tag, result));
                }
                Err(mpsc::TryRecvError::Empty) => index += 1,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.calls.remove(index);
                }
            }
        }
        for (tag, result) in finished {
            self.apply(tag, result);
        }
    }

    fn apply(&mut self, tag: Tag, result: Reply) {
        match (tag, result) {
            (Tag::Social, Ok(data)) => {
                if let Ok(snapshot) = serde_json::from_value::<Snapshot>(data) {
                    (self.friends, self.incoming, self.outgoing, self.unread, self.latest) =
                        (snapshot.friends, snapshot.incoming, snapshot.outgoing, snapshot.unread, snapshot.latest);
                    self.blend_requests = snapshot.blend_requests;
                    self.server_now = snapshot.now;
                    self.snapshot_at = Instant::now();
                    self.loaded = true;
                }
            }
            (Tag::Lyrics, Ok(data)) => {
                if data["styles"].is_object() {
                    self.lyric_styles = Some(data["styles"].clone());
                }
            }
            (Tag::Suggest, Ok(data)) => {
                self.suggestions = serde_json::from_value(data["suggestions"].clone()).unwrap_or_default();
            }
            (Tag::Chat(id), Ok(data)) => {
                // The quick icon is shared with this friend: whatever either of you picked, on any device.
                if data.get("quick").is_some()
                    && let Some(friend) = self.friends.iter_mut().find(|f| f.person.id == id)
                {
                    friend.quick = data["quick"].as_str().map(str::to_owned);
                }
                let fresh: Vec<Message> =
                    serde_json::from_value(data["messages"].clone()).unwrap_or_default();
                let chat = self.chats.entry(id.clone()).or_default();
                let last = chat.messages.iter().map(|m| m.id).max().unwrap_or(0);
                let fresh: Vec<Message> = fresh.into_iter().filter(|m| m.id > last).collect();
                let any = !fresh.is_empty();
                for message in fresh.iter().filter(|m| m.mine && m.media.is_none()) {
                    if let Some(at) = chat.messages.iter().position(|m| m.id < 0 && m.media.is_none() && m.body == message.body) {
                        chat.messages.remove(at);
                    }
                }
                chat.messages.extend(fresh);
                // The server sends the reactions of the newest messages every time; those messages take them as they are.
                if let Some(map) = data["reactions"].as_object() {
                    let newest = chat.messages.iter().map(|m| m.id).max().unwrap_or(0);
                    for m in chat.messages.iter().filter(|m| m.id > 0 && m.id >= newest - 60) {
                        let list: Vec<(String, bool)> = map
                            .get(&m.id.to_string())
                            .and_then(Value::as_array)
                            .map(|a| a.iter().filter_map(|r| Some((r["emoji"].as_str()?.to_owned(), r["mine"].as_bool().unwrap_or(false)))).collect())
                            .unwrap_or_default();
                        chat.reactions.insert(m.id, list);
                    }
                }
                chat.loaded = true;
                chat.stick |= any;
                if any {
                    self.unread.remove(&id);
                }
            }
            (Tag::Send(id), Ok(data)) => {
                if let Ok(mut message) = serde_json::from_value::<Message>(data) {
                    let chat = self.chats.entry(id).or_default();
                    if let Some(at) = chat.messages.iter().position(|m| m.id < 0 && m.media.is_none() && m.body == message.body) {
                        // The server does not echo the quote back; the placeholder still has it.
                        message.reply = chat.messages.remove(at).reply;
                    }
                    if chat.messages.iter().all(|m| m.id != message.id) {
                        chat.messages.push(message);
                    }
                    chat.stick = true;
                }
            }
            (Tag::Media(id, mark), Ok(data)) => {
                if let Ok(mut message) = serde_json::from_value::<Message>(data) {
                    let chat = self.chats.entry(id).or_default();
                    let old = chat.messages.iter().position(|m| m.id == mark).map(|at| chat.messages.remove(at));
                    let (local, quote) = old.map(|m| (m.media.and_then(|x| x.local), m.reply)).unwrap_or_default();
                    // The server does not echo the quote back, and the copy kept here saves fetching the photo again.
                    message.reply = quote;
                    match chat.messages.iter_mut().find(|m| m.id == message.id) {
                        Some(existing) => {
                            if let Some(media) = existing.media.as_mut() {
                                media.local = local;
                            }
                        }
                        None => {
                            if let Some(media) = message.media.as_mut() {
                                media.local = local;
                            }
                            chat.messages.push(message);
                        }
                    }
                    chat.stick = true;
                }
            }
            (Tag::Media(id, mark), Err(error)) => {
                if let Some(chat) = self.chats.get_mut(&id) {
                    chat.messages.retain(|m| m.id != mark);
                }
                self.notice = Some((error, true));
            }
            (Tag::Act(what), Ok(data)) => {
                let name = data["name"].as_str().unwrap_or("them");
                let text = match (what.as_str(), data["accepted"].as_bool()) {
                    ("request", Some(true)) => format!("You and {name} are now friends."),
                    ("request", _) => format!("Friend request sent to {name}."),
                    ("accepted", _) => "Friend added.".to_owned(),
                    ("declined", _) => "Request removed.".to_owned(),
                    ("blend-allowed", _) => "They can Blend with your music now.".to_owned(),
                    ("blend-declined", _) => "Blend request removed.".to_owned(),
                    _ => "Friend removed.".to_owned(),
                };
                self.notice = Some((text, false));
                self.next_social = Instant::now();
                self.next_suggest = Instant::now();
            }
            (Tag::Send(id), Err(error)) => {
                // It did not go: take the placeholder back out.
                if let Some(chat) = self.chats.get_mut(&id) {
                    chat.messages.retain(|m| m.id >= 0 || m.media.is_some());
                }
                self.notice = Some((error, true));
            }
            (Tag::Taste(name), Ok(data)) => {
                let tracks: Vec<Track> = serde_json::from_value(data["tracks"].clone()).unwrap_or_default();
                if tracks.is_empty() {
                    self.notice = Some((format!("{name} has not shared any songs yet."), true));
                } else {
                    self.taste = Some((name, tracks));
                }
            }
            (Tag::Taste(_), Err(error)) => self.notice = Some((error, true)),
            (Tag::Shop, Ok(data)) => {
                super::video_bg::learn(&data["items"]);
                self.equipped_changed = Some(data["equipped"].clone());
                self.shop = Some(data);
            }
            (Tag::Quests, Ok(data)) => self.quests = Some(data),
            (Tag::ShopAct, Ok(data)) => {
                if data.get("quests").is_some() {
                    // A claim answers with the quests; the balance changed too.
                    if let (Some(shop), Some(orbs)) = (self.shop.as_mut(), data.get("orbs")) {
                        shop["orbs"] = orbs.clone();
                    }
                    self.quests = Some(data);
                } else {
                    super::video_bg::learn(&data["items"]);
                    self.equipped_changed = Some(data["equipped"].clone());
                    self.shop = Some(data);
                }
            }
            (Tag::Shop | Tag::Quests, Err(_)) => {}
            (Tag::ShopAct, Err(error)) => self.shop_notice = Some((error, true)),
            (Tag::Person(id), Ok(data)) => {
                self.people.insert(id, data);
            }
            (Tag::Person(id), Err(_)) => {
                self.people_asked.remove(&id);
            }
            (Tag::Act(_), Err(error)) => self.notice = Some((error, true)),
            // A refresh that fails just waits for the next one.
            (Tag::Social | Tag::Suggest | Tag::Chat(_) | Tag::Presence | Tag::React | Tag::Lyrics, _) => {}
        }
    }
}

#[cfg(test)]
mod ring_tests {
    use super::*;

    #[test]
    fn a_message_rings_once() {
        let mut social = Social::new();
        let mut rung = Rung::new();
        social.unread.insert("a".into(), 1);
        social.latest.insert("a".into(), "hi".into());
        assert!(social.fresh_messages(None, &mut rung).is_empty(), "nothing before the first answer");
        social.loaded = true;
        assert_eq!(social.fresh_messages(None, &mut rung).len(), 1);
        assert!(social.fresh_messages(None, &mut rung).is_empty());
        // A restart: what rang comes back from disk, and an unanswered start must not clear it.
        let mut rung: Rung = serde_json::from_value(serde_json::to_value(&rung).unwrap()).unwrap();
        social.loaded = false;
        let unread = std::mem::take(&mut social.unread);
        social.fresh_messages(None, &mut rung);
        (social.loaded, social.unread) = (true, unread);
        assert!(social.fresh_messages(None, &mut rung).is_empty());
        // Read on the phone meanwhile, then another one came: still one unread, but a new one.
        social.latest.insert("a".into(), "are you there?".into());
        assert_eq!(social.fresh_messages(None, &mut rung).len(), 1);
        social.unread.insert("a".into(), 2);
        assert!(social.fresh_messages(Some("a"), &mut rung).is_empty(), "the open chat stays quiet");
    }
}
