//! What moves on the profile: frames drawn as light borders and nameplates that play their own little scene.
//! All of it is painter work, so a frame is a hairline of light round the card and never a picture laid over
//! the cover behind it.
use eframe::egui::{self, Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, pos2, vec2};
use std::f32::consts::{FRAC_PI_2 as QUARTER, PI, TAU};
use std::time::Duration;

struct Rand(u64);

impl Rand {
    fn new(text: &str) -> Self {
        Self(text.bytes().fold(0x9E37_79B9_7F4A_7C15_u64, |h, b| (h ^ b as u64).wrapping_mul(0x1000_0000_01B3)))
    }
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
}

fn lift(color: Color32, by: f32) -> Color32 {
    let m = |c: u8| (c as f32 + (255. - c as f32) * by) as u8;
    Color32::from_rgb(m(color.r()), m(color.g()), m(color.b()))
}

/// A point `d` (0 to 1, clockwise from the top left) of the way round a rounded rectangle's outline.
fn along(rect: Rect, r: f32, d: f32) -> Pos2 {
    let (w, h) = ((rect.width() - 2. * r).max(0.), (rect.height() - 2. * r).max(0.));
    let arc = QUARTER * r;
    let mut s = d.rem_euclid(1.) * (2. * (w + h) + 4. * arc);
    let (l, t, rt, b) = (rect.left(), rect.top(), rect.right(), rect.bottom());
    let corner = |cx: f32, cy: f32, from: f32, s: f32| pos2(cx + r * (from + s / r.max(0.01)).cos(), cy + r * (from + s / r.max(0.01)).sin());
    if s < w {
        return pos2(l + r + s, t);
    }
    s -= w;
    if s < arc {
        return corner(rt - r, t + r, -QUARTER, s);
    }
    s -= arc;
    if s < h {
        return pos2(rt, t + r + s);
    }
    s -= h;
    if s < arc {
        return corner(rt - r, b - r, 0., s);
    }
    s -= arc;
    if s < w {
        return pos2(rt - r - s, b);
    }
    s -= w;
    if s < arc {
        return corner(l + r, b - r, QUARTER, s);
    }
    s -= arc;
    if s < h {
        return pos2(l, b - r - s);
    }
    s -= h;
    corner(l + r, t + r, 2. * QUARTER, s)
}

fn length(rect: Rect, r: f32) -> f32 {
    2. * ((rect.width() - 2. * r).max(0.) + (rect.height() - 2. * r).max(0.)) + 2. * PI * r
}

/// A four-pointed glint.
fn sparkle(p: &Painter, c: Pos2, size: f32, color: Color32) {
    let mut mesh = Mesh::default();
    mesh.colored_vertex(c, color);
    for i in 0..8 {
        let a = i as f32 * TAU / 8.;
        let reach = if i % 2 == 0 { size } else { size * 0.26 };
        mesh.colored_vertex(c + vec2(a.cos() * reach, a.sin() * reach), color);
    }
    for i in 0..8 {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % 8);
    }
    p.add(Shape::mesh(mesh));
}

/// Light that fades towards the inside of a border, built from a few widening strokes.
fn glow(p: &Painter, rect: Rect, r: f32, color: Color32, depth: f32, strength: f32) {
    for k in 1..=5 {
        p.rect_stroke(rect, r, Stroke::new(1. + depth * k as f32 / 5., color.gamma_multiply(strength / 5.)), StrokeKind::Inside);
    }
}

fn blend(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t.clamp(0., 1.)) as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

/// The colour turned round the wheel, for the far end of a gradient.
fn shifted(color: Color32, turn: f32) -> Color32 {
    let mut hsva = egui::ecolor::Hsva::from(color);
    hsva.h = (hsva.h + turn).rem_euclid(1.);
    hsva.into()
}

