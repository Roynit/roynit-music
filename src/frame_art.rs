//! Picture frames round a profile card: art made by hand, one image each (made by scripts/frame_art.py).
//! The picture has a see-through window; the card sits in the window and the art fills the space round it. The top and the
//! bottom of the art keep their proportions; the sides stretch to the card's height. (The phone app draws only the top.)
use super::*;
use std::sync::LazyLock;

static INDEX: LazyLock<Value> = LazyLock::new(|| serde_json::from_str(include_str!("../assets/frames/index.json")).unwrap_or(Value::Null));

fn bytes(id: &str) -> Option<&'static [u8]> {
    match id {
        "dragon" => Some(include_bytes!("../assets/frames/dragon.webp")),
        "cat_orange" => Some(include_bytes!("../assets/frames/cat_orange.webp")),
        "cat_white" => Some(include_bytes!("../assets/frames/cat_white.webp")),
        "eclipse" => Some(include_bytes!("../assets/frames/eclipse.webp")),
        "star" => Some(include_bytes!("../assets/frames/star.webp")),
        "snowfox" => Some(include_bytes!("../assets/frames/snowfox.webp")),
        "galaxy" => Some(include_bytes!("../assets/frames/galaxy.webp")),
        "porsche" => Some(include_bytes!("../assets/frames/porsche.webp")),
        _ => None,
    }
}

pub fn known(id: &str) -> bool {
    bytes(id).is_some()
}

/// (id, name) of every frame, in the order of the index file.
pub fn all() -> Vec<(String, String)> {
    INDEX.as_object().map(|o| o.iter().map(|(k, v)| (k.clone(), v["name"].as_str().unwrap_or(k).to_owned())).collect()).unwrap_or_default()
}

fn uri(ctx: &egui::Context, id: &str) -> Option<String> {
    let uri = format!("bytes://frame/{id}.webp");
    ctx.include_bytes(uri.clone(), bytes(id)?);
    Some(uri)
}

/// The art in a small box, whole (for the picker).
pub fn thumb(ui: &egui::Ui, rect: egui::Rect, id: &str) {
    if let Some(uri) = uri(ui.ctx(), id) {
        egui::Image::new(uri).fit_to_exact_size(rect.size()).paint_at(ui, rect);
    }
}

/// Width over height of the picture, for drawing it whole in a small box.
pub fn aspect(id: &str) -> f32 {
    hole(id).map_or(0.6, |(_, a)| a)
}

fn hole(id: &str) -> Option<([f32; 4], f32)> {
    let meta = INDEX.get(id)?;
    let hole: Vec<f32> = meta["hole"].as_array()?.iter().filter_map(|v| v.as_f64().map(|v| v as f32)).collect();
    let aspect = meta["aspect"].as_f64()? as f32;
    let [l, t, r, b] = hole[..] else { return None };
    (r > l && b > t && aspect > 0.).then_some(([l, t, r, b], aspect))
}

/// The room the art takes round the content, for a frame `outer` points wide.
pub fn margins(id: &str, outer: f32) -> Option<egui::Margin> {
    let ([l, t, r, b], aspect) = hole(id)?;
    let high = outer / aspect;
    let m = |v: f32| v.round().clamp(0., 160.) as i8;
    Some(egui::Margin { left: m(l * outer), right: m((1. - r) * outer), top: m(t * high), bottom: m((1. - b) * high) })
}

/// The outer width of a frame whose window is `inner` points wide.
pub fn outer_for(id: &str, inner: f32) -> f32 {
    hole(id).map_or(inner, |([l, _, r, _], _)| inner / (r - l))
}

/// The frame filling `outer`: the top and the bottom of the art keep their proportions, the sides stretch between them.
pub fn paint(ui: &egui::Ui, outer: egui::Rect, id: &str) {
    let (Some(uri), Some(([_, t, _, b], aspect))) = (uri(ui.ctx(), id), hole(id)) else { return };
    let high = outer.width() / aspect;
    let (top, bottom) = (t * high, (1. - b) * high);
    let slice = |from: f32, to: f32, y0: f32, y1: f32| {
        let screen = egui::Rect::from_min_max(egui::pos2(outer.left(), y0), egui::pos2(outer.right(), y1));
        egui::Image::new(uri.clone()).uv(egui::Rect::from_min_max(egui::pos2(0., from), egui::pos2(1., to))).paint_at(ui, screen);
    };
    slice(0., t, outer.top(), outer.top() + top);
    slice(t, b, outer.top() + top, outer.bottom() - bottom);
    slice(b, 1., outer.bottom() - bottom, outer.bottom());
}
