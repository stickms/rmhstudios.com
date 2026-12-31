//! The shapes of the playfield. What is printed is built once into a sprite or a pattern and blitted: path work and
//! blur on every frame are what a busy chart choked on.

use std::collections::HashMap;
use std::f64::consts::{PI, TAU};

use kit::browser::document;
use kit::browser::wasm_bindgen::{JsCast, JsValue};
use kit::browser::web_sys::{CanvasPattern, CanvasRenderingContext2d as Ctx, HtmlCanvasElement};
use kit::js::short;

use super::fx::Cut;
use crate::engine::skins::NoteShape;

const SPRITE_LIMIT: usize = 48;

/// An offscreen canvas of this many pixels, and its 2D context.
pub fn surface(width: u32, height: u32) -> Option<(HtmlCanvasElement, Ctx)> {
    let canvas: HtmlCanvasElement = document().create_element("canvas").ok()?.dyn_into().ok()?;
    canvas.set_width(width);
    canvas.set_height(height);
    let context = context(&canvas)?;
    Some((canvas, context))
}

pub fn context(canvas: &HtmlCanvasElement) -> Option<Ctx> {
    canvas.get_context("2d").ok()??.dyn_into().ok()
}

/// `roundRect` with a radius for each corner, from the top left clockwise. Added to the path.
pub fn round_rect(ctx: &Ctx, x: f64, y: f64, w: f64, h: f64, radii: [f64; 4]) {
    let most = (w.abs() / 2.0).min(h.abs() / 2.0);
    let [a, b, c, d] = radii.map(|r| r.min(most).max(0.0));
    ctx.move_to(x + a, y);
    ctx.line_to(x + w - b, y);
    let _ = ctx.arc_to(x + w, y, x + w, y + b, b);
    ctx.line_to(x + w, y + h - c);
    let _ = ctx.arc_to(x + w, y + h, x + w - c, y + h, c);
    ctx.line_to(x + d, y + h);
    let _ = ctx.arc_to(x, y + h, x, y + h - d, d);
    ctx.line_to(x, y + a);
    let _ = ctx.arc_to(x, y, x + a, y, a);
    ctx.close_path();
}

pub fn circle(ctx: &Ctx, x: f64, y: f64, r: f64) {
    ctx.begin_path();
    let _ = ctx.arc(x, y, r.max(0.0), 0.0, TAU);
}

/// One slanted line, 36px by 5px, that repeats without a seam.
pub fn line_tile(color: &str, alpha: f64, width: f64, dpr: f64) -> Option<HtmlCanvasElement> {
    let (tile, c) = surface((36.0 * dpr).round() as u32, (5.0 * dpr).round() as u32)?;
    let _ = c.scale(dpr, dpr);
    c.set_stroke_style_str(color);
    c.set_global_alpha(alpha);
    c.set_line_width(width);
    for o in [-5.0, 0.0, 5.0] {
        c.begin_path();
        c.move_to(0.0, 5.0 + o);
        c.line_to(36.0, o);
        c.stroke();
    }
    Some(tile)
}

/// One tile pixel on one device pixel, whatever the scale.
pub fn line_pattern(ctx: &Ctx, color: &str, alpha: f64, width: f64, dpr: f64) -> Option<CanvasPattern> {
    let tile = line_tile(color, alpha, width, dpr)?;
    let pattern = ctx.create_pattern_with_html_canvas_element(&tile, "repeat").ok()??;
    let matrix = js_sys::Object::new();
    for (key, value) in [("a", 1.0 / dpr), ("d", 1.0 / dpr)] {
        let _ = js_sys::Reflect::set(&matrix, &JsValue::from_str(key), &value.into());
    }
    let set = js_sys::Reflect::get(&pattern, &"setTransform".into()).ok()?;
    let _ = set.dyn_ref::<js_sys::Function>()?.call1(&pattern, &matrix);
    Some(pattern)
}

#[derive(Default)]
pub struct Sprites {
    notes: HashMap<String, HtmlCanvasElement>,
    patterns: HashMap<String, Option<CanvasPattern>>,
}

