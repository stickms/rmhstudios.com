//! The flat renderer (`engine/renderer.ts`, `drawSprite.ts`): the arena on a 2D canvas of 1280 × 720.

use kit::browser::web_sys;
use kit::js::short;
use wasm_bindgen::{Clamped, JsCast, JsValue};
use web_sys::{CanvasRenderingContext2d as Pen, HtmlCanvasElement, HtmlImageElement, ImageData};

use super::view::{VIEW_H, VIEW_W, flat_scale};
use crate::engine::consts::*;
use crate::engine::data::SPRITES;
use crate::engine::game::Game;
use crate::engine::state::{Anim, Enemy, Phase};
use crate::engine::tables::{EnemyKind, ObstacleKind, Sprite, SpriteMode};

const W: f64 = CANVAS_WIDTH;
const H: f64 = CANVAS_HEIGHT;
const TAU: f64 = std::f64::consts::TAU;
const PI: f64 = std::f64::consts::PI;
const CYAN: &str = "#00f5ff";
const MAGENTA: &str = "#ff00cc";
const GOLD: &str = "#d4af37";

/// Numbers that look thrown and are the same every frame.
fn seed(n: f64) -> f64 {
    ((n * 127.1 + 311.7).sin() * 43758.5453).abs() % 1.0
}

/// `#rrggbb` and an opacity as one colour.
fn faded(color: &str, alpha: f64) -> String {
    let byte = (alpha.clamp(0.0, 1.0) * 255.0).floor() as u8;
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = color.to_owned();
    out.push(DIGITS[usize::from(byte >> 4)] as char);
    out.push(DIGITS[usize::from(byte & 15)] as char);
    out
}

fn rgba(rgb: &str, alpha: f64) -> String {
    ["rgba(", rgb, ",", &short(alpha.clamp(0.0, 1.0)), ")"].concat()
}

fn fill(pen: &Pen, color: &str) {
    pen.set_fill_style_str(color);
}

fn stroke(pen: &Pen, color: &str, width: f64) {
    pen.set_stroke_style_str(color);
    pen.set_line_width(width);
}

fn disc(pen: &Pen, x: f64, y: f64, r: f64) {
    pen.begin_path();
    let _ = pen.arc(x, y, r.max(0.0), 0.0, TAU);
    pen.fill();
}

fn ring(pen: &Pen, x: f64, y: f64, r: f64) {
    pen.begin_path();
    let _ = pen.arc(x, y, r.max(0.0), 0.0, TAU);
    pen.stroke();
}

fn arc(pen: &Pen, x: f64, y: f64, r: f64, from: f64, to: f64) {
    pen.begin_path();
    let _ = pen.arc(x, y, r.max(0.0), from, to);
    pen.stroke();
}

fn line(pen: &Pen, from: (f64, f64), to: (f64, f64)) {
    pen.begin_path();
    pen.move_to(from.0, from.1);
    pen.line_to(to.0, to.1);
    pen.stroke();
}

fn polygon(pen: &Pen, points: &[(f64, f64)]) {
    pen.begin_path();
    for (i, (x, y)) in points.iter().enumerate() {
        if i == 0 {
            pen.move_to(*x, *y);
        } else {
            pen.line_to(*x, *y);
        }
    }
    pen.close_path();
    pen.fill();
}

fn dashes(pen: &Pen, on: &[f64]) {
    let all: js_sys::Array = on.iter().map(|d| JsValue::from_f64(*d)).collect();
    let _ = pen.set_line_dash(&all);
}

fn glow(pen: &Pen, color: &str, blur: f64) {
    pen.set_shadow_color(color);
    pen.set_shadow_blur(blur);
}

/// A round gradient, `stops` from the middle out, filled into a disc or the whole canvas.
fn radial(pen: &Pen, x: f64, y: f64, from: f64, to: f64, stops: &[(f32, &str)]) -> bool {
    let Ok(gradient) = pen.create_radial_gradient(x, y, from, x, y, to.max(0.0)) else { return false };
    for (at, color) in stops {
        let _ = gradient.add_color_stop(*at, color);
    }
    pen.set_fill_style_canvas_gradient(&gradient);
    true
}

fn wash(pen: &Pen, x: f64, y: f64, from: f64, to: f64, stops: &[(f32, &str)]) {
    if radial(pen, x, y, from, to, stops) {
        pen.fill_rect(0.0, 0.0, W, H);
    }
}

fn write(pen: &Pen, text: &str, x: f64, y: f64, font: &str) {
    pen.set_font(font);
    pen.set_text_align("center");
    let _ = pen.fill_text(text, x, y);
}

fn mono(bold: bool, px: f64) -> String {
    let size = (px.ceil().max(1.0) as u32).to_string();
    [if bold { "bold " } else { "" }, &size, "px monospace"].concat()
}

/// A picture, and it without its backdrop: very dark and very light pixels are cut out.
struct Picture {
    url: &'static str,
    image: HtmlImageElement,
    clean: Option<HtmlCanvasElement>,
}

fn canvas(width: u32, height: u32) -> Option<(HtmlCanvasElement, Pen)> {
    let element: HtmlCanvasElement = kit::browser::document().create_element("canvas").ok()?.dyn_into().ok()?;
    element.set_width(width);
    element.set_height(height);
    let pen = element.get_context("2d").ok()??.dyn_into().ok()?;
    Some((element, pen))
}

fn cleaned(image: &HtmlImageElement) -> Option<HtmlCanvasElement> {
    let (w, h) = (image.natural_width(), image.natural_height());
    let (element, pen) = canvas(w, h)?;
    pen.draw_image_with_html_image_element(image, 0.0, 0.0).ok()?;
    let mut data = pen.get_image_data(0.0, 0.0, f64::from(w), f64::from(h)).ok()?.data().0;
    for pixel in data.as_chunks_mut::<4>().0 {
        let max = pixel[0].max(pixel[1]).max(pixel[2]);
        let min = pixel[0].min(pixel[1]).min(pixel[2]);
        let alpha = u32::from(pixel[3]);
        if max < 30 {
            pixel[3] = 0;
        } else if max < 50 {
            pixel[3] = (alpha * u32::from(max - 30) / 20) as u8;
        } else if min > 230 {
            pixel[3] = 0;
        } else if min > 210 {
            pixel[3] = (alpha * u32::from(230 - min) / 20) as u8;
        }
    }
    let made = ImageData::new_with_u8_clamped_array_and_sh(Clamped(&data), w, h).ok()?;
    pen.put_image_data(&made, 0.0, 0.0).ok()?;
    Some(element)
}

#[derive(Clone, Copy)]
struct Building {
    x: f64,
    w: f64,
    h: f64,
    depth: f64,
}

#[derive(Clone, Copy)]
struct Ember {
    x: f64,
    y: f64,
    vy: f64,
    drift: f64,
    size: f64,
    warm: bool,
}

struct Dust {
    x: f64,
    y: f64,
    vy: f64,
    alpha: f64,
    size: f64,
}

pub struct Flat {
    time: f64,
    pictures: Vec<Picture>,
    near: Vec<Building>,
    far: Vec<Building>,
    dust: Vec<Dust>,
    embers: Vec<Ember>,
}

