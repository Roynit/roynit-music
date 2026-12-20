//! Lyric looks: how the sung line moves (effects) and what is behind the fullscreen lyrics (backgrounds).
//!
//! A look is picked once for every song in Settings → Custom, or for one song with the Style button on the lyrics.
//! Effects work in the side panel and in fullscreen; backgrounds only in fullscreen, where the lyrics take the stage.
//! Paid looks are bought in the shop like the profile items; the free ones are always there.
use super::*;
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
    Look { spot: MIDDLE, id: "lfx_flow", name: "Flow", tier: "free", price: 0, note: "Lines glide up, the rest softly blurred", variants: &[("default", "White", 0xFFFFFF)] },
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
    Look { spot: MIDDLE, id: "lbg_picture", name: "Your picture", tier: "free", price: 0, note: "Any picture from your computer", variants: DEFAULT },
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

const LONG_LINES: &str = "~long-lines";

impl Styles {
    pub fn wrap(&self) -> bool {
        self.songs.get(LONG_LINES).is_some_and(|p| p.fx == "lfx_wrap:on")
    }

    fn set_wrap(&mut self, wrap: bool) {
        self.songs.insert(LONG_LINES.into(), Pick {
            fx: if wrap { "lfx_wrap:on" } else { "lfx_wrap:off" }.into(),
            ..Default::default()
        });
    }

    /// Where the words go on the listener's own picture: the song's own place, else the usual one, else the middle.
    pub fn picture_spot(&self, song: Option<&str>) -> Spot {
        song.filter(|id| *id != LONG_LINES).and_then(|id| self.songs.get(id)?.spot)
            .or(self.spot)
            .map_or(MIDDLE, |s| Spot { x: s.x, y: s.y, width: s.width, left: s.left, size: s.size, focus: 0.5 })
    }

    /// The effect and background a song shows.
    pub fn of(&self, song: Option<&str>) -> (String, String) {
        let own = song.filter(|id| *id != LONG_LINES).and_then(|id| self.songs.get(id));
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

/// Draws a background into `rect` and says where the lyrics go on it. Moving ones keep asking for frames.
pub fn paint_background(ui: &egui::Ui, rect: egui::Rect, choice: &str, scene: &Scene, t: f32) -> Place {
    let painter = ui.painter().with_clip_rect(rect);
    let whole = (egui::Pos2::ZERO, egui::Vec2::splat(1.));
    let Some((look, _)) = find(choice) else {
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
    // A slow breathing zoom and drift for still pictures, so they never feel frozen.
    let zoom = 1.04 + 0.03 * (t * 0.05).sin();
    let pan = egui::vec2((t * 0.031).sin() * 0.6, (t * 0.023).cos() * 0.4);
    match look.id {
        "lbg_picture" => {
            painter.rect_filled(rect, 0, Color32::from_rgb(10, 10, 12));
            if let Some(uri) = scene.picture {
                picture(ui, rect, uri, zoom, pan, Color32::from_gray(150));
            }
            scrim(&painter, rect, 1.);
            return place_spot(rect, scene.own, whole);
        }
        _ => {
            painter.rect_filled(rect, 0, scene.plain);
        }
    }
    place_spot(rect, look.spot, whole)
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

/// Recursively split overflowing phrases, avoiding lone words whenever possible.
fn split_phrases(words: &[Word], fits: &impl Fn(&[Word]) -> bool) -> Vec<std::ops::Range<usize>> {
    fn split(words: &[Word], offset: usize, fits: &impl Fn(&[Word]) -> bool, out: &mut Vec<std::ops::Range<usize>>) {
        let n = words.len();
        if n <= 1 || fits(words) { out.push(offset..offset + n); return; }
        let cuts: Vec<usize> = (1..n).filter(|&i| n < 4 || (i >= 2 && n - i >= 2)).collect();
        let middle = |&i: &usize| (2 * i).abs_diff(n);
        let punctuation = cuts.iter().copied().filter(|&i| words[i - 1].text.trim_end().ends_with([',', '.', ';', ':', '!', '?', '…'])).min_by_key(middle);
        // Start gaps also work with estimated timings and providers without word ends.
        let gap = |i: usize| (words[i].time - words[i - 1].time).max(0.);
        let pause = cuts.iter().copied().max_by(|&a, &b| gap(a).total_cmp(&gap(b))).filter(|&i| {
            let other = (1..n).filter(|&j| j != i).map(gap).fold(0., f64::max);
            gap(i) >= 0.15 && gap(i) >= other * 2.
        });
        let cut = punctuation.or(pause).unwrap_or_else(|| cuts.into_iter().min_by_key(middle).unwrap());
        split(&words[..cut], offset, fits, out);
        split(&words[cut..], offset + cut, fits, out);
    }
    let mut out = Vec::new();
    split(words, 0, fits, &mut out);
    out
}

fn stage_phrase<'a>(ui: &egui::Ui, words: &'a [Word], now: f64, font: &egui::FontId, width: f32) -> &'a [Word] {
    let Some(latest) = words.iter().rposition(|w| now >= w.time) else { return &words[..0] };
    let phrases = split_phrases(words, &|part| place(ui, part, font, width, true, egui::Pos2::ZERO).1.y <= font.size * 1.32);
    &words[phrases.into_iter().find(|r| r.contains(&latest)).unwrap()]
}

fn stage_place(ui: &egui::Ui, words: &[Word], now: f64, font: &egui::FontId, width: f32, center: bool, origin: egui::Pos2, wrap: bool) -> (Vec<Placed>, egui::Vec2) {
    if !wrap {
        let shown: Vec<_> = stage_phrase(ui, words, now, font, width).iter().filter(|w| now >= w.time).cloned().collect();
        return place(ui, &shown, font, width, center, origin);
    }
    let phrases = split_phrases(words, &|part| place(ui, part, font, width, true, egui::Pos2::ZERO).1.y <= font.size * 1.32);
    let mut placed = Vec::new();
    let mut used = egui::Vec2::ZERO;
    for range in phrases {
        let shown: Vec<_> = words[range].iter().filter(|w| now >= w.time).cloned().collect();
        if shown.is_empty() { break; }
        let (row, size) = place(ui, &shown, font, f32::MAX, center, origin + egui::vec2(0., used.y));
        placed.extend(row);
        used.x = used.x.max(size.x);
        used.y += font.size * 1.32;
    }
    for word in &mut placed { word.pos.y -= (used.y - font.size * 1.32).max(0.) / 2.; }
    (placed, used)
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
        let jump = (rnd(seed, r as u32 * 31 + 29) - 0.5) * size * if tall { 0.36 } else { 0.16 };
        let mid = top + height * 0.55;
        let mesh = text_mesh(ui, &words, ink, |p, _| egui::pos2(p.x, mid + (p.y - mid) * sy + jump));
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
            // Stretched up with a faint trail along its height; the letters themselves stay on top, readable.
            for j in 1..=3 {
                let d = size * 0.03 * (1.5 / 1.3) * j as f32 * if j % 2 == 0 { -1. } else { 1. };
                draw(painter, egui::vec2(0., d), alpha(ink, 0.05));
            }
            draw(painter, egui::vec2(size * 0.04, 0.), alpha(Color32::from_rgb(255, 64, 96), 0.35));
            draw(painter, egui::vec2(-size * 0.04, 0.), alpha(Color32::from_rgb(64, 224, 255), 0.35));
            draw(painter, egui::Vec2::ZERO, ink);
            continue;
        }
        // Cut into strips across and word by word along: pieces slip sideways with a red and cyan edge and a
        // faint trail, the newest word slips at 60% of the others' chance. Full ink is drawn last so no trail covers it.
        let bands = 4;
        // Trails first, color edges next, full ink last across every strip.
        for pass in 0..3 {
            for b in 0..bands {
                let y0 = mid + (top + height * b as f32 / bands as f32 - mid) * sy + jump;
                let y1 = mid + (top + height * (b + 1) as f32 / bands as f32 - mid) * sy + jump;
                for (c, word) in words.iter().enumerate() {
                    let newest = c + 1 == words.len();
                    let x0 = if c == 0 { left } else { word.pos.x - size * 0.12 };
                    let x1 = if newest { right } else { words[c + 1].pos.x - size * 0.12 };
                    let clip = painter.with_clip_rect(egui::Rect::from_min_max(egui::pos2(x0, y0), egui::pos2(x1, y1 + 0.5)));
                    let cell = salt + b * 17 + c as u32;
                    let roll = rnd(seed, cell);
                    if roll < if newest { smears * 0.6 } else { smears } {
                        let slip = size * (0.35 + 0.45 * rnd(seed, cell + 13)) * if rnd(seed, cell + 7) < 0.5 { -1. } else { 1. };
                        if pass == 0 {
                            // Three faint trail copies stay behind the letters.
                            for j in 1..=3 {
                                draw(&clip, egui::vec2(-slip * j as f32 * 0.35, 0.), alpha(ink, 0.05));
                            }
                        } else if pass == 1 {
                            draw(&clip, egui::vec2(slip + size * 0.05, 0.), alpha(Color32::from_rgb(255, 64, 96), 0.35));
                            draw(&clip, egui::vec2(slip - size * 0.05, 0.), alpha(Color32::from_rgb(64, 224, 255), 0.35));
                        } else {
                            draw(&clip, egui::vec2(slip, 0.), ink);
                        }
                    } else if pass == 2 {
                        draw(&clip, egui::vec2((roll - 0.78) * size * 0.2, 0.), ink);
                    }
                }
            }
        }
    }
}

