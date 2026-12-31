//! `webgl/webgl-shapes.ts` and `webgl-sprite-batch.ts` as one list of triangles: a shape is a quad or fan of the
//! white texture, so the order things are added in is the order they are drawn in. No page in it.

use std::f64::consts::PI;

/// The 1x1 white texture every shape samples.
pub const WHITE: u32 = 0;
/// x, y, u, v, r, g, b, a.
pub const FLOATS: usize = 8;

/// Straight (not premultiplied) r, g, b, a in 0..1.
pub type Color = [f32; 4];

/// `parseColor`: `#rgb`, `#rrggbb`, `#rrggbbaa`, `rgb()`, `rgba()`; anything else is white.
pub fn color(css: &str) -> Color {
    let mut out = [1.0f32; 4];
    if let Some(hex) = css.strip_prefix('#') {
        let at = |from: usize, len: usize| {
            let part = hex.get(from..from + len).and_then(|p| u8::from_str_radix(p, 16).ok()).unwrap_or(0);
            f32::from(if len == 1 { part * 17 } else { part }) / 255.0
        };
        match hex.len() {
            3 => out = [at(0, 1), at(1, 1), at(2, 1), 1.0],
            6 => out = [at(0, 2), at(2, 2), at(4, 2), 1.0],
            8 => out = [at(0, 2), at(2, 2), at(4, 2), at(6, 2)],
            _ => {}
        }
    } else if let Some(inner) = css.strip_prefix("rgba(").or_else(|| css.strip_prefix("rgb(")) {
        for (i, part) in inner.trim_end_matches(')').split(',').take(4).enumerate() {
            let value: f32 = part.trim().parse().unwrap_or(0.0);
            out[i] = if i < 3 { value / 255.0 } else { value };
        }
    }
    out
}

/// Vertices `first..` up to the next run's, all of one texture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Run {
    pub tex: u32,
    pub first: usize,
    pub count: usize,
}

#[derive(Default)]
pub struct Batch {
    pub verts: Vec<f32>,
    pub runs: Vec<Run>,
}

impl Batch {
    pub fn clear(&mut self) {
        self.verts.clear();
        self.runs.clear();
    }

    fn corner(&mut self, tex: u32, p: (f64, f64), uv: (f32, f32), tint: Color) {
        let first = self.verts.len() / FLOATS;
        match self.runs.last_mut() {
            Some(run) if run.tex == tex => run.count += 1,
            _ => self.runs.push(Run { tex, first, count: 1 }),
        }
        let [r, g, b, a] = tint;
        self.verts.extend_from_slice(&[p.0 as f32, p.1 as f32, uv.0, uv.1, r * a, g * a, b * a, a]);
    }

    fn triangle(&mut self, a: (f64, f64), b: (f64, f64), c: (f64, f64), tint: Color) {
        for p in [a, b, c] {
            self.corner(WHITE, p, (0.5, 0.5), tint);
        }
    }

    /// A textured quad. `uv` is `[u0, v0, u1, v1]`; swap `u0` and `u1` to mirror.
    pub fn quad(&mut self, tex: u32, x: f64, y: f64, w: f64, h: f64, uv: [f32; 4], tint: Color) {
        let [u0, v0, u1, v1] = uv;
        let corners = [((x, y), (u0, v0)), ((x + w, y), (u1, v0)), ((x + w, y + h), (u1, v1)), ((x, y + h), (u0, v1))];
        for i in [0, 1, 2, 0, 2, 3] {
            self.corner(tex, corners[i].0, corners[i].1, tint);
        }
    }

    pub fn tri(&mut self, a: (f64, f64), b: (f64, f64), c: (f64, f64), css: &str, alpha: f64) {
        self.triangle(a, b, c, faded(css, alpha));
    }

    pub fn rect(&mut self, x: f64, y: f64, w: f64, h: f64, css: &str, alpha: f64) {
        self.quad(WHITE, x, y, w, h, [0.5; 4], faded(css, alpha));
    }

