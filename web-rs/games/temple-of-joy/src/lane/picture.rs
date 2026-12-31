//! The nave and the lane as flat shapes, far to near: a perspective projection of our own, and the painter's order.
//! The same scene `BowlLane.tsx` builds in three.js, its gold lamps a colour multiplied over each face. One difference: its camera looks
//! down +z and so shows +x on the left, against its own slider, aim line and rack. Here the bowler's right is right.

use std::f64::consts::{PI, TAU};

use super::alley::Lane;
use super::geometry::{DECK_DEPTH, GUTTER_DROP, GUTTER_WIDTH, LANE_LENGTH, LANE_WIDTH, PIN_HEIGHT, PIN_RADIUS};
use super::sim::{Body, Shape as Solid};
use super::vec::V;

const AISLE_HALF: f64 = 3.0;
const BAY: f64 = 3.4;
const COLUMN_HEIGHT: f64 = 5.2;
const NEAR: f64 = 0.1;
/// The vertical field of view, degrees.
const FOV: f64 = 30.0;

/// A colour of the temple: `--toj-ground-deep`, `--toj-gold-wash`, `--toj-rule-strong`, `--toj-surface`, `--toj-gold`,
/// `--toj-gold-bright`, black for shade, and the light that three.js's lamps leave on a floor and on stone, which is
/// multiplied over what is there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Paint {
    Ground,
    Board,
    Gutter,
    Pin,
    Gold,
    Bright,
    Shade,
    Warm,
    Stone,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    Fill { points: Vec<(f64, f64)>, paint: Paint, alpha: f64 },
    Stroke { points: Vec<(f64, f64)>, paint: Paint, alpha: f64, width: f64 },
    Disc { at: (f64, f64), radius: f64, paint: Paint, alpha: f64 },
}

struct Eye {
    at: V,
    right: V,
    up: V,
    ahead: V,
    focal: f64,
    centre: (f64, f64),
    out: Vec<Shape>,
}

impl Eye {
    /// In the camera's own measure: right, up, ahead.
    fn see(&self, p: V) -> V {
        let d = p - self.at;
        V(d.dot(self.right), d.dot(self.up), d.dot(self.ahead))
    }

    /// Pixels, and pixels for a metre there.
    fn put(&self, seen: V) -> ((f64, f64), f64) {
        let scale = self.focal / seen.2.max(NEAR);
        ((self.centre.0 + seen.0 * scale, self.centre.1 - seen.1 * scale), scale)
    }

    /// A polygon of the world, cut off where it passes the eye.
    fn outline(&self, corners: &[V]) -> Vec<(f64, f64)> {
        let seen: Vec<V> = corners.iter().map(|p| self.see(*p)).collect();
        let mut points = Vec::with_capacity(seen.len() + 1);
        for (i, a) in seen.iter().enumerate() {
            let b = seen[(i + 1) % seen.len()];
            if a.2 >= NEAR {
                points.push(self.put(*a).0);
            }
            if (a.2 >= NEAR) != (b.2 >= NEAR) {
                points.push(self.put(*a + (b - *a) * ((NEAR - a.2) / (b.2 - a.2))).0);
            }
        }
        points
    }

    fn fill(&mut self, corners: &[V], paint: Paint, shade: f64) {
        let points = self.outline(corners);
        if points.len() < 3 {
            return;
        }
        if shade > 0.0 {
            self.out.push(Shape::Fill { points: points.clone(), paint, alpha: 1.0 });
            self.out.push(Shape::Fill { points, paint: Paint::Shade, alpha: shade });
        } else {
            self.out.push(Shape::Fill { points, paint, alpha: 1.0 });
        }
    }

    fn line(&mut self, path: &[V], paint: Paint, alpha: f64, width: f64) {
        let mut points = Vec::with_capacity(path.len());
        for p in path {
            let seen = self.see(*p);
            if seen.2 >= NEAR {
                points.push(self.put(seen).0);
            }
        }
        if points.len() > 1 {
            self.out.push(Shape::Stroke { points, paint, alpha, width });
        }
    }