/// Text drawn with a red copy nudged right and a cyan copy nudged left under it, the usual mark of a video glitch.
fn split(painter: &egui::Painter, mesh: &egui::Mesh, at: egui::Vec2, ink: Color32, a: f32, d: f32) {
    for (dx, tint) in [(d, Color32::from_rgb(255, 64, 96)), (-d, Color32::from_rgb(64, 224, 255))] {
        let mut m = mesh.clone();
        m.translate(at + egui::vec2(dx, 0.));
        m.vertices.iter_mut().for_each(|v| v.color = alpha(tint, a * 0.45));
        painter.add(egui::Shape::mesh(m));
    }
    let mut m = mesh.clone();
    m.translate(at);
    m.vertices.iter_mut().for_each(|v| v.color = alpha(ink, a));
    painter.add(egui::Shape::mesh(m));
}

/// A finished glitch line leaving (`t` 0..1 over its five frames): it flattens toward its middle while its strips slide
/// apart with a widening red and cyan edge, and fades out; the words stay letters to the end instead of turning into
/// solid white bars.
fn paint_glitch_exit(ui: &egui::Ui, placed: &[Placed], ink: Color32, size: f32, t: f32, seed: u32) {
    let Some(first) = placed.first() else { return };
    let height = first.galley.size().y;
    let fade = 1. - t * t;
    let painter = ui.painter();
    let mut rows: Vec<f32> = placed.iter().map(|w| w.pos.y).collect();
    rows.dedup_by(|a, b| (*a - *b).abs() < 1.);
    for (r, &top) in rows.iter().enumerate() {
        let row: Vec<Placed> = placed.iter().filter(|w| (w.pos.y - top).abs() < 1.).map(|w| Placed { galley: w.galley.clone(), pos: w.pos, time: w.time }).collect();
        let mid = top + height * 0.55;
        let sy = 1. - 0.55 * t;
        let mesh = text_mesh(ui, &row, ink, |p, _| egui::pos2(p.x, mid + (p.y - mid) * sy));
        let bands = 4;
        for b in 0..bands {
            let y0 = mid + (top + height * b as f32 / bands as f32 - mid) * sy;
            let y1 = mid + (top + height * (b + 1) as f32 / bands as f32 - mid) * sy;
            let clip = painter.with_clip_rect(egui::Rect::from_min_max(egui::pos2(f32::MIN / 4., y0), egui::pos2(f32::MAX / 4., y1 + 0.5)));
            let slide = (rnd(seed, r as u32 * 31 + b) - 0.5) * size * 0.9 * t;
            split(&clip, &mesh, egui::vec2(slide, 0.), ink, fade, size * (0.03 + 0.1 * t));
        }
    }
}