fn blit(ctx: &Ctx, sprite: &HtmlCanvasElement, cx: f64, cy: f64, dpr: f64) {
    let span = f64::from(sprite.width()) / dpr;
    let _ = ctx.draw_image_with_html_canvas_element_and_dw_and_dh(sprite, cx - span / 2.0, cy - span / 2.0, span, span);
}

/// A blurred pass under a body.
pub struct Pass<'a> {
    pub color: &'a str,
    pub blur: f64,
}

impl Sprites {
    pub fn forget_patterns(&mut self) {
        self.patterns.clear();
    }

    fn keep(&mut self, key: String, sprite: HtmlCanvasElement) {
        if self.notes.len() >= SPRITE_LIMIT {
            self.notes.clear();
        }
        self.notes.insert(key, sprite);
    }

    /// The printed bodies: a 45, a plain disc, the same in square pixels.
    #[allow(clippy::too_many_arguments)]
    pub fn body(
        &mut self,
        ctx: &Ctx,
        shape: NoteShape,
        cx: f64,
        cy: f64,
        size: f64,
        color: &str,
        paper: &str,
        ink: &str,
        dpr: f64,
    ) {
        let kind = match shape {
            NoteShape::Dot => "dot",
            NoteShape::Pixel => "pixel",
            _ => "disc",
        };
        let key = [kind, "|", &short(size), "|", color, "|", paper, "|", ink, "|", &short(dpr)].concat();
        if let Some(sprite) = self.notes.get(&key) {
            return blit(ctx, sprite, cx, cy, dpr);
        }
        let side = (size * dpr).ceil() as u32 + 4;
        let Some((sprite, s)) = surface(side, side) else { return };
        let _ = s.scale(dpr, dpr);
        let c = f64::from(side) / dpr / 2.0;
        let r = size / 2.0;
        s.set_fill_style_str(color);
        match shape {
            NoteShape::Dot => {
                circle(&s, c, c, r);
                s.fill();
                s.set_fill_style_str(paper);
                circle(&s, c, c, (r * 0.16).max(2.0));
                s.fill();
            }
            NoteShape::Pixel => {
                // An odd number of cells, so that one is the middle.
                let cells = ((size / 4.0).round() as u32 | 1).max(7);
                let cell = size / f64::from(cells);
                let origin = c - size / 2.0;
                let edge = (cell * dpr).ceil() / dpr;
                for iy in 0..cells {
                    for ix in 0..cells {
                        let px = origin + (f64::from(ix) + 0.5) * cell - c;
                        let py = origin + (f64::from(iy) + 0.5) * cell - c;
                        if px * px + py * py <= r * r {
                            s.fill_rect(origin + f64::from(ix) * cell, origin + f64::from(iy) * cell, edge, edge);
                        }
                    }
                }
                let mid = f64::from((cells - 1) / 2);
                s.set_fill_style_str(paper);
                s.fill_rect(origin + mid * cell, origin + mid * cell, cell, cell);
            }
            _ => {
                circle(&s, c, c, r);
                s.fill();
                // The grooves.
                s.set_stroke_style_str("rgba(5, 9, 33, 0.28)");
                s.set_line_width(1.0);
                let mut groove = r * 0.46;
                while groove < r - 1.0 {
                    circle(&s, c, c, groove);
                    s.stroke();
                    groove += 4.0;
                }
                s.set_fill_style_str(paper);
                circle(&s, c, c, r * 0.43);
                s.fill();
                s.set_fill_style_str(ink);
                circle(&s, c, c, (r * 0.107).max(1.5));
                s.fill();
            }
        }
        blit(ctx, &sprite, cx, cy, dpr);
        self.keep(key, sprite);
    }

