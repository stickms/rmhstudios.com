//! A model channel model and everything derived from it once (render/entities/model-asset.ts): the bind frame, the
//! materials, the skeleton's bind pose, the bound clips, sequences and activities, and the attachments. Whoever reads
//! the GLB hands over a [`Model`] and the JSON of `scene.extras`.

use super::animator::{AnimData, AnimSet, Animator, Seq, SequenceOptions};
use super::math::{Mat4, Quat, V3, mat_from, mul, position};
use super::model_material::{GltfMaterial, MaterialDesc, ModelMaterialExtras, material_desc};
use crate::model_axes::{
    Bounds3, animated_frame, check_posed_frame, frame_matrix_for, implied_bind_rotation, model_frame,
};
use serde::Deserialize;
use source_formats::math::Vec3;
pub use source_formats::model::normalize_model_path;
use source_formats::model::{Material, Model};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// One `mdl/index.json` entry.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ModelIndexEntry {
    pub glb: Option<String>,
    pub anims: Option<String>,
    pub kind: Option<String>,
    pub skinned: Option<bool>,
    pub pose_parameters: Option<Vec<String>>,
}

/// The .phy's bodies and joints (`scene.extras.ragdoll`, scripts/tf2-game/ragdoll.py).
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct RagdollDesc {
    pub solids: Vec<RagdollSolid>,
    pub constraints: Vec<RagdollConstraint>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct RagdollSolid {
    pub bone: String,
    pub mass: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct RagdollConstraint {
    pub parent: usize,
    pub child: usize,
    pub x: [f64; 2],
    pub y: [f64; 2],
    pub z: [f64; 2],
}

#[derive(Clone, Debug)]
pub struct AttachmentDesc {
    pub name: String,
    pub bone: String,
    pub local: Mat4,
    /// In the model's bind space (loadout items), used when no bone of that name is found.
    pub bind: Option<Mat4>,
}

pub struct ModelAsset {
    pub mdl: String,
    /// As read, with the anim pack already added (`Model::add_anim_pack`).
    pub model: Model,
    pub ragdoll: Option<RagdollDesc>,
    /// GLB space to renderer model space.
    pub frame: Mat4,
    pub materials: Vec<MaterialDesc>,
    pub bone_names: Vec<String>,
    pub parents: Vec<Option<usize>>,
    /// The bones, parents before children.
    pub order: Vec<usize>,
    pub rest_pos: Vec<[f32; 3]>,
    pub rest_quat: Vec<[f32; 4]>,
    pub inverse_bind: Vec<Mat4>,
    pub anim: Option<Arc<AnimSet>>,
    pub attachments: HashMap<String, AttachmentDesc>,
    pub skinned: bool,
}

/// A GLB material and its extras as the shader reads them; `has_map` is whether its texture is there.
pub fn gltf_material(m: &Material) -> GltfMaterial {
    let c = m.base_color_factor;
    GltfMaterial {
        name: m.name.clone(),
        has_map: m.base_color.is_some(),
        color: Some([c[0].into(), c[1].into(), c[2].into()]),
        alpha_cutoff: if m.alpha_mode == "MASK" { m.alpha_cutoff.into() } else { 0.0 },
        double_sided: m.double_sided,
        extras: ModelMaterialExtras::deserialize(&m.extras).unwrap_or_default(),
    }
}

fn wide_quat(q: [f32; 4]) -> Quat {
    q.map(f64::from)
}

/// Parents before children, whatever order the file lists them in.
fn parents_first(parents: &[Option<usize>]) -> Vec<usize> {
    let mut out = Vec::with_capacity(parents.len());
    let mut done = vec![false; parents.len()];
    for i in 0..parents.len() {
        let mut chain = Vec::new();
        let mut at = Some(i);
        while let Some(b) = at.filter(|&b| !done[b]) {
            done[b] = true;
            chain.push(b);
            at = parents[b].filter(|&p| p < parents.len());
        }
        out.extend(chain.into_iter().rev());
    }
    out
}

/// Bone matrices from local poses, under `base`.
pub fn pose_matrices(
    order: &[usize],
    parents: &[Option<usize>],
    pos: &[[f32; 3]],
    quat: &[[f32; 4]],
    base: &Mat4,
    out: &mut [Mat4],
) {
    for &i in order {
        let local = mat_from(pos[i].map(f64::from), wide_quat(quat[i]));
        let parent = parents[i].map_or(*base, |p| out[p]);
        out[i] = mul(&parent, &local);
    }
}

fn hull_of(model: &Model) -> Option<(V3, V3)> {
    let v = |v: Vec3| [v.x, v.y, v.z];
    Some((v(model.source.hull_min?), v(model.source.hull_max?)))
}

/// An idle-like absolute sequence, the probe for the posed frame.
fn idle_sequence(set: &AnimSet) -> Option<&Seq> {
    let mut first = None;
    for s in &set.sequences {
        if s.delta || s.hidden {
            continue;
        }
        first.get_or_insert(s);
        let act = s.activity.as_deref().unwrap_or("");
        let name = s.name.to_lowercase();
        if act == "ACT_IDLE"
            || act.starts_with("ACT_MP_STAND_")
            || act.ends_with("_VM_IDLE")
            || name.starts_with("idle")
            || name.starts_with("ref")
        {
            return Some(s);
        }
    }
    first
}

impl ModelAsset {
    pub fn new(mdl: &str, model: Model) -> ModelAsset {
        let bone_names: Vec<String> = model.bones.iter().map(|b| b.name.clone()).collect();
        let parents: Vec<Option<usize>> = model.bones.iter().map(|b| b.parent).collect();
        let order = parents_first(&parents);
        let rest_pos: Vec<[f32; 3]> = model.bones.iter().map(|b| b.translation).collect();
        let rest_quat: Vec<[f32; 4]> = model.bones.iter().map(|b| b.rotation).collect();
        let skinned = !model.bones.is_empty() && model.meshes.iter().any(|m| !m.joints.is_empty());

        let mut world = vec![Mat4::IDENTITY; bone_names.len()];
        pose_matrices(&order, &parents, &rest_pos, &rest_quat, &Mat4::IDENTITY, &mut world);
        let inverse_bind = world.iter().map(super::math::invert).collect();

        let known = model.source.clip_frame.filter(|f| f.iter().all(|v| v.is_finite()));
        let bounds = Bounds3::of(model.meshes.iter().flat_map(|m| m.positions.iter().map(|p| p.map(f64::from))));
        let hull = hull_of(&model);
        let frame = match &known {
            Some(f) => frame_matrix_for(f),
            None => model_frame(hull, bounds, skinned, None).1,
        };

        let materials = model.materials.iter().map(|m| material_desc(&gltf_material(m))).collect();
        let attachments = model
            .attachments
            .iter()
            .map(|a| {
                let desc = AttachmentDesc {
                    name: a.name.clone(),
                    bone: a.bone_name.clone(),
                    local: Mat4(a.local),
                    bind: None,
                };
                (a.name.to_lowercase(), desc)
            })
            .collect();
        let anim = (!model.sequences.is_empty() && !bone_names.is_empty()).then(|| {
            let data = AnimData {
                sequences: model.sequences.clone(),
                activities: model.activities.clone(),
                pose_parameters: model.pose_parameters.clone(),
                weightlists: model.weightlists.clone(),
                clips: model.clips.clone(),
            };
            Arc::new(AnimSet::new(&bone_names, &rest_pos, &rest_quat, data))
        });
        let ragdoll = model.extras.get("ragdoll").and_then(|r| RagdollDesc::deserialize(r).ok());

        let mut asset = ModelAsset {
            mdl: mdl.to_owned(),
            model,
            ragdoll,
            frame,
            materials,
            bone_names,
            parents,
            order,
            rest_pos,
            rest_quat,
            inverse_bind,
            anim,
            attachments,
            skinned,
        };
        if known.is_none() && skinned && !asset.empty_hull() {
            asset.posed_frame(hull, bounds);
        }
        asset
    }

    /// A hull declared with no extent on any axis can neither find nor check a frame.
    fn empty_hull(&self) -> bool {
        hull_of(&self.model).is_some_and(|(lo, hi)| lo == hi)
    }

    /// Recovers the frame the clips pose the skeleton in from the idle's root (`animated_frame`).
    fn posed_frame(&mut self, hull: Option<(V3, V3)>, bounds: Option<Bounds3>) {
        let Some(anim) = self.anim.clone() else { return };
        let Some(root) = self.parents.iter().position(|p| p.is_none()) else { return };
        let Some(seq) = idle_sequence(&anim).cloned() else { return };
        let Some(clip) = seq.clips.get(seq.clips.len() / 2).and_then(|c| anim.clips.get(c)) else { return };
        let Some(track) = clip.rot[root].as_ref().filter(|t| !clip.delta && t.values.len() >= 4) else { return };
        let root_bind = wide_quat(self.rest_quat[root]);
        let root_posed = wide_quat([track.values[0], track.values[1], track.values[2], track.values[3]]);
        // A hull symmetric under a turn cannot say which way the bind pose faces; the skeleton can.
        if let Some(implied) = implied_bind_rotation(root_bind, root_posed) {
            self.frame = model_frame(hull, bounds, self.skinned, Some(implied)).1;
        }
        let guess = animated_frame(self.frame, root_bind, root_posed);
        self.frame = match hull {
            Some((min, max)) if guess != self.frame => {
                check_posed_frame(self.frame, guess, &self.posed_bone_positions(anim, &seq), min, max)
            }
            _ => guess,
        };
    }

    /// The bones' positions (GLB space) at the start of a sequence.
    fn posed_bone_positions(&self, anim: Arc<AnimSet>, seq: &Seq) -> Vec<V3> {
        let mut pos = self.rest_pos.clone();
        let mut quat = self.rest_quat.clone();
        let mut animator = Animator::new(anim);
        animator.set_sequence(Some(seq), SequenceOptions { fade: false, ..Default::default() });
        animator.evaluate(&mut pos, &mut quat);
        let mut world = vec![Mat4::IDENTITY; pos.len()];
        pose_matrices(&self.order, &self.parents, &pos, &quat, &Mat4::IDENTITY, &mut world);
        world.iter().map(position).collect()
    }

    pub fn skin_count(&self) -> usize {
        self.model.skin_count().max(1)
    }

    /// Source units, model space.
    pub fn hull(&self) -> (V3, V3) {
        let (min, max) = self.model.hull();
        ([min.x, min.y, min.z], [max.x, max.y, max.z])
    }
}

/// The model cache. The host fetches what `take_wanted` names and hands it back with `insert`.
#[derive(Default)]
pub struct ModelLibrary {
    index: Option<HashMap<String, ModelIndexEntry>>,
    assets: HashMap<String, Option<Arc<ModelAsset>>>,
    wanted: Vec<String>,
    asked: HashSet<String>,
}

/// What [`ModelLibrary::peek`] knows of a model.
pub enum Peek {
    /// Not here yet; it has been asked for.
    Loading,
    /// Failed, or not in the channel.
    Absent,
    Ready(Arc<ModelAsset>),
}

impl ModelLibrary {
    pub fn set_index(&mut self, index: HashMap<String, ModelIndexEntry>) {
        self.index = Some(index);
    }

    pub fn index_loaded(&self) -> bool {
        self.index.is_some()
    }

    /// The channel's models whose path starts so, in order.
    pub fn paths_with_prefix(&self, prefix: &str) -> Vec<String> {
        let mut out: Vec<String> =
            self.index.iter().flatten().map(|(k, _)| k).filter(|k| k.starts_with(prefix)).cloned().collect();
        out.sort();
        out
    }

    pub fn entry(&self, path: &str) -> Option<&ModelIndexEntry> {
        self.index.as_ref()?.get(&normalize_model_path(path))
    }

    pub fn peek(&mut self, path: &str) -> Peek {
        let key = normalize_model_path(path);
        match self.assets.get(&key) {
            Some(Some(a)) => Peek::Ready(a.clone()),
            Some(None) => Peek::Absent,
            None => {
                if self.index.as_ref().is_some_and(|i| !i.get(&key).is_some_and(|e| e.glb.is_some())) {
                    return Peek::Absent;
                }
                if self.asked.insert(key.clone()) {
                    self.wanted.push(key);
                }
                Peek::Loading
            }
        }
    }

    pub fn ready(&mut self, path: &str) -> Option<Arc<ModelAsset>> {
        match self.peek(path) {
            Peek::Ready(a) => Some(a),
            _ => None,
        }
    }

    /// The models asked for since the last call.
    pub fn take_wanted(&mut self) -> Vec<String> {
        std::mem::take(&mut self.wanted)
    }

    pub fn insert(&mut self, path: &str, asset: Option<ModelAsset>) {
        self.assets.insert(normalize_model_path(path), asset.map(Arc::new));
    }

    /// Forgets a model; whoever holds it keeps it.
    pub fn release(&mut self, path: &str) {
        let key = normalize_model_path(path);
        self.assets.remove(&key);
        self.asked.remove(&key);
    }

    /// Whether nothing asked for is still outstanding.
    pub fn idle(&self) -> bool {
        self.asked.iter().all(|k| self.assets.contains_key(k))
    }
}
