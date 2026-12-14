//! Roy Admin: a private tool for the haidang account. Songs for the "Dang's" shelf, lyric backgrounds and effects for the shop,
//! users and Orbs. The same jobs are available to an AI through scripts/roy_admin_mcp.py (see docs/AI-LYRIC-GUIDE.md).
use eframe::egui::{self, Color32, RichText};
use serde_json::{Value, json};
use std::{collections::HashMap, path::{Path, PathBuf}, sync::mpsc, time::{Duration, Instant}};

const ACCOUNT: &str = "https://roynit.dangz.org/api/account";
const ACCENT: Color32 = Color32::from_rgb(30, 215, 96);
const BG: Color32 = Color32::from_rgb(17, 19, 24);
const NAV: Color32 = Color32::from_rgb(11, 13, 17);
const PANEL: Color32 = Color32::from_rgb(28, 31, 38);
const RAISED: Color32 = Color32::from_rgb(40, 45, 56);
const HOLE: Color32 = Color32::from_rgb(12, 14, 18);
const DIM: Color32 = Color32::from_rgb(148, 154, 168);
const WARN: Color32 = Color32::from_rgb(255, 176, 64);
const BAD: Color32 = Color32::from_rgb(255, 110, 110);
const BUILT_IN: [&str; 4] = ["lfx_classic", "lfx_glitch", "lfx_rise", "lfx_glow"];
const EFFECT_TEMPLATE: &str = r#"{
  "id": "lfx_ember",
  "name": "Ember",
  "note": "Words rise like sparks",
  "tier": "rare",
  "price": 700,
  "motion": "rise",
  "variants": [["orange", "Orange", "FF9A3C"], ["red", "Red", "FF5A4A"]]
}"#;
const KINDS: [(&str, &str); 7] = [("", "All"), ("decoration", "Decorations"), ("nameplate", "Name plates"), ("frame", "Avatar frames"), ("effect", "Profile effects"), ("lyric_fx", "Lyric effects"), ("lyric_bg", "Lyric backgrounds")];
/// What the server says when the saved session is no longer good.
const SIGNED_OUT: [&str; 2] = ["Sign in to continue.", "Admin only."];

