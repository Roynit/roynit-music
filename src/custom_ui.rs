//! Settings → Custom: pick a skin, and the moving background some skins come with.
use super::*;
use crate::skins::{self, Effect, Palette, SKINS};
use std::f32::consts::TAU;

/// A small stable random number in 0..1 for particle `i` and channel `k`.
fn rnd(i: u32, k: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9E37_79B9) ^ k.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x % 10_000) as f32 / 10_000.
}

fn rgba(c: Color32, alpha: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (alpha.clamp(0., 1.) * 255.) as u8)
}

/// A filled oval turned by `angle`.
fn oval(painter: &egui::Painter, center: egui::Pos2, rx: f32, ry: f32, angle: f32, color: Color32) {
    let (s, c) = angle.sin_cos();
    let points = (0..14)
        .map(|i| {
            let a = i as f32 / 14. * TAU;
            let (x, y) = (a.cos() * rx, a.sin() * ry);
            center + egui::vec2(x * c - y * s, x * s + y * c)
        })
        .collect();
    painter.add(egui::Shape::convex_polygon(points, color, egui::Stroke::NONE));
}

/// A soft round glow: solid in the middle, fading to nothing at the edge.
fn glow(painter: &egui::Painter, center: egui::Pos2, radius: f32, color: Color32) {
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(center, color);
    let rim = Color32::from_rgba_premultiplied(0, 0, 0, 0);
    for i in 0..=32 {
        let a = i as f32 / 32. * TAU;
        mesh.colored_vertex(center + egui::vec2(a.cos(), a.sin()) * radius, rim);
    }
    for i in 1..=32u32 {
        mesh.add_triangle(0, i, i + 1);
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// A wavy curtain of light, bright at its lower edge and fading upward.
fn ribbon(painter: &egui::Painter, area: egui::Rect, base: f32, height: f32, t: f32, phase: f32, color: Color32) {
    let mut mesh = egui::Mesh::default();
    let steps = 48;
    for i in 0..=steps {
        let u = i as f32 / steps as f32;
        let x = area.left() + u * area.width();
        let wave = (u * 5.1 + t * 0.35 + phase).sin() * 0.5 + (u * 2.3 - t * 0.21 + phase * 2.).sin() * 0.5;
        let y = area.top() + area.height() * base + wave * area.height() * 0.06;
        let fade = (0.45 + 0.55 * ((u * 7. + t * 0.6 + phase).sin() * 0.5 + 0.5)) * (u * std::f32::consts::PI).sin();
        let clear = Color32::from_rgba_premultiplied(0, 0, 0, 0);
        // Brightest along a soft lower edge, fading quickly below it and slowly upward.
        mesh.colored_vertex(egui::pos2(x, y + height * 0.12), clear);
        mesh.colored_vertex(egui::pos2(x, y), rgba(color, 0.85 * fade));
        mesh.colored_vertex(egui::pos2(x, y - height * (0.7 + 0.3 * fade)), clear);
    }
    for i in 0..steps as u32 {
        let k = i * 3;
        for row in 0..2 {
            mesh.add_triangle(k + row, k + row + 1, k + row + 3);
            mesh.add_triangle(k + row + 1, k + row + 4, k + row + 3);
        }
    }
    painter.add(egui::Shape::mesh(mesh));
}

fn stars(painter: &egui::Painter, area: egui::Rect, t: f32, count: u32, drift: f32, color: Color32) {
    for i in 0..count {
        let x = area.left() + ((rnd(i, 1) + t * drift * (0.3 + rnd(i, 5))) % 1.) * area.width();
        let y = area.top() + rnd(i, 2) * area.height();
        let twinkle = 0.35 + 0.65 * ((t * (0.6 + rnd(i, 3) * 1.6) + rnd(i, 4) * TAU).sin() * 0.5 + 0.5);
        let size = if rnd(i, 6) < 0.08 { 1.8 } else { 0.7 + rnd(i, 7) * 0.8 };
        painter.circle_filled(egui::pos2(x, y), size, rgba(color, twinkle));
    }
}

/// Things that fall (or rise) across the window, each at its own speed and with a little sway.
fn falling(area: egui::Rect, t: f32, i: u32, speed: f32, rise: bool) -> (egui::Pos2, f32) {
    let h = area.height() + 60.;
    let v = speed * (0.6 + rnd(i, 1) * 0.8);
    let mut y = (rnd(i, 2) * h + t * v) % h - 30.;
    if rise {
        y = area.height() - y;
    }
    let sway = (t * (0.5 + rnd(i, 3)) + rnd(i, 4) * TAU).sin() * (12. + rnd(i, 5) * 22.);
    let x = area.left() + rnd(i, 6) * area.width() + sway;
    (egui::pos2(x, area.top() + y), t * (0.4 + rnd(i, 7)) * if rnd(i, 8) < 0.5 { -1. } else { 1. })
}

/// Draws the moving background of the current skin across the whole window, behind every panel.
pub(super) fn paint(ctx: &egui::Context, effect: Effect, palette: Palette) {
    if effect == Effect::None {
        return;
    }
    let t = ctx.input(|i| i.time) as f32;
    paint_scene(&ctx.layer_painter(egui::LayerId::background()), ctx.content_rect(), t, effect, palette);
}

/// One moving background drawn into `area`: the skins use it for the whole window, lyrics for their backdrop.
pub(super) fn paint_scene(painter: &egui::Painter, area: egui::Rect, t: f32, effect: Effect, palette: Palette) {
    painter.rect_filled(area, 0, palette.chrome);
    let accent = palette.accent;
    match effect {
        Effect::None => {}
        Effect::Snow => {
            for i in 0..90 {
                let (p, _) = falling(area, t, i, 34., false);
                painter.circle_filled(p, 1.4 + rnd(i, 9) * 2.6, rgba(Color32::WHITE, 0.55 + rnd(i, 10) * 0.4));
                painter.circle_stroke(p, 1.4 + rnd(i, 9) * 2.6, egui::Stroke::new(0.8_f32, rgba(Color32::from_rgb(0x8F, 0xB6, 0xDA), 0.45)));
            }
        }
        Effect::Leaves => {
            let greens = [Color32::from_rgb(0x7A, 0xCD, 0x57), Color32::from_rgb(0x4F, 0x9E, 0x3A), Color32::from_rgb(0xA8, 0xD8, 0x6A)];
            for i in 0..34 {
                let (p, spin) = falling(area, t, i, 28., false);
                let size = 6. + rnd(i, 9) * 7.;
                oval(&painter, p, size, size * 0.45, spin, rgba(greens[i as usize % 3], 0.75));
            }
        }
        Effect::Bubbles => {
            for i in 0..40 {
                let (p, _) = falling(area, t, i, 26., true);
                painter.circle_stroke(p, 2. + rnd(i, 9) * 6., egui::Stroke::new(1.2_f32, rgba(Color32::from_rgb(0x4C, 0x8F, 0xD6), 0.55)));
            }
            // A few small fish swimming across.
            for i in 0..5u32 {
                let speed = 30. + rnd(i, 11) * 30.;
                let left = rnd(i, 12) < 0.5;
                let span = area.width() + 120.;
                let mut x = (rnd(i, 13) * span + t * speed) % span - 60.;
                if left {
                    x = area.width() - x;
                }
                let y = area.top() + area.height() * (0.15 + rnd(i, 14) * 0.75) + (t * 1.3 + i as f32).sin() * 6.;
                let at = egui::pos2(area.left() + x, y);
                let dir = if left { -1. } else { 1. };
                let color = [Color32::from_rgb(0xFF, 0x9A, 0x3C), Color32::from_rgb(0x3E, 0xB8, 0xE8), Color32::from_rgb(0xF2, 0xC9, 0x4C)][i as usize % 3];
                oval(&painter, at, 11., 6., 0., rgba(color, 0.85));
                let tail = at + egui::vec2(-dir * 10., 0.);
                let wag = (t * 8. + i as f32).sin() * 2.;
                painter.add(egui::Shape::convex_polygon(
                    vec![tail, tail + egui::vec2(-dir * 8., -6. + wag), tail + egui::vec2(-dir * 8., 6. + wag)],
                    rgba(color, 0.85),
                    egui::Stroke::NONE,
                ));
                painter.circle_filled(at + egui::vec2(dir * 6., -1.5), 1.3, Color32::from_rgb(0x20, 0x20, 0x30));
            }
        }
        Effect::Beans => {
            for i in 0..26 {
                let (p, spin) = falling(area, t, i, 30., false);
                let size = 6. + rnd(i, 9) * 4.;
                oval(&painter, p, size, size * 0.68, spin, rgba(Color32::from_rgb(0x8A, 0x55, 0x30), 0.8));
                let (s, c) = spin.sin_cos();
                let d = egui::vec2(c, s) * size * 0.75;
                painter.line_segment([p - d, p + d], egui::Stroke::new(1.3_f32, rgba(Color32::from_rgb(0x4A, 0x2B, 0x16), 0.8)));
            }
        }
        Effect::Petals => {
            let pinks = [Color32::from_rgb(0xF7, 0xB3, 0xC9), Color32::from_rgb(0xF2, 0x8F, 0xAF), Color32::from_rgb(0xFB, 0xD0, 0xDC)];
            for i in 0..44 {
                let (p, spin) = falling(area, t, i, 32., false);
                let size = 5. + rnd(i, 9) * 5.;
                oval(&painter, p, size, size * 0.62, spin, rgba(pinks[i as usize % 3], 0.85));
            }
        }
        Effect::Meteors => {
            stars(&painter, area, t, 160, 0., Color32::WHITE);
            for i in 0..3u32 {
                // Every few seconds a streak crosses part of the sky.
                let cycle = 4.5 + rnd(i, 1) * 3.;
                let phase = (t + rnd(i, 2) * cycle) % cycle;
                if phase > 1.1 {
                    continue;
                }
                let k = ((t + rnd(i, 2) * cycle) / cycle) as u32;
                let start = egui::pos2(area.left() + rnd(k * 3 + i, 3) * area.width(), area.top() + rnd(k * 3 + i, 4) * area.height() * 0.5);
                let head = start + egui::vec2(-1., 0.55) * phase * 420.;
                let fade = 1. - phase / 1.1;
                let mut mesh = egui::Mesh::default();
                let tail = head + egui::vec2(1., -0.55).normalized() * 120.;
                let n = egui::vec2(0.55, 1.).normalized() * 1.4;
                mesh.colored_vertex(head + n, rgba(Color32::WHITE, fade));
                mesh.colored_vertex(head - n, rgba(Color32::WHITE, fade));
                mesh.colored_vertex(tail, Color32::from_rgba_premultiplied(0, 0, 0, 0));
                mesh.add_triangle(0, 1, 2);
                painter.add(egui::Shape::mesh(mesh));
            }
        }
        Effect::Stars => {
            glow(&painter, area.left_top() + area.size() * egui::vec2(0.8, 0.15), area.width() * 0.35, rgba(Color32::from_rgb(0x3A, 0x3F, 0x9A), 0.35));
            stars(&painter, area, t, 260, 0.004, Color32::from_rgb(0xEE, 0xF0, 0xFF));
        }
        Effect::Aurora => {
            stars(&painter, area, t, 110, 0., Color32::WHITE);
            ribbon(&painter, area, 0.42, area.height() * 0.32, t, 0., Color32::from_rgb(0x5C, 0xF2, 0xB0));
            ribbon(&painter, area, 0.5, area.height() * 0.26, t * 0.8, 1.7, Color32::from_rgb(0x3F, 0xC8, 0xD8));
            ribbon(&painter, area, 0.36, area.height() * 0.2, t * 1.1, 3.4, Color32::from_rgb(0x9B, 0x7B, 0xF0));
        }
        Effect::Smoke => {
            for i in 0..7u32 {
                let x = area.left() + area.width() * (0.5 + 0.42 * (t * (0.05 + rnd(i, 1) * 0.05) + rnd(i, 2) * TAU).sin());
                let y = area.top() + area.height() * (0.5 + 0.4 * (t * (0.04 + rnd(i, 3) * 0.05) + rnd(i, 4) * TAU).cos());
                let color = [accent, Color32::from_rgb(0xB0, 0x5A, 0x2A), Color32::from_rgb(0x6A, 0x30, 0x14)][i as usize % 3];
                glow(&painter, egui::pos2(x, y), area.width().max(area.height()) * (0.25 + rnd(i, 5) * 0.2), rgba(color, 0.32));
            }
        }
    }
    // Calm enough to stay smooth at 30 frames a second, and slower still while the window is in the background.
    let ctx = painter.ctx();
    let focused = ctx.input(|i| i.viewport().focused.unwrap_or(true));
    ctx.request_repaint_after(std::time::Duration::from_millis(if focused { 33 } else { 120 }));
}

impl App {
    /// Draws the moving background, when the skin has one and it is switched on.
    pub(super) fn skin_background(&self, ctx: &egui::Context) {
        let skin = skins::find(&self.appearance.skin);
        if self.appearance.effects && !self.appearance.reduced_motion && skin.effect != Effect::None {
            paint(ctx, skin.effect, skins::palette());
        }
    }

    /// Settings → Custom: every skin as a small preview to click, and the moving background switch.
    pub(super) fn settings_custom(&mut self, ui: &mut egui::Ui, q: &str) {
        let before = (self.appearance.skin.clone(), self.appearance.effects);
        if q.is_empty() {
            ui.label(RichText::new(tr("Change how Roy Music looks. Only the colours change; everything stays where it is.")).color(skins::muted()));
            ui.add_space(10.);
            for (title, pop) in [(tr("Classic"), false), ("Pop", true)] {
                ui.label(RichText::new(title).size(17.).bold());
                ui.add_space(6.);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(12., 12.);
                    for skin in SKINS.iter().filter(|s| s.pop == pop) {
                        if skin_tile(ui, skin, self.appearance.skin == skin.id).clicked() {
                            self.appearance.skin = skin.id.into();
                        }
                    }
                });
                ui.add_space(14.);
            }
        }
        Self::row(ui, q, tr("Moving background"), tr("Snow, leaves, fish, petals, shooting stars, aurora and smoke, for the skins that have them"), "custom skin effect animation background", |ui| {
            Self::toggle(ui, &mut self.appearance.effects, tr("Moving background"));
        });
        if q.is_empty() || Self::matches(q, &["lyrics style effect background glitch rise neon city rain picture"]) {
            ui.add_space(18.);
            ui.label(RichText::new(tr("Lyrics")).size(20.).bold());
            ui.label(RichText::new(tr("The look of the lyrics for every song. To give one song its own look, open its lyrics and press Style.")).color(skins::muted()));
            ui.add_space(10.);
            let all = std::mem::replace(&mut self.lyric_style_all, true);
            self.lyric_pickers(ui, None);
            self.lyric_style_all = all;
        }
        if (self.appearance.skin.clone(), self.appearance.effects) != before {
            self.send("appearance", "appearance.set", json!(self.appearance));
        }
    }
}

