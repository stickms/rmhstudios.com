//! Players and projectiles as boxes in their team's colour: there are no models.

use gl::{Id, Material, Node, Scene, vec3};
use source_play::stage::Stage;
use source_render::coords::{SOURCE_UNIT, src_to_gl};
use source_render::entities::common::EntityState;
use std::collections::HashMap;

pub struct Bodies {
    cube: Id<gl::Geometry>,
    /// Red, blue, neither.
    looks: [Id<Material>; 3],
    nodes: HashMap<i32, Id<Node>>,
}

impl Bodies {
    pub fn new(stage: &mut dyn Stage) -> Self {
        let scene: &mut Scene = stage.scene();
        let cube = scene.geometry(gl::shape::cuboid(1.0, 1.0, 1.0));
        let looks = [vec3(0.6, 0.08, 0.05), vec3(0.05, 0.2, 0.6), vec3(0.6, 0.6, 0.2)]
            .map(|colour| scene.material(Material::basic(colour)));
        Self { cube, looks, nodes: HashMap::new() }
    }

    pub fn place<'a>(&mut self, stage: &mut dyn Stage, all: impl Iterator<Item = &'a EntityState>) {
        let root = stage.root();
        let scene = stage.scene();
        let mut kept = HashMap::new();
        for state in all {
            let body = state.kind == "player";
            let (wide, tall) = if body { (40.0, if state.flag("ducked") { 62.0 } else { 82.0 }) } else { (8.0, 8.0) };
            let mut at = state.origin();
            at.z += if body { tall / 2.0 } else { 0.0 };
            let team = state.num("team") as i32;
            let look = self.looks[match team {
                2 => 0,
                3 => 1,
                _ => 2,
            }];
            let id = self.nodes.remove(&state.id).unwrap_or_else(|| scene.add(root, Node::mesh(self.cube, look)));
            let unit = SOURCE_UNIT;
            let node = &mut scene[id];
            node.what = gl::What::Mesh(self.cube, look);
            node.at = src_to_gl(at).map(|v| v as f32).into();
            node.scale = vec3((wide * unit) as f32, (tall * unit) as f32, (wide * unit) as f32);
            kept.insert(state.id, id);
        }
        for (_, gone) in self.nodes.drain() {
            scene.remove(gone);
        }
        self.nodes = kept;
    }
}
