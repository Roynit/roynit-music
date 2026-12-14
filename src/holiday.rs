//! The event looks the admin switches on for everyone (`dang.event`). Christmas: snow on the edges, a string of
//! lights, a Santa hat, pine sprigs and a candle. Tết: peach and apricot blossoms where the snow would be, red
//! lanterns, blossom branches and a red envelope. It is all painted here, with no image files.
use eframe::egui::{self, Color32, Painter, Pos2, Rect, Shape, Stroke, Vec2, pos2, vec2};
use std::sync::atomic::{AtomicU8, Ordering};

static EVENT: AtomicU8 = AtomicU8::new(0);
pub const TET: u8 = 2;

/// The look the server names: 1 Christmas, 2 Tết, 0 none.
pub fn parse(name: &str) -> u8 {
    match name {
        "christmas" => 1,
        "tet" => TET,
        _ => 0,
    }
}
pub fn current() -> u8 {
    EVENT.load(Ordering::Relaxed)
}
pub fn on() -> bool {
    current() != 0
}
fn tet() -> bool {
    current() == TET
}
pub fn set(event: u8) {
    EVENT.store(event, Ordering::Relaxed);
}

/// The greeting wash behind Home while a look is on.
pub fn tint() -> Color32 {
    if tet() { Color32::from_rgb(120, 30, 34) } else { Color32::from_rgb(30, 92, 74) }
}

const PEACH: Color32 = Color32::from_rgb(255, 170, 198);
const APRICOT: Color32 = Color32::from_rgb(255, 204, 60);
const RED: Color32 = Color32::from_rgb(206, 34, 40);
const GOLD: Color32 = Color32::from_rgb(255, 200, 84);

/// A five-petal blossom: pink peach (đào) or yellow apricot (mai).
fn flower(painter: &Painter, at: Pos2, size: f32, color: Color32, turn: f32) {
    for k in 0..5 {
        let a = turn + k as f32 * std::f32::consts::TAU / 5.;
        painter.circle_filled(at + vec2(a.cos(), a.sin()) * size * 0.55, size * 0.48, color);
    }
    painter.circle_filled(at, size * 0.3, if color == APRICOT { Color32::from_rgb(214, 120, 30) } else { Color32::from_rgb(255, 236, 160) });
}
fn blossom(i: usize) -> Color32 {
    if rnd(i, 9) < 0.5 { PEACH } else { APRICOT }
}

#[derive(Clone, Default)]
struct Drift {
    heights: Vec<f32>,
    last: Vec<f32>,
}

#[derive(Clone, Copy)]
struct Puff {
    at: Pos2,
    speed: Vec2,
    life: f32,
}

fn puffs_id() -> egui::Id {
    egui::Id::new("holiday-puffs")
}

fn rnd(i: usize, salt: u32) -> f32 {
    let mut x = (i as u32).wrapping_mul(0x9E37_79B9) ^ salt.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 13;
    (x % 10_000) as f32 / 10_000.
}

/// How deep the snow settles at point `i` of `n`: lumpy, and thinning to nothing at both ends.
fn settled(i: usize, n: usize, depth: f32) -> f32 {
    let taper = (i.min(n - 1 - i) as f32 / 3.).min(1.);
    let lump = 0.62 + 0.24 * (i as f32 * 0.47).sin() + 0.14 * (i as f32 * 0.19 + 2.).sin();
    depth * lump * taper
}