impl Flat {
    pub fn new() -> Self {
        let mut pictures: Vec<Picture> = Vec::new();
        let all = [&SPRITES.player, &SPRITES.heart]
            .into_iter()
            .chain(SPRITES.enemies.iter().map(|e| &e.sprite))
            .chain(SPRITES.bosses.iter());
        for sprite in all {
            let url = sprite.url.0;
            if pictures.iter().any(|p| p.url == url) {
                continue;
            }
            let Ok(image) = HtmlImageElement::new() else { continue };
            image.set_src(url);
            pictures.push(Picture { url, image, clean: None });
        }
        let rand = |i: f64, k: f64| (i * k).sin().abs() % 1.0;
        let near = (0..44)
            .map(|i| {
                let i = f64::from(i);
                Building {
                    x: seed(i * 3.0) * W,
                    w: 24.0 + seed(i * 3.0 + 1.0) * 58.0,
                    h: 80.0 + seed(i * 3.0 + 2.0) * 220.0,
                    depth: 0.15 + seed(i) * 0.28,
                }
            })
            .collect();
        let far = (0..30)
            .map(|i| {
                let i = f64::from(i);
                Building {
                    x: seed(i * 5.0 + 100.0) * W,
                    w: 18.0 + seed(i * 5.0 + 101.0) * 40.0,
                    h: 50.0 + seed(i * 5.0 + 102.0) * 130.0,
                    depth: 0.05 + seed(i + 100.0) * 0.1,
                }
            })
            .collect();
        let dust = (0..30)
            .map(|i| {
                let i = f64::from(i);
                Dust {
                    x: rand(i, 47.1) * W,
                    y: rand(i, 91.7) * H,
                    vy: 0.15 + rand(i, 3.7) * 0.25,
                    alpha: 0.1 + rand(i, 17.3) * 0.25,
                    size: 1.0 + rand(i, 53.1) * 2.0,
                }
            })
            .collect();
        let embers = (0..24)
            .map(|i| {
                let i = f64::from(i) * 61.0;
                Ember {
                    x: seed(i) * W,
                    y: seed(i + 1.0) * H,
                    vy: 0.25 + seed(i + 2.0) * 0.5,
                    drift: seed(i + 3.0) * 0.6 - 0.3,
                    size: 0.8 + seed(i + 4.0) * 1.5,
                    warm: seed(i + 5.0) > 0.5,
                }
            })
            .collect();
        Self { time: 0.0, pictures, near, far, dust, embers }
    }

    fn picture(&mut self, url: &str, clean: bool) -> Option<HtmlCanvasElement> {
        let picture = self.pictures.iter_mut().find(|p| p.url == url)?;
        if picture.clean.is_none() && clean && picture.image.complete() && picture.image.natural_width() > 0 {
            picture.clean = cleaned(&picture.image);
        }
        picture.clean.clone()
    }

    /// `drawSprite`: false while the picture is not there.
    #[allow(clippy::too_many_arguments)]
    fn sprite(
        &mut self,
        pen: &Pen,
        sprite: &Sprite,
        x: f64,
        y: f64,
        radius: f64,
        velocity: (f64, f64),
        aim: f64,
        flashing: bool,
    ) -> bool {
        let Some(image) = self.picture(&sprite.url, true) else { return false };
        let size = radius * 2.0 * sprite.scale;
        let half = size / 2.0;
        let (mut turn, mut flip) = (0.0, false);
        match sprite.mode {
            SpriteMode::Directional => {
                flip = aim.cos() < 0.0;
                turn = if flip { aim.sin().atan2(-aim.cos()) } else { aim };
            }
            SpriteMode::Aim => turn = aim,
            SpriteMode::Velocity => {
                if velocity.0.hypot(velocity.1) > 0.1 {
                    turn = velocity.1.atan2(velocity.0);
                }
            }
            SpriteMode::Still => {}
        }
        pen.save();
        let _ = pen.translate(x, y);
        if sprite.shadow {
            fill(pen, "rgba(0, 0, 0, 0.3)");
            pen.begin_path();
            let _ = pen.ellipse(2.0, 4.0, half * 0.7, half * 0.4, 0.0, 0.0, TAU);
            pen.fill();
        }
        if flip {
            let _ = pen.scale(-1.0, 1.0);
        }
        if turn != 0.0 {
            let _ = pen.rotate(turn);
        }
        let draw = || {
            let _ = pen.draw_image_with_html_canvas_element_and_dw_and_dh(&image, -half, -half, size, size);
        };
        draw();
        if flashing {
            let _ = pen.set_global_composite_operation("lighter");
            pen.set_global_alpha(0.6);
            draw();
            pen.set_global_alpha(1.0);
            let _ = pen.set_global_composite_operation("source-over");
        }
        pen.restore();
        true
    }

