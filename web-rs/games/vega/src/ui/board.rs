//! The board's picture (`engine/Renderer.ts`): a cached backdrop, then stains, fields, beams, instruments, specimens,
//! canisters, effects, the cursor and the sweep. Also paints the icons beside the names.

use std::cell::RefCell;
use std::f64::consts::PI;

use kit::browser::{Canvas, document, wasm_bindgen, web_sys};
use wasm_bindgen::JsCast;
use web_sys::{CanvasRenderingContext2d as Ctx, Element, HtmlCanvasElement};

use super::art::{self, Body, Instrument, TAU, arc, circle, dash, dot, fill, line, stroke};
use super::fx::{Effects, Kind, STAIN_LIFE};
use crate::engine::data::{Attack, CELL, COLS, EnemyType, HEIGHT, ROWS, TowerType, WIDTH, tower};
use crate::engine::grid::{CellKind, Grid, Point};
use crate::engine::sim::{Sim, Tower};

#[derive(Clone, Copy)]
pub struct Cursor {
    pub cx: i32,
    pub cy: i32,
    /// An instrument to preview.
    pub build: Option<TowerType>,
    pub valid: bool,
    /// The keyboard's: drawn as a bracket even with nothing to build.
    pub keyboard: bool,
}

pub struct Scene<'a> {
    pub sim: &'a Sim,
    pub effects: &'a Effects,
    /// Seconds of play.
    pub time: f64,
    pub cursor: Option<Cursor>,
    pub selected: Option<&'a Tower>,
    pub still: bool,
}

pub fn draw(on: &Canvas, scene: Option<Scene>) {
    if let Some(scene) = scene
        && on.element.has_attribute("data-board")
    {
        board(on, &scene);
    }
    glyphs(on.scale);
}

fn context(canvas: &HtmlCanvasElement) -> Option<Ctx> {
    canvas.get_context("2d").ok()??.dyn_into().ok()
}

/// Fits the canvas into its box (as large as it goes at 1200 by 780) and gives its context, measured in the board's
/// own units.
fn fit(on: &Canvas) -> Option<Ctx> {
    let canvas = &on.element;
    let container = canvas.closest(".vg-board").ok()??;
    let (cw, ch) = (f64::from(container.client_width()), f64::from(container.client_height()));
    if cw <= 0.0 || ch <= 0.0 {
        return None;
    }
    let scale = f64::min(cw / WIDTH, ch / HEIGHT);
    let style = canvas.style();
    let wanted =
        [(WIDTH * scale).floor(), (HEIGHT * scale).floor()].map(|v| [(v as i64).to_string().as_str(), "px"].concat());
    if style.get_property_value("width").ok()? != wanted[0] || style.get_property_value("height").ok()? != wanted[1] {
        let _ = style.set_property("width", &wanted[0]);
        let _ = style.set_property("height", &wanted[1]);
    }
    // As the kit measures it, so that the two do not take turns.
    let pixels = [canvas.client_width(), canvas.client_height()].map(|v| (f64::from(v) * on.scale).round() as u32);
    if pixels[0] == 0 || pixels[1] == 0 {
        return None;
    }
    if (canvas.width(), canvas.height()) != (pixels[0], pixels[1]) {
        canvas.set_width(pixels[0]);
        canvas.set_height(pixels[1]);
    }
    let ctx = context(canvas)?;
    ctx.set_transform(f64::from(pixels[0]) / WIDTH, 0.0, 0.0, f64::from(pixels[1]) / HEIGHT, 0.0, 0.0).ok()?;
    Some(ctx)
}

/// The icons: each painted once, and again when the element is given another.
fn glyphs(scale: f64) {
    let Ok(all) = document().query_selector_all("canvas[data-glyph]") else { return };
    for i in 0..all.length() {
        let Some(el) = all.item(i).and_then(|node| node.dyn_into::<HtmlCanvasElement>().ok()) else { continue };
        let what = el.get_attribute("data-glyph").unwrap_or_default();
        if el.get_attribute("data-drawn").as_deref() != Some(&what) {
            paint(&el, &what, scale);
            let _ = el.set_attribute("data-drawn", &what);
        }
    }
}

