//! Moving lyric backgrounds (scenes): short looping clips decoded by FFmpeg into frames, drawn behind fullscreen lyrics.
//!
//! The account server lists them with the shop (scripts/add_scene.py), so a new one needs no app update. A clip is
//! downloaded only once the signed-in account owns it, into that account's own folder (scenes/<account>/), and played
//! only while that account owns it, so two accounts on one computer never share a purchase. Stills for the tiles are
//! shared. The list is kept on disk so a chosen scene shows at once on the next start.
use super::lyric_fx::{Look, Spot};
use eframe::egui;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Child, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

/// One scene as the server describes it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Clip {
    pub id: String,
    pub name: String,
    pub note: String,
    pub tier: String,
    pub price: u64,
    pub width: usize,
    pub height: usize,
    pub bytes: u64,
    pub sha256: String,
    pub spot: SpotData,
    #[serde(default = "half")]
    pub focus_y: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SpotData {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub left: bool,
    pub size: f32,
}

/// A lyric effect the server lists: a name and colours on one of the motions the apps already draw.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Effect {
    pub id: String,
    pub name: String,
    pub note: String,
    pub tier: String,
    pub price: u64,
    /// "glitch", "rise" or "glow".
    pub motion: String,
    /// (id, label, colour as "RRGGBB").
    pub variants: Vec<(String, String, String)>,
}

fn half() -> f32 {
    0.5
}

impl Clip {
    fn stem(&self) -> String {
        format!("{}-{}", self.id, &self.sha256[..12.min(self.sha256.len())])
    }
}

/// A download: how far it got, or why it stopped (and when, to try again later).
enum Job {
    Running(f32),
    Failed(String, Instant),
}

#[derive(Default)]
struct State {
    root: PathBuf,
    endpoint: String,
    token: Option<String>,
    account: Option<String>,
    /// The scenes, leaked once per change of the list so the look tables can hold them like the built-in ones.
    clips: Vec<&'static Clip>,
    looks: Vec<&'static Look>,
    effects: Vec<(&'static Look, &'static str)>,
    effect_list: Vec<Effect>,
    jobs: HashMap<PathBuf, Arc<Mutex<Job>>>,
    posters: HashMap<PathBuf, String>,
}

fn state() -> std::sync::MutexGuard<'static, State> {
    static STATE: std::sync::LazyLock<Mutex<State>> = std::sync::LazyLock::new(Default::default);
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Reads the list kept from last time. Called once at start.
pub fn init(root: &Path) {
    let scenes = std::fs::read(root.join("scenes").join("catalog.json")).ok().and_then(|b| serde_json::from_slice::<Vec<Clip>>(&b).ok()).unwrap_or_default();
    let effects = std::fs::read(root.join("scenes").join("effects.json")).ok().and_then(|b| serde_json::from_slice::<Vec<Effect>>(&b).ok()).unwrap_or_default();
    let mut s = state();
    s.root = root.to_owned();
    set(&mut s, scenes);
    set_effects(&mut s, effects);
}

/// Follows the signed-in account (every frame; cheap when nothing changed).
pub fn follow(endpoint: &str, token: Option<&str>, account: Option<String>) {
    let mut s = state();
    if s.endpoint != endpoint || s.token.as_deref() != token || s.account != account {
        s.endpoint = endpoint.to_owned();
        s.token = token.map(str::to_owned);
        s.account = account;
        s.jobs.clear();
    }
}

/// Takes the scenes from the shop's item list, and keeps them for next time when they changed.
pub fn learn(items: &Value) {
    let scenes: Vec<Clip> = items.as_array().into_iter().flatten().filter_map(|i| serde_json::from_value(i.get("scene")?.clone()).ok()).collect();
    let effects: Vec<Effect> = items.as_array().into_iter().flatten().filter_map(|i| serde_json::from_value(i.get("effect")?.clone()).ok()).collect();
    let mut s = state();
    if s.effect_list != effects {
        let dir = s.root.join("scenes");
        if std::fs::create_dir_all(&dir).is_ok()
            && let Ok(text) = serde_json::to_vec_pretty(&effects)
        {
            let _ = std::fs::write(dir.join("effects.json"), text);
        }
        set_effects(&mut s, effects);
    }
    if s.clips.len() == scenes.len() && s.clips.iter().zip(&scenes).all(|(a, b)| *a == b) {
        return;
    }
    let dir = s.root.join("scenes");
    if std::fs::create_dir_all(&dir).is_ok()
        && let Ok(text) = serde_json::to_vec_pretty(&scenes)
    {
        let _ = std::fs::write(dir.join("catalog.json"), text);
    }
    set(&mut s, scenes);
}

