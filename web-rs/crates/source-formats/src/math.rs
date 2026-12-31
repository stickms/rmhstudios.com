//! Vector math (core/vec.ts). Source units, Z up, angles in degrees as [pitch, yaw, roll].
//!
//! TypeScript computes in doubles, so everything here is `f64`; map data stored as `f32` widens exactly. To stay equal
//! to the TypeScript tick by tick:
//! - use `libm` (through [`js`]) for sin, cos, atan2 and the like, never the `f64` methods, so that the native server,
//!   the browser and the recorded TypeScript agree;
//! - use [`js`] for `Math.round`, `Math.min`, `Math.max`, `Math.hypot`, `| 0` and `Math.fround`, whose Rust
//!   namesakes differ;
//! - keep the order of the operations: `a * b * c` is not `a * (b * c)`.

use std::ops::{Add, AddAssign, Mul, Neg, Sub, SubAssign};

mod fdlibm;

/// JavaScript's arithmetic where Rust's differs.
pub mod js {
    /// `Math.sin` (V8's is fdlibm's).
    pub fn sin(x: f64) -> f64 {
        super::fdlibm::sin(x)
    }
    /// `Math.cos`.
    pub fn cos(x: f64) -> f64 {
        super::fdlibm::cos(x)
    }
    pub fn tan(x: f64) -> f64 {
        libm::tan(x)
    }
    /// `Math.atan2`. V8's fdlibm takes one side as nothing from a ratio of 2^60, the crate's only from 2^64.
    pub fn atan2(y: f64, x: f64) -> f64 {
        use std::f64::consts::{FRAC_PI_2, PI};
        let exponent = |v: f64| ((v.to_bits() >> 32) & 0x7fff_ffff) as i32;
        if x != 0.0 && y != 0.0 && x.is_finite() && y.is_finite() {
            let k = (exponent(y) - exponent(x)) >> 20;
            if k > 60 {
                return FRAC_PI_2.copysign(y);
            }
            if x < 0.0 && k < -60 {
                return PI.copysign(y);
            }
        }
        libm::atan2(y, x)
    }
    /// `Math.round`: halves go up (-2.5 to -2).
    pub fn round(x: f64) -> f64 {
        let f = x.floor();
        if x - f >= 0.5 { x.ceil() } else { f }
    }
    /// `Math.min`: NaN wins.
    pub fn min(a: f64, b: f64) -> f64 {
        if a.is_nan() || b.is_nan() { f64::NAN } else { a.min(b) }
    }
    /// `Math.max`: NaN wins.
    pub fn max(a: f64, b: f64) -> f64 {
        if a.is_nan() || b.is_nan() { f64::NAN } else { a.max(b) }
    }
    /// `Math.sign`: zero stays zero.
    pub fn sign(x: f64) -> f64 {
        if x > 0.0 {
            1.0
        } else if x < 0.0 {
            -1.0
        } else {
            x
        }
    }
    /// `Math.hypot` as V8 computes it (scaled, compensated sum), which is not libm's `hypot`.
    pub fn hypot(values: &[f64]) -> f64 {
        let mut max = 0.0f64;
        let mut nan = false;
        for v in values {
            nan |= v.is_nan();
            max = max.max(v.abs());
        }
        if max == f64::INFINITY {
            return max;
        }
        if nan {
            return f64::NAN;
        }
        if max == 0.0 {
            return 0.0;
        }
        let (mut sum, mut compensation) = (0.0f64, 0.0f64);
        for v in values {
            let n = v.abs() / max;
            let summand = n * n - compensation;
            let preliminary = sum + summand;
            compensation = (preliminary - sum) - summand;
            sum = preliminary;
        }
        sum.sqrt() * max
    }
    /// `x | 0`.
    pub fn to_int32(x: f64) -> i32 {
        if !x.is_finite() {
            return 0;
        }
        (x.trunc() % 4_294_967_296.0) as i64 as i32
    }
    /// `Math.fround`.
    pub fn fround(x: f64) -> f64 {
        x as f32 as f64
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

/// Euler angles in degrees, Source order: x = pitch, y = yaw, z = roll.
pub type QAngle = Vec3;

pub const fn vec3(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3 { x, y, z }
}

impl Vec3 {
    pub const ZERO: Vec3 = vec3(0.0, 0.0, 0.0);

    pub const fn new(x: f64, y: f64, z: f64) -> Vec3 {
        vec3(x, y, z)
    }
    /// From three stored floats (BSP arrays).
    pub fn from_f32(v: &[f32]) -> Vec3 {
        vec3(v[0] as f64, v[1] as f64, v[2] as f64)
    }
    /// `self + b * s` (VectorMA).
    pub fn ma(self, s: f64, b: Vec3) -> Vec3 {
        vec3(self.x + b.x * s, self.y + b.y * s, self.z + b.z * s)
    }
    pub fn lerp(self, b: Vec3, t: f64) -> Vec3 {
        vec3(self.x + (b.x - self.x) * t, self.y + (b.y - self.y) * t, self.z + (b.z - self.z) * t)
    }
    pub fn dot(self, b: Vec3) -> f64 {
        self.x * b.x + self.y * b.y + self.z * b.z
    }
    pub fn cross(self, b: Vec3) -> Vec3 {
        vec3(self.y * b.z - self.z * b.y, self.z * b.x - self.x * b.z, self.x * b.y - self.y * b.x)
    }
    pub fn length(self) -> f64 {
        self.length_sqr().sqrt()
    }
    pub fn length_2d(self) -> f64 {
        (self.x * self.x + self.y * self.y).sqrt()
    }
    pub fn length_sqr(self) -> f64 {
        self.x * self.x + self.y * self.y + self.z * self.z
    }
    pub fn distance(self, b: Vec3) -> f64 {
        (self - b).length()
    }
    pub fn distance_sqr(self, b: Vec3) -> f64 {
        (self - b).length_sqr()
    }
    /// Normalizes in place and returns the length it had (VectorNormalize).
    pub fn normalize(&mut self) -> f64 {
        let len = self.length();
        if len > 0.0 {
            let inv = 1.0 / len;
            self.x *= inv;
            self.y *= inv;
            self.z *= inv;
        } else {
            *self = Vec3::ZERO;
        }
        len
    }
    pub fn equals(self, b: Vec3, eps: f64) -> bool {
        (self.x - b.x).abs() <= eps && (self.y - b.y).abs() <= eps && (self.z - b.z).abs() <= eps
    }
    pub fn is_zero(self) -> bool {
        self == Vec3::ZERO
    }
    /// Axis 0, 1 or 2.
    pub fn get(self, axis: usize) -> f64 {
        [self.x, self.y, self.z][axis]
    }
    pub fn set(&mut self, axis: usize, v: f64) {
        match axis {
            0 => self.x = v,
            1 => self.y = v,
            _ => self.z = v,
        }
    }
}

impl Add for Vec3 {
    type Output = Vec3;
    fn add(self, b: Vec3) -> Vec3 {
        vec3(self.x + b.x, self.y + b.y, self.z + b.z)
    }
}
impl Sub for Vec3 {
    type Output = Vec3;
    fn sub(self, b: Vec3) -> Vec3 {
        vec3(self.x - b.x, self.y - b.y, self.z - b.z)
    }
}
impl Mul<f64> for Vec3 {
    type Output = Vec3;
    fn mul(self, s: f64) -> Vec3 {
        vec3(self.x * s, self.y * s, self.z * s)
    }
}
impl Neg for Vec3 {
    type Output = Vec3;
    fn neg(self) -> Vec3 {
        vec3(-self.x, -self.y, -self.z)
    }
}
impl AddAssign for Vec3 {
    fn add_assign(&mut self, b: Vec3) {
        *self = *self + b;
    }
}
impl SubAssign for Vec3 {
    fn sub_assign(&mut self, b: Vec3) {
        *self = *self - b;
    }
}

pub const DEG2RAD: f64 = std::f64::consts::PI / 180.0;
pub const RAD2DEG: f64 = 180.0 / std::f64::consts::PI;

pub fn deg2rad(d: f64) -> f64 {
    d * DEG2RAD
}
pub fn rad2deg(r: f64) -> f64 {
    r * RAD2DEG
}

/// The directions of an angle.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Basis {
    pub forward: Vec3,
    pub right: Vec3,
    pub up: Vec3,
}

/// The SDK's AngleVectors.
#[allow(clippy::neg_multiply)] // written as the TypeScript has it
pub fn angle_vectors(angles: QAngle) -> Basis {
    let sy = js::sin(angles.y * DEG2RAD);
    let cy = js::cos(angles.y * DEG2RAD);
    let sp = js::sin(angles.x * DEG2RAD);
    let cp = js::cos(angles.x * DEG2RAD);
    let sr = js::sin(angles.z * DEG2RAD);
    let cr = js::cos(angles.z * DEG2RAD);
    Basis {
        forward: vec3(cp * cy, cp * sy, -sp),
        right: vec3(-1.0 * sr * sp * cy + -1.0 * cr * -sy, -1.0 * sr * sp * sy + -1.0 * cr * cy, -1.0 * sr * cp),
        up: vec3(cr * sp * cy + -sr * -sy, cr * sp * sy + -sr * cy, cr * cp),
    }
}

/// The SDK's VectorAngles (no roll).
pub fn vector_angles(forward: Vec3) -> QAngle {
    let (pitch, yaw);
    if forward.y == 0.0 && forward.x == 0.0 {
        yaw = 0.0;
        pitch = if forward.z > 0.0 { 270.0 } else { 90.0 };
    } else {
        let mut y = js::atan2(forward.y, forward.x) * RAD2DEG;
        if y < 0.0 {
            y += 360.0;
        }
        let tmp = (forward.x * forward.x + forward.y * forward.y).sqrt();
        let mut p = js::atan2(-forward.z, tmp) * RAD2DEG;
        if p < 0.0 {
            p += 360.0;
        }
        (pitch, yaw) = (p, y);
    }
    vec3(pitch, yaw, 0.0)
}

/// Wraps an angle into (-180, 180].
pub fn angle_normalize(a: f64) -> f64 {
    let mut a = a % 360.0;
    if a > 180.0 {
        a -= 360.0;
    }
    if a < -180.0 {
        a += 360.0;
    }
    a
}

/// The signed shortest difference `b - a` in degrees.
pub fn angle_diff(b: f64, a: f64) -> f64 {
    angle_normalize(b - a)
}

/// `clamp` of lib/core/math.
pub fn clamp(v: f64, lo: f64, hi: f64) -> f64 {
    js::min(js::max(v, lo), hi)
}

/// The SDK's RemapValClamped.
pub fn remap_clamped(val: f64, a: f64, b: f64, c: f64, d: f64) -> f64 {
    if a == b {
        return if val >= b { d } else { c };
    }
    let t = clamp((val - a) / (b - a), 0.0, 1.0);
    c + (d - c) * t
}

/// The curve of SimpleSplineRemapValClamped (3t² − 2t³).
pub fn simple_spline(t: f64) -> f64 {
    let s = t * t;
    3.0 * s - 2.0 * s * t
}
