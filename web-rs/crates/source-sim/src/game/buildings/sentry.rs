//! CObjectSentrygun (`sim/buildings/sentry.ts`), the Wrangler's control of it, and its level 3 rocket.

use super::super::damage::{RadiusDamageInfo, radius_damage};
use super::super::damage_info::*;
use super::super::data::{building as tables, sentry};
use super::super::entity::*;
use super::super::hitscan::{FireBullets, Headshot, fire_bullets_with};
use super::super::physics::ProjectileState;
use super::super::rules::GameRules;
use super::super::v::{angle_vectors, js, normalize, vector_angles};
use super::super::weapon::TF_AMMO_METAL;
use super::super::world::{EntityFilter, World};
use super::*;
use crate::Vec3;
use crate::collision::CollisionWorld;
use crate::constants::*;
use crate::events::{EffectEvent, EffectKind, SoundEvent};
use crate::game::weapons::engineer::laser_dot_of;
use crate::net::schema::NET_PROJECTILE;
use crate::net::snapshot::NetValue;
use crate::types::{NO_ENTITY, TraceResult, WORLD_ENTITY};
use std::any::Any;

const STATE_INACTIVE: i32 = 0;
const STATE_SEARCHING: i32 = 1;
const STATE_ATTACKING: i32 = 2;
const STATE_UPGRADING: i32 = 3;

const ROCKET_SPEED: f64 = 1100.0;
const ROCKET_RADIUS: f64 = 146.0;
const ROCKET_RADIUS_FOR_RJS: f64 = 110.0 * 1.1;
const NEW_TARGET_RATIO: f64 = 0.75;
const EMPTY_CLICK_DELAY: f64 = 0.2;
const EYE_AIM_DROP: f64 = 5.0;
const SHIELD_NORMAL: i32 = 1;
/// The shield lingers, and the gun sleeps, this long after the Wrangler.
const WRANGLER_DISABLE_TIME: f64 = 3.0;
const SHIELD_NORMAL_VALUE: f64 = 0.33;
const DMG_SENTRY: u32 = DMG_BULLET | DMG_USEDISTANCEMOD | DMG_NOCLOSEDISTANCEMOD;

const MODEL_PLACEMENT: &str = "models/buildables/sentry1_blueprint.mdl";
const MODEL_LEVEL: [&str; 4] =
    ["", "models/buildables/sentry1.mdl", "models/buildables/sentry2.mdl", "models/buildables/sentry3.mdl"];
const MODEL_UPGRADE: [&str; 4] = [
    "",
    "models/buildables/sentry1_heavy.mdl",
    "models/buildables/sentry2_heavy.mdl",
    "models/buildables/sentry3_heavy.mdl",
];
const ROCKET_MODEL: &str = "models/buildables/sentry3_rockets.mdl";
const FIRE_SOUND: [&str; 4] = ["", "Building_Sentrygun.Fire", "Building_Sentrygun.Fire2", "Building_Sentrygun.Fire3"];
const IDLE_SOUND: [&str; 4] = ["", "Building_Sentrygun.Idle", "Building_Sentrygun.Idle2", "Building_Sentrygun.Idle3"];
const MUZZLE_FORWARD: [f64; 4] = [0.0, 24.0, 26.0, 26.0];

#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct Sentry {
    pub state: i32,
    pub ammo_shells: i32,
    pub max_shells: i32,
    pub ammo_rockets: i32,
    pub max_rockets: i32,
    old_shells: i32,
    old_rockets: i32,
    pub enemy: i32,
    cur_angles: Vec3,
    goal_angles: Vec3,
    right_bound: f64,
    left_bound: f64,
    turning_right: bool,
    turn_rate: f64,
    next_attack: f64,
    next_rocket_attack: f64,
    pub last_attacked_time: f64,
    heavy_bullet_resist: f64,
    water_level: i32,
    muzzle: i32,
    fire_seq: u32,
    rocket_seq: u32,
    pub player_controlled: bool,
    pub shield_level: i32,
    shield_fade_time: f64,
    /// The Wrangler's +attack and +attack2.
    fire_next_frame: bool,
    fire_rocket_next_frame: bool,
    /// A player the laser touched, aimed at for 0.2 s.
    auto_aim_target: i32,
    auto_aim_start_time: f64,
}

impl Default for Sentry {
    fn default() -> Self {
        Self {
            state: STATE_INACTIVE,
            ammo_shells: 0,
            max_shells: sentry::MAX_SHELLS[1] as i32,
            ammo_rockets: 0,
            max_rockets: sentry::MAX_ROCKETS as i32,
            old_shells: 0,
            old_rockets: 0,
            enemy: NO_ENTITY,
            cur_angles: Vec3::ZERO,
            goal_angles: Vec3::ZERO,
            right_bound: 45.0,
            left_bound: 315.0,
            turning_right: true,
            turn_rate: 0.0,
            next_attack: 0.0,
            next_rocket_attack: 0.0,
            last_attacked_time: 0.0,
            heavy_bullet_resist: sentry::MINIGUN_RESIST[1],
            water_level: 0,
            muzzle: 0,
            fire_seq: 0,
            rocket_seq: 0,
            player_controlled: false,
            shield_level: 0,
            shield_fade_time: 0.0,
            fire_next_frame: false,
            fire_rocket_next_frame: false,
            auto_aim_target: NO_ENTITY,
            auto_aim_start_time: 0.0,
        }
    }
}

