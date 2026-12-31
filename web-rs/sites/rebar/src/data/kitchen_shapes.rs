//! `lib/rebar-rutabaga/kitchen-shapes.ts`: speech balloons, luggage tags and the torn grounds.

use std::f64::consts::PI;

use crate::organic::{Blob, Pt, blob_points, js_round, num, rng};

fn pct(points: &[Pt]) -> String {
    let parts: Vec<String> = points.iter().map(|(x, y)| format!("{}% {}%", num(*x, 100.0), num(*y, 100.0))).collect();
    format!("polygon({})", parts.join(", "))
}

/// `balloonCss`: a lumpy body with a tail on the end side (`end`) or the start side.
pub fn balloon_css(seed: u32, end: bool) -> String {
    let body: Vec<Pt> = blob_points(Blob {
        seed,
        cx: 50.0,
        cy: 42.0,
        r: 50.0,
        points: 120,
        roughness: 0.05,
        spikes: 0.012,
        ..Blob::default()
    })
    .into_iter()
    .map(|(x, y)| (50.0 + (x - 50.0) * 1.04, 42.0 + (y - 42.0) * 0.92))
    .collect();
    let at = if end { 78.0 } else { 22.0 };
    let (mut k, mut best) = (0, f64::INFINITY);
    for (i, &(x, y)) in body.iter().enumerate() {
        let d = (x - at).abs() + (y - 88.0).abs() * 0.5;
        if y > 60.0 && d < best {
            best = d;
            k = i;
        }
    }
    let mut r = rng(seed + 7);
    let dir = if end { 1.0 } else { -1.0 };
    let base = body[k];
    let tip = (base.0 + dir * (6.0 + r.next() * 4.0), 99.0);
    let mut tail = [
        (base.0 - 5.0, base.1),
        (base.0 - 2.0 + dir * 3.0, base.1 + (tip.1 - base.1) * 0.45),
        tip,
        (base.0 + 2.0 + dir * 2.0, base.1 + (tip.1 - base.1) * 0.4),
        (base.0 + 6.0, base.1 - 0.5),
    ];
    if !end {
        tail.reverse();
    }
    let mut out = Vec::new();
    for (i, &p) in body.iter().enumerate() {
        if i == k {
            out.extend(tail.iter().copied());
        } else if (p.0 - base.0).abs() > 6.0 || p.1 < base.1 - 4.0 {
            out.push(p);
        }
    }
    pct(&out)
}

/// `tagCss`: a card with two corners cut off and a hole for the string.
pub fn tag_css(seed: u32) -> String {
    let mut r = rng(seed);
    let mut j = move |n: f64| (r.next() - 0.5) * n;
    let mut pts: Vec<Pt> = Vec::new();
    let edge = |pts: &mut Vec<Pt>, j: &mut dyn FnMut(f64) -> f64, a: Pt, b: Pt, steps: u32| {
        for i in 0..steps {
            let f = f64::from(i) / f64::from(steps);
            let x = a.0 + (b.0 - a.0) * f + j(1.4);
            pts.push((x, a.1 + (b.1 - a.1) * f + j(2.4)));
        }
    };
    edge(&mut pts, &mut j, (16.0, 1.0), (99.0, 2.0), 12);
    edge(&mut pts, &mut j, (99.0, 2.0), (98.0, 98.0), 6);
    edge(&mut pts, &mut j, (98.0, 98.0), (16.0, 99.0), 12);
    edge(&mut pts, &mut j, (16.0, 99.0), (1.0, 66.0), 4);
    pts.extend([(1.0, 52.0), (9.0, 52.0)]);
    for i in 0..=14 {
        let a = PI + f64::from(i) / 14.0 * PI * 2.0;
        let k = 1.0 + j(0.25);
        pts.push((14.0 + a.cos() * 5.0 * k, 50.0 + a.sin() * 14.0 * k));
    }
    pts.extend([(9.0, 49.4), (1.0, 49.4)]);
    edge(&mut pts, &mut j, (1.0, 34.0), (16.0, 1.0), 4);
    pct(&pts)
}

/// A ground piece's box in per cent of its section: inline start, block start, inline size, block size.
pub type GroundBox = [f64; 4];

/// `groundQuad`: the four overlapping pieces of a section's ground.
pub fn ground_quad(seed: u32) -> [GroundBox; 4] {
    let mut r = rng(seed);
    let mut u = move |a: f64, b: f64| a + r.next() * (b - a);
    let r1 = |n: f64| js_round(n * 10.0) / 10.0;
    let pair = |u: &mut dyn FnMut(f64, f64) -> f64, y0: f64, y1: f64, h0: f64, h1: f64| {
        let sx = u(-17.0, -5.0);
        let sw = u(60.0, 80.0);
        let end = u(103.0, 117.0);
        let ew = u(58.0, 78.0).max(end - (sx + sw - 12.0));
        ([r1(sx), r1(y0), r1(sw), r1(h0)], [r1(end - ew), r1(y1), r1(ew), r1(h1)])
    };
    let top_s = u(0.3, 1.6);
    let top_e = u(0.3, 2.4);
    let h_s = u(50.0, 62.0);
    let h_e = u(40.0, 54.0);
    let (a, b) = pair(&mut u, top_s, top_e, h_s, h_e);
    let y_s = top_s + h_s - u(10.0, 20.0);
    let y_e = top_e + h_e - u(8.0, 18.0);
    let low_s = u(97.0, 99.4) - y_s;
    let low_e = u(97.0, 99.4) - y_e;
    let (c, d) = pair(&mut u, y_s, y_e, low_s, low_e);
    [a, d, b, c]
}

/// `groundTilt`: between `lo` and `hi` degrees either way.
pub fn ground_tilt(seed: u32, lo: f64, hi: f64) -> f64 {
    let mut r = rng(seed);
    let m = lo + r.next() * (hi - lo);
    js_round(if r.next() < 0.5 { -m } else { m } * 10.0) / 10.0
}

/// `groundStackPlace`: a piece's width, hang, share of height and tilt on a narrow screen.
pub fn ground_stack_place(seed: u32) -> (f64, f64, f64, f64) {
    let mut r = rng(seed * 7 + 3);
    let w = 106.0 + r.next() * 22.0;
    let x = -3.0 - r.next() * (w - 106.0);
    let grow = js_round((0.8 + r.next() * 0.45) * 100.0) / 100.0;
    (js_round(w), js_round(x * 10.0) / 10.0, grow, ground_tilt(seed + 900, 1.8, 3.4))
}
