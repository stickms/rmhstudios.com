//! A store of nodes and of what they are made of.

use std::ops::{Index, IndexMut};

use glam::{Mat4, Quat, Vec3, Vec4};

use crate::geometry::Geometry;
use crate::light::Light;
use crate::material::{Material, Shader, Uniforms};
use crate::pool::{Id, Pool};
use crate::texture::Texture;

/// One of many: where it is in its node, a colour that multiplies the material's (and its opacity), and four numbers
/// for a shader of the game's own (`aData`).
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(C)]
pub struct Instance {
    pub at: Mat4,
    pub color: Vec4,
    pub data: Vec4,
}

impl Default for Instance {
    fn default() -> Self {
        Self::new(Mat4::IDENTITY)
    }
}

impl Instance {
    pub fn new(at: Mat4) -> Self {
        Self { at, color: Vec4::ONE, data: Vec4::ZERO }
    }
    pub fn tinted(mut self, color: Vec3) -> Self {
        self.color = color.extend(self.color.w);
        self
    }
}

/// `InstancedMesh`'s matrices and colours. Changing them through `scene[id]` sends all of them again.
#[derive(Clone, Debug, Default)]
pub struct Instances(pub Vec<Instance>);

/// The bones a mesh hangs on: nodes, and for each the way from the mesh to it at rest.
#[derive(Clone, Debug, Default)]
pub struct Skin {
    pub joints: Vec<Id<Node>>,
    pub inverse: Vec<Mat4>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum What {
    #[default]
    Group,
    Mesh(Id<Geometry>, Id<Material>),
    /// `InstancedMesh`.
    Many(Id<Geometry>, Id<Material>, Id<Instances>),
    /// Squares of size 1 that face the camera, each turned and sized by its instance: smoke, sparks, a label.
    Sprites(Id<Material>, Id<Instances>),
    Light(Light),
}

#[derive(Clone, Debug)]
pub struct Node {
    pub name: String,
    /// In its parent.
    pub at: Vec3,
    pub rot: Quat,
    pub scale: Vec3,
    /// Not drawn when false, nor is anything under it.
    pub visible: bool,
    pub what: What,
    pub skin: Option<Id<Skin>>,
    pub casts: bool,
    pub receives: bool,
    /// Left out when it is not in the picture (`frustumCulled`). Not for what a shader moves.
    pub culled: bool,
    /// `renderOrder`: lower ones first.
    pub order: i32,
    /// Which views draw it (`View::layers`).
    pub layers: u32,
    /// Values for this node alone, of a material it shares.
    pub uniforms: Option<Id<Uniforms>>,
    /// In the world, as of the last picture or `Scene::settle`.
    pub world: Mat4,
    pub(crate) parent: Option<Id<Node>>,
    pub(crate) children: Vec<Id<Node>>,
}

impl Default for Node {
    fn default() -> Self {
        Self {
            name: String::new(),
            at: Vec3::ZERO,
            rot: Quat::IDENTITY,
            scale: Vec3::ONE,
            visible: true,
            what: What::Group,
            skin: None,
            casts: false,
            receives: false,
            culled: true,
            order: 0,
            layers: 1,
            uniforms: None,
            world: Mat4::IDENTITY,
            parent: None,
            children: Vec::new(),
        }
    }
}

impl Node {
    pub fn of(what: What) -> Self {
        Self { what, ..Self::default() }
    }
    pub fn group() -> Self {
        Self::default()
    }
    pub fn mesh(geometry: Id<Geometry>, material: Id<Material>) -> Self {
        Self::of(What::Mesh(geometry, material))
    }
    /// Not left out of the picture by itself: its instances may be anywhere.
    pub fn many(geometry: Id<Geometry>, material: Id<Material>, instances: Id<Instances>) -> Self {
        Self { culled: false, ..Self::of(What::Many(geometry, material, instances)) }
    }
    pub fn sprites(material: Id<Material>, instances: Id<Instances>) -> Self {
        Self { culled: false, ..Self::of(What::Sprites(material, instances)) }
    }
    pub fn light(light: Light) -> Self {
        Self::of(What::Light(light))
    }
    pub fn at(mut self, x: f32, y: f32, z: f32) -> Self {
        self.at = Vec3::new(x, y, z);
        self
    }
    pub fn turned(mut self, x: f32, y: f32, z: f32) -> Self {
        self.rot = crate::turn(x, y, z);
        self
    }
    pub fn scaled(mut self, x: f32, y: f32, z: f32) -> Self {
        self.scale = Vec3::new(x, y, z);
        self
    }
    pub fn named(mut self, name: &str) -> Self {
        self.name = name.into();
        self
    }
    /// Casts a shadow and takes one.
    pub fn solid(self) -> Self {
        self.casting().receiving()
    }
    pub fn casting(mut self) -> Self {
        self.casts = true;
        self
    }
    pub fn receiving(mut self) -> Self {
        self.receives = true;
        self
    }
    pub fn hidden(mut self) -> Self {
        self.visible = false;
        self
    }
    /// Always drawn, seen or not.
    pub fn always(mut self) -> Self {
        self.culled = false;
        self
    }
    pub fn order(mut self, order: i32) -> Self {
        self.order = order;
        self
    }
    pub fn children(&self) -> &[Id<Node>] {
        &self.children
    }
    pub fn parent(&self) -> Option<Id<Node>> {
        self.parent
    }
    pub(crate) fn local(&self) -> Mat4 {
        Mat4::from_scale_rotation_translation(self.scale, self.rot, self.at)
    }
}

pub struct Scene {
    /// What a sprite is drawn on.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    pub(crate) square: Id<Geometry>,
    pub(crate) nodes: Pool<Node>,
    pub(crate) geometries: Pool<Geometry>,
    pub(crate) materials: Pool<Material>,
    pub(crate) textures: Pool<Texture>,
    pub(crate) shaders: Pool<Shader>,
    pub(crate) instances: Pool<Instances>,
    pub(crate) skins: Pool<Skin>,
    pub(crate) shares: Pool<Uniforms>,
    /// Values every shader may use.
    pub uniforms: Uniforms,
}

macro_rules! kept {
    ($($pool:ident $of:ty, $make:ident, $get:ident, $drop:ident;)+) => {
        $(
            impl Index<Id<$of>> for Scene {
                type Output = $of;
                fn index(&self, id: Id<$of>) -> &$of {
                    self.$pool.get(id).expect("taken out of the scene")
                }
            }
            impl IndexMut<Id<$of>> for Scene {
                fn index_mut(&mut self, id: Id<$of>) -> &mut $of {
                    self.$pool.get_mut(id).expect("taken out of the scene")
                }
            }
        )+
        impl Scene {
            $(
                pub fn $make(&mut self, new: $of) -> Id<$of> {
                    self.$pool.add(new)
                }
                pub fn $get(&self, id: Id<$of>) -> Option<&$of> {
                    self.$pool.get(id)
                }
                /// Takes it out. A node that still names it draws nothing.
                pub fn $drop(&mut self, id: Id<$of>) -> Option<$of> {
                    self.$pool.take(id)
                }
            )+
        }
    };
}
kept! {
    geometries Geometry, geometry, get_geometry, drop_geometry;
    materials Material, material, get_material, drop_material;
    textures Texture, texture, get_texture, drop_texture;
    shaders Shader, shader, get_shader, drop_shader;
    instances Instances, instances, get_instances, drop_instances;
    skins Skin, skin, get_skin, drop_skin;
    shares Uniforms, share, get_share, drop_share;
}

impl Index<Id<Node>> for Scene {
    type Output = Node;
    fn index(&self, id: Id<Node>) -> &Node {
        self.nodes.get(id).expect("taken out of the scene")
    }
}
impl IndexMut<Id<Node>> for Scene {
    fn index_mut(&mut self, id: Id<Node>) -> &mut Node {
        self.nodes.get_mut(id).expect("taken out of the scene")
    }
}

impl Default for Scene {
    fn default() -> Self {
        Self::new()
    }
}

impl Scene {
    pub fn new() -> Self {
        let mut geometries = Pool::default();
        Self {
            square: geometries.add(crate::shape::plane(1.0, 1.0, 1, 1)),
            nodes: Pool::default(),
            geometries,
            materials: Pool::default(),
            textures: Pool::default(),
            shaders: Pool::default(),
            instances: Pool::default(),
            skins: Pool::default(),
            shares: Pool::default(),
            uniforms: Uniforms::default(),
        }
    }

