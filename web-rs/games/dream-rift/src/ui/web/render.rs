//! The canvas (`engine/render/renderer.ts`): the playfield, the side panel and the comments that stream across. The
//! whole 568 × 448 frame is fitted into whatever canvas there is, so every player sees the same field.

use std::collections::HashMap;
use std::f64::consts::PI;

use kit::browser::Canvas;
use web_sys::{CanvasRenderingContext2d as Ctx, HtmlImageElement};

use super::super::manifest::{Manifest, Sheet};
use super::art::{self, Background, Bullet, Surface, circle, fill, hex_a, linear, radial, star, stroke};
use crate::engine::data::{self, CharId, Color, Shape, Variant};
use crate::engine::director::Run;
use crate::engine::math::{atan2, cos, sin};
use crate::engine::world::{EffectKind, ItemKind, Player, ShotKind};
use crate::engine::{CANVAS_H, CANVAS_W, PLAYFIELD_H, PLAYFIELD_W, POWER_MAX, SIDEBAR_W};

/// The strip of figures under the field on a tall screen.
const STATS_H: f64 = 74.0;

const INK_TOP: &str = "#0a0714";
const INK_BOT: &str = "#160d24";
const GOLD: &str = "#e7cd8c";
const GOLD_DEEP: &str = "#a3823f";
const CREAM: &str = "#f3ead2";
const CREAM_DIM: &str = "rgba(243,234,210,0.56)";
const CREAM_FAINT: &str = "rgba(243,234,210,0.34)";
const CRIMSON: &str = "#d4405a";
const SERIF: &str = "\"Cinzel\", Georgia, \"Times New Roman\", serif";

struct Comment {
    text: String,
    x: f64,
    y: f64,
    speed: f64,
    color: String,
    size: u32,
    age: f64,
}

struct Picture {
    image: HtmlImageElement,
    sheet: Sheet,
}

impl Picture {
    fn new(sheet: &Sheet) -> Option<Self> {
        let image = HtmlImageElement::new().ok()?;
        image.set_src(&sheet.url);
        Some(Self { image, sheet: sheet.clone() })
    }

    fn there(&self) -> bool {
        self.image.complete() && self.image.natural_width() > 0
    }

    /// Frame `index` of the sheet, centred and scaled to `height`.
    fn draw(&self, ctx: &Ctx, index: u32, x: f64, y: f64, height: f64) {
        let (fw, fh) = (self.sheet.frame_w, self.sheet.frame_h);
        let columns = ((f64::from(self.image.natural_width()) / fw).floor() as u32).max(1);
        let (sx, sy) = (f64::from(index % columns) * fw, f64::from(index / columns) * fh);
        let scale = height / fh;
        let (w, h) = (fw * scale, fh * scale);
        ctx.set_image_smoothing_enabled(false);
        let _ = ctx.draw_image_with_html_image_element_and_sw_and_sh_and_dx_and_dy_and_dw_and_dh(
            &self.image,
            sx,
            sy,
            fw,
            fh,
            x - w / 2.0,
            y - h / 2.0,
            w,
            h,
        );
        ctx.set_image_smoothing_enabled(true);
    }
}

pub struct Renderer {
    atlas: HashMap<(&'static str, &'static str), Option<Bullet>>,
    fairies: HashMap<(&'static str, &'static str), Vec<Surface>>,
    chibis: HashMap<&'static str, [Vec<Surface>; 3]>,
    players: HashMap<String, Picture>,
    bosses: HashMap<String, Picture>,
    boss_frames: Vec<Surface>,
    boss_theme: usize,
    drawn_theme: Option<usize>,
    boss_sheet: Option<&'static str>,
    stage: usize,
    background: Option<Background>,
    comments: Vec<Comment>,
    lane: u32,
    scroll: f64,
    time: f64,
    flash: f64,
    flash_color: &'static str,
}

fn text(ctx: &Ctx, font: &str, color: &str, words: &str, x: f64, y: f64) {
    ctx.set_font(font);
    fill(ctx, color);
    let _ = ctx.fill_text(words, x, y);
}

fn stamp(ctx: &Ctx, s: &Surface, x: f64, y: f64, w: f64, h: f64) {
    let _ = ctx.draw_image_with_html_canvas_element_and_dw_and_dh(&s.canvas, x, y, w, h);
}

