//! `sim/weapons/medigun.ts` (CWeaponMedigun): hold to heal, build the charge, release it.

use super::super::conditions::tf_cond;
use super::super::damage::nearest_point;
use super::super::data::medigun;
use super::super::entity::collision_group;
use super::super::player::{TF_MAX_HEALTH_BOOST, max_buffed_health};
use super::super::v::{angle_vectors, js, remap_clamped};
use super::super::world::EntityFilter;
use super::gun::eye_position;
use super::tf::*;
use super::{Cx, rewound};
use crate::Vec3;
use crate::collision::CollisionWorld;
use crate::constants::*;
use crate::events::{CHAN_AUTO, EffectEvent, EffectKind, SoundEvent};
use crate::types::{NO_ENTITY, TraceResult, UserCmd, WORLD_ENTITY};

const TARGET_CHECK_INTERVAL: f64 = 1.0;
const ACT_PREFIRE: i32 = 15;
const ACT_POSTFIRE: i32 = 16;
const PLAYERANIMEVENT_ATTACK_PRE: i32 = 23;
const PLAYERANIMEVENT_ATTACK_POST: i32 = 24;
const HEAL_SOUND: &str = "WeaponMedigun.HealingWorld";

fn target_range(cx: &mut Cx) -> f64 {
    let range = cx.x().stats.range;
    if range == 0.0 { medigun::RANGE } else { range }
}

fn heal_rate(cx: &mut Cx) -> f64 {
    let damage = cx.x().stats.damage;
    let base = if damage == 0.0 { medigun::BASE_HEAL_RATE } else { damage };
    cx.player().map_or(base, |p| p.hook_player("mult_medigun_healrate", base))
}

fn overheal_mult(cx: &mut Cx) -> f64 {
    let mut bonus = medigun::OVERHEAL_MULT - 1.0;
    let m = cx.hook("mult_medigun_overheal_amount", 1.0);
    if m >= 1.0 {
        bonus += m;
    } else if bonus > 0.0 {
        bonus = bonus * m + 1.0;
    }
    js::max(1.0, bonus)
}

fn crit_charge(cx: &mut Cx) -> bool {
    js::to_int32(cx.hook("set_charge_type", 0.0)) == 1
}

fn charge_effect_name(cx: &Cx) -> String {
    let team = if cx.team() == TF_TEAM_BLUE { "blue" } else { "red" };
    format!("medicgun_invulnstatus_fullcharge_{team}")
}

fn beam_name(cx: &mut Cx) -> String {
    let team = if cx.team() == TF_TEAM_BLUE { "blue" } else { "red" };
    let x = cx.x();
    let invun = if x.tf.charge_release && !x.tf.holstered { "_invun" } else { "" };
    format!("medicgun_beam_{team}{invun}")
}

/// An effect at the Medic's feet.
fn effect(cx: &mut Cx, kind: EffectKind, system: String, value: f64, muzzle: bool) {
    let pos = cx.w.entity(cx.id).map_or(Vec3::ZERO, |e| e.origin);
    let effect = EffectEvent {
        kind,
        system: Some(system),
        pos,
        entity: Some(cx.id),
        attachment: muzzle.then(|| "muzzle".into()),
        value: Some(value),
        ..Default::default()
    };
    cx.w.emit_effect(effect);
}

fn world_sound(cx: &mut Cx, name: &str, to: Option<i32>) {
    let mut sound = SoundEvent { name: name.into(), entity: cx.id, ..Default::default() };
    sound.recipients.to = to;
    cx.w.emit_sound(sound);
}

pub fn deployed(cx: &mut Cx) {
    cx.x().tf.holstered = false;
}

pub fn holster(cx: &mut Cx) {
    remove_healing_target(cx);
    cx.x().tf.holstered = true;
}

pub fn owner_died(cx: &mut Cx) {
    remove_healing_target(cx);
    if cx.x().tf.charge_release {
        cx.stop_sound_on("TFPlayer.CritBoostOn", CHAN_AUTO);
    }
    let x = cx.x();
    x.tf.charge_release = false;
    x.tf.charge_level = 0.0;
    x.tf.ready_notified = false;
    x.tf.holstered = true;
}

pub fn refilled(cx: &mut Cx, alive: bool) {
    if !alive {
        let x = cx.x();
        x.tf.charge_level = 0.0;
        x.tf.charge_release = false;
        x.tf.ready_notified = false;
    }
}

