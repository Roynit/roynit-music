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
    painter.add(egui::Shape::convex_polygon(
        points,
        color,
        egui::Stroke::NONE,
    ));
}

/// A soft round glow: solid in the middle, fading to nothing at the edge.
fn glow(painter: &egui::Painter, center: egui::Pos2, radius: f32, color: Color32) {
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(center, color);
    for ring in 1..=4 {
        let r = ring as f32 / 4.;
        for i in 0..24 {
            let a = i as f32 / 24. * TAU;
            mesh.colored_vertex(
                center + egui::vec2(a.cos(), a.sin()) * radius * r,
                color.gamma_multiply((1. - r * r).powi(3)),
            );
        }
    }
    for i in 0..24u32 {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % 24);
        for ring in 0..3 {
            let a = 1 + ring * 24 + i;
            let b = 1 + ring * 24 + (i + 1) % 24;
            mesh.add_triangle(a, b, a + 24);
            mesh.add_triangle(b, b + 24, a + 24);
        }
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// A wavy curtain of light, bright at its lower edge and fading upward.
fn ribbon(
    painter: &egui::Painter,
    area: egui::Rect,
    base: f32,
    height: f32,
    t: f32,
    phase: f32,
    color: Color32,
    striped: bool, // vertical rays for the aurora; water is smooth
) {
    let mut mesh = egui::Mesh::default();
    let steps = 240;
    for i in 0..=steps {
        let u = i as f32 / steps as f32;
        let x = area.left() + u * area.width();
        let wave = (u * 5.1 + t * 0.12 + phase).sin() * 0.5
            + (u * 2.3 - t * 0.07 + phase * 2.).sin() * 0.5;
        let y = area.top()
            + area.height() * base
            + (wave * 0.06 + (u * 31. + phase + t * 0.08).sin() * 0.012) * area.height();
        let rays = if !striped { 0.7 } else { 0.38
            + 0.62
                * (u * 173. + (u * 29. + t * 0.4).sin() * 3. + t * 0.7 + phase)
                    .sin()
                    .abs()
                    .powi(3) };
        let fade = rays
            * (0.75 + 0.25 * ((u * 7. + t * 0.6 + phase).sin() * 0.5 + 0.5))
            * (u * std::f32::consts::PI).sin();
        let clear = Color32::from_rgba_premultiplied(0, 0, 0, 0);
        // Brightest along a soft lower edge, fading quickly below it and slowly upward.
        mesh.colored_vertex(egui::pos2(x, y + height * 0.12), clear);
        mesh.colored_vertex(egui::pos2(x, y), rgba(color, 0.44 * fade));
        let upper = Color32::from_rgb(
            ((color.r() as u16 + 100) / 2) as u8,
            ((color.g() as u16 + 110) / 2) as u8,
            ((color.b() as u16 + 235) / 2) as u8,
        );
        mesh.colored_vertex(egui::pos2(x, y - height * 0.4), rgba(upper, 0.22 * fade));
        mesh.colored_vertex(egui::pos2(x, y - height * (0.75 + 0.25 * rays)), clear);
    }
    for i in 0..steps as u32 {
        for row in 0..3 {
            let a = i * 4 + row;
            mesh.add_triangle(a, a + 1, a + 4);
            mesh.add_triangle(a + 1, a + 5, a + 4);
        }
    }
    painter.add(egui::Shape::mesh(mesh));
}

fn stars(
    painter: &egui::Painter,
    area: egui::Rect,
    t: f32,
    count: u32,
    drift: f32,
    color: Color32,
) {
    for i in 0..count {
        let x = area.left() + ((rnd(i, 1) + t * drift * (0.3 + rnd(i, 5))) % 1.) * area.width();
        let y = area.top() + rnd(i, 2) * area.height();
        let twinkle =
            0.35 + 0.65 * ((t * (0.6 + rnd(i, 3) * 1.6) + rnd(i, 4) * TAU).sin() * 0.5 + 0.5);
        let depth = rnd(i, 6).powi(3);
        let size = (0.75 + depth * 1.25) * scene_scale(area);
        if depth > 0.12 {
            glow(
                painter,
                egui::pos2(x, y),
                size * 5.,
                rgba(color, twinkle * 0.4),
            );
        }
        if i % 55 == 0 {
            for d in [egui::vec2(1., 0.), egui::vec2(0., 1.)] {
                let at = egui::pos2(x, y);
                painter.line_segment(
                    [
                        at - d * (5. + rnd(i, 8) * 3.) * scene_scale(area),
                        at + d * (5. + rnd(i, 8) * 3.) * scene_scale(area),
                    ],
                    egui::Stroke::new(0.9 * scene_scale(area), rgba(color, 0.55 + twinkle * 0.4)),
                );
            }
        }
        painter.circle_filled(
            egui::pos2(x, y),
            size,
            rgba(color, 0.4 + twinkle * (0.25 + depth * 0.35)),
        );
    }
}

/// Things that fall (or rise) across the window, each at its own speed and with a little sway.
fn falling(area: egui::Rect, t: f32, i: u32, speed: f32, rise: bool) -> (egui::Pos2, f32) {
    let k = scene_scale(area);
    let depth = (i % 3 + 1) as f32 / 3.;
    let h = area.height() + 160. * k;
    let v = speed * (0.2 + depth * 0.8) * k;
    let mut y = (rnd(i, 2) * h + t * v) % h - 80. * k;
    if rise {
        y = area.height() - y;
    }
    let sway =
        (t * (0.5 + rnd(i, 3)) + rnd(i, 4) * TAU).sin() * (12. + rnd(i, 5) * 22.) * depth * k
            + (t * 0.17 + rnd(i, 4) * TAU).sin() * 25. * depth * k;
    let x = area.left() + rnd(i, 6) * area.width() + sway;
    (
        egui::pos2(x, area.top() + y),
        t * (0.12 + rnd(i, 7) * 0.3) * if rnd(i, 8) < 0.5 { -1. } else { 1. },
    )
}

/// Draws the moving background of the current skin across the whole window, behind every panel.
pub(super) fn paint(ctx: &egui::Context, effect: Effect, palette: Palette) {
    if effect == Effect::None {
        return;
    }
    let t = ctx.input(|i| i.time) as f32;
    paint_scene(
        &ctx.layer_painter(egui::LayerId::background()),
        ctx.content_rect(),
        t,
        effect,
        palette,
    );
}

/// Whole-window skin renderer, shared with the isolated developer dump.
pub(super) fn paint_scene(
    painter: &egui::Painter,
    area: egui::Rect,
    t: f32,
    effect: Effect,
    palette: Palette,
) {
    if !area.is_positive() || !t.is_finite() {
        return;
    }
    let clipped = painter.with_clip_rect(area.intersect(painter.clip_rect()));
    let painter = &clipped;
    let k = scene_scale(area);
    painter.rect_filled(area, 0, palette.chrome);
    let accent = palette.accent;
    match effect {
        Effect::None => {}
        Effect::Snow => {
            for layer in 0..3u32 {
                for j in 0..[60, 40, 20][layer as usize] {
                    let i = j * 3 + layer;
                    let (p, spin) = falling(area, t, i, 27., false);
                    let depth = (layer + 1) as f32 / 3.;
                    let r = match layer {
                        0 => 1.5 + rnd(i, 9),
                        1 => 3. + rnd(i, 9) * 2.,
                        _ => 7. + rnd(i, 9) * 6.,
                    } * k;
                    let ink = Color32::from_rgb(109, 141, 184);
                    glow(painter, p, r * 1.6, rgba(ink, 0.4 + depth * 0.3));
                    glow(painter, p, r, rgba(Color32::WHITE, 0.4 + depth * 0.25));
                    if layer == 2 {
                        for arm in 0..6 {
                            let a = spin + arm as f32 / 6. * TAU;
                            let d = egui::vec2(a.cos(), a.sin()) * r;
                            let n = egui::vec2(-d.y, d.x);
                            let stroke = egui::Stroke::new(1.4 * k, rgba(ink, 0.95));
                            painter.line_segment([p, p + d], stroke);
                            for side in [-1., 1.] {
                                painter.line_segment(
                                    [p + d * 0.6, p + d * 0.37 + n * side * 0.22],
                                    stroke,
                                );
                            }
                        }
                    }
                }
            }
        }
        Effect::Leaves => {
            let greens = [
                Color32::from_rgb(0x7A, 0xCD, 0x57),
                Color32::from_rgb(0x4F, 0x9E, 0x3A),
                Color32::from_rgb(0xA8, 0xD8, 0x6A),
            ];
            for i in 0..35 {
                let (p, spin) = falling(area, t, i, 28., false);
                let depth = (i % 3 + 1) as f32 / 3.;
                let size = (8. + rnd(i, 9) * 10.) * k;
                botanical(
                    painter,
                    p,
                    size,
                    spin,
                    rgba(greens[i as usize % 3], 0.55 + depth * 0.3),
                    false,
                );
            }
        }
        Effect::Bubbles => {
            for i in 0..5 {
                let x = area.left() + area.width() * (0.1 + i as f32 * 0.2);
                let sway = (t * 0.18 + i as f32).sin() * 45. * k;
                let mut mesh = egui::Mesh::default();
                let clear = rgba(Color32::WHITE, 0.);
                mesh.colored_vertex(egui::pos2(x, area.top()), rgba(Color32::WHITE, 0.24));
                mesh.colored_vertex(egui::pos2(x - 100. * k + sway, area.bottom()), clear);
                mesh.colored_vertex(egui::pos2(x + 180. * k + sway, area.bottom()), clear);
                mesh.add_triangle(0, 1, 2);
                painter.add(egui::Shape::mesh(mesh));
            }
            for layer in 0..3 {
                ribbon(
                    painter,
                    area,
                    0.7 + layer as f32 * 0.14,
                    area.height() * 0.14,
                    t * 0.5,
                    layer as f32 * 1.7,
                    Color32::from_rgb(51, 143, 184),
                    false,
                );
            }
            for i in 0..40 {
                let (p, _) = falling(area, t, i, 26., true);
                let depth = (i % 3 + 1) as f32 / 3.;
                let r = (3. + rnd(i, 9) * 13.) * depth * k;
                glow(painter, p, r, rgba(Color32::from_rgb(42, 125, 177), 0.16));
                painter.circle_stroke(
                    p,
                    r,
                    egui::Stroke::new(
                        0.8 * k,
                        rgba(Color32::from_rgb(34, 110, 161), 0.35 + depth * 0.4),
                    ),
                );
                let points = (0..9)
                    .map(|j| {
                        let a = 3.55 + j as f32 * 0.12;
                        p + egui::vec2(a.cos(), a.sin()) * r * 0.83
                    })
                    .collect();
                painter.add(egui::Shape::line(
                    points,
                    egui::Stroke::new(k, rgba(Color32::WHITE, 0.65)),
                ));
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
                let y = area.top()
                    + area.height() * (0.15 + rnd(i, 14) * 0.75)
                    + (t * 1.3 + i as f32).sin() * 6.;
                let at = egui::pos2(area.left() + x, y);
                let dir = if left { -1. } else { 1. };
                let color = [
                    Color32::from_rgb(0xFF, 0x9A, 0x3C),
                    Color32::from_rgb(0x3E, 0xB8, 0xE8),
                    Color32::from_rgb(0xF2, 0xC9, 0x4C),
                ][i as usize % 3];
                oval(&painter, at, 22. * k, 12. * k, 0., rgba(color, 0.85));
                let tail = at + egui::vec2(-dir * 20., 0.) * k;
                let wag = (t * 8. + i as f32).sin() * 2.;
                painter.add(egui::Shape::convex_polygon(
                    vec![
                        tail,
                        tail + egui::vec2(-dir * 16., -12. + wag) * k,
                        tail + egui::vec2(-dir * 16., 12. + wag) * k,
                    ],
                    rgba(color, 0.85),
                    egui::Stroke::NONE,
                ));
                painter.circle_filled(
                    at + egui::vec2(dir * 12., -3.) * k,
                    1.3,
                    Color32::from_rgb(0x20, 0x20, 0x30),
                );
            }
        }
        Effect::Beans => {
            for col in 0..5 {
                let points = (0..65)
                    .map(|j| {
                        let u = j as f32 / 64.;
                        area.min
                            + egui::vec2(
                                (0.08
                                    + col as f32 * 0.22
                                    + (u * 9. - t * 0.65 + col as f32).sin() * 0.035)
                                    * area.width(),
                                (1.08 - u * 1.2) * area.height(),
                            )
                    })
                    .collect::<Vec<_>>();
                for (width, alpha) in [(20., 0.035), (8., 0.09), (2.5, 0.22)] {
                    painter.add(egui::Shape::line(
                        points.clone(),
                        egui::Stroke::new(width * k, rgba(accent, alpha)),
                    ));
                }
            }
            for i in 0..26 {
                let (p, spin) = falling(area, t, i, 13., true);
                let depth = (i % 3 + 1) as f32 / 3.;
                let size = (6. + rnd(i, 9) * 6.) * k;
                oval(
                    &painter,
                    p,
                    size,
                    size * 0.68,
                    spin,
                    rgba(Color32::from_rgb(0x8A, 0x55, 0x30), 0.55 + depth * 0.25),
                );
                let (s, c) = spin.sin_cos();
                let d = egui::vec2(c, s) * size * 0.75;
                let n = egui::vec2(-s, c) * size * 0.17;
                let points = (0..12)
                    .map(|j| {
                        let u = j as f32 / 11.;
                        p + d * (u * 2. - 1.) + n * (u * TAU).sin()
                    })
                    .collect();
                painter.add(egui::Shape::line(
                    points,
                    egui::Stroke::new(k, rgba(palette.chrome, 0.7)),
                ));
            }
        }
        Effect::Petals => {
            let pinks = [
                Color32::from_rgb(0xC6, 0x62, 0x89),
                Color32::from_rgb(0xB9, 0x4E, 0x79),
                Color32::from_rgb(0xD9, 0x75, 0x9B),
            ];
            for i in 0..55 {
                let (p, spin) = falling(area, t, i, 32., false);
                let depth = (i % 3 + 1) as f32 / 3.;
                let size = (6. + rnd(i, 9) * 8.) * k;
                botanical(
                    painter,
                    p,
                    size,
                    spin,
                    rgba(pinks[i as usize % 3], 0.6 + depth * 0.25),
                    true,
                );
                if i % 13 == 0 {
                    for petal in 0..5 {
                        let a = spin + petal as f32 * TAU / 5.;
                        botanical(
                            painter,
                            p + egui::vec2(a.cos(), a.sin()) * size * 0.5,
                            size * 0.48,
                            a,
                            rgba(pinks[i as usize % 3], 0.85),
                            true,
                        );
                    }
                    painter.circle_filled(p, 2. * k, rgba(Color32::from_rgb(240, 186, 90), 0.9));
                }
            }
        }
        Effect::Meteors => {
            stars(&painter, area, t, 160, 0., Color32::WHITE);
            shooting_stars(painter, area, t, false);
        }
        Effect::Stars => {
            glow(
                &painter,
                area.left_top() + area.size() * egui::vec2(0.8, 0.15),
                area.width() * 0.35,
                rgba(Color32::from_rgb(0x3A, 0x3F, 0x9A), 0.35),
            );
            for i in 0..18 {
                let u = i as f32 / 17.;
                let at = area.min
                    + egui::vec2(
                        u * area.width(),
                        (0.8 - u * 0.65 + (u * 10. + t * 0.015).sin() * 0.03) * area.height(),
                    );
                glow(
                    painter,
                    at,
                    area.height() * (0.12 + rnd(i, 41) * 0.08),
                    rgba(Color32::from_rgb(116, 106, 193), 0.13),
                );
            }
            shooting_stars(painter, area, t, true);
            stars(
                &painter,
                area,
                t,
                330,
                0.001,
                Color32::from_rgb(0xEE, 0xF0, 0xFF),
            );
        }
        Effect::Aurora => {
            stars(&painter, area, t, 110, 0., Color32::WHITE);
            ribbon(
                &painter,
                area,
                0.42,
                area.height() * 0.55,
                t,
                0.,
                Color32::from_rgb(0x5C, 0xF2, 0xB0),
                true,
            );
            ribbon(
                &painter,
                area,
                0.5,
                area.height() * 0.45,
                t * 0.8,
                1.7,
                Color32::from_rgb(0x3F, 0xC8, 0xD8),
                true,
            );
            ribbon(
                &painter,
                area,
                0.36,
                area.height() * 0.38,
                t * 1.1,
                3.4,
                Color32::from_rgb(0x9B, 0x7B, 0xF0),
                true,
            );
        }
        Effect::Smoke => {
            for layer in 0..3u32 {
                for j in 0..9 {
                    let i = layer * 19 + j;
                    let depth = (layer + 1) as f32 / 3.;
                    let u = (rnd(i, 2) + t * (0.006 + depth * 0.009)).rem_euclid(1.);
                    let at = area.min
                        + egui::vec2(
                            (rnd(i, 3) + (t * 0.045 + i as f32).sin() * 0.12) * area.width(),
                            (1.3 - u * 1.6) * area.height(),
                        );
                    let color = [
                        accent,
                        Color32::from_rgb(173, 84, 61),
                        Color32::from_rgb(124, 92, 153),
                    ][layer as usize];
                    let wisp = (0..32)
                        .map(|j| {
                            let v = j as f32 / 31.;
                            at + egui::vec2(
                                (v * 9. + t * 0.3 + i as f32).sin() * (20. + v * 45.),
                                (v - 0.5) * 220.,
                            ) * k
                        })
                        .collect::<Vec<_>>();
                    painter.add(egui::Shape::line(
                        wisp,
                        egui::Stroke::new(
                            9. * k,
                            rgba(color, 0.08 * (u * std::f32::consts::PI).sin().powi(2)),
                        ),
                    ));
                    glow(
                        painter,
                        at,
                        (120. + depth * 120. + u * 70.) * k,
                        rgba(
                            color,
                            (0.112 + depth * 0.112) * (u * std::f32::consts::PI).sin().powi(2),
                        ),
                    );
                }
            }
        }
    }
    // Calm enough to stay smooth at 30 frames a second, and slower still while the window is in the background.
    let ctx = painter.ctx();
    let focused = ctx.input(|i| i.viewport().focused.unwrap_or(true));
    ctx.request_repaint_after(std::time::Duration::from_millis(if focused {
        33
    } else {
        120
    }));
}

fn scene_scale(area: egui::Rect) -> f32 {
    (area.width().min(area.height() * 1.6) / 1280.).clamp(0.45, 2.)
}

fn shooting_stars(p: &egui::Painter, area: egui::Rect, t: f32, rare: bool) {
    let k = scene_scale(area);
    for i in 0..if rare { 1 } else { 5u32 } {
        let cycle = if rare { 23. } else { 4. + rnd(i, 15) * 3. };
        let clock = t + rnd(i, 16) * cycle;
        let phase = clock.rem_euclid(cycle);
        let seed = ((clock / cycle).floor() as u32)
            .wrapping_mul(17)
            .wrapping_add(i);
        let big = !rare && seed % 7 == 0;
        let life = if big { 2.4 } else { 1.5 };
        if rare && phase > life {
            continue;
        }
        let alpha = if rare {
            (phase / 0.18).min(1.) * ((life - phase) / 0.5).min(1.)
        } else {
            1.
        };
        let d = egui::vec2(-1., 0.38 + rnd(seed, 12) * 0.4).normalized();
        let head = if !rare {
            area.min
                + egui::vec2(
                    (0.12 + 0.74 * (rnd(i, 13) - t / cycle).rem_euclid(1.)) * area.width(),
                    (0.12 + 0.76 * (rnd(i, 14) + t / cycle * 0.47).rem_euclid(1.)) * area.height(),
                )
        } else {
            area.min
                + egui::vec2(
                    (0.25 + rnd(seed, 13) * 0.85) * area.width(),
                    rnd(seed, 14) * area.height() * 0.55,
                )
                + d * phase * (180. + rnd(seed, 10) * 210.) * k
        };
        let length = (120. + rnd(i, 11) * 200.) * k;
        let normal = egui::vec2(-d.y, d.x);
        for (width, a) in [(9., 0.22), (2., 0.9)] {
            let mut mesh = egui::Mesh::default();
            for j in 0..=12u32 {
                let u = j as f32 / 12.;
                let at = head - d * length * u;
                let n = normal * width * k * (1. - u);
                let c = rgba(
                    Color32::from_rgb(190, 214, 255),
                    alpha * a * (1. - u).powi(2),
                );
                mesh.colored_vertex(at - n, c);
                mesh.colored_vertex(at + n, c);
                if j < 12 {
                    let b = j * 2;
                    mesh.add_triangle(b, b + 1, b + 2);
                    mesh.add_triangle(b + 1, b + 3, b + 2);
                }
            }
            p.add(egui::Shape::mesh(mesh));
        }
        glow(
            p,
            head,
            if big { 22. } else { 16. } * k,
            rgba(Color32::from_rgb(164, 199, 255), alpha * 0.5),
        );
        p.circle_filled(
            head,
            if big { 3.2 } else { 2.4 } * k,
            rgba(Color32::WHITE, alpha * 0.9),
        );
    }
}

fn botanical(p: &egui::Painter, at: egui::Pos2, size: f32, spin: f32, color: Color32, petal: bool) {
    let contour: &[(f32, f32)] = if petal {
        &[
            (-1., 0.),
            (-0.6, -0.48),
            (0.05, -0.66),
            (0.7, -0.45),
            (1., -0.17),
            (0.65, 0.),
            (1., 0.17),
            (0.7, 0.45),
            (0.05, 0.66),
            (-0.6, 0.48),
        ]
    } else {
        &[
            (-1., 0.),
            (-0.5, -0.48),
            (0.2, -0.55),
            (1., 0.),
            (0.5, 0.48),
            (-0.2, 0.55),
        ]
    };
    let (s, c) = spin.sin_cos();
    let flip = 0.16 + 0.84 * (spin * 1.7).cos().abs();
    let tr = |x: f32, y: f32| at + egui::vec2(x * c - y * s, x * s + y * c) * size;
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(at, color);
    for &(x, y) in contour {
        mesh.colored_vertex(
            tr(x, y * flip),
            color.gamma_multiply(if y < 0. { 0.65 } else { 1. }),
        );
    }
    for i in 0..contour.len() as u32 {
        mesh.add_triangle(0, i + 1, (i + 1) % contour.len() as u32 + 1);
    }
    p.add(egui::Shape::mesh(mesh));
    if !petal {
        let ink = egui::Stroke::new(size * 0.06, rgba(Color32::from_rgb(25, 60, 20), 0.5));
        p.line_segment([tr(-0.9, 0.), tr(0.9, 0.)], ink);
        for x in [-0.4, 0., 0.4] {
            for side in [-1., 1.] {
                p.line_segment([tr(x, 0.), tr(x + 0.2, side * 0.35 * flip)], ink);
            }
        }
    }
}

/// Runs before normal app initialization, without accounts or settings.
pub(super) fn dump_frames(dir: std::path::PathBuf) -> eframe::Result {
    std::fs::create_dir_all(&dir).map_err(|e| eframe::Error::AppCreation(Box::new(e)))?;
    struct Dump {
        dir: std::path::PathBuf,
        frame: usize,
        waiting: bool,
    }
    impl eframe::App for Dump {
        fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
            const TIMES: [f32; 4] = [0., 4., 9., 16.];
            let themes: Vec<_> = SKINS.iter().filter(|s| s.effect != Effect::None).collect();
            let shots: Vec<_> = ctx.input(|i| {
                i.raw
                    .events
                    .iter()
                    .filter_map(|e| {
                        if let egui::Event::Screenshot { image, .. } = e {
                            Some(image.clone())
                        } else {
                            None
                        }
                    })
                    .collect()
            });
            for shot in shots {
                if !self.waiting {
                    continue;
                }
                let bytes: Vec<_> = shot.pixels.iter().flat_map(|c| c.to_array()).collect();
                let result =
                    image::RgbaImage::from_raw(shot.size[0] as u32, shot.size[1] as u32, bytes)
                        .ok_or_else(|| "invalid screenshot buffer".to_string())
                        .and_then(|im| {
                            image::imageops::resize(
                                &im,
                                1280,
                                800,
                                image::imageops::FilterType::Triangle,
                            )
                            .save(self.dir.join(format!(
                                "{}_{}.png",
                                themes[self.frame / 4].id,
                                self.frame % 4
                            )))
                            .map_err(|e| e.to_string())
                        });
                if let Err(e) = result {
                    eprintln!("ROY_SKIN_DUMP: {e}");
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    return;
                }
                self.frame += 1;
                self.waiting = false;
            }
            if self.frame >= themes.len() * 4 {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }
            let skin = themes[self.frame / 4];
            paint_scene(
                &ctx.layer_painter(egui::LayerId::background()),
                ctx.content_rect(),
                TIMES[self.frame % 4],
                skin.effect,
                skin.palette,
            );
            if !self.waiting {
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
                self.waiting = true;
            }
            ctx.request_repaint();
        }
    }
    eframe::run_native(
        "Skin frames",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_inner_size([1280., 800.])
                .with_resizable(false),
            ..Default::default()
        },
        Box::new(move |_| {
            Ok(Box::new(Dump {
                dir,
                frame: 0,
                waiting: false,
            }))
        }),
    )
}

