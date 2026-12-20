//! The Orbs shop and the daily quests, and the drawing of what people wear: avatar decorations, nameplates,
//! profile frames and profile effects. The pictures are embedded (assets/shop, drawn by scripts/shop_assets.py).
use riff_core::i18n::{tr, tr_dyn, trf};
use super::{App, Weight, shop_assets};
use eframe::egui::{self, Color32, RichText};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::HashMap, sync::OnceLock, time::Duration};

#[derive(Deserialize)]
pub struct Variant {
    pub id: String,
    pub label: String,
    pub color: String,
}

#[derive(Deserialize)]
pub struct Item {
    pub id: String,
    pub kind: String,
    pub name: String,
    #[serde(default)]
    pub tier: String,
    pub price: u64,
    #[serde(default)]
    pub anim: String,
    #[serde(default)]
    pub folder: String,
    #[serde(default)]
    pub stem: String,
    pub variants: Vec<Variant>,
    #[serde(default)]
    pub sprites: Vec<String>,
    #[serde(default)]
    pub emitter: Value,
    #[serde(default)]
    pub particles: Value,
    #[serde(default)]
    pub fraction: Option<f32>,
    #[serde(default)]
    pub layers: Value,
}

#[derive(Deserialize)]
struct Catalog {
    avatar_fraction: f32,
    items: Vec<Item>,
}

fn catalog() -> &'static Catalog {
    static CATALOG: OnceLock<Catalog> = OnceLock::new();
    CATALOG.get_or_init(|| {
        let mut c: Catalog = serde_json::from_slice(shop_assets::bytes("catalog.json").unwrap_or(b"{}")).unwrap_or(Catalog { avatar_fraction: 0.625, items: Vec::new() });
        c.items.retain(|item| item.kind != "lyric_bg" || item.id == "lbg_none" || item.id == "lbg_picture" || item.id.starts_with("lbg_vid_"));
        // The lyric looks for sale: drawn by code (lyric_fx), so they have no pictures here.
        for (kind, list) in [("lyric_fx", super::lyric_fx::EFFECTS), ("lyric_bg", super::lyric_fx::BACKGROUNDS)] {
            c.items.extend(list.iter().filter(|l| l.price > 0).map(|look| look_item(kind, look)));
        }
        c
    })
}

/// A lyric look as a shop card.
fn look_item(kind: &str, look: &super::lyric_fx::Look) -> Item {
    Item {
        id: look.id.into(),
        kind: kind.into(),
        name: look.name.into(),
        tier: look.tier.into(),
        price: look.price,
        anim: String::new(),
        folder: String::new(),
        stem: String::new(),
        variants: look.variants.iter().map(|v| Variant { id: v.0.into(), label: v.1.into(), color: format!("#{:06X}", v.2) }).collect(),
        sprites: Vec::new(),
        emitter: Value::Null,
        particles: Value::Null,
        fraction: None,
        layers: Value::Null,
    }
}

const GREEN: Color32 = Color32::from_rgb(0x3B, 0xA5, 0x5C);

fn hex(text: &str) -> Color32 {
    let n = u32::from_str_radix(text.trim_start_matches('#'), 16).unwrap_or(0xffffff);
    Color32::from_rgb((n >> 16) as u8, (n >> 8) as u8, n as u8)
}

/// What someone wears of one kind, from their `equipped` map ("item:variant" strings).
pub fn worn<'a>(equipped: &HashMap<String, String>, kind: &str) -> Option<(&'a Item, &'a Variant)> {
    let text = equipped.get(kind)?;
    let (id, variant) = text.split_once(':')?;
    let item = catalog().items.iter().find(|i| i.id == id)?;
    Some((item, item.variants.iter().find(|v| v.id == variant)?))
}

pub fn equipped_of(value: &Value) -> HashMap<String, String> {
    value.as_object().map(|o| o.iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_owned()))).collect()).unwrap_or_default()
}

fn art(ctx: &egui::Context, path: &str) -> Option<String> {
    let bytes = shop_assets::bytes(path)?;
    let uri = format!("bytes://shop/{path}");
    ctx.include_bytes(uri.clone(), bytes);
    Some(uri)
}

fn variant_path(item: &Item, variant: &Variant) -> String {
    format!("{}/{}_{}.webp", item.folder, item.stem, variant.id)
}

fn seconds(ui: &egui::Ui) -> f32 {
    ui.input(|i| i.time) as f32
}

/// A decoration around an avatar: it spins, pulses or floats while it is on screen.
pub fn paint_decoration(ui: &egui::Ui, avatar: egui::Rect, equipped: &HashMap<String, String>) {
    let Some((item, variant)) = worn(equipped, "decoration") else { return };
    let Some(uri) = art(ui.ctx(), &variant_path(item, variant)) else { return };
    let big = avatar.width() / item.fraction.unwrap_or(catalog().avatar_fraction);
    let mut rect = egui::Rect::from_center_size(avatar.center(), egui::Vec2::splat(big));
    let t = seconds(ui);
    let (mut angle, mut alpha) = (0.0, 1.0);
    match item.anim.as_str() {
        "spin" => angle = t * std::f32::consts::TAU / 26.,
        "pulse" => alpha = 0.62 + 0.38 * (0.5 + 0.5 * (t * std::f32::consts::TAU / 3.4).sin()),
        "float" => rect = rect.translate(egui::vec2(0., -avatar.width() * 0.05 * (0.5 + 0.5 * (t * std::f32::consts::TAU / 3.8).sin()))),
        _ => {}
    }
    if item.anim != "none" {
        ui.ctx().request_repaint_after(Duration::from_millis(40));
    }
    if let Some(layers) = item.layers.as_array() {
        // parts that move on their own: ears twitching, paws bobbing, wings beating
        ui.ctx().request_repaint_after(Duration::from_millis(16));
        for l in layers {
            let n = |key: &str, i: usize| l[key].get(i).and_then(Value::as_f64).unwrap_or(0.) as f32;
            let (x0, x1, y0, y1) = (n("x", 0), n("x", 1), n("y", 0), n("y", 1));
            let period = l["period"].as_f64().unwrap_or(3.) as f32;
            let phase = l["phase"].as_f64().unwrap_or(0.) as f32;
            let turn = l["sign"].as_f64().unwrap_or(1.) as f32 * (l["rotate"].as_f64().unwrap_or(0.) as f32).to_radians() * (std::f32::consts::TAU * (t / period + phase)).sin();
            let lift = l["bob"].as_f64().unwrap_or(0.) as f32 * rect.width() * (std::f32::consts::TAU * t / l["bob_period"].as_f64().unwrap_or(2.6) as f32).sin();
            let sub = egui::Rect::from_min_max(egui::pos2(rect.left() + x0 * rect.width(), rect.top() + y0 * rect.height()), egui::pos2(rect.left() + x1 * rect.width(), rect.top() + y1 * rect.height()));
            let uv = egui::Rect::from_min_max(egui::pos2(x0, y0), egui::pos2(x1, y1));
            let pivot = egui::vec2((n("pivot", 0) - x0) / (x1 - x0), (n("pivot", 1) - y0) / (y1 - y0));
            egui::Image::new(uri.clone()).uv(uv).maintain_aspect_ratio(false).fit_to_exact_size(sub.size()).rotate(turn, pivot).paint_at(ui, sub.translate(egui::vec2(0., lift)));
        }
    } else {
        egui::Image::new(uri).fit_to_exact_size(rect.size()).rotate(angle, egui::Vec2::splat(0.5)).tint(crate::skins::text().gamma_multiply(alpha)).paint_at(ui, rect);
    }
    if item.particles.is_object() {
        paint_ring_sparkles(ui, rect, item, variant);
        ui.ctx().request_repaint_after(Duration::from_millis(33));
    }
}

