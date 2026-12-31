//! A model ready to draw and to hit. The published game has GLBs made from MDLs (scripts/tf2-game/models.py,
//! scripts/tf2-assets/glb.py) with what the engine needs in `scene.extras`; this reads one, and its anim pack
//! (the reader half of render/entities/model-asset.ts). Numbers stay as the file has them: GLB space, metres,
//! whatever way the model was compiled. Which way it is turned (model-axes.ts) and how it is posed
//! (animator.ts) are the renderer's.

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Deserializer};
use serde_json::Value;

use crate::binary::{Result, err, slice, subarray, u32_at};
use crate::math::{Vec3, vec3};

#[derive(Clone, Debug, Default)]
pub struct Model {
    /// The MDL path it stands for (`scene.extras.mdl`).
    pub name: String,
    /// The skin's joints, in the order the vertices index them. Empty for a model without a skin. Every parent,
    /// vertex joint, channel, attachment and hitbox names a bone that is there, and no bone is its own ancestor;
    /// every mesh index names a vertex.
    pub bones: Vec<Bone>,
    pub meshes: Vec<Mesh>,
    pub materials: Vec<Material>,
    pub images: Vec<ModelImage>,
    /// Per skin family, the material of each slot; -1 for none.
    pub skins: Vec<Vec<i32>>,
    pub body_parts: Vec<BodyPart>,
    pub attachments: Vec<Attachment>,
    pub hitbox_sets: Vec<HitboxSet>,
    pub skinned: bool,
    pub source: SourceInfo,
    /// The sequences' clips: the anim pack's when one was added, else the model's own.
    pub clips: Vec<Clip>,
    pub sequences: Vec<SequenceDesc>,
    pub activities: BTreeMap<String, Vec<ActivityChoice>>,
    pub pose_parameters: Vec<PoseParamDesc>,
    pub weightlists: Vec<BTreeMap<String, f64>>,
    /// All of `scene.extras`, for what has no field here (ragdoll, jiggle, boneControllers).
    pub extras: Value,
}

#[derive(Clone, Debug, Default)]
pub struct Bone {
    /// As the TypeScript sees it: through [`sanitize_name`].
    pub name: String,
    pub parent: Option<usize>,
    pub translation: [f32; 3],
    /// xyzw.
    pub rotation: [f32; 4],
}

/// One primitive.
#[derive(Clone, Debug, Default)]
pub struct Mesh {
    /// Skin reference slot (`extras.slot`).
    pub slot: Option<u32>,
    /// Body group name and the submodel of it this belongs to; `None` is always drawn.
    pub bodygroup: Option<String>,
    pub sub: Option<u32>,
    /// Index into `materials`: skin family 0's.
    pub material: Option<usize>,
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    /// Empty when not skinned.
    pub joints: Vec<[u16; 4]>,
    pub weights: Vec<[f32; 4]>,
    pub indices: Vec<u32>,
}

#[derive(Clone, Debug, Default)]
pub struct Material {
    pub name: String,
    /// Indexes into `images`.
    pub base_color: Option<usize>,
    pub emissive: Option<usize>,
    pub base_color_factor: [f32; 4],
    /// "OPAQUE", "MASK" or "BLEND".
    pub alpha_mode: String,
    pub alpha_cutoff: f32,
    pub double_sided: bool,
    /// models.py's material extras (shader, translucent, phong, rimlight, ...).
    pub extras: Value,
}