#[cfg(test)]
mod scene_tests {
    use super::*;
    #[test]
    fn meteors_remain_visible_between_dump_frames() {
        for tick in 0..600 {
            let ctx = egui::Context::default();
            let area = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280., 800.));
            let output = ctx.run(egui::RawInput::default(), |ctx| {
                shooting_stars(
                    &ctx.layer_painter(egui::LayerId::background()),
                    area,
                    tick as f32 * 0.13,
                    false,
                );
            });
            let heads = output
                .shapes
                .iter()
                .filter(|s| {
                    if let egui::Shape::Circle(circle) = &s.shape {
                        assert!(area.contains(circle.center));
                        circle.fill.a() > 200
                    } else {
                        false
                    }
                })
                .count();
            assert_eq!(heads, 5, "meteor gap at tick {tick}");
        }
    }

    #[test]
    fn animated_themes_are_bounded_and_repeatable() {
        for skin in SKINS.iter().filter(|s| s.effect != Effect::None) {
            for time in [0., 4., 9., 16., 3600.] {
                let render = || {
                    let ctx = egui::Context::default();
                    let output = ctx.run(egui::RawInput::default(), |ctx| {
                        let area =
                            egui::Rect::from_min_size(egui::pos2(0., 0.), egui::vec2(1280., 800.));
                        paint_scene(
                            &ctx.layer_painter(egui::LayerId::background()),
                            area,
                            time,
                            skin.effect,
                            skin.palette,
                        );
                    });
                    assert!(
                        output.shapes.len() <= 1500,
                        "{} exceeds shape budget",
                        skin.id
                    );
                    format!("{:?}", output.shapes)
                };
                let first = render();
                assert!(
                    !first.contains("NaN") && !first.contains("inf"),
                    "{} has invalid geometry",
                    skin.id
                );
                assert_eq!(first, render(), "{} depends on previous frames", skin.id);
            }
        }
    }
}