/// Nine digits, in threes.
fn nine(n: f64) -> String {
    let digits = (n.floor().max(0.0) as u64).to_string();
    let digits = ["000000000".get(digits.len()..).unwrap_or(""), &digits].concat();
    let mut out = String::new();
    for (i, d) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(d);
    }
    out
}

fn whole(n: f64) -> String {
    (n as i64).to_string()
}

/// A slim dart pointing right, with a bright tip.
fn arrow(ctx: &Ctx, len: f64, w: f64, color: &str) {
    let (tip, tail) = (len / 2.0, -len / 2.0);
    let neck = tip - len * 0.42;
    stroke(ctx, &hex_a(color, 0.35));
    ctx.set_line_width(w * 2.1);
    ctx.set_line_cap("round");
    ctx.begin_path();
    ctx.move_to(tail, 0.0);
    ctx.line_to(neck, 0.0);
    ctx.stroke();
    art::polygon(ctx, &[(tip, 0.0), (neck, -w), (tail, -w * 0.5), (tail - 1.5, 0.0), (tail, w * 0.5), (neck, w)]);
    linear(ctx, (tail, 0.0), (tip, 0.0), &[(0.0, &hex_a(color, 0.85)), (0.7, color), (1.0, "#ffffff")]);
    ctx.fill();
    fill(ctx, "rgba(255,255,255,0.9)");
    ctx.fill_rect(neck - 1.0, -0.7, len * 0.3, 1.4);
}

fn rule(ctx: &Ctx, x: f64, y: f64, w: f64) {
    linear(
        ctx,
        (x, 0.0),
        (x + w, 0.0),
        &[(0.0, "rgba(231,205,140,0)"), (0.5, "rgba(231,205,140,0.55)"), (1.0, "rgba(231,205,140,0)")],
    );
    ctx.fill_rect(x, y, w, 1.0);
}

fn power_bar(ctx: &Ctx, x: f64, y: f64, w: f64, power: f64) {
    fill(ctx, "rgba(11,7,18,0.7)");
    ctx.fill_rect(x, y, w, 7.0);
    stroke(ctx, "rgba(231,205,140,0.3)");
    ctx.set_line_width(1.0);
    ctx.stroke_rect(x + 0.5, y + 0.5, w - 1.0, 6.0);
    linear(ctx, (x, 0.0), (x + w, 0.0), &[(0.0, GOLD_DEEP), (1.0, GOLD)]);
    ctx.fill_rect(x, y, w * (power / POWER_MAX).min(1.0), 7.0);
}

impl Renderer {
    pub fn new() -> Self {
        Self {
            atlas: HashMap::new(),
            fairies: HashMap::new(),
            chibis: HashMap::new(),
            players: HashMap::new(),
            bosses: HashMap::new(),
            boss_frames: Vec::new(),
            boss_theme: 0,
            drawn_theme: None,
            boss_sheet: None,
            stage: 0,
            background: None,
            comments: Vec::new(),
            lane: 0,
            scroll: 0.0,
            time: 0.0,
            flash: 0.0,
            flash_color: "#ffffff",
        }
    }

    pub fn sheets(&mut self, manifest: &Manifest) {
        let load = |all: &std::collections::BTreeMap<String, Sheet>| {
            all.iter().filter_map(|(key, sheet)| Some((key.clone(), Picture::new(sheet)?))).collect()
        };
        self.players = load(&manifest.sprites.players);
        self.bosses = load(&manifest.sprites.bosses);
    }

    pub fn begin(&mut self) {
        self.comments.clear();
        (self.lane, self.scroll, self.time, self.flash) = (0, 0.0, 0.0, 0.0);
        self.boss_sheet = None;
        self.background = None;
        self.fairies.clear();
    }

    pub fn stage(&mut self, index: usize, theme: usize) {
        self.stage = index;
        self.boss_theme = theme;
        self.background = None;
    }

    pub fn boss_sheet(&mut self, key: &'static str) {
        self.boss_sheet = Some(key);
    }

    pub fn flash(&mut self, color: &'static str, amount: f64) {
        (self.flash, self.flash_color) = (amount, color);
    }