#[derive(Clone, Debug, Default)]
pub struct ModelImage {
    /// Relative to the GLB (`../tex/<sha>.webp`), or `None` when embedded.
    pub uri: Option<String>,
    pub data: Option<Vec<u8>>,
    pub mime_type: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct BodyPart {
    pub name: String,
    #[serde(default, deserialize_with = "or_default")]
    pub count: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Attachment {
    pub name: String,
    pub bone_name: String,
    pub bone: Option<usize>,
    pub flags: i64,
    /// 4x4, column major, relative to the bone.
    pub local: [f64; 16],
}

#[derive(Clone, Debug, Default)]
pub struct HitboxSet {
    pub name: String,
    pub hitboxes: Vec<Hitbox>,
}

#[derive(Clone, Debug, Default)]
pub struct Hitbox {
    pub bone_name: String,
    pub bone: Option<usize>,
    /// HITGROUP_*.
    pub group: i32,
    pub min: Vec3,
    pub max: Vec3,
}

/// `scene.extras.source`: Source units, Source model space (X forward, Z up).
#[derive(Clone, Debug, Default)]
pub struct SourceInfo {
    pub eye_position: Option<Vec3>,
    pub illum_position: Option<Vec3>,
    pub hull_min: Option<Vec3>,
    pub hull_max: Option<Vec3>,
    /// Rows of GLB = M · Source model space, when the converter recorded it (the model's own, else its pack's).
    pub clip_frame: Option<[f64; 9]>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PoseParamDesc {
    pub name: String,
    #[serde(deserialize_with = "or_default")]
    pub start: f64,
    #[serde(deserialize_with = "or_default")]
    pub end: f64,
    #[serde(rename = "loop", deserialize_with = "or_default")]
    pub loop_: f64,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct ActivityChoice {
    #[serde(default)]
    pub seq: String,
    #[serde(default, deserialize_with = "or_default")]
    pub weight: f64,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SeqBlend {
    pub groupsize: Vec<Option<f64>>,
    pub params: Vec<Option<String>>,
    pub start: Vec<Option<f64>>,
    pub end: Vec<Option<f64>>,
    pub pose_keys: Option<Vec<Vec<Option<f64>>>>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct SeqLayer {
    #[serde(deserialize_with = "or_default")]
    pub seq: String,
    #[serde(deserialize_with = "or_default")]
    pub flags: f64,
    pub pose: Option<String>,
    #[serde(deserialize_with = "or_default")]
    pub start: f64,
    #[serde(deserialize_with = "or_default")]
    pub peak: f64,
    #[serde(deserialize_with = "or_default")]
    pub tail: f64,
    #[serde(deserialize_with = "or_default")]
    pub end: f64,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct SeqEvent {
    pub frame: Option<f64>,
    #[serde(deserialize_with = "or_default")]
    pub cycle: f64,
    #[serde(deserialize_with = "or_default")]
    pub event: f64,
    #[serde(rename = "type")]
    pub kind: Option<f64>,
    pub name: Option<String>,
    pub options: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SequenceDesc {
    pub name: String,
    #[serde(deserialize_with = "or_default")]
    pub flags: f64,
    pub looping: bool,
    pub delta: bool,
    pub post: bool,
    pub autoplay: bool,
    #[serde(deserialize_with = "or_default")]
    pub fps: f64,
    #[serde(deserialize_with = "or_default")]
    pub frames: f64,
    pub fade_in: Option<f64>,
    pub fade_out: Option<f64>,
    pub clips: Vec<String>,
    pub activity: Option<String>,
    pub actweight: Option<f64>,
    pub blend: Option<SeqBlend>,
    pub layers: Vec<SeqLayer>,
    pub events: Vec<SeqEvent>,
    pub weightlist: Option<f64>,
    pub hidden: bool,
    pub snap: bool,
    pub realtime: bool,
    pub world: bool,
    pub cycle_pose: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Clip {
    pub name: String,
    pub fps: f64,
    pub frames: f64,
    pub delta: bool,
    /// Units a second of root motion the clip was made with.
    pub ground_speed: f64,
    /// Seconds: the last key of any channel.
    pub duration: f32,
    pub channels: Vec<Channel>,
}

/// One track: `translations` or `rotations` is filled, one for each of `times`.
#[derive(Clone, Debug, Default)]
pub struct Channel {
    pub bone: usize,
    pub times: Vec<f32>,
    pub translations: Vec<[f32; 3]>,
    pub rotations: Vec<[f32; 4]>,
}

/// `null` (a NaN the converter could not write) reads as the default.
fn or_default<'de, D: Deserializer<'de>, T: Deserialize<'de> + Default>(d: D) -> std::result::Result<T, D::Error> {
    Ok(Option::<T>::deserialize(d)?.unwrap_or_default())
}

/// three's `PropertyBinding.sanitizeNodeName`.
pub fn sanitize_name(name: &str) -> String {
    name.chars()
        .filter(|c| !matches!(c, '[' | ']' | '.' | ':' | '/'))
        .map(|c| if c.is_whitespace() || c == '\u{feff}' { '_' } else { c })
        .collect()
}

/// Lower case, forward slashes, no leading slash.
pub fn normalize_model_path(path: &str) -> String {
    path.to_lowercase().replace('\\', "/").trim_start_matches('/').to_string()
}

impl Model {
    /// The submodel shown per body group for a `body` value (SDK body part math).
    pub fn bodygroups_from_body(&self, body: i64) -> BTreeMap<String, i64> {
        let mut out = BTreeMap::new();
        let mut base = 1i64;
        for bp in &self.body_parts {
            let count = (bp.count as i64).max(1);
            out.insert(bp.name.clone(), body.div_euclid(base) % count);
            base = base.saturating_mul(count);
        }
        out
    }

    /// The `body` value for named submodels (the inverse).
    pub fn body_from_groups(&self, groups: &BTreeMap<String, i64>) -> i64 {
        let (mut body, mut base) = (0i64, 1i64);
        for bp in &self.body_parts {
            let count = (bp.count as i64).max(1);
            let sub = groups.get(&bp.name).copied().unwrap_or(0).clamp(0, count - 1);
            body = body.saturating_add(sub.saturating_mul(base));
            base = base.saturating_mul(count);
        }
        body
    }

    pub fn skin_count(&self) -> usize {
        if self.extras.get("skins").is_some_and(|s| !s.is_null()) { self.skins.len() } else { 1 }
    }

    /// Hull in Source units (model space), for culling and placement.
    pub fn hull(&self) -> (Vec3, Vec3) {
        (
            self.source.hull_min.unwrap_or(vec3(-24.0, -24.0, 0.0)),
            self.source.hull_max.unwrap_or(vec3(24.0, 24.0, 82.0)),
        )
    }

    pub fn bone_index(&self, name: &str) -> Option<usize> {
        let name = sanitize_name(name);
        self.bones.iter().position(|b| b.name == name)
    }

    /// Reads a model channel GLB.
    pub fn from_glb(bytes: &[u8]) -> Result<Model> {
        let glb = Glb::parse(bytes)?;
        let extras = glb.scene_extras();
        let mut model = Model { name: str_of(&extras, "mdl").to_string(), skinned: false, ..Model::default() };
        let nodes = list(&glb.json, "nodes");

        // The first skinned mesh's joints are the skeleton.
        let skin =
            nodes.iter().find(|n| n.get("mesh").is_some() && n.get("skin").is_some()).and_then(|n| index(n, "skin"));
        let mut bone_of_node = HashMap::new();
        if let Some(skin) = skin {
            let joints: Vec<usize> = list(glb.item("skins", skin)?, "joints").iter().filter_map(as_index).collect();
            for (i, &node) in joints.iter().enumerate() {
                bone_of_node.insert(node, i);
            }
            let mut parent = vec![None; joints.len()];
            for (&node, &i) in &bone_of_node {
                for child in list(glb.item("nodes", node)?, "children").iter().filter_map(as_index) {
                    if let Some(&c) = bone_of_node.get(&child) {
                        parent[c] = Some(i);
                    }
                }
            }
            for (i, &node) in joints.iter().enumerate() {
                let n = glb.item("nodes", node)?;
                model.bones.push(Bone {
                    name: sanitize_name(str_of(n, "name")),
                    parent: parent[i],
                    translation: floats(n.get("translation"), [0.0; 3]),
                    rotation: floats(n.get("rotation"), [0.0, 0.0, 0.0, 1.0]),
                });
            }
            for start in 0..model.bones.len() {
                let mut at = model.bones[start].parent;
                for _ in 0..model.bones.len() {
                    at = at.and_then(|p| model.bones[p].parent);
                }
                if at.is_some() {
                    return err("glb: bones that are their own parents");
                }
            }
            model.skinned = true;
        }

        let mut budget = BUDGET;
        for node in nodes {
            let Some(mesh) = index(node, "mesh") else { continue };
            for prim in list(glb.item("meshes", mesh)?, "primitives") {
                take(&mut budget, 64)?;
                let primitive = glb.primitive(prim, &mut budget)?;
                if model.skinned && primitive.joints.iter().flatten().any(|&j| j as usize >= model.bones.len()) {
                    return err("glb: a vertex on a bone that is not there");
                }
                model.meshes.push(primitive);
            }
        }
        for m in list(&glb.json, "materials") {
            model.materials.push(glb.material(m));
        }
        for mesh in &mut model.meshes {
            mesh.material = mesh.material.filter(|&m| m < model.materials.len());
        }
        for image in list(&glb.json, "images") {
            let data = match index(image, "bufferView") {
                Some(v) => {
                    let (data, _) = glb.view(v)?;
                    take(&mut budget, data.len())?;
                    Some(data.to_vec())
                }
                None => None,
            };
            model.images.push(ModelImage {
                uri: image.get("uri").and_then(Value::as_str).map(str::to_string),
                data,
                mime_type: str_of(image, "mimeType").to_string(),
            });
        }

        model.skins = list(&extras, "skins")
            .iter()
            .map(|f| f.as_array().map_or(Vec::new(), |f| f.iter().map(|v| v.as_i64().unwrap_or(-1) as i32).collect()))
            .collect();
        model.body_parts = parse_list(&extras, "bodyparts")?;
        for a in list(&extras, "attachments") {
            let bone_name = str_of(a, "bone").to_string();
            let mut local = [0.0; 16];
            for (out, v) in local.iter_mut().zip(list(a, "local")) {
                *out = v.as_f64().unwrap_or(0.0);
            }
            model.attachments.push(Attachment {
                name: str_of(a, "name").to_string(),
                bone: model.bone_index(&bone_name),
                bone_name,
                flags: a.get("flags").and_then(Value::as_i64).unwrap_or(0),
                local,
            });
        }
        for set in list(&extras, "hitboxSets") {
            let hitboxes = list(set, "hitboxes")
                .iter()
                .map(|h| {
                    let bone_name = str_of(h, "bone").to_string();
                    Hitbox {
                        bone: model.bone_index(&bone_name),
                        bone_name,
                        group: h.get("group").and_then(Value::as_i64).unwrap_or(0) as i32,
                        min: vector(h.get("min")).unwrap_or_default(),
                        max: vector(h.get("max")).unwrap_or_default(),
                    }
                })
                .collect();
            model.hitbox_sets.push(HitboxSet { name: str_of(set, "name").to_string(), hitboxes });
        }
        let source = extras.get("source").cloned().unwrap_or_default();
        model.source = SourceInfo {
            eye_position: vector(source.get("eyePosition")),
            illum_position: vector(source.get("illumPosition")),
            hull_min: vector(source.get("hullMin")),
            hull_max: vector(source.get("hullMax")),
            clip_frame: clip_frame(&source),
        };
        model.read_animation(&extras)?;
        model.pose_parameters = parse_list(&extras, "poseParameters")?;
        model.clips = glb.clips(&mut budget, |node| bone_of_node.get(&node).copied())?;
        model.extras = extras;
        Ok(model)
    }

    fn read_animation(&mut self, extras: &Value) -> Result<()> {
        self.sequences = parse_list(extras, "sequences")?;
        self.activities = match extras.get("activities") {
            Some(a) if !a.is_null() => BTreeMap::deserialize(a).or_else(|e| err(format!("glb: activities: {e}")))?,
            _ => BTreeMap::new(),
        };
        self.weightlists = list(extras, "weightlists")
            .iter()
            .map(|w| {
                let w = w.as_object().into_iter().flatten();
                w.map(|(k, v)| (k.clone(), v.as_f64().unwrap_or(0.0))).collect()
            })
            .collect();
        Ok(())
    }

    /// Takes the sequences and clips from the model's anim pack (players and arms), as `ModelAsset` does: the
    /// pack's bones are matched to the model's by name.
    pub fn add_anim_pack(&mut self, bytes: &[u8]) -> Result<()> {
        let glb = Glb::parse(bytes)?;
        let extras = glb.scene_extras();
        let nodes = list(&glb.json, "nodes");
        let mut bones = HashMap::new();
        for (i, b) in self.bones.iter().enumerate() {
            bones.entry(b.name.as_str()).or_insert(i);
        }
        let mut budget = BUDGET;
        let clips = glb
            .clips(&mut budget, |node| bones.get(sanitize_name(str_of(nodes.get(node)?, "name")).as_str()).copied())?;
        self.clips = clips;
        self.read_animation(&extras)?;
        if extras.get("poseParameters").is_some_and(|p| !p.is_null()) {
            self.pose_parameters = parse_list(&extras, "poseParameters")?;
        }
        if self.source.clip_frame.is_none() {
            self.source.clip_frame = extras.get("source").and_then(clip_frame);
        }
        Ok(())
    }
}

/// The most numbers one file may decode to: many accessors may name the same bytes.
const BUDGET: usize = 1 << 26;

fn take(budget: &mut usize, n: usize) -> Result<()> {
    match budget.checked_sub(n) {
        Some(left) => {
            *budget = left;
            Ok(())
        }
        None => err("glb: too much data"),
    }
}

fn list<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    v.get(key).and_then(Value::as_array).map_or(&[], Vec::as_slice)
}
fn str_of<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or("")
}
fn as_index(v: &Value) -> Option<usize> {
    v.as_u64().and_then(|n| usize::try_from(n).ok())
}
fn index(v: &Value, key: &str) -> Option<usize> {
    v.get(key).and_then(as_index)
}
fn floats<const N: usize>(v: Option<&Value>, default: [f32; N]) -> [f32; N] {
    let mut out = default;
    if let Some(a) = v.and_then(Value::as_array) {
        for (o, v) in out.iter_mut().zip(a) {
            *o = v.as_f64().unwrap_or(0.0) as f32;
        }
    }
    out
}
fn vector(v: Option<&Value>) -> Option<Vec3> {
    let a = v?.as_array().filter(|a| a.len() == 3)?;
    let n = |i: usize| a[i].as_f64().unwrap_or(0.0);
    Some(vec3(n(0), n(1), n(2)))
}
fn clip_frame(source: &Value) -> Option<[f64; 9]> {
    let a = list(source, "clipFrame");
    let mut out = [0.0; 9];
    if a.len() != 9 {
        return None;
    }
    for (o, v) in out.iter_mut().zip(a) {
        *o = v.as_f64()?;
    }
    Some(out)
}
fn parse_list<T: for<'de> Deserialize<'de>>(v: &Value, key: &str) -> Result<Vec<T>> {
    list(v, key).iter().map(|x| T::deserialize(x).or_else(|e| err(format!("glb: {key}: {e}")))).collect()
}

/// A binary glTF 2.0 file: the JSON and the one buffer.
struct Glb<'a> {
    json: Value,
    bin: &'a [u8],
}

impl<'a> Glb<'a> {
    fn parse(bytes: &'a [u8]) -> Result<Glb<'a>> {
        if subarray(bytes, 0, 4) != b"glTF" || u32_at(bytes, 4)? != 2 {
            return err("glb: not a binary glTF 2.0 file");
        }
        let total = (u32_at(bytes, 8)? as usize).min(bytes.len());
        let (mut json, mut bin, mut at) = (None, &[][..], 12usize);
        while at + 8 <= total {
            let len = u32_at(bytes, at as i64)? as usize;
            let kind = u32_at(bytes, at as i64 + 4)?;
            let data = slice(bytes, at as i64 + 8, len)?;
            match kind {
                0x4E4F_534A => {
                    let v: Value = serde_json::from_slice(data).or_else(|e| err(format!("glb: {e}")))?;
                    json = Some(v);
                }
                0x004E_4942 => bin = data,
                _ => {}
            }
            at += 8 + len;
        }
        match json {
            Some(json) => Ok(Glb { json, bin }),
            None => err("glb: no JSON chunk"),
        }
    }

    fn item(&self, key: &str, i: usize) -> Result<&Value> {
        match list(&self.json, key).get(i) {
            Some(v) => Ok(v),
            None => err(format!("glb: no {key}[{i}]")),
        }
    }

    fn scene_extras(&self) -> Value {
        let scene = index(&self.json, "scene").unwrap_or(0);
        list(&self.json, "scenes").get(scene).and_then(|s| s.get("extras")).cloned().unwrap_or(Value::Null)
    }

    /// A buffer view's bytes and its stride (0: tight).
    fn view(&self, i: usize) -> Result<(&'a [u8], usize)> {
        let v = self.item("bufferViews", i)?;
        if index(v, "buffer").unwrap_or(0) != 0 {
            return err("glb: an external buffer");
        }
        let offset = index(v, "byteOffset").unwrap_or(0);
        let length = index(v, "byteLength").unwrap_or(0);
        Ok((slice(self.bin, offset as i64, length)?, index(v, "byteStride").unwrap_or(0)))
    }

    /// An accessor's numbers, `width` to an element.
    fn accessor(&self, i: usize, width: usize, budget: &mut usize) -> Result<Vec<f64>> {
        let a = self.item("accessors", i)?;
        let found = match str_of(a, "type") {
            "SCALAR" => 1,
            "VEC2" => 2,
            "VEC3" => 3,
            "VEC4" => 4,
            "MAT4" => 16,
            _ => 0,
        };
        if found != width || a.get("sparse").is_some() {
            return err(format!("glb: accessor {i} is not {width} wide, or is sparse"));
        }
        let kind = index(a, "componentType").unwrap_or(0);
        let size = match kind {
            5120 | 5121 => 1,
            5122 | 5123 => 2,
            5125 | 5126 => 4,
            _ => return err(format!("glb: component type {kind}")),
        };
        let normalized = a.get("normalized").and_then(Value::as_bool).unwrap_or(false);
        let count = index(a, "count").unwrap_or(0);
        let n = match count.checked_mul(width) {
            Some(n) => n,
            None => return err("glb: accessor count"),
        };
        take(budget, n)?;
        let Some(view) = index(a, "bufferView") else { return Ok(vec![0.0; n]) };
        let (data, stride) = self.view(view)?;
        let element = size * width;
        let stride = if stride == 0 { element } else { stride };
        let offset = index(a, "byteOffset").unwrap_or(0);
        let end =
            count.checked_sub(1).map_or(Some(0), |c| c.checked_mul(stride)?.checked_add(offset)?.checked_add(element));
        if stride < element || end.is_none_or(|e| e > data.len()) {
            return err(format!("glb: accessor {i} is past its view"));
        }
        let mut out = Vec::with_capacity(n);
        for e in 0..count {
            let at = offset + e * stride;
            for c in data[at..at + element].chunks_exact(size) {
                let v = match kind {
                    5120 => c[0] as i8 as f64,
                    5121 => c[0] as f64,
                    5122 => i16::from_le_bytes([c[0], c[1]]) as f64,
                    5123 => u16::from_le_bytes([c[0], c[1]]) as f64,
                    5125 => u32::from_le_bytes([c[0], c[1], c[2], c[3]]) as f64,
                    _ => f32::from_le_bytes([c[0], c[1], c[2], c[3]]) as f64,
                };
                out.push(match (normalized, kind) {
                    (true, 5120) => (v / 127.0).max(-1.0),
                    (true, 5121) => v / 255.0,
                    (true, 5122) => (v / 32767.0).max(-1.0),
                    (true, 5123) => v / 65535.0,
                    _ => v,
                });
            }
        }
        Ok(out)
    }

    fn arrays<const N: usize>(&self, attrs: &Value, key: &str, budget: &mut usize) -> Result<Vec<[f32; N]>> {
        let Some(a) = index(attrs, key) else { return Ok(Vec::new()) };
        let flat = self.accessor(a, N, budget)?;
        Ok(flat.as_chunks::<N>().0.iter().map(|c| std::array::from_fn(|i| c[i] as f32)).collect())
    }

    fn primitive(&self, prim: &Value, budget: &mut usize) -> Result<Mesh> {
        if index(prim, "mode").unwrap_or(4) != 4 {
            return err("glb: a primitive that is not triangles");
        }
        let attrs = prim.get("attributes").unwrap_or(&Value::Null);
        let joints: Vec<[f32; 4]> = self.arrays(attrs, "JOINTS_0", budget)?;
        let extras = prim.get("extras").unwrap_or(&Value::Null);
        let mut mesh = Mesh {
            slot: extras.get("slot").and_then(Value::as_u64).map(|v| v as u32),
            bodygroup: extras.get("bodygroup").and_then(Value::as_str).map(str::to_string),
            sub: extras.get("sub").and_then(Value::as_u64).map(|v| v as u32),
            material: index(prim, "material"),
            positions: self.arrays(attrs, "POSITION", budget)?,
            normals: self.arrays(attrs, "NORMAL", budget)?,
            uvs: self.arrays(attrs, "TEXCOORD_0", budget)?,
            joints: joints.iter().map(|j| std::array::from_fn(|i| j[i] as u16)).collect(),
            weights: self.arrays(attrs, "WEIGHTS_0", budget)?,
            indices: Vec::new(),
        };
        mesh.indices = match index(prim, "indices") {
            Some(a) => self.accessor(a, 1, budget)?.into_iter().map(|v| v as u32).collect(),
            None => (0..mesh.positions.len() as u32).collect(),
        };
        let n = mesh.positions.len();
        let others = [mesh.normals.len(), mesh.uvs.len(), mesh.joints.len(), mesh.weights.len()];
        if others.iter().any(|&m| m != 0 && m != n) || mesh.joints.len() != mesh.weights.len() {
            return err("glb: attributes of different lengths");
        }
        if mesh.indices.iter().any(|&i| i as usize >= n) {
            return err("glb: an index past the vertices");
        }
        Ok(mesh)
    }

    fn material(&self, m: &Value) -> Material {
        let textures = list(&self.json, "textures");
        let image = |t: Option<&Value>| {
            let t = textures.get(index(t?, "index")?)?;
            let webp = t.get("extensions").and_then(|e| e.get("EXT_texture_webp"));
            webp.and_then(|w| index(w, "source")).or_else(|| index(t, "source"))
        };
        let pbr = m.get("pbrMetallicRoughness").unwrap_or(&Value::Null);
        Material {
            name: str_of(m, "name").to_string(),
            base_color: image(pbr.get("baseColorTexture")),
            emissive: image(m.get("emissiveTexture")),
            base_color_factor: floats(pbr.get("baseColorFactor"), [1.0; 4]),
            alpha_mode: m.get("alphaMode").and_then(Value::as_str).unwrap_or("OPAQUE").to_string(),
            alpha_cutoff: m.get("alphaCutoff").and_then(Value::as_f64).unwrap_or(0.5) as f32,
            double_sided: m.get("doubleSided").and_then(Value::as_bool).unwrap_or(false),
            extras: m.get("extras").cloned().unwrap_or(Value::Null),
        }
    }

    /// The animations, with `bone` naming the bone a node stands for. Scale tracks are not read.
    fn clips(&self, budget: &mut usize, bone: impl Fn(usize) -> Option<usize>) -> Result<Vec<Clip>> {
        let mut out = Vec::new();
        for a in list(&self.json, "animations") {
            let extras = a.get("extras").unwrap_or(&Value::Null);
            let number = |key: &str, or: f64| extras.get(key).and_then(Value::as_f64).unwrap_or(or);
            let mut clip = Clip {
                name: str_of(a, "name").to_string(),
                fps: number("fps", 30.0),
                frames: number("frames", 1.0),
                delta: extras.get("delta").and_then(Value::as_bool).unwrap_or(false),
                ground_speed: number("groundSpeed", 0.0),
                duration: 0.0,
                channels: Vec::new(),
            };
            let samplers = list(a, "samplers");
            for c in list(a, "channels") {
                let Some(target) = c.get("target") else { continue };
                take(budget, 64)?;
                let Some(bone) = index(target, "node").and_then(&bone) else { continue };
                let width = match str_of(target, "path") {
                    "translation" => 3,
                    "rotation" => 4,
                    _ => continue,
                };
                let Some(s) = index(c, "sampler").and_then(|s| samplers.get(s)) else {
                    return err("glb: a channel without a sampler");
                };
                if str_of(s, "interpolation") == "CUBICSPLINE" {
                    return err("glb: cubic spline animation");
                }
                let (Some(input), Some(output)) = (index(s, "input"), index(s, "output")) else {
                    return err("glb: a sampler without accessors");
                };
                let times: Vec<f32> = self.accessor(input, 1, budget)?.into_iter().map(|v| v as f32).collect();
                let values = self.accessor(output, width, budget)?;
                if values.len() != times.len() * width {
                    return err("glb: a track with keys and times that differ");
                }
                let mut channel = Channel { bone, ..Channel::default() };
                if width == 3 {
                    channel.translations =
                        values.as_chunks::<3>().0.iter().map(|v| std::array::from_fn(|i| v[i] as f32)).collect();
                } else {
                    channel.rotations =
                        values.as_chunks::<4>().0.iter().map(|v| std::array::from_fn(|i| v[i] as f32)).collect();
                }
                clip.duration = clip.duration.max(times.last().copied().unwrap_or(0.0));
                channel.times = times;
                clip.channels.push(channel);
            }
            out.push(clip);
        }
        Ok(out)
    }
}