/// Sparkles, embers or bubbles drifting in the band around an avatar, over its decoration.
fn paint_ring_sparkles(ui: &egui::Ui, rect: egui::Rect, item: &Item, variant: &Variant) {
    let e = &item.particles;
    let sprites: Vec<String> = e["sprites"].as_array().map(|a| a.iter().filter_map(|s| art(ui.ctx(), &format!("sprites/{}.webp", s.as_str()?))).collect()).unwrap_or_default();
    if sprites.is_empty() {
        return;
    }
    let span = |key: &str, t: f64| {
        let a = e[key].as_array();
        let lo = a.and_then(|a| a.first()).and_then(Value::as_f64).unwrap_or(0.);
        let hi = a.and_then(|a| a.get(1)).and_then(Value::as_f64).unwrap_or(lo);
        lo + (hi - lo) * t
    };
    let tint = if e["tint"].as_bool().unwrap_or(false) { hex(&variant.color) } else { crate::skins::text() };
    let time = ui.input(|i| i.time);
    let width = rect.width() as f64;
    let rise = e["rise"].as_f64().unwrap_or(0.);
    let speed = e["speed"].as_f64().unwrap_or(0.2);
    let mut state = item.id.bytes().fold(0x9E37_79B9_7F4A_7C15_u64, |h, b| (h ^ b as u64).wrapping_mul(0x1000_0000_01B3));
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> 11) as f64 / (1u64 << 53) as f64
    };
    for i in 0..e["count"].as_u64().unwrap_or(12) as usize {
        let (angle, rho, size_t, phase, tw_t) = (next() * std::f64::consts::TAU, 0.6 + 0.36 * next(), next(), next(), next());
        let size = span("size", size_t) * width;
        let mut alpha = 1.0;
        let mut lift = 0.0;
        if rise != 0. {
            let p = (phase + time * speed) % 1.0;
            lift = -p * rise * width;
            alpha = (std::f64::consts::PI * p).sin();
        }
        if e["twinkle"].is_array() {
            alpha = 0.12 + 0.88 * (0.5 + 0.5 * (time * span("twinkle", tw_t) + phase * std::f64::consts::TAU).sin());
        }
        let centre = rect.center() + egui::vec2((angle.cos() * rho * width / 2.) as f32, (angle.sin() * rho * width / 2. + lift) as f32);
        let dest = egui::Rect::from_center_size(centre, egui::Vec2::splat(size as f32));
        egui::Image::new(sprites[i % sprites.len()].clone()).fit_to_exact_size(dest.size()).tint(tint.gamma_multiply(alpha as f32)).paint_at(ui, dest);
    }
}

/// A nameplate behind a row, with the little scene that goes with it. Returns whether one was drawn.
pub fn paint_plate(ui: &egui::Ui, rect: egui::Rect, equipped: &HashMap<String, String>) -> bool {
    let Some((item, variant)) = worn(equipped, "nameplate") else { return false };
    let Some(uri) = art(ui.ctx(), &variant_path(item, variant)) else { return false };
    super::shop_motion::plate(ui, rect, &uri, &item.stem, hex(&variant.color), if rect.height() < 64. { 8. } else { 12. });
    true
}

/// A profile frame: a border of light round a card whose corners have this radius.
pub fn paint_frame(ui: &egui::Ui, rect: egui::Rect, equipped: &HashMap<String, String>, radius: f32) {
    let Some((item, variant)) = worn(equipped, "frame") else { return };
    paint_frame_item(ui, rect, item, variant, radius);
}

fn paint_frame_item(ui: &egui::Ui, rect: egui::Rect, item: &Item, variant: &Variant, radius: f32) {
    super::shop_motion::frame(ui, rect, &item.stem, hex(&variant.color), radius);
}

/// A profile effect: sprites drifting over the card, moved by the catalog's numbers.
pub fn paint_effect(ui: &egui::Ui, rect: egui::Rect, equipped: &HashMap<String, String>) {
    let Some((item, variant)) = worn(equipped, "effect") else { return };
    paint_effect_item(ui, rect, item, variant);
}