    /// A fan about `(cx, cy)` through `rim(0..=sides)`.
    fn fan(&mut self, cx: f64, cy: f64, sides: u32, rim: impl Fn(u32) -> (f64, f64), tint: Color) {
        for i in 0..sides {
            self.triangle((cx, cy), rim(i), rim(i + 1), tint);
        }
    }

    pub fn polygon(&mut self, cx: f64, cy: f64, radius: f64, sides: u32, start: f64, css: &str, alpha: f64) {
        let rim = |i: u32| {
            let angle = start + PI * 2.0 * f64::from(i) / f64::from(sides);
            (cx + angle.cos() * radius, cy + angle.sin() * radius)
        };
        self.fan(cx, cy, sides, rim, faded(css, alpha));
    }

    pub fn circle(&mut self, cx: f64, cy: f64, radius: f64, css: &str, alpha: f64) {
        self.polygon(cx, cy, radius, 16, 0.0, css, alpha);
    }

    pub fn star(&mut self, cx: f64, cy: f64, radius: f64, css: &str, alpha: f64) {
        let rim = |i: u32| {
            let angle = -PI / 2.0 + PI * f64::from(i) / 5.0;
            let r = if i.is_multiple_of(2) { radius } else { radius * 0.5 };
            (cx + angle.cos() * r, cy + angle.sin() * r)
        };
        self.fan(cx, cy, 10, rim, faded(css, alpha));
    }

    pub fn diamond(&mut self, cx: f64, cy: f64, size: f64, css: &str, alpha: f64) {
        let tint = faded(css, alpha);
        let hw = size * 0.7;
        self.triangle((cx, cy - size), (cx + hw, cy), (cx, cy + size), tint);
        self.triangle((cx, cy - size), (cx, cy + size), (cx - hw, cy), tint);
    }

    /// The band between two radii, from one angle to another.
    #[allow(clippy::too_many_arguments)]
    pub fn arc(&mut self, cx: f64, cy: f64, inner: f64, outer: f64, from: f64, to: f64, css: &str, alpha: f64) {
        self.band(cx, cy, inner, outer, from, to - from, 16, faded(css, alpha));
    }

    pub fn ring(&mut self, cx: f64, cy: f64, radius: f64, width: f64, css: &str, alpha: f64) {
        self.band(cx, cy, radius - width / 2.0, radius + width / 2.0, 0.0, PI * 2.0, 24, faded(css, alpha));
    }

    #[allow(clippy::too_many_arguments)]
    fn band(&mut self, cx: f64, cy: f64, inner: f64, outer: f64, from: f64, sweep: f64, segments: u32, tint: Color) {
        let at = |i: u32, r: f64| {
            let angle = from + sweep * f64::from(i) / f64::from(segments);
            (cx + angle.cos() * r, cy + angle.sin() * r)
        };
        for i in 0..segments {
            let (a, b, c, d) = (at(i, inner), at(i, outer), at(i + 1, inner), at(i + 1, outer));
            self.triangle(a, b, c, tint);
            self.triangle(b, d, c, tint);
        }
    }
}

/// The colour with its own alpha times `alpha`.
pub fn faded(css: &str, alpha: f64) -> Color {
    let mut c = color(css);
    c[3] *= alpha as f32;
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_and_runs() {
        assert_eq!(color("#ff0000"), [1.0, 0.0, 0.0, 1.0]);
        assert_eq!(color("rgba(0,0,255,0.5)"), [0.0, 0.0, 1.0, 0.5]);
        assert_eq!(color("tomato"), [1.0; 4]);
        let mut batch = Batch::default();
        batch.rect(0.0, 0.0, 1.0, 1.0, "#fff", 1.0);
        batch.circle(0.0, 0.0, 1.0, "#fff", 1.0);
        batch.quad(3, 0.0, 0.0, 1.0, 1.0, [0.0, 0.0, 1.0, 1.0], [1.0; 4]);
        assert_eq!(batch.runs, [Run { tex: WHITE, first: 0, count: 54 }, Run { tex: 3, first: 54, count: 6 }]);
        assert_eq!(batch.verts.len(), 60 * FLOATS);
    }
}
