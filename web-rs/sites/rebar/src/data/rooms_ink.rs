//! `lib/rebar-rutabaga/rooms-ink.ts`: the plan's freehand ink and the rooms page's outlines. The script reads the same
//! file, beside its own `plan`.

use std::f64::consts::PI;

use super::plan::{self, Rect};
use crate::organic::{Pt, Wobble, num, rng, wobble_line};

/// `inkRect`: four freehand strokes, each running `over` past its corners.
pub fn ink_rect(r: Rect, seed: u32, t: f64, amp: f64, over: f64, step: f64) -> String {
    let Rect { x, y, w, h } = r;
    let sides = [
        (x - over, y, x + w + over * 0.6, y),
        (x + w, y - over * 0.7, x + w, y + h + over),
        (x + w + over * 0.4, y + h, x - over, y + h),
        (x, y + h + over * 0.5, x, y - over),
    ];
    sides
        .iter()
        .zip(0..)
        .map(|(&(x1, y1, x2, y2), i)| {
            wobble_line(Wobble { seed: seed + i * 13, x1, y1, x2, y2, amp: Some(amp), step: Some(step), t })
        })
        .collect()
}

/// `inkRect` with its default overrun and step.
pub fn wall(r: Rect, seed: u32, t: f64, amp: f64) -> String {
    ink_rect(r, seed, t, amp, 0.2, 0.35)
}

/// `inkLine`.
pub fn ink_line(x1: f64, y1: f64, x2: f64, y2: f64, seed: u32, amp: f64, step: f64) -> String {
    wobble_line(Wobble { seed, x1, y1, x2, y2, amp: Some(amp), step: Some(step), t: 0.0 })
}

fn path(points: impl Iterator<Item = Pt>) -> String {
    let mut d = String::new();
    for (i, (x, y)) in points.enumerate() {
        d.push(if i == 0 { 'M' } else { 'L' });
        d.push_str(&num(x, 100.0));
        d.push(' ');
        d.push_str(&num(y, 100.0));
    }
    d.push('Z');
    d
}

/// `splat`: a spiky star.
pub fn splat(cx: f64, cy: f64, r: f64, seed: u32, arms: u32) -> String {
    let mut rand = rng(seed);
    let n = arms * 2;
    let tilt = rand.next() * PI;
    let points: Vec<Pt> = (0..n)
        .map(|i| {
            let a = tilt + f64::from(i) / f64::from(n) * PI * 2.0 + (rand.next() - 0.5) * 0.35;
            let rr = if i % 2 == 0 { r * (0.75 + rand.next() * 0.5) } else { r * (0.22 + rand.next() * 0.2) };
            (cx + a.cos() * rr, cy + a.sin() * rr)
        })
        .collect();
    path(points.into_iter())
}

/// `lump`: a chair seen from above.
pub fn lump(cx: f64, cy: f64, r: f64, seed: u32) -> String {
    let mut rand = rng(seed);
    let n = 11;
    let points: Vec<Pt> = (0..n)
        .map(|i| {
            let a = f64::from(i) / f64::from(n) * PI * 2.0 + (rand.next() - 0.5) * 0.4;
            let rr = r * (0.7 + rand.next() * 0.55);
            (cx + a.cos() * rr, cy + a.sin() * rr)
        })
        .collect();
    path(points.into_iter())
}

/// `barb`: a ragged arrowhead.
pub fn barb(x: f64, y: f64, angle: f64, size: f64, seed: u32) -> String {
    let mut rand = rng(seed);
    let mut next = || rand.next();
    let pts = [
        (0.0, 0.0),
        (-size, -size * (0.34 + next() * 0.08)),
        (-size * (0.72 + next() * 0.1), -size * 0.05),
        (-size * (0.78 + next() * 0.1), size * 0.06),
        (-size, size * (0.34 + next() * 0.08)),
        (-size * 0.1, size * 0.02),
    ];
    let (s, c) = angle.sin_cos();
    path(pts.into_iter().map(|(px, py)| (x + px * c - py * s, y + px * s + py * c)))
}

fn polygon(parts: &[String]) -> String {
    format!("polygon({})", parts.join(", "))
}

fn walk_css(corners: &[Pt], seed: u32, per: u32, jit: f64) -> String {
    let mut rand = rng(seed);
    let mut out = Vec::new();
    for (i, &(ax, ay)) in corners.iter().enumerate() {
        let (bx, by) = corners[(i + 1) % corners.len()];
        for k in 0..per {
            let f = f64::from(k) / f64::from(per);
            let j = if k == 0 { 0.3 } else { 1.0 };
            let x = ax + (bx - ax) * f + (rand.next() - 0.5) * jit * j;
            let y = ay + (by - ay) * f + (rand.next() - 0.5) * jit * j;
            out.push(format!("{}% {}%", num(x, 100.0), num(y, 100.0)));
        }
    }
    polygon(&out)
}

/// `tagCss`.
pub fn tag_css(seed: u32) -> String {
    walk_css(&[(0.0, 50.0), (11.0, 2.0), (100.0, 0.0), (99.0, 100.0), (11.0, 98.0)], seed, 7, 1.4)
}

