//! Loadout models (render/entities/loadout-models.ts): unlock weapons and cosmetics from the loadout channel, how
//! they hang on a body, and a player's worn outfit. The catalog is asked through `GameData`. War-paint composites,
//! team texture variants and jiggle bones are the loadout's own code and are not here.

use super::context::Context;
use super::game::Cosmetic;
use super::math::{Mat4, SOURCE_UNIT, distance, position};
use super::model_asset::{AttachmentDesc, ModelAsset};
use super::model_instance::ModelInstance;
use crate::particles::FxPlacement;
use serde::Deserialize;
use source_formats::model::Model;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// Source units from the camera beyond which cosmetics are not drawn.
pub const COSMETIC_LOD_DISTANCE: f64 = 1800.0;
/// Cosmetic meshes drawn in a frame, over all players.
pub const ITEM_DRAW_BUDGET: u32 = 200;
/// The attachment-name prefix that resolves on a held weapon only.
pub const WEAPON_ATTACHMENT: &str = "weapon:";
const TF_TEAM_BLUE: i32 = 3;

#[derive(Deserialize)]
struct PoseExtras {
    bone: String,
    pose: [f64; 16],
    #[serde(default)]
    bind: Option<[f64; 16]>,
    #[serde(default)]
    fallbacks: Vec<PoseExtras>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct PartExtras {
    attach: Option<PoseExtras>,
    bone_merge: bool,
    particle_attachments: HashMap<String, PoseExtras>,
}

/// A loaded loadout model and how it hangs on a body.
pub struct LoadoutPart {
    pub name: String,
    pub asset: Arc<ModelAsset>,
    /// Bones to follow, first match wins, each with the item's pose on it.
    pub attach: Vec<(String, Mat4)>,
    /// Skinned over the wearer's bones instead of hung on one.
    pub bone_merge: bool,
}

impl LoadoutPart {
    pub fn new(name: &str, model: Model) -> LoadoutPart {
        let extras = PartExtras::deserialize(&model.extras).unwrap_or_default();
        let mut asset = ModelAsset::new(&format!("loadout/{name}"), model);
        asset.frame = Mat4::IDENTITY;
        // A plain-mesh item has no bones of its own: its private ones are placed in the item's bind space.
        for (key, a) in extras.particle_attachments {
            let desc = AttachmentDesc { name: key.clone(), bone: a.bone, local: Mat4(a.pose), bind: a.bind.map(Mat4) };
            asset.attachments.insert(key.to_lowercase(), desc);
        }
        let mut attach = Vec::new();
        if let Some(a) = extras.attach {
            attach.push((a.bone, Mat4(a.pose)));
            attach.extend(a.fallbacks.into_iter().map(|f| (f.bone, Mat4(f.pose))));
        }
        LoadoutPart { name: name.to_owned(), asset: Arc::new(asset), attach, bone_merge: extras.bone_merge }
    }
}

/// The loadout channel's cache; the host fetches what `take_wanted` names.
#[derive(Default)]
pub struct LoadoutLibrary {
    parts: HashMap<String, Option<Arc<LoadoutPart>>>,
    wanted: Vec<String>,
    asked: HashSet<String>,
}

impl LoadoutLibrary {
    pub fn ready(&mut self, name: &str) -> Option<Arc<LoadoutPart>> {
        match self.parts.get(name) {
            Some(p) => p.clone(),
            None => {
                if self.asked.insert(name.to_owned()) {
                    self.wanted.push(name.to_owned());
                }
                None
            }
        }
    }

    pub fn take_wanted(&mut self) -> Vec<String> {
        std::mem::take(&mut self.wanted)
    }

    pub fn insert(&mut self, name: &str, part: Option<LoadoutPart>) {
        self.parts.insert(name.to_owned(), part.map(Arc::new));
    }
}

/// A loadout part hung on a body, under a tag.
pub struct ItemInstance {
    pub part: Arc<LoadoutPart>,
    pub tag: u32,
    /// Meshes the item draws.
    pub mesh_count: u32,
}

impl ItemInstance {
    /// Hangs the part on `body`; `None` when the body lacks the bone.
    pub fn attach_to(part: Arc<LoadoutPart>, body: &mut ModelInstance, tag: u32) -> Option<ItemInstance> {
        let mut inst = ModelInstance::new(part.asset.clone(), false);
        inst.shares_look = true;
        inst.tag = tag;
        let mesh_count = part.asset.model.meshes.len() as u32;
        if part.bone_merge {
            body.attach(inst);
        } else {
            let mut waiting = Some(inst);
            for (bone, pose) in &part.attach {
                let Some(inst) = waiting.take() else { break };
                waiting = body.attach_rigid(inst, &[bone], *pose);
            }
            if waiting.is_some() {
                return None;
            }
        }
        Some(ItemInstance { part, tag, mesh_count })
    }

