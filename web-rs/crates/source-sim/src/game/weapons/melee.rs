//! `sim/weapons/melee.ts` (CTFWeaponBaseMelee): swing, then smack after the script's delay with a
//! lag-compensated line trace falling back to an 18³ hull. The bottle breaks, the fists punch with either hand,
//! the knife backstabs, and the wrench on a friendly building.

use super::super::conditions::tf_cond;
use super::super::damage_info::*;
use super::super::data::{knife, melee};
use super::super::entity::{DAMAGE_NO, collision_group};
use super::super::v::{angle_vectors, js, remap_clamped};
use super::super::weapon::Weapon;
use super::super::world::{EntityFilter, World};
use super::gun::{eye_position, on_attack};
use super::tf::*;
use super::{Cx, Kind, rewound, spy};
use crate::Vec3;
use crate::collision::CollisionWorld;
use crate::constants::*;
use crate::events::{EffectEvent, EffectKind};
use crate::game::items::effects;
use crate::types::{NO_ENTITY, TraceResult, UserCmd, WORLD_ENTITY};

/// ImpulseScale(75 kg, 4 in/s) per point of damage.
const MELEE_IMPULSE_PER_DAMAGE: f64 = 75.0 * 4.0;
const MELEE_DAMAGE_TYPE: u32 = DMG_MELEE | DMG_NEVERGIB | DMG_CLUB;
const TF_WEAPON_SHOVEL: i32 = 9;
const SHOVEL_DAMAGE_BOOST: i32 = 1;
const SHOVEL_SPEED_BOOST: i32 = 2;

/// self_mark_for_death (the Escape Plan) marks its wielder.
pub fn self_mark(cx: &mut Cx) {
    let mark = js::to_int32(cx.hook("self_mark_for_death", 0.0));
    if mark != 0
        && let Some(p) = cx.w.tf_player_mut(cx.id)
    {
        p.cond.add(tf_cond::MARKEDFORDEATH_SILENT, f64::from(mark), NO_ENTITY);
    }
}

pub fn holster(cx: &mut Cx) {
    // The charge's crit is lost.
    if let Some(p) = cx.w.tf_player_mut(cx.id) {
        p.unlock.next_melee_crit = effects::MELEE_NOCRIT;
    }
    cx.x().tf.smack_time = -1.0;
    self_mark(cx);
}

pub fn pending_smack(cx: &mut Cx, cmd: &UserCmd) {
    let t = cx.now();
    let x = cx.x();
    if x.tf.smack_time > 0.0 && t > x.tf.smack_time {
        x.tf.smack_time = -1.0;
        smack(cx, cmd);
    }
}

pub fn primary(cx: &mut Cx, cmd: &UserCmd) {
    if !cx.can_attack() {
        return;
    }
    let x = cx.x();
    x.tf.weapon_mode = TF_WEAPON_PRIMARY_MODE;
    x.tf.connected = false;
    let id = cx.id;
    effects::end_class_special_skill(cx.w, id);
    swing(cx, cmd);
    let mini = cx.player().is_some_and(|p| p.unlock.next_melee_crit == effects::MELEE_MINICRIT);
    cx.x().tf.mini_crit = mini;
    let t = cx.now();
    if let Some(p) = cx.w.tf_player_mut(cx.id) {
        spy::remove_invisibility(p, t);
    }
    on_attack(cx);
}

/// +attack2: the class skill (Demomen cycle fast).
pub fn secondary(cx: &mut Cx) {
    if !cx.can_attack() {
        return;
    }
    cx.class_skill();
    let t = cx.now();
    let demo = cx.player().is_some_and(|p| p.player_class == TF_CLASS_DEMOMAN);
    let x = cx.x();
    x.in_attack2 = true;
    x.next_secondary_attack = t + if demo { DEMOMAN_SECONDARY_DELAY } else { DEFAULT_SECONDARY_DELAY };
}

/// CTFFists::Punch.
pub fn punch(cx: &mut Cx, cmd: &UserCmd, mode: i32) {
    if !cx.can_attack() {
        return;
    }
    let x = cx.x();
    x.tf.weapon_mode = mode;
    x.tf.connected = false;
    swing(cx, cmd);
    let x = cx.x();
    x.next_secondary_attack = x.next_primary_attack;
    let t = cx.now();
    if let Some(p) = cx.w.tf_player_mut(cx.id) {
        spy::remove_invisibility(p, t);
    }
}

