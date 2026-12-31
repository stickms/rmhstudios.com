//! A file of the site read: its meshes, bones and clips by the renderer, and what the converter noted in it for us.

use std::rc::Rc;

use gl::gltf::{self, Joint, Prefab};
use gl::{Clip, Id, Scene, Texture};
use kit::json::{self, Raw};
use serde::Deserialize;
use tf2_loadout::jiggle::JiggleSpec;
use tf2_loadout::math::Mat4;
use tf2_loadout::models::{MaterialExtras, team_textures};
use tf2_loadout::particles::stage::ModelExtras;
use tf2_loadout::skeleton;

/// The bone of a player a cosmetic follows, and where it is on that bone.
#[derive(Clone, Debug, Deserialize)]
pub struct Attach {
    pub bone: String,
    pub pose: Mat4,
    /// Bones farther up, for a player who has not this one.
    #[serde(default)]
    pub fallbacks: Vec<Attach>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Notes {
    pub attach: Option<Attach>,
    /// Its mesh hangs on the player's own bones.
    pub bone_merge: bool,
    pub jiggle: Vec<JiggleSpec>,
}

/// A mesh that is one of several shapes, of which one is shown.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Tag {
    pub bodygroup: String,
    pub sub: i32,
}

/// One thing that is drawn: its material in the file, and which shape it is.
#[derive(Clone, Debug, Default)]
pub struct Piece {
    pub material: Option<usize>,
    pub tag: Option<Tag>,
}

pub struct Model {
    pub prefab: Prefab,
    /// For each of `Actor::meshes`, in its order.
    pub pieces: Vec<Piece>,
    pub extras: Vec<MaterialExtras>,
    pub notes: Notes,
    pub effects: Rc<ModelExtras>,
    /// The nodes that are bones, each with the bone above it as its place in this list.
    pub bones: Vec<(usize, Option<usize>)>,
    /// The pictures it is drawn with on RED, and those BLU has besides.
    pub pictures: [Vec<Id<Texture>>; 2],
}

mod raw {
    use super::{Deserialize, Raw, Tag, json};

    #[derive(Default, Deserialize)]
    #[serde(default)]
    pub struct File {
        pub scene: usize,
        pub scenes: Vec<Scene>,
        pub meshes: Vec<Mesh>,
    }
    #[derive(Deserialize)]
    pub struct Scene {
        pub extras: Option<Raw>,
    }
    #[derive(Deserialize)]
    pub struct Mesh {
        pub primitives: Vec<Primitive>,
    }
    #[derive(Deserialize)]
    pub struct Primitive {
        pub extras: Option<Raw>,
    }
    impl Primitive {
        /// Anything may be noted on a mesh. Only one with both of these is one of several shapes.
        pub fn tag(self) -> Option<Tag> {
            json::read(&self.extras?.0)
        }
    }
}

fn notes(bytes: &[u8]) -> Option<raw::File> {
    let length = u32::from_le_bytes(bytes.get(12..16)?.try_into().ok()?) as usize;
    let text = std::str::from_utf8(bytes.get(20..)?.get(..length)?).ok()?;
    json::read(text.trim_end_matches(['\0', ' ']))
}

/// The bones of all skins, in the order they are first named.
fn bones(nodes: &[Joint], skins: &[(Vec<usize>, Vec<gl::Mat4>)]) -> Vec<(usize, Option<usize>)> {
    let mut place = vec![None; nodes.len()];
    let mut out: Vec<(usize, Option<usize>)> = Vec::new();
    for joint in skins.iter().flat_map(|(joints, _)| joints) {
        if place[*joint].is_none() {
            place[*joint] = Some(out.len());
            out.push((*joint, None));
        }
    }
    for at in 0..out.len() {
        for child in &nodes[out[at].0].children {
            if let Some(child) = place[*child] {
                out[child].1 = Some(at);
            }
        }
    }
    out
}

/// `url` is where the file is from: pictures may be beside it.
pub fn read(scene: &mut Scene, bytes: &[u8], url: &str) -> Result<Model, String> {
    let mut file = gltf::read_with::<MaterialExtras>(bytes, &folder(url))?;
    let notes = notes(bytes).unwrap_or_default();
    let mut tags: Vec<Vec<Option<Tag>>> = notes
        .meshes
        .into_iter()
        .map(|mesh| mesh.primitives.into_iter().map(raw::Primitive::tag).collect())
        .collect();
    tags.resize_with(file.meshes.len(), Vec::new);
    let extras = notes.scenes.into_iter().nth(notes.scene).and_then(|scene| scene.extras);
    let extras = extras.map_or(String::new(), |extras| extras.0);

    let mut pieces = Vec::new();
    for mesh in file.nodes.iter().filter_map(|node| node.mesh) {
        let (Some(parts), Some(tags)) = (file.meshes.get(mesh), tags.get(mesh)) else { continue };
        pieces.extend(
            parts
                .iter()
                .enumerate()
                .map(|(at, part)| Piece { material: part.material, tag: tags.get(at).cloned().flatten() }),
        );
    }
    let materials: Vec<MaterialExtras> =
        file.materials.iter().map(|material| material.extras.clone().unwrap_or_default()).collect();
    let blue = team_textures(&materials);
    let mut red = Vec::new();
    for of in &file.materials {
        for map in [of.map, of.normal_map, of.rough_map, of.shade_map, of.emissive_map].into_iter().flatten() {
            if !red.contains(&map) {
                red.push(map);
            }
        }
    }
    for at in &blue {
        // No material of the file has this one by itself, so it was not known to be a colour.
        if let Some(texture) = file.textures.get_mut(*at) {
            texture.srgb = true;
        }
    }
    let bones = bones(&file.nodes, &file.skins);
    let prefab = file.keep(scene);
    let picture = |all: Vec<usize>| all.into_iter().filter_map(|at| prefab.textures.get(at).copied()).collect();
    Ok(Model {
        pictures: [picture(red), picture(blue)],
        prefab,
        pieces,
        extras: materials,
        notes: json::read(&extras).unwrap_or_default(),
        effects: Rc::new(json::read(&extras).unwrap_or_default()),
        bones,
    })
}

/// The clip of a file that has nothing else.
pub fn clip(bytes: &[u8]) -> Option<Clip> {
    let mut file = gltf::read(bytes, "").ok()?;
    (!file.clips.is_empty()).then(|| file.clips.swap_remove(0))
}

fn folder(url: &str) -> String {
    let path = url.split(['?', '#']).next().unwrap_or(url);
    path.rfind('/').map_or(String::new(), |end| path[..=end].to_owned())
}

impl Model {
    pub fn joints(&self) -> Vec<skeleton::Joint<'_>> {
        self.bones.iter().map(|(node, parent)| skeleton::Joint { name: self.name(*node), parent: *parent }).collect()
    }
    pub fn name(&self, node: usize) -> &str {
        self.prefab.nodes.get(node).map_or("", |node| &node.name)
    }

    /// Takes all of it out of the store.
    pub fn forget(&self, scene: &mut Scene) {
        for (geometry, material) in self.prefab.meshes.iter().flatten() {
            scene.drop_geometry(*geometry);
            scene.drop_material(*material);
        }
        self.prefab.materials.iter().for_each(|id| _ = scene.drop_material(*id));
        self.prefab.textures.iter().for_each(|id| _ = scene.drop_texture(*id));
    }
}