pub fn item_post_frame(cx: &mut Cx, cmd: &UserCmd) {
    if !cx.can_attack() {
        remove_healing_target(cx);
        charge_think(cx);
        return;
    }
    if cmd.buttons & IN_ATTACK != 0 {
        primary(cx, cmd);
    } else if cx.x().tf.healing {
        remove_healing_target(cx);
    }
    if cmd.buttons & IN_ATTACK2 != 0 {
        secondary(cx);
    }
    idle(cx, cmd);
    charge_think(cx);
}

pub fn charge_think(cx: &mut Cx) {
    drain_charge(cx);
    apply_charge_effects(cx);
}

fn primary(cx: &mut Cx, cmd: &UserCmd) {
    if !cx.can_attack() {
        return;
    }
    cx.x().tf.found_target = false;
    rewound(cx, cmd, find_and_heal);
    if cx.x().tf.found_target {
        if !cx.x().tf.healing {
            cx.send_anim(ACT_PREFIRE);
            cx.animate(PLAYERANIMEVENT_ATTACK_PRE);
        }
        cx.x().tf.healing = true;
    } else {
        remove_healing_target(cx);
    }
}

fn living_player(cx: &Cx, id: i32) -> bool {
    cx.w.is_player(id) && cx.w.is_alive(id)
}

fn find_and_heal(cx: &mut Cx) {
    let prev = cx.x().tf.heal_target;
    if cx.w.entity(prev).is_some() && cx.w.is_alive(prev) {
        maintain_target(cx);
    } else {
        find_new_target(cx);
    }
    let target = cx.x().tf.heal_target;
    if !living_player(cx, target) {
        return;
    }
    if target != prev {
        start_healing(cx, target);
    }
    let t = cx.now();
    let since = t - cx.w.tf_player(target).map_or(0.0, |p| p.last_damage_time);
    let scale =
        remap_clamped(since, medigun::HEAL_RAMP_START, medigun::HEAL_RAMP_END, 1.0, medigun::HEAL_RAMP_MAX_MULT);
    let (rate, mult, id) = (heal_rate(cx) * scale, overheal_mult(cx), cx.id);
    if let Some(p) = cx.w.tf_player_mut(target) {
        p.add_healer(id, rate, mult, false);
    }
    if !cx.x().tf.charge_release {
        build_charge(cx, target);
    }
    cx.x().tf.found_target = true;
}

fn build_charge(cx: &mut Cx, patient: i32) {
    let (Some(e), Some(p)) = (cx.w.entity(patient), cx.w.tf_player(patient)) else { return };
    let (health, max) = (e.health, e.max_health);
    let healers = p.healers.len();
    let setup = cx.rules.in_setup;
    let mut amount = TICK_INTERVAL / medigun::CHARGE_TIME;
    let mut m = 1.0;
    let boost_max =
        (max_buffed_health(health, max, TF_MAX_HEALTH_BOOST, false) * medigun::FULL_HEALTH_THRESHOLD).floor();
    if health >= boost_max && !setup {
        m *= medigun::FULL_HEALTH_CHARGE_MULT;
    }
    if healers > 1 {
        m /= healers as f64;
    }
    amount *= m;
    if setup {
        amount *= medigun::SETUP_CHARGE_MULT;
    }
    if let Some(owner) = cx.player() {
        if health >= max && !setup {
            amount = owner.hook_player("mult_medigun_overheal_uberchargerate", amount);
        }
        amount = owner.hook_player("mult_medigun_uberchargerate", amount);
    }
    let next = js::min(cx.x().tf.charge_level + amount, 1.0);
    if next >= 1.0 && cx.x().tf.charge_level < 1.0 {
        notify_ready(cx);
    }
    cx.x().tf.charge_level = next;
}

fn notify_ready(cx: &mut Cx) {
    let x = cx.x();
    if x.tf.ready_notified {
        return;
    }
    x.tf.ready_notified = true;
    let id = cx.id;
    world_sound(cx, "WeaponMedigun.Charged", Some(id));
    let name = charge_effect_name(cx);
    effect(cx, EffectKind::Particle, name, 1.0, true);
}

