//! core/vec.ts's names over [`crate::Vec3`], so that ported formulas read as the TypeScript does.

pub use crate::{QAngle, Vec3};
pub use source_formats::math::{
    angle_diff, angle_normalize, clamp, deg2rad, js, rad2deg, remap_clamped, simple_spline, vec3, vector_angles,
};

pub const ZERO: Vec3 = Vec3::ZERO;

pub fn dot(a: Vec3, b: Vec3) -> f64 {
    a.dot(b)
}
pub fn cross(a: Vec3, b: Vec3) -> Vec3 {
    a.cross(b)
}
pub fn length(a: Vec3) -> f64 {
    a.length()
}
pub fn length_2d(a: Vec3) -> f64 {
    a.length_2d()
}
pub fn length_sqr(a: Vec3) -> f64 {
    a.length_sqr()
}
pub fn distance(a: Vec3, b: Vec3) -> f64 {
    a.distance(b)
}
pub fn distance_sqr(a: Vec3, b: Vec3) -> f64 {
    a.distance_sqr(b)
}
pub fn normalize(a: &mut Vec3) -> f64 {
    a.normalize()
}
/// `(forward, right, up)` of an angle.
pub fn angle_vectors(angles: QAngle) -> (Vec3, Vec3, Vec3) {
    let basis = source_formats::math::angle_vectors(angles);
    (basis.forward, basis.right, basis.up)
}
