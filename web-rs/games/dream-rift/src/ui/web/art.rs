//! The pictures made by code (`engine/render/bullets.ts`, `background.ts`, `sprites.ts`): each bullet, fairy and boss
//! is drawn once on a canvas of its own and stamped from there.

use std::f64::consts::PI;

use kit::browser::wasm_bindgen::{JsCast, JsValue};
use kit::js::mulberry32;
use web_sys::{CanvasRenderingContext2d as Ctx, HtmlCanvasElement};

use crate::engine::data::{self, ART, CharConfig, Color, HairStyle, Headpiece, Hsl, Shape, StageTheme, Variant, Wings};
use crate::engine::math::{cos, sin};

const TAU: f64 = PI * 2.0;
/// Bullets are drawn large and stamped small.
pub const SS: f64 = 3.0;

#[derive(Clone)]
pub struct Surface {
    pub canvas: HtmlCanvasElement,
    pub width: f64,
    pub height: f64,
}

fn surface(width: f64, height: f64) -> Option<(Surface, Ctx)> {
    let canvas: HtmlCanvasElement = kit::browser::document().create_element("canvas").ok()?.dyn_into().ok()?;
    let (w, h) = (width.ceil().max(1.0), height.ceil().max(1.0));
    canvas.set_width(w as u32);
    canvas.set_height(h as u32);
    let ctx: Ctx = canvas.get_context("2d").ok()??.dyn_into().ok()?;
    Some((Surface { canvas, width: w, height: h }, ctx))
}

pub fn fill(ctx: &Ctx, style: &str) {
    ctx.set_fill_style_str(style);
}

pub fn stroke(ctx: &Ctx, style: &str) {
    ctx.set_stroke_style_str(style);
}

pub fn circle(ctx: &Ctx, x: f64, y: f64, r: f64) {
    ctx.begin_path();
    let _ = ctx.arc(x, y, r.max(0.0), 0.0, TAU);
}

fn ellipse(ctx: &Ctx, x: f64, y: f64, rx: f64, ry: f64, turn: f64, to: f64) {
    let _ = ctx.ellipse(x, y, rx.max(0.0), ry.max(0.0), turn, 0.0, to);
}

pub fn polygon(ctx: &Ctx, points: &[(f64, f64)]) {
    ctx.begin_path();
    for (i, &(x, y)) in points.iter().enumerate() {
        if i == 0 {
            ctx.move_to(x, y);
        } else {
            ctx.line_to(x, y);
        }
    }
    ctx.close_path();
}

pub fn star(ctx: &Ctx, x: f64, y: f64, outer: f64, inner: f64, spikes: u32) {
    let points: Vec<(f64, f64)> = (0..spikes * 2)
        .map(|k| {
            let r = if k % 2 == 0 { outer } else { inner };
            let a = (PI / f64::from(spikes)) * f64::from(k) - PI / 2.0;
            (x + cos(a) * r, y + sin(a) * r)
        })
        .collect();
    polygon(ctx, &points);
}

pub fn radial(ctx: &Ctx, inner: (f64, f64, f64), outer: (f64, f64, f64), stops: &[(f64, &str)]) {
    if let Ok(g) = ctx.create_radial_gradient(inner.0, inner.1, inner.2.max(0.0), outer.0, outer.1, outer.2.max(0.0)) {
        for &(at, color) in stops {
            let _ = g.add_color_stop(at as f32, color);
        }
        ctx.set_fill_style_canvas_gradient(&g);
    }
}

pub fn linear(ctx: &Ctx, from: (f64, f64), to: (f64, f64), stops: &[(f64, &str)]) {
    let g = ctx.create_linear_gradient(from.0, from.1, to.0, to.1);
    for &(at, color) in stops {
        let _ = g.add_color_stop(at as f32, color);
    }
    ctx.set_fill_style_canvas_gradient(&g);
}

/// `#rrggbb` with an alpha; anything else as it is.
pub fn hex_a(hex: &str, a: f64) -> String {
    let Some(digits) = hex.strip_prefix('#') else { return hex.to_owned() };
    let part = |at: usize| digits.get(at..at + 2).and_then(|d| u8::from_str_radix(d, 16).ok()).unwrap_or(0).to_string();
    ["rgba(", &part(0), ",", &part(2), ",", &part(4), ",", &kit::js::short(a), ")"].concat()
}

fn hsl(c: Hsl, a: f64) -> String {
    let body = [&kit::js::short(c.h) as &str, " ", &kit::js::short(c.s), "% ", &kit::js::short(c.l), "%"].concat();
    if a >= 1.0 { ["hsl(", &body, ")"].concat() } else { ["hsl(", &body, " / ", &kit::js::short(a), ")"].concat() }
}