/// `priceCss`.
pub fn price_css(seed: u32) -> String {
    let corners = [
        (6.0, 0.0),
        (94.0, 2.0),
        (100.0, 14.0),
        (99.0, 86.0),
        (93.0, 100.0),
        (5.0, 98.0),
        (0.0, 85.0),
        (1.0, 13.0),
    ];
    walk_css(&corners, seed, 5, 1.2)
}

/// `balloonCss`.
pub fn balloon_css(seed: u32) -> String {
    let mut rand = rng(seed);
    let points = 40;
    let mut out = Vec::new();
    for i in 0..points {
        let a = f64::from(i) / f64::from(points) * PI * 2.0;
        let deg = a * 180.0 / PI;
        if deg > 112.0 && deg < 128.0 {
            if (deg - 120.0).abs() < 4.6 {
                let x = num(4.0 + rand.next() * 3.0, 100.0);
                out.push(format!("{x}% {}%", num(99.0 - rand.next() * 2.0, 100.0)));
            }
            continue;
        }
        let r = 0.5 + (rand.next() - 0.5) * 0.07;
        out.push(format!("{}% {}%", num(50.0 + a.cos() * r * 100.0, 100.0), num(44.0 + a.sin() * r * 88.0, 100.0)));
    }
    polygon(&out)
}

/// One background piece, in per cent of its section and degrees.
#[derive(Clone, Copy)]
pub struct Piece {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub r: f64,
}

/// `groundPieces`: three overlapping pieces that cover a section.
pub fn ground_pieces(seed: u32, phone: bool, flip: bool) -> Vec<Piece> {
    let mut rand = rng(seed);
    let mut out: Vec<Piece> = Vec::new();
    macro_rules! r {
        () => {
            rand.next()
        };
    }
    macro_rules! j {
        ($a:expr) => {
            (r!() * 2.0 - 1.0) * $a
        };
    }
    macro_rules! tilt {
        ($max:expr) => {{
            let sign = if r!() < 0.5 { -1.0 } else { 1.0 };
            sign * (1.8 + r!() * ($max - 1.8))
        }};
    }
    if phone {
        let mut y = 0.4 + r!() * 0.8;
        for i in 0..3 {
            let x = -9.0 - r!() * 12.0;
            let w = (116.0 + r!() * 16.0).max(111.0 - x);
            let h = if i == 2 { 106.0 - y } else { 35.0 + j!(3.0) };
            out.push(Piece { x, y, w, h, r: tilt!(3.0) });
            y = y + h - 8.0 - r!() * 3.0;
        }
    } else {
        let a = Piece { x: -9.0 + j!(4.0), y: 0.5 + r!() * 1.4, w: 68.0 + j!(5.0), h: 56.0 + j!(4.0), r: tilt!(4.2) };
        let bx = 36.0 + j!(5.0);
        let y = 0.7 + r!() * 1.6;
        let b = Piece { x: bx, y, w: (76.0 + j!(5.0)).max(113.0 - bx), h: 62.0 + j!(4.0), r: tilt!(4.2) };
        let cy = (a.y + a.h).min(b.y + b.h) - 9.0 - r!() * 4.0;
        let c = Piece { x: -12.0 + j!(5.0), y: cy, w: 126.0 + j!(6.0), h: 108.0 - cy, r: tilt!(3.2) };
        out.extend([a, b, c]);
        if flip {
            for p in &mut out {
                p.x = 100.0 - p.x - p.w;
            }
        }
    }
    let r2 = |n: f64| crate::organic::js_round(n * 100.0) / 100.0;
    out.iter().map(|p| Piece { x: r2(p.x), y: r2(p.y), w: r2(p.w), h: r2(p.h), r: r2(p.r) }).collect()
}

/// An outline of the plan that boils: its key on the page, box, seed, wander and room.
pub struct Ink {
    pub key: &'static str,
    pub r: Rect,
    pub seed: u32,
    pub amp: f64,
    pub room: &'static str,
}

/// The sheet's `InkRect`s, as `RoomsPage.tsx` registers them.
pub fn plan_inks() -> Vec<Ink> {
    let ink = |key, r, seed, amp, room| Ink { key, r, seed, amp, room };
    let shop = Rect { x: plan::SHOP_TABLE.x + 0.5, ..plan::SHOP_TABLE };
    let mut out = vec![
        ink("sw", plan::WEIGHBRIDGE, 11, 0.09, "weighbridge"),
        ink("platform", plan::PLATFORM, 21, 0.06, "weighbridge"),
        ink("hall", plan::HALL, 41, 0.12, "hall"),
    ];
    let tables = ["table0", "table1", "table2", "table3", "table4", "table5"];
    for (i, (key, (r, _))) in (0..).zip(tables.into_iter().zip(plan::TABLES)) {
        out.push(ink(key, r, 50 + i * 7, 0.05, "hall"));
    }
    out.extend([
        ink("bath", plan::BATH, 171, 0.07, "bath"),
        ink("pass", plan::PASS, 181, 0.05, "bath"),
        ink("sp", plan::PATTERNS, 201, 0.09, "patterns"),
        ink("shoptable", shop, 211, 0.05, "patterns"),
    ]);
    out
}
