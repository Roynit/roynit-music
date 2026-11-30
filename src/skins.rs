//! Skins: colour themes that recolour the whole app without changing its layout, some with a moving background.
//! The app's colours are all read from here, so changing the skin changes every screen at once.
//!
//! The colour sets and the idea of a moving background per theme are inspired by ZYX (MIT licence,
//! github.com/henrywizzrd/zyx); the drawing here is Roy Music's own.
use eframe::egui::Color32;
use std::cell::Cell;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Effect {
    None,
    Snow,
    Leaves,
    Bubbles,
    Beans,
    Petals,
    Meteors,
    Stars,
    Aurora,
    Smoke,
}

/// The colours of one skin. Every grey the app uses is placed between `chrome`, `panel` and `text`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Palette {
    /// Behind everything: the window edges, the gaps between panels.
    pub chrome: Color32,
    /// The panels themselves.
    pub panel: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    /// Text and icons drawn on the accent colour.
    pub on_accent: Color32,
    pub light: bool,
}

pub struct Skin {
    pub id: &'static str,
    pub name: &'static str,
    /// "Classic" skins come with glass-like colours and sometimes a moving background; "Pop" skins are flat and bright.
    pub pop: bool,
    pub palette: Palette,
    pub effect: Effect,
}

const fn hex(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

const fn skin(id: &'static str, name: &'static str, pop: bool, chrome: u32, panel: u32, text: u32, muted: u32, accent: u32, on_accent: u32, light: bool, effect: Effect) -> Skin {
    Skin { id, name, pop, palette: Palette { chrome: hex(chrome), panel: hex(panel), text: hex(text), muted: hex(muted), accent: hex(accent), on_accent: hex(on_accent), light }, effect }
}

pub const ORIGINAL: &str = "original";
pub const COVER: &str = "cover";

pub const SKINS: &[Skin] = &[
    skin(ORIGINAL, "Roy Music", false, 0x000000, 0x121212, 0xFFFFFF, 0xB3B3B3, 0x1ED760, 0x000000, false, Effect::None),
    skin("dark", "Dark", false, 0x000000, 0x0C0C0C, 0xFFFFFF, 0xB3B3B3, 0x1DB954, 0x000000, false, Effect::None),
    skin("light", "Light", false, 0xEDEDED, 0xF7F7F7, 0x121212, 0x555555, 0x12833A, 0xFFFFFF, true, Effect::None),
    skin("green", "Green", false, 0x1E321E, 0x233A23, 0xEAF6E6, 0xA6C4A0, 0x7ACD57, 0x0D1F0B, false, Effect::Leaves),
    skin("ocean", "Ocean", false, 0xDDE9F7, 0xE8F1FB, 0x0C3B6E, 0x2F5A88, 0x1760B8, 0xFFFFFF, true, Effect::Bubbles),
    skin("latte", "Latte coffee", false, 0xEBE0CD, 0xF3EBDD, 0x4A3426, 0x664B38, 0x875330, 0xFFFFFF, true, Effect::Beans),
    skin("snow", "Snow", false, 0xE9F0F7, 0xF4F8FC, 0x0F2A44, 0x4A6179, 0x2A6DAE, 0xFFFFFF, true, Effect::Snow),
    skin("sakura", "Sakura", false, 0xF8E3EA, 0xFCEFF3, 0x5A2A3C, 0x7A4860, 0xB83A62, 0xFFFFFF, true, Effect::Petals),
    skin("meteor", "Meteor shower", false, 0x070B1A, 0x0D1328, 0xEEF1FF, 0x9CA7CC, 0x9DB4FF, 0x0A0F24, false, Effect::Meteors),
    skin("starry", "Starry night", false, 0x0B0F2E, 0x11163A, 0xEEF0FF, 0xA3A9D6, 0xAFC0FF, 0x0B0F2E, false, Effect::Stars),
    skin("aurora", "Aurora", false, 0x04101A, 0x081722, 0xE8FBF3, 0x8DB3A8, 0x5CF2B0, 0x03140D, false, Effect::Aurora),
    skin("smoke", "Color smoke", false, 0x120905, 0x1E0F08, 0xFBF4EC, 0xC9B5A4, 0xE8A862, 0x1A0E06, false, Effect::Smoke),
    skin(COVER, "Album colors", false, 0x101014, 0x16161B, 0xF5F5F7, 0xABABB5, 0xE0E0E6, 0x101014, false, Effect::None),
    skin("paper", "Paper", true, 0xF1F0EA, 0xFBFAF5, 0x111111, 0x5A5A5A, 0xD4F25A, 0x111111, true, Effect::None),
    skin("lilac", "Lilac", true, 0x9C7DEB, 0xA98BF5, 0x111111, 0x33265A, 0xD4F25A, 0x111111, true, Effect::None),
    skin("lemon", "Lemon", true, 0xF5C72E, 0xFFD23F, 0x111111, 0x5A4A10, 0xFF7A59, 0x111111, true, Effect::None),
    skin("bubblegum", "Bubblegum", true, 0xF58CC4, 0xFF9BD0, 0x111111, 0x5E2445, 0xFFD23F, 0x111111, true, Effect::None),
    skin("sky", "Sky", true, 0x6CBCEF, 0x7CC8F8, 0x111111, 0x173F5C, 0xFFD23F, 0x111111, true, Effect::None),
    skin("mint", "Mint", true, 0x5FD898, 0x6FE3A5, 0x111111, 0x174D31, 0xA98BF5, 0x111111, true, Effect::None),
    skin("night", "Night", true, 0x101012, 0x161618, 0xF4F4F0, 0xA4A4A0, 0xD4F25A, 0x111111, false, Effect::None),
    skin("grape", "Grape", true, 0x17102A, 0x1E1530, 0xF4F0FF, 0xB2A6D6, 0xFF9BD0, 0x111111, false, Effect::None),
];

pub fn find(id: &str) -> &'static Skin {
    SKINS.iter().find(|s| s.id == id).unwrap_or(&SKINS[0])
}