    /// A struck disc, cut along its own line, the halves sliding apart. `progress` 0 to 1.
    #[allow(clippy::too_many_arguments)]
    pub fn cut_body(
        &mut self,
        ctx: &Ctx,
        shape: NoteShape,
        cx: f64,
        cy: f64,
        size: f64,
        color: &str,
        paper: &str,
        ink: &str,
        dpr: f64,
        progress: f64,
        cut: &Cut,
        crack: bool,
    ) {
        let r = size / 2.0;
        let (dx, dy) = (cut.angle.cos(), cut.angle.sin());
        let (nx, ny) = (-dy, dx);
        let out = 1.0 - (1.0 - progress.min(1.0)).powf(2.2);
        let slide = 2.5 + out * r * 0.9;
        let along = out * r * 0.22;
        let big = r * 3.0;
        let px = cx + nx * cut.offset * r;
        let py = cy + ny * cut.offset * r;
        for side in [-1.0, 1.0] {
            ctx.save();
            let _ = ctx.translate(nx * slide * side + dx * along * side, ny * slide * side + dy * along * side);
            let _ = ctx.translate(cx, cy);
            let _ = ctx.rotate(cut.spin * out * side);
            let _ = ctx.translate(-cx, -cy);
            ctx.begin_path();
            ctx.move_to(px - dx * big, py - dy * big);
            ctx.line_to(px + dx * big, py + dy * big);
            ctx.line_to(px + dx * big + nx * big * side, py + dy * big + ny * big * side);
            ctx.line_to(px - dx * big + nx * big * side, py - dy * big + ny * big * side);
            ctx.close_path();
            ctx.clip();
            self.body(ctx, shape, cx, cy, size, color, paper, ink, dpr);
            ctx.restore();
        }
        if crack && progress < 0.42 {
            let fade = 1.0 - progress / 0.42;
            ctx.save();
            ctx.set_global_alpha(fade);
            ctx.set_stroke_style_str(paper);
            ctx.set_line_width(1.0 + fade * 3.0);
            ctx.set_line_cap("butt");
            ctx.begin_path();
            ctx.move_to(px - dx * r * (1.1 + out), py - dy * r * (1.1 + out));
            ctx.line_to(px + dx * r * (1.1 + out), py + dy * r * (1.1 + out));
            ctx.stroke();
            ctx.restore();
        }
    }

    /// A body with its halo, from a cached sprite.
    #[allow(clippy::too_many_arguments)]
    pub fn halo(
        &mut self,
        ctx: &Ctx,
        shape: NoteShape,
        cx: f64,
        cy: f64,
        size: f64,
        vertical: bool,
        color: &str,
        pass: &Pass,
        dpr: f64,
    ) {
        let kind = (shape as u8).to_string();
        let key = [
            "halo|",
            &kind,
            "|",
            &short(size),
            if vertical { "|v|" } else { "|h|" },
            color,
            "|",
            &short(dpr),
            "|",
            pass.color,
            &short(pass.blur),
        ]
        .concat();
        if let Some(sprite) = self.notes.get(&key) {
            return blit(ctx, sprite, cx, cy, dpr);
        }
        // Canvas shadow blur is in device pixels.
        let side = (2.0 * (size * 0.75 * dpr + pass.blur * 1.7 + 2.0)).ceil() as u32;
        let Some((sprite, s)) = surface(side, side) else { return };
        let _ = s.scale(dpr, dpr);
        let centre = f64::from(side) / dpr / 2.0;
        s.set_fill_style_str(color);
        s.set_shadow_color(pass.color);
        s.set_shadow_blur(pass.blur);
        trace_body(&s, shape, centre, centre, size, vertical);
        s.fill();
        blit(ctx, &sprite, cx, cy, dpr);
        self.keep(key, sprite);
    }

