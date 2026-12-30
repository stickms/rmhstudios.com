//! `lib/rebar-rutabaga/organic.ts`: the site's outlines, many short straight steps that wander by seeded noise. The same
//! options give the same path, number for number, as the TypeScript.

use std::f64::consts::PI;
use std::fmt::Write;

pub type Pt = (f64, f64);

/// `mulberry32` of `lib/core/rng.ts`.
pub struct Rng(u32);

pub fn rng(seed: u32) -> Rng {
    Rng(seed)
}

impl Rng {
    /// The next number in [0, 1).
    pub fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let s = self.0;
        let mut t = (s ^ (s >> 15)).wrapping_mul(1 | s);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }
}

/// `Math.round`: halves go up.
pub fn js_round(n: f64) -> f64 {
    let down = n.floor();
    if n - down >= 0.5 { down + 1.0 } else { down }
}

/// A number as a template string writes it, after rounding to `1/per`.
pub fn num(n: f64, per: f64) -> String {
    let v = js_round(n * per) / per;
    if v == 0.0 { "0".to_owned() } else { v.to_string() }
}

fn loop_noise(seed: u32, period: usize, octaves: u32) -> impl Fn(f64, f64) -> f64 {
    let mut tables: Vec<Vec<f64>> = Vec::new();
    let mut speeds = Vec::new();
    let mut r = rng(seed);
    for o in 0..octaves {
        let cells = period * 2_usize.pow(o);
        tables.push((0..cells).map(|_| r.next() * 2.0 - 1.0).collect());
        speeds.push((r.next() * 2.0 - 1.0) * (1.0 + f64::from(o) * 0.7));
    }
    move |u, t| {
        let (mut sum, mut amp, mut norm) = (0.0, 1.0, 0.0);
        for (o, (table, speed)) in tables.iter().zip(&speeds).enumerate() {
            let cells = table.len() as f64;
            let x = (((u * 2_f64.powi(o as i32) + t * speed * cells * 0.15) % cells) + cells) % cells;
            let i = x.floor();
            let f = x - i;
            let s = (1.0 - (f * PI).cos()) / 2.0;
            let i = i as usize % table.len();
            sum += amp * (table[i] * (1.0 - s) + table[(i + 1) % table.len()] * s);
            norm += amp;
            amp *= 0.5;
        }
        sum / norm
    }
}

fn to_path(points: &[Pt], close: bool) -> String {
    let mut out = String::with_capacity(points.len() * 14);
    for (i, (x, y)) in points.iter().enumerate() {
        let _ = write!(out, "{}{} {}", if i == 0 { 'M' } else { 'L' }, num(*x, 100.0), num(*y, 100.0));
    }
    if close {
        out.push('Z');
    }
    out
}

/// A CSS `polygon(…)` in percentages, to a tenth.
fn pct(points: &[Pt]) -> String {
    let pc = |n: f64| {
        let v = js_round(n * 10.0) / 10.0;
        if v == 0.0 { "0".to_owned() } else { format!("{v}%") }
    };
    let parts: Vec<String> = points.iter().map(|(x, y)| format!("{} {}", pc(*x), pc(*y))).collect();
    format!("polygon({})", parts.join(","))
}

/// `blobPoints`/`blobPath`. `Blob { seed, cx, cy, r, ..Default::default() }`.
#[derive(Clone, Copy)]
pub struct Blob {
    pub seed: u32,
    pub cx: f64,
    pub cy: f64,
    pub r: f64,
    pub points: usize,
    pub roughness: f64,
    pub spikes: f64,
    pub aspect: f64,
    pub t: f64,
}

impl Default for Blob {
    fn default() -> Self {
        Self { seed: 0, cx: 0.0, cy: 0.0, r: 1.0, points: 120, roughness: 0.22, spikes: 0.04, aspect: 1.0, t: 0.0 }
    }
}

pub fn blob_points(o: Blob) -> Vec<Pt> {
    let n = o.points.max(96);
    let noise = loop_noise(o.seed, 5, 4);
    let mut teeth = rng(o.seed ^ 0x9e37_79b9);
    let jag: Vec<f64> = (0..n).map(|_| teeth.next() * 2.0 - 1.0).collect();
    (0..n)
        .map(|i| {
            let a = i as f64 / n as f64 * PI * 2.0;
            let tooth = jag[i] * (o.t * 3.0 + i as f64).cos();
            let rr = o.r * (1.0 + o.roughness * noise(i as f64 / n as f64 * 5.0, o.t) * 1.6 + o.spikes * tooth);
            (o.cx + a.cos() * rr * o.aspect, o.cy + a.sin() * rr)
        })
        .collect()
}