fn shade(c: Hsl, dl: f64, ds: f64) -> Hsl {
    Hsl { h: c.h, s: (c.s + ds).clamp(0.0, 100.0), l: (c.l + dl).clamp(0.0, 100.0) }
}

// ── bullets ──

fn soft_glow(ctx: &Ctx, r: f64, body: Hsl) {
    let stops = [(0.0, hsl(shade(body, 12.0, 0.0), 0.55)), (0.5, hsl(body, 0.28)), (1.0, hsl(body, 0.0))];
    radial(
        ctx,
        (0.0, 0.0, 0.0),
        (0.0, 0.0, r),
        &[(stops[0].0, &stops[0].1), (stops[1].0, &stops[1].1), (stops[2].0, &stops[2].1)],
    );
    circle(ctx, 0.0, 0.0, r);
    ctx.fill();
}

fn ball(ctx: &Ctx, r: f64, body: Hsl) {
    let (hx, hy) = (-r * 0.28, -r * 0.3);
    radial(
        ctx,
        (hx, hy, r * 0.05),
        (0.0, 0.0, r),
        &[
            (0.0, "hsl(0 0% 100%)"),
            (0.32, &hsl(shade(body, 30.0, -10.0), 1.0)),
            (0.62, &hsl(body, 1.0)),
            (1.0, &hsl(shade(body, -26.0, 0.0), 1.0)),
        ],
    );
    circle(ctx, 0.0, 0.0, r);
    ctx.fill();
    let rim = (r * 0.12).max(1.0);
    stroke(ctx, &hsl(shade(body, -34.0, 0.0), 0.85));
    ctx.set_line_width(rim);
    circle(ctx, 0.0, 0.0, r - rim * 0.5);
    ctx.stroke();
    fill(ctx, "hsl(0 0% 100% / 0.9)");
    circle(ctx, hx, hy, r * 0.18);
    ctx.fill();
}

fn draw_shape(ctx: &Ctx, shape: Shape, r: f64, body: Hsl) {
    match shape {
        Shape::Pellet => {
            soft_glow(ctx, r * 2.0, body);
            ball(ctx, r, body);
        }
        Shape::Orb | Shape::OrbL | Shape::OrbXL => {
            soft_glow(ctx, r * 1.9, body);
            ball(ctx, r, body);
        }
        Shape::Rice => {
            soft_glow(ctx, r * 2.2, body);
            ctx.save();
            let _ = ctx.scale(1.85, 1.0);
            ball(ctx, r, body);
            ctx.restore();
        }
        Shape::Kunai | Shape::Knife => {
            let kunai = shape == Shape::Kunai;
            soft_glow(ctx, r * if kunai { 2.0 } else { 1.7 }, body);
            let l = r * if kunai { 2.5 } else { 3.2 };
            let w = r * if kunai { 1.05 } else { 0.7 };
            let tail = if kunai {
                [(-l * 0.55, -w), (-l * 0.85, 0.0), (-l * 0.55, w)]
            } else {
                [(-l, -w), (-l * 0.86, 0.0), (-l, w)]
            };
            polygon(ctx, &[(l, 0.0), tail[0], tail[1], tail[2]]);
            let (a, b, at) = if kunai {
                (shade(body, -22.0, 0.0), body, 0.55)
            } else {
                (shade(body, -18.0, 0.0), shade(body, 8.0, 0.0), 0.7)
            };
            linear(ctx, (-l, 0.0), (l, 0.0), &[(0.0, &hsl(a, 1.0)), (at, &hsl(b, 1.0)), (1.0, "hsl(0 0% 100%)")]);
            ctx.fill();
            let edge = if kunai { hsl(shade(body, -34.0, 0.0), 0.85) } else { hsl(shade(body, -30.0, 0.0), 0.8) };
            stroke(ctx, &edge);
            ctx.set_line_width((r * if kunai { 0.16 } else { 0.14 }).max(1.0));
            ctx.stroke();
        }
        Shape::Star => {
            soft_glow(ctx, r * 2.1, body);
            let (outer, inner) = (r * 1.35, r * 0.6);
            star(ctx, 0.0, 0.0, outer, inner, 5);
            fill(ctx, &hsl(body, 1.0));
            ctx.fill();
            stroke(ctx, &hsl(shade(body, -28.0, 0.0), 0.9));
            ctx.set_line_width((r * 0.14).max(1.0));
            ctx.stroke();
            star(ctx, 0.0, 0.0, outer * 0.6, inner * 0.6, 5);
            fill(ctx, "hsl(0 0% 100% / 0.95)");
            ctx.fill();
        }
        Shape::Bubble => {
            soft_glow(ctx, r * 1.7, body);
            radial(
                ctx,
                (0.0, 0.0, r * 0.55),
                (0.0, 0.0, r),
                &[
                    (0.0, &hsl(body, 0.05)),
                    (0.72, &hsl(body, 0.12)),
                    (0.86, &hsl(shade(body, 12.0, 0.0), 1.0)),
                    (1.0, &hsl(shade(body, -10.0, 0.0), 0.7)),
                ],
            );
            circle(ctx, 0.0, 0.0, r);
            ctx.fill();
            let rim = (r * 0.13).max(1.5);
            stroke(ctx, &hsl(shade(body, 18.0, 0.0), 0.9));
            ctx.set_line_width(rim);
            circle(ctx, 0.0, 0.0, r - rim * 0.5);
            ctx.stroke();
            stroke(ctx, "hsl(0 0% 100% / 0.8)");
            ctx.set_line_width((r * 0.1).max(1.0));
            ctx.begin_path();
            let _ = ctx.arc(0.0, 0.0, r * 0.66, PI * 1.05, PI * 1.5);
            ctx.stroke();
        }
        Shape::Amulet => {
            soft_glow(ctx, r * 1.9, body);
            let (w, h, c) = (r * 2.6, r * 1.7, r * 0.35);
            let (x, y) = (-w / 2.0, -h / 2.0);
            ctx.begin_path();
            ctx.move_to(x + c, y);
            let _ = ctx.arc_to(x + w, y, x + w, y + h, c);
            let _ = ctx.arc_to(x + w, y + h, x, y + h, c);
            let _ = ctx.arc_to(x, y + h, x, y, c);
            let _ = ctx.arc_to(x, y, x + w, y, c);
            ctx.close_path();
            linear(
                ctx,
                (0.0, -h / 2.0),
                (0.0, h / 2.0),
                &[(0.0, &hsl(shade(body, 20.0, 0.0), 1.0)), (1.0, &hsl(shade(body, -16.0, 0.0), 1.0))],
            );
            ctx.fill();
            stroke(ctx, "hsl(0 0% 100% / 0.85)");
            ctx.set_line_width((r * 0.16).max(1.0));
            ctx.stroke();
            fill(ctx, "hsl(0 0% 100% / 0.85)");
            ctx.fill_rect(-w * 0.06, -h * 0.3, w * 0.12, h * 0.6);
        }
    }
}

