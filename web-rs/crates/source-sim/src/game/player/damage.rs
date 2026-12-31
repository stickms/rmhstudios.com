//! Damage and death: OnTakeDamage, OnTakeDamage_Alive, Event_Killed.

use super::*;
use crate::events::{DamageEvent, DeathEvent, EffectEvent, EffectKind, SimEvent, SoundEvent};
use crate::game::damage::{apply_on_damage_modify_rules, apply_push_from_damage, damage_weapon, is_object};
use crate::game::damage_info::*;
use crate::game::damage_push::TF_PLAYER_ROCKET_JUMPED;
use crate::game::v::remap_clamped;
use crate::game::weapon::WEAPON_SLOTS;
use crate::game::weapons;

fn class_of(w: &World, id: i32) -> Option<i32> {
    w.tf_player(id).map(|p| p.player_class)
}

/// SDK: ApplyOnDamageAliveModifyRules — the victim's resistances. `base` is the damage without the
/// crit bonus (resists scale only it).
fn alive_damage_modifiers(
    w: &mut World,
    id: i32,
    attacker: Option<i32>,
    info: &mut DamageInfo,
    mut base: f64,
    mut bonus: f64,
) -> f64 {
    let hit = damage_weapon(w, info);
    let hit_hook = |w: &World, class: &str| -> f64 {
        hit.and_then(|(o, s)| {
            let p = w.tf_player(o)?;
            Some(p.hook_weapon(p.weapons[s].as_ref()?, true, class, 0.0))
        })
        .unwrap_or(0.0)
    };
    let custom = info.custom_kill;
    if !is_dot_damage(custom) && hook_int(hit_hook(w, "set_dmgtype_ignite")) != 0.0 {
        info.damage_type |= DMG_IGNITE;
    }
    let Some(v) = w.tf_player(id) else { return 0.0 };
    if info.damage_type & DMG_IGNITE != 0 && v.mv.water_level < 2 && v.cond.has(tf_cond::FIRE_IMMUNE) {
        return 0.0;
    }
    let pierce = hook_int(hit_hook(w, "mod_pierce_resists_absorbs")) != 0.0;
    let ty = info.damage_type;
    let raw_base = base;
    let fire = ty & (DMG_BURN | DMG_IGNITE) != 0;
    let bullet = ty & (DMG_BULLET | DMG_BUCKSHOT) != 0;
    let blast = ty & DMG_BLAST != 0;
    if (fire && v.cond.has(tf_cond::FIRE_IMMUNE))
        || (!fire && bullet && v.cond.has(tf_cond::BULLET_IMMUNE))
        || (!fire && !bullet && blast && v.cond.has(tf_cond::BLAST_IMMUNE))
    {
        base = 0.0;
        bonus = 0.0;
    }
    let active = v.active_weapon();
    let on_active = |class: &str, value: f64| active.map_or(value, |a| v.hook_weapon(a, false, class, value));
    let is_self = attacker == Some(id);
    if !pierce {
        let crit = ty & DMG_CRITICAL != 0;
        if crit {
            bonus = v.hook_player("mult_dmgtaken_from_crit", bonus);
        }
        // CheckMedicResist: the providing Medic's resistances (an über one also cancels the crit bonus).
        let medic = |passive: usize, deployed: usize, kind: &str, base: &mut f64, bonus: &mut f64| {
            let cond = if v.cond.has(deployed) {
                deployed
            } else if v.cond.has(passive) {
                passive
            } else {
                return;
            };
            let Some(provider) = w.tf_player(v.cond.get_provider(cond)) else { return };
            let uber = cond == deployed;
            let debuff = v.cond.has(tf_cond::HEALING_DEBUFF);
            let form = if uber { "deployed" } else { "passive" };
            let mut scale = provider.hook_player(&format!("medigun_{kind}_resist_{form}"), 0.0);
            if uber && debuff {
                scale *= 1.0 - PYRO_AFTERBURN_HEALING_REDUCTION;
            }
            scale = js::max(0.0, 1.0 - scale);
            if crit && uber {
                *bonus = if debuff { *bonus * PYRO_AFTERBURN_HEALING_REDUCTION } else { 0.0 };
            }
            *base *= scale;
        };
        if fire {
            base = v.hook_player("mult_dmgtaken_from_fire", base);
            base = on_active("mult_dmgtaken_from_fire_active", base);
            medic(tf_cond::MEDIGUN_SMALL_FIRE_RESIST, tf_cond::MEDIGUN_UBER_FIRE_RESIST, "fire", &mut base, &mut bonus);
        }
        if v.cond.has(tf_cond::BURNING)
            && let Some(a) = attacker.and_then(|a| w.tf_player(a))
            && let Some(x) = a.active_weapon()
        {
            base = a.hook_weapon(x, true, "mult_dmg_vs_burning", base);
        }
        if blast && !is_self {
            base = v.hook_player("mult_dmgtaken_from_explosions", base);
            medic(
                tf_cond::MEDIGUN_SMALL_BLAST_RESIST,
                tf_cond::MEDIGUN_UBER_BLAST_RESIST,
                "blast",
                &mut base,
                &mut bonus,
            );
        }
        if bullet {
            base = v.hook_player("mult_dmgtaken_from_bullets", base);
            medic(
                tf_cond::MEDIGUN_SMALL_BULLET_RESIST,
                tf_cond::MEDIGUN_UBER_BULLET_RESIST,
                "bullet",
                &mut base,
                &mut bonus,
            );
        }
        if ty & DMG_MELEE != 0 {
            base = v.hook_player("mult_dmgtaken_from_melee", base);
        }
    }
    let Some(health) = w.entity(id).map(|e| (e.health, e.max_health)) else { return 0.0 };
    // A spun-up Heavy below half health.
    if v.player_class == TF_CLASS_HEAVYWEAPONS && v.cond.has(tf_cond::AIMING) {
        let real = base + bonus;
        if (health.0 - real) / health.1 <= 0.5 {
            base = v.hook_player("spunup_damage_resistance", base);
        }
    }
    let mut real = base + bonus;
    real = v.hook_player("mult_dmgtaken", real);
    real = on_active("mult_dmgtaken_active", real);
    if is_object(w, info.inflictor) {
        real = v.hook_player("dmg_from_sentry_reduced", real);
    }
    if active.is_some() && !pierce {
        if ty & DMG_CLUB != 0 {
            real = on_active("dmg_from_melee", real);
        } else if ty & (DMG_BLAST | DMG_BULLET | DMG_BUCKSHOT | DMG_IGNITE | DMG_SONIC) != 0 {
            real = on_active("dmg_from_ranged", real);
        }
    }
    if v.player_class == TF_CLASS_SPY
        && info.custom_kill != TF_DMG_CUSTOM_TELEFRAG
        && !v.cond.has(tf_cond::TAUNTING)
        && !pierce
    {
        if v.cond.has(tf_cond::FEIGN_DEATH) {
            real *= remap_clamped(v.cloak_meter, 50.0, 0.0, 0.35, 0.8);
        } else if v.cond.has(tf_cond::STEALTHED) {
            real *= 0.8;
        }
    }
    if is_self {
        if blast && info.damaged_other_players == 0 {
            real = v.hook_player("rocket_jump_dmg_reduction", real);
        }
        if let Some((o, s)) = damage_weapon(w, info)
            && o == id
            && let Some(x) = &v.weapons[s]
        {
            if hook_int(v.hook_weapon(x, true, "no_self_blast_dmg", 0.0)) == 2.0 {
                real = 0.0;
            }
            real = v.hook_weapon(x, true, "blast_dmg_to_self", real);
        }
    }
    // PlayDamageResistSound.
    if base != raw_base && w.options.is_server {
        let ratio = if raw_base > 0.0 { base / raw_base } else { 1.0 };
        if ratio < 1.0 {
            let name = if ratio <= 0.25 {
                "Player.ResistanceHeavy"
            } else if ratio <= 0.75 {
                "Player.ResistanceMedium"
            } else {
                "Player.ResistanceLight"
            };
            w.emit_sound(SoundEvent { name: name.into(), entity: id, ..Default::default() });
        }
    }
    real
}

