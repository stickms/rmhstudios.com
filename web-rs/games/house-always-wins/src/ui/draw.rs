//! The 2D scenes: `sprites/` and the `render`s of `GameEngine`, `IntroScene` and `WorldScene`. As the TypeScript does,
//! it draws into 1200×768 pixels (400×256 of the world, three times), and the page's canvas shows that as sharp as it
//! is.

use std::cell::RefCell;

use kit::browser::web_sys::{CanvasRenderingContext2d as Ctx, HtmlCanvasElement};
use kit::browser::{Canvas, document};
use wasm_bindgen::JsCast;

use super::Haw;
use crate::engine::data::{CANVAS_H, CANVAS_W, TILE, color as C};
use crate::engine::player::{Anim, Player};
use crate::engine::sim::{Coin, Intro, Scene};
use crate::engine::world::{Crumbling, Ent, World, camera_cone};
use crate::engine::{clamp, collision::cell_at};

const SCALE: f64 = 3.0;
const PI: f64 = std::f64::consts::PI;
const TAU: f64 = std::f64::consts::TAU;

thread_local! {
    /// The picture, and the debt's red edge with the strength it was made for.
    static STAGE: RefCell<Option<(HtmlCanvasElement, Ctx)>> = const { RefCell::new(None) };
    static EDGE: RefCell<Option<(HtmlCanvasElement, i32)>> = const { RefCell::new(None) };
}

fn surface() -> Option<(HtmlCanvasElement, Ctx)> {
    let canvas: HtmlCanvasElement = document().create_element("canvas").ok()?.dyn_into().ok()?;
    canvas.set_width((CANVAS_W * SCALE) as u32);
    canvas.set_height((CANVAS_H * SCALE) as u32);
    let context: Ctx = canvas.get_context("2d").ok()??.dyn_into().ok()?;
    context.set_image_smoothing_enabled(false);
    Some((canvas, context))
}

fn random() -> f64 {
    js_sys::Math::random()
}

fn fill(c: &Ctx, color: &str) {
    c.set_fill_style_str(color);
}

fn rect(c: &Ctx, x: f64, y: f64, w: f64, h: f64, color: &str) {
    fill(c, color);
    c.fill_rect(x, y, w, h);
}

/// `px`: a rectangle on whole pixels.
fn px(c: &Ctx, x: f64, y: f64, w: f64, h: f64, color: &str) {
    rect(c, f64::from(kit::js::round(x)), f64::from(kit::js::round(y)), w, h, color);
}

fn at(x: f64) -> f64 {
    f64::from(kit::js::round(x))
}

fn disc(c: &Ctx, x: f64, y: f64, r: f64, color: &str) {
    fill(c, color);
    c.begin_path();
    let _ = c.arc(x, y, r, 0.0, TAU);
    c.fill();
}

fn ring(c: &Ctx, x: f64, y: f64, r: f64, width: f64, color: &str) {
    c.set_stroke_style_str(color);
    c.set_line_width(width);
    c.begin_path();
    let _ = c.arc(x, y, r, 0.0, TAU);
    c.stroke();
}

fn poly(c: &Ctx, points: &[(f64, f64)], color: &str) {
    fill(c, color);
    c.begin_path();
    for (i, &(x, y)) in points.iter().enumerate() {
        if i == 0 { c.move_to(x, y) } else { c.line_to(x, y) }
    }
    c.close_path();
    c.fill();
}

fn line(c: &Ctx, points: &[(f64, f64)], width: f64, color: &str) {
    c.set_stroke_style_str(color);
    c.set_line_width(width);
    c.begin_path();
    for (i, &(x, y)) in points.iter().enumerate() {
        if i == 0 { c.move_to(x, y) } else { c.line_to(x, y) }
    }
    c.stroke();
}

fn alpha(c: &Ctx, a: f64) {
    c.set_global_alpha(a);
}

pub fn draw(haw: &mut Haw, on: &Canvas) {
    let Some(shown) = on.flat() else { return };
    // Until "Play" there is no picture.
    let Some(scene) = haw.sim.scene else { return };
    STAGE.with_borrow_mut(|stage| {
        if stage.is_none() {
            *stage = surface();
        }
        let Some((picture, c)) = stage.as_ref() else { return };
        let (w, h) = (CANVAS_W * SCALE, CANVAS_H * SCALE);
        rect(c, 0.0, 0.0, w, h, C::BG);
        c.save();
        let _ = c.scale(SCALE, SCALE);
        match scene {
            Scene::Intro => intro(c, &haw.sim.intro, haw),
            Scene::World => world(c, haw),
        }
        c.restore();
        let debt = haw.sim.save.debt;
        if debt > 0.0 {
            edge(c, clamp(debt / 120.0, 0.0, 0.7), w, h);
            // It flickers as the debt mounts.
            if debt > 60.0 && random() < (debt - 60.0) / 800.0 {
                let color = ["rgba(120,10,14,", &kit::js::short(0.04 + random() * 0.05), ")"].concat();
                rect(c, 0.0, 0.0, w, h, &color);
            }
        }
        if haw.sim.fade_alpha > 0.0 {
            rect(c, 0.0, 0.0, w, h, &["rgba(0,0,0,", &kit::js::short(haw.sim.fade_alpha), ")"].concat());
        }
        shown.set_image_smoothing_enabled(false);
        let _ = shown.draw_image_with_html_canvas_element_and_dw_and_dh(picture, 0.0, 0.0, on.width, on.height);
    });
}

fn edge(c: &Ctx, strength: f64, w: f64, h: f64) {
    let bucket = kit::js::round(strength * 24.0);
    EDGE.with_borrow_mut(|edge| {
        if edge.as_ref().is_none_or(|(_, had)| *had != bucket) {
            let Some((canvas, v)) = surface() else { return };
            let Ok(shade) = v.create_radial_gradient(w / 2.0, h / 2.0, w * 0.26, w / 2.0, h / 2.0, w * 0.68) else {
                return;
            };
            let _ = shade.add_color_stop(0.0, "transparent");
            let _ = shade.add_color_stop(1.0, &["rgba(70,8,12,", &kit::js::short(strength), ")"].concat());
            v.set_fill_style_canvas_gradient(&shade);
            v.fill_rect(0.0, 0.0, w, h);
            *edge = Some((canvas, bucket));
        }
        if let Some((canvas, _)) = edge {
            let _ = c.draw_image_with_html_canvas_element(canvas, 0.0, 0.0);
        }
    });
}

fn particles(c: &Ctx, haw: &Haw, cam_x: f64, cam_y: f64) {
    for p in &haw.particles.0 {
        let a = p.life / p.max;
        alpha(c, a.min(1.0));
        let size = at(p.size * a).max(1.0);
        rect(c, at(p.x - cam_x), at(p.y - cam_y), size, size, &p.color);
    }
    alpha(c, 1.0);
}