    pub fn comment(&mut self, text: String, color: String) {
        self.lane = (self.lane + 1) % 9;
        let y = 24.0 + f64::from(self.lane) * ((PLAYFIELD_H - 72.0) / 9.0);
        let speed = 1.6 + js_sys::Math::random() * 0.9;
        let size = 13 + (js_sys::Math::random() * 3.0) as u32;
        self.comments.push(Comment { text, x: PLAYFIELD_W + 10.0, y, speed, color, size, age: 0.0 });
        // A crowd may pile up and hide things on the harder runs.
        if self.comments.len() > 64 {
            self.comments.remove(0);
        }
    }

    pub fn draw(&mut self, on: &Canvas, run: &Run, alpha: f64, ms: f64, hitbox: bool) {
        let Some(ctx) = on.flat() else { return };
        let frames = (ms / (1000.0 / 60.0)).clamp(0.0, 5.0);
        self.time += ms;
        self.scroll += 1.4 * frames;
        let dpr = on.scale;
        fill(&ctx, "#000");
        ctx.fill_rect(0.0, 0.0, on.width, on.height);
        // A tall screen has the field above and a strip of figures below.
        if on.height > on.width * 1.05 {
            let room = (on.height - STATS_H).max(120.0);
            let s = (on.width / PLAYFIELD_W).min(room / PLAYFIELD_H);
            let ox = (on.width - PLAYFIELD_W * s) / 2.0;
            let _ = ctx.set_transform(s * dpr, 0.0, 0.0, s * dpr, ox * dpr, 0.0);
            self.field(&ctx, run, alpha, frames, hitbox);
            let _ = ctx.set_transform(dpr, 0.0, 0.0, dpr, 0.0, 0.0);
            self.strip(&ctx, run, on.width, on.height - STATS_H);
        } else {
            let s = (on.width / CANVAS_W).min(on.height / CANVAS_H);
            let ox = (on.width - CANVAS_W * s) / 2.0;
            let oy = (on.height - CANVAS_H * s) / 2.0;
            let _ = ctx.set_transform(s * dpr, 0.0, 0.0, s * dpr, ox * dpr, oy * dpr);
            self.field(&ctx, run, alpha, frames, hitbox);
            self.side(&ctx, run);
        }
    }