/// Glitch on the fullscreen stage, timed like the reference clip: the line is centred on the words sung so far
/// (so it re-centres as it grows), each word pops in whole, most words land with a jolt of a few frames that starts
/// just before them, and the line collapses into light in the five frames before the next line's first word.
#[allow(clippy::too_many_arguments)]
/// `calm` (the reduce motion setting): no jolts, and a finished line just fades.
pub fn paint_glitch_stage(ui: &egui::Ui, fx: &str, lines: &[Line], index: usize, now: f64, center: egui::Pos2, width: f32, size: f32, duration: f64, calm: bool, wrap: bool) {
    let Some((look, variant)) = find(fx) else { return };
    let ink = color(look.variants[variant].2);
    let font = egui::FontId::new(size, serif_bold());
    let words = words_of(lines, index, duration);
    let next = lines.get(index + 1).and_then(|_| words_of(lines, index + 1, duration).first().map(|w| w.time));
    let phrase = if wrap { &words[..] } else { stage_phrase(ui, &words, now, &font, width) };
    let frame = (now / FRAME) as u32;
    let lay = |shown: &[Word]| {
        let at = shown.last().map_or(now, |w| w.time);
        stage_place(ui, &words, at, &font, width, true, egui::pos2(center.x, center.y - size * 0.66), wrap).0
    };
    let shown: Vec<Word> = phrase.iter().filter(|w| now >= w.time).cloned().collect();
    if let Some(next) = next
        && now >= next - GLITCH_EXIT
    {
        if now < next {
            let t = ((now - (next - GLITCH_EXIT)) / GLITCH_EXIT) as f32;
            if calm {
                for word in &lay(&shown) {
                    shadow(ui.painter(), word, 1. - t);
                    ui.painter().galley_with_override_text_color(word.pos, word.galley.clone(), alpha(ink, 1. - t));
                }
            } else {
                // Seeded by the line, so its strips keep sliding the same way through the exit.
                paint_glitch_exit(ui, &lay(&shown), ink, size, t, (next * 1000.) as u32);
            }
        }
        ui.ctx().request_repaint();
        return;
    }
    let placed = lay(&shown);
    // The jolt: from one frame before a word to two frames after; a line's first word comes out of the last collapse
    // instead, and short words land clean.
    let hit = words.iter().skip(1).filter(|w| !calm && phrase.iter().any(|p| std::ptr::eq(p, *w))).find(|w| now >= w.time - FRAME && now < w.time + 2. * FRAME && w.text.trim().chars().count() > 2);
    let soon = words.iter().any(|w| w.time > now && w.time - now < 0.5) || next.is_some_and(|n| n - now < 0.5);
    if soon || hit.is_some() {
        ui.ctx().request_repaint();
    }
    if let Some(w) = hit
        && !placed.is_empty()
    {
        // A word that opens a new row stretches the line tall; every other eligible word jolts its row.
        let upto: Vec<Word> = phrase.iter().filter(|x| x.time <= w.time).cloned().collect();
        let with = lay(&upto);
        let new_row = with.last().is_some_and(|last| with.iter().filter(|p| (p.pos.y - last.pos.y).abs() < 1.).count() == 1 && with.len() > 1);
        if new_row {
            glitch_hit(ui, &placed, ink, size, 1.5, true, 0., placed.first().map(|p| p.pos.y), frame);
            return;
        }
        // Only the row the word lands in.
        glitch_hit(ui, &placed, ink, size, 0.9, false, 0.8, with.last().map(|p| p.pos.y), frame);
        return;
    }
    let painter = ui.painter();
    for word in &placed {
        shadow(painter, word, 1.);
        painter.galley_with_override_text_color(word.pos, word.galley.clone(), ink);
    }
}

/// A long silence ends at the upcoming line. Explicit word ends take priority over estimates.
pub fn flow_gap(lines: &[Line], now: f64, duration: f64) -> Option<(usize, f32)> {
    let next = lines.iter().position(|l| l.time > now)?;
    let start = if next == 0 { 0. } else {
        let words = words_of(lines, next - 1, duration);
        words.last().map_or(lines[next - 1].time + 0.45, |w| w.end.unwrap_or(w.time + 0.45))
    };
    let end = lines[next].time;
    (end - start > 5. && now >= start).then_some((next, ((now - start) / (end - start)).clamp(0., 1.) as f32))
}

/// Flow uses eight offset copies, without a sharp overlay when blurred.
#[allow(clippy::too_many_arguments)]
pub fn paint_flow_line(ui: &egui::Ui, words: &[Word], now: f64, origin: egui::Pos2, width: f32, size: f32, emphasis: f32, distance: usize, following: bool, word_mode: bool, dots: Option<f32>, calm: bool) -> egui::Vec2 {
    let font = egui::FontId::new(size, egui::FontFamily::Name("bold".into()));
    let (placed, used) = place(ui, words, &font, width, false, origin);
    let painter = ui.painter();
    if !ui.clip_rect().intersects(egui::Rect::from_min_size(origin, egui::vec2(width, used.y)).expand(size * 0.2)) { return used; }
    if let Some(progress) = dots {
        let breathe = if calm { 1. } else { 1. + 0.08 * (now as f32 * 2.2).sin() };
        for k in 0..3 {
            let fill = smooth(progress * 3. - k as f32);
            painter.circle_filled(origin + egui::vec2(size * (0.18 + k as f32 * 0.55), size * 0.65), size * 0.12 * breathe, alpha(Color32::WHITE, 0.35 + 0.65 * fill));
        }
        return used;
    }
    let dim = 0.35 / (1. + distance.saturating_sub(1) as f32 * 0.22);
    let blur = if following { (1. - emphasis) * size * (0.035 + distance.min(4) as f32 * 0.018) } else { 0. };
    for (i, word) in placed.iter().enumerate() {
        if !ui.clip_rect().intersects(egui::Rect::from_min_size(word.pos, word.galley.size()).expand(size * 0.2)) { continue; }
        let end = words.get(i).and_then(|w| w.end).or_else(|| words.get(i + 1).map(|w| w.time)).unwrap_or(word.time + 0.45);
        let sung = if word_mode { 0.4 + 0.6 * smooth(((now - word.time) / (end - word.time).max(0.08)) as f32) } else { 1. };
        let a = dim + (sung - dim) * emphasis;
        if blur > 0. {
            for k in 0..8 {
                let angle = k as f32 * std::f32::consts::TAU / 8.;
                painter.galley_with_override_text_color(word.pos + egui::vec2(angle.cos(), angle.sin()) * blur, word.galley.clone(), alpha(Color32::WHITE, a / 8.));
            }
        } else {
            shadow(painter, word, a);
            painter.galley_with_override_text_color(word.pos, word.galley.clone(), alpha(Color32::WHITE, a));
        }
    }
    used
}

