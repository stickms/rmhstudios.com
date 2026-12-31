//! `sim/weapons/energy.ts` (the Righteous Bison, the Pomson, the Cow Mangler) and the Manmelter of
//! `flaregun.ts`: weapons whose clip is energy.

use super::tf::{self, PLAYERANIMEVENT_ATTACK_PRIMARY, act};
use super::{Cx, Kind, gun};
use crate::Vec3;
use crate::collision::CollisionWorld;
use crate::constants::*;
use crate::events::SoundEvent;
use crate::game::conditions::{PERMANENT_CONDITION, tf_cond};
use crate::game::items::effects;
use crate::game::player::Player;
use crate::game::v::{angle_vectors, js};
use crate::game::weapon::{TF_RELOAD_START, Weapon};
use crate::game::world::EntityFilter;
use crate::types::{NO_ENTITY, TraceResult, UserCmd};

/// ENERGY_WEAPON_MAX_CHARGE.
const MAX_CHARGE: f64 = 20.0;
const PARTICLE_MAX_CHARGE_TIME: f64 = 2.0;
const MANMELTER_REACH: f64 = 256.0;
const MANMELTER_INTERVAL: f64 = 0.5;

impl Kind {
    /// CTFWeaponBase::IsEnergyWeapon: the clip holds the energy.
    pub fn is_energy(self) -> bool {
        matches!(self, Kind::Raygun | Kind::ParticleCannon | Kind::Manmelter)
    }
}

/// `initEnergy`: the clip becomes the store, a shot's cost per shot, recharged a step at a time.
pub(crate) fn init(x: &mut Weapon) {
    if !x.kind.is_energy() {
        return;
    }
    let cost = match x.kind {
        Kind::Manmelter => 4.0,
        Kind::Raygun if x.attributes.apply("energy_weapon_no_drain", 0.0) > 0.0 => 0.0,
        _ => 5.0,
    };
    let max = if cost <= 0.0 {
        MAX_CHARGE
    } else {
        x.attributes.apply("mult_clipsize_upgrade", (MAX_CHARGE / cost).trunc()).trunc() * cost
    };
    x.stats.max_clip = max;
    // The Manmelter's flares cost nothing.
    x.stats.ammo_per_shot = if x.kind == Kind::Manmelter { 0.0 } else { cost };
    x.stats.reloads_singly = true;
    x.clip = max;
}

/// Energy_GetRechargeCost.
pub(super) fn recharge_cost(kind: Kind) -> f64 {
    if kind == Kind::Manmelter { 4.0 } else { 5.0 }
}

fn has_energy(cx: &mut Cx) -> bool {
    let cost = match cx.kind() {
        Kind::Raygun => cx.x().stats.ammo_per_shot,
        _ => 5.0,
    };
    cx.x().clip >= cost
}

pub(super) fn primary(cx: &mut Cx, cmd: &UserCmd) {
    match cx.kind() {
        Kind::Raygun => {
            if has_energy(cx) {
                gun::primary(cx, cmd);
            }
        }
        Kind::ParticleCannon => {
            if cx.x().tf.charge_begin_time > 0.0 || !has_energy(cx) {
                return;
            }
            cx.x().tf.charged_shot = false;
            gun::primary(cx, cmd);
        }
        _ => manmelter_primary(cx, cmd),
    }
}

/// +attack2; true when the weapon has its own.
pub(super) fn secondary(cx: &mut Cx) -> bool {
    match cx.kind() {
        // The charged shot, from a full charge only.
        Kind::ParticleCannon => {
            if cx.x().clip < cx.x().stats.max_clip {
                cx.reload();
                return true;
            }
            let t = cx.now();
            if cx.x().next_primary_attack > t || cx.x().tf.charge_begin_time > 0.0 {
                return true;
            }
            if !cx.can_attack() {
                cx.x().tf.charge_begin_time = 0.0;
                return true;
            }
            let tf = &mut cx.x().tf;
            tf.charged_shot = true;
            tf.weapon_mode = tf::TF_WEAPON_PRIMARY_MODE;
            tf.charge_begin_time = t;
            cx.send_anim(act::VM_PRIMARYATTACK);
            cx.animate(PLAYERANIMEVENT_ATTACK_PRIMARY);
            cx.weapon_sound("special1");
            if let Some(p) = cx.w.tf_player_mut(cx.id) {
                p.cond.add(tf_cond::AIMING, PERMANENT_CONDITION, NO_ENTITY);
            }
            true
        }
        // Start the extinguishing charge.
        Kind::Manmelter => {
            let t = cx.now();
            if cx.x().next_secondary_attack > t {
                return true;
            }
            let x = cx.x();
            if x.tf.charge_begin_time == 0.0 {
                x.tf.charge_begin_time = t;
            }
            x.next_secondary_attack = t + 0.5;
            true
        }
        _ => false,
    }
}

/// What these do after the base's frame.
pub(super) fn after_frame(cx: &mut Cx, cmd: &UserCmd) {
    match cx.kind() {
        Kind::ParticleCannon => {
            let begin = cx.x().tf.charge_begin_time;
            if begin > 0.0 && cx.now() - begin >= PARTICLE_MAX_CHARGE_TIME {
                fire_charged(cx, cmd);
            }
        }
        Kind::Manmelter => {
            if cx.x().tf.charge_begin_time > 0.0 {
                if cmd.buttons & IN_ATTACK2 == 0 {
                    cx.x().tf.charge_begin_time = 0.0;
                } else {
                    charge_post_frame(cx);
                }
            }
        }
        _ => {}
    }
}