/// A debug build can be pointed at a local test Worker (and given a test token) so the screens can be tried without the real account.
fn dang() -> String {
    match std::env::var("ROYNIT_DANG_BASE") {
        Ok(url) if cfg!(debug_assertions) && url.starts_with("http://127.0.0.1:") => url,
        _ => "https://roynit.dangz.org/api/dang".into(),
    }
}
fn home() -> PathBuf { PathBuf::from(std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")).unwrap_or_default()).join(".roy-admin") }

type Reply = Result<Value, String>;

#[derive(Default, Clone)]
struct Form { audio: Option<PathBuf>, cover: Option<PathBuf>, title: String, artist: String, album: String, duration: String, lyrics: String, scene: String, effect: String }

struct SceneForm {
    media: Option<PathBuf>, poster: Option<egui::TextureHandle>, aspect: f32,
    id: String, name: String, note: String, price: String, tier: String,
    x: f32, y: f32, width: f32, left: bool, size: f32, focus: f32,
}
impl Default for SceneForm {
    fn default() -> Self { Self { media: None, poster: None, aspect: 16. / 9., id: String::new(), name: String::new(), note: String::new(), price: "1200".into(), tier: "epic".into(), x: 0.5, y: 0.46, width: 0.6, left: false, size: 1., focus: 0.5 } }
}

#[derive(PartialEq, Clone, Copy)]
enum Page { Songs, Backgrounds, Effects, Shop, Names, Users, Events, Settings }

/// What a tile shows: a picture from disk or the web, or a big symbol when an item has no picture.
enum Art { Picture(String), Glyph(&'static str, Color32) }

struct App {
    ctx: egui::Context,
    client: reqwest::blocking::Client,
    login: String, password: String, token: Option<String>,
    page: Page, repo: PathBuf,
    form: Form, tracks: Vec<Value>, editing: Option<(String, Form)>, adding: bool,
    effects: Vec<Value>, effect_draft: String,
    scenes: Vec<Value>, scene: SceneForm, publish_dirty_ok: bool,
    shop_items: Vec<Value>, prices: serde_json::Map<String, Value>, price_edit: String, shop_kind: &'static str,
    name_items: Vec<Value>, name_edit: String,
    catalog: Vec<Value>, query: String, users: Vec<Value>, chosen: Option<String>, orbs_amount: String, give_filter: String,
    /// Item id to the folder and file stem of its pictures in assets/shop.
    pictures: HashMap<String, (String, String)>,
    /// The search box of the page on screen, the tile open on the right, the variant shown there,
    /// and a button waiting for its second click (delete, give, take back).
    filter: String, picked: Option<String>, look: usize, armed: Option<String>,
    /// Whether accounts/worker.mjs has uncommitted changes; checked off the UI thread, at most every few seconds.
    dirty: bool, dirty_checked: Option<Instant>,
    status: (String, bool), busy: usize,
    /// The event look on for everyone: "christmas", "tet", or "" for none.
    event: String,
    tx: mpsc::Sender<(&'static str, Reply)>, rx: mpsc::Receiver<(&'static str, Reply)>,
}

fn message(response: reqwest::blocking::Response) -> Reply {
    let status = response.status();
    let body: Value = response.json().unwrap_or(Value::Null);
    if status.is_success() { Ok(body) } else { Err(body["error"].as_str().unwrap_or("Request failed").to_string()) }
}
fn read_list(path: &Path) -> Vec<Value> { std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default() }
fn python() -> &'static str { if cfg!(windows) { "py" } else { "python3" } }
fn file_uri(path: &Path) -> String { format!("file://{}", path.to_string_lossy().replace('\\', "/")) }
fn text<'a>(v: &'a Value, key: &str) -> &'a str { v[key].as_str().unwrap_or("") }

/// The checks `scripts/add_effect.py` makes, so pasted JSON is refused here with a clear reason.
fn check_effect(v: &Value) -> Result<(), String> {
    let id = v["id"].as_str().unwrap_or("");
    let ok_id = |s: &str, max: usize| !s.is_empty() && s.len() <= max && s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
    if !id.starts_with("lfx_") || !ok_id(&id[4..], 30) { return Err("id must be lfx_ followed by lowercase letters, numbers or _".into()); }
    if BUILT_IN.contains(&id) { return Err("that id belongs to a built-in effect".into()); }
    for key in ["name", "note"] { if v[key].as_str().is_none_or(|t| t.trim().is_empty()) { return Err(format!("\"{key}\" is missing")); } }
    if !["glitch", "rise", "glow", "focus"].contains(&v["motion"].as_str().unwrap_or("")) { return Err("motion must be glitch, rise, glow or focus".into()); }
    if !["common", "rare", "epic", "legendary"].contains(&v["tier"].as_str().unwrap_or("rare")) { return Err("tier must be common, rare, epic or legendary".into()); }
    if v["price"].as_u64().is_none_or(|p| p == 0) { return Err("price must be a positive whole number".into()); }
    let variants = v["variants"].as_array().filter(|a| !a.is_empty()).ok_or("variants needs at least one [id, label, RRGGBB]")?;
    for item in variants {
        let a = item.as_array().filter(|a| a.len() == 3).ok_or("each variant is [id, label, RRGGBB]")?;
        let (vid, hex) = (a[0].as_str().unwrap_or(""), a[2].as_str().unwrap_or(""));
        if !ok_id(vid, 20) { return Err(format!("variant id \"{vid}\": lowercase letters, numbers, _")); }
        if hex.len() != 6 || !hex.chars().all(|c| c.is_ascii_hexdigit()) { return Err(format!("colour \"{hex}\" must be six hex digits like FF9A3C")); }
    }
    Ok(())
}
fn hex_color(hex: &str) -> Color32 {
    let n = u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or(0xcccccc);
    Color32::from_rgb((n >> 16) as u8, (n >> 8) as u8, n as u8)
}
fn tier_color(tier: &str) -> Color32 {
    match tier { "rare" => Color32::from_rgb(96, 165, 255), "epic" => Color32::from_rgb(186, 128, 255), "legendary" => Color32::from_rgb(255, 196, 72), _ => DIM }
}
/// A variant is `{id, label, color}` in the picture catalog, a plain id from the server, or `[id, label, RRGGBB]` in effects.json.
fn variant_id(v: &Value) -> &str { v["id"].as_str().or(v.as_str()).or(v[0].as_str()).unwrap_or("") }
fn variant_color(v: &Value) -> Option<Color32> { v["color"].as_str().or(v[2].as_str()).map(hex_color) }
fn matches(needle: &str, fields: &[&str]) -> bool { needle.is_empty() || fields.iter().any(|f| f.to_lowercase().contains(needle)) }

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        Self::style(&cc.egui_ctx);
        egui_extras::install_image_loaders(&cc.egui_ctx);
        let (tx, rx) = mpsc::channel();
        let saved = std::fs::read_to_string(home().join("config.json")).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok());
        let repo = saved.and_then(|c| c["repo"].as_str().map(PathBuf::from)).unwrap_or_else(|| PathBuf::from(r"D:\Roy-Music-source"));
        let mut app = Self {
            ctx: cc.egui_ctx.clone(),
            client: reqwest::blocking::Client::builder().timeout(std::time::Duration::from_secs(600)).build().expect("client"),
            login: "haidang".into(), password: String::new(), token: None, page: Page::Shop, repo,
            form: Form { artist: "haidang".into(), ..Form::default() }, tracks: vec![], editing: None, adding: false,
            effects: vec![], effect_draft: String::new(), scenes: vec![], scene: SceneForm::default(), publish_dirty_ok: false,
            shop_items: vec![], prices: Default::default(), price_edit: String::new(), shop_kind: "",
            name_items: vec![], name_edit: String::new(), catalog: vec![], query: String::new(), users: vec![], chosen: None, orbs_amount: "1000".into(), give_filter: String::new(),
            pictures: HashMap::new(), filter: String::new(), picked: None, look: 0, armed: None, dirty: false, dirty_checked: None,
            status: (String::new(), false), busy: 0, event: String::new(), tx, rx,
        };
        // The last session is kept so the tool opens straight to work; the server says when it has run out.
        app.token = std::env::var("ROYNIT_ADMIN_TOKEN").ok().filter(|_| cfg!(debug_assertions))
            .or_else(|| std::fs::read_to_string(home().join("token")).ok().map(|t| t.trim().to_string()).filter(|t| !t.is_empty()));
        app.reload_lists();
        app.refresh();
        app.load_account();
        app
    }
    fn style(ctx: &egui::Context) {
        // Segoe UI first, as in the player, so Vietnamese names show every mark; egui's own fonts stay behind it for symbols.
        let mut fonts = egui::FontDefinitions::default();
        if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\segoeui.ttf") {
            fonts.font_data.insert("system".into(), egui::FontData::from_owned(bytes).into());
            fonts.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "system".into());
        }
        ctx.set_fonts(fonts);
        let mut v = egui::Visuals::dark();
        v.panel_fill = BG;
        v.window_fill = PANEL;
        v.extreme_bg_color = HOLE;
        v.widgets.noninteractive.corner_radius = 8.into();
        for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active] { w.corner_radius = 8.into(); }
        v.widgets.inactive.bg_fill = RAISED;
        v.widgets.inactive.weak_bg_fill = RAISED;
        v.widgets.hovered.bg_fill = Color32::from_rgb(56, 63, 78);
        v.widgets.hovered.weak_bg_fill = Color32::from_rgb(56, 63, 78);
        v.selection.bg_fill = ACCENT.gamma_multiply(0.45);
        ctx.set_visuals(v);
        ctx.style_mut(|s| {
            s.spacing.item_spacing = egui::vec2(10., 10.);
            s.spacing.button_padding = egui::vec2(14., 7.);
            s.spacing.interact_size.y = 30.;
            use egui::{FontId, TextStyle::*};
            for (style, size) in [(Body, 15.), (Button, 15.), (Heading, 24.), (Small, 12.5), (Monospace, 13.5)] {
                let mono = style == Monospace;
                s.text_styles.insert(style, FontId::new(size, if mono { egui::FontFamily::Monospace } else { egui::FontFamily::Proportional }));
            }
        });
    }
    /// Runs a job off the UI thread and wakes the window when it answers, so results show without moving the mouse.
    fn run(&mut self, tag: &'static str, job: impl FnOnce(&reqwest::blocking::Client) -> Reply + Send + 'static) {
        self.busy += 1;
        let (client, tx, ctx) = (self.client.clone(), self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || { let _ = tx.send((tag, job(&client))); ctx.request_repaint(); });
    }
    fn admin(&mut self, tag: &'static str, method: &'static str, path: String, body: Option<Value>) {
        let Some(token) = self.token.clone() else { return };
        self.run(tag, move |c| {
            let url = format!("{}{path}", dang());
            let request = match method { "POST" => c.post(url), "PATCH" => c.patch(url), "PUT" => c.put(url), "DELETE" => c.delete(url), _ => c.get(url) }.bearer_auth(token);
            let request = if let Some(body) = body { request.json(&body) } else { request };
            request.send().map_err(|e| e.to_string()).and_then(message)
        });
    }
    fn load_account(&mut self) {
        if self.token.is_none() { return; }
        self.admin("catalog", "GET", "/admin/catalog".into(), None);
        self.admin("name_prices", "GET", "/admin/name-prices".into(), None);
        self.admin("event", "GET", "/event".into(), None);
        self.search();
    }
    fn search(&mut self) { let q: String = self.query.trim().chars().filter(|c| c.is_alphanumeric() || *c == '_').collect(); self.admin("users", "GET", format!("/admin/users?q={q}"), None); }
    fn refresh(&mut self) { self.run("list", |c| c.get(format!("{}/tracks", dang())).send().map_err(|e| e.to_string()).and_then(message)); }
    fn reload_lists(&mut self) {
        self.effects = read_list(&self.repo.join("accounts/effects.json"));
        self.scenes = read_list(&self.repo.join("accounts/scenes.json"));
        self.prices = std::fs::read_to_string(self.repo.join("accounts/shop_prices.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        // Items with pictures come from assets/shop/catalog.json; the lyric looks the apps draw themselves are only in shop_catalog.mjs.
        let mut items: Vec<Value> = std::fs::read_to_string(self.repo.join("assets/shop/catalog.json")).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).and_then(|v| v["items"].as_array().cloned()).unwrap_or_default();
        self.pictures = items.iter().filter_map(|i| Some((i["id"].as_str()?.to_string(), (i["folder"].as_str()?.to_string(), i["stem"].as_str()?.to_string())))).collect();
        let sold: Vec<Value> = std::fs::read_to_string(self.repo.join("accounts/shop_catalog.mjs")).ok()
            .and_then(|t| { let (a, b) = (t.find('[')?, t.rfind(']')?); serde_json::from_str(&t[a..=b]).ok() }).unwrap_or_default();
        items.extend(sold.into_iter().filter(|i| i["kind"].as_str().is_some_and(|k| k.starts_with("lyric_"))).map(|mut i| { i["name"] = json!(i["id"].as_str().unwrap_or("").trim_start_matches("lfx_").trim_start_matches("lbg_")); i["built_in"] = json!(true); i }));
        self.shop_items = items;
    }
    fn save_prices(&mut self) -> Result<(), String> {
        let text = serde_json::to_string_pretty(&self.prices).map_err(|e| e.to_string())?;
        std::fs::write(self.repo.join("accounts/shop_prices.json"), text + "\n").map_err(|e| e.to_string())
    }
    fn say(&mut self, text: impl Into<String>, bad: bool) { self.status = (text.into(), bad); }
    fn upload(&mut self) {
        let (Some(token), Some(audio)) = (self.token.clone(), self.form.audio.clone()) else { return };
        let f = &self.form;
        let cover = f.cover.clone();
        let fields = [("title", &f.title), ("artist", &f.artist), ("album", &f.album), ("duration", &f.duration), ("lyrics", &f.lyrics), ("scene", &f.scene), ("effect", &f.effect)].map(|(k, v)| (k, v.clone()));
        self.run("upload", move |c| {
            let mut form = reqwest::blocking::multipart::Form::new().file("audio", &audio).map_err(|e| e.to_string())?;
            if let Some(cover) = cover { form = form.file("cover", cover).map_err(|e| e.to_string())?; }
            for (k, v) in fields { form = form.text(k, v); }
            c.post(format!("{}/admin/tracks", dang())).bearer_auth(token).multipart(form).send().map_err(|e| e.to_string()).and_then(message)
        });
    }
    /// Song length in seconds from ffprobe when it is installed; otherwise type it in.
    fn length(path: &Path) -> Option<String> {
        let out = std::process::Command::new("ffprobe").args(["-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0"]).arg(path).output().ok()?;
        String::from_utf8(out.stdout).ok()?.trim().parse::<f64>().ok().map(|s| format!("{s:.1}"))
    }
    fn pick(ext: &[&str]) -> Option<PathBuf> { rfd::FileDialog::new().add_filter("file", ext).pick_file() }
    fn save_effects(&mut self) -> Result<(), String> {
        let text = serde_json::to_string_pretty(&self.effects).map_err(|e| e.to_string())?;
        std::fs::write(self.repo.join("accounts/effects.json"), text + "\n").map_err(|e| e.to_string())
    }
    /// A still for the position editor: the picture itself, or one frame of the clip.
    fn load_poster(&mut self, ctx: &egui::Context, path: &Path) {
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
        let still = if ["jpg", "jpeg", "png", "webp"].contains(&ext.as_str()) { path.to_path_buf() } else {
            let out = std::env::temp_dir().join("roy-admin-still.jpg");
            let ok = std::process::Command::new("ffmpeg").args(["-v", "error", "-y", "-ss", "1", "-i"]).arg(path).args(["-frames:v", "1", "-vf", "scale=960:-2", "-q:v", "4"]).arg(&out).status().is_ok_and(|s| s.success());
            if !ok { return self.say("Could not read that clip (is ffmpeg installed?).", true); }
            out
        };
        match image::open(&still) {
            Ok(img) => {
                let rgba = img.to_rgba8();
                let size = [rgba.width() as usize, rgba.height() as usize];
                self.scene.aspect = size[0] as f32 / size[1] as f32;
                self.scene.poster = Some(ctx.load_texture("poster", egui::ColorImage::from_rgba_unmultiplied(size, &rgba), Default::default()));
            }
            Err(e) => self.say(format!("Could not open the picture: {e}"), true),
        }
    }
    /// The picture of one variant of a shop item, from assets/shop.
    fn picture(&self, id: &str, variant: &str) -> Option<String> {
        let (folder, stem) = self.pictures.get(id)?;
        Some(file_uri(&self.repo.join("assets/shop").join(folder).join(format!("{stem}_{variant}.webp"))))
    }
    fn art(&self, item: &Value, variant: usize) -> Art {
        let variants = item["variants"].as_array();
        let v = variants.and_then(|a| a.get(variant).or(a.first()));
        if let Some(uri) = self.picture(text(item, "id"), v.map(variant_id).unwrap_or("")) { return Art::Picture(uri); }
        let color = v.and_then(variant_color).unwrap_or(ACCENT);
        match text(item, "kind") { "lyric_fx" => Art::Glyph("Aa", color), "lyric_bg" => Art::Glyph("🖼", DIM), "effect" => Art::Glyph("✨", color), _ => Art::Glyph("💎", color) }
    }
    fn scene_art(&self, s: &Value) -> Art {
        let stem = text(s, "id").trim_start_matches("lbg_vid_").trim_start_matches("lbg_");
        let path = self.repo.join("assets/lyric_bg").join(format!("{stem}.jpg"));
        if path.exists() { Art::Picture(file_uri(&path)) } else { Art::Glyph("🖼", DIM) }
    }
    /// Looks at accounts/worker.mjs in the background, so the publish bar costs nothing per frame.
    fn check_dirty(&mut self) {
        if self.dirty_checked.is_some_and(|t| t.elapsed() < Duration::from_secs(5)) { return; }
        self.dirty_checked = Some(Instant::now());
        let (repo, tx, ctx) = (self.repo.clone(), self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let dirty = std::process::Command::new("git").args(["status", "--porcelain", "accounts/worker.mjs"]).current_dir(&repo).output().map(|o| !o.stdout.is_empty()).unwrap_or(false);
            let _ = tx.send(("dirty", Ok(json!(dirty))));
            ctx.request_repaint();
        });
    }
    /// A second click on the same armed button confirms it.
    fn confirm(&mut self, key: String) -> bool {
        if self.armed.as_deref() == Some(key.as_str()) { self.armed = None; true } else { self.armed = Some(key); false }
    }
    fn open(&mut self, page: Page) {
        if self.page != page { self.page = page; self.filter.clear(); self.picked = None; self.armed = None; self.adding = false; self.editing = None; }
    }
}