fn paint(el: &Element, what: &str, scale: f64) -> Option<()> {
    let canvas: &HtmlCanvasElement = el.unchecked_ref();
    let size: f64 = el.get_attribute("data-size")?.parse::<u32>().ok()?.into();
    canvas.set_width((size * scale) as u32);
    canvas.set_height((size * scale) as u32);
    let ctx = context(canvas)?;
    ctx.set_transform(scale, 0.0, 0.0, scale, 0.0, 0.0).ok()?;
    ctx.clear_rect(0.0, 0.0, size, size);
    let mut parts = what.split(':');
    let (kind, index, last) = (parts.next()?, parts.next()?.parse::<usize>().ok()?, parts.next()?);
    let mid = size / 2.0;
    if kind == "i" {
        let tier = last.parse().unwrap_or(0);
        let o = Instrument { tier, ..Instrument::default() };
        art::instrument(&ctx, crate::engine::data::TOWERS[index], mid, mid, size * 0.9, &o);
    } else {
        let kind = crate::engine::data::RULES.enemies.0[index].is;
        let o = Body {
            scale: (size * 0.3) / art::look(kind, false).r,
            still: true,
            phase: 0.7,
            revealed: true,
            cloaked: last == "1",
            shield: if kind == EnemyType::Doubt { 1.0 } else { 0.0 },
            ..Body::default()
        };
        art::specimen(&ctx, kind, mid, mid, &o);
    }
    Some(())
}

thread_local! {
    static BACKDROP: RefCell<Option<(String, HtmlCanvasElement)>> = const { RefCell::new(None) };
}

fn backdrop(ctx: &Ctx, sim: &Sim, grid: &Grid) {
    // Its words are set in the game's face: painted again once that has come.
    let faces = document().fonts().check("11px 'IBM Plex Mono'").unwrap_or(true);
    let key = [sim.map.word(), if faces { "1" } else { "0" }].concat();
    BACKDROP.with_borrow_mut(|cache| {
        if cache.as_ref().is_none_or(|(had, _)| *had != key) {
            let Some(made) = document().create_element("canvas").ok() else { return };
            let made: HtmlCanvasElement = made.unchecked_into();
            made.set_width(WIDTH as u32);
            made.set_height(HEIGHT as u32);
            if let Some(on) = context(&made) {
                paint_backdrop(&on, grid);
            }
            *cache = Some((key, made));
        }
        if let Some((_, canvas)) = cache {
            let _ = ctx.draw_image_with_html_canvas_element_and_dw_and_dh(canvas, 0.0, 0.0, WIDTH, HEIGHT);
        }
    });
}

