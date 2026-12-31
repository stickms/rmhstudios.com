//! `lib/temple-of-joy/swing.ts`: was that a throw, and how hard. Samples in, maybe a throw out.

use super::geometry::clamp;

const ARM_THRESHOLD: f64 = 5.5;
const MIN_PEAK: f64 = 7.5;
const FULL_PEAK: f64 = 26.0;
const RELEASE_FRACTION: f64 = 0.55;
const FULL_TWIST: f64 = 260.0;
const MAX_SWING_MS: f64 = 1100.0;
const GRAVITY_RATE: f64 = 1.6;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sample {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub gravity_free: bool,
    pub twist: f64,
    pub t: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Swing {
    pub gx: f64,
    pub gy: f64,
    pub gz: f64,
    pub primed: bool,
    pub swinging: bool,
    pub started_at: f64,
    pub peak: f64,
    pub peak_twist: f64,
    pub last_at: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Throw {
    pub power: f64,
    pub spin: f64,
    pub peak: f64,
}

/// `Math.hypot` of three, summed as V8 sums it.
fn hypot(values: [f64; 3]) -> f64 {
    let max = values.iter().fold(0.0_f64, |m, v| m.max(v.abs()));
    if max == 0.0 {
        return 0.0;
    }
    let (mut sum, mut lost) = (0.0_f64, 0.0_f64);
    for value in values {
        let n = value.abs() / max;
        let summand = n * n - lost;
        let next = sum + summand;
        lost = (next - sum) - summand;
        sum = next;
    }
    sum.sqrt() * max
}

impl Swing {
    pub fn feed(&mut self, sample: &Sample) -> Option<Throw> {
        // Script's `state.lastAt ? …`: zero and NaN are both false.
        let dt = if self.last_at != 0.0 && !self.last_at.is_nan() {
            ((sample.t - self.last_at) / 1000.0).min(0.25)
        } else {
            1.0 / 60.0
        };
        self.last_at = sample.t;

        let (mut x, mut y, mut z) = (sample.x, sample.y, sample.z);
        if !sample.gravity_free {
            if !self.primed {
                (self.gx, self.gy, self.gz) = (x, y, z);
                self.primed = true;
            } else {
                let k = 1.0 - (-GRAVITY_RATE * dt).exp();
                self.gx += (x - self.gx) * k;
                self.gy += (y - self.gy) * k;
                self.gz += (z - self.gz) * k;
            }
            x -= self.gx;
            y -= self.gy;
            z -= self.gz;
        }

        let magnitude = hypot([x, y, z]);
        if !self.swinging {
            if magnitude < ARM_THRESHOLD {
                return None;
            }
            self.swinging = true;
            self.started_at = sample.t;
            self.peak = magnitude;
            self.peak_twist = sample.twist;
            return None;
        }
        if magnitude > self.peak {
            self.peak = magnitude;
            self.peak_twist = sample.twist;
        }
        let spent = sample.t - self.started_at > MAX_SWING_MS;
        let released = magnitude < self.peak * RELEASE_FRACTION;
        if !released && !spent {
            return None;
        }
        let (peak, twist) = (self.peak, self.peak_twist);
        self.reset();
        if peak < MIN_PEAK {
            return None;
        }
        Some(Throw {
            power: clamp((peak - MIN_PEAK) / (FULL_PEAK - MIN_PEAK), 0.0, 1.0),
            spin: clamp(twist / FULL_TWIST, -1.0, 1.0),
            peak,
        })
    }

    /// Forgets a swing in progress and keeps the estimate of gravity.
    pub fn reset(&mut self) {
        self.swinging = false;
        self.peak = 0.0;
        self.peak_twist = 0.0;
    }
}