fn intro(c: &Ctx, intro: &Intro, haw: &Haw) {
    let (cx, cy) = (CANVAS_W / 2.0, CANVAS_H / 2.0);
    let t = intro.t;
    rect(c, 0.0, 0.0, CANVAS_W, CANVAS_H, "#050409");
    if let Ok(g) = c.create_radial_gradient(cx, cy, 10.0, cx, cy, 150.0) {
        let _ = g.add_color_stop(0.0, "#1a1326");
        let _ = g.add_color_stop(1.0, "#050409");
        c.set_fill_style_canvas_gradient(&g);
        c.fill_rect(0.0, 0.0, CANVAS_W, CANVAS_H);
    }
    let coin = cy - 14.0;
    if !intro.landed {
        let w = (t * 9.0).cos().abs() * 12.0 + 2.0;
        let face = (t * 9.0).cos() > 0.0;
        rect(c, at(cx - w / 2.0), at(coin - 7.0), at(w), 14.0, C::CHIP_RIM);
        let side = if face { C::CHIP } else { C::GOLD_DIM };
        rect(c, at(cx - w / 2.0) + 1.0, at(coin - 6.0), (at(w) - 2.0).max(1.0), 12.0, side);
        if w > 8.0 {
            rect(c, cx - 1.0, coin - 3.0, 2.0, 6.0, "#1a1209");
            rect(c, cx - 3.0, coin - 1.0, 6.0, 2.0, "#1a1209");
        }
    } else {
        let bob = (t * 4.0).sin() * 0.5;
        rect(c, cx - 7.0, at(coin + bob), 14.0, 5.0, C::CHIP_RIM);
        rect(c, cx - 6.0, at(coin + 1.0 + bob), 12.0, 3.0, C::CHIP);
        rect(c, cx - 1.0, at(coin + 1.0 + bob), 2.0, 2.0, "#fff3c0");
    }
    particles(c, haw, 0.0, 0.0);
    c.set_text_align("center");
    let say = |text: &str, y: f64, size: &str, color: &str| {
        c.set_font(size);
        fill(c, color);
        let _ = c.fill_text(text, cx, y);
    };
    match intro.phase {
        Coin::Spin => {
            alpha(c, (t / 1.2).min(1.0));
            say("You've been here before.", cy + 28.0, "8px monospace", C::TEXT);
            if t > 1.0 && (t * 4.0).sin() > 0.0 {
                say("press SPACE to call it", cy + 44.0, "6px monospace", C::GOLD_DIM);
            }
        }
        Coin::Land => {
            alpha(c, (t / 0.8).min(1.0));
            say("Heads you wake. Tails you remember.", cy + 28.0, "8px monospace", C::GOLD_BRIGHT);
            if t > 1.2 && (t * 4.0).sin() > 0.0 {
                say("press SPACE to enter the Mirage Royale", cy + 44.0, "6px monospace", C::TEXT_DIM);
            }
        }
        Coin::Leave => {
            alpha(c, (1.0 - intro.leave_timer / 0.6).max(0.0));
            say("Welcome back.", cy + 28.0, "8px monospace", C::GOLD_BRIGHT);
        }
    }
    alpha(c, 1.0);
    if intro.phase == Coin::Leave {
        let a = (intro.leave_timer / 0.6).min(1.0);
        rect(c, 0.0, 0.0, CANVAS_W, CANVAS_H, &["rgba(0,0,0,", &kit::js::short(a), ")"].concat());
    }
}

#[derive(Clone, Copy)]
struct Tint {
    far: &'static str,
    wall: &'static str,
    accent: &'static str,
}

fn tint(theme: &str) -> Tint {
    let (far, wall, accent) = match theme {
        "poker" => ("#0c160f", "#122019", C::NEON_GREEN),
        "slots" => ("#16110a", "#1f1810", C::NEON_GOLD),
        "security" => ("#0b1014", "#101820", C::NEON_CYAN),
        "maintenance" => ("#0d0d10", "#16161c", "#5a5a66"),
        "vault" => ("#0a0710", "#140d1c", C::NEON_PURPLE),
        _ => ("#120c16", "#1b1322", C::GOLD),
    };
    Tint { far, wall, accent }
}

fn backdrop(c: &Ctx, cam_x: f64, cam_y: f64, theme: &str, time: f64) {
    let look = tint(theme);
    let g = c.create_linear_gradient(0.0, 0.0, 0.0, CANVAS_H);
    let _ = g.add_color_stop(0.0, look.far);
    let _ = g.add_color_stop(1.0, C::BG);
    c.set_fill_style_canvas_gradient(&g);
    c.fill_rect(0.0, 0.0, CANVAS_W, CANVAS_H);
    let px0 = -((cam_x * 0.3) % 48.0);
    let py0 = -((cam_y * 0.3) % 48.0);
    let mut y = py0 - 48.0;
    while y < CANVAS_H + 48.0 {
        let mut x = px0 - 48.0;
        while x < CANVAS_W + 48.0 {
            motif(c, x, y, theme, look.accent, time);
            x += 48.0;
        }
        y += 48.0;
    }
}

fn motif(c: &Ctx, x: f64, y: f64, theme: &str, a: &str, time: f64) {
    c.save();
    alpha(c, 0.16);
    match theme {
        "poker" => {
            px(c, x + 22.0, y + 18.0, 4.0, 4.0, a);
            px(c, x + 20.0, y + 20.0, 8.0, 2.0, a);
            px(c, x + 23.0, y + 22.0, 2.0, 4.0, a);
        }
        "slots" => {
            px(c, x + 20.0, y + 16.0, 6.0, 2.0, a);
            px(c, x + 24.0, y + 18.0, 2.0, 8.0, a);
        }
        "security" => {
            px(c, x + 20.0, y + 20.0, 8.0, 1.0, a);
            px(c, x + 24.0, y + 16.0, 1.0, 8.0, a);
            if (time * 2.0 + x).sin() > 0.9 {
                px(c, x + 23.0, y + 19.0, 2.0, 2.0, "#ff5a5a");
            }
        }
        "vault" => {
            px(c, x + 22.0, y + 16.0, 4.0, 4.0, a);
            px(c, x + 20.0, y + 18.0, 8.0, 1.0, a);
        }
        "maintenance" => {
            px(c, x + 18.0, y + 24.0, 12.0, 1.0, a);
            px(c, x + 30.0, y + 18.0, 1.0, 12.0, a);
        }
        _ => {
            px(c, x + 22.0, y + 16.0, 4.0, 4.0, a);
            px(c, x + 24.0, y + 14.0, 1.0, 10.0, a);
        }
    }
    c.restore();
}

