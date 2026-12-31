//! A model that stands in the scene, with materials of its own, so that its paint and its team are nobody else's.

use std::rc::Rc;

use gl::gltf::Actor;
use gl::{Blend, Id, Mat4, Material, Node, Scene, Shader, Texture, Vec3, What};
use tf2_loadout::bodygroups;
use tf2_loadout::catalog::Bodygroups;
use tf2_loadout::models::{Team, war_paint_material};

use crate::model::Model;
use crate::space::{Extent, around};

/// The view draws all of a model. The picture of how far everything is, which soft particles fade by, is made of what
/// is solid alone.
pub const SEEN: u32 = 1;
pub const SOLID: u32 = 2;

/// The shaders of the models: as the renderer has them, and with the game's paint.
#[derive(Clone, Copy)]
pub struct Shaders {
    plain: Id<Shader>,
    paint: Id<Shader>,
}

/// 1 while the picture of distances is made.
pub const WANTS_DEPTH: &str = "uWantsDepth";

impl Shaders {
    pub fn new(scene: &mut Scene) -> Self {
        scene.uniforms.set(WANTS_DEPTH, 0.0);
        let plain = Shader {
            fragment_head: "uniform float uWantsDepth;\n".into(),
            output: "if (uWantsDepth > 0.5) light = vec3(depth);\n".into(),
            ..Shader::default()
        };
        // The game's own (vertexlit_and_unlit_generic_ps2x.fxc, BLENDTINTBYBASEALPHA): the picture's alpha says where
        // paint goes.
        let paint = Shader {
            fragment_head: [&plain.fragment_head, "uniform vec3 uPaint;\nuniform vec2 uPaintHow;\n"].concat(),
            color: "#ifdef MAP\n\
                vec4 own = texture(uMap, uv);\n\
                vec3 painted = mix(own.rgb * uPaint, uPaint, uPaintHow.x);\n\
                base.rgb = uColor.rgb * mix(own.rgb, painted, mix(1.0, own.a, uPaintHow.y));\n\
                #endif\n"
                .into(),
            ..plain.clone()
        };
        Self { plain: scene.shader(plain), paint: scene.shader(paint) }
    }
}

/// How one is to look.
#[derive(Clone, Copy)]
pub struct Look<'a> {
    pub team: Team,
    /// `#rrggbb`.
    pub tint: Option<&'a str>,
    /// A war paint's picture, over the weapon's own.
    pub paint: Option<Id<Texture>>,
    pub festive: bool,
    /// Which shape of each group is seen.
    pub shapes: &'a Bodygroups,
}

struct Own {
    /// Its number in the file.
    number: Option<usize>,
    /// As the file has it.
    first: Material,
    id: Id<Material>,
}

pub struct Figure {
    pub model: Rc<Model>,
    pub actor: Actor,
    materials: Vec<Own>,
    /// Bones it brought that hang on another figure now.
    pub moved: Vec<Id<Node>>,
    /// By the names of its nodes in small letters, for effects that hang on them.
    names: Vec<(String, Id<Node>)>,
    /// Around each mesh, where the mesh is.
    boxes: Vec<(Id<Node>, Extent)>,
}

impl Figure {
    pub fn new(scene: &mut Scene, model: Rc<Model>, parent: Id<Node>, shaders: Shaders) -> Self {
        let actor = model.prefab.spawn(scene, parent);
        let mut materials: Vec<(Id<Material>, Own)> = Vec::new();
        for (mesh, piece) in actor.meshes.iter().zip(&model.pieces) {
            let What::Mesh(geometry, had) = scene[*mesh].what else { continue };
            let known = materials.iter().find(|(from, _)| *from == had).map(|(_, own)| own.id);
            let own = known.unwrap_or_else(|| {
                let mut first = scene[had].clone();
                let paints = piece.material.and_then(|at| model.extras.get(at)).is_some_and(|extras| extras.tint);
                first.shader = Some(if paints { shaders.paint } else { shaders.plain });
                let id = scene.material(first.clone());
                materials.push((had, Own { number: piece.material, first, id }));
                id
            });
            let node = &mut scene[*mesh];
            node.what = What::Mesh(geometry, own);
            // A pose takes limbs out of the box they have at rest.
            (node.casts, node.receives, node.culled) = (false, false, false);
        }
        let names = actor.nodes.iter().enumerate().map(|(at, id)| (model.name(at).to_lowercase(), *id)).collect();
        // Clips and bones are found by name among all that hangs on a player, so only the player's own have one there.
        let materials = materials.into_iter().map(|(_, own)| own).collect();
        Self { model, actor, materials, moved: Vec::new(), names, boxes: Vec::new() }
    }

