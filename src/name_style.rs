//! How a name looks: a font, an effect and a colour, picked by each person and kept by the Dang Worker.
//! Fonts are the ones every Windows machine already has, read from disk like the app's own font, so nothing is bundled.
use super::*;
use egui::{FontFamily, FontId, Pos2, Vec2, ecolor::Hsva, epaint::TextShape, text::{LayoutJob, TextFormat, TextWrapping}};
use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, LazyLock, Mutex, mpsc},
    time::{Duration, Instant},
};

#[derive(Clone, PartialEq, Debug)]
pub struct Style {
    pub font: String,
    pub effect: String,
    pub color: String,
    /// An art frame round the profile card ("" for none).
    pub frame: String,
}
impl Default for Style {
    fn default() -> Self {
        Self { font: "default".into(), effect: "solid".into(), color: String::new(), frame: String::new() }
    }
}
impl Style {
    fn from_json(v: &Value) -> Style {
        let pick = |key: &str, list: &[(&str, &str)], none: &str| {
            let value = v[key].as_str().unwrap_or(none);
            if list.iter().any(|(id, _)| *id == value) { value.to_owned() } else { none.to_owned() }
        };
        let color = v["color"].as_str().filter(|c| Color32::from_hex(c).is_ok()).unwrap_or("").to_owned();
        Style { font: pick("font", &FONTS, "default"), effect: pick("effect", &EFFECTS, "solid"), color, frame: v["frame"].as_str().filter(|f| super::frame_art::known(f)).unwrap_or("").to_owned() }
    }
    fn plain(&self) -> bool {
        *self == Style::default()
    }
}

/// (id, label); the ids are the ones the Worker accepts.
pub(super) const FONTS: [(&str, &str); 24] = [
    ("default", "Default"), ("eightbit", "8 bit"), ("arcade", "Arcade"), ("pixel", "Pixel"), ("medieval", "Medieval"), ("gothic", "Gothic"),
    ("cherry", "Cherry"), ("rounded", "Rounded"), ("script", "Script"), ("marker", "Marker"), ("bungee", "Bungee"), ("creepster", "Creepy"),
    ("orbitron", "Sci-fi"), ("bangers", "Comic"), ("lobster", "Retro"), ("caveat", "Handwriting"), ("cinzel", "Roman"),
    ("serif", "Serif"), ("mono", "Mono"), ("signature", "Signature"), ("impact", "Impact"), ("ink", "Ink"), ("condensed", "Condensed"), ("light", "Light"),
];
pub(super) const EFFECTS: [(&str, &str); 7] = [
    ("solid", "Solid"), ("gradient", "Gradient"), ("neon", "Neon"), ("animated", "Toon"),
    ("pop", "Pop"), ("gummy", "Gummy"), ("prism", "Prism"),
];
const SWATCHES: [&str; 7] = ["#7c4dff", "#25d366", "#1d9bf0", "#c026d3", "#e11d48", "#ff5722", "#e0b100"];
/// The open-source fonts shipped with the app (licences in assets/fonts/name/LICENSES.txt).
const FILES: [(&str, &[u8]); 16] = [
    ("eightbit", include_bytes!("../assets/fonts/name/eightbit.ttf")),
    ("arcade", include_bytes!("../assets/fonts/name/arcade.ttf")),
    ("pixel", include_bytes!("../assets/fonts/name/pixel.ttf")),
    ("medieval", include_bytes!("../assets/fonts/name/medieval.ttf")),
    ("gothic", include_bytes!("../assets/fonts/name/gothic.ttf")),
    ("cherry", include_bytes!("../assets/fonts/name/cherry.ttf")),
    ("rounded", include_bytes!("../assets/fonts/name/rounded.ttf")),
    ("script", include_bytes!("../assets/fonts/name/script.ttf")),
    ("marker", include_bytes!("../assets/fonts/name/marker.ttf")),
    ("bungee", include_bytes!("../assets/fonts/name/bungee.ttf")),
    ("creepster", include_bytes!("../assets/fonts/name/creepster.ttf")),
    ("orbitron", include_bytes!("../assets/fonts/name/orbitron.ttf")),
    ("bangers", include_bytes!("../assets/fonts/name/bangers.ttf")),
    ("lobster", include_bytes!("../assets/fonts/name/lobster.ttf")),
    ("caveat", include_bytes!("../assets/fonts/name/caveat.ttf")),
    ("cinzel", include_bytes!("../assets/fonts/name/cinzel.ttf")),
];
/// Fonts every Windows machine already has, read from disk like the app's own font.
const WINDOWS: [(&str, &str); 6] = [
    ("serif", "georgia.ttf"), ("mono", "consola.ttf"), ("signature", "segoesc.ttf"),
    ("impact", "impact.ttf"), ("ink", "Inkfree.ttf"), ("light", "segoeuil.ttf"),
];