    fn field(&mut self, ctx: &Ctx, run: &Run, alpha: f64, frames: f64, hitbox: bool) {
        let a = alpha.clamp(0.0, 1.0);
        let lerp = |prev: f64, now: f64| prev + (now - prev) * a;
        let world = &run.world;
        let theme = data::theme(self.stage);
        ctx.save();
        ctx.begin_path();
        ctx.rect(0.0, 0.0, PLAYFIELD_W, PLAYFIELD_H);
        ctx.clip();
        let stage = self.stage;
        self.background.get_or_insert_with(|| Background::new(theme, stage as u32 + 1)).draw(
            ctx,
            self.scroll,
            self.time,
        );

        let fighting = world.boss.as_ref().filter(|b| b.intro_frames <= 0);
        if let Some(b) = fighting {
            let (x, y) = (lerp(b.prev_x, b.x), lerp(b.prev_y, b.y));
            radial(
                ctx,
                (x, y, 8.0),
                (x, y, 240.0),
                &[(0.0, &hex_a(&theme.glow, 0.18)), (1.0, &hex_a(&theme.glow, 0.0))],
            );
            ctx.fill_rect(0.0, 0.0, PLAYFIELD_W, PLAYFIELD_H);
        }

        // Enemies.
        ctx.set_image_smoothing_enabled(false);
        for e in world.enemies.iter() {
            let (x, y) = (lerp(e.prev_x, e.x), lerp(e.prev_y, e.y));
            let frames = self
                .fairies
                .entry((e.variant.word(), e.color.word()))
                .or_insert_with(|| art::fairy(e.variant, art::color_hex(e.color), &theme.glow));
            let Some(frame) = frames.get((self.time / 140.0) as usize % frames.len().max(1)) else { continue };
            let scale = if e.variant == Variant::Sentinel { 1.5 } else { 1.2 };
            ctx.save();
            if e.hit_flash > 0 && !run.assist.calm {
                let _ = ctx.set_global_composite_operation("lighter");
            }
            let (w, h) = (frame.width * scale, frame.height * scale);
            stamp(ctx, frame, x - w / 2.0, y - h / 2.0, w, h);
            ctx.restore();
        }
        ctx.set_image_smoothing_enabled(true);

        // The boss.
        if let Some(b) = &world.boss {
            let (x, y) = (lerp(b.prev_x, b.x), lerp(b.prev_y, b.y));
            ctx.save();
            if b.intro_frames > 0 {
                ctx.set_global_alpha((f64::from(180 - b.intro_frames) / 60.0).min(1.0));
            }
            if b.hit_flash > 0 && !run.assist.calm {
                let _ = ctx.set_global_composite_operation("lighter");
            }
            let sheet = self.boss_sheet.and_then(|key| self.bosses.get(key));
            if let Some(picture) = sheet.filter(|p| p.there() && !p.sheet.frames.is_empty()) {
                let index = picture.sheet.frames[(self.time / 130.0) as usize % picture.sheet.frames.len()];
                picture.draw(ctx, index, x, y, 210.0);
            } else {
                if self.drawn_theme != Some(self.boss_theme) {
                    self.drawn_theme = Some(self.boss_theme);
                    self.boss_frames = art::boss(self.boss_theme);
                }
                ctx.set_image_smoothing_enabled(false);
                if let Some(frame) = self.boss_frames.get((self.time / 130.0) as usize % self.boss_frames.len().max(1))
                {
                    let (w, h) = (art::BOSS_W * 1.7, art::BOSS_H * 1.7);
                    stamp(ctx, frame, x - w / 2.0, y - h / 2.0, w, h);
                }
                ctx.set_image_smoothing_enabled(true);
            }
            ctx.restore();
        }

        // Items.
        for it in world.items.iter() {
            let (x, y) = (lerp(it.prev_x, it.x), lerp(it.prev_y, it.y));
            let (color, label) = match it.kind {
                ItemKind::Power => ("#ff4d6d", "P"),
                ItemKind::Point => ("#5fd0ff", "pt"),
                ItemKind::Life => ("#ffd34d", "1↑"),
                ItemKind::Bomb => ("#9a6bff", "B"),
            };
            fill(ctx, color);
            stroke(ctx, "#fff");
            ctx.set_line_width(1.0);
            ctx.begin_path();
            ctx.rect(x - 5.0, y - 5.0, 10.0, 10.0);
            ctx.fill();
            ctx.stroke();
            ctx.set_text_align("center");
            ctx.set_text_baseline("middle");
            text(ctx, "7px monospace", "#1a1024", label, x, y + 0.5);
        }
        ctx.set_text_align("left");
        ctx.set_text_baseline("alphabetic");

        // Shots.
        for s in world.shots.iter() {
            ctx.save();
            ctx.set_global_alpha(0.8);
            let _ = ctx.translate(lerp(s.prev_x, s.x), lerp(s.prev_y, s.y));
            let _ = ctx.rotate(atan2(s.vy, s.vx));
            let len = match s.kind {
                ShotKind::Lance => 16.0,
                ShotKind::Star => 11.0,
                _ => 12.0,
            };
            arrow(ctx, len, if s.kind == ShotKind::Wave { 2.4 } else { 3.0 }, art::color_hex(s.color));
            ctx.restore();
        }
        ctx.set_global_alpha(1.0);

        // Bullets: the round ones are stamped as they are; only those that turn or fade are transformed.
        for b in world.bullets.iter() {
            let (x, y) = (lerp(b.prev_x, b.x), lerp(b.prev_y, b.y));
            let Some(info) = self.bullet(b.shape, b.color) else { continue };
            let size = info.surface.width / art::SS * (b.draw_radius / info.radius);
            let half = size * 0.5;
            if x + half < 0.0 || x - half > PLAYFIELD_W || y + half < 0.0 || y - half > PLAYFIELD_H {
                continue;
            }
            if info.directional || b.spin != 0.0 || b.dying > 0 {
                ctx.save();
                if b.dying > 0 {
                    ctx.set_global_alpha(if b.dying >= 10 { 0.0 } else { 1.0 - f64::from(b.dying) / 10.0 });
                }
                let _ = ctx.translate(x, y);
                let _ = ctx.rotate(if info.directional { b.angle } else { b.spin * 0.04 });
                stamp(ctx, &info.surface, -half, -half, size, size);
                ctx.restore();
            } else {
                stamp(ctx, &info.surface, x - half, y - half, size, size);
            }
        }

        // Colour-safe: a ring whose dashes say the colour.
        if run.assist.color_safe {
            ctx.save();
            stroke(ctx, "#ffffff");
            ctx.set_line_width(1.5);
            for b in world.bullets.iter() {
                let (x, y) = (lerp(b.prev_x, b.x), lerp(b.prev_y, b.y));
                if b.dying > 0 || !(0.0..=PLAYFIELD_W).contains(&x) || !(0.0..=PLAYFIELD_H).contains(&y) {
                    continue;
                }
                let _ = ctx.set_line_dash(&art::dashes(b.color));
                circle(ctx, x, y, b.draw_radius * 0.62 + 3.0);
                ctx.stroke();
            }
            ctx.restore();
        }

        for p in world.players.iter().filter(|p| p.joined && !p.dead) {
            self.ship(ctx, p, lerp(p.prev_render_x, p.render_x), lerp(p.prev_render_y, p.render_y), hitbox);
        }

        // Effects.
        for e in world.effects.iter() {
            let (x, y) = (lerp(e.prev_x, e.x), lerp(e.prev_y, e.y));
            let t = f64::from(e.age) / e.ttl;
            ctx.save();
            let _ = ctx.set_global_composite_operation("lighter");
            let color = hex_a(&e.color, 1.0 - t);
            if e.kind == EffectKind::Spark {
                fill(ctx, &color);
                circle(ctx, x, y, e.size * (1.0 - t * 0.5));
                ctx.fill();
            } else {
                stroke(ctx, &color);
                ctx.set_line_width(if e.kind == EffectKind::Spell { 4.0 } else { 2.0 });
                circle(ctx, x, y, e.size * (0.4 + t));
                ctx.stroke();
            }
            ctx.restore();
        }

        self.stream(ctx, frames);

        let (mx, my) = (PLAYFIELD_W / 2.0, PLAYFIELD_H / 2.0);
        radial(
            ctx,
            (mx, my, PLAYFIELD_H * 0.3),
            (mx, my, PLAYFIELD_H * 0.78),
            &[(0.0, "rgba(0,0,0,0)"), (1.0, "rgba(0,0,0,0.42)")],
        );
        ctx.fill_rect(0.0, 0.0, PLAYFIELD_W, PLAYFIELD_H);

        if fighting.is_some() {
            boss_bar(ctx, run);
        }
        if self.flash > 0.0 {
            fill(ctx, &hex_a(self.flash_color, self.flash * 0.5));
            ctx.fill_rect(0.0, 0.0, PLAYFIELD_W, PLAYFIELD_H);
            self.flash *= 0.86f64.powf(frames);
            if self.flash < 0.02 {
                self.flash = 0.0;
            }
        }
        ctx.restore();
    }