    fn disc(&mut self, p: V, radius: f64, paint: Paint, alpha: f64) {
        let seen = self.see(p);
        if seen.2 >= NEAR {
            let (at, scale) = self.put(seen);
            self.out.push(Shape::Disc { at, radius: radius * scale, paint, alpha });
        }
    }

    /// A face under the lamps: `light` is `Warm` or `Stone`, as strong as `how`.
    fn lit(&mut self, corners: &[V], paint: Paint, light: Paint, how: f64) {
        let points = self.outline(corners);
        if points.len() > 2 {
            self.out.push(Shape::Fill { points: points.clone(), paint, alpha: 1.0 });
            self.out.push(Shape::Fill { points, paint: light, alpha: how });
        }
    }

    /// The outline round two rings of points: one band of a turned shape, however it lies.
    fn band(&mut self, rings: &[V], paint: Paint, shade: f64) {
        let seen: Vec<V> = rings.iter().map(|p| self.see(*p)).collect();
        if seen.iter().any(|p| p.2 < NEAR) {
            return;
        }
        let points = hull(seen.into_iter().map(|p| self.put(p).0).collect());
        self.out.push(Shape::Fill { points: points.clone(), paint, alpha: 1.0 });
        if shade > 0.0 {
            self.out.push(Shape::Fill { points, paint: Paint::Shade, alpha: shade });
        }
    }
}

/// The convex outline of a few points (Andrew's chain).
fn hull(mut points: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    for i in 1..points.len() {
        let mut at = i;
        while at > 0 && points[at - 1] > points[at] {
            points.swap(at - 1, at);
            at -= 1;
        }
    }
    let turns = |o: (f64, f64), a: (f64, f64), b: (f64, f64)| (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0);
    let mut out: Vec<(f64, f64)> = Vec::with_capacity(points.len());
    for pass in 0..2 {
        let start = out.len();
        for i in 0..points.len() {
            let p = points[if pass == 0 { i } else { points.len() - 1 - i }];
            while out.len() >= start + 2 && turns(out[out.len() - 2], out[out.len() - 1], p) <= 0.0 {
                out.pop();
            }
            out.push(p);
        }
        out.pop();
    }
    out
}

/// A flat quad across x and z at height `y`.
fn flat(x0: f64, x1: f64, y: f64, z0: f64, z1: f64) -> [V; 4] {
    [V(x0, y, z0), V(x1, y, z0), V(x1, y, z1), V(x0, y, z1)]
}

/// An upright quad facing down the nave.
fn wall(x0: f64, x1: f64, y0: f64, y1: f64, z: f64) -> [V; 4] {
    [V(x0, y0, z), V(x1, y0, z), V(x1, y1, z), V(x0, y1, z)]
}

fn circle(centre: V, a: V, b: V, radius: f64, sides: usize) -> Vec<V> {
    (0..sides)
        .map(|i| {
            let t = i as f64 / sides as f64 * TAU;
            centre + a * (t.cos() * radius) + b * (t.sin() * radius)
        })
        .collect()
}

const X: V = V(1.0, 0.0, 0.0);
const Y: V = V(0.0, 1.0, 0.0);
const Z: V = V(0.0, 0.0, 1.0);