/// Adds one font family per choice, with the normal fonts behind it for the letters a decorative font lacks (accents, Asian scripts).
/// A Windows font that is missing just falls back to the normal chain, so every family exists.
pub fn install(fonts: &mut egui::FontDefinitions) {
    let chain = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let mut add = |fonts: &mut egui::FontDefinitions, id: &str, data: Option<egui::FontData>| {
        let key = format!("name-{id}");
        let mut family = chain.clone();
        if let Some(data) = data {
            fonts.font_data.insert(key.clone(), data.into());
            family.insert(0, key.clone());
        }
        fonts.families.insert(FontFamily::Name(key.into()), family);
    };
    for (id, bytes) in FILES {
        add(fonts, id, Some(egui::FontData::from_static(bytes)));
    }
    for (id, file) in WINDOWS {
        add(fonts, id, std::fs::read(format!("C:\\Windows\\Fonts\\{file}")).ok().map(egui::FontData::from_owned));
    }
    add(fonts, "condensed", std::fs::read("C:\\Windows\\Fonts\\ARIALN.TTF").ok().map(egui::FontData::from_owned));
    add(fonts, "default", None);
}

// ---- reading other people's styles ----------------------------------------------------------------------------------

#[derive(Default)]
struct Book {
    styles: HashMap<String, (Option<Style>, Instant)>,
    pending: HashSet<String>,
    busy: bool,
}
static BOOK: LazyLock<Mutex<Book>> = LazyLock::new(Default::default);
const REFRESH: Duration = Duration::from_secs(600);

fn book() -> std::sync::MutexGuard<'static, Book> {
    BOOK.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The style a person chose, if any. An unknown id is queued and fetched in a batch, so a screen full of people is one request.
pub fn of(ctx: &egui::Context, id: &str) -> Option<Style> {
    if id.is_empty() {
        return None;
    }
    let mut book = book();
    let known = book.styles.get(id).cloned();
    let stale = known.as_ref().is_none_or(|(_, at)| at.elapsed() > REFRESH);
    if stale && book.pending.insert(id.to_owned()) && !book.busy {
        book.busy = true;
        let ctx = ctx.clone();
        std::thread::spawn(move || fetch(ctx));
    }
    known.and_then(|(style, _)| style)
}

fn fetch(ctx: egui::Context) {
    let client = reqwest::blocking::Client::builder().timeout(Duration::from_secs(8)).build();
    loop {
        std::thread::sleep(Duration::from_millis(150));
        let ids: Vec<String> = {
            let mut book = book();
            let ids: Vec<String> = book.pending.iter().take(60).cloned().collect();
            for id in &ids {
                book.pending.remove(id);
            }
            if ids.is_empty() {
                book.busy = false;
                return;
            }
            ids
        };
        let reply = client.as_ref().map_err(|e| e.to_string()).and_then(|client| {
            client.get(format!("{}/names", riff_core::dang::base())).query(&[("ids", ids.join(","))])
                .send().and_then(|r| r.error_for_status()).and_then(|r| r.json::<Value>()).map_err(|e| e.to_string())
        });
        let now = Instant::now();
        let mut book = book();
        for id in ids {
            match &reply {
                Ok(v) => { book.styles.insert(id.clone(), (v["styles"].get(&id).map(Style::from_json), now)); }
                // Try again in a minute rather than in ten.
                Err(_) => { book.styles.insert(id, (None, now - REFRESH + Duration::from_secs(60))); }
            }
        }
        drop(book);
        ctx.request_repaint();
    }
}

