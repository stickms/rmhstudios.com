//! One drawn copy of a model (render/entities/model-instance.ts, C_BaseAnimating): its pose and animator, skin and
//! body groups, lighting and tint, attachments as world matrices, and the models merged or hung onto it.
//!
//! A vertex goes `root` (the entity's place in the renderer's space) · `frame` (GLB to model space) · bone.

use super::animator::{Animator, sanitize_name};
use super::draw::{DrawList, ModelDraw};
use super::math::{Mat4, V3, invert, mul, position};
use super::model_asset::{ModelAsset, pose_matrices};
use super::model_material::InstanceLook;
use source_formats::math::Vec3;
use std::collections::HashMap;
use std::sync::Arc;

/// How a child is held.
#[derive(Clone, Debug)]
pub enum Hold {
    /// Bone-merged: per bone of the child, the parent's bone of the same name.
    Merged(Vec<Option<usize>>),
    /// Hung from one of the parent's bones at `local`.
    Bone { bone: usize, local: Mat4 },
    /// At the parent's origin.
    Origin,
}

pub struct ModelInstance {
    pub asset: Arc<ModelAsset>,
    pub animator: Option<Animator>,
    pub pos: Vec<[f32; 3]>,
    pub quat: Vec<[f32; 4]>,
    /// Bone to world, after `update_matrices`.
    pub world: Vec<Mat4>,
    pub root: Mat4,
    /// GLB to model space; the asset's unless the hold replaces it.
    pub frame: Mat4,
    pub look: InstanceLook,
    /// Lit and tinted like whoever holds it.
    pub shares_look: bool,
    pub visible: bool,
    skin: usize,
    hidden_bones: Vec<usize>,
    groups: HashMap<String, u32>,
    /// Whether the festivizer's parts are shown.
    pub show_festive: bool,
    pub children: Vec<(Hold, ModelInstance)>,
    /// An identity the owner gives a child to find it again.
    pub tag: u32,
}

/// Source origin, angles and a uniform scale as a matrix in the renderer's space.
pub fn source_transform(origin: Vec3, angles: Vec3, scale: f64) -> Mat4 {
    crate::coords::transform_matrix(origin, angles, scale)
}

impl ModelInstance {
    pub fn new(asset: Arc<ModelAsset>, animate: bool) -> ModelInstance {
        let animator = asset.anim.clone().filter(|_| animate).map(Animator::new);
        let mut me = ModelInstance {
            animator,
            pos: asset.rest_pos.clone(),
            quat: asset.rest_quat.clone(),
            world: vec![Mat4::IDENTITY; asset.bone_names.len()],
            root: Mat4::IDENTITY,
            frame: asset.frame,
            look: InstanceLook::default(),
            shares_look: false,
            visible: true,
            skin: 0,
            hidden_bones: Vec::new(),
            groups: HashMap::new(),
            show_festive: true,
            children: Vec::new(),
            tag: 0,
            asset,
        };
        me.update_matrices();
        me
    }

    /// Skin family, clamped to the model's (m_nSkin).
    pub fn set_skin(&mut self, skin: i32) {
        self.skin = (skin.max(0) as usize).min(self.asset.model.skins.len().saturating_sub(1));
    }

    pub fn skin(&self) -> usize {
        self.skin
    }

    /// Body groups by name; unlisted ones show submodel 0.
    pub fn set_bodygroups(&mut self, groups: HashMap<String, u32>) {
        self.groups = groups;
    }

    pub fn set_body(&mut self, body: u32) {
        self.groups = self
            .asset
            .model
            .bodygroups_from_body(body.into())
            .into_iter()
            .map(|(k, v)| (k, v as u32))
            .collect();
    }

    /// The material a mesh wears, or `None` when the skin leaves it without one.
    pub fn material_of(&self, mesh: usize) -> Option<u16> {
        let m = self.asset.model.meshes.get(mesh)?;
        let family = self.asset.model.skins.get(self.skin);
        let at = match (family, m.slot) {
            (Some(f), Some(slot)) if (slot as usize) < f.len() => usize::try_from(f[slot as usize]).ok()?,
            _ => m.material?,
        };
        (at < self.asset.materials.len()).then_some(at as u16)
    }