#[derive(Clone)]
pub struct Bullet {
    pub surface: Surface,
    pub radius: f64,
    pub directional: bool,
}

pub fn bullet(shape: Shape, color: Color) -> Option<Bullet> {
    let def = data::shape(shape);
    let body = *ART.bullet_colors.get(color.word())?;
    // Room for the glow, and for long shapes turned round.
    let size = (def.radius * 3.4 * SS * 2.0).ceil();
    let (surface, ctx) = surface(size, size)?;
    let _ = ctx.translate(size / 2.0, size / 2.0);
    let _ = ctx.scale(SS, SS);
    draw_shape(&ctx, shape, def.radius, body);
    Some(Bullet { surface, radius: def.radius, directional: def.directional })
}

pub fn color_hex(color: Color) -> &'static str {
    ART.shot_colors.get(color.word()).map_or("#fff", |t| t.0)
}

// ── the background ──

struct Star {
    x: f64,
    y: f64,
    r: f64,
    speed: f64,
    phase: f64,
}

/// A stage's dreamscape: sky, moon, drifting cloud light, three depths of stars and a shrine's gate.
pub struct Background {
    theme: &'static StageTheme,
    stars: Vec<Star>,
    clouds: Vec<(f64, f64, f64, f64)>,
    moon: (f64, f64),
}

impl Background {
    pub fn new(theme: &'static StageTheme, seed: u32) -> Self {
        let (w, h) = (crate::engine::PLAYFIELD_W, crate::engine::PLAYFIELD_H);
        let mut state = (seed ^ 0x9e37_79b9) as i32;
        let mut rng = move || mulberry32(&mut state);
        let count = ((w * h) / 1400.0).round() as u32;
        let stars = (0..count)
            .map(|_| {
                let layer = rng();
                let (x, y) = (rng() * w, rng() * h * 2.0);
                Star { x, y, r: 0.4 + layer * 1.6, speed: 0.15 + layer * 0.9, phase: rng() * TAU }
            })
            .collect();
        let clouds = (0..5)
            .map(|_| {
                let (x, y) = (rng() * w, rng() * h * 2.0);
                let r = w * (0.4 + rng() * 0.7);
                (x, y, r, 0.08 + rng() * 0.25)
            })
            .collect();
        let moon = (w * (0.62 + rng() * 0.2), h * (0.16 + rng() * 0.14));
        Self { theme, stars, clouds, moon }
    }

