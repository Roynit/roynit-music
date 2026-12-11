//! Lyric looks: how the sung line moves (effects) and what is behind the fullscreen lyrics (backgrounds).
//!
//! A look is picked once for every song in Settings → Custom, or for one song with the Style button on the lyrics.
//! Effects work in the side panel and in fullscreen; backgrounds only in fullscreen, where the lyrics take the stage.
//! Paid looks are bought in the shop like the profile items; the free ones are always there.
use super::*;
use crate::skins::{Effect, Palette};
use riff_core::lyrics::{Line, Word};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::Arc};

/// Where the lyrics sit on a background, in fractions of its picture: the middle of the block (or its left edge when
/// `left`), how wide it may be, and how big the words are compared with the usual size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub left: bool,
    pub size: f32,
    /// Which part of the picture's height stays in view when the screen is wider than it (0 top, 0.5 middle, 1 bottom).
    pub focus: f32,
}

/// The usual place: centred, a little above the middle.
pub const MIDDLE: Spot = Spot { x: 0.5, y: 0.46, width: 0.76, left: false, size: 1., focus: 0.5 };

pub struct Look {
    pub spot: Spot,
    pub id: &'static str,
    pub name: &'static str,
    pub tier: &'static str,
    /// Orbs; 0 is free and never shown in the shop.
    pub price: u64,
    pub note: &'static str,
    /// (id, label, colour): the text colour of an effect, the tone of a background.
    pub variants: &'static [(&'static str, &'static str, u32)],
}

pub(super) const DEFAULT: &[(&str, &str, u32)] = &[("default", "Default", 0xFFFFFF)];

pub const EFFECTS: &[Look] = &[
    Look { spot: MIDDLE, id: "lfx_classic", name: "Classic", tier: "free", price: 0, note: "The lyrics light up as they are sung", variants: DEFAULT },
    Look {
        spot: MIDDLE,
        id: "lfx_glitch",
        name: "Glitch",
        tier: "epic",
        price: 900,
        note: "One line at a time, like a film subtitle; when it ends it collapses into light",
        variants: &[("white", "White", 0xF4F4F4), ("ice", "Ice", 0xBFEFFF), ("rose", "Rose", 0xFFC6DA)],
    },
    Look {
        spot: MIDDLE,
        id: "lfx_rise",
        name: "Rise",
        tier: "rare",
        price: 600,
        note: "Each word floats up softly as it is sung",
        variants: &[("white", "White", 0xF7F7F2), ("gold", "Gold", 0xFFD98A), ("mint", "Mint", 0xA8F0CF)],
    },
    Look {
        spot: MIDDLE,
        id: "lfx_glow",
        name: "Neon glow",
        tier: "rare",
        price: 700,
        note: "Sung words glow like neon",
        variants: &[("violet", "Violet", 0xC9A2FF), ("cyan", "Cyan", 0x7FE8FF), ("pink", "Pink", 0xFF8FCB)],
    },
];

pub const BACKGROUNDS: &[Look] = &[
    Look { spot: MIDDLE, id: "lbg_none", name: "Plain", tier: "free", price: 0, note: "The usual fullscreen lyrics", variants: DEFAULT },
    Look { spot: MIDDLE, id: "lbg_cover", name: "Album art", tier: "free", price: 0, note: "The song's cover, dimmed behind the words", variants: DEFAULT },
    Look { spot: MIDDLE, id: "lbg_picture", name: "Your picture", tier: "free", price: 0, note: "Any picture from your computer", variants: DEFAULT },
    Look {
        spot: MIDDLE,
        id: "lbg_city",
        name: "Night city",
        tier: "epic",
        price: 1000,
        note: "Quiet streets, lit windows, slowly passing",
        variants: &[("mono", "Mono", 0x8A8D94), ("blue", "Blue hour", 0x6F8FBF), ("amber", "Amber", 0xD9A35F)],
    },
    Look {
        spot: MIDDLE,
        id: "lbg_rain",
        name: "Rain",
        tier: "rare",
        price: 700,
        note: "Rain on the window",
        variants: &[("blue", "Blue", 0x7FA6D9), ("gray", "Gray", 0x9EA3AB)],
    },
    Look { spot: MIDDLE, id: "lbg_stars", name: "Starry night", tier: "common", price: 500, note: "Twinkling stars", variants: &[("default", "Night", 0xAFC0FF)] },
    Look { spot: MIDDLE, id: "lbg_meteors", name: "Meteor shower", tier: "rare", price: 600, note: "Shooting stars", variants: &[("default", "Night", 0x9DB4FF)] },
    Look { spot: MIDDLE, id: "lbg_aurora", name: "Aurora", tier: "epic", price: 800, note: "Northern lights", variants: &[("default", "Green", 0x5CF2B0)] },
    Look { spot: MIDDLE, id: "lbg_snow", name: "Snowfall", tier: "common", price: 500, note: "Snow falling at night", variants: &[("default", "Night", 0xDDE9F7)] },
    Look { spot: MIDDLE, id: "lbg_petals", name: "Sakura", tier: "rare", price: 600, note: "Petals drifting by", variants: &[("default", "Pink", 0xF4A6C0)] },
    Look { spot: MIDDLE, id: "lbg_smoke", name: "Color smoke", tier: "rare", price: 700, note: "Warm smoke rising", variants: &[("default", "Amber", 0xE8A862)] },
];

pub const CLASSIC: &str = "lfx_classic:default";
pub const PLAIN: &str = "lbg_none:default";

/// The look of one song: an effect and a background ("item:variant"); empty means "as for every song".
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Pick {
    #[serde(default)]
    pub fx: String,
    #[serde(default)]
    pub bg: String,
    /// This song's own place for the words on the listener's picture (null when it has none).
    #[serde(default)]
    pub spot: Option<super::video_bg::SpotData>,
}

/// Every lyric look of an account: the default and the songs that have their own. Synced through the account.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Styles {
    #[serde(default)]
    pub fx: String,
    #[serde(default)]
    pub bg: String,
    #[serde(default)]
    pub songs: BTreeMap<String, Pick>,
    /// When it was last changed (seconds); the newest change wins on every device.
    #[serde(default)]
    pub at: i64,
    /// Where the words sit on the listener's own picture (fractions of the screen); none for the usual middle.
    /// Sent as null when cleared, so the server tells a reset from an older app that knows nothing of it.
    #[serde(default)]
    pub spot: Option<super::video_bg::SpotData>,
}

impl Styles {
    /// Where the words go on the listener's own picture: the song's own place, else the usual one, else the middle.
    pub fn picture_spot(&self, song: Option<&str>) -> Spot {
        song.and_then(|id| self.songs.get(id)?.spot)
            .or(self.spot)
            .map_or(MIDDLE, |s| Spot { x: s.x, y: s.y, width: s.width, left: s.left, size: s.size, focus: 0.5 })
    }

    /// The effect and background a song shows.
    pub fn of(&self, song: Option<&str>) -> (String, String) {
        let own = song.and_then(|id| self.songs.get(id));
        let pick = |mine: Option<&String>, default: &String, fallback: &str| {
            let chosen = mine.filter(|v| !v.is_empty()).unwrap_or(default);
            if find(chosen).is_some() { chosen.clone() } else { fallback.to_owned() }
        };
        (pick(own.map(|p| &p.fx), &self.fx, CLASSIC), pick(own.map(|p| &p.bg), &self.bg, PLAIN))
    }
}

/// The look and variant a choice names, from either list.
pub fn find(choice: &str) -> Option<(&'static Look, usize)> {
    let (id, variant) = choice.split_once(':')?;
    // Moving backgrounds come from the server (video_bg), after the built-in ones.
    let look = EFFECTS.iter().chain(BACKGROUNDS).find(|l| l.id == id).or_else(|| super::video_bg::looks().into_iter().chain(super::video_bg::effects()).find(|l| l.id == id))?;
    Some((look, look.variants.iter().position(|v| v.0 == variant)?))
}

/// How an effect moves: a built-in effect's own id, or the motion a server-listed one is built on.
pub fn motion(fx: &str) -> &'static str {
    let id = fx.split(':').next().unwrap_or(fx);
    EFFECTS.iter().find(|l| l.id == id).map(|l| l.id).or_else(|| super::video_bg::motion(id)).unwrap_or("lfx_classic")
}

pub fn choice(look: &Look, variant: usize) -> String {
    format!("{}:{}", look.id, look.variants[variant].0)
}

fn color(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

pub fn variant_color(choice: &str) -> Color32 {
    find(choice).map_or(Color32::WHITE, |(l, v)| color(l.variants[v].2))
}

/// The font family glitch and rise effects use: a book serif, so it reads like a film subtitle.
pub fn serif() -> egui::FontFamily {
    egui::FontFamily::Name("serif".into())
}

/// The heavier serif glitch uses, like the reference clip's subtitles.
pub fn serif_bold() -> egui::FontFamily {
    egui::FontFamily::Name("serif_bold".into())
}

/// Adds the serif families (Palatino, then Georgia or Times, all with Vietnamese; and their bold) in front of the
/// usual chain, so a machine without them still draws the words.
pub fn add_serif(fonts: &mut egui::FontDefinitions) {
    for (family, files) in [(serif(), ["pala.ttf", "georgia.ttf", "times.ttf"]), (serif_bold(), ["palab.ttf", "georgiab.ttf", "timesbd.ttf"])] {
        let egui::FontFamily::Name(name) = &family else { continue };
        let mut chain: Vec<String> = Vec::new();
        for file in files {
            if let Ok(bytes) = std::fs::read(format!(r"C:\Windows\Fonts\{file}")) {
                fonts.font_data.insert(name.to_string(), egui::FontData::from_owned(bytes).into());
                chain.push(name.to_string());
                break;
            }
        }
        chain.extend(fonts.families.get(&egui::FontFamily::Proportional).cloned().unwrap_or_default());
        fonts.families.insert(family, chain);
    }
}

/// A small stable random number in 0..1.
fn rnd(i: u32, k: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9E37_79B9) ^ k.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x % 10_000) as f32 / 10_000.
}

fn alpha(c: Color32, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (a.clamp(0., 1.) * c.a() as f32) as u8)
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

// ---- backgrounds ----

/// What a background may need from the song: its cover, and the picture the listener chose.
pub struct Scene<'a> {
    pub cover: Option<&'a str>,
    pub picture: Option<&'a str>,
    /// The usual fullscreen colour, for the plain background.
    pub plain: Color32,
    /// The newest frame of a moving background, when one is playing.
    pub video: Option<egui::load::SizedTexture>,
    /// Where the words go on the listener's own picture.
    pub own: Spot,
}