// ---- drawing ---------------------------------------------------------------------------------------------------------

fn lighten(c: Color32, by: f32) -> Color32 {
    let mix = |v: u8| (v as f32 + (255. - v as f32) * by) as u8;
    Color32::from_rgb(mix(c.r()), mix(c.g()), mix(c.b()))
}
fn lerp(a: Color32, b: Color32, t: f32) -> Color32 {
    let mix = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
    Color32::from_rgb(mix(a.r(), b.r()), mix(a.g(), b.g()), mix(a.b(), b.b()))
}
fn rotate_hue(c: Color32, by: f32) -> Color32 {
    let mut hsva = Hsva::from(c);
    hsva.h = (hsva.h + by).rem_euclid(1.);
    hsva.into()
}

/// A name laid out, with the extra copies painted underneath it (a glow, an outline, a shadow).
struct Laid {
    galley: Arc<egui::Galley>,
    under: Vec<(Vec2, Color32)>,
}
impl Laid {
    fn size(&self) -> Vec2 {
        self.galley.size()
    }
    fn draw(&self, ui: &egui::Ui, pos: Pos2) {
        for (offset, color) in &self.under {
            ui.painter().add(TextShape::new(pos + *offset, self.galley.clone(), *color).with_override_text_color(*color));
        }
        ui.painter().add(TextShape::new(pos, self.galley.clone(), Color32::WHITE));
    }
}

fn font_id(size: f32, bold: bool, font: &str) -> FontId {
    let family = match (font, bold) {
        ("default", true) => FontFamily::Name("bold".into()),
        ("default", false) => FontFamily::Proportional,
        (other, _) => FontFamily::Name(format!("name-{other}").into()),
    };
    // Some fonts draw small or wide for their size; this evens them out so every choice reads about the same.
    let scale = match font { "eightbit" => 1.35, "arcade" => 0.8, "caveat" => 1.2, _ => 1. };
    FontId::new(size * scale, family)
}

