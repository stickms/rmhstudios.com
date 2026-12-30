//! The space every page stands in (docs/design/epoch.md): a sphere of four dimensions whose surface is made of circles,
//! every two of them linked (the Hopf fibration). A page is one look at it: turned in four dimensions, seen from the far
//! pole, tilted, and drawn as ellipses. `lib/planet/space/fibres.ts` works out the same ones to turn the space from
//! one page to the next; `fibres.json` holds both to the same numbers.

use std::f64::consts::{FRAC_PI_2, TAU};
use std::fmt::Write;

/// Where a page looks from: the numbers of `VIEW` in `lib/planet/space/fibres.ts`, in that order.
pub type View = [f64; 12];

const FAMILY: [usize; 2] = [32, 16];
/// A circle that goes by the eye is as large as you like.
const MOST: f64 = 3200.0;

pub struct Fibre {
    pub family: usize,
    /// One in four is a ribbon, the others are threads.
    pub ribbon: bool,
    /// x, y, its two radii, its turn, and how near it is.
    pub parts: [f64; 6],
}

fn turn(a: f64, b: f64, (sin, cos): (f64, f64)) -> (f64, f64) {
    (cos * a - sin * b, sin * a + cos * b)
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn ellipses(view: &View) -> Vec<Fibre> {
    let [outer, inner, xw, yw, zw, tilt, yaw, size, cx, cy, span, phase] = *view;
    let turns = [xw, yw, zw].map(f64::sin_cos);
    let mut out = Vec::with_capacity(48);
    for (family, many) in FAMILY.into_iter().enumerate() {
        let (sl, cl) = ([outer, inner][family] / 2.0).sin_cos();
        for i in 0..many {
            let around = ((phase + span * i as f64 / many as f64) % 1.0) * TAU;
            // Three points of the circle, turned in four dimensions, seen from the far pole, then tilted.
            let [a, b, c] = [0.0, 2.1, 4.2].map(|t: f64| {
                let (mut x, mut y, mut z) = (cl * (t + around).cos(), cl * (t + around).sin(), sl * t.cos());
                let mut w = sl * t.sin();
                (x, w) = turn(x, w, turns[0]);
                (y, w) = turn(y, w, turns[1]);
                (z, w) = turn(z, w, turns[2]);
                let d = 1.0 / (1.0 - w).max(1e-6);
                (x, y, z) = (x * d, y * d, z * d);
                (y, z) = turn(y, z, tilt.sin_cos());
                (z, x) = turn(z, x, yaw.sin_cos());
                [x, y, z]
            });
            // The circle through them.
            let (u, v) = ([0, 1, 2].map(|k| b[k] - a[k]), [0, 1, 2].map(|k| c[k] - a[k]));
            let n = cross(u, v);
            let nn = dot(n, n);
            if nn < 1e-12 {
                continue;
            }
            let (f, g) = (cross(n, u), cross(v, n));
            let m = [0, 1, 2].map(|k| (dot(v, v) * f[k] + dot(u, u) * g[k]) / (2.0 * nn));
            let r = dot(m, m).sqrt() * size;
            if r > MOST {
                continue;
            }
            let near = (0.5 + (a[2] + m[2]) * 0.35).clamp(0.0, 1.0);
            out.push(Fibre {
                family,
                ribbon: i % 4 == 0,
                parts: [
                    cx + (a[0] + m[0]) * size,
                    cy - (a[1] + m[1]) * size,
                    r,
                    (r * n[2].abs() / nn.sqrt()).max(1.0).min(r),
                    -(n[1].atan2(n[0]) + FRAC_PI_2),
                    near,
                ],
            });
        }
    }
    out
}

/// How far from its middle a sheet is drawn, in the units of a page of 1600 by 1000 (`DISC` in drawing.ts).
const DISC: i32 = 700;

/// The view as a drawing about its own middle, in three sheets the stylesheet turns against each other: the ribbons, and
/// the threads of either family. `name` keeps the marks of two drawings in one document apart.
pub fn draw(name: &str, view: &View) -> String {
    let mut view = *view;
    (view[8], view[9]) = (0.0, 0.0);
    let fibres = ellipses(&view);
    let group = |out: &mut String, family, ribbon| {
        for fibre in fibres.iter().filter(|f| f.ribbon == ribbon && f.family == family) {
            let [x, y, rx, ry, a, near] = fibre.parts;
            let wide = match (ribbon, fibre.family) {
                (true, 0) => 16.0 + 56.0 * near,
                (true, _) => 10.0 + 40.0 * near,
                _ => 1.0 + 3.0 * near,
            };
            // The same as moving an ellipse at 0 0, and shorter.
            let _ = write!(
                out,
                r#"<ellipse rx="{rx:.0}" ry="{ry:.0}" transform="translate({x:.0} {y:.0})rotate({:.1})" stroke-width="{wide:.1}""#,
                a.to_degrees() % 180.0
            );
            // One that is nearly past the window fades before it is let go.
            let far = (MOST - rx) / 1200.0;
            if far < 0.99 {
                let _ = write!(out, r#" opacity="{far:.2}""#);
            }
            out.push_str("/>");
        }
    };
    let mut out = String::from("<div>");
    for n in 0..3 {
        // It melts at its rim, once, as it is painted: nothing the browser puts together again on every frame. What is
        // masked reaches past the sheet on every side, because Chromium leaves a hairline where a mask's own shape ends.
        let _ = write!(
            out,
            r##"<i><svg viewBox="-{DISC} -{DISC} {all} {all}"><radialGradient id="rim-{name}-{n}-g" gradientUnits="userSpaceOnUse" cx="0" cy="0" r="{DISC}"><stop offset=".62" stop-color="#fff"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></radialGradient><mask id="rim-{name}-{n}" maskUnits="userSpaceOnUse" x="-{past}" y="-{past}" width="{wide}" height="{wide}"><circle r="{wide}" fill="url(#rim-{name}-{n}-g)"/></mask><g mask="url(#rim-{name}-{n})">"##,
            all = 2 * DISC,
            past = DISC + 200,
            wide = 2 * (DISC + 200),
        );
        if n == 0 {
            out.push_str(r#"<g class="fr">"#);
            group(&mut out, 0, true);
            out.push_str(r#"</g><g class="fl">"#);
            group(&mut out, 1, true);
            out.push_str("</g>");
        } else {
            group(&mut out, n - 1, false);
        }
        out.push_str("</g></svg></i>");
    }
    out.push_str("</div>");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(serde::Deserialize)]
    struct Kept {
        view: View,
        fibres: Vec<[f64; 6]>,
    }

    #[test]
    fn the_page_and_the_browser_draw_the_same_space() {
        let kept: Vec<Kept> = serde_json::from_str(include_str!("fibres.json")).unwrap();
        for Kept { view, fibres } in kept {
            let mine = ellipses(&view);
            assert_eq!(mine.len(), fibres.len());
            for (mine, theirs) in mine.iter().zip(&fibres) {
                for (a, b) in mine.parts.iter().zip(theirs) {
                    assert!((a - b).abs() < 0.02, "{a} is not {b} in {view:?}");
                }
            }
        }
    }
}