/// CTFWeaponBaseMelee::Swing.
fn swing(cx: &mut Cx, cmd: &UserCmd) {
    let t = cx.now();
    cx.calc_crit(cmd);
    let kind = cx.kind();
    let x = cx.x();
    let (crit, mode, backstab) = (x.tf.current_attack_is_crit, x.tf.weapon_mode, x.tf.backstab_victim != 0);
    // The player's gesture: the fists' crit and the backstab are the other one.
    let other = (kind == Kind::Fists && crit) || (kind == Kind::Knife && backstab);
    cx.animate(if other { PLAYERANIMEVENT_ATTACK_SECONDARY } else { PLAYERANIMEVENT_ATTACK_PRIMARY });
    let primary = mode == TF_WEAPON_PRIMARY_MODE;
    let activity = if crit {
        act::VM_SWINGHARD
    } else if kind == Kind::Fists {
        if primary { act::VM_HITLEFT } else { act::VM_HITRIGHT }
    } else if primary {
        act::VM_HITCENTER
    } else {
        act::VM_SWINGHARD
    };
    cx.send_anim(activity);
    let script = cx.script();
    let x = cx.x();
    let delay = x.stats.fire_delay;
    x.next_primary_attack = t + delay;
    x.next_secondary_attack = t + delay;
    if let Some(p) = cx.w.tf_player_mut(cx.id)
        && p.player_class == TF_CLASS_SPY
    {
        p.spy.stealth_next_change_time = t + delay;
    }
    let x = cx.x();
    x.time_weapon_idle = x.next_primary_attack + script.map_or(0.0, |s| s.primary.time_idle_empty);
    cx.weapon_sound(if crit { "burst" } else { "melee_miss" });
    let smack_delay = script.map_or(0.0, |s| s.primary.smack_delay);
    let x = cx.x();
    x.tf.smack_time = t + if smack_delay == 0.0 { melee::DEFAULT_SMACK_DELAY } else { smack_delay };
    x.last_fire_time = t;
}

fn swing_range(x: &Weapon, charging: bool) -> f64 {
    if charging {
        return melee::CHARGE_RANGE;
    }
    if x.attributes.apply("is_a_sword", 0.0) != 0.0 { melee::SWORD_RANGE } else { melee::RANGE }
}

fn swing_forward(w: &World, id: i32) -> Vec3 {
    angle_vectors(w.tf_player(id).map_or(Vec3::ZERO, |p| p.eye_angles)).0
}

/// DoSwingTraceInternal: a line, then the ±18 hull.
fn swing_trace(cx: &mut Cx) -> Option<TraceResult> {
    let charging = cx.has_cond(tf_cond::SHIELD_CHARGE);
    let range = swing_range(cx.x(), charging);
    let (w, id) = (&*cx.w, cx.id);
    let fwd = swing_forward(w, id);
    let start = eye_position(w, id);
    let end = Vec3::new(start.x + fwd.x * range, start.y + fwd.y * range, start.z + fwd.z * range);
    let filter = EntityFilter { pass: Some(id), group: collision_group::NONE, ignore_team: 0, ignore_players: false };
    let hit = |other: i32, mask: u32| w.should_hit(&filter, other, mask);
    let mut tr = TraceResult::default();
    w.trace_line(start, end, MASK_SOLID, Some(&hit), &mut tr);
    if tr.fraction >= 1.0 {
        let h = melee::HULL_HALF_EXTENT;
        w.trace_hull(start, end, Vec3::new(-h, -h, -h), Vec3::new(h, h, h), MASK_SOLID, Some(&hit), &mut tr);
    }
    (tr.fraction < 1.0).then_some(tr)
}

fn smack(cx: &mut Cx, cmd: &UserCmd) {
    rewound(cx, cmd, smack_now);
    if cx.kind() == Kind::Bottle {
        let x = cx.x();
        if x.tf.connected && x.tf.current_attack_is_crit {
            x.tf.broken = true;
        }
    }
}

const WRENCH_BUILDING_RANGE: f64 = 70.0;