    pub fn draw(&mut self, pen: &Pen, game: &Game, dt: f64, reduced: bool) {
        self.time += dt;
        let t = self.time;
        let p = game.player;
        let calm = game.assist.calm;
        let scale = flat_scale();
        let shake = if reduced { 1.0 } else { 4.0 };
        let cam = (p.x - VIEW_W / 2.0 + game.shake_x * shake, p.y - VIEW_H / 2.0 + game.shake_y * shake);
        let to = |x: f64, y: f64| {
            ((x - cam.0) * scale + (W - VIEW_W * scale) / 2.0, (y - cam.1) * scale + (H - VIEW_H * scale) / 2.0)
        };

        let sky = pen.create_linear_gradient(0.0, 0.0, 0.0, H);
        for (at, color) in [(0.0, "#03030a"), (0.5, "#08081a"), (1.0, "#050510")] {
            let _ = sky.add_color_stop(at, color);
        }
        pen.set_fill_style_canvas_gradient(&sky);
        pen.fill_rect(0.0, 0.0, W, H);

        let bx = W / 2.0 + (t * 0.18).sin() * 200.0;
        let by = H / 2.0 + (t * 0.12).cos() * 100.0;
        wash(pen, bx, by, 0.0, 320.0, &[(0.0, "rgba(0,200,255,0.04)"), (1.0, "rgba(0,200,255,0)")]);
        wash(pen, W - bx, H - by, 0.0, 280.0, &[(0.0, "rgba(255,0,200,0.03)"), (1.0, "rgba(255,0,200,0)")]);

        self.city(pen, game.arena_phase);
        self.sky(pen, game);
        self.void_dust(pen, dt);
        self.floor(pen, game, &to, scale);

        // The arena's edge, glowing.
        let tl = to(0.0, 0.0);
        let br = to(ARENA_W, ARENA_H);
        let border = game.map.border_color.0;
        let pulse = 0.7 + (t * 1.8).sin() * 0.3;
        for (offset, alpha, width) in [(4.0, 0.08, 8.0), (2.0, 0.15, 4.0), (1.0, 0.25, 2.0), (0.0, 0.70, 1.5)] {
            stroke(pen, &faded(border, alpha * pulse), width);
            pen.stroke_rect(tl.0 - offset, tl.1 - offset, br.0 - tl.0 + offset * 2.0, br.1 - tl.1 + offset * 2.0);
        }

        self.rift(pen, to(ARENA_HW, ARENA_HH), scale);
        self.embers(pen, dt);

        for o in game.obstacles.iter().filter(|o| o.active) {
            let at = to(o.def.x, o.def.y);
            fill(pen, "rgba(0, 0, 0, 0.2)");
            pen.fill_rect(at.0 + 3.0, at.1 + 3.0, o.def.w * scale, o.def.h * scale);
        }
        // Where the enemies are, seen through the buildings.
        for e in game.enemies.iter().filter(|e| e.active) {
            let at = to(e.x, e.y);
            let r = e.radius * scale;
            let color = if e.is_boss {
                "#ff2244"
            } else if e.is_elite {
                MAGENTA
            } else if e.color.is_empty() {
                "#cc4466"
            } else {
                e.color
            };
            let (a, b, c) = (faded(color, 0.333), faded(color, 0.133), faded(color, 0.0));
            if radial(pen, at.0, at.1, 0.0, r * 3.5, &[(0.0, &a), (0.4, &b), (1.0, &c)]) {
                disc(pen, at.0, at.1, r * 3.5);
            }
        }

        // From the back to the front: by the southern edge of each.
        #[derive(Clone, Copy)]
        enum What {
            Obstacle(usize),
            Shard(usize),
            Enemy(usize),
            Player,
            Ally,
            Heart(usize),
        }
        let mut all: Vec<(f64, What)> = Vec::new();
        for (i, o) in game.obstacles.iter().enumerate().filter(|(_, o)| o.active) {
            all.push((o.def.y + o.def.h, What::Obstacle(i)));
        }
        all.extend(game.shards.iter().enumerate().filter(|(_, s)| s.active).map(|(i, s)| (s.y, What::Shard(i))));
        all.extend(game.enemies.iter().enumerate().filter(|(_, e)| e.active).map(|(i, e)| (e.y, What::Enemy(i))));
        all.push((p.y, What::Player));
        if game.ally.active {
            all.push((game.ally.y, What::Ally));
        }
        all.extend(game.hearts.iter().enumerate().filter(|(_, h)| h.active).map(|(i, h)| (h.y, What::Heart(i))));
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, what) in all {
            match what {
                What::Obstacle(i) => self.obstacle(pen, game, i, &to, scale),
                What::Shard(i) => {
                    let s = game.shards[i];
                    let at = to(s.x, s.y);
                    let size = if s.collected { 3.0 } else { 5.0 } * scale;
                    pen.set_global_alpha(if s.collected { 1.0 } else { 0.7 + (t * 4.0 + s.orbit_angle).sin() * 0.3 });
                    fill(pen, if s.collected { GOLD } else { CYAN });
                    polygon(
                        pen,
                        &[
                            (at.0 + size, at.1),
                            (at.0 - size * 0.5, at.1 + size * 0.87),
                            (at.0 - size * 0.5, at.1 - size * 0.87),
                        ],
                    );
                    pen.set_global_alpha(1.0);
                }
                What::Enemy(i) => self.enemy(pen, game, &game.enemies[i], &to, scale, reduced),
                What::Player => self.player(pen, game, &to, scale, reduced),
                What::Ally => {
                    let ally = game.ally;
                    let at = to(ally.x, ally.y);
                    let r = ally.radius * scale;
                    let down = ally.state == crate::engine::ally::AllyState::Downed;
                    let beat = if down { 0.4 + (t * 6.0).sin() * 0.4 } else { 0.8 + (ally.phase * 4.0).sin() * 0.2 };
                    let body = if down { rgba("100,100,100", beat) } else { "#00ff88".into() };
                    fill(pen, &body);
                    disc(pen, at.0, at.1, r);
                    if !down {
                        let (w, x, y) = (r * 2.5, at.0 - r * 1.25, at.1 - r - 7.0);
                        fill(pen, "#333");
                        pen.fill_rect(x, y, w, 3.0);
                        fill(pen, "#00ff88");
                        pen.fill_rect(x, y, w * (ally.hp / ally.max_hp), 3.0);
                    }
                    fill(pen, if down { "#888888" } else { "#00ff88" });
                    write(pen, if down { "DOWN" } else { "LIN" }, at.0, at.1 + r + 10.0, &mono(true, 7.0 * scale));
                }
                What::Heart(i) => {
                    let h = game.hearts[i];
                    let at = to(h.x, h.y);
                    pen.set_global_alpha((h.lifetime / 3.0).clamp(0.0, 1.0));
                    let y = at.1 + (t * 3.0).sin() * 3.0;
                    let beat = 0.9 + (t * 4.0).sin() * 0.1;
                    let size = 20.0 * SPRITES.heart.scale * scale * beat;
                    match self.picture(&SPRITES.heart.url, true) {
                        Some(image) => {
                            let _ = pen.draw_image_with_html_canvas_element_and_dw_and_dh(
                                &image,
                                at.0 - size / 2.0,
                                y - size / 2.0,
                                size,
                                size,
                            );
                        }
                        None => {
                            fill(pen, MAGENTA);
                            pen.save();
                            let _ = pen.translate(at.0, y);
                            let _ = pen.rotate(PI / 4.0);
                            pen.fill_rect(-5.0 * scale, -5.0 * scale, 10.0 * scale, 10.0 * scale);
                            pen.restore();
                        }
                    }
                    pen.set_global_alpha(1.0);
                }
            }
        }

        self.shots(pen, game, &to, scale, reduced);

        for (i, o) in game.orbitals.iter().enumerate() {
            let at = to(o.0, o.1);
            let r = (7.0 * scale).max(4.0);
            pen.save();
            let _ = pen.translate(at.0, at.1);
            let _ = pen.rotate(t * 5.0 + i as f64 * 1.3);
            if !reduced {
                glow(pen, CYAN, 12.0);
            }
            fill(pen, CYAN);
            polygon(pen, &[(0.0, -r), (r * 0.45, 0.0), (0.0, r), (-r * 0.45, 0.0)]);
            fill(pen, "#ffffff");
            disc(pen, 0.0, 0.0, r * 0.28);
            pen.restore();
        }
        pen.set_shadow_blur(0.0);

        for pt in game.particles.iter().filter(|p| p.active) {
            let at = to(pt.x, pt.y);
            fill(pen, &faded(pt.color, pt.life / pt.max_life));
            disc(pen, at.0, at.1, pt.size * scale);
        }
        for wave in &game.shockwaves {
            let at = to(wave.x, wave.y);
            let alpha = wave.life / wave.max_life;
            stroke(pen, &faded(wave.color, alpha * 200.0 / 255.0), (wave.width * scale * (0.4 + alpha * 0.6)).max(1.0));
            glow(pen, wave.color, 14.0 * alpha);
            ring(pen, at.0, at.1, (wave.radius * scale).max(1.0));
            pen.set_shadow_blur(0.0);
        }

        if game.state == Phase::Playing {
            let at = to(p.x, p.y);
            let (w, h) = (40.0 * scale, 4.0 * scale);
            let (x, y) = (at.0 - w / 2.0, at.1 + p.radius * scale + 6.0);
            let share = (p.hp / p.max_hp).clamp(0.0, 1.0);
            fill(pen, "rgba(20, 20, 30, 0.7)");
            pen.fill_rect(x, y, w, h);
            let color = if share > 0.6 {
                "#00ff88"
            } else if share > 0.3 {
                "#ffaa00"
            } else {
                "#ff2244"
            };
            fill(pen, color);
            pen.fill_rect(x, y, w * share, h);
            stroke(pen, "rgba(255, 255, 255, 0.2)", 0.5);
            pen.stroke_rect(x, y, w, h);
            fill(pen, color);
            let words = [short(p.hp), "/".into(), short(p.max_hp)].concat();
            write(pen, &words, at.0, y + h + 9.0, &mono(true, 7.0 * scale));
            if game.elapsed_ms < p.hit_flash_until + 200.0 {
                let alpha = if calm { 0.3 } else { 0.3 + (game.elapsed_ms * 0.02).sin() * 0.3 };
                fill(pen, &rgba("255,0,50", alpha));
                pen.fill_rect(x - 2.0, y - 1.0, w + 4.0, h + 2.0);
            }
        }