thread_local! {
    static CURRENT: Cell<Palette> = const { Cell::new(SKINS[0].palette) };
    static SEE_THROUGH: Cell<bool> = const { Cell::new(false) };
}

/// While a moving background shows, the window and its panels let a little of it through.
pub fn set_see_through(on: bool) {
    SEE_THROUGH.with(|c| c.set(on));
}

/// Makes `palette` the colours every screen draws with, from the next widget on.
pub fn set(palette: Palette) {
    CURRENT.with(|c| c.set(palette));
}

pub fn palette() -> Palette {
    CURRENT.with(Cell::get)
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0., 1.);
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

/// A grey of the original dark design, moved onto the current skin: 0x00 is the chrome, 0x12 a panel, 0xFF the text.
/// With the original skin this returns the very same grey.
pub fn shade(level: u8) -> Color32 {
    let p = palette();
    let color = if level <= 0x12 {
        mix(p.chrome, p.panel, level as f32 / 18.)
    } else {
        mix(p.panel, p.text, (level - 0x12) as f32 / (255. - 18.))
    };
    // Backgrounds (the darkest greys of the original design) turn see-through over a moving background.
    if level <= 0x20 && SEE_THROUGH.with(Cell::get) {
        let alpha = if level < 0x12 { 80 } else { 150 };
        return Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha);
    }
    color
}

/// Like [shade], but never see-through: for dialogs and menus that float above everything.
pub fn solid(level: u8) -> Color32 {
    let p = palette();
    if level <= 0x12 {
        mix(p.chrome, p.panel, level as f32 / 18.)
    } else {
        mix(p.panel, p.text, (level - 0x12) as f32 / (255. - 18.))
    }
}

/// A see-through layer of the text colour: hover highlights, hairlines, soft fills.
pub fn overlay(alpha: u8) -> Color32 {
    let t = palette().text;
    Color32::from_rgba_unmultiplied(t.r(), t.g(), t.b(), alpha)
}

pub fn text() -> Color32 {
    palette().text
}

pub fn muted() -> Color32 {
    palette().muted
}

pub fn accent() -> Color32 {
    palette().accent
}

pub fn on_accent() -> Color32 {
    palette().on_accent
}

/// The colours for the "Album colors" skin, built from the main colour of the cover playing now.
pub fn from_cover(tint: Color32) -> Palette {
    let base = SKINS.iter().find(|s| s.id == COVER).map(|s| s.palette).unwrap_or(SKINS[0].palette);
    let dark = |f: f32| Color32::from_rgb((tint.r() as f32 * f) as u8, (tint.g() as f32 * f) as u8, (tint.b() as f32 * f) as u8);
    Palette { chrome: dark(0.16), panel: dark(0.24), accent: mix(tint, Color32::WHITE, 0.35), ..base }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn original_skin_keeps_every_grey() {
        set(find(ORIGINAL).palette);
        for g in [0x00u8, 0x12, 0x18, 0x1F, 0x2A, 0x80, 0xB3, 0xFF] {
            assert_eq!(shade(g), Color32::from_gray(g), "grey {g:#x}");
        }
        assert_eq!(overlay(18), Color32::from_white_alpha(18));
    }

    #[test]
    fn light_skin_turns_greys_around() {
        set(find("light").palette);
        assert!(shade(0x12).r() > 0xE0, "panels are light");
        assert!(shade(0xFF).r() < 0x20, "text is dark");
    }
}