/// Where the lyrics go on screen for a background: the anchor (middle, or left edge), the width they may take,
/// whether they are left-aligned, and how big the words are compared with the usual size.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub at: egui::Pos2,
    pub width: f32,
    pub left: bool,
    pub size: f32,
}

/// The part of a picture that fills `rect` without stretching (cropped around its centre, `pan` moving the crop):
/// its top-left and size in 0..1 picture coordinates.
fn cover_crop(rect: egui::Rect, image: egui::Vec2, zoom: f32, pan: egui::Vec2) -> (egui::Pos2, egui::Vec2) {
    let scale = (rect.width() / image.x).max(rect.height() / image.y) * zoom;
    let shown = egui::vec2(rect.width() / scale / image.x, rect.height() / scale / image.y);
    let room = egui::vec2(1. - shown.x, 1. - shown.y);
    (egui::pos2(room.x * (0.5 + pan.x * 0.5), room.y * (0.5 + pan.y * 0.5)), shown)
}

/// A spot on the picture, as it lands on screen once the picture is cropped to fill `rect`, kept on screen.
fn place_spot(rect: egui::Rect, spot: Spot, crop: (egui::Pos2, egui::Vec2)) -> Place {
    let (min, shown) = crop;
    let x = rect.left() + (spot.x - min.x) / shown.x * rect.width();
    let y = rect.top() + (spot.y - min.y) / shown.y * rect.height();
    let width = (spot.width / shown.x * rect.width()).min(rect.width() * 0.9);
    let margin = rect.width() * 0.04;
    let x = if spot.left { x.clamp(rect.left() + margin, rect.right() - width - margin) } else { x.clamp(rect.left() + width / 2. + margin, rect.right() - width / 2. - margin) };
    Place { at: egui::pos2(x, y.clamp(rect.top() + rect.height() * 0.08, rect.bottom() - rect.height() * 0.1)), width, left: spot.left, size: spot.size }
}

/// Draws a picture to fill `rect` without stretching it: it is cropped around its centre instead, and drifts
/// in very slowly (`zoom` just above 1). Returns false while the picture is still loading.
fn picture(ui: &egui::Ui, rect: egui::Rect, uri: &str, zoom: f32, pan: egui::Vec2, tint: Color32) -> Option<(egui::Pos2, egui::Vec2)> {
    match ui.ctx().try_load_texture(uri, egui::TextureOptions::LINEAR, egui::SizeHint::default()) {
        Ok(egui::load::TexturePoll::Ready { texture }) => Some(texture_cover(ui, rect, texture, zoom, pan, tint)),
        _ => {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
            None
        }
    }
}

/// A texture drawn to fill `rect` without stretching; returns the crop it used.
fn texture_cover(ui: &egui::Ui, rect: egui::Rect, texture: egui::load::SizedTexture, zoom: f32, pan: egui::Vec2, tint: Color32) -> (egui::Pos2, egui::Vec2) {
    let image = texture.size.max(egui::vec2(1., 1.));
    let (min, shown) = cover_crop(rect, image, zoom, pan);
    ui.painter().with_clip_rect(rect).image(texture.id, rect, egui::Rect::from_min_size(min, shown), tint);
    (min, shown)
}

/// A soft dark veil over a busy background, darker at the top and bottom, so white words always read.
fn scrim(painter: &egui::Painter, rect: egui::Rect, strength: f32) {
    painter.rect_filled(rect, 0, Color32::from_black_alpha((70. * strength) as u8));
    let mut mesh = egui::Mesh::default();
    let edge = Color32::from_black_alpha((170. * strength) as u8);
    let clear = Color32::TRANSPARENT;
    let band = rect.height() * 0.3;
    for (top, a, b) in [(rect.top(), edge, clear), (rect.bottom() - band, clear, edge)] {
        let i = mesh.vertices.len() as u32;
        mesh.colored_vertex(egui::pos2(rect.left(), top), a);
        mesh.colored_vertex(egui::pos2(rect.right(), top), a);
        mesh.colored_vertex(egui::pos2(rect.right(), top + band), b);
        mesh.colored_vertex(egui::pos2(rect.left(), top + band), b);
        mesh.add_triangle(i, i + 1, i + 2);
        mesh.add_triangle(i, i + 2, i + 3);
    }
    painter.add(egui::Shape::mesh(mesh));
}

fn dark(chrome: u32, accent: u32) -> Palette {
    Palette { chrome: color(chrome), panel: color(chrome), text: Color32::WHITE, muted: Color32::LIGHT_GRAY, accent: color(accent), on_accent: Color32::BLACK, light: false }
}

/// Draws a background into `rect` and says where the lyrics go on it. Moving ones keep asking for frames.
pub fn paint_background(ui: &egui::Ui, rect: egui::Rect, choice: &str, scene: &Scene, t: f32) -> Place {
    let painter = ui.painter().with_clip_rect(rect);
    let whole = (egui::Pos2::ZERO, egui::Vec2::splat(1.));
    let Some((look, variant)) = find(choice) else {
        painter.rect_filled(rect, 0, scene.plain);
        return place_spot(rect, MIDDLE, whole);
    };
    if look.id.starts_with("lbg_vid_") {
        // A moving picture, still (it moves by itself) and cropped around its focus; its still until frames come.
        painter.rect_filled(rect, 0, Color32::BLACK);
        let clip = super::video_bg::clip(look.id);
        let pan = egui::vec2(0., (look.spot.focus - 0.5) * 2.);
        let crop = match (scene.video, clip) {
            (Some(frame), _) => Some(texture_cover(ui, rect, frame, 1., pan, Color32::WHITE)),
            (None, Some(clip)) => super::video_bg::poster_uri(ui.ctx(), clip).and_then(|uri| picture(ui, rect, &uri, 1., pan, Color32::WHITE)),
            _ => None,
        };
        // Only a light veil: these clips are bright on purpose, and the words sit in the space they leave, with a
        // soft shade on their side so white words read over a sunny sky too.
        painter.rect_filled(rect, 0, Color32::from_black_alpha(28));
        if look.spot.left {
            let shade = egui::Rect::from_min_max(rect.min, egui::pos2(rect.left() + rect.width() * (look.spot.width + 0.18).min(0.75), rect.bottom()));
            let mut mesh = egui::Mesh::default();
            let (dark, clear) = (Color32::from_black_alpha(150), Color32::TRANSPARENT);
            mesh.colored_vertex(shade.left_top(), dark);
            mesh.colored_vertex(shade.right_top(), clear);
            mesh.colored_vertex(shade.right_bottom(), clear);
            mesh.colored_vertex(shade.left_bottom(), dark);
            mesh.add_triangle(0, 1, 2);
            mesh.add_triangle(0, 2, 3);
            painter.add(egui::Shape::mesh(mesh));
        }
        let image = clip.map_or(egui::vec2(16., 9.), |c| egui::vec2(c.width as f32, c.height as f32));
        return place_spot(rect, look.spot, crop.unwrap_or_else(|| cover_crop(rect, image, 1., pan)));
    }
    let tone = color(look.variants[variant].2);
    // A slow breathing zoom and drift for still pictures, so they never feel frozen.
    let zoom = 1.04 + 0.03 * (t * 0.05).sin();
    let pan = egui::vec2((t * 0.031).sin() * 0.6, (t * 0.023).cos() * 0.4);
    match look.id {
        "lbg_cover" | "lbg_picture" => {
            painter.rect_filled(rect, 0, Color32::from_rgb(10, 10, 12));
            let uri = if look.id == "lbg_cover" { scene.cover } else { scene.picture };
            if let Some(uri) = uri {
                picture(ui, rect, uri, zoom, pan, Color32::from_gray(150));
            }
            scrim(&painter, rect, 1.);
            if look.id == "lbg_picture" {
                return place_spot(rect, scene.own, whole);
            }
        }
        "lbg_city" => {
            city(&painter, rect, t, tone);
            scrim(&painter, rect, 0.7);
        }
        "lbg_rain" => {
            rain(&painter, rect, t, tone);
            scrim(&painter, rect, 0.6);
        }
        "lbg_stars" | "lbg_meteors" | "lbg_aurora" | "lbg_snow" | "lbg_petals" | "lbg_smoke" => {
            let (effect, palette) = match look.id {
                "lbg_stars" => (Effect::Stars, dark(0x0B0F2E, 0xAFC0FF)),
                "lbg_meteors" => (Effect::Meteors, dark(0x070B1A, 0x9DB4FF)),
                "lbg_aurora" => (Effect::Aurora, dark(0x04101A, 0x5CF2B0)),
                "lbg_snow" => (Effect::Snow, dark(0x0D1626, 0xDDE9F7)),
                "lbg_petals" => (Effect::Petals, dark(0x1E0E18, 0xF4A6C0)),
                _ => (Effect::Smoke, dark(0x120905, 0xE8A862)),
            };
            super::custom_ui::paint_scene(&painter, rect, t, effect, palette);
            scrim(&painter, rect, 0.45);
        }
        _ => {
            painter.rect_filled(rect, 0, scene.plain);
        }
    }
    place_spot(rect, look.spot, whole)
}

