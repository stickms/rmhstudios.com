//! Reads binary glTF 2.0 (`.glb`) as our files are: meshes, materials, WebP, PNG and JPEG pictures inside or beside
//! them, skins, clips. None of our files is packed with Draco or meshopt or has KTX2 pictures, so neither is read; a
//! file that needs an extension this does not know is refused by its name.

use serde::Deserialize;
use serde::de::DeserializeOwned;

use glam::{Mat4, Quat, Vec2, Vec3, Vec4};

use crate::anim::{Clip, Path, Smooth, Track};
use crate::geometry::{Geometry, Topology};
use crate::material::{Blend, Look, Material, Side};
use crate::pool::Id;
use crate::scene::{Node, Scene, Skin, What};
use crate::texture::{Source, Texture, Wrap};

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
    pub skins: Vec<(Vec<usize>, Vec<Mat4>)>,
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
    pub at: Vec3,
    pub rot: Quat,
    pub scale: Vec3,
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
    pub skins: Vec<(Vec<usize>, Vec<Mat4>)>,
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

pub fn read_with<E: DeserializeOwned + Clone>(bytes: &[u8], beside: &str) -> Result<Model<E>, String> {
    let word = |at: usize| bytes.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    if bytes.get(..4) != Some(b"glTF") || word(4) != Some(2) {
        return Err("not a binary glTF 2.0 file".into());
    }
    let length = word(12).ok_or("cut off")?;
    let text = bytes.get(20..20 + length).and_then(|text| std::str::from_utf8(text).ok()).ok_or("cut off")?;
    let file: raw::File<E> = kit::json::read(text.trim_end_matches(['\0', ' '])).ok_or("its JSON has another shape")?;
    const KNOWN: [&str; 6] = [
        "EXT_texture_webp",
        "KHR_materials_emissive_strength",
        "KHR_materials_unlit",
        "KHR_mesh_quantization",
        "KHR_texture_transform",
        "KHR_materials_specular",
    ];
    if let Some(name) = file.extensions_required.iter().find(|name| !KNOWN.contains(&name.as_str())) {
        return Err(format!("needs {name}"));
    }
    let start = 20 + length.next_multiple_of(4);
    let bin = word(start).and_then(|length| bytes.get(start + 8..start + 8 + length)).unwrap_or_default();
    Reader { file: &file, bin }.model(beside)
}

/// The JSON as the format has it: what we use of it.
mod raw {
    use serde::Deserialize;

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase", bound = "E: serde::de::DeserializeOwned")]
    pub struct File<E> {
        #[serde(default)]
        pub extensions_required: Vec<String>,
        #[serde(default)]
        pub scene: usize,
        #[serde(default)]
        pub scenes: Vec<Scene>,
        #[serde(default)]
        pub nodes: Vec<Node>,
        #[serde(default)]
        pub meshes: Vec<Mesh>,
        #[serde(default = "Vec::new")]
        pub materials: Vec<Material<E>>,
        #[serde(default)]
        pub textures: Vec<Texture>,
        #[serde(default)]
        pub images: Vec<Image>,
        #[serde(default)]
        pub samplers: Vec<Sampler>,
        #[serde(default)]
        pub skins: Vec<Skin>,
        #[serde(default)]
        pub animations: Vec<Animation>,
        #[serde(default)]
        pub accessors: Vec<Accessor>,
        #[serde(default)]
        pub buffer_views: Vec<View>,
    }