pub fn blob_path(o: Blob) -> String {
    to_path(&blob_points(o), true)
}

/// `tornPoints`/`tornRectPath`. `tear: None` is the TypeScript's default.
#[derive(Clone, Copy)]
pub struct Torn {
    pub seed: u32,
    pub w: f64,
    pub h: f64,
    pub tear: Option<f64>,
    pub per_side: usize,
    pub t: f64,
}

impl Default for Torn {
    fn default() -> Self {
        Self { seed: 0, w: 100.0, h: 100.0, tear: None, per_side: 48, t: 0.0 }
    }
}

pub fn torn_points(o: Torn) -> Vec<Pt> {
    let (w, h) = (o.w, o.h);
    let depth = o.tear.unwrap_or_else(|| (w.min(h) * 0.02).max(3.0));
    let n = o.per_side.max(40);
    let noise = loop_noise(o.seed, 12, 4);
    let mut r = rng(o.seed.wrapping_add(17));
    let mut out = Vec::with_capacity(n * 4);
    let sides: [(Pt, Pt, f64, f64); 4] = [
        ((0.0, 0.0), (w, 0.0), 0.0, 1.0),
        ((w, 0.0), (w, h), -1.0, 0.0),
        ((w, h), (0.0, h), 0.0, -1.0),
        ((0.0, h), (0.0, 0.0), 1.0, 0.0),
    ];
    for (k, (from, to, nx, ny)) in sides.into_iter().enumerate() {
        for i in 0..n {
            let f = i as f64 / n as f64;
            let u = k as f64 * 3.0 + f * 3.0;
            let bite = depth * (0.5 + 0.5 * noise(u, o.t)) + depth * 0.6 * (r.next() - 0.5);
            out.push((from.0 + (to.0 - from.0) * f + nx * bite, from.1 + (to.1 - from.1) * f + ny * bite));
        }
    }
    out
}

pub fn torn_rect_path(o: Torn) -> String {
    to_path(&torn_points(o), true)
}

/// `wobbleLine`: a hand-drawn stroke.
#[derive(Clone, Copy, Default)]
pub struct Wobble {
    pub seed: u32,
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
    pub amp: Option<f64>,
    pub step: Option<f64>,
    pub t: f64,
}

fn length(x1: f64, y1: f64, x2: f64, y2: f64) -> f64 {
    let len = (x2 - x1).hypot(y2 - y1);
    if len == 0.0 { 1.0 } else { len }
}

pub fn wobble_line(o: Wobble) -> String {
    let len = length(o.x1, o.y1, o.x2, o.y2);
    let a = o.amp.unwrap_or_else(|| (len * 0.04).max(1.5));
    let n = js_round(len / o.step.unwrap_or_else(|| (len / 40.0).max(2.0))).max(20.0) as usize;
    let noise = loop_noise(o.seed, 6, 3);
    let (nx, ny) = (-(o.y2 - o.y1) / len, (o.x2 - o.x1) / len);
    let points: Vec<Pt> = (0..=n)
        .map(|i| {
            let f = i as f64 / n as f64;
            let off = a * noise(f * 6.0 * 0.999, o.t) * (PI * (f * 1.2 + 0.05).min(1.0)).sin();
            (o.x1 + (o.x2 - o.x1) * f + nx * off, o.y1 + (o.y2 - o.y1) * f + ny * off)
        })
        .collect();
    to_path(&points, false)
}

/// `polygonCss`: a blob as a `clip-path`.
#[derive(Clone, Copy)]
pub struct Poly {
    pub seed: u32,
    pub points: usize,
    pub roughness: f64,
    pub spikes: f64,
    pub t: f64,
}

impl Default for Poly {
    fn default() -> Self {
        Self { seed: 0, points: 72, roughness: 0.14, spikes: 0.03, t: 0.0 }
    }
}

pub fn polygon_css(o: Poly) -> String {
    let Poly { seed, points, roughness, spikes, t } = o;
    let points = points.max(96);
    pct(&blob_points(Blob { seed, cx: 50.0, cy: 50.0, r: 44.0, points, roughness, spikes, t, aspect: 1.0 }))
}

/// `jitterPolygonCss`: a torn sheet as a `clip-path` that keeps nearly all of its box.
#[derive(Clone, Copy)]
pub struct Jitter {
    pub seed: u32,
    pub tear: f64,
    pub per_side: usize,
    pub t: f64,
}

impl Default for Jitter {
    fn default() -> Self {
        Self { seed: 0, tear: 1.6, per_side: 18, t: 0.0 }
    }
}