impl Lane {
    /// What stands on a canvas of `width` × `height`, in painting order.
    pub fn picture(&self, width: f64, height: f64) -> Vec<Shape> {
        let ahead = (self.look - self.camera).unit_or(Z);
        let right = ahead.cross(Y).unit_or(X) * -1.0;
        let mut eye = Eye {
            at: self.camera,
            right,
            up: ahead.cross(right),
            ahead,
            focal: height / 2.0 / (FOV.to_radians() / 2.0).tan(),
            centre: (width / 2.0, height / 2.0),
            out: Vec::with_capacity(400),
        };
        let all = vec![(0.0, 0.0), (width, 0.0), (width, height), (0.0, height)];
        eye.out.push(Shape::Fill { points: all, paint: Paint::Ground, alpha: 1.0 });
        nave(&mut eye);
        lane(&mut eye);
        // What moves, the furthest first.
        let mut bodies: Vec<(f64, &Body)> =
            self.world.bodies.iter().flatten().map(|body| (eye.see(body.at).2, body)).collect();
        for i in 1..bodies.len() {
            let mut at = i;
            while at > 0 && bodies[at - 1].0 < bodies[at].0 {
                bodies.swap(at - 1, at);
                at -= 1;
            }
        }
        for (_, body) in &bodies {
            let floor = if body.at.0.abs() < LANE_WIDTH / 2.0 { 0.002 } else { -GUTTER_DROP + 0.002 };
            let spread = if matches!(body.shape, Solid::Ball(_)) { self.radius } else { PIN_RADIUS * 1.2 };
            let shadow = circle(V(body.at.0, floor, body.at.2), X, Z, spread, 12);
            let points = eye.outline(&shadow);
            if points.len() > 2 {
                eye.out.push(Shape::Fill { points, paint: Paint::Shade, alpha: 0.18 });
            }
        }
        for (_, body) in bodies {
            match body.shape {
                Solid::Ball(radius) => ball(&mut eye, body, radius),
                Solid::Cylinder { .. } => pin(&mut eye, body),
            }
        }
        eye.out
    }
}

fn nave(eye: &mut Eye) {
    let far = LANE_LENGTH * 0.4 + LANE_LENGTH * 1.2;
    let near = LANE_LENGTH * 0.4 - LANE_LENGTH * 1.2;
    let end = LANE_LENGTH + DECK_DEPTH + 0.72;
    eye.lit(&flat(-13.0, 13.0, COLUMN_HEIGHT + 1.6, near, far), Paint::Gutter, Paint::Stone, 1.0);
    eye.lit(&flat(-13.0, 13.0, -0.42, near, far), Paint::Ground, Paint::Warm, 1.0);
    // The apse: its wall, the rose window and two lancets.
    eye.lit(&wall(-8.0, 8.0, -0.8, 5.6, end), Paint::Gutter, Paint::Stone, 1.0);
    let glass = end - 0.08;
    let rose = V(0.0, 3.6, glass);
    eye.fill(&circle(rose, X, Y, 1.15, 28), Paint::Bright, 0.0);
    let mut ring = circle(rose, X, Y, 1.15, 28);
    ring.push(rose + X * 1.15);
    let width = 0.14 * eye.put(eye.see(rose)).1;
    eye.line(&ring, Paint::Pin, 1.0, width);
    for i in 0..8 {
        let a = f64::from(i) / 8.0 * TAU;
        let at = rose + V(a.cos() * 0.62, a.sin() * 0.62, -0.02);
        eye.fill(&circle(at, X, Y, 0.24, 14), if i % 2 == 1 { Paint::Gold } else { Paint::Board }, 0.0);
    }
    for x in [-2.6, 2.6] {
        eye.fill(&wall(x - 0.35, x + 0.35, 0.9, 3.3, glass), Paint::Gold, 0.0);
    }
    // The colonnade and its arches, from the far bay to the near one.
    let mut bays = 0;
    while -0.6 + f64::from(bays) * BAY < LANE_LENGTH + DECK_DEPTH {
        bays += 1;
    }
    for bay in (0..bays).rev() {
        let z = -0.6 + f64::from(bay) * BAY;
        for side in [-1.0, 1.0] {
            let foot = V(side * AISLE_HALF, -0.42, z);
            if bay + 1 < bays {
                let arch: Vec<V> = (0..=12)
                    .map(|i| {
                        let t = f64::from(i) / 12.0 * PI;
                        V(foot.0, COLUMN_HEIGHT - 0.42 + t.sin() * BAY / 2.0, z + BAY / 2.0 - t.cos() * BAY / 2.0)
                    })
                    .collect();
                let width = 0.2 * eye.put(eye.see(arch[6])).1;
                eye.line(&arch, Paint::Pin, 1.0, width.min(40.0));
                eye.line(&arch, Paint::Stone, 1.0, width.min(40.0));
            }
            column(eye, foot, side);
        }
    }
}

