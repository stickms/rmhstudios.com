//! The canvas (`GameCanvas.tsx`'s `render`): the field, its notes, what a hit throws, the judgement and the error bar.
//! It draws what the engine judges, and nothing here changes a judgement.

mod backdrop;
mod fx;
mod notes;
mod waves;

use std::collections::HashMap;
use std::f64::consts::PI;

use js_sys::Math::random;
use kit::browser::web_sys::{CanvasGradient, CanvasRenderingContext2d as Ctx, HtmlCanvasElement};
use kit::browser::{Canvas, document, now, window};
use kit::js::short;
use kit::use_t;

use self::notes::{circle, round_rect, surface};
use super::{State, flow, web};
use crate::engine::constants::{
    COMBO_BREAK_FEEDBACK_MS, HEALTH_MAX, HitResult, LEAD_IN_SECONDS, SliceType, clamp_line_position, hit_window,
    judgement_color, quant_color,
};
use crate::engine::game::{COMBO_MILESTONES, Feedback};
use crate::engine::modifiers::visibility_alpha;
use crate::engine::notation::{beam_neighbour, flags_for_quant};
use crate::engine::palettes::{lane_color, relative_luminance, resolve_palette};
use crate::engine::presentation::{
    BackdropId, approach_energy, approach_level, backdrop_level, backdrop_state, backdrop_visible, combo_energy,
    resolve_backdrop,
};
use crate::engine::scoring::judge;
use crate::engine::settings::{GameStatus, approach_seconds};
use crate::engine::skins::{HitBurst, JudgementLine, NoteShape, resolve_skin};
use crate::engine::types::Modifiers;
use crate::engine::visible_window::{ViewGeometry, longest_hold_seconds, visible_slice_range};
use crate::ui::Shared;

const ERROR_BAR_FADE_MS: f64 = 2000.0;
const COMBO_MILESTONE_FEEDBACK_MS: f64 = 1100.0;
const MILESTONE_COLORS: [&str; 5] = ["#38bdf8", "#a78bfa", "#f472b6", "#facc15", "#fb7185"];
const HIT_PULSE_MS: f64 = 260.0;
/// How long a struck disc takes to fall apart.
const CUT_MS: f64 = 280.0;
const BACKDROP_DANGER_STEPS: f64 = 8.0;
/// The receptors of the older skins, by lane.
const LANE_COLORS: [&str; 2] = ["#2db3f0", "#f4509f"];

pub fn interpolate_hex(from: &str, to: &str, ratio: f64) -> String {
    let channel = |hex: &str, at: usize| {
        f64::from(hex.get(at..at + 2).and_then(|pair| u8::from_str_radix(pair, 16).ok()).unwrap_or(0))
    };
    let mut out = String::from("#");
    for at in [1, 3, 5] {
        let (a, b) = (channel(from, at), channel(to, at));
        let value = (a + (b - a) * ratio).round().clamp(0.0, 255.0) as u8;
        for nibble in [value >> 4, value & 15] {
            out.push(char::from_digit(u32::from(nibble), 16).unwrap_or('0'));
        }
    }
    out
}

/// `#rgb` or `#rrggbb` as `r, g, b`.
pub fn rgb_triplet(color: &str, fallback: &str) -> String {
    let hex = color.trim().strip_prefix('#').unwrap_or("");
    let each = match hex.len() {
        6 => 2,
        3 => 1,
        _ => return fallback.to_owned(),
    };
    let parts: Option<Vec<String>> = (0..3)
        .map(|i| {
            let part = hex.get(i * each..(i + 1) * each)?;
            u8::from_str_radix(&part.repeat(3 - each), 16).ok().map(|v| v.to_string())
        })
        .collect();
    parts.map_or_else(|| fallback.to_owned(), |parts| parts.join(", "))
}

/// The sheet's colours, read once for each theme: `getComputedStyle` recalculates the page's style.
struct Theme {
    light: bool,
    bg: String,
    bg_alt: String,
    border: String,
    shadow_dark: String,
    shadow_light: String,
    text: String,
    cyan: String,
    pink: String,
    paper: String,
    ink: String,
    text_shadow: String,
    rail: String,
    note_shadow: String,
    vignette_rgb: String,
    hold_trail: String,
    hold_trail_held: String,
}

impl Theme {
    fn read(canvas: &HtmlCanvasElement) -> Self {
        let style = window().get_computed_style(canvas).ok().flatten();
        let v = |name: &str, fallback: &str| {
            let found = style.as_ref().and_then(|style| style.get_property_value(name).ok()).unwrap_or_default();
            let found = found.trim();
            if found.is_empty() { fallback.to_owned() } else { found.to_owned() }
        };
        let bg = v("--slice-bg", "#0b1241");
        let hold_trail = v("--slice-hold-trail", "rgba(234, 246, 255, 0.5)");
        // The held one is the same colour at 0.9.
        let hold_trail_held = match hold_trail.rfind(',') {
            Some(at) if hold_trail.ends_with(')') => [&hold_trail[..at], ", 0.9)"].concat(),
            _ => hold_trail.clone(),
        };
        Self {
            light: relative_luminance(&bg) > 0.4,
            bg,
            bg_alt: v("--slice-bg-alt", "#101a55"),
            border: v("--slice-border", "rgba(240, 241, 246, 0.28)"),
            shadow_dark: v("--slice-shadow-dark", "rgba(2, 4, 15, 0.78)"),
            shadow_light: v("--slice-shadow-light", "rgba(45, 179, 240, 0.07)"),
            text: v("--slice-text-muted", "#8f9ac9"),
            cyan: v("--slice-primary", "#2db3f0"),
            pink: v("--slice-accent", "#f4509f"),
            paper: v("--slice-paper", "#f0f1f6"),
            ink: v("--slice-label", "#050921"),
            text_shadow: v("--slice-text-shadow", "rgba(24,182,255,0.35)"),
            rail: v("--slice-rail", "rgba(240, 241, 246, 0.3)"),
            note_shadow: v("--slice-note-shadow", "rgba(2, 4, 15, 0.7)"),
            vignette_rgb: rgb_triplet(&v("--slice-vignette", "#000000"), "0, 0, 0"),
            hold_trail,
            hold_trail_held,
        }
    }
}