/// Snow lying along `surface`. The mouse sweeps it off; with `shake`, a surface that jumps up throws it off.
pub fn drift(painter: &Painter, id: egui::Id, surface: &[Pos2], depth: f32, shake: bool) {
    let n = surface.len();
    if !on() || n < 2 {
        return;
    }
    let ctx = painter.ctx().clone();
    let (dt, pointer, moved) = ctx.input(|i| (i.stable_dt.min(0.05), i.pointer.latest_pos(), i.pointer.delta()));
    let mut drift: Drift = ctx.data(|d| d.get_temp(id)).unwrap_or_default();
    if drift.heights.len() != n {
        drift.heights = (0..n).map(|i| settled(i, n, depth) * 0.8).collect();
        drift.last = surface.iter().map(|p| p.y).collect();
    }
    let mut thrown = Vec::new();
    for (i, (point, height)) in surface.iter().zip(drift.heights.iter_mut()).enumerate() {
        // New snow takes about half a minute to cover a swept patch.
        *height += (settled(i, n, depth) - *height) * (1. - (-dt / 14.).exp());
        let mut lose = 0.;
        if let Some(mouse) = pointer
            && (mouse.x - point.x).abs() < 16.
            && mouse.y > point.y - *height - 12.
            && mouse.y < point.y + 8.
            && moved != Vec2::ZERO
        {
            lose = *height * 0.55;
            if rnd(i, (mouse.x * 7.) as u32) < 0.5 {
                thrown.push((pos2(point.x, point.y - *height), vec2(moved.x * 9. + (point.x - mouse.x) * 3., -40. - rnd(i, 3) * 70.)));
            }
        } else if shake && drift.last[i] - point.y > 4. && *height > 2. {
            lose = *height * 0.3;
            if rnd(i, (point.y * 13.) as u32) < 0.1 {
                thrown.push((pos2(point.x, point.y - *height), vec2((rnd(i, 4) - 0.5) * 60., -50. - rnd(i, 5) * 90.)));
            }
        }
        *height -= lose;
        drift.last[i] = point.y;
    }
    if !thrown.is_empty() {
        ctx.data_mut(|d| {
            let puffs = d.get_temp_mut_or_default::<Vec<Puff>>(puffs_id());
            puffs.extend(thrown.into_iter().map(|(at, speed)| Puff { at, speed, life: 1. }));
            let extra = puffs.len().saturating_sub(240);
            puffs.drain(..extra);
        });
    }
    if tet() {
        // Fallen blossoms rest where the snow would lie; sweeping them works the same.
        // A few blossoms scattered at random, different on every card, rather than a row.
        let salt = id.value() as u32;
        for (i, (point, height)) in surface.iter().zip(&drift.heights).enumerate() {
            if *height > depth * 0.35 && rnd(i, salt) < 0.09 {
                let lift = rnd(i, salt ^ 7) * height * 0.6;
                flower(painter, pos2(point.x, point.y - lift), 2.2 + rnd(i, salt ^ 3) * 2.6, blossom(i + salt as usize), rnd(i, 8) * 6.);
            }
        }
        ctx.data_mut(|d| d.insert_temp(id, drift));
        return;
    }
    let top = Color32::from_rgba_unmultiplied(236, 243, 255, 235);
    let under = Color32::from_rgba_unmultiplied(176, 196, 228, 210);
    let mut mesh = egui::epaint::Mesh::default();
    for (i, (point, height)) in surface.iter().zip(&drift.heights).enumerate() {
        let lip = if *height > 2. { 1.6 + 1.4 * (i as f32 * 0.9).sin() } else { 0. };
        mesh.colored_vertex(pos2(point.x, point.y - height), top);
        mesh.colored_vertex(pos2(point.x, point.y + lip), under);
    }
    for i in 0..n as u32 - 1 {
        let k = i * 2;
        mesh.add_triangle(k, k + 1, k + 2);
        mesh.add_triangle(k + 1, k + 3, k + 2);
    }
    painter.add(Shape::mesh(mesh));
    // A soft rim hides the jagged edge a mesh leaves.
    for i in 0..n - 1 {
        let (a, b) = (drift.heights[i], drift.heights[i + 1]);
        if a > 1. || b > 1. {
            painter.line_segment(
                [surface[i] - vec2(0., a), surface[i + 1] - vec2(0., b)],
                Stroke::new(1.2_f32, top),
            );
        }
    }
    ctx.data_mut(|d| d.insert_temp(id, drift));
}

/// Points along the top edge of a box.
pub fn ledge(rect: Rect) -> Vec<Pos2> {
    let (left, width) = (rect.left() + 2., (rect.width() - 4.).max(1.));
    let steps = (width / 5.).ceil() as usize;
    (0..=steps).map(|i| pos2(left + width * i as f32 / steps as f32, rect.top() + 1.5)).collect()
}

/// Snow and a faint frosted edge on a card.
pub fn cap(ui: &egui::Ui, id: egui::Id, rect: Rect) {
    if !on() || !ui.is_rect_visible(rect) {
        return;
    }
    let painter = ui.painter();
    let edge = if tet() { GOLD.gamma_multiply(0.22) } else { Color32::from_white_alpha(26) };
    painter.rect_stroke(rect, 8., Stroke::new(1.0_f32, edge), egui::StrokeKind::Inside);
    drift(painter, id.with("snow"), &ledge(rect), 7., false);
}