fn s(w: &mut World, id: i32) -> Option<&mut Sentry> {
    match &mut w.building_mut(id)?.kind {
        Kind::Sentry(s) => Some(s),
        _ => None,
    }
}

fn sr(w: &World, id: i32) -> Option<(&Obj, &Sentry)> {
    let b = w.building(id)?;
    match &b.kind {
        Kind::Sentry(s) => Some((&b.o, s)),
        _ => None,
    }
}

fn level(w: &World, id: i32) -> usize {
    w.building(id).map_or(1, |b| b.o.level.clamp(1, 3) as usize)
}

fn model(w: &mut World, id: i32, name: &str) {
    if let Some(e) = w.entity_mut(id) {
        e.model = name.into();
    }
}

fn eye(w: &World, id: i32) -> Vec3 {
    let l = level(w, id);
    w.entity(id).map_or(Vec3::ZERO, |e| Vec3::new(e.origin.x, e.origin.y, e.origin.z + sentry::EYE_HEIGHT[l]))
}

/// The point a sentry aims a building by (CBaseObject::EyePosition).
pub(super) fn object_eye(w: &World, id: i32) -> Vec3 {
    if w.building(id).is_some_and(|b| b.o.object_type == OBJ_SENTRYGUN) {
        return eye(w, id);
    }
    w.entity(id).map_or(Vec3::ZERO, EntityCore::world_space_center)
}

pub(super) fn respawned(w: &mut World, id: i32) {
    model(w, id, MODEL_PLACEMENT);
    if let Some(s) = s(w, id) {
        s.right_bound = 45.0;
        s.left_bound = 315.0;
        s.ammo_shells = 0;
        s.ammo_rockets = 0;
        s.max_shells = sentry::MAX_SHELLS[1] as i32;
        s.max_rockets = sentry::MAX_ROCKETS as i32;
        s.enemy = NO_ENTITY;
        s.heavy_bullet_resist = sentry::MINIGUN_RESIST[1];
        s.state = STATE_INACTIVE;
    }
    set_context_think_in(w, id, sentry::THINK_INTERVAL);
}

pub(super) fn start_building(w: &mut World, id: i32) {
    model(w, id, MODEL_UPGRADE[1]);
    let yaw = w.entity(id).map_or(0.0, |e| e.angles.y);
    if let Some(s) = s(w, id) {
        s.state = STATE_INACTIVE;
        s.cur_angles.x = 0.0;
        s.cur_angles.y = angle_mod(yaw);
    }
}

pub(super) fn go_active(w: &mut World, id: i32) {
    model(w, id, MODEL_LEVEL[1]);
    let yaw = w.entity(id).map_or(0.0, |e| e.angles.y);
    if let Some(s) = s(w, id) {
        s.state = STATE_SEARCHING;
        s.cur_angles.y = angle_mod(yaw);
        s.right_bound = angle_mod(yaw.trunc() - sentry::IDLE_SWEEP);
        s.left_bound = angle_mod(yaw.trunc() + sentry::IDLE_SWEEP);
        if s.right_bound > s.left_bound {
            s.right_bound = s.left_bound;
            s.left_bound = angle_mod(yaw.trunc() - sentry::IDLE_SWEEP);
        }
        s.goal_angles.y = s.right_bound;
        s.goal_angles.x = 0.0;
        s.cur_angles.x = 0.0;
        s.turning_right = true;
    }
    sound(w, "Building_Sentrygun.Built", id);
    let at = eye(w, id);
    let water = if w.point_contents(at) & MASK_WATER != 0 { WL_EYES } else { 0 };
    let redeploy = w.building(id).is_some_and(|b| b.o.carry_deploy);
    if let Some(s) = s(w, id) {
        s.water_level = water;
        if redeploy {
            s.ammo_shells = s.old_shells;
            s.ammo_rockets = s.old_rockets;
        } else {
            s.ammo_shells = s.max_shells;
            s.ammo_rockets = s.max_rockets;
        }
        s.muzzle = 0;
    }
}

pub(super) fn start_upgrading(w: &mut World, id: i32) {
    let l = w.building(id).map_or(1, |b| b.o.level);
    let redeploy = w.building(id).is_some_and(|b| b.o.carry_deploy);
    if l == 2 || l == 3 {
        model(w, id, MODEL_UPGRADE[l as usize]);
    }
    let Some(s) = s(w, id) else { return };
    if l == 2 || l == 3 {
        if l == 3 && !redeploy {
            s.ammo_rockets = sentry::MAX_ROCKETS as i32;
        }
        s.heavy_bullet_resist = sentry::MINIGUN_RESIST[l as usize];
        s.max_shells = sentry::MAX_SHELLS[l as usize] as i32;
    }
    if !redeploy {
        s.ammo_shells = s.max_shells;
    }
    s.state = STATE_UPGRADING;
}

