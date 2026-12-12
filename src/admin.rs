//! Roy Admin: a private tool for the haidang account. Songs for the "Dang's" shelf, lyric backgrounds and effects for the shop,
//! users and Orbs. The same jobs are available to an AI through scripts/roy_admin_mcp.py (see docs/AI-LYRIC-GUIDE.md).
use eframe::egui::{self, Color32, RichText};
use serde_json::{Value, json};
use std::{path::{Path, PathBuf}, sync::mpsc};

const ACCOUNT: &str = "https://roynit.dangz.org/api/account";
const ACCENT: Color32 = Color32::from_rgb(30, 215, 96);
const PANEL: Color32 = Color32::from_rgb(28, 31, 38);
const WARN: Color32 = Color32::from_rgb(255, 176, 64);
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
enum Page { Songs, Backgrounds, Effects, Shop, Names, Users, Settings }

struct App {
    client: reqwest::blocking::Client,
    login: String, password: String, token: Option<String>,
    page: Page, repo: PathBuf,
    form: Form, tracks: Vec<Value>, editing: Option<(String, Form)>,
    effects: Vec<Value>, effect_edits: std::collections::HashMap<String, String>, new_effect: String,
    scenes: Vec<Value>, scene: SceneForm, publish_dirty_ok: bool,
    shop_items: Vec<Value>, prices: serde_json::Map<String, Value>, price_edits: std::collections::HashMap<String, String>, shop_filter: String,
    name_items: Vec<Value>, name_edits: std::collections::HashMap<String, String>,
    catalog: Vec<Value>, query: String, users: Vec<Value>, chosen: Option<String>, grant: usize, orbs_amount: String,
    status: (String, bool), busy: bool,
    tx: mpsc::Sender<(&'static str, Reply)>, rx: mpsc::Receiver<(&'static str, Reply)>,
}

fn message(response: reqwest::blocking::Response) -> Reply {
    let status = response.status();
    let body: Value = response.json().unwrap_or(Value::Null);
    if status.is_success() { Ok(body) } else { Err(body["error"].as_str().unwrap_or("Request failed").to_string()) }
}
fn read_list(path: &Path) -> Vec<Value> { std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default() }
fn python() -> &'static str { if cfg!(windows) { "py" } else { "python3" } }