/// A night street in black and white: three rows of buildings passing slowly, a few lit windows, haze and grain.
fn city(painter: &egui::Painter, rect: egui::Rect, t: f32, tone: Color32) {
    let (w, h) = (rect.width(), rect.height());
    let sky_top = Color32::from_rgb(30, 32, 37).lerp_to_gamma(tone, 0.14);
    let sky_low = Color32::from_rgb(58, 60, 66).lerp_to_gamma(tone, 0.1);
    vertical(painter, rect, sky_top, sky_low);
    let lit = Color32::from_rgb(236, 228, 208).lerp_to_gamma(tone, 0.4);
    // Far to near: each row is darker and passes a little faster, so the street seems to slide by.
    for layer in 0..3u32 {
        let depth = layer as f32;
        let speed = w * (0.003 + depth * 0.0035);
        let span = w * 1.7;
        let mut x = 0.;
        for i in 0..(8 + layer * 2) {
            let seed = layer * 97 + i;
            let bw = w * (0.09 + rnd(seed, 1) * 0.11) * (1. + depth * 0.25);
            let bh = h * (0.3 + rnd(seed, 2) * 0.32) * (0.85 + depth * 0.22);
            let left = rect.left() + (x - t * speed).rem_euclid(span) - w * 0.35;
            x += bw * (0.78 + rnd(seed, 3) * 0.32);
            let body = egui::Rect::from_min_size(egui::pos2(left, rect.bottom() - bh), egui::vec2(bw, bh));
            if body.right() < rect.left() || body.left() > rect.right() {
                continue;
            }
            let grey = [44., 31., 19.][layer as usize] + rnd(seed, 4) * 10.;
            let fill = Color32::from_gray(grey as u8).lerp_to_gamma(tone, 0.05);
            painter.rect_filled(body, 0, fill);
            // One face catches the street light: a lighter strip down its side, and a lit roof edge.
            painter.rect_filled(egui::Rect::from_min_size(body.min, egui::vec2(bw * 0.18, bh)), 0, Color32::from_white_alpha(5));
            painter.rect_filled(egui::Rect::from_min_size(body.min, egui::vec2(bw, 1.5)), 0, Color32::from_white_alpha(22));
            let cols = ((bw / (9. + depth * 4.)) as u32).clamp(4, 18);
            let rows = ((bh / (12. + depth * 5.)) as u32).clamp(6, 40);
            let cell = egui::vec2(bw / cols as f32, bh / rows as f32);
            // Floors: faint lines across the face.
            for r in (1..rows).step_by(2) {
                let y = body.top() + r as f32 * cell.y;
                painter.line_segment([egui::pos2(body.left(), y), egui::pos2(body.right(), y)], egui::Stroke::new(1.0_f32, Color32::from_black_alpha(40)));
            }
            for r in 1..rows {
                for c in 0..cols {
                    let k = seed * 1000 + r * 31 + c;
                    if rnd(k, 5) > 0.075 + depth * 0.03 {
                        continue;
                    }
                    let flicker = if rnd(k, 6) < 0.06 { 0.5 + 0.5 * ((t * (0.3 + rnd(k, 7))) + rnd(k, 8) * 6.).sin().abs() } else { 1. };
                    let win = egui::Rect::from_min_size(
                        body.min + egui::vec2(c as f32 * cell.x + cell.x * 0.34, r as f32 * cell.y + cell.y * 0.3),
                        egui::vec2((cell.x * 0.32).max(1.5), (cell.y * 0.4).max(2.)),
                    );
                    let a = (0.16 + depth * 0.14 + rnd(k, 9) * 0.25) * flicker;
                    painter.rect_filled(win.expand(1.5), 1, alpha(lit, a * 0.18));
                    painter.rect_filled(win, 0, alpha(lit, a));
                }
            }
        }
        // Haze between the rows, thicker low down.
        let haze = egui::Rect::from_min_max(egui::pos2(rect.left(), rect.top() + h * (0.35 + depth * 0.15)), rect.right_bottom());
        vertical(painter, haze, Color32::TRANSPARENT, Color32::from_rgba_unmultiplied(120, 124, 132, 10));
    }
    // Street lights, film grain.
    // Street lights low along the road, each with a small warm halo.
    for i in 0..5u32 {
        let x = rect.left() + (rnd(i, 21) * 1.4 * w - t * w * 0.012).rem_euclid(w * 1.4) - w * 0.2;
        let at = egui::pos2(x, rect.bottom() - h * (0.04 + rnd(i, 22) * 0.05));
        for (r, a) in [(h * 0.022, 0.08), (h * 0.009, 0.18), (1.8, 0.95)] {
            painter.circle_filled(at, r, alpha(Color32::from_rgb(255, 236, 200), a));
        }
    }
    let frame = (t * 24.) as u32;
    for i in 0..320u32 {
        let p = egui::pos2(rect.left() + rnd(frame * 7 + i, 31) * w, rect.top() + rnd(frame * 13 + i, 32) * h);
        painter.circle_filled(p, 0.7, Color32::from_white_alpha((rnd(i, frame) * 22.) as u8));
    }
}

/// A top-to-bottom colour fade over `rect`.
fn vertical(painter: &egui::Painter, rect: egui::Rect, top: Color32, bottom: Color32) {
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(egui::Shape::mesh(mesh));
}

/// Rain running down a window at night.
fn rain(painter: &egui::Painter, rect: egui::Rect, t: f32, tone: Color32) {
    painter.rect_filled(rect, 0, Color32::from_rgb(12, 14, 19).lerp_to_gamma(tone, 0.1));
    let (w, h) = (rect.width(), rect.height());
    // Blurry city lights far behind the glass.
    for i in 0..18u32 {
        let at = egui::pos2(rect.left() + rnd(i, 1) * w, rect.top() + h * (0.45 + rnd(i, 2) * 0.5));
        let c = if rnd(i, 3) < 0.5 { tone } else { Color32::from_rgb(230, 190, 140) };
        painter.circle_filled(at, h * (0.03 + rnd(i, 4) * 0.05), alpha(c, 0.08 + 0.04 * (t * 0.3 + i as f32).sin().abs()));
    }
    for i in 0..230u32 {
        let speed = h * (1.1 + rnd(i, 5) * 0.9);
        let y = rect.top() + ((rnd(i, 6) * h * 1.2 + t * speed) % (h * 1.2)) - h * 0.1;
        let x = rect.left() + rnd(i, 7) * w * 1.1 - (y - rect.top()) * 0.08;
        let len = 14. + rnd(i, 8) * 26.;
        painter.line_segment([egui::pos2(x, y), egui::pos2(x - len * 0.08, y + len)], egui::Stroke::new(1.0_f32, alpha(tone, 0.18 + rnd(i, 9) * 0.22)));
    }
    // Drops on the glass sliding down now and then.
    for i in 0..36u32 {
        let slide = ((t * (0.02 + rnd(i, 11) * 0.05) + rnd(i, 12)) % 1.) * h;
        let at = egui::pos2(rect.left() + rnd(i, 13) * w, rect.top() + slide);
        let r = 1.5 + rnd(i, 14) * 3.;
        painter.circle_filled(at, r, alpha(tone, 0.16));
        painter.circle_stroke(at, r, egui::Stroke::new(0.8_f32, Color32::from_white_alpha(40)));
    }
}

// ---- effects ----

/// One word placed on screen.
struct Placed {
    galley: Arc<egui::Galley>,
    pos: egui::Pos2,
    time: f64,
}

/// The words of a line: timed ones when the provider has them, otherwise spread over the line.
pub fn words_of(lines: &[Line], index: usize, duration: f64) -> Vec<Word> {
    let line = &lines[index];
    if line.words.is_empty() { riff_core::lyrics::estimate_word_timings(line, lines.get(index + 1), duration) } else { line.words.clone() }
}

/// Lays the words out like a paragraph: wrapped to `width`, each row centred when `center`.
fn place(ui: &egui::Ui, words: &[Word], font: &egui::FontId, width: f32, center: bool, origin: egui::Pos2) -> (Vec<Placed>, egui::Vec2) {
    let painter = ui.painter();
    let space = painter.layout_no_wrap(" ".into(), font.clone(), Color32::WHITE).size().x;
    let galleys: Vec<_> = words.iter().filter(|w| !w.text.trim().is_empty()).map(|w| (painter.layout_no_wrap(w.text.trim().to_owned(), font.clone(), Color32::WHITE), w.time)).collect();
    let line_height = font.size * 1.32;
    let mut rows: Vec<Vec<usize>> = vec![Vec::new()];
    let mut row_width = 0.;
    for (i, (g, _)) in galleys.iter().enumerate() {
        let add = g.size().x + if rows.last().unwrap().is_empty() { 0. } else { space };
        if row_width + add > width && !rows.last().unwrap().is_empty() {
            rows.push(Vec::new());
            row_width = 0.;
        }
        row_width += if rows.last().unwrap().is_empty() { g.size().x } else { add };
        rows.last_mut().unwrap().push(i);
    }
    let mut placed = Vec::new();
    let mut widest: f32 = 0.;
    for (r, row) in rows.iter().enumerate() {
        let total: f32 = row.iter().map(|&i| galleys[i].0.size().x).sum::<f32>() + space * row.len().saturating_sub(1) as f32;
        widest = widest.max(total);
        let mut x = if center { origin.x - total / 2. } else { origin.x };
        for &i in row {
            let (g, time) = &galleys[i];
            placed.push(Placed { galley: g.clone(), pos: egui::pos2(x, origin.y + r as f32 * line_height), time: *time });
            x += g.size().x + space;
        }
    }
    (placed, egui::vec2(widest, rows.len() as f32 * line_height))
}

/// One frame of the reference clip (30 fps): the glitch timings below are counted in its frames.
const FRAME: f64 = 1. / 30.;
/// How long a finished glitch line takes to collapse into light; it ends as the next line's first word is sung.
const GLITCH_EXIT: f64 = 5. * FRAME;

/// The words' own glyphs as one mesh, each point moved by `at(point, row top)`: the letters stay sharp however they are
/// bent, since only the quads move and the font texture is sampled as usual.
fn text_mesh(ui: &egui::Ui, placed: &[Placed], tint: Color32, at: impl Fn(egui::Pos2, f32) -> egui::Pos2) -> egui::Mesh {
    let atlas = ui.ctx().fonts(|f| f.font_image_size());
    let scale = egui::vec2(1. / atlas[0] as f32, 1. / atlas[1] as f32);
    let mut mesh = egui::Mesh::default();
    for word in placed {
        for row in &word.galley.rows {
            let shift = word.pos.to_vec2() + row.pos.to_vec2();
            let src = &row.visuals.mesh;
            let base = mesh.vertices.len() as u32;
            mesh.vertices.extend(src.vertices.iter().map(|v| egui::epaint::Vertex { pos: at(v.pos + shift, word.pos.y), uv: egui::pos2(v.uv.x * scale.x, v.uv.y * scale.y), color: tint }));
            mesh.indices.extend(src.indices.iter().map(|i| base + i));
        }
    }
    mesh
}