fn paint_effect_item(ui: &egui::Ui, rect: egui::Rect, item: &Item, variant: &Variant) {
    let e = &item.emitter;
    let count = e["count"].as_u64().unwrap_or(12) as usize;
    let range = |key: &str, t: f64| {
        let a = e[key].as_array();
        let lo = a.and_then(|a| a.first()).and_then(Value::as_f64).unwrap_or(0.);
        let hi = a.and_then(|a| a.get(1)).and_then(Value::as_f64).unwrap_or(lo);
        lo + (hi - lo) * t
    };
    let sprites: Vec<String> = item.sprites.iter().filter_map(|s| art(ui.ctx(), &format!("sprites/{s}.webp"))).collect();
    if sprites.is_empty() {
        return;
    }
    let tint = if e["tint"].as_bool().unwrap_or(false) { hex(&variant.color) } else { crate::skins::text() };
    let fade = e["fade"].as_f64().unwrap_or(0.15);
    let time = ui.input(|i| i.time);
    let width = rect.width() as f64;
    let height = rect.height() as f64;
    let mut state = item.id.bytes().fold(0x9E37_79B9_7F4A_7C15_u64, |h, b| (h ^ b as u64).wrapping_mul(0x1000_0000_01B3));
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> 11) as f64 / (1u64 << 53) as f64
    };
    let painter = ui.painter().with_clip_rect(rect);
    for i in 0..count {
        let (s0, s1, s2, s3, x0, phase) = (next(), next(), next(), next(), next(), next());
        let size = range("size", s0) * width;
        let vy = range("vy", s1);
        let sway = range("sway", s2) * width;
        let spin = range("spin", s3);
        let mut alpha = 1.0;
        let y;
        if vy == 0.0 {
            y = (0.05 + 0.9 * s1) * height;
            let tw = range("twinkle", s2).max(0.5);
            alpha = 0.15 + 0.85 * (0.5 + 0.5 * (time * tw + phase * std::f64::consts::TAU).sin());
        } else {
            let lap = 1.0 + 2. * 0.08;
            let progress = (phase + time * vy.abs() / lap) % 1.0;
            y = (if vy > 0. { progress * lap - 0.08 } else { (1. - progress) * lap - 0.08 }) * height;
            alpha = (progress / fade).clamp(0., 1.) * ((1. - progress) / fade).clamp(0., 1.);
        }
        let x = x0 * width + (time * (0.6 + s2) + phase * std::f64::consts::TAU).sin() * sway;
        let centre = rect.min + egui::vec2(x as f32, y as f32);
        let dest = egui::Rect::from_center_size(centre, egui::Vec2::splat(size as f32));
        let angle = (spin * time + phase * std::f64::consts::TAU) as f32;
        egui::Image::new(sprites[i % sprites.len()].clone())
            .fit_to_exact_size(dest.size())
            .rotate(angle, egui::Vec2::splat(0.5))
            .tint(tint.gamma_multiply(alpha as f32))
            .paint_at(ui, dest);
    }
    let _ = painter;
    ui.ctx().request_repaint_after(Duration::from_millis(33));
}

fn tier_color(tier: &str) -> Color32 {
    match tier {
        "rare" => Color32::from_rgb(0x6E, 0xB6, 0xFF),
        "epic" => Color32::from_rgb(0xC0, 0x8B, 0xFF),
        "winter" => Color32::from_rgb(0xB0, 0xE4, 0xF5),
        _ => crate::skins::muted(),
    }
}

impl App {
    pub(super) fn open_shop(&mut self) {
        self.shop_open = true;
        self.social.refresh_shop();
        self.roy_account.art().0.refresh();
    }