    /// A hold's groove, from the head toward later time. Solid while held.
    #[allow(clippy::too_many_arguments)]
    pub fn groove_tail(
        &mut self,
        ctx: &Ctx,
        x: f64,
        y: f64,
        length: f64,
        thick: f64,
        color: &str,
        vertical: bool,
        held: bool,
        dpr: f64,
    ) {
        let half = thick / 2.0;
        ctx.begin_path();
        if vertical {
            round_rect(ctx, x - half, y - length, thick, length, [half, half, 0.0, 0.0]);
        } else {
            round_rect(ctx, x, y - half, length, thick, [0.0, half, half, 0.0]);
        }
        let pattern = if held {
            None
        } else {
            let key = [color, "|", &short(dpr)].concat();
            if self.patterns.len() >= 24 {
                self.patterns.clear();
            }
            self.patterns.entry(key).or_insert_with(|| line_pattern(ctx, color, 1.0, 2.0, dpr)).clone()
        };
        match pattern {
            Some(pattern) => ctx.set_fill_style_canvas_pattern(&pattern),
            None => ctx.set_fill_style_str(color),
        }
        ctx.fill();
        ctx.set_stroke_style_str(color);
        ctx.set_line_width(1.5);
        ctx.stroke();
    }
}

/// A tap's body for a skin's shape, the same size and centre in every skin, so the target does not move.
pub fn trace_body(ctx: &Ctx, shape: NoteShape, cx: f64, cy: f64, size: f64, vertical: bool) {
    let half = size / 2.0;
    ctx.begin_path();
    match shape {
        NoteShape::Notation => {
            let _ = ctx.ellipse(cx, cy, size * 0.58, size * 0.42, -0.36, 0.0, TAU);
        }
        NoteShape::Dot | NoteShape::Pixel | NoteShape::Disc | NoteShape::Circle => {
            let _ = ctx.arc(cx, cy, half, 0.0, TAU);
        }
        // Across the lane: a bar along the travel is a hold's tail at speed.
        NoteShape::Bar => {
            if vertical {
                round_rect(ctx, cx - size * 0.7, cy - size * 0.22, size * 1.4, size * 0.44, [3.0; 4]);
            } else {
                round_rect(ctx, cx - size * 0.22, cy - size * 0.7, size * 0.44, size * 1.4, [3.0; 4]);
            }
        }
        // Points the way it travels.
        NoteShape::Arrow => {
            let t = size * 0.62;
            if vertical {
                ctx.move_to(cx, cy + t);
                ctx.line_to(cx - t, cy - t * 0.55);
                ctx.line_to(cx, cy - t * 0.15);
                ctx.line_to(cx + t, cy - t * 0.55);
            } else {
                ctx.move_to(cx - t, cy);
                ctx.line_to(cx + t * 0.55, cy - t);
                ctx.line_to(cx + t * 0.15, cy);
                ctx.line_to(cx + t * 0.55, cy + t);
            }
            ctx.close_path();
        }
        NoteShape::Pill => round_rect(ctx, cx - half, cy - half, size, size, [9.0; 4]),
    }
}

/// The bomb under the older skins: an eight-pointed spiked disc.
pub fn spiked_disc(ctx: &Ctx, cx: f64, cy: f64, outer: f64, inner: f64) {
    spikes(ctx, cx, cy, outer, inner, 8);
}

fn spikes(ctx: &Ctx, cx: f64, cy: f64, outer: f64, inner: f64, points: u32) {
    ctx.begin_path();
    for i in 0..points * 2 {
        let radius = if i % 2 == 0 { outer } else { inner };
        let angle = f64::from(i) * PI / f64::from(points) - PI / 2.0;
        let (x, y) = (cx + angle.cos() * radius, cy + angle.sin() * radius);
        if i == 0 { ctx.move_to(x, y) } else { ctx.line_to(x, y) }
    }
    ctx.close_path();
}

/// The printed bomb: a paper star with an ink centre.
pub fn star(ctx: &Ctx, cx: f64, cy: f64, outer: f64, fill: &str, ink: &str) {
    spikes(ctx, cx, cy, outer, outer * 0.38, 6);
    ctx.set_fill_style_str(fill);
    ctx.fill();
    ctx.set_fill_style_str(ink);
    circle(ctx, cx, cy, outer * 0.25);
    ctx.fill();
}