    /// Puts a node into a parent, or beside all others as a root of its own.
    pub fn add(&mut self, parent: impl Into<Option<Id<Node>>>, node: Node) -> Id<Node> {
        let id = self.nodes.add(node);
        self.put(id, parent);
        id
    }

    /// Moves a node with all under it to another parent, where it keeps its own place, turn and size.
    pub fn put(&mut self, id: Id<Node>, parent: impl Into<Option<Id<Node>>>) {
        let parent = parent.into();
        if let Some(had) = self.get(id).and_then(|node| node.parent)
            && let Some(had) = self.nodes.get_mut(had)
        {
            had.children.retain(|child| *child != id);
        }
        if let Some(node) = self.nodes.get_mut(id) {
            node.parent = parent;
        }
        if let Some(parent) = parent.and_then(|parent| self.nodes.get_mut(parent)) {
            parent.children.push(id);
        }
    }

    /// Takes a node out with all under it. What they were made of stays, for others that use it.
    pub fn remove(&mut self, id: Id<Node>) {
        self.put(id, None);
        let mut left = vec![id];
        while let Some(id) = left.pop() {
            if let Some(node) = self.nodes.take(id) {
                left.extend(node.children);
            }
        }
    }

    pub fn get(&self, id: Id<Node>) -> Option<&Node> {
        self.nodes.get(id)
    }