fn lay(ui: &egui::Ui, name: &str, size: f32, bold: bool, style: &Style, max_width: f32) -> Laid {
    let time = ui.input(|i| i.time) as f32;
    let text = ui.visuals().text_color();
    let chosen = Color32::from_hex(&style.color).ok();
    let n = name.chars().count().max(1);
    let unit = size / 14.;
    let mut under = Vec::new();
    let ring = |under: &mut Vec<(Vec2, Color32)>, radius: f32, color: Color32, dirs: usize| {
        for k in 0..dirs {
            let a = k as f32 / dirs as f32 * std::f32::consts::TAU;
            under.push((Vec2::new(a.cos(), a.sin()) * radius, color));
        }
    };
    let bold = bold || matches!(style.effect.as_str(), "neon" | "animated" | "pop" | "gummy");
    let color_of: Box<dyn Fn(usize) -> Color32> = match style.effect.as_str() {
        // Two colours across the name, the second a lighter, slightly shifted cousin of the first.
        "gradient" => {
            let a = chosen.unwrap_or(Color32::from_rgb(70, 200, 170));
            let b = lighten(rotate_hue(a, 0.10), 0.55);
            Box::new(move |i| lerp(a, b, i as f32 / (n.max(2) - 1) as f32))
        }
        // Near-white letters inside a tight, bright halo that fades outwards.
        "neon" => {
            let glow = chosen.unwrap_or(Color32::from_rgb(140, 90, 255));
            for (radius, alpha, dirs) in [(5.0, 14u8, 16), (3.6, 34, 16), (2.4, 80, 16), (1.5, 170, 12), (0.8, 255, 8)] {
                ring(&mut under, radius * unit, Color32::from_rgba_unmultiplied(glow.r(), glow.g(), glow.b(), alpha), dirs);
            }
            let core = lighten(glow, 0.9);
            Box::new(move |_| core)
        }
        // Toon: a bold fill with a light outline and a glow that pulses, brightening along the name.
        "animated" => {
            let a = chosen.unwrap_or(Color32::from_rgb(255, 70, 150));
            let rim = lighten(a, 0.62);
            let pulse = 0.5 + 0.5 * (time * 3.0).sin();
            ring(&mut under, 3.4 * unit, Color32::from_rgba_unmultiplied(a.r(), a.g(), a.b(), (30. + 50. * pulse) as u8), 16);
            ring(&mut under, 1.4 * unit, Color32::from_rgba_unmultiplied(rim.r(), rim.g(), rim.b(), 255), 12);
            ui.ctx().request_repaint_after(Duration::from_millis(33));
            Box::new(move |i| lerp(a, lighten(a, 0.28), 0.5 + 0.5 * (time * 2.6 - i as f32 * 0.7).sin()))
        }
        // White letters with a crisp offset shadow in the chosen colour.
        "pop" => {
            let shadow = chosen.unwrap_or(Color32::from_rgb(110, 230, 180));
            under.push((Vec2::splat(2.8 * unit), shadow));
            under.push((Vec2::splat(1.9 * unit), shadow));
            under.push((Vec2::splat(1.0 * unit), shadow));
            Box::new(move |_| text)
        }
        // Soft pastel gradient, puffy: a pale rim around it and a faint glow.
        "gummy" => {
            let (a, b, c) = match chosen {
                Some(c) => (lighten(c, 0.45), lighten(rotate_hue(c, 0.12), 0.5), lighten(rotate_hue(c, 0.25), 0.55)),
                None => (Color32::from_rgb(255, 168, 214), Color32::from_rgb(204, 170, 255), Color32::from_rgb(150, 210, 255)),
            };
            ring(&mut under, 2.6 * unit, Color32::from_rgba_unmultiplied(a.r(), a.g(), a.b(), 40), 16);
            ring(&mut under, 1.1 * unit, Color32::from_rgba_unmultiplied(255, 255, 255, 120), 12);
            Box::new(move |i| {
                let t = i as f32 / (n.max(2) - 1) as f32;
                if t < 0.5 { lerp(a, b, t * 2.) } else { lerp(b, c, (t - 0.5) * 2.) }
            })
        }
        // A rainbow of soft colours that slowly slides along the name.
        "prism" => {
            ui.ctx().request_repaint_after(Duration::from_millis(40));
            Box::new(move |i| Hsva::new((i as f32 / n as f32 * 0.85 + time * 0.12).rem_euclid(1.), 0.5, 1., 1.).into())
        }
        _ => {
            let c = chosen.unwrap_or(text);
            Box::new(move |_| c)
        }
    };
    let font = font_id(size, bold, &style.font);
    let mut job = LayoutJob::default();
    job.wrap = TextWrapping { max_width, max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
    for (i, ch) in name.chars().enumerate() {
        job.append(&ch.to_string(), 0., TextFormat { font_id: font.clone(), color: color_of(i), ..Default::default() });
    }
    Laid { galley: ui.painter().layout_job(job), under }
}

/// Draws a name in a style and takes its room in the layout. `max_width` keeps a long name on one line.
pub fn show(ui: &mut egui::Ui, name: &str, size: f32, bold: bool, style: &Style, max_width: f32) -> egui::Response {
    let laid = lay(ui, name, size, bold, style, max_width);
    let pad = 4.;
    let (rect, response) = ui.allocate_exact_size(laid.size() + Vec2::splat(pad * 2.), egui::Sense::hover());
    laid.draw(ui, rect.min + Vec2::splat(pad));
    response
}

/// Like `show`, but centred in a given box (the preview tiles in the editor).
fn show_in(ui: &egui::Ui, rect: egui::Rect, name: &str, size: f32, bold: bool, style: &Style) {
    let laid = lay(ui, name, size, bold, style, rect.width() - 6.);
    laid.draw(ui, rect.center() - laid.size() / 2.);
}

// ---- the editor on the profile page ----------------------------------------------------------------------------------

/// What the shop says about name styles: prices, what this person owns, their Orbs.
#[derive(Clone)]
struct Shop {
    prices: std::collections::HashMap<String, u64>,
    owned: std::collections::HashSet<String>,
    orbs: u64,
    admin: bool,
}
impl Shop {
    /// The price still to pay for an item (0 when it is free, already bought, or this is the admin).
    fn cost(&self, key: &str) -> u64 {
        if self.admin || self.owned.contains(key) { 0 } else { self.prices.get(key).copied().unwrap_or(0) }
    }
}
fn load_shop(client: &reqwest::blocking::Client, token: &str) -> Option<Shop> {
    let v: serde_json::Value = client.get(format!("{}/names/shop", riff_core::dang::base())).bearer_auth(token).timeout(Duration::from_secs(8)).send().ok()?.json().ok()?;
    let prices = v["items"].as_array()?.iter().filter_map(|i| Some((format!("{}:{}", i["kind"].as_str()?, i["id"].as_str()?), i["price"].as_u64()?))).collect();
    let owned = v["owned"].as_array()?.iter().filter_map(|o| o.as_str().map(str::to_owned)).collect();
    Some(Shop { prices, owned, orbs: v["orbs"].as_u64().unwrap_or(0), admin: v["admin"].as_bool().unwrap_or(false) })
}

#[derive(Default)]
pub struct Editor {
    style: Style,
    saved: Style,
    loaded: bool,
    saving: Option<mpsc::Receiver<Result<(), String>>>,
    status: String,
    shop: Option<Shop>,
    asked: bool,
    shop_rx: Option<mpsc::Receiver<Option<Shop>>>,
    buying: Option<mpsc::Receiver<Result<Option<Shop>, String>>>,
}

impl Editor {
    /// Read the shop and my saved style again, after something was bought or worn in the shop.
    pub fn reload(&mut self) {
        self.asked = false;
        self.loaded = false;
    }
}

/// A small gold price in the corner of a tile that is not yours yet.
fn price_tag(ui: &egui::Ui, rect: egui::Rect, cost: u64) {
    if cost > 0 {
        ui.painter().text(rect.right_bottom() - Vec2::new(5., 3.), egui::Align2::RIGHT_BOTTOM, cost.to_string(), FontId::proportional(11.), Color32::from_rgb(240, 190, 70));
    }
}

fn tile(ui: &mut egui::Ui, size: Vec2, selected: bool) -> (egui::Rect, egui::Response) {
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let visuals = ui.visuals();
    let fill = if response.hovered() { visuals.widgets.hovered.bg_fill } else { visuals.widgets.inactive.bg_fill };
    ui.painter().rect_filled(rect, 8., fill);
    let stroke = if selected { egui::Stroke::new(2., visuals.selection.stroke.color) } else { egui::Stroke::new(1., visuals.widgets.noninteractive.bg_stroke.color) };
    ui.painter().rect_stroke(rect, 8., stroke, egui::StrokeKind::Inside);
    (rect, response)
}

/// Font, effect and colour pickers with a live preview, and a Save that sends the choice to the Worker.
pub fn editor(ui: &mut egui::Ui, state: &mut Editor, id: &str, name: &str, token: Option<&str>, client: &reqwest::blocking::Client) {
    if !state.loaded && !id.is_empty() {
        if let Some(style) = of(ui.ctx(), id) {
            state.style = style.clone();
            state.saved = style;
        }
        // Keep asking until the first answer arrives, then stay on what the person is editing.
        state.loaded = book().styles.contains_key(id);
    }
    if let Some(rx) = &state.saving {
        match rx.try_recv() {
            Ok(Ok(())) => {
                state.saved = state.style.clone();
                book().styles.insert(id.to_owned(), ((!state.saved.plain()).then(|| state.saved.clone()), Instant::now()));
                state.status = tr("Saved.").to_owned();
                state.saving = None;
            }
            Ok(Err(error)) => { state.status = error; state.saving = None; }
            Err(mpsc::TryRecvError::Empty) => ui.ctx().request_repaint_after(Duration::from_millis(100)),
            Err(_) => state.saving = None,
        }
    }
    if !state.asked {
        if let Some(t) = token {
            state.asked = true;
            let (tx, rx) = mpsc::channel();
            state.shop_rx = Some(rx);
            let (client, t) = (client.clone(), t.to_owned());
            std::thread::spawn(move || { let _ = tx.send(load_shop(&client, &t)); });
        }
    }
    if let Some(rx) = &state.shop_rx {
        match rx.try_recv() {
            Ok(shop) => { if shop.is_some() { state.shop = shop; } state.shop_rx = None; }
            Err(mpsc::TryRecvError::Empty) => ui.ctx().request_repaint_after(Duration::from_millis(100)),
            Err(_) => state.shop_rx = None,
        }
    }
    if let Some(rx) = &state.buying {
        match rx.try_recv() {
            Ok(Ok(shop)) => { if shop.is_some() { state.shop = shop; } state.status = tr("Bought. Save to use it.").to_owned(); state.buying = None; }
            Ok(Err(error)) => { state.status = error; state.buying = None; }
            Err(mpsc::TryRecvError::Empty) => ui.ctx().request_repaint_after(Duration::from_millis(100)),
            Err(_) => state.buying = None,
        }
    }
    let shop = state.shop.clone();
    let cost = |key: String| shop.as_ref().map_or(0, |s| s.cost(&key));
    // What the current picks still need paying for.
    let mut need: Vec<(&str, String, u64)> = vec![];
    for (kind, id) in [("font", state.style.font.clone()), ("effect", state.style.effect.clone())] {
        let c = cost(format!("{kind}:{id}"));
        if c > 0 { need.push((kind, id, c)); }
    }
    if !state.style.color.is_empty() && !SWATCHES.contains(&state.style.color.as_str()) {
        let c = cost("color:custom".into());
        if c > 0 { need.push(("color", "custom".into(), c)); }
    }
    let total: u64 = need.iter().map(|n| n.2).sum();
    let preview = if name.is_empty() { tr("Your name") } else { name };
    ui.label(RichText::new(tr("Name style")).size(18.).strong());
    ui.add_space(8.);
    let style = state.style.clone();
    egui::Frame::new().fill(ui.visuals().extreme_bg_color).corner_radius(10.).inner_margin(14.).show(ui, |ui| {
        ui.set_width(ui.available_width());
        show(ui, preview, 30., true, &style, ui.available_width() - 8.);
    });
    ui.add_space(12.);
    ui.label(RichText::new(tr("Font")).strong());
    ui.horizontal_wrapped(|ui| {
        for (key, _) in FONTS {
            let (rect, response) = tile(ui, Vec2::new(64., 46.), state.style.font == key);
            let sample = Style { font: key.into(), ..Style::default() };
            show_in(ui, rect, "Gg", 22., false, &sample);
            price_tag(ui, rect, cost(format!("font:{key}")));
            if response.on_hover_text(tr(FONTS.iter().find(|f| f.0 == key).map_or("", |f| f.1))).clicked() {
                state.style.font = key.into();
            }
        }
    });
    ui.add_space(10.);
    ui.label(RichText::new(tr("Effect")).strong());
    ui.horizontal_wrapped(|ui| {
        for (key, label) in EFFECTS {
            let (rect, response) = tile(ui, Vec2::new(112., 46.), state.style.effect == key);
            let sample = Style { effect: key.into(), color: state.style.color.clone(), font: state.style.font.clone(), frame: String::new() };
            show_in(ui, rect, tr(label), 17., true, &sample);
            price_tag(ui, rect, cost(format!("effect:{key}")));
            if response.clicked() {
                state.style.effect = key.into();
            }
        }
    });
    ui.add_space(10.);
    ui.label(RichText::new(tr("Colour")).strong());
    ui.horizontal_wrapped(|ui| {
        let (rect, response) = tile(ui, Vec2::splat(36.), state.style.color.is_empty());
        ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "∅", FontId::proportional(16.), crate::skins::muted());
        if response.on_hover_text(tr("Default colour")).clicked() {
            state.style.color.clear();
        }
        for hex in SWATCHES {
            let (rect, response) = tile(ui, Vec2::splat(36.), state.style.color == hex);
            ui.painter().rect_filled(rect.shrink(6.), 5., Color32::from_hex(hex).unwrap_or(Color32::GRAY));
            if response.clicked() {
                state.style.color = hex.into();
            }
        }
        let mut custom = Color32::from_hex(&state.style.color).unwrap_or(Color32::from_rgb(124, 77, 255));
        let picker = egui::color_picker::color_edit_button_srgba(ui, &mut custom, egui::color_picker::Alpha::Opaque);
        if picker.changed() {
            state.style.color = format!("#{:02x}{:02x}{:02x}", custom.r(), custom.g(), custom.b());
        }
        let c = cost("color:custom".into());
        if c > 0 { ui.label(RichText::new(format!("{} {c}", tr("Any colour:"))).small().color(Color32::from_rgb(240, 190, 70))); }
    });
    ui.add_space(10.);
    ui.add_space(12.);
    ui.horizontal(|ui| {
        let changed = state.style != state.saved;
        let can_save = token.is_some() && state.saving.is_none() && changed && total == 0;
        if total > 0 {
            let orbs = shop.as_ref().map_or(0, |s| s.orbs);
            let enough = orbs >= total && state.buying.is_none();
            if ui.add_enabled(enough, egui::Button::new(format!("{} {total} Orbs", tr("Buy for")))).clicked() {
                state.status.clear();
                let (tx, rx) = mpsc::channel();
                state.buying = Some(rx);
                let (client, t, items) = (client.clone(), token.unwrap_or_default().to_owned(), need.iter().map(|n| (n.0.to_owned(), n.1.clone())).collect::<Vec<_>>());
                std::thread::spawn(move || {
                    let mut result = Ok(());
                    for (kind, id) in items {
                        let r = client.post(format!("{}/names/buy", riff_core::dang::base())).bearer_auth(&t).json(&json!({"kind": kind, "id": id})).send();
                        result = match r {
                            Err(_) => Err(tr("Could not reach Roynit.").to_owned()),
                            Ok(r) if r.status().as_u16() == 402 => Err(tr("Not enough Orbs.").to_owned()),
                            Ok(r) if !r.status().is_success() => Err(tr("Could not buy it.").to_owned()),
                            Ok(_) => Ok(()),
                        };
                        if result.is_err() { break; }
                    }
                    let _ = tx.send(result.map(|_| load_shop(&client, &t)));
                });
            }
            ui.label(RichText::new(format!("{} {orbs}", tr("You have"))).small().color(crate::skins::muted()));
        }
        if ui.add_enabled(can_save, egui::Button::new(tr("Save name style"))).clicked() {
            state.status.clear();
            let (tx, rx) = mpsc::channel();
            state.saving = Some(rx);
            let (client, token, body) = (client.clone(), token.unwrap_or_default().to_owned(), json!({"font": state.style.font, "effect": state.style.effect, "color": state.style.color, "frame": state.style.frame}));
            std::thread::spawn(move || {
                let result = client.put(format!("{}/names/me", riff_core::dang::base())).bearer_auth(token).json(&body).send()
                    .map_err(|_| tr("Could not reach Roynit.").to_owned())
                    .and_then(|r| if r.status().is_success() { Ok(()) } else { Err(tr("Could not save the name style.").to_owned()) });
                let _ = tx.send(result);
            });
        }
        let plain = Style { frame: state.style.frame.clone(), ..Style::default() };
        if ui.add_enabled(state.style != plain, egui::Button::new(tr("Reset"))).clicked() {
            state.style = plain;
        }
        if !state.status.is_empty() {
            ui.label(RichText::new(&state.status).color(crate::skins::muted()));
        }
    });
}