/// CTFWrench::Smack: friendly buildings first, 70 units, players ignored.
fn wrench_smack(cx: &mut Cx) -> bool {
    let id = cx.id;
    let Some(angles) = cx.player().map(|p| p.eye_angles) else { return false };
    let forward = angle_vectors(angles).0;
    let start = crate::game::player::eye_position(cx.w, id);
    let end = Vec3::new(
        start.x + forward.x * WRENCH_BUILDING_RANGE,
        start.y + forward.y * WRENCH_BUILDING_RANGE,
        start.z + forward.z * WRENCH_BUILDING_RANGE,
    );
    let f = EntityFilter { ignore_players: true, ..Default::default() };
    let mut tr = TraceResult::default();
    {
        let w = &*cx.w;
        let filter = |o: i32, mask: u32| w.should_hit(&f, o, mask);
        w.trace_line(start, end, MASK_SOLID, Some(&filter), &mut tr);
        if tr.fraction >= 1.0 {
            let half = Vec3::new(18.0, 18.0, 18.0);
            w.trace_hull(start, end, Vec3::new(-18.0, -18.0, -18.0), half, MASK_SOLID, Some(&filter), &mut tr);
        }
    }
    let team = cx.team();
    let friendly =
        tr.fraction < 1.0 && cx.w.is_base_object(tr.entity) && cx.w.entity(tr.entity).is_some_and(|e| e.team == team);
    if !friendly {
        return false;
    }
    let useful = crate::game::buildings::on_wrench_hit(cx.w, cx.rules, tr.entity, id, cx.slot, None);
    cx.weapon_sound(if useful { "special1" } else { "special2" });
    cx.x().tf.connected = true;
    true
}

fn smack_now(cx: &mut Cx) {
    if cx.kind() == Kind::Wrench && wrench_smack(cx) {
        return;
    }
    let Some(tr) = swing_trace(cx) else { return };
    let ent = if cx.w.entity(tr.entity).is_some() { tr.entity } else { WORLD_ENTITY };
    let sound = if cx.w.is_player(ent) { "melee_hit" } else { "melee_hit_world" };
    cx.weapon_sound(sound);
    do_melee_damage(cx, ent, &tr);
}

/// GetMeleeDamage, with its custom kill.
/// CTFShovel::GetSpeedMod: the Escape Plan runs faster as its owner's health falls. `None` for anything else.
pub fn shovel_speed_mod(w: &World, id: i32, x: &Weapon) -> Option<f64> {
    if x.stats.weapon_id != TF_WEAPON_SHOVEL
        || js::to_int32(w.tf_player(id)?.hook_weapon(x, false, "set_weapon_mode", 0.0)) != SHOVEL_SPEED_BOOST
    {
        return None;
    }
    let e = w.entity(id)?;
    let ratio = e.health / js::max(1.0, e.max_health);
    Some(if ratio > 0.8 {
        1.0
    } else if ratio > 0.6 {
        1.1
    } else if ratio > 0.4 {
        1.2
    } else if ratio > 0.2 {
        1.4
    } else {
        1.6
    })
}

fn melee_damage(cx: &mut Cx, target: i32) -> (f64, i32) {
    let mut damage = cx.x().stats.damage;
    let equalizer = cx.x().stats.weapon_id == TF_WEAPON_SHOVEL
        && js::to_int32(cx.hook("set_weapon_mode", 0.0)) == SHOVEL_DAMAGE_BOOST;
    if equalizer && let Some(e) = cx.w.entity(cx.id) {
        damage *= remap_clamped(e.health / js::max(1.0, e.max_health), 0.0, 1.0, 1.65, 0.5);
    }
    let mut custom = 0;
    if cx.kind() == Kind::Knife && cx.w.is_player(target) {
        if cx.x().tf.backstab_victim != 0 {
            // Twice the victim's health, before the crit triples it.
            damage = cx.w.entity(target).map_or(0.0, |e| e.health) * knife::BACKSTAB_HEALTH_MULT;
            custom = TF_DMG_CUSTOM_BACKSTAB;
        } else {
            let boosted = cx.crit_boosted();
            cx.x().tf.current_attack_is_crit = boosted;
        }
    }
    (damage, custom)
}

fn do_melee_damage(cx: &mut Cx, ent: i32, tr: &TraceResult) {
    let takes = cx.w.entity(ent).is_some_and(|e| e.take_damage != DAMAGE_NO);
    if ent != WORLD_ENTITY && takes {
        let (damage, custom_kill) = melee_damage(cx, ent);
        let fwd = swing_forward(cx.w, cx.id);
        let f = MELEE_IMPULSE_PER_DAMAGE * melee::FORCE_SCALE;
        let id = cx.id;
        let x = cx.x();
        let info = DamageInfo {
            attacker: id,
            inflictor: id,
            weapon_id: x.stats.weapon_id,
            weapon_def_index: x.stats.defindex,
            kill_icon: x.stats.kill_icon.clone(),
            damage,
            damage_type: MELEE_DAMAGE_TYPE | if x.tf.current_attack_is_crit { DMG_CRITICAL } else { 0 },
            crit_type: if x.tf.current_attack_is_crit { 2 } else { i32::from(x.tf.mini_crit) },
            custom_kill,
            hit_group: tr.hit_group,
            position: tr.end_pos,
            force: Vec3::new(fwd.x * f, fwd.y * f, fwd.z * f),
            ..Default::default()
        };
        cx.w.apply_damage(cx.rules, ent, &info);
    }
    // The world's team is none, so hitting it counts as connecting too.
    let team = cx.w.entity(ent).map_or(0, |e| e.team);
    if team != cx.team() {
        cx.x().tf.connected = true;
        let player = cx.w.is_player(ent);
        let mut effect = EffectEvent {
            kind: if player { EffectKind::Blood } else { EffectKind::Impact },
            pos: tr.end_pos,
            normal: Some(tr.plane.normal),
            entity: player.then_some(ent),
            material: Some(tr.surface_name.as_deref().unwrap_or_default().to_string()),
            ..Default::default()
        };
        effect.recipients.not_to = (!cx.is_bot()).then_some(cx.id);
        cx.w.emit_effect(effect);
    }
}