    fn bullet(&mut self, shape: Shape, color: Color) -> Option<Bullet> {
        self.atlas.entry((shape.word(), color.word())).or_insert_with(|| art::bullet(shape, color)).clone()
    }

    fn ship(&mut self, ctx: &Ctx, p: &Player, x: f64, y: f64, hitbox: bool) {
        let blink = p.invuln > 0 && (p.invuln / 4) % 2 == 0;
        let c = data::character(p.char_id);
        // The orbs beside her as she grows.
        let tier = if p.power >= 64.0 { 2 } else { u32::from(p.power >= 32.0) };
        for i in 0..tier {
            let side = if i % 2 == 0 { -1.0 } else { 1.0 };
            let ox = x + f64::from(i + 1) * if p.focus { 9.0 } else { 15.0 } * side;
            radial(ctx, (ox, y - 2.0, 0.0), (ox, y - 2.0, 5.0), &[(0.0, "#fff"), (1.0, &hex_a(&c.accent, 0.0))]);
            circle(ctx, ox, y - 2.0, 5.0);
            ctx.fill();
        }
        ctx.save();
        ctx.set_global_alpha(if blink {
            0.4
        } else if p.is_local {
            1.0
        } else {
            0.92
        });
        if let Some(picture) = self.players.get(p.char_id.word()).filter(|pic| pic.there()) {
            let s = &picture.sheet;
            let frames = if p.move_dir < 0.0 {
                &s.left
            } else if p.move_dir > 0.0 {
                &s.right
            } else {
                &s.idle
            };
            if !frames.is_empty() {
                picture.draw(ctx, frames[(p.anim_time / 9) as usize % frames.len()], x, y - 2.0, 58.0);
            }
        } else {
            let sets = self.chibis.entry(id_word(p.char_id)).or_insert_with(|| art::dreamer(c));
            let set = &sets[if p.move_dir < 0.0 {
                1
            } else if p.move_dir > 0.0 {
                2
            } else {
                0
            }];
            if let Some(frame) = set.get((p.anim_time / 7) as usize % set.len().max(1)) {
                let (w, h) = (art::CHIBI_W * 1.2, art::CHIBI_H * 1.2);
                ctx.set_image_smoothing_enabled(false);
                stamp(ctx, frame, x - w / 2.0, y - h / 2.0 + 2.0, w, h);
                ctx.set_image_smoothing_enabled(true);
            }
        }
        ctx.restore();
        if !p.is_local {
            ctx.set_text_align("center");
            text(
                ctx,
                "8px sans-serif",
                &hex_a(&c.accent, 0.95),
                &p.name.chars().take(10).collect::<String>(),
                x,
                y - 26.0,
            );
            ctx.set_text_align("left");
            return;
        }
        if !p.focus && !hitbox {
            return;
        }
        if p.focus {
            ctx.save();
            let _ = ctx.translate(x, y);
            let _ = ctx.rotate(self.time * 0.004);
            stroke(ctx, "#ff5577");
            ctx.set_line_width(1.4);
            let points: Vec<(f64, f64)> =
                (0..8).map(|i| (PI / 4.0) * f64::from(i)).map(|a| (cos(a) * 8.0, sin(a) * 8.0)).collect();
            art::polygon(ctx, &points);
            ctx.stroke();
            ctx.restore();
        }
        if hitbox {
            let r = p.hitbox_r + 1.4;
            stroke(ctx, "#ff3b6b");
            ctx.set_line_width(1.0);
            ctx.stroke_rect((x - r).round() + 0.5, (y - r).round() + 0.5, (r * 2.0).round(), (r * 2.0).round());
        }
        fill(ctx, "#fff");
        circle(ctx, x, y, p.hitbox_r + 0.6);
        ctx.fill();
    }