pub fn jitter_polygon_css(o: Jitter) -> String {
    let per_side = o.per_side.max(15);
    pct(&torn_points(Torn { seed: o.seed, w: 100.0, h: 100.0, tear: Some(o.tear), per_side, t: o.t }))
}

/// `starburstPoints`/`starburstPath`/`starburstCss`.
#[derive(Clone, Copy)]
pub struct Star {
    pub seed: u32,
    pub cx: f64,
    pub cy: f64,
    pub r: f64,
    pub rays: usize,
    pub inner: f64,
    pub jitter: f64,
    pub t: f64,
}

impl Default for Star {
    fn default() -> Self {
        Self { seed: 0, cx: 0.0, cy: 0.0, r: 1.0, rays: 14, inner: 0.55, jitter: 0.28, t: 0.0 }
    }
}

pub fn starburst_points(o: Star) -> Vec<Pt> {
    let mut r = rng(o.seed);
    let noise = loop_noise(o.seed.wrapping_add(17), 8, 3);
    let turn = r.next() * PI * 2.0;
    let corners: Vec<Pt> = (0..o.rays * 2)
        .map(|i| {
            let tip = i % 2 == 0;
            let a = turn + (i as f64 + (r.next() - 0.5) * 0.6) / (o.rays * 2) as f64 * PI * 2.0;
            let k = if tip { 1.0 } else { o.inner }
                * (1.0 + (r.next() * 2.0 - 1.0) * o.jitter + 0.06 * noise(i as f64 / 2.0, o.t));
            (o.cx + a.cos() * o.r * k, o.cy + a.sin() * o.r * k)
        })
        .collect();
    subdivide(&corners, 5, o.r * 0.025, o.seed.wrapping_add(3), o.t)
}

pub fn starburst_path(o: Star) -> String {
    to_path(&starburst_points(o), true)
}

/// Takes `seed`, `rays`, `inner`, `jitter`; the rest is its own.
pub fn starburst_css(o: Star) -> String {
    pct(&starburst_points(Star { cx: 50.0, cy: 50.0, r: 50.0, t: 0.0, ..o }))
}

/// `splatPoints`/`splatPath`/`splatCss`.
#[derive(Clone, Copy)]
pub struct Splat {
    pub seed: u32,
    pub cx: f64,
    pub cy: f64,
    pub r: f64,
    pub fingers: usize,
    pub t: f64,
}

impl Default for Splat {
    fn default() -> Self {
        Self { seed: 0, cx: 0.0, cy: 0.0, r: 1.0, fingers: 7, t: 0.0 }
    }
}

pub fn splat_points(o: Splat) -> Vec<Pt> {
    let mut r = rng(o.seed);
    let noise = loop_noise(o.seed.wrapping_add(5), 10, 3);
    let at: Vec<(f64, f64, f64)> =
        (0..o.fingers).map(|_| (r.next(), 0.35 + r.next() * 0.9, 0.02 + r.next() * 0.04)).collect();
    let n = 160;
    (0..n)
        .map(|i| {
            let u = f64::from(i) / f64::from(n);
            let mut k = 1.0 + 0.16 * noise(u * 10.0, o.t);
            for &(c, len, width) in &at {
                let d = (u - c).abs().min(1.0 - (u - c).abs());
                if d < width {
                    k += len * (1.0 - d / width).powf(0.6);
                }
            }
            let a = u * PI * 2.0;
            (o.cx + a.cos() * o.r * k, o.cy + a.sin() * o.r * k)
        })
        .collect()
}

pub fn splat_path(o: Splat) -> String {
    to_path(&splat_points(o), true)
}

/// Takes `seed` and `fingers`; the rest is its own.
pub fn splat_css(o: Splat) -> String {
    pct(&splat_points(Splat { cx: 50.0, cy: 50.0, r: 30.0, t: 0.0, ..o }))
}

/// `boltPoints`/`boltPath`: a zigzag.
#[derive(Clone, Copy)]
pub struct Bolt {
    pub seed: u32,
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
    pub w: f64,
    pub teeth: usize,
}

impl Default for Bolt {
    fn default() -> Self {
        Self { seed: 0, x1: 0.0, y1: 0.0, x2: 0.0, y2: 0.0, w: 1.0, teeth: 5 }
    }
}