    pub fn draw(&self, ctx: &Ctx, scroll: f64, time: f64) {
        let (w, h) = (crate::engine::PLAYFIELD_W, crate::engine::PLAYFIELD_H);
        let t = self.theme;
        let sky: Vec<(f64, &str)> = [0.0, 0.55, 1.0].into_iter().zip(t.sky.0.iter().map(|c| c.0)).collect();
        linear(ctx, (0.0, 0.0), (0.0, h), &sky);
        ctx.fill_rect(0.0, 0.0, w, h);
        let (mx, my) = self.moon;
        radial(
            ctx,
            (mx, my, 2.0),
            (mx, my, 34.0),
            &[(0.0, "rgba(255,255,255,0.95)"), (0.5, "rgba(255,247,230,0.8)"), (1.0, "rgba(255,247,230,0)")],
        );
        circle(ctx, mx, my, 34.0);
        ctx.fill();
        let _ = ctx.set_global_composite_operation("lighter");
        for &(x, y, r, speed) in &self.clouds {
            let y = (y - scroll * speed).rem_euclid(h * 2.0) - h * 0.5;
            radial(
                ctx,
                (x, y, 0.0),
                (x, y, r),
                &[(0.0, &hex_a(&t.glow, 0.16)), (0.5, &hex_a(&t.glow, 0.06)), (1.0, &hex_a(&t.glow, 0.0))],
            );
            circle(ctx, x, y, r);
            ctx.fill();
        }
        for s in &self.stars {
            let y = (s.y - scroll * s.speed).rem_euclid(h * 1.1);
            let twinkle = 0.55 + 0.45 * sin(time * 0.004 * s.speed + s.phase);
            fill(ctx, &hex_a(&t.star, twinkle * (0.5 + s.r * 0.3)));
            circle(ctx, s.x, y, s.r);
            ctx.fill();
        }
        let _ = ctx.set_global_composite_operation("source-over");

        let base = h - 18.0 + sin(scroll * 0.002) * 4.0;
        fill(ctx, &t.silhouette);
        ctx.set_global_alpha(0.85);
        ctx.begin_path();
        ctx.move_to(0.0, h);
        ctx.line_to(0.0, base);
        for i in 0..=6 {
            let x = (f64::from(i) / 6.0) * w;
            ctx.line_to(x, base - (8.0 + f64::from((i * 37) % 26)));
        }
        ctx.line_to(w, h);
        ctx.close_path();
        ctx.fill();
        let (gx, gy) = (w * 0.5, h - 6.0);
        ctx.fill_rect(gx - 26.0, gy - 30.0, 4.0, 30.0);
        ctx.fill_rect(gx + 22.0, gy - 30.0, 4.0, 30.0);
        ctx.fill_rect(gx - 34.0, gy - 32.0, 68.0, 4.0);
        ctx.fill_rect(gx - 30.0, gy - 24.0, 60.0, 3.0);
        ctx.set_global_alpha(1.0);
    }
}

// ── fairies and bosses ──

fn px(ctx: &Ctx, color: &str, x: f64, y: f64, w: f64, h: f64) {
    fill(ctx, color);
    ctx.fill_rect((x + 0.5).floor(), (y + 0.5).floor(), (w + 0.5).floor(), (h + 0.5).floor());
}