    /// The meshes shown, each with its material.
    pub fn shown_meshes(&self) -> Vec<(u32, u16)> {
        (0..self.asset.model.meshes.len())
            .filter_map(|i| {
                let mesh = &self.asset.model.meshes[i];
                let material = self.material_of(i)?;
                let shown = mesh
                    .bodygroup
                    .as_ref()
                    .is_none_or(|g| self.groups.get(g).copied().unwrap_or(0) == mesh.sub.unwrap_or(0));
                let festive = self
                    .asset
                    .model
                    .materials
                    .get(usize::from(material))
                    .is_some_and(|m| m.extras.get("festive").and_then(|f| f.as_bool()) == Some(true));
                (shown && (self.show_festive || !festive)).then_some((i as u32, material))
            })
            .collect()
    }

    /// Places the model at a Source origin and angles.
    pub fn place(&mut self, origin: Vec3, angles: Vec3, scale: f64) {
        self.root = source_transform(origin, angles, scale);
    }

    /// Runs the animator by `dt` and evaluates into the pose buffers.
    pub fn animate(&mut self, dt: f64) {
        if let Some(a) = &mut self.animator {
            a.advance(dt);
            a.evaluate(&mut self.pos, &mut self.quat);
        }
    }

    /// Shrinks a bone to nothing (a decapitated head).
    pub fn hide_bone(&mut self, bone: usize) {
        self.hidden_bones.push(bone);
    }

    /// Bone matrices of this model and everything it holds.
    pub fn update_matrices(&mut self) {
        let base = mul(&self.root, &self.frame);
        pose_matrices(&self.asset.order, &self.asset.parents, &self.pos, &self.quat, &base, &mut self.world);
        for &b in &self.hidden_bones {
            self.world[b] = super::math::compose(position(&self.world[b]), super::math::QUAT_IDENTITY, [0.001; 3]);
        }
        self.place_children();
    }

    /// After a change to `world` (a ragdoll writes it), moves what is held along.
    pub fn place_children(&mut self) {
        let base = mul(&self.root, &self.frame);
        for (hold, child) in &mut self.children {
            match hold {
                Hold::Origin => child.root = base,
                Hold::Bone { bone, local } => child.root = mul(&self.world[*bone], local),
                Hold::Merged(_) => child.root = base,
            }
            let child_base = mul(&child.root, &child.frame);
            pose_matrices(
                &child.asset.order,
                &child.asset.parents,
                &child.pos,
                &child.quat,
                &child_base,
                &mut child.world,
            );
            if let Hold::Merged(map) = hold {
                for &i in &child.asset.order {
                    child.world[i] = match map[i] {
                        Some(j) => self.world[j],
                        None => {
                            let local = super::math::mat_from(child.pos[i].map(f64::from), child.quat[i].map(f64::from));
                            // Its own bone moves under the bone its parent became.
                            let parent = child.asset.parents[i].map_or_else(
                                || self.asset.order.first().map_or(base, |&r| self.world[r]),
                                |p| child.world[p],
                            );
                            mul(&parent, &local)
                        }
                    };
                }
            }
            child.place_children();
        }
    }

    /// The bone of a name, ignoring case.
    pub fn bone(&self, name: &str) -> Option<usize> {
        let name = name.to_lowercase();
        self.asset
            .bone_names
            .iter()
            .position(|b| b.to_lowercase() == name)
            .or_else(|| {
                let clean = sanitize_name(&name);
                self.asset.bone_names.iter().position(|b| sanitize_name(&b.to_lowercase()) == clean)
            })
    }

    /// An attachment's world matrix (column 0 forward), looking in held models too.
    pub fn attachment_matrix(&self, name: &str) -> Option<Mat4> {
        self.attachment_under(name, None, None)
    }