fn allowed_target(cx: &Cx, id: i32) -> bool {
    if !living_player(cx, id) {
        return false;
    }
    let (Some(p), Some(o), Some(e)) = (cx.w.tf_player(id), cx.player(), cx.w.entity(id)) else { return false };
    let stealthed = p.cond.has(tf_cond::STEALTHED) && !o.cond.has(tf_cond::STEALTHED);
    let disguised = p.cond.has(tf_cond::DISGUISED);
    !stealthed && (e.team == cx.team() || (disguised && p.disguise_team == cx.team()))
}

fn trace(cx: &Cx, start: Vec3, end: Vec3, ignore_team: i32) -> TraceResult {
    let (w, id) = (&*cx.w, cx.id);
    let filter = EntityFilter { pass: Some(id), group: collision_group::NONE, ignore_team, ignore_players: false };
    let hit = |other: i32, mask: u32| w.should_hit(&filter, other, mask);
    let mut tr = TraceResult::default();
    w.trace_line(start, end, MASK_SHOT & !CONTENTS_HITBOX, Some(&hit), &mut tr);
    tr
}

/// The point `range` along the Medic's aim.
fn aim_end(cx: &mut Cx, src: Vec3) -> Vec3 {
    let (fwd, _, _) = angle_vectors(cx.player().map_or(Vec3::ZERO, |p| p.eye_angles));
    let r = target_range(cx);
    Vec3::new(src.x + fwd.x * r, src.y + fwd.y * r, src.z + fwd.z * r)
}

/// Keeps the target while it is in reach and, once a second, in sight.
fn maintain_target(cx: &mut Cx) {
    let target = cx.x().tf.heal_target;
    if cx.w.entity(target).is_none() {
        remove_healing_target(cx);
        return;
    }
    let src = eye_position(cx.w, cx.id);
    let point = nearest_point(cx.w, target, src).unwrap_or(src);
    let dist = js::hypot(&[point.x - src.x, point.y - src.y, point.z - src.z]);
    if dist < target_range(cx) * medigun::STICK_RANGE_MULT {
        let t = cx.now();
        if cx.x().tf.next_target_check_time > t {
            return;
        }
        cx.x().tf.next_target_check_time = t + TARGET_CHECK_INTERVAL;
        let end = aim_end(cx, src);
        if trace(cx, src, end, 0).entity == target {
            return;
        }
        let team = cx.team();
        let Some(center) = cx.w.entity(target).map(|e| e.world_space_center()) else { return };
        let tr = trace(cx, src, center, team);
        if tr.fraction == 1.0 || tr.entity == target {
            return;
        }
        let eyes = if cx.w.is_player(target) { eye_position(cx.w, target) } else { center };
        let tr = trace(cx, src, eyes, team);
        if tr.fraction == 1.0 || tr.entity == target {
            return;
        }
    }
    remove_healing_target(cx);
}

fn find_new_target(cx: &mut Cx) {
    if cx.x().tf.heal_target != NO_ENTITY {
        remove_healing_target(cx);
    }
    let src = eye_position(cx.w, cx.id);
    let end = aim_end(cx, src);
    let tr = trace(cx, src, end, 0);
    if tr.fraction == 1.0 {
        return;
    }
    let target = tr.entity;
    if target == WORLD_ENTITY || cx.w.entity(target).is_none() {
        return;
    }
    if target == cx.x().tf.heal_target || !allowed_target(cx, target) {
        return;
    }
    cx.x().tf.heal_target = target;
    if let Some(p) = cx.w.tf_player_mut(cx.id) {
        p.heal_target = target;
    }
    cx.x().tf.next_target_check_time = cx.now() + TARGET_CHECK_INTERVAL;
}

fn start_healing(cx: &mut Cx, target: i32) {
    let (rate, mult, id) = (heal_rate(cx), overheal_mult(cx), cx.id);
    if let Some(p) = cx.w.tf_player_mut(target) {
        p.add_healer(id, rate, mult, false);
    }
    let name = beam_name(cx);
    effect(cx, EffectKind::Beam, name, f64::from(target), true);
    world_sound(cx, HEAL_SOUND, None);
}