    /// Takes the names away from its nodes: it hangs on another.
    pub fn unname(&self, scene: &mut Scene) {
        for id in &self.actor.nodes {
            scene[*id].name.clear();
        }
    }

    /// A node by the name it has in the file, in small letters.
    pub fn node(&self, scene: &Scene, name: &str) -> Option<Id<Node>> {
        self.names.iter().find(|(had, id)| had == name && scene.get(*id).is_some()).map(|(_, id)| *id)
    }

    pub fn is_skinned(&self) -> bool {
        !self.model.prefab.skins.is_empty()
    }

    /// Measures it as it stands now. Of one with bones that is kept: it is measured once, as three.js does it.
    pub fn measure(&mut self, scene: &Scene) {
        let one = |mesh: &Id<Node>| {
            let extent = around(scene, *mesh);
            let node = &scene[*mesh];
            let hangs = node.skin.is_some();
            (*mesh, if hangs { extent.moved(&node.world.inverse()) } else { extent })
        };
        self.boxes = self.actor.meshes.iter().map(one).collect();
    }

    /// Around all of it in the world. Shapes that are not shown count, so that a hat changes nothing in the framing.
    pub fn extent(&self, scene: &Scene) -> Extent {
        self.boxes.iter().fold(Extent::EMPTY, |all, (mesh, own)| {
            let at = scene.get(*mesh).map_or(Mat4::IDENTITY, |node| node.world);
            all.join(own.moved(&at))
        })
    }

    /// Dresses it. One of BLU's pictures that is not `ready` is RED's for now.
    pub fn dress(&self, scene: &mut Scene, look: &Look, ready: impl Fn(Id<Texture>) -> bool) {
        let textures = &self.model.prefab.textures;
        let extras = |own: &Own| own.number.and_then(|at| self.model.extras.get(at)).cloned().unwrap_or_default();
        let all: Vec<_> = self.materials.iter().map(|own| (own, extras(own))).collect();
        let weapon = look.paint.and_then(|paint| {
            let at = war_paint_material(all.iter().map(|(own, extras)| (extras, own.first.map.is_some())))?;
            Some((at, paint))
        });
        for (at, (own, extras)) in all.iter().enumerate() {
            let picture = |at: usize| textures.get(at).copied();
            let dress = extras.dress(look.team, look.tint, |at| picture(at).is_some_and(&ready));
            let material = &mut scene[own.id];
            material.map = dress.map.and_then(picture).or(own.first.map);
            if let Some((_, paint)) = weapon.filter(|(weapon, _)| *weapon == at) {
                material.map = Some(paint);
            }
            material.emissive_map = dress.emissive.and_then(picture).or(own.first.emissive_map);
            let vec = |[r, g, b]: [f64; 3]| Vec3::new(r as f32, g as f32, b as f32);
            material.color = dress.color.map_or(own.first.color, vec);
            if let Some(paint) = dress.paint {
                let how = gl::vec2(paint.replace as f32, f32::from(u8::from(paint.masked)));
                material.uniforms.set("uPaint", vec(paint.color));
                material.uniforms.set("uPaintHow", how);
            }
        }
        for (mesh, piece) in self.actor.meshes.iter().zip(&self.model.pieces) {
            let shape = piece.tag.as_ref().is_none_or(|tag| bodygroups::shows(look.shapes, &tag.bodygroup, tag.sub));
            let lights = piece.material.and_then(|at| self.model.extras.get(at)).is_none_or(|e| e.seen(look.festive));
            let What::Mesh(_, material) = scene[*mesh].what else { continue };
            let solid = scene[material].blend == Blend::None;
            // Not `visible`: what hangs under a mesh would go with it.
            scene[*mesh].layers = match (shape && lights, solid) {
                (false, _) => 0,
                (_, true) => SEEN | SOLID,
                _ => SEEN,
            };
        }
    }

    pub fn remove(&self, scene: &mut Scene) {
        self.moved.iter().for_each(|bone| scene.remove(*bone));
        self.actor.remove(scene);
        self.materials.iter().for_each(|own| _ = scene.drop_material(own.id));
    }
}