/// A border whose colour changes along its length: `tint` gets the way round (0 to 1).
fn ring_stroke(p: &Painter, rect: Rect, r: f32, width: f32, tint: impl Fn(f32) -> Color32) {
    let n = (length(rect, r) / 3.).clamp(24., 260.) as usize;
    let mut last = along(rect, r, 0.);
    for i in 1..=n {
        let d = i as f32 / n as f32;
        let at = along(rect, r, d);
        p.line_segment([last, at], Stroke::new(width, tint(d - 0.5 / n as f32)));
        last = at;
    }
}

/// A bright head with a fading tail running round the border.
fn comet(p: &Painter, rect: Rect, r: f32, head: f32, color: Color32, size: f32) {
    let step = 5. / length(rect, r);
    for n in 0..16 {
        let fade = 1. - n as f32 / 16.;
        p.circle_filled(along(rect, r, head - n as f32 * step), size * (0.35 + 0.65 * fade), color.gamma_multiply(fade * fade));
    }
}

pub(super) fn arc(p: &Painter, c: Pos2, r: f32, from: f32, span: f32, stroke: Stroke) {
    let points: Vec<Pos2> = (0..=14).map(|i| c + vec2((from + span * i as f32 / 14.).cos(), (from + span * i as f32 / 14.).sin()) * r).collect();
    p.add(Shape::line(points, stroke));
}

/// A frame round a card, in the style of its family and the colour worn.
pub fn frame(ui: &egui::Ui, rect: Rect, stem: &str, color: Color32, radius: f32) {
    let t = ui.input(|i| i.time) as f32;
    let p = ui.painter().with_clip_rect(rect.expand(1.));
    let edge = rect.shrink(1.);
    let breathe = 0.5 + 0.5 * (t * 1.7).sin();
    match stem {
        "pixel" => {
            let edge = edge.shrink(0.5);
            p.rect_stroke(edge, 0., Stroke::new(3.0_f32, color), StrokeKind::Inside);
            p.rect_stroke(edge.shrink(3.), 0., Stroke::new(1.0_f32, color.gamma_multiply(0.45)), StrokeKind::Inside);
            for c in [edge.left_top(), edge.right_top(), edge.left_bottom(), edge.right_bottom()] {
                let toward = vec2(if c.x < edge.center().x { 1. } else { -1. }, if c.y < edge.center().y { 1. } else { -1. });
                p.rect_filled(Rect::from_center_size(c + toward * 4., vec2(7., 7.)), 0, lift(color, 0.55));
            }
            // one lit pixel hopping round in whole steps, like a loading light
            let at = along(edge.shrink(1.5), 0., (t * 16.).floor() * 6. / length(edge.shrink(1.5), 0.));
            p.rect_filled(Rect::from_center_size(at, vec2(5., 5.)), 0, Color32::WHITE);
        }
        "gold" => {
            glow(&p, edge, radius, color, 5., 0.28 + 0.12 * breathe);
            let (dark, bright) = (blend(color, Color32::BLACK, 0.4), lift(color, 0.65));
            ring_stroke(&p, edge.shrink(1.), radius, 2.5, |d| blend(dark, bright, 0.5 + 0.5 * (TAU * (d * 3. - t * 0.12)).sin()));
            p.rect_stroke(edge.shrink(5.), (radius - 3.).max(0.), Stroke::new(1.0_f32, color.gamma_multiply(0.45)), StrokeKind::Inside);
            let corners = [(edge.left_top(), 0.), (edge.right_top(), QUARTER), (edge.right_bottom(), 2. * QUARTER), (edge.left_bottom(), 3. * QUARTER)];
            for (c, from) in corners {
                for (k, reach) in [10., 15., 20.].into_iter().enumerate() {
                    arc(&p, c, reach, from, QUARTER, Stroke::new(1.0_f32, color.gamma_multiply(0.7 - k as f32 * 0.18)));
                }
            }
            let phase = (t * 0.16).fract();
            sparkle(&p, along(edge, radius, phase), 6. + 2. * (t * 5.).sin(), Color32::WHITE.gamma_multiply(0.9));
        }
        "ice" => {
            glow(&p, edge, radius, color, 7., 0.22 + 0.2 * breathe);
            ring_stroke(&p, edge.shrink(0.75), radius, 1.8, |d| blend(color, Color32::WHITE, 0.45 + 0.4 * (TAU * (d * 2. + t * 0.1)).sin()));
            for (i, c) in [edge.left_top(), edge.right_top(), edge.right_bottom(), edge.left_bottom()].into_iter().enumerate() {
                let tw = 0.5 + 0.5 * (t * 2.2 + i as f32 * 1.7).sin();
                let toward = vec2(if c.x < edge.center().x { 1. } else { -1. }, if c.y < edge.center().y { 1. } else { -1. });
                sparkle(&p, c + toward * 7., 6. + 5. * tw, lift(color, 0.8).gamma_multiply(0.45 + 0.55 * tw));
            }
            let mut rng = Rand::new("ice");
            for _ in 0..5 {
                let (at, speed) = (rng.next(), 0.04 + rng.next() * 0.05);
                let tw = 0.5 + 0.5 * (t * 3. + at * TAU).sin();
                sparkle(&p, along(edge, radius, at + t * speed), 2.5 * tw + 1., Color32::WHITE.gamma_multiply(tw));
            }
        }
        _ => {
            // neon: a tube of light with two sparks racing round it
            glow(&p, edge, radius, color, 6., 0.4 + 0.25 * breathe);
            let other = shifted(color, 0.14);
            ring_stroke(&p, edge.shrink(1.), radius, 2.4, |d| blend(color, other, 0.5 + 0.5 * (TAU * (d - t * 0.08)).sin()));
            p.rect_stroke(edge.shrink(3.), radius, Stroke::new(1.0_f32, lift(color, 0.6).gamma_multiply(0.45)), StrokeKind::Inside);
            let ring = edge.shrink(1.);
            comet(&p, ring, radius, t * 0.13, lift(color, 0.7), 2.6);
            comet(&p, ring, radius, t * 0.13 + 0.5, lift(color, 0.45), 2.2);
        }
    }
    ui.ctx().request_repaint_after(Duration::from_millis(33));
}

