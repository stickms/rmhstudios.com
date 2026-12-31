//! The canvas loop of the three views in space (`hooks/useCanvasStage.ts` and the three `render`s).

use std::cell::{Cell, RefCell};
use std::f64::consts::TAU;
use std::rc::Rc;

use kit::browser::wasm_bindgen::JsCast;
use kit::browser::wasm_bindgen::prelude::Closure;
use kit::browser::{now, window};
use web_sys::{CanvasRenderingContext2d as Ctx, Element, HtmlCanvasElement};

use super::space::{Scene, Spot};
use crate::engine::debt::{accrual_factor, category_index, format_month};
use crate::engine::space;
use crate::engine::stats::value_now;

const PALETTE: [(&str, &str); 8] = [
    ("--kd-cat-food", "rgb(218 118 0)"),
    ("--kd-cat-transit", "rgb(0 98 212)"),
    ("--kd-cat-rent", "rgb(0 168 77)"),
    ("--kd-cat-gear", "rgb(146 0 254)"),
    ("--kd-cat-gambling", "rgb(174 146 0)"),
    ("--kd-cat-emotional", "rgb(186 0 122)"),
    ("--kd-cat-temporal", "rgb(0 166 186)"),
    ("--kd-cat-other", "rgb(229 0 38)"),
];

struct Paint {
    palette: [String; 8],
    ink: String,
    surface: String,
}

fn paint(canvas: &Element) -> Option<Paint> {
    let style = window().get_computed_style(canvas).ok()??;
    let token = |name: &str, or: &str| {
        let value = style.get_property_value(name).unwrap_or_default();
        let value = value.trim();
        if value.starts_with("rgb") || value.starts_with('#') || value.starts_with("color(") {
            value.to_owned()
        } else {
            or.to_owned()
        }
    };
    let ink = style.get_property_value("color").unwrap_or_default();
    Some(Paint {
        palette: PALETTE.map(|(name, or)| token(name, or)),
        ink: if ink.is_empty() { "rgb(20 20 20)".into() } else { ink },
        surface: token("--site-bg", "rgb(255 255 255)"),
    })
}

type Again = Rc<RefCell<Option<Closure<dyn FnMut()>>>>;

/// Begins the loop on the canvas, once. It ends when the canvas is gone.
pub fn follow(root: &Element, scene: &Rc<RefCell<Scene>>) {
    let Ok(Some(found)) = root.query_selector("#kd-canvas:not([data-looped])") else { return };
    let Ok(canvas) = found.dyn_into::<HtmlCanvasElement>() else { return };
    let _ = canvas.set_attribute("data-looped", "");
    let scene = scene.clone();
    scene.borrow_mut().dirty = true;
    let again: Again = Rc::default();
    let held = again.clone();
    let size = Cell::new((0, 0));
    let last = Cell::new(0.0);
    let colours: RefCell<Option<Paint>> = RefCell::default();
    let frame = move || {
        if !canvas.is_connected() {
            held.borrow_mut().take();
            return;
        }
        draw(&canvas, &scene, &size, &last, &colours);
        if let Some(next) = &*held.borrow() {
            let _ = window().request_animation_frame(next.as_ref().unchecked_ref());
        }
    };
    *again.borrow_mut() = Some(Closure::new(frame));
    if let Some(first) = &*again.borrow() {
        let _ = window().request_animation_frame(first.as_ref().unchecked_ref());
    }
}