fn set(s: &mut State, scenes: Vec<Clip>) {
    let leak = |text: &str| -> &'static str { Box::leak(text.to_owned().into_boxed_str()) };
    s.clips = scenes.into_iter().map(|c| &*Box::leak(Box::new(c))).collect();
    s.looks = s
        .clips
        .iter()
        .map(|c| {
            &*Box::leak(Box::new(Look {
                spot: Spot { x: c.spot.x, y: c.spot.y, width: c.spot.width, left: c.spot.left, size: c.spot.size, focus: c.focus_y },
                id: leak(&c.id),
                name: leak(&c.name),
                tier: leak(&c.tier),
                price: c.price,
                note: leak(&c.note),
                variants: super::lyric_fx::DEFAULT,
            }))
        })
        .collect();
}

fn set_effects(s: &mut State, effects: Vec<Effect>) {
    let leak = |text: &str| -> &'static str { Box::leak(text.to_owned().into_boxed_str()) };
    s.effects = effects
        .iter()
        .filter_map(|e| {
            // A motion this app does not know (a newer one) is left out until the app is updated.
            let motion = match e.motion.as_str() {
                "glitch" => "lfx_glitch",
                "rise" => "lfx_rise",
                "glow" => "lfx_glow",
                "focus" => "lfx_focus",
                "frost-bell" if e.id == "lfx_frost_bell" => "lfx_frost_bell",
                _ => return None,
            };
            let variants: Vec<(&'static str, &'static str, u32)> =
                e.variants.iter().filter_map(|(id, label, hex)| Some((leak(id), leak(label), u32::from_str_radix(hex.trim_start_matches('#'), 16).ok()?))).collect();
            if variants.is_empty() {
                return None;
            }
            let look: &'static Look = Box::leak(Box::new(Look {
                spot: super::lyric_fx::MIDDLE,
                id: leak(&e.id),
                name: leak(&e.name),
                tier: leak(&e.tier),
                price: e.price,
                note: leak(&e.note),
                variants: Box::leak(variants.into_boxed_slice()),
            }));
            Some((look, motion))
        })
        .collect();
    s.effect_list = effects;
}

/// The effects the server lists, after the built-in ones.
pub fn effects() -> Vec<&'static Look> {
    state().effects.iter().map(|e| e.0).collect()
}

/// The built-in motion ("lfx_glitch" ...) a server-listed effect uses.
pub fn motion(id: &str) -> Option<&'static str> {
    state().effects.iter().find(|e| e.0.id == id).map(|e| e.1)
}

/// The scenes as looks, after the built-in backgrounds.
pub fn looks() -> Vec<&'static Look> {
    state().looks.clone()
}

/// The scene of a look id ("lbg_vid_...").
pub fn clip(id: &str) -> Option<&'static Clip> {
    state().clips.iter().copied().find(|c| c.id == id)
}

/// Where a download stands.
pub enum Fetch {
    Ready(PathBuf),
    Loading(f32),
    Failed(String),
}

/// The still of a scene for tiles and while its clip loads; fetched the first time it is wanted.
pub fn poster_uri(ctx: &egui::Context, clip: &Clip) -> Option<String> {
    let path = state().root.join("scenes").join("posters").join(format!("{}.jpg", clip.stem()));
    if let Some(uri) = state().posters.get(&path) {
        return Some(uri.clone());
    }
    match fetch(&path, &format!("/scenes/{}/poster", clip.id), None) {
        Fetch::Ready(path) => {
            let bytes = std::fs::read(&path).ok()?;
            let uri = format!("bytes://lyric-bg/{}.jpg", clip.stem());
            ctx.include_bytes(uri.clone(), bytes);
            state().posters.insert(path, uri.clone());
            Some(uri)
        }
        _ => {
            ctx.request_repaint_after(Duration::from_millis(300));
            None
        }
    }
}

