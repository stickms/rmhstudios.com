//! The stage backdrop (V7): three treatments of the track's loudness, under the playfield. Nothing here casts a shadow,
//! and the lane troughs are filled over it, so no note loses contrast.

use std::collections::HashMap;

use kit::browser::web_sys::{CanvasGradient, CanvasRenderingContext2d as Ctx};

use super::interpolate_hex;
use super::rgb_triplet;
use crate::engine::presentation::{BackdropId, backdrop_bars};

pub const BAR_COUNT: usize = 64;

pub struct Cache {
    /// The colours and orientation the gradients were made for, and the size.
    key: String,
    size: (f64, f64),
    bloom: Option<CanvasGradient>,
    aurora: Vec<CanvasGradient>,
    bars: [f32; BAR_COUNT],
    tint: HashMap<String, String>,
}

impl Default for Cache {
    fn default() -> Self {
        Self {
            key: String::new(),
            size: (0.0, 0.0),
            bloom: None,
            aurora: Vec::new(),
            bars: [0.0; BAR_COUNT],
            tint: HashMap::new(),
        }
    }
}

/// The colour drawn in: shaded on a light field, greyed as the run fails.
fn ink(cache: &mut HashMap<String, String>, color: &str, danger: f64, light: bool) -> String {
    let key = [color, &kit::js::short(danger), if light { "l" } else { "d" }].concat();
    cache
        .entry(key)
        .or_insert_with(|| {
            let mut ink = if light { interpolate_hex(color, "#000000", 0.55) } else { color.to_owned() };
            if danger > 0.0 {
                ink = interpolate_hex(&ink, "#808080", danger * 0.8);
            }
            ink
        })
        .clone()
}

pub struct Scene<'a> {
    pub backdrop: BackdropId,
    pub w: f64,
    pub h: f64,
    pub vertical: bool,
    /// The audio clock, so that the drift stops with the song.
    pub time: f64,
    pub level: f64,
    pub strength: f64,
    pub danger: f64,
    pub cursor: f64,
    pub pps: f64,
    pub lane_a: &'a str,
    pub lane_b: &'a str,
    pub light: bool,
    pub envelope: &'a [u8],
    pub rate: f64,
}