// ---------- small pieces of UI ----------

fn card<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::new().fill(PANEL).corner_radius(12).inner_margin(16).show(ui, |ui| { ui.set_width(ui.available_width()); add(ui) }).inner
}
fn primary(text: &str) -> egui::Button<'static> { egui::Button::new(RichText::new(text.to_string()).strong().color(Color32::BLACK)).fill(ACCENT) }
fn danger(text: &str, armed: bool) -> egui::Button<'static> {
    let label = if armed { "Click again to confirm" } else { text };
    egui::Button::new(RichText::new(label.to_string()).color(if armed { Color32::BLACK } else { BAD })).fill(if armed { BAD } else { RAISED })
}
fn header(ui: &mut egui::Ui, title: &str, sub: &str) {
    ui.label(RichText::new(title).size(26.).strong());
    if !sub.is_empty() { ui.label(RichText::new(sub).color(DIM)); }
    ui.add_space(4.);
}
fn field(ui: &mut egui::Ui, label: &str, value: &mut String, hint: &str) {
    ui.label(RichText::new(label).small().color(DIM));
    ui.add(egui::TextEdit::singleline(value).hint_text(hint).desired_width(f32::INFINITY));
}
fn search_box(ui: &mut egui::Ui, value: &mut String, hint: &str) -> egui::Response {
    ui.add(egui::TextEdit::singleline(value).hint_text(format!("🔍  {hint}")).desired_width(260.).margin(egui::vec2(10., 7.)))
}
fn chip(ui: &mut egui::Ui, on: bool, label: &str) -> bool {
    ui.add(egui::Button::new(RichText::new(label).color(if on { Color32::BLACK } else { Color32::WHITE })).fill(if on { ACCENT } else { RAISED }).corner_radius(16)).clicked()
}
fn switch(ui: &mut egui::Ui, on: &mut bool) -> egui::Response {
    let (rect, mut r) = ui.allocate_exact_size(egui::vec2(42., 24.), egui::Sense::click());
    if r.clicked() { *on = !*on; r.mark_changed(); }
    let t = ui.ctx().animate_bool_responsive(r.id, *on);
    let painter = ui.painter();
    painter.rect_filled(rect, 12, if *on { ACCENT } else { RAISED });
    painter.circle_filled(egui::pos2(egui::lerp(rect.left() + 12.0..=rect.right() - 12., t), rect.center().y), 9., Color32::WHITE);
    r.on_hover_cursor(egui::CursorIcon::PointingHand)
}
/// Paints a picture (keeping its shape) or a symbol into `rect`.
fn paint_art(ui: &egui::Ui, rect: egui::Rect, art: &Art) {
    ui.painter().rect_filled(rect, 10, HOLE);
    match art {
        Art::Picture(uri) => {
            let inner = rect.shrink(6.);
            let image = egui::Image::new(uri.as_str()).fit_to_exact_size(inner.size()).corner_radius(6);
            let size = image.load_and_calc_size(ui, inner.size()).unwrap_or(inner.size());
            image.paint_at(ui, egui::Rect::from_center_size(inner.center(), size));
        }
        Art::Glyph(symbol, color) => { ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, *symbol, egui::FontId::proportional(rect.height() * 0.34), *color); }
    }
}
fn line(painter: &egui::Painter, at: egui::Pos2, text: &str, size: f32, color: Color32, max: f32) {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), egui::FontId::proportional(size), color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(max);
    painter.galley(at, painter.layout_job(job), color);
}
/// The width that fills a row with tiles of at least `min` points.
fn tile_width(ui: &egui::Ui, min: f32) -> f32 {
    let gap = 12.;
    let room = ui.available_width();
    let columns = ((room + gap) / (min + gap)).floor().max(1.);
    ((room - gap * (columns - 1.)) / columns - 0.5).max(60.)
}
/// One square tile with a picture, a name and a line under it. `ring` outlines it (chosen, or waiting for a second click).
fn tile(ui: &mut egui::Ui, width: f32, ring: Option<Color32>, art: &Art, name: &str, sub: &str, sub_color: Color32, dot: Option<Color32>) -> egui::Response {
    let small = width < 110.;
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, width + if small { 34. } else { 48. }), egui::Sense::click());
    if !ui.is_rect_visible(rect) { return response; }
    let hover = response.contains_pointer();
    let painter = ui.painter();
    painter.rect_filled(rect, 12, if ring.is_some() || hover { RAISED } else { PANEL });
    let pad = if small { 5. } else { 8. };
    let pic = egui::Rect::from_min_size(rect.min + egui::vec2(pad, pad), egui::vec2(width - 2. * pad, width - 2. * pad));
    paint_art(ui, pic, art);
    let painter = ui.painter();
    if let Some(color) = dot { painter.circle_filled(pic.right_top() + egui::vec2(-10., 10.), 5., color); }
    let (big, little) = if small { (12., 11.) } else { (14.5, 12.5) };
    line(painter, egui::pos2(rect.left() + pad + 2., pic.bottom() + 5.), name, big, Color32::WHITE, width - 2. * pad);
    line(painter, egui::pos2(rect.left() + pad + 2., pic.bottom() + 7. + big), sub, little, sub_color, width - 2. * pad);
    if let Some(color) = ring { painter.rect_stroke(rect, 12, egui::Stroke::new(2.0_f32, color), egui::StrokeKind::Inside); }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}