fn hash(col: i32, row: i32) -> f64 {
    let n = (f64::from(col) * 127.1 + f64::from(row) * 311.7).sin() * 43758.5453;
    n - n.floor()
}

fn tiles(c: &Ctx, w: &World, theme: &str) {
    let look = tint(theme);
    let t = TILE;
    let (from_col, to_col) = ((w.cam_x / t).floor() as i32 - 1, ((w.cam_x + 400.0) / t).ceil() as i32 + 1);
    let (from_row, to_row) = ((w.cam_y / t).floor() as i32 - 1, ((w.cam_y + 256.0) / t).ceil() as i32 + 1);
    for row in from_row..=to_row {
        for col in from_col..=to_col {
            let cell = cell_at(&w.grid, col, row);
            if cell == b'.' {
                continue;
            }
            let x = at(f64::from(col) * t - w.cam_x);
            let y = at(f64::from(row) * t - w.cam_y);
            match cell {
                b'#' => {
                    px(c, x, y, t, t, C::SOLID);
                    px(c, x + 1.0, y + 1.0, t - 2.0, t - 2.0, look.wall);
                    if cell_at(&w.grid, col, row - 1) != b'#' {
                        px(c, x, y, t, 2.0, C::SOLID_TOP);
                        px(c, x, y, t, 1.0, look.accent);
                        alpha(c, 0.25);
                        px(c, x, y, t, 1.0, "#ffffff");
                        alpha(c, 1.0);
                    }
                    px(c, x, y, 1.0, t, C::SOLID_EDGE);
                    let h = hash(col, row);
                    if h > 0.86 {
                        px(c, x + 6.0, y + 6.0, 2.0, 2.0, look.accent);
                        alpha(c, 0.4);
                        px(c, x + 6.0, y + 6.0, 2.0, 2.0, "#000");
                        alpha(c, 1.0);
                    } else if h < 0.12 {
                        alpha(c, 0.5);
                        px(c, x + 3.0, y + 2.0, 1.0, t - 4.0, C::SOLID_EDGE);
                        alpha(c, 1.0);
                    }
                }
                b'-' => {
                    px(c, x, y, t, 3.0, "#2a2230");
                    px(c, x, y, t, 1.0, look.accent);
                    px(c, x + 2.0, y + 3.0, 2.0, 1.0, "#1a141f");
                    px(c, x + t - 4.0, y + 3.0, 2.0, 1.0, "#1a141f");
                }
                b'^' => spikes(c, x, y, false),
                b'v' => spikes(c, x, y, true),
                b'x' => {
                    let key = [col.to_string(), row.to_string()].join(",");
                    let shaking = w.crumble.iter().any(|(k, s)| *k == key && s.phase == Crumbling::Shake);
                    let sh = if shaking { at((random() - 0.5) * 2.0) } else { 0.0 };
                    px(c, x + sh, y, t, t, "#3a2c1e");
                    px(c, x + 1.0 + sh, y + 1.0, t - 2.0, t - 2.0, "#4a3826");
                    px(c, x + sh, y, t, 1.0, "#6b4e2e");
                    px(c, x + 2.0 + sh, y + 5.0, t - 4.0, 1.0, "#2a1f15");
                    px(c, x + 2.0 + sh, y + 10.0, t - 4.0, 1.0, "#2a1f15");
                    line(
                        c,
                        &[(x + 4.0 + sh, y + 1.0), (x + 7.0 + sh, y + 8.0), (x + 5.0 + sh, y + 15.0)],
                        1.0,
                        "#1a1109",
                    );
                }
                b'%' => {
                    let stacks = [C::NEON_RED, "#2f7d57", "#1f4f8b", "#caa14a"];
                    for r in 0..4 {
                        let which = (i64::from(r) + (x / t).floor() as i64).rem_euclid(4) as usize;
                        let y = y + f64::from(r) * 4.0;
                        px(c, x + 1.0, y, t - 2.0, 3.0, stacks[which]);
                        px(c, x + 1.0, y, t - 2.0, 1.0, "#ffffff22");
                        px(c, x + 3.0, y + 1.0, 1.0, 1.0, "#00000044");
                        px(c, x + t - 4.0, y + 1.0, 1.0, 1.0, "#00000044");
                    }
                    alpha(c, 0.15 * ((w.time * 3.0 + x).sin() + 1.0) / 2.0);
                    px(c, x, y, t, t, "#ffffff");
                    alpha(c, 1.0);
                }
                b'f' => {
                    px(c, x, y, t, t, C::FELT_DARK);
                    px(c, x + 1.0, y + 1.0, t - 2.0, t - 2.0, C::FELT);
                    px(c, x + 3.0, y + 3.0, t - 6.0, t - 6.0, C::FELT_DARK);
                }
                b's' => {
                    px(c, x + 2.0, y, t - 4.0, t, "#241a12");
                    px(c, x + 2.0, y, t - 4.0, 2.0, "#caa14a");
                    px(c, x + 4.0, y + 4.0, t - 8.0, 6.0, "#0c0a08");
                    let symbols = [C::NEON_RED, "#caa14a", C::NEON_GREEN];
                    for i in 0..3 {
                        let s = symbols[((w.time * 6.0).floor() as usize + i) % 3];
                        let drop = (((w.time * 20.0).floor() as usize + i) % 4) as f64;
                        px(c, x + 5.0 + i as f64 * 2.0, y + 5.0 + drop, 1.0, 2.0, s);
                    }
                    px(c, x + t - 4.0, y + 6.0, 1.0, 3.0, "#6b4e2e");
                }
                _ => {}
            }
        }
    }
}

fn spikes(c: &Ctx, x: f64, y: f64, down: bool) {
    let base = if down { y } else { y + TILE };
    let tip = if down { base + 7.0 } else { base - 7.0 };
    for i in 0..4 {
        let sx = x + f64::from(i) * 4.0;
        poly(c, &[(sx, base), (sx + 2.0, tip), (sx + 4.0, base)], C::HAZARD);
    }
    for i in 0..4 {
        let sx = x + f64::from(i) * 4.0 + 1.0;
        px(c, sx, if down { base + 5.0 } else { base - 7.0 }, 2.0, 2.0, C::HAZARD_GLOW);
    }
}