    /// The first node of this name under `root`, itself included (`getObjectByName`).
    pub fn find(&self, root: Id<Node>, name: &str) -> Option<Id<Node>> {
        let node = self.get(root)?;
        if node.name == name { Some(root) } else { node.children.iter().find_map(|child| self.find(*child, name)) }
    }

    /// Every node under `root`, itself first (`traverse`).
    pub fn all(&self, root: Id<Node>) -> Vec<Id<Node>> {
        let mut found = vec![root];
        let mut at = 0;
        while let Some(id) = found.get(at) {
            if let Some(node) = self.get(*id) {
                found.extend(&node.children);
            }
            at += 1;
        }
        found
    }

    /// Works out where everything under `root` is. The renderer does it by itself before each picture; call it when a
    /// place in the world is needed before that.
    pub fn settle(&mut self, root: Id<Node>) {
        let above = self.get(root).and_then(|node| node.parent).map_or(Mat4::IDENTITY, |parent| self.world(parent));
        let mut left = vec![(root, above)];
        while let Some((id, above)) = left.pop() {
            let Some(node) = self.nodes.get_mut(id) else { continue };
            node.world = above * node.local();
            let world = node.world;
            left.extend(node.children.iter().map(|child| (*child, world)));
        }
    }

    /// Where a node is in the world now, whatever moved.
    pub fn world(&self, id: Id<Node>) -> Mat4 {
        let Some(node) = self.get(id) else { return Mat4::IDENTITY };
        node.parent.map_or(Mat4::IDENTITY, |parent| self.world(parent)) * node.local()
    }