/// A soft band of light sliding across a plate every few seconds.
fn shine(p: &Painter, rect: Rect, t: f32) {
    let cycle = 6.5;
    let phase = (t % cycle) / 1.4;
    if phase > 1. {
        return;
    }
    let eased = phase * phase * (3. - 2. * phase);
    let (band, lean) = (rect.height() * 1.1, rect.height() * 0.7);
    let x = rect.left() - band - lean + eased * (rect.width() + 2. * band + lean);
    let mut mesh = Mesh::default();
    for (i, a) in [0., 0.17, 0.].into_iter().enumerate() {
        let c = Color32::WHITE.gamma_multiply(a);
        mesh.colored_vertex(pos2(x + band * i as f32 / 2., rect.bottom()), c);
        mesh.colored_vertex(pos2(x + lean + band * i as f32 / 2., rect.top()), c);
    }
    mesh.indices.extend([0, 1, 2, 1, 2, 3, 2, 3, 4, 3, 4, 5]);
    p.add(Shape::mesh(mesh));
}

/// Darkens the left of a plate where the name sits, fading out towards the picture.
fn scrim(p: &Painter, rect: Rect) {
    let mut mesh = Mesh::default();
    for (at, alpha) in [(0., 0.86), (0.5, 0.62), (0.92, 0.)] {
        let c = Color32::BLACK.gamma_multiply(alpha);
        mesh.colored_vertex(pos2(rect.left() + rect.width() * at, rect.top()), c);
        mesh.colored_vertex(pos2(rect.left() + rect.width() * at, rect.bottom()), c);
    }
    mesh.indices.extend([0, 1, 2, 1, 2, 3, 2, 3, 4, 3, 4, 5]);
    p.add(Shape::mesh(mesh));
}

