//! `sim/damage.ts`, `sim/damage-push.ts`'s effect on a player: what turns a weapon's damage into what a
//! victim takes (CTFGameRules::ApplyOnDamageModifyRules), and radius damage. Damage spread is off.

use super::conditions::tf_cond;
use super::damage_info::*;
use super::damage_push::{PushVictim, push_from_damage};
use super::items::rules as items;
use super::rules::GameRules;
use super::v::{js, remap_clamped, simple_spline};
use super::world::World;
use crate::Vec3;
use crate::types::{NO_ENTITY, TraceResult};

#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct DistanceAndCrit {
    pub damage: f64,
    pub current: f64,
    pub distance: f64,
    pub damage_type: u32,
    pub weapon_id: i32,
    pub crit: i32,
    pub optimal: f64,
    pub attacker_is_player: bool,
    /// crit_dmg_falloff (the Ambassador): a crit keeps the distance falloff.
    #[serde(default)]
    pub force_crit_falloff: bool,
}

/// The distance and crit block: (damage, the crit's bonus).
pub fn apply_distance_and_crit(input: &DistanceAndCrit) -> (f64, f64) {
    let crit = input.crit;
    let is_crit = crit == CRIT_FULL || input.damage_type & DMG_CRITICAL != 0;
    let mut damage = input.current;
    let bits = input.damage_type;
    let short_range = !is_crit || crit == CRIT_MINI;
    let forced = input.force_crit_falloff && bits & DMG_USEDISTANCEMOD != 0;
    let long_range = forced || (!is_crit && crit != CRIT_MINI);
    let mut random_damage = input.damage * TF_DAMAGE_RANGE;
    let spread = 0.1;
    let mut min = 0.5 - spread;
    if bits & DMG_USEDISTANCEMOD != 0 {
        let distance = js::max(1.0, input.distance);
        let mut center = remap_clamped(distance / input.optimal, 0.0, 2.0, 1.0, 0.0);
        if (center > 0.5 && short_range) || center <= 0.5 {
            if bits & DMG_NOCLOSEDISTANCEMOD != 0 && center > 0.5 {
                center = 0.5 + ((center - 0.5) / 0.5) * 0.15;
            }
            min = js::max(0.0, center - spread);
        }
    }
    let roll = min + spread;
    if input.attacker_is_player {
        use tf_weapon as w;
        match input.weapon_id {
            w::ROCKETLAUNCHER | w::ROCKETLAUNCHER_DIRECTHIT | w::PARTICLE_CANNON if roll > 0.5 => random_damage *= 0.5,
            w::PIPEBOMBLAUNCHER | w::GRENADELAUNCHER | w::CANNON | w::STICKBOMB
                if bits & DMG_NOCLOSEDISTANCEMOD == 0 =>
            {
                random_damage *= 0.2;
            }
            w::SCATTERGUN | w::SODA_POPPER | w::PEP_BRAWLER_BLASTER if roll > 0.5 => random_damage *= 1.5,
            _ => {}
        }
    }
    // SimpleSplineRemapValClamped(roll, 0, 1, -r, r).
    let t = roll.clamp(0.0, 1.0);
    let variance = -random_damage + (random_damage - -random_damage) * simple_spline(t);
    if (short_range && variance > 0.0) || long_range {
        damage += variance;
    }
    let mut crit_damage = 0.0;
    if crit == CRIT_MINI {
        crit_damage = (TF_DAMAGE_MINICRIT_MULTIPLIER - 1.0) * damage;
    } else if is_crit {
        crit_damage = (TF_DAMAGE_CRIT_MULTIPLIER - 1.0) * damage;
    }
    let bonus =
        if is_crit || crit == CRIT_MINI { crit_damage + if forced { 0.0 } else { variance.abs() } } else { 0.0 };
    (damage + crit_damage, bonus)
}