fn layer(ctx: &egui::Context) -> Painter {
    ctx.layer_painter(egui::LayerId::new(egui::Order::Middle, egui::Id::new("holiday-sky")))
}

/// The snow bank along the top of the player bar.
pub fn bar(ctx: &egui::Context, rect: Rect) {
    if on() {
        drift(&layer(ctx), egui::Id::new("holiday-bar"), &ledge(rect), 9., false);
    }
}

/// Falling snow, swept-off puffs and the lights, over everything but menus and dialogs.
pub fn sky(ctx: &egui::Context, moving: bool) {
    if !on() {
        return;
    }
    let painter = layer(ctx);
    let area = ctx.content_rect();
    let (time, dt, focused) = ctx.input(|i| (i.time as f32, i.stable_dt.min(0.05), i.viewport().focused.unwrap_or(true)));
    let t = if moving { time } else { 0. };
    if tet() {
        for i in 0..34 {
            let y = (rnd(i, 1) * area.height() + t * (14. + rnd(i, 2) * 20.)) % area.height();
            let x = (rnd(i, 3) * area.width() + (t * 0.6 + i as f32).sin() * 28. + area.width()) % area.width();
            let color = blossom(i).gamma_multiply(0.55 + rnd(i, 5) * 0.4);
            flower(&painter, area.min + vec2(x, y), 3. + rnd(i, 4) * 3., color, t * (0.6 + rnd(i, 6)) + i as f32);
        }
    }
    for i in 0..if tet() { 0 } else { 60 } {
        let big = i % 15 == 0;
        let y = (rnd(i, 1) * area.height() + t * (16. + rnd(i, 2) * 26.)) % area.height();
        let x = (rnd(i, 3) * area.width() + (t * 0.5 + i as f32).sin() * 16. + area.width()) % area.width();
        let radius = if big { 3.2 } else { 0.8 + rnd(i, 4) * 1.4 };
        let alpha = if big { 40 } else { 60 + (rnd(i, 5) * 90.) as u8 };
        painter.circle_filled(area.min + vec2(x, y), radius, Color32::from_white_alpha(alpha));
    }
    let mut puffs: Vec<Puff> = ctx.data(|d| d.get_temp(puffs_id())).unwrap_or_default();
    for puff in &mut puffs {
        puff.speed.y += 250. * dt;
        puff.at += puff.speed * dt;
        puff.life -= dt * 0.9;
        let fade = puff.life.max(0.);
        if tet() { flower(&painter, puff.at, 2.6, PEACH.gamma_multiply(fade), puff.life * 9.); } else { painter.circle_filled(puff.at, 1.6, Color32::from_white_alpha((fade * 230.) as u8)); }
    }
    puffs.retain(|p| p.life > 0.);
    ctx.data_mut(|d| d.insert_temp(puffs_id(), puffs));
    if moving {
        ctx.request_repaint_after(std::time::Duration::from_millis(if focused { 33 } else { 150 }));
    }
}

/// A string of lights sagging between two points of the top bar.
pub fn lights(painter: &Painter, from: f32, to: f32, y: f32) {
    if !on() || to - from < 60. {
        return;
    }
    let t = painter.ctx().input(|i| i.time) as f32;
    if tet() {
        return lanterns(painter, from, to, y, t);
    }
    let spans = ((to - from) / 130.).ceil() as usize;
    let width = (to - from) / spans as f32;
    let bulbs = [Color32::from_rgb(255, 210, 122), Color32::from_rgb(143, 214, 127), Color32::from_rgb(255, 176, 84)];
    for span in 0..spans {
        let left = from + span as f32 * width;
        let at = |u: f32| pos2(left + width * u, y + 1. + 4. * 17. * u * (1. - u));
        painter.add(Shape::line((0..=12).map(|k| at(k as f32 / 12.)).collect(), Stroke::new(1.0_f32, Color32::from_rgb(70, 100, 76))));
        for k in 1..5 {
            let i = span * 4 + k;
            let bulb = at(k as f32 / 5.) + vec2(0., 5.);
            let color = bulbs[i % 3];
            let glow = 0.7 + 0.3 * (t * 1.4 + i as f32 * 1.9).sin();
            painter.circle_filled(bulb, 9., color.gamma_multiply(0.2 * glow));
            painter.circle_filled(bulb, 5.5, color.gamma_multiply(0.38 * glow));
            painter.circle_filled(bulb, 3.2, color);
            painter.circle_filled(bulb, 1.3, Color32::from_white_alpha((200. * glow) as u8));
        }
    }
}