/// Whether this person's style has arrived, so wearing something does not overwrite it with the default.
pub fn loaded(id: &str) -> bool {
    book().styles.contains_key(id)
}

/// The art borders in the shop: what they cost, which are mine, and buying or wearing one. Owning is kept by the Dang Worker, the Orbs are the same.
#[derive(Default)]
pub struct ArtShop {
    shop: Option<Shop>,
    asked: bool,
    load: Option<mpsc::Receiver<Option<Shop>>>,
    act: Option<mpsc::Receiver<Result<Option<Shop>, String>>>,
    pub status: String,
}

impl ArtShop {
    /// Fetches the price list once and settles a buy or wear that has finished; true when one just succeeded.
    pub fn poll(&mut self, ctx: &egui::Context, token: Option<&str>, client: &reqwest::blocking::Client) -> bool {
        if !self.asked {
            if let Some(t) = token {
                self.asked = true;
                let (tx, rx) = mpsc::channel();
                self.load = Some(rx);
                let (client, t) = (client.clone(), t.to_owned());
                std::thread::spawn(move || { let _ = tx.send(load_shop(&client, &t)); });
            }
        }
        if let Some(rx) = &self.load {
            match rx.try_recv() {
                Ok(shop) => { if shop.is_some() { self.shop = shop; } self.load = None; }
                Err(mpsc::TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(100)),
                Err(_) => self.load = None,
            }
        }
        let mut done = false;
        if let Some(rx) = &self.act {
            match rx.try_recv() {
                Ok(Ok(shop)) => { if shop.is_some() { self.shop = shop; } self.status.clear(); self.act = None; done = true; }
                Ok(Err(error)) => { self.status = error; self.act = None; }
                Err(mpsc::TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(100)),
                Err(_) => self.act = None,
            }
        }
        done
    }