fn fire_charged(cx: &mut Cx, cmd: &UserCmd) {
    if !cx.alive() {
        return;
    }
    if let Some(p) = cx.w.tf_player_mut(cx.id) {
        p.cond.remove(tf_cond::AIMING);
    }
    gun::fire_projectile(cx, cmd);
    let delay = gun::fire_delay(cx);
    let t = cx.now();
    let x = cx.x();
    x.next_primary_attack = t + delay;
    x.reload_mode = TF_RELOAD_START;
    x.tf.charge_begin_time = 0.0;
}

fn manmelter_primary(cx: &mut Cx, cmd: &UserCmd) {
    if !cx.can_attack() {
        return;
    }
    let before = cx.x().last_fire_time;
    super::unlock::flare_primary(cx, cmd);
    // A shot spends a banked crit.
    if cx.x().last_fire_time != before
        && let Some(p) = cx.w.tf_player_mut(cx.id)
    {
        let left = p.unlock.revenge_crits - 1;
        effects::set_revenge_crits(p, left);
    }
}

/// ChargePostFrame: put out a burning teammate ahead, every 0.5 s.
fn charge_post_frame(cx: &mut Cx) {
    let t = cx.now();
    if t <= cx.x().tf.last_extinguish_time + MANMELTER_INTERVAL {
        return;
    }
    let id = cx.id;
    let team = cx.team();
    let Some(angles) = cx.player().map(|p| p.eye_angles) else { return };
    let eye = gun::eye_position(cx.w, id);
    let fwd = angle_vectors(angles).0;
    let end =
        Vec3::new(eye.x + fwd.x * MANMELTER_REACH, eye.y + fwd.y * MANMELTER_REACH, eye.z + fwd.z * MANMELTER_REACH);
    let mut tr = TraceResult::default();
    {
        let w = &*cx.w;
        let filter = EntityFilter { pass: Some(id), ..Default::default() };
        let hit = |other: i32, mask: u32| w.should_hit(&filter, other, mask);
        let h = Vec3::new(16.0, 16.0, 16.0);
        w.trace_hull(eye, end, Vec3::new(-16.0, -16.0, -16.0), h, MASK_SOLID, Some(&hit), &mut tr);
    }
    let target = tr.entity;
    let burning = cx.w.tf_player(target).is_some_and(|p| p.cond.has(tf_cond::BURNING));
    if !burning || cx.w.entity(target).is_none_or(|e| e.team != team) {
        return;
    }
    // Who lit them, before the fire goes.
    let burner = cx.w.tf_player(target).map(|p| p.burn_attacker).unwrap_or(NO_ENTITY);
    cx.w.emit_sound(SoundEvent { name: "TFPlayer.FlameOut".into(), entity: target, ..Default::default() });
    if let Some(p) = cx.w.tf_player_mut(target) {
        p.extinguish();
    }
    if let Some(p) = cx.w.tf_player_mut(id) {
        p.stats.bonus_points += 10.0;
    }
    cx.x().tf.last_extinguish_time = t;
    let enemy = cx.w.tf_player(burner).is_some() && cx.w.entity(burner).is_some_and(|e| e.team != team);
    if enemy {
        if let Some(p) = cx.w.tf_player_mut(id) {
            let crits = p.unlock.revenge_crits + 1;
            effects::set_revenge_crits(p, crits);
        }
        cx.weapon_sound("special1");
        if js::to_int32(cx.hook("extinguish_restores_health", 0.0)) > 0 {
            cx.w.take_health(id, 20.0, false);
        }
    }
}

/// Banked crits boost the Manmelter while it is out.
pub(super) fn deployed(cx: &mut Cx) {
    cx.x().tf.charge_begin_time = 0.0;
    if let Some(p) = cx.w.tf_player_mut(cx.id)
        && p.unlock.revenge_crits > 0
    {
        p.cond.add(tf_cond::CRITBOOSTED, PERMANENT_CONDITION, NO_ENTITY);
    }
}

pub(super) fn holster(cx: &mut Cx) {
    cx.x().tf.charge_begin_time = 0.0;
    let kind = cx.kind();
    if let Some(p) = cx.w.tf_player_mut(cx.id) {
        if kind == Kind::ParticleCannon {
            p.cond.remove(tf_cond::AIMING);
        }
        if kind == Kind::Manmelter && p.unlock.revenge_crits > 0 {
            p.cond.remove(tf_cond::CRITBOOSTED);
        }
    }
}

pub(super) fn refilled(cx: &mut Cx) {
    let tf = &mut cx.x().tf;
    tf.charge_begin_time = 0.0;
    tf.charged_shot = false;
}

/// The Manmelter's charge loop.
pub(super) fn loop_sound(x: &Weapon) -> &str {
    if x.tf.charge_begin_time > 0.0 { x.sound_name("double_shot").unwrap_or("") } else { "" }
}

/// Not while charging.
pub(super) fn can_holster(x: &Weapon, _: &Player) -> bool {
    x.tf.charge_begin_time <= 0.0
}
