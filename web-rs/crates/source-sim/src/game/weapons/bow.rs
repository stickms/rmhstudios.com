//! `sim/weapons/bow.ts`: the Huntsman. (The Crusader's Crossbow is a gun that fires bolts.)

use super::tf::act;
use super::{Cx, Kind, gun, tf};
use crate::constants::*;
use crate::events::{Recipients, SoundEvent};
use crate::game::conditions::tf_cond;
use crate::game::player;
use crate::game::v::{js, remap_clamped};
use crate::game::weapon::TF_RELOAD_START;
use crate::game::world::World;
use crate::types::UserCmd;

/// Drawn longer than this the arrow flies wild.
const MAX_CHARGE_TIME: f64 = 5.0;
const BASE_DAMAGE: f64 = 50.0;
const MIN_SPEED: f64 = 1800.0;
const MAX_SPEED: f64 = 2600.0;
const MAX_GRAVITY: f64 = 0.5;
const MIN_GRAVITY: f64 = 0.1;
/// The over-held shot's spread, ± degrees.
const WILD_SPREAD: f64 = 6.0;

// The ITEM2 view-model activities.
const VM_CHARGE: i32 = 21;
const VM_IDLE_2: i32 = 22;
const VM_CHARGE_IDLE_3: i32 = 23;
const VM_DRAWN_DRYFIRE: i32 = 24;

/// What the crossbow and the Rescue Ranger fire at: the bow's ranges three quarters drawn.
pub(super) fn bolt_speed() -> f64 {
    remap_clamped(0.75, 0.0, 1.0, MIN_SPEED, MAX_SPEED)
}

pub(super) fn bolt_gravity() -> f64 {
    remap_clamped(0.75, 0.0, 1.0, MAX_GRAVITY, MIN_GRAVITY)
}

fn charge_max_time(cx: &mut Cx) -> f64 {
    let base = cx.script().map_or(0.0, |s| s.primary.time_fire_delay);
    let scale = cx.x().stats.fire_delay / if base == 0.0 { 1.0 } else { base };
    cx.hook("fast_reload", scale)
}

/// Seconds drawn, capped at 1.
fn current_charge(cx: &mut Cx) -> f64 {
    let t = cx.now();
    let begin = cx.x().tf.charge_begin_time;
    if begin == 0.0 { 0.0 } else { js::min(t - begin, 1.0) }
}

fn charge_fraction(cx: &mut Cx) -> f64 {
    let f = current_charge(cx) / charge_max_time(cx);
    js::min(1.0, js::max(0.0, f))
}

pub(super) fn damage(cx: &mut Cx) -> f64 {
    let base = cx.hook("mult_dmg", BASE_DAMAGE);
    base + cx.x().stats.damage * charge_fraction(cx)
}

pub(super) fn speed(cx: &mut Cx) -> f64 {
    let (charge, max) = (current_charge(cx), charge_max_time(cx));
    remap_clamped(charge, 0.0, max, MIN_SPEED, MAX_SPEED)
}

pub(super) fn gravity(cx: &mut Cx) -> f64 {
    let (charge, max) = (current_charge(cx), charge_max_time(cx));
    remap_clamped(charge, 0.0, max, MAX_GRAVITY, MIN_GRAVITY)
}

/// Held too long, the shot goes wild.
pub(super) fn adjust_angles(cx: &mut Cx, angles: &mut crate::Vec3) {
    if cx.now() - cx.x().tf.charge_begin_time < MAX_CHARGE_TIME {
        return;
    }
    angles.x += -WILD_SPREAD + cx.w.random.random_float(0.0, 1.0) * WILD_SPREAD * 2.0;
    angles.y += -WILD_SPREAD + cx.w.random.random_float(0.0, 1.0) * WILD_SPREAD * 2.0;
}

/// A teammate's flames (or a fireball) light a Sniper's drawn arrow, not while the last one is still leaving.
pub(crate) fn light_teammate_arrow(w: &mut World, id: i32) {
    let Some(p) = w.tf_player_mut(id) else { return };
    let Ok(slot) = usize::try_from(p.active_slot) else { return };
    let Some(x) = p.weapons.get_mut(slot).and_then(Option::as_mut).filter(|x| x.kind == Kind::Bow) else { return };
    if x.tf.vm_activity == act::VM_PRIMARYATTACK {
        return;
    }
    if !std::mem::replace(&mut x.tf.arrow_alight, true) {
        w.emit_sound(SoundEvent { name: "ArrowLight".into(), entity: id, ..Default::default() });
    }
}

/// LowerBow: no firing for a second, until both buttons are up.
pub(super) fn lower(cx: &mut Cx) {
    if current_charge(cx) == 0.0 {
        return;
    }
    cx.x().tf.charge_begin_time = 0.0;
    if let Some(p) = cx.w.tf_player_mut(cx.id) {
        p.cond.remove(tf_cond::AIMING);
    }
    let t = cx.now();
    let x = cx.x();
    x.next_primary_attack = t + 1.0;
    x.tf.no_fire = true;
    x.tf.wants_to_shoot = false;
    cx.send_anim(VM_DRAWN_DRYFIRE);
}

