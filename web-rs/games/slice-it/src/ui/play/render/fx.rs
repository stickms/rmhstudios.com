//! What a struck note does (`cut-fx.ts`): cut along a random line, and glass, sparks, dust and a ring from it.
//! Integrated in frames at 60 Hz (`step`), so that a fast display plays it no faster.

use std::f64::consts::{PI, TAU};

use js_sys::Math::random;
use kit::browser::web_sys::CanvasRenderingContext2d as Ctx;

/// One strike's own randomness.
#[derive(Clone, Copy)]
pub struct Cut {
    /// Direction of the cut line, radians.
    pub angle: f64,
    /// How far the line sits off the centre, in radii.
    pub offset: f64,
    /// How far each half tumbles, radians.
    pub spin: f64,
    /// The note's `hit_time`.
    pub at: f64,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Shard,
    Spark,
    Dust,
    Ring,
}

pub struct Fx {
    kind: Kind,
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    rot: f64,
    vr: f64,
    life: f64,
    decay: f64,
    size: f64,
    color: String,
    /// Shards: x, y pairs around the origin.
    points: Vec<f64>,
    edge: Option<String>,
}

pub struct Inks<'a> {
    pub color: &'a str,
    pub paper: &'a str,
    /// The other spot ink, for sparks.
    pub accent: &'a str,
}

/// The most live pieces.
const MAX_FX: usize = 260;

/// How strong a judgement's burst is.
pub fn strength_of(judgement: Option<&str>) -> f64 {
    match judgement {
        Some("MARVELOUS") => 1.0,
        Some("PERFECT") => 0.85,
        Some("GOOD") => 0.4,
        _ => 0.6,
    }
}

pub fn roll_cut(at: f64) -> Cut {
    let spin = 0.22 + random() * 0.38;
    Cut { angle: random() * PI, offset: (random() - 0.5) * 0.36, spin: if random() < 0.5 { spin } else { -spin }, at }
}

/// Breaks a note of this diameter into pieces. `scale` 0 spawns nothing; `flash` allows the sparks and the ring.
#[allow(clippy::too_many_arguments)]
pub fn spawn(
    out: &mut Vec<Fx>,
    cut: &Cut,
    x: f64,
    y: f64,
    size: f64,
    inks: &Inks,
    level: f64,
    scale: f64,
    flash: bool,
) {
    if scale <= 0.0 || out.len() >= MAX_FX {
        return;
    }
    // Tuned for a 56px disc.
    let k = size / 56.0;
    let (dx, dy) = (cut.angle.cos(), cut.angle.sin());
    let (nx, ny) = (-dy, dx);
    let budget = level.max(0.15) * scale;
    let count = |base: f64| (base * budget).round().max(1.0) as u32;
    let piece = |kind, x, y, vx, vy, rot, vr, decay, size, color: &str| Fx {
        kind,
        x,
        y,
        vx,
        vy,
        rot,
        vr,
        life: 1.0,
        decay,
        size,
        color: color.to_owned(),
        points: Vec::new(),
        edge: None,
    };

    // Glass, to both sides of the cut.
    for _ in 0..count(13.0) {
        let side = if random() < 0.5 { -1.0 } else { 1.0 };
        let heading = (ny * side).atan2(nx * side) + (random() - 0.5) * 1.9;
        let speed = (3.0 + random() * 6.5) * k * (0.7 + 0.5 * level);
        let s = size * (0.1 + random() * 0.2);
        let a1 = 1.7 + random() * 1.1;
        let a2 = a1 + 1.5 + random() * 1.4;
        let quad = random() < 0.35;
        let mut points = vec![
            s,
            0.0,
            a1.cos() * s * (0.4 + random() * 0.4),
            a1.sin() * s * (0.4 + random() * 0.4),
            a2.cos() * s * (0.3 + random() * 0.3),
            a2.sin() * s * (0.3 + random() * 0.3),
        ];
        if quad {
            points.push(((a1 + a2) / 2.0 + 2.5).cos() * s * 0.35);
            points.push(((a1 + a2) / 2.0 + 2.5).sin() * s * 0.35);
        }
        let pick = random();
        let color = if pick < 0.62 {
            inks.color
        } else if pick < 0.88 {
            inks.paper
        } else {
            inks.accent
        };
        out.push(Fx {
            points,
            edge: (pick < 0.62).then(|| inks.paper.to_owned()),
            ..piece(
                Kind::Shard,
                x + dx * (random() - 0.5) * size * 0.8,
                y + dy * (random() - 0.5) * size * 0.8,
                heading.cos() * speed,
                heading.sin() * speed,
                random() * TAU,
                (random() - 0.5) * 0.7,
                0.034 + random() * 0.026,
                s,
                color,
            )
        });
    }

    // Sparks off the blade, both ways.
    if flash {
        for _ in 0..count(16.0) {
            let way = if random() < 0.5 { -1.0 } else { 1.0 };
            let heading = (dy * way).atan2(dx * way) + (random() - 0.5) * 0.9;
            let speed = (7.0 + random() * 13.0) * k * (0.7 + 0.4 * level);
            let color = if random() < 0.55 {
                inks.paper
            } else if random() < 0.5 {
                inks.accent
            } else {
                inks.color
            };
            out.push(piece(
                Kind::Spark,
                x + dx * (random() - 0.5) * size * 0.7,
                y + dy * (random() - 0.5) * size * 0.7,
                heading.cos() * speed,
                heading.sin() * speed,
                0.0,
                0.0,
                0.06 + random() * 0.06,
                1.0 + random() * 1.6,
                color,
            ));
        }
    }

    // Square flecks.
    for _ in 0..count(10.0) {
        let heading = random() * TAU;
        let speed = (1.5 + random() * 5.0) * k;
        out.push(piece(
            Kind::Dust,
            x + (random() - 0.5) * size * 0.6,
            y + (random() - 0.5) * size * 0.6,
            heading.cos() * speed,
            heading.sin() * speed,
            random() * TAU,
            (random() - 0.5) * 0.3,
            0.04 + random() * 0.04,
            2.0 + random() * 3.0,
            if random() < 0.5 { inks.color } else { inks.paper },
        ));
    }

    // One ring, quick and hard-edged.
    if flash && level >= 0.5 {
        out.push(piece(Kind::Ring, x, y, 0.0, 0.0, 0.0, 0.0, 0.085, size, inks.paper));
    }
}