pub(super) fn finish_upgrading(w: &mut World, id: i32) {
    if let Some(s) = s(w, id) {
        s.state = STATE_SEARCHING;
        s.enemy = NO_ENTITY;
    }
    let l = level(w, id);
    model(w, id, MODEL_LEVEL[l]);
}

pub(super) fn made_carried(w: &mut World, id: i32) {
    if let Some(s) = s(w, id) {
        s.old_shells = s.ammo_shells;
        s.old_rockets = s.ammo_rockets;
        s.enemy = NO_ENTITY;
        s.state = STATE_INACTIVE;
    }
}

/// Disabled it stays put; enabled it resumes its sweep.
pub(super) fn disabled_changed(w: &mut World, id: i32, disabled: bool) {
    let Some(s) = s(w, id) else { return };
    if disabled {
        s.goal_angles.x = s.cur_angles.x;
        s.goal_angles.y = s.cur_angles.y;
        return;
    }
    if s.turning_right {
        s.turning_right = false;
        s.goal_angles.y = s.left_bound;
    } else {
        s.turning_right = true;
        s.goal_angles.y = s.right_bound;
    }
    s.goal_angles.x = 0.0;
}

/// Minigun resistance by level; the spy whose sapper is on it does less.
pub(super) fn modify_damage(w: &World, id: i32, info: &DamageInfo) -> f64 {
    let Some((o, s)) = sr(w, id) else { return info.damage };
    let mut damage = info.damage;
    if info.damage_type & DMG_BULLET != 0 && info.custom_kill == TF_DMG_CUSTOM_MINIGUN {
        damage *= 1.0 - s.heavy_bullet_resist;
    }
    if o.sapped
        && let Some(sapper) = w.live_building(o.sapper_id)
        && info.inflictor != o.sapper_id
        && info.attacker == sapper.o.builder
    {
        damage *= 0.66;
    }
    if s.shield_level > 0 && !o.sapped && !o.plasma_disabled {
        damage *= SHIELD_NORMAL_VALUE;
    }
    damage
}

/// Repair, else upgrade metal; then, unless upgrading, shells and rockets.
pub(super) fn wrench_work(w: &mut World, rules: &mut GameRules, id: i32, player: i32, hit: Option<Vec3>) -> bool {
    let mut did = false;
    let shield =
        if sr(w, id).is_some_and(|(_, s)| s.shield_level == SHIELD_NORMAL) { SHIELD_NORMAL_VALUE } else { 1.0 };
    if w.entity(id).is_some_and(|e| e.health < e.max_health)
        && command_repair(w, id, player, tables::REPAIR_PER_HIT * shield, 1.0) > 0.0
    {
        do_wrench_hit_effect(w, id, hit, true, false);
        did = true;
    }
    if !did && check_upgrade_on_hit(w, rules, id, player) {
        do_wrench_hit_effect(w, id, hit, false, true);
        did = true;
    }
    if w.building(id).is_some_and(|b| !b.o.upgrading) {
        let l = level(w, id);
        let ammo = |w: &World| w.tf_player(player).map_or(0, |p| p.ammo[TF_AMMO_METAL]);
        for rocket in [false, true] {
            let metal = ammo(w);
            let Some(s) = s(w, id) else { break };
            let (have, max, per_hit, per) = if rocket {
                if l != 3 {
                    continue;
                }
                (s.ammo_rockets, s.max_rockets, sentry::ROCKETS_PER_HIT, sentry::METAL_PER_ROCKET)
            } else {
                (s.ammo_shells, s.max_shells, sentry::SHELLS_PER_HIT, sentry::METAL_PER_SHELL)
            };
            if have >= max || metal <= 0 {
                continue;
            }
            let add = js::min(per_hit, (f64::from(metal) / per).trunc());
            let add = (js::min(f64::from(max - have), add) * shield).trunc() as i32;
            if rocket {
                s.ammo_rockets += add;
            } else {
                s.ammo_shells += add;
            }
            if let Some(p) = w.tf_player_mut(player) {
                p.ammo[TF_AMMO_METAL] -= add * per as i32;
            }
            if add > 0 {
                did = true;
            }
        }
    }
    did
}

pub(super) fn context_think(w: &mut World, rules: &mut GameRules, id: i32) {
    let Some((o, s0)) = sr(w, id) else { return };
    let out = !o.carried && !o.placing;
    match s0.state {
        STATE_SEARCHING if out => rotate(w, id),
        STATE_ATTACKING if out => attack(w, rules, id),
        _ => {}
    }
    set_context_think_in(w, id, sentry::THINK_INTERVAL);
    let now = w.curtime;
    if let Some(s) = s(w, id)
        && s.shield_level > 0
        && now > s.shield_fade_time
    {
        s.shield_level = 0;
        s.goal_angles.x = 0.0;
    }
}

