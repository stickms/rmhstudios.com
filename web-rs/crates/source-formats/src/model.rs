//! A model ready to draw and to hit, whatever it was read from. The published game has GLBs made from MDLs
//! (scripts/tf2-game/models.py) with what the engine needs in `scene.extras` (render/entities/model-asset.ts).
//! These are a first shape: whoever writes the model reader and the animator may add to them.

use crate::math::Vec3;

#[derive(Clone, Debug, Default)]
pub struct Model {
    /// The MDL path it stands for.
    pub name: String,
    pub bones: Vec<Bone>,
    pub meshes: Vec<Mesh>,
    pub materials: Vec<String>,
    /// Per skin, the material of each slot.
    pub skins: Vec<Vec<u16>>,
    pub attachments: Vec<Attachment>,
    pub hitboxes: Vec<Hitbox>,
    pub clips: Vec<Clip>,
    pub hull_min: Vec3,
    pub hull_max: Vec3,
    pub eye_position: Vec3,
}

#[derive(Clone, Debug, Default)]
pub struct Bone {
    pub name: String,
    pub parent: Option<usize>,
    pub translation: [f32; 3],
    pub rotation: [f32; 4],
}

#[derive(Clone, Debug, Default)]
pub struct Mesh {
    pub body_part: u16,
    pub body_model: u16,
    /// Skin slot.
    pub material: u16,
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub joints: Vec<[u16; 4]>,
    pub weights: Vec<[f32; 4]>,
    pub indices: Vec<u32>,
}

#[derive(Clone, Debug, Default)]
pub struct Attachment {
    pub name: String,
    pub bone: usize,
    /// 3x4, row major.
    pub local: [f32; 12],
}

#[derive(Clone, Debug, Default)]
pub struct Hitbox {
    pub bone: usize,
    /// HITGROUP_*.
    pub group: i32,
    pub min: Vec3,
    pub max: Vec3,
}

#[derive(Clone, Debug, Default)]
pub struct Clip {
    pub name: String,
    pub duration: f32,
    pub channels: Vec<Channel>,
}

#[derive(Clone, Debug, Default)]
pub struct Channel {
    pub bone: usize,
    pub times: Vec<f32>,
    pub translations: Vec<[f32; 3]>,
    pub rotations: Vec<[f32; 4]>,
}