pub fn step(list: &mut Vec<Fx>, step: f64) {
    for i in (0..list.len()).rev() {
        let p = &mut list[i];
        p.life -= p.decay * step;
        if p.life <= 0.0 {
            list.swap_remove(i);
            continue;
        }
        p.x += p.vx * step;
        p.y += p.vy * step;
        p.rot += p.vr * step;
        let (drag, gravity): (f64, f64) = match p.kind {
            Kind::Spark => (0.88, 0.0),
            Kind::Shard => (0.915, 0.14),
            Kind::Dust => (0.9, 0.1),
            Kind::Ring => (1.0, 0.0),
        };
        p.vx *= drag.powf(step);
        p.vy *= drag.powf(step);
        p.vy += gravity * step;
    }
}

pub fn draw(ctx: &Ctx, list: &[Fx]) {
    if list.is_empty() {
        return;
    }
    ctx.save();
    ctx.set_shadow_blur(0.0);
    ctx.set_line_join("miter");
    for p in list {
        match p.kind {
            Kind::Shard => {
                ctx.save();
                let _ = ctx.translate(p.x, p.y);
                let _ = ctx.rotate(p.rot);
                ctx.set_global_alpha((p.life * 1.8).min(1.0));
                ctx.begin_path();
                for (i, pair) in p.points.as_chunks::<2>().0.iter().enumerate() {
                    if i == 0 { ctx.move_to(pair[0], pair[1]) } else { ctx.line_to(pair[0], pair[1]) }
                }
                ctx.close_path();
                ctx.set_fill_style_str(&p.color);
                ctx.fill();
                if let Some(edge) = &p.edge {
                    ctx.set_line_width(1.0);
                    ctx.set_stroke_style_str(edge);
                    ctx.stroke();
                }
                ctx.restore();
            }
            Kind::Spark => {
                // A streak along the velocity, longer while it is fast.
                let speed = p.vx.hypot(p.vy);
                let trail = 1.6 + speed * 0.5;
                let mag = if speed == 0.0 { 1.0 } else { speed };
                ctx.set_global_alpha((p.life * 1.5).min(1.0));
                ctx.set_stroke_style_str(&p.color);
                ctx.set_line_width((p.size * (0.4 + 0.6 * p.life)).max(0.6));
                ctx.set_line_cap("butt");
                ctx.begin_path();
                ctx.move_to(p.x - p.vx / mag * trail, p.y - p.vy / mag * trail);
                ctx.line_to(p.x, p.y);
                ctx.stroke();
            }
            Kind::Dust => {
                ctx.set_global_alpha(p.life * p.life);
                ctx.set_fill_style_str(&p.color);
                ctx.save();
                let _ = ctx.translate(p.x, p.y);
                let _ = ctx.rotate(p.rot);
                let s = p.size * (0.5 + 0.5 * p.life);
                ctx.fill_rect(-s / 2.0, -s / 2.0, s, s);
                ctx.restore();
            }
            Kind::Ring => {
                ctx.set_global_alpha(p.life * 0.85);
                ctx.set_stroke_style_str(&p.color);
                ctx.set_line_width(1.0 + 3.5 * p.life);
                ctx.begin_path();
                let _ = ctx.arc(p.x, p.y, p.size / 2.0 * (1.05 + (1.0 - p.life) * 1.7), 0.0, TAU);
                ctx.stroke();
            }
        }
    }
    ctx.restore();
}