    pub fn ready(&self) -> bool { self.shop.is_some() }
    pub fn busy(&self) -> bool { self.act.is_some() }
    pub fn orbs(&self) -> u64 { self.shop.as_ref().map_or(0, |s| s.orbs) }
    /// Asks for the price list again the next time it is polled.
    pub fn refresh(&mut self) { self.asked = false; }
    pub fn price(&self, kind: &str, key: &str) -> u64 { self.shop.as_ref().and_then(|s| s.prices.get(&format!("{kind}:{key}")).copied()).unwrap_or(0) }
    /// Mine to wear: bought, free, or I am the admin.
    pub fn owns(&self, kind: &str, key: &str) -> bool {
        let k = format!("{kind}:{key}");
        self.shop.as_ref().is_some_and(|s| s.admin || s.owned.contains(&k) || s.prices.get(&k) == Some(&0))
    }

    pub fn buy(&mut self, kind: &str, key: &str, token: Option<&str>, client: &reqwest::blocking::Client) {
        let Some(t) = token else { return };
        let (tx, rx) = mpsc::channel();
        self.act = Some(rx);
        let (client, t, key, kind) = (client.clone(), t.to_owned(), key.to_owned(), kind.to_owned());
        std::thread::spawn(move || {
            let result = match client.post(format!("{}/names/buy", riff_core::dang::base())).bearer_auth(&t).json(&json!({"kind": kind, "id": key})).send() {
                Err(_) => Err(tr("Could not reach Roynit.").to_owned()),
                Ok(r) if r.status().as_u16() == 402 => Err(tr("Not enough Orbs.").to_owned()),
                Ok(r) if !r.status().is_success() => Err(tr("Could not buy it.").to_owned()),
                Ok(_) => Ok(load_shop(&client, &t)),
            };
            let _ = tx.send(result);
        });
    }