fn world(c: &Ctx, haw: &Haw) {
    let w = &haw.sim.world;
    let room = w.room();
    let (cam_x, cam_y) = (w.cam_x, w.cam_y);
    backdrop(c, cam_x, cam_y, &room.theme, w.time);
    tiles(c, w, &room.theme);
    for d in room.doors.0 {
        if *d.to == *w.room_id {
            continue;
        }
        let lock = w.door_lock(d, &haw.sim.save, &haw.sim.meta);
        let keyed = d.locked_by_key.is_some();
        let state = if keyed {
            "key"
        } else if lock.locked && d.locked_by_ability.is_some() {
            "ability"
        } else if lock.locked {
            "locked"
        } else {
            "open"
        };
        door(c, d.col * TILE - cam_x, d.row * TILE - cam_y, state, w.time);
    }
    for ent in &w.ents {
        entity(c, haw, w, ent);
    }
    for (npc, spec) in w.npcs.iter().zip(room.npcs.0) {
        let x = spec.col * TILE + TILE / 2.0 - cam_x;
        let foot = (spec.row + 2.0) * TILE - cam_y;
        // Each breathes at its own time.
        let t = npc.t + spec.col * 0.37;
        match &*spec.id {
            "dealer" => dealer(c, x, foot, t, npc.facing),
            "janitor" => janitor(c, x, foot, t),
            "witch" => witch(c, x, foot, t),
            "guard" => guard(c, x, foot, t),
            _ => the_house(c, x, foot, t),
        }
    }
    player(c, &w.player, w.player.x - cam_x, w.player.y - cam_y, haw.blink);
    particles(c, haw, cam_x, cam_y);
    if w.fade > 0.0 {
        rect(c, 0.0, 0.0, CANVAS_W, CANVAS_H, &["rgba(4,3,6,", &kit::js::short(w.fade), ")"].concat());
    }
}

fn entity(c: &Ctx, haw: &Haw, w: &World, e: &Ent) {
    let Some(spec) = w.spec(e) else { return };
    let (sx, sy) = (e.x - w.cam_x, e.y - w.cam_y);
    let t = w.time;
    let save = &haw.sim.save;
    match &*spec.kind {
        "chip" if !e.taken => chip(c, sx, sy, t),
        "key" if !e.taken => {
            key(c, sx, sy, t);
            if spec.group.is_some_and(|g| !save.flag(&["puzzle:", &g].concat())) {
                for i in 0..4 {
                    let x = at(sx + 2.0 + f64::from(i) * 3.0) + 0.5;
                    line(c, &[(x, sy - 2.0), (x, sy + 16.0)], 1.0, "#6b6155");
                }
            }
        }
        "ability" if !e.taken => relic(c, sx, sy, t, spec.ability.map_or("", |a| a.0)),
        "lever" => lever(c, sx, sy, e.on),
        "plate" => plate(c, sx, sy, e.pressed, e.lit),
        "mover" => mover(c, sx, sy, spec.length.unwrap_or(3.0), t),
        "laser" => {
            let length = spec.length.unwrap_or(3.0) * TILE;
            let x = e.col * TILE + TILE / 2.0 - w.cam_x;
            let y = e.row * TILE + TILE / 2.0 - w.cam_y;
            laser(c, x, y, length, spec.vertical == Some(true), e.on, t);
        }
        "camera" => {
            let (x, y) = (e.col * TILE - w.cam_x, e.row * TILE - w.cam_y);
            rect(c, at(x + 4.0), at(y + 2.0), 8.0, 5.0, "#2a3038");
            rect(c, at(x + 5.0), at(y + 7.0), 2.0, 2.0, "#ff5a5a");
            let [ax, ay, bx, by, cx, cy] = camera_cone(e.col, e.row);
            let see = |x: f64, y: f64| (x - w.cam_x, y - w.cam_y);
            poly(c, &[see(ax, ay), see(bx, by), see(cx, cy)], "rgba(255,90,90,0.10)");
        }
        "save" => shrine(c, sx, sy, t),
        "sign" => sign(c, sx, sy),
        "slotReel" => reel(c, sx, e.y + TILE - w.cam_y, e.sym as usize),
        "vaultCore" => core(c, sx, sy, t, save.keys),
        "pokerTable" => table(c, sx, sy, t),
        _ => {}
    }
}

fn chip(c: &Ctx, x: f64, y: f64, t: f64) {
    let yy = y + (t * 3.0 + x).sin() * 1.5;
    let w = 6.0 + (t * 4.0 + x).sin().abs() * 2.0;
    let cx = x + 8.0;
    rect(c, at(cx - w / 2.0), at(yy + 4.0), at(w), 6.0, C::CHIP_RIM);
    rect(c, at(cx - w / 2.0) + 1.0, at(yy + 5.0), at(w) - 2.0, 4.0, C::CHIP);
    px(c, cx - 1.0, yy + 6.0, 2.0, 2.0, "#fff3c0");
    alpha(c, 0.25 + 0.15 * (t * 5.0).sin());
    px(c, cx - 4.0, yy + 3.0, 8.0, 8.0, C::CHIP);
    alpha(c, 1.0);
}

fn key(c: &Ctx, x: f64, y: f64, t: f64) {
    let y = y + (t * 2.0).sin() * 2.0;
    alpha(c, 0.2 + 0.1 * (t * 4.0).sin());
    px(c, x + 2.0, y, 12.0, 16.0, C::GOLD);
    alpha(c, 1.0);
    px(c, x + 6.0, y + 2.0, 4.0, 4.0, C::GOLD_BRIGHT);
    px(c, x + 7.0, y + 3.0, 2.0, 2.0, "#1a1209");
    px(c, x + 7.0, y + 6.0, 2.0, 8.0, C::GOLD);
    px(c, x + 7.0, y + 12.0, 4.0, 2.0, C::GOLD);
    px(c, x + 7.0, y + 10.0, 3.0, 1.0, C::GOLD);
    px(c, x + 7.0, y + 6.0, 2.0, 8.0, C::GOLD);
    px(c, x + 7.0, y + 6.0, 1.0, 8.0, C::GOLD_BRIGHT);
}

