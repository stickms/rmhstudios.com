//! `core/vec.ts`. Source units, Z up, angles in degrees as [pitch, yaw, roll]. The TypeScript's
//! out-parameters are return values here; the arithmetic is written in the same order.

use super::js;
use std::f64::consts::PI;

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

pub const ZERO: Vec3 = vec3(0.0, 0.0, 0.0);

pub fn add(a: Vec3, b: Vec3) -> Vec3 {
    vec3(a.x + b.x, a.y + b.y, a.z + b.z)
}

pub fn sub(a: Vec3, b: Vec3) -> Vec3 {
    vec3(a.x - b.x, a.y - b.y, a.z - b.z)
}

pub fn scale(a: Vec3, s: f64) -> Vec3 {
    vec3(a.x * s, a.y * s, a.z * s)
}

/// a + b * s (the SDK's VectorMA).
pub fn ma(a: Vec3, s: f64, b: Vec3) -> Vec3 {
    vec3(a.x + b.x * s, a.y + b.y * s, a.z + b.z * s)
}

pub fn lerp(a: Vec3, b: Vec3, t: f64) -> Vec3 {
    vec3(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t, a.z + (b.z - a.z) * t)
}

pub fn dot(a: Vec3, b: Vec3) -> f64 {
    a.x * b.x + a.y * b.y + a.z * b.z
}

pub fn cross(a: Vec3, b: Vec3) -> Vec3 {
    vec3(a.y * b.z - a.z * b.y, a.z * b.x - a.x * b.z, a.x * b.y - a.y * b.x)
}

pub fn length(a: Vec3) -> f64 {
    (a.x * a.x + a.y * a.y + a.z * a.z).sqrt()
}

pub fn length_2d(a: Vec3) -> f64 {
    (a.x * a.x + a.y * a.y).sqrt()
}

pub fn length_sqr(a: Vec3) -> f64 {
    a.x * a.x + a.y * a.y + a.z * a.z
}

pub fn distance(a: Vec3, b: Vec3) -> f64 {
    distance_sqr(a, b).sqrt()
}

pub fn distance_sqr(a: Vec3, b: Vec3) -> f64 {
    let (dx, dy, dz) = (a.x - b.x, a.y - b.y, a.z - b.z);
    dx * dx + dy * dy + dz * dz
}

/// Normalizes in place and returns the original length (VectorNormalize).
pub fn normalize(a: &mut Vec3) -> f64 {
    let len = length(*a);
    if len > 0.0 {
        let inv = 1.0 / len;
        a.x *= inv;
        a.y *= inv;
        a.z *= inv;
    } else {
        *a = ZERO;
    }
    len
}

pub fn equals(a: Vec3, b: Vec3, eps: f64) -> bool {
    (a.x - b.x).abs() <= eps && (a.y - b.y).abs() <= eps && (a.z - b.z).abs() <= eps
}

pub fn is_zero(a: Vec3) -> bool {
    a.x == 0.0 && a.y == 0.0 && a.z == 0.0
}

const DEG2RAD: f64 = PI / 180.0;
const RAD2DEG: f64 = 180.0 / PI;

/// The SDK's AngleVectors: (forward, right, up).
pub fn angle_vectors(angles: QAngle) -> (Vec3, Vec3, Vec3) {
    let sy = js::sin(angles.y * DEG2RAD);
    let cy = js::cos(angles.y * DEG2RAD);
    let sp = js::sin(angles.x * DEG2RAD);
    let cp = js::cos(angles.x * DEG2RAD);
    let sr = js::sin(angles.z * DEG2RAD);
    let cr = js::cos(angles.z * DEG2RAD);
    let forward = vec3(cp * cy, cp * sy, -sp);
    let right = vec3(
        -1.0 * sr * sp * cy + -1.0 * cr * -sy,
        -1.0 * sr * sp * sy + -1.0 * cr * cy,
        -1.0 * sr * cp,
    );
    let up = vec3(cr * sp * cy + -sr * -sy, cr * sp * sy + -sr * cy, cr * cp);
    (forward, right, up)
}

/// The SDK's VectorAngles (no roll).
pub fn vector_angles(forward: Vec3) -> QAngle {
    let yaw;
    let mut pitch;
    if forward.y == 0.0 && forward.x == 0.0 {
        yaw = 0.0;
        pitch = if forward.z > 0.0 { 270.0 } else { 90.0 };
    } else {
        let mut y = js::atan2(forward.y, forward.x) * RAD2DEG;
        if y < 0.0 {
            y += 360.0;
        }
        yaw = y;
        let tmp = (forward.x * forward.x + forward.y * forward.y).sqrt();
        pitch = js::atan2(-forward.z, tmp) * RAD2DEG;
        if pitch < 0.0 {
            pitch += 360.0;
        }
    }
    vec3(pitch, yaw, 0.0)
}

/// Wraps an angle into (-180, 180].
pub fn angle_normalize(mut a: f64) -> f64 {
    a %= 360.0;
    if a > 180.0 {
        a -= 360.0;
    }
    if a < -180.0 {
        a += 360.0;
    }
    a
}

/// Signed shortest difference b - a in degrees.
pub fn angle_diff(b: f64, a: f64) -> f64 {
    angle_normalize(b - a)
}

pub fn deg2rad(d: f64) -> f64 {
    d * DEG2RAD
}

pub fn rad2deg(r: f64) -> f64 {
    r * RAD2DEG
}

/// The SDK's RemapValClamped.
pub fn remap_clamped(val: f64, a: f64, b: f64, c: f64, d: f64) -> f64 {
    if a == b {
        return if val >= b { d } else { c };
    }
    let t = js::clamp((val - a) / (b - a), 0.0, 1.0);
    c + (d - c) * t
}

/// The SDK's SimpleSplineRemapValClamped curve (3t² − 2t³).
pub fn simple_spline(t: f64) -> f64 {
    let s = t * t;
    3.0 * s - 2.0 * s * t
}