    /// The comments, newest drawn first.
    fn stream(&mut self, ctx: &Ctx, frames: f64) {
        ctx.save();
        ctx.set_text_baseline("middle");
        let mut i = self.comments.len();
        while i > 0 {
            i -= 1;
            let c = &mut self.comments[i];
            c.x -= c.speed * frames;
            c.age += frames;
            let fade = (c.age / 8.0).min(1.0);
            let slide = (1.0 - fade) * 8.0;
            ctx.set_global_alpha(fade);
            ctx.set_font(
                &["bold ", &c.size.to_string(), "px \"Hiragino Kaku Gothic ProN\",\"Noto Sans JP\",sans-serif"]
                    .concat(),
            );
            let w = ctx.measure_text(&c.text).map_or(0.0, |m| m.width());
            ctx.set_line_width(3.0);
            stroke(ctx, "rgba(0,0,0,0.7)");
            let _ = ctx.stroke_text(&c.text, c.x + slide, c.y);
            fill(ctx, &c.color);
            let _ = ctx.fill_text(&c.text, c.x + slide, c.y);
            if c.x + w < -10.0 {
                self.comments.remove(i);
            }
        }
        ctx.restore();
    }

    /// The figures under the field on a tall screen.
    fn strip(&self, ctx: &Ctx, run: &Run, w: f64, top: f64) {
        linear(ctx, (0.0, top), (0.0, top + STATS_H), &[(0.0, INK_TOP), (1.0, INK_BOT)]);
        ctx.fill_rect(0.0, top, w, STATS_H);
        fill(ctx, GOLD_DEEP);
        ctx.fill_rect(0.0, top, w, 2.0);
        fill(ctx, GOLD);
        ctx.fill_rect(0.0, top + 2.0, w, 1.0);
        let Some(p) = local(run) else { return };
        let small = ["600 9px ", SERIF].concat();
        ctx.set_text_baseline("alphabetic");
        ctx.set_text_align("left");
        text(ctx, &small, GOLD_DEEP, "SCORE", 12.0, top + 16.0);
        text(ctx, "bold 16px monospace", CREAM, &nine(p.score), 12.0, top + 36.0);
        text(ctx, "9px monospace", CREAM_FAINT, &["HI ", &nine(run.hi_score)].concat(), 12.0, top + 52.0);
        let mid = (w * 0.45).round();
        fill(ctx, GOLD);
        star(ctx, mid, top + 22.0, 6.0, 2.6, 5);
        ctx.fill();
        text(ctx, "bold 15px monospace", CREAM, &["×", &whole(p.lives)].concat(), mid + 11.0, top + 27.0);
        fill(ctx, CRIMSON);
        star(ctx, mid, top + 46.0, 6.0, 2.6, 5);
        ctx.fill();
        text(ctx, "bold 15px monospace", CREAM, &["×", &whole(p.bombs)].concat(), mid + 11.0, top + 51.0);
        let px = (w * 0.63).round();
        text(ctx, &small, GOLD_DEEP, "POWER", px, top + 16.0);
        power_bar(ctx, px, top + 22.0, w - px - 14.0, p.power);
        text(ctx, &small, GOLD_DEEP, "GRAZE", px, top + 46.0);
        text(ctx, "bold 13px monospace", CREAM, &p.graze.to_string(), px + 40.0, top + 47.0);
    }

