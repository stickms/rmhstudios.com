//! Hits through armour, and dying (`CsPlayer.onTakeDamage`, `die`).

use super::items::drop_weapon;
use super::*;
use crate::combat::{apply_armor, hit_group_multiplier};
use crate::world::{cs, is_enemy, teammates_are_enemies};
use source_sim::events::{DamageEvent, DeathEvent, EffectEvent, EffectKind, SimEvent};
use source_sim::game::damage_info::*;
use source_sim::game::player::PLAYERANIMEVENT_DIE;
use source_sim::game::rules::{LIFE_DYING, RulesWorld};
use source_sim::game::v::js;
use source_sim::game::weapon::{SLOT_PRIMARY, SLOT_SECONDARY};

/// The health it took.
pub fn on_take_damage(w: &mut World, rules: &mut GameRules, id: i32, info: &DamageInfo) -> f64 {
    let now = w.curtime;
    let (Some(e), Some(p)) = (w.entity(id), cs_player(w, id)) else { return 0.0 };
    if p.life_state != LIFE_ALIVE || e.take_damage == DAMAGE_NO || e.flags & FL_GODMODE != 0 || now < p.immune_until {
        return 0.0;
    }
    let (team, prev) = (e.team, e.health);
    let attacker = Some(info.attacker).filter(|&a| a != id && w.is_player(a));
    let mut damage = info.damage;
    let friendly = attacker.and_then(|a| w.entity(a)).is_some_and(|a| a.team == team);
    if friendly && !teammates_are_enemies(w) {
        if !w.options.friendly_fire {
            return 0.0;
        }
        damage *= if info.damage_type & DMG_BULLET != 0 {
            FF_DAMAGE_REDUCTION_BULLETS
        } else if info.damage_type & DMG_BLAST != 0 {
            FF_DAMAGE_REDUCTION_GRENADE
        } else {
            FF_DAMAGE_REDUCTION_OTHER
        };
    }
    let aimed = info.damage_type & (DMG_BULLET | DMG_SLASH) != 0;
    let group = if aimed { info.hit_group } else { HITGROUP_GENERIC };
    if aimed {
        damage *= hit_group_multiplier(group);
    }
    let table = cs(w).weapons.clone();
    let weapon = if info.weapon_def_index >= 0 { table.by_defindex(info.weapon_def_index) } else { None };
    let mut armor_lost = 0.0;
    if p.armor > 0.0 && info.damage_type & (DMG_FALL | DMG_BURN) == 0 {
        let r = apply_armor(damage, group, p.armor, p.helmet, weapon.map_or(1.0, |x| x.armor_ratio));
        damage = r.health;
        armor_lost = r.armor;
    }
    // Health and armour are whole numbers: the fraction is dropped.
    let health = prev - damage.trunc();
    let removed = prev - health;
    let counted = js::min(removed, js::max(prev, 0.0));
    if let Some(e) = w.entity_mut(id) {
        e.health = health;
    }
    if let Some(p) = cs_player_mut(w, id) {
        p.armor = js::max(0.0, p.armor - armor_lost.trunc());
        p.last_damage_time = now;
        if let Some(a) = attacker.filter(|_| removed > 0.0) {
            match p.damage_from.iter_mut().find(|d| d.0 == a) {
                Some(d) => d.1 += counted,
                None => p.damage_from.push((a, counted)),
            }
        }
        // Tagging: a bullet slows whom it hits.
        if let Some(x) = weapon.filter(|_| info.damage_type & DMG_BULLET != 0) {
            let flinch = if removed >= FLINCH_LARGE_DAMAGE { x.flinch_large } else { x.flinch_small };
            p.velocity_modifier = js::min(p.velocity_modifier, flinch);
        }
        let punch = js::min(4.0, removed * 0.05) * if group == HITGROUP_HEAD { 2.0 } else { 1.0 };
        p.mv.punch_angle.x = js::max(-8.0, p.mv.punch_angle.x - punch);
    }
    if let Some(a) = attacker.and_then(|a| cs_player_mut(w, a)) {
        a.stats.damage += counted;
    }
    w.events.push(SimEvent::Damage(DamageEvent {
        victim: id,
        attacker: info.attacker,
        amount: removed,
        health: js::max(0.0, health),
        custom_kill: info.custom_kill,
        pos: info.position,
        ..Default::default()
    }));
    if health <= 0.0 {
        if cs_player(w, id).is_some_and(|p| p.buddha) {
            if let Some(e) = w.entity_mut(id) {
                e.health = 1.0;
            }
        } else {
            die(w, rules, id, info);
        }
    }
    removed
}

/// Dies without credit to anyone (a change of team, `kill`).
pub fn commit_suicide(w: &mut World, rules: &mut GameRules, id: i32) {
    suicide(w, rules, id, DMG_GENERIC);
}