    fn attachment_under(&self, name: &str, holder: Option<&ModelInstance>, hung: Option<usize>) -> Option<Mat4> {
        if let Some(a) = self.asset.attachments.get(&name.to_lowercase()) {
            let held = || {
                let h = holder?;
                let j = h.bone(&a.bone)?;
                (a.bind.is_none() || Some(j) == hung).then(|| h.world[j])
            };
            let bone = self.bone(&a.bone).map(|i| self.world[i]).or_else(held);
            return Some(match (bone, &a.bind) {
                (Some(b), _) => mul(&b, &a.local),
                (None, bind) => mul(&mul(&self.root, &self.asset.frame), bind.as_ref().unwrap_or(&a.local)),
            });
        }
        self.children.iter().find_map(|(hold, c)| {
            let hung = match hold {
                Hold::Bone { bone, .. } => Some(*bone),
                _ => None,
            };
            c.attachment_under(name, Some(self), hung)
        })
    }

    /// World position of an attachment, or of the model's origin.
    pub fn attachment_position(&self, name: &str) -> V3 {
        position(&self.attachment_matrix(name).unwrap_or(self.root))
    }

    /// Bone-merges a model onto this one (EF_BONEMERGE); a rigid one hangs on the weapon bone.
    pub fn attach(&mut self, mut child: ModelInstance) {
        let map: Vec<Option<usize>> = child.asset.bone_names.iter().map(|n| self.bone(n)).collect();
        let hold = if child.asset.skinned && !self.asset.bone_names.is_empty() {
            Hold::Merged(map)
        } else if let Some(bone) = self.bone("weapon_bone").or_else(|| self.bone("prp_weapon_bone")) {
            child.frame = child.asset.frame;
            Hold::Bone { bone, local: invert(&self.asset.frame) }
        } else {
            Hold::Origin
        };
        self.children.push((hold, child));
    }

    /// Hangs a loadout item (plain meshes in its own bind space) on the first of `bones` this model has, at `pose`
    /// (the item's pose-to-bone matrix). Gives the child back when no bone matches.
    pub fn attach_rigid(&mut self, mut child: ModelInstance, bones: &[&str], pose: Mat4) -> Option<ModelInstance> {
        let Some(bone) = bones.iter().find_map(|n| self.bone(n)) else { return Some(child) };
        child.frame = Mat4::IDENTITY;
        self.children.push((Hold::Bone { bone, local: pose }, child));
        None
    }

    /// Takes off the held model with a tag.
    pub fn detach(&mut self, tag: u32) -> Option<ModelInstance> {
        let at = self.children.iter().position(|(_, c)| c.tag == tag)?;
        Some(self.children.remove(at).1)
    }

    pub fn child_mut(&mut self, tag: u32) -> Option<&mut ModelInstance> {
        self.children.iter_mut().map(|(_, c)| c).find(|c| c.tag == tag)
    }

    /// Hands this model and what it holds to the drawing.
    pub fn draw(&self, list: &mut dyn DrawList, viewmodel: bool) {
        self.draw_with(list, &self.look, viewmodel);
    }

    fn draw_with(&self, list: &mut dyn DrawList, holder_look: &InstanceLook, viewmodel: bool) {
        if !self.visible {
            return;
        }
        // Lit and tinted with the holder, painted and sheened by itself.
        let shared;
        let look = if self.shares_look {
            shared = InstanceLook {
                paint: self.look.paint,
                sheen: self.look.sheen,
                sheen_time: self.look.sheen_time,
                ..holder_look.clone()
            };
            &shared
        } else {
            &self.look
        };
        let meshes = self.shown_meshes();
        let bones: Vec<Mat4> = if self.asset.skinned {
            self.world.iter().zip(&self.asset.inverse_bind).map(|(w, i)| mul(w, i)).collect()
        } else {
            Vec::new()
        };
        let world = mul(&self.root, &self.frame);
        if !meshes.is_empty() {
            list.model(ModelDraw { asset: &self.asset, world, bones: &bones, meshes: &meshes, look, viewmodel });
        }
        for (_, c) in &self.children {
            c.draw_with(list, look, viewmodel);
        }
    }
}
