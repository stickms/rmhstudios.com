//! Spawning, resupply, the class and team commands.

use super::*;
use crate::events::SimEvent;
use crate::game::items::{effects, schema};
use crate::game::movement::OBS_MODE_ROAMING;
use crate::game::spawn::{drop_to_ground, select_spawn_point};
use crate::game::weapons;

fn refill_weapons(w: &mut World, rules: &mut GameRules, id: i32) {
    for slot in 0..WEAPON_SLOTS {
        weapons::refill(w, rules, id, slot);
    }
}

fn made(stats: weapon::WeaponStats, attributes: AttributeSet) -> Weapon {
    let mut x = Weapon::new(stats);
    x.provide_on_active = attributes.apply("provide_on_active", 0.0) == 1.0;
    x.attributes = attributes;
    weapons::energy::init(&mut x);
    x
}

/// The weapon that a server says is in a slot; one that is not known keeps its place.
pub(super) fn weapon_of(catalog: &schema::Catalog, defindex: i32, class: i32, slot: usize) -> Weapon {
    match schema::weapon_for_item(catalog, defindex, class) {
        Some((stats, attributes)) => made(stats, attributes),
        None => Weapon::new(weapon::WeaponStats { defindex, slot: slot as i32, ..Default::default() }),
    }
}

/// CTFPlayer::GiveDefaultItems: the class's loadout, its stock item where none was chosen.
fn give_default_items(w: &mut World, rules: &mut GameRules, id: i32) {
    for slot in 0..WEAPON_SLOTS {
        weapons::on_owner_death(w, rules, id, slot);
    }
    let catalog = w.catalog.clone();
    let Some(p) = w.tf_player_mut(id) else { return };
    for x in p.weapons.iter_mut() {
        *x = None;
    }
    let plan = schema::plan_loadout(&catalog, p.player_class, p.loadouts.get(&p.player_class));
    for (stats, attributes) in plan.weapons {
        let slot = usize::try_from(stats.slot).ok().filter(|&s| s < WEAPON_SLOTS && p.weapons[s].is_none());
        if let Some(slot) = slot {
            let mut x = made(stats, attributes);
            x.refill();
            p.weapons[slot] = Some(x);
        }
    }
    p.worn_attributes = plan.worn;
    p.items = plan.items;
    p.loadout_dirty.remove(&p.player_class);
    p.active_slot = -1;
    p.last_slot = -1;
}

/// CTFPlayer::Spawn. False when there is no spawn point (the player stays dead).
pub fn spawn_player(w: &mut World, rules: &mut GameRules, id: i32) -> bool {
    let Some(team) = w.entity(id).map(|e| e.team) else { return false };
    if team != TF_TEAM_RED && team != TF_TEAM_BLUE {
        return false;
    }
    let Some(p) = w.tf_player_mut(id) else { return false };
    if p.desired_class > 0 && p.desired_class < TF_CLASS_COUNT && p.desired_class != p.player_class {
        p.player_class = p.desired_class;
        p.weapons = Default::default();
    }
    if p.player_class <= 0 {
        return false;
    }
    let class = p.player_class;
    let Some(spot) = select_spawn_point(w, id) else { return false };
    let Some((origin, angles)) = w.entity(spot).map(|s| (s.origin, s.angles)) else { return false };

    // Reset the movement state.
    let Some(p) = w.tf_player_mut(id) else { return false };
    p.mv = MoveState::new(class, team);
    p.mv.view_offset_z = class_speeds::class_eye_height(class);
    if let Some(e) = w.entity_mut(id) {
        e.origin = origin;
        e.velocity = Vec3::ZERO;
        e.base_velocity = Vec3::ZERO;
    }
    super::think::sync_from_move(w, id);
    drop_to_ground(w, id);
    let Some(p) = w.tf_player_mut(id) else { return false };
    p.eye_angles = Vec3::new(0.0, angles.y, 0.0);
    p.spawn_yaw = angles.y;
    p.life_state = LIFE_ALIVE;
    p.mv.dead = false;
    p.mv.move_type = MOVETYPE_WALK;
    p.observer_mode = super::super::movement::OBS_MODE_NONE;
    let now = w.curtime;
    if let Some(e) = w.entity_mut(id) {
        e.angles = angles;
        e.move_type = MOVETYPE_WALK;
        e.solid = SOLID_BBOX;
        e.solid_flags &= !FSOLID_NOT_SOLID;
        e.take_damage = DAMAGE_YES;
        e.effects &= !EF_NODRAW;
        e.effects |= EF_NOINTERP;
        e.mins = VEC_HULL_MIN;
        e.maxs = VEC_HULL_MAX;
    }
    let Some(p) = w.tf_player_mut(id) else { return false };
    p.cond.clear();
    p.healers.clear();
    p.afterburn_duration = 0.0;
    p.blast_jump_state = 0;
    p.damagers.clear();
    p.last_damage_time = -1000.0;
    p.accumulated_regen = 0.0;
    p.heal_fraction = 0.0;
    p.last_regen_at = now;
    p.respawn_at = 0.0;
    p.cloak_meter = 100.0;
    p.carried_flag = NO_ENTITY;

    // Items first: max health and ammo read their attributes.
    if p.weapons.iter().all(Option::is_none) || p.loadout_pending() {
        give_default_items(w, rules, id);
    } else {
        refill_weapons(w, rules, id);
    }
    init_class(w, id);
    reset_meters(w, id, true);
    if let Some(p) = w.tf_player_mut(id) {
        p.active_slot = -1;
    }
    if let Some(first) = w.tf_player(id).and_then(|p| p.weapons.iter().position(Option::is_some)) {
        switch_to_slot(w, rules, id, first as i32);
    }
    let Some(p) = w.tf_player_mut(id) else { return false };
    p.last_slot = -1;
    p.do_animation_event(PLAYERANIMEVENT_SPAWN);
    w.lagcomp.reset(id as usize);
    // Link to the volumes we spawned in (respawn room) right away.
    w.touch_triggers(rules, id);
    w.events.push(SimEvent::Spawn { player: id, team, class });
    w.events.push(SimEvent::Teleport { player: id, yaw: Some(angles.y) });
    rules.on_player_spawned(w, id);
    true
}

