//! `sim/world.ts`, "Triggers and touching": the volumes that are touched, who is inside which, and the pass that
//! tells them each tick. Also the small movement helpers triggers use.

use super::entity::*;
use super::rules::GameRules;
use super::world::{Map, World};
use crate::Vec3;
use crate::constants::{FL_ONGROUND, MAX_PLAYERS};
use crate::events::SimEvent;
use crate::types::NO_ENTITY;
use std::collections::HashMap;

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct Touches {
    /// In registration order.
    volumes: Vec<Handle>,
    links: HashMap<Handle, Vec<Handle>>,
    in_pass: bool,
    pending: Vec<Handle>,
}

impl World {
    pub fn register_trigger(&mut self, id: i32) {
        let Some(h) = self.entity(id).map(EntityCore::handle) else { return };
        if !self.touches.volumes.contains(&h) {
            self.touches.volumes.push(h);
        }
    }

    /// The entities linked to a volume.
    pub fn trigger_links(&self, volume: Handle) -> Vec<Handle> {
        self.touches.links.get(&volume).cloned().unwrap_or_default()
    }

    /// Empties a volume's links and gives them back; the volume then ends each touch itself.
    pub fn take_links(&mut self, volume: Handle) -> Vec<Handle> {
        self.touches.links.get_mut(&volume).map(std::mem::take).unwrap_or_default()
    }

    /// Forgets who is inside, so the next pass starts their touches again.
    pub fn reset_trigger_touches(&mut self, volume: Handle) {
        self.take_links(volume);
    }

    /// The entity is going: every volume it is in ends the touch, and it stops being a volume.
    pub(super) fn end_touches_of(&mut self, e: Handle, mut rules: Option<&mut GameRules>) {
        for volume in self.touches.volumes.clone() {
            let Some(links) = self.touches.links.get_mut(&volume) else { continue };
            let Some(i) = links.iter().position(|&h| h == e) else { continue };
            links.remove(i);
            if self.entity(volume.id).is_some() {
                self.end_touch(rules.as_deref_mut(), volume.id, e.id);
            }
        }
    }

    pub(super) fn unregister_trigger(&mut self, volume: Handle) {
        self.touches.links.remove(&volume);
        if self.touches.in_pass {
            self.touches.pending.push(volume);
        } else {
            self.touches.volumes.retain(|&h| h != volume);
        }
    }

    /// Every volume that exists is one of `volume`'s own.
    pub(super) fn is_trigger_volume(&self, volume: Handle) -> bool {
        self.touches.volumes.contains(&volume)
    }

    /// Players still alive and moving boxes.
    fn touch_candidates(&self) -> Vec<Handle> {
        let players = (1..=MAX_PLAYERS as i32).filter(|&i| self.is_alive(i));
        let boxes = self.bbox_entities().iter().copied().filter(|&i| {
            !self.is_player(i)
                && self.entity(i).is_some_and(|e| {
                    !e.is_trigger() && e.move_type != crate::constants::MOVETYPE_NONE && e.solid == SOLID_BBOX
                })
        });
        players.chain(boxes).filter_map(|i| self.entity(i).map(EntityCore::handle)).collect()
    }

    fn overlaps(&self, volume: i32, other: i32) -> bool {
        let Some(e) = self.entity(other) else { return false };
        let (mins, maxs) = (e.origin + e.mins, e.origin + e.maxs);
        self.with_volume(volume, |c| c.touches_box(self, volume, mins, maxs)).unwrap_or(false)
    }

    /// The engine's PhysicsTouchTriggers for everyone: StartTouch, Touch and EndTouch.
    pub fn update_touches(&mut self, rules: &mut GameRules) {
        let candidates = self.touch_candidates();
        self.touches.in_pass = true;
        // Volumes registered during the pass are touched next tick; removed ones are skipped.
        let count = self.touches.volumes.len();
        for vi in 0..count {
            let Some(&volume) = self.touches.volumes.get(vi) else { break };
            if self.get(volume).is_none() {
                continue;
            }
            let t = volume.id;
            // Ends first: anyone linked who is gone, dead or no longer inside.
            let mut i = self.touches.links.entry(volume).or_default().len();
            while i > 0 {
                i -= 1;
                let Some(&e) = self.touches.links.get(&volume).and_then(|l| l.get(i)) else { continue };
                let disabled = self.with_volume(t, |c| c.touch_disabled()).unwrap_or(false);
                let valid = self.get(e).is_some() && (!self.is_player(e.id) || self.is_alive(e.id)) && !disabled;
                if valid && self.overlaps(t, e.id) {
                    continue;
                }
                if let Some(l) = self.touches.links.get_mut(&volume) {
                    l.remove(i);
                }
                self.end_touch(Some(rules), t, e.id);
                if self.get(volume).is_none() {
                    break;
                }
            }
            if self.get(volume).is_none() || self.with_volume(t, |c| c.touch_disabled()).unwrap_or(false) {
                continue;
            }
            for &e in &candidates {
                if self.get(e).is_none() || e.id == t {
                    continue;
                }
                if !self.with_volume(t, |c| c.wants_toucher(self, t, e.id)).unwrap_or(false) {
                    continue;
                }
                let linked = self.touches.links.get(&volume).is_some_and(|l| l.contains(&e));
                if !linked {
                    if !self.overlaps(t, e.id) {
                        continue;
                    }
                    self.touches.links.entry(volume).or_default().push(e);
                    self.start_touch(rules, t, e.id);
                    if self.get(volume).is_none() {
                        break;
                    }
                }
                if self.get(e).is_some() {
                    self.touch(rules, t, e.id);
                }
                if self.get(volume).is_none() {
                    break;
                }
            }
        }
        self.touches.in_pass = false;
        for h in std::mem::take(&mut self.touches.pending) {
            self.touches.volumes.retain(|&v| v != h);
        }
    }