/// One skin as a tiny window: its background, a panel, a bar and an accent dot, with the name underneath.
fn skin_tile(ui: &mut egui::Ui, skin: &skins::Skin, chosen: bool) -> egui::Response {
    let p = skin.palette;
    let (rect, response) = ui.allocate_exact_size(egui::vec2(118., 104.), egui::Sense::click());
    let card = egui::Rect::from_min_size(rect.min, egui::vec2(118., 80.));
    let painter = ui.painter();
    painter.rect_filled(card, 14, p.chrome);
    painter.rect_filled(card.shrink2(egui::vec2(10., 10.)), 9, p.panel);
    let bar = egui::Rect::from_min_size(card.left_bottom() + egui::vec2(18., -30.), egui::vec2(60., 12.));
    painter.rect_filled(bar, 6, Color32::from_rgba_unmultiplied(p.text.r(), p.text.g(), p.text.b(), 40));
    painter.circle_filled(card.right_top() + egui::vec2(-24., 24.), 9., p.accent);
    if skin.effect != Effect::None {
        // A hint of the moving background.
        for i in 0..5u32 {
            painter.circle_filled(card.min + egui::vec2(18. + rnd(i, 1) * 50., 18. + rnd(i, 2) * 26.), 1.5, Color32::from_rgba_unmultiplied(p.text.r(), p.text.g(), p.text.b(), 120));
        }
    }
    let ring = if chosen { egui::Stroke::new(2.5_f32, skins::text()) } else if response.hovered() { egui::Stroke::new(1.5_f32, skins::overlay(90)) } else { egui::Stroke::new(1.0_f32, skins::overlay(30)) };
    painter.rect_stroke(card, 14, ring, egui::StrokeKind::Outside);
    painter.text(egui::pos2(rect.center().x, card.bottom() + 13.), egui::Align2::CENTER_CENTER, skin.name, egui::FontId::proportional(13.), if chosen { skins::text() } else { skins::muted() });
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}