/// Two frames of wings beating.
pub fn fairy(variant: Variant, tint: &str, accent: &str) -> Vec<Surface> {
    let dark = "#2a1b30";
    [7.0, 5.0]
        .into_iter()
        .filter_map(|wing| {
            let (surface, ctx) = surface(28.0, 28.0)?;
            let ox = 14.0;
            for (color, rx, ry) in [(hex_a("#ffffff", 0.5), 5.0, wing), (hex_a(accent, 0.4), 3.0, wing - 2.0)] {
                fill(&ctx, &color);
                ctx.begin_path();
                ellipse(&ctx, ox - 7.0, 13.0, rx, ry, -0.5, TAU);
                ellipse(&ctx, ox + 7.0, 13.0, rx, ry, 0.5, TAU);
                ctx.fill();
            }
            if variant == Variant::Wisp {
                radial(&ctx, (ox, 13.0, 1.0), (ox, 13.0, 8.0), &[(0.0, "#fff"), (0.5, tint), (1.0, &hex_a(tint, 0.0))]);
                circle(&ctx, ox, 13.0, 8.0);
                ctx.fill();
            } else {
                px(&ctx, dark, ox - 4.0, 10.0, 8.0, 9.0);
                px(&ctx, tint, ox - 3.0, 10.0, 6.0, 9.0);
                px(&ctx, accent, ox - 3.0, 10.0, 6.0, 1.0);
                px(&ctx, "#ffe0cf", ox - 3.0, 5.0, 6.0, 6.0);
                px(&ctx, tint, ox - 4.0, 3.0, 8.0, 4.0);
                px(&ctx, dark, ox - 4.0, 4.0, 1.0, 5.0);
                px(&ctx, dark, ox + 3.0, 4.0, 1.0, 5.0);
                px(&ctx, "#2a1b2e", ox - 2.0, 7.0, 1.0, 2.0);
                px(&ctx, "#2a1b2e", ox + 1.0, 7.0, 1.0, 2.0);
                if variant == Variant::Sentinel {
                    px(&ctx, accent, ox - 4.0, 1.0, 1.0, 3.0);
                    px(&ctx, accent, ox, 0.0, 1.0, 3.0);
                    px(&ctx, accent, ox + 3.0, 1.0, 1.0, 3.0);
                }
            }
            Some(surface)
        })
        .collect()
}

pub const BOSS_W: f64 = 72.0;
pub const BOSS_H: f64 = 80.0;

fn wings(ctx: &Ctx, t: &data::BossTheme, cx: f64, cy: f64, phase: f64) {
    let spread = 1.0 + phase * 0.12;
    for sign in [-1.0, 1.0] {
        ctx.save();
        let _ = ctx.translate(cx + sign * 10.0, cy + 8.0);
        let _ = ctx.scale(sign * spread, spread);
        match t.wings {
            Wings::Feather => {
                fill(ctx, &hex_a(&t.outfit_light, 0.85));
                for i in 0..5 {
                    let i = f64::from(i);
                    ctx.save();
                    let _ = ctx.rotate(-0.3 - i * 0.28);
                    ctx.begin_path();
                    ellipse(ctx, 14.0, 0.0, 14.0 - i, 4.0, 0.0, TAU);
                    ctx.fill();
                    ctx.restore();
                }
            }
            Wings::Crystal => {
                fill(ctx, &hex_a(&t.accent, 0.7));
                for i in 0..4 {
                    let i = f64::from(i);
                    ctx.save();
                    let _ = ctx.rotate(-0.2 - i * 0.3);
                    polygon(ctx, &[(0.0, 0.0), (22.0 - i * 3.0, -3.0), (20.0 - i * 3.0, 3.0)]);
                    ctx.fill();
                    ctx.restore();
                }
            }
            Wings::Astral => {
                stroke(ctx, &hex_a(&t.accent, 0.7));
                ctx.set_line_width(2.0);
                for i in 0..3 {
                    ctx.begin_path();
                    let _ = ctx.arc(2.0, 0.0, 12.0 + f64::from(i) * 5.0, -1.1, 0.5);
                    ctx.stroke();
                }
                fill(ctx, &hex_a(&t.accent, 0.5));
                for i in 0..6 {
                    let a = -1.0 + f64::from(i) * 0.25;
                    circle(ctx, 2.0 + cos(a) * 18.0, sin(a) * 18.0, 1.6);
                    ctx.fill();
                }
            }
        }
        ctx.restore();
    }
}

fn oval(ctx: &Ctx, color: &str, x: f64, y: f64, rx: f64, ry: f64, to: f64) {
    fill(ctx, color);
    ctx.begin_path();
    ellipse(ctx, x, y, rx, ry, 0.0, to);
    ctx.fill();
}