/// Compact stage stack, sharing the list's wrapping, word lighting, blur and gap dots.
#[allow(clippy::too_many_arguments)]
pub fn paint_flow_stage(ui: &egui::Ui, lines: &[Line], now: f64, at: egui::Pos2, width: f32, size: f32, duration: f64, calm: bool, word_mode: bool) {
    if lines.is_empty() { return; }
    let gap = flow_gap(lines, now, duration);
    let index = gap.map(|g| g.0).unwrap_or_else(|| riff_core::lyrics::active(lines, now, 0.).unwrap_or(0));
    let font = egui::FontId::new(size, egui::FontFamily::Name("bold".into()));
    let heights: Vec<f32> = (0..lines.len()).map(|i| place(ui, &words_of(lines, i, duration), &font, width, false, egui::Pos2::ZERO).1.y + size * 0.65).collect();
    let target: f32 = heights[..index].iter().sum();
    let clock = ui.input(|i| i.time);
    let id = ui.id().with("flow-stage");
    let (offset, amount) = ui.ctx().data_mut(|data| {
        let (old_target, from, since) = data.get_temp::<(f32, f32, f64)>(id).unwrap_or((target, target, clock - 1.));
        let current = from + (old_target - from) * smooth(((clock - since) / 0.4) as f32);
        let state = if old_target != target { (target, current, clock) } else { (old_target, from, since) };
        data.insert_temp(id, state);
        let a = if calm { 1. } else { smooth(((clock - state.2) / 0.4) as f32) };
        (state.1 + (target - state.1) * a, a)
    });
    let start = index.saturating_sub(1);
    let mut y = at.y - offset + heights[..start].iter().sum::<f32>();
    for i in start..(index + 3).min(lines.len()) {
        paint_flow_line(ui, &words_of(lines, i, duration), now, egui::pos2(at.x, y), width, size, if i == index { amount } else { 0. }, i.abs_diff(index), true, word_mode, gap.filter(|g| g.0 == i).map(|g| g.1), calm);
        y += heights[i];
    }
    if amount < 1. { ui.ctx().request_repaint(); }
}

/// How long a Velvet Focus word takes to come into focus, and how long a finished line takes to blur away.
const FOCUS_IN: f32 = 0.45;
const FOCUS_OUT: f64 = 0.35;

/// One Velvet Focus word, `a` 0 (a soft halo of its colour) to 1 (sharp, near white), at opacity `fade`. The letters
/// are always drawn sharp on top, so the blur is only ever around them, never over them.
fn focus_word(painter: &egui::Painter, word: &Placed, ink: Color32, size: f32, a: f32, fade: f32) {
    // Two rings of faint copies, the inner one turned half a step, so the halo reads as a blur rather than as copies.
    let r = (1. - a) * size * 0.3 + size * 0.04;
    for (ring, n) in [(1., 12), (0.5, 8)] {
        for k in 0..n {
            let turn = (k as f32 + ring) / n as f32 * std::f32::consts::TAU;
            painter.galley_with_override_text_color(word.pos + egui::vec2(turn.cos(), turn.sin()) * r * ring, word.galley.clone(), alpha(ink, 0.065 * (1. - a * 0.6) * fade));
        }
    }
    shadow(painter, word, a * fade);
    painter.galley_with_override_text_color(word.pos, word.galley.clone(), alpha(ink.lerp_to_gamma(Color32::WHITE, 0.3 + 0.7 * a), (0.25 + 0.75 * a) * fade));
}

/// Velvet Focus on the fullscreen stage, set like a subtitle as glitch is: only the words sung so far, centred on
/// themselves, each coming into focus out of a soft halo; the line blurs away just before the next one starts.
/// `calm` (the reduce motion setting): words fade in and out without the halo moving.
#[allow(clippy::too_many_arguments)]
pub fn paint_focus_stage(ui: &egui::Ui, ink: Color32, lines: &[Line], index: usize, now: f64, center: egui::Pos2, width: f32, size: f32, duration: f64, calm: bool, wrap: bool) {
    let font = egui::FontId::new(size, serif_bold());
    let words = words_of(lines, index, duration);
    let next = lines.get(index + 1).and_then(|_| words_of(lines, index + 1, duration).first().map(|w| w.time));
    let placed = stage_place(ui, &words, now, &font, width, true, egui::pos2(center.x, center.y - size * 0.66), wrap).0;
    // Leaving: 1 while the line stands, down to 0 as the next line's first word is sung.
    let out = next.map_or(1., |n| ((n - now) / FOCUS_OUT).clamp(0., 1.) as f32);
    // No repaint of its own: the stage clock repaints while the song plays, and a paused song needs none.
    let painter = ui.painter();
    for word in &placed {
        let since = (now - word.time) as f32;
        let a = if calm { 1. } else { smooth(since / FOCUS_IN) * smooth(out) };
        let fade = if calm { smooth(since / FOCUS_IN) * out } else { out.sqrt() };
        focus_word(painter, word, ink, size, a, fade);
    }
}

