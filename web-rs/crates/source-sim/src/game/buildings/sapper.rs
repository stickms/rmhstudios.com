//! CObjectSapper (`sim/buildings/sapper.ts`): snaps to an enemy building, disables it and drains it.

use super::super::damage_info::{DMG_CRUSH, DamageInfo};
use super::super::data::sapper;
use super::super::entity::*;
use super::super::rules::GameRules;
use super::super::v::{angle_vectors, js};
use super::super::world::{EntityFilter, World};
use super::*;
use crate::Vec3;
use crate::collision::CollisionWorld;
use crate::constants::MASK_SOLID;
use crate::events::{SimEvent, SoundEvent};
use crate::types::{NO_ENTITY, TraceResult};

/// The cosine a build point must be within of the view, in 2D.
const PLAYER_FIELD_OF_VIEW: f64 = 0.766;
const MODEL_PLACEMENT: &str = "models/weapons/c_models/c_sapper/c_sapper.mdl";
const MODEL_PLACED: &str = "models/buildables/sapper_placed.mdl";

#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct Sapper {
    pub built_on: i32,
    damage_accumulator: f64,
    last_think_time: f64,
}

impl Default for Sapper {
    fn default() -> Self {
        Self { built_on: NO_ENTITY, damage_accumulator: 0.0, last_think_time: 0.0 }
    }
}

fn s(w: &mut World, id: i32) -> Option<&mut Sapper> {
    match &mut w.building_mut(id)?.kind {
        Kind::Sapper(s) => Some(s),
        _ => None,
    }
}

/// The building it is on.
pub(super) fn target(w: &World, id: i32) -> Option<i32> {
    let Kind::Sapper(s) = &w.building(id)?.kind else { return None };
    w.live_building(s.built_on).map(|_| s.built_on)
}

fn hide(w: &mut World, id: i32) {
    if let Some(e) = w.entity_mut(id) {
        e.solid = SOLID_NONE;
        e.effects |= EF_NODRAW;
    }
}

/// Not solid, hidden until it snaps to a building.
pub(super) fn respawned(w: &mut World, id: i32) {
    if let Some(e) = w.entity_mut(id) {
        e.model = MODEL_PLACEMENT.into();
    }
    hide(w, id);
}

pub(super) fn start_placement(w: &mut World, id: i32) {
    hide(w, id);
    if let Some(e) = w.entity_mut(id) {
        e.solid_flags |= FSOLID_NOT_SOLID;
    }
}

/// The nearest enemy building with a free build point within reach, in view and in sight. `only` restricts it
/// to one building (a teleporter's other end).
pub fn update_attachment_placement(w: &mut World, id: i32, only: Option<i32>) -> bool {
    let Some(b) = w.building_mut(id) else { return false };
    b.o.placement_ok = false;
    let builder = b.o.builder;
    if let Some(s) = s(w, id) {
        s.built_on = NO_ENTITY;
    }
    let Some(yaw) = w.tf_player(builder).map(|p| p.eye_angles.y) else { return false };
    let (Some(spy), Some(me)) = (w.entity(builder), w.entity(id)) else { return false };
    let (spy_origin, team) = (spy.origin, me.team);
    let mut best = sapper::MAX_ATTACH_DISTANCE;
    let mut found = None;
    let eye = super::super::player::eye_position(w, builder);
    let forward = angle_vectors(Vec3::new(0.0, yaw, 0.0)).0;
    for &i in &w.buildings {
        if only.is_some_and(|o| i != o) || i == id {
            continue;
        }
        let (Some(e), Some(other)) = (w.entity(i), w.building(i)) else { continue };
        let o = &other.o;
        if o.placing || o.carried || o.dying || o.object_type == OBJ_ATTACHMENT_SAPPER || e.team == team {
            continue;
        }
        if o.sapped || o.sapper_id != NO_ENTITY {
            continue;
        }
        let point = e.world_space_center();
        if only.is_none() {
            let (mut lx, mut ly) = (point.x - eye.x, point.y - eye.y);
            let ll = js::hypot(&[lx, ly]);
            if ll > 0.0 {
                lx /= ll;
                ly /= ll;
            }
            let fl = js::hypot(&[forward.x, forward.y]);
            let fl = if fl == 0.0 { 1.0 } else { fl };
            if (lx * forward.x + ly * forward.y) / fl <= PLAYER_FIELD_OF_VIEW {
                continue;
            }
            let f = EntityFilter { pass: Some(builder), ignore_players: true, ..Default::default() };
            let filter = |o: i32, mask: u32| w.should_hit(&f, o, mask);
            let mut tr = TraceResult::default();
            w.trace_line(eye, point, MASK_SOLID, Some(&filter), &mut tr);
            if tr.entity != i && tr.fraction != 1.0 {
                continue;
            }
        }
        let d = js::hypot(&[point.x - spy_origin.x, point.y - spy_origin.y, point.z - spy_origin.z]);
        if only.is_some() || d < best {
            best = d;
            found = Some((i, point, e.angles));
        }
    }
    let Some((found, point, angles)) = found else {
        if let Some(e) = w.entity_mut(id) {
            e.effects |= EF_NODRAW;
        }
        return false;
    };
    if let Some(e) = w.entity_mut(id) {
        e.effects &= !EF_NODRAW;
        e.origin = point;
        e.angles = angles;
    }
    if let Some(s) = s(w, id) {
        s.built_on = found;
    }
    if let Some(b) = w.building_mut(id) {
        b.o.build_origin = point;
        b.o.placement_ok = true;
    }
    true
}