/// The console's `explode`.
pub fn explode(w: &mut World, rules: &mut GameRules, id: i32) {
    suicide(w, rules, id, DMG_BLAST | DMG_CRITICAL);
}

fn suicide(w: &mut World, rules: &mut GameRules, id: i32, damage_type: u32) {
    if cs_player(w, id).is_none_or(|p| p.life_state != LIFE_ALIVE) {
        return;
    }
    let Some(e) = w.entity_mut(id) else { return };
    let info = DamageInfo {
        attacker: id,
        inflictor: id,
        damage: e.health + 1000.0,
        damage_type,
        custom_kill: TF_DMG_CUSTOM_SUICIDE,
        ..Default::default()
    };
    e.health = 0.0;
    die(w, rules, id, &info);
}

/// Another enemy who did the most, and more than 40, in this life.
fn assister_of(w: &World, id: i32, scorer: Option<i32>) -> Option<i32> {
    let mut best = ASSIST_DAMAGE - 1.0;
    let mut found = None;
    for &(a, damage) in &cs_player(w, id)?.damage_from {
        if damage > best && Some(a) != scorer && w.is_player(a) && is_enemy(w, a, id) {
            best = damage;
            found = Some(a);
        }
    }
    found
}

fn die(w: &mut World, rules: &mut GameRules, id: i32, info: &DamageInfo) {
    let now = w.curtime;
    let Some(p) = cs_player_mut(w, id).filter(|p| p.life_state == LIFE_ALIVE) else { return };
    p.life_state = LIFE_DYING;
    p.death_time = now;
    let class = p.player_class;
    if let Some(e) = w.entity_mut(id) {
        e.take_damage = DAMAGE_NO;
    }
    let scorer = Some(info.attacker).filter(|&a| a != id && w.is_player(a));
    let enemy_kill = scorer.is_some_and(|s| is_enemy(w, s, id));
    let assister = assister_of(w, id, scorer);
    if let Some(p) = cs_player_mut(w, id) {
        p.stats.deaths += 1.0;
        if scorer.is_none() {
            p.stats.suicides += 1.0;
        }
    }
    if let Some(s) = scorer.and_then(|s| cs_player_mut(w, s)) {
        if enemy_kill {
            s.stats.kills += 1.0;
            if is_headshot(info.custom_kill) {
                s.stats.headshots += 1.0;
            }
        } else {
            s.stats.kills -= 1.0;
        }
    }
    if let Some(a) = assister.and_then(|a| cs_player_mut(w, a)) {
        a.stats.assists += 1.0;
    }
    w.events.push(SimEvent::Death(DeathEvent {
        victim: id,
        attacker: scorer.unwrap_or(0),
        assister: assister.unwrap_or(0),
        inflictor: info.inflictor.max(0),
        weapon: info.kill_icon.clone(),
        weapon_def_index: info.weapon_def_index,
        custom_kill: info.custom_kill,
        damage_type: info.damage_type,
        victim_class: class,
        ..Default::default()
    }));
    let Some((origin, velocity, team)) = w.entity(id).map(|e| (e.origin, e.velocity, e.team)) else { return };
    w.emit_effect(EffectEvent {
        kind: EffectKind::Ragdoll,
        pos: origin,
        entity: Some(id),
        team: Some(team),
        value: Some(f64::from(class)),
        // Where the blow landed, and which way it pushes.
        start: Some(info.position),
        force: Some(info.force + velocity),
        ..Default::default()
    });

    // The best gun and the bomb stay on the ground.
    if w.options.is_server {
        let has = |w: &World, slot: i32| cs_player(w, id).is_some_and(|p| p.weapons[slot as usize].is_some());
        let gun = if has(w, SLOT_PRIMARY) { SLOT_PRIMARY } else { SLOT_SECONDARY };
        for slot in [gun, SLOT_PDA2] {
            if has(w, slot) {
                drop_weapon(w, rules, id, slot as usize);
            }
        }
    }
    if defusing(w, id) {
        c4::stop_defuse(w, id);
    }
    if let Some(p) = cs_player_mut(w, id) {
        p.weapons = Default::default();
        p.active_slot = -1;
        p.last_slot = -1;
        p.armor = 0.0;
        p.helmet = false;
        p.defuser = false;
        p.mv.dead = true;
        p.mv.move_type = MOVETYPE_NONE;
        p.do_animation_event(PLAYERANIMEVENT_DIE);
    }
    if let Some(e) = w.entity_mut(id) {
        e.health = 0.0;
        e.solid = SOLID_NONE;
        e.solid_flags |= FSOLID_NOT_SOLID;
        e.velocity = Vec3::ZERO;
    }
    rules.on_player_killed(w, id, info, scorer, assister);
    let Some(r) = RulesWorld::player(w, id) else { return };
    let at = rules.next_respawn_time(w, &r);
    if let Some(p) = cs_player_mut(w, id) {
        p.respawn_at = at;
    }
}