fn board(on: &Canvas, scene: &Scene) {
    let Some(ctx) = fit(on) else { return };
    let ctx = &ctx;
    let (sim, effects) = (scene.sim, scene.effects);
    let Some(grid) = sim.board() else { return };
    let assist = effects.assist;
    // The effects are the default palette's; the bars take the run's.
    let p = art::palette(false);
    let pal = art::palette(assist.safe);
    backdrop(ctx, sim, grid);

    // Stains: a dark blot that fades.
    for s in &effects.stains {
        ctx.save();
        ctx.set_global_alpha(0.55 * (1.0 - s.age / STAIN_LIFE));
        fill(ctx, s.color);
        ctx.begin_path();
        for i in 0..=10 {
            let a = (f64::from(i) / 10.0) * TAU;
            let rr = s.r * (0.7 + 0.3 * (a * 3.0 + s.seed).sin());
            let (px, py) = (s.at.x + a.cos() * rr, s.at.y + a.sin() * rr);
            if i == 0 { ctx.move_to(px, py) } else { ctx.line_to(px, py) }
        }
        ctx.fill();
        ctx.restore();
    }

    // Fields under everything.
    for tw in &sim.towers {
        let at = tw.at();
        match tw.def().attack {
            Attack::Aura => field(ctx, at, tw.range_px(), &p.sedative, 0.07),
            Attack::Support => field(ctx, at, tw.range_px(), &p.mint, 0.035),
            _ => {}
        }
    }

    // Beams under the instruments.
    for tw in &sim.towers {
        if tw.def().attack != Attack::Beam {
            continue;
        }
        let Some(e) = tw.beam_target.and_then(|id| sim.enemies.iter().find(|e| e.id == id)) else { continue };
        let at = tw.at();
        let (tx, ty) = (at.x + tw.aim.cos() * 22.0, at.y + tw.aim.sin() * 22.0);
        ctx.save();
        ctx.set_line_cap("round");
        stroke(ctx, &p.thermal);
        ctx.set_global_alpha(0.5);
        ctx.set_line_width(5.0 + tw.tier as f64);
        line(ctx, tx, ty, e.x, e.y);
        ctx.set_global_alpha(1.0);
        stroke(ctx, &p.white);
        ctx.set_line_width(1.5);
        line(ctx, tx, ty, e.x, e.y);
        ctx.restore();
    }

    for tw in &sim.towers {
        let at = tw.at();
        let o = Instrument {
            aim: tw.aim,
            tier: tw.tier,
            safe: assist.safe,
            t: if scene.still { 0.0 } else { scene.time },
            stunned: tw.stun_timer > 0.0,
            buffed: tw.buff_damage > 0.0,
            fired_age: tw.fired_age,
            ghost: false,
        };
        art::instrument(ctx, tw.r#type, at.x, at.y, CELL * 0.78, &o);
    }

    for e in &sim.enemies {
        let ahead = grid.lanes[e.lane].position(e.dist + 6.0);
        let o = Body {
            t: scene.time,
            phase: e.phase,
            heading: (ahead.y - e.y).atan2(ahead.x - e.x),
            shield: if e.max_shield > 0.0 { e.shield / e.max_shield } else { 0.0 },
            cloaked: e.cloaked(),
            revealed: e.revealed,
            shed: e.shed,
            still: scene.still,
            hit_age: e.hit_age,
            burning: e.burn_timer > 0.0,
            slowed: e.slow > 0.0,
            safe: assist.safe,
            calm: assist.calm,
            scale: 1.0,
        };
        art::specimen(ctx, e.r#type, e.x, e.y, &o);
        if e.cloaked() && !e.revealed {
            continue;
        }
        // A thin HP bar on a dark track, wider for bosses.
        let r = art::look(e.r#type, false).r;
        let boss = e.def().boss == Some(true);
        let w = if boss { 56.0 } else { f64::max(16.0, r * 2.0) };
        let part = f64::max(0.0, e.health / e.max_health);
        let by = e.y - r - if boss { 14.0 } else { 8.0 };
        fill(ctx, &p.ink);
        ctx.fill_rect(e.x - w / 2.0 - 1.0, by - 1.0, w + 2.0, if boss { 5.0 } else { 4.0 });
        fill(ctx, if part > 0.35 { &pal.mint } else { &pal.blood });
        ctx.fill_rect(e.x - w / 2.0, by, w * part, if boss { 3.0 } else { 2.0 });
    }

    // Canisters on a short arc.
    for shot in &sim.projectiles {
        let k = f64::min(1.0, shot.age / shot.duration);
        let lift = (PI * k).sin() * 26.0;
        ctx.save();
        let _ = ctx.translate(shot.x, shot.y - lift);
        let _ = ctx.rotate(k * 6.0);
        art::round_rect(ctx, -6.0, -3.0, 12.0, 6.0, 3.0);
        fill(ctx, &p.enamel);
        ctx.fill();
        fill(ctx, &p.chemical);
        ctx.fill_rect(-1.0, -3.0, 6.0, 6.0);
        ctx.restore();
    }

    draw_effects(ctx, effects);
    overlay(ctx, scene);

    // One sweep after a wave clears, and a slow idle one unless still.
    let sweeping = effects.sweep >= 0.0;
    let y = if sweeping {
        effects.sweep * HEIGHT
    } else if scene.still {
        -1.0
    } else {
        ((scene.time % 9.0) / 9.0) * HEIGHT * 1.4 - HEIGHT * 0.2
    };
    if (0.0..=HEIGHT).contains(&y) {
        ctx.save();
        ctx.set_global_alpha(if sweeping { 0.22 } else { 0.05 });
        fill(ctx, &p.mint);
        ctx.fill_rect(0.0, y - 1.0, WIDTH, 2.0);
        art::dim(ctx, 0.5);
        ctx.fill_rect(0.0, y - 14.0, WIDTH, 12.0);
        ctx.restore();
    }

    if effects.leak_glow > 0.0 {
        ctx.save();
        ctx.set_global_alpha(f64::min(1.0, effects.leak_glow * 1.2) * 0.45);
        stroke(ctx, &p.blood);
        ctx.set_line_width(18.0);
        ctx.stroke_rect(9.0, 9.0, WIDTH - 18.0, HEIGHT - 18.0);
        ctx.restore();
    }
}

fn field(ctx: &Ctx, at: Point, r: f64, colour: &str, alpha: f64) {
    ctx.save();
    ctx.set_global_alpha(alpha);
    fill(ctx, colour);
    circle(ctx, at.x, at.y, r);
    ctx.fill();
    ctx.set_global_alpha(alpha * 3.0);
    stroke(ctx, colour);
    dash(ctx, &[4.0, 6.0]);
    ctx.set_line_width(1.0);
    ctx.stroke();
    ctx.restore();
}

fn ease_out(k: f64) -> f64 {
    1.0 - (1.0 - k) * (1.0 - k)
}

fn draw_effects(ctx: &Ctx, effects: &Effects) {
    for f in &effects.fx {
        let k = f.age / f.life;
        ctx.save();
        ctx.set_global_alpha(1.0 - k);
        match &f.kind {
            Kind::Tracer { from, to, color, width } => {
                stroke(ctx, color);
                ctx.set_line_width(*width);
                ctx.set_line_cap("round");
                line(ctx, from.x, from.y, to.x, to.y);
                fill(ctx, color);
                circle(ctx, to.x, to.y, 3.0 + 6.0 * k);
                ctx.set_global_alpha((1.0 - k) * 0.5);
                ctx.fill();
            }
            Kind::Arc { points } => {
                stroke(ctx, &art::palette(false).electric);
                ctx.set_line_width(2.0);
                ctx.set_line_join("bevel");
                polyline(ctx, points);
            }
            Kind::Ring { at, r0, r1, color, dash: dashed } => {
                stroke(ctx, color);
                ctx.set_line_width(2.0);
                if *dashed {
                    dash(ctx, &[5.0, 5.0]);
                }
                circle(ctx, at.x, at.y, r0 + (r1 - r0) * ease_out(k));
                ctx.stroke();
            }
            Kind::Drops { at, color, seeds, big } => {
                fill(ctx, color);
                let reach = if *big { 46.0 } else { 22.0 };
                for (i, s) in seeds.iter().enumerate() {
                    let a = s * TAU + i as f64;
                    let d = reach * ease_out(k) * (0.5 + s * 0.5);
                    let size = if *big { 4.0 } else { 2.5 };
                    dot(ctx, at.x + a.cos() * d, at.y + a.sin() * d, size * (1.0 - k * 0.6));
                }
            }
            Kind::Text { at, text, color } => {
                fill(ctx, color);
                ctx.set_font("500 13px 'IBM Plex Mono', ui-monospace, monospace");
                ctx.set_text_align("center");
                let _ = ctx.fill_text(text, at.x, at.y - k * 16.0);
            }
        }
        ctx.restore();
    }
}

fn overlay(ctx: &Ctx, scene: &Scene) {
    let p = art::palette(false);
    let c = CELL;
    if let Some(tw) = scene.selected {
        range_ring(ctx, tw.at(), tw.range_px(), &p.mint);
        ctx.save();
        stroke(ctx, &p.mint);
        ctx.set_line_width(2.0);
        corners(ctx, f64::from(tw.cx) * c + 3.0, f64::from(tw.cy) * c + 3.0, c - 6.0, 9.0);
        ctx.restore();
    }
    let Some(cursor) = scene.cursor else { return };
    let (x, y) = (f64::from(cursor.cx) * c, f64::from(cursor.cy) * c);
    if let Some(build) = cursor.build {
        if cursor.valid {
            let at = Point { x: x + c / 2.0, y: y + c / 2.0 };
            range_ring(ctx, at, tower(build).tiers.0[0].range * c, &p.mint);
            let o = Instrument { ghost: true, safe: scene.effects.assist.safe, ..Instrument::default() };
            art::instrument(ctx, build, at.x, at.y, c * 0.78, &o);
        } else {
            ctx.save();
            stroke(ctx, &p.blood);
            ctx.set_line_width(2.0);
            ctx.stroke_rect(x + 4.0, y + 4.0, c - 8.0, c - 8.0);
            line(ctx, x + 12.0, y + 12.0, x + c - 12.0, y + c - 12.0);
            line(ctx, x + c - 12.0, y + 12.0, x + 12.0, y + c - 12.0);
            ctx.restore();
        }
    }
    if cursor.keyboard || cursor.build.is_none() {
        ctx.save();
        stroke(ctx, if cursor.keyboard { &p.white } else { &p.mint_dim });
        ctx.set_line_width(if cursor.keyboard { 2.0 } else { 1.0 });
        corners(ctx, x + 2.0, y + 2.0, c - 4.0, 10.0);
        ctx.restore();
    }
}

fn range_ring(ctx: &Ctx, at: Point, r: f64, colour: &str) {
    let Point { x, y } = at;
    ctx.save();
    ctx.set_global_alpha(0.08);
    fill(ctx, colour);
    circle(ctx, x, y, r);
    ctx.fill();
    ctx.set_global_alpha(0.7);
    stroke(ctx, colour);
    ctx.set_line_width(1.5);
    dash(ctx, &[6.0, 5.0]);
    ctx.stroke();
    // Ticks every 30 degrees, like a scope reticle.
    dash(ctx, &[]);
    for i in 0..12 {
        let a = (f64::from(i) * PI) / 6.0;
        line(ctx, x + a.cos() * (r - 5.0), y + a.sin() * (r - 5.0), x + a.cos() * (r + 2.0), y + a.sin() * (r + 2.0));
    }
    ctx.restore();
}

fn polyline(ctx: &Ctx, points: &[Point]) {
    ctx.begin_path();
    for (i, p) in points.iter().enumerate() {
        if i == 0 { ctx.move_to(p.x, p.y) } else { ctx.line_to(p.x, p.y) }
    }
    ctx.stroke();
}

/// Four corner brackets of a square, like a viewfinder.
fn corners(ctx: &Ctx, x: f64, y: f64, s: f64, len: f64) {
    ctx.begin_path();
    for [a, b, c] in [
        [(x, y + len), (x, y), (x + len, y)],
        [(x + s - len, y), (x + s, y), (x + s, y + len)],
        [(x + s, y + s - len), (x + s, y + s), (x + s - len, y + s)],
        [(x + len, y + s), (x, y + s), (x, y + s - len)],
    ] {
        ctx.move_to(a.0, a.1);
        ctx.line_to(b.0, b.1);
        ctx.line_to(c.0, c.1);
    }
    ctx.stroke();
}

fn paint_backdrop(ctx: &Ctx, grid: &Grid) {
    let p = art::palette(false);
    let c = CELL;
    let (w, h) = (WIDTH, HEIGHT);
    let cell = |x: i32, y: i32| (f64::from(x) * c, f64::from(y) * c);
    fill(ctx, &p.r#void);
    ctx.fill_rect(0.0, 0.0, w, h);

    // Benches: lab tile, a hairline grid and a small cross at each corner.
    for y in 0..ROWS {
        for x in 0..COLS {
            if grid.kind(x, y) == Some(CellKind::Corridor) {
                continue;
            }
            let (px, py) = cell(x, y);
            fill(ctx, &p.tile);
            ctx.fill_rect(px + 1.0, py + 1.0, c - 2.0, c - 2.0);
            stroke(ctx, &p.tile_line);
            ctx.set_line_width(1.0);
            ctx.stroke_rect(px + 4.5, py + 4.5, c - 9.0, c - 9.0);
        }
    }
    stroke(ctx, &p.tick);
    ctx.set_line_width(1.0);
    for y in 0..=ROWS {
        for x in 0..=COLS {
            let (px, py) = cell(x, y);
            line(ctx, px - 3.0, py, px + 3.0, py);
            line(ctx, px, py - 3.0, px, py + 3.0);
        }
    }

    // The corridor: a channel of tissue with darker walls.
    for lane in &grid.lanes {
        ctx.save();
        ctx.set_line_cap("square");
        ctx.set_line_join("miter");
        stroke(ctx, &p.tissue_edge);
        ctx.set_line_width(c * 0.86);
        polyline(ctx, &lane.points);
        stroke(ctx, &p.tissue);
        ctx.set_line_width(c * 0.74);
        polyline(ctx, &lane.points);
        ctx.restore();
    }
    // Fibres across the channel.
    ctx.save();
    stroke(ctx, "#24100F");
    ctx.set_line_width(1.0);
    for lane in &grid.lanes {
        let mut d = 0.0_f64;
        while d < lane.length {
            let (at, next) = (lane.position(d), lane.position(d + 2.0));
            let a = (next.y - at.y).atan2(next.x - at.x) + PI / 2.0;
            let len = c * 0.3 * (0.6 + 0.4 * (d * 0.37).sin());
            line(ctx, at.x - a.cos() * len, at.y - a.sin() * len, at.x + a.cos() * len, at.y + a.sin() * len);
            d += 9.0;
        }
    }
    ctx.restore();

    // The ECG trace down the middle: flat, with a heartbeat every few cells.
    ctx.save();
    stroke(ctx, &p.mint);
    ctx.set_global_alpha(0.42);
    ctx.set_line_width(1.5);
    ctx.set_line_join("round");
    for lane in &grid.lanes {
        ctx.begin_path();
        let mut d = 0.0_f64;
        while d <= lane.length {
            let (at, next) = (lane.position(d), lane.position(d + 3.0));
            let a = (next.y - at.y).atan2(next.x - at.x) + PI / 2.0;
            // A complex only where the corridor runs straight for its whole width.
            let (back, fwd) = (lane.position(d - 24.0), lane.position(d + 24.0));
            let straight = (back.x - fwd.x).abs() < 0.5 || (back.y - fwd.y).abs() < 0.5;
            let off = if straight { ecg((d % 240.0) / 240.0) * c * 0.3 } else { 0.0 };
            let (px, py) = (at.x + a.cos() * off, at.y + a.sin() * off);
            if d == 0.0 {
                ctx.move_to(px, py)
            } else {
                ctx.line_to(px, py)
            }
            d += 3.0;
        }
        ctx.stroke();
    }
    ctx.restore();

    // Fixtures: specimen jars, top down.
    for y in 0..ROWS {
        for x in 0..COLS {
            if grid.kind(x, y) != Some(CellKind::Fixture) {
                continue;
            }
            let (px, py) = cell(x, y);
            let (cx, cy) = (px + c / 2.0, py + c / 2.0);
            fill(ctx, &p.ink);
            ctx.fill_rect(px + 2.0, py + 2.0, c - 4.0, c - 4.0);
            stroke(ctx, &p.enamel_shade);
            ctx.set_line_width(2.0);
            circle(ctx, cx, cy, c * 0.36);
            ctx.stroke();
            fill(ctx, "#16302A");
            dot(ctx, cx, cy, c * 0.3);
            // The thing in the jar: a curled shape.
            stroke(ctx, "#B98A86");
            ctx.set_line_width(4.0);
            ctx.set_line_cap("round");
            ctx.begin_path();
            arc(ctx, cx + 2.0, cy, c * 0.13, 0.6, PI * 1.7);
            ctx.stroke();
            fill(ctx, "#B98A86");
            dot(ctx, cx - 4.0, cy - 7.0, 5.0);
            stroke(ctx, &p.white);
            ctx.set_global_alpha(0.35);
            ctx.set_line_width(2.0);
            ctx.begin_path();
            arc(ctx, cx, cy, c * 0.3, -2.4, -1.6);
            ctx.stroke();
            ctx.set_global_alpha(1.0);
        }
    }

    // Entry hatches and the containment door at the exit.
    ctx.set_font("500 11px 'IBM Plex Mono', ui-monospace, monospace");
    ctx.set_text_baseline("middle");
    for (i, &(ex, ey)) in grid.entries.iter().enumerate() {
        let (px, py) = cell(ex, ey);
        stroke(ctx, &p.mint);
        ctx.set_line_width(2.0);
        corners(ctx, px + 3.0, py + 3.0, c - 6.0, 10.0);
        fill(ctx, &p.mint);
        ctx.set_text_align("center");
        let label = if grid.entries.len() > 1 { ["IN-", &(i + 1).to_string()].concat() } else { "INTAKE".into() };
        let _ = ctx.fill_text(&label, px + c / 2.0, py + c / 2.0);
    }
    let (ex, ey) = cell(grid.exit.0, grid.exit.1);
    fill(ctx, "#1E0809");
    ctx.fill_rect(ex + 2.0, ey + 2.0, c - 4.0, c - 4.0);
    ctx.save();
    ctx.begin_path();
    ctx.rect(ex + 2.0, ey + 2.0, c - 4.0, c - 4.0);
    ctx.clip();
    stroke(ctx, "#4A1418");
    ctx.set_line_width(5.0);
    let mut i = -c;
    while i < c * 2.0 {
        line(ctx, ex + i, ey, ex + i + c, ey + c);
        i += 12.0;
    }
    ctx.restore();
    art::biohazard(ctx, ex + c / 2.0, ey + c / 2.0, c * 0.3, &p.blood);

    // Ruler ticks and coordinates on the edges.
    fill(ctx, &p.label);
    ctx.set_font("400 9px 'IBM Plex Mono', ui-monospace, monospace");
    ctx.set_text_align("center");
    ctx.set_text_baseline("top");
    for x in 0..COLS {
        if grid.kind(x, 0) != Some(CellKind::Corridor) {
            let letter = char::from(b'A' + x as u8).to_string();
            let _ = ctx.fill_text(&letter, f64::from(x) * c + c / 2.0, 3.0);
        }
    }
    ctx.set_text_align("left");
    ctx.set_text_baseline("middle");
    for y in 0..ROWS {
        if grid.kind(0, y) != Some(CellKind::Corridor) {
            let number = [if y < 9 { "0" } else { "" }, &(y + 1).to_string()].concat();
            let _ = ctx.fill_text(&number, 3.0, f64::from(y) * c + c / 2.0);
        }
    }

    // Registration marks and a scale bar.
    stroke(ctx, &p.label);
    ctx.set_line_width(1.0);
    for (mx, my) in [(18.0, 18.0), (w - 18.0, 18.0), (18.0, h - 18.0), (w - 18.0, h - 18.0)] {
        circle(ctx, mx, my, 7.0);
        ctx.stroke();
        line(ctx, mx - 11.0, my, mx + 11.0, my);
        line(ctx, mx, my - 11.0, mx, my + 11.0);
    }
    fill(ctx, &p.label);
    ctx.fill_rect(w - 150.0, h - 30.0, 100.0, 2.0);
    ctx.fill_rect(w - 150.0, h - 34.0, 1.0, 10.0);
    ctx.fill_rect(w - 51.0, h - 34.0, 1.0, 10.0);
    ctx.set_text_align("center");
    let _ = ctx.fill_text("100 µm", w - 100.0, h - 40.0);

    // Scanlines over everything, then the monitor's vignette.
    fill(ctx, "#000000");
    ctx.set_global_alpha(0.16);
    let mut y = 0.0;
    while y < h {
        ctx.fill_rect(0.0, y, w, 1.0);
        y += 3.0;
    }
    ctx.set_global_alpha(1.0);
    if let Ok(g) = ctx.create_radial_gradient(w / 2.0, h / 2.0, h * 0.35, w / 2.0, h / 2.0, w * 0.72) {
        let _ = g.add_color_stop(0.0, "rgba(0,0,0,0)");
        let _ = g.add_color_stop(1.0, "rgba(0,0,0,0.55)");
        ctx.set_fill_style_canvas_gradient(&g);
        ctx.fill_rect(0.0, 0.0, w, h);
    }
}

/// A heartbeat over one period: flat, P bump, QRS spike, T bump.
fn ecg(u: f64) -> f64 {
    match u {
        u if u < 0.55 => 0.0,
        u if u < 0.62 => -0.25 * (((u - 0.55) / 0.07) * PI).sin(),
        u if u < 0.65 => 0.0,
        u if u < 0.67 => 0.4,
        u if u < 0.7 => -1.0,
        u if u < 0.72 => 0.5,
        u if u < 0.8 => 0.0,
        u if u < 0.92 => -0.35 * (((u - 0.8) / 0.12) * PI).sin(),
        _ => 0.0,
    }
}
