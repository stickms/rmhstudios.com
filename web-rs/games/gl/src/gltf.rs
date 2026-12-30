//! Reads binary glTF 2.0 (`.glb`) as our files are: meshes, materials, WebP, PNG and JPEG pictures inside or beside
//! them, skins, clips. None of our files is packed with Draco or meshopt or has KTX2 pictures, so neither is read; a
//! file that needs an extension this does not know is refused by its name.

use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::anim::Clip;
use crate::geometry::Geometry;
use crate::material::Material;
use crate::pool::Id;
use crate::scene::{Node, Scene};
use crate::texture::Texture;

/// What a file's own notes (`extras`) on a material, a node or a mesh are read as when nobody asks for them.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Nothing {}

/// A file taken apart. `E` is the shape of its materials' `extras`.
#[derive(Clone, Debug)]
pub struct Model<E = Nothing> {
    pub meshes: Vec<Vec<Part>>,
    pub materials: Vec<Stuff<E>>,
    pub textures: Vec<Texture>,
    pub nodes: Vec<Joint>,
    /// The nodes of its scene that have no parent.
    pub roots: Vec<usize>,
    /// Joints as nodes, and for each the way to it at rest.
    pub skins: Vec<(Vec<usize>, Vec<crate::Mat4>)>,
    pub clips: Vec<Clip>,
}

/// A primitive.
#[derive(Clone, Debug)]
pub struct Part {
    pub geometry: Geometry,
    pub material: Option<usize>,
}

#[derive(Clone, Debug)]
pub struct Stuff<E> {
    pub name: String,
    /// Without its pictures, which are named here by their number in `textures`.
    pub material: Material,
    pub map: Option<usize>,
    pub normal_map: Option<usize>,
    pub rough_map: Option<usize>,
    pub shade_map: Option<usize>,
    pub emissive_map: Option<usize>,
    pub extras: Option<E>,
}

#[derive(Clone, Debug, Default)]
pub struct Joint {
    pub name: String,
    pub at: crate::Vec3,
    pub rot: crate::Quat,
    pub scale: crate::Vec3,
    pub children: Vec<usize>,
    pub mesh: Option<usize>,
    pub skin: Option<usize>,
}

/// A model in a scene's store: from here it is spawned as often as wanted, and everything is shared.
#[derive(Clone, Debug)]
pub struct Prefab {
    pub meshes: Vec<Vec<(Id<Geometry>, Id<Material>)>>,
    pub materials: Vec<Id<Material>>,
    pub textures: Vec<Id<Texture>>,
    pub clips: Vec<Clip>,
    pub nodes: Vec<Joint>,
    pub roots: Vec<usize>,
    pub skins: Vec<(Vec<usize>, Vec<crate::Mat4>)>,
}

/// One that stands in the scene.
#[derive(Clone, Debug)]
pub struct Actor {
    pub root: Id<Node>,
    /// By their number in the file.
    pub nodes: Vec<Id<Node>>,
    /// The nodes that draw something.
    pub meshes: Vec<Id<Node>>,
}

/// `beside` is the folder of the file's address, for pictures it names (`/models/x/` for `/models/x/a.glb`).
pub fn read(bytes: &[u8], beside: &str) -> Result<Model, String> {
    read_with(bytes, beside)
}

pub fn read_with<E: DeserializeOwned>(_bytes: &[u8], _beside: &str) -> Result<Model<E>, String> {
    Err("not written yet".into())
}

impl<E> Model<E> {
    /// Puts what it is made of into a scene's store.
    pub fn keep(self, _scene: &mut Scene) -> Prefab {
        todo!()
    }
}

impl Prefab {
    /// A copy with bones of its own. Its meshes cast and take shadows.
    pub fn spawn(&self, _scene: &mut Scene, _parent: impl Into<Option<Id<Node>>>) -> Actor {
        todo!()
    }
}