    /// The touch pass for one entity at once (after a respawn).
    pub fn touch_triggers(&mut self, rules: &mut GameRules, id: i32) {
        let Some(e) = self.entity(id).map(EntityCore::handle) else { return };
        for volume in self.touches.volumes.clone() {
            let t = volume.id;
            if self.get(volume).is_none()
                || self.with_volume(t, |c| c.touch_disabled()).unwrap_or(true)
                || !self.with_volume(t, |c| c.wants_toucher(self, t, id)).unwrap_or(false)
                || self.touches.links.get(&volume).is_some_and(|l| l.contains(&e))
                || !self.overlaps(t, id)
            {
                continue;
            }
            self.touches.links.entry(volume).or_default().push(e);
            self.start_touch(rules, t, id);
        }
    }

    pub fn point_in_brush_entity(&self, id: i32, p: Vec3) -> bool {
        let Some(e) = self.entity(id) else { return false };
        if let Map::Brushes(b) = &self.map
            && e.bsp_model > 0
        {
            return b.point_in_model(e.bsp_model as usize, p);
        }
        (0..3).all(|a| p.get(a) >= e.origin.get(a) + e.mins.get(a) && p.get(a) <= e.origin.get(a) + e.maxs.get(a))
    }

    pub fn set_brush_solid(&mut self, id: i32, solid: bool) {
        let Some(model) = self.entity(id).map(|e| e.bsp_model).filter(|&m| m > 0) else { return };
        if let Map::Brushes(b) = &mut self.map {
            b.set_model_solid(model as usize, solid);
        }
    }

    pub fn set_brush_contents(&mut self, id: i32, contents: Option<u32>) {
        let Some(model) = self.entity(id).map(|e| e.bsp_model).filter(|&m| m > 0) else { return };
        if let Map::Brushes(b) = &mut self.map {
            b.set_model_contents(model as usize, contents);
        }
    }

    pub fn is_on_ground(&self, id: i32) -> bool {
        let flags = match self.tf_player(id) {
            Some(p) => p.mv.flags,
            None => self.entity(id).map_or(0, |e| e.flags),
        };
        flags & FL_ONGROUND != 0
    }

    pub fn clear_ground(&mut self, id: i32) {
        if let Some(p) = self.tf_player_mut(id) {
            p.mv.flags &= !FL_ONGROUND;
            p.mv.ground_entity = NO_ENTITY;
        }
        if let Some(e) = self.entity_mut(id) {
            e.flags &= !FL_ONGROUND;
            e.ground_entity = NO_ENTITY;
        }
    }

    /// CBaseEntity::Teleport; a player's client drops prediction and interpolation.
    pub fn teleport_entity(&mut self, id: i32, origin: Vec3, angles: Option<Vec3>, velocity: Option<Vec3>) {
        let player = self.tf_player(id).is_some();
        let Some(e) = self.entity_mut(id) else { return };
        e.origin = origin;
        if let Some(v) = velocity {
            e.velocity = v;
        }
        e.effects |= EF_NOINTERP;
        if !player {
            if let Some(a) = angles {
                e.angles = a;
            }
            e.ground_entity = NO_ENTITY;
            return;
        }
        if let Some(a) = angles {
            e.angles.y = a.y;
            if let Some(p) = self.tf_player_mut(id) {
                p.eye_angles = a;
            }
        }
        self.clear_ground(id);
        if let Some(p) = self.tf_player_mut(id) {
            p.mv.game_moved = true;
        }
        self.lagcomp.reset(id as usize);
        self.events.push(SimEvent::Teleport { player: id, yaw: None });
    }
}
