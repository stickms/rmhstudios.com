//! The music in the margins of a 16:9 field (`SideWaves.tsx`): halftone, a record a side, the spectrum, a ruler, the
//! song's progress. Decoration alone: off without glow, under Reduced Flash and at no effect intensity, and drawn only
//! where a margin is 72px wide. The kit gives no waveform, so the trace down the margin is not here.

use std::f64::consts::TAU;

use js_sys::Math::random;
use kit::browser::wasm_bindgen::JsCast;
use kit::browser::web_sys::{CanvasPattern, CanvasRenderingContext2d as Ctx, Element, HtmlCanvasElement};
use kit::browser::{Canvas, document};
use kit::js::short;

use super::notes::{circle, context, line_tile};

const BANDS: usize = 48;
const BINS: usize = 1024;
/// What the device's output most often is; the kit does not say.
const SAMPLE_RATE: f64 = 48_000.0;
const MIN_GUTTER: f64 = 72.0;
const EDGE_GAP: f64 = 16.0;
const SLAM_MAX: f64 = 19.0;
const SLAM_GAP: f64 = 10.0;
const LIMIT_GAP: f64 = 8.0;
const MIN_RECORD_GUTTER: f64 = 150.0;
const USABLE: f64 = 0.88;
const MIN_FRAME_MS: f64 = 22.0;
const LOW_HZ: f64 = 40.0;
const HIGH_HZ: f64 = 16_000.0;
const ATTACK_TAU: f64 = 0.035;
const RELEASE_TAU: f64 = 0.16;
const PEAK_FALL_PER_SECOND: f64 = 0.55;
const BASS_BANDS: usize = 8;
const KICK_RISE: f64 = 0.07;
const KICK_REFRACTORY_MS: f64 = 140.0;
const THUMP_TAU: f64 = 0.2;
const CELL: f64 = 14.0;
const MAX_SPARKS: usize = 72;

pub struct Inks {
    pub cyan: String,
    pub pink: String,
    pub paper: String,
    pub label: String,
}

#[derive(Clone, Copy, Default)]
struct Spark {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    life: f64,
    size: f64,
    side: f64,
    paper: bool,
}

#[derive(Default)]
pub struct Waves {
    levels: Vec<f64>,
    peaks: Vec<f64>,
    sparks: Vec<Spark>,
    cursor: usize,
    /// The canvas and its two line screens.
    screens: Option<(HtmlCanvasElement, Option<CanvasPattern>, Option<CanvasPattern>)>,
    fast_bass: f64,
    slow_bass: f64,
    last_kick: f64,
    thump: f64,
    angle: f64,
    ruler: f64,
    clock: f64,
    readout: String,
    readout_at: f64,
    last: f64,
}

pub struct Song {
    pub at: f64,
    pub duration: f64,
}

struct Paint<'a> {
    ctx: &'a Ctx,
    inks: &'a Inks,
    h: f64,
    stage_left: f64,
    stage_right: f64,
    right_edge: f64,
}

