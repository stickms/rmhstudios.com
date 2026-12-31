//! Materials with `$distancealpha`. A small texture holds how far each place is from the edge of a shape, and the shader
//! cuts the shape out of the picture with a soft edge, an outline and a shadow: the backgrounds of health, ammunition
//! and the timer. This is `vertexlit_and_unlit_generic_ps2x.fxc` of the SDK, done once and kept as pixels.

use serde::Serialize;

use super::vmt::{Params, material_path, numbers};
use super::{Pixels, byte};
use crate::js::{number, parse_float, round};

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Outline {
    pub color: [f64; 3],
    pub alpha: f64,
    /// Where it starts and is whole, and where it stops being whole and ends.
    pub from: [f64; 2],
    pub to: [f64; 2],
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Glow {
    pub color: [f64; 3],
    pub alpha: f64,
    /// The distances over which it fades in.
    pub from: f64,
    pub to: f64,
    /// How far it lies off the shape, as a share of the texture.
    pub dx: f64,
    pub dy: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Field {
    /// The texture whose alpha is the distances. None is the picture itself.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mask: Option<String>,
    /// The distances at which the shape starts and is whole.
    pub edge: [f64; 2],
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outline: Option<Outline>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub glow: Option<Glow>,
}

/// The shader's edges narrow as the screen grows. This is a screen of 1080 lines for all, so a texture is made once.
const NARROW: f64 = 768.0 / 1080.0;

fn narrow(at: f64, mid: f64) -> f64 {
    (mid + NARROW * (at - mid)).clamp(0.05, 0.99)
}

impl Field {
    /// None for a material without one.
    pub fn of(params: &Params) -> Option<Self> {
        let on = |key| params.get(key).is_some_and(|value| !value.is_empty() && number(value) != Some(0.0));
        let num = |key, otherwise| params.get(key).and_then(parse_float).unwrap_or(otherwise);
        let color = |key| match numbers(params.get(key).unwrap_or_default()).as_slice() {
            &[r, g, b, ..] => [r, g, b],
            _ => [0.0; 3],
        };
        if !on("$distancealpha") {
            return None;
        }
        let mut edge = [0.5; 2];
        if on("$softedges") {
            edge = [num("$edgesoftnessend", 0.5), num("$edgesoftnessstart", 0.5)];
            if on("$scaleedgesoftnessbasedonscreenres") {
                let mid = (edge[0] + edge[1]) / 2.0;
                edge = edge.map(|at| narrow(at, mid));
            }
        }
        let mut from = [num("$outlinestart0", 0.0), num("$outlinestart1", 0.0)];
        let mut to = [num("$outlineend0", 0.0), num("$outlineend1", 0.0)];
        if on("$scaleoutlinesoftnessbasedonscreenres") {
            from[1] = narrow(from[1], (from[0] + from[1]) / 2.0);
            to[1] = narrow(to[1], (to[0] + to[1]) / 2.0);
        }
        let mask = params.get("$detail").filter(|path| on("$distancealphafromdetail") && !path.is_empty());
        Some(Self {
            mask: mask.map(material_path),
            edge,
            outline: on("$outline").then(|| Outline {
                color: color("$outlinecolor"),
                alpha: num("$outlinealpha", 1.0),
                from,
                to,
            }),
            glow: on("$glow").then(|| Glow {
                color: color("$glowcolor"),
                alpha: num("$glowalpha", 1.0),
                from: num("$glowstart", 0.0),
                to: num("$glowend", 0.0),
                dx: num("$glowx", 0.0),
                dy: num("$glowy", 0.0),
            }),
        })
    }

    /// `base` cut to the shape in `mask`.
    pub fn bake(&self, base: &Pixels, mask: &Pixels) -> Pixels {
        // Finer than the mask, so that an edge stays sharp on a large screen.
        const FINER: f64 = 2.0;
        const MOST: f64 = 512.0;
        const GAMMA: f64 = 2.2;
        let k = (MOST / f64::from(mask.width.max(mask.height).max(1))).clamp(1.0, FINER);
        let [width, height] = [mask.width, mask.height].map(|side| round(f64::from(side) * k) as u32);
        let mut data = Vec::with_capacity(width as usize * height as usize * 4);
        for y in 0..height {
            let v = (f64::from(y) + 0.5) / f64::from(height);
            for x in 0..width {
                let u = (f64::from(x) + 0.5) / f64::from(width);
                let d = sample(mask, u, v, 3);
                let shape = smooth(self.edge, d);
                let outline = self.outline.map(|o| (o, smooth(o.from, d) * smooth([o.to[1], o.to[0]], d)));
                let glow = self.glow.map(|g| (g, smooth([g.from, g.to], sample(mask, u + g.dx, v + g.dy, 3))));
                // The shader works in linear light, and so do the colours the material names.
                for c in 0..3 {
                    let mut light = sample(base, u, v, c).powf(GAMMA);
                    if let Some((outline, line)) = outline {
                        light = lerp(light, outline.color[c], line);
                    }
                    if let Some((glow, shadow)) = glow {
                        light = lerp(glow.color[c] * shadow, light, shape);
                    }
                    data.push(byte(255.0 * light.powf(1.0 / GAMMA)));
                }
                let mut alpha = sample(base, u, v, 3);
                if let Some((outline, line)) = outline {
                    alpha = lerp(alpha, outline.alpha, line);
                }
                alpha *= shape;
                if let Some((glow, shadow)) = glow {
                    alpha = lerp(glow.alpha * shadow, alpha, shape);
                }
                data.push(byte(255.0 * alpha));
            }
        }
        Pixels { width, height, data }
    }
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

/// The shader's `smoothstep`, which also runs down when the second comes before the first.
fn smooth([a, b]: [f64; 2], x: f64) -> f64 {
    if a == b {
        return if x >= a { 1.0 } else { 0.0 };
    }
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Channel `c` at a place from 0 to 1, between the four pixels about it.
fn sample(p: &Pixels, u: f64, v: f64, c: usize) -> f64 {
    let (right, bottom) = (p.width.saturating_sub(1), p.height.saturating_sub(1));
    let x = (u * f64::from(p.width) - 0.5).clamp(0.0, f64::from(right));
    let y = (v * f64::from(p.height) - 0.5).clamp(0.0, f64::from(bottom));
    let (x0, y0) = (x as u32, y as u32);
    let (x1, y1) = ((x0 + 1).min(right), (y0 + 1).min(bottom));
    let at = |x: u32, y: u32| {
        let at = (y as usize * p.width as usize + x as usize) * 4 + c;
        f64::from(p.data.get(at).copied().unwrap_or(0))
    };
    let (tx, ty) = (x - f64::from(x0), y - f64::from(y0));
    lerp(lerp(at(x0, y0), at(x1, y0), tx), lerp(at(x0, y1), at(x1, y1), tx), ty) / 255.0
}