fn draw(
    canvas: &HtmlCanvasElement,
    scene: &RefCell<Scene>,
    size: &Cell<(i32, i32)>,
    last: &Cell<f64>,
    colours: &RefCell<Option<Paint>>,
) {
    let (width, height) = (canvas.client_width().max(1), canvas.client_height().max(1));
    let mut scene = scene.borrow_mut();
    let resized = size.replace((width, height)) != (width, height);
    let at = now();
    let dt = if last.get() > 0.0 { ((at - last.get()) / 1000.0).min(0.05) } else { 1.0 / 60.0 };
    if !(resized || scene.dirty || scene.animating()) {
        last.set(0.0);
        return;
    }
    last.set(at);
    let dpr = window().device_pixel_ratio().clamp(1.0, 2.0);
    let (w, h) = (f64::from(width), f64::from(height));
    if resized {
        canvas.set_width((w * dpr).round() as u32);
        canvas.set_height((h * dpr).round() as u32);
        colours.replace(paint(canvas));
    }
    let Some(ctx) = canvas.get_context("2d").ok().flatten().and_then(|c| c.dyn_into::<Ctx>().ok()) else { return };
    let _ = ctx.set_transform(dpr, 0.0, 0.0, dpr, w * dpr / 2.0, h * dpr / 2.0);
    ctx.set_line_join("round");
    ctx.clear_rect(-w / 2.0, -h / 2.0, w, h);
    scene.dirty = false;
    let colours = colours.borrow();
    let Some(paint) = &*colours else { return };
    match scene.tab {
        3 => terrain(&ctx, &mut scene, paint, w.min(h), dt),
        4 => hyper(&ctx, &mut scene, paint, w.min(h), dt),
        5 => globe(&ctx, &mut scene, paint, w.min(h), dt, at),
        _ => {}
    }
}

fn polygon(ctx: &Ctx, points: &[(f64, f64)]) {
    ctx.begin_path();
    for (i, (x, y)) in points.iter().enumerate() {
        if i == 0 { ctx.move_to(*x, *y) } else { ctx.line_to(*x, *y) }
    }
    ctx.close_path();
}

fn dot(ctx: &Ctx, x: f64, y: f64, radius: f64) {
    ctx.begin_path();
    let _ = ctx.arc(x, y, radius, 0.0, TAU);
    ctx.fill();
}