    /// The Orbs shop: daily quests, then decorations, nameplates, frames and effects.
    pub(super) fn shop_dialog(&mut self, ctx: &egui::Context) {
        if !self.shop_open {
            return;
        }
        if let Some(equipped) = self.social.equipped_changed.take() {
            self.roy_account.set_equipped(equipped);
        }
        ctx.request_repaint_after(Duration::from_millis(250));
        let top = 60.;
        let screen = ctx.content_rect();
        let width = (screen.width() - 150.).clamp(560., 1040.);
        let height = (screen.height() - top - 70.).clamp(320., 780.);
        let orbs = self.social.shop.as_ref().and_then(|s| s["orbs"].as_u64()).unwrap_or_else(|| self.roy_account.orbs());
        let mut close = Self::dialog(ctx, top, "shop", true, |ui| {
            ui.set_width(width);
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.;
                    ui.label(RichText::new(tr("Shop")).size(28.).bold());
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| orbs_chip(ui, orbs));
            });
            ui.add_space(12.);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(6., 6.);
                for (key, label) in [("quests", tr("Quests")), ("decoration", tr("Avatar")), ("nameplate", tr("Nameplates")), ("frame", tr("Frames")), ("namestyle", tr("Name style")), ("effect", tr("Effects")), ("lyric_fx", tr("Lyric effects")), ("lyric_bg", tr("Lyric backgrounds"))] {
                    if shop_tab(ui, label, self.shop_tab == key).clicked() {
                        self.shop_tab = key.to_owned();
                    }
                }
            });
            if let Some((text, true)) = self.social.shop_notice.clone() {
                ui.add_space(6.);
                ui.label(RichText::new(text).color(Color32::from_rgb(255, 170, 178)));
            }
            ui.add_space(14.);
            egui::ScrollArea::vertical().min_scrolled_height((height - 190.).max(200.)).max_height((height - 190.).max(200.)).auto_shrink([false, false]).show(ui, |ui| {
                // Keeps the content clear of the scroll bar.
                ui.set_max_width((width - 16.).max(100.));
                if self.shop_tab == "quests" {
                    self.quests_view(ui);
                } else {
                    self.items_view(ui, width);
                }
            });
        });
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            close = true;
        }
        if close {
            self.shop_open = false;
        }
    }

    fn quests_view(&mut self, ui: &mut egui::Ui) {
        let Some(quests) = self.social.quests.clone() else {
            ui.label(RichText::new(tr("Loading your quests…")).color(crate::skins::muted()));
            return;
        };
        let list = quests["quests"].as_array().cloned().unwrap_or_default();
        let (weekly, daily): (Vec<Value>, Vec<Value>) = list.into_iter().partition(|q| q["tier"] == "weekly");
        let (day, week) = (quests["resets_in"].as_i64().unwrap_or(0), quests["week_resets_in"].as_i64().unwrap_or(0));
        self.quest_section(ui, tr("Daily quests"), &trf("New quests in {}h {}m", &[&(day / 3600), &(day / 60 % 60)]), &daily);
        if !weekly.is_empty() {
            ui.add_space(18.);
            self.quest_section(ui, tr("Weekly quests"), &trf("New quests in {}d {}h", &[&(week / 86400), &(week / 3600 % 24)]), &weekly);
        }
    }

    fn quest_section(&mut self, ui: &mut egui::Ui, title: &str, resets: &str, quests: &[Value]) {
        let claimed = quests.iter().filter(|q| q["claimed"].as_bool().unwrap_or(false)).count();
        ui.horizontal(|ui| {
            ui.label(RichText::new(title).size(19.).bold());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(resets).small().color(crate::skins::muted()));
            });
        });
        ui.label(RichText::new(trf("{} of {} claimed. Listen with Roy Music to make progress.", &[&claimed, &quests.len()])).small().color(crate::skins::muted()));
        ui.add_space(8.);
        for quest in quests {
            self.quest_card(ui, quest);
            ui.add_space(8.);
        }
    }

    fn quest_card(&mut self, ui: &mut egui::Ui, quest: &Value) {
        let tier = quest["tier"].as_str().unwrap_or("easy");
        let accent = match tier {
            "easy" => GREEN,
            "medium" => Color32::from_rgb(0xFF, 0xB8, 0x4D),
            "weekly" => Color32::from_rgb(0xA7, 0x8B, 0xFA),
            _ => Color32::from_rgb(0xFF, 0x6B, 0x6B),
        };
        let progress = quest["progress"].as_u64().unwrap_or(0);
        let target = quest["target"].as_u64().unwrap_or(1).max(1);
        let reward = quest["orbs"].as_u64().unwrap_or(0);
        let (done, claimed) = (quest["done"].as_bool().unwrap_or(false), quest["claimed"].as_bool().unwrap_or(false));
        let fraction = (progress as f32 / target as f32).min(1.);
        let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 80.), egui::Sense::hover());
        let p = ui.painter();
        p.rect_filled(rect, 14, crate::skins::overlay(if claimed { 6 } else { 11 }));
        if done && !claimed {
            p.rect_stroke(rect, 14, egui::Stroke::new(1.0_f32, accent.gamma_multiply(0.7)), egui::StrokeKind::Inside);
        }
        let colour = if claimed { crate::skins::muted() } else { accent };
        let centre = egui::pos2(rect.left() + 40., rect.center().y);
        ring(p, centre, 22., 5., fraction, colour);
        if done {
            p.add(egui::Shape::line(vec![centre + egui::vec2(-6., 0.), centre + egui::vec2(-1.5, 5.), centre + egui::vec2(6.5, -5.)], egui::Stroke::new(2.8_f32, colour)));
        } else {
            p.text(centre, egui::Align2::CENTER_CENTER, format!("{}%", (fraction * 100.) as u32), egui::FontId::proportional(11.), crate::skins::muted());
        }
        let (left, side) = (rect.left() + 80., 136.);
        let words = p.with_clip_rect(egui::Rect::from_min_max(egui::pos2(left, rect.top()), egui::pos2(rect.right() - side - 6., rect.bottom())));
        words.text(egui::pos2(left, rect.top() + 14.), egui::Align2::LEFT_TOP, tr_dyn(quest["title"].as_str().unwrap_or("")), egui::FontId::proportional(16.), if claimed { crate::skins::muted() } else { crate::skins::text() });
        let tag = words.text(egui::pos2(left, rect.top() + 38.), egui::Align2::LEFT_TOP, tr_dyn(tier).to_uppercase(), egui::FontId::proportional(11.), colour);
        words.text(egui::pos2(tag.right() + 8., rect.top() + 37.), egui::Align2::LEFT_TOP, format!("{progress} / {target}"), egui::FontId::proportional(12.), crate::skins::muted());
        let bar = egui::Rect::from_min_size(egui::pos2(left, rect.bottom() - 17.), egui::vec2(rect.right() - side - 6. - left, 5.));
        p.rect_filled(bar, 3, crate::skins::overlay(20));
        if fraction > 0. {
            p.rect_filled(egui::Rect::from_min_size(bar.min, egui::vec2(bar.width() * fraction, 5.)), 3, colour);
        }
        let amount = egui::WidgetText::from(RichText::new(format!("+{reward}")).size(15.).bold()).into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Body);
        let at = egui::pos2(rect.right() - 16. - amount.size().x, rect.top() + 12.);
        orb(p, egui::pos2(at.x - 12., at.y + amount.size().y / 2.), 7.);
        p.galley(at, amount, crate::skins::text());
        let button = egui::Rect::from_min_size(egui::pos2(rect.right() - 16. - 112., rect.bottom() - 16. - 28.), egui::vec2(112., 28.));
        let id = ui.id().with(("quest", quest["id"].as_str().unwrap_or("")));
        let (label, kind) = if claimed { (tr("Claimed"), Pill::Off) } else if done { (tr("Claim"), Pill::Primary) } else { (tr("Keep listening"), Pill::Off) };
        if pill_at(ui, button, id, label, false, kind).clicked() {
            self.social.shop_act("/quests/claim", json!({"id": quest["id"]}));
        }
    }

    fn items_view(&mut self, ui: &mut egui::Ui, width: f32) {
        let Some(shop) = self.social.shop.clone() else {
            ui.label(RichText::new(tr("Loading the shop…")).color(crate::skins::muted()));
            return;
        };
        let orbs = shop["orbs"].as_u64().unwrap_or(0);
        let owned: Vec<String> = shop["owned"].as_array().map(|a| a.iter().map(|o| format!("{}:{}", o["item"].as_str().unwrap_or(""), o["variant"].as_str().unwrap_or(""))).collect()).unwrap_or_default();
        let equipped = equipped_of(&shop["equipped"]);
        let prices: HashMap<&str, u64> = shop["items"].as_array().map(|a| a.iter().filter_map(|i| Some((i["id"].as_str()?, i["price"].as_u64()?))).collect()).unwrap_or_default();
        let (cols, gap) = (if width >= 900. { 4 } else if width >= 640. { 3 } else { 2 }, 14.);
        let card_width = ((width - 18. - gap * (cols - 1) as f32) / cols as f32).floor();
        let kind = self.shop_tab.clone();
        if kind == "namestyle" {
            self.name_styles_view(ui, card_width, cols, gap);
            return;
        }
        // Moving backgrounds and effects built on known motions come from the server, so new ones need no app update.
        let served = match kind.as_str() {
            "lyric_bg" => super::video_bg::looks(),
            "lyric_fx" => super::video_bg::effects(),
            _ => Vec::new(),
        };
        if kind == "frame" {
            self.art_frames_view(ui, card_width, cols, gap);
            ui.label(RichText::new(tr("Glow borders")).color(crate::skins::muted()));
            ui.add_space(8.);
        }
        let scenes: Vec<Item> = served.into_iter().map(|l| look_item(&kind, l)).collect();
        let items: Vec<&Item> = catalog().items.iter().filter(|i| i.kind == kind).chain(&scenes).collect();
        for row in items.chunks(cols) {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for item in row {
                    // Owning is per colour: open each card on the colour you wear, else one you own, else the first.
                    let has = |i: usize| owned.contains(&format!("{}:{}", item.id, item.variants[i].id));
                    let choice = self.shop_choice.get(&item.id).copied()
                        .or_else(|| (0..item.variants.len()).find(|&i| equipped.get(&item.kind) == Some(&format!("{}:{}", item.id, item.variants[i].id))))
                        .or_else(|| (0..item.variants.len()).find(|&i| has(i)))
                        .unwrap_or(0)
                        .min(item.variants.len() - 1);
                    let variant = &item.variants[choice];
                    let key = format!("{}:{}", item.id, variant.id);
                    let price = prices.get(item.id.as_str()).copied().unwrap_or(item.price);
                    // Lyric looks are not worn: they are used, for every song (or one song from the lyrics).
                    let lyric = item.kind.starts_with("lyric_");
                    let background = item.kind == "lyric_bg";
                    let effect = item.kind == "lyric_fx";
                    let wearing = if lyric { if effect { self.lyric_styles.fx == key } else { self.lyric_styles.bg == key } } else { equipped.get(&item.kind) == Some(&key) };
                    // A card lays its parts out top to bottom, even though the row of cards runs left to right.
                    ui.allocate_ui_with_layout(egui::vec2(card_width, 0.), egui::Layout::top_down(egui::Align::Min), |ui| egui::Frame::new().fill(crate::skins::overlay(10)).corner_radius(16).inner_margin(egui::Margin::same(12)).show(ui, |ui| {
                        ui.set_width(card_width - 24.);
                        self.preview(ui, item, variant, card_width - 24., owned.contains(&key), wearing);
                        ui.add_space(8.);
                        if !background {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(&item.name).size(15.).bold());
                                ui.label(RichText::new(&variant.label).small().color(crate::skins::muted()));
                            });
                            ui.add_space(4.);
                        }
                        if !background || item.variants.len() > 1 {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.;
                                for (i, v) in item.variants.iter().enumerate() {
                                    let (rect, response) = ui.allocate_exact_size(egui::vec2(22., 22.), egui::Sense::click());
                                    ui.painter().circle_filled(rect.center(), 8.5, hex(&v.color));
                                    // White ring: the colour shown; green ring: a colour you own.
                                    if i == choice {
                                        ui.painter().circle_stroke(rect.center(), 10.5, egui::Stroke::new(2.0_f32, crate::skins::text()));
                                    } else if has(i) {
                                        ui.painter().circle_stroke(rect.center(), 10.5, egui::Stroke::new(2.0_f32, crate::skins::accent()));
                                    }
                                    if response.on_hover_text(&v.label).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                        self.shop_choice.insert(item.id.clone(), i);
                                    }
                                }
                            });
                            ui.add_space(8.);
                        }
                        let wide = ui.available_width();
                        let action = |ui: &mut egui::Ui, label: &str, with_orb, kind| {
                            let response = pill(ui, wide, label, with_orb, kind);
                            if background {
                                response.widget_info(|| egui::WidgetInfo::labeled(
                                    egui::WidgetType::Button, kind != Pill::Off,
                                    if with_orb { format!("{}, {label} Orbs", item.name) } else { format!("{}, {label}", item.name) },
                                ));
                            }
                            response
                        };
                        if lyric && owned.contains(&key) {
                            if wearing {
                                action(ui, tr("In use for every song"), false, Pill::Off);
                            } else if action(ui, tr("Use for every song"), false, Pill::Primary).clicked() {
                                if effect { self.lyric_styles.fx = key.clone() } else { self.lyric_styles.bg = key.clone() }
                                self.save_lyric_styles();
                            }
                        } else if wearing {
                            if pill(ui, wide, tr("Wearing"), false, Pill::Quiet).clicked() {
                                self.social.shop_act("/me/equip", json!({"kind": item.kind, "item": null}));
                            }
                        } else if owned.contains(&key) {
                            if pill(ui, wide, tr("Wear"), false, Pill::Primary).clicked() {
                                self.social.shop_act("/me/equip", json!({"kind": item.kind, "item": item.id, "variant": variant.id}));
                            }
                        } else if orbs < price {
                            action(ui, &grouped(price), true, Pill::Off);
                        } else if action(ui, &grouped(price), true, Pill::Primary).clicked() {
                            let (title, terms) = if background {
                                (tr("Buy this background?").to_owned(), trf("Costs {} Orbs. You have {}.", &[&price, &orbs]))
                            } else {
                                (trf("Buy {}?", &[&item.name]), trf("{} for {} Orbs. You have {}.", &[&variant.label, &price, &orbs]))
                            };
                            let sure = rfd::MessageDialog::new()
                                .set_title(title)
                                .set_description(terms)
                                .set_buttons(rfd::MessageButtons::YesNo)
                                .show()
                                == rfd::MessageDialogResult::Yes;
                            if sure {
                                self.social.shop_act("/shop/buy", json!({"item": item.id, "variant": variant.id}));
                            }
                        }
                    }));
                }
            });
            ui.add_space(gap);
        }
    }

    /// The art borders, sold by the Dang Worker: a picture, a price, and Buy or Wear.
    fn art_frames_view(&mut self, ui: &mut egui::Ui, card_width: f32, cols: usize, gap: f32) {
        let frames = super::frame_art::all();
        if frames.is_empty() {
            return;
        }
        let ctx = ui.ctx().clone();
        let id = self.roy_account.user_id().unwrap_or_default();
        let worn = super::name_style::of(&ctx, &id).map(|s| s.frame).unwrap_or_default();
        let known = super::name_style::loaded(&id);
        ui.add_space(10.);
        let finished;
        {
            let (art, token, client) = self.roy_account.art();
            finished = art.poll(&ctx, token, client);
            for row in frames.chunks(cols) {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for (key, label) in row {
                        ui.allocate_ui_with_layout(egui::vec2(card_width, 0.), egui::Layout::top_down(egui::Align::Min), |ui| egui::Frame::new().fill(crate::skins::overlay(10)).corner_radius(16).inner_margin(12.).show(ui, |ui| {
                            ui.set_width(card_width - 24.);
                            let (stage, _) = ui.allocate_exact_size(egui::vec2(card_width - 24., 190.), egui::Sense::hover());
                            ui.painter().rect_filled(stage, 12, Color32::from_rgb(0x15, 0x15, 0x1B));
                            super::frame_art::thumb(ui, egui::Rect::from_center_size(stage.center() + egui::vec2(0., 16.), egui::vec2(150. * super::frame_art::aspect(key), 150.)), key);
                            badge(ui, stage.left_top() + egui::vec2(8., 8.), "SPECIAL EDITION", Color32::from_rgb(0xFF, 0xC8, 0x57));
                            ui.add_space(8.);
                            ui.label(RichText::new(label).size(15.).bold());
                            ui.add_space(6.);
                            let wide = ui.available_width();
                            let price = art.price("frame", key);
                            if !art.ready() {
                                pill(ui, wide, "…", false, Pill::Off);
                            } else if worn == *key {
                                if pill(ui, wide, tr("Wearing"), false, Pill::Quiet).clicked() && known && !art.busy() {
                                    art.wear("frame", "", &id, token, client);
                                }
                            } else if art.owns("frame", key) {
                                if pill(ui, wide, tr("Wear"), false, Pill::Primary).clicked() && known && !art.busy() {
                                    art.wear("frame", key, &id, token, client);
                                }
                            } else if art.orbs() < price {
                                pill(ui, wide, &grouped(price), true, Pill::Off);
                            } else if pill(ui, wide, &grouped(price), true, Pill::Primary).clicked() && !art.busy() {
                                let sure = rfd::MessageDialog::new()
                                    .set_title(trf("Buy {}?", &[label]))
                                    .set_description(trf("{} for {} Orbs. You have {}.", &[label, &price, &art.orbs()]))
                                    .set_buttons(rfd::MessageButtons::YesNo)
                                    .show()
                                    == rfd::MessageDialogResult::Yes;
                                if sure {
                                    art.buy("frame", key, token, client);
                                }
                            }
                        }));
                    }
                });
                ui.add_space(gap);
            }
            if !art.status.is_empty() {
                ui.label(RichText::new(&art.status).color(Color32::from_rgb(255, 170, 178)));
                ui.add_space(8.);
            }
        }
        if finished {
            self.social.refresh_shop();
            self.roy_account.shop_changed();
        }
    }

    /// Fonts, effects and the free colour of Name style: each shown on my own name, with its price and Buy or Wear.
    fn name_styles_view(&mut self, ui: &mut egui::Ui, card_width: f32, cols: usize, gap: f32) {
        let ctx = ui.ctx().clone();
        let id = self.roy_account.user_id().unwrap_or_default();
        let name = if self.roy_account.name().is_empty() { tr("Your name").to_owned() } else { self.roy_account.name().to_owned() };
        let mine = super::name_style::of(&ctx, &id).unwrap_or_default();
        let known = super::name_style::loaded(&id);
        let sections: [(&str, &str, Vec<(String, String)>); 3] = [
            (tr("Font"), "font", super::name_style::FONTS.iter().map(|(k, l)| (k.to_string(), tr(l).to_owned())).collect()),
            (tr("Effect"), "effect", super::name_style::EFFECTS.iter().map(|(k, l)| (k.to_string(), tr(l).to_owned())).collect()),
            (tr("Colour"), "color", vec![("custom".to_owned(), tr("Any colour").to_owned())]),
        ];
        let finished;
        {
            let (art, token, client) = self.roy_account.art();
            finished = art.poll(&ctx, token, client);
            for (title, kind, items) in &sections {
                ui.label(RichText::new(*title).color(crate::skins::muted()));
                ui.add_space(8.);
                for row in items.chunks(cols) {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        for (key, label) in row {
                            ui.allocate_ui_with_layout(egui::vec2(card_width, 0.), egui::Layout::top_down(egui::Align::Min), |ui| egui::Frame::new().fill(crate::skins::overlay(10)).corner_radius(16).inner_margin(12.).show(ui, |ui| {
                                ui.set_width(card_width - 24.);
                                let mut shown = mine.clone();
                                match *kind {
                                    "font" => shown.font = key.clone(),
                                    "effect" => shown.effect = key.clone(),
                                    _ => shown.color = "#e11d48".to_owned(),
                                }
                                shown.frame.clear();
                                let (stage, _) = ui.allocate_exact_size(egui::vec2(card_width - 24., 64.), egui::Sense::hover());
                                ui.painter().rect_filled(stage, 12, Color32::from_rgb(0x15, 0x15, 0x1B));
                                let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(stage.shrink2(egui::vec2(10., 6.))).layout(egui::Layout::left_to_right(egui::Align::Center)));
                                super::name_style::show(&mut inner, &name, 20., true, &shown, stage.width() - 20.);
                                ui.add_space(8.);
                                ui.label(RichText::new(label).size(15.).bold());
                                ui.add_space(6.);
                                let wide = ui.available_width();
                                let price = art.price(kind, key);
                                let wearing = match *kind { "font" => mine.font == *key, "effect" => mine.effect == *key, _ => false };
                                if !art.ready() {
                                    pill(ui, wide, "…", false, Pill::Off);
                                } else if *kind == "color" {
                                    if art.owns(kind, key) {
                                        pill(ui, wide, tr("Owned"), false, Pill::Off);
                                    } else if art.orbs() < price {
                                        pill(ui, wide, &grouped(price), true, Pill::Off);
                                    } else if pill(ui, wide, &grouped(price), true, Pill::Primary).clicked() && !art.busy() {
                                        art.buy(kind, key, token, client);
                                    }
                                } else if wearing {
                                    if pill(ui, wide, tr("Wearing"), false, Pill::Quiet).clicked() && known && !art.busy() {
                                        art.wear(kind, "", &id, token, client);
                                    }
                                } else if art.owns(kind, key) {
                                    if pill(ui, wide, tr("Wear"), false, Pill::Primary).clicked() && known && !art.busy() {
                                        art.wear(kind, key, &id, token, client);
                                    }
                                } else if art.orbs() < price {
                                    pill(ui, wide, &grouped(price), true, Pill::Off);
                                } else if pill(ui, wide, &grouped(price), true, Pill::Primary).clicked() && !art.busy() {
                                    let sure = rfd::MessageDialog::new()
                                        .set_title(trf("Buy {}?", &[label]))
                                        .set_description(trf("{} for {} Orbs. You have {}.", &[label, &price, &art.orbs()]))
                                        .set_buttons(rfd::MessageButtons::YesNo)
                                        .show()
                                        == rfd::MessageDialogResult::Yes;
                                    if sure {
                                        art.buy(kind, key, token, client);
                                    }
                                }
                            }));
                        }
                    });
                    ui.add_space(gap);
                }
                ui.add_space(8.);
            }
            if !art.status.is_empty() {
                ui.label(RichText::new(&art.status).color(Color32::from_rgb(255, 170, 178)));
            }
        }
        if finished {
            self.social.refresh_shop();
            self.roy_account.shop_changed();
        }
    }

    /// The picture on a shop card: the item on a stand-in avatar, name, frame or card.
    fn preview(&self, ui: &mut egui::Ui, item: &Item, variant: &Variant, width: f32, owned: bool, wearing: bool) {
        let height = match item.kind.as_str() {
            "nameplate" => 76.,
            "lyric_bg" => width * (9. / 16.),
            _ => 120.,
        };
        let (stage, picture) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
        if item.kind == "lyric_bg" {
            picture.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Image, true, &item.name));
        }
        ui.painter().rect_filled(stage, 12, Color32::from_rgb(0x15, 0x15, 0x1B));
        let me: HashMap<String, String> = HashMap::from([(item.kind.clone(), format!("{}:{}", item.id, variant.id))]);
        match item.kind.as_str() {
            "decoration" => {
                let avatar = egui::Rect::from_center_size(stage.center(), egui::Vec2::splat(64.));
                ui.painter().circle_filled(avatar.center(), 32., Color32::from_rgb(0x5C, 0x6E, 0xAA));
                ui.painter().text(avatar.center(), egui::Align2::CENTER_CENTER, "R", egui::FontId::proportional(24.), crate::skins::text());
                paint_decoration(ui, avatar, &me);
            }
            "nameplate" => {
                let plate = stage.shrink2(egui::vec2(8., 10.));
                if paint_plate(ui, plate, &me) {
                    ui.painter().text(plate.left_center() + egui::vec2(16., 0.), egui::Align2::LEFT_CENTER, tr("Your name"), egui::FontId::proportional(15.), crate::skins::text());
                }
            }
            "lyric_fx" | "lyric_bg" => {
                let key = format!("{}:{}", item.id, variant.id);
                let (fx, bg) = if item.kind == "lyric_fx" { (key, super::lyric_fx::PLAIN.to_owned()) } else { (super::lyric_fx::CLASSIC.to_owned(), key) };
                super::lyric_fx::preview(ui, stage, &fx, &bg, None, None, super::lyric_fx::MIDDLE);
            }
            "frame" => {
                // A little profile card: the frame goes round a picture and a name, as it will on your profile.
                let card = stage.shrink2(egui::vec2(18., 14.));
                ui.painter().rect_filled(card, 8, Color32::from_rgb(0x26, 0x26, 0x30));
                let at = card.left_center() + egui::vec2(36., 0.);
                ui.painter().circle_filled(at, 20., Color32::from_rgb(0x5C, 0x6E, 0xAA));
                ui.painter().text(at, egui::Align2::CENTER_CENTER, "R", egui::FontId::proportional(18.), crate::skins::text());
                ui.painter().text(at + egui::vec2(32., -8.), egui::Align2::LEFT_CENTER, tr("Your name"), egui::FontId::proportional(14.), crate::skins::text());
                ui.painter().text(at + egui::vec2(32., 10.), egui::Align2::LEFT_CENTER, tr("Online"), egui::FontId::proportional(11.), crate::skins::muted());
                paint_frame_item(ui, card, item, variant, 8.);
            }
            _ => {
                ui.painter().rect_filled(stage.shrink(6.), 8, Color32::from_rgb(0x22, 0x22, 0x2A));
                paint_effect_item(ui, stage, item, variant);
            }
        }
        ui.painter().rect_stroke(stage, 12, egui::Stroke::new(1.0_f32, crate::skins::overlay(14)), egui::StrokeKind::Inside);
        if matches!(item.tier.as_str(), "rare" | "epic" | "winter") {
            badge(ui, stage.left_top() + egui::vec2(8., 8.), &item.tier.to_uppercase(), tier_color(&item.tier));
        }
        if owned {
            let c = stage.right_top() + egui::vec2(-17., 17.);
            ui.painter().circle_filled(c, 10., GREEN);
            ui.painter().add(egui::Shape::line(vec![c + egui::vec2(-4., 0.), c + egui::vec2(-1., 3.), c + egui::vec2(4.5, -3.)], egui::Stroke::new(2.0_f32, Color32::WHITE)));
        }
        let _ = wearing;
    }
}