pub fn bolt_points(o: Bolt) -> Vec<Pt> {
    let mut r = rng(o.seed);
    let len = length(o.x1, o.y1, o.x2, o.y2);
    let (ux, uy) = ((o.x2 - o.x1) / len, (o.y2 - o.y1) / len);
    let (nx, ny) = (-uy, ux);
    let mut spine: Vec<Pt> = vec![(o.x1, o.y1)];
    for i in 1..o.teeth {
        let f = (i as f64 + (r.next() - 0.5) * 0.5) / o.teeth as f64;
        let side = if i % 2 == 1 { 1.0 } else { -1.0 } * o.w * (1.2 + r.next() * 1.4);
        spine.push((o.x1 + ux * len * f + nx * side, o.y1 + uy * len * f + ny * side));
    }
    spine.push((o.x2, o.y2));
    let swell = |i: usize| (PI * i as f64 / (spine.len() - 1) as f64).sin();
    let left: Vec<Pt> = spine
        .iter()
        .enumerate()
        .map(|(i, &(x, y))| {
            let jitter = r.next() * 0.2;
            (x + nx * o.w * (0.3 + 0.7 * swell(i) + jitter), y + ny * o.w * (0.3 + 0.7 * swell(i)))
        })
        .collect();
    let right: Vec<Pt> = spine
        .iter()
        .enumerate()
        .map(|(i, &(x, y))| {
            let x = x - nx * o.w * (0.2 + 0.6 * swell(i));
            (x, y - ny * o.w * (0.2 + 0.6 * swell(i) + r.next() * 0.2))
        })
        .collect();
    let outline: Vec<Pt> = left.into_iter().chain(right.into_iter().rev()).collect();
    subdivide(&outline, 5, o.w * 0.22, o.seed.wrapping_add(9), 0.0)
}

pub fn bolt_path(o: Bolt) -> String {
    to_path(&bolt_points(o), true)
}

/// `ribbonPoints`/`ribbonPath`: a torn band.
#[derive(Clone, Copy, Default)]
pub struct Ribbon {
    pub seed: u32,
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
    pub w: f64,
    pub amp: Option<f64>,
    pub t: f64,
}

pub fn ribbon_points(o: Ribbon) -> Vec<Pt> {
    let len = length(o.x1, o.y1, o.x2, o.y2);
    let (ux, uy) = ((o.x2 - o.x1) / len, (o.y2 - o.y1) / len);
    let (nx, ny) = (-uy, ux);
    let a = o.amp.unwrap_or(o.w * 0.8);
    let c = loop_noise(o.seed, 5, 2);
    let e1 = loop_noise(o.seed.wrapping_add(1), 24, 3);
    let e2 = loop_noise(o.seed.wrapping_add(2), 24, 3);
    let n = js_round(len / 6.0).max(48.0) as usize;
    let mut top = Vec::with_capacity(n + 1);
    let mut bottom = Vec::with_capacity(n + 1);
    for i in 0..=n {
        let f = i as f64 / n as f64;
        let mid = a * c(f * 5.0 * 0.999, o.t);
        let (bx, by) = (o.x1 + ux * len * f + nx * mid, o.y1 + uy * len * f + ny * mid);
        let h1 = o.w / 2.0 * (1.0 + 0.12 * e1(f * 24.0 * 0.999, o.t));
        let h2 = o.w / 2.0 * (1.0 + 0.12 * e2(f * 24.0 * 0.999, o.t));
        top.push((bx + nx * h1, by + ny * h1));
        bottom.push((bx - nx * h2, by - ny * h2));
    }
    let notch = |p: Pt, q: Pt, inward: f64| ((p.0 + q.0) / 2.0 + ux * inward, (p.1 + q.1) / 2.0 + uy * inward);
    let far = notch(top[n], bottom[n], -o.w * 0.6);
    // The TypeScript reverses `bot` before it reads `bot[n]` here, which is then the first point of the band.
    let near = notch(top[0], bottom[0], o.w * 0.6);
    let mut out = top;
    out.push(far);
    out.extend(bottom.into_iter().rev());
    out.push(near);
    out
}

pub fn ribbon_path(o: Ribbon) -> String {
    to_path(&ribbon_points(o), true)
}

/// `scribblePath`: looping strokes over a box, one open path.
#[derive(Clone, Copy)]
pub struct Scribble {
    pub seed: u32,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub loops: usize,
}

impl Default for Scribble {
    fn default() -> Self {
        Self { seed: 0, x: 0.0, y: 0.0, w: 100.0, h: 100.0, loops: 9 }
    }
}