/// The jolt a glitch line takes around a word landing. `tall` false: the line flattens (to `sy`) and its strips smear
/// sideways like a fast blur; `tall` true: the letters stretch up and smear up and down. Both as in the reference.
#[allow(clippy::too_many_arguments)]
fn glitch_hit(ui: &egui::Ui, placed: &[Placed], ink: Color32, size: f32, sy: f32, tall: bool, smears: f32, only_row: Option<f32>, seed: u32) {
    let painter = ui.painter();
    let mut rows: Vec<f32> = placed.iter().map(|w| w.pos.y).collect();
    rows.dedup_by(|a, b| (*a - *b).abs() < 1.);
    let height = placed.first().map_or(size, |w| w.galley.size().y);
    for (r, &top) in rows.iter().enumerate() {
        let words: Vec<Placed> = placed.iter().filter(|w| (w.pos.y - top).abs() < 1.).map(|w| Placed { galley: w.galley.clone(), pos: w.pos, time: w.time }).collect();
        if only_row.is_some_and(|y| (y - top).abs() > 1.) {
            for word in &words {
                shadow(painter, word, 1.);
                painter.galley_with_override_text_color(word.pos, word.galley.clone(), ink);
            }
            continue;
        }
        let mid = top + height * 0.55;
        let mesh = text_mesh(ui, &words, ink, |p, _| egui::pos2(p.x, mid + (p.y - mid) * sy));
        let left = words.iter().map(|w| w.pos.x).fold(f32::MAX, f32::min) - size * 3.;
        let right = words.iter().map(|w| w.pos.x + w.galley.size().x).fold(f32::MIN, f32::max) + size * 3.;
        let draw = |clip: &egui::Painter, d: egui::Vec2, tint: Color32| {
            let mut m = mesh.clone();
            m.translate(d);
            m.vertices.iter_mut().for_each(|v| v.color = tint);
            clip.add(egui::Shape::mesh(m));
        };
        let salt = r as u32 * 31;
        if tall {
            // Stretched up and blurred along its height, each strip a little out of line.
            let clip = painter.with_clip_rect(egui::Rect::from_min_max(egui::pos2(left, mid - height), egui::pos2(right, mid + height)));
            // Pulled out along its height, copies adding up into upright streaks.
            let n = 4;
            for j in 1..=n {
                let d = size * 0.025 * j as f32;
                draw(&clip, egui::vec2(0., -d), alpha(ink, 0.18));
                draw(&clip, egui::vec2(0., d), alpha(ink, 0.18));
            }
            draw(&clip, egui::Vec2::ZERO, ink);
            continue;
        }
        // Cut into strips across and word by word along: the words already there mostly smear sideways, the newest
        // mostly stays readable, and the rest just slips a little, as in the clip.
        let bands = 4;
        for b in 0..bands {
            let y0 = mid + (top + height * b as f32 / bands as f32 - mid) * sy;
            let y1 = mid + (top + height * (b + 1) as f32 / bands as f32 - mid) * sy;
            for (c, word) in words.iter().enumerate() {
                let newest = c + 1 == words.len();
                let x0 = if c == 0 { left } else { word.pos.x - size * 0.12 };
                let x1 = if newest { right } else { words[c + 1].pos.x - size * 0.12 };
                let clip = painter.with_clip_rect(egui::Rect::from_min_max(egui::pos2(x0, y0), egui::pos2(x1, y1 + 0.5)));
                let cell = salt + b * 17 + c as u32;
                let roll = rnd(seed, cell);
                if roll < if newest { smears * 0.35 } else { smears * 1.3 } {
                    // A smear: the piece pulled out sideways, many copies adding up, so each line of the letters becomes
                    // a bright streak as strong as the ink across it (the clip's striped look).
                    let length = size * (0.9 + 0.8 * rnd(seed, cell + 13));
                    let n = 16;
                    for j in 0..n {
                        draw(&clip, egui::vec2(length * (j as f32 / (n - 1) as f32 - 0.6), 0.), alpha(ink, 0.3));
                    }
                } else {
                    draw(&clip, egui::vec2((roll - 0.78) * size * 0.3, 0.), ink);
                }
            }
        }
    }
}

/// A finished glitch line leaving, frame for frame like the reference (`t` 0..1 over its five frames): first the
/// block flattens a little and smears in strips, then each row is a thick bright bar a little wider than the row;
/// the bars thin, drift together and toward the middle, fade, and end as one faint short bar where the next line's
/// first word comes out.
fn paint_glitch_exit(ui: &egui::Ui, placed: &[Placed], ink: Color32, size: f32, t: f32, seed: u32) {
    if placed.is_empty() {
        return;
    }
    if t < 0.2 {
        glitch_hit(ui, placed, ink, size, 0.88, false, 0.35, None, seed);
        return;
    }
    // Measured off the clip, one row per frame from its second exit frame: (t, bar start and end as a share of the
    // row, bar thickness for the font size, how far the rows have drawn together, opacity).
    const KEYS: [(f32, f32, f32, f32, f32, f32); 5] =
        [(0.2, 0.06, 0.96, 0.7, 0.15, 1.), (0.4, 0.10, 0.86, 0.52, 0.36, 0.85), (0.6, 0.11, 0.86, 0.48, 0.36, 0.8), (0.8, 0.35, 0.70, 0.36, 1., 0.4), (1., 0.35, 0.70, 0.34, 1., 0.)];
    let k = KEYS.windows(2).find(|k| t <= k[1].0).unwrap_or(&KEYS[3..5]);
    let f = ((t - k[0].0) / (k[1].0 - k[0].0)).clamp(0., 1.);
    let mix = |a: f32, b: f32| a + (b - a) * f;
    let (start, end, thick, together, fade) = (mix(k[0].1, k[1].1), mix(k[0].2, k[1].2), mix(k[0].3, k[1].3), mix(k[0].4, k[1].4), mix(k[0].5, k[1].5));
    // The bars are the rows themselves, pressed flat and smeared sideways, which is what the clip's bars are.
    let height = placed[0].galley.size().y;
    let mut rows: Vec<(f32, f32, f32)> = Vec::new(); // (top, left, right)
    for w in placed {
        match rows.iter_mut().find(|r| (r.0 - w.pos.y).abs() < 1.) {
            Some(r) => r.2 = r.2.max(w.pos.x + w.galley.size().x),
            None => rows.push((w.pos.y, w.pos.x, w.pos.x + w.galley.size().x)),
        }
    }
    let middle = |top: f32| top + height * 0.55;
    let mid = (middle(rows[0].0) + middle(rows[rows.len() - 1].0)) / 2.;
    let painter = ui.painter();
    for &(top, l, r) in &rows {
        let row: Vec<Placed> = placed.iter().filter(|w| (w.pos.y - top).abs() < 1.).map(|w| Placed { galley: w.galley.clone(), pos: w.pos, time: w.time }).collect();
        let rw = r - l;
        let smear = size * 1.8;
        let (l2, r2) = (l + start * rw, (l + end * rw - smear).max(l + start * rw + 1.));
        let (m0, m1) = (middle(top), mid + (middle(top) - mid) * (1. - together));
        // The letters' ink spans about 0.8 of the font size; pressed to the bar's thickness.
        let sy = thick / 0.8;
        let mesh = text_mesh(ui, &row, Color32::WHITE, |q, _| egui::pos2(l2 + (q.x - l) / rw.max(1.) * (r2 - l2), m1 + (q.y - m0) * sy));
        let n = 40;
        for j in 0..n {
            let mut m = mesh.clone();
            m.translate(egui::vec2(smear * j as f32 / (n - 1) as f32, if j % 2 == 0 { 0.5 } else { -0.5 }));
            m.vertices.iter_mut().for_each(|v| v.color = alpha(ink, fade * 0.16));
            painter.add(egui::Shape::mesh(m));
        }
    }
}

/// Glitch on the fullscreen stage, timed like the reference clip: the line is centred on the words sung so far
/// (so it re-centres as it grows), each word pops in whole, most words land with a jolt of a few frames that starts
/// just before them, and the line collapses into light in the five frames before the next line's first word.
#[allow(clippy::too_many_arguments)]
pub fn paint_glitch_stage(ui: &egui::Ui, fx: &str, lines: &[Line], index: usize, now: f64, center: egui::Pos2, width: f32, size: f32, duration: f64) {
    let Some((look, variant)) = find(fx) else { return };
    let ink = color(look.variants[variant].2);
    let font = egui::FontId::new(size, serif_bold());
    let words = words_of(lines, index, duration);
    let next = lines.get(index + 1).and_then(|_| words_of(lines, index + 1, duration).first().map(|w| w.time));
    let frame = (now / FRAME) as u32;
    let lay = |shown: &[Word]| {
        let used = place(ui, shown, &font, width, true, egui::Pos2::ZERO).1;
        place(ui, shown, &font, width, true, egui::pos2(center.x, center.y - used.y / 2.)).0
    };
    if let Some(next) = next
        && now >= next - GLITCH_EXIT
    {
        if now < next {
            paint_glitch_exit(ui, &lay(&words), ink, size, ((now - (next - GLITCH_EXIT)) / GLITCH_EXIT) as f32, frame);
        }
        ui.ctx().request_repaint();
        return;
    }
    let shown: Vec<Word> = words.iter().filter(|w| now >= w.time).cloned().collect();
    let placed = lay(&shown);
    // The jolt: from two frames before a word to one frame after; a line's first word comes out of the last collapse
    // instead, and about one word in five lands clean.
    let hit = words.iter().skip(1).find(|w| now >= w.time - 2. * FRAME && now < w.time + FRAME);
    let soon = words.iter().any(|w| w.time > now && w.time - now < 0.5) || next.is_some_and(|n| n - now < 0.5);
    if soon || hit.is_some() {
        ui.ctx().request_repaint();
    }
    if let Some(w) = hit
        && !placed.is_empty()
    {
        // As in the clip: a word that opens a new row stretches the line tall; the others mostly flatten it, and
        // about one in five lands clean.
        let upto: Vec<Word> = words.iter().filter(|x| x.time <= w.time).cloned().collect();
        let with = lay(&upto);
        let new_row = with.last().is_some_and(|last| with.iter().filter(|p| (p.pos.y - last.pos.y).abs() < 1.).count() == 1 && with.len() > 1);
        if new_row {
            glitch_hit(ui, &placed, ink, size, 1.3, true, 0., placed.first().map(|p| p.pos.y), frame);
            return;
        }
        if rnd((w.time * 1000.) as u32, 3) < 0.8 {
            // Only the row the word lands in.
            glitch_hit(ui, &placed, ink, size, 0.9, false, 0.6, with.last().map(|p| p.pos.y), frame);
            return;
        }
    }
    let painter = ui.painter();
    for word in &placed {
        shadow(painter, word, 1.);
        painter.galley_with_override_text_color(word.pos, word.galley.clone(), ink);
    }
}