fn grouped(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// An Orb: the coin the shop is paid in.
fn orb(p: &egui::Painter, c: egui::Pos2, r: f32) {
    p.circle_filled(c, r, Color32::from_rgb(0xFF, 0xB1, 0x3B));
    p.circle_filled(c + egui::vec2(-r * 0.18, -r * 0.2), r * 0.62, Color32::from_rgb(0xFF, 0xD6, 0x7E));
    p.circle_stroke(c, r, egui::Stroke::new(1.0_f32, Color32::from_rgb(0xC4, 0x7A, 0x14)));
    p.circle_filled(c + egui::vec2(-r * 0.38, -r * 0.4), r * 0.17, Color32::from_white_alpha(210));
}

/// A circle that fills clockwise from the top as `fraction` goes from 0 to 1.
fn ring(p: &egui::Painter, c: egui::Pos2, r: f32, width: f32, fraction: f32, color: Color32) {
    p.circle_stroke(c, r, egui::Stroke::new(width, crate::skins::overlay(22)));
    if fraction > 0. {
        super::shop_motion::arc(p, c, r, -std::f32::consts::FRAC_PI_2, fraction.min(0.9999) * std::f32::consts::TAU, egui::Stroke::new(width, color));
    }
}

fn orbs_chip(ui: &mut egui::Ui, orbs: u64) {
    let text = egui::WidgetText::from(RichText::new(grouped(orbs)).size(17.).bold()).into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Body);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(text.size().x + 56., 38.), egui::Sense::hover());
    ui.painter().rect_filled(rect, 19, crate::skins::overlay(14));
    orb(ui.painter(), egui::pos2(rect.left() + 21., rect.center().y), 10.);
    ui.painter().galley(egui::pos2(rect.left() + 39., rect.center().y - text.size().y / 2.), text, crate::skins::text());
}

