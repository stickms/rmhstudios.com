//! One menu panel that shows a model (render/panels/panel-stage.ts): a prop or a medal with its sequences, or a
//! player (the loadout channel's class body with its own clips and what it has on). It hands a picture's models to
//! the drawing with the panel's camera and light. A look from [`super::panel_look`] is put on an asset by whoever
//! loads it for the menus.

use super::panel_camera::{ModelSpec, PANEL_FAR, PANEL_NEAR, panel_light, panel_origin, panel_vertical_fov};
use crate::entities::animator::{AnimData, AnimSet, Animator, SequenceDesc, SequenceOptions};
use crate::entities::draw::DrawList;
use crate::entities::loadout_models::{ItemInstance, LoadoutLibrary};
use crate::entities::math::{SOURCE_UNIT, src_dir_to_three};
use crate::entities::model_asset::{ModelLibrary, Peek};
use crate::entities::model_instance::ModelInstance;
use source_formats::math::Vec3;
use std::collections::HashMap;
use std::sync::Arc;

const FADE: f64 = 0.2;
/// The height a player is lit for.
const PLAYER_TALL: f64 = 83.0;

/// One thing a player in a panel wears, resolved from the catalog.
#[derive(Clone, Debug, Default)]
pub struct PanelItem {
    /// The loadout channel's model.
    pub part: String,
    pub paint: Option<[f32; 3]>,
    pub festive: bool,
}

#[derive(Clone, Debug, Default)]
pub struct PanelPlayer {
    pub cls: String,
    pub team: i32,
    pub items: Vec<PanelItem>,
    pub bodygroups: HashMap<String, u32>,
    /// Played once when the class comes up, before its own standing pose.
    pub intro: Option<String>,
    /// The clip it stands in with what it holds.
    pub pose: Option<String>,
}

/// What a panel shows now, over what its file says.
#[derive(Clone, Debug, Default)]
pub struct PanelShow {
    pub model: Option<String>,
    pub skin: Option<i32>,
    pub bodygroups: Option<HashMap<String, u32>>,
    /// An animation by the file's name for it; a new `at` plays it again.
    pub play: Option<(String, u64)>,
    pub player: Option<PanelPlayer>,
    /// Degrees it was turned by hand.
    pub turn: f64,
}

/// The camera a panel is drawn with: at the origin, looking along Source +X.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PanelCamera {
    pub fov_y: f64,
    pub aspect: f64,
    /// Renderer units (metres).
    pub near: f64,
    pub far: f64,
}

#[derive(Default)]
pub struct ModelView {
    spec: ModelSpec,
    show: PanelShow,
    key: String,
    inst: Option<ModelInstance>,
    /// A player's standing and intro clips as sequences of their own.
    body_anim: Option<Animator>,
    played_at: Option<u64>,
    tall: f64,
    pose: Option<String>,
    intro_done: bool,
    worn: Vec<(String, ItemInstance)>,
    /// The model is not to be had.
    pub missing: bool,
}

/// A sequence per clip of a body, so that the animator's cross-fades stand in for a mixer's.
fn clip_animator(model: &source_formats::model::Model, bone_names: &[String], rest: &ModelInstance) -> Animator {
    let sequences = model
        .clips
        .iter()
        .map(|c| SequenceDesc {
            name: c.name.clone(),
            looping: c.name == "idle" || c.name.starts_with("pose"),
            fps: c.fps,
            frames: c.frames,
            fade_in: Some(FADE),
            fade_out: Some(FADE),
            clips: vec![c.name.clone()],
            ..Default::default()
        })
        .collect();
    let data = AnimData { sequences, clips: model.clips.clone(), ..Default::default() };
    let set = AnimSet::new(bone_names, &rest.asset.rest_pos, &rest.asset.rest_quat, data);
    Animator::new(Arc::new(set))
}

impl ModelView {
    pub fn new(spec: ModelSpec) -> Self {
        ModelView { spec, ..Default::default() }
    }