    fn side(&self, ctx: &Ctx, run: &Run) {
        let x0 = PLAYFIELD_W;
        linear(ctx, (x0, 0.0), (CANVAS_W, 0.0), &[(0.0, INK_TOP), (1.0, INK_BOT)]);
        ctx.fill_rect(x0, 0.0, SIDEBAR_W, CANVAS_H);
        fill(ctx, GOLD_DEEP);
        ctx.fill_rect(x0, 0.0, 3.0, CANVAS_H);
        fill(ctx, GOLD);
        ctx.fill_rect(x0 + 3.0, 0.0, 1.0, CANVAS_H);
        ctx.set_global_alpha(0.4);
        fill(ctx, GOLD_DEEP);
        ctx.fill_rect(CANVAS_W - 1.0, 0.0, 1.0, CANVAS_H);
        ctx.set_global_alpha(1.0);

        let x = x0 + 16.0;
        ctx.set_text_baseline("alphabetic");
        ctx.set_text_align("left");
        let title = ["600 19px ", SERIF].concat();
        let small = ["600 9px ", SERIF].concat();
        text(ctx, &title, CREAM, "DREAM", x, 34.0);
        text(ctx, &title, GOLD, "RIFT", x, 56.0);
        text(
            ctx,
            "10px \"Hiragino Kaku Gothic ProN\",\"Noto Sans JP\",sans-serif",
            CRIMSON,
            "夢の裂け目",
            x + 64.0,
            56.0,
        );
        rule(ctx, x, 66.0, SIDEBAR_W - 32.0);
        let name = data::stage(run.stage_index).name.to_uppercase();
        text(
            ctx,
            "9px sans-serif",
            CREAM_DIM,
            &["STAGE ", &(run.stage_index + 1).to_string(), " · ", &name].concat(),
            x,
            80.0,
        );

        let Some(p) = local(run) else { return };
        let mut y = 106.0;
        for (label, value, color) in [("HISCORE", nine(run.hi_score), GOLD), ("SCORE", nine(p.score), CREAM)] {
            text(ctx, &small, GOLD_DEEP, label, x, y);
            text(ctx, "bold 15px monospace", color, &value, x + 2.0, y + 18.0);
            y += 40.0;
        }
        for (label, count, color, step) in [("PLAYER", p.lives, GOLD, 26.0), ("BOMB", p.bombs, CRIMSON, 30.0)] {
            text(ctx, &small, GOLD_DEEP, label, x, y);
            fill(ctx, color);
            for i in 0..(count.clamp(0.0, 8.0) as u32) {
                star(ctx, x + 2.0 + f64::from(i) * 16.0 + 6.0, y + 10.0, 5.0, 2.2, 5);
                ctx.fill();
            }
            y += step;
        }
        text(ctx, &small, GOLD_DEEP, "POWER", x, y);
        let pw = SIDEBAR_W - 34.0;
        power_bar(ctx, x, y + 6.0, pw, p.power);
        text(ctx, "9px monospace", CREAM, &[&whole(p.power), "/", &whole(POWER_MAX)].concat(), x + pw - 38.0, y + 4.0);
        y += 34.0;
        text(ctx, &small, GOLD_DEEP, "GRAZE", x, y);
        text(ctx, "bold 14px monospace", CREAM, &p.graze.to_string(), x + 2.0, y + 16.0);
        y += 34.0;
        if !run.coop {
            return;
        }
        rule(ctx, x, y - 8.0, SIDEBAR_W - 32.0);
        text(ctx, &small, GOLD_DEEP, "DREAMERS", x, y + 6.0);
        y += 14.0;
        for p in run.world.players.iter().filter(|p| p.joined) {
            fill(ctx, &data::character(p.char_id).accent);
            circle(ctx, x + 4.0, y + 6.0, 4.0);
            ctx.fill();
            let font = if p.is_local { "bold 11px sans-serif" } else { "11px sans-serif" };
            let color = if p.dead { "rgba(212,64,90,0.85)" } else { CREAM };
            text(ctx, font, color, &p.name.chars().take(9).collect::<String>(), x + 14.0, y + 10.0);
            ctx.set_text_align("right");
            text(ctx, "9px monospace", CRIMSON, &["♥", &whole(p.lives)].concat(), CANVAS_W - 12.0, y + 10.0);
            ctx.set_text_align("left");
            y += 18.0;
        }
    }
}