/// Mutates `info.damage` and `info.crit_type`. False when the victim is invulnerable.
pub fn apply_on_damage_modify_rules(
    w: &mut World,
    rules: &mut GameRules,
    info: &mut DamageInfo,
    victim_id: i32,
    allow_damage: bool,
) -> bool {
    if info.damage_for_force == 0.0 {
        info.damage_for_force = info.damage;
    }
    let victim_player = w.tf_player(victim_id).map(|_| victim_id);
    let attacker = w.entity(info.attacker).map(|e| e.id);
    let player_attacker = attacker.filter(|&a| w.tf_player(a).is_some());
    let is_self = attacker == Some(victim_id);
    let mut damage = info.damage;
    if info.base_damage == 0.0 {
        info.base_damage = info.damage;
    }
    if info.damage_type & DMG_CRITICAL != 0 {
        info.crit_type = CRIT_FULL;
    }
    // Item-forced crits and mini-crits.
    items::forced_crits(w, info, victim_player, player_attacker);
    if !is_self {
        damage = items::mini_crits(w, info, victim_player, player_attacker, damage);
    }
    let victim = w.tf_player(victim_id);
    let tf_attacker = attacker.and_then(|a| w.tf_player(a));
    if !is_self && info.crit_type == CRIT_NONE {
        let marked = victim.is_some_and(|v| {
            v.cond.has_any(&[tf_cond::URINE, tf_cond::MARKEDFORDEATH, tf_cond::MARKEDFORDEATH_SILENT])
        });
        let buffed = tf_attacker.is_some_and(|a| {
            a.cond.has_any(&[
                tf_cond::OFFENSEBUFF,
                tf_cond::NOHEALINGDAMAGEBUFF,
                tf_cond::ENERGY_BUFF,
                tf_cond::MINICRITBOOSTED_ON_KILL,
            ])
        });
        if marked || buffed {
            info.crit_type = CRIT_MINI;
        }
        // Reflected projectiles mini-crit.
        if info.crit_type == CRIT_NONE
            && w.tf_player(info.inflictor).is_none()
            && super::projectiles::is_deflected(w, info.inflictor)
        {
            info.crit_type = CRIT_MINI;
        }
        // mini_crit_airborne (the Direct Hit).
        if info.crit_type == CRIT_NONE
            && victim.is_some_and(items::in_air_due_to_explosion)
            && items::Hit::of(w, info).is_some_and(|h| h.int(w, "mini_crit_airborne") == 1.0)
        {
            info.crit_type = CRIT_MINI;
        }
    }
    items::promote_mini_crit(w, info);

    if victim.is_some_and(|v| v.cond.invulnerable()) && !allow_damage {
        return false;
    }

    if victim.is_some()
        && let Some(weapon) = damage_weapon(w, info)
        && let Some(owner) = w.tf_player(weapon.0)
        && let Some(x) = &owner.weapons[weapon.1]
    {
        damage = owner.hook_weapon(x, true, "mult_dmg_vs_players", damage);
    }
    if let Some(v) = victim_player {
        damage = items::damage_vs_players(w, info, v, player_attacker, damage);
    }
    let victim = w.tf_player(victim_id);
    let tf_attacker = attacker.and_then(|a| w.tf_player(a));

    if let Some(v) = victim
        && info.custom_kill != TF_DMG_CUSTOM_BACKSTAB
        && info.damage_type & DMG_CRUSH == 0
    {
        if v.cond.has(tf_cond::DEFENSEBUFF) {
            info.crit_type = CRIT_NONE;
            info.damage_type &= !DMG_CRITICAL;
        }
        if v.cond.has(tf_cond::DEFENSEBUFF_HIGH) {
            damage *= 0.25;
        } else if v.cond.has(tf_cond::DEFENSEBUFF) || v.cond.has(tf_cond::DEFENSEBUFF_NO_CRIT_BLOCK) {
            damage *= if is_object(w, info.inflictor) { 0.5 } else { 0.65 };
        }
    }

    if !is_self && info.damage_type & (DMG_DROWN | DMG_FALL) == 0 {
        let mut distance = 0.0;
        let mut optimal = TF_DAMAGE_OPTIMAL_DISTANCE;
        if info.damage_type & DMG_USEDISTANCEMOD != 0 {
            let mut src = attacker;
            if is_object(w, info.inflictor) {
                src = Some(info.inflictor);
                optimal = SENTRY_MAX_RANGE;
            } else if is_sniper_rifle_id(info.weapon_id) {
                optimal *= 2.5;
            }
            if let (Some(s), Some(v)) = (src.and_then(|s| w.entity(s)), w.entity(victim_id)) {
                distance = (s.world_space_center() - v.world_space_center()).length();
            }
        }
        let tf_attacker = tf_attacker.is_some();
        let force_crit_falloff = items::pre_distance(w, info);
        let (d, bonus) = apply_distance_and_crit(&DistanceAndCrit {
            force_crit_falloff,
            damage: info.damage,
            current: damage,
            distance,
            damage_type: info.damage_type,
            weapon_id: info.weapon_id,
            crit: info.crit_type,
            optimal,
            attacker_is_player: tf_attacker,
        });
        damage = d;
        if info.crit_type == CRIT_NONE
            && info.damage_type & DMG_CRITICAL == 0
            && let Some(v) = victim_player
        {
            damage = items::energy_buff_damage_taken(w, v, info, damage);
        }
        if info.crit_type != CRIT_NONE || info.damage_type & DMG_CRITICAL != 0 {
            info.damage_type |= DMG_CRITICAL;
            if info.crit_type == CRIT_NONE {
                info.crit_type = CRIT_FULL;
            }
            info.damage_bonus = bonus;
        }
    }
    damage = items::post_modify(w, rules, info, victim_player, player_attacker, damage);
    info.damage = damage;
    true
}