/// A developer check, not part of the app: renders the glitch stage frame by frame at 30 fps with the words and
/// timings of the reference clip, over `bg`, and saves each frame to `dir`, so it can be compared with the clip.
/// Started with ROY_FX_DUMP=<dir> (and ROY_FX_BG=<picture>, ROY_FX_AT="x,y,size").
pub fn dump_frames(dir: std::path::PathBuf) -> eframe::Result {
    struct Dump {
        dir: std::path::PathBuf,
        frame: u32,
        waiting: bool,
        lines: Vec<Line>,
        bg: Option<egui::TextureHandle>,
        at: (f32, f32, f32, f32),
    }
    impl eframe::App for Dump {
        fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
            if self.bg.is_none()
                && let Ok(path) = std::env::var("ROY_FX_BG")
                && let Ok(image) = image::open(path)
            {
                let image = image.into_rgba8();
                let size = [image.width() as usize, image.height() as usize];
                self.bg = Some(ctx.load_texture("bg", egui::ColorImage::from_rgba_unmultiplied(size, image.as_raw()), egui::TextureOptions::LINEAR));
            }
            let shots: Vec<_> = ctx.input(|i| i.raw.events.iter().filter_map(|e| if let egui::Event::Screenshot { image, .. } = e { Some(image.clone()) } else { None }).collect());
            for shot in shots {
                let rgba: Vec<u8> = shot.pixels.iter().flat_map(|c| c.to_array()).collect();
                if let Some(img) = image::RgbaImage::from_raw(shot.size[0] as u32, shot.size[1] as u32, rgba) {
                    let img = image::imageops::resize(&img, 960, 720, image::imageops::FilterType::Triangle);
                    let _ = img.save(self.dir.join(format!("{:04}.png", self.frame + 1)));
                }
                self.frame += 1;
                self.waiting = false;
            }
            if self.frame >= 130 {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }
            let now = self.frame as f64 * FRAME + 0.001;
            egui::CentralPanel::default().frame(egui::Frame::new().fill(Color32::BLACK)).show(ctx, |ui| {
                let rect = ui.max_rect();
                if let Some(bg) = &self.bg {
                    ui.painter().image(bg.id(), rect, egui::Rect::from_min_max(egui::pos2(0., 0.), egui::pos2(1., 1.)), Color32::WHITE);
                }
                let k = rect.width() / 960.;
                let (x, y, size, width) = self.at;
                let index = riff_core::lyrics::active(&self.lines, now, 0.).unwrap_or(0);
                paint_glitch_stage(ui, "lfx_glitch:white", &self.lines, index, now, rect.min + egui::vec2(x, y) * k, width * k, size * k, 10.);
            });
            if !self.waiting {
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
                self.waiting = true;
            }
            ctx.request_repaint();
        }
    }
    // The reference clip's words, at the frames they appear (frame 1 = 0 s).
    let line = |words: &[(&str, u32)]| {
        let words: Vec<Word> = words.iter().map(|(t, f)| Word { time: (*f as f64 - 1.) * FRAME, text: (*t).into(), end: None }).collect();
        Line { time: words[0].time, text: words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" "), words }
    };
    let lines = vec![
        line(&[("em", 1), ("cười", 10), ("nhẹ", 20), ("thôi", 30), ("nhưng", 37), ("tim", 46), ("thì", 51), ("drop", 56)]),
        line(&[("anh", 91), ("nhìn", 105), ("em", 115), ("lâu", 127), ("thêm", 142), ("chút", 157)]),
    ];
    let at: Vec<f32> = std::env::var("ROY_FX_AT").unwrap_or_else(|_| "182,358,20,210".into()).split(',').filter_map(|v| v.trim().parse().ok()).collect();
    let options = eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_inner_size([960., 720.]).with_resizable(false), ..Default::default() };
    eframe::run_native(
        "Glitch frames",
        options,
        Box::new(move |cc| {
            let mut fonts = egui::FontDefinitions::default();
            add_serif(&mut fonts);
            cc.egui_ctx.set_fonts(fonts);
            Ok(Box::new(Dump { dir, frame: 0, waiting: false, lines, bg: None, at: (at[0], at[1], at[2], at[3]) }))
        }),
    )
}

/// A soft shadow under light words, so they read over any background.
fn shadow(painter: &egui::Painter, word: &Placed, a: f32) {
    painter.galley_with_override_text_color(word.pos + egui::vec2(0., 2.), word.galley.clone(), Color32::from_black_alpha((150. * a) as u8));
}

/// Draws one line with an effect. `stage`: alone in the middle of the screen, words appearing as they are sung;
/// otherwise in the lyrics list, where the whole line shows and the sung words light up. Returns the space used.
#[allow(clippy::too_many_arguments)]
pub fn paint_line(ui: &egui::Ui, fx: &str, words: &[Word], now: f64, origin: egui::Pos2, width: f32, size: f32, stage: bool, center: bool, dim: Color32) -> egui::Vec2 {
    let Some((look, variant)) = find(fx) else { return egui::Vec2::ZERO };
    let ink = color(look.variants[variant].2);
    let motion = motion(look.id);
    let family = if motion == "lfx_glitch" { serif_bold() } else if motion == "lfx_rise" { serif() } else { egui::FontFamily::Name("bold".into()) };
    let font = egui::FontId::new(size, family);
    // On the stage, glitch shows only the words sung so far, so the line re-centres as it grows, like a subtitle.
    let shown: Vec<Word>;
    let words = if stage && motion == "lfx_glitch" {
        shown = words.iter().filter(|w| now >= w.time).cloned().collect();
        &shown[..]
    } else {
        words
    };
    let (placed, used) = place(ui, words, &font, width, center, origin);
    let painter = ui.painter();
    let mut busy = false;
    match motion {
        "lfx_glitch" => {
            // A word pops in whole the moment it is sung (the stage adds its jolts, see paint_glitch_stage).
            for word in &placed {
                let sung = now >= word.time;
                if stage && !sung {
                    continue;
                }
                shadow(painter, word, if sung { 1. } else { 0.5 });
                painter.galley_with_override_text_color(word.pos, word.galley.clone(), if sung { ink } else { dim });
            }
        }
        "lfx_rise" => {
            for word in &placed {
                let since = (now - word.time) as f32;
                let a = smooth(since / 0.38);
                if since < 0.38 && since > -0.1 {
                    busy = true;
                }
                if stage && a <= 0. {
                    continue;
                }
                let lift = (1. - a) * size * 0.45;
                let color = if stage { alpha(ink, a) } else { dim.lerp_to_gamma(ink, a) };
                let at = word.pos + egui::vec2(0., lift);
                shadow(painter, &Placed { galley: word.galley.clone(), pos: at, time: word.time }, a);
                painter.galley_with_override_text_color(at, word.galley.clone(), color);
            }
        }
        _ => {
            // Neon: the line waits dim; sung words light up with a halo that breathes.
            let t = ui.input(|i| i.time) as f32;
            busy = true;
            for (i, word) in placed.iter().enumerate() {
                let since = (now - word.time) as f32;
                if since < 0. {
                    painter.galley_with_override_text_color(word.pos, word.galley.clone(), if stage { alpha(ink, 0.32) } else { dim });
                    continue;
                }
                let flash = 1. - smooth(since / 0.5);
                let breathe = 0.75 + 0.25 * (t * 2.2 + i as f32 * 0.7).sin();
                for j in 0..8 {
                    let a = j as f32 / 8. * std::f32::consts::TAU;
                    let r = 2.2 + 2.5 * flash;
                    painter.galley_with_override_text_color(word.pos + egui::vec2(a.cos(), a.sin()) * r, word.galley.clone(), alpha(ink, (0.13 + 0.2 * flash) * breathe));
                }
                painter.galley_with_override_text_color(word.pos, word.galley.clone(), Color32::WHITE.lerp_to_gamma(ink, 0.35));
            }
        }
    }
    if busy || motion == "lfx_glow" {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(16));
    }
    used
}

/// The space a line takes with an effect, before drawing it (to centre it on the stage).
pub fn measure(ui: &egui::Ui, fx: &str, words: &[Word], width: f32, size: f32) -> egui::Vec2 {
    let family = if motion(fx) == "lfx_glitch" { serif_bold() } else if motion(fx) == "lfx_rise" { serif() } else { egui::FontFamily::Name("bold".into()) };
    place(ui, words, &egui::FontId::new(size, family), width, true, egui::Pos2::ZERO).1
}

/// Classic lyrics over a background: the line being sung large in the middle, lighting up word by word,
/// with the line before and the line after small and faint around it.
#[allow(clippy::too_many_arguments)]
pub fn paint_classic_stage(ui: &egui::Ui, lines: &[Line], index: usize, now: f64, center: egui::Pos2, width: f32, size: f32, duration: f64, centred: bool) {
    let words = words_of(lines, index, duration);
    let font = egui::FontId::new(size, egui::FontFamily::Name("bold".into()));
    let (_, used) = place(ui, &words, &font, width, centred, egui::Pos2::ZERO);
    let top = center.y - used.y / 2.;
    let (placed, _) = place(ui, &words, &font, width, centred, egui::pos2(center.x, top));
    let painter = ui.painter();
    for word in &placed {
        let lit = now >= word.time;
        shadow(painter, word, 1.);
        painter.galley_with_override_text_color(word.pos, word.galley.clone(), if lit { Color32::WHITE } else { Color32::from_gray(150) });
    }
    let small = egui::FontId::new(size * 0.52, egui::FontFamily::Proportional);
    for (at, line) in [(top - size * 1.3, index.checked_sub(1).and_then(|i| lines.get(i))), (top + used.y + size * 0.55, lines.get(index + 1))] {
        if let Some(line) = line {
            let galley = painter.layout(line.text.clone(), small.clone(), Color32::from_white_alpha(90), width);
            let x = if centred { center.x - galley.size().x / 2. } else { center.x };
            painter.galley(egui::pos2(x, at), galley, Color32::WHITE);
        }
    }
}

/// The next line, small and faint under the one being sung, so the listener knows what is coming.
pub fn paint_next_hint(ui: &egui::Ui, line: &Line, top: f32, x: f32, width: f32, size: f32, centred: bool) {
    let painter = ui.painter();
    let galley = painter.layout(line.text.clone(), egui::FontId::proportional(size * 0.5), Color32::from_white_alpha(80), width);
    let x = if centred { x - galley.size().x / 2. } else { x };
    painter.galley(egui::pos2(x, top), galley, Color32::WHITE);
}

/// A looping example for the shop and the picker: a short line sung over and over.
pub fn sample_words(t: f64) -> (Vec<Word>, f64) {
    let words = ["anh", "nhìn", "em", "lâu", "thêm", "chút"];
    let list = words.iter().enumerate().map(|(i, w)| Word { time: 0.35 + i as f64 * 0.42, text: (*w).into(), end: None }).collect();
    (list, t % 3.8)
}