/// The column's profile as radius and height, with a candle on it.
fn column(eye: &mut Eye, foot: V, side: f64) {
    let h = COLUMN_HEIGHT;
    let profile = [
        (0.42, 0.0),
        (0.42, 0.16),
        (0.3, 0.3),
        (0.28, h * 0.2),
        (0.3, h * 0.45),
        (0.26, h * 0.86),
        (0.36, h * 0.93),
        (0.4, h),
    ];
    // Turned to the eye, so its edges are its silhouette.
    let to = V(eye.at.0 - foot.0, 0.0, eye.at.2 - foot.2).unit_or(Z);
    let across = Y.cross(to);
    for (part, how) in [(-1.0, 0.85), (0.0, 1.0)] {
        let mut corners = Vec::with_capacity(16);
        for (r, y) in profile {
            corners.push(foot + Y * y + across * (r * part));
        }
        for (r, y) in profile.iter().rev() {
            corners.push(foot + Y * *y + across * (r * (part + 1.0)));
        }
        eye.lit(&corners, Paint::Pin, Paint::Stone, how);
    }
    let candle = foot + V(side * -0.34, 1.15, 0.0);
    let width = (0.1 * eye.put(eye.see(candle)).1).min(30.0);
    eye.line(&[candle - Y * 0.17, candle + Y * 0.17], Paint::Pin, 1.0, width);
    eye.line(&[candle - Y * 0.17, candle + Y * 0.17], Paint::Stone, 0.8, width);
    eye.disc(candle + Y * 0.25, 0.075, Paint::Bright, 1.0);
}

fn lane(eye: &mut Eye) {
    let (near, far) = (-1.0, LANE_LENGTH + DECK_DEPTH + 1.0);
    let half = LANE_WIDTH / 2.0;
    let edge = half + GUTTER_WIDTH;
    let top = GUTTER_DROP + 0.09;
    for side in [-1.0, 1.0] {
        eye.lit(&flat(side * half, side * edge, -GUTTER_DROP, near, far), Paint::Gutter, Paint::Stone, 0.8);
        // The kerb: its inner face and its top.
        let face = [
            V(side * edge, -GUTTER_DROP, near),
            V(side * edge, top, near),
            V(side * edge, top, far),
            V(side * edge, -GUTTER_DROP, far),
        ];
        eye.lit(&face, Paint::Board, Paint::Stone, 0.8);
        eye.lit(&flat(side * edge, side * (edge + 0.08), top, near, far), Paint::Board, Paint::Warm, 0.6);
    }
    eye.fill(&flat(-half, half, 0.0, near, far), Paint::Board, 0.0);
    // The lamp behind the pit shines along the middle of the boards, and less toward their edges.
    let strip = half / 5.0;
    for (from, how) in [(2.0, 0.35), (3.0, 0.65), (4.0, 1.0)] {
        for side in [-1.0, 1.0] {
            let x = [side * strip * from, side * strip * (from + 1.0)];
            let points = eye.outline(&flat(x[0], x[1], 0.001, near, far));
            if points.len() > 2 {
                eye.out.push(Shape::Fill { points, paint: Paint::Warm, alpha: how });
            }
        }
    }
    let middle = eye.outline(&flat(-strip * 2.0, strip * 2.0, 0.001, near, far));
    if middle.len() > 2 {
        eye.out.push(Shape::Fill { points: middle, paint: Paint::Bright, alpha: 0.18 });
    }
    // The boards' edges, so the lane is told from the nave in every theme.
    for x in [-half, half] {
        eye.line(&[V(x, 0.0, 0.0), V(x, 0.0, far)], Paint::Gutter, 1.0, 1.0);
    }
    // The foul line and the seven arrows.
    eye.fill(&flat(-half, half, 0.002, -0.025, 0.025), Paint::Gold, 0.0);
    for i in -3_i32..=3 {
        let at = V(f64::from(i) * 0.1334, 0.002, 4.57 + f64::from(i.abs()) * 0.42);
        let arrow = [at + Z * 0.08, at + V(0.039, 0.0, -0.04), at + V(-0.039, 0.0, -0.04)];
        let points = eye.outline(&arrow);
        if points.len() > 2 {
            let (paint, alpha) = if i == 0 { (Paint::Gold, 0.95) } else { (Paint::Gutter, 0.7) };
            eye.out.push(Shape::Fill { points, paint, alpha });
        }
    }
}