fn id_word(id: CharId) -> &'static str {
    id.word()
}

fn local(run: &Run) -> Option<&Player> {
    let world = &run.world;
    world
        .players
        .get(run.local_slot)
        .or_else(|| world.players.iter().find(|p| p.is_local))
        .or_else(|| world.players.first())
}

/// The boss's health, its cards as stars, the spell's name and the time it has left.
fn boss_bar(ctx: &Ctx, run: &Run) {
    let Some(boss) = &run.world.boss else { return };
    if boss.phase_max_hp <= 0.0 {
        return;
    }
    let pad = 24.0;
    let w = PLAYFIELD_W - pad * 2.0;
    let left = (boss.hp / boss.phase_max_hp).clamp(0.0, 1.0);
    fill(ctx, "rgba(8,5,14,0.6)");
    ctx.fill_rect(pad, 8.0, w, 5.0);
    linear(ctx, (pad, 0.0), (pad + w, 0.0), &[(0.0, CRIMSON), (1.0, GOLD)]);
    ctx.fill_rect(pad, 8.0, w * left, 5.0);
    stroke(ctx, "rgba(231,205,140,0.4)");
    ctx.set_line_width(1.0);
    ctx.stroke_rect(pad - 0.5, 7.5, w + 1.0, 6.0);
    let cards = boss.cards.len();
    for i in 0..cards {
        fill(ctx, if i <= boss.phase_index { GOLD } else { "rgba(231,205,140,0.28)" });
        star(ctx, pad + 4.0 + (i as f64 * (w - 8.0)) / (cards as f64 - 1.0).max(1.0), 5.0, 3.4, 1.5, 5);
        ctx.fill();
    }
    let card = boss.card();
    if let Some(card) = card.filter(|c| c.is_spell) {
        ctx.set_text_align("right");
        text(ctx, "italic 12px \"Playfair Display\", Georgia, serif", CREAM, &card.name, PLAYFIELD_W - pad, 28.0);
        ctx.set_text_align("left");
    }
    if card.is_some_and(|c| c.time_limit > 0.0) {
        let secs = boss.time_left_frames / 60.0;
        let tenths = (secs * 10.0).round().max(0.0) as i64;
        let said = [&(tenths / 10).to_string() as &str, ".", &(tenths % 10).to_string()].concat();
        text(ctx, "bold 13px monospace", if secs < 6.0 { CRIMSON } else { GOLD }, &said, pad, 28.0);
    }
    ctx.set_text_align("center");
    text(ctx, &["600 11px ", SERIF].concat(), CREAM, boss.name, PLAYFIELD_W / 2.0, 28.0);
    ctx.set_text_align("left");
}
