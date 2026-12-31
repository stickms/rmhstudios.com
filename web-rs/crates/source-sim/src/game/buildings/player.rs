//! A player's buildings (`sim/buildings/player-objects.ts`): what he may build, the build menu's commands, and
//! picking them up.

use super::super::conditions::tf_cond;
use super::super::items::attributes::hook_int;
use super::super::player::switch_to_slot;
use super::super::rules::{GR_STATE_BETWEEN_RNDS, GR_STATE_RND_RUNNING, GR_STATE_STALEMATE, GameRules};
use super::super::v::angle_vectors;
use super::super::weapon::TF_AMMO_METAL;
use super::super::weapons::{self, Kind, builder};
use super::super::world::World;
use super::*;
use crate::Vec3;
use crate::collision::CollisionWorld;
use crate::constants::*;
use crate::events::{EffectEvent, SoundEvent};
use crate::types::{TraceResult, WORLD_ENTITY};

pub const CB_CAN_BUILD: i32 = 0;
pub const CB_CANNOT_BUILD: i32 = 1;
pub const CB_LIMIT_REACHED: i32 = 2;
pub const CB_NEED_RESOURCES: i32 = 3;
pub const CB_UNKNOWN_OBJECT: i32 = 5;

const PICKUP_RANGE: f64 = 150.0;
const RESCUE_MIN_RANGE_SQ: f64 = 250.0 * 250.0;
const RESCUE_MAX_RANGE: f64 = 5500.0;
const MELEE_SLOT: usize = 2;

/// The slot of the builder weapon that builds this type.
pub fn builder_slot_for(w: &World, player: i32, object_type: i32) -> Option<usize> {
    let p = w.tf_player(player)?;
    p.weapons.iter().position(|x| {
        x.as_ref().is_some_and(|x| x.kind == Kind::Builder && builder::can_build_type(x.tf.sapper_mode, object_type))
    })
}