/// Attaches to the building, then builds (0.1 s).
pub fn attach_and_build(w: &mut World, id: i32, spy: i32) -> bool {
    let free = target(w, id).filter(|&t| w.building(t).is_some_and(|b| b.o.sapper_id == NO_ENTITY));
    let Some(target) = free else {
        w.remove(id);
        return false;
    };
    if let Some(b) = w.building_mut(target) {
        b.o.sapper_id = id;
    }
    w.set_parent(id, Some(target));
    if !start_building(w, id, spy) {
        return false;
    }
    if let Some(e) = w.entity_mut(id) {
        e.solid = SOLID_NONE;
        e.model = MODEL_PLACEMENT.into();
    }
    true
}

pub(super) fn go_active(w: &mut World, id: i32) {
    let Some(target) = target(w, id) else {
        w.remove(id);
        return;
    };
    if let Some(e) = w.entity_mut(id) {
        e.model = MODEL_PLACED.into();
        e.solid = SOLID_NONE;
        e.take_damage = DAMAGE_YES;
    }
    if let Some(b) = w.building_mut(target) {
        b.o.sapped = true;
        b.o.sapper_id = id;
    }
    update_disabled_state(w, target);
    let builder = w.building(id).map_or(NO_ENTITY, |b| b.o.builder);
    if let Some(b) = w.building(target) {
        w.events.push(SimEvent::Object(crate::events::ObjectEvent {
            kind: "sapped",
            object: target,
            object_type: b.o.object_type,
            owner: b.o.builder,
            attacker: Some(builder),
            ..Default::default()
        }));
    }
    sound(w, "Weapon_Sapper.Plant", id);
    sound(w, "Weapon_Sapper.Timer", id);
    let now = w.curtime;
    if let Some(s) = s(w, id) {
        s.damage_accumulator = 0.0;
        s.last_think_time = now;
    }
    set_context_think_in(w, id, sapper::THINK_INTERVAL);
}

pub(super) fn context_think(w: &mut World, rules: &mut GameRules, id: i32) {
    let Some(b) = w.building(id) else { return };
    if b.o.building || b.o.placing {
        return;
    }
    let builder = b.o.builder;
    let Some(target) = target(w, id) else {
        w.remove(id);
        return;
    };
    if w.building(target).is_some_and(|b| b.o.dying) {
        return;
    }
    let now = w.curtime;
    let Some(s) = s(w, id) else { return };
    s.damage_accumulator += (now - s.last_think_time) * sapper::DAMAGE_PER_SECOND;
    let damage = s.damage_accumulator.trunc();
    s.damage_accumulator -= damage;
    s.last_think_time = now;
    set_context_think_in(w, id, sapper::THINK_INTERVAL);
    if damage > 0.0 {
        let info = DamageInfo {
            attacker: builder,
            inflictor: id,
            damage,
            damage_type: DMG_CRUSH,
            kill_icon: "obj_attachment_sapper".into(),
            position: w.entity(id).map_or(Vec3::ZERO, |e| e.origin),
            ..Default::default()
        };
        w.apply_damage(rules, target, &info);
    }
}

/// The building stays disabled for a moment.
pub(super) fn killed(w: &mut World, id: i32) {
    if let Some(target) = target(w, id) {
        set_plasma_disabled(w, target, sapper::REMOVE_DISABLE_TIME);
    }
}

pub(super) fn removed(w: &mut World, id: i32) {
    w.events.push(SimEvent::Sound(SoundEvent {
        name: "Weapon_Sapper.Timer".into(),
        entity: id,
        stop: true,
        ..Default::default()
    }));
    if let Some(target) = target(w, id)
        && w.building(target).is_some_and(|b| b.o.sapper_id == id)
    {
        if let Some(b) = w.building_mut(target) {
            b.o.sapped = false;
            b.o.sapper_id = NO_ENTITY;
        }
        update_disabled_state(w, target);
    }
}