fn shop_tab(ui: &mut egui::Ui, label: &str, active: bool) -> egui::Response {
    let (fill, ink) = if active { (crate::skins::text(), crate::skins::solid(0)) } else { (crate::skins::overlay(10), crate::skins::muted()) };
    let text = egui::WidgetText::from(RichText::new(label).size(14.).bold().color(ink)).into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Button);
    let (rect, response) = ui.allocate_exact_size(text.size() + egui::vec2(28., 14.), egui::Sense::click());
    let hover = ui.ctx().animate_bool_with_time(response.id, response.hovered() && !active, 0.12);
    ui.painter().rect_filled(rect, 17, if active { fill } else { crate::skins::overlay(10 + (hover * 10.) as u8) });
    ui.painter().galley(rect.center() - text.size() / 2., text, ink);
    response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, active, label));
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

#[derive(Clone, Copy, PartialEq)]
enum Pill {
    Primary,
    Quiet,
    Off,
}

/// A rounded button of the shop's own: filled with the text colour, soft, or inert.
fn pill(ui: &mut egui::Ui, width: f32, label: &str, with_orb: bool, kind: Pill) -> egui::Response {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 36.), egui::Sense::hover());
    let id = ui.id().with(("pill", label, rect.min.x as i32, rect.min.y as i32));
    pill_at(ui, rect, id, label, with_orb, kind)
}