        // Sparks on what was just hit.
        let mut budget = if reduced { 6 } else { 16 };
        let each = if reduced { 2 } else { 4 };
        stroke(pen, "#ffffff", 1.2);
        for (i, e) in game.enemies.iter().enumerate() {
            if budget == 0 {
                break;
            }
            if !e.active || !e.alive() || game.elapsed_ms >= e.hit_flash_until {
                continue;
            }
            let at = to(e.x, e.y);
            let r = e.radius * scale;
            for k in 0..each {
                if budget == 0 {
                    break;
                }
                budget -= 1;
                let (i, k) = (i as f64, f64::from(k));
                let a = seed(i * 7.3 + k * 2.1) * TAU;
                let from = r * 0.8;
                let end = from + (4.0 + seed(i * 3.1 + k) * 7.0) * scale;
                pen.set_global_alpha(0.85);
                line(pen, (at.0 + a.cos() * from, at.1 + a.sin() * from), (at.0 + a.cos() * end, at.1 + a.sin() * end));
            }
        }
        pen.set_global_alpha(1.0);

        for pop in &game.popups {
            let at = to(pop.x, pop.y);
            let left = pop.life / pop.max_life;
            let age = 1.0 - left;
            let crit = pop.text.contains("CRIT");
            let digits: String =
                pop.text.chars().skip_while(|c| !c.is_ascii_digit()).take_while(char::is_ascii_digit).collect();
            let size = digits.parse::<f64>().unwrap_or(0.0);
            let mut px = 13.0 + (size / 12.0).min(18.0);
            let mut grow = 1.0;
            let mut color = pop.color;
            if crit {
                grow = 1.0 + (1.0 - age / 0.35).max(0.0) * 0.6;
                px += 4.0;
                color = "#ffe24a";
            } else if size >= 80.0 {
                color = "#ff7b3a";
            } else if size >= 30.0 {
                color = "#ffd24a";
            }
            pen.save();
            pen.set_global_alpha((left * 1.5).clamp(0.0, 1.0));
            fill(pen, color);
            if crit {
                glow(pen, color, 8.0);
            }
            write(pen, &pop.text, at.0, at.1 - age * 22.0 * scale, &mono(true, (px * grow).round()));
            pen.restore();
        }
        pen.set_text_align("left");