/// The checks `scripts/add_effect.py` makes, so pasted JSON is refused here with a clear reason.
fn check_effect(v: &Value) -> Result<(), String> {
    let id = v["id"].as_str().unwrap_or("");
    let ok_id = |s: &str, max: usize| !s.is_empty() && s.len() <= max && s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
    if !id.starts_with("lfx_") || !ok_id(&id[4..], 30) { return Err("id must be lfx_ followed by lowercase letters, numbers or _".into()); }
    if BUILT_IN.contains(&id) { return Err("that id belongs to a built-in effect".into()); }
    for key in ["name", "note"] { if v[key].as_str().is_none_or(|t| t.trim().is_empty()) { return Err(format!("\"{key}\" is missing")); } }
    if !["glitch", "rise", "glow"].contains(&v["motion"].as_str().unwrap_or("")) { return Err("motion must be glitch, rise or glow".into()); }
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

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        Self::style(&cc.egui_ctx);
        let (tx, rx) = mpsc::channel();
        let saved = std::fs::read_to_string(home().join("config.json")).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok());
        let repo = saved.and_then(|c| c["repo"].as_str().map(PathBuf::from)).unwrap_or_else(|| PathBuf::from(r"D:\Roy-Music-source"));
        let mut app = Self {
            client: reqwest::blocking::Client::builder().timeout(std::time::Duration::from_secs(600)).build().expect("client"),
            login: "haidang".into(), password: String::new(), token: None, page: Page::Songs, repo,
            form: Form { artist: "haidang".into(), ..Form::default() }, tracks: vec![], editing: None,
            effects: vec![], effect_edits: Default::default(), new_effect: EFFECT_TEMPLATE.into(), scenes: vec![], scene: SceneForm::default(), publish_dirty_ok: false,
            shop_items: vec![], prices: Default::default(), price_edits: Default::default(), shop_filter: String::new(),
            name_items: vec![], name_edits: Default::default(), catalog: vec![], query: String::new(), users: vec![], chosen: None, grant: 0, orbs_amount: "1000".into(),
            status: (String::new(), false), busy: false, tx, rx,
        };
        if cfg!(debug_assertions) { app.token = std::env::var("ROYNIT_ADMIN_TOKEN").ok(); }
        app.reload_lists();
        app.refresh();
        if app.token.is_some() { app.admin("catalog", "GET", "/admin/catalog".into(), None); app.admin("name_prices", "GET", "/admin/name-prices".into(), None); app.search(); }
        app
    }
    fn style(ctx: &egui::Context) {
        let mut v = egui::Visuals::dark();
        v.panel_fill = Color32::from_rgb(18, 20, 25);
        v.window_fill = PANEL;
        v.extreme_bg_color = Color32::from_rgb(12, 14, 18);
        v.widgets.noninteractive.corner_radius = 8.into();
        for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active] { w.corner_radius = 8.into(); }
        v.widgets.inactive.bg_fill = Color32::from_rgb(44, 48, 58);
        v.widgets.hovered.bg_fill = Color32::from_rgb(58, 64, 78);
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
    fn run(&mut self, tag: &'static str, job: impl FnOnce(&reqwest::blocking::Client) -> Reply + Send + 'static) {
        self.busy = true;
        let (client, tx) = (self.client.clone(), self.tx.clone());
        std::thread::spawn(move || { let _ = tx.send((tag, job(&client))); });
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
    fn search(&mut self) { let q: String = self.query.trim().chars().filter(|c| c.is_alphanumeric() || *c == '_').collect(); self.admin("users", "GET", format!("/admin/users?q={q}"), None); }
    fn refresh(&mut self) { self.run("list", |c| c.get(format!("{}/tracks", dang())).send().map_err(|e| e.to_string()).and_then(message)); }
    fn reload_lists(&mut self) {
        self.effects = read_list(&self.repo.join("accounts/effects.json"));
        self.scenes = read_list(&self.repo.join("accounts/scenes.json"));
        self.prices = std::fs::read_to_string(self.repo.join("accounts/shop_prices.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        // Items with pictures come from assets/shop/catalog.json; the lyric looks the apps draw themselves are only in shop_catalog.mjs.
        let mut items: Vec<Value> = std::fs::read_to_string(self.repo.join("assets/shop/catalog.json")).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).and_then(|v| v["items"].as_array().cloned()).unwrap_or_default();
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
}

fn card<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::new().fill(PANEL).corner_radius(12).inner_margin(16).show(ui, |ui| { ui.set_width(ui.available_width()); add(ui) }).inner
}
fn primary(text: &str) -> egui::Button<'static> { egui::Button::new(RichText::new(text.to_string()).strong().color(Color32::BLACK)).fill(ACCENT) }
fn title(ui: &mut egui::Ui, text: &str, sub: &str) { ui.heading(text); ui.label(RichText::new(sub).color(Color32::GRAY)); ui.add_space(4.); }
fn field(ui: &mut egui::Ui, label: &str, value: &mut String, hint: &str) {
    ui.label(RichText::new(label).small().color(Color32::GRAY));
    ui.add(egui::TextEdit::singleline(value).hint_text(hint).desired_width(f32::INFINITY));
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        while let Ok((tag, reply)) = self.rx.try_recv() {
            self.busy = false;
            match (tag, reply) {
                ("login", Ok(v)) => {
                    self.token = v["token"].as_str().map(str::to_string);
                    self.password.clear();
                    // The AI tools (scripts/roy_admin_mcp.py) borrow this session.
                    if let Some(t) = &self.token { let _ = std::fs::create_dir_all(home()); let _ = std::fs::write(home().join("token"), t); }
                    self.say("Signed in.", false);
                    self.admin("catalog", "GET", "/admin/catalog".into(), None);
                    self.admin("name_prices", "GET", "/admin/name-prices".into(), None);
                    self.search();
                }
                ("name_prices", Ok(v)) => self.name_items = v["items"].as_array().cloned().unwrap_or_default(),
                ("name_saved", Ok(_)) => { self.say("Price saved. Everyone sees it right away.", false); self.name_edits.clear(); self.admin("name_prices", "GET", "/admin/name-prices".into(), None); }
                ("catalog", Ok(v)) => self.catalog = v["items"].as_array().cloned().unwrap_or_default(),
                ("users", Ok(v)) => self.users = v["users"].as_array().cloned().unwrap_or_default(),
                ("list", Ok(v)) => self.tracks = v["tracks"].as_array().cloned().unwrap_or_default(),
                ("changed", Ok(_)) => { self.say("Done.", false); self.search(); }
                ("edited", Ok(_)) => { self.say("Saved.", false); self.editing = None; self.refresh(); }
                ("upload", Ok(_)) => { self.form = Form { artist: self.form.artist.clone(), ..Form::default() }; self.say("Song added to Dang's.", false); self.refresh(); }
                ("delete", Ok(_)) => { self.say("Song deleted.", false); self.refresh(); }
                ("orbs", Ok(v)) => { self.say(format!("Done. New balance: {}", v["orbs"]), false); self.search(); }
                ("scene", Ok(v)) => { self.say(format!("{} Press Publish to put it in the shop.", v["out"].as_str().unwrap_or("Added.")), false); self.scene = SceneForm::default(); self.reload_lists(); }
                ("publish", Ok(_)) => self.say("Published: the shop and the apps now have the new effects and backgrounds.", false),
                (_, Err(e)) => self.say(e, true),
                _ => {}
            }
        }
        if self.token.is_none() { return self.sign_in(ctx); }
        egui::SidePanel::left("nav").exact_width(190.).frame(egui::Frame::new().fill(Color32::from_rgb(14, 16, 20)).inner_margin(14)).show(ctx, |ui| {
            ui.label(RichText::new("Roy Admin").size(22.).strong().color(ACCENT));
            ui.label(RichText::new("haidang").small().color(Color32::GRAY));
            ui.add_space(14.);
            for (page, icon, name) in [(Page::Songs, "♪", "Songs"), (Page::Backgrounds, "▣", "Backgrounds"), (Page::Effects, "✦", "Lyric effects"), (Page::Shop, "◆", "Shop items"), (Page::Names, "Aa", "Name styles"), (Page::Users, "☺", "Users & Orbs"), (Page::Settings, "⚙", "Connect & AI")] {
                let on = self.page == page;
                let text = RichText::new(format!("{icon}   {name}")).size(16.).color(if on { Color32::BLACK } else { Color32::WHITE });
                if ui.add_sized([ui.available_width(), 38.], egui::Button::new(text).fill(if on { ACCENT } else { Color32::TRANSPARENT })).clicked() { self.page = page; }
            }
            ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                if self.busy { ui.horizontal(|ui| { ui.spinner(); ui.label("Working…"); }); }
            });
        });
        egui::TopBottomPanel::bottom("status").frame(egui::Frame::new().fill(Color32::from_rgb(14, 16, 20)).inner_margin(egui::Margin::symmetric(16, 8))).show(ctx, |ui| {
            let (text, bad) = &self.status;
            ui.label(RichText::new(if text.is_empty() { "Ready" } else { text }).color(if *bad { Color32::from_rgb(255, 110, 110) } else if text.is_empty() { Color32::GRAY } else { ACCENT }));
        });
        egui::CentralPanel::default().frame(egui::Frame::new().inner_margin(20)).show(ctx, |ui| {
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| match self.page {
                Page::Songs => self.songs(ui),
                Page::Backgrounds => self.backgrounds(ui, ctx),
                Page::Effects => self.effects_page(ui),
                Page::Users => self.people(ui),
                Page::Shop => self.shop(ui),
                Page::Names => self.names(ui),
                Page::Settings => self.settings(ui),
            });
        });
    }
}

