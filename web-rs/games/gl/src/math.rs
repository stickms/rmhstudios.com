//! Colours, turns and the few sums a scene needs.

use glam::{EulerRot, Mat4, Quat, Vec3};

fn linear(c: f32) -> f32 {
    if c < 0.04045 { c * 0.077_399_38 } else { (c * 0.947_867_3 + 0.052_132_7).powf(2.4) }
}

/// A colour as CSS says it, in linear light: what `new THREE.Color(0xrrggbb)` holds.
pub fn hex(rgb: u32) -> Vec3 {
    srgb(((rgb >> 16) & 255) as f32 / 255.0, ((rgb >> 8) & 255) as f32 / 255.0, (rgb & 255) as f32 / 255.0)
}

/// The same from three parts, 0 to 1.
pub fn srgb(r: f32, g: f32, b: f32) -> Vec3 {
    Vec3::new(linear(r), linear(g), linear(b))
}

/// `rotation.set(x, y, z)` in three.js's own order.
pub fn turn(x: f32, y: f32, z: f32) -> Quat {
    Quat::from_euler(EulerRot::XYZ, x, y, z)
}

/// `rotation.set(x, y, z, 'YXZ')`: a heading, then a pitch, then a roll.
pub fn turn_yxz(x: f32, y: f32, z: f32) -> Quat {
    Quat::from_euler(EulerRot::YXZ, y, x, z)
}

/// `new Matrix4().compose(position, quaternion, scale)`.
pub fn place(at: Vec3, rot: Quat, scale: Vec3) -> Mat4 {
    Mat4::from_scale_rotation_translation(scale, rot, at)
}

pub fn lerp(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}

/// `MathUtils.smoothstep`: the value first.
pub fn smoothstep(x: f32, from: f32, to: f32) -> f32 {
    let k = ((x - from) / (to - from)).clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turns_and_colours_as_three_js_has_them() {
        let (x, y, z) = (0.3, -0.7, 1.1);
        let axis = |q: Quat, r: Quat| assert!(q.dot(r).abs() > 0.999_999, "{q} {r}");
        let (qx, qy, qz) = (Quat::from_rotation_x(x), Quat::from_rotation_y(y), Quat::from_rotation_z(z));
        axis(turn(x, y, z), qx * qy * qz);
        axis(turn_yxz(x, y, z), qy * qx * qz);
        // new THREE.Color(0x4a6876).toArray()
        assert!((hex(0x4a_68_76) - Vec3::new(0.068_478, 0.138_432, 0.181_164)).length() < 1e-5);
    }
}