fn relic(c: &Ctx, x: f64, y: f64, t: f64, ability: &str) {
    let col = match ability {
        "doubleJump" => C::CHIP,
        "dash" => C::NEON_CYAN,
        _ => C::NEON_GREEN,
    };
    let y = y + (t * 2.0).sin() * 2.5;
    alpha(c, 0.18 + 0.12 * (t * 3.0).sin());
    disc(c, x + 8.0, y + 8.0, 11.0, col);
    alpha(c, 1.0);
    for i in 0..4 {
        let a = t * 2.0 + f64::from(i) * PI / 2.0;
        px(c, x + 8.0 + a.cos() * 9.0 - 1.0, y + 8.0 + a.sin() * 9.0 - 1.0, 2.0, 2.0, col);
    }
    if ability == "doubleJump" {
        px(c, x + 4.0, y + 4.0, 8.0, 8.0, C::CHIP);
        px(c, x + 4.0, y + 4.0, 8.0, 1.0, "#fff3c0");
        px(c, x + 6.0, y + 6.0, 4.0, 4.0, C::CHIP_RIM);
        px(c, x + 7.0, y + 6.0, 2.0, 4.0, C::GOLD_BRIGHT);
    } else if ability == "dash" {
        px(c, x + 4.0, y + 3.0, 8.0, 11.0, "#e8e2d0");
        px(c, x + 4.0, y + 3.0, 8.0, 1.0, "#fff");
        px(c, x + 7.0, y + 6.0, 2.0, 2.0, C::NEON_CYAN);
        px(c, x + 6.0, y + 8.0, 4.0, 1.0, C::NEON_CYAN);
        px(c, x + 7.0, y + 9.0, 2.0, 2.0, C::NEON_CYAN);
    } else {
        let glove = "#2f7d57";
        px(c, x + 5.0, y + 5.0, 6.0, 7.0, glove);
        px(c, x + 5.0, y + 4.0, 2.0, 3.0, glove);
        px(c, x + 7.0, y + 3.0, 2.0, 4.0, glove);
        px(c, x + 9.0, y + 4.0, 2.0, 3.0, glove);
        px(c, x + 5.0, y + 5.0, 6.0, 1.0, C::NEON_GREEN);
    }
}

fn lever(c: &Ctx, x: f64, y: f64, on: bool) {
    px(c, x + 5.0, y + 10.0, 6.0, 5.0, "#241a12");
    px(c, x + 5.0, y + 10.0, 6.0, 1.0, "#4a3826");
    let hx = if on { x + 10.0 } else { x + 4.0 };
    line(c, &[(x + 8.0, y + 11.0), (hx + 1.0, y + 4.0)], 2.0, "#6b4e2e");
    px(c, hx, y + 2.0, 3.0, 3.0, if on { C::NEON_GREEN } else { C::NEON_RED });
    if on {
        alpha(c, 0.3);
        px(c, hx - 1.0, y + 1.0, 5.0, 5.0, C::NEON_GREEN);
        alpha(c, 1.0);
    }
}

fn plate(c: &Ctx, x: f64, y: f64, pressed: bool, lit: bool) {
    let top = if pressed { y + 13.0 } else { y + 11.0 };
    px(c, x + 1.0, y + 14.0, TILE - 2.0, 2.0, "#1a141f");
    px(c, x + 2.0, top, TILE - 4.0, 16.0 - (top - y), "#2a2230");
    px(c, x + 2.0, top, TILE - 4.0, 1.0, if lit { C::NEON_GOLD } else { "#473a52" });
    if lit {
        alpha(c, 0.3);
        px(c, x + 2.0, top - 1.0, TILE - 4.0, 2.0, C::NEON_GOLD);
        alpha(c, 1.0);
    }
}

fn mover(c: &Ctx, x: f64, y: f64, tiles: f64, t: f64) {
    let w = tiles * TILE;
    px(c, x, y, w, 6.0, "#241a12");
    px(c, x, y, w, 1.0, C::GOLD);
    px(c, x, y + 5.0, w, 1.0, "#120c08");
    for i in 0..(tiles * 2.0) as i32 {
        let color = if i % 2 == 1 { C::NEON_RED } else { C::CHIP };
        px(c, x + 3.0 + f64::from(i) * 8.0, y + 2.0, 2.0, 2.0, color);
    }
    if (t * 6.0).sin() > 0.0 {
        px(c, x + 2.0, y + 6.0, 2.0, 1.0, C::GOLD);
    } else {
        px(c, x + w - 4.0, y + 6.0, 2.0, 1.0, C::GOLD);
    }
}

fn laser(c: &Ctx, x: f64, y: f64, length: f64, vertical: bool, on: bool, t: f64) {
    px(c, x - 2.0, y - 2.0, 4.0, 4.0, "#2a3038");
    if vertical {
        px(c, x - 2.0, y + length - 2.0, 4.0, 4.0, "#2a3038");
    } else {
        px(c, x + length - 2.0, y - 2.0, 4.0, 4.0, "#2a3038");
    }
    if !on {
        px(c, x - 1.0, y - 1.0, 2.0, 2.0, "#3a2020");
        return;
    }
    let flick = 0.7 + 0.3 * (t * 30.0).sin();
    for (half, a) in [(1.0, flick), (2.0, flick * 0.3)] {
        alpha(c, a);
        if vertical {
            rect(c, at(x - half), at(y), half * 2.0, length, C::LASER);
        } else {
            rect(c, at(x), at(y - half), length, half * 2.0, C::LASER);
        }
    }
    alpha(c, 1.0);
}

fn shrine(c: &Ctx, x: f64, y: f64, t: f64) {
    let (cx, cy) = (x + 8.0, y + 10.0);
    alpha(c, 0.25 + 0.2 * (t * 3.0).sin());
    disc(c, cx, cy, 9.0, C::SAVE);
    alpha(c, 1.0);
    px(c, x + 3.0, y + 14.0, 10.0, 2.0, "#1a2a22");
    ring(c, cx, cy, 5.0, 1.5, C::SAVE);
    let a = t * 2.0;
    px(c, cx + a.cos() * 5.0 - 1.0, cy + a.sin() * 5.0 - 1.0, 2.0, 2.0, C::SAVE);
    px(c, cx - 1.0, cy - 1.0, 2.0, 2.0, C::GOLD_BRIGHT);
}

fn sign(c: &Ctx, x: f64, y: f64) {
    px(c, x + 3.0, y + 4.0, 10.0, 9.0, "#241a12");
    px(c, x + 3.0, y + 4.0, 10.0, 1.0, C::GOLD);
    px(c, x + 5.0, y + 6.0, 6.0, 1.0, "#6b6155");
    px(c, x + 5.0, y + 8.0, 6.0, 1.0, "#6b6155");
    px(c, x + 5.0, y + 10.0, 4.0, 1.0, "#6b6155");
    px(c, x + 7.0, y + 13.0, 2.0, 3.0, "#3a2c1e");
}