/// PrimaryAttack: nock and draw.
pub(super) fn primary(cx: &mut Cx) {
    let t = cx.now();
    let x = cx.x();
    if (x.clip <= 0.0 && x.clip != -1.0) || x.next_primary_attack > t || x.tf.no_fire {
        return;
    }
    if !cx.can_attack() {
        cx.x().tf.charge_begin_time = 0.0;
        return;
    }
    if cx.x().tf.charge_begin_time <= 0.0 {
        cx.x().tf.charge_begin_time = t;
        cx.send_anim(VM_CHARGE);
        let id = cx.id;
        let recipients = Recipients { not_to: (!cx.is_bot()).then_some(id), ..Default::default() };
        cx.w.emit_sound(SoundEvent {
            name: "Weapon_CompoundBow.SinglePull".into(),
            entity: id,
            recipients,
            ..Default::default()
        });
        if let Some(p) = cx.w.tf_player_mut(id) {
            p.cond.add(tf_cond::AIMING, crate::game::conditions::PERMANENT_CONDITION, crate::types::NO_ENTITY);
        }
    }
}

fn launch(cx: &mut Cx, cmd: &UserCmd) {
    cx.calc_crit(cmd);
    cx.send_anim(act::VM_PRIMARYATTACK);
    cx.animate(tf::PLAYERANIMEVENT_ATTACK_PRIMARY);
    cx.x().tf.wants_to_shoot = false;
    gun::fire_projectile(cx, cmd);
    let delay = gun::fire_delay(cx);
    let t = cx.now();
    let base = cx.script().map_or(0.0, |s| s.primary.time_fire_delay);
    let x = cx.x();
    x.next_primary_attack = t + delay;
    x.time_weapon_idle = x.next_primary_attack + 0.5 * (base / js::max(delay, 1e-6));
    x.tf.charge_begin_time = 0.0;
    x.tf.arrow_alight = false;
    x.reload_mode = TF_RELOAD_START;
    if let Some(p) = cx.w.tf_player_mut(cx.id) {
        p.cond.remove(tf_cond::AIMING);
    }
    gun::remove_disguise(cx);
}

pub(super) fn item_post_frame(cx: &mut Cx, cmd: &UserCmd) {
    if !cx.can_attack() {
        lower(cx);
    }
    // The fire animation nocks the next arrow once the refire time is up.
    let t = cx.now();
    if cx.x().clip <= 0.0 && cx.x().next_primary_attack <= t {
        if cx.reserve() > 0.0 {
            cx.x().clip = 1.0;
            let kind = cx.x().stats.ammo_type;
            if let Some(p) = cx.w.tf_player_mut(cx.id) {
                p.ammo[kind] -= 1;
            }
        } else if cx.player().is_some_and(|p| p.last_cmd.buttons == 0) || cx.x().next_primary_attack + 0.5 <= t {
            switch_away(cx);
            return;
        }
    }
    tf::tf_item_post_frame(cx, cmd);
    let x = cx.x();
    if x.tf.charge_begin_time > 0.0 && x.clip > 0.0 && cmd.buttons & IN_ATTACK == 0 && cx.released(cmd, IN_ATTACK) {
        launch(cx, cmd);
    }
    if cmd.buttons & (IN_ATTACK | IN_ATTACK2) == 0 {
        cx.x().tf.no_fire = false;
    }
}

/// SwitchToNextBestWeapon: no arrows left.
fn switch_away(cx: &mut Cx) {
    let own = cx.slot as i32;
    let Some(last) = cx.player().map(|p| p.last_slot) else { return };
    let has = usize::try_from(last).ok().is_some_and(|s| cx.player().is_some_and(|p| p.weapons[s].is_some()));
    if has && last != own && player::switch_to_slot(cx.w, cx.rules, cx.id, last) {
        return;
    }
    for i in 0..crate::game::weapon::WEAPON_SLOTS as i32 {
        if i != own && player::switch_to_slot(cx.w, cx.rules, cx.id, i) {
            return;
        }
    }
}

/// WeaponIdle: the released arrow, else the bow's idle.
pub(super) fn idle(cx: &mut Cx, cmd: &UserCmd) -> bool {
    let x = cx.x();
    if x.tf.charge_begin_time > 0.0 && x.clip > 0.0 && cx.released(cmd, IN_ATTACK) {
        cx.x().tf.wants_to_shoot = true;
    }
    if cx.x().tf.wants_to_shoot {
        launch(cx, cmd);
        return true;
    }
    let t = cx.now();
    if cx.x().time_weapon_idle > t {
        return true;
    }
    let begin = cx.x().tf.charge_begin_time;
    if begin > 0.0 {
        cx.send_anim(if t - begin >= MAX_CHARGE_TIME { VM_CHARGE_IDLE_3 } else { VM_IDLE_2 });
        let idle = cx.idle_time();
        cx.x().time_weapon_idle = t + idle;
        return true;
    }
    false
}

pub(super) fn holster(cx: &mut Cx) {
    if let Some(p) = cx.w.tf_player_mut(cx.id) {
        p.cond.remove(tf_cond::AIMING);
    }
    let tf = &mut cx.x().tf;
    tf.no_fire = false;
    tf.arrow_alight = false;
    tf.charge_begin_time = 0.0;
}

pub(super) fn owner_died(cx: &mut Cx) {
    let tf = &mut cx.x().tf;
    tf.charge_begin_time = 0.0;
    tf.arrow_alight = false;
}

pub(super) fn refilled(cx: &mut Cx) {
    let tf = &mut cx.x().tf;
    tf.arrow_alight = false;
    tf.no_fire = false;
    tf.wants_to_shoot = false;
    tf.charge_begin_time = 0.0;
}
