//! From the renderer's numbers to those of the loadout's logic and back, and boxes around models.

use gl::{Mat4, Quat, Scene, Vec3, What, glam};
use tf2_loadout::math::{self, Bounds, V3, v3};

pub fn v(p: Vec3) -> V3 {
    v3(p.x.into(), p.y.into(), p.z.into())
}
pub fn vec(p: V3) -> Vec3 {
    Vec3::new(p.x as f32, p.y as f32, p.z as f32)
}
pub fn q(turn: Quat) -> math::Quat {
    math::quat(turn.x.into(), turn.y.into(), turn.z.into(), turn.w.into())
}
pub fn quat(turn: math::Quat) -> Quat {
    Quat::from_array(turn.array().map(|part| part as f32)).normalize()
}
pub fn m(of: Mat4) -> math::Mat4 {
    math::Mat4(of.to_cols_array().map(f64::from))
}
pub fn mat(of: &math::Mat4) -> Mat4 {
    Mat4::from_cols_array(&of.0.map(|part| part as f32))
}

/// A box with sides along the axes, empty until something is in it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Extent {
    pub low: Vec3,
    pub high: Vec3,
}

impl Extent {
    pub const EMPTY: Self = Self { low: Vec3::INFINITY, high: Vec3::NEG_INFINITY };

    pub fn is_empty(&self) -> bool {
        self.low.x > self.high.x
    }
    pub fn add(&mut self, p: Vec3) {
        (self.low, self.high) = (self.low.min(p), self.high.max(p));
    }
    pub fn join(self, other: Self) -> Self {
        Self { low: self.low.min(other.low), high: self.high.max(other.high) }
    }
    pub fn size(&self) -> Vec3 {
        if self.is_empty() { Vec3::ZERO } else { self.high - self.low }
    }
    pub fn middle(&self) -> Vec3 {
        if self.is_empty() { Vec3::ZERO } else { (self.low + self.high) * 0.5 }
    }
    pub fn bounds(&self) -> Bounds {
        if self.is_empty() { Bounds::default() } else { Bounds { min: v(self.low), max: v(self.high) } }
    }
    /// Around this box when it is somewhere else.
    pub fn moved(&self, by: &Mat4) -> Self {
        let mut out = Self::EMPTY;
        if !self.is_empty() {
            for corner in 0..8 {
                let part = |bit: i32| corner >> bit & 1 != 0;
                out.add(by.transform_point3(Vec3::select(
                    glam::BVec3::new(part(0), part(1), part(2)),
                    self.high,
                    self.low,
                )));
            }
        }
        out
    }
}

/// Around a mesh, in its own space for one that stands on its node, and in the world as its bones are now for one that
/// hangs on them. Call `Scene::settle` before.
pub fn around(scene: &Scene, mesh: gl::Id<gl::Node>) -> Extent {
    let mut out = Extent::EMPTY;
    let Some(node) = scene.get(mesh) else { return out };
    let What::Mesh(geometry, _) = node.what else { return out };
    let Some(geometry) = scene.get_geometry(geometry) else { return out };
    let skin = node.skin.and_then(|skin| scene.get_skin(skin));
    let Some(skin) = skin.filter(|_| geometry.joints.len() == geometry.positions.len()) else {
        geometry.positions.iter().for_each(|p| out.add(*p));
        return out;
    };
    let bone =
        |(joint, back): (&gl::Id<gl::Node>, &Mat4)| scene.get(*joint).map_or(Mat4::IDENTITY, |n| n.world) * *back;
    let bones: Vec<Mat4> = skin.joints.iter().zip(&skin.inverse).map(bone).collect();
    for ((p, joints), weights) in geometry.positions.iter().zip(&geometry.joints).zip(&geometry.weights) {
        let mut at = Vec3::ZERO;
        for (joint, weight) in joints.iter().zip(weights.to_array()) {
            if let Some(bone) = bones.get(usize::from(*joint)).filter(|_| weight != 0.0) {
                at += bone.transform_point3(*p) * weight;
            }
        }
        out.add(at);
    }
    out
}