/// Red lanterns with gold caps and tassels, swaying on a cord between two points of the top bar.
fn lanterns(painter: &Painter, from: f32, to: f32, y: f32, t: f32) {
    let count = ((to - from) / 110.).floor().max(1.) as usize;
    let gap = (to - from) / count as f32;
    painter.line_segment([pos2(from, y), pos2(to, y)], Stroke::new(1.0_f32, Color32::from_rgb(150, 90, 50)));
    for i in 0..count {
        let top = pos2(from + gap * (i as f32 + 0.5), y);
        let swing = (t * 1.3 + i as f32 * 1.7).sin() * 2.5;
        let hang = 5. + 4. * rnd(i, 2);
        let body = top + vec2(swing, hang + 9.);
        painter.line_segment([top, body - vec2(0., 9.)], Stroke::new(1.0_f32, GOLD.gamma_multiply(0.8)));
        painter.circle_filled(body, 16., RED.gamma_multiply(0.12));
        painter.rect_filled(Rect::from_center_size(body, vec2(16., 17.)), 7., RED);
        painter.rect_filled(Rect::from_center_size(body, vec2(5., 17.)), 2., Color32::from_rgb(232, 64, 56));
        for cap in [-9.5, 9.5] {
            painter.rect_filled(Rect::from_center_size(body + vec2(0., cap), vec2(10., 3.)), 1., GOLD);
        }
        painter.line_segment([body + vec2(0., 11.), body + vec2(swing * 0.6, 20.)], Stroke::new(1.6_f32, GOLD));
    }
}

/// A Santa hat whose brim is centred on `at`; for Tết, a little cluster of apricot and peach blossoms.
pub fn hat(painter: &Painter, at: Pos2, scale: f32, angle: f32) {
    if !on() {
        return;
    }
    if tet() {
        flower(painter, at + vec2(-4., -3.) * scale, 6. * scale, APRICOT, 0.3);
        flower(painter, at + vec2(6., -8.) * scale, 4.6 * scale, PEACH, 1.1);
        flower(painter, at + vec2(9., 1.) * scale, 3.6 * scale, APRICOT, 2.);
        return;
    }
    let (sin, cos) = angle.sin_cos();
    let p = |x: f32, y: f32| at + vec2(x * cos - y * sin, x * sin + y * cos) * scale;
    let red = Color32::from_rgb(214, 52, 46);
    let white = Color32::from_rgb(244, 248, 255);
    painter.add(Shape::convex_polygon(vec![p(-9., 0.), p(-4., -11.), p(3., -14.), p(9., 0.)], red, Stroke::NONE));
    painter.add(Shape::convex_polygon(vec![p(-1., -12.), p(3., -14.), p(12., -8.), p(8., -7.)], red, Stroke::NONE));
    painter.add(Shape::line(vec![p(-10., 0.5), p(10., 0.5)], Stroke::new(4.5 * scale, white)));
    painter.circle_filled(p(12.5, -6.5), 3.2 * scale, white);
}

/// A pine sprig growing from `base` towards `angle`, with three red berries; for Tết, a blossoming branch.
pub fn sprig(painter: &Painter, base: Pos2, angle: f32, length: f32) {
    if !on() {
        return;
    }
    let along = vec2(angle.cos(), angle.sin());
    let tip = base + along * length;
    if tet() {
        let bark = Stroke::new(1.8_f32, Color32::from_rgb(110, 70, 48));
        painter.line_segment([base, tip], bark);
        let seed = (base.x * 3. + base.y) as usize + (angle * 10.) as usize;
        for k in 1..4 {
            let from = base + along * length * k as f32 / 4.;
            let side = if k % 2 == 0 { 0.8 } else { -0.8 };
            let twig = from + vec2((angle + side).cos(), (angle + side).sin()) * length * 0.28;
            painter.line_segment([from, twig], Stroke::new(1.1_f32, Color32::from_rgb(110, 70, 48)));
            flower(painter, twig, 4.2, blossom(seed + k), k as f32);
            painter.circle_filled(from + along * 3., 1.8, blossom(seed + k + 1));
        }
        flower(painter, tip, 4.8, blossom(seed), 0.5);
        return;
    }
    painter.line_segment([base, tip], Stroke::new(1.6_f32, Color32::from_rgb(96, 70, 46)));
    for k in 1..12 {
        let from = base + along * length * k as f32 / 12.;
        let needle = length * 0.3 * (1. - k as f32 / 18.);
        for side in [-1.0_f32, 1.] {
            let a = angle + side * 0.75;
            let green = if k % 2 == 0 { Color32::from_rgb(52, 128, 86) } else { Color32::from_rgb(34, 100, 70) };
            painter.line_segment([from, from + vec2(a.cos(), a.sin()) * needle], Stroke::new(1.3_f32, green));
        }
    }
    for (x, y) in [(3., 1.), (8., 4.), (4., 6.)] {
        painter.circle_filled(base + vec2(x, y), 2.6, Color32::from_rgb(206, 48, 52));
    }
}