/// A short streak with soft ends, used for light travelling along a line.
fn streak(p: &Painter, from: Pos2, long: f32, thick: f32, color: Color32) {
    let mut mesh = Mesh::default();
    for (i, a) in [0., 1., 0.].into_iter().enumerate() {
        let c = color.gamma_multiply(a);
        mesh.colored_vertex(pos2(from.x + long * i as f32 / 2., from.y - thick / 2.), c);
        mesh.colored_vertex(pos2(from.x + long * i as f32 / 2., from.y + thick / 2.), c);
    }
    mesh.indices.extend([0, 1, 2, 1, 2, 3, 2, 3, 4, 3, 4, 5]);
    p.add(Shape::mesh(mesh));
}

fn petal(p: &Painter, c: Pos2, size: f32, turn: f32, color: Color32) {
    let points = (0..10)
        .map(|i| {
            let a = i as f32 * TAU / 10.;
            let (x, y) = (a.cos() * size, a.sin() * size * 0.55);
            c + vec2(x * turn.cos() - y * turn.sin(), x * turn.sin() + y * turn.cos())
        })
        .collect();
    p.add(Shape::convex_polygon(points, color, Stroke::NONE));
}

/// A nameplate: its picture, then the scene that belongs to it playing on top.
pub fn plate(ui: &egui::Ui, rect: Rect, uri: &str, stem: &str, color: Color32, radius: f32) {
    let t = ui.input(|i| i.time) as f32;
    super::App::paint_cover(ui, rect, uri, radius as u8);
    // Nothing moves into the rounded corners, so the plate keeps its outline.
    let p = ui.painter().with_clip_rect(rect.shrink2(vec2(radius, 0.)));
    let (w, h) = (rect.width(), rect.height());
    let at = |x: f32, y: f32| rect.min + vec2(x * w, y * h);
    let mut rng = Rand::new(stem);
    match stem {
        "starfield" => {
            for _ in 0..18 {
                let (x, y, size, phase, speed) = (rng.next(), rng.next(), rng.next(), rng.next(), rng.next());
                let tw = 0.5 + 0.5 * (t * (1.2 + speed * 2.4) + phase * TAU).sin();
                sparkle(&p, at(0.04 + x * 0.92, 0.1 + y * 0.8), (1.5 + size * 3.5) * (0.4 + 0.6 * tw), lift(color, 0.75).gamma_multiply(0.2 + 0.8 * tw));
            }
            let k = (t % 9.) / 1.1;
            if k < 1. {
                let head = at(0.92 - k * 0.55, 0.06 + k * 0.6);
                for n in 0..10 {
                    let fade = 1. - n as f32 / 10.;
                    p.circle_filled(head + vec2(n as f32 * 4.5, -n as f32 * 3.), 1.8 * fade + 0.4, Color32::WHITE.gamma_multiply(fade * (1. - k * 0.6)));
                }
            }
        }
        "sakura" => {
            for _ in 0..9 {
                let (x, speed, phase, size, spin) = (rng.next(), rng.next(), rng.next(), rng.next(), rng.next());
                let progress = (phase + t * 0.045 * (0.7 + speed)).fract();
                let sway = (t * (0.8 + speed) + phase * TAU).sin() * 0.025;
                let c = at(((0.35 + x * 0.65) - progress * 0.18 + sway).rem_euclid(1.), -0.1 + progress * 1.2);
                petal(&p, c, h * (0.07 + size * 0.06), t * (0.6 + spin * 1.6) + phase * TAU, Color32::from_rgb(255, 226, 238).gamma_multiply(0.85 * (progress * PI).sin()));
            }
        }
        "circuit" => {
            for i in 0..6 {
                let (start, speed, phase) = (0.42 + rng.next() * 0.12, 0.07 + rng.next() * 0.12, rng.next());
                let y = 0.1 + 0.8 * (i as f32 + rng.next() * 0.6) / 6.;
                let progress = (phase + t * speed).fract();
                let head = at(start + progress * (0.98 - start), y);
                streak(&p, head - vec2(34., 0.), 34., 2., lift(color, 0.5));
                p.circle_filled(head, 5., color.gamma_multiply(0.22));
                p.circle_filled(head, 2., Color32::WHITE);
            }
        }
        "soundwave" => {
            // The bars of the picture breathe: each strip of that part is drawn a little taller, in turn.
            let image = egui::Image::new(uri.to_owned());
            let uv = super::App::cover_uv(ui, &image, rect);
            if let Some(texture) = image.load_for_size(ui.ctx(), rect.size()).ok().and_then(|poll| poll.texture_id()) {
                let (from, to, strips) = (0.4_f32, 0.97_f32, 56);
                let mut mesh = Mesh::with_texture(texture);
                for i in 0..strips {
                    let (a, b) = (i as f32 / strips as f32, (i + 1) as f32 / strips as f32);
                    let ease = ((a + b) / 2. * PI).sin().sqrt();
                    let beat = 0.5 + 0.5 * (t * 3.2 + i as f32 * 0.7 + (i as f32 * 0.23).sin() * 2.).sin();
                    let half = h / 2. * (1. + ease * (0.06 + 0.3 * beat));
                    let (fa, fb) = (from + (to - from) * a, from + (to - from) * b);
                    let (xa, xb) = (rect.left() + fa * w, rect.left() + fb * w);
                    let (ua, ub) = (uv.left() + fa * uv.width(), uv.left() + fb * uv.width());
                    let first = mesh.vertices.len() as u32;
                    for (x, u) in [(xa, ua), (xb, ub)] {
                        mesh.vertices.push(egui::epaint::Vertex { pos: pos2(x, rect.center().y - half), uv: pos2(u, uv.top()), color: Color32::WHITE });
                        mesh.vertices.push(egui::epaint::Vertex { pos: pos2(x, rect.center().y + half), uv: pos2(u, uv.bottom()), color: Color32::WHITE });
                    }
                    mesh.indices.extend([first, first + 1, first + 2, first + 1, first + 2, first + 3]);
                }
                p.add(Shape::mesh(mesh));
                ui.painter().rect_stroke(rect, radius, Stroke::new(1.0_f32, Color32::from_white_alpha(26)), StrokeKind::Inside);
            }
        }
        "grooves" => {
            let c = at(0.855, 0.5);
            arc(&p, c, h * 0.36, t * 2.4, 1.2, Stroke::new(2.0_f32, Color32::WHITE.gamma_multiply(0.55)));
            arc(&p, c, h * 0.36, t * 2.4 + PI, 0.5, Stroke::new(1.5_f32, Color32::WHITE.gamma_multiply(0.25)));
            let dot = c + vec2((t * 2.4).cos(), (t * 2.4).sin()) * h * 0.2;
            p.circle_filled(dot, 2., Color32::WHITE.gamma_multiply(0.7));
        }
        "sunset" => {
            let (sun, reach) = (at(0.75, 0.54), h * 0.43);
            let swell = 0.6 + 0.4 * (t * 1.1).sin();
            for k in 1..=5 {
                p.circle_filled(sun, reach * (1. + 0.1 * k as f32 * swell), color.gamma_multiply(0.045));
            }
            let shimmer = (t * 0.22).fract();
            streak(&p, at(-0.2 + shimmer * 1.3, 0.8), w * 0.3, 2., Color32::from_rgb(255, 214, 150).gamma_multiply(0.7));
        }
        _ => {}
    }
    scrim(&ui.painter().with_clip_rect(rect), rect);
    shine(&p, rect, t);
    ui.ctx().request_repaint_after(Duration::from_millis(33));
}
