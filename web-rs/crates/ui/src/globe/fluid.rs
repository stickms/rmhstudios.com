//! The springs, throws and ripple of `lib/fluid.ts` that the globe uses.

use std::collections::VecDeque;

use super::math::{cos, exp, ln, sin};

/// UIKit's normal deceleration, per millisecond.
pub const DECELERATION: f64 = 0.998;

/// How much further a velocity (per second) would carry a thing.
pub fn project_distance(velocity: f64, rate: f64) -> f64 {
    if !velocity.is_finite() || velocity == 0.0 {
        return 0.0;
    }
    let r = rate.clamp(0.0, 0.99999);
    (velocity / 1000.0) * (r / (1.0 - r))
}

/// `DECELERATION` to the power of `ms`.
pub fn decay(ms: f64) -> f64 {
    exp(ms * ln(DECELERATION))
}

#[derive(Clone, Copy)]
pub struct Spring {
    pub stiffness: f64,
    pub damping: f64,
    pub mass: f64,
}

/// A spring by how long a turn of it lasts and how much it bounces (under 1).
pub fn spring(duration: f64, bounce: f64, mass: f64) -> Spring {
    let omega = 2.0 * std::f64::consts::PI / duration.max(0.02);
    let zeta = 1.0 - bounce;
    Spring { stiffness: omega * omega * mass, damping: 2.0 * zeta * omega * mass, mass }
}

/// `(value, velocity)` after `dt` seconds toward `target`. The globe's springs are all under-damped, so this has no
/// other case.
pub fn spring_step(value: f64, velocity: f64, target: f64, s: Spring, dt: f64) -> (f64, f64) {
    if dt <= 0.0 {
        return (value, velocity);
    }
    let t = dt.min(0.064);
    let omega = (s.stiffness / s.mass).sqrt();
    let zeta = s.damping / (2.0 * (s.stiffness * s.mass).sqrt());
    let x0 = value - target;
    let wd = omega * (1.0 - zeta * zeta).sqrt();
    let e = exp(-zeta * omega * t);
    let c2 = (velocity + zeta * omega * x0) / wd;
    let (cos, sin) = (cos(wd * t), sin(wd * t));
    let x = e * (x0 * cos + c2 * sin);
    let v = e * ((c2 * wd - zeta * omega * x0) * cos - (x0 * wd + zeta * omega * c2) * sin);
    (target + x, v)
}

/// A position's last moments, for its velocity (per second).
#[derive(Default)]
pub struct VelocityTracker {
    samples: VecDeque<(f64, f64)>,
}

impl VelocityTracker {
    pub fn add(&mut self, position: f64, time: f64) {
        self.samples.push_back((position, time));
        while self.samples.len() > 2 && self.samples[0].1 < time - 100.0 {
            self.samples.pop_front();
        }
    }

    pub fn get(&self) -> f64 {
        match (self.samples.front(), self.samples.back()) {
            (Some(&(p0, t0)), Some(&(p1, t1))) if self.samples.len() >= 2 && t1 > t0 => (p1 - p0) / (t1 - t0) * 1000.0,
            _ => 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.samples.clear();
    }
}

pub fn smoothstep(a: f64, b: f64, v: f64) -> f64 {
    if b == a {
        return if v >= b { 1.0 } else { 0.0 };
    }
    let t = ((v - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub const RIPPLE_SPEED: f64 = 3.4;
pub const RIPPLE_WIDTH: f64 = 0.34;
pub const RIPPLE_AMPLITUDE: f64 = 0.055;
pub const RIPPLE_LIFE: f64 = 1.15;

/// The height of a ripple `age` seconds old, `distance` radians from where it began.
pub fn ripple_wave(age: f64, distance: f64) -> f64 {
    if age.is_nan() || age < 0.0 || age >= RIPPLE_LIFE || !distance.is_finite() {
        return 0.0;
    }
    let q = (distance - RIPPLE_SPEED * age) / RIPPLE_WIDTH;
    if !(-4.0..=4.0).contains(&q) {
        return 0.0;
    }
    let decay = 1.0 - age / RIPPLE_LIFE;
    RIPPLE_AMPLITUDE * (1.0 - q * q) * exp(-0.5 * q * q) * decay * decay
}

/// The point of the unit sphere drawn at (x, y) under a perspective, or none off the ball.
pub fn unproject_sphere(x: f64, y: f64, perspective: f64) -> Option<[f64; 3]> {
    let r2 = x * x + y * y;
    if r2.is_nan() || r2 > 1.0 || !perspective.is_finite() {
        return None;
    }
    let mut z = (1.0 - r2).sqrt();
    let (mut px, mut py) = (x, y);
    for _ in 0..8 {
        let k = perspective / (perspective - z * 0.5);
        px = x / k;
        py = y / k;
        let planar = px * px + py * py;
        if planar >= 1.0 {
            return None;
        }
        z = (1.0 - planar).sqrt();
    }
    Some([px, py, z])
}