pub fn draw(ctx: &Ctx, cache: &mut Cache, o: &Scene) {
    let (w, h, vertical) = (o.w, o.h, o.vertical);
    if w <= 0.0 || h <= 0.0 || o.strength <= 0.01 {
        return;
    }
    let tint_a = ink(&mut cache.tint, o.lane_a, o.danger, o.light);
    let tint_b = ink(&mut cache.tint, o.lane_b, o.danger, o.light);
    let fade = 1.0 - o.danger * 0.6;

    let key = [tint_a.as_str(), "|", &tint_b, if vertical { "|v" } else { "|h" }].concat();
    if cache.key != key || cache.size != (w, h) {
        let a = rgb_triplet(&tint_a, "59, 130, 246");
        let b = rgb_triplet(&tint_b, "244, 114, 182");
        let rgba = |rgb: &str, alpha: &str| ["rgba(", rgb, ", ", alpha, ")"].concat();
        // Unit radius at the origin: it is scaled at fill time.
        cache.bloom = ctx.create_radial_gradient(0.0, 0.0, 0.0, 0.0, 0.0, 1.0).ok();
        if let Some(bloom) = &cache.bloom {
            let _ = bloom.add_color_stop(0.0, &rgba(&a, "0.85"));
            let _ = bloom.add_color_stop(0.4, &rgba(&b, "0.4"));
            let _ = bloom.add_color_stop(1.0, &rgba(&b, "0"));
        }
        let span = if vertical { w } else { h } * 1.2;
        cache.aurora = [a, b]
            .iter()
            .map(|rgb| {
                let gradient = if vertical {
                    ctx.create_linear_gradient(-span / 2.0, 0.0, span / 2.0, 0.0)
                } else {
                    ctx.create_linear_gradient(0.0, -span / 2.0, 0.0, span / 2.0)
                };
                let _ = gradient.add_color_stop(0.0, &rgba(rgb, "0"));
                let _ = gradient.add_color_stop(0.5, &rgba(rgb, "0.85"));
                let _ = gradient.add_color_stop(1.0, &rgba(rgb, "0"));
                gradient
            })
            .collect();
        cache.key = key;
        cache.size = (w, h);
    }

    match o.backdrop {
        BackdropId::Pulse => {
            // A bloom on the judgement line, where the eye already is.
            let x = if vertical { w / 2.0 } else { o.cursor };
            let y = if vertical { o.cursor } else { h / 2.0 };
            let radius = w.hypot(h) * (0.28 + 0.2 * o.level) * (0.6 + 0.4 * o.strength);
            let Some(bloom) = cache.bloom.as_ref().filter(|_| radius > 0.0) else { return };
            ctx.save();
            ctx.set_global_alpha((0.18 + 0.12 * o.level) * o.strength * fade);
            let _ = ctx.translate(x, y);
            let _ = ctx.scale(radius, radius);
            ctx.set_fill_style_canvas_gradient(bloom);
            ctx.fill_rect(-x / radius, -y / radius, w / radius, h / radius);
            ctx.restore();
        }
        BackdropId::Aurora => {
            let lane_axis = if vertical { w } else { h };
            let drift = |rate: f64, phase: f64| lane_axis / 2.0 + (o.time * rate + phase).sin() * lane_axis * 0.3;
            ctx.save();
            ctx.set_global_alpha((0.12 + 0.09 * o.level) * o.strength * fade);
            for (gradient, offset) in cache.aurora.iter().zip([drift(0.11, 0.0), drift(0.077, 2.2)]) {
                let (tx, ty) = if vertical { (offset, 0.0) } else { (0.0, offset) };
                ctx.save();
                let _ = ctx.translate(tx, ty);
                ctx.set_fill_style_canvas_gradient(gradient);
                ctx.fill_rect(-tx, -ty, w, h);
                ctx.restore();
            }
            ctx.restore();
        }
        BackdropId::Bars => {
            // The waveform scrolling with the notes, along the two margins no note crosses.
            let scroll = if vertical { h } else { w };
            let lane_axis = if vertical { w } else { h };
            if o.pps.is_nan() || o.pps <= 0.0 || scroll <= 0.0 {
                return;
            }
            let time_at = |position: f64| {
                if vertical { o.time - (position - o.cursor) / o.pps } else { o.time + (position - o.cursor) / o.pps }
            };
            let from = time_at(if vertical { scroll } else { 0.0 });
            let to = time_at(if vertical { 0.0 } else { scroll });
            if !backdrop_bars(o.envelope, o.rate, from, to, &mut cache.bars) {
                return;
            }
            let slot = scroll / BAR_COUNT as f64;
            let bar = slot * 0.68;
            let reach = lane_axis * 0.22 * (0.45 + 0.55 * o.strength);
            ctx.save();
            ctx.set_global_alpha((0.16 + 0.14 * o.level) * o.strength * fade);
            for (color, near) in [(&tint_a, true), (&tint_b, false)] {
                ctx.begin_path();
                for (i, value) in cache.bars.iter().enumerate() {
                    if *value <= 0.01 {
                        continue;
                    }
                    let length = reach * f64::from(*value);
                    let start = if vertical {
                        scroll - (i as f64 + 1.0) * slot + (slot - bar) / 2.0
                    } else {
                        i as f64 * slot + (slot - bar) / 2.0
                    };
                    if vertical {
                        ctx.rect(if near { 0.0 } else { w - length }, start, length, bar);
                    } else {
                        ctx.rect(start, if near { 0.0 } else { h - length }, bar, length);
                    }
                }
                ctx.set_fill_style_str(color);
                ctx.fill();
            }
            ctx.restore();
        }
        BackdropId::None => {}
    }
}