        self.vignette(pen, game);
        self.combat_glow(pen, game, reduced);
    }

    fn combat_glow(&self, pen: &Pen, game: &Game, reduced: bool) {
        let fx = if reduced { 0.4 } else { 1.0 };
        if game.slow_mo_timer > 0.0 {
            let f = game.slow_mo_timer / 0.6;
            fill(pen, &rgba("255,255,255", f * f * 0.5 * fx));
            pen.fill_rect(0.0, 0.0, W, H);
        }
        let (combo, surge) = (game.combo_multiplier, game.surge_multiplier);
        let climb = ((combo.max(surge) - 1.4) / 1.6).clamp(0.0, 1.0);
        if climb <= 0.001 {
            return;
        }
        let hot = ((surge - 1.4) / 1.6).clamp(0.0, 1.0);
        let beat = if game.assist.calm { 0.6 } else { 0.6 + 0.4 * (self.time * 8.0).sin() };
        let color = if hot > 0.5 { "255,90,210" } else { "0,230,255" };
        let alpha = climb * (0.1 + 0.12 * hot) * beat * fx;
        let (none, full) = (rgba(color, 0.0), rgba(color, alpha));
        wash(pen, W / 2.0, H / 2.0, H * 0.45, H * 0.95, &[(0.0, &none), (1.0, &full)]);
    }

    fn enemy(
        &mut self,
        pen: &Pen,
        game: &Game,
        e: &Enemy,
        to: &impl Fn(f64, f64) -> (f64, f64),
        scale: f64,
        reduced: bool,
    ) {
        let (x, y) = to(e.x, e.y);
        let r = e.radius * scale;
        let base = if e.is_elite {
            MAGENTA
        } else if e.color.is_empty() {
            "#cc4466"
        } else {
            e.color
        };
        let phased = e.is_boss && e.special_active;
        let boost = if reduced { 0.4 } else { 1.0 };
        let (mut size, mut alpha, mut t) = (1.0, 1.0, 1.0);
        match e.anim {
            Anim::Spawning => {
                t = (1.0 - e.anim_timer / SPAWN_ANIM_TIME).clamp(0.0, 1.0);
                (size, alpha) = (0.3 + 0.7 * t, t);
            }
            Anim::Dying => {
                t = (e.anim_timer / DEATH_ANIM_TIME).clamp(0.0, 1.0);
                (size, alpha) = (1.0 + (1.0 - t) * 0.6, t);
            }
            Anim::Alive => {}
        }
        if e.anim == Anim::Spawning {
            pen.set_global_alpha((1.0 - t) * 0.7 * boost);
            stroke(pen, base, 2.0);
            ring(pen, x, y, r * (2.0 - t));
        }
        let body = if phased { 0.16 } else { 1.0 } * alpha;
        pen.set_global_alpha(body);
        pen.save();
        if size != 1.0 {
            let _ = pen.translate(x, y);
            let _ = pen.scale(size, size);
            let _ = pen.translate(-x, -y);
        }
        if e.is_boss && e.telegraph_timer > 0.0 {
            stroke(pen, &rgba("255,0,80", e.telegraph_timer * 2.0), 3.0);
            ring(pen, x, y, 120.0 * scale);
        }
        if e.kind == EnemyKind::Sniper && e.special_active && e.telegraph_timer > 0.0 {
            let a = e.special_angle;
            let len = 720.0 * scale;
            stroke(pen, &rgba("255,80,60", 0.25 + 0.55 * (1.0 - e.telegraph_timer / 0.85)), 1.5);
            dashes(pen, &[6.0, 6.0]);
            line(pen, (x, y), (x + a.cos() * len, y + a.sin() * len));
            dashes(pen, &[]);
        }
        if e.kind == EnemyKind::Shielded {
            let a = e.special_angle;
            stroke(pen, "rgba(130, 165, 255, 0.9)", 3.0 * scale);
            glow(pen, "#5577ff", 8.0);
            arc(pen, x, y, r + 5.0 * scale, a - SHIELD_HALF_ARC, a + SHIELD_HALF_ARC);
            pen.set_shadow_blur(0.0);
        }
        if e.is_boss && e.boss_phase > 1 {
            stroke(pen, if e.boss_phase == 3 { "#ff003360" } else { "#ff662260" }, 2.0);
            ring(pen, x, y, r + 8.0);
        }
        let sprite = if e.is_boss {
            let tier = game.wave / BOSS_WAVE_INTERVAL;
            usize::try_from(tier - 1).ok().and_then(|at| SPRITES.bosses.get(at))
        } else {
            SPRITES.enemies.iter().find(|s| s.kind == e.kind).map(|s| &s.sprite)
        };
        let face = (game.player.y - e.y).atan2(game.player.x - e.x);
        let drawn = sprite.is_some_and(|sprite| {
            let flashing = game.elapsed_ms < e.hit_flash_until;
            self.sprite(pen, sprite, x, y, r, (e.vx, e.vy), face, flashing)
        });
        if !drawn {
            fill(pen, base);
            glow(pen, base, 8.0);
            match e.kind {
                EnemyKind::Sniper => sniper(pen, e, x, y, r, face, base, game.elapsed_ms),
                EnemyKind::Shielded => shielded(pen, x, y, r, base, game.elapsed_ms),
                EnemyKind::Healer => {
                    disc(pen, x, y, r);
                    pen.set_shadow_blur(0.0);
                    fill(pen, "#eafff4");
                    let (w, l) = (r * 0.32, r * 0.9);
                    pen.fill_rect(x - w / 2.0, y - l, w, l * 2.0);
                    pen.fill_rect(x - l, y - w / 2.0, l * 2.0, w);
                }
                _ => disc(pen, x, y, r),
            }
            pen.set_shadow_blur(0.0);
        }
        if e.is_boss {
            stroke(pen, "#d4af37aa", 2.0);
            ring(pen, x, y, r);
            if e.boss_phase > 1 {
                fill(pen, if e.boss_phase == 3 { "#ff3355" } else { "#ff8844" });
                write(pen, if e.boss_phase == 3 { "P3" } else { "P2" }, x, y - r - 4.0, &mono(true, 8.0 * scale));
            }
        }
        if e.is_boss && e.boss_phase == 3 {
            pen.save();
            let _ = pen.translate(x, y);
            let _ = pen.rotate(e.tentacle_angle);
            stroke(pen, "rgba(255, 0, 80, 0.35)", 4.0 * scale);
            arc(pen, 0.0, 0.0, r + 20.0 * scale, -0.4, 0.4);
            pen.restore();
        }
        if !e.is_boss && e.hp < e.max_hp {
            let (w, bx, by) = (r * 2.0, x - r, y - r - 6.0);
            fill(pen, "#333");
            pen.fill_rect(bx, by, w, 3.0);
            fill(pen, if e.is_elite { MAGENTA } else { CYAN });
            pen.fill_rect(bx, by, w * (e.hp / e.max_hp).max(0.0), 3.0);
        }
        if e.anim == Anim::Dying {
            pen.set_global_alpha((1.0 - t) * 0.6);
            if radial(pen, x, y, 0.0, r * 1.2, &[(0.0, "rgba(255,255,255,0.9)"), (1.0, "rgba(255,255,255,0)")]) {
                disc(pen, x, y, r * 1.2);
            }
        }
        pen.restore();
        pen.set_global_alpha(1.0);
    }

    fn player(&mut self, pen: &Pen, game: &Game, to: &impl Fn(f64, f64) -> (f64, f64), scale: f64, reduced: bool) {
        let p = game.player;
        let (mut x, mut y) = to(p.x, p.y);
        let kick = p.recoil * 6.0 * if reduced { 0.5 } else { 1.0 };
        x -= p.aim_angle.cos() * kick;
        y -= p.aim_angle.sin() * kick;
        let r = p.radius * scale;
        let blink = !game.assist.calm
            && game.elapsed_ms < p.invincible_until
            && ((game.elapsed_ms / 80.0).floor() as i64) % 2 == 0;
        if blink {
            return;
        }
        if p.focus_active
            && radial(pen, x, y, 0.0, r * 5.0, &[(0.0, "rgba(0,240,255,0.25)"), (1.0, "rgba(0,240,255,0)")])
        {
            disc(pen, x, y, r * 5.0);
        }
        let flashing = game.elapsed_ms < p.hit_flash_until;
        if !self.sprite(pen, &SPRITES.player, x, y, r, (0.0, 0.0), p.aim_angle, flashing) {
            fill(
                pen,
                if p.dash_active {
                    "#ffffff"
                } else if p.focus_active {
                    "#44ddff"
                } else {
                    GOLD
                },
            );
            disc(pen, x, y, r);
        }
        let wing = (f64::from(p.shards) / f64::from(MAX_SHARDS)).min(1.0);
        if wing > 0.0 {
            let beat = wing * (0.8 + (self.time * 4.0).sin() * 0.2);
            stroke(pen, &faded(CYAN, beat * 180.0 / 255.0), 1.5);
            pen.begin_path();
            pen.move_to(x - r * 0.5, y);
            pen.line_to(x - r * 1.4, y - r * wing * 1.2);
            pen.move_to(x - r * 0.5, y);
            pen.line_to(x - r * 1.4, y + r * wing * 1.2);
            pen.stroke();
        }
    }

    fn obstacle(&self, pen: &Pen, game: &Game, i: usize, to: &impl Fn(f64, f64) -> (f64, f64), scale: f64) {
        const ADS: [&str; 10] = ["零号区", "VOID™", "夜市", "ネオン", "RUN.", "虚空", "BREACH", "堕落", "███", "NEON"];
        let o = game.obstacles[i];
        let d = o.def;
        let t = self.time;
        let id = o.id as f64;
        let edge = game.map.border_color.0;
        let (x, y) = to(d.x, d.y);
        let (w, h) = (d.w * scale, d.h * scale);
        let own = |or: &'static str| d.glow_color.map_or(or, |c| c.0);
        match d.kind {
            ObstacleKind::Building | ObstacleKind::Barrier => {
                let front = (d.extrude_height.unwrap_or(0.0) * scale * 0.35).max(8.0);
                fill(pen, "#0d0d16");
                pen.fill_rect(x, y + h, w, front);
                let (columns, rows) = ((w / 9.0).floor().max(1.0) as u32, (front / 11.0).floor().max(1.0) as u32);
                for row in 0..rows {
                    for column in 0..columns {
                        let roll = seed(id * 100.0 + f64::from(row) * 20.0 + f64::from(column) + 500.0);
                        if roll > 0.45 {
                            let lit = match (roll * 3.0).floor() as u32 {
                                0 => rgba("0,245,255", 0.3 + roll * 0.2),
                                1 => rgba("255,200,80", 0.25 + roll * 0.15),
                                _ => rgba("255,0,204", 0.2 + roll * 0.15),
                            };
                            fill(pen, &lit);
                            pen.fill_rect(
                                x + f64::from(column) * 9.0 + 2.0,
                                y + h + f64::from(row) * 11.0 + 3.0,
                                4.0,
                                5.0,
                            );
                        }
                    }
                }
                fill(pen, &[edge, "33"].concat());
                pen.fill_rect(x, y + h + front - 2.0, w, 2.0);
                stroke(pen, &[edge, "33"].concat(), 0.5);
                pen.stroke_rect(x, y + h, w, front);
                fill(pen, "#08080f");
                pen.fill_rect(x - 2.0, y, 2.0, h + front);
                fill(pen, "#1a1a26");
                pen.fill_rect(x, y, w, h);
                let (columns, rows) = ((w / 8.0).floor().max(1.0) as u32, (h / 10.0).floor().max(1.0) as u32);
                for row in 0..rows {
                    for column in 0..columns {
                        let roll = seed(id * 100.0 + f64::from(row) * 20.0 + f64::from(column));
                        if roll > 0.5 {
                            const ROOF: [&str; 3] =
                                ["rgba(0,245,255,0.18)", "rgba(255,200,80,0.14)", "rgba(255,0,204,0.1)"];
                            fill(pen, ROOF[((roll * 3.0).floor() as usize).min(2)]);
                            pen.fill_rect(x + f64::from(column) * 8.0 + 2.0, y + f64::from(row) * 10.0 + 3.0, 3.0, 4.0);
                        }
                    }
                }
                fill(pen, &[edge, "55"].concat());
                pen.fill_rect(x, y, w, 2.0);
                stroke(pen, &[edge, "44"].concat(), 1.0);
                pen.stroke_rect(x, y, w, h);
            }
            ObstacleKind::Debris => {
                fill(pen, "#1a1420");
                pen.fill_rect(x, y, w, h);
                stroke(pen, "rgba(0,245,255,0.1)", 0.5);
                for k in 0..3 {
                    let dx = x + seed(id * 30.0 + f64::from(k)) * w;
                    let dy = y + seed(id * 30.0 + f64::from(k) + 10.0) * h;
                    line(pen, (dx, dy), (dx + w * 0.4, dy + h * 0.3));
                }
            }
            ObstacleKind::Tree => {
                let left = o.hp / d.max_hp;
                let (cx, cy) = (x + w / 2.0, y + h / 2.0);
                let r = w.max(h) * 0.55 * left.max(0.4);
                let (a, b) = (rgba("20,80,20", 0.9 * left), rgba("10,50,10", 0.7 * left));
                if radial(pen, cx, cy, 0.0, r, &[(0.0, &a), (0.6, &b), (1.0, "rgba(0,30,0,0)")]) {
                    disc(pen, cx, cy, r);
                }
                stroke(pen, &rgba("0,200,60", left * 0.35), 1.0);
                ring(pen, cx, cy, r);
            }
            ObstacleKind::Terminal => {
                let color = own("#00ff88");
                let beat = 0.6 + (t * 3.0 + id).sin() * 0.4;
                fill(pen, "#0a100a");
                pen.fill_rect(x, y, w, h);
                stroke(pen, color, 1.5);
                pen.stroke_rect(x, y, w, h);
                fill(pen, &faded(color, beat * 100.0 / 255.0));
                write(pen, "LOG", x + w / 2.0, y + h / 2.0 + 3.0, &mono(false, 7.0 * scale));
            }
            ObstacleKind::Hazard => {
                let color = own("#ff00cc");
                let beat = 0.5 + (t * 2.5 + id * 0.7).sin() * 0.5;
                fill(pen, &[color, "22"].concat());
                pen.fill_rect(x, y, w, h);
                stroke(pen, &faded(color, (beat * 136.0 + 50.0) / 255.0), 2.0);
                pen.stroke_rect(x, y, w, h);
            }
            ObstacleKind::Billboard => {
                let color = own(CYAN);
                let beat = 0.7 + (t * 2.0 + id * 1.3).sin() * 0.3;
                fill(pen, "#0a0a18");
                pen.fill_rect(x, y, w, h);
                stroke(pen, color, 1.5);
                pen.stroke_rect(x, y, w, h);
                fill(pen, &faded(color, (beat * 200.0 + 55.0) / 255.0));
                let font = mono(true, (h * 0.55).min(10.0 * scale));
                write(pen, ADS[o.id % ADS.len()], x + w / 2.0, y + h * 0.65, &font);
                if (t * 7.0 + id * 3.7).sin() > 0.92 {
                    fill(pen, &[color, "22"].concat());
                    pen.fill_rect(x, y, w, h);
                }
            }
        }
        pen.set_text_align("left");
    }

    fn shots(&self, pen: &Pen, game: &Game, to: &impl Fn(f64, f64) -> (f64, f64), scale: f64, reduced: bool) {
        for b in game.projectiles.iter().filter(|b| b.active) {
            let (x, y) = to(b.x, b.y);
            if b.fuse > 0.0 {
                let full = 1.0 - b.fuse.max(0.0) / 1.3;
                let r = b.blast_radius * scale;
                fill(pen, &rgba("255,120,40", 0.05 + full * 0.18));
                disc(pen, x, y, r);
                stroke(pen, &rgba("255,150,60", 0.5 + full * 0.5), 1.5);
                ring(pen, x, y, r);
                fill(pen, "#ffcc66");
                disc(pen, x, y, (5.0 * scale).max(2.0));
                continue;
            }
            let r = (b.radius * scale).max(2.0);
            let spark = b.is_player && b.chains > 0.0;
            let color = if spark {
                "#cc66ff"
            } else if b.is_player {
                CYAN
            } else {
                MAGENTA
            };
            let heavy = b.radius >= 6.0;
            let piercing = b.pierce > 0.0;
            let angle = b.vy.atan2(b.vx);
            let (c, s) = (angle.cos(), angle.sin());
            if spark {
                let len = r * 5.0;
                pen.save();
                if !reduced {
                    glow(pen, color, 10.0);
                }
                stroke(pen, color, (r * 0.6).max(1.0));
                pen.set_line_join("round");
                pen.begin_path();
                for k in 0..=4 {
                    let along = (f64::from(k) / 4.0 - 0.5) * len;
                    let jag = if k == 0 || k == 4 {
                        0.0
                    } else if k % 2 == 0 {
                        r * 0.9
                    } else {
                        -r * 0.9
                    };
                    let (px, py) = (x + c * along - s * jag, y + s * along + c * jag);
                    if k == 0 {
                        pen.move_to(px, py);
                    } else {
                        pen.line_to(px, py);
                    }
                }
                pen.stroke();
                fill(pen, "#ffffff");
                disc(pen, x, y, r * 0.7);
                pen.restore();
            } else if piercing || heavy {
                pen.save();
                glow(pen, color, if heavy { 14.0 } else { 8.0 } * if reduced { 0.5 } else { 1.0 });
                if piercing {
                    let len = r * 4.0;
                    pen.set_line_cap("round");
                    stroke(pen, color, r * 1.5);
                    line(pen, (x - c * len, y - s * len), (x + c * len * 0.3, y + s * len * 0.3));
                }
                fill(pen, color);
                disc(pen, x, y, if heavy { r * 1.4 } else { r });
                pen.restore();
            } else {
                fill(pen, color);
                disc(pen, x, y, r);
            }
        }
    }

    fn floor(&self, pen: &Pen, game: &Game, to: &impl Fn(f64, f64) -> (f64, f64), scale: f64) {
        let t = self.time;
        let tl = to(0.0, 0.0);
        let br = to(ARENA_W, ARENA_H);
        let (w, h) = (br.0 - tl.0, br.1 - tl.1);
        let amb = game.map.border_color.0;
        fill(pen, &game.map.floor_color);
        pen.fill_rect(tl.0, tl.1, w, h);
        pen.save();
        pen.begin_path();
        pen.rect(tl.0, tl.1, w, h);
        pen.clip();
        // Puddles that shimmer with the neon.
        for i in 0..14 {
            let k = f64::from(i);
            let n = k * 31.0;
            let at = to(120.0 + seed(n + 10.0) * (ARENA_W - 240.0), 120.0 + seed(n + 20.0) * (ARENA_H - 240.0));
            let shimmer = (0.05 + 0.035 * (t * 1.5 + k * 1.3).sin()).max(0.0);
            fill(pen, &faded(amb, shimmer));
            pen.begin_path();
            let _ = pen.ellipse(
                at.0,
                at.1,
                (16.0 + seed(n + 30.0) * 34.0) * scale,
                (7.0 + seed(n + 31.0) * 13.0) * scale,
                0.0,
                0.0,
                TAU,
            );
            pen.fill();
        }
        let middle = to(ARENA_HW, ARENA_HH);
        for k in 0..3 {
            let phase = (t * 0.22 + f64::from(k) / 3.0) % 1.0;
            stroke(pen, &faded(amb, (1.0 - phase) * 0.1), 2.0);
            ring(pen, middle.0, middle.1, phase * ARENA_W * 0.62 * scale);
        }
        let grid = game.map.grid_color.0;
        let seam = [amb, "2e"].concat();
        for i in 0..=(ARENA_W as u32 / 80) {
            let x = f64::from(i * 80);
            let major = i % 4 == 0;
            stroke(pen, if major { &seam } else { grid }, if major { 1.1 } else { 0.7 });
            line(pen, to(x, 0.0), to(x, ARENA_H));
        }
        for i in 0..=(ARENA_H as u32 / 80) {
            let y = f64::from(i * 80);
            let major = i % 4 == 0;
            stroke(pen, if major { &seam } else { grid }, if major { 1.1 } else { 0.7 });
            line(pen, to(0.0, y), to(ARENA_W, y));
        }
        pen.restore();
    }

    fn rift(&self, pen: &Pen, at: (f64, f64), scale: f64) {
        let t = self.time;
        let r = 55.0 * scale;
        let beat = 0.7 + (t * 2.5).sin() * 0.3;
        let (a, b) = (rgba("150,90,255", 0.4 * beat), rgba("0,200,255", 0.16 * beat));
        if radial(pen, at.0, at.1, 0.0, r, &[(0.0, &a), (0.5, &b), (1.0, "rgba(0,0,0,0)")]) {
            disc(pen, at.0, at.1, r);
        }
        pen.save();
        let _ = pen.translate(at.0, at.1);
        let _ = pen.rotate(t * 0.6);
        stroke(pen, &rgba("190,130,255", 0.38 * beat), 1.4);
        for _ in 0..4 {
            let _ = pen.rotate(PI / 2.0);
            pen.begin_path();
            for i in 0..=10 {
                let s = f64::from(i) / 10.0;
                let (angle, reach) = (s * 3.2, s * r * 0.92);
                if i == 0 {
                    pen.move_to(0.0, 0.0);
                } else {
                    pen.line_to(angle.cos() * reach, angle.sin() * reach);
                }
            }
            pen.stroke();
        }
        pen.restore();
        fill(pen, &rgba("225,232,255", 0.6 * beat));
        glow(pen, "#9cc0ff", 20.0 * beat);
        disc(pen, at.0, at.1, 6.0 * scale);
        pen.set_shadow_blur(0.0);
    }

    /// Searchlights, and lightning that comes oftener while a boss lives.
    fn sky(&self, pen: &Pen, game: &Game) {
        let t = self.time;
        for (ox, base, speed, color) in [(W * 0.2, -0.18, 0.25, "120,200,255"), (W * 0.8, 0.18, 0.19, "255,120,220")] {
            let angle = PI / 2.0 + base + (t * speed).sin() * 0.5;
            let len = H * 1.1;
            let (x1, y1) = (ox + (angle - 0.06).cos() * len, (angle - 0.06).sin() * len);
            let (x2, y2) = (ox + (angle + 0.06).cos() * len, (angle + 0.06).sin() * len);
            let beam = pen.create_linear_gradient(ox, 0.0, (x1 + x2) / 2.0, (y1 + y2) / 2.0);
            let _ = beam.add_color_stop(0.0, &rgba(color, 0.1));
            let _ = beam.add_color_stop(1.0, &rgba(color, 0.0));
            pen.set_fill_style_canvas_gradient(&beam);
            polygon(pen, &[(ox, 0.0), (x1, y1), (x2, y2)]);
        }
        let boss = game.enemies.iter().any(|e| e.active && e.is_boss);
        let period = if boss { 0.16 } else { 0.07 };
        let cycle = (t * period) % 1.0;
        if !game.assist.calm && cycle < 0.045 {
            let flash = 1.0 - cycle / 0.045;
            let strength = if boss { 0.2 } else { 0.12 };
            fill(pen, &rgba(if boss { "255,150,170" } else { "170,210,255" }, strength * flash));
            pen.fill_rect(0.0, 0.0, W, H);
            let strike = (t * period).floor();
            let x = seed(strike * 7.0) * W;
            stroke(pen, &rgba("225,238,255", 0.5 * flash), 1.5);
            pen.begin_path();
            pen.move_to(x, 0.0);
            for s in 1..=6 {
                let s = f64::from(s);
                pen.line_to(x + (seed(strike * 7.0 + s) - 0.5) * 64.0, H * 0.45 * (s / 6.0));
            }
            pen.stroke();
        }
    }

    fn embers(&mut self, pen: &Pen, dt: f64) {
        let t = self.time;
        for (i, e) in self.embers.iter_mut().enumerate() {
            e.y -= e.vy * dt * 60.0;
            e.x += e.drift * dt * 60.0;
            if e.y < -4.0 {
                e.y = H + 4.0;
            }
            if e.x < -4.0 {
                e.x = W + 4.0;
            } else if e.x > W + 4.0 {
                e.x = -4.0;
            }
            let flicker = 0.4 + 0.5 * (t * 3.0 + i as f64 * 1.7).sin().abs();
            let color = if e.warm { rgba("255,180,90", 0.5 * flicker) } else { rgba("120,220,255", 0.45 * flicker) };
            fill(pen, &color);
            glow(pen, if e.warm { "#ffb45a" } else { "#78dcff" }, 4.0);
            disc(pen, e.x, e.y, e.size);
        }
        pen.set_shadow_blur(0.0);
    }

    fn void_dust(&mut self, pen: &Pen, dt: f64) {
        for (i, d) in self.dust.iter_mut().enumerate() {
            d.y += d.vy * dt * 60.0;
            if d.y > H {
                d.y = 0.0;
            }
            let color = if i % 5 == 0 {
                rgba("255,0,204", d.alpha * 0.4)
            } else if i % 7 == 0 {
                rgba("255,255,255", d.alpha * 0.3)
            } else {
                rgba("0,200,255", d.alpha * 0.5)
            };
            fill(pen, &color);
            let flare = i % 11 == 0 && (self.time * 3.0 + i as f64).sin() > 0.8;
            disc(pen, d.x, d.y, if flare { d.size * 2.0 } else { d.size });
        }
    }

    /// The city along the four edges, and the rain.
    fn city(&self, pen: &Pen, phase: f64) {
        let t = self.time;
        let row = |b: Building, i: usize, x: f64, base: f64, up: bool| {
            let n = i as f64;
            let y = if up { base - b.h } else { base };
            fill(pen, &rgba("10,10,22", 0.55 + b.depth * 0.35));
            if i.is_multiple_of(3) {
                pen.fill_rect(x, y, b.w * 0.6, b.h);
                pen.fill_rect(x + b.w * 0.25, y + if up { b.h * 0.35 } else { 0.0 }, b.w * 0.75, b.h * 0.65);
                fill(pen, "rgba(20, 20, 40, 0.85)");
                let top = if up { y - 16.0 } else { y + b.h };
                let top = top + if up { 0.0 } else { -16.0 };
                pen.fill_rect(x + b.w * 0.4, top, 2.0, 16.0);
                if (t * 1.5 + n).sin() > 0.7 {
                    fill(pen, "rgba(255, 80, 80, 0.8)");
                    disc(pen, x + b.w * 0.4 + 1.0, top, 2.0);
                }
            } else {
                pen.fill_rect(x, y, b.w, b.h);
            }
            for window in 0..8 {
                let w = f64::from(window);
                let roll = seed(n * 50.0 + w);
                if roll > 0.38 {
                    let color = if roll > 0.82 {
                        rgba("255,140,30", 0.55 + roll * 0.2)
                    } else if roll > 0.65 {
                        rgba("0,255,200", 0.45 + roll * 0.15)
                    } else {
                        rgba("255,80,200", 0.35 + roll * 0.2)
                    };
                    fill(pen, &color);
                    pen.fill_rect(
                        x + seed(n * 50.0 + w + 5.0) * (b.w - 4.0),
                        y + seed(n * 50.0 + w + 20.0) * b.h * 0.75,
                        3.0,
                        4.0,
                    );
                }
            }
            if i.is_multiple_of(4) {
                const SIGNS: [&str; 3] = ["rgba(0,245,255,0.35)", "rgba(255,0,204,0.3)", "rgba(255,140,30,0.3)"];
                fill(pen, SIGNS[i % 3]);
                pen.fill_rect(x + 2.0, y + b.h * 0.15, (b.w - 4.0).min(22.0), 6.0);
            }
        };
        for b in &self.far {
            let shift = (phase * 4.0 * b.depth) % (W + b.w) - b.w;
            let x = (b.x + shift) % (W + b.w);
            fill(pen, &rgba("6,6,16", 0.45 + b.depth * 0.25));
            pen.fill_rect(x, H - b.h, b.w, b.h);
        }
        for (i, b) in self.near.iter().enumerate() {
            let shift = (phase * 12.0 * b.depth) % (W + b.w) - b.w;
            row(*b, i, (b.x + shift) % (W + b.w), H, true);
        }
        for (i, b) in self.near.iter().enumerate() {
            let shift = -(phase * 8.0 * b.depth) % (W + b.w) + b.w;
            let x = ((b.x + shift) % (W + b.w) + W + b.w) % (W + b.w);
            row(Building { h: b.h * 0.7, ..*b }, i + 200, x, 0.0, false);
        }
        let strip = 80.0;
        for (left, spread, at, windows, bright, dim) in [
            (true, 7.0, 400.0, 500.0, "rgba(0,245,255,0.4)", "rgba(255,140,30,0.35)"),
            (false, 11.0, 600.0, 700.0, "rgba(255,0,204,0.4)", "rgba(255,200,80,0.35)"),
        ] {
            let edge = if left { 0.0 } else { W - strip };
            let each = if left { 70.0 } else { 80.0 };
            fill(pen, "rgba(6, 6, 18, 0.85)");
            pen.fill_rect(edge, 0.0, strip, H);
            for i in 0..12 {
                let n = f64::from(i);
                let h = 60.0 + seed(n * spread + at) * 200.0;
                let y = seed(n * spread + at + 1.0) * (H - h);
                let w = 30.0 + seed(n * spread + at + 2.0) * 40.0;
                let x = if left { strip - w } else { edge };
                fill(pen, &rgba("12,12,24", 0.6 + seed(n * spread) * 0.3));
                pen.fill_rect(x, y, w, h);
                for window in 0..5 {
                    let k = f64::from(window);
                    let roll = seed(n * each + k + windows);
                    if roll > 0.45 {
                        fill(pen, if roll > 0.75 { bright } else { dim });
                        pen.fill_rect(
                            x + seed(n * each + k + 10.0) * (w - 4.0),
                            y + seed(n * each + k + 20.0) * h * 0.8,
                            3.0,
                            4.0,
                        );
                    }
                }
            }
        }
        for i in 0..80 {
            let n = f64::from(i);
            stroke(pen, &rgba("100,200,255", 0.03 + seed(n * 13.0 + 900.0) * 0.05), 0.5);
            let x = (seed(n * 17.0 + 200.0) * W + t * 55.0) % W;
            let y = (seed(n * 23.0 + 200.0) * H + t * 110.0) % H;
            line(pen, (x, y), (x - 4.0, y + 18.0));
        }
    }

    fn vignette(&self, pen: &Pen, game: &Game) {
        let (cx, cy) = (W / 2.0, H / 2.0);
        wash(pen, cx, cy, H * 0.3, H * 0.85, &[(0.0, "rgba(0,0,0,0)"), (1.0, "rgba(0,0,0,0.55)")]);
        let boss = game.enemies.iter().any(|e| e.active && e.is_boss);
        let tint = if boss {
            Some("255,30,60")
        } else if game.player.focus_active {
            Some("0,220,255")
        } else {
            None
        };
        if let Some(tint) = tint {
            let beat = 0.06 + 0.04 * (self.time * 3.0).sin();
            let (none, full) = (rgba(tint, 0.0), rgba(tint, beat));
            wash(pen, cx, cy, H * 0.35, H * 0.9, &[(0.0, &none), (1.0, &full)]);
        }
    }
}