pub fn scribble_path(o: Scribble) -> String {
    let mut r = rng(o.seed);
    let n = o.loops * 24;
    let mut px = o.x + o.w * 0.1;
    let mut py = o.y + o.h * (0.3 + r.next() * 0.4);
    let mut a = r.next() * PI * 2.0;
    let mut points = Vec::with_capacity(n);
    for _ in 0..n {
        a += 0.42 + (r.next() - 0.5) * 0.5;
        px += o.w / n as f64 * 0.8 + a.cos() * (o.w / o.loops as f64) * 0.22;
        py += a.sin() * (o.h / 2.0) * 0.22;
        points.push((px, py));
    }
    let span = |values: &dyn Fn(&Pt) -> f64| {
        let low = points.iter().map(values).fold(f64::INFINITY, f64::min);
        let high = points.iter().map(values).fold(f64::NEG_INFINITY, f64::max);
        (low, if high - low == 0.0 { 1.0 } else { high - low })
    };
    let (x0, dx) = span(&|p| p.0);
    let (y0, dy) = span(&|p| p.1);
    let fitted: Vec<Pt> =
        points.iter().map(|&(px, py)| (o.x + (px - x0) / dx * o.w, o.y + (py - y0) / dy * o.h)).collect();
    to_path(&fitted, false)
}

/// `arrowPath`: a wobbling shaft and a lumpy head.
#[derive(Clone, Copy)]
pub struct Arrow {
    pub seed: u32,
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
    pub w: f64,
    pub head: f64,
}

impl Default for Arrow {
    fn default() -> Self {
        Self { seed: 0, x1: 0.0, y1: 0.0, x2: 0.0, y2: 0.0, w: 6.0, head: 3.2 }
    }
}

pub fn arrow_path(o: Arrow) -> String {
    let Arrow { seed, x1, y1, x2, y2, w, head } = o;
    let len = length(x1, y1, x2, y2);
    let (ux, uy) = ((x2 - x1) / len, (y2 - y1) / len);
    let (nx, ny) = (-uy, ux);
    let hl = w * head * 1.4;
    let (bx, by) = (x2 - ux * hl, y2 - uy * hl);
    let mut shaft = ribbon_points(Ribbon { seed, x1, y1, x2: bx, y2: by, w, amp: Some(w * 1.2), t: 0.0 });
    shaft.pop();
    let n = js_round(len / 6.0).max(48.0) as usize;
    let mut r = rng(seed.wrapping_add(31));
    let mut wing = |sign: f64| {
        let along_x = 0.9 + r.next() * 0.3;
        let along_y = 0.9 + r.next() * 0.3;
        (bx + sign * nx * w * head * along_x, by + sign * ny * w * head * along_y)
    };
    let left = wing(1.0);
    let right = wing(-1.0);
    let tip = subdivide(&[left, (x2, y2), right], 4, w * 0.35, seed.wrapping_add(2), 0.0);
    let mut points: Vec<Pt> = shaft.iter().take(n + 1).copied().collect();
    points.extend(tip.into_iter().take(9));
    points.extend(shaft.iter().skip(n + 2).copied());
    to_path(&points, true)
}

/// `tapeCss`: a short strip of tape, both ends torn.
pub fn tape_css(seed: u32) -> String {
    let mut r = rng(seed);
    let mut points: Vec<Pt> = Vec::new();
    for i in 0..=10 {
        let x = 4.0 + f64::from(i) * 9.2 + (r.next() - 0.5) * 2.0;
        points.push((x, r.next() * 6.0));
    }
    for i in 0..=8 {
        points.push((96.0 + (r.next() - 0.5) * 8.0, f64::from(i) / 8.0 * 100.0));
    }
    for i in (0..=10).rev() {
        let x = 4.0 + f64::from(i) * 9.2 + (r.next() - 0.5) * 2.0;
        points.push((x, 94.0 + r.next() * 6.0));
    }
    for i in (0..=8).rev() {
        points.push((4.0 + (r.next() - 0.5) * 8.0, f64::from(i) / 8.0 * 100.0));
    }
    pct(&points)
}

fn subdivide(corners: &[Pt], k: usize, amp: f64, seed: u32, t: f64) -> Vec<Pt> {
    let noise = loop_noise(seed, corners.len() * k, 2);
    let mut out = Vec::with_capacity(corners.len() * k);
    for (i, &(ax, ay)) in corners.iter().enumerate() {
        let (bx, by) = corners[(i + 1) % corners.len()];
        let len = length(ax, ay, bx, by);
        let (nx, ny) = (-(by - ay) / len, (bx - ax) / len);
        for j in 0..k {
            let f = j as f64 / k as f64;
            let off = if j == 0 { 0.0 } else { amp * noise((i * k + j) as f64, t) };
            out.push((ax + (bx - ax) * f + nx * off, ay + (by - ay) * f + ny * off));
        }
    }
    out
}