fn rotate(w: &mut World, id: i32) {
    if find_target(w, id) || move_turret(w, id) {
        return;
    }
    if w.building(id).is_some_and(|b| b.o.disabled) {
        sound(w, "Building_Sentrygun.Disabled", id);
        if let Some(s) = s(w, id) {
            s.goal_angles.x = 30.0;
        }
        return;
    }
    let l = level(w, id);
    sound(w, IDLE_SOUND[l], id);
    if let Some(s) = s(w, id) {
        if s.turning_right {
            s.turning_right = false;
            s.goal_angles.y = s.left_bound;
        } else {
            s.turning_right = true;
            s.goal_angles.y = s.right_bound;
        }
    }
    if w.random.random_float(0.0, 1.0) < 0.3 {
        let pitch = w.random.random_float(-10.0, 10.0).trunc();
        if let Some(s) = s(w, id) {
            s.goal_angles.x = pitch;
        }
    }
}

/// The line from our eye to the target's reaches it; our own team does not block.
fn visible(w: &World, id: i32, target: i32, from: Vec3, to: Vec3) -> bool {
    let team = w.entity(id).map_or(0, |e| e.team);
    let f = EntityFilter { pass: Some(id), ignore_team: team, ..Default::default() };
    let filter = |o: i32, mask: u32| w.should_hit(&f, o, mask);
    let mut tr = TraceResult::default();
    w.trace_line(from, to, MASK_SHOT | CONTENTS_GRATE, Some(&filter), &mut tr);
    tr.fraction >= 1.0 || tr.entity == target
}

fn valid_target_player(w: &World, id: i32, player: i32, from: Vec3, to: Vec3) -> bool {
    use super::super::conditions::tf_cond;
    let (Some(p), Some((_, s))) = (w.tf_player(player), sr(w, id)) else { return false };
    let team = w.entity(id).map_or(0, |e| e.team);
    if stealthed(w, player) {
        return false;
    }
    if p.cond.has(tf_cond::DISGUISED) && p.disguise_team == team && player != s.enemy {
        return false;
    }
    let wl = p.mv.water_level;
    if (s.water_level == 0 && wl >= WL_EYES) || (s.water_level == WL_EYES && wl <= 0) {
        return false;
    }
    visible(w, id, player, from, to)
}

/// The gun follows the dot, or for a moment the player the laser touched. False when the dot is at its feet.
fn wrangled(w: &mut World, id: i32, dot: i32) -> bool {
    let now = w.curtime;
    let from = eye(w, id);
    let Some(s) = s(w, id) else { return false };
    s.player_controlled = true;
    s.shield_level = SHIELD_NORMAL;
    s.shield_fade_time = now + WRANGLER_DISABLE_TIME;
    let (auto, since) = (s.auto_aim_target, s.auto_aim_start_time);
    let mut target = dot;
    let mut keep = NO_ENTITY;
    if now - since < 0.2
        && w.tf_player(auto).is_some()
        && w.is_alive(auto)
        && let Some(to) = w.entity(auto).map(EntityCore::world_space_center)
        && visible(w, id, auto, from, to)
    {
        target = auto;
        keep = auto;
    }
    if let Some(s) = self::s(w, id) {
        s.auto_aim_target = keep;
    }
    let Some(at) = w.entity(target).map(|e| e.origin) else { return false };
    let d = at - from;
    if d.x * d.x + d.y * d.y + d.z * d.z <= 30.0 * 30.0 {
        return false;
    }
    let Some((_, s0)) = sr(w, id) else { return false };
    if target != s0.enemy {
        found_target(w, id, target, false);
    }
    true
}

/// Players first, then buildings.
fn find_target(w: &mut World, id: i32) -> bool {
    let now = w.curtime;
    if let Some(s) = s(w, id) {
        if s.player_controlled {
            s.shield_fade_time = now + WRANGLER_DISABLE_TIME;
        }
        s.player_controlled = false;
    }
    let Some((o, _)) = sr(w, id) else { return false };
    if o.disabled {
        return false;
    }
    // A builder with the laser out: no seeking.
    let builder = o.builder;
    if let Some(dot) = laser_dot_of(w, builder)
        && wrangled(w, id, dot)
    {
        return true;
    }
    // No tracking while the shield is up.
    let Some((_, s0)) = sr(w, id) else { return false };
    if s0.shield_level == SHIELD_NORMAL {
        return false;
    }
    let old = s0.enemy;
    let from = eye(w, id);
    let enemy_team = if w.entity(id).is_some_and(|e| e.team == TF_TEAM_BLUE) { TF_TEAM_RED } else { TF_TEAM_BLUE };
    let mut min_dist2 = sentry::RANGE * sentry::RANGE;
    let mut current = None;
    let mut old_dist2 = f64::MAX;
    let dist2 = |to: Vec3| {
        let (dx, dy, dz) = (to.x - from.x, to.y - from.y, to.z - from.z);
        dx * dx + dy * dy + dz * dz
    };
    for i in 1..=32 {
        let Some(e) = w.entity(i) else { continue };
        if e.team != enemy_team || w.tf_player(i).is_none() || !w.is_alive(i) || e.flags & FL_NOTARGET != 0 {
            continue;
        }
        let to = super::super::player::eye_position(w, i);
        let d2 = dist2(to);
        if d2 > min_dist2 {
            continue;
        }
        if valid_target_player(w, id, i, from, to) {
            min_dist2 = d2;
            current = Some(i);
            if i == old {
                old_dist2 = d2;
            }
        }
    }
    if current.is_none() {
        for &i in &w.buildings {
            let (Some(e), Some(b)) = (w.entity(i), w.building(i)) else { continue };
            if e.team != enemy_team {
                continue;
            }
            let to = object_eye(w, i);
            let d2 = dist2(to);
            if i == old {
                old_dist2 = d2;
            }
            if d2 > min_dist2 {
                continue;
            }
            let o = &b.o;
            if !o.placing && !o.carried && o.object_type != OBJ_ATTACHMENT_SAPPER && visible(w, id, i, from, to) {
                min_dist2 = d2;
                current = Some(i);
            }
        }
    }
    let Some(current) = current else { return false };
    if current != old && min_dist2 < old_dist2 * NEW_TARGET_RATIO {
        found_target(w, id, current, true);
    }
    true
}

