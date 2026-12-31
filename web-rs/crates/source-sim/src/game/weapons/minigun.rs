//! `sim/weapons/minigun.ts` (CTFMinigun): wind up, fire or spin, run dry, wind down.

use super::super::conditions::{PERMANENT_CONDITION, tf_cond};
use super::super::data::minigun;
use super::super::v::{js, remap_clamped};
use super::Cx;
use super::gun;
use super::tf::*;
use crate::constants::{IN_ATTACK, IN_ATTACK2};
use crate::events::CHAN_WEAPON;
use crate::types::{NO_ENTITY, UserCmd};

pub const AC_STATE_IDLE: i32 = 0;
const AC_STATE_STARTFIRING: i32 = 1;
const AC_STATE_FIRING: i32 = 2;
const AC_STATE_SPINNING: i32 = 3;
const AC_STATE_DRYFIRE: i32 = 4;
/// Spun-up timers advance this far at a time; idle this long after a shot.
const MINIGUN_STATE_INTERVAL: f64 = 0.1;
const MINIGUN_FIRE_IDLE: f64 = 0.2;
const MINIGUN_WINDDOWN_IDLE: f64 = 2.0;
const MINIGUN_IDLE_REPEAT: f64 = 12.5;
const ACT_PREFIRE: i32 = 15;
const ACT_POSTFIRE: i32 = 16;
const ACT_SECONDARY: i32 = 4;
const PLAYERANIMEVENT_ATTACK_PRE: i32 = 23;
const PLAYERANIMEVENT_ATTACK_POST: i32 = 24;

/// How long the barrel has been up to speed.
pub fn spin_time(cx: &mut Cx) -> f64 {
    let t = cx.now();
    let x = cx.x();
    let since = |from: f64| if from >= 0.0 { t - from } else { 0.0 };
    js::max(since(x.tf.started_wind_up_at) - minigun::SPIN_UP_TIME, since(x.tf.started_firing_at))
}

pub fn damage(cx: &mut Cx, base: f64) -> f64 {
    let spin = spin_time(cx);
    if spin >= minigun::PENALTY_PERIOD {
        return base;
    }
    base * remap_clamped(spin, minigun::DAMAGE_RAMP_START, minigun::PENALTY_PERIOD, minigun::MIN_DAMAGE_SCALE, 1.0)
}

pub fn spread(cx: &mut Cx, base: f64) -> f64 {
    let spin = spin_time(cx);
    if spin >= minigun::PENALTY_PERIOD {
        return base;
    }
    base * remap_clamped(spin, 0.0, minigun::PENALTY_PERIOD, minigun::MAX_SPREAD_SCALE, 1.0)
}

/// Both buttons run this: primary fires, secondary only spins.
pub fn shared_attack(cx: &mut Cx, cmd: &UserCmd) {
    let t = cx.now();
    if !cx.can_attack() {
        idle(cx, cmd);
        return;
    }
    if cmd.buttons & IN_ATTACK != 0 {
        cx.x().tf.weapon_mode = TF_WEAPON_PRIMARY_MODE;
    } else if cmd.buttons & IN_ATTACK2 != 0 {
        cx.x().tf.weapon_mode = TF_WEAPON_SECONDARY_MODE;
    }
    let secondary = cx.x().tf.weapon_mode == TF_WEAPON_SECONDARY_MODE;
    match cx.x().tf.weapon_state {
        AC_STATE_STARTFIRING => {
            let x = cx.x();
            if x.next_primary_attack <= t {
                x.tf.weapon_state = if secondary { AC_STATE_SPINNING } else { AC_STATE_FIRING };
                hold(cx);
            }
        }
        AC_STATE_FIRING => {
            if secondary {
                cx.x().tf.weapon_state = AC_STATE_SPINNING;
            }
            if cx.x().tf.weapon_state == AC_STATE_SPINNING {
                hold(cx);
            } else if cx.reserve() <= 0.0 {
                cx.x().tf.weapon_state = AC_STATE_DRYFIRE;
            } else {
                let x = cx.x();
                if x.tf.started_firing_at < 0.0 {
                    x.tf.started_firing_at = t;
                }
                gun::primary(cx, cmd);
                let x = cx.x();
                x.tf.crit_shot = x.tf.current_attack_is_crit;
                cx.animate(PLAYERANIMEVENT_ATTACK_PRIMARY);
                cx.x().time_weapon_idle = t + MINIGUN_FIRE_IDLE;
            }
        }
        AC_STATE_DRYFIRE => {
            let loaded = cx.reserve() > 0.0;
            let x = cx.x();
            x.tf.started_firing_at = -1.0;
            x.tf.started_wind_up_at = -1.0;
            if loaded {
                x.tf.weapon_state = AC_STATE_FIRING;
            } else if secondary {
                x.tf.weapon_state = AC_STATE_SPINNING;
            }
            cx.send_anim(ACT_SECONDARY);
        }
        AC_STATE_SPINNING => {
            let loaded = cx.reserve() > 0.0;
            let x = cx.x();
            x.tf.started_firing_at = -1.0;
            if !secondary {
                x.tf.weapon_state = if loaded { AC_STATE_FIRING } else { AC_STATE_DRYFIRE };
            }
            cx.send_anim(ACT_SECONDARY);
        }
        _ => {
            wind_up(cx);
            let spin = js::max(cx.hook("mult_minigun_spinup_time", minigun::SPIN_UP_TIME), 0.00001);
            let x = cx.x();
            x.next_primary_attack = t + spin;
            x.next_secondary_attack = t + spin;
            x.time_weapon_idle = t + spin;
            x.tf.started_firing_at = -1.0;
            cx.animate(PLAYERANIMEVENT_ATTACK_PRE);
        }
    }
}