    #[derive(Deserialize)]
    pub struct Scene {
        #[serde(default)]
        pub nodes: Vec<usize>,
    }
    #[derive(Deserialize)]
    pub struct Node {
        pub name: Option<String>,
        #[serde(default)]
        pub children: Vec<usize>,
        pub matrix: Option<Vec<f32>>,
        pub translation: Option<[f32; 3]>,
        pub rotation: Option<[f32; 4]>,
        pub scale: Option<[f32; 3]>,
        pub mesh: Option<usize>,
        pub skin: Option<usize>,
    }
    #[derive(Deserialize)]
    pub struct Mesh {
        pub primitives: Vec<Primitive>,
    }
    #[derive(Deserialize)]
    pub struct Primitive {
        pub attributes: Attributes,
        pub indices: Option<usize>,
        pub material: Option<usize>,
        pub mode: Option<u32>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "UPPERCASE")]
    pub struct Attributes {
        pub position: Option<usize>,
        pub normal: Option<usize>,
        pub texcoord_0: Option<usize>,
        pub color_0: Option<usize>,
        pub joints_0: Option<usize>,
        pub weights_0: Option<usize>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase", bound = "E: serde::de::DeserializeOwned")]
    pub struct Material<E> {
        pub name: Option<String>,
        pub pbr_metallic_roughness: Option<Pbr>,
        pub normal_texture: Option<Map>,
        pub occlusion_texture: Option<Map>,
        pub emissive_texture: Option<Map>,
        pub emissive_factor: Option<[f32; 3]>,
        pub alpha_mode: Option<String>,
        pub alpha_cutoff: Option<f32>,
        #[serde(default)]
        pub double_sided: bool,
        pub extensions: Option<MaterialMore>,
        pub extras: Option<E>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct Pbr {
        pub base_color_factor: Option<[f32; 4]>,
        pub base_color_texture: Option<Map>,
        pub metallic_factor: Option<f32>,
        pub roughness_factor: Option<f32>,
        pub metallic_roughness_texture: Option<Map>,
    }
    #[derive(Deserialize)]
    pub struct Map {
        pub index: usize,
        pub scale: Option<f32>,
        pub extensions: Option<MapMore>,
    }
    #[derive(Deserialize)]
    pub struct MapMore {
        #[serde(rename = "KHR_texture_transform")]
        pub transform: Option<Transform>,
    }
    #[derive(Deserialize)]
    pub struct Transform {
        pub offset: Option<[f32; 2]>,
        pub scale: Option<[f32; 2]>,
    }
    #[derive(Deserialize)]
    pub struct Empty {}
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct Strength {
        pub emissive_strength: Option<f32>,
    }
    #[derive(Deserialize)]
    pub struct MaterialMore {
        #[serde(rename = "KHR_materials_unlit")]
        pub unlit: Option<Empty>,
        #[serde(rename = "KHR_materials_emissive_strength")]
        pub strength: Option<Strength>,
    }
    #[derive(Deserialize)]
    pub struct Texture {
        pub source: Option<usize>,
        pub sampler: Option<usize>,
        pub extensions: Option<TextureMore>,
    }
    #[derive(Deserialize)]
    pub struct TextureMore {
        #[serde(rename = "EXT_texture_webp")]
        pub webp: Option<Webp>,
    }
    #[derive(Deserialize)]
    pub struct Webp {
        pub source: usize,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct Image {
        pub uri: Option<String>,
        pub mime_type: Option<String>,
        pub buffer_view: Option<usize>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct Sampler {
        pub mag_filter: Option<u32>,
        pub min_filter: Option<u32>,
        pub wrap_s: Option<u32>,
        pub wrap_t: Option<u32>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct Skin {
        pub joints: Vec<usize>,
        pub inverse_bind_matrices: Option<usize>,
    }
    #[derive(Deserialize)]
    pub struct Animation {
        pub name: Option<String>,
        pub channels: Vec<Channel>,
        pub samplers: Vec<Curve>,
    }
    #[derive(Deserialize)]
    pub struct Channel {
        pub sampler: usize,
        pub target: Target,
    }
    #[derive(Deserialize)]
    pub struct Target {
        pub node: Option<usize>,
        pub path: String,
    }
    #[derive(Deserialize)]
    pub struct Curve {
        pub input: usize,
        pub output: usize,
        pub interpolation: Option<String>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct Accessor {
        pub buffer_view: Option<usize>,
        #[serde(default)]
        pub byte_offset: usize,
        pub component_type: u32,
        #[serde(default)]
        pub normalized: bool,
        pub count: usize,
        #[serde(rename = "type")]
        pub kind: String,
        pub sparse: Option<Empty>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct View {
        #[serde(default)]
        pub buffer: usize,
        #[serde(default)]
        pub byte_offset: usize,
        pub byte_length: usize,
        pub byte_stride: Option<usize>,
    }
}

struct Reader<'a, E> {
    file: &'a raw::File<E>,
    bin: &'a [u8],
}

impl<E: Clone> Reader<'_, E> {
    fn view(&self, at: usize) -> Result<&[u8], String> {
        let view = self.file.buffer_views.get(at).filter(|view| view.buffer == 0).ok_or("names a part it has not")?;
        let end = view.byte_offset.checked_add(view.byte_length).ok_or("a part without end")?;
        self.bin.get(view.byte_offset..end).ok_or_else(|| "cut off".into())
    }

    /// The numbers of an accessor, `N` for each of its things; what it has fewer of is `rest`.
    fn numbers<const N: usize>(&self, at: usize, rest: f32) -> Result<Vec<[f32; N]>, String> {
        let of = self.file.accessors.get(at).ok_or("names numbers it has not")?;
        if of.sparse.is_some() {
            return Err("has sparse numbers".into());
        }
        let parts = match of.kind.as_str() {
            "SCALAR" => 1,
            "VEC2" => 2,
            "VEC3" => 3,
            "VEC4" => 4,
            "MAT4" => 16,
            other => return Err(format!("has numbers of kind {other}")),
        };
        let size = match of.component_type {
            5120 | 5121 => 1,
            5122 | 5123 => 2,
            5125 | 5126 => 4,
            other => return Err(format!("has numbers of type {other}")),
        };
        let Some(view) = of.buffer_view else { return Ok(vec![[0.0; N]; of.count.min(1 << 24)]) };
        let bytes = self.view(view)?.get(of.byte_offset..).ok_or("cut off")?;
        let stride = self.file.buffer_views[view].byte_stride.unwrap_or(parts * size);
        if of.count > 0 && (of.count - 1).checked_mul(stride).is_none_or(|from| from + parts * size > bytes.len()) {
            return Err("cut off".into());
        }
        let one = |b: &[u8]| {
            let (value, most) = match of.component_type {
                5120 => (f32::from(b[0] as i8), 127.0),
                5121 => (f32::from(b[0]), 255.0),
                5122 => (f32::from(i16::from_le_bytes([b[0], b[1]])), 32767.0),
                5123 => (f32::from(u16::from_le_bytes([b[0], b[1]])), 65535.0),
                5125 => return u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32,
                _ => return f32::from_le_bytes([b[0], b[1], b[2], b[3]]),
            };
            if of.normalized { (value / most).max(-1.0) } else { value }
        };
        let thing = |i: usize| {
            std::array::from_fn(|part| if part < parts { one(&bytes[i * stride + part * size..]) } else { rest })
        };
        Ok((0..of.count).map(thing).collect())
    }

    /// Whole numbers, which a float does not hold above 16 million.
    fn index(&self, at: usize) -> Result<Vec<u32>, String> {
        let of = self.file.accessors.get(at).ok_or("names numbers it has not")?;
        if of.component_type != 5125 {
            return Ok(self.numbers::<1>(at, 0.0)?.into_iter().map(|[i]| i as u32).collect());
        }
        let view = of.buffer_view.ok_or("has an index without numbers")?;
        let bytes =
            self.view(view)?.get(of.byte_offset..).and_then(|b| b.get(..of.count.checked_mul(4)?)).ok_or("cut off")?;
        Ok(bytes.as_chunks::<4>().0.iter().map(|b| u32::from_le_bytes(*b)).collect())
    }

    fn part(&self, of: &raw::Primitive) -> Result<Part, String> {
        let has = &of.attributes;
        let mut geometry = Geometry {
            topology: match of.mode.unwrap_or(4) {
                4 => Topology::Triangles,
                1 => Topology::Lines,
                0 => Topology::Points,
                other => return Err(format!("has primitives of mode {other}")),
            },
            ..Geometry::default()
        };
        let at = has.position.ok_or("has a mesh without corners")?;
        geometry.positions = self.numbers::<3>(at, 0.0)?.into_iter().map(Vec3::from).collect();
        if let Some(at) = has.normal {
            geometry.normals = self.numbers::<3>(at, 0.0)?.into_iter().map(Vec3::from).collect();
        }
        if let Some(at) = has.texcoord_0 {
            geometry.uvs = self.numbers::<2>(at, 0.0)?.into_iter().map(Vec2::from).collect();
        }
        if let Some(at) = has.color_0 {
            geometry.colors = self.numbers::<4>(at, 1.0)?.into_iter().map(Vec4::from).collect();
        }
        if let (Some(joints), Some(weights)) = (has.joints_0, has.weights_0) {
            geometry.joints = self.numbers::<4>(joints, 0.0)?.into_iter().map(|j| j.map(|j| j as u16)).collect();
            let even = |w: [f32; 4]| {
                let sum: f32 = w.iter().sum();
                Vec4::from(w) / if sum > 0.0 { sum } else { 1.0 }
            };
            geometry.weights = self.numbers::<4>(weights, 0.0)?.into_iter().map(even).collect();
        }
        if let Some(at) = of.indices {
            geometry.index = self.index(at)?;
            if geometry.index.iter().any(|i| *i as usize >= geometry.positions.len()) {
                return Err("names a corner it has not".into());
            }
        }
        if geometry.normals.is_empty() && geometry.topology == Topology::Triangles {
            geometry = geometry.unshared();
            geometry.compute_normals();
        }
        Ok(Part { geometry, material: of.material })
    }

    fn stuff(&self, of: &raw::Material<E>) -> Stuff<E> {
        let mut material = Material { metalness: 1.0, ..Material::default() };
        let (mut map, mut rough_map) = (None, None);
        let more = of.extensions.as_ref();
        if let Some(pbr) = &of.pbr_metallic_roughness {
            let [r, g, b, a] = pbr.base_color_factor.unwrap_or([1.0; 4]);
            (material.color, material.opacity) = (Vec3::new(r, g, b), a);
            material.metalness = pbr.metallic_factor.unwrap_or(1.0);
            material.roughness = pbr.roughness_factor.unwrap_or(1.0);
            map = pbr.base_color_texture.as_ref().map(|map| map.index);
            rough_map = pbr.metallic_roughness_texture.as_ref().map(|map| map.index);
            let moved = pbr.base_color_texture.as_ref().and_then(|map| map.extensions.as_ref()?.transform.as_ref());
            if let Some(moved) = moved {
                let ([sx, sy], [x, y]) = (moved.scale.unwrap_or([1.0; 2]), moved.offset.unwrap_or_default());
                material.uv = Vec4::new(sx, sy, x, y);
            }
        }
        if more.is_some_and(|more| more.unlit.is_some()) {
            material.look = Look::Basic;
        }
        let strength = more.and_then(|more| more.strength.as_ref()?.emissive_strength).unwrap_or(1.0);
        material.emissive = Vec3::from(of.emissive_factor.unwrap_or_default()) * strength;
        match of.alpha_mode.as_deref() {
            Some("BLEND") => material.blend = Blend::Alpha,
            Some("MASK") => material.cutoff = of.alpha_cutoff.unwrap_or(0.5),
            _ => {}
        }
        if of.double_sided {
            material.side = Side::Both;
        }
        material.normal_scale = of.normal_texture.as_ref().and_then(|map| map.scale).unwrap_or(1.0);
        let index = |map: &Option<raw::Map>| map.as_ref().map(|map| map.index);
        Stuff {
            name: of.name.clone().unwrap_or_default(),
            material,
            map,
            normal_map: index(&of.normal_texture),
            rough_map,
            shade_map: index(&of.occlusion_texture),
            emissive_map: index(&of.emissive_texture),
            extras: of.extras.clone(),
        }
    }

    fn texture(&self, of: &raw::Texture, beside: &str) -> Result<Texture, String> {
        let source = of.extensions.as_ref().and_then(|more| more.webp.as_ref()).map(|webp| webp.source).or(of.source);
        let image = source.and_then(|at| self.file.images.get(at)).ok_or("has a texture without a picture")?;
        let source = match (&image.uri, image.buffer_view) {
            (_, Some(view)) => {
                Source::Encoded(self.view(view)?.to_vec(), image.mime_type.clone().unwrap_or("image/png".into()))
            }
            (Some(uri), _) if uri.contains(':') || uri.starts_with('/') => Source::Url(uri.clone()),
            (Some(uri), _) => Source::Url(format!("{beside}{uri}")),
            _ => return Err("has a picture without a file".into()),
        };
        let sampler = of.sampler.and_then(|at| self.file.samplers.get(at));
        let wrap = |wrap: Option<u32>| match wrap {
            Some(33071) => Wrap::Clamp,
            Some(33648) => Wrap::Mirror,
            _ => Wrap::Repeat,
        };
        let mut texture = Texture::new(source);
        texture.flip = false;
        texture.srgb = false;
        texture.wrap = (wrap(sampler.and_then(|s| s.wrap_s)), wrap(sampler.and_then(|s| s.wrap_t)));
        texture.smooth = sampler.and_then(|s| s.mag_filter) != Some(9728);
        texture.mips = texture.smooth && !matches!(sampler.and_then(|s| s.min_filter), Some(9728 | 9729));
        Ok(texture)
    }

    fn model(&self, beside: &str) -> Result<Model<E>, String> {
        let file = self.file;
        let mut nodes: Vec<Joint> = Vec::with_capacity(file.nodes.len());
        let mut names = std::collections::BTreeSet::new();
        for (i, node) in file.nodes.iter().enumerate() {
            if node.children.iter().any(|child| *child >= file.nodes.len()) {
                return Err("names a node it has not".into());
            }
            let base = node.name.clone().unwrap_or_else(|| format!("node_{i}"));
            // Clips find a node by its name, so no two have one (as GLTFLoader does it).
            let (mut name, mut n) = (base.clone(), 0);
            while !names.insert(name.clone()) {
                n += 1;
                name = format!("{base}_{n}");
            }
            let (mut at, mut rot, mut scale) = (Vec3::ZERO, Quat::IDENTITY, Vec3::ONE);
            if let Some(m) = node.matrix.as_ref().filter(|m| m.len() == 16) {
                (scale, rot, at) = Mat4::from_cols_slice(m).to_scale_rotation_translation();
            }
            at = node.translation.map_or(at, Vec3::from);
            rot = node.rotation.map_or(rot, |q| Quat::from_array(q).normalize());
            scale = node.scale.map_or(scale, Vec3::from);
            nodes.push(Joint {
                name,
                at,
                rot,
                scale,
                children: node.children.clone(),
                mesh: node.mesh,
                skin: node.skin,
            });
        }
        let mut parents = vec![0; nodes.len()];
        nodes.iter().flat_map(|node| &node.children).for_each(|child| parents[*child] += 1);
        if parents.iter().any(|n| *n > 1) {
            return Err("has a node with two parents".into());
        }
        let scene = file.scenes.get(file.scene).map(|scene| scene.nodes.clone());
        let roots = scene.unwrap_or_else(|| (0..nodes.len()).filter(|i| parents[*i] == 0).collect());
        if roots.iter().any(|root| parents.get(*root) != Some(&0)) {
            return Err("begins at a node that is not a root".into());
        }

        let mut meshes = Vec::with_capacity(file.meshes.len());
        for mesh in &file.meshes {
            meshes.push(mesh.primitives.iter().map(|part| self.part(part)).collect::<Result<Vec<_>, _>>()?);
        }
        let mut textures = Vec::with_capacity(file.textures.len());
        for texture in &file.textures {
            textures.push(self.texture(texture, beside)?);
        }
        let mut skins = Vec::with_capacity(file.skins.len());
        for skin in &file.skins {
            if skin.joints.iter().any(|joint| *joint >= nodes.len()) {
                return Err("names a bone it has not".into());
            }
            let mut inverse = match skin.inverse_bind_matrices {
                Some(at) => self.numbers::<16>(at, 0.0)?.iter().map(Mat4::from_cols_array).collect(),
                None => Vec::new(),
            };
            inverse.resize(skin.joints.len(), Mat4::IDENTITY);
            skins.push((skin.joints.clone(), inverse));
        }
        let mut clips = Vec::with_capacity(file.animations.len());
        for clip in &file.animations {
            clips.push(self.clip(clip, &nodes)?);
        }
        let mut model = Model { meshes, materials: Vec::new(), textures, nodes, roots, skins, clips };
        for of in &file.materials {
            let stuff = self.stuff(of);
            let maps = [stuff.map, stuff.emissive_map, stuff.normal_map, stuff.rough_map, stuff.shade_map];
            for (i, map) in maps.into_iter().enumerate() {
                let texture =
                    map.map(|map| model.textures.get_mut(map).ok_or("names a texture it has not")).transpose()?;
                if let Some(texture) = texture.filter(|_| i < 2) {
                    texture.srgb = true;
                }
            }
            model.materials.push(stuff);
        }
        Ok(model)
    }

    fn clip(&self, of: &raw::Animation, nodes: &[Joint]) -> Result<Clip, String> {
        let mut tracks = Vec::with_capacity(of.channels.len());
        for channel in &of.channels {
            let path = match channel.target.path.as_str() {
                "translation" => Path::At,
                "rotation" => Path::Rot,
                "scale" => Path::Scale,
                _ => continue,
            };
            let Some(node) = channel.target.node.and_then(|at| nodes.get(at)) else { continue };
            let curve = of.samplers.get(channel.sampler).ok_or("names a curve it has not")?;
            tracks.push(Track {
                node: node.name.clone(),
                path,
                smooth: match curve.interpolation.as_deref() {
                    Some("STEP") => Smooth::Step,
                    Some("CUBICSPLINE") => Smooth::Cubic,
                    _ => Smooth::Linear,
                },
                times: self.numbers::<1>(curve.input, 0.0)?.into_iter().map(|[t]| t).collect(),
                values: self.numbers::<4>(curve.output, 0.0)?.into_iter().map(Vec4::from).collect(),
            });
        }
        let duration = tracks.iter().filter_map(|track| track.times.last()).fold(0.0, |most: f32, t| most.max(*t));
        Ok(Clip { name: of.name.clone().unwrap_or_default(), duration, tracks, additive: false })
    }
}

impl<E> Model<E> {
    /// Puts what it is made of into a scene's store. Look at `materials` and their `extras` before.
    pub fn keep(self, scene: &mut Scene) -> Prefab {
        let textures: Vec<Id<Texture>> = self.textures.into_iter().map(|texture| scene.texture(texture)).collect();
        let map = |at: Option<usize>| at.and_then(|at| textures.get(at).copied());
        let materials: Vec<Id<Material>> = self
            .materials
            .into_iter()
            .map(|of| {
                scene.material(Material {
                    map: map(of.map),
                    normal_map: map(of.normal_map),
                    rough_map: map(of.rough_map),
                    shade_map: map(of.shade_map),
                    emissive_map: map(of.emissive_map),
                    ..of.material
                })
            })
            .collect();
        // Vertex colours are used wherever a part has them, so such a part has a material that says so.
        let mut plain = None;
        let mut colored: Vec<(Option<usize>, Id<Material>)> = Vec::new();
        let mut meshes = Vec::with_capacity(self.meshes.len());
        for parts in self.meshes {
            let mut all = Vec::with_capacity(parts.len());
            for part in parts {
                let base = part.material.and_then(|at| materials.get(at).copied());
                let mut material = base.unwrap_or_else(|| {
                    *plain.get_or_insert_with(|| scene.material(Material { metalness: 1.0, ..Material::default() }))
                });
                if !part.geometry.colors.is_empty() {
                    let had = colored.iter().find(|(of, _)| *of == part.material).map(|(_, id)| *id);
                    material = had.unwrap_or_else(|| {
                        let new = scene[material].clone().vertex_colors();
                        let new = scene.material(new);
                        colored.push((part.material, new));
                        new
                    });
                }
                all.push((scene.geometry(part.geometry), material));
            }
            meshes.push(all);
        }
        Prefab {
            meshes,
            materials,
            textures,
            clips: self.clips,
            nodes: self.nodes,
            roots: self.roots,
            skins: self.skins,
        }
    }
}

impl Prefab {
    /// A copy with bones of its own. Its meshes cast and take shadows.
    pub fn spawn(&self, scene: &mut Scene, parent: impl Into<Option<Id<Node>>>) -> Actor {
        let root = scene.add(parent, Node::group());
        let nodes: Vec<Id<Node>> = self
            .nodes
            .iter()
            .map(|of| {
                let mut node = Node::group().named(&of.name);
                (node.at, node.rot, node.scale) = (of.at, of.rot, of.scale);
                scene.add(None, node)
            })
            .collect();
        for (of, id) in self.nodes.iter().zip(&nodes) {
            for child in &of.children {
                scene.put(nodes[*child], *id);
            }
        }
        for at in &self.roots {
            scene.put(nodes[*at], root);
        }
        let skins: Vec<Id<Skin>> = self
            .skins
            .iter()
            .map(|(joints, inverse)| {
                scene.skin(Skin { joints: joints.iter().map(|at| nodes[*at]).collect(), inverse: inverse.clone() })
            })
            .collect();
        let mut meshes = Vec::new();
        for (of, id) in self.nodes.iter().zip(&nodes) {
            let Some(parts) = of.mesh.and_then(|at| self.meshes.get(at)) else { continue };
            let skin = of.skin.and_then(|at| skins.get(at).copied());
            // One part is drawn by the node itself, several by children of it.
            if let [(geometry, material)] = parts[..] {
                let node = &mut scene[*id];
                node.what = What::Mesh(geometry, material);
                (node.casts, node.receives, node.skin) = (true, true, skin);
                meshes.push(*id);
                continue;
            }
            for (geometry, material) in parts {
                let mut node = Node::mesh(*geometry, *material).solid();
                node.skin = skin;
                meshes.push(scene.add(*id, node));
            }
        }
        // Nodes of another scene of the file.
        for (i, id) in nodes.iter().enumerate() {
            if scene.get(*id).is_some_and(|node| node.parent.is_none()) && !self.roots.contains(&i) {
                scene.put(*id, root);
                scene[*id].visible = false;
            }
        }
        Actor { root, nodes, meshes }
    }
}

impl Actor {
    /// Takes it out of the scene, its bones too.
    pub fn remove(&self, scene: &mut Scene) {
        for mesh in &self.meshes {
            if let Some(skin) = scene.get(*mesh).and_then(|node| node.skin) {
                scene.drop_skin(skin);
            }
        }
        scene.remove(self.root);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Mixer;

    fn file(name: &str) -> Vec<u8> {
        std::fs::read(format!("{}/../../../public/kowloon/fighter/{name}.glb", env!("CARGO_MANIFEST_DIR"))).unwrap()
    }

    #[test]
    fn a_fighter_stands_on_its_bones_and_moves() {
        let model = read(&file("ybot"), "/kowloon/fighter/").unwrap();
        assert_eq!((model.meshes.len(), model.skins.len(), model.materials.len()), (2, 2, 2));
        let mut scene = Scene::new();
        let kit = model.keep(&mut scene);
        let one = kit.spawn(&mut scene, None);
        scene.settle(one.root);
        // In centimetres. At rest each bone undoes its own way: the mesh is where the file has it.
        let height = |scene: &Scene| {
            let mut most = f32::MIN;
            for mesh in &one.meshes {
                let node = &scene[*mesh];
                let What::Mesh(geometry, _) = node.what else { panic!() };
                let (geometry, skin) = (&scene[geometry], &scene[node.skin.unwrap()]);
                for (i, p) in geometry.positions.iter().enumerate() {
                    let placed: Vec3 = (0..4)
                        .map(|k| {
                            let j = usize::from(geometry.joints[i][k]);
                            (scene[skin.joints[j]].world * skin.inverse[j]).transform_point3(*p)
                                * geometry.weights[i][k]
                        })
                        .sum();
                    most = most.max(placed.y);
                }
            }
            most
        };
        let stands = height(&scene);
        assert!((150.0..220.0).contains(&stands), "{stands}");
        let fall = read(&file("ko"), "").unwrap().clips.remove(0);
        assert!(fall.duration > 1.0 && fall.tracks.len() > 40);
        let mut mixer = Mixer::new(one.root);
        let at = mixer.add(&scene, fall);
        let action = mixer.play(at);
        (action.loops, action.holds) = (false, true);
        mixer.update(&mut scene, 60.0);
        scene.settle(one.root);
        let lies = height(&scene);
        assert!(lies < stands * 0.6, "{lies} of {stands}");
        one.remove(&mut scene);
        assert!(scene.get(one.nodes[0]).is_none());
    }

    #[test]
    fn a_broken_file_is_refused() {
        let whole = file("hit");
        assert!(read(&whole, "").is_ok());
        for cut in [0, 11, 19, 400, whole.len() / 2, whole.len() - 1] {
            assert!(read(&whole[..cut], "").is_err(), "{cut}");
        }
    }
}