fn draw_boss(ctx: &Ctx, t: &data::BossTheme, bob: f64, phase: f64) {
    let (cx, cy) = (BOSS_W / 2.0, 30.0 + bob);
    wings(ctx, t, cx, cy, phase);
    oval(ctx, &t.hair_shade, cx, cy + 4.0, 22.0, 30.0, TAU);
    oval(ctx, &t.hair, cx, cy - 4.0, 20.0, 18.0, TAU);
    for (color, top, bottom, low) in [(&t.outfit_shade, 9.0, 26.0, 2.0), (&t.outfit, 7.0, 19.0, 4.0)] {
        fill(ctx, color);
        let y = if low > 3.0 { cy + 9.0 } else { cy + 8.0 };
        polygon(ctx, &[(cx - top, y), (cx + top, y), (cx + bottom, BOSS_H - low), (cx - bottom, BOSS_H - low)]);
        ctx.fill();
    }
    fill(ctx, &t.accent);
    ctx.fill_rect(cx - 8.0, cy + 16.0, 16.0, 2.0);
    fill(ctx, &t.outfit_light);
    for i in (-16..=14).step_by(8) {
        ctx.fill_rect(cx + f64::from(i) + 2.0, cy + 20.0, 1.0, BOSS_H - (cy + 24.0));
    }
    for sign in [-1.0, 1.0] {
        ctx.save();
        let _ = ctx.translate(cx + sign * 8.0, cy + 10.0);
        let _ = ctx.rotate(sign * (0.5 + phase * 0.1));
        fill(ctx, &t.outfit);
        ctx.fill_rect(-3.0, 0.0, 6.0, 18.0);
        fill(ctx, &t.outfit_light);
        ctx.fill_rect(-3.0, 0.0, 6.0, 2.0);
        ctx.restore();
    }
    for sign in [-1.0, 1.0] {
        let (x, y) = (cx + sign * 18.0, cy + 26.0);
        radial(ctx, (x, y, 0.0), (x, y, 7.0), &[(0.0, "#fff"), (0.4, &t.accent), (1.0, &hex_a(&t.accent, 0.0))]);
        circle(ctx, x, y, 7.0);
        ctx.fill();
    }
    oval(ctx, "#ffe0cf", cx, cy, 11.0, 12.0, TAU);
    oval(ctx, "#e8b6a0", cx, cy + 5.0, 11.0, 7.0, PI);
    for x in [cx - 4.0, cx + 4.0] {
        oval(ctx, "#2a1b2e", x, cy, 2.4, 3.4, TAU);
        oval(ctx, &t.eyes, x, cy + 0.5, 1.6, 2.4, TAU);
        fill(ctx, "#fff");
        circle(ctx, x - 0.6, cy - 1.0, 0.9);
        ctx.fill();
    }
    fill(ctx, &t.hair);
    ctx.begin_path();
    ctx.move_to(cx - 13.0, cy - 6.0);
    ctx.quadratic_curve_to(cx, cy - 22.0, cx + 13.0, cy - 6.0);
    ctx.quadratic_curve_to(cx + 7.0, cy - 12.0, cx + 3.0, cy - 2.0);
    ctx.quadratic_curve_to(cx, cy - 16.0, cx - 3.0, cy - 2.0);
    ctx.quadratic_curve_to(cx - 7.0, cy - 12.0, cx - 13.0, cy - 6.0);
    ctx.close_path();
    ctx.fill();
    fill(ctx, &t.hair_shade);
    ctx.fill_rect(cx - 15.0, cy - 5.0, 4.0, 22.0);
    ctx.fill_rect(cx + 11.0, cy - 5.0, 4.0, 22.0);
    fill(ctx, &t.accent);
    polygon(
        ctx,
        &[
            (cx - 10.0, cy - 12.0),
            (cx - 5.0, cy - 20.0),
            (cx, cy - 12.0),
            (cx + 5.0, cy - 20.0),
            (cx + 10.0, cy - 12.0),
        ],
    );
    ctx.fill();
    fill(ctx, "#fff");
    circle(ctx, cx, cy - 14.0, 1.5);
    ctx.fill();
}

/// The boss drawn by code, four frames, for while its sheet is not there.
pub fn boss(theme: usize) -> Vec<Surface> {
    let Some(t) = ART.bosses.0.get(theme % ART.bosses.len().max(1)) else { return Vec::new() };
    [(0.0, 0.0), (-1.5, 1.0), (0.0, 2.0), (1.5, 1.0)]
        .into_iter()
        .filter_map(|(bob, wing)| {
            let (surface, ctx) = surface(BOSS_W, BOSS_H)?;
            draw_boss(&ctx, t, bob, wing);
            Some(surface)
        })
        .collect()
}

// ── the dreamers, for while their sheets are not there ──

pub const CHIBI_W: f64 = 40.0;
pub const CHIBI_H: f64 = 46.0;

struct Pose {
    lean: f64,
    bob: f64,
    sway: f64,
    arm: f64,
}