/// The clip of a scene the signed-in account owns, downloaded into that account's folder the first time.
pub fn video(clip: &Clip) -> Fetch {
    let Some(account) = state().account.clone().filter(|a| a.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')) else {
        return Fetch::Failed("Sign in to use this background.".into());
    };
    let path = state().root.join("scenes").join(account).join(format!("{}.mp4", clip.stem()));
    fetch(&path, &format!("/scenes/{}/video", clip.id), Some((clip.bytes, clip.sha256.clone())))
}

/// A file at `path`, or a download of it started (once at a time, retried 20 s after a failure).
fn fetch(path: &Path, route: &str, check: Option<(u64, String)>) -> Fetch {
    if std::fs::metadata(path).is_ok_and(|m| m.len() > 0 && check.as_ref().is_none_or(|(size, _)| m.len() == *size)) {
        return Fetch::Ready(path.to_owned());
    }
    let mut s = state();
    if let Some(job) = s.jobs.get(path) {
        match &*job.lock().unwrap_or_else(|e| e.into_inner()) {
            Job::Running(done) => return Fetch::Loading(*done),
            Job::Failed(why, at) if at.elapsed() < Duration::from_secs(20) => return Fetch::Failed(why.clone()),
            Job::Failed(..) => {}
        }
    }
    let Some(token) = s.token.clone() else {
        return Fetch::Failed("Sign in to use this background.".into());
    };
    let job = Arc::new(Mutex::new(Job::Running(0.)));
    s.jobs.insert(path.to_owned(), job.clone());
    let (address, path) = (format!("{}{route}", s.endpoint), path.to_owned());
    drop(s);
    std::thread::spawn(move || {
        let result = download(&address, &token, &path, check, &job);
        if let Err(why) = result {
            *job.lock().unwrap_or_else(|e| e.into_inner()) = Job::Failed(why, Instant::now());
        }
    });
    Fetch::Loading(0.)
}

fn download(address: &str, token: &str, path: &Path, check: Option<(u64, String)>, job: &Mutex<Job>) -> Result<(), String> {
    let client = reqwest::blocking::Client::builder().timeout(Duration::from_secs(120)).build().map_err(|e| e.to_string())?;
    let mut response = client.get(address).bearer_auth(token).send().map_err(|_| "Could not reach Roynit ID.".to_owned())?;
    if !response.status().is_success() {
        let reply: Value = response.json().unwrap_or_default();
        return Err(reply["error"].as_str().unwrap_or("The background could not be downloaded.").to_owned());
    }
    let total = check.as_ref().map(|c| c.0).or(response.content_length()).unwrap_or(0).max(1);
    std::fs::create_dir_all(path.parent().ok_or("bad path")?).map_err(|e| e.to_string())?;
    // Written beside the final name and moved in place only when whole and checked, so a half file is never played.
    let part = path.with_extension("part");
    let mut file = std::fs::File::create(&part).map_err(|e| e.to_string())?;
    let (mut hash, mut got, mut buffer) = (Sha256::new(), 0u64, vec![0u8; 64 * 1024]);
    loop {
        let n = response.read(&mut buffer).map_err(|_| "The download was cut off.".to_owned())?;
        if n == 0 {
            break;
        }
        file.write_all(&buffer[..n]).map_err(|e| e.to_string())?;
        hash.update(&buffer[..n]);
        got += n as u64;
        *job.lock().unwrap_or_else(|e| e.into_inner()) = Job::Running((got as f32 / total as f32).min(1.));
    }
    drop(file);
    if let Some((size, sha)) = check
        && (got != size || format!("{:x}", hash.finalize()) != sha)
    {
        let _ = std::fs::remove_file(&part);
        return Err("The background arrived damaged; trying again.".into());
    }
    std::fs::rename(&part, path).map_err(|e| e.to_string())
}

/// A clip being played: FFmpeg on a thread sends frames, the newest one is shown.
pub struct Player {
    pub name: String,
    child: Option<Child>,
    stop: Arc<AtomicBool>,
    frames: mpsc::Receiver<Vec<u8>>,
    texture: Option<egui::TextureHandle>,
    pub last_used: Instant,
}

