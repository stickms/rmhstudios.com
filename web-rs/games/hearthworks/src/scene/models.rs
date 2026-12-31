//! Many models with a draw call for each shape and colour (`ui/scene/InstancedModels.tsx`).

use std::collections::BTreeMap;

use gl::{Id, Instance, Instances, Material, Node, Quat, Scene, Vec3, shape, vec3};

use super::mesh::rgb;
use crate::engine::data::MODELS;

/// One model standing somewhere.
#[derive(Clone, Copy, Debug)]
pub struct Placed<'a> {
    pub model: &'a str,
    pub at: Vec3,
    pub scale: f32,
    pub turn: f32,
}

#[derive(Default)]
pub struct Batches(BTreeMap<(&'static str, &'static str), Id<Instances>>);

impl Batches {
    /// Stands these models, and no others, under `parent`.
    pub fn show(&mut self, scene: &mut Scene, parent: Id<Node>, placed: &[Placed]) {
        let mut all: BTreeMap<(&'static str, &'static str), Vec<Instance>> = BTreeMap::new();
        for one in placed {
            let Some(parts) = MODELS.get(one.model) else { continue };
            let base = gl::place(one.at, Quat::from_rotation_y(one.turn), Vec3::splat(one.scale));
            for part in parts.iter() {
                let [x, y, z] = part.pos.map(|n| n as f32);
                let [w, h, d] = part.size.map(|n| n as f32);
                let local = gl::place(vec3(x, y, z), Quat::from_rotation_y(part.rot_y as f32), vec3(w, h, d));
                all.entry((part.shape.0, part.color.0)).or_default().push(Instance::new(base * local));
            }
        }
        // What is not there any more stands empty.
        for (key, id) in &self.0 {
            if !all.contains_key(key) {
                scene[*id].0.clear();
            }
        }
        for (key, list) in all {
            if let Some(id) = self.0.get(&key) {
                scene[*id].0 = list;
                continue;
            }
            let (form, color) = key;
            let geometry = scene.geometry(match form {
                "cylinder" => shape::cylinder(0.5, 0.5, 1.0, 14),
                "cone" => shape::cone(0.5, 1.0, 14),
                "sphere" => shape::sphere(0.5, 14, 10),
                _ => shape::cuboid(1.0, 1.0, 1.0),
            });
            let material = scene.material(Material::standard(gl::hex(rgb(color))).rough(0.85));
            let instances = scene.instances(Instances(list));
            scene.add(parent, Node::many(geometry, material, instances));
            self.0.insert(key, instances);
        }
    }

    /// How many solids stand.
    pub fn count(&self, scene: &Scene) -> usize {
        self.0.values().map(|id| scene[*id].0.len()).sum()
    }
}