fn pill_at(ui: &mut egui::Ui, rect: egui::Rect, id: egui::Id, label: &str, with_orb: bool, kind: Pill) -> egui::Response {
    let response = ui.interact(rect, id, if kind == Pill::Off { egui::Sense::hover() } else { egui::Sense::click() });
    let hover = ui.ctx().animate_bool_with_time(id.with("hover"), response.hovered() && kind != Pill::Off, 0.12);
    let (fill, ink) = match kind {
        Pill::Primary => (crate::skins::text().gamma_multiply(0.9 + 0.1 * hover), crate::skins::solid(0)),
        Pill::Quiet => (crate::skins::overlay(16 + (hover * 12.) as u8), crate::skins::text()),
        Pill::Off => (crate::skins::overlay(8), crate::skins::muted()),
    };
    ui.painter().rect_filled(rect, rect.height() / 2., fill);
    let text = egui::WidgetText::from(RichText::new(label).size(if rect.height() < 32. { 13. } else { 14. }).bold().color(ink)).into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Button);
    let icon = if with_orb { 22. } else { 0. };
    let start = rect.center().x - (text.size().x + icon) / 2.;
    if with_orb {
        orb(ui.painter(), egui::pos2(start + 8., rect.center().y), 8.);
    }
    ui.painter().galley(egui::pos2(start + icon, rect.center().y - text.size().y / 2.), text, ink);
    response.on_hover_cursor(if kind == Pill::Off { egui::CursorIcon::Default } else { egui::CursorIcon::PointingHand })
}