    pub fn ready(&self) -> bool {
        self.inst.is_some()
    }

    /// Whether the picture changes by itself.
    pub fn moving(&self) -> bool {
        if self.body_anim.is_some() {
            return true;
        }
        let Some(a) = self.inst.as_ref().and_then(|i| i.animator.as_ref()) else { return false };
        a.main
            .as_ref()
            .is_some_and(|m| (m.seq.looping && m.seq.frames > 1.0) || m.cycle < 1.0 || !a.outgoing.is_empty())
    }

    fn clear(&mut self) {
        self.inst = None;
        self.body_anim = None;
        self.worn.clear();
        self.pose = None;
        self.intro_done = false;
        self.played_at = None;
        self.missing = false;
    }

    /// What to show; cheap when nothing is new.
    pub fn set(&mut self, spec: ModelSpec, show: PanelShow) {
        self.spec = spec;
        let key = match &show.player {
            Some(p) => format!("player:{}", p.cls),
            None => show.model.clone().unwrap_or_else(|| self.spec.model.clone()),
        };
        if key != self.key {
            self.key = key;
            self.clear();
        }
        self.show = show;
    }

    /// The panel's own animation (`FindDefaultAnim`).
    fn stand(&mut self, fade: bool) {
        let Some(a) = self.inst.as_mut().and_then(|i| i.animator.as_mut()) else { return };
        let set = a.set().clone();
        let name = self.spec.plays.as_deref().unwrap_or("idle");
        let seq = set.seq(name).or_else(|| set.seq("idle"));
        a.set_sequence(seq, SequenceOptions { fade, ..Default::default() });
    }

    fn load(&mut self, models: &mut ModelLibrary, loadout: &mut LoadoutLibrary) {
        if self.inst.is_some() || self.missing {
            return;
        }
        if let Some(player) = &self.show.player {
            let Some(part) = loadout.ready(&format!("class_{}", player.cls)) else { return };
            let mut body = ModelInstance::new(part.asset.clone(), false);
            let mut anim = clip_animator(&part.asset.model, &part.asset.bone_names, &body);
            let intro = player.intro.as_deref().filter(|n| anim.set().seq(n).is_some());
            anim.play(intro.unwrap_or("idle"), SequenceOptions { fade: false, ..Default::default() });
            self.intro_done = intro.is_none();
            anim.evaluate(&mut body.pos, &mut body.quat);
            self.inst = Some(body);
            self.body_anim = Some(anim);
            self.tall = PLAYER_TALL;
        } else if !self.key.is_empty() {
            match models.peek(&self.key) {
                Peek::Ready(asset) => {
                    let (min, max) = asset.hull();
                    self.tall = max[2] - min[2];
                    let mut inst = ModelInstance::new(asset, true);
                    if let Some(a) = &mut inst.animator {
                        a.collect_events = true;
                    }
                    self.inst = Some(inst);
                    self.stand(false);
                }
                Peek::Absent => self.missing = true,
                Peek::Loading => {}
            }
        }
    }

    fn apply(&mut self) {
        let Some(inst) = &mut self.inst else { return };
        if self.show.player.is_some() {
            return;
        }
        inst.set_skin(self.show.skin.unwrap_or(self.spec.skin));
        if let Some(groups) = &self.show.bodygroups
            && self.played_at.is_none()
        {
            inst.set_bodygroups(groups.clone());
        }
        if let Some((name, at)) = &self.show.play
            && self.played_at != Some(*at)
        {
            self.played_at = Some(*at);
            let name = self.spec.sequences.get(&name.to_lowercase()).unwrap_or(name);
            if let Some(a) = &mut inst.animator {
                a.play(name, SequenceOptions { restart: true, fade: false, ..Default::default() });
            }
        }
    }