/// Draws a frame, or clears where the margins are to be empty.
pub fn draw(
    waves: &mut Waves,
    on: &Canvas,
    stage: &Element,
    inks: &Inks,
    song: &Song,
    off: bool,
    intensity: f64,
    now: f64,
) {
    let Some(canvas) = document()
        .query_selector("canvas[data-waves]")
        .ok()
        .flatten()
        .and_then(|el| el.dyn_into::<HtmlCanvasElement>().ok())
    else {
        return;
    };
    if now - waves.last < MIN_FRAME_MS {
        return;
    }
    let dt = if waves.last == 0.0 { 1.0 / 60.0 } else { ((now - waves.last) / 1000.0).min(0.1) };
    waves.last = now;
    let bounds = canvas.get_bounding_client_rect();
    let field = stage.get_bounding_client_rect();
    let (w, h) = (bounds.width().round().max(0.0), bounds.height().round().max(0.0));
    if canvas.width() != w as u32 {
        canvas.set_width(w as u32);
    }
    if canvas.height() != h as u32 {
        canvas.set_height(h as u32);
    }
    let Some(ctx) = context(&canvas) else { return };
    ctx.clear_rect(0.0, 0.0, w, h);
    let stage_left = field.left() - bounds.left();
    let stage_right = field.right() - bounds.left();
    // A column beside the field (a match's board) ends the right margin.
    let limit = canvas
        .parent_element()
        .and_then(|root| root.query_selector("aside").ok().flatten())
        .map(|aside| aside.get_bounding_client_rect())
        .filter(|limit| limit.width() > 0.0);
    let right_edge = limit.map_or(w, |limit| w.min((limit.left() - bounds.left() - LIMIT_GAP).max(stage_right)));
    let show_left = stage_left >= MIN_GUTTER;
    let show_right = right_edge - stage_right >= MIN_GUTTER;
    if off || !(show_left || show_right) {
        return;
    }
    if waves.screens.as_ref().is_none_or(|(had, _, _)| had != &canvas) {
        let pattern = |color: &str| {
            let tile = line_tile(color, 1.0, 2.0, 1.0)?;
            ctx.create_pattern_with_html_canvas_element(&tile, "repeat").ok()?
        };
        waves.screens = Some((canvas.clone(), pattern(&inks.cyan), pattern(&inks.pink)));
    }
    waves.levels.resize(BANDS, 0.0);
    waves.peaks.resize(BANDS, 0.0);
    waves.sparks.resize(MAX_SPARKS, Spark::default());

    let attack = 1.0 - (-dt / ATTACK_TAU).exp();
    let release = 1.0 - (-dt / RELEASE_TAU).exp();
    let mut raw_bass = 0.0;
    let mut raw_all = 0.0;
    let mut freq = [0u8; BINS];
    if on.spectrum(&mut freq) {
        let nyquist = SAMPLE_RATE / 2.0;
        let top = HIGH_HZ.min(nyquist);
        let mut edges = [0usize; BANDS + 1];
        for (i, edge) in edges.iter_mut().enumerate() {
            let hz = LOW_HZ * (top / LOW_HZ).powf(i as f64 / BANDS as f64);
            *edge = ((hz / nyquist * BINS as f64).round().max(0.0) as usize).min(BINS - 1);
        }
        for i in 1..=BANDS {
            if edges[i] <= edges[i - 1] {
                edges[i] = (BINS - 1).min(edges[i - 1] + 1);
            }
        }
        for b in 0..BANDS {
            let max = freq[edges[b]..edges[b + 1].max(edges[b])].iter().copied().max().unwrap_or(0);
            // A gentle tilt keeps the treble from being stubs beside the bass.
            let tilt = 0.72 + 0.55 * (b as f64 / (BANDS - 1) as f64);
            let target = ((f64::from(max) / 255.0).powf(1.5) * tilt).min(1.0) * intensity;
            if b < BASS_BANDS {
                raw_bass += target;
            }
            raw_all += target;
            let level = &mut waves.levels[b];
            *level += (target - *level) * if target > *level { attack } else { release };
            if *level < 0.002 {
                *level = 0.0;
            }
        }
        raw_bass /= BASS_BANDS as f64;
        raw_all /= BANDS as f64;
    } else {
        for level in &mut waves.levels {
            *level -= *level * release;
            if *level < 0.002 {
                *level = 0.0;
            }
        }
    }

    // The kick: fast bass over slow bass, with a refractory period.
    waves.fast_bass += (raw_bass - waves.fast_bass) * (1.0 - (-dt / 0.03).exp());
    waves.slow_bass += (raw_bass - waves.slow_bass) * (1.0 - (-dt / 0.4).exp());
    let kicked = waves.fast_bass - waves.slow_bass * 1.08 > KICK_RISE && now - waves.last_kick > KICK_REFRACTORY_MS;
    if kicked {
        waves.last_kick = now;
        waves.thump = 1.0;
    }
    waves.thump *= (-dt / THUMP_TAU).exp();
    if waves.thump < 0.002 {
        waves.thump = 0.0;
    }
    let energy = (raw_all * 2.2).min(1.0);
    // Motion needs sound.
    if raw_all > 0.004 || waves.thump > 0.02 {
        waves.clock += dt;
        waves.angle += dt * TAU * 0.11 * (1.0 + energy * 2.2);
        waves.ruler = (waves.ruler + dt * (36.0 + energy * 120.0)) % 60.0;
    }

    let paint = Paint { ctx: &ctx, inks, h, stage_left, stage_right, right_edge };
    if show_left {
        side(waves, &paint, -1.0, stage_left, song, energy, kicked, dt, now);
    }
    if show_right {
        side(waves, &paint, 1.0, right_edge - stage_right, song, energy, kicked, dt, now);
    }

    // Pixels thrown by the kick, over everything.
    for spark in &mut waves.sparks {
        if spark.life <= 0.0 {
            continue;
        }
        spark.life -= dt;
        spark.x += spark.vx * dt;
        spark.y += spark.vy * dt;
        spark.vx *= (-dt * 2.2).exp();
        spark.vy *= (-dt * 2.2).exp();
        if spark.life <= 0.0 || (spark.side < 0.0 && !show_left) || (spark.side > 0.0 && !show_right) {
            continue;
        }
        let ink = if spark.paper {
            &inks.paper
        } else if spark.side < 0.0 {
            &inks.cyan
        } else {
            &inks.pink
        };
        ctx.set_fill_style_str(ink);
        ctx.set_global_alpha((spark.life * 2.4).min(1.0));
        ctx.fill_rect(spark.x.round(), spark.y.round(), spark.size, spark.size);
    }
    ctx.set_global_alpha(1.0);
}