fn hold(cx: &mut Cx) {
    let next = cx.now() + MINIGUN_STATE_INTERVAL;
    let x = cx.x();
    x.next_secondary_attack = next;
    x.next_primary_attack = next;
    x.time_weapon_idle = next;
}

fn wind_up(cx: &mut Cx) {
    let t = cx.now();
    cx.send_anim(ACT_PREFIRE);
    cx.x().tf.weapon_state = AC_STATE_STARTFIRING;
    if let Some(p) = cx.w.tf_player_mut(cx.id) {
        p.cond.add(tf_cond::AIMING, PERMANENT_CONDITION, NO_ENTITY);
    }
    let x = cx.x();
    if x.tf.started_wind_up_at == -1.0 {
        x.tf.started_wind_up_at = t;
    }
}

fn wind_down(cx: &mut Cx) {
    let t = cx.now();
    cx.send_anim(ACT_POSTFIRE);
    cx.x().tf.weapon_state = AC_STATE_IDLE;
    stop_aiming(cx);
    let x = cx.x();
    x.time_weapon_idle = t + MINIGUN_WINDDOWN_IDLE;
    x.tf.started_wind_up_at = -1.0;
    x.tf.started_firing_at = -1.0;
}

fn stop_aiming(cx: &mut Cx) {
    if let Some(p) = cx.w.tf_player_mut(cx.id) {
        p.cond.remove(tf_cond::AIMING);
    }
}

pub fn idle(cx: &mut Cx, cmd: &UserCmd) {
    let t = cx.now();
    if t < cx.x().time_weapon_idle {
        return;
    }
    if cx.x().tf.weapon_state != AC_STATE_IDLE {
        cx.animate(PLAYERANIMEVENT_ATTACK_POST);
        wind_down(cx);
        return;
    }
    base_weapon_idle(cx, cmd);
    cx.x().time_weapon_idle = t + MINIGUN_IDLE_REPEAT;
}

pub fn fire_on_empty(cx: &mut Cx) {
    let x = cx.x();
    if x.tf.weapon_state == AC_STATE_FIRING || x.tf.weapon_state == AC_STATE_SPINNING {
        x.tf.weapon_state = AC_STATE_DRYFIRE;
        cx.send_anim(ACT_SECONDARY);
        let x = cx.x();
        if x.tf.weapon_mode == TF_WEAPON_SECONDARY_MODE {
            x.tf.weapon_state = AC_STATE_SPINNING;
        }
    }
}

pub fn holster(cx: &mut Cx) {
    if cx.x().tf.weapon_state > AC_STATE_IDLE {
        wind_down(cx);
    }
    update_sound(cx);
}

fn reset(cx: &mut Cx) {
    let x = cx.x();
    x.tf.weapon_state = AC_STATE_IDLE;
    x.tf.started_firing_at = -1.0;
    x.tf.started_wind_up_at = -1.0;
}

pub fn owner_died(cx: &mut Cx) {
    reset(cx);
    update_sound(cx);
}

pub fn refilled(cx: &mut Cx) {
    stop_aiming(cx);
    reset(cx);
}

/// The category whose loop the state plays on its owner.
pub fn loop_category(state: i32, crit: bool) -> &'static str {
    match state {
        AC_STATE_FIRING if crit => "burst",
        AC_STATE_FIRING => "double_shot",
        AC_STATE_SPINNING => "special3",
        AC_STATE_DRYFIRE => "empty",
        _ => "",
    }
}

/// Plays the one-shot sounds of a change of state; loops are replicated on the player.
pub fn update_sound(cx: &mut Cx) {
    let x = cx.x();
    let prev = x.tf.sound_cur;
    let want = match x.tf.weapon_state {
        AC_STATE_IDLE if prev.is_empty() => "",
        AC_STATE_IDLE => "special2",
        AC_STATE_STARTFIRING => "special1",
        state => loop_category(state, x.tf.crit_shot),
    };
    if want == prev {
        return;
    }
    x.tf.sound_cur = want;
    let is_loop = |c: &str| matches!(c, "double_shot" | "burst" | "special3" | "empty");
    if !prev.is_empty()
        && !is_loop(prev)
        && let Some(name) = cx.x().sound_name(prev)
    {
        cx.stop_sound_on(name, CHAN_WEAPON);
    }
    if !want.is_empty() && !is_loop(want) {
        cx.weapon_sound(want);
    }
}