const TF_DMG_CUSTOM_BLEEDING: i32 = 34;
const PYRO_AFTERBURN_HEALING_REDUCTION: f64 = 0.2;
const HEALTH_ON_DAMAGE_RECOVER: f64 = 0.35;

/// The damage-over-time custom kills (`isDotDamage`).
fn is_dot_damage(custom: i32) -> bool {
    matches!(
        custom,
        TF_DMG_CUSTOM_BURNING | TF_DMG_CUSTOM_BURNING_FLARE | TF_DMG_CUSTOM_BURNING_ARROW | TF_DMG_CUSTOM_BLEEDING
    )
}

/// SDK: ApplyOnHitAttributes, as far as it goes without item attributes' own effects.
fn on_hit(w: &mut World, attacker: i32, victim: i32, info: &DamageInfo) {
    if info.damage_type & DMG_BURN != 0 {
        return;
    }
    let Some((owner, slot)) = damage_weapon(w, info) else { return };
    let (Some(a), Some(v), Some(ve)) = (w.tf_player(attacker), w.tf_player(victim), w.entity(victim)) else {
        return;
    };
    let disguised = v.disguise_team != 0 && v.disguise_team != ve.team && v.cond.has(tf_cond::DISGUISED);
    if a.life_state != LIFE_ALIVE || owner != attacker || disguised {
        return;
    }
    let Some(x) = &a.weapons[slot] else { return };
    let mut health = hook_int(a.hook_weapon(x, true, "add_onhit_addhealth", 0.0));
    if health != 0.0 {
        let base = if info.base_damage != 0.0 { info.base_damage } else { info.damage };
        let scale = js::min(1.0, js::max(0.0, if base > 0.0 { info.damage / base } else { 1.0 }));
        health = js::max(3.0, (health * scale).trunc());
    }
    let mut milk = None;
    if v.cond.has(tf_cond::MAD_MILK) {
        let amount = (info.damage * 0.6).trunc();
        health += amount;
        milk = Some((v.cond.get_provider(tf_cond::MAD_MILK), amount));
    }
    if a.cond.has(tf_cond::REGENONDAMAGEBUFF) {
        health += (info.damage * HEALTH_ON_DAMAGE_RECOVER).trunc();
    }
    if let Some((provider, amount)) = milk
        && provider != attacker
        && let Some(p) = w.tf_player_mut(provider)
    {
        p.stats.healing += amount;
    }
    if health > 0.0 {
        super::think::take_health(w, attacker, health, false);
    } else if health < 0.0
        && let Some(e) = w.entity_mut(attacker)
    {
        e.health = js::max(1.0, e.health + health);
    }
}