fn owned<'a>(w: &'a World, player: i32) -> impl Iterator<Item = (i32, &'a Obj)> + 'a {
    w.buildings.iter().filter_map(|&i| w.live_building(i).map(|b| (i, &b.o))).filter(move |(_, o)| o.builder == player)
}

/// Blueprints do not count.
pub fn object_of_type(w: &World, player: i32, object_type: i32, mode: i32) -> Option<i32> {
    owned(w, player)
        .find(|(_, o)| !(o.placing && !o.carried) && o.object_type == object_type && o.object_mode == mode)
        .map(|(i, _)| i)
}

pub fn num_objects(w: &World, player: i32, object_type: i32, mode: i32) -> usize {
    owned(w, player)
        .filter(|(_, o)| !(o.placing && !o.carried) && o.object_type == object_type)
        .filter(|(_, o)| object_type == OBJ_ATTACHMENT_SAPPER || o.object_mode == mode)
        .count()
}

/// The building a player carries.
pub fn carried_object_of(w: &World, player: i32) -> Option<i32> {
    owned(w, player).find(|(_, o)| o.carried).map(|(i, _)| i)
}

pub fn can_build(w: &World, player: i32, object_type: i32, mode: i32) -> i32 {
    if !(0..OBJ_LAST).contains(&object_type) {
        return CB_UNKNOWN_OBJECT;
    }
    if mode < 0 || mode > i32::from(object_type == OBJ_TELEPORTER) {
        return CB_CANNOT_BUILD;
    }
    let Some(p) = w.tf_player(player) else { return CB_CANNOT_BUILD };
    if builder_slot_for(w, player, object_type).is_none() && !class_can_build(p.player_class, object_type) {
        return CB_CANNOT_BUILD;
    }
    let existing = object_of_type(w, player, object_type, mode);
    if existing.and_then(|i| w.building(i)).is_some_and(|b| b.o.carried) {
        return CB_CAN_BUILD;
    }
    let info = object_info(object_type);
    if info.max_objects != -1.0 && num_objects(w, player, object_type, mode) as f64 >= info.max_objects {
        return CB_LIMIT_REACHED;
    }
    if p.ammo[TF_AMMO_METAL] < object_cost(object_type) {
        return CB_NEED_RESOURCES;
    }
    CB_CAN_BUILD
}

/// The build menu picked something: the builder weapon takes the type and comes out with the blueprint.
pub fn start_building_object_of_type(
    w: &mut World,
    rules: &mut GameRules,
    player: i32,
    object_type: i32,
    mode: i32,
) -> bool {
    if !w.is_alive(player) || can_build(w, player, object_type, mode) != CB_CAN_BUILD {
        return false;
    }
    let Some(slot) = builder_slot_for(w, player, object_type) else { return false };
    let Some(p) = w.tf_player_mut(player) else { return false };
    if let Some(x) = &mut p.weapons[slot] {
        builder::set_sub_type(x, object_type);
        x.tf.object_mode = mode;
    }
    let (active, last) = (p.active_slot, p.last_slot);
    if active == slot as i32 {
        // Deployed again with the new type.
        weapons::holster(w, rules, player, slot);
        if let Some(p) = w.tf_player_mut(player) {
            p.active_slot = -1;
        }
        let ok = switch_to_slot(w, rules, player, slot as i32);
        if let Some(p) = w.tf_player_mut(player) {
            p.last_slot = last;
        }
        return ok;
    }
    switch_to_slot(w, rules, player, slot as i32)
}

/// The destruction PDA. Sapped buildings cannot be.
pub fn detonate_object_of_type(w: &mut World, rules: &mut GameRules, player: i32, object_type: i32, mode: i32) -> bool {
    let Some(id) = object_of_type(w, player, object_type, mode) else { return false };
    let Some(b) = w.building(id) else { return false };
    if b.o.sapped || b.o.plasma_disabled {
        return false;
    }
    let carried = b.o.carried;
    object_event(w, "removed", id, object_type, player);
    if carried {
        drop_carried_object(w, id);
        if let Some(slot) = builder_slot_for(w, player, object_type)
            && w.tf_player(player).is_some_and(|p| p.active_slot == slot as i32)
        {
            switch_owners_weapon_to_last(w, rules, player);
        }
    }
    detonate(w, rules, id);
    true
}

/// `build <type> <mode>` and `destroy <type> <mode>`.
pub fn handle_build_command(
    w: &mut World,
    rules: &mut GameRules,
    player: i32,
    build: bool,
    object_type: i32,
    mode: i32,
) -> bool {
    if !(0..OBJ_LAST).contains(&object_type) || !(0..=1).contains(&mode) || w.tf_player(player).is_none() {
        return false;
    }
    if build {
        start_building_object_of_type(w, rules, player, object_type, mode)
    } else {
        detonate_object_of_type(w, rules, player, object_type, mode)
    }
}

fn switch_to_any(w: &mut World, rules: &mut GameRules, player: i32) {
    for slot in 0..super::super::weapon::WEAPON_SLOTS {
        if w.tf_player(player).is_some_and(|p| p.weapons[slot].is_some())
            && switch_to_slot(w, rules, player, slot as i32)
        {
            break;
        }
    }
}

pub fn switch_owners_weapon_to_last(w: &mut World, rules: &mut GameRules, player: i32) {
    let Some(p) = w.tf_player(player) else { return };
    let last = p.last_slot;
    if p.player_class == TF_CLASS_ENGINEER {
        if p.weapons[MELEE_SLOT].is_some() {
            switch_to_slot(w, rules, player, MELEE_SLOT as i32);
        } else {
            switch_to_any(w, rules, player);
        }
        if let Some(p) = w.tf_player_mut(player) {
            p.last_slot = if last == MELEE_SLOT as i32 { 0 } else { last };
        }
    } else if last >= 0 && !switch_to_slot(w, rules, player, last) {
        switch_to_any(w, rules, player);
    }
}

pub fn select_last_item(w: &mut World, rules: &mut GameRules, player: i32) {
    let Some(p) = w.tf_player(player) else { return };
    let last = p.last_slot;
    if usize::try_from(last).is_ok_and(|s| p.weapons.get(s).is_some_and(Option::is_some)) {
        switch_to_slot(w, rules, player, last);
    }
}

/// building_teleporting_pickup on the active weapon: the metal a long-range pickup costs.
fn rescue_pickup_cost(w: &World, player: i32) -> i32 {
    let Some(p) = w.tf_player(player) else { return 0 };
    p.active_weapon().map_or(0, |x| hook_int(p.hook_weapon(x, true, "building_teleporting_pickup", 0.0)) as i32)
}

fn can_pickup(w: &World, rules: &GameRules, player: i32, id: i32) -> bool {
    let (Some(b), Some(p)) = (w.live_building(id), w.tf_player(player)) else { return false };
    let o = &b.o;
    if o.building || o.placing || o.upgrading || o.sapped || o.plasma_disabled || o.carried || o.dying {
        return false;
    }
    if o.object_type == OBJ_ATTACHMENT_SAPPER || o.level != o.highest_level {
        return false;
    }
    if !w.is_alive(player) || carried_object_of(w, player).is_some() {
        return false;
    }
    let team = w.entity(player).map_or(0, |e| e.team);
    if rules.is_humiliated(team)
        || !matches!(rules.state, GR_STATE_RND_RUNNING | GR_STATE_STALEMATE | GR_STATE_BETWEEN_RNDS)
    {
        return false;
    }
    let eye = super::super::player::eye_position(w, player);
    let origin = w.entity(id).map_or(Vec3::ZERO, |e| e.origin);
    let (dx, dy, dz) = (eye.x - origin.x, eye.y - origin.y, eye.z - origin.z);
    let d2 = dx * dx + dy * dy + dz * dz;
    let cost = rescue_pickup_cost(w, player);
    if cost != 0 {
        // The Rescue Ranger: any range for that much metal, but for a dead zone.
        if d2 > PICKUP_RANGE * PICKUP_RANGE && d2 < RESCUE_MIN_RANGE_SQ {
            return false;
        }
        return !(d2 >= RESCUE_MIN_RANGE_SQ && p.ammo[TF_AMMO_METAL] < cost);
    }
    d2 <= PICKUP_RANGE * PICKUP_RANGE
}

/// One of the player's buildings under the crosshair is picked up.
pub fn try_to_pickup_building(w: &mut World, rules: &mut GameRules, player: i32) -> bool {
    if !w.is_alive(player) || carried_object_of(w, player).is_some() {
        return false;
    }
    let Some(p) = w.tf_player(player) else { return false };
    if p.cond.has(tf_cond::TAUNTING) {
        return false;
    }
    let angles = p.eye_angles;
    let eye = super::super::player::eye_position(w, player);
    let forward = angle_vectors(angles).0;
    let cost = rescue_pickup_cost(w, player);
    let range = if cost != 0 { RESCUE_MAX_RANGE } else { PICKUP_RANGE };
    let end = Vec3::new(eye.x + forward.x * range, eye.y + forward.y * range, eye.z + forward.z * range);
    let mut best = None;
    let mut best_dist2 = range * range;
    let Some(origin) = w.entity(player).map(|e| e.origin) else { return false };
    for (i, o) in owned(w, player) {
        if o.placing || o.carried {
            continue;
        }
        let Some(e) = w.entity(i) else { continue };
        let (dx, dy, dz) = (e.origin.x - origin.x, e.origin.y - origin.y, e.origin.z - origin.z);
        let d2 = dx * dx + dy * dy + dz * dz;
        if d2 > best_dist2 {
            continue;
        }
        let only = |other: i32, _: u32| other == WORLD_ENTITY || other == i;
        let mut tr = TraceResult::default();
        w.trace_line(eye, end, MASK_SOLID | CONTENTS_HITBOX, Some(&only), &mut tr);
        if tr.entity == i && tr.fraction < 1.0 {
            best = Some(i);
            best_dist2 = d2;
        }
    }
    let Some(obj) = best.filter(|&i| can_pickup(w, rules, player, i)) else {
        if best.is_some() {
            let mut s = SoundEvent { name: "Player.UseDeny".into(), entity: player, ..Default::default() };
            s.recipients.to = Some(player);
            w.emit_sound(s);
        }
        return false;
    };
    if cost != 0 {
        let origin = w.entity(obj).map_or(Vec3::ZERO, |e| e.origin);
        let (ex, ey, ez) = (eye.x - origin.x, eye.y - origin.y, eye.z - origin.z);
        if ex * ex + ey * ey + ez * ez > RESCUE_MIN_RANGE_SQ {
            if let Some(p) = w.tf_player_mut(player) {
                p.ammo[TF_AMMO_METAL] = (p.ammo[TF_AMMO_METAL] - cost).max(0);
            }
            let blue = w.entity(player).is_some_and(|e| e.team == TF_TEAM_BLUE);
            w.emit_effect(EffectEvent {
                system: Some(if blue { "teleported_blue" } else { "teleported_red" }.into()),
                pos: origin,
                ..Default::default()
            });
            sound(w, "Building_Teleporter.Send", obj);
            sound(w, "Building_Teleporter.Receive", player);
        }
    }
    make_carried_object(w, obj, player);
    let Some((kind, mode)) = w.building(obj).map(|b| (b.o.object_type, b.o.object_mode)) else { return true };
    if let Some(slot) = builder_slot_for(w, player, kind) {
        let Some(p) = w.tf_player_mut(player) else { return true };
        if let Some(x) = &mut p.weapons[slot] {
            builder::set_sub_type(x, kind);
            x.tf.object_mode = mode;
        }
        let last = p.active_slot;
        if last == slot as i32 {
            weapons::holster(w, rules, player, slot);
            if let Some(p) = w.tf_player_mut(player) {
                p.active_slot = -1;
            }
        }
        switch_to_slot(w, rules, player, slot as i32);
        let next = w.curtime + 0.5;
        if let Some(p) = w.tf_player_mut(player) {
            if last >= 0 && last != slot as i32 {
                p.last_slot = last;
            }
            if let Some(x) = &mut p.weapons[slot] {
                x.next_secondary_attack = next;
            }
        }
    }
    true
}

/// The Engineer's half of DoClassSpecialSkill: pick up the building in front of you.
pub fn engineer_special_skill(w: &mut World, rules: &mut GameRules, player: i32) -> bool {
    w.tf_player(player).is_some_and(|p| p.player_class == TF_CLASS_ENGINEER) && try_to_pickup_building(w, rules, player)
}

/// RemoveAllObjects: exploding (a team change, leaving) or silently (a class change).
pub fn remove_all_objects(w: &mut World, rules: &mut GameRules, player: i32, explode: bool) {
    let mine: Vec<i32> = owned(w, player).map(|(i, _)| i).collect();
    for id in mine.into_iter().rev() {
        let Some(b) = w.live_building(id) else { continue };
        if explode {
            let kind = b.o.object_type;
            object_event(w, "removed", id, kind, player);
            detonate(w, rules, id);
        } else {
            remove_object_quietly(w, id);
        }
    }
}