    /// Wears what the player wears now.
    fn dress(&mut self, loadout: &mut LoadoutLibrary) {
        let (Some(player), Some(body)) = (&self.show.player, &mut self.inst) else { return };
        body.set_bodygroups(player.bodygroups.clone());
        body.set_skin(i32::from(player.team == 3));
        self.worn.retain(|(name, item)| {
            let wanted = player.items.iter().any(|i| &i.part == name);
            if !wanted {
                body.detach(item.tag);
            }
            wanted
        });
        for (i, entry) in player.items.iter().enumerate() {
            if !self.worn.iter().any(|w| w.0 == entry.part)
                && let Some(part) = loadout.ready(&entry.part)
            {
                let tag = (16 + i..).find(|&t| !self.worn.iter().any(|w| w.1.tag == t as u32)).unwrap_or(16 + i);
                if let Some(item) = ItemInstance::attach_to(part, body, tag as u32) {
                    self.worn.push((entry.part.clone(), item));
                }
            }
            if let Some((_, item)) = self.worn.iter().find(|w| w.0 == entry.part)
                && let Some(child) = body.child_mut(item.tag)
            {
                item.dress(child, entry.paint, entry.festive, player.team);
            }
        }
    }

    fn move_player(&mut self, dt: f64) {
        let (Some(player), Some(body), Some(anim)) = (&self.show.player, &mut self.inst, &mut self.body_anim) else {
            return;
        };
        let done = anim.main.as_ref().is_some_and(|m| m.cycle >= 1.0);
        if !self.intro_done && done {
            self.intro_done = true;
            self.pose = None;
            anim.play("idle", SequenceOptions::default());
        }
        if self.intro_done && player.pose != self.pose {
            let name = player.pose.as_deref().unwrap_or("idle");
            if anim.play(name, SequenceOptions::default()) {
                self.pose = player.pose.clone();
            }
        }
        anim.advance(dt);
        anim.evaluate(&mut body.pos, &mut body.quat);
    }

    /// Draws the panel `width` × `height` pixels; `None` while there is nothing to see.
    pub fn draw(
        &mut self,
        width: f64,
        height: f64,
        dt: f64,
        models: &mut ModelLibrary,
        loadout: &mut LoadoutLibrary,
        list: &mut dyn DrawList,
    ) -> Option<PanelCamera> {
        if width < 1.0 || height < 1.0 {
            return None;
        }
        self.load(models, loadout);
        self.apply();
        self.dress(loadout);
        let aspect = width / height;
        let player = self.body_anim.is_some();
        let path = if player { "models/player/".to_owned() } else { self.inst.as_ref()?.asset.mdl.clone() };
        let [x, y, z] = panel_origin(&self.spec, &path, aspect);
        let angles = Vec3 { x: self.spec.angles[0], y: self.spec.angles[1] + self.show.turn, z: self.spec.angles[2] };
        self.inst.as_mut()?.place(Vec3 { x, y, z }, angles, 1.0);
        if player {
            self.move_player(dt.min(0.1));
        } else {
            self.inst.as_mut()?.animate(dt);
            let rest = self.inst.as_mut()?.animator.as_mut().is_some_and(|a| {
                // A menu model's own events change its body groups.
                a.events.clear();
                a.main.as_ref().is_some_and(|m| !m.seq.looping && m.cycle >= 1.0)
            });
            if rest && self.spec.wide_fov {
                self.stand(true);
            }
        }
        let inst = self.inst.as_mut()?;
        inst.update_matrices();
        let light = panel_light(&self.spec, [x, y, z], self.tall);
        inst.look.ambient_cube = [[light.ambient as f32; 3]; 6];
        let to = Vec3 { x: light.to[0], y: light.to[1], z: light.to[2] };
        inst.look.sun_dir = src_dir_to_three(to).map(|v| v as f32);
        inst.look.sun_color = light.color.map(|v| v as f32);
        inst.draw(list, false);
        Some(PanelCamera {
            fov_y: panel_vertical_fov(self.spec.fov, self.spec.wide_fov, aspect),
            aspect,
            near: PANEL_NEAR * SOURCE_UNIT,
            far: PANEL_FAR * SOURCE_UNIT,
        })
    }
}