fn found_target(w: &mut World, id: i32, target: i32, say: bool) {
    let l = level(w, id);
    let now = w.curtime;
    let Some(s) = s(w, id) else { return };
    s.enemy = target;
    let armed = s.ammo_shells > 0 || (s.ammo_rockets > 0 && l == 3);
    s.state = STATE_ATTACKING;
    s.next_attack = now + sentry::THINK_INTERVAL;
    if s.next_rocket_attack < now {
        s.next_rocket_attack = now;
    }
    if !armed || !say {
        return;
    }
    if w.is_player(target) {
        let mut alert = SoundEvent { name: "Building_Sentrygun.AlertTarget".into(), entity: id, ..Default::default() };
        alert.recipients.to = Some(target);
        w.emit_sound(alert);
        let mut other = SoundEvent { name: "Building_Sentrygun.Alert".into(), entity: id, ..Default::default() };
        other.recipients.not_to = Some(target);
        w.emit_sound(other);
    } else {
        sound(w, "Building_Sentrygun.Alert", id);
    }
}

fn give_up(w: &mut World, id: i32) {
    if let Some(s) = s(w, id) {
        s.state = STATE_SEARCHING;
        s.enemy = NO_ENTITY;
    }
}

fn attack(w: &mut World, rules: &mut GameRules, id: i32) {
    if !find_target(w, id) {
        give_up(w, id);
        return;
    }
    let Some(enemy) = sr(w, id).map(|(_, s)| s.enemy) else { return };
    let Some(to) = w.entity(enemy).map(EntityCore::world_space_center) else {
        give_up(w, id);
        return;
    };
    let from = eye(w, id);
    let angles = vector_angles(Vec3::new(to.x - from.x, to.y - from.y, to.z - from.z));
    let mut pitch = angles.x;
    if pitch < -180.0 {
        pitch += 360.0;
    }
    if pitch > 180.0 {
        pitch -= 360.0;
    }
    let pitch = pitch.clamp(-sentry::PITCH_LIMIT, sentry::PITCH_LIMIT);
    if let Some(s) = s(w, id) {
        s.goal_angles.y = angle_mod(angles.y);
        s.goal_angles.x = pitch;
    }
    move_turret(w, id);
    let now = w.curtime;
    let l = level(w, id);
    let Some((_, s0)) = sr(w, id) else { return };
    let gx = s0.goal_angles.x - s0.cur_angles.x;
    let gy = s0.goal_angles.y - s0.cur_angles.y;
    if s0.next_attack <= now + 1e-9 && (gx * gx + gy * gy).sqrt() <= sentry::FIRE_ANGLE_TOLERANCE {
        if !s0.player_controlled || s0.fire_next_frame {
            if let Some(s) = s(w, id) {
                s.fire_next_frame = false;
            }
            fire(w, rules, id, enemy);
        }
        if let Some(s) = s(w, id) {
            // A wrangled gun fires twice as fast.
            let rate = if s.player_controlled { 0.5 } else { 1.0 };
            s.next_attack = now + sentry::FIRE_INTERVAL[l] * rate;
        }
    }
    if let Some(s) = s(w, id)
        && s.player_controlled
        && s.fire_rocket_next_frame
    {
        s.fire_rocket_next_frame = false;
        fire_rocket(w, rules, id, enemy);
    }
}