fn remove_healing_target(cx: &mut Cx) {
    let t = cx.now();
    let target = cx.x().tf.heal_target;
    if cx.x().tf.charge_release && target != NO_ENTITY {
        note_detached(cx, target, t);
    }
    let id = cx.id;
    if let Some(p) = cx.w.tf_player_mut(target) {
        p.remove_healer(id);
    }
    if target != NO_ENTITY {
        let name = beam_name(cx);
        effect(cx, EffectKind::Beam, name, 0.0, false);
        cx.stop_sound_on(HEAL_SOUND, CHAN_AUTO);
    }
    cx.x().tf.heal_target = NO_ENTITY;
    if let Some(p) = cx.w.tf_player_mut(id) {
        p.heal_target = NO_ENTITY;
    }
    if cx.x().tf.healing {
        cx.send_anim(ACT_POSTFIRE);
        cx.animate(PLAYERANIMEVENT_ATTACK_POST);
    }
    cx.x().tf.healing = false;
}

/// A patient let go during the charge keeps draining it for a moment.
fn note_detached(cx: &mut Cx, id: i32, t: f64) {
    let detached = &mut cx.x().tf.detached;
    let mut slot = None;
    for (i, &(who, _)) in detached.iter().enumerate() {
        if who == id {
            slot = Some(i);
            break;
        }
        if slot.is_none() && who == NO_ENTITY {
            slot = Some(i);
        }
    }
    detached[slot.unwrap_or(0)] = (id, t);
}

fn secondary(cx: &mut Cx) {
    if !cx.can_attack() {
        return;
    }
    let x = cx.x();
    if x.tf.charge_level < 1.0 || x.tf.charge_release {
        return;
    }
    x.tf.charge_release = true;
    let sound = if crit_charge(cx) { "TFPlayer.CritBoostOn" } else { "TFPlayer.InvulnerableOn" };
    world_sound(cx, sound, None);
    cx.x().tf.release_started_at = cx.now();
    apply_charge_effects(cx);
    let target = cx.x().tf.heal_target;
    if target != NO_ENTITY {
        let name = beam_name(cx);
        effect(cx, EffectKind::Beam, name, f64::from(target), false);
    }
}

fn drain_charge(cx: &mut Cx) {
    if !cx.x().tf.charge_release {
        return;
    }
    let t = cx.now();
    let mut amount = TICK_INTERVAL / medigun::RELEASE_TIME;
    let extra = amount * 0.5;
    let target = cx.x().tf.heal_target;
    for i in 0..cx.x().tf.detached.len() {
        let (id, at) = cx.x().tf.detached[i];
        if id == NO_ENTITY {
            continue;
        }
        if !living_player(cx, id) || id == target || at < t - medigun::INVULN_LINGER {
            cx.x().tf.detached[i].0 = NO_ENTITY;
            continue;
        }
        amount += extra;
    }
    let x = cx.x();
    x.tf.charge_level = js::max(x.tf.charge_level - amount, 0.0);
    if x.tf.charge_level > 0.0 {
        return;
    }
    x.tf.charge_release = false;
    x.tf.release_started_at = 0.0;
    x.tf.ready_notified = false;
    x.tf.detached = [(NO_ENTITY, 0.0); 8];
    let crit = crit_charge(cx);
    if crit {
        cx.stop_sound_on("TFPlayer.CritBoostOn", CHAN_AUTO);
    }
    world_sound(cx, if crit { "TFPlayer.CritBoostOff" } else { "TFPlayer.InvulnerableOff" }, None);
    let name = charge_effect_name(cx);
    effect(cx, EffectKind::Particle, name, 0.0, false);
}

fn apply_charge_effects(cx: &mut Cx) {
    let x = cx.x();
    if !(x.tf.charge_release && !x.tf.holstered) || !cx.alive() {
        return;
    }
    let cond = if crit_charge(cx) { tf_cond::CRITBOOSTED } else { tf_cond::INVULNERABLE };
    let id = cx.id;
    let target = cx.x().tf.heal_target;
    if let Some(p) = cx.w.tf_player_mut(id) {
        p.cond.add(cond, medigun::INVULN_LINGER, id);
    }
    if living_player(cx, target)
        && let Some(p) = cx.w.tf_player_mut(target)
    {
        p.cond.add(cond, medigun::INVULN_LINGER, id);
    }
}

fn idle(cx: &mut Cx, cmd: &UserCmd) {
    let t = cx.now();
    if cx.x().time_weapon_idle > t {
        return;
    }
    if cx.x().tf.healing {
        cx.send_anim(act::VM_PRIMARYATTACK);
        return;
    }
    base_weapon_idle(cx, cmd);
}