fn ignite_gas(w: &mut World, id: i32) {
    if w.entity(id).is_none() {
        return;
    }
    let Some(p) = w.tf_player(id) else { return };
    if p.life_state != LIFE_ALIVE || !p.cond.has(tf_cond::GAS) {
        return;
    }
    let provider = p.cond.get_provider(tf_cond::GAS);
    let tosser = w.tf_player(provider).map_or(id, |_| provider);
    let Some(p) = w.tf_player_mut(id) else { return };
    if p.player_class == TF_CLASS_PYRO {
        p.cond.add(tf_cond::BURNING_PYRO, 10.0, NO_ENTITY);
    }
    ignite(w, id, tosser, 0, 10.0, None);
    if let Some(p) = w.tf_player_mut(id) {
        p.cond.remove(tf_cond::GAS);
    }
}

/// SDK: CTFPlayerShared::Burn.
pub fn ignite(w: &mut World, id: i32, attacker: i32, weapon_id: i32, flame_life: f64, weapon: Option<(i32, usize)>) {
    let now = w.curtime;
    let burn_time = weapon.and_then(|(o, s)| Some(w.tf_player(o)?.weapons[s].as_ref()?.stats.defindex));
    let Some(p) = w.tf_player(id) else { return };
    if p.life_state != LIFE_ALIVE || p.cond.has(tf_cond::PHASE) {
        return;
    }
    let life = |base: f64| {
        weapon
            .and_then(|(o, s)| {
                let p = w.tf_player(o)?;
                Some(p.hook_weapon(p.weapons[s].as_ref()?, true, "mult_wpn_burntime", base))
            })
            .unwrap_or(base)
    };
    let immune = (p.player_class == TF_CLASS_PYRO && !p.cond.has(tf_cond::BURNING_PYRO)) || afterburn_immune(p);
    let duration = if immune { life(TF_BURNING_FLAME_LIFE_PYRO) } else { life(flame_life) };
    let burn_weapon = weapon.zip(burn_time).map(|((o, _), d)| (o, d));
    let Some(p) = w.tf_player_mut(id) else { return };
    if !p.cond.has(tf_cond::BURNING) {
        p.cond.add(tf_cond::BURNING, crate::game::conditions::PERMANENT_CONDITION, attacker);
        p.flame_burn_time = now + TF_BURNING_FREQUENCY;
        p.afterburn_duration = 0.0;
    }
    p.burn_attacker = attacker;
    p.burn_weapon_id = weapon_id;
    p.burn_weapon = burn_weapon;
    p.afterburn_duration =
        if immune { duration } else { js::min(TF_AFTERBURN_MAX_DURATION, p.afterburn_duration + duration) };
}