fn reel(c: &Ctx, x: f64, y: f64, symbol: usize) {
    px(c, x, y - TILE, TILE, TILE * 2.0, "#1a120a");
    px(c, x, y - TILE, TILE, 2.0, C::GOLD);
    px(c, x + 1.0, y - TILE + 2.0, TILE - 2.0, TILE * 2.0 - 4.0, "#0c0a08");
    let cx = x + 8.0;
    match symbol % 4 {
        0 => {
            px(c, cx - 3.0, y - 4.0, 6.0, 2.0, C::NEON_RED);
            px(c, cx + 1.0, y - 2.0, 2.0, 6.0, C::NEON_RED);
        }
        1 => {
            px(c, cx - 3.0, y + 1.0, 3.0, 3.0, C::NEON_RED);
            px(c, cx + 1.0, y + 1.0, 3.0, 3.0, C::NEON_RED);
            px(c, cx - 1.0, y - 3.0, 1.0, 4.0, "#2f7d57");
        }
        2 => {
            px(c, cx - 2.0, y - 3.0, 4.0, 5.0, C::NEON_GOLD);
            px(c, cx - 3.0, y + 2.0, 6.0, 1.0, C::NEON_GOLD);
            px(c, cx - 1.0, y + 3.0, 2.0, 1.0, C::NEON_GOLD);
        }
        _ => {
            px(c, cx - 1.0, y - 4.0, 2.0, 2.0, C::NEON_CYAN);
            px(c, cx - 3.0, y - 2.0, 6.0, 2.0, C::NEON_CYAN);
            px(c, cx - 1.0, y, 2.0, 2.0, C::NEON_CYAN);
        }
    }
}

fn door(c: &Ctx, x: f64, y: f64, state: &str, t: f64) {
    let (w, h) = (TILE, TILE * 2.0);
    px(c, x, y, w, h, "#160f1c");
    px(c, x + 1.0, y + 1.0, w - 2.0, h - 2.0, C::DOOR);
    px(c, x + 1.0, y + 1.0, w - 2.0, 1.0, "#5e4b68");
    px(c, x + w / 2.0 - 0.5, y + 1.0, 1.0, h - 2.0, "#160f1c");
    let trim = match state {
        "locked" => C::DOOR_LOCKED,
        "key" => C::GOLD_BRIGHT,
        "ability" => C::NEON_CYAN,
        _ => C::GOLD,
    };
    px(c, x + 1.0, y + 1.0, w - 2.0, 2.0, trim);
    px(c, x + 1.0, y + h - 3.0, w - 2.0, 2.0, trim);
    if state == "key" {
        px(c, x + 6.0, y + 12.0, 4.0, 4.0, C::GOLD_BRIGHT);
        px(c, x + 7.0, y + 16.0, 2.0, 4.0, C::GOLD_BRIGHT);
    } else if state == "locked" {
        px(c, x + 6.0, y + 13.0, 4.0, 5.0, "#1a0c0c");
        px(c, x + 7.0, y + 11.0, 2.0, 3.0, "#1a0c0c");
    } else {
        alpha(c, 0.5 + 0.3 * (t * 3.0).sin());
        px(c, x + 7.0, y + 14.0, 2.0, 3.0, trim);
        alpha(c, 1.0);
    }
}

fn table(c: &Ctx, x: f64, y: f64, t: f64) {
    let w = TILE * 3.0;
    px(c, x + 4.0, y + 18.0, 3.0, 12.0, "#2a1c12");
    px(c, x + w - 7.0, y + 18.0, 3.0, 12.0, "#2a1c12");
    let oval = |cy: f64, rx: f64, ry: f64| {
        c.begin_path();
        let _ = c.ellipse(x + w / 2.0, cy, rx, ry, 0.0, 0.0, TAU);
    };
    fill(c, C::FELT_DARK);
    oval(y + 16.0, w / 2.0, 9.0);
    c.fill();
    fill(c, C::FELT);
    oval(y + 15.0, w / 2.0 - 2.0, 7.0);
    c.fill();
    c.set_stroke_style_str(C::GOLD);
    c.set_line_width(1.0);
    oval(y + 15.0, w / 2.0 - 2.0, 7.0);
    c.stroke();
    px(c, x + w / 2.0 - 6.0, y + 12.0, 5.0, 7.0, "#e8e2d0");
    px(c, x + w / 2.0 - 6.0, y + 12.0, 5.0, 1.0, "#fff");
    px(c, x + w / 2.0 + 1.0, y + 12.0, 5.0, 7.0, "#e8e2d0");
    px(c, x + w / 2.0 + 2.0, y + 14.0, 2.0, 2.0, C::NEON_RED);
    px(c, x + w / 2.0 - 5.0, y + 14.0, 2.0, 2.0, "#1a1a1a");
    let glint = ((t * 3.0).sin() + 1.0) / 2.0;
    px(c, x + w - 12.0, y + 11.0, 4.0, 1.0, C::NEON_RED);
    px(c, x + w - 12.0, y + 12.0, 4.0, 1.0, C::CHIP);
    px(c, x + w - 12.0, y + 13.0, 4.0, 1.0, C::NEON_CYAN);
    alpha(c, 0.2 + glint * 0.2);
    px(c, x + w - 13.0, y + 10.0, 6.0, 5.0, C::GOLD);
    alpha(c, 1.0);
}

fn core(c: &Ctx, x: f64, y: f64, t: f64, keys: f64) {
    let (w, h) = (TILE * 3.0, TILE * 4.0);
    let (cx, cy) = (x + w / 2.0, y + h / 2.0);
    let open = keys >= 3.0;
    px(c, x, y, w, h, "#160f1c");
    disc(c, cx, cy, 22.0, "#241a2e");
    ring(c, cx, cy, 22.0, 2.0, C::GOLD);
    let spin = if open { t * 3.0 } else { t * 0.4 };
    for i in 0..8 {
        let a = spin + f64::from(i) * PI / 4.0;
        px(c, cx + a.cos() * 16.0 - 1.0, cy + a.sin() * 16.0 - 1.0, 2.0, 2.0, C::GOLD_DIM);
    }
    for i in 0..3 {
        let a = -PI / 2.0 + (f64::from(i) / 3.0) * TAU;
        let filled = f64::from(i) < keys;
        let (kx, ky) = (cx + a.cos() * 10.0 - 1.5, cy + a.sin() * 10.0 - 1.5);
        px(c, kx, ky, 3.0, 3.0, if filled { C::GOLD_BRIGHT } else { "#3a2c1e" });
        if filled {
            alpha(c, 0.4 + 0.3 * (t * 4.0 + f64::from(i)).sin());
            px(c, kx - 1.0, ky - 1.0, 5.0, 5.0, C::GOLD);
            alpha(c, 1.0);
        }
    }
    alpha(c, if open { 1.0 } else { 0.5 + 0.3 * (t * 2.0).sin() });
    px(c, cx - 2.0, cy - 2.0, 4.0, 4.0, if open { C::NEON_PURPLE } else { C::NEON_RED });
    alpha(c, 1.0);
}