/// A small tag on a shop picture.
fn badge(ui: &egui::Ui, at: egui::Pos2, label: &str, color: Color32) {
    let text = egui::WidgetText::from(RichText::new(label).size(10.).bold().color(color)).into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Small);
    let rect = egui::Rect::from_min_size(at, text.size() + egui::vec2(14., 6.));
    ui.painter().rect_filled(rect, 9, Color32::from_black_alpha(150));
    ui.painter().rect_stroke(rect, 9, egui::Stroke::new(1.0_f32, color.gamma_multiply(0.5)), egui::StrokeKind::Inside);
    ui.painter().galley(rect.center() - text.size() / 2., text, color);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_catalog_picture_is_embedded_and_worn_items_resolve() {
        let c = catalog();
        assert!(c.items.len() >= 20);
        assert!(c.items.iter().filter(|i| i.kind == "lyric_bg").all(|i| i.id == "lbg_none" || i.id == "lbg_picture" || i.id.starts_with("lbg_vid_")));
        for item in c.items.iter().filter(|i| !i.kind.starts_with("lyric_")) {
            assert!(!item.variants.is_empty(), "{}", item.id);
            if item.kind == "effect" {
                for s in &item.sprites {
                    assert!(shop_assets::bytes(&format!("sprites/{s}.webp")).is_some(), "{s}");
                }
            } else {
                for v in &item.variants {
                    assert!(shop_assets::bytes(&variant_path(item, v)).is_some(), "{} {}", item.id, v.id);
                }
            }
        }
        let on = HashMap::from([("decoration".to_string(), "deco_kitty:gray".to_string())]);
        assert!(worn(&on, "decoration").is_some());
        assert!(worn(&on, "frame").is_none());
        assert!(worn(&HashMap::from([("decoration".to_string(), "deco_kitty:nope".to_string())]), "decoration").is_none());
    }

    #[test]
    fn drawing_what_people_wear_does_not_panic() {
        let ctx = egui::Context::default();
        egui_extras::install_image_loaders(&ctx);
        let worn = HashMap::from([
            ("decoration".to_string(), "deco_kitty:gray".to_string()),
            ("nameplate".to_string(), "plate_starfield:violet".to_string()),
            ("frame".to_string(), "frame_gold:gold".to_string()),
            ("effect".to_string(), "fx_sakura:pink".to_string()),
        ]);
        for _ in 0..3 {
            let _ = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let all = ui.max_rect();
                    assert!(paint_plate(ui, all, &worn));
                    paint_decoration(ui, egui::Rect::from_min_size(egui::pos2(100., 100.), egui::vec2(60., 60.)), &worn);
                    paint_frame(ui, all, &worn, 8.);
                    paint_effect(ui, all, &worn);
                });
            });
        }
    }
}
