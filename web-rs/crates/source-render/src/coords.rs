//! Source ↔ GL coordinates (render/coords.ts). Source is inches, Z up (x forward, y left); the renderer is metres, Y
//! up. The mapping (x, y, z) → (y, z, x) · 0.01905 is the one the published GLBs use. It is an even permutation, so
//! handedness, and with it winding, is preserved.

use crate::matrix::Mat4;
use source_formats::math::{QAngle, Vec3, angle_vectors};

/// Metres per Source unit (1 inch).
pub const SOURCE_UNIT: f64 = 0.01905;

/// Source point (inches) → GL position (metres).
pub fn src_to_gl(p: Vec3) -> [f64; 3] {
    [p.y * SOURCE_UNIT, p.z * SOURCE_UNIT, p.x * SOURCE_UNIT]
}

/// Source direction → GL direction (no scale).
pub fn src_dir_to_gl(d: Vec3) -> [f64; 3] {
    [d.y, d.z, d.x]
}

/// GL position (metres) → Source point (inches).
pub fn gl_to_src(v: [f64; 3]) -> Vec3 {
    Vec3::new(v[2] / SOURCE_UNIT, v[0] / SOURCE_UNIT, v[1] / SOURCE_UNIT)
}

/// The GL camera's orientation looking along Source angles: columns right, up, back.
pub fn camera_rotation(angles: QAngle) -> Mat4 {
    let b = angle_vectors(angles);
    let x = src_dir_to_gl(b.right);
    let y = src_dir_to_gl(b.up);
    let z = src_dir_to_gl(-b.forward);
    Mat4::from_rows([[x[0], y[0], z[0], 0.0], [x[1], y[1], z[1], 0.0], [x[2], y[2], z[2], 0.0], [0.0, 0.0, 0.0, 1.0]])
}

/// The model→world matrix (GL space) of something placed at a Source origin with Source angles (the SDK's AngleMatrix:
/// columns forward, left, up) and a uniform scale, whose geometry is already in GL axes and metres.
pub fn transform_matrix(origin: Vec3, angles: QAngle, scale: f64) -> Mat4 {
    let b = angle_vectors(angles);
    let (f, u) = (b.forward, b.up);
    // left = −right. GL column k is the image of the matching Source axis: each (a, b, c) → (b, c, a).
    let l = -b.right;
    Mat4::from_rows([
        [l.y * scale, u.y * scale, f.y * scale, origin.y * SOURCE_UNIT],
        [l.z * scale, u.z * scale, f.z * scale, origin.z * SOURCE_UNIT],
        [l.x * scale, u.x * scale, f.x * scale, origin.x * SOURCE_UNIT],
        [0.0, 0.0, 0.0, 1.0],
    ])
}

/// Like [`transform_matrix`], for geometry that keeps Source's axes (metres).
pub fn transform_matrix_src_axes(origin: Vec3, angles: QAngle, scale: f64) -> Mat4 {
    let b = angle_vectors(angles);
    let (f, r, u) = (b.forward, b.right, b.up);
    Mat4::from_rows([
        [f.y * scale, -r.y * scale, u.y * scale, origin.y * SOURCE_UNIT],
        [f.z * scale, -r.z * scale, u.z * scale, origin.z * SOURCE_UNIT],
        [f.x * scale, -r.x * scale, u.x * scale, origin.x * SOURCE_UNIT],
        [0.0, 0.0, 0.0, 1.0],
    ])
}