/// A developer check, not part of the app: renders the glitch stage frame by frame at 30 fps with the words and
/// timings of the reference clip, over `bg`, and saves each frame to `dir`, so it can be compared with the clip.
/// Started with ROY_FX_DUMP=<dir> (and ROY_FX_BG=<picture>, ROY_FX_AT="x,y,size,width", ROY_FX_FOCUS=<RRGGBB>, ROY_FX_LONG=1, ROY_FX_WRAP=1).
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
            if self.frame >= if std::env::var("ROY_FX").is_ok_and(|fx| fx.starts_with("lfx_flow")) { 600 } else if std::env::var("ROY_FX_LONG").is_ok_and(|v| v == "1") { 300 } else { 130 } {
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
                let (at, width, size) = (rect.min + egui::vec2(x, y) * k, width * k, size * k);
                 if std::env::var("ROY_FX").is_ok_and(|fx| fx == "lfx_frost_bell") {
                     let words = words_of(&self.lines, index, 10.);
                     paint_frost(ui, &words, now, at - egui::vec2(0., size * 0.66), width, size, true, std::env::var("ROY_FX_WRAP").as_deref() == Ok("1"), false);
                     return;
                 }
                // ROY_FX_FOCUS=<RRGGBB> renders Velvet Focus in that colour instead of glitch.
                match std::env::var("ROY_FX_FOCUS").ok().and_then(|h| u32::from_str_radix(&h, 16).ok()) {
                    Some(hex) => paint_focus_stage(ui, color(hex), &self.lines, index, now, at, width, size, 10., false, std::env::var("ROY_FX_WRAP").is_ok_and(|v| v == "1")),
                    // ROY_FX=lfx_rise:gold (a built-in look) renders it the way the stage does.
                    None => match std::env::var("ROY_FX").ok().map(|fx| if fx == "lfx_flow" { "lfx_flow:default".into() } else { fx }).filter(|fx| find(fx).is_some()) {
                        Some(fx) if motion(&fx) == "lfx_flow" => paint_flow_stage(ui, &self.lines, now, at - egui::vec2(width / 2., 0.), width, size, 20., false, true),
                        Some(fx) => {
                            let words = words_of(&self.lines, index, 10.);
                            let used = egui::vec2(0., size * 1.32);
                            paint_line(ui, &fx, &words, now, egui::pos2(at.x, at.y - used.y / 2.), width, size, true, true, Color32::from_gray(120), std::env::var("ROY_FX_WRAP").is_ok_and(|v| v == "1"));
                        }
                        None => paint_glitch_stage(ui, "lfx_glitch:white", &self.lines, index, now, at, width, size, 10., false, std::env::var("ROY_FX_WRAP").is_ok_and(|v| v == "1")),
                    },
                }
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
    let mut lines = vec![
        line(&[("em", 1), ("cười", 10), ("nhẹ", 20), ("thôi", 30), ("nhưng", 37), ("tim", 46), ("thì", 51), ("drop", 56)]),
        line(&[("anh", 91), ("nhìn", 105), ("em", 115), ("lâu", 127), ("thêm", 142), ("chút", 157)]),
    ];
    if std::env::var("ROY_FX").is_ok_and(|fx| fx.starts_with("lfx_flow")) {
        lines = vec![line(&[("Let", 1), ("the", 16), ("music", 31), ("flow", 46)]), line(&[("Every", 91), ("word", 106), ("you", 121), ("sing", 136)]), line(&[("Drifting", 391), ("through", 411), ("the", 431), ("night", 451)]), line(&[("We", 511), ("carry", 531), ("on", 551)])];
    }
    if std::env::var("ROY_FX_LONG").is_ok_and(|v| v == "1") {
        lines = ["Nụ cười tựa như nắng, dịu dàng và xinh xắn", "Anh nhìn em thật lâu để nhớ mãi những ngày mình cùng đi qua"]
            .iter().enumerate().map(|(i, text)| {
                let words = text.split_whitespace().enumerate().map(|(j, word)| Word { time: i as f64 * 4.5 + j as f64 * 0.3, text: word.into(), end: None }).collect();
                Line { time: i as f64 * 4.5, text: (*text).into(), words }
            }).collect();
    }
    if std::env::var("ROY_FX").as_deref() == Ok("lfx_frost_bell") {
        lines = vec![
            line(&[("Tuy\u{1ebf}t", 9), ("r\u{1a1}i", 24), ("tr\u{00ea}n", 39), ("vai", 55), ("em", 70)]),
            line(&[("Chu\u{00f4}ng", 96), ("ng\u{00e2}n", 110), ("gi\u{1eef}a", 123), ("tr\u{1edd}i", 137), ("\u{0111}\u{00ea}m", 151)]),
        ];
    }
    let at: Vec<f32> = std::env::var("ROY_FX_AT").unwrap_or_else(|_| "182,358,20,210".into()).split(',').filter_map(|v| v.trim().parse().ok()).collect();
    let options = eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_inner_size([960., 720.]).with_resizable(false), ..Default::default() };
    eframe::run_native(
        "Glitch frames",
        options,
        Box::new(move |cc| {
            let mut fonts = egui::FontDefinitions::default();
            add_serif(&mut fonts);
            // Segoe UI Bold, as the app's "bold" family (the built-in font has no Vietnamese letters).
            let mut bold = fonts.families.get(&egui::FontFamily::Proportional).cloned().unwrap_or_default();
            if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\segoeuib.ttf") {
                fonts.font_data.insert("bold".into(), egui::FontData::from_owned(bytes).into());
                bold.insert(0, "bold".into());
            }
            fonts.families.insert(egui::FontFamily::Name("bold".into()), bold);
            cc.egui_ctx.set_fonts(fonts);
            Ok(Box::new(Dump { dir, frame: 0, waiting: false, lines, bg: None, at: (at[0], at[1], at[2], at[3]) }))
        }),
    )
}

const FROST: Color32 = Color32::from_rgb(240, 248, 255);
const FROST_PAST: Color32 = Color32::from_rgb(230, 236, 244);
const FROST_STEEL: Color32 = Color32::from_rgb(169, 204, 231);

pub fn frost_active(lines: &[Line], now: f64) -> Option<usize> {
    lines.iter().rposition(|line| line.words.iter().find(|w| !w.text.trim().is_empty()).map_or(line.time, |w| w.time) <= now)
}
const FROST_ICE: Color32 = Color32::from_rgb(192, 240, 254);

/// Keep one short phrase until the first word of the next phrase is due.
/// Measuring all its words reserves stable positions without painting future words.
fn frost_phrase<'a>(words: &'a [Word], now: f64, fits: &impl Fn(&[Word]) -> bool) -> &'a [Word] {
    let Some(latest) = words.iter().rposition(|w| now >= w.time) else { return &words[..0] };
    let ranges = split_phrases(words, &|part| {
        let chars = part.iter().map(|w| w.text.trim().chars().count()).sum::<usize>()
            + part.len().saturating_sub(1);
        part.len() <= 6 && chars <= 32 && fits(part)
    });
    &words[ranges.into_iter().find(|r| r.contains(&latest)).unwrap()]
}

/// Same timing/palette as the approved blue-only mockup. Only the alpha-masked stroke receives the sweep.
fn frost_ink(x: f32, t: f32) -> Color32 {
    let shift = smooth((t - 0.035) / 0.30) * 1.35 - 0.14;
    let wake = FROST.lerp_to_gamma(FROST_PAST, smooth((t - 0.34) / 0.18));
    let front = (1. - (shift - x).abs() * 17.).max(0.) * 0.73 * (1. - smooth((t - 0.29) / 0.16));
    FROST_STEEL.lerp_to_gamma(wake, ((shift - x) * 8.).clamp(0., 1.)).lerp_to_gamma(FROST_ICE, front)
}