fn dealer(c: &Ctx, cx: f64, foot: f64, t: f64, facing: f64) {
    let x = cx - 6.0;
    let y = foot - 26.0 + (t * 2.0).sin() * 0.5;
    px(c, x + 2.0, y + 10.0, 8.0, 14.0, "#241c2e");
    px(c, x + 2.0, y + 10.0, 8.0, 1.0, "#3a2f47");
    px(c, x + 3.0, y + 12.0, 1.0, 12.0, "#170f1f");
    px(c, x + 5.0, y + 11.0, 2.0, 12.0, "#7a5e2a");
    px(c, x + 5.0, y + 11.0, 2.0, 1.0, "#d4a054");
    let deal = (t * 4.0).sin() * 2.0;
    px(c, x, y + 11.0, 2.0, 6.0, "#1d1626");
    px(c, x + 10.0, y + 11.0, 2.0, 6.0, "#1d1626");
    px(c, x + 10.0, y + 16.0, 2.0, 1.0, "#caa886");
    if (t * 4.0).sin() > 0.3 {
        px(c, x + 12.0 + deal, y + 14.0, 3.0, 2.0, "#e8e2d0");
        px(c, x + 12.0 + deal, y + 14.0, 3.0, 1.0, "#c0392b");
    }
    px(c, x + 4.0, y + 3.0, 5.0, 6.0, "#caa886");
    px(c, x + 4.0, y + 3.0, 5.0, 2.0, "#171320");
    px(c, x + 3.0, y + 5.0, 7.0, 2.0, "#0c2a1f");
    px(c, x + 3.0, y + 5.0, 7.0, 1.0, "#2f7d57");
    let look = if facing > 0.0 { 1.0 } else { 0.0 };
    px(c, x + 4.0 + look, y + 5.0, 1.0, 1.0, "#7fffd0");
    px(c, x + 7.0 - look, y + 5.0, 1.0, 1.0, "#7fffd0");
}

fn janitor(c: &Ctx, cx: f64, foot: f64, t: f64) {
    let x = cx - 5.0;
    let y = foot - 22.0;
    let sweep = (t * 2.2).sin();
    px(c, x + 2.0, y + 8.0, 7.0, 12.0, "#33402f");
    px(c, x + 2.0, y + 8.0, 7.0, 1.0, "#475a40");
    px(c, x + 3.0, y + 20.0, 2.0, 2.0, "#1a140f");
    px(c, x + 6.0, y + 20.0, 2.0, 2.0, "#1a140f");
    px(c, x + 4.0, y + 3.0, 4.0, 5.0, "#b89a78");
    px(c, x + 4.0, y + 3.0, 4.0, 2.0, "#6b5b48");
    px(c, x + 5.0, y + 5.0, 1.0, 1.0, "#0b0910");
    px(c, x + 1.0, y + 9.0, 2.0, 5.0, "#2a3527");
    let bx = x + 10.0 + sweep * 3.0;
    let by = y + 12.0;
    px(c, x + 8.0, y + 9.0, 2.0, 4.0, "#2a3527");
    px(c, x + 9.0, by - 2.0, at(bx - (x + 9.0)).max(1.0), 1.0, "#6b4a26");
    px(c, bx, by, 3.0, 4.0, "#caa14a");
    px(c, bx, by + 4.0, 3.0, 1.0, "#7a5e2a");
    if sweep > 0.6 {
        px(c, bx + 4.0, by + 3.0, 1.0, 1.0, "#6b6155");
    }
}

fn witch(c: &Ctx, cx: f64, foot: f64, t: f64) {
    let x = cx - 6.0;
    let y = foot - 28.0;
    let sway = (t * 1.5).sin() * 1.2;
    px(c, x + 3.0 + sway * 0.3, y + 8.0, 7.0, 18.0, "#2a1840");
    px(c, x + 3.0, y + 24.0, 8.0, 2.0, "#1c0f2c");
    px(c, x + 5.0, y + 10.0, 3.0, 14.0, "#3d2360");
    px(c, x + 6.0, y + 12.0, 1.0, 10.0, "#7a4fd0");
    for i in 0..6 {
        let i = f64::from(i);
        px(c, x + 2.0 + i + (t * 2.0 + i).sin() * 0.8, y + 2.0 + i, 1.0, 6.0, "#5b3a8f");
    }
    px(c, x + 4.0, y + 2.0, 5.0, 5.0, "#c4a8d0");
    px(c, x + 4.0, y + 2.0, 5.0, 2.0, "#3a2356");
    alpha(c, 0.6 + (t * 4.0).sin() * 0.4);
    px(c, x + 5.0, y + 4.0, 1.0, 1.0, "#e0b0ff");
    px(c, x + 7.0, y + 4.0, 1.0, 1.0, "#e0b0ff");
    alpha(c, 1.0);
    px(c, x + 11.0 + (t * 2.0).cos() * 2.0, y + 14.0 + (t * 2.0).sin() * 2.0, 2.0, 2.0, "#e7c95a");
}

fn guard(c: &Ctx, cx: f64, foot: f64, t: f64) {
    let x = cx - 6.0;
    let y = foot - 26.0;
    let f = if (t * 1.3).sin() > 0.0 { 1.0 } else { -1.0 };
    let ahead = f > 0.0;
    px(c, x + 2.0, y + 8.0, 9.0, 14.0, "#23272e");
    px(c, x + 2.0, y + 8.0, 9.0, 1.0, "#3a414b");
    px(c, x + 4.0, y + 10.0, 5.0, 4.0, "#2f3640");
    px(c, x + 5.0, y + 11.0, 1.0, 1.0, "#c0392b");
    px(c, x + 3.0, y + 22.0, 3.0, 3.0, "#15181c");
    px(c, x + 7.0, y + 22.0, 3.0, 3.0, "#15181c");
    px(c, x + 4.0, y + 2.0, 5.0, 6.0, "#caa886");
    px(c, x + 3.0, y + 1.0, 7.0, 4.0, "#2a3038");
    px(c, x + 3.0, y + 4.0, 7.0, 2.0, "#11141a");
    px(c, x + 5.0 + if ahead { 2.0 } else { 0.0 }, y + 4.0, 2.0, 1.0, "#ff5a5a");
    px(c, x + if ahead { 10.0 } else { 1.0 }, y + 10.0, 2.0, 6.0, "#1a1d22");
    let fx = if ahead { x + 12.0 } else { x + 1.0 };
    let beam = [(fx, y + 12.0), (fx + f * 22.0, y + 6.0), (fx + f * 22.0, y + 20.0)];
    poly(c, &beam, "rgba(255,240,180,0.10)");
}