fn chibi(ctx: &Ctx, c: &CharConfig, o: &Pose) {
    let cx = CHIBI_W / 2.0;
    let (lean, sway) = (o.lean, o.sway);
    let body = 18.0 + o.bob;
    radial(
        ctx,
        (cx, CHIBI_H - 4.0, 0.0),
        (cx, CHIBI_H - 4.0, 9.0),
        &[(0.0, &hex_a(&c.accent, 0.7)), (1.0, &hex_a(&c.accent, 0.0))],
    );
    circle(ctx, cx, CHIBI_H - 4.0, 9.0);
    ctx.fill();

    let top = 6.0;
    match c.hair_style {
        HairStyle::Long => {
            px(ctx, &c.hair_shade, cx - 7.0 + lean + sway, top + 2.0, 14.0, 24.0);
            px(ctx, &c.hair, cx - 7.0 + lean + sway, top + 2.0, 14.0, 4.0);
            px(ctx, &c.hair_shade, cx - 7.0 + lean + sway, top + 24.0, 5.0, 6.0);
            px(ctx, &c.hair_shade, cx + 2.0 + lean + sway, top + 24.0, 5.0, 6.0);
        }
        HairStyle::Twintail => {
            px(ctx, &c.hair_shade, cx - 6.0 + lean, top + 2.0, 12.0, 12.0);
            for x in [cx - 11.0 + lean - sway, cx + 7.0 + lean + sway] {
                px(ctx, &c.hair, x, top + 6.0, 4.0, 22.0);
                px(ctx, &c.hair_shade, x, top + 24.0, 4.0, 4.0);
            }
        }
        HairStyle::Ponytail => {
            px(ctx, &c.hair_shade, cx - 6.0 + lean, top + 2.0, 12.0, 12.0);
            px(ctx, &c.hair, cx + 4.0 + lean + sway, top + 4.0, 5.0, 26.0);
            px(ctx, &c.hair_light, cx + 4.0 + lean + sway, top + 4.0, 5.0, 3.0);
            px(ctx, &c.hair_shade, cx + 4.0 + lean + sway, top + 26.0, 5.0, 4.0);
        }
        HairStyle::Short => {
            px(ctx, &c.hair_shade, cx - 6.0 + lean, top + 2.0, 12.0, 14.0);
            px(ctx, &c.hair, cx - 6.0 + lean, top + 2.0, 12.0, 4.0);
        }
    }

    for x in [cx - 4.0 + lean * 0.5, cx + 1.0 + lean * 0.5] {
        px(ctx, &c.outfit_shade, x, CHIBI_H - 12.0, 3.0, 8.0);
        px(ctx, &c.trim, x, CHIBI_H - 6.0, 3.0, 2.0);
    }
    let sy = body + 9.0;
    let half = cx - 8.0 + lean * 0.5;
    px(ctx, &c.outfit, half, sy, 16.0, 7.0);
    px(ctx, &c.outfit_shade, half, sy + 6.0, 16.0, 2.0);
    px(ctx, &c.outfit_light, half, sy, 16.0, 1.0);
    for i in (-7..=6).step_by(3) {
        px(ctx, &c.outfit_shade, cx + f64::from(i) + lean * 0.5, sy + 1.0, 1.0, 6.0);
    }
    px(ctx, &c.trim, half, sy + 8.0, 16.0, 1.0);
    let tx = cx + lean * 0.6;
    px(ctx, &c.outfit_shade, tx - 5.0, body, 10.0, 10.0);
    px(ctx, &c.outfit, tx - 4.0, body, 8.0, 10.0);
    px(ctx, &c.outfit_light, tx - 4.0, body, 8.0, 1.0);
    px(ctx, &c.trim, tx - 4.0, body, 8.0, 2.0);
    px(ctx, &c.accent, tx - 2.0, body + 1.0, 4.0, 3.0);
    px(ctx, &c.accent, tx - 3.0, body + 2.0, 2.0, 2.0);
    px(ctx, &c.accent, tx + 1.0, body + 2.0, 2.0, 2.0);
    let arm = body + 1.0 - o.arm * 3.0;
    for x in [tx - 8.0, tx + 5.0] {
        px(ctx, &c.trim, x, arm, 3.0, 8.0);
        px(ctx, &c.outfit_light, x, arm, 3.0, 1.0);
        px(ctx, &c.skin, x, arm + 8.0, 3.0, 2.0);
    }

    let hx = cx - 5.0 + lean;
    let hy = body - 10.0;
    px(ctx, &c.skin, hx, hy, 10.0, 9.0);
    px(ctx, &c.skin_shade, hx, hy + 7.0, 10.0, 2.0);
    px(ctx, &c.skin_shade, hx, hy + 1.0, 1.0, 6.0);
    let blush = hex_a(&c.eyes, 0.25);
    px(ctx, &blush, hx + 1.0, hy + 5.0, 2.0, 1.0);
    px(ctx, &blush, hx + 7.0, hy + 5.0, 2.0, 1.0);
    for x in [hx + 2.0, hx + 6.0] {
        px(ctx, "#2a1b2e", x, hy + 3.0, 2.0, 3.0);
        px(ctx, &c.eyes, x, hy + 4.0, 2.0, 2.0);
        px(ctx, "#ffffff", x, hy + 3.0, 1.0, 1.0);
    }
    px(ctx, &c.skin_shade, hx + 4.0, hy + 7.0, 2.0, 1.0);

    let fx = cx - 6.0 + lean;
    px(ctx, &c.hair, fx, hy - 2.0, 12.0, 5.0);
    px(ctx, &c.hair_light, fx, hy - 2.0, 12.0, 1.0);
    px(ctx, &c.hair, fx, hy + 2.0, 2.0, 4.0);
    px(ctx, &c.hair, cx - 1.0 + lean, hy + 2.0, 2.0, 3.0);
    px(ctx, &c.hair, fx + 10.0, hy + 2.0, 2.0, 4.0);
    px(ctx, &c.hair_shade, fx - 1.0, hy, 2.0, 9.0);
    px(ctx, &c.hair_shade, fx + 11.0, hy, 2.0, 9.0);
    px(ctx, &c.hair_light, fx - 1.0, hy, 1.0, 2.0);

    match c.headpiece {
        Headpiece::Bow => {
            px(ctx, &c.accent, cx - 8.0 + lean, hy - 3.0, 3.0, 4.0);
            px(ctx, "#fff", cx - 7.0 + lean, hy - 2.0, 1.0, 1.0);
            px(ctx, &c.accent, cx + 5.0 + lean, hy - 3.0, 3.0, 4.0);
            px(ctx, "#fff", cx + 6.0 + lean, hy - 2.0, 1.0, 1.0);
            px(ctx, &c.accent, cx - 1.0 + lean, hy - 4.0, 2.0, 2.0);
        }
        Headpiece::Hat => {
            let x = cx - 8.0 + lean + sway * 0.5;
            px(ctx, &c.outfit_shade, x, hy - 1.0, 16.0, 2.0);
            px(ctx, &c.outfit, x + 3.0, hy - 6.0, 10.0, 5.0);
            px(ctx, &c.outfit_shade, x + 5.0, hy - 9.0, 6.0, 4.0);
            px(ctx, &c.accent, x, hy - 1.0, 16.0, 1.0);
            px(ctx, &c.accent, x + 3.0, hy - 3.0, 10.0, 1.0);
        }
        Headpiece::Tiara => {
            px(ctx, &c.accent, cx - 5.0 + lean, hy - 2.0, 10.0, 1.0);
            px(ctx, &c.accent, cx - 1.0 + lean, hy - 4.0, 2.0, 2.0);
            px(ctx, "#fff", cx + lean, hy - 3.0, 1.0, 1.0);
        }
        Headpiece::Circlet => {
            px(ctx, &c.accent, cx - 6.0 + lean, hy - 1.0, 12.0, 1.0);
            px(ctx, &c.accent, cx - 1.0 + lean, hy - 3.0, 2.0, 2.0);
            px(ctx, &c.hair_light, cx - 6.0 + lean, hy - 1.0, 2.0, 1.0);
            px(ctx, &c.hair_light, cx + 4.0 + lean, hy - 1.0, 2.0, 1.0);
        }
    }
}