impl Player {
    pub fn start(clip: &Clip, path: &Path) -> Option<Self> {
        let mut child = riff_core::tools::command("ffmpeg")
            .args(["-v", "error", "-re", "-stream_loop", "-1", "-i"])
            .arg(path)
            .args(["-an", "-f", "rawvideo", "-pix_fmt", "rgba", "-"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let mut out = child.stdout.take()?;
        let stop = Arc::new(AtomicBool::new(false));
        let (tx, frames) = mpsc::sync_channel(2);
        let size = clip.width * clip.height * 4;
        let quit = stop.clone();
        std::thread::spawn(move || {
            let mut frame = vec![0u8; size];
            while !quit.load(Ordering::Relaxed) {
                if out.read_exact(&mut frame).is_err() {
                    break;
                }
                // A slow screen skips frames rather than falling behind.
                let _ = tx.try_send(frame.clone());
            }
        });
        Some(Self { name: clip.id.clone(), child: Some(child), stop, frames, texture: None, last_used: Instant::now() })
    }

    /// The newest frame as a texture (None until the first one arrives).
    pub fn texture(&mut self, ctx: &egui::Context, clip: &Clip) -> Option<&egui::TextureHandle> {
        self.last_used = Instant::now();
        if let Some(frame) = self.frames.try_iter().last() {
            let image = egui::ColorImage::from_rgba_unmultiplied([clip.width, clip.height], &frame);
            match &mut self.texture {
                Some(texture) => texture.set(image, egui::TextureOptions::LINEAR),
                None => self.texture = Some(ctx.load_texture(format!("lyric-bg-{}", clip.id), image, egui::TextureOptions::LINEAR)),
            }
        }
        ctx.request_repaint_after(Duration::from_millis(30));
        self.texture.as_ref()
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scenes_from_the_shop_become_looks_and_survive_a_restart() {
        let root = std::env::temp_dir().join(format!("roy-scenes-{}", std::process::id()));
        init(&root);
        let items = serde_json::json!([
            {"id": "lbg_city", "kind": "lyric_bg"},
            {"id": "lbg_vid_test", "kind": "lyric_bg", "scene": {"id": "lbg_vid_test", "name": "Test", "note": "n", "tier": "epic", "price": 5,
                "width": 16, "height": 9, "bytes": 3, "sha256": "ab".repeat(32), "spot": {"x": 0.1, "y": 0.5, "width": 0.4, "left": true, "size": 0.8}, "focus_y": 0.9}},
            {"id": "lfx_test", "kind": "lyric_fx", "effect": {"id": "lfx_test", "name": "Test", "note": "n", "tier": "rare", "price": 5, "motion": "rise",
                "variants": [["red", "Red", "FF2020"]]}},
            {"id": "lfx_later", "kind": "lyric_fx", "effect": {"id": "lfx_later", "name": "Later", "note": "n", "tier": "rare", "price": 5, "motion": "warp",
                "variants": [["red", "Red", "FF2020"]]}}
        ]);
        learn(&items);
        assert_eq!(looks().iter().map(|l| l.id).collect::<Vec<_>>(), ["lbg_vid_test"]);
        assert!(super::super::lyric_fx::find("lbg_vid_test:default").is_some());
        // A served effect draws with the motion it names; one on a motion this app lacks is left out.
        assert_eq!(effects().iter().map(|l| l.id).collect::<Vec<_>>(), ["lfx_test"]);
        assert_eq!(super::super::lyric_fx::motion("lfx_test:red"), "lfx_rise");
        assert_eq!(super::super::lyric_fx::variant_color("lfx_test:red"), egui::Color32::from_rgb(0xFF, 0x20, 0x20));
        state().clips.clear();
        state().effects.clear();
        init(&root);
        assert_eq!(clip("lbg_vid_test").map(|c| c.focus_y), Some(0.9));
        assert_eq!(super::super::lyric_fx::motion("lfx_test:red"), "lfx_rise");
        // Without an account nothing is downloaded, and the clip lives under the account's own folder.
        follow("http://127.0.0.1:9", None, None);
        assert!(matches!(video(clip("lbg_vid_test").unwrap()), Fetch::Failed(_)));
        let _ = std::fs::remove_dir_all(&root);
    }
}
