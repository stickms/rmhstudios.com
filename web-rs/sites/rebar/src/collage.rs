//! `components/rebar-rutabaga/collage.ts`: a ground laid as a collage of torn pieces.

use crate::organic::{
    Jitter, Poly, Splat, Star, Torn, jitter_polygon_css, js_round, polygon_css, rng, splat_css, starburst_css,
    torn_points,
};

#[derive(Clone, Copy)]
pub struct CollageBox {
    pub w: f64,
    pub h: f64,
    pub screen: f64,
}

pub struct CollagePiece {
    pub pic: usize,
    pub clip: String,
    /// The custom properties (`--x`, `--wm`, …) as the text of a `style`.
    pub vars: String,
    pub wide_only: bool,
    pub narrow_only: bool,
    pub big: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Shape {
    Torn,
    Jitter,
    Blob,
    Splat,
    Star,
}

const BIG_SHAPES: [Shape; 3] = [Shape::Torn, Shape::Jitter, Shape::Blob];
const MID_SHAPES: [Shape; 5] = [Shape::Torn, Shape::Jitter, Shape::Blob, Shape::Splat, Shape::Star];

/// A torn sheet as a clip-path, bitten `tear` pixels deep on a box of about `w` by `h`.
pub fn torn_clip(seed: u32, w: f64, h: f64, tear: f64) -> String {
    let per_side = js_round(w.max(h) / 14.0).max(40.0) as usize;
    let points = torn_points(Torn { seed, w, h, tear: Some(tear), per_side, t: 0.0 });
    let parts: Vec<String> = points
        .iter()
        .map(|(x, y)| format!("{}% {}%", js_round(x / w * 1000.0) / 10.0, js_round(y / h * 1000.0) / 10.0))
        .collect();
    format!("polygon({})", parts.join(", "))
}

fn clip_of(shape: Shape, seed: u32) -> String {
    match shape {
        Shape::Torn => torn_clip(seed, 1000.0, 700.0, 22.0),
        Shape::Jitter => jitter_polygon_css(Jitter { seed, tear: 4.0, per_side: 22, t: 0.0 }),
        Shape::Blob => polygon_css(Poly { seed, points: 96, roughness: 0.1, spikes: 0.03, t: 0.0 }),
        Shape::Splat => splat_css(Splat { seed, fingers: 6 + (seed % 4) as usize, ..Default::default() }),
        Shape::Star => {
            let rays = 11 + (seed % 7) as usize;
            starburst_css(Star { seed, rays, inner: 0.72, jitter: 0.2, ..Default::default() })
        }
    }
}

fn is_big(k: usize) -> bool {
    k.is_multiple_of(5) || k % 5 == 3
}

struct Placed {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    r: f64,
}

fn place(seed: u32, n: usize, b: CollageBox) -> Vec<Placed> {
    let mut r = rng(seed);
    let slot = 100.0 / n as f64;
    let mut out = Vec::with_capacity(n);
    let mut side = if r.next() < 0.5 { -1.0 } else { 1.0 };
    let mut turn = if r.next() < 0.5 { -1.0 } else { 1.0 };
    for k in 0..n {
        let big = is_big(k);
        let mut h = slot * if big { 2.4 + r.next() * 0.6 } else { 2.2 + r.next() * 0.8 };
        let (w, x) = if big {
            let w = 80.0 + r.next() * 50.0;
            side = -side;
            let x = if side < 0.0 { -4.0 - r.next() * 22.0 } else { 100.0 - w + 4.0 + r.next() * 22.0 };
            (w, x)
        } else {
            let w = 35.0 + r.next() * 30.0;
            (w, -8.0 + r.next() * (100.0 - w + 16.0))
        };
        let aspect = h * b.h / (w * b.w);
        if aspect < 0.45 {
            h = 0.45 * w * b.w / b.h;
        }
        if aspect > 2.0 {
            h = 2.0 * w * b.w / b.h;
        }
        let mid = (k as f64 + 0.5) * slot + (r.next() - 0.5) * slot * 0.9;
        let mut y = mid - h / 2.0;
        if k == 0 {
            y = y.min(-4.0);
        }
        if k == n - 1 && y + h < 104.0 {
            y = 104.0 - h;
        }
        turn = if r.next() < 0.75 { -turn } else { turn };
        let tilt = turn * if big { 3.0 + r.next() * 3.0 } else { 3.5 + r.next() * 5.5 };
        out.push(Placed { x, y, w, h, r: tilt });
    }
    out
}

/// The pieces of a collage over `pictures` pictures, on a wide and a narrow screen.
pub fn collage(seed: u32, pictures: usize, wide: CollageBox, narrow: CollageBox) -> Vec<CollagePiece> {
    let count = |b: CollageBox| js_round(5.0 * b.h / b.screen).clamp(5.0, 24.0) as usize;
    let (n_wide, n_narrow) = (count(wide), count(narrow));
    let pw = place(seed + 1, n_wide, wide);
    let pn = place(seed + 2, n_narrow, narrow);
    let mut r = rng(seed + 3);
    let mut out = Vec::new();
    let mut last = None;
    let mut pic = (r.next() * pictures as f64).floor() as usize;
    for k in 0..n_wide.max(n_narrow) {
        let shapes: &[Shape] = if is_big(k) { &BIG_SHAPES } else { &MID_SHAPES };
        let pool: Vec<Shape> = shapes.iter().copied().filter(|s| Some(*s) != last).collect();
        let shape = pool[(r.next() * pool.len() as f64).floor() as usize];
        last = Some(shape);
        if pictures > 1 {
            pic = (pic + 1 + (r.next() * (pictures - 1) as f64).floor() as usize) % pictures;
        }
        let o1 = js_round(10.0 + r.next() * 80.0);
        let o2 = js_round(10.0 + r.next() * 80.0);
        let mut vars = format!("--o:{o1}% {o2}%");
        let (a, b) = (pw.get(k), pn.get(k));
        if let Some(a) = a {
            vars.push_str(&format!(
                ";--x:{:.1}%;--y:{:.1}%;--w:{:.1}%;--h:{:.1}%;--r:{:.1}deg",
                a.x, a.y, a.w, a.h, a.r
            ));
        }
        if let Some(b) = b {
            vars.push_str(&format!(
                ";--xm:{:.1}%;--ym:{:.1}%;--wm:{:.1}%;--hm:{:.1}%;--rm:{:.1}deg",
                b.x, b.y, b.w, b.h, b.r
            ));
        }
        let clip = clip_of(shape, seed.wrapping_mul(13).wrapping_add(k as u32 * 101));
        out.push(CollagePiece { pic, clip, vars, wide_only: b.is_none(), narrow_only: a.is_none(), big: is_big(k) });
    }
    // Large pieces lie under the mid ones.
    let (mut big, mid): (Vec<_>, Vec<_>) = out.into_iter().partition(|p| p.big);
    big.extend(mid);
    big
}