fn afterburn_immune(p: &Player) -> bool {
    p.cond.has(tf_cond::AFTERBURN_IMMUNE)
        || p.active_weapon().is_some_and(|x| hook_int(p.hook_weapon(x, false, "afterburn_immunity", 0.0)) != 0.0)
        || (p.player_class == TF_CLASS_SNIPER
            && p.worn_attributes.iter().any(|a| hook_int(a.apply("afterburn_immunity", 0.0)) != 0.0))
}

fn record_damager(p: &mut Player, id: i32, time: f64) {
    p.damagers.retain(|d| d.0 != id);
    p.damagers.insert(0, (id, time));
    p.damagers.truncate(4);
}

pub(crate) fn recent_damager(w: &World, id: i32, index: usize, max_elapsed: f64) -> Option<i32> {
    let &(other, time) = w.tf_player(id)?.damagers.get(index)?;
    if w.curtime - time > max_elapsed {
        return None;
    }
    w.tf_player(other).map(|_| other)
}

/// SDK: OnTakeDamage + OnTakeDamage_Alive. Returns health removed.
pub fn on_take_damage(w: &mut World, rules: &mut GameRules, id: i32, input: &DamageInfo) -> f64 {
    let Some(e) = w.entity(id) else { return 0.0 };
    let (team, flags, take_damage) = (e.team, e.flags, e.take_damage);
    let Some(p) = w.tf_player(id) else { return 0.0 };
    if p.life_state != LIFE_ALIVE || take_damage == DAMAGE_NO || flags & FL_GODMODE != 0 {
        return 0.0;
    }
    let mut info = input.clone();
    let attacker = w.entity(info.attacker).map(|a| a.id);
    let inflictor = w.entity(info.inflictor).map(|a| a.id);
    let attacker_player = attacker.filter(|&a| w.tf_player(a).is_some());
    let attacker_team = attacker.and_then(|a| w.entity(a)).map_or(0, |a| a.team);

    // Friendly fire.
    if attacker != Some(id) && attacker_player.is_some() && attacker_team == team && !w.options.friendly_fire {
        return 0.0;
    }

    // Rocket jumping: soldiers take 60 % of their own blast damage in the air.
    let self_blast_airborne = attacker == Some(id)
        && info.damage_type & DMG_BLAST != 0
        && p.mv.flags & FL_ONGROUND == 0
        && p.mv.water_level == 0;
    if self_blast_airborne && p.player_class == TF_CLASS_SOLDIER {
        info.damage *= TF_DAMAGESCALE_SELF_SOLDIER;
        let survives = w.entity(id).is_some_and(|e| e.health - info.damage > 0.0);
        if survives && let Some(p) = w.tf_player_mut(id) {
            p.set_blast_jump_state(TF_PLAYER_ROCKET_JUMPED);
        }
    }

    let hurt_trigger = inflictor.and_then(|i| w.entity(i)).is_some_and(|i| i.classname == "trigger_hurt");
    let allow_damage = hurt_trigger || info.custom_kill == TF_DMG_CUSTOM_TELEFRAG;
    if allow_damage && hurt_trigger {
        info.custom_kill = TF_DMG_CUSTOM_TRIGGER_HURT;
    }

    // Toward the inflictor, for knockback.
    let mut dir = Vec3::ZERO;
    if let (Some(i), Some(e)) = (inflictor.and_then(|i| w.entity(i)), w.entity(id)) {
        let a = i.world_space_center();
        let b = e.world_space_center();
        dir = Vec3::new(a.x - b.x, a.y - b.y, a.z - 10.0 - b.z);
        dir.normalize();
    }

    if !apply_on_damage_modify_rules(w, &mut info, id, allow_damage) {
        if info.damage_type & DMG_PREVENT_PHYSICS_FORCE == 0 && inflictor.is_some() {
            apply_push_from_damage(w, rules, id, &info, dir);
        }
        return 0.0;
    }

    // Bonk!'s phase: only the push.
    if !allow_damage && w.tf_player(id).is_some_and(|p| p.cond.has(tf_cond::PHASE)) {
        if let Some(a) = attacker_player
            && let Some(e) = w.entity(id)
        {
            let pos = Vec3::new(e.origin.x, e.origin.y, e.origin.z + e.maxs.z * 0.5 + 32.0);
            let effect = EffectEvent {
                kind: EffectKind::Particle,
                system: Some("miss_text".into()),
                pos,
                recipients: crate::events::Recipients { to: Some(a), ..Default::default() },
                ..Default::default()
            };
            w.emit_effect(effect);
        }
        if inflictor.is_some() {
            apply_push_from_damage(w, rules, id, &info, dir);
        }
        return 0.0;
    }

    let bonus = js::max(0.0, js::min(info.damage_bonus, info.damage));
    let base = info.damage - bonus;
    let real = alive_damage_modifiers(w, id, attacker, &mut info, base, bonus);
    info.damage = real;
    if real <= 0.0 && !(info.damage_type & DMG_BLAST != 0 && attacker == Some(id)) {
        return 0.0;
    }

    let now = w.curtime;
    let Some(e) = w.entity_mut(id) else { return 0.0 };
    let prev = e.health;
    // health -= (int)(damage + 0.5).
    e.health -= (real + 0.5).trunc();
    let health = e.health;
    let removed = prev - health;
    if let Some(p) = w.tf_player_mut(id) {
        p.last_damage_time = now;
    }

    if let Some(a) = attacker_player
        && a != id
        && attacker_team != team
    {
        if let Some(p) = w.tf_player_mut(id) {
            record_damager(p, a, now);
        }
        if let Some(a) = w.tf_player_mut(a) {
            a.stats.damage += js::min(removed, js::max(prev, 0.0));
        }
    }

    w.events.push(SimEvent::Damage(DamageEvent {
        victim: id,
        attacker: info.attacker,
        amount: removed,
        health: js::max(0.0, health),
        crit: info.crit_type,
        custom_kill: info.custom_kill,
        pos: info.position,
        ..Default::default()
    }));
    if info.crit_type != 0 && attacker != Some(id) {
        let pos = eye_position(w, id);
        w.emit_effect(EffectEvent {
            kind: EffectKind::CritText,
            pos,
            entity: Some(id),
            value: Some(f64::from(info.crit_type)),
            ..Default::default()
        });
    }

    let trigger = attacker.and_then(|a| w.entity(a)).is_some_and(EntityCore::is_trigger);
    let walking = w.tf_player(id).is_some_and(|p| p.mv.move_type == MOVETYPE_WALK && !p.cond.has(tf_cond::DISGUISED));
    if info.damage_type & DMG_PREVENT_PHYSICS_FORCE == 0 && inflictor.is_some() && walking && !trigger {
        apply_push_from_damage(w, rules, id, &info, dir);
    }

    let dry = w.tf_player(id).is_some_and(|p| p.mv.water_level < WL_WAIST);
    if info.damage_type & DMG_IGNITE != 0
        && dry
        && let Some(a) = attacker_player
    {
        let life = if info.afterburn > 0.0 { info.afterburn } else { TF_BURNING_FLAME_LIFE };
        let weapon = damage_weapon(w, &info);
        ignite(w, id, a, info.weapon_id, life, weapon);
    }

    if removed > 0.0
        && let Some(a) = attacker_player
        && a != id
        && attacker_team != team
    {
        on_hit(w, a, id, &info);
    }
    // The unlocks' reactions to a hit are the items', but for gas: the next hit ignites.
    if removed > 0.0 {
        ignite_gas(w, id);
    }

    if w.entity(id).is_some_and(|e| e.health <= 0.0) {
        if w.tf_player(id).is_some_and(|p| p.buddha) {
            if let Some(e) = w.entity_mut(id) {
                e.health = 1.0;
            }
        } else {
            die(w, rules, id, &info);
        }
    }
    removed
}