/// A candle with a flickering flame, standing on `foot`.
pub fn candle(painter: &Painter, foot: Pos2) {
    if !on() {
        return;
    }
    if tet() {
        // A red envelope (lì xì) between two blossom branches.
        let card = Rect::from_min_max(foot + vec2(-9., -26.), foot + vec2(9., 0.));
        painter.rect_filled(card, 3., RED);
        painter.rect_stroke(card, 3., Stroke::new(1.0_f32, GOLD), egui::StrokeKind::Inside);
        painter.add(Shape::convex_polygon(vec![card.left_top(), card.right_top(), card.center_top() + vec2(0., 8.)], Color32::from_rgb(176, 24, 32), Stroke::new(1.0_f32, GOLD)));
        painter.circle_filled(card.center() + vec2(0., 3.), 4.2, GOLD);
        painter.circle_filled(card.center() + vec2(0., 3.), 2., RED);
        sprig(painter, foot + vec2(-8., -1.), 3.3, 20.);
        sprig(painter, foot + vec2(8., -1.), -0.2, 20.);
        return;
    }
    let t = painter.ctx().input(|i| i.time) as f32;
    let flicker = (t * 7.).sin() * 0.6 + (t * 13.).sin() * 0.4;
    painter.rect_filled(Rect::from_min_max(foot + vec2(-4., -20.), foot + vec2(4., 0.)), 2., Color32::from_rgb(240, 228, 204));
    let flame = foot + vec2(flicker * 0.5, -26. - flicker);
    painter.circle_filled(flame, 11., Color32::from_rgb(255, 190, 90).gamma_multiply(0.18));
    painter.circle_filled(flame, 4., Color32::from_rgb(255, 176, 66));
    painter.circle_filled(flame + vec2(0., 1.), 2., Color32::from_rgb(255, 240, 190));
    sprig(painter, foot + vec2(0., -1.), 2.9, 18.);
    sprig(painter, foot + vec2(0., -1.), 0.25, 18.);
}

/// Playing time between two lucky-money envelopes. The server also keeps them 10 minutes apart and 5 a day.
const LIXI_EVERY: f32 = 12. * 60.;

#[derive(Clone, Default)]
struct Lixi {
    /// Seconds of music played since the last envelope dropped.
    played: f32,
    /// The envelope on screen: where it is, how fast it falls, and how long it has lain on the bar.
    drop: Option<(Pos2, f32, f32)>,
    /// Words floating up from an opened envelope.
    words: Vec<(Pos2, String, Color32, f32)>,
}

fn lixi_id() -> egui::Id {
    egui::Id::new("holiday-lixi")
}