#[allow(clippy::too_many_arguments)]
pub fn paint_frost(ui: &egui::Ui, words: &[Word], now: f64, origin: egui::Pos2, width: f32, size: f32, center: bool, _wrap: bool, calm: bool) -> egui::Vec2 {
    let font = egui::FontId::new(size, serif_bold());
    let phrase = frost_phrase(words, now, &|part| {
        place(ui, part, &font, width, true, egui::Pos2::ZERO).1.y <= size * 1.32
    });
    let (placed, used) = place(ui, phrase, &font, width, center, origin);
    let painter = ui.painter();
    for (i, word) in placed.iter().enumerate() {
        if now < word.time { continue; }
        let t = (now - word.time) as f32;
        if calm || t >= 0.64 {
            let ink = if calm && t < 0.52 { FROST } else { FROST_PAST };
            shadow(painter, word, 1.);
            painter.galley_with_override_text_color(word.pos, word.galley.clone(), ink);
            continue;
        }
        let width = word.galley.size().x.max(1.);
        let mut mesh = text_mesh(ui, std::slice::from_ref(word), FROST, |p, _| p);
        // Egui's one rectangle per glyph uses the shared font atlas. Moving quads protects the actual shape;
        // horizontal proximity also keeps Vietnamese marks attached while adjacent glyphs settle in sequence.
        let seed = (word.time * 1000.) as u32 ^ (i as u32).wrapping_mul(93);
        let count = mesh.vertices.len() / 4;
        if count > 0 {
            for j in 0..19.min(count as u32 + 9) {
                let n = ((rnd(seed, 21 + j * 7) * count as f32) as usize).min(count - 1);
                let q = &mesh.vertices[n * 4..n * 4 + 4];
                let low = q.iter().map(|v| v.pos.y).fold(f32::MAX, f32::min);
                let high = q.iter().map(|v| v.pos.y).fold(f32::MIN, f32::max);
                let x = (q[0].pos.x + q[2].pos.x) * 0.5;
                let side = if x < word.pos.x + width * 0.5 { -1. } else { 1. };
                let age = t - (0.022 + (j % 5) as f32 * 0.018);
                if !(0.0..0.55).contains(&age) { continue; }
                let u = age / 0.55;
                let vx = size * (0.22 + 1.42 * rnd(seed, 52 + j * 7)) * side;
                let from_below = j % 3 == 1;
                let vy = size * if from_below { 0.37 } else { -0.82 - rnd(seed, 61 + j * 7) * 0.6 };
                let at = egui::pos2(x + vx * u * (1. - 0.49 * u), (if from_below { high } else { low }) + vy * u + size * u * u * 0.72);
                let ink = alpha(FROST.lerp_to_gamma(FROST_ICE, rnd(seed, 72 + j)), (1. - u).powf(1.55) * (age / 0.042).min(1.) * 0.91);
                let r = size * (if j % 4 == 0 { 0.099 } else { 0.019 + 0.022 * rnd(seed, 93 + j) }) * (1. - 0.36 * u);
                if j % 4 == 0 && size >= 20. {
                    for arm in 0..3 {
                        let angle = arm as f32 * std::f32::consts::PI / 3. + rnd(seed, j + 144) + u * 0.4;
                        let d = egui::vec2(angle.cos(), angle.sin()) * r;
                        painter.line_segment([at - d, at + d], egui::Stroke::new((size * 0.015).max(0.55), ink));
                    }
                } else {
                    painter.circle_filled(at, r.max(0.45), ink);
                }
            }
        }
        // First frame is already sharply readable. Only position and tint change.
        let lift = |x: f32| size * 0.13 * (1. - smooth((t - x * 0.037) / (0.15 + x * 0.035)));
        for q in mesh.vertices.chunks_mut(4) {
            let x = ((q.iter().map(|v| v.pos.x).sum::<f32>() / q.len() as f32 - word.pos.x) / width).clamp(0., 1.);
            for v in q {
                v.pos.y += lift(x);
                v.color = frost_ink((v.pos.x - word.pos.x) / width, t);
            }
        }
        let fade = 1. - smooth((t - 0.13) / 0.28);
        shadow(painter, &Placed { galley: word.galley.clone(), pos: word.pos + egui::vec2(0., lift(0.5)), time: word.time }, 1.);
        if fade > 0.02 {
            let d = (size * 0.027).clamp(0.55, 2.);
            for offset in [egui::vec2(-d, 0.), egui::vec2(d, 0.), egui::vec2(0., -d), egui::vec2(0., d)] {
                let mut rim = mesh.clone();
                rim.translate(offset);
                rim.vertices.iter_mut().for_each(|v| v.color = alpha(Color32::from_rgb(123, 205, 246), fade * 0.66));
                painter.add(egui::Shape::mesh(rim));
            }
        }
        painter.add(egui::Shape::mesh(mesh));
    }
    used
}

/// A soft shadow under light words, so they read over any background.
fn shadow(painter: &egui::Painter, word: &Placed, a: f32) {
    painter.galley_with_override_text_color(word.pos + egui::vec2(0., 2.), word.galley.clone(), Color32::from_black_alpha((150. * a) as u8));
}