/// Lays tiles out in rows that fill the width.
fn grid(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal_wrapped(|ui| { ui.spacing_mut().item_spacing = egui::vec2(12., 12.); add(ui); });
}
/// The title row of the panel on the right, with its close button.
fn panel_title(ui: &mut egui::Ui, title: &str) -> bool {
    let mut close = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).size(13.).color(DIM));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { close = ui.add(egui::Button::new(RichText::new("×").size(22.)).frame(false)).on_hover_text("Close").clicked(); });
    });
    close
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        while let Ok((tag, reply)) = self.rx.try_recv() {
            if tag == "dirty" { self.dirty = reply.is_ok_and(|v| v == true); continue; }
            self.busy = self.busy.saturating_sub(1);
            match (tag, reply) {
                ("login", Ok(v)) => {
                    self.token = v["token"].as_str().map(str::to_string);
                    self.password.clear();
                    // The AI tools (scripts/roy_admin_mcp.py) borrow this session, and the next start reuses it.
                    if let Some(t) = &self.token { let _ = std::fs::create_dir_all(home()); let _ = std::fs::write(home().join("token"), t); }
                    self.say("Signed in.", false);
                    self.load_account();
                }
                ("event", Ok(v)) => self.event = text(&v, "event").to_string(),
                // Servers without the event switch yet answer 404; the toggle then just reads Off.
                ("event", Err(_)) => {}
                ("event_saved", Ok(v)) => {
                    self.event = text(&v, "event").to_string();
                    let name = match self.event.as_str() { "christmas" => "Christmas look", "tet" => "Tết look", _ => "" };
                    self.say(if name.is_empty() { "Event looks are OFF.".to_string() } else { format!("{name} is ON. Apps show it when next opened, or offer a Refresh within 10 minutes.") }, false);
                }
                ("name_prices", Ok(v)) => self.name_items = v["items"].as_array().cloned().unwrap_or_default(),
                ("name_saved", Ok(_)) => { self.say("Price saved. Everyone sees it right away.", false); self.admin("name_prices", "GET", "/admin/name-prices".into(), None); }
                ("catalog", Ok(v)) => self.catalog = v["items"].as_array().cloned().unwrap_or_default(),
                ("users", Ok(v)) => self.users = v["users"].as_array().cloned().unwrap_or_default(),
                ("list", Ok(v)) => self.tracks = v["tracks"].as_array().cloned().unwrap_or_default(),
                ("changed", Ok(_)) => { self.say("Done.", false); self.search(); }
                ("edited", Ok(_)) => { self.say("Saved.", false); self.editing = None; self.refresh(); }
                ("upload", Ok(_)) => { self.form = Form { artist: self.form.artist.clone(), ..Form::default() }; self.adding = false; self.say("Song added to Dang's.", false); self.refresh(); }
                ("delete", Ok(_)) => { self.say("Song deleted.", false); self.picked = None; self.editing = None; self.refresh(); }
                ("orbs", Ok(v)) => { self.say(format!("Done. New balance: {}", v["orbs"]), false); self.search(); }
                ("scene", Ok(v)) => { self.say(format!("{} Press Publish to put it in the shop.", v["out"].as_str().unwrap_or("Added.")), false); self.scene = SceneForm::default(); self.adding = false; self.reload_lists(); }
                ("publish", Ok(_)) => { self.say("Published: the shop and the apps now have the new effects and backgrounds.", false); self.dirty_checked = None; }
                (_, Err(e)) if SIGNED_OUT.contains(&e.as_str()) && self.token.is_some() => {
                    self.token = None;
                    let _ = std::fs::remove_file(home().join("token"));
                    self.say("The saved session ran out. Sign in again.", true);
                }
                (_, Err(e)) => self.say(e, true),
                _ => {}
            }
        }
        if self.token.is_none() { return self.sign_in(ctx); }
        self.nav(ctx);
        egui::TopBottomPanel::bottom("status").frame(egui::Frame::new().fill(NAV).inner_margin(egui::Margin::symmetric(16, 7))).show(ctx, |ui| {
            ui.horizontal(|ui| {
                if self.busy > 0 { ui.spinner(); ui.label(RichText::new("Loading…").color(DIM)); }
                let (text, bad) = &self.status;
                ui.label(RichText::new(if text.is_empty() { "Ready" } else { text }).color(if *bad { BAD } else if text.is_empty() { DIM } else { ACCENT }));
            });
        });
        if matches!(self.page, Page::Shop | Page::Effects | Page::Backgrounds) { self.publish_bar(ctx); }
        let detail = match self.page {
            Page::Users => self.chosen.is_some(),
            Page::Shop | Page::Songs | Page::Effects | Page::Names => self.picked.is_some(),
            _ => false,
        };
        if detail {
            let width = if self.page == Page::Users { 420. } else { 360. };
            egui::SidePanel::right("detail").exact_width(width).resizable(false).frame(egui::Frame::new().fill(PANEL).inner_margin(18)).show(ctx, |ui| {
                egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| match self.page {
                    Page::Shop => self.shop_detail(ui),
                    Page::Songs => self.song_detail(ui),
                    Page::Effects => self.effect_detail(ui),
                    Page::Names => self.name_detail(ui),
                    Page::Users => self.user_detail(ui),
                    _ => {}
                });
            });
        }
        egui::CentralPanel::default().frame(egui::Frame::new().fill(BG).inner_margin(22)).show(ctx, |ui| {
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| match self.page {
                Page::Songs => self.songs(ui),
                Page::Backgrounds => self.backgrounds(ui, ctx),
                Page::Effects => self.effects_page(ui),
                Page::Users => self.people(ui),
                Page::Shop => self.shop(ui),
                Page::Names => self.names(ui),
                Page::Events => self.events(ui),
                Page::Settings => self.settings(ui),
            });
        });
    }
}

