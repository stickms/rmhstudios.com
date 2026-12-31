//! `lib/neon-driftway/camera.ts`: where the driver looks. From a motion sensor it is the device's rotation with its
//! first heading taken as "ahead"; without one, ahead with a little lean into the steering. Rotations are quaternions,
//! multiplied as three.js does.

const DEG: f64 = std::f64::consts::PI / 180.0;
const PITCH_LIMIT: f64 = 1.15;
const SMOOTHING: f64 = 0.055;
const STEER_LEAN: f64 = 0.09;

/// A reading of the motion sensor, in degrees.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sample {
    pub alpha: f64,
    pub beta: f64,
    pub gamma: f64,
    pub screen_angle: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quat {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub w: f64,
}

impl Default for Quat {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl Quat {
    pub const IDENTITY: Self = Self { x: 0.0, y: 0.0, z: 0.0, w: 1.0 };

    pub fn axis(axis: [f64; 3], angle: f64) -> Self {
        let (s, c) = (angle / 2.0).sin_cos();
        Self { x: axis[0] * s, y: axis[1] * s, z: axis[2] * s, w: c }
    }

    /// `Euler(x, y, z, 'YXZ')`.
    fn yxz(x: f64, y: f64, z: f64) -> Self {
        let (s1, c1) = (x / 2.0).sin_cos();
        let (s2, c2) = (y / 2.0).sin_cos();
        let (s3, c3) = (z / 2.0).sin_cos();
        Self {
            x: s1 * c2 * c3 + c1 * s2 * s3,
            y: c1 * s2 * c3 - s1 * c2 * s3,
            z: c1 * c2 * s3 - s1 * s2 * c3,
            w: c1 * c2 * c3 + s1 * s2 * s3,
        }
    }

    /// `a.multiply(b)`.
    pub fn times(self, b: Self) -> Self {
        let a = self;
        Self {
            x: a.x * b.w + a.w * b.x + a.y * b.z - a.z * b.y,
            y: a.y * b.w + a.w * b.y + a.z * b.x - a.x * b.z,
            z: a.z * b.w + a.w * b.z + a.x * b.y - a.y * b.x,
            w: a.w * b.w - a.x * b.x - a.y * b.y - a.z * b.z,
        }
    }

    pub fn apply(self, v: [f64; 3]) -> [f64; 3] {
        let Self { x, y, z, w } = self;
        let t = [2.0 * (y * v[2] - z * v[1]), 2.0 * (z * v[0] - x * v[2]), 2.0 * (x * v[1] - y * v[0])];
        [
            v[0] + w * t[0] + y * t[2] - z * t[1],
            v[1] + w * t[1] + z * t[0] - x * t[2],
            v[2] + w * t[2] + x * t[1] - y * t[0],
        ]
    }

    fn slerp(&mut self, to: Self, t: f64) {
        if t <= 0.0 {
            return;
        }
        if t >= 1.0 {
            *self = to;
            return;
        }
        let a = *self;
        let mut b = to;
        let mut cos = a.x * b.x + a.y * b.y + a.z * b.z + a.w * b.w;
        if cos < 0.0 {
            b = Self { x: -b.x, y: -b.y, z: -b.z, w: -b.w };
            cos = -cos;
        }
        let (mut from, mut into) = (1.0 - t, t);
        if cos < 0.9995 {
            let angle = cos.acos();
            let sin = angle.sin();
            from = (from * angle).sin() / sin;
            into = (into * angle).sin() / sin;
        }
        let q = Self {
            x: a.x * from + b.x * into,
            y: a.y * from + b.y * into,
            z: a.z * from + b.z * into,
            w: a.w * from + b.w * into,
        };
        let length = (q.x * q.x + q.y * q.y + q.z * q.z + q.w * q.w).sqrt();
        *self = Self { x: q.x / length, y: q.y / length, z: q.z / length, w: q.w / length };
    }
}

/// Device orientation as a world rotation.
pub fn device(sample: &Sample) -> Quat {
    let q = Quat::yxz(sample.beta * DEG, sample.alpha * DEG, -sample.gamma * DEG);
    let screen = Quat { x: -std::f64::consts::FRAC_1_SQRT_2, y: 0.0, z: 0.0, w: std::f64::consts::FRAC_1_SQRT_2 };
    q.times(screen).times(Quat::axis([0.0, 0.0, 1.0], -sample.screen_angle * DEG))
}

/// Yaw about world up, from where the rotation sends "forward".
pub fn yaw_of(q: Quat) -> f64 {
    let v = q.apply([0.0, 0.0, -1.0]);
    if v[0].abs() < 1e-6 && v[2].abs() < 1e-6 {
        return 0.0;
    }
    (-v[0]).atan2(-v[2])
}

fn clamp_pitch(q: Quat) -> Quat {
    let pitch = q.apply([0.0, 0.0, -1.0])[1].clamp(-1.0, 1.0).asin();
    if pitch.abs() <= PITCH_LIMIT {
        return q;
    }
    let excess = pitch - pitch.signum() * PITCH_LIMIT;
    let right = q.apply([1.0, 0.0, 0.0]);
    Quat::axis(right, -excess).times(q)
}

/// `LookController`.
#[derive(Clone, Debug, Default)]
pub struct Look {
    pub quat: Quat,
    correction: Quat,
    calibrated: bool,
    /// The last update came from the sensor.
    pub live: bool,
}

impl Look {
    /// The next sample's heading becomes "ahead".
    pub fn recenter(&mut self) {
        self.calibrated = false;
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Positive is a look to the left. Zero without a sensor.
    pub fn head_yaw(&self) -> f64 {
        if self.live { yaw_of(self.quat) } else { 0.0 }
    }

    pub fn update(&mut self, dt: f64, sample: Option<&Sample>, steer_norm: f64) {
        let target = if let Some(sample) = sample {
            let mut target = device(sample);
            if !self.calibrated {
                self.correction = Quat::axis([0.0, 1.0, 0.0], -yaw_of(target));
                self.calibrated = true;
                self.quat = clamp_pitch(self.correction.times(target));
                self.live = true;
                return;
            }
            target = clamp_pitch(self.correction.times(target));
            self.live = true;
            target
        } else {
            self.live = false;
            Quat::axis([0.0, 1.0, 0.0], -steer_norm * STEER_LEAN)
                .times(Quat::axis([0.0, 0.0, 1.0], steer_norm * STEER_LEAN * 0.35))
        };
        let alpha = 1.0 - (-dt / SMOOTHING).exp();
        self.quat.slerp(target, alpha.min(1.0));
    }
}

/// Head yaw as the steering axis of a viewer: nothing near ahead, full lock at half a radian.
pub fn head_steer(yaw: f64) -> f64 {
    const DEADZONE: f64 = 0.10;
    const FULL: f64 = 0.5;
    let magnitude = (yaw.abs() - DEADZONE) / (FULL - DEADZONE);
    if magnitude <= 0.0 { 0.0 } else { -yaw.signum() * magnitude.min(1.0) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_reading_is_ahead_and_a_turn_to_the_left_is_positive() {
        let mut look = Look::default();
        let mut sample = Sample { alpha: 40.0, beta: 90.0, gamma: 0.0, screen_angle: 0.0 };
        look.update(0.016, Some(&sample), 0.0);
        assert!(look.head_yaw().abs() < 1e-9);
        sample.alpha = 60.0;
        for _ in 0..200 {
            look.update(0.016, Some(&sample), 0.0);
        }
        assert!((look.head_yaw() - 20.0 * DEG).abs() < 1e-6, "{}", look.head_yaw());
        assert!(head_steer(look.head_yaw()) < 0.0);
    }
}