/// During Tết, a red envelope drops onto the player bar after every [`LIXI_EVERY`] of music. It can be opened
/// while it falls or as it lies there; it melts away after half a minute. Returns where it was opened.
pub fn lixi(ctx: &egui::Context, bar: Rect, playing: bool) -> Option<Pos2> {
    if !tet() {
        return None;
    }
    let dt = ctx.input(|i| i.stable_dt.min(0.05));
    let mut state: Lixi = ctx.data(|d| d.get_temp(lixi_id())).unwrap_or_default();
    let every = if cfg!(debug_assertions) && std::env::var_os("ROY_LIXI_FAST").is_some() { 5. } else { LIXI_EVERY };
    if playing && state.drop.is_none() {
        state.played += dt;
        if state.played >= every {
            state.played = 0.;
            let x = bar.left() + bar.width() * (0.15 + rnd((ctx.input(|i| i.time) * 10.) as usize, 11) * 0.7);
            state.drop = Some((pos2(x, ctx.content_rect().top() - 40.), 0., 0.));
        }
    }
    let mut opened = None;
    if let Some((at, speed, lain)) = &mut state.drop {
        let ground = bar.top() + 2.;
        if at.y < ground {
            *speed = (*speed + 120. * dt).min(110.);
            at.y = (at.y + *speed * dt).min(ground);
            at.x += (ctx.input(|i| i.time) as f32 * 2.).sin() * 18. * dt;
        } else {
            *lain += dt;
        }
        let fade = (1. - (*lain - 30.).max(0.) / 2.).clamp(0., 1.);
        // An area of its own, so a click opens the envelope instead of reaching what lies under it.
        let size = vec2(26., 34.);
        let shown = egui::Area::new(lixi_id().with("envelope"))
            .order(egui::Order::Foreground)
            .fixed_pos(*at - vec2(size.x / 2., size.y))
            .show(ctx, |ui| {
                let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
                let swing = if *lain > 0. { 0. } else { (ctx.input(|i| i.time) as f32 * 3.).sin() * 0.12 };
                let grow = if response.hovered() { 1.12 } else { 1. };
                envelope(ui.painter(), rect.center_bottom(), grow, swing, fade);
                response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
            });
        if shown.inner {
            opened = Some(*at - vec2(0., size.y));
            state.drop = None;
        } else if fade <= 0. {
            state.drop = None;
        }
    }
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, lixi_id()));
    for (at, text, color, life) in &mut state.words {
        *life -= dt / 2.2;
        at.y -= 26. * dt;
        let alpha = (*life * 2.).clamp(0., 1.);
        painter.text(*at + vec2(1., 1.), egui::Align2::CENTER_BOTTOM, text.as_str(), egui::FontId::proportional(17.), Color32::from_black_alpha((alpha * 200.) as u8));
        painter.text(*at, egui::Align2::CENTER_BOTTOM, text.as_str(), egui::FontId::proportional(17.), color.gamma_multiply(alpha));
    }
    state.words.retain(|w| w.3 > 0.);
    if state.drop.is_some() || !state.words.is_empty() {
        ctx.request_repaint_after(std::time::Duration::from_millis(33));
    } else if playing {
        ctx.request_repaint_after(std::time::Duration::from_secs(1));
    }
    ctx.data_mut(|d| d.insert_temp(lixi_id(), state));
    opened
}

/// Words that float up from where an envelope was opened; gold for a win.
pub fn reveal(ctx: &egui::Context, at: Pos2, text: String, win: bool) {
    let color = if win { GOLD } else { Color32::from_rgb(255, 222, 210) };
    ctx.data_mut(|d| d.get_temp_mut_or_default::<Lixi>(lixi_id()).words.push((at, text, color, 1.)));
}

/// A red envelope (lì xì) standing on `foot`.
fn envelope(painter: &Painter, foot: Pos2, scale: f32, tilt: f32, alpha: f32) {
    let (sin, cos) = tilt.sin_cos();
    let p = |x: f32, y: f32| foot + vec2(x * cos - y * sin, x * sin + y * cos) * scale;
    let (red, gold) = (RED.gamma_multiply(alpha), GOLD.gamma_multiply(alpha));
    painter.circle_filled(p(0., -16.), 20., GOLD.gamma_multiply(0.12 * alpha));
    painter.add(Shape::convex_polygon(vec![p(-11., -32.), p(11., -32.), p(11., 0.), p(-11., 0.)], red, Stroke::new(1.0_f32, gold)));
    painter.add(Shape::convex_polygon(vec![p(-11., -32.), p(11., -32.), p(0., -20.)], Color32::from_rgb(176, 24, 32).gamma_multiply(alpha), Stroke::new(1.0_f32, gold)));
    painter.circle_filled(p(0., -14.), 5., gold);
    painter.circle_filled(p(0., -14.), 2.4, red);
}

#[cfg(test)]
mod tests {
    #[test]
    fn snow_thins_to_nothing_at_both_ends() {
        let depth: Vec<f32> = (0..40).map(|i| super::settled(i, 40, 8.)).collect();
        assert_eq!((depth[0], depth[39]), (0., 0.));
        assert!(depth[3..37].iter().all(|h| *h > 1. && *h <= 8.));
    }
}