struct Particle {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    life: f64,
    color: &'static str,
    size: f64,
}

#[derive(Default)]
pub struct Render {
    theme: Option<Theme>,
    /// The page's classes and style when the theme was read, and whether glows were wanted then.
    looks: String,
    glow: bool,
    sprites: notes::Sprites,
    particles: Vec<Particle>,
    cuts: HashMap<usize, fx::Cut>,
    fx: Vec<fx::Fx>,
    /// By lane: the last judgement and when.
    judged: [(&'static str, f64); 2],
    last_hit: f64,
    last_frame: f64,
    energy: f64,
    vignette: Option<((f64, f64), CanvasGradient)>,
    level: f64,
    backdrop: backdrop::Cache,
    troughs: Option<(String, HtmlCanvasElement)>,
    waves: waves::Waves,
}

pub fn draw(state: &mut State, shared: &Shared, on: &Canvas) {
    let run = state.run.status == GameStatus::Playing;
    state.web.run.set(run);
    state.web.guard.set(run && state.run.countdown == 0);
    if state.run.status == GameStatus::Menu {
        return;
    }
    let looks = document().document_element().map_or_else(String::new, |html| {
        ["class", "style", "data-jelly-motion"].map(|name| html.get_attribute(name).unwrap_or_default()).join("|")
    });
    if on.fresh || state.render.theme.is_none() || state.render.looks != looks {
        state.render.theme = Some(Theme::read(&on.element));
        state.render.looks = looks;
        state.render.glow = web::glow();
        state.render.sprites.forget_patterns();
        state.render.troughs = None;
        state.render.vignette = None;
    }
    let mods = flow::modifiers(state, shared.settings.modifiers);
    let Some(ctx) = on.flat() else { return };
    let Some(theme) = state.render.theme.take() else { return };
    frame(state, shared, &mods, &theme, &ctx, on);
    layout(state, shared, &theme, on);
    state.render.theme = Some(theme);
}

/// Where the field stands in the window, for the view, and what fills the margins.
fn layout(state: &mut State, shared: &Shared, theme: &Theme, on: &Canvas) {
    let number =
        |value: Result<kit::browser::wasm_bindgen::JsValue, _>| value.ok().and_then(|v| v.as_f64()).unwrap_or(0.0);
    let (width, height) = (number(window().inner_width()), number(window().inner_height()));
    state.place.portrait = height > width * 1.1;
    let Some(wrapper) = on.element.parent_element() else { return };
    let Some(root) = wrapper.closest(".slice-canvas-root").ok().flatten() else { return };
    let bounds = root.get_bounding_client_rect();
    let field = wrapper.get_bounding_client_rect();
    state.place.room = (!state.place.portrait).then(|| {
        (
            (field.top() - bounds.top()).round().max(0.0),
            (bounds.bottom() - field.bottom()).round().max(0.0),
            (field.left() - bounds.left()).round(),
            field.width().round(),
        )
    });
    let inks = waves::Inks {
        cyan: theme.cyan.clone(),
        pink: theme.pink.clone(),
        paper: theme.paper.clone(),
        label: theme.ink.clone(),
    };
    let song = waves::Song { at: state.music.at, duration: state.music.duration };
    let off = state.place.portrait
        || !state.render.glow
        || shared.settings.reduced_flash
        || shared.settings.effect_intensity <= 0.01;
    waves::draw(&mut state.render.waves, on, &wrapper, &inks, &song, off, shared.settings.effect_intensity, now());
}

/// The lane troughs: flat bands with a hairline at each edge, drawn once.
fn troughs(
    render: &mut Render,
    on: &Canvas,
    vertical: bool,
    lanes: &[f64],
    thickness: f64,
    fill: &str,
    edge: &str,
    screens: &[&str],
) -> Option<HtmlCanvasElement> {
    let (width, height) = (on.element.width(), on.element.height());
    let mut key =
        [width.to_string().as_str(), "x", &height.to_string(), if vertical { "v" } else { "h" }, fill, edge].concat();
    for lane in lanes {
        key.push_str(&short(*lane));
        key.push(',');
    }
    key.push_str(&short(thickness));
    for screen in screens {
        key.push_str(screen);
    }
    if let Some((had, canvas)) = &render.troughs
        && *had == key
    {
        return Some(canvas.clone());
    }
    let (canvas, c) = surface(width, height)?;
    let dpr = on.scale;
    let _ = c.scale(dpr, dpr);
    let (w, h) = (f64::from(width) / dpr, f64::from(height) / dpr);
    let hair = 1.0 / dpr;
    for (i, lane) in lanes.iter().enumerate() {
        let x = if vertical { lane - thickness / 2.0 } else { 0.0 };
        let y = if vertical { 0.0 } else { lane - thickness / 2.0 };
        let rw = if vertical { thickness } else { w };
        let rh = if vertical { h } else { thickness };
        c.set_global_alpha(0.7);
        c.set_fill_style_str(fill);
        c.fill_rect(x, y, rw, rh);
        c.set_global_alpha(1.0);
        // A quiet screen of the lane's ink, which must not eat a disc's edge.
        if let Some(pattern) = screens.get(i).and_then(|ink| notes::line_pattern(&c, ink, 0.3, 1.0, dpr)) {
            c.set_fill_style_canvas_pattern(&pattern);
            c.fill_rect(x, y, rw, rh);
        }
        c.set_fill_style_str(edge);
        if vertical {
            c.fill_rect(x, y, hair, rh);
            c.fill_rect(x + rw - hair, y, hair, rh);
        } else {
            c.fill_rect(x, y, rw, hair);
            c.fill_rect(x, y + rh - hair, rw, hair);
        }
    }
    render.troughs = Some((key, canvas.clone()));
    Some(canvas)
}

fn spawn_particles(particles: &mut Vec<Particle>, x: f64, y: f64, color: &'static str, result: &str) {
    // (count, speeds, sizes)
    let (count, slow, fast, small, large) = match result {
        "MARVELOUS" => (18, 4.0, 11.0, 4.0, 9.0),
        "PERFECT" => (13, 3.0, 8.0, 3.0, 7.0),
        "GREAT" => (9, 2.0, 6.0, 2.0, 5.0),
        "HOLD OK" => (10, 2.0, 6.0, 2.0, 5.0),
        _ => (5, 1.5, 4.0, 1.0, 4.0),
    };
    for _ in 0..count {
        let angle = random() * PI * 2.0;
        let speed = random() * (fast - slow) + slow;
        particles.push(Particle {
            x,
            y,
            vx: angle.cos() * speed,
            vy: angle.sin() * speed,
            life: 1.0,
            color,
            size: random() * (large - small) + small,
        });
    }
}

/// The early and late bar: a tick a recent hit at its offset, and the run's mean.
fn error_bar(ctx: &Ctx, state: &State, mods: &Modifiers, w: f64, y: f64, glow: f64, marker: &str) {
    let timing = state.engine.timing_stats();
    if timing.samples == 0 {
        return;
    }
    let (offsets, times) = state.engine.recent_offsets();
    let mut settings_scale = crate::engine::scoring::timing_scale(mods);
    if settings_scale.is_nan() || settings_scale <= 0.0 {
        settings_scale = 1.0;
    }
    let half = (w * 0.18).min(180.0);
    let per_second = half / (hit_window(HitResult::Bad) * settings_scale);
    let at_now = now();
    let place = |seconds: f64| w / 2.0 + (seconds * per_second).clamp(-half, half);

    ctx.save();
    ctx.set_shadow_color("transparent");
    ctx.set_shadow_blur(0.0);
    ctx.set_shadow_offset_x(0.0);
    ctx.set_shadow_offset_y(0.0);
    ctx.set_global_alpha(0.35);
    ctx.set_fill_style_str(marker);
    ctx.fill_rect(w / 2.0 - half, y - 1.0, half * 2.0, 2.0);
    ctx.set_global_alpha(0.6);
    ctx.fill_rect(w / 2.0 - 1.0, y - 7.0, 2.0, 14.0);
    for (offset, at) in offsets.iter().zip(times) {
        if *at == 0.0 {
            continue;
        }
        let age = (at_now - f64::from(*at)) / ERROR_BAR_FADE_MS;
        if !(0.0..1.0).contains(&age) {
            continue;
        }
        let offset = f64::from(*offset);
        ctx.set_global_alpha(0.15 + 0.75 * (1.0 - age));
        ctx.set_fill_style_str(judgement_color(judge(offset, settings_scale)));
        ctx.fill_rect(place(offset) - 1.0, y - 6.0, 2.0, 12.0);
    }
    ctx.set_global_alpha(1.0);
    ctx.set_fill_style_str(marker);
    if glow > 0.0 {
        ctx.set_shadow_color(marker);
        ctx.set_shadow_blur(glow * 4.0);
    }
    ctx.fill_rect(place(timing.mean_ms / 1000.0) - 1.0, y - 10.0, 2.0, 20.0);
    ctx.restore();
    ctx.set_global_alpha(1.0);
}

fn shadow(ctx: &Ctx, color: &str, blur: f64, x: f64, y: f64) {
    ctx.set_shadow_color(color);
    ctx.set_shadow_blur(blur);
    ctx.set_shadow_offset_x(x);
    ctx.set_shadow_offset_y(y);
}

fn frame(state: &mut State, shared: &Shared, mods: &Modifiers, theme: &Theme, ctx: &Ctx, on: &Canvas) {
    let at_now = now();
    // Clamped, so that a tab left for a minute throws nothing off the screen.
    let delta =
        if state.render.last_frame > 0.0 { ((at_now - state.render.last_frame) / 1000.0).min(0.1) } else { 1.0 / 60.0 };
    state.render.last_frame = at_now;

    let settings = &shared.settings;
    let (w, h, dpr) = (on.width, on.height, on.scale);
    let glow = if state.render.glow { 1.0 } else { 0.0 };
    ctx.set_global_alpha(1.0);
    ctx.set_fill_style_str(&theme.bg);
    ctx.fill_rect(0.0, 0.0, w, h);
    ctx.save();

    let speed = if mods.speed > 0.0 { mods.speed } else { 1.0 };
    let one_track = mods.one_track;
    let music = state.music.clone();
    // Spin: a slow turn about the centre, shrunk to stay in view.
    if mods.spin {
        let rotation = -music.at * 0.25;
        let (cos, sin) = (rotation.cos().abs(), rotation.sin().abs());
        let scale = (w / (w * cos + h * sin)).min(h / (w * sin + h * cos));
        let _ = ctx.translate(w / 2.0, h / 2.0);
        let _ = ctx.scale(scale, scale);
        let _ = ctx.rotate(rotation);
        let _ = ctx.translate(-w / 2.0, -h / 2.0);
    }

    let palette = resolve_palette(&settings.lane_palette);
    // The skin's own palette is not applied: the player's is a colour-vision setting.
    let skin = resolve_skin(&settings.note_skin);
    let lane_a = lane_color(palette, 0);
    let lane_b = lane_color(palette, 1);
    let flash_off = settings.reduced_flash;
    let intensity = settings.effect_intensity;
    let groove = skin.groove;
    let calm = glow == 0.0 || flash_off;

    // The energy of the combo, which every "going well" treatment rides.
    let target = if calm { 0.0 } else { combo_energy(f64::from(state.engine.combo())) };
    state.render.energy = approach_energy(state.render.energy, target, delta);
    let energy = if groove { 0.0 } else { state.render.energy * intensity };

    let vertical = h > w;
    // Before the first play the notes stand where they will travel from.
    let time = if music.begun { music.at } else { -LEAD_IN_SECONDS };
    let bpm = state.engine.active_map().map(|map| map.bpm).filter(|bpm| *bpm > 0.0).unwrap_or(120.0);
    let approach = approach_seconds(bpm, settings.scroll_speed, settings.scroll_mode);
    let pps = if vertical { h / approach } else { w / approach } * speed;
    let line = clamp_line_position(settings.line_position);
    let cursor = if vertical { h * (1.0 - line) } else { w * line };
    let lanes: Vec<f64> = match (vertical, one_track, groove) {
        (true, true, _) => vec![w * 0.5],
        (true, false, true) => vec![w * 0.255, w * 0.745],
        (true, false, false) => vec![w * 0.3, w * 0.7],
        (false, true, _) => vec![h * 0.5],
        (false, false, true) => vec![h * 0.4, h * 0.62],
        (false, false, false) => vec![h * 0.3, h * 0.7],
    };
    let lane_at = |lane: i32| lanes[usize::try_from(lane).unwrap_or(0).min(lanes.len() - 1)];
    let bar = match (groove, vertical) {
        (true, true) => (w * 0.13).max(20.0),
        (true, false) => (h * 0.062).max(24.0),
        (false, true) => (w * 0.06).max(15.0),
        (false, false) => (h * 0.04).max(15.0),
    };
    let cursor_r = if groove {
        bar * 0.45
    } else if vertical {
        (h * 0.008).max(10.0)
    } else {
        (w * 0.008).max(10.0)
    };
    let trough = match (groove, vertical) {
        (true, true) => w * 0.385,
        (true, false) => bar * 2.2,
        (false, _) => bar * 1.5,
    };
    let ring = cursor_r * 1.5;
    let point = |scroll: f64, lane: f64| if vertical { (lane, scroll) } else { (scroll, lane) };
    let scroll_of = |ahead: f64| if vertical { cursor - ahead * pps } else { cursor + ahead * pps };

    // The backdrop, under everything.
    let backdrop = resolve_backdrop(&settings.backdrop);
    if backdrop_visible(backdrop, state.render.glow, flash_off) && backdrop != BackdropId::None && intensity > 0.01 {
        let level = backdrop_level(&state.artefacts.envelope, state.artefacts.rate, time);
        state.render.level = approach_level(state.render.level, level, delta);
        let run = backdrop_state(state.engine.health(), HEALTH_MAX, f64::from(state.engine.combo()), mods.health_gauge);
        backdrop::draw(
            ctx,
            &mut state.render.backdrop,
            &backdrop::Scene {
                backdrop,
                w,
                h,
                vertical,
                time,
                level: state.render.level,
                strength: (0.55 + 0.45 * run.intensity) * intensity,
                danger: (run.danger * BACKDROP_DANGER_STEPS).round() / BACKDROP_DANGER_STEPS,
                cursor,
                pps,
                lane_a,
                lane_b,
                light: theme.light,
                envelope: &state.artefacts.envelope,
                rate: state.artefacts.rate,
            },
        );
    }

    // The vignette, under the notes, so that none loses contrast.
    if energy > 0.01 {
        if state.render.vignette.as_ref().is_none_or(|(size, _)| *size != (w, h)) {
            let radius = w.hypot(h) / 2.0;
            if let Ok(gradient) = ctx.create_radial_gradient(w / 2.0, h / 2.0, radius * 0.42, w / 2.0, h / 2.0, radius)
            {
                let _ = gradient.add_color_stop(0.0, &["rgba(", &theme.vignette_rgb, ", 0)"].concat());
                let _ = gradient.add_color_stop(1.0, &["rgba(", &theme.vignette_rgb, ", 1)"].concat());
                state.render.vignette = Some(((w, h), gradient));
            }
        }
        if let Some((_, gradient)) = &state.render.vignette {
            ctx.save();
            ctx.set_global_alpha(0.6 * energy);
            ctx.set_fill_style_canvas_gradient(gradient);
            ctx.fill_rect(0.0, 0.0, w, h);
            ctx.restore();
        }
    }

    // The tracks.
    let screens: &[&str] = match (groove, one_track) {
        (false, _) => &[],
        (true, true) => &[lane_a],
        (true, false) => &[lane_a, lane_b],
    };
    let fill = if groove { &theme.ink } else { &theme.bg_alt };
    if let Some(layer) = troughs(&mut state.render, on, vertical, &lanes, trough, fill, &theme.border, screens) {
        let _ = ctx.draw_image_with_html_canvas_element_and_dw_and_dh(&layer, 0.0, 0.0, w, h);
    }
    if !groove {
        for (i, &lane) in lanes.iter().enumerate() {
            let color = if one_track { lane_a } else { lane_color(palette, i) };
            let (x0, y0, x1, y1) = if vertical { (lane, 0.0, lane, h) } else { (0.0, lane, w, lane) };
            let rail = || {
                ctx.begin_path();
                ctx.move_to(x0, y0);
                ctx.line_to(x1, y1);
                ctx.stroke();
            };
            ctx.set_shadow_color("transparent");
            ctx.set_stroke_style_str(&theme.rail);
            ctx.set_line_width(2.0);
            rail();
            if energy > 0.01 {
                ctx.save();
                ctx.set_global_alpha((0.12 + 0.5 * energy).min(1.0));
                ctx.set_stroke_style_str(color);
                ctx.set_line_width(2.0 + 2.5 * energy);
                ctx.set_shadow_color(color);
                ctx.set_shadow_blur(glow * 14.0 * energy);
                rail();
                ctx.restore();
            }
        }
    }

    // A new judgement: what it throws.
    let latest: Option<Feedback> = state.engine.feedback.last().cloned();
    if let Some(hit) = latest.as_ref().filter(|hit| hit.time > state.render.last_hit) {
        state.render.last_hit = hit.time;
        if let Some(judged) = usize::try_from(hit.lane).ok().and_then(|lane| state.render.judged.get_mut(lane)) {
            *judged = (hit.text, hit.time);
        }
        if !matches!(hit.text, "MISS" | "BAD" | "RELEASED") && skin.hit_burst == HitBurst::Particles {
            let offset = hit.offset.unwrap_or(0.0) * pps;
            let scroll = if vertical { cursor + offset } else { cursor - offset };
            let (x, y) = point(scroll, lane_at(hit.lane));
            spawn_particles(&mut state.render.particles, x, y, hit.color, hit.text);
        }
    }

    // The notes: what the engine judges, within what can be seen.
    if state.engine.active_map().is_some() {
        shadow(ctx, &theme.note_shadow, glow * 8.0, 4.0, 4.0);
        let slices = state.engine.slices();
        let targets = [0, 1].map(|lane| state.engine.targeted_slice(settings, &music, lane));
        let (from, to) = visible_slice_range(
            slices,
            time,
            &ViewGeometry {
                pixels_per_second: pps,
                axis_length: if vertical { h } else { w },
                cursor_position: cursor,
                vertical,
                longest_hold: longest_hold_seconds(slices),
            },
        );
        for index in from..to {
            let slice = &slices[index];
            let kind = slice.kind;
            let hit = slice.hit == Some(true);
            ctx.set_global_alpha(1.0);
            let mut scroll = scroll_of(slice.time - time);
            // How far through being cut a struck disc is.
            let mut cutting = None;
            let held = hit
                && kind == SliceType::Long
                && time >= slice.time
                && time <= slice.time + slice.duration.unwrap_or(0.0);
            if held {
                scroll = cursor;
            }
            let mut alpha = 1.0;
            if hit && kind != SliceType::Long {
                let elapsed = at_now - slice.hit_time.unwrap_or(0.0);
                if groove && kind == SliceType::Standard {
                    let progress = elapsed / CUT_MS;
                    if progress >= 1.0 {
                        continue;
                    }
                    cutting = Some(progress);
                    scroll = cursor;
                    alpha = 1.0 - progress * progress;
                } else {
                    alpha = (1.0 - elapsed / 50.0).max(0.0);
                    if alpha <= 0.0 {
                        continue;
                    }
                }
            } else {
                let behind = if vertical { scroll - cursor } else { cursor - scroll };
                if behind > 0.0 && !held {
                    alpha *= (1.0 - behind / (if vertical { h } else { w } * 0.08)).max(0.0);
                    if alpha <= 0.0 {
                        continue;
                    }
                }
            }
            if if vertical { scroll < -100.0 } else { scroll > w + 100.0 } {
                continue;
            }

            // A SWITCH note crosses lanes near the line.
            let lane = slice.lane;
            let mut switched = 0.0;
            if kind == SliceType::Switch {
                let switch_at = slice.time - 0.8 / speed;
                let animation = 0.15 / speed;
                if time >= switch_at {
                    switched = 1.0;
                } else if switch_at - time < animation {
                    switched = 1.0 - (switch_at - time) / animation;
                }
            }
            let across = if one_track {
                lanes[0]
            } else if kind == SliceType::Switch {
                let origin = lane_at(lane);
                origin + (lane_at(i32::from(lane == 0)) - origin) * switched
            } else {
                lane_at(lane)
            };
            let (nx, ny) = point(scroll, across);

            // The visibility family. A bomb is always shown: hiding it would be a trap.
            if mods.invisible && kind != SliceType::Bomb {
                let ratio = (slice.time - time) / (approach / speed);
                let seen = visibility_alpha(ratio, settings.visibility_mode, settings.lane_cover_height);
                if seen <= 0.0 {
                    continue;
                }
                alpha *= seen;
            }
            ctx.set_global_alpha(alpha);

            let color: String = match kind {
                SliceType::Bomb => palette.bomb.to_owned(),
                SliceType::Switch => {
                    let (start, end) = if lane == 0 { (lane_a, lane_b) } else { (lane_b, lane_a) };
                    interpolate_hex(start, end, switched)
                }
                SliceType::Speed => "#a78bfa".to_owned(),
                SliceType::Moving => "#facc15".to_owned(),
                SliceType::Silent => "#94a3b8".to_owned(),
                SliceType::Standard | SliceType::Long => (if lane == 0 { lane_a } else { lane_b }).to_owned(),
            };
            // The rhythm's colour is an accent, never the body, and not on the colour-vision palettes.
            let accent = slice
                .quant
                .filter(|_| settings.quant_colors && palette.id == "default" && kind == SliceType::Standard)
                .filter(|quant| skin.note_shape == NoteShape::Notation || *quant > 1.0)
                .and_then(quant_color);
            ctx.set_fill_style_str(&color);

            let targeted = targets.contains(&Some(index));
            if targeted && kind != SliceType::Bomb && !groove {
                ctx.save();
                shadow(ctx, &color, glow * 18.0, 0.0, 0.0);
                ctx.set_global_alpha(alpha * 0.45 * if hit { 0.3 } else { 1.0 });
                ctx.begin_path();
                if kind == SliceType::Long {
                    let len = slice.duration.unwrap_or(0.5) * pps;
                    if vertical {
                        round_rect(ctx, nx - bar / 2.0 - 2.0, ny - len - 2.0, bar + 4.0, len + 4.0, [12.0; 4]);
                    } else {
                        round_rect(ctx, nx - 2.0, ny - bar / 2.0 - 2.0, len + 4.0, bar + 4.0, [12.0; 4]);
                    }
                } else {
                    let _ = ctx.arc(nx, ny, bar * 0.7, 0.0, PI * 2.0);
                }
                ctx.fill();
                ctx.restore();
                ctx.set_fill_style_str(&color);
                shadow(ctx, &theme.note_shadow, glow * 8.0, 4.0, 4.0);
            }

            match kind {
                SliceType::Bomb if groove => notes::star(ctx, nx, ny, cursor_r * 1.13, &color, &theme.ink),
                SliceType::Bomb => {
                    // A shape, not a colour alone, outlined in the text's ink.
                    let lift = if glow > 0.0 { (cursor_r * 0.22).max(2.0) } else { 0.0 };
                    ctx.save();
                    notes::spiked_disc(ctx, nx, ny, cursor_r * 1.35, cursor_r * 0.62);
                    shadow(ctx, &theme.shadow_dark, glow * 9.0, lift, lift);
                    ctx.fill();
                    shadow(ctx, &theme.shadow_light, glow * 9.0, -lift, -lift);
                    ctx.fill();
                    ctx.set_shadow_color("transparent");
                    ctx.set_stroke_style_str(&theme.text);
                    ctx.set_line_width(2.0);
                    ctx.stroke();
                    ctx.restore();
                    if targeted {
                        ctx.save();
                        ctx.set_stroke_style_str(&theme.text);
                        ctx.set_line_width(3.0);
                        ctx.set_shadow_color(&color);
                        ctx.set_shadow_blur(glow * 12.0);
                        circle(ctx, nx, ny, cursor_r + 8.0);
                        ctx.stroke();
                        ctx.restore();
                        shadow(ctx, &theme.note_shadow, glow * 8.0, 4.0, 4.0);
                    }
                    ctx.set_fill_style_str(&theme.text);
                    ctx.set_font(&["bold ", &short((cursor_r * 1.3).round()), "px sans-serif"].concat());
                    ctx.set_text_align("center");
                    ctx.set_text_baseline("middle");
                    let _ = ctx.fill_text("!", nx, ny);
                    ctx.set_text_baseline("alphabetic");
                }
                SliceType::Long => {
                    let remaining = if held {
                        slice.time + slice.duration.unwrap_or(0.0) - time
                    } else {
                        slice.duration.unwrap_or(0.5)
                    };
                    if remaining <= 0.0 {
                        continue;
                    }
                    if groove {
                        state.render.sprites.groove_tail(
                            ctx,
                            nx,
                            ny,
                            remaining * pps,
                            bar * 0.4,
                            &color,
                            vertical,
                            held,
                            dpr,
                        );
                        state.render.sprites.body(
                            ctx,
                            skin.note_shape,
                            nx,
                            ny,
                            bar,
                            &color,
                            &theme.paper,
                            &theme.ink,
                            dpr,
                        );
                    } else {
                        let len = remaining * pps;
                        ctx.set_fill_style_str(if held { &theme.hold_trail_held } else { &theme.hold_trail });
                        ctx.begin_path();
                        if vertical {
                            round_rect(ctx, nx - bar * 0.3, ny - len, bar * 0.6, len, [4.0; 4]);
                        } else {
                            round_rect(ctx, nx, ny - bar * 0.3, len, bar * 0.6, [4.0; 4]);
                        }
                        ctx.fill();
                        ctx.set_fill_style_str(&color);
                        let (head_w, head_h) = if vertical {
                            (bar * 1.4, (bar * 0.4).max(8.0))
                        } else {
                            ((bar * 0.4).max(8.0), bar * 1.4)
                        };
                        ctx.save();
                        if held {
                            ctx.set_shadow_color(&color);
                            ctx.set_shadow_blur(glow * 10.0);
                        }
                        ctx.begin_path();
                        round_rect(ctx, nx - head_w / 2.0, ny - head_h / 2.0, head_w, head_h, [4.0; 4]);
                        ctx.fill();
                        ctx.restore();
                    }
                }
                SliceType::Switch => {
                    ctx.save();
                    let _ = ctx.translate(nx, ny);
                    let _ = ctx.rotate(PI / 4.0);
                    ctx.begin_path();
                    round_rect(ctx, -bar / 2.0, -bar / 2.0, bar, bar, [4.0; 4]);
                    ctx.fill();
                    ctx.restore();
                    ctx.set_fill_style_str("rgba(255,255,255,0.85)");
                    ctx.set_font(&["bold ", &short((bar * 0.55).round()), "px sans-serif"].concat());
                    ctx.set_text_align("center");
                    ctx.set_text_baseline("middle");
                    let arrow = match (switched < 1.0, vertical, lane == 0) {
                        (false, _, _) => "\u{21c4}",
                        (true, true, true) => "\u{2192}",
                        (true, true, false) => "\u{2190}",
                        (true, false, true) => "\u{2193}",
                        (true, false, false) => "\u{2191}",
                    };
                    let _ = ctx.fill_text(arrow, nx, ny);
                    ctx.set_text_baseline("alphabetic");
                }
                SliceType::Standard | SliceType::Moving | SliceType::Speed | SliceType::Silent => {
                    let size = bar;
                    // The energy's trail, tapered back the way the note came.
                    if energy > 0.02 {
                        let trail = size * (0.4 + 1.9 * energy);
                        let half = size * 0.3;
                        ctx.save();
                        ctx.set_shadow_color("transparent");
                        ctx.set_global_alpha(alpha * 0.34 * energy);
                        ctx.begin_path();
                        if vertical {
                            ctx.move_to(nx - half, ny);
                            ctx.line_to(nx + half, ny);
                            ctx.line_to(nx, ny - trail);
                        } else {
                            ctx.move_to(nx, ny - half);
                            ctx.line_to(nx, ny + half);
                            ctx.line_to(nx + trail, ny);
                        }
                        ctx.close_path();
                        ctx.fill();
                        ctx.restore();
                    }
                    if groove {
                        if let Some(progress) = cutting {
                            // This strike's own cut, rolled and thrown the first frame it is seen.
                            let at = slice.hit_time.unwrap_or(0.0);
                            let cut = match state.render.cuts.get(&index) {
                                Some(cut) if cut.at == at => *cut,
                                _ => {
                                    let cut = fx::roll_cut(at);
                                    state.render.cuts.insert(index, cut);
                                    let judged =
                                        usize::try_from(lane).ok().and_then(|lane| state.render.judged.get(lane));
                                    let level =
                                        fx::strength_of(judged.filter(|j| (j.1 - at).abs() < 250.0).map(|j| j.0));
                                    let inks = fx::Inks {
                                        color: &color,
                                        paper: &theme.paper,
                                        accent: if lane == 0 { &theme.pink } else { &theme.cyan },
                                    };
                                    // A small device gets a smaller burst; Still motion none.
                                    let scale =
                                        if web::still() { 0.0 } else { intensity * if glow > 0.0 { 1.0 } else { 0.4 } };
                                    fx::spawn(&mut state.render.fx, &cut, nx, ny, size, &inks, level, scale, !calm);
                                    cut
                                }
                            };
                            state.render.sprites.cut_body(
                                ctx,
                                skin.note_shape,
                                nx,
                                ny,
                                size,
                                &color,
                                &theme.paper,
                                &theme.ink,
                                dpr,
                                progress,
                                &cut,
                                !calm,
                            );
                        } else {
                            state.render.sprites.body(
                                ctx,
                                skin.note_shape,
                                nx,
                                ny,
                                size,
                                &color,
                                &theme.paper,
                                &theme.ink,
                                dpr,
                            );
                        }
                    }
                    ctx.save();
                    ctx.set_fill_style_str(&color);
                    if !groove {
                        if glow > 0.0 {
                            let pass = notes::Pass { color: &color, blur: glow * 9.0 };
                            state.render.sprites.halo(ctx, skin.note_shape, nx, ny, size, vertical, &color, &pass, dpr);
                        } else {
                            notes::trace_body(ctx, skin.note_shape, nx, ny, size, vertical);
                            ctx.fill();
                        }
                        ctx.set_shadow_color("transparent");
                        ctx.set_stroke_style_str("rgba(255, 255, 255, 0.75)");
                        ctx.set_line_width(1.25);
                        notes::trace_body(ctx, skin.note_shape, nx, ny, size, vertical);
                        ctx.stroke();
                    }
                    ctx.restore();

                    // The rhythm: stems, flags and beams, or the outline.
                    if matches!(skin.note_shape, NoteShape::Notation | NoteShape::Disc) && cutting.is_none() {
                        let (flags, triplet) = flags_for_quant(slice.quant);
                        let beat = 60.0 / bpm;
                        let mut beam = 0.0;
                        let mut beamed_in = false;
                        if flags > 0 {
                            if let Some(next) = beam_neighbour(slices, index, true, beat) {
                                beam = (slices[next].time - slice.time) * pps;
                            }
                            beamed_in = beam_neighbour(slices, index, false, beat).is_some();
                        }
                        ctx.save();
                        ctx.set_shadow_color("transparent");
                        notes::stem(
                            ctx,
                            nx,
                            ny,
                            size,
                            if beamed_in && beam <= 0.0 { 0 } else { flags },
                            triplet && !beamed_in,
                            &color,
                            vertical,
                            beam,
                            if groove { 1.1 } else { 1.5 },
                        );
                        ctx.restore();
                    } else if let Some(accent) = accent.filter(|_| cutting.is_none()) {
                        ctx.save();
                        ctx.set_shadow_color("transparent");
                        ctx.set_stroke_style_str(accent);
                        ctx.set_line_width((size * 0.07).max(1.5));
                        notes::trace_body(ctx, skin.note_shape, nx, ny, size, vertical);
                        ctx.stroke();
                        ctx.restore();
                    }
                }
            }
        }
        ctx.set_shadow_color("transparent");
    }

    // A broken combo drains the colour for a moment.
    if let Some(lost) = state.engine.combo_break().filter(|_| !calm) {
        let age = (at_now - lost.at) / COMBO_BREAK_FEEDBACK_MS;
        if (0.0..1.0).contains(&age) {
            ctx.save();
            ctx.set_global_alpha(0.2 * lost.magnitude * (1.0 - age) * intensity);
            ctx.set_fill_style_str(&theme.shadow_dark);
            ctx.fill_rect(0.0, 0.0, w, h);
            ctx.restore();
        }
    }

    // A milestone's label. No wash over the lanes.
    if let Some(milestone) = state.engine.combo_milestone().filter(|_| !calm) {
        let age = (at_now - milestone.at) / COMBO_MILESTONE_FEEDBACK_MS;
        if (0.0..1.0).contains(&age) {
            let tier = COMBO_MILESTONES.iter().position(|value| *value == milestone.value).unwrap_or(0);
            let color = MILESTONE_COLORS[tier.min(MILESTONE_COLORS.len() - 1)];
            ctx.save();
            ctx.set_global_alpha(1.0 - age);
            ctx.set_text_align("center");
            ctx.set_fill_style_str(color);
            ctx.set_font(&["900 ", &(26 + tier * 5).to_string(), "px sans-serif"].concat());
            ctx.set_shadow_color(color);
            ctx.set_shadow_blur(glow * (6.0 + tier as f64 * 3.0));
            let text = use_t("r-slice-it").with("combo-milestone", "{{n}} COMBO", &[("n", &milestone.value)]);
            let _ = ctx.fill_text(&text, w / 2.0, h * 0.32);
            ctx.restore();
        }
    }

    // The particles, against the clock.
    let step = delta * 60.0;
    let drag = 0.9f64.powf(step);
    state.render.particles.retain_mut(|p| {
        p.x += p.vx * step;
        p.y += p.vy * step;
        p.vx *= drag;
        p.vy *= drag;
        p.vy += 0.14 * step;
        p.life -= 0.05 * step;
        p.life > 0.0
    });
    for p in &state.render.particles {
        ctx.set_global_alpha(p.life * p.life);
        ctx.set_fill_style_str(p.color);
        circle(ctx, p.x, p.y, p.size * (0.35 + 0.65 * p.life));
        ctx.fill();
    }
    ctx.set_global_alpha(1.0);
    fx::step(&mut state.render.fx, step);
    fx::draw(ctx, &state.render.fx);

    // The judgement.
    if let Some(hit) = latest.as_ref().filter(|hit| at_now - hit.time < 1000.0) {
        let age = (at_now - hit.time) / 1000.0;
        let scale = settings.judgement_scale;
        ctx.save();
        ctx.set_global_alpha((1.0 - age * age * age) * settings.judgement_opacity);
        ctx.set_text_align("center");
        let x = w / 2.0;
        let y = if vertical {
            cursor - bar * 2.0 - 50.0
        } else if one_track {
            lanes[0] - bar * 1.5 - 40.0
        } else {
            h * 0.5
        };
        let ms = hit.offset.map(|offset| (offset * 1000.0).round() as i64);
        let signed = |ms: i64, unit: &str| [if ms > 0 { "+" } else { "" }, &ms.to_string(), unit].concat();
        if groove {
            // Stamped between the lanes, beside the receptors.
            let stamp_x = if vertical { w / 2.0 } else { cursor + 70.0 * scale };
            let stamp_y = if vertical {
                y
            } else if one_track {
                lanes[0] + bar * 1.6
            } else {
                (lanes[0] + lanes[lanes.len() - 1]) / 2.0
            };
            let (ink, under) = match hit.text {
                "PERFECT" | "MARVELOUS" => (&theme.pink, &theme.cyan),
                "GREAT" => (&theme.paper, &theme.pink),
                "GOOD" => (&theme.cyan, &theme.pink),
                _ => (&theme.text, &theme.cyan),
            };
            let half =
                notes::stamp(ctx, stamp_x, stamp_y, hit.text, ink, under, if vertical { 0.7 } else { 1.0 } * scale);
            if let Some(ms) = ms.filter(|_| !vertical) {
                ctx.set_font(
                    &["500 ", &short((13.0 * scale).round()), "px \"IBM Plex Mono\", ui-monospace, monospace"].concat(),
                );
                ctx.set_text_align("left");
                ctx.set_text_baseline("middle");
                ctx.set_fill_style_str(&theme.text);
                let _ = ctx.fill_text(&signed(ms, " ms"), stamp_x + half + 14.0, stamp_y);
                ctx.set_text_baseline("alphabetic");
            }
        } else {
            ctx.set_fill_style_str(hit.color);
            let size = (if vertical { 28.0 } else { 32.0 } * scale).round();
            ctx.set_font(&["900 ", &short(size), "px sans-serif"].concat());
            ctx.set_shadow_color(hit.color);
            ctx.set_shadow_blur(glow * 6.0);
            let _ = ctx.fill_text(hit.text, x, y);
            shadow(ctx, "transparent", 0.0, 0.0, 0.0);
            if let Some(ms) = ms {
                ctx.set_font(&["bold ", &short((16.0 * scale).round()), "px monospace"].concat());
                ctx.set_fill_style_str(if ms.abs() < 20 { "#334155" } else { "#64748b" });
                let _ = ctx.fill_text(&signed(ms, "ms"), x, y + 30.0 * scale);
            }
        }
        ctx.restore();
    }

    // The receptors.
    let cursor_at = |lane_value: f64, color: &str, label: Option<&str>| {
        let (cx, cy) = point(cursor, lane_value);
        if groove {
            // A paper ring with a tick where the notes come from, and the key in a box at the field's edge.
            ctx.set_shadow_color("transparent");
            ctx.set_stroke_style_str(&theme.paper);
            ctx.set_fill_style_str(&theme.paper);
            ctx.set_line_width(3.0);
            circle(ctx, cx, cy, ring);
            ctx.stroke();
            if vertical {
                ctx.fill_rect(cx - ring - 11.0, cy - 1.5, 14.0, 3.0);
            } else {
                ctx.fill_rect(cx - 1.5, cy - ring - 11.0, 3.0, 14.0);
            }
            if let Some(label) = label {
                let ink = if one_track { theme.paper.as_str() } else { color };
                ctx.set_font(
                    &["600 ", &short((bar * 0.36).round()), "px \"IBM Plex Mono\", ui-monospace, monospace"].concat(),
                );
                let box_w = (bar * 0.82).max(ctx.measure_text(label).map_or(0.0, |m| m.width()) + 16.0);
                let box_h = bar * 0.82;
                let box_x = 34.0f64.min(cx - ring - box_w - 14.0).max(8.0);
                ctx.set_line_width(2.0);
                ctx.set_stroke_style_str(ink);
                ctx.stroke_rect(box_x, cy - box_h / 2.0, box_w, box_h);
                ctx.set_fill_style_str(ink);
                ctx.set_text_align("center");
                ctx.set_text_baseline("middle");
                let _ = ctx.fill_text(label, box_x + box_w / 2.0, cy + 1.0);
                ctx.set_text_baseline("alphabetic");
            }
            return;
        }
        let rim = |color: &str, width: f64| {
            ctx.set_stroke_style_str(color);
            ctx.set_line_width(width);
            circle(ctx, cx, cy, ring);
            ctx.stroke();
        };
        if energy > 0.01 {
            ctx.save();
            ctx.set_shadow_color(color);
            ctx.set_shadow_blur(glow * 22.0 * energy);
            ctx.set_global_alpha(0.35 + 0.5 * energy);
            rim(color, 2.0 + 2.0 * energy);
            ctx.restore();
        }
        // The hit pulse: a small ring leaving the receptor that was struck.
        if let Some(hit) = latest.as_ref().filter(|hit| hit.text != "MISS" && skin.hit_burst != HitBurst::None && !calm)
        {
            let age = (at_now - hit.time) / HIT_PULSE_MS;
            if (0.0..1.0).contains(&age) && (lane_at(hit.lane) - lane_value).abs() < 1.0 {
                ctx.save();
                ctx.set_shadow_color("transparent");
                let eased = 1.0 - (1.0 - age).powi(3);
                ctx.set_global_alpha((1.0 - age) * 0.75 * intensity);
                ctx.set_stroke_style_str(hit.color);
                ctx.set_line_width(3.0 * (1.0 - age) + 1.0);
                circle(ctx, cx, cy, cursor_r * (1.5 + 2.2 * eased));
                ctx.stroke();
                ctx.restore();
            }
        }
        match skin.judgement_line {
            JudgementLine::Inset => {
                let seat = glow * 2.0;
                shadow(ctx, &theme.shadow_light, glow * 5.0, -seat, -seat);
                rim(&theme.bg, 4.0);
                shadow(ctx, &theme.shadow_dark, glow * 5.0, seat, seat);
                ctx.stroke();
            }
            JudgementLine::Glow => {
                shadow(ctx, color, glow * 12.0, 0.0, 0.0);
                rim(color, 4.0);
            }
            JudgementLine::Solid => {}
        }
        ctx.set_shadow_color("transparent");
        rim(color, 3.0);
        if let Some(label) = label {
            ctx.set_fill_style_str(&theme.text);
            ctx.set_font("bold 12px sans-serif");
            ctx.set_text_align("center");
            shadow(ctx, &theme.text_shadow, glow * 2.0, 1.0, 1.0);
            let _ = ctx.fill_text(label, cx, cy + 4.0);
            ctx.set_shadow_color("transparent");
        }
    };
    let binds = [&settings.keybinds.lane1, &settings.keybinds.lane2].map(|bind| super::view::bind_name(bind));
    if one_track {
        let both = [binds[0].as_str(), "/", &binds[1]].concat();
        cursor_at(lanes[0], &theme.shadow_light, (!vertical).then_some(both.as_str()));
    } else {
        for (i, &lane) in lanes.iter().enumerate() {
            cursor_at(lane, LANE_COLORS[i.min(1)], (!vertical).then(|| binds[i.min(1)].as_str()));
        }
    }

    // Under the field, so that reading notes is not reading ticks.
    error_bar(ctx, state, mods, w, if vertical { h * 0.955 } else { h * 0.93 }, glow, &theme.text);
    ctx.restore();
}