/// A preview tile: the background with the sample line sung by the effect.
pub fn preview(ui: &mut egui::Ui, rect: egui::Rect, fx: &str, bg: &str, cover: Option<&str>, picture: Option<&str>, own: Spot) {
    // Everything stays inside the tile.
    let mut tile = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    tile.set_clip_rect(rect.intersect(ui.clip_rect()));
    let ui = &mut tile;
    let t = ui.input(|i| i.time);
    let scene = Scene { cover, picture, plain: Color32::from_rgb(0x17, 0x17, 0x1C), video: None, own };
    ui.painter().with_clip_rect(rect).rect_filled(rect, 10, scene.plain);
    let place = paint_background(ui, rect, bg, &scene, t as f32);
    let (words, now) = sample_words(t);
    let size = ((rect.height() * 0.17).clamp(11., 22.) * place.size).max(10.);
    let origin = egui::pos2(place.at.x, place.at.y - size * 0.66);
    if fx == CLASSIC {
        // Classic: the line lights up from left to right.
        let line: String = words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ");
        let sung = words.iter().filter(|w| now >= w.time).count();
        let font = egui::FontId::proportional(size);
        let mut job = egui::text::LayoutJob::default();
        for (i, w) in words.iter().enumerate() {
            let c = if i < sung { Color32::WHITE } else { Color32::from_gray(120) };
            job.append(&format!("{}{}", if i > 0 { " " } else { "" }, w.text), 0., egui::TextFormat::simple(font.clone(), c));
        }
        let _ = line;
        job.wrap.max_width = rect.width() - 20.;
        job.halign = egui::Align::Center;
        let galley = ui.painter().layout_job(job);
        ui.painter().galley(egui::pos2(rect.center().x, origin.y), galley, Color32::WHITE);
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(60));
    } else {
        paint_line(ui, fx, &words, now, origin, place.width.min(rect.width() - 20.), size, true, !place.left, Color32::from_gray(110));
    }
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
}

fn now_seconds() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// A bigger copy of a cover, for filling the screen.
fn big_cover(url: &str) -> String {
    if url.contains("googleusercontent.com") || url.contains("ggpht.com") {
        let slash = url.rfind('/').unwrap_or(0);
        let base = match url[slash..].rfind('=') {
            Some(at) => &url[..slash + at],
            None => url,
        };
        return format!("{base}=w1280-h1280-l90-rj");
    }
    url.replace("hqdefault", "maxresdefault")
}

impl App {
    /// The effect and background of the song playing.
    pub(super) fn lyric_look(&self) -> (String, String) {
        self.lyric_styles.of(self.player["track_id"].as_str())
    }

    /// Whether a look can be used: free, or bought in the shop.
    pub(super) fn lyric_owned(&self, look: &Look, variant: usize) -> bool {
        look.price == 0
            || self.social.shop.as_ref().and_then(|s| s["owned"].as_array()).is_some_and(|owned| {
                owned.iter().any(|o| o["item"] == look.id && o["variant"] == look.variants[variant].0)
            })
    }

    /// Keeps a change here and sends it to the account, so the other devices follow.
    pub(super) fn save_lyric_styles(&mut self) {
        self.lyric_styles.at = now_seconds().max(self.lyric_styles.at + 1);
        let value = serde_json::json!(self.lyric_styles);
        self.send("preferences", "settings.set", serde_json::json!({"lyric_style": value}));
        self.social.put_lyrics(value);
    }

    /// Takes the account's looks when another device changed them later; sends ours when they are newer.
    pub(super) fn lyric_styles_tick(&mut self) {
        if !self.native_preferences_loaded {
            return;
        }
        let Some(remote) = self.social.lyric_styles.take() else { return };
        let Ok(remote) = serde_json::from_value::<Styles>(remote) else { return };
        if remote.at > self.lyric_styles.at {
            self.lyric_styles = remote;
            self.send("preferences", "settings.set", serde_json::json!({"lyric_style": self.lyric_styles}));
        } else if remote.at < self.lyric_styles.at {
            self.social.put_lyrics(serde_json::json!(self.lyric_styles));
        }
    }

    /// The listener's own background picture, read once from disk.
    fn lyric_picture_uri(&mut self, ctx: &egui::Context) -> Option<String> {
        let path = self.library.settings.get("lyric_picture")?.as_str()?.to_owned();
        if let Some((known, uri)) = &self.lyric_picture
            && *known == path
        {
            return Some(uri.clone());
        }
        let bytes = std::fs::read(&path).ok()?;
        let name = std::path::Path::new(&path).file_name()?.to_string_lossy().replace(' ', "_");
        let uri = format!("bytes://lyric-picture/{}-{name}", bytes.len());
        ctx.include_bytes(uri.clone(), bytes);
        self.lyric_picture = Some((path, uri.clone()));
        Some(uri)
    }

    fn choose_lyric_picture(&mut self) -> bool {
        let Some(path) = rfd::FileDialog::new().add_filter("Pictures", &["jpg", "jpeg", "png", "webp"]).pick_file() else {
            return false;
        };
        self.library.settings.insert("lyric_picture".into(), serde_json::json!(path.to_string_lossy()));
        self.send("preferences", "settings.set", serde_json::json!({"lyric_picture": path.to_string_lossy()}));
        true
    }

    /// Opens the Lyrics style window for the song playing (or for every song when nothing plays).
    pub(super) fn open_lyric_style(&mut self) {
        let song = self.current_track().map(|t| (t.id.clone(), t.title.clone()));
        self.lyric_style_all = song.is_none();
        self.lyric_style_open = Some(song);
        self.social.refresh_shop();
    }

    fn apply_look(&mut self, effect: bool, value: String, song: Option<&str>) {
        match song.filter(|_| !self.lyric_style_all) {
            Some(id) => {
                let pick = self.lyric_styles.songs.entry(id.to_owned()).or_default();
                if effect { pick.fx = value } else { pick.bg = value }
            }
            None => {
                if effect { self.lyric_styles.fx = value } else { self.lyric_styles.bg = value }
            }
        }
        self.save_lyric_styles();
    }