pub fn eye_position(w: &World, id: i32) -> Vec3 {
    let origin = w.entity(id).map_or(Vec3::ZERO, |e| e.origin);
    let z = w.tf_player(id).map_or(0.0, |p| p.mv.view_offset_z);
    Vec3::new(origin.x, origin.y, origin.z + z)
}

fn domination(w: &mut World, victim: i32, attacker: i32, assist: bool) -> u32 {
    let Some(v) = w.tf_player(victim) else { return 0 };
    let unanswered = v.killed_by_unanswered.get(&attacker).copied().unwrap_or(0) + 1;
    let dominates = v.dominating.contains(&attacker);
    let mut flags = 0;
    if unanswered == TF_KILLS_DOMINATION {
        flags |= if assist { TF_DEATH_ASSISTER_DOMINATION } else { TF_DEATH_DOMINATION };
        if let Some(a) = w.tf_player_mut(attacker) {
            a.dominating.insert(victim);
            a.stats.dominations += 1.0;
        }
    } else if dominates {
        flags |= if assist { TF_DEATH_ASSISTER_REVENGE } else { TF_DEATH_REVENGE };
        if let Some(v) = w.tf_player_mut(victim) {
            v.dominating.remove(&attacker);
        }
        if let Some(a) = w.tf_player_mut(attacker) {
            a.stats.revenges += 1.0;
        }
    }
    flags
}