/// InitClass: max health and full ammo.
fn init_class(w: &mut World, id: i32) {
    let Some(p) = w.tf_player_mut(id) else { return };
    let max = p.compute_max_health();
    p.refill_ammo();
    if let Some(e) = w.entity_mut(id) {
        e.max_health = max;
        e.health = max;
    }
}

fn reset_meters(w: &mut World, id: i32, spawn: bool) {
    if let Some(p) = w.tf_player_mut(id) {
        effects::reset_unlock_meters(p, spawn);
    }
}

/// CTFPlayer::Regenerate (resupply cabinet).
pub fn regenerate(w: &mut World, rules: &mut GameRules, id: i32, refill: bool) {
    let Some((old_health, old_max)) = w.entity(id).map(|e| (e.health, e.max_health)) else { return };
    let Some(p) = w.tf_player(id) else { return };
    if p.life_state != LIFE_ALIVE {
        return;
    }
    // A loadout chosen since the last spawn is put on here.
    if p.loadout_pending() {
        let active = p.active_slot;
        give_default_items(w, rules, id);
        let slot = w.tf_player(id).and_then(|p| {
            usize::try_from(active)
                .ok()
                .filter(|&s| p.weapons.get(s).is_some_and(Option::is_some))
                .or_else(|| p.weapons.iter().position(Option::is_some))
        });
        if let Some(slot) = slot {
            switch_to_slot(w, rules, id, slot as i32);
        }
        if let Some(p) = w.tf_player_mut(id) {
            p.last_slot = -1;
        }
    }
    let Some(p) = w.tf_player(id) else { return };
    let max = p.compute_max_health();
    if let Some(e) = w.entity_mut(id) {
        e.max_health = max;
    }
    if refill {
        if let Some(e) = w.entity_mut(id) {
            e.health = js::max(if old_health > old_max { old_health } else { 0.0 }, max);
        }
        let Some(p) = w.tf_player_mut(id) else { return };
        for c in [
            tf_cond::BURNING,
            tf_cond::URINE,
            tf_cond::MAD_MILK,
            tf_cond::BLEEDING,
            tf_cond::ENERGY_BUFF,
            tf_cond::PHASE,
        ] {
            p.cond.remove(c);
        }
        p.afterburn_duration = 0.0;
        p.cloak_meter = 100.0;
        reset_meters(w, id, false);
        let Some(p) = w.tf_player_mut(id) else { return };
        let keep = (hook_int(p.hook_player("grenades1_resupply_denied", 0.0)) != 0.0).then_some(p.ammo[4]);
        p.refill_ammo();
        if let Some(k) = keep {
            p.ammo[4] = k;
        }
        refill_weapons(w, rules, id);
    }
    w.events.push(SimEvent::Pickup { player: id, item: "regenerate".into() });
}

/// HandleCommand_JoinClass: instant in a respawn room (or with no class yet), else on the next spawn.
pub fn request_class(w: &mut World, rules: &mut GameRules, id: i32, class: i32) {
    if class <= 0 || class >= TF_CLASS_COUNT {
        return;
    }
    let Some(p) = w.tf_player_mut(id) else { return };
    p.desired_class = class;
    if p.life_state != LIFE_ALIVE {
        let none = p.player_class == 0;
        let instant = crate::game::rules::RulesWorld::player(w, id).is_some_and(|r| rules.can_spawn_instantly(&r));
        if none || instant {
            rules.respawn_now(w, id, false);
        }
        return;
    }
    if class == p.player_class {
        return;
    }
    if p.own_respawn_room_count > 0 {
        rules.respawn_now(w, id, true);
    }
}

/// ChangeTeam — the living die (no credit), then wait for a wave.
pub fn request_team(w: &mut World, rules: &mut GameRules, id: i32, team: i32) {
    let Some(old) = w.entity(id).map(|e| e.team) else { return };
    if team == old {
        return;
    }
    if w.tf_player(id).is_some_and(|p| p.life_state == LIFE_ALIVE) {
        super::damage::commit_suicide(w, rules, id, false);
    }
    if let Some(e) = w.entity_mut(id) {
        e.team = team;
    }
    if let Some(p) = w.tf_player_mut(id) {
        p.mv.team = team;
    }
    w.events.push(SimEvent::Team { player: id, team, old_team: old });
    if team == TEAM_SPECTATOR || team == TEAM_UNASSIGNED {
        if let Some(p) = w.tf_player_mut(id) {
            p.observer_mode = OBS_MODE_ROAMING;
            p.respawn_at = 0.0;
        }
    } else {
        let Some(r) = crate::game::rules::RulesWorld::player(w, id) else { return };
        let at = rules.next_respawn_time(w, &r);
        if let Some(p) = w.tf_player_mut(id) {
            p.respawn_at = at;
        }
    }
}