    /// Paint, festivizer and the wearer's team, on the hung instance.
    pub fn dress(&self, inst: &mut ModelInstance, paint: Option<[f32; 3]>, festive: bool, team: i32) {
        inst.look.paint = paint;
        inst.show_festive = festive;
        if inst.asset.model.skins.len() > 1 {
            inst.set_skin(i32::from(team == TF_TEAM_BLUE));
        }
    }
}

/// Cosmetics' children are tagged from here.
const COSMETIC_TAG: u32 = 16;

/// A player's worn cosmetics.
#[derive(Default)]
pub struct PlayerOutfit {
    worn: Vec<(Cosmetic, Option<ItemInstance>)>,
    effects: Vec<String>,
}

impl PlayerOutfit {
    /// Dresses `body`, giving the body groups the outfit sets on the wearer.
    pub fn update(
        &mut self,
        player: i32,
        body: &mut ModelInstance,
        cosmetics: Vec<Cosmetic>,
        team: i32,
        ctx: &mut Context,
    ) -> HashMap<String, u32> {
        let same = self.worn.len() == cosmetics.len()
            && self.worn.iter().zip(&cosmetics).all(|(w, c)| w.0.part == c.part);
        if !same {
            self.clear(body, ctx);
            self.worn = cosmetics.iter().map(|c| (c.clone(), None)).collect();
        }
        let near = ctx.camera.is_none_or(|c| {
            distance(c, position(&body.root)) / SOURCE_UNIT <= COSMETIC_LOD_DISTANCE
        });
        let mut groups = HashMap::new();
        let mut effects = Vec::new();
        for (i, ((worn, item), now)) in self.worn.iter_mut().zip(cosmetics).enumerate() {
            let tag = COSMETIC_TAG + i as u32;
            *worn = now;
            if item.is_none()
                && let Some(part) = ctx.loadout.ready(&worn.part)
            {
                *item = ItemInstance::attach_to(part, body, tag);
            }
            let Some(item) = item else { continue };
            groups.extend(worn.wearer_bodygroups.clone());
            let shown = near && item.mesh_count <= ctx.draw_budget;
            if shown {
                ctx.draw_budget -= item.mesh_count;
            }
            let Some(inst) = body.child_mut(tag) else { continue };
            inst.visible = shown;
            inst.set_bodygroups(worn.bodygroups.clone());
            item.dress(inst, worn.paint, worn.festive, team);
            if shown && let Some((system, attachment)) = &worn.effect {
                let key = format!("item:{player}:{i}:{system}");
                let place = FxPlacement {
                    entity: Some(player),
                    attachment: Some(attachment.clone()),
                    ..Default::default()
                };
                ctx.fx.loop_(&key, system, place);
                effects.push(key);
            }
        }
        for key in self.effects.iter().filter(|k| !effects.contains(k)) {
            ctx.fx.stop(key);
        }
        self.effects = effects;
        groups
    }

    pub fn set_visible(&mut self, body: &mut ModelInstance, visible: bool) {
        for (_, c) in &mut body.children {
            if c.tag >= COSMETIC_TAG && !visible {
                c.visible = false;
            }
        }
    }

    /// Stops the items' effects.
    pub fn stop_effects(&mut self, fx: &mut super::context::FxQueue) {
        for key in self.effects.drain(..) {
            fx.stop(&key);
        }
    }

    fn clear(&mut self, body: &mut ModelInstance, ctx: &mut Context) {
        self.stop_effects(&mut ctx.fx);
        for (_, item) in self.worn.drain(..) {
            if let Some(item) = item {
                body.detach(item.tag);
            }
        }
    }

    /// The body it dressed is gone.
    pub fn forget(&mut self) {
        self.worn.clear();
    }
}