/// Idle, banking left and banking right.
pub fn dreamer(c: &CharConfig) -> [Vec<Surface>; 3] {
    let pose = |&(lean, bob, sway, arm): &(f64, f64, f64, f64)| {
        let (surface, ctx) = surface(CHIBI_W, CHIBI_H)?;
        chibi(&ctx, c, &Pose { lean, bob, sway, arm });
        Some(surface)
    };
    [
        [(0.0, 0.0, 0.0, 0.0), (0.0, -1.0, 1.0, 0.3), (0.0, 0.0, 0.0, 0.1), (0.0, -1.0, -1.0, 0.3)]
            .iter()
            .filter_map(pose)
            .collect(),
        [(-1.0, 0.0, 2.0, 0.2), (-2.0, 0.0, 3.0, 0.4)].iter().filter_map(pose).collect(),
        [(1.0, 0.0, -2.0, 0.2), (2.0, 0.0, -3.0, 0.4)].iter().filter_map(pose).collect(),
    ]
}

/// The dash pattern of a colour's ring, for the canvas.
pub fn dashes(color: Color) -> JsValue {
    let all = js_sys::Array::new();
    for &n in ART.ring_dash.get(color.word()).map_or(&[][..], |l| l.0) {
        all.push(&JsValue::from_f64(n));
    }
    all.into()
}