/// SDK: Event_Killed + PlayerKilled: credit, dominations, drops, effects, respawn scheduling.
pub fn die(w: &mut World, rules: &mut GameRules, id: i32, info: &DamageInfo) {
    let Some(e) = w.entity(id) else { return };
    let health = e.health;
    let now = w.curtime;
    let Some(p) = w.tf_player_mut(id) else { return };
    if p.life_state != LIFE_ALIVE {
        return;
    }
    // ShouldGib.
    let gib = info.damage_type & (DMG_BLAST | DMG_HALF_FALLOFF) != 0
        && (info.damage_type & DMG_CRITICAL != 0 || health <= -10.0);
    let burning = p.cond.has(tf_cond::BURNING);
    p.life_state = crate::game::rules::LIFE_DYING;
    p.death_time = now;
    if let Some(e) = w.entity_mut(id) {
        e.take_damage = DAMAGE_NO;
    }

    let killer = w.entity(info.attacker).map(|k| k.id);
    let scorer = match killer.filter(|&k| k != id && w.tf_player(k).is_some()) {
        Some(k) => Some(k),
        None => recent_damager(w, id, 0, TF_TIME_SUICIDE_KILL_CREDIT),
    };
    let mut assister = None;
    if let Some(scorer) = scorer {
        let explicit = w.tf_player(id).map_or(NO_ENTITY, |p| p.pending_assist);
        if w.tf_player(explicit).is_some() && explicit != scorer {
            assister = Some(explicit);
        }
        if assister.is_none() {
            let medic = w.tf_player(scorer).and_then(|s| {
                s.healers.iter().find(|h| !h.dispenser && class_of(w, h.id) == Some(TF_CLASS_MEDIC)).map(|h| h.id)
            });
            if let Some(m) = medic
                && !is_object(w, info.inflictor)
            {
                assister = Some(m);
            }
        }
        if assister.is_none() {
            assister = recent_damager(w, id, 1, TF_TIME_ASSIST_KILL).filter(|&r| r != scorer);
        }
        let team = |i| w.entity(i).map(|e| e.team);
        if assister.is_some_and(|a| team(a) != team(scorer)) {
            assister = None;
        }
    }
    let custom = info.custom_kill;
    if let Some(p) = w.tf_player_mut(id) {
        p.pending_assist = NO_ENTITY;
        p.stats.deaths += 1.0;
        if scorer.is_none() {
            p.stats.suicides += 1.0;
        }
    }
    let mut death_flags = 0;
    if let Some(s) = scorer {
        // On-kill attributes and reactions are the items'.
        if let Some(a) = w.tf_player_mut(s) {
            a.stats.kills += 1.0;
            if custom == TF_DMG_CUSTOM_BACKSTAB {
                a.stats.backstabs += 1.0;
            }
            if is_headshot(custom) {
                a.stats.headshots += 1.0;
            }
        }
        death_flags |= domination(w, id, s, false);
        if let Some(p) = w.tf_player_mut(id) {
            *p.killed_by_unanswered.entry(s).or_insert(0) += 1;
        }
        if let Some(a) = w.tf_player_mut(s) {
            a.killed_by_unanswered.insert(id, 0);
        }
    }
    if let Some(a) = assister {
        if let Some(x) = w.tf_player_mut(a) {
            x.stats.assists += 1.0;
        }
        death_flags |= domination(w, id, a, true);
    }

    let victim_class = w.tf_player(id).map_or(0, |p| p.player_class);
    w.events.push(SimEvent::Death(DeathEvent {
        victim: id,
        attacker: scorer.unwrap_or(0),
        assister: assister.unwrap_or(0),
        inflictor: info.inflictor.max(0),
        weapon: info.kill_icon.clone(),
        weapon_def_index: info.weapon_def_index,
        crit: info.crit_type,
        custom_kill: info.custom_kill,
        damage_type: info.damage_type,
        death_flags,
        victim_class,
        gib,
        burning,
    }));
    let Some(e) = w.entity(id) else { return };
    let (origin, team, velocity) = (e.origin, e.team, e.velocity);
    w.emit_effect(EffectEvent {
        kind: if gib { EffectKind::Gibs } else { EffectKind::Ragdoll },
        pos: origin,
        entity: Some(id),
        team: Some(team),
        value: Some(f64::from(victim_class)),
        start: Some(info.position),
        force: Some(info.force + velocity),
        ..Default::default()
    });

    rules.on_player_killed(w, id, info, scorer, assister);
    drop_ammo_pack(w, rules, id);

    for slot in 0..WEAPON_SLOTS {
        weapons::on_owner_death(w, rules, id, slot);
    }
    let Some(p) = w.tf_player_mut(id) else { return };
    p.healers.clear();
    p.cond.clear();
    p.mv.scout_hype = 0.0;
    p.afterburn_duration = 0.0;
    p.blast_jump_state = 0;
    p.mv.dead = true;
    p.mv.move_type = MOVETYPE_NONE;
    p.do_animation_event(PLAYERANIMEVENT_DIE);
    if let Some(e) = w.entity_mut(id) {
        e.health = 0.0;
        e.solid = SOLID_NONE;
        e.solid_flags |= FSOLID_NOT_SOLID;
        e.velocity = Vec3::ZERO;
    }
    let Some(r) = crate::game::rules::RulesWorld::player(w, id) else { return };
    let at = rules.next_respawn_time(w, &r);
    if let Some(p) = w.tf_player_mut(id) {
        p.respawn_at = at;
    }
}