    /// The effects and backgrounds as tiles that play a little example; a tile not bought yet leads to the shop.
    pub(super) fn lyric_pickers(&mut self, ui: &mut egui::Ui, song: Option<&str>) {
        let scoped = song.filter(|_| !self.lyric_style_all);
        let (fx, bg) = self.lyric_styles.of(scoped);
        let cover = self.current_track().and_then(|t| t.cover).map(|c| big_cover(&c));
        let picture = self.lyric_picture_uri(ui.ctx());
        for (effect, title, hint) in [
            (true, tr("Effect"), tr("How the words appear. Works in the side panel too.")),
            (false, tr("Background"), tr("Behind fullscreen lyrics. Pictures fill the screen without stretching.")),
        ] {
            ui.label(RichText::new(title).size(17.).strong());
            ui.label(RichText::new(hint).small().color(crate::skins::muted()));
            ui.add_space(6.);
            // With their own picture behind the lyrics, the listener places the words first, above the other choices.
            if !effect && find(&bg).is_some_and(|(l, _)| l.id == "lbg_picture") && picture.is_some() {
                self.picture_spot_editor(ui, &fx, &bg, picture.as_deref(), scoped);
                ui.add_space(12.);
            }
            // Rows of tiles, tops lined up (tiles with colour dots are taller than those without).
            let per_row = ((ui.available_width() + 12.) / (176. + 12.)).floor().max(1.) as usize;
            let list: Vec<&'static Look> = if effect { EFFECTS.iter().chain(super::video_bg::effects()).collect() } else { BACKGROUNDS.iter().chain(super::video_bg::looks()).collect() };
            for row in list.chunks(per_row) {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.;
                    for &look in row {
                        self.look_tile(ui, look, effect, if effect { &fx } else { &bg }, if effect { &bg } else { &fx }, scoped, cover.as_deref(), picture.as_deref());
                    }
                });
                ui.add_space(10.);
            }
            ui.add_space(12.);
        }
    }

    /// Where the words sit on the listener's own picture: drag them on a small copy of the screen, pick the side and
    /// the size. Saved to the account (once the mouse is let go), so every computer puts them in the same place.
    fn picture_spot_editor(&mut self, ui: &mut egui::Ui, fx: &str, bg: &str, picture: Option<&str>, song: Option<&str>) {
        ui.add_space(4.);
        ui.label(RichText::new(tr("Lyrics position")).size(15.).strong());
        let hint = if song.is_some() { tr("Drag the words to where they should sit on your picture, for this song only.") } else { tr("Drag the words to where they should sit on your picture.") };
        ui.label(RichText::new(hint).small().color(crate::skins::muted()));
        ui.add_space(6.);
        let mine = match song {
            Some(id) => self.lyric_styles.songs.get(id).and_then(|p| p.spot),
            None => self.lyric_styles.spot,
        };
        let shown = self.lyric_styles.picture_spot(song);
        // A narrower block than the usual middle, so it can be dragged sideways at once.
        let mut spot = mine.unwrap_or(super::video_bg::SpotData { x: shown.x, y: shown.y, width: shown.width.min(0.5), left: shown.left, size: shown.size });
        let before = spot;
        let width = ui.available_width().min(520.);
        let (rect, response) = ui.allocate_exact_size(egui::vec2(width, width * 9. / 16.), egui::Sense::click_and_drag());
        preview(ui, rect, fx, bg, None, picture, Spot { x: spot.x, y: spot.y, width: spot.width, left: spot.left, size: spot.size, focus: 0.5 });
        if let Some(p) = response.interact_pointer_pos().filter(|_| response.dragged() || response.clicked()) {
            let at = (p - rect.min) / rect.size();
            // The pointer holds the middle of the block; a left-aligned block is stored by its left edge.
            spot.x = if spot.left { (at.x - spot.width / 2.).clamp(0., 1. - spot.width) } else { at.x.clamp(spot.width / 2., 1. - spot.width / 2.) };
            spot.y = at.y.clamp(0.1, 0.9);
        }
        ui.painter().rect_stroke(rect, 10, egui::Stroke::new(1_f32, crate::skins::muted()), egui::StrokeKind::Inside);
        let response = response.on_hover_cursor(egui::CursorIcon::Grab);
        ui.add_space(6.);
        ui.horizontal(|ui| {
            for (left, label) in [(true, tr("Left")), (false, tr("Centre"))] {
                if Self::filter_chip(ui, label, spot.left == left).clicked() && spot.left != left {
                    // Keep the block where it is on screen when it changes side.
                    spot.x = if left { spot.x - spot.width / 2. } else { spot.x + spot.width / 2. };
                    spot.left = left;
                }
            }
            ui.add_space(8.);
            ui.label(tr("Width"));
            ui.add(egui::Slider::new(&mut spot.width, 0.25..=0.9).show_value(false));
            ui.label(tr("Size"));
            ui.add(egui::Slider::new(&mut spot.size, 0.6..=1.6).show_value(false));
            if mine.is_some() && ui.link(tr("Reset")).clicked() {
                match song {
                    Some(id) => {
                        if let Some(p) = self.lyric_styles.songs.get_mut(id) {
                            p.spot = None;
                        }
                    }
                    None => self.lyric_styles.spot = None,
                }
                self.save_lyric_styles();
                return;
            }
        });
        spot.x = if spot.left { spot.x.clamp(0., 1. - spot.width) } else { spot.x.clamp(spot.width / 2., 1. - spot.width / 2.) };
        let dirty = ui.id().with("lyric-spot-dirty");
        if spot != before {
            match song {
                Some(id) => self.lyric_styles.songs.entry(id.to_owned()).or_default().spot = Some(spot),
                None => self.lyric_styles.spot = Some(spot),
            }
            ui.data_mut(|d| d.insert_temp(dirty, true));
        }
        // Sent once the mouse is let go, not on every frame of a drag.
        if !response.dragged() && !ui.input(|i| i.pointer.any_down()) && ui.data_mut(|d| d.remove_temp::<bool>(dirty)).unwrap_or(false) {
            self.save_lyric_styles();
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn look_tile(&mut self, ui: &mut egui::Ui, look: &'static Look, effect: bool, current: &str, other: &str, song: Option<&str>, cover: Option<&str>, picture: Option<&str>) {
        let in_use = find(current).filter(|(l, _)| l.id == look.id).map(|(_, v)| v);
        let memory = ui.id().with(("look-variant", look.id));
        let first_owned = (0..look.variants.len()).find(|&v| self.lyric_owned(look, v));
        let shown = ui.data(|d| d.get_temp::<usize>(memory)).or(in_use).or(first_owned).unwrap_or(0).min(look.variants.len() - 1);
        let owned = self.lyric_owned(look, shown);
        let pick = choice(look, shown);
        ui.allocate_ui_with_layout(egui::vec2(176., 0.), egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.set_width(176.);
            let (rect, response) = ui.allocate_exact_size(egui::vec2(176., 99.), egui::Sense::click());
            let (fx, bg) = if effect { (pick.clone(), other.to_owned()) } else { (other.to_owned(), pick.clone()) };
            // An effect is shown on a calm background, and a background with the effect in use.
            let shown_bg = if effect && bg == PLAIN { "lbg_city:mono".to_owned() } else { bg };
            preview(ui, rect, &fx, &shown_bg, cover, picture, self.lyric_styles.picture_spot(song));
            let ring = if in_use == Some(shown) {
                egui::Stroke::new(2.5_f32, crate::skins::accent())
            } else if response.hovered() {
                egui::Stroke::new(1.5_f32, crate::skins::overlay(110))
            } else {
                egui::Stroke::new(1.0_f32, crate::skins::overlay(30))
            };
            ui.painter().rect_stroke(rect, 10, ring, egui::StrokeKind::Outside);
            if !owned {
                let badge = egui::Rect::from_min_size(rect.right_top() + egui::vec2(-86., 6.), egui::vec2(80., 22.));
                ui.painter().rect_filled(badge, 11, Color32::from_black_alpha(190));
                ui.painter().text(badge.center(), egui::Align2::CENTER_CENTER, format!("{} Orbs", look.price), egui::FontId::proportional(12.), Color32::WHITE);
            }
            ui.add_space(4.);
            ui.horizontal(|ui| {
                ui.label(RichText::new(look.name).strong());
                let status = if in_use == Some(shown) {
                    RichText::new(tr("In use")).small().color(crate::skins::accent())
                } else if look.price == 0 {
                    RichText::new(tr("Free")).small().color(crate::skins::muted())
                } else if owned {
                    RichText::new(tr("Yours")).small().color(crate::skins::muted())
                } else {
                    RichText::new(tr("In the shop")).small().color(crate::skins::muted())
                };
                ui.label(status);
            });
            if look.variants.len() > 1 {
                ui.horizontal(|ui| {
                    for (i, v) in look.variants.iter().enumerate() {
                        let (dot, hit) = ui.allocate_exact_size(egui::vec2(18., 18.), egui::Sense::click());
                        ui.painter().circle_filled(dot.center(), 7.5, color(v.2));
                        if i == shown {
                            ui.painter().circle_stroke(dot.center(), 9., egui::Stroke::new(2., crate::skins::text()));
                        } else if self.lyric_owned(look, i) {
                            ui.painter().circle_stroke(dot.center(), 9., egui::Stroke::new(1.5, crate::skins::accent()));
                        }
                        if hit.on_hover_text(v.1).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                            ui.data_mut(|d| d.insert_temp(memory, i));
                        }
                    }
                });
            }
            if response.on_hover_text(tr_dyn(look.note)).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                if !owned {
                    self.shop_tab = if effect { "lyric_fx".into() } else { "lyric_bg".into() };
                    self.open_shop();
                } else if look.id == "lbg_picture" && (picture.is_none() || in_use == Some(shown)) {
                    // A picture to choose first, or a different one when it is already in use.
                    if self.choose_lyric_picture() {
                        self.apply_look(effect, pick, song);
                    }
                } else {
                    self.apply_look(effect, pick, song);
                }
            }
        });
    }

    /// The Lyrics style window: the effect and background for the song playing, or for every song.
    pub(super) fn lyric_style_dialog(&mut self, ctx: &egui::Context) {
        let Some(song) = self.lyric_style_open.clone() else { return };
        let top = if self.fullscreen_lyrics { 0. } else { self.dialog_top() };
        let screen = ctx.content_rect();
        let width = (screen.width() - 120.).clamp(420., 600.);
        let height = (screen.height() - top - 170.).clamp(300., 720.);
        let mut close = Self::dialog(ctx, top, "lyric-style", true, |ui| {
            ui.set_width(width);
            ui.horizontal(|ui| {
                ui.label(RichText::new(tr("Lyrics style")).size(24.).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(egui::Button::new(RichText::new(tr("Done")).strong()).corner_radius(14)).clicked() {
                        self.lyric_style_open = None;
                    }
                });
            });
            if let Some((id, title)) = &song {
                ui.add_space(4.);
                ui.horizontal(|ui| {
                    if Self::filter_chip(ui, &trf("Only “{}”", &[&(title.chars().take(28).collect::<String>())]), !self.lyric_style_all).clicked() {
                        self.lyric_style_all = false;
                    }
                    if Self::filter_chip(ui, tr("Every song"), self.lyric_style_all).clicked() {
                        self.lyric_style_all = true;
                    }
                    if !self.lyric_style_all && self.lyric_styles.songs.contains_key(id) && ui.link(tr("Use the usual look")).clicked() {
                        self.lyric_styles.songs.remove(id);
                        self.save_lyric_styles();
                    }
                });
            }
            ui.add_space(8.);
            egui::ScrollArea::vertical().max_height(height).auto_shrink([false, true]).show(ui, |ui| {
                let id = song.as_ref().map(|(id, _)| id.clone());
                self.lyric_pickers(ui, id.as_deref());
            });
        });
        // With the shop open on top, Escape belongs to the shop.
        if self.lyric_style_open.is_none() || self.shop_open {
            close = false;
        }
        if close {
            self.lyric_style_open = None;
        }
    }

    /// Where the song is now, as the lyrics see it: the player's position moved on by the time since it was read.
    fn lyric_now(&self, ctx: &egui::Context) -> (f64, Option<usize>) {
        let playing = self.player["playing"] == true && self.player["buffering"] != true;
        let duration = self.player["duration"].as_f64().unwrap_or_default();
        let mut now = self.player["position"].as_f64().unwrap_or_default();
        if playing {
            let speed = self.player["effects"]["speed"].as_f64().unwrap_or(1.);
            now += self.player_sample_at.elapsed().as_secs_f64().min(0.16) * speed;
            if duration > 0. {
                now = now.min(duration);
            }
            ctx.request_repaint_after(std::time::Duration::from_millis(16));
        }
        let index = riff_core::lyrics::active(&self.lyric_lines, now, self.lyric_offset);
        (now + self.lyric_offset, index)
    }

    /// Fullscreen lyrics with a look: the background fills the window, the line being sung takes the middle,
    /// and the controls fade away while the pointer rests.
    pub(super) fn lyrics_stage(&mut self, ctx: &egui::Context, fx: String, bg: String) {
        self.request_word_timings();
        let track = self.current_track();
        let cover = track.as_ref().and_then(|t| t.cover.as_deref()).map(big_cover);
        let picture = self.lyric_picture_uri(ctx);
        let tint = track.as_ref().and_then(|t| t.cover.as_deref()).and_then(|c| self.cover_glow(ctx, c)).unwrap_or(crate::skins::shade(0x1F));
        let plain = crate::skins::shade(15).lerp_to_gamma(tint, 0.18);
        let (now, index) = self.lyric_now(ctx);
        let duration = self.player["duration"].as_f64().unwrap_or_default();
        let playing = self.player["playing"] == true;
        if ctx.input(|i| i.pointer.delta().length() > 0.5 || i.pointer.any_pressed() || !i.events.is_empty() && i.events.iter().any(|e| matches!(e, egui::Event::Key { .. })))
            || self.lyric_style_open.is_some()
        {
            self.stage_moved = Instant::now();
        }
        let awake = self.stage_moved.elapsed() < Duration::from_secs(3) || !playing;
        // A moving background plays only for an account that owns it (each account buys its own), downloaded into
        // that account's folder the first time; until the shop has answered, the plain stage stands in.
        let mut clip = bg.split_once(':').map(|(id, _)| id).filter(|id| id.starts_with("lbg_vid_")).and_then(super::video_bg::clip);
        if clip.is_some() && self.social.shop.is_none() {
            self.social.want_shop();
        }
        let bg = match find(&bg) {
            Some((look, v)) if clip.is_some() && !self.lyric_owned(look, v) => {
                clip = None;
                PLAIN.to_owned()
            }
            _ => bg,
        };
        let fetch = clip.map(super::video_bg::video);
        if let (Some(clip), Some(super::video_bg::Fetch::Ready(path))) = (clip, &fetch)
            && self.video_bg.as_ref().is_none_or(|p| p.name != clip.id)
        {
            self.video_bg = super::video_bg::Player::start(clip, path);
        }
        let video = match (clip, self.video_bg.as_mut().filter(|p| clip.is_some_and(|c| c.id == p.name))) {
            (Some(clip), Some(player)) => player.texture(ctx, clip).map(|t| egui::load::SizedTexture::from_handle(t)),
            _ => None,
        };
        egui::CentralPanel::default().frame(egui::Frame::new().fill(Color32::BLACK)).show(ctx, |ui| {
            let rect = ui.max_rect();
            let t = ui.input(|i| i.time) as f32;
            let place = paint_background(ui, rect, &bg, &Scene { cover: cover.as_deref(), picture: picture.as_deref(), plain, video, own: self.lyric_styles.picture_spot(self.player["track_id"].as_str()) }, t);
            // The first time a bought background is used, its clip comes down; its still shows meanwhile.
            let status = match &fetch {
                Some(super::video_bg::Fetch::Loading(done)) => Some(trf("Downloading background… {}%", &[&((done * 100.) as u32)])),
                Some(super::video_bg::Fetch::Failed(why)) => Some(why.clone()),
                _ => None,
            };
            if let Some(status) = status {
                ui.ctx().request_repaint_after(Duration::from_millis(250));
                let at = rect.left_bottom() + egui::vec2(24., -24.);
                let galley = ui.painter().layout_no_wrap(status, egui::FontId::proportional(13.), Color32::WHITE);
                let pill = egui::Rect::from_min_size(at - egui::vec2(0., galley.size().y + 12.), galley.size() + egui::vec2(24., 12.));
                ui.painter().rect_filled(pill, 12, Color32::from_black_alpha(170));
                ui.painter().galley(pill.min + egui::vec2(12., 6.), galley, Color32::WHITE);
            }
            let show = ui.ctx().animate_bool_with_time(ui.id().with("stage-controls"), awake, 0.35);
            if show < 0.02 {
                ui.ctx().set_cursor_icon(egui::CursorIcon::None);
            }
            // Where the background leaves room for the words: its spot, mapped onto this window.
            let width = place.width.min(1040.);
            let size = ((rect.height() * 0.05).clamp(26., 56.) * place.size).max(18.);
            // Glitch is always centred (in the background's column), so a new line comes out where the last collapsed.
            let glitch_left = place.left && motion(&fx) == "lfx_glitch";
            let center = if glitch_left { place.at + egui::vec2(width / 2., 0.) } else { place.at };
            let centred = !place.left || glitch_left;
            if !self.lyric_lines.is_empty() {
                if let Some(i) = index {
                    if fx == CLASSIC {
                        paint_classic_stage(ui, &self.lyric_lines, i, now, center, width, size, duration, centred);
                    } else {
                        if motion(&fx) == "lfx_glitch" {
                            paint_glitch_stage(ui, &fx, &self.lyric_lines, i, now, center, width, size, duration);
                        } else {
                            let words = words_of(&self.lyric_lines, i, duration);
                            // Centred on the words, never jumping up when a second row lights up.
                            let used = measure(ui, &fx, &words, width, size);
                            let top = center.y - used.y / 2.;
                            paint_line(ui, &fx, &words, now, egui::pos2(center.x, top), width, size, true, centred, Color32::from_gray(120));
                            if let Some(next) = self.lyric_lines.get(i + 1) {
                                paint_next_hint(ui, next, top + used.y + size * 0.6, center.x, width, size, centred);
                            }
                        }
                    }
                } else if let Some(first) = self.lyric_lines.first() {
                    // Before the singing starts: the first line waits, faint.
                    paint_next_hint(ui, first, center.y, center.x, width, size * 1.4, centred);
                }
            } else if !self.lyric_text.is_empty() {
                let column = egui::Rect::from_center_size(rect.center(), egui::vec2(width.min(760.), rect.height() * 0.7));
                ui.scope_builder(egui::UiBuilder::new().max_rect(column), |ui| {
                    egui::ScrollArea::vertical().id_salt("stage-plain-lyrics").show(ui, |ui| {
                        ui.label(RichText::new(&self.lyric_text).size(22.).color(Color32::WHITE));
                    });
                });
            }
            if show < 0.02 {
                return;
            }
            // The controls: a top-right row, and the song with its transport along the bottom.
            ui.set_opacity(show);
            let bar = egui::Rect::from_min_size(rect.right_top() + egui::vec2(-360., 20.), egui::vec2(336., 40.));
            ui.scope_builder(egui::UiBuilder::new().max_rect(bar).layout(egui::Layout::right_to_left(egui::Align::Center)), |ui| {
                ui.visuals_mut().override_text_color = Some(Color32::WHITE);
                if Self::icon_button(ui, "×", tr("Exit fullscreen lyrics (Esc)"), false).clicked() {
                    self.show_fullscreen_lyrics(ui.ctx(), false);
                }
                if Self::filter_chip(ui, tr("Style"), false).on_hover_text(tr("Effect and background for this song or every song")).clicked() {
                    self.open_lyric_style();
                }
            });
            // Under the words when they sit to one side, so the controls never cover the picture's subject.
            let column = if place.left { (place.at.x + width / 2.).min(rect.right() - 300.).max(rect.left() + 300.) } else { rect.center().x };
            let bottom = egui::Rect::from_center_size(egui::pos2(column, rect.bottom() - 92.), egui::vec2(560., 150.));
            ui.scope_builder(egui::UiBuilder::new().max_rect(bottom).layout(egui::Layout::top_down(egui::Align::Center)), |ui| {
                ui.visuals_mut().override_text_color = Some(Color32::WHITE);
                if let Some(track) = &track {
                    ui.add(egui::Label::new(RichText::new(format!("{}  ·  {}", track.title, track.artist)).size(15.).color(Color32::from_white_alpha(200))).truncate());
                }
                let accent = ui.visuals().selection;
                self.transport(ui, 560., accent.bg_fill, accent.stroke.color);
                self.timeline(ui, 560.);
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn looks_resolve_and_songs_fall_back_to_the_default() {
        assert!(find(CLASSIC).is_some() && find(PLAIN).is_some());
        assert!(find("lfx_glitch:ice").is_some());
        assert!(find("lfx_glitch:nope").is_none() && find("nothing").is_none());
        let mut styles = Styles { fx: "lfx_glitch:white".into(), bg: "lbg_city:mono".into(), ..Default::default() };
        styles.songs.insert("a".into(), Pick { fx: "lfx_rise:gold".into(), bg: String::new(), spot: None });
        assert_eq!(styles.of(Some("a")), ("lfx_rise:gold".into(), "lbg_city:mono".into()));
        assert_eq!(styles.of(Some("b")), ("lfx_glitch:white".into(), "lbg_city:mono".into()));
        // Something unknown (an item from a newer version) shows as the free default.
        assert_eq!(Styles { fx: "lfx_future:x".into(), ..Default::default() }.of(None), (CLASSIC.into(), PLAIN.into()));
        // The words' place on the listener's picture: the middle until moved; a reset is sent as null, not left out.
        assert_eq!(Styles::default().picture_spot(None), MIDDLE);
        assert_eq!(serde_json::to_value(Styles::default()).unwrap()["spot"], serde_json::Value::Null);
        let moved: Styles = serde_json::from_value(serde_json::json!({"spot": {"x": 0.1, "y": 0.7, "width": 0.4, "left": true, "size": 1.2}})).unwrap();
        assert!(moved.picture_spot(None).left && moved.picture_spot(None).y == 0.7);
        // A song's own place wins over the usual one; other songs keep the usual one.
        let mut own = moved.clone();
        own.songs.insert("a".into(), Pick { spot: Some(super::super::video_bg::SpotData { x: 0.5, y: 0.2, width: 0.5, left: false, size: 1. }), ..Default::default() });
        assert_eq!(own.picture_spot(Some("a")).y, 0.2);
        assert_eq!(own.picture_spot(Some("b")).y, 0.7);
        // Every paid look has a price and every id is unique.
        let mut ids: Vec<_> = EFFECTS.iter().chain(BACKGROUNDS).map(|l| l.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), EFFECTS.len() + BACKGROUNDS.len());
    }

    #[test]
    fn glitch_survives_a_line_without_words() {
        // Lyrics often mark a musical break with an empty timed line.
        let lines = riff_core::lyrics::parse("[00:01.00]first line
[00:04.00]
[00:08.00]next line");
        assert_eq!(lines.len(), 3);
        let ctx = egui::Context::default();
        let mut fonts = egui::FontDefinitions::default();
        let serif = fonts.families[&egui::FontFamily::Proportional].clone();
        fonts.families.insert(serif_bold(), serif);
        ctx.set_fonts(fonts);
        for step in 0..100 {
            let now = step as f64 * 0.1;
            let Some(index) = riff_core::lyrics::active(&lines, now, 0.) else { continue };
            let _ = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| paint_glitch_stage(ui, "lfx_glitch:white", &lines, index, now, egui::pos2(300., 300.), 400., 30., 12.));
            });
        }
    }

    #[test]
    fn the_server_sells_every_paid_look_at_the_same_price() {
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/accounts/shop_catalog.mjs")).unwrap();
        let list = &text[text.find('[').unwrap()..=text.rfind(']').unwrap()];
        let shop: Vec<serde_json::Value> = serde_json::from_str(list).unwrap();
        for look in EFFECTS.iter().chain(BACKGROUNDS) {
            let sold = shop.iter().find(|i| i["id"] == look.id);
            if look.price == 0 {
                assert!(sold.is_none(), "{} is free", look.id);
                continue;
            }
            let sold = sold.unwrap_or_else(|| panic!("{} is not in the shop", look.id));
            assert_eq!(sold["price"], look.price, "{}", look.id);
            let variants: Vec<&str> = look.variants.iter().map(|v| v.0).collect();
            assert_eq!(sold["variants"], serde_json::json!(variants), "{}", look.id);
        }
    }

    #[test]
    fn every_look_draws_without_panicking() {
        let ctx = egui::Context::default();
        egui_extras::install_image_loaders(&ctx);
        let mut fonts = egui::FontDefinitions::default();
        let plain = fonts.families[&egui::FontFamily::Proportional].clone();
        fonts.families.insert(egui::FontFamily::Name("bold".into()), plain);
        add_serif(&mut fonts);
        ctx.set_fonts(fonts);
        for _ in 0..2 {
            let _ = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let rect = egui::Rect::from_min_size(egui::pos2(0., 0.), egui::vec2(320., 180.));
                    for bg in BACKGROUNDS {
                        let place = paint_background(ui, rect, &choice(bg, 0), &Scene { cover: None, picture: None, plain: Color32::BLACK, video: None, own: MIDDLE }, 3.);
                        assert!(rect.expand(1.).contains(place.at), "{} puts the words off screen", bg.id);
                    }
                    let (words, _) = sample_words(0.);
                    for fx in EFFECTS {
                        for now in [0., 0.5, 1.3, 9.] {
                            paint_line(ui, &choice(fx, 0), &words, now, rect.center(), 200., 20., true, true, Color32::GRAY);
                            paint_line(ui, &choice(fx, 0), &words, now, rect.min, 200., 20., true, false, Color32::GRAY);
                            paint_line(ui, &choice(fx, 0), &words, now, rect.min, 200., 20., false, false, Color32::GRAY);
                        }
                    }
                });
            });
        }
    }
}