/// A swept hunter with a reticle that closes as its shot charges.
#[allow(clippy::too_many_arguments)]
fn sniper(pen: &Pen, e: &Enemy, x: f64, y: f64, r: f64, face: f64, color: &str, ms: f64) {
    let t = ms / 1000.0;
    let charging = e.special_active;
    let charge = if charging { 1.0 - e.telegraph_timer.max(0.0) / 0.85 } else { 0.0 };
    let reticle = if charging { "#ff3b30" } else { color };
    let reach = r * if charging { 1.5 - charge * 0.5 } else { 1.55 };
    pen.save();
    let _ = pen.translate(x, y);
    let _ = pen.rotate(t * 2.2);
    stroke(pen, reticle, 1.4);
    glow(pen, reticle, 6.0);
    for k in 0..2 {
        let at = f64::from(k) * PI;
        arc(pen, 0.0, 0.0, reach, at - 0.55, at + 0.55);
    }
    pen.restore();
    pen.save();
    let _ = pen.translate(x, y);
    let _ = pen.rotate(face);
    fill(pen, color);
    glow(pen, color, 8.0);
    polygon(pen, &[(r * 0.2, 0.0), (-r * 0.95, r * 1.05), (-r * 0.5, 0.0), (-r * 0.95, -r * 1.05)]);
    polygon(pen, &[(r * 1.55, 0.0), (-r * 0.35, r * 0.42), (-r * 0.35, -r * 0.42)]);
    let eye = if charging { 0.55 + 0.45 * (ms * 0.03).sin() } else { 0.45 + 0.3 * (t * 4.0).sin() };
    pen.set_shadow_blur(if charging { 18.0 } else { 10.0 });
    fill(pen, &rgba(if charging { "255,70,50" } else { "255,225,150" }, eye));
    disc(pen, r, 0.0, r * (0.26 + charge * 0.12));
    pen.restore();
    pen.set_shadow_blur(0.0);
}

