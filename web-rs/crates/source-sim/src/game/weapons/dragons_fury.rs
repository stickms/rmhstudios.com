//! `sim/weapons/dragons-fury.ts`: a flame thrower that fires fireballs from a pressure meter.

use super::tf::{self, PLAYERANIMEVENT_ATTACK_PRIMARY, act};
use super::{Cx, flamethrower, gun};
use crate::Vec3;
use crate::constants::*;
use crate::events::{Recipients, SoundEvent};
use crate::game::data::flamethrower as ft;
use crate::game::projectiles::{self, Launch};
use crate::game::v::{angle_vectors, js};
use crate::types::UserCmd;
use source_formats::math::js as math;

const AIRBLAST_RECHARGE_PENALTY: f64 = 0.5;
pub(crate) const HIT_RECHARGE_BOOST: f64 = 1.5;
/// The launch speed before the ball sets its own.
const LAUNCH_SPEED: f64 = 600.0;
const AIM_DISTANCE: f64 = 500.0;

fn full(cx: &mut Cx) -> bool {
    cx.x().tf.pressure >= 100.0
}

/// UpdateItemChargeMeters for the primary slot.
pub(super) fn update_pressure(cx: &mut Cx) {
    if full(cx) {
        return;
    }
    let rate = cx.hook("item_meter_charge_rate", 0.0);
    if rate <= 0.0 || js::to_int32(cx.hook("item_meter_charge_type", 0.0)) == 0 {
        return;
    }
    let scale = cx.x().tf.recharge_scale;
    let x = cx.x();
    x.tf.pressure = js::min(100.0, x.tf.pressure + (TICK_INTERVAL * 100.0 * scale) / rate);
    if x.tf.pressure >= 100.0 {
        x.tf.recharge_scale = 1.0;
        let id = cx.id;
        cx.w.emit_sound(SoundEvent {
            name: "Weapon_DragonsFury.PressureBuildStop".into(),
            entity: id,
            ..Default::default()
        });
    }
}

/// The airblast first, then the fireball.
pub(super) fn item_post_frame(cx: &mut Cx, cmd: &UserCmd) {
    let mut fired = false;
    if cmd.buttons & IN_ATTACK2 != 0 && cx.can_attack() {
        secondary(cx, cmd);
        fired = true;
    }
    let t = cx.now();
    if !fired && cmd.buttons & IN_ATTACK != 0 && cx.x().next_primary_attack <= t {
        if cx.player().is_some_and(|p| p.mv.water_level == 3) {
            cx.weapon_sound("empty");
            cx.x().next_primary_attack = t + 0.2;
            return;
        }
        primary(cx, cmd);
        fired = true;
    }
    if !fired {
        tf::base_weapon_idle(cx, cmd);
    }
}

fn pressure_sound(cx: &mut Cx) {
    let id = cx.id;
    cx.w.emit_sound(SoundEvent { name: "Weapon_DragonsFury.PressureBuild".into(), entity: id, ..Default::default() });
}

fn primary(cx: &mut Cx, cmd: &UserCmd) {
    if !full(cx) || cx.reserve() <= 0.0 || !cx.can_attack() {
        return;
    }
    let t = cx.now();
    if let Some(p) = cx.w.tf_player_mut(cx.id) {
        super::spy::remove_invisibility(p, t);
    }
    cx.calc_crit(cmd);
    cx.send_anim(act::VM_PRIMARYATTACK);
    cx.animate(PLAYERANIMEVENT_ATTACK_PRIMARY);
    fire(cx);
    if js::to_int32(cx.hook("keep_disguise_on_attack", 0.0)) == 0 {
        gun::remove_disguise(cx);
    }
    gun::on_attack(cx);
    // The needle is the refire.
    cx.x().tf.pressure = 0.0;
    pressure_sound(cx);
}

fn fire(cx: &mut Cx) {
    let punch = cx.script().map_or(0.0, |s| s.primary.punch_angle);
    if let Some(p) = cx.w.tf_player_mut(cx.id) {
        p.mv.punch_angle.x -= punch;
    }
    let t = cx.now();
    cx.x().last_fire_time = t;
    let ammo = cx.x().stats.ammo_per_shot;
    cx.consume_ammo(ammo);
    let id = cx.id;
    let crit = cx.crit_boosted();
    let recipients = Recipients { not_to: (!cx.is_bot()).then_some(id), ..Default::default() };
    let name = if crit { "Weapon_DragonsFury.SingleCrit" } else { "Weapon_DragonsFury.Single" };
    cx.w.emit_sound(SoundEvent { name: name.into(), entity: id, recipients, ..Default::default() });
    if !cx.w.options.is_server {
        return;
    }
    let Some(angles) = cx.player().map(|p| p.eye_angles) else { return };
    let (fwd, right, up) = angle_vectors(angles);
    let eye = gun::eye_position(cx.w, id);
    let part = |e: f64, u: f64, r: f64, f: f64| e - u * 9.0 + r * 7.0 + f * 3.0;
    let src = Vec3::new(
        part(eye.x, up.x, right.x, fwd.x),
        part(eye.y, up.y, right.y, fwd.y),
        part(eye.z, up.z, right.z, fwd.z),
    );
    let v = Vec3::new(
        eye.x + fwd.x * AIM_DISTANCE - src.x,
        eye.y + fwd.y * AIM_DISTANCE - src.y,
        eye.z + fwd.z * AIM_DISTANCE - src.z,
    );
    let len = match math::hypot(&[v.x, v.y, v.z]) {
        0.0 => 1.0,
        l => l,
    };
    let velocity = Vec3::new(v.x / len * LAUNCH_SPEED, v.y / len * LAUNCH_SPEED, v.z / len * LAUNCH_SPEED);
    gun::muzzle_flash(cx);
    let launch = Launch {
        owner: id,
        slot: cx.slot,
        origin: src,
        angles,
        velocity,
        damage: 20.0,
        crit_type: if crit { 2 } else { 0 },
        ..Default::default()
    };
    projectiles::spawn(cx.w, cx.rules, "tf_projectile_balloffire", &launch);
}

/// The airblast, from full pressure only.
fn secondary(cx: &mut Cx, cmd: &UserCmd) {
    if !full(cx) {
        return;
    }
    let cost = (ft::AIRBLAST_COST * cx.hook("mult_airblast_cost", 1.0)).trunc();
    if cx.reserve() < cost {
        return;
    }
    let before = cx.x().next_secondary_attack;
    flamethrower::secondary(cx, cmd);
    if cx.x().next_secondary_attack == before {
        return;
    }
    cx.x().tf.recharge_scale = AIRBLAST_RECHARGE_PENALTY;
    cx.x().tf.pressure = 0.0;
    pressure_sound(cx);
}

pub(super) fn refilled(cx: &mut Cx) {
    flamethrower::refilled(cx);
    let tf = &mut cx.x().tf;
    tf.pressure = 100.0;
    tf.recharge_scale = 1.0;
}