#[allow(clippy::too_many_arguments)]
fn side(waves: &mut Waves, p: &Paint, dir: f64, room: f64, song: &Song, energy: f64, kicked: bool, dt: f64, now: f64) {
    let (ctx, inks, h) = (p.ctx, p.inks, p.h);
    let left = dir < 0.0;
    let ink = if left { &inks.cyan } else { &inks.pink };
    let screen = waves.screens.as_ref().and_then(|(_, cyan, pink)| if left { cyan.clone() } else { pink.clone() });
    let edge = if left { p.stage_left } else { p.stage_right };
    let outer = if left { 0.0 } else { p.right_edge };
    let gap = EDGE_GAP.min((room * 0.16).max(10.0));
    let slam_max = SLAM_MAX.min((room * 0.12).max(8.0));
    let bar_start = gap + slam_max + SLAM_GAP.min((room * 0.08).max(5.0));
    let x0 = edge + dir * bar_start;
    let reach = (room - bar_start - 14.0).max(8.0);
    let px = |d: f64| edge + dir * d;
    let usable = h * USABLE;
    let top = (h - usable) / 2.0;
    let row_h = usable / BANDS as f64;
    let bar_h = (row_h.floor() - 2.0).max(2.0);
    let thump = waves.thump;

    ctx.save();
    ctx.begin_path();
    ctx.rect(if left { 0.0 } else { p.stage_right }, 0.0, room, h);
    ctx.clip();

    // The halftone field.
    ctx.set_fill_style_str(ink);
    ctx.set_global_alpha(0.34);
    let cols = ((room - gap) / CELL).floor() as u32;
    let rows = (h / CELL).floor() as u32;
    let speed = 2.4 + energy * 4.5;
    for gy in 0..rows {
        let cy = f64::from(gy) * CELL + CELL / 2.0;
        let y = cy.min(top + usable - 1.0).max(top);
        let row = (((y - top) / usable * BANDS as f64).floor().max(0.0) as usize).min(BANDS - 1);
        let level = waves.levels[BANDS - 1 - row];
        for gx in 0..cols {
            let d = f64::from(gx) * CELL + CELL / 2.0;
            let fade = 1.0 - d / (room - gap);
            let ripple = 0.5 + 0.5 * (d * 0.05 - waves.clock * speed).sin();
            let s = (1.0 + (level * 0.75 + thump * 0.55 + ripple * 0.3 * (0.3 + energy)) * CELL * 0.7 * fade)
                .min(CELL - 1.0);
            if s < 1.5 {
                continue;
            }
            let x = px(gap + d);
            ctx.fill_rect((x - s / 2.0).round(), (cy - s / 2.0).round(), s.round(), s.round());
        }
    }
    ctx.set_global_alpha(1.0);

    // The record.
    let radius = (room * 0.36).min(h * 0.2) * (1.0 + 0.05 * thump);
    if radius > 24.0 && room >= MIN_RECORD_GUTTER {
        ctx.save();
        let _ = ctx.translate(edge + dir * room * 0.52, h * 0.5);
        let _ = ctx.rotate(if left { waves.angle } else { -waves.angle });
        ctx.set_fill_style_str(&inks.label);
        ctx.set_global_alpha(0.85);
        circle(ctx, 0.0, 0.0, radius);
        ctx.fill();
        ctx.set_global_alpha(0.55);
        ctx.set_stroke_style_str(ink);
        ctx.set_line_width(1.0);
        let mut r = radius * 0.42;
        while r < radius - 2.0 {
            circle(ctx, 0.0, 0.0, r);
            ctx.stroke();
            r += 5.0;
        }
        ctx.set_global_alpha(0.1);
        ctx.set_fill_style_str(&inks.paper);
        ctx.begin_path();
        ctx.move_to(0.0, 0.0);
        let _ = ctx.arc(0.0, 0.0, radius, -0.35, 0.35);
        ctx.close_path();
        ctx.fill();
        ctx.set_global_alpha(1.0);
        ctx.set_fill_style_str(ink);
        circle(ctx, 0.0, 0.0, radius * 0.4);
        ctx.fill();
        ctx.set_fill_style_str(&inks.label);
        ctx.set_font(&["900 ", &short((radius * 0.36).round()), "px \"Archivo\", system-ui, sans-serif"].concat());
        ctx.set_text_align("center");
        ctx.set_text_baseline("middle");
        let _ = ctx.fill_text(if left { "A" } else { "B" }, 0.0, radius * 0.02);
        ctx.set_fill_style_str(&inks.paper);
        circle(ctx, 0.0, 0.0, (radius * 0.045).max(2.0));
        ctx.fill();
        ctx.set_stroke_style_str(&inks.paper);
        ctx.set_line_width(2.0);
        ctx.begin_path();
        ctx.move_to(radius * 0.46, 0.0);
        ctx.line_to(radius - 3.0, 0.0);
        ctx.stroke();
        ctx.restore();
    }

    // The slam.
    let slam = slam_max.min(3.0 + thump * 16.0);
    ctx.set_fill_style_str(ink);
    ctx.set_global_alpha(0.9);
    ctx.fill_rect(if left { edge - gap - slam } else { edge + gap }, top, slam, usable);

    // The spectrum, bass at the bottom.
    ctx.set_fill_style_str(&inks.paper);
    ctx.set_global_alpha(0.18);
    ctx.fill_rect(if left { x0 } else { x0 - 1.0 }, top, 1.0, usable);
    ctx.set_global_alpha(1.0);
    for b in 0..BANDS {
        let y = (top + (BANDS - 1 - b) as f64 * row_h).round();
        let level = waves.levels[b];
        let len = (level * reach).max(3.0);
        waves.peaks[b] = len.max(waves.peaks[b] - PEAK_FALL_PER_SECOND * reach * dt);
        let peak = waves.peaks[b];
        let x = if left { x0 - len } else { x0 };
        if let Some(screen) = &screen {
            ctx.set_fill_style_canvas_pattern(screen);
            ctx.fill_rect(x, y, len, bar_h);
        }
        ctx.set_fill_style_str(ink);
        ctx.fill_rect(if left { x } else { x + len - 3.0 }, y, 3.0, bar_h);
        if peak > len + 4.0 {
            ctx.set_fill_style_str(&inks.paper);
            ctx.fill_rect(if left { x0 - peak } else { x0 + peak - 2.0 }, y, 2.0, bar_h);
        }
        if kicked && b < BASS_BANDS + 4 && level > 0.35 && random() < 0.7 {
            let speed = 220.0 + level * 260.0;
            waves.sparks[waves.cursor % MAX_SPARKS] = Spark {
                x: if left { x } else { x + len },
                y: y + bar_h / 2.0,
                vx: dir * (speed * (0.55 + random() * 0.6)),
                vy: (random() - 0.5) * speed * 0.5,
                life: 0.5 + random() * 0.45,
                size: 3.0 + (random() * 3.0).floor(),
                side: dir,
                paper: random() < 0.3,
            };
            waves.cursor += 1;
        }
    }

    // The ruler along the outer edge.
    ctx.set_fill_style_str(&inks.paper);
    ctx.set_global_alpha(0.38);
    let shift = if left { -waves.ruler } else { waves.ruler };
    let mut y = -60i32;
    while f64::from(y) < h + 60.0 {
        let major = (y / 12).rem_euclid(5) == 0;
        let len = if major { 18.0 } else { 8.0 };
        ctx.fill_rect(if left { outer + 6.0 } else { outer - 6.0 - len }, (f64::from(y) + shift).round(), len, 1.0);
        y += 12;
    }
    ctx.set_global_alpha(1.0);

    // The song's progress down the outer edge.
    if song.duration > 0.0 {
        let progress = (song.at / song.duration).clamp(0.0, 1.0);
        let x = if left { outer } else { outer - 3.0 };
        ctx.set_fill_style_str(&inks.paper);
        ctx.set_global_alpha(0.16);
        ctx.fill_rect(x, top, 3.0, usable);
        ctx.set_global_alpha(1.0);
        ctx.set_fill_style_str(ink);
        ctx.fill_rect(x, top, 3.0, usable * progress);
    }

    // The level, in figures.
    ctx.set_font("500 11px \"IBM Plex Mono\", ui-monospace, monospace");
    ctx.set_text_baseline("alphabetic");
    ctx.set_text_align(if left { "left" } else { "right" });
    ctx.set_fill_style_str(&inks.paper);
    ctx.set_global_alpha(0.6);
    if now - waves.readout_at > 160.0 {
        waves.readout_at = now;
        let db = if energy > 0.002 { 20.0 * energy.min(1.0).log10() } else { -60.0 };
        waves.readout = ["LVL ", &super::super::view::fixed(db, 1), " dB"].concat();
    }
    let _ = ctx.fill_text(&waves.readout, if left { outer + 14.0 } else { outer - 14.0 }, top + usable + 20.0);
    ctx.set_global_alpha(1.0);
    ctx.restore();
}