/// A notation head's stem, flags and beam. The stem stands across the travel, a beam runs along it.
#[allow(clippy::too_many_arguments)]
pub fn stem(
    ctx: &Ctx,
    cx: f64,
    cy: f64,
    size: f64,
    flags: u32,
    triplet: bool,
    color: &str,
    vertical: bool,
    beam: f64,
    stem_length: f64,
) {
    let (perp_x, perp_y) = if vertical { (1.0, 0.0) } else { (0.0, -1.0) };
    let (along_x, along_y) = if vertical { (0.0, -1.0) } else { (1.0, 0.0) };
    let base_x = cx + along_x * size * 0.5 + perp_x * size * 0.2;
    let base_y = cy + along_y * size * 0.5 + perp_y * size * 0.2;
    let tip_x = base_x + perp_x * size * stem_length;
    let tip_y = base_y + perp_y * size * stem_length;

    ctx.set_stroke_style_str(color);
    ctx.set_fill_style_str(color);
    ctx.set_line_cap("round");
    ctx.set_line_join("round");
    ctx.set_line_width((size * 0.11).max(2.0));
    ctx.begin_path();
    ctx.move_to(base_x, base_y);
    ctx.line_to(tip_x, tip_y);
    ctx.stroke();

    let step = size * 0.34;
    if beam > 0.0 {
        ctx.set_line_cap("butt");
        ctx.set_line_width(size * 0.26);
        for i in 0..flags {
            let ox = -perp_x * f64::from(i) * step;
            let oy = -perp_y * f64::from(i) * step;
            ctx.begin_path();
            ctx.move_to(tip_x + ox, tip_y + oy);
            ctx.line_to(tip_x + ox + along_x * beam, tip_y + oy + along_y * beam);
            ctx.stroke();
        }
        ctx.set_line_cap("round");
    } else {
        for i in 0..flags {
            let ax = tip_x - perp_x * f64::from(i) * step;
            let ay = tip_y - perp_y * f64::from(i) * step;
            let at = |a: f64, p: f64| {
                (ax + along_x * size * a - perp_x * size * p, ay + along_y * size * a - perp_y * size * p)
            };
            let (c1, p1, c2, p2) = (at(0.85, 0.2), at(0.45, 0.62), at(0.7, 0.22), at(0.0, 0.26));
            ctx.begin_path();
            ctx.move_to(ax, ay);
            ctx.quadratic_curve_to(c1.0, c1.1, p1.0, p1.1);
            ctx.quadratic_curve_to(c2.0, c2.1, p2.0, p2.1);
            ctx.close_path();
            ctx.fill();
        }
    }
    if triplet {
        ctx.set_font(&["bold ", &short((size * 0.44).round()), "px ui-monospace, monospace"].concat());
        ctx.set_text_align("center");
        ctx.set_text_baseline("middle");
        let mid = if beam > 0.0 { beam / 2.0 } else { 0.0 };
        let _ = ctx.fill_text(
            "3",
            tip_x + along_x * mid + perp_x * size * 0.45,
            tip_y + along_y * mid + perp_y * size * 0.45,
        );
        ctx.set_text_baseline("alphabetic");
    }
}

/// A boxed word, a little crooked, printed twice in two inks. Gives half its width.
pub fn stamp(ctx: &Ctx, x: f64, y: f64, text: &str, ink: &str, shadow: &str, scale: f64) -> f64 {
    ctx.save();
    let _ = ctx.translate(x, y);
    let _ = ctx.rotate((-5.0 * PI) / 180.0);
    let font = (22.0 * scale).round();
    ctx.set_font(&["600 ", &short(font), "px \"IBM Plex Mono\", ui-monospace, monospace"].concat());
    ctx.set_text_align("center");
    ctx.set_text_baseline("middle");
    let width = ctx.measure_text(text).map_or(0.0, |m| m.width()) + 26.0 * scale;
    let height = font + 14.0 * scale;
    ctx.set_line_width(3.0);
    ctx.set_stroke_style_str(shadow);
    ctx.stroke_rect(-width / 2.0 + 3.0, -height / 2.0 + 2.0, width, height);
    ctx.set_stroke_style_str(ink);
    ctx.stroke_rect(-width / 2.0, -height / 2.0, width, height);
    ctx.set_fill_style_str(ink);
    let _ = ctx.fill_text(text, 0.0, 1.0);
    ctx.restore();
    width / 2.0
}