impl App {
    fn sign_in(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default().frame(egui::Frame::new().fill(BG)).show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(ui.available_height() * 0.2);
                egui::Frame::new().fill(PANEL).corner_radius(16).inner_margin(28).show(ui, |ui| {
                    ui.set_width(320.);
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new("Roy Admin").size(32.).strong().color(ACCENT));
                        ui.label(RichText::new("Sign in with the haidang account").color(DIM));
                        ui.add_space(12.);
                        ui.add(egui::TextEdit::singleline(&mut self.login).hint_text("username").desired_width(280.).margin(egui::vec2(10., 8.)));
                        let pass = ui.add(egui::TextEdit::singleline(&mut self.password).password(true).hint_text("password").desired_width(280.).margin(egui::vec2(10., 8.)));
                        let enter = pass.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        if (ui.add_enabled(self.busy == 0, primary("Sign in").min_size(egui::vec2(280., 36.))).clicked() || enter) && self.busy == 0 {
                            let body = json!({"login": self.login, "password": self.password});
                            self.run("login", move |c| c.post(format!("{ACCOUNT}/login")).json(&body).send().map_err(|e| e.to_string()).and_then(message));
                        }
                        if self.busy > 0 { ui.spinner(); }
                        if !self.status.0.is_empty() { ui.colored_label(if self.status.1 { BAD } else { ACCENT }, &self.status.0); }
                    });
                });
            });
        });
    }

    fn nav(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("nav").exact_width(214.).resizable(false).frame(egui::Frame::new().fill(NAV).inner_margin(14)).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Roy Admin").size(22.).strong().color(ACCENT));
                ui.label(RichText::new("haidang").small().color(DIM));
            });
            ui.add_space(12.);
            let pages = [
                (Page::Shop, "💎", "Shop items", Some(self.shop_items.len())), (Page::Names, "Aa", "Name styles", Some(self.name_items.len())),
                (Page::Effects, "✨", "Lyric effects", Some(self.effects.len())), (Page::Backgrounds, "🖼", "Backgrounds", Some(self.scenes.len())),
                (Page::Songs, "♪", "Songs", Some(self.tracks.len())), (Page::Users, "👤", "Users & Orbs", None), (Page::Events, "🎄", "Events", None), (Page::Settings, "⚙", "Connect & AI", None),
            ];
            for (page, icon, name, count) in pages {
                let on = self.page == page;
                let (rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 38.), egui::Sense::click());
                let painter = ui.painter();
                if on { painter.rect_filled(rect, 9, ACCENT); } else if response.hovered() { painter.rect_filled(rect, 9, PANEL); }
                let color = if on { Color32::BLACK } else { Color32::WHITE };
                painter.text(rect.left_center() + egui::vec2(14., 0.), egui::Align2::LEFT_CENTER, icon, egui::FontId::proportional(15.), color);
                painter.text(rect.left_center() + egui::vec2(42., 0.), egui::Align2::LEFT_CENTER, name, egui::FontId::proportional(15.5), color);
                if let Some(n) = count { painter.text(rect.right_center() - egui::vec2(12., 0.), egui::Align2::RIGHT_CENTER, n.to_string(), egui::FontId::proportional(12.5), if on { Color32::BLACK } else { DIM }); }
                if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() { self.open(page); }
            }
        });
    }

    fn looks(ui: &mut egui::Ui, id: &str, catalog: &[Value], scene: &mut String, effect: &mut String) {
        for (label, kind, value) in [("Default background", "lyric_bg", scene), ("Default lyric effect", "lyric_fx", effect)] {
            ui.label(RichText::new(label).small().color(DIM));
            let shown = catalog.iter().find(|i| i["id"] == value.as_str()).and_then(|i| i["name"].as_str()).unwrap_or(if value.is_empty() { "None" } else { value.as_str() }).to_string();
            egui::ComboBox::from_id_salt((id, kind)).width(ui.available_width().min(300.)).selected_text(shown).show_ui(ui, |ui| {
                ui.selectable_value(value, String::new(), "None");
                for item in catalog.iter().filter(|i| i["kind"] == kind) { ui.selectable_value(value, item["id"].as_str().unwrap_or("").to_string(), item["name"].as_str().unwrap_or("")); }
            });
        }
    }

    // ---------- Shop ----------

    fn shop(&mut self, ui: &mut egui::Ui) {
        header(ui, "Shop items", "Click an item to see every colour and change its price.");
        ui.horizontal_wrapped(|ui| {
            search_box(ui, &mut self.filter, "Search name, id or colour");
            for (kind, label) in KINDS { if chip(ui, self.shop_kind == kind, label) { self.shop_kind = kind; } }
        });
        ui.add_space(8.);
        let needle = self.filter.trim().to_lowercase();
        let width = tile_width(ui, 150.);
        let mut click = None;
        let mut shown = 0;
        grid(ui, |ui| {
            for item in &self.shop_items {
                let id = text(item, "id");
                if !self.shop_kind.is_empty() && text(item, "kind") != self.shop_kind { continue; }
                let colours: Vec<&str> = item["variants"].as_array().into_iter().flatten().flat_map(|v| [variant_id(v), v["label"].as_str().unwrap_or("")]).collect();
                if !matches(&needle, &[id, text(item, "name"), &colours.join(" ")]) { continue; }
                shown += 1;
                let base = item["price"].as_u64().unwrap_or(0);
                let now = self.prices.get(id).and_then(Value::as_u64).unwrap_or(base);
                let tier = item["tier"].as_str().unwrap_or("built in");
                let count = item["variants"].as_array().map_or(0, Vec::len);
                let sub = if count > 1 { format!("{now} Orbs · {count} colours") } else { format!("{now} Orbs") };
                let ring = (self.picked.as_deref() == Some(id)).then_some(ACCENT);
                let r = tile(ui, width, ring, &self.art(item, 0), item["name"].as_str().unwrap_or(id), &sub, tier_color(tier), self.prices.contains_key(id).then_some(WARN));
                if r.on_hover_text(format!("{id} · {tier}")).clicked() { click = Some((id.to_string(), now)); }
            }
        });
        if shown == 0 { ui.label(RichText::new("Nothing matches.").color(DIM)); }
        if let Some((id, now)) = click { self.picked = Some(id); self.look = 0; self.price_edit = now.to_string(); self.armed = None; }
    }

    fn shop_detail(&mut self, ui: &mut egui::Ui) {
        let Some(item) = self.shop_items.iter().find(|i| Some(text(i, "id")) == self.picked.as_deref()).cloned() else { self.picked = None; return };
        if panel_title(ui, "Shop item") { self.picked = None; return; }
        let id = text(&item, "id").to_string();
        let side = ui.available_width().min(260.);
        ui.vertical_centered(|ui| { let (rect, _) = ui.allocate_exact_size(egui::vec2(side, side), egui::Sense::hover()); paint_art(ui, rect, &self.art(&item, self.look)); });
        ui.label(RichText::new(item["name"].as_str().unwrap_or(&id)).size(22.).strong());
        let tier = item["tier"].as_str().unwrap_or("built in");
        ui.horizontal(|ui| { ui.label(RichText::new(tier).color(tier_color(tier))); ui.label(RichText::new(&id).small().color(DIM)); });
        let variants = item["variants"].as_array().cloned().unwrap_or_default();
        if !variants.is_empty() {
            ui.label(RichText::new(format!("Colours ({})", variants.len())).small().color(DIM));
            grid(ui, |ui| {
                for (i, v) in variants.iter().enumerate() {
                    let label = v["label"].as_str().unwrap_or(variant_id(v));
                    let ring = (i == self.look).then_some(ACCENT);
                    if tile(ui, 76., ring, &self.art(&item, i), label, variant_id(v), DIM, None).clicked() { self.look = i; }
                }
            });
        }
        ui.add_space(6.);
        let base = item["price"].as_u64().unwrap_or(0);
        let now = self.prices.get(&id).and_then(Value::as_u64).unwrap_or(base);
        let (mut set, mut clear) = (None, false);
        card(ui, |ui| {
            ui.label(RichText::new("Price").strong());
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.price_edit).desired_width(90.));
                ui.label(RichText::new("Orbs").color(DIM));
                let price = self.price_edit.trim().parse::<u64>().ok().filter(|p| *p > 0 && *p != now);
                if ui.add_enabled(price.is_some(), primary("Save")).clicked() { set = price; }
            });
            if self.prices.contains_key(&id) {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("Changed from {base}")).small().color(WARN));
                    if ui.small_button("Back to original").clicked() { clear = true; }
                });
            }
            ui.label(RichText::new("Saved here, then reaches the shop when you Publish. Names, pictures and motions are drawn by the apps.").small().color(DIM));
        });
        egui::CollapsingHeader::new("Code").id_salt(("code", &id)).show(ui, |ui| {
            let mut code = serde_json::to_string_pretty(&item).unwrap_or_default();
            if ui.button("Copy code").clicked() { ui.ctx().copy_text(code.clone()); }
            ui.add(egui::TextEdit::multiline(&mut code).code_editor().desired_rows(10).desired_width(f32::INFINITY));
        });
        if let Some(price) = set { self.prices.insert(id.clone(), json!(price)); match self.save_prices() { Ok(()) => self.say("Price saved. Press Publish to put it in the shop.", false), Err(e) => self.say(e, true) } }
        if clear { self.prices.remove(&id); self.price_edit = base.to_string(); match self.save_prices() { Ok(()) => self.say("Back to the original price. Press Publish.", false), Err(e) => self.say(e, true) } }
    }

    /// Sends the shop lists to the apps. Refuses to go live with someone's half-finished edits to the account Worker.
    fn publish_bar(&mut self, ctx: &egui::Context) {
        self.check_dirty();
        egui::TopBottomPanel::bottom("publish").frame(egui::Frame::new().fill(PANEL).inner_margin(egui::Margin::symmetric(18, 10))).show(ctx, |ui| {
            if self.dirty {
                ui.horizontal(|ui| {
                    ui.colored_label(WARN, "⚠ accounts/worker.mjs has uncommitted changes; publishing would send them live too.");
                    ui.checkbox(&mut self.publish_dirty_ok, "Publish anyway");
                });
            }
            ui.horizontal(|ui| {
                ui.label(RichText::new("Effects, backgrounds and prices changed here reach the shop after Publish.").color(DIM));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let allowed = !self.dirty || self.publish_dirty_ok;
                    if ui.add_enabled(allowed && self.busy == 0, primary("Publish to the shop")).clicked() {
                        let repo = self.repo.clone();
                        self.run("publish", move |_| {
                            let npx = if cfg!(windows) { "npx.cmd" } else { "npx" };
                            let out = std::process::Command::new(npx).args(["--yes", "wrangler", "deploy"]).current_dir(repo.join("accounts")).output().map_err(|e| e.to_string())?;
                            if out.status.success() { Ok(json!({})) } else { Err(String::from_utf8_lossy(&out.stderr).lines().last().unwrap_or("Deploy failed").to_string()) }
                        });
                    }
                });
            });
        });
    }

    // ---------- Songs ----------

    fn songs(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| header(ui, "Songs", "Music on the Dang's shelf: everyone sees it on the home page."));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| { if ui.add(primary(if self.adding { "Close" } else { "＋ Add a song" })).clicked() { self.adding = !self.adding; } });
        });
        if self.adding { self.add_song(ui); ui.add_space(8.); }
        search_box(ui, &mut self.filter, "Search title or artist");
        ui.add_space(8.);
        let needle = self.filter.trim().to_lowercase();
        let width = tile_width(ui, 160.);
        let mut click = None;
        grid(ui, |ui| {
            for t in &self.tracks {
                if !matches(&needle, &[text(t, "title"), text(t, "artist"), text(t, "album")]) { continue; }
                let id = text(t, "id");
                let art = t["cover"].as_str().map(|u| Art::Picture(u.to_string())).unwrap_or(Art::Glyph("♪", DIM));
                let ring = (self.picked.as_deref() == Some(id)).then_some(ACCENT);
                if tile(ui, width, ring, &art, text(t, "title"), text(t, "artist"), DIM, None).clicked() { click = Some(id.to_string()); }
            }
        });
        if self.tracks.is_empty() { ui.label(RichText::new(if self.busy > 0 { "Loading…" } else { "No songs yet." }).color(DIM)); }
        if let Some(id) = click { self.picked = Some(id); self.editing = None; self.armed = None; }
    }

    fn add_song(&mut self, ui: &mut egui::Ui) {
        card(ui, |ui| {
            ui.label(RichText::new("Add a song").strong());
            ui.horizontal(|ui| {
                if ui.button("Choose audio…").clicked() {
                    if let Some(path) = Self::pick(&["mp3", "m4a", "aac", "flac", "ogg", "opus", "wav"]) {
                        if self.form.title.is_empty() { self.form.title = path.file_stem().map(|s| s.to_string_lossy().into()).unwrap_or_default(); }
                        if let Some(seconds) = Self::length(&path) { self.form.duration = seconds; }
                        self.form.audio = Some(path);
                    }
                }
                ui.label(self.form.audio.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "No file chosen".into()));
                if ui.button("Cover…").clicked() { self.form.cover = Self::pick(&["jpg", "jpeg", "png", "webp"]); }
                ui.label(self.form.cover.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
            });
            ui.columns(2, |cols| {
                field(&mut cols[0], "Title", &mut self.form.title, "");
                field(&mut cols[1], "Artist", &mut self.form.artist, "haidang");
                field(&mut cols[0], "Album", &mut self.form.album, "optional");
                field(&mut cols[1], "Length (seconds)", &mut self.form.duration, "filled in when ffprobe is installed");
            });
            Self::looks(ui, "new", &self.catalog, &mut self.form.scene, &mut self.form.effect);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Lyrics (LRC with times, or plain text)").small().color(DIM));
                if ui.small_button("Load .lrc…").clicked() { if let Some(p) = Self::pick(&["lrc", "txt"]) { if let Ok(t) = std::fs::read_to_string(p) { self.form.lyrics = t; } } }
            });
            ui.add(egui::TextEdit::multiline(&mut self.form.lyrics).desired_rows(5).desired_width(f32::INFINITY).font(egui::TextStyle::Monospace).hint_text("[00:12.40]First line"));
            let ready = self.form.audio.is_some() && !self.form.title.trim().is_empty() && self.busy == 0;
            if ui.add_enabled(ready, primary("Upload song")).clicked() { self.upload(); }
        });
    }

    fn song_detail(&mut self, ui: &mut egui::Ui) {
        let Some(id) = self.picked.clone() else { return };
        let Some(t) = self.tracks.iter().find(|t| t["id"] == id.as_str()).cloned() else { self.picked = None; return };
        if panel_title(ui, "Song") { self.picked = None; self.editing = None; return; }
        if self.editing.as_ref().is_none_or(|(e, _)| *e != id) {
            let s = |k: &str| text(&t, k).to_string();
            self.editing = Some((id.clone(), Form { title: s("title"), artist: s("artist"), album: s("album"), lyrics: s("lyrics"), scene: s("scene"), effect: s("effect"), ..Form::default() }));
        }
        let side = ui.available_width().min(220.);
        ui.vertical_centered(|ui| {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(side, side), egui::Sense::hover());
            paint_art(ui, rect, &t["cover"].as_str().map(|u| Art::Picture(u.to_string())).unwrap_or(Art::Glyph("♪", DIM)));
        });
        let (mut save, mut delete) = (None, false);
        let catalog = &self.catalog;
        if let Some((_, form)) = self.editing.as_mut() {
            field(ui, "Title", &mut form.title, "");
            field(ui, "Artist", &mut form.artist, "");
            field(ui, "Album", &mut form.album, "");
            Self::looks(ui, "edit", catalog, &mut form.scene, &mut form.effect);
            ui.label(RichText::new("Lyrics").small().color(DIM));
            ui.add(egui::TextEdit::multiline(&mut form.lyrics).desired_rows(8).desired_width(f32::INFINITY).font(egui::TextStyle::Monospace));
            ui.horizontal(|ui| {
                if ui.add(primary("Save")).clicked() { save = Some(json!({"title": form.title, "artist": form.artist, "album": form.album, "lyrics": form.lyrics, "scene": form.scene, "effect": form.effect})); }
                let key = format!("delete:{id}");
                if ui.add(danger("Delete song", self.armed.as_deref() == Some(key.as_str()))).clicked() { delete = true; }
            });
        }
        if let Some(body) = save { self.admin("edited", "PATCH", format!("/admin/tracks/{id}"), Some(body)); }
        if delete && self.confirm(format!("delete:{id}")) { self.admin("delete", "DELETE", format!("/admin/tracks/{id}"), None); }
    }

    // ---------- Backgrounds ----------

    fn backgrounds(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| header(ui, "Lyric backgrounds", "Add a video or a picture, then drag the lyrics to where they should sit."));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| { if ui.add(primary(if self.adding { "Close" } else { "＋ New background" })).clicked() { self.adding = !self.adding; } });
        });
        if self.adding { self.new_background(ui, ctx); ui.add_space(8.); }
        let width = tile_width(ui, 200.);
        grid(ui, |ui| {
            for s in &self.scenes {
                let spot = &s["spot"];
                let tip = format!("{} · lyrics at x {:.2}, y {:.2}, width {:.2}, size {:.2}, {}", text(s, "id"), spot["x"].as_f64().unwrap_or(0.), spot["y"].as_f64().unwrap_or(0.), spot["width"].as_f64().unwrap_or(0.), spot["size"].as_f64().unwrap_or(1.), if spot["left"] == true { "left" } else { "centered" });
                let tier = text(s, "tier");
                tile(ui, width, None, &self.scene_art(s), text(s, "name"), &format!("{} Orbs · {tier}", s["price"]), tier_color(tier), None).on_hover_text(tip);
            }
        });
        if self.scenes.is_empty() { ui.label(RichText::new("No backgrounds yet.").color(DIM)); }
    }

    fn new_background(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        card(ui, |ui| {
            ui.label(RichText::new("New background").strong());
            ui.horizontal(|ui| {
                if ui.button("Choose video or picture…").clicked() {
                    if let Some(path) = Self::pick(&["mp4", "mov", "webm", "jpg", "jpeg", "png", "webp"]) {
                        if self.scene.id.is_empty() { self.scene.id = path.file_stem().map(|s| s.to_string_lossy().to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect()).unwrap_or_default(); }
                        self.load_poster(ctx, &path);
                        self.scene.media = Some(path);
                    }
                }
                ui.label(self.scene.media.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "A video should have no sound, 16:9 is best.".into()));
            });
            let Some(tex) = self.scene.poster.clone() else { return };
            ui.label(RichText::new("Drag the lyrics (or click) to place them").small().color(DIM));
            let width = ui.available_width().min(640.);
            let (rect, response) = ui.allocate_exact_size(egui::vec2(width, width / self.scene.aspect), egui::Sense::click_and_drag());
            let painter = ui.painter_at(rect);
            painter.image(tex.id(), rect, egui::Rect::from_min_max(egui::pos2(0., 0.), egui::pos2(1., 1.)), Color32::WHITE);
            if response.dragged() || response.clicked() {
                if let Some(p) = response.interact_pointer_pos() { self.scene.x = ((p.x - rect.left()) / rect.width()).clamp(0., 1.); self.scene.y = ((p.y - rect.top()) / rect.height()).clamp(0., 1.); }
            }
            let s = &self.scene;
            let (w, h) = (s.width * rect.width(), (0.2 * s.size * rect.height()).max(40.));
            let anchor = egui::pos2(rect.left() + s.x * rect.width(), rect.top() + s.y * rect.height());
            let block = if s.left { egui::Rect::from_min_size(egui::pos2(anchor.x, anchor.y - h / 2.), egui::vec2(w, h)) } else { egui::Rect::from_center_size(anchor, egui::vec2(w, h)) };
            painter.rect(block, 6, Color32::from_black_alpha(110), egui::Stroke::new(1.5_f32, ACCENT), egui::StrokeKind::Outside);
            let align = if s.left { egui::Align2::LEFT_CENTER } else { egui::Align2::CENTER_CENTER };
            let at = if s.left { egui::pos2(block.left() + 10., block.center().y) } else { block.center() };
            painter.text(at, align, "Lyrics appear here\nwhile the song plays", egui::FontId::proportional(14. * s.size.clamp(0.6, 1.4)), Color32::WHITE);
            painter.circle_filled(anchor, 4., ACCENT);
            ui.columns(2, |cols| {
                cols[0].add(egui::Slider::new(&mut self.scene.width, 0.2..=0.95).text("Width"));
                cols[0].add(egui::Slider::new(&mut self.scene.size, 0.5..=1.5).text("Word size"));
                cols[1].add(egui::Slider::new(&mut self.scene.focus, 0.0..=1.0).text("Crop focus (top→bottom)"));
                cols[1].horizontal(|ui| { ui.selectable_value(&mut self.scene.left, false, "Centered"); ui.selectable_value(&mut self.scene.left, true, "From the left"); });
            });
            ui.columns(2, |cols| {
                field(&mut cols[0], "Id (letters, numbers, _)", &mut self.scene.id, "evening");
                field(&mut cols[1], "Name in the shop", &mut self.scene.name, "Evening walk");
                field(&mut cols[0], "Short description", &mut self.scene.note, "A sulky walk home");
                field(&mut cols[1], "Price (Orbs)", &mut self.scene.price, "1200");
            });
            let ready = !self.scene.id.is_empty() && !self.scene.name.trim().is_empty() && self.busy == 0;
            if ui.add_enabled(ready, primary("Upload and list in shop")).clicked() {
                let s = &self.scene;
                let (repo, media) = (self.repo.clone(), s.media.clone().unwrap_or_default());
                let side = if s.left { "left" } else { "center" };
                let note = if s.note.trim().is_empty() { s.name.clone() } else { s.note.clone() };
                let args: Vec<String> = vec![s.id.clone(), media.to_string_lossy().into_owned(), "--name".into(), s.name.clone(), "--note".into(), note, "--price".into(), s.price.clone(), "--tier".into(), s.tier.clone(),
                    "--spot".into(), format!("{:.3}", s.x), format!("{:.3}", s.y), format!("{:.3}", s.width), side.into(), format!("{:.2}", s.size), "--focus".into(), format!("{:.2}", s.focus)];
                self.run("scene", move |_| {
                    let out = std::process::Command::new(python()).args(["-3"]).arg(repo.join("scripts/add_scene.py")).args(&args).current_dir(&repo).output().map_err(|e| format!("Could not run Python: {e}"))?;
                    if out.status.success() { Ok(json!({"out": String::from_utf8_lossy(&out.stdout).lines().last().unwrap_or("Added.").to_string()})) } else { Err(String::from_utf8_lossy(&out.stderr).lines().last().unwrap_or("Upload failed").to_string()) }
                });
            }
        });
    }

    // ---------- Lyric effects ----------

    fn effects_page(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| header(ui, "Lyric effects", "Each effect is a small piece of JSON. The four built-in effects are under Shop items."));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                if ui.add(primary("＋ New effect")).clicked() { self.picked = Some("+new".into()); self.effect_draft = EFFECT_TEMPLATE.into(); self.armed = None; }
            });
        });
        search_box(ui, &mut self.filter, "Search name or id");
        ui.add_space(8.);
        let needle = self.filter.trim().to_lowercase();
        let width = tile_width(ui, 150.);
        let mut click = None;
        grid(ui, |ui| {
            for e in &self.effects {
                let id = text(e, "id");
                if !matches(&needle, &[id, text(e, "name")]) { continue; }
                let color = e["variants"][0].as_array().and_then(|v| v.get(2)).and_then(Value::as_str).map(hex_color).unwrap_or(ACCENT);
                let ring = (self.picked.as_deref() == Some(id)).then_some(ACCENT);
                let tier = text(e, "tier");
                if tile(ui, width, ring, &Art::Glyph("Aa", color), text(e, "name"), &format!("{} · {} Orbs", text(e, "motion"), e["price"]), tier_color(tier), None).clicked() {
                    click = Some((id.to_string(), serde_json::to_string_pretty(e).unwrap_or_default()));
                }
            }
        });
        if self.effects.is_empty() { ui.label(RichText::new("No effects of your own yet. Press New effect, or paste one an AI wrote.").color(DIM)); }
        if let Some((id, code)) = click { self.picked = Some(id); self.effect_draft = code; self.armed = None; }
    }

    fn effect_detail(&mut self, ui: &mut egui::Ui) {
        let Some(id) = self.picked.clone() else { return };
        let new = id == "+new";
        if panel_title(ui, if new { "New effect" } else { "Lyric effect" }) { self.picked = None; return; }
        if let Some(e) = self.effects.iter().find(|e| e["id"] == id.as_str()) {
            ui.label(RichText::new(text(e, "name")).size(22.).strong());
            ui.label(RichText::new(text(e, "note")).color(DIM));
            ui.horizontal_wrapped(|ui| {
                for v in e["variants"].as_array().into_iter().flatten() {
                    let (rect, r) = ui.allocate_exact_size(egui::vec2(22., 22.), egui::Sense::hover());
                    ui.painter().circle_filled(rect.center(), 10., variant_color(v).unwrap_or(DIM));
                    r.on_hover_text(v[1].as_str().unwrap_or(""));
                }
            });
        } else if !new { self.picked = None; return; }
        ui.label(RichText::new("motion: glitch, rise, glow or focus. variants: [id, label, RRGGBB]. See docs/AI-LYRIC-GUIDE.md.").small().color(DIM));
        ui.add(egui::TextEdit::multiline(&mut self.effect_draft).code_editor().desired_rows(16).desired_width(f32::INFINITY));
        let (mut save, mut remove) = (false, false);
        ui.horizontal_wrapped(|ui| {
            save = ui.add(primary(if new { "Check and add" } else { "Save changes" })).clicked();
            if ui.button("Copy code").clicked() { ui.ctx().copy_text(self.effect_draft.clone()); }
            if new { if ui.button("Reset to the example").clicked() { self.effect_draft = EFFECT_TEMPLATE.into(); } }
            else { remove = ui.add(danger("Remove", self.armed.as_deref() == Some(format!("remove:{id}").as_str()))).clicked(); }
        });
        if save {
            match serde_json::from_str::<Value>(&self.effect_draft).map_err(|e| e.to_string()).and_then(|v| check_effect(&v).map(|_| v)) {
                Ok(mut v) => {
                    if v["tier"].is_null() { v["tier"] = json!("rare"); }
                    let saved = v["id"].as_str().unwrap_or("").to_string();
                    if !new && saved != id { self.effects.retain(|e| e["id"] != id.as_str()); }
                    self.effects.retain(|e| e["id"] != saved.as_str());
                    self.effects.push(v);
                    self.picked = Some(saved);
                    match self.save_effects() { Ok(()) => self.say("Effect saved. Press Publish to put it in the shop.", false), Err(e) => self.say(e, true) }
                }
                Err(e) => self.say(format!("That JSON can't be used: {e}"), true),
            }
        }
        if remove && self.confirm(format!("remove:{id}")) {
            self.effects.retain(|e| e["id"] != id.as_str());
            self.picked = None;
            match self.save_effects() { Ok(()) => self.say("Removed. Press Publish to update the shop.", false), Err(e) => self.say(e, true) }
        }
    }

    // ---------- Name styles ----------

    fn name_art(&self, item: &Value) -> Art {
        match text(item, "kind") {
            "frame" => Art::Picture(file_uri(&self.repo.join("assets/frames").join(format!("{}.webp", text(item, "id"))))),
            "font" => Art::Glyph("Aa", Color32::WHITE),
            "effect" => Art::Glyph("✨", ACCENT),
            _ => Art::Glyph("●", Color32::from_rgb(255, 120, 190)),
        }
    }

    fn names(&mut self, ui: &mut egui::Ui) {
        header(ui, "Name styles", "Fonts, effects, the custom colour and profile frames people buy for their name. Price changes are live at once.");
        search_box(ui, &mut self.filter, "Search");
        ui.label(RichText::new("Price 0 makes one free for everyone. Your own account can use all of them. Colours from the seven swatches are always free.").small().color(DIM));
        let needle = self.filter.trim().to_lowercase();
        let width = tile_width(ui, 140.);
        let mut click = None;
        for (kind, heading) in [("frame", "Profile frames"), ("font", "Fonts"), ("effect", "Effects"), ("color", "Custom colour")] {
            let group: Vec<&Value> = self.name_items.iter().filter(|i| i["kind"] == kind && matches(&needle, &[text(i, "id")])).collect();
            if group.is_empty() { continue; }
            ui.add_space(8.);
            ui.label(RichText::new(format!("{heading} ({})", group.len())).strong().size(17.));
            grid(ui, |ui| {
                for item in group {
                    let id = text(item, "id");
                    let (price, default) = (item["price"].as_u64().unwrap_or(0), item["default"].as_u64().unwrap_or(0));
                    let key = format!("{kind}:{id}");
                    let ring = (self.picked.as_deref() == Some(key.as_str())).then_some(ACCENT);
                    let sub = if price == 0 { "free".to_string() } else { format!("{price} Orbs") };
                    if tile(ui, width, ring, &self.name_art(item), id, &sub, if price == 0 { ACCENT } else { DIM }, (price != default).then_some(WARN)).clicked() { click = Some((key, price)); }
                }
            });
        }
        if self.name_items.is_empty() { ui.label(RichText::new(if self.busy > 0 { "Loading…" } else { "Nothing here yet." }).color(DIM)); }
        if let Some((key, price)) = click { self.picked = Some(key); self.name_edit = price.to_string(); }
    }

    fn name_detail(&mut self, ui: &mut egui::Ui) {
        let Some(item) = self.name_items.iter().find(|i| Some(format!("{}:{}", text(i, "kind"), text(i, "id"))) == self.picked).cloned() else { self.picked = None; return };
        if panel_title(ui, "Name style") { self.picked = None; return; }
        let (kind, id) = (text(&item, "kind").to_string(), text(&item, "id").to_string());
        let side = ui.available_width().min(240.);
        ui.vertical_centered(|ui| { let (rect, _) = ui.allocate_exact_size(egui::vec2(side, side), egui::Sense::hover()); paint_art(ui, rect, &self.name_art(&item)); });
        ui.label(RichText::new(&id).size(22.).strong());
        ui.label(RichText::new(&kind).color(DIM));
        let (price, default) = (item["price"].as_u64().unwrap_or(0), item["default"].as_u64().unwrap_or(0));
        let mut set: Option<Option<u64>> = None;
        card(ui, |ui| {
            ui.label(RichText::new("Price").strong());
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.name_edit).desired_width(90.));
                ui.label(RichText::new("Orbs").color(DIM));
                let new = self.name_edit.trim().parse::<u64>().ok().filter(|p| *p != price);
                if ui.add_enabled(new.is_some(), primary("Save")).clicked() { set = Some(new); }
            });
            if price != default {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("Changed from {default}")).small().color(WARN));
                    if ui.small_button("Back to original").clicked() { set = Some(None); self.name_edit = default.to_string(); }
                });
            }
        });
        if let Some(price) = set { self.admin("name_saved", "PUT", "/admin/name-prices".into(), Some(json!({"kind": kind, "id": id, "price": price}))); }
    }

    // ---------- Users ----------

    fn people(&mut self, ui: &mut egui::Ui) {
        header(ui, "Users & Orbs", "Find someone, then give Orbs or shop items.");
        ui.horizontal(|ui| {
            let enter = search_box(ui, &mut self.query, "Search by username").lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if ui.add(primary("Search")).clicked() || enter { self.search(); }
        });
        ui.add_space(6.);
        let mut click = None;
        for u in &self.users {
            let name = text(u, "username");
            let on = self.chosen.as_deref() == Some(name);
            let (rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 56.), egui::Sense::click());
            let painter = ui.painter();
            painter.rect_filled(rect, 12, if on || response.hovered() { RAISED } else { PANEL });
            if on { painter.rect_stroke(rect, 12, egui::Stroke::new(2.0_f32, ACCENT), egui::StrokeKind::Inside); }
            let circle = rect.left_center() + egui::vec2(30., 0.);
            painter.circle_filled(circle, 17., HOLE);
            painter.text(circle, egui::Align2::CENTER_CENTER, name.chars().next().unwrap_or('?').to_uppercase().to_string(), egui::FontId::proportional(16.), ACCENT);
            painter.text(rect.left_center() + egui::vec2(58., -9.), egui::Align2::LEFT_CENTER, name, egui::FontId::proportional(15.5), Color32::WHITE);
            painter.text(rect.left_center() + egui::vec2(58., 11.), egui::Align2::LEFT_CENTER, text(u, "display_name"), egui::FontId::proportional(12.5), DIM);
            let owned = u["items"].as_array().map_or(0, Vec::len);
            painter.text(rect.right_center() - egui::vec2(16., 0.), egui::Align2::RIGHT_CENTER, format!("{} Orbs  ·  {owned} items", u["orbs"]), egui::FontId::proportional(13.5), DIM);
            if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() { click = Some(name.to_string()); }
        }
        if self.users.is_empty() { ui.label(RichText::new(if self.busy > 0 { "Loading…" } else { "Nobody found." }).color(DIM)); }
        if let Some(name) = click { self.chosen = if self.chosen.as_deref() == Some(name.as_str()) { None } else { Some(name) }; self.armed = None; }
    }

    fn catalog_art(&self, id: &str, variant: &str) -> Art {
        if let Some(uri) = self.picture(id, variant) { return Art::Picture(uri); }
        let kind = self.catalog.iter().find(|i| i["id"] == id).map(|i| text(i, "kind")).unwrap_or("");
        match kind { "lyric_fx" => Art::Glyph("Aa", ACCENT), "lyric_bg" => Art::Glyph("🖼", DIM), "effect" => Art::Glyph("✨", ACCENT), _ => Art::Glyph("💎", DIM) }
    }

    fn user_detail(&mut self, ui: &mut egui::Ui) {
        let Some(name) = self.chosen.clone() else { return };
        let Some(u) = self.users.iter().find(|u| u["username"] == name.as_str()).cloned() else { self.chosen = None; return };
        if panel_title(ui, "User") { self.chosen = None; return; }
        ui.label(RichText::new(&name).size(22.).strong());
        ui.label(RichText::new(text(&u, "display_name")).color(DIM));
        let mut act: Option<(&'static str, &'static str, Value)> = None;
        card(ui, |ui| {
            ui.horizontal(|ui| { ui.label(RichText::new(u["orbs"].to_string()).size(26.).strong().color(ACCENT)); ui.label(RichText::new("Orbs").color(DIM)); });
            ui.horizontal_wrapped(|ui| {
                for amount in [100, 500, 1000, 5000] { if ui.button(format!("+{amount}")).clicked() { act = Some(("orbs", "/admin/orbs", json!({"username": name, "amount": amount}))); } }
            });
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.orbs_amount).desired_width(90.));
                let amount = self.orbs_amount.trim().parse::<i64>().ok();
                if ui.add_enabled(amount.is_some(), primary("Apply")).clicked() { act = Some(("orbs", "/admin/orbs", json!({"username": name, "amount": amount}))); }
                ui.label(RichText::new("a minus takes").small().color(DIM));
            });
        });
        let owned: Vec<String> = u["items"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect();
        let name_of = |id: &str| self.shop_items.iter().chain(&self.catalog).find(|i| i["id"] == id).and_then(|i| i["name"].as_str()).unwrap_or(id).to_string();
        ui.add_space(6.);
        ui.label(RichText::new(format!("Owned ({}) · click twice to take back", owned.len())).strong());
        let mut clicked = None;
        grid(ui, |ui| {
            for item in &owned {
                let Some((id, variant)) = item.split_once(':') else { continue };
                let key = format!("take:{item}");
                let armed = self.armed.as_deref() == Some(key.as_str());
                let r = tile(ui, 84., armed.then_some(BAD), &self.catalog_art(id, variant), &name_of(id), if armed { "take back?" } else { variant }, if armed { BAD } else { DIM }, None);
                if r.on_hover_text(item).clicked() { clicked = Some((key, id.to_string(), variant.to_string(), "/admin/revoke")); }
            }
        });
        if owned.is_empty() { ui.label(RichText::new("Nothing yet.").color(DIM)); }
        ui.add_space(8.);
        ui.label(RichText::new("Give an item · click twice to give").strong());
        search_box(ui, &mut self.give_filter, "Search items");
        let needle = self.give_filter.trim().to_lowercase();
        grid(ui, |ui| {
            for i in &self.catalog {
                let id = text(i, "id");
                let label = name_of(id);
                let label = label.as_str();
                for v in i["variants"].as_array().into_iter().flatten() {
                    let v = variant_id(v);
                    if !matches(&needle, &[id, label, v]) { continue; }
                    let item = format!("{id}:{v}");
                    if owned.contains(&item) { continue; }
                    let key = format!("give:{item}");
                    let armed = self.armed.as_deref() == Some(key.as_str());
                    let r = tile(ui, 84., armed.then_some(ACCENT), &self.catalog_art(id, v), label, if armed { "give?" } else { v }, if armed { ACCENT } else { DIM }, None);
                    if r.on_hover_text(&item).clicked() { clicked = Some((key, id.to_string(), v.to_string(), "/admin/grant")); }
                }
            }
        });
        if let Some((key, id, variant, path)) = clicked {
            if self.confirm(key) { act = Some(("changed", path, json!({"username": name, "item": id, "variant": variant}))); }
        }
        if let Some((tag, path, body)) = act { self.admin(tag, "POST", path.into(), Some(body)); }
    }

    // ---------- Events ----------

    fn events(&mut self, ui: &mut egui::Ui) {
        header(ui, "Events", "Seasonal looks for every app. A change reaches people when they next open the app, or as a Refresh bar within 10 minutes.");
        ui.label(RichText::new("One look at a time: turning one on turns the other off.").small().color(DIM));
        let looks = [
            ("christmas", "🎄", "Christmas look", "Snow on cards and the player, string lights, a Santa hat on the logo, pine sprigs and a candle. Shaking a phone brings snowmen."),
            ("tet", "🧧", "Tết look", "Peach and apricot blossoms falling and resting on cards, red lanterns, blossom branches and a red envelope. Shaking a phone drops red envelopes; on PC one drops every 12 minutes of music and may hold a few Orbs (at most 5 a day)."),
        ];
        let mut chosen = None;
        for (id, icon, name, note) in looks {
            card(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(icon).size(34.));
                    ui.vertical(|ui| {
                        ui.label(RichText::new(name).size(18.).strong());
                        ui.label(RichText::new(note).color(DIM));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let mut on = self.event == id;
                        if switch(ui, &mut on).changed() { chosen = Some(if on { id } else { "" }); }
                        ui.label(RichText::new(if self.event == id { "On for everyone" } else { "Off" }).color(if self.event == id { ACCENT } else { DIM }));
                    });
                });
            });
        }
        if let Some(event) = chosen { self.admin("event_saved", "PUT", "/admin/event".into(), Some(json!({"event": event}))); }
    }

    // ---------- Settings ----------

    fn settings(&mut self, ui: &mut egui::Ui) {
        header(ui, "Connect & AI", "Where the project lives, and how an AI can use this tool.");
        card(ui, |ui| {
            ui.label(RichText::new("Roy Music project folder").strong());
            let mut text = self.repo.to_string_lossy().into_owned();
            if ui.add(egui::TextEdit::singleline(&mut text).desired_width(f32::INFINITY)).changed() { self.repo = PathBuf::from(&text); }
            let found = self.repo.join("accounts/scenes.json").exists();
            ui.colored_label(if found { ACCENT } else { BAD }, if found { "Found. Effects, backgrounds and pictures are read from here." } else { "accounts/scenes.json not found in that folder." });
            if ui.button("Save and reload").clicked() {
                let _ = std::fs::create_dir_all(home());
                let _ = std::fs::write(home().join("config.json"), json!({"repo": self.repo.to_string_lossy()}).to_string());
                self.reload_lists();
                self.dirty_checked = None;
            }
        });
        card(ui, |ui| {
            ui.label(RichText::new("Let an AI manage Roy Music (MCP)").strong());
            ui.label("Add this to Claude's MCP settings, then ask it to add songs, effects or backgrounds. Sign in here first: the AI borrows this session.");
            let snippet = format!("{{\"mcpServers\": {{\"roy-admin\": {{\"command\": \"py\", \"args\": [\"-3\", \"{}\"]}}}}}}", self.repo.join("scripts/roy_admin_mcp.py").to_string_lossy().replace('\\', "/"));
            ui.add(egui::TextEdit::multiline(&mut snippet.clone()).code_editor().desired_rows(3).desired_width(f32::INFINITY));
            ui.horizontal(|ui| {
                if ui.button("Copy MCP settings").clicked() { ui.ctx().copy_text(snippet.clone()); }
                if ui.button("Open the AI guide").clicked() { let _ = std::process::Command::new("cmd").args(["/C", "start", ""]).arg(self.repo.join("docs/AI-LYRIC-GUIDE.md")).spawn(); }
            });
            ui.label(RichText::new("Give the AI docs/AI-LYRIC-GUIDE.md to read first: it explains effects, backgrounds, and what needs an app update.").small().color(DIM));
        });
        if ui.add(danger("Sign out", false)).clicked() { self.token = None; self.picked = None; self.chosen = None; let _ = std::fs::remove_file(home().join("token")); }
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_inner_size([1280., 820.]).with_min_inner_size([900., 600.]).with_title("Roy Admin"), ..Default::default() };
    eframe::run_native("Roy Admin", options, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variants_read_in_every_shape() {
        assert_eq!(variant_id(&json!({"id": "pink", "label": "Pink"})), "pink");
        assert_eq!(variant_id(&json!("gold")), "gold");
        assert_eq!(variant_id(&json!(["red", "Red", "FF5A4A"])), "red");
        assert_eq!(variant_color(&json!(["red", "Red", "FF5A4A"])), Some(Color32::from_rgb(0xFF, 0x5A, 0x4A)));
        assert!(matches("", &["x"]) && matches("ink", &["Pink"]) && !matches("blue", &["Pink"]));
    }
}