impl App {
    /// Draws the moving background, when the skin has one and it is switched on.
    pub(super) fn skin_background(&self, ctx: &egui::Context) {
        let skin = skins::find(&self.appearance.skin);
        if self.appearance.effects && !self.appearance.reduced_motion && skin.effect != Effect::None
        {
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
        Self::row(
            ui,
            q,
            tr("Moving background"),
            tr(
                "Snow, leaves, fish, petals, shooting stars, aurora and smoke, for the skins that have them",
            ),
            "custom skin effect animation background",
            |ui| {
                Self::toggle(ui, &mut self.appearance.effects, tr("Moving background"));
            },
        );
        if q.is_empty()
            || Self::matches(
                q,
                &["lyrics style effect background glitch rise neon city rain picture"],
            )
        {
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
    let bar = egui::Rect::from_min_size(
        card.left_bottom() + egui::vec2(18., -30.),
        egui::vec2(60., 12.),
    );
    painter.rect_filled(
        bar,
        6,
        Color32::from_rgba_unmultiplied(p.text.r(), p.text.g(), p.text.b(), 40),
    );
    painter.circle_filled(card.right_top() + egui::vec2(-24., 24.), 9., p.accent);
    if skin.effect != Effect::None {
        // A hint of the moving background.
        for i in 0..5u32 {
            painter.circle_filled(
                card.min + egui::vec2(18. + rnd(i, 1) * 50., 18. + rnd(i, 2) * 26.),
                1.5,
                Color32::from_rgba_unmultiplied(p.text.r(), p.text.g(), p.text.b(), 120),
            );
        }
    }
    let ring = if chosen {
        egui::Stroke::new(2.5_f32, skins::text())
    } else if response.hovered() {
        egui::Stroke::new(1.5_f32, skins::overlay(90))
    } else {
        egui::Stroke::new(1.0_f32, skins::overlay(30))
    };
    painter.rect_stroke(card, 14, ring, egui::StrokeKind::Outside);
    painter.text(
        egui::pos2(rect.center().x, card.bottom() + 13.),
        egui::Align2::CENTER_CENTER,
        skin.name,
        egui::FontId::proportional(13.),
        if chosen {
            skins::text()
        } else {
            skins::muted()
        },
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}