    /// Every node under `root` that is seen.
    pub(crate) fn walk(&self, root: Id<Node>, each: &mut impl FnMut(Id<Node>, &Node)) {
        let Some(node) = self.get(root).filter(|node| node.visible) else { return };
        each(root, node);
        for child in &node.children {
            self.walk(*child, each);
        }
    }

    pub(crate) fn many(&self, id: Id<Instances>) -> &[Instance] {
        self.instances.get(id).map_or(&[], |all| &all.0)
    }

    /// A copy of a node and all under it, of the same geometry and materials, its bones its own (`SkeletonUtils.clone`).
    pub fn copy(&mut self, root: Id<Node>, parent: impl Into<Option<Id<Node>>>) -> Id<Node> {
        let from = self.all(root);
        let mut to = Vec::with_capacity(from.len());
        for id in &from {
            let mut node = self[*id].clone();
            node.children.clear();
            node.parent = None;
            to.push(self.nodes.add(node));
        }
        let twin = |id: Id<Node>| from.iter().position(|had| *had == id).map(|at| to[at]);
        self.put(to[0], parent);
        let mut skins: Vec<(Id<Skin>, Id<Skin>)> = Vec::new();
        for (id, new) in from.iter().zip(&to) {
            if *id != root {
                let parent = self[*id].parent.and_then(twin);
                self.put(*new, parent);
            }
            let Some(skin) = self[*new].skin else { continue };
            let own = skins.iter().find(|(had, _)| *had == skin).map(|(_, own)| *own).unwrap_or_else(|| {
                let mut copy = self[skin].clone();
                for joint in &mut copy.joints {
                    *joint = twin(*joint).unwrap_or(*joint);
                }
                let own = self.skin(copy);
                skins.push((skin, own));
                own
            });
            self[*new].skin = Some(own);
        }
        to[0]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Ray, shape, turn};

    #[test]
    fn a_ray_finds_what_moved_with_its_parent() {
        let mut scene = Scene::new();
        let root = scene.add(None, Node::group());
        let arm = scene.add(root, Node::group().at(0.0, 2.0, 0.0));
        let cube = scene.geometry(shape::cuboid(1.0, 1.0, 1.0));
        let paint = scene.material(Material::default());
        let hand = scene.add(arm, Node::mesh(cube, paint).at(3.0, 0.0, 0.0).named("hand"));
        scene[arm].rot = turn(0.0, 0.0, std::f32::consts::FRAC_PI_2);
        scene.settle(root);
        assert!((scene[hand].world.w_axis.truncate() - Vec3::new(0.0, 5.0, 0.0)).length() < 1e-5);
        let ray = Ray { from: Vec3::new(0.0, 5.0, 9.0), way: Vec3::NEG_Z };
        let hits = scene.hits(&ray, root);
        assert_eq!((hits.len(), hits[0].node), (1, hand));
        assert!((hits[0].distance - 8.5).abs() < 1e-5 && (hits[0].normal - Vec3::Z).length() < 1e-5);
        assert_eq!(scene.find(root, "hand"), Some(hand));
        scene.remove(arm);
        assert!(scene.get(hand).is_none() && scene.hits(&ray, root).is_empty());
    }

    #[test]
    fn a_copy_hangs_on_bones_of_its_own() {
        let mut scene = Scene::new();
        let root = scene.add(None, Node::group());
        let bone = scene.add(root, Node::group().named("bone"));
        let skin = scene.skin(Skin { joints: vec![bone], inverse: vec![Mat4::IDENTITY] });
        let mesh = scene.add(root, Node::group().named("mesh"));
        scene[mesh].skin = Some(skin);
        let twin = scene.copy(root, None);
        let (bone2, mesh2) = (scene.find(twin, "bone").unwrap(), scene.find(twin, "mesh").unwrap());
        assert_ne!(bone, bone2);
        let own = scene[mesh2].skin.unwrap();
        assert_eq!(scene[own].joints, [bone2]);
        assert_eq!(scene[skin].joints, [bone]);
    }
}
