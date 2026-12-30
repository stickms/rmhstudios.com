//! The one door to the GPU. The entity renderer works out what is drawn and hands it over here; a WebGL 2 backend on
//! `web-rs/games/gl` implements [`DrawList`], and a test records the calls.

use crate::particles::EffectDraw;
use super::math::Mat4;
use super::model_asset::ModelAsset;
use super::model_material::InstanceLook;

/// One drawn copy of a model.
pub struct ModelDraw<'a> {
    /// Whose meshes, materials and images are drawn; `asset.mdl` names them.
    pub asset: &'a ModelAsset,
    /// Model to world, for meshes that are not skinned.
    pub world: Mat4,
    /// Bone to world, in the model's bone order (the inverse binds are the asset's); empty for a rigid model.
    pub bones: &'a [Mat4],
    /// The meshes shown, each with the material it wears this frame: (mesh, material).
    pub meshes: &'a [(u32, u16)],
    pub look: &'a InstanceLook,
    /// Drawn over the world with the viewmodel's field of view.
    pub viewmodel: bool,
}

pub trait DrawList {
    fn model(&mut self, draw: ModelDraw);
    /// Sprites, beams, decals and flashes.
    fn effect(&mut self, draw: EffectDraw);
}