fn the_house(c: &Ctx, cx: f64, foot: f64, t: f64) {
    let x = cx - 12.0;
    let y = foot - 48.0;
    let breathe = (t * 1.2).sin() * 1.5;
    poly(c, &[(x + 12.0, y + breathe), (x + 24.0, foot), (x, foot)], "#0b0712");
    px(c, x + 8.0, y + 18.0, 8.0, 28.0, "#160d22");
    for i in 0..5 {
        let i = f64::from(i);
        px(c, x + 9.0 + i * 1.5, y + 20.0 + ((t * 12.0 + i * 7.0) % 26.0), 1.0, 2.0, "#3a2360");
    }
    let my = y + 6.0 + breathe;
    px(c, x + 8.0, my, 8.0, 9.0, "#caa14a");
    px(c, x + 8.0, my, 8.0, 1.0, "#f3cd7a");
    px(c, x + 8.0, my + 8.0, 8.0, 1.0, "#7a5e2a");
    alpha(c, 0.5 + (t * 3.0).sin() * 0.5);
    px(c, x + 9.0, my + 3.0, 2.0, 2.0, "#ff3b5c");
    px(c, x + 13.0, my + 3.0, 2.0, 2.0, "#ff3b5c");
    alpha(c, 1.0);
    for i in 0..5 {
        let up = if i == 2 { 1.0 } else { 0.0 };
        let i = f64::from(i);
        px(c, x + 7.0 + i * 2.0, my - 3.0 - up, 2.0, 3.0, "#1c1326");
        px(c, x + 7.0 + i * 2.0, my - 3.0, 1.0, 1.0, "#d4a054");
    }
}

struct Pose {
    anim: Anim,
    facing: f64,
    blink: f64,
    legs: f64,
    arms: f64,
    lean: f64,
}

fn player(c: &Ctx, p: &Player, ox: f64, oy: f64, blink: f64) {
    let spinning = p.spin_timer > 0.0;
    let anim = if spinning { Anim::Spin } else { p.anim };
    let time = if spinning { 0.42 - p.spin_timer } else { p.anim_time };
    let f = p.facing;
    let (base_x, base_y) = (ox - 1.0, oy - 2.0);
    let mut bob = 0.0;
    let mut pose = Pose { anim, facing: f, blink, legs: 0.0, arms: 0.0, lean: 0.0 };
    let mut turn = 0.0;
    match anim {
        Anim::Idle => bob = (time * 3.0).sin() * 0.5,
        Anim::Running => {
            let t = time * 12.0;
            pose.legs = t.sin();
            pose.arms = (t + PI).sin();
            bob = t.sin().abs() * 0.6 - 0.3;
            pose.lean = 1.0;
        }
        Anim::Jump => (pose.lean, pose.legs) = (0.5, -0.6),
        Anim::Fall => (pose.lean, pose.legs, pose.arms) = (0.3, 0.4, -0.6),
        Anim::Dash => (pose.lean, pose.legs) = (2.2, 1.0),
        Anim::Wall => (pose.lean, pose.legs) = (-0.6, 0.3),
        Anim::Down => bob = 1.5,
        Anim::Spin => turn = (time / 0.42) * TAU,
    }
    c.save();
    if p.invuln > 0.0 && ((time * 20.0).floor() as i64).rem_euclid(2) == 0 {
        alpha(c, 0.45);
    }
    if anim == Anim::Spin {
        let _ = c.translate(base_x + 6.0, base_y + 8.0);
        let _ = c.rotate(if f == 1.0 { turn } else { -turn });
        let _ = c.translate(-6.0, -8.0);
        pose.facing = 1.0;
        body(c, 0.0, 0.0, &pose);
    } else {
        body(c, base_x, base_y + bob, &pose);
    }
    c.restore();
}

fn body(c: &Ctx, x: f64, y: f64, v: &Pose) {
    let (suit, dark, skin, skin_dark) = (C::SUIT, C::SUIT_DARK, C::SKIN, C::SKIN_DARK);
    let hair = "#171320";
    let f = v.facing;
    let lean = v.lean * f;
    let leg_y = y + 11.0;
    let front = at(v.legs * 2.0);
    let back = at(-v.legs * 2.0);
    px(c, x + 4.0, leg_y, 2.0, 4.0, dark);
    px(c, x + 5.0 + back, leg_y, 2.0, 4.0, dark);
    px(c, x + 5.0 + front, leg_y, 2.0, 4.0, suit);
    px(c, x + 4.0 + back + if f > 0.0 { 0.0 } else { 1.0 } * f, leg_y + 4.0, 3.0, 1.0, "#0b0910");
    px(c, x + 5.0 + front + if f > 0.0 { 1.0 } else { -1.0 }, leg_y + 4.0, 3.0, 1.0, "#0b0910");
    px(c, x + 3.0 + lean, y + 5.0, 6.0, 6.0, suit);
    px(c, x + 3.0 + lean, y + 5.0, 6.0, 1.0, "#3a3450");
    px(c, x + 5.0 + lean, y + 5.0, 2.0, 5.0, "#bdb1c4");
    px(c, x + 5.0 + lean, y + 6.0, 2.0, 3.0, C::TIE);
    px(c, x + 3.0 + lean, y + 5.0, 1.0, 5.0, dark);
    px(c, x + 8.0 + lean, y + 5.0, 1.0, 5.0, dark);
    let arm = y + 6.0;
    let swing = at(v.arms * 2.0);
    let right = f > 0.0;
    if v.anim == Anim::Wall {
        px(c, x + if right { 9.0 } else { 2.0 }, y + 3.0, 2.0, 4.0, suit);
        px(c, x + if right { 2.0 } else { 9.0 }, y + 7.0, 2.0, 3.0, suit);
    } else if v.anim == Anim::Dash {
        px(c, x + if right { 1.0 } else { 9.0 }, arm, 3.0, 2.0, suit);
    } else {
        px(c, x + 2.0 + lean, arm + swing, 2.0, 4.0, dark);
        px(c, x + 8.0 + lean, arm - swing, 2.0, 4.0, suit);
        px(c, x + 2.0 + lean, arm + swing + 4.0, 2.0, 1.0, skin);
        px(c, x + 8.0 + lean, arm - swing + 4.0, 2.0, 1.0, skin);
    }
    let hx = x + 3.0 + lean;
    px(c, hx + 1.0, y, 5.0, 5.0, skin);
    px(c, hx + 1.0, y + 4.0, 5.0, 1.0, skin_dark);
    px(c, hx + 1.0, y, 5.0, 2.0, hair);
    px(c, hx + if right { 0.0 } else { 5.0 }, y + 1.0, 1.0, 2.0, hair);
    if v.blink >= 0.08 {
        let eye = if right { hx + 4.0 } else { hx + 1.0 };
        px(c, eye, y + 2.0, 1.0, 1.0, "#0b0910");
        px(c, eye - f, y + 2.0, 1.0, 1.0, "#0b0910");
    } else {
        px(c, hx + 1.0, y + 2.0, 5.0, 1.0, skin_dark);
    }
}