/// A pin from its profile, the end further off first.
fn pin(eye: &mut Eye, body: &Body) {
    let (r, h) = (PIN_RADIUS, PIN_HEIGHT);
    let profile = [
        (0.62, 0.0),
        (0.78, 0.06),
        (1.0, 0.24),
        (0.92, 0.42),
        (0.6, 0.58),
        (0.45, 0.7),
        (0.5, 0.84),
        (0.42, 0.94),
        (0.1, 1.0),
    ];
    let (axis, a, b) = (body.turn.turn(Y), body.turn.turn(X), body.turn.turn(Z));
    let ring = |radius: f64, y: f64| circle(body.at + axis * y, a, b, radius, 10);
    let upward = eye.see(body.at + axis).2 < eye.see(body.at).2;
    for step in 0..profile.len() - 1 {
        let i = if upward { step } else { profile.len() - 2 - step };
        let (low, high) = (profile[i], profile[i + 1]);
        let mut rings = ring(r * low.0, h * (low.1 - 0.5));
        rings.extend(ring(r * high.0, h * (high.1 - 0.5)));
        eye.band(&rings, Paint::Pin, 0.04 * ((i % 3) as f64));
        // The two collars, in the neck's band.
        if i == 4 {
            for offset in [0.62, 0.69] {
                let mut collar = ring(r * 0.56, h * (offset - 0.5 - 0.018));
                collar.extend(ring(r * 0.53, h * (offset - 0.5 + 0.018)));
                eye.band(&collar, Paint::Gold, 0.0);
            }
        }
    }
    // The end that shows.
    let (end, radius) = if upward { (h * 0.5, r * 0.1) } else { (-h * 0.5, r * 0.62) };
    let face = body.at + axis * end;
    if (eye.at - face).dot(axis * end) > 0.0 {
        eye.fill(&ring(radius, end), Paint::Pin, 0.15);
    }
}

/// The liquid globe: glass, and the cage of `orbit.ts`, six meridians and seven parallels.
fn ball(eye: &mut Eye, body: &Body, radius: f64) {
    eye.disc(body.at, radius * 0.985, Paint::Bright, 0.42);
    const SAMPLES: usize = 20;
    let deg = PI / 180.0;
    for k in 0..13 {
        let (u, v, lift) = if k < 6 {
            let a = f64::from(k) * 30.0 * deg;
            (V(a.cos(), 0.0, -a.sin()), Y, 0.0)
        } else {
            let a = f64::from((k - 9) * 20) * deg;
            (X * a.cos(), Z * a.cos(), -a.sin())
        };
        let points: Vec<V> = (0..=SAMPLES)
            .map(|i| {
                let t = i as f64 / SAMPLES as f64 * TAU;
                body.at + body.turn.turn(u * t.cos() + v * t.sin() + Y * lift) * radius
            })
            .collect();
        eye.line(&points, Paint::Gold, 0.85, 1.0);
    }
}