/// Returns whether the turret moved.
fn move_turret(w: &mut World, id: i32) -> bool {
    let Some(s) = s(w, id) else { return false };
    let mut moved = false;
    let base = if s.player_controlled { sentry::BASE_TURN_RATE * 100.0 } else { sentry::BASE_TURN_RATE };
    let think = sentry::THINK_INTERVAL;
    let goal = s.goal_angles;
    if s.cur_angles.x != goal.x {
        let dir = if goal.x > s.cur_angles.x { 1.0 } else { -1.0 };
        s.cur_angles.x += think * (base * 5.0) * dir;
        if dir == 1.0 {
            if s.cur_angles.x > goal.x {
                s.cur_angles.x = goal.x;
            }
        } else if s.cur_angles.x < goal.x {
            s.cur_angles.x = goal.x;
        }
        moved = true;
    }
    if s.cur_angles.y != goal.y {
        let mut dir = if goal.y > s.cur_angles.y { 1.0 } else { -1.0 };
        let mut dist = (goal.y - s.cur_angles.y).abs();
        let mut reversed = false;
        if dist > 180.0 {
            dist = 360.0 - dist;
            dir = -dir;
            reversed = true;
        }
        if s.enemy == NO_ENTITY {
            if dist > 30.0 {
                if s.turn_rate < base * 10.0 {
                    s.turn_rate += base;
                }
            } else if s.turn_rate > base * 5.0 {
                s.turn_rate -= base;
            }
        } else if dist > 30.0 && s.turn_rate < base * 30.0 {
            s.turn_rate += base * 3.0;
        }
        let y = &mut s.cur_angles.y;
        *y += think * s.turn_rate * dir;
        if dir == -1.0 {
            if (!reversed && goal.y > *y) || (reversed && goal.y < *y) {
                *y = goal.y;
            }
        } else if (!reversed && goal.y < *y) || (reversed && goal.y > *y) {
            *y = goal.y;
        }
        if *y < 0.0 {
            *y += 360.0;
        } else if *y >= 360.0 {
            *y -= 360.0;
        }
        if dist < think * 0.5 * base {
            *y = goal.y;
        }
        moved = true;
    }
    if !moved || s.turn_rate <= 0.0 {
        s.turn_rate = base * 5.0;
    }
    moved
}

/// The muzzle for this shot: levels 2 and 3 alternate barrels.
fn muzzle_position(w: &mut World, id: i32) -> Vec3 {
    let l = level(w, id);
    let mut out = eye(w, id);
    let Some(s) = s(w, id) else { return out };
    if l > 1 {
        s.muzzle ^= 1;
    } else {
        s.muzzle = 0;
    }
    let forward = angle_vectors(Vec3::new(s.cur_angles.x, s.cur_angles.y, 0.0)).0;
    let f = MUZZLE_FORWARD[l];
    out.x += forward.x * f;
    out.y += forward.y * f;
    out.z += forward.z * f;
    out
}

fn blocked_by(w: &World, id: i32, from: Vec3, to: Vec3) -> TraceResult {
    let f = EntityFilter { pass: Some(id), ..Default::default() };
    let filter = |o: i32, mask: u32| w.should_hit(&f, o, mask);
    let mut tr = TraceResult::default();
    w.trace_line(from, to, MASK_SOLID, Some(&filter), &mut tr);
    tr
}

fn fire(w: &mut World, rules: &mut GameRules, id: i32, enemy: i32) {
    let now = w.curtime;
    let l = level(w, id);
    let Some((_, s0)) = sr(w, id) else { return };
    if !s0.player_controlled && l == 3 && s0.ammo_rockets > 0 && s0.next_rocket_attack < now {
        fire_rocket(w, rules, id, enemy);
    }
    if sr(w, id).is_some_and(|(_, s)| s.ammo_shells <= 0) {
        sound(w, "Building_Sentrygun.Empty", id);
        if let Some(s) = s(w, id) {
            s.next_attack = now + EMPTY_CLICK_DELAY;
        }
        return;
    }
    let src = muzzle_position(w, id);
    let Some(center) = w.entity(id).map(EntityCore::world_space_center) else { return };
    // A muzzle through a wall cannot fire.
    let tr = blocked_by(w, id, center, src);
    if tr.fraction < 1.0 {
        let blocker = (tr.entity != WORLD_ENTITY).then(|| w.entity(tr.entity)).flatten();
        if blocker.is_none_or(|b| b.take_damage == DAMAGE_NO) {
            return;
        }
    }
    let Some(mut target) = w.entity(enemy).map(EntityCore::world_space_center) else { return };
    let tr = blocked_by(w, id, src, target);
    if (tr.entity == WORLD_ENTITY || tr.entity == NO_ENTITY || tr.fraction >= 1.0) && w.is_player(enemy) {
        target = super::super::player::eye_position(w, enemy);
        target.z -= EYE_AIM_DROP;
    }
    let mut dir = Vec3::new(target.x - src.x, target.y - src.y, target.z - src.z);
    let dist = normalize(&mut dir);
    let angles = vector_angles(dir);
    let Some((o, s0)) = sr(w, id) else { return };
    let builder = o.builder;
    let controlled = s0.player_controlled;
    if w.tf_player(builder).is_some() && w.options.is_server {
        let shot = FireBullets {
            attacker: builder,
            weapon_id: 0,
            defindex: -1,
            kill_icon: String::new(),
            src,
            angles,
            spread: if controlled { 0.02618 } else { 0.0 },
            bullets_per_shot: 1.0,
            damage: sentry::BULLET_DAMAGE,
            damage_type: DMG_SENTRY,
            custom_kill: if controlled { TF_DMG_CUSTOM_PLAYER_SENTRY } else { 0 },
            crit_type: 0,
            seed: w.tick_count as i32,
            range: dist + 100.0,
            last_fire_time: None,
            first_shot_spread_scale: 0.0,
            tracer_freq: 0,
            cmd_tick: None,
            headshot: Headshot::None,
        };
        let kill_icon = w.building(id).map_or("obj_sentrygun", Building::kill_icon);
        let mut end = None;
        fire_bullets_with(w, rules, &shot, &mut |tr, info| {
            info.inflictor = id;
            info.weapon_id = tf_weapon::SENTRY_BULLET;
            info.kill_icon = kill_icon.into();
            end = Some(tr.end_pos);
        });
        let end = end.unwrap_or_else(|| {
            let d = dist + 100.0;
            Vec3::new(src.x + dir.x * d, src.y + dir.y * d, src.z + dir.z * d)
        });
        let muzzle = muzzle_name(w, id);
        w.emit_effect(EffectEvent {
            kind: EffectKind::Tracer,
            pos: end,
            start: Some(src),
            end: Some(end),
            entity: Some(id),
            attachment: Some(muzzle.into()),
            ..Default::default()
        });
        let l = level(w, id);
        w.emit_effect(EffectEvent {
            kind: EffectKind::MuzzleFlash,
            pos: src,
            entity: Some(id),
            attachment: Some(muzzle.into()),
            value: Some(l as f64),
            ..Default::default()
        });
        if w.tf_player(enemy).is_some()
            && !w.is_alive(enemy)
            && let Some(b) = w.building_mut(id)
        {
            b.o.kills += 1;
        }
    }
    let l = level(w, id);
    sound(w, FIRE_SOUND[l], id);
    if let Some(s) = s(w, id) {
        s.fire_seq = (s.fire_seq + 1) & 255;
        s.ammo_shells -= 1;
    }
}