    /// Wears `key` as my font, effect or border (`kind`; "" for none) and leaves the rest of my saved name style as it is.
    pub fn wear(&mut self, kind: &str, key: &str, id: &str, token: Option<&str>, client: &reqwest::blocking::Client) {
        let Some(t) = token else { return };
        let mut style = book().styles.get(id).and_then(|(s, _)| s.clone()).unwrap_or_default();
        match kind {
            "font" => style.font = if key.is_empty() { "default".into() } else { key.to_owned() },
            "effect" => style.effect = if key.is_empty() { "solid".into() } else { key.to_owned() },
            _ => style.frame = key.to_owned(),
        }
        let (tx, rx) = mpsc::channel();
        self.act = Some(rx);
        let (client, t, id) = (client.clone(), t.to_owned(), id.to_owned());
        std::thread::spawn(move || {
            let body = json!({"font": style.font, "effect": style.effect, "color": style.color, "frame": style.frame});
            let result = match client.put(format!("{}/names/me", riff_core::dang::base())).bearer_auth(&t).json(&body).send() {
                Err(_) => Err(tr("Could not reach Roynit.").to_owned()),
                Ok(r) if !r.status().is_success() => Err(tr("Could not save the name style.").to_owned()),
                Ok(_) => {
                    book().styles.insert(id, ((!style.plain()).then(|| style.clone()), Instant::now()));
                    Ok(None)
                }
            };
            let _ = tx.send(result);
        });
    }
}