/// Draws one line with an effect. `stage`: alone in the middle of the screen, words appearing as they are sung;
/// otherwise in the lyrics list, where the whole line shows and the sung words light up. Returns the space used.
#[allow(clippy::too_many_arguments)]
pub fn paint_line(ui: &egui::Ui, fx: &str, words: &[Word], now: f64, origin: egui::Pos2, width: f32, size: f32, stage: bool, center: bool, dim: Color32, wrap: bool) -> egui::Vec2 {
    let Some((look, variant)) = find(fx) else { return egui::Vec2::ZERO };
    if motion(fx) == "lfx_flow" {
        return paint_flow_line(ui, words, now, origin, width, size, 1., 0, true, true, None, true);
    }
    let ink = color(look.variants[variant].2);
    let motion = motion(look.id);
    if motion == "lfx_frost_bell" {
        return paint_frost(ui, words, now, origin, width, size, center, wrap, ui.ctx().style().animation_time == 0.);
    }
    let family = if motion == "lfx_glitch" || motion == "lfx_focus" { serif_bold() } else if motion == "lfx_rise" { serif() } else { egui::FontFamily::Name("bold".into()) };
    let font = egui::FontId::new(size, family);
    // On the stage every effect shows only the words sung so far, so the line re-centres as it grows, like a subtitle.
    let (placed, used) = if stage {
        stage_place(ui, words, now, &font, width, center, origin, wrap)
    } else {
        place(ui, words, &font, width, center, origin)
    };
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
        "lfx_focus" => {
            for word in &placed {
                let since = (now - word.time) as f32;
                if since < 0. {
                    painter.galley_with_override_text_color(word.pos, word.galley.clone(), dim);
                    continue;
                }
                busy |= since < FOCUS_IN;
                focus_word(painter, word, ink, size, smooth(since / FOCUS_IN), 1.);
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
    let family = if matches!(motion(fx), "lfx_glitch" | "lfx_focus" | "lfx_frost_bell") { serif_bold() } else if motion(fx) == "lfx_rise" { serif() } else { egui::FontFamily::Name("bold".into()) };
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
    if motion(fx) == "lfx_flow" {
        let lines = vec![
            Line { time: -3., text: "Feel the music".into(), words: vec![] },
            Line { time: 0., text: "Every word you sing".into(), words },
            Line { time: 5., text: "Let it carry you".into(), words: vec![] },
            Line { time: 8., text: "Through the night".into(), words: vec![] },
        ];
        paint_flow_stage(ui, &lines, now, egui::pos2(if place.left { place.at.x } else { place.at.x - place.width.min(rect.width() - 20.) / 2. }, place.at.y - size), place.width.min(rect.width() - 20.), size * 0.8, 12., true, true);
    } else if fx == CLASSIC {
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
        paint_line(ui, fx, &words, now, origin, place.width.min(rect.width() - 20.), size, true, !place.left, Color32::from_gray(110), false);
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
            if effect {
                ui.label(RichText::new(tr("Long lines")).small().color(crate::skins::muted()));
                ui.horizontal(|ui| {
                    for (value, label) in [(false, "One phrase"), (true, "New line")] {
                        if Self::filter_chip(ui, tr(label), self.lyric_styles.wrap() == value).clicked() {
                            self.lyric_styles.set_wrap(value);
                            self.save_lyric_styles();
                        }
                    }
                });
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
            if !effect {
                response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, in_use == Some(shown), look.name));
            }
            let (fx, bg) = if effect { (pick.clone(), other.to_owned()) } else { (other.to_owned(), pick.clone()) };
            // An effect is shown on a calm background, and a background with the effect in use.
            preview(ui, rect, &fx, &bg, cover, picture, self.lyric_styles.picture_spot(song));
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
                if effect {
                    ui.label(RichText::new(look.name).strong());
                }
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
            let response = if effect { response.on_hover_text(tr_dyn(look.note)) } else { response };
            if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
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
            let glitch_left = place.left && matches!(motion(&fx), "lfx_glitch" | "lfx_focus" | "lfx_frost_bell");
            let center = if glitch_left { place.at + egui::vec2(width / 2., 0.) } else { place.at };
            let centred = !place.left || glitch_left;
            if motion(&fx) == "lfx_flow" && !self.lyric_lines.is_empty() {
                let left = if place.left { center.x } else { center.x - width / 2. };
                paint_flow_stage(ui, &self.lyric_lines, now, egui::pos2(left, center.y - size * 0.66), width, size, duration, self.appearance.reduced_motion, self.lyric_word_mode);
            } else if !self.lyric_lines.is_empty() {
                let index = if motion(&fx) == "lfx_frost_bell" { frost_active(&self.lyric_lines, now) } else { index };
                if let Some(i) = index {
                    if fx == CLASSIC {
                        paint_classic_stage(ui, &self.lyric_lines, i, now, center, width, size, duration, centred);
                    } else {
                        if motion(&fx) == "lfx_glitch" {
                            paint_glitch_stage(ui, &fx, &self.lyric_lines, i, now, center, width, size, duration, self.appearance.reduced_motion, self.lyric_styles.wrap());
                        } else if motion(&fx) == "lfx_frost_bell" {
                            let words = words_of(&self.lyric_lines, i, duration);
                            paint_frost(ui, &words, now, center - egui::vec2(0., size * 0.66), width, size, centred, self.lyric_styles.wrap(), self.appearance.reduced_motion);
                        } else if motion(&fx) == "lfx_focus" {
                            paint_focus_stage(ui, variant_color(&fx), &self.lyric_lines, i, now, center, width, size, duration, self.appearance.reduced_motion, self.lyric_styles.wrap());
                        } else {
                            let words = words_of(&self.lyric_lines, i, duration);
                            // The layout centres the phrase rows currently shown.
                            let used = egui::vec2(0., size * 1.32);
                            let top = center.y - used.y / 2.;
                            paint_line(ui, &fx, &words, now, egui::pos2(center.x, top), width, size, true, centred, Color32::from_gray(120), self.lyric_styles.wrap());
                        }
                    }
                } else if let Some(first) = self.lyric_lines.first().filter(|_| fx == CLASSIC) {
                    // Before the singing starts: with Classic the first line waits, faint; the effects show nothing
                    // until a word is sung.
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
    #[test]
    fn frost_shows_only_the_phrase_whose_words_are_due() {
        let words: Vec<_> = ["alpha", "beta", "gamma,", "delta", "epsilon", "zeta", "eta", "theta", "iota", "kappa", "lambda", "mu"]
            .iter().enumerate().map(|(i, text)| Word { time: 1. + i as f64 * 0.5, text: (*text).into(), end: None }).collect();
        assert!(frost_phrase(&words, 0.999, &|_| true).is_empty());
        assert!(frost_phrase(&[], 1., &|_| true).is_empty());
        for capacity in [2, 4, 100] {
            let fits = |part: &[Word]| part.len() <= capacity;
            for index in 0..words.len() {
                let at = words[index].time;
                let phrase = frost_phrase(&words, at, &fits);
                assert!(phrase.iter().any(|word| word.time == at));
                assert!(phrase.len() <= 6 && phrase.len() <= capacity);
                assert!(phrase.iter().map(|w| w.text.chars().count()).sum::<usize>() + phrase.len() - 1 <= 32);
                let before = frost_phrase(&words, at - 0.00001, &fits);
                if phrase[0].time == at && index > 0 {
                    assert!(before.iter().all(|word| word.time < at));
                    assert!(phrase.iter().all(|word| word.time >= at));
                }
                let held = frost_phrase(&words, at + 0.49, &fits);
                assert_eq!(held[0].time, phrase[0].time);
            }
            // Seeking backwards reselects the early phrase without retaining later words.
            let _ = frost_phrase(&words, 100., &fits);
            assert_eq!(frost_phrase(&words, 1., &fits)[0].time, 1.);
        }
        assert_eq!(frost_phrase(&words, 2., &|_| true).last().unwrap().text, "gamma,");
    }

    #[test]
    fn frost_layout_is_one_short_row_with_both_wrap_settings() {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let words: Vec<_> = (0..12).map(|i| Word { time: i as f64, text: format!("word{i}"), end: None }).collect();
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                for width in [120., 320., 900.] {
                    for now in [-0.01, 0., 3., 7., 11., 2.] {
                        for wrap in [false, true] {
                            for calm in [false, true] {
                                let size = paint_frost(ui, &words, now, egui::pos2(450., 80.), width, 24., true, wrap, calm);
                                assert!(size.y <= 24. * 1.32 + 0.01);
                                assert!(size.x <= width);
                            }
                        }
                    }
                }
            });
        });
    }

    use super::*;

    #[test]
    fn wrapped_stage_keeps_phrase_rows_and_centres_only_shown_rows() {
        let ctx = egui::Context::default();
        let words: Vec<Word> = ["one", "two,", "three", "four", "five", "six"]
            .iter().enumerate().map(|(i, text)| Word { time: i as f64, text: (*text).into(), end: None }).collect();
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let font = egui::FontId::proportional(24.);
                let width = place(ui, &words[..2], &font, f32::MAX, true, egui::Pos2::ZERO).1.x + 1.;
                let phrases = split_phrases(&words, &|part| place(ui, part, &font, width, true, egui::Pos2::ZERO).1.y <= font.size * 1.32);
                let origin = egui::pos2(300., 300.);
                for now in [0., 2., 5.] {
                    let (placed, used) = stage_place(ui, &words, now, &font, width, true, origin, true);
                    assert_eq!(placed.len(), now as usize + 1);
                    let shown_rows = phrases.iter().filter(|r| words[r.start].time <= now).count();
                    assert!((used.y - shown_rows as f32 * font.size * 1.32).abs() < 0.01);
                    assert!((placed[0].pos.y + placed.last().unwrap().pos.y - origin.y * 2.).abs() < 0.01);
                    for range in &phrases {
                        let row: Vec<_> = placed.iter().filter(|p| range.contains(&(p.time as usize))).collect();
                        assert!(row.iter().all(|p| (p.pos.y - row[0].pos.y).abs() < 0.01));
                    }
                }
            });
        });
    }

    #[test]
    fn long_lines_round_trip_without_changing_song_looks() {
        let mut styles = Styles::default();
        assert!(!styles.wrap());
        let usual = styles.of(None);
        styles.set_wrap(true);
        let restored: Styles = serde_json::from_value(serde_json::to_value(&styles).unwrap()).unwrap();
        assert!(restored.wrap());
        assert!(find(&restored.songs[LONG_LINES].fx).is_none());
        assert_eq!(restored.of(Some(LONG_LINES)), usual);
        assert_eq!(restored.of(Some("song")), usual);
        styles.set_wrap(false);
        assert!(!styles.wrap());
        assert_eq!(styles.songs[LONG_LINES].fx, "lfx_wrap:off");
    }

    #[test]
    fn phrases_prefer_punctuation_then_pauses_then_middle() {
        let mut words: Vec<Word> = ["one", "two,", "three", "four", "five", "six", "seven", "eight"]
            .iter().enumerate().map(|(i, text)| Word { time: i as f64, text: (*text).into(), end: None }).collect();
        assert_eq!(split_phrases(&words, &|_| true), vec![0..8]);
        assert_eq!(split_phrases(&words, &|p| p.len() <= 6), vec![0..2, 2..8]);
        words[4].text = "five…".into();
        assert_eq!(split_phrases(&words, &|p| p.len() <= 6), vec![0..5, 5..8]);
        words[4].text = "five".into();
        words[1].text = "two".into();
        for w in &mut words[3..] { w.time += 3.; }
        assert_eq!(split_phrases(&words, &|p| p.len() <= 6), vec![0..3, 3..8]);
        for w in &mut words[3..] { w.time -= 3.; }
        assert_eq!(split_phrases(&words, &|p| p.len() <= 4), vec![0..4, 4..8]);
        assert_eq!(split_phrases(&words, &|p| p.len() <= 2), vec![0..2, 2..4, 4..6, 6..8]);
        assert_eq!(split_phrases(&words[..1], &|_| false), vec![0..1]);
        words[0].text = "one,".into();
        assert_eq!(split_phrases(&words, &|p| p.len() <= 4), vec![0..4, 4..8]);
    }


    #[test]
    fn flow_gaps_include_intro_and_stop_exactly_at_the_next_line() {
        let lines = vec![
            Line { time: 6., text: "First".into(), words: vec![Word { time: 6., text: "First".into(), end: Some(7.) }] },
            Line { time: 14., text: "Next".into(), words: vec![] },
            Line { time: 16., text: "Last".into(), words: vec![] },
        ];
        assert_eq!(flow_gap(&lines, 3., 20.), Some((0, 0.5)));
        assert_eq!(flow_gap(&lines, 6., 20.), None);
        assert_eq!(flow_gap(&lines, 10.5, 20.), Some((1, 0.5)));
        assert_eq!(flow_gap(&lines, 14., 20.), None);
        assert_eq!(flow_gap(&[], 0., 20.), None);
        let (look, variant) = find("lfx_flow:default").unwrap();
        assert_eq!((look.price, look.tier, look.variants[variant]), (0, "free", ("default", "White", 0xFFFFFF)));
    }

    #[test]
    fn looks_resolve_and_songs_fall_back_to_the_default() {
        assert!(find(CLASSIC).is_some() && find(PLAIN).is_some());
        assert!(find("lfx_glitch:ice").is_some());
        assert!(find("lfx_glitch:nope").is_none() && find("nothing").is_none());
        let mut styles = Styles { fx: "lfx_glitch:white".into(), bg: "lbg_picture:default".into(), ..Default::default() };
        styles.songs.insert("a".into(), Pick { fx: "lfx_rise:gold".into(), bg: String::new(), spot: None });
        assert_eq!(styles.of(Some("a")), ("lfx_rise:gold".into(), "lbg_picture:default".into()));
        assert_eq!(styles.of(Some("b")), ("lfx_glitch:white".into(), "lbg_picture:default".into()));
        for id in ["lbg_cover", "lbg_city", "lbg_rain", "lbg_stars", "lbg_meteors", "lbg_aurora", "lbg_snow", "lbg_petals", "lbg_smoke"] {
            let removed = format!("{id}:default");
            let mut old = Styles { bg: removed.clone(), ..Default::default() };
            assert_eq!(old.of(None).1, PLAIN);
            old.bg = "lbg_picture:default".into();
            old.songs.insert("a".into(), Pick { bg: removed, ..Default::default() });
            assert_eq!(old.of(Some("a")).1, PLAIN);
        }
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
                egui::CentralPanel::default().show(ctx, |ui| paint_glitch_stage(ui, "lfx_glitch:white", &lines, index, now, egui::pos2(300., 300.), 400., 30., 12., false, false));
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
                    let flow_lines = vec![
                        Line { time: 6., text: "Every word you sing".into(), words: vec![] },
                        Line { time: 14., text: "Let it carry you".into(), words: vec![] },
                        Line { time: 17., text: "Through the night".into(), words: vec![] },
                    ];
                    for now in [0., 3., 6., 10., 14., 17.] {
                        for calm in [false, true] {
                            paint_flow_stage(ui, &flow_lines, now, rect.center(), 200., 20., 20., calm, true);
                        }
                    }
                    for fx in EFFECTS {
                        for now in [0., 0.5, 1.3, 9.] {
                            paint_line(ui, &choice(fx, 0), &words, now, rect.center(), 200., 20., true, true, Color32::GRAY, false);
                            paint_line(ui, &choice(fx, 0), &words, now, rect.min, 200., 20., true, false, Color32::GRAY, false);
                            paint_line(ui, &choice(fx, 0), &words, now, rect.min, 200., 20., false, false, Color32::GRAY, false);
                        }
                    }
                });
            });
        }
    }
}