fn muzzle_name(w: &World, id: i32) -> &'static str {
    if level(w, id) == 1 {
        "muzzle"
    } else if sr(w, id).is_some_and(|(_, s)| s.muzzle == 0) {
        "muzzle_l"
    } else {
        "muzzle_r"
    }
}

fn fire_rocket(w: &mut World, rules: &mut GameRules, id: i32, enemy: i32) {
    let now = w.curtime;
    let Some((o, s0)) = sr(w, id) else { return };
    if s0.next_rocket_attack >= now || s0.ammo_rockets <= 0 {
        return;
    }
    let (builder, controlled) = (o.builder, s0.player_controlled);
    let mut src = eye(w, id);
    src.z += 12.0;
    let Some(target) = w.entity(enemy).map(EntityCore::world_space_center) else { return };
    let mut dir = Vec3::new(target.x - src.x, target.y - src.y, target.z - src.z);
    normalize(&mut dir);
    let tr = blocked_by(w, id, src, target);
    if controlled || (tr.fraction < 1.0 && tr.entity != WORLD_ENTITY && tr.entity != NO_ENTITY) {
        let angles = vector_angles(dir);
        sound(w, "Building_Sentrygun.FireRocket", id);
        if w.options.is_server {
            let team = w.entity(id).map_or(0, |e| e.team);
            let mut rocket = SentryRocket::default();
            rocket.state.damage = sentry::ROCKET_DAMAGE;
            rocket.state.weapon_id = tf_weapon::ROCKETLAUNCHER;
            rocket.state.kill_icon = "obj_sentrygun3".into();
            let builder = w.tf_player(builder).map(|_| builder);
            rocket.scorer = builder.unwrap_or(id);
            w.spawn_entity_class(rules, "tf_projectile_sentryrocket", Box::new(rocket), |e| {
                e.origin = src;
                e.angles = angles;
                e.velocity = Vec3::new(dir.x * ROCKET_SPEED, dir.y * ROCKET_SPEED, dir.z * ROCKET_SPEED);
                e.owner = id;
                e.team = team;
                e.model = ROCKET_MODEL.into();
                e.mins = Vec3::ZERO;
                e.maxs = Vec3::ZERO;
            });
        }
        if let Some(s) = s(w, id) {
            s.rocket_seq = (s.rocket_seq + 1) & 255;
            s.next_rocket_attack = now + if controlled { 2.25 } else { sentry::ROCKET_INTERVAL };
            s.ammo_rockets -= 1;
        }
    }
}