fn terrain(ctx: &Ctx, scene: &mut Scene, paint: &Paint, least: f64, dt: f64) {
    const CAMERA: f64 = 3.6;
    const FIELD: f64 = 1.9;
    const BASE: f64 = -0.42;
    if scene.spinning {
        scene.yaw = (scene.yaw + 9.0 * dt) % 360.0;
    }
    let grid = &scene.grid;
    let max = if scene.by_count { grid.max_count } else { grid.max_basis * accrual_factor(scene.now) }.max(1.0);
    let tall: Vec<f64> = grid
        .cells
        .iter()
        .map(|cell| {
            let value = if scene.by_count { cell.count } else { value_now(cell.basis_cents, scene.now) };
            if value <= 0.0 { 0.0 } else { (value / max).sqrt() * 1.15 }
        })
        .collect();
    let radius = least * 0.42 * scene.zoom;
    let (sy, cy) = scene.yaw.to_radians().sin_cos();
    let (sp, cp) = scene.pitch.to_radians().sin_cos();
    let project = |x: f64, y: f64, z: f64| {
        let x1 = x * cy - z * sy;
        let z1 = x * sy + z * cy;
        let y2 = y * cp - z1 * sp;
        let z2 = y * sp + z1 * cp;
        let k = CAMERA / (CAMERA - z2).max(0.6);
        (x1 * k * radius, -y2 * k * radius, z2)
    };
    let flat = |x: f64, y: f64, z: f64| {
        let p = project(x, y, z);
        (p.0, p.1)
    };
    let months = grid.months.len().max(1);
    let (step_x, step_z) = (FIELD / months as f64, FIELD / 8.0);
    let (half_x, half_z) = (step_x * 0.36, step_z * 0.36);
    let place =
        |i: usize| (-FIELD / 2.0 + ((i / 8) as f64 + 0.5) * step_x, -FIELD / 2.0 + ((i % 8) as f64 + 0.5) * step_z);
    let mut spots: Vec<(Spot, f64)> = (0..grid.cells.len())
        .map(|i| {
            let (x, z) = place(i);
            let top = project(x, BASE + tall[i], z);
            (Spot { at: i, x: top.0, y: top.1, depth: top.2, ..Spot::default() }, tall[i])
        })
        .collect();
    kit::js::sort_by(&mut spots, |a, b| a.0.depth.total_cmp(&b.0.depth));

    ctx.save();
    ctx.set_stroke_style_str(&paint.ink);
    ctx.set_global_alpha(0.14);
    ctx.set_line_width(1.0);
    ctx.begin_path();
    let segment = |a: (f64, f64), b: (f64, f64)| {
        ctx.move_to(a.0, a.1);
        ctx.line_to(b.0, b.1);
    };
    for c in 0..=8 {
        let z = -FIELD / 2.0 + f64::from(c) * step_z;
        segment(flat(-FIELD / 2.0, BASE, z), flat(FIELD / 2.0, BASE, z));
    }
    for m in (0..=months).step_by(((months as f64 / 12.0).round() as usize).max(1)) {
        let x = -FIELD / 2.0 + m as f64 * step_x;
        segment(flat(x, BASE, -FIELD / 2.0), flat(x, BASE, FIELD / 2.0));
    }
    ctx.stroke();
    ctx.restore();

    for &(spot, high) in &spots {
        if high <= 0.0 {
            continue;
        }
        let cell = &grid.cells[spot.at];
        let dimmed = scene.filtered(&cell.category);
        let (x, z) = place(spot.at);
        let (y0, y1) = (BASE, BASE + high);
        let a = project(x - half_x, y1, z - half_z);
        let b = project(x + half_x, y1, z - half_z);
        let c = project(x + half_x, y1, z + half_z);
        let d = project(x - half_x, y1, z + half_z);
        let b0 = flat(x + half_x, y0, z - half_z);
        let c0 = flat(x + half_x, y0, z + half_z);
        let d0 = flat(x - half_x, y0, z + half_z);
        let top = [(a.0, a.1), (b.0, b.1), (c.0, c.1), (d.0, d.1)];
        let hovered = scene.hover == Some(spot.at);
        ctx.set_fill_style_str(&paint.palette[spot.at % 8]);
        let face = |points: &[(f64, f64)], alpha: f64| {
            ctx.set_global_alpha(if dimmed { alpha * 0.25 } else { alpha });
            polygon(ctx, points);
            ctx.fill();
        };
        let right_near = b.2 >= c.2;
        face(&top, if hovered { 1.0 } else { 0.95 });
        face(&[top[3], top[2], c0, d0], if right_near { 0.58 } else { 0.72 });
        face(&[top[1], top[2], c0, b0], if right_near { 0.72 } else { 0.58 });
        if hovered {
            ctx.set_global_alpha(1.0);
            ctx.set_stroke_style_str(&paint.surface);
            ctx.set_line_width(2.0);
            polygon(ctx, &top);
            ctx.stroke();
        }
    }
    ctx.set_global_alpha(1.0);

    ctx.save();
    ctx.set_fill_style_str(&paint.ink);
    ctx.set_global_alpha(0.62);
    ctx.set_font("11px system-ui, sans-serif");
    ctx.set_text_align("center");
    ctx.set_text_baseline("middle");
    if let (Some(first), Some(last)) = (grid.months.first(), grid.months.last()) {
        let edge = FIELD / 2.0 + step_z * 0.9;
        let a = flat(-FIELD / 2.0, BASE - 0.1, edge);
        let b = flat(FIELD / 2.0, BASE - 0.1, edge);
        let _ = ctx.fill_text(&format_month(*first), a.0, a.1);
        let _ = ctx.fill_text(&format_month(*last), b.0, b.1);
    }
    ctx.restore();
    scene.spots = spots.into_iter().filter(|s| s.1 > 0.0).map(|s| s.0).collect();
}

fn hyper(ctx: &Ctx, scene: &mut Scene, paint: &Paint, least: f64, dt: f64) {
    if scene.spinning {
        space::advance(&mut scene.rotation, dt);
    }
    let radius = least * 0.34;
    if scene.tesseract {
        let corners: Vec<space::Projected> =
            (0..16).map(|i| space::project(space::corner(i), &scene.rotation, radius)).collect();
        ctx.save();
        ctx.set_line_width(1.0);
        for (a, b, axis) in space::edges() {
            let (a, b) = (&corners[a], &corners[b]);
            let fourth = axis == 3;
            ctx.set_stroke_style_str(if fourth { &paint.palette[6] } else { &paint.ink });
            let depth = f64::midpoint(a.depth, b.depth);
            ctx.set_global_alpha(if fourth { 0.5 } else { 0.22 } * (0.45 + 0.55 * (1.0 - depth.abs().min(1.0))));
            ctx.begin_path();
            ctx.move_to(a.x, a.y);
            ctx.line_to(b.x, b.y);
            ctx.stroke();
        }
        ctx.restore();
    }
    let mut spots: Vec<Spot> = scene
        .data
        .iter()
        .enumerate()
        .map(|(i, datum)| {
            let p = space::project(scene.binding.map(|m| datum.measures[m]), &scene.rotation, radius);
            Spot { at: i, x: p.x, y: p.y, depth: p.depth, w: p.w, radius: (4.2 * p.scale).clamp(2.5, 11.0) }
        })
        .collect();
    kit::js::sort_by(&mut spots, |a, b| a.depth.total_cmp(&b.depth));
    ctx.save();
    for spot in &spots {
        let category = scene.data[spot.at].category;
        let dimmed = scene.filter.iter().any(|on| *on) && !scene.filter[category];
        let near = ((spot.w + 1.6) / 3.2).clamp(0.0, 1.0);
        ctx.set_global_alpha(if dimmed { 0.1 } else { 0.32 + 0.62 * near });
        ctx.set_fill_style_str(&paint.palette[category]);
        dot(ctx, spot.x, spot.y, spot.radius);
        if scene.hover == Some(spot.at) {
            ctx.set_global_alpha(1.0);
            ctx.set_stroke_style_str(&paint.surface);
            ctx.set_line_width(2.0);
            ctx.stroke();
        }
    }
    ctx.restore();
    scene.spots = spots;
}