pub fn is_object(w: &World, id: i32) -> bool {
    w.entity(id).is_some() && w.is_base_object(id)
}

/// info.GetWeapon(): a projectile's launcher, else the attacker's weapon with the hit's defindex.
pub fn damage_weapon(w: &World, info: &DamageInfo) -> Option<(i32, usize)> {
    if let Some(launcher) = super::projectiles::launcher_weapon(w, info.inflictor) {
        return Some(launcher);
    }
    if info.weapon_def_index < 0 {
        return None;
    }
    let attacker = w.entity(info.attacker)?.id;
    let p = w.tf_player(attacker)?;
    let is =
        |s: usize| p.weapons.get(s).and_then(Option::as_ref).is_some_and(|x| x.stats.defindex == info.weapon_def_index);
    let active = usize::try_from(p.active_slot).ok().filter(|&s| is(s));
    active.or_else(|| (0..p.weapons.len()).find(|&s| is(s))).map(|s| (attacker, s))
}

/// ApplyPushFromDamage on a player. `dir` points from the victim toward the inflictor.
pub fn apply_push_from_damage(w: &mut World, rules: &GameRules, id: i32, info: &DamageInfo, dir: Vec3) {
    if !rules.can_player_move() && !w.options.preround_push_from_damage {
        return;
    }
    let sentry = is_object(w, info.inflictor).then(|| w.entity(info.inflictor).map(|e| e.origin)).flatten();
    let (Some(e), Some(p)) = (w.entity(id), w.tf_player(id)) else { return };
    let push = push_from_damage(
        &PushVictim {
            id,
            player_class: p.player_class,
            origin: e.origin,
            mins: e.mins,
            maxs: e.maxs,
            flags: p.mv.flags,
            cond: &p.cond,
            force_reduction: p.hook_player("damage_force_reduction", 1.0),
        },
        info,
        dir,
        sentry,
    );
    let Some(push) = push else { return };
    if let Some(p) = w.tf_player_mut(id) {
        if push.rocket_jumped {
            p.set_blast_jump_state(super::damage_push::TF_PLAYER_ROCKET_JUMPED);
        }
        if push.reset_air_ducked {
            p.mv.air_ducked = 0;
        }
        if push.taken_blast {
            p.taken_blast_damage = true;
        }
    }
    if let Some(e) = w.entity_mut(id) {
        e.velocity += push.force;
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct RadiusDamageInfo {
    pub info: DamageInfo,
    pub src: Vec3,
    pub radius: f64,
    pub ignore: i32,
    /// Rocket-jump radius: when set the attacker is damaged last with the base damage at this radius.
    pub rj_radius: f64,
    pub force_scale: f64,
    pub rj_base_damage: f64,
}

impl RadiusDamageInfo {
    pub fn new(info: DamageInfo, src: Vec3, radius: f64) -> Self {
        Self { info, src, radius, ignore: NO_ENTITY, rj_radius: 0.0, force_scale: 1.0, rj_base_damage: 0.0 }
    }
}

pub fn radius_falloff(damage: f64, radius: f64, damage_type: u32) -> f64 {
    if damage_type & DMG_RADIUS_MAX != 0 {
        0.0
    } else if damage_type & DMG_HALF_FALLOFF != 0 {
        0.5
    } else if radius != 0.0 {
        damage / radius
    } else {
        1.0
    }
}

pub(super) fn nearest_point(w: &World, id: i32, p: Vec3) -> Option<Vec3> {
    let e = w.entity(id)?;
    Some(Vec3::new(
        js::min(js::max(p.x, e.origin.x + e.mins.x), e.origin.x + e.maxs.x),
        js::min(js::max(p.y, e.origin.y + e.mins.y), e.origin.y + e.maxs.y),
        js::min(js::max(p.z, e.origin.z + e.mins.z), e.origin.z + e.maxs.z),
    ))
}

/// Returns the damage taken.
fn apply_radius_to(w: &mut World, rules: &mut GameRules, r: &RadiusDamageInfo, id: i32, falloff: f64) -> f64 {
    let info = &r.info;
    let Some(e) = w.entity(id) else { return 0.0 };
    if id == r.ignore || e.take_damage == super::entity::DAMAGE_NO {
        return 0.0;
    }
    let origin = e.origin;
    let center = e.world_space_center();
    let view = w.tf_player(id).map(|p| p.mv.view_offset_z);
    let spot = view.map_or(center, |z| Vec3::new(origin.x, origin.y, origin.z + z));
    let mut tr = TraceResult::default();
    w.trace_line_world_only(r.src, spot, MASK_RADIUS_DAMAGE, &mut tr);
    if tr.fraction != 1.0 && tr.entity != id {
        return 0.0;
    }
    let from = |p: Vec3| js::hypot(&[r.src.x - p.x, r.src.y - p.y, r.src.z - p.z]);
    let dist = if info.direct_hit_entity == id {
        0.0
    } else if view.is_some() {
        js::min(from(center), from(origin))
    } else {
        from(tr.end_pos)
    };
    let mut adjusted = remap_clamped(dist, 0.0, r.radius, info.damage, info.damage * falloff);
    if id == info.attacker {
        use tf_weapon as t;
        if matches!(info.weapon_id, t::PIPEBOMBLAUNCHER | t::GRENADELAUNCHER | t::CANNON | t::STICKBOMB) {
            adjusted *= TF_SELF_GRENADE_DAMAGE_SCALE;
        }
    }
    if adjusted <= 0.0 {
        return 0.0;
    }
    let mut adj = info.clone();
    adj.damage = adjusted;
    let mut dir = spot - r.src;
    dir.normalize();
    let force = js::min(if info.base_damage != 0.0 { info.base_damage } else { info.damage }, 100.0);
    let force = force * 4.0 * r.force_scale;
    adj.force = Vec3::new(dir.x * force, dir.y * force, dir.z * force);
    adj.position = r.src;
    w.apply_damage(rules, id, &adj)
}

/// CTFGameRules::RadiusDamage.
pub fn radius_damage(w: &mut World, rules: &mut GameRules, r: &mut RadiusDamageInfo) {
    if !w.options.is_server {
        return;
    }
    let falloff = radius_falloff(r.info.damage, r.radius, r.info.damage_type);
    let mut enemies_hit = 0;
    let mut dealt = 0.0;
    if r.radius > 0.0 {
        let candidates = w.entities_in_sphere(r.src, r.radius);
        let attacker = w.entity(r.info.attacker).map(|e| e.id);
        let radius_sqr = r.radius * r.radius;
        for id in candidates {
            if r.rj_radius != 0.0 && id == r.info.attacker {
                continue;
            }
            let Some(near) = nearest_point(w, id, r.src) else { continue };
            let d = r.src - near;
            if d.x * d.x + d.y * d.y + d.z * d.z > radius_sqr {
                continue;
            }
            let taken = apply_radius_to(w, rules, r, id, falloff);
            if taken != 0.0 && w.tf_player(id).is_some() {
                let team = |i| w.entity(i).map(|e| e.team);
                if attacker.is_some_and(|a| team(a) != team(id)) {
                    enemies_hit += 1;
                    dealt += f64::trunc(taken);
                }
            }
        }
    }
    let id = r.info.attacker;
    if r.rj_radius != 0.0 && id != NO_ENTITY {
        if w.entity(id).is_none() {
            return;
        }
        let saved = (r.radius, r.info.damage, r.info.base_damage, r.info.damaged_other_players);
        r.radius = r.rj_radius;
        if r.rj_base_damage > 0.0 {
            r.info.damage = r.rj_base_damage;
            r.info.base_damage = r.rj_base_damage;
        }
        r.info.damaged_other_players = enemies_hit;
        // Health from the damage the blast did to enemies (the Black Box).
        if dealt > 0.0 {
            items::apply_radius_heal(w, id, &r.info, dealt, r.info.damage);
        }
        if let Some(near) = nearest_point(w, id, r.src) {
            let d = r.src - near;
            if d.x * d.x + d.y * d.y + d.z * d.z <= r.radius * r.radius {
                let falloff = radius_falloff(r.info.damage, r.radius, r.info.damage_type);
                apply_radius_to(w, rules, r, id, falloff);
            }
        }
        (r.radius, r.info.damage, r.info.base_damage, r.info.damaged_other_players) = saved;
    }
}