impl App {
    fn sign_in(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(ui.available_height() * 0.22);
                ui.label(RichText::new("Roy Admin").size(34.).strong().color(ACCENT));
                ui.label(RichText::new("Sign in with the haidang account").color(Color32::GRAY));
                ui.add_space(14.);
                ui.add(egui::TextEdit::singleline(&mut self.login).hint_text("username").desired_width(300.));
                let pass = ui.add(egui::TextEdit::singleline(&mut self.password).password(true).hint_text("password").desired_width(300.));
                let enter = pass.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if (ui.add_enabled(!self.busy, primary("Sign in")).clicked() || enter) && !self.busy {
                    let body = json!({"login": self.login, "password": self.password});
                    self.run("login", move |c| c.post(format!("{ACCOUNT}/login")).json(&body).send().map_err(|e| e.to_string()).and_then(message));
                }
                if !self.status.0.is_empty() { ui.colored_label(Color32::from_rgb(255, 110, 110), &self.status.0); }
            });
        });
    }

    fn looks(ui: &mut egui::Ui, id: &str, catalog: &[Value], scene: &mut String, effect: &mut String) {
        for (label, kind, value) in [("Default background", "lyric_bg", scene), ("Default lyric effect", "lyric_fx", effect)] {
            ui.label(RichText::new(label).small().color(Color32::GRAY));
            let shown = catalog.iter().find(|i| i["id"] == value.as_str()).and_then(|i| i["name"].as_str()).unwrap_or(if value.is_empty() { "None" } else { value.as_str() }).to_string();
            egui::ComboBox::from_id_salt((id, kind)).width(260.).selected_text(shown).show_ui(ui, |ui| {
                ui.selectable_value(value, String::new(), "None");
                for item in catalog.iter().filter(|i| i["kind"] == kind) { ui.selectable_value(value, item["id"].as_str().unwrap_or("").to_string(), item["name"].as_str().unwrap_or("")); }
            });
        }
    }

    fn songs(&mut self, ui: &mut egui::Ui) {
        title(ui, "Songs", "Music on the Dang's shelf: everyone sees it on the home page.");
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
                ui.label(RichText::new("Lyrics (LRC with times, or plain text)").small().color(Color32::GRAY));
                if ui.small_button("Load .lrc…").clicked() { if let Some(p) = Self::pick(&["lrc", "txt"]) { if let Ok(t) = std::fs::read_to_string(p) { self.form.lyrics = t; } } }
            });
            ui.add(egui::TextEdit::multiline(&mut self.form.lyrics).desired_rows(5).desired_width(f32::INFINITY).font(egui::TextStyle::Monospace).hint_text("[00:12.40]First line"));
            let ready = self.form.audio.is_some() && !self.form.title.trim().is_empty() && !self.busy;
            if ui.add_enabled(ready, primary("Upload song")).clicked() { self.upload(); }
        });
        ui.add_space(6.);
        ui.label(RichText::new(format!("On the shelf ({})", self.tracks.len())).strong());
        let (mut delete, mut edit) = (None, None);
        for t in &self.tracks {
            card(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new(t["title"].as_str().unwrap_or("")).strong());
                        ui.label(RichText::new(t["artist"].as_str().unwrap_or("")).small().color(Color32::GRAY));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Delete").clicked() { delete = t["id"].as_str().map(str::to_string); }
                        if ui.button("Edit").clicked() { edit = Some(t.clone()); }
                    });
                });
            });
        }
        if let Some(t) = edit {
            let text = |k: &str| t[k].as_str().unwrap_or("").to_string();
            self.editing = Some((text("id"), Form { title: text("title"), artist: text("artist"), album: text("album"), lyrics: text("lyrics"), scene: text("scene"), effect: text("effect"), ..Form::default() }));
        }
        if let Some(id) = delete { self.admin("delete", "DELETE", format!("/admin/tracks/{id}"), None); }
        if let Some((id, mut form)) = self.editing.take() {
            let mut keep = true;
            card(ui, |ui| {
                ui.label(RichText::new("Edit song").strong());
                ui.columns(2, |cols| { field(&mut cols[0], "Title", &mut form.title, ""); field(&mut cols[1], "Artist", &mut form.artist, ""); });
                field(ui, "Album", &mut form.album, "");
                Self::looks(ui, "edit", &self.catalog, &mut form.scene, &mut form.effect);
                ui.add(egui::TextEdit::multiline(&mut form.lyrics).desired_rows(5).desired_width(f32::INFINITY).font(egui::TextStyle::Monospace));
                ui.horizontal(|ui| {
                    if ui.add(primary("Save")).clicked() {
                        let body = json!({"title": form.title, "artist": form.artist, "album": form.album, "lyrics": form.lyrics, "scene": form.scene, "effect": form.effect});
                        self.admin("edited", "PATCH", format!("/admin/tracks/{id}"), Some(body));
                        keep = false;
                    }
                    if ui.button("Cancel").clicked() { keep = false; }
                });
            });
            if keep { self.editing = Some((id, form)); }
        }
    }

    fn backgrounds(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        title(ui, "Lyric backgrounds", "Add a video or a picture, then drag the lyrics to where they should sit.");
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
            if let Some(tex) = self.scene.poster.clone() {
                ui.label(RichText::new("Drag the lyrics (or click) to place them").small().color(Color32::GRAY));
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
                painter.rect(block, 6, Color32::from_black_alpha(110), egui::Stroke::new(1.5, ACCENT), egui::StrokeKind::Outside);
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
                let ready = !self.scene.id.is_empty() && !self.scene.name.trim().is_empty() && !self.busy;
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
            }
        });
        ui.add_space(6.);
        ui.label(RichText::new(format!("In the shop ({})", self.scenes.len())).strong());
        for s in &self.scenes {
            card(ui, |ui| {
                let spot = &s["spot"];
                ui.label(RichText::new(s["name"].as_str().unwrap_or("")).strong());
                ui.label(RichText::new(format!("{} · {} Orbs · lyrics at x {:.2}, y {:.2}, width {:.2}, size {:.2}, {}", s["id"].as_str().unwrap_or(""), s["price"], spot["x"].as_f64().unwrap_or(0.), spot["y"].as_f64().unwrap_or(0.), spot["width"].as_f64().unwrap_or(0.), spot["size"].as_f64().unwrap_or(1.), if spot["left"] == true { "left" } else { "centered" })).small().color(Color32::GRAY));
            });
        }
        self.publish_bar(ui);
    }

    fn effects_page(&mut self, ui: &mut egui::Ui) {
        title(ui, "Lyric effects", "Each effect is a small piece of JSON. Copy it to an AI, or paste one an AI wrote for you.");
        card(ui, |ui| {
            ui.label(RichText::new("New effect: paste the JSON here").strong());
            ui.label(RichText::new("motion: glitch, rise or glow. variants: [id, label, RRGGBB]. See docs/AI-LYRIC-GUIDE.md.").small().color(Color32::GRAY));
            ui.add(egui::TextEdit::multiline(&mut self.new_effect).code_editor().desired_rows(10).desired_width(f32::INFINITY));
            ui.horizontal(|ui| {
                if ui.add(primary("Check and add")).clicked() {
                    match serde_json::from_str::<Value>(&self.new_effect).map_err(|e| e.to_string()).and_then(|v| check_effect(&v).map(|_| v)) {
                        Ok(mut v) => {
                            if v["tier"].is_null() { v["tier"] = json!("rare"); }
                            let id = v["id"].clone();
                            self.effects.retain(|e| e["id"] != id);
                            self.effects.push(v);
                            match self.save_effects() { Ok(()) => self.say("Effect saved. Press Publish to put it in the shop.", false), Err(e) => self.say(e, true) }
                        }
                        Err(e) => self.say(format!("That JSON can't be used: {e}"), true),
                    }
                }
                if ui.button("Reset to the example").clicked() { self.new_effect = EFFECT_TEMPLATE.into(); }
            });
        });
        ui.add_space(6.);
        ui.label(RichText::new(format!("In the shop ({})  ·  the four built-in effects are not listed", self.effects.len())).strong());
        let mut remove = None;
        let mut update: Option<Value> = None;
        for e in self.effects.clone() {
            let id = e["id"].as_str().unwrap_or("").to_string();
            card(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(e["name"].as_str().unwrap_or("")).strong().size(17.));
                    ui.label(RichText::new(format!("{} · {} · {} Orbs", id, e["motion"].as_str().unwrap_or(""), e["price"])).small().color(Color32::GRAY));
                    for v in e["variants"].as_array().into_iter().flatten() {
                        let (rect, _) = ui.allocate_exact_size(egui::vec2(16., 16.), egui::Sense::hover());
                        ui.painter().circle_filled(rect.center(), 8., hex_color(v[2].as_str().unwrap_or("")));
                    }
                });
                ui.label(RichText::new(e["note"].as_str().unwrap_or("")).color(Color32::GRAY));
                let text = self.effect_edits.entry(id.clone()).or_insert_with(|| serde_json::to_string_pretty(&e).unwrap_or_default());
                ui.label(RichText::new("Code (edit it, or copy it to an AI)").small().color(Color32::GRAY));
                ui.add(egui::TextEdit::multiline(text).code_editor().desired_rows(8).desired_width(f32::INFINITY));
                let draft = text.clone();
                ui.horizontal(|ui| {
                    if ui.button("Copy code").clicked() { ui.ctx().copy_text(draft.clone()); }
                    if ui.add(primary("Save changes")).clicked() {
                        match serde_json::from_str::<Value>(&draft).map_err(|e| e.to_string()).and_then(|v| check_effect(&v).map(|_| v)) {
                            Ok(v) => update = Some(v),
                            Err(err) => self.status = (format!("Not saved: {err}"), true),
                        }
                    }
                    if ui.button("Remove").clicked() { remove = Some(id.clone()); }
                });
            });
        }
        if let Some(v) = update {
            let id = v["id"].clone();
            self.effects.retain(|e| e["id"] != id);
            self.effects.push(v);
            self.effect_edits.clear();
            match self.save_effects() { Ok(()) => self.say("Saved. Press Publish to put it in the shop.", false), Err(e) => self.say(e, true) }
        }
        if let Some(id) = remove {
            self.effects.retain(|e| e["id"] != id.as_str());
            self.effect_edits.remove(&id);
            match self.save_effects() { Ok(()) => self.say("Removed. Press Publish to update the shop.", false), Err(e) => self.say(e, true) }
        }
        self.publish_bar(ui);
    }

    /// Sends the shop lists to the apps. Refuses to go live with someone's half-finished edits to the account Worker.
    fn publish_bar(&mut self, ui: &mut egui::Ui) {
        ui.add_space(8.);
        card(ui, |ui| {
            ui.label(RichText::new("Publish").strong());
            ui.label(RichText::new("New effects and backgrounds reach the shop and the apps only after this.").small().color(Color32::GRAY));
            let repo = self.repo.clone();
            let dirty = std::process::Command::new("git").args(["status", "--porcelain", "accounts/worker.mjs"]).current_dir(&repo).output().map(|o| !o.stdout.is_empty()).unwrap_or(false);
            if dirty {
                ui.colored_label(WARN, "accounts/worker.mjs has changes that are not committed; publishing would send them live too.");
                ui.checkbox(&mut self.publish_dirty_ok, "I know, publish anyway");
            }
            let allowed = !dirty || self.publish_dirty_ok;
            if ui.add_enabled(allowed && !self.busy, primary("Publish to the shop")).clicked() {
                self.run("publish", move |_| {
                    let npx = if cfg!(windows) { "npx.cmd" } else { "npx" };
                    let out = std::process::Command::new(npx).args(["--yes", "wrangler", "deploy"]).current_dir(repo.join("accounts")).output().map_err(|e| e.to_string())?;
                    if out.status.success() { Ok(json!({})) } else { Err(String::from_utf8_lossy(&out.stderr).lines().last().unwrap_or("Deploy failed").to_string()) }
                });
            }
        });
    }

    fn shop(&mut self, ui: &mut egui::Ui) {
        title(ui, "Shop items", "Everything already sold: profile decorations, plates, frames, effects, and the built-in lyric looks.");
        ui.label(RichText::new("Price is the one thing changed here without an app update. Names, pictures and motions are drawn by the apps (scripts/shop_assets.py); the code box shows each item's data.").small().color(Color32::GRAY));
        ui.add(egui::TextEdit::singleline(&mut self.shop_filter).hint_text("Filter by name or id").desired_width(280.));
        let needle = self.shop_filter.trim().to_lowercase();
        let (mut set, mut clear): (Option<(String, u64)>, Option<String>) = (None, None);
        for (kind, heading) in [("decoration", "Profile decorations"), ("nameplate", "Name plates"), ("frame", "Avatar frames"), ("effect", "Profile effects"), ("lyric_fx", "Lyric effects (built in)"), ("lyric_bg", "Lyric backgrounds (built in)")] {
            let group: Vec<Value> = self.shop_items.iter().filter(|i| i["kind"] == kind && (needle.is_empty() || i["id"].as_str().unwrap_or("").to_lowercase().contains(&needle) || i["name"].as_str().unwrap_or("").to_lowercase().contains(&needle))).cloned().collect();
            if group.is_empty() { continue; }
            ui.add_space(6.);
            ui.label(RichText::new(format!("{heading} ({})", group.len())).strong().size(17.));
            for item in group {
                let id = item["id"].as_str().unwrap_or("").to_string();
                let base = item["price"].as_u64().unwrap_or(0);
                let now = self.prices.get(&id).and_then(Value::as_u64).unwrap_or(base);
                card(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(item["name"].as_str().unwrap_or(&id)).strong().size(16.));
                        ui.label(RichText::new(format!("{id} · {}", item["tier"].as_str().unwrap_or("built in"))).small().color(Color32::GRAY));
                        for v in item["variants"].as_array().into_iter().flatten() {
                            let color = v["color"].as_str().map(hex_color).unwrap_or(Color32::GRAY);
                            let (rect, r) = ui.allocate_exact_size(egui::vec2(16., 16.), egui::Sense::hover());
                            ui.painter().circle_filled(rect.center(), 8., color);
                            r.on_hover_text(v["label"].as_str().or(v.as_str()).unwrap_or(""));
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.label("Price");
                        let text = self.price_edits.entry(id.clone()).or_insert_with(|| now.to_string());
                        ui.add(egui::TextEdit::singleline(text).desired_width(80.));
                        ui.label(RichText::new("Orbs").color(Color32::GRAY));
                        if let Ok(price) = text.trim().parse::<u64>() { if price > 0 && price != now && ui.add(primary("Save price")).clicked() { set = Some((id.clone(), price)); } }
                        if self.prices.contains_key(&id) {
                            ui.label(RichText::new(format!("changed (was {base})")).small().color(WARN));
                            if ui.small_button("Reset").clicked() { clear = Some(id.clone()); }
                        }
                    });
                    egui::CollapsingHeader::new("Code").id_salt(&id).show(ui, |ui| {
                        let mut json = serde_json::to_string_pretty(&item).unwrap_or_default();
                        if ui.button("Copy code").clicked() { ui.ctx().copy_text(json.clone()); }
                        ui.add(egui::TextEdit::multiline(&mut json).code_editor().desired_rows(8).desired_width(f32::INFINITY).interactive(true));
                    });
                });
            }
        }
        if let Some((id, price)) = set { self.prices.insert(id.clone(), json!(price)); self.price_edits.remove(&id); match self.save_prices() { Ok(()) => self.say("Price saved. Press Publish to put it in the shop.", false), Err(e) => self.say(e, true) } }
        if let Some(id) = clear { self.prices.remove(&id); self.price_edits.remove(&id); match self.save_prices() { Ok(()) => self.say("Back to the original price. Press Publish.", false), Err(e) => self.say(e, true) } }
        self.publish_bar(ui);
    }

    fn names(&mut self, ui: &mut egui::Ui) {
        title(ui, "Name styles", "Fonts, effects and the custom colour people can buy for their name. Price 0 makes one free for everyone; a change is live at once, no app update.");
        ui.label(RichText::new("Your own account can use all of them without buying. Colours from the seven swatches are always free.").small().color(Color32::GRAY));
        let mut set: Option<(String, String, Option<u64>)> = None;
        for (kind, heading) in [("font", "Fonts"), ("effect", "Effects"), ("color", "Custom colour"), ("frame", "Profile frames")] {
            let group: Vec<Value> = self.name_items.iter().filter(|i| i["kind"] == kind).cloned().collect();
            if group.is_empty() { continue; }
            ui.add_space(6.);
            ui.label(RichText::new(format!("{heading} ({})", group.len())).strong().size(17.));
            for item in group {
                let id = item["id"].as_str().unwrap_or("").to_string();
                let (price, default) = (item["price"].as_u64().unwrap_or(0), item["default"].as_u64().unwrap_or(0));
                let key = format!("{kind}:{id}");
                card(ui, |ui| ui.horizontal(|ui| {
                    ui.label(RichText::new(&id).strong().size(16.));
                    ui.label(RichText::new(if price == 0 { "free".to_string() } else { format!("{price} Orbs") }).small().color(if price == 0 { ACCENT } else { Color32::GRAY }));
                    if price != default { ui.label(RichText::new(format!("was {default}")).small().color(Color32::from_rgb(230, 160, 60))); }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if price != default && ui.button("Reset").clicked() { set = Some((kind.to_string(), id.clone(), None)); }
                        let text = self.name_edits.entry(key.clone()).or_insert_with(|| price.to_string());
                        if let Ok(new) = text.trim().parse::<u64>() { if new != price && ui.add(primary("Save price")).clicked() { set = Some((kind.to_string(), id.clone(), Some(new))); } }
                        ui.add(egui::TextEdit::singleline(text).desired_width(80.));
                    });
                }));
            }
        }
        if let Some((kind, id, price)) = set { self.admin("name_saved", "PUT", "/admin/name-prices".into(), Some(json!({"kind": kind, "id": id, "price": price}))); }
    }
    fn people(&mut self, ui: &mut egui::Ui) {
        title(ui, "Users & Orbs", "Find someone, then give Orbs or shop items.");
        ui.horizontal(|ui| {
            let enter = ui.add(egui::TextEdit::singleline(&mut self.query).hint_text("Search by username").desired_width(280.)).lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if ui.add(primary("Search")).clicked() || enter { self.search(); }
        });
        let mut act: Option<(&'static str, String, Value)> = None;
        for u in self.users.clone() {
            let name = u["username"].as_str().unwrap_or("").to_string();
            let open = self.chosen.as_deref() == Some(name.as_str());
            card(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new(&name).strong());
                        ui.label(RichText::new(format!("{} · {} Orbs", u["display_name"].as_str().unwrap_or(""), u["orbs"])).small().color(Color32::GRAY));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { if ui.button(if open { "Close" } else { "Manage" }).clicked() { self.chosen = if open { None } else { Some(name.clone()) }; } });
                });
                if !open { return; }
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label("Orbs (a minus takes)");
                    ui.add(egui::TextEdit::singleline(&mut self.orbs_amount).desired_width(90.));
                    if let Ok(amount) = self.orbs_amount.trim().parse::<i64>() { if ui.add(primary("Apply")).clicked() { act = Some(("orbs", "/admin/orbs".into(), json!({"username": name, "amount": amount}))); } }
                });
                let options: Vec<(String, String, String)> = self.catalog.iter().flat_map(|i| {
                    let (id, label) = (i["id"].as_str().unwrap_or("").to_string(), i["name"].as_str().unwrap_or("").to_string());
                    i["variants"].as_array().cloned().unwrap_or_default().into_iter().map(move |v| { let v = v.as_str().unwrap_or("").to_string(); (id.clone(), v.clone(), format!("{label} · {v}")) })
                }).collect();
                ui.horizontal(|ui| {
                    ui.label("Give item");
                    self.grant = self.grant.min(options.len().saturating_sub(1));
                    let shown = options.get(self.grant).map(|o| o.2.clone()).unwrap_or_default();
                    egui::ComboBox::from_id_salt("grant").width(280.).selected_text(shown).show_ui(ui, |ui| { for (i, o) in options.iter().enumerate() { ui.selectable_value(&mut self.grant, i, &o.2); } });
                    if let Some(o) = options.get(self.grant) { if ui.add(primary("Give")).clicked() { act = Some(("changed", "/admin/grant".into(), json!({"username": name, "item": o.0, "variant": o.1}))); } }
                });
                for item in u["items"].as_array().into_iter().flatten().filter_map(Value::as_str) {
                    ui.horizontal(|ui| {
                        ui.label(item);
                        if let Some((id, variant)) = item.split_once(':') { if ui.small_button("Take back").clicked() { act = Some(("changed", "/admin/revoke".into(), json!({"username": name, "item": id, "variant": variant}))); } }
                    });
                }
            });
        }
        if let Some((tag, path, body)) = act { self.admin(tag, "POST", path, Some(body)); }
    }

    fn settings(&mut self, ui: &mut egui::Ui) {
        title(ui, "Connect & AI", "Where the project lives, and how an AI can use this tool.");
        card(ui, |ui| {
            ui.label(RichText::new("Roy Music project folder").strong());
            let mut text = self.repo.to_string_lossy().into_owned();
            if ui.add(egui::TextEdit::singleline(&mut text).desired_width(f32::INFINITY)).changed() { self.repo = PathBuf::from(&text); }
            let found = self.repo.join("accounts/scenes.json").exists();
            ui.colored_label(if found { ACCENT } else { Color32::from_rgb(255, 110, 110) }, if found { "Found. Effects and backgrounds are read from here." } else { "accounts/scenes.json not found in that folder." });
            if ui.button("Save and reload").clicked() {
                let _ = std::fs::create_dir_all(home());
                let _ = std::fs::write(home().join("config.json"), json!({"repo": self.repo.to_string_lossy()}).to_string());
                self.reload_lists();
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
            ui.label(RichText::new("Give the AI docs/AI-LYRIC-GUIDE.md to read first: it explains effects, backgrounds, and what needs an app update.").small().color(Color32::GRAY));
        });
        if ui.button("Sign out").clicked() { self.token = None; let _ = std::fs::remove_file(home().join("token")); }
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_inner_size([1060., 760.]).with_min_inner_size([820., 560.]).with_title("Roy Admin"), ..Default::default() };
    eframe::run_native("Roy Admin", options, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}