fn globe(ctx: &Ctx, scene: &mut Scene, paint: &Paint, least: f64, dt: f64, at: f64) {
    let limit = space::PITCH_LIMIT;
    if !scene.touched && scene.spinning {
        scene.yaw += 6.0 * dt;
    } else if scene.velocity.0.abs() > 0.5 || scene.velocity.1.abs() > 0.5 {
        scene.yaw += scene.velocity.0 * dt;
        scene.pitch = (scene.pitch + scene.velocity.1 * dt).clamp(-limit, limit);
        let damp = (-2.4 * dt).exp();
        scene.velocity = (scene.velocity.0 * damp, scene.velocity.1 * damp);
    } else {
        scene.velocity = (0.0, 0.0);
    }
    scene.ripples.retain(|r| (at - r.1) / 1000.0 < space::RIPPLE_LIFE);
    let ripples = scene.ripples.clone();
    let wave = |b: [f64; 3]| -> f64 {
        ripples
            .iter()
            .map(|(r, t0)| {
                let dot = b[0] * r[0] + b[1] * r[1] + b[2] * r[2];
                space::ripple_wave((at - t0) / 1000.0, dot.clamp(-1.0, 1.0).acos())
            })
            .sum()
    };
    let radius = least * 0.38;
    scene.radius = radius;
    let (sy, cy) = scene.yaw.to_radians().sin_cos();
    let (sp, cp) = scene.pitch.to_radians().sin_cos();
    let project = |b: [f64; 3], scale: f64| {
        let (x, y, z) = (b[0] * scale, b[1] * scale, b[2] * scale);
        let x1 = x * cy + z * sy;
        let z1 = -x * sy + z * cy;
        let y2 = y * cp - z1 * sp;
        let z2 = y * sp + z1 * cp;
        let k = space::globe_k(z2);
        (x1 * radius * k, y2 * radius * k, z2)
    };

    ctx.save();
    ctx.set_stroke_style_str(&paint.ink);
    ctx.set_line_width(1.0);
    // One ring: `u` and `v` span its plane, and `oy` lifts it.
    let ring = |u: [f64; 3], v: [f64; 3], oy: f64, major: bool| {
        ctx.set_global_alpha(if major { 0.34 } else { 0.15 });
        ctx.begin_path();
        for s in 0..=space::RING_SAMPLES {
            let (st, ct) = (s as f64 / space::RING_SAMPLES as f64 * TAU).sin_cos();
            let b = [u[0] * ct + v[0] * st, u[1] * ct + v[1] * st + oy, u[2] * ct + v[2] * st];
            let p = project(b, 1.0 + wave(b));
            if s == 0 { ctx.move_to(p.0, p.1) } else { ctx.line_to(p.0, p.1) }
        }
        ctx.stroke();
    };
    for a in space::MERIDIANS {
        let (sa, ca) = a.to_radians().sin_cos();
        ring([ca, 0.0, -sa], [0.0, 1.0, 0.0], 0.0, a == 0.0);
    }
    for latitude in space::PARALLELS {
        let (sl, cl) = latitude.to_radians().sin_cos();
        ring([cl, 0.0, 0.0], [0.0, 0.0, cl], -sl, latitude == 0.0);
    }
    ctx.restore();

    for &(axis, t0) in &ripples {
        let age = (at - t0) / 1000.0;
        let front = space::ripple_front(age);
        if front < 0.06 || front > std::f64::consts::PI - 0.06 {
            continue;
        }
        let fade = 1.0 - age / space::RIPPLE_LIFE;
        let [ax, ay, az] = axis;
        let seed = if ax.abs() < 0.9 {
            [1.0, 0.0, 0.0]
        } else if ay.abs() < 0.9 {
            [0.0, 1.0, 0.0]
        } else {
            [0.0, 0.0, 1.0]
        };
        let mut e1 = [seed[1] * az - seed[2] * ay, seed[2] * ax - seed[0] * az, seed[0] * ay - seed[1] * ax];
        let length = e1.iter().map(|v| v * v).sum::<f64>().sqrt();
        if length > 0.0 {
            e1 = e1.map(|v| v / length);
        }
        let e2 = [ay * e1[2] - az * e1[1], az * e1[0] - ax * e1[2], ax * e1[1] - ay * e1[0]];
        let (sf, cf) = front.sin_cos();
        let swell = 1.0 + space::ripple_wave(age, front);
        ctx.save();
        ctx.set_stroke_style_str(&paint.ink);
        ctx.set_global_alpha(fade * fade * 0.5);
        ctx.set_line_width(1.7);
        ctx.set_line_cap("round");
        ctx.begin_path();
        let mut drawing = false;
        for s in 0..=48 {
            let (st, ct) = (f64::from(s) / 48.0 * TAU).sin_cos();
            let p = project(std::array::from_fn(|i| axis[i] * cf + (e1[i] * ct + e2[i] * st) * sf), swell);
            if p.2 <= 0.0 {
                drawing = false;
                continue;
            }
            if drawing {
                ctx.line_to(p.0, p.1)
            } else {
                ctx.move_to(p.0, p.1)
            }
            drawing = true;
        }
        ctx.stroke();
        ctx.restore();
    }

    let grid = &scene.grid;
    let months = grid.months.len().max(1);
    let max = if scene.by_count { grid.max_count } else { grid.max_basis * accrual_factor(scene.now) }.max(1.0);
    let mut pins: Vec<(Spot, (f64, f64))> = grid
        .cells
        .iter()
        .enumerate()
        .filter(|(_, cell)| cell.count != 0.0)
        .map(|(i, cell)| {
            let value = if scene.by_count { cell.count } else { value_now(cell.basis_cents, scene.now) };
            let anchor = space::anchor(space::category_latitude(i % 8), space::time_longitude(i / 8, months));
            let swell = 1.0 + wave(anchor);
            let base = project(anchor, swell);
            let tip = project(anchor, swell + space::lift(value, max));
            (Spot { at: i, x: tip.0, y: tip.1, depth: base.2, ..Spot::default() }, (base.0, base.1))
        })
        .collect();
    kit::js::sort_by(&mut pins, |a, b| a.0.depth.total_cmp(&b.0.depth));
    for &(pin, base) in &pins {
        let category = category_index(&grid.cells[pin.at].category);
        let dimmed = scene.filtered(&grid.cells[pin.at].category);
        let front = pin.depth > 0.0;
        let alpha = if front { 0.35 + 0.65 * (pin.depth * 1.4).min(1.0) } else { 0.12 };
        ctx.save();
        ctx.set_global_alpha(alpha * if dimmed { 0.25 } else { 1.0 });
        ctx.set_stroke_style_str(&paint.palette[category]);
        ctx.set_line_width(1.5);
        ctx.begin_path();
        ctx.move_to(base.0, base.1);
        ctx.line_to(pin.x, pin.y);
        ctx.stroke();
        let hovered = scene.hover == Some(pin.at);
        ctx.set_fill_style_str(&paint.palette[category]);
        dot(
            ctx,
            pin.x,
            pin.y,
            if hovered {
                5.5
            } else if front {
                3.0
            } else {
                2.0
            },
        );
        if hovered {
            ctx.set_global_alpha(1.0);
            ctx.set_stroke_style_str(&paint.surface);
            ctx.set_line_width(2.0);
            ctx.stroke();
        }
        ctx.restore();
    }
    scene.spots = pins.into_iter().map(|p| p.0).collect();
}