/// SDK: DropAmmoPack — a medium pack with the active weapon's look.
fn drop_ammo_pack(w: &mut World, rules: &mut GameRules, id: i32) {
    let Some(p) = w.tf_player(id) else { return };
    let Some(x) = p.active_weapon().or_else(|| p.weapons.iter().flatten().next()) else { return };
    let model = x.stats.world_model.clone();
    let Some(e) = w.entity(id) else { return };
    if !w.options.is_server {
        return;
    }
    let (origin, team, velocity) = (e.origin, e.team, e.velocity);
    w.spawn_entity(rules, "tf_ammo_pack", |core| {
        core.origin = origin;
        core.origin.z += 40.0;
        core.model = model;
        core.owner = id;
        core.team = team;
        core.velocity = velocity;
    });
}

/// Kill without credit.
pub fn commit_suicide(w: &mut World, rules: &mut GameRules, id: i32, explode: bool) {
    if w.tf_player(id).is_none_or(|p| p.life_state != LIFE_ALIVE) {
        return;
    }
    let Some(e) = w.entity_mut(id) else { return };
    let info = DamageInfo {
        attacker: id,
        inflictor: id,
        damage: e.health + 1000.0,
        damage_type: if explode { DMG_BLAST | DMG_CRITICAL } else { DMG_GENERIC },
        custom_kill: TF_DMG_CUSTOM_SUICIDE,
        ..Default::default()
    };
    e.health = 0.0;
    die(w, rules, id, &info);
}