pub(super) fn net_field(s: &Sentry, o: &Obj, core: &EntityCore, name: &str) -> Option<NetValue> {
    let n = |v: f64| Some(NetValue::Num(v));
    let i = |v: i32| Some(NetValue::Num(f64::from(v)));
    match name {
        "sentryState" => i(s.state),
        "shells" => i(s.ammo_shells),
        "maxShells" => i(s.max_shells),
        "rockets" => i(s.ammo_rockets),
        "maxRockets" => i(s.max_rockets),
        "aimYaw" => {
            let mut yaw = s.cur_angles.y - core.angles.y;
            yaw %= 360.0;
            if yaw > 180.0 {
                yaw -= 360.0;
            }
            if yaw < -180.0 {
                yaw += 360.0;
            }
            n(-yaw)
        }
        "aimPitch" => n(-s.cur_angles.x),
        "enemy" => i(s.enemy),
        "fireSeq" => n(f64::from(s.fire_seq)),
        "rocketSeq" => n(f64::from(s.rocket_seq)),
        "muzzle" => i(s.muzzle),
        "assists" => n(f64::from(o.assists)),
        "shieldLevel" => i(s.shield_level),
        "playerControlled" => Some(NetValue::Bool(s.player_controlled)),
        _ => None,
    }
}

// ── The level 3 rocket ──────────────────────────────────────────────────────

/// CTFProjectile_SentryRocket: the sentry owns it, the builder is the scorer.
#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct SentryRocket {
    pub state: ProjectileState,
    pub scorer: i32,
}

impl Class for SentryRocket {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
    fn init(&mut self, core: &mut EntityCore) {
        ProjectileState::init(core);
    }
    fn spawn(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        self.state.spawn(world, rules, id);
    }
    fn solid_mask(&self, core: &EntityCore) -> u32 {
        self.state.solid_mask(core.team)
    }
    fn impact(&mut self, tr: &TraceResult, other: Option<i32>) {
        self.state.impact = tr.clone();
        if let Some(player) = other {
            self.state.enemy = player;
        }
    }
    fn touch(&mut self, world: &mut World, rules: &mut GameRules, id: i32, other: i32) {
        if world.entity(id).is_none() {
            return;
        }
        let tr = self.state.impact.clone();
        self.state.enemy = other;
        if tr.fraction != 1.0
            && let Some(e) = world.entity_mut(id)
        {
            e.origin = Vec3::new(
                tr.end_pos.x + tr.plane.normal.x,
                tr.end_pos.y + tr.plane.normal.y,
                tr.end_pos.z + tr.plane.normal.z,
            );
        }
        let Some((origin, owner)) = world.entity(id).map(|e| (e.origin, e.owner)) else { return };
        world.emit_effect(EffectEvent {
            kind: EffectKind::Explosion,
            pos: origin,
            normal: Some(tr.plane.normal),
            entity: Some(other),
            value: Some(f64::from(tf_weapon::SENTRY_ROCKET)),
            ..Default::default()
        });
        let attacker = if self.scorer != NO_ENTITY { self.scorer } else { owner };
        if world.entity(attacker).is_some() {
            let info = DamageInfo {
                attacker,
                inflictor: id,
                weapon_id: tf_weapon::ROCKETLAUNCHER,
                kill_icon: "obj_sentrygun3".into(),
                damage: self.state.damage,
                damage_type: DMG_BLAST | DMG_HALF_FALLOFF | DMG_USEDISTANCEMOD,
                direct_hit_entity: if other == WORLD_ENTITY { NO_ENTITY } else { other },
                position: origin,
                ..Default::default()
            };
            let mut r = RadiusDamageInfo::new(info, origin, ROCKET_RADIUS);
            r.rj_radius = ROCKET_RADIUS_FOR_RJS;
            radius_damage(world, rules, &mut r);
        }
        world.remove(id);
    }
    fn net_schema(&self, _: &EntityCore) -> Option<u32> {
        Some(NET_PROJECTILE)
    }
    fn net_field(&self, core: &EntityCore, name: &str) -> NetValue {
        self.state.net_field(core, name)
    }
}

/// The Wrangler's shield on a sentry (0: none).
pub(crate) fn shield_level(w: &World, id: i32) -> i32 {
    sr(w, id).map_or(0, |(_, s)| s.shield_level)
}

/// The player's sentry.
pub(crate) fn sentry_of(w: &World, player: i32) -> Option<i32> {
    w.buildings
        .iter()
        .copied()
        .find(|&i| w.entity(i).is_some_and(|e| !e.removed) && sr(w, i).is_some_and(|(o, _)| o.builder == player))
}

/// The Wrangler was put away.
pub(crate) fn clear_target(w: &mut World, id: i32) {
    if let Some(s) = s(w, id) {
        s.enemy = NO_ENTITY;
        s.fire_next_frame = false;
        s.fire_rocket_next_frame = false;
    }
}

pub(crate) fn set_auto_aim_target(w: &mut World, id: i32, player: i32) {
    let now = w.curtime;
    if let Some(s) = s(w, id) {
        if s.auto_aim_target != player {
            s.auto_aim_start_time = now;
        }
        s.auto_aim_target = player;
    }
}

pub(crate) fn fire_next_frame(w: &mut World, id: i32) {
    if let Some(s) = s(w, id) {
        s.fire_next_frame = true;
    }
}

/// A level 3 sentry's rockets, on the Wrangler's word.
pub(crate) fn fire_rocket_next_frame(w: &mut World, id: i32) {
    if level(w, id) == 3
        && let Some(s) = s(w, id)
    {
        s.fire_rocket_next_frame = true;
    }
}