// ── The knife ───────────────────────────────────────────────────────────────

/// In 2D: behind the target, facing it, and not face to face.
fn behind_and_facing(w: &World, owner: i32, target: i32) -> bool {
    let (Some(o), Some(t)) = (w.entity(owner), w.entity(target)) else { return false };
    let norm2 = |mut v: Vec3| {
        v.z = 0.0;
        let l = js::hypot(&[v.x, v.y]);
        if l > 0.0 {
            v.x /= l;
            v.y /= l;
        }
        v
    };
    let (a, b) = (o.world_space_center(), t.world_space_center());
    let to = norm2(Vec3::new(b.x - a.x, b.y - a.y, 0.0));
    let mine = norm2(swing_forward(w, owner));
    let theirs = norm2(swing_forward(w, target));
    let pos_vs_target = to.x * theirs.x + to.y * theirs.y;
    let pos_vs_owner = to.x * mine.x + to.y * mine.y;
    let views = theirs.x * mine.x + theirs.y * mine.y;
    pos_vs_target > knife::BEHIND_DOT && pos_vs_owner > knife::FACING_DOT && views > knife::VIEW_DOT
}

/// The enemy player a swing from here would backstab.
fn backstab_target(cx: &mut Cx, need_attack: bool) -> Option<i32> {
    let tr = swing_trace(cx)?;
    if need_attack && !cx.can_attack() {
        return None;
    }
    let team = cx.team();
    let enemy = cx.w.is_player(tr.entity) && cx.w.entity(tr.entity).is_some_and(|e| e.team != team);
    (enemy && behind_and_facing(cx.w, cx.id, tr.entity)).then_some(tr.entity)
}

fn find_victim(cx: &mut Cx) {
    if let Some(victim) = backstab_target(cx, false) {
        cx.x().tf.backstab_victim = victim;
    }
}

/// Pick the victim under lag compensation, then swing and smack at once.
pub fn knife_primary(cx: &mut Cx, cmd: &UserCmd) {
    if !cx.can_attack() {
        return;
    }
    let x = cx.x();
    x.tf.weapon_mode = TF_WEAPON_PRIMARY_MODE;
    x.tf.backstab_victim = 0;
    rewound(cx, cmd, find_victim);
    let t = cx.now();
    if let Some(p) = cx.w.tf_player_mut(cx.id) {
        spy::remove_invisibility(p, t);
    }
    swing(cx, cmd);
    smack(cx, cmd);
    let x = cx.x();
    x.tf.smack_time = -1.0;
    x.tf.ready_to_backstab = false;
    let team = cx.team();
    if let Some(p) = cx.w.tf_player_mut(cx.id) {
        spy::remove_disguise(p, team);
    }
}

fn vm_think_now(cx: &mut Cx) {
    let ready = backstab_target(cx, true).is_some();
    let was = cx.x().tf.ready_to_backstab;
    if ready != was {
        let x = cx.x();
        x.send_anim(if ready { act::BACKSTAB_VM_UP } else { act::BACKSTAB_VM_DOWN });
        x.tf.ready_to_backstab = ready;
    }
}

/// Raise or lower the hand while idling.
pub fn backstab_vm_think(cx: &mut Cx, cmd: &UserCmd) {
    if cx.player().is_none_or(|p| p.active_slot != cx.slot as i32) {
        return;
    }
    let a = cx.x().tf.vm_activity;
    if [act::VM_IDLE, act::BACKSTAB_VM_IDLE, act::BACKSTAB_VM_UP, act::BACKSTAB_VM_DOWN].contains(&a) {
        rewound(cx, cmd, vm_think_now);
    }
}