/// An armoured eight-sided core with plates that turn about it.
fn shielded(pen: &Pen, x: f64, y: f64, r: f64, color: &str, ms: f64) {
    let t = ms / 1000.0;
    pen.save();
    let _ = pen.translate(x, y);
    fill(pen, color);
    glow(pen, color, 8.0);
    let corners: Vec<(f64, f64)> = (0..8)
        .map(|i| {
            let a = f64::from(i) * (PI / 4.0) + PI / 8.0;
            (a.cos() * r * 0.72, a.sin() * r * 0.72)
        })
        .collect();
    polygon(pen, &corners);
    pen.set_shadow_blur(0.0);
    let _ = pen.rotate(t * 0.6);
    for k in 0..4 {
        let from = f64::from(k) * (PI / 2.0) + 0.28;
        let to = from + PI / 2.0 - 0.5;
        stroke(pen, color, r * 0.34);
        arc(pen, 0.0, 0.0, r * 0.96, from, to);
        stroke(pen, "rgba(255,255,255,0.35)", 1.0);
        arc(pen, 0.0, 0.0, r * 1.12, from, to);
    }
    pen.restore();
    fill(pen, &rgba("190,215,255", 0.4 + 0.4 * (t * 3.0).sin()));
    glow(pen, "#9cc0ff", 12.0);
    disc(pen, x, y, r * 0.3);
    pen.set_shadow_blur(0.0);
}
