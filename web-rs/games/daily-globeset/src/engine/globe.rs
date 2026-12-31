//! The globe's geometry (`lib/globeset/globe.ts`): where the seven places sit on the sphere and on screen.

use std::f64::consts::PI;

pub const PERSPECTIVE: f64 = 3.1;
/// Degrees of turn for a pixel dragged.
pub const ROT_PER_PX: f64 = 0.45;
pub const PITCH_LIMIT: f64 = 58.0;
/// The rubber band's allowance past it.
pub const PITCH_RUBBER: f64 = 22.0;
const LATITUDE_SPREAD: f64 = 0.62;

#[derive(Clone, Copy, Debug)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

/// The direction of board place `i` of seven.
pub fn slot(i: usize) -> Vec3 {
    let i = (i % 7) as f64;
    let y = LATITUDE_SPREAD * (1.0 - (2.0 * i + 1.0) / 7.0);
    let ring = (1.0 - y * y).max(0.0).sqrt();
    let theta = i * PI * (3.0 - 5.0_f64.sqrt());
    Vec3 { x: theta.cos() * ring, y, z: theta.sin() * ring }
}

/// Body space to view space: yaw about the (downward) Y axis, then pitch about X.
pub fn to_view(n: Vec3, yaw: f64, pitch: f64) -> Vec3 {
    let (sy, cy) = yaw.to_radians().sin_cos();
    let (sp, cp) = pitch.to_radians().sin_cos();
    let x = n.x * cy + n.z * sy;
    let z = -n.x * sy + n.z * cy;
    Vec3 { x, y: n.y * cp - z * sp, z: n.y * sp + z * cp }
}

pub fn depth_scale(z: f64) -> f64 {
    PERSPECTIVE / (PERSPECTIVE - z * 0.5)
}

/// The yaw and pitch that bring `n` to the front.
pub fn face_front(n: Vec3) -> (f64, f64) {
    let mut yaw = (-n.x).atan2(n.z);
    if -n.x * yaw.sin() + n.z * yaw.cos() < 0.0 {
        yaw += PI;
    }
    let pitch = n.y.atan2(-n.x * yaw.sin() + n.z * yaw.cos());
    (yaw.to_degrees(), pitch.to_degrees())
}

pub fn wrap_degrees(a: f64) -> f64 {
    ((a + 180.0) % 360.0 + 360.0) % 360.0 - 180.0
}

pub fn smoothstep(from: f64, to: f64, x: f64) -> f64 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// `v` turned by the quaternion `[x, y, z, w]`: the gyroscope's turn, on top of the finger's.
pub fn rotate(q: [f64; 4], v: Vec3) -> Vec3 {
    let [x, y, z, w] = q;
    let (tx, ty, tz) = (2.0 * (y * v.z - z * v.y), 2.0 * (z * v.x - x * v.z), 2.0 * (x * v.y - y * v.x));
    Vec3 { x: v.x + w * tx + y * tz - z * ty, y: v.y + w * ty + z * tx - x * tz, z: v.z + w * tz + x * ty - y * tx }
}

/// The inverse of [`to_view`].
pub fn from_view(v: Vec3, yaw: f64, pitch: f64) -> Vec3 {
    let (sy, cy) = yaw.to_radians().sin_cos();
    let (sp, cp) = pitch.to_radians().sin_cos();
    let (y, z) = (v.y * cp + v.z * sp, -v.y * sp + v.z * cp);
    Vec3 { x: v.x * cy - z * sy, y, z: v.x * sy + z * cy }
}
