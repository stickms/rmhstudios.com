//! `movement.ts`: Counter-Strike's movement on the shared `player_move`: its convars and hulls, and what the player's
//! speed is made of each tick (the weapon, walking, tagging, stamina).

use crate::constants::*;
use source_sim::game::movement::{
    MoveParams, PLAYER_FALL_PUNCH_THRESHOLD, PLAYER_MAX_SAFE_FALL_SPEED, PLAYER_MIN_BOUNCE_SPEED,
};
use source_sim::game::v::{Vec3, js, vec3};

pub const HULL_MIN: Vec3 = vec3(-16.0, -16.0, 0.0);
pub const HULL_MAX: Vec3 = vec3(16.0, 16.0, 72.0);
pub const DUCK_HULL_MIN: Vec3 = vec3(-16.0, -16.0, 0.0);
pub const DUCK_HULL_MAX: Vec3 = vec3(16.0, 16.0, 54.0);

pub const CS_MOVE_PARAMS: MoveParams = MoveParams {
    gravity: CS_SV_GRAVITY,
    sv_friction: CS_SV_FRICTION,
    sv_stopspeed: CS_SV_STOPSPEED,
    sv_accelerate: CS_SV_ACCELERATE,
    sv_airaccelerate: CS_SV_AIRACCELERATE,
    sv_maxvelocity: CS_SV_MAXVELOCITY,
    sv_stepsize: CS_SV_STEPSIZE,
    max_speed_cap: CS_SV_MAXSPEED,
    jump_impulse: CS_JUMP_IMPULSE,
    hull_min: HULL_MIN,
    hull_max: HULL_MAX,
    duck_hull_min: DUCK_HULL_MIN,
    duck_hull_max: DUCK_HULL_MAX,
    duck_view_z: CS_DUCK_VIEW_Z,
    view_z: Some(CS_VIEW_Z),
    time_to_duck: 0.2,
    time_to_unduck: 0.2,
    max_safe_fall_speed: PLAYER_MAX_SAFE_FALL_SPEED,
    min_bounce_speed: PLAYER_MIN_BOUNCE_SPEED,
    fall_punch_threshold: PLAYER_FALL_PUNCH_THRESHOLD,
    water_jump_forward: 24.0,
    water_jump_up: 256.0,
    tf_rules: false,
    hl2_jump_boost: false,
    duck_speed_fraction: Some(CS_DUCK_SPEED_FRACTION),
    bunny_jump_max_speed_factor: Some(CS_BUNNYJUMP_MAX_SPEED_FACTOR),
};

/// The penalty is a percentage off speed and jump.
pub fn stamina_scale(stamina: f64) -> f64 {
    js::max(0.0, (100.0 - stamina) / 100.0)
}

pub fn stamina_after_jump(stamina: f64, impulse: f64) -> f64 {
    js::min(SV_STAMINAMAX, stamina + SV_STAMINAJUMPCOST * impulse)
}

pub fn stamina_after_land(stamina: f64, fall_speed: f64) -> f64 {
    js::min(SV_STAMINAMAX, stamina + SV_STAMINALANDCOST * js::max(0.0, fall_speed))
}

pub fn stamina_recover(stamina: f64, dt: f64) -> f64 {
    js::max(0.0, stamina - SV_STAMINARECOVERYRATE * dt)
}

/// Crouching is the movement's own share.
pub fn max_speed(weapon_speed: f64, walking: bool, velocity_modifier: f64, stamina: f64) -> f64 {
    let mut s = js::min(weapon_speed, CS_SV_MAXSPEED);
    if walking {
        s *= CS_WALK_SPEED_FRACTION;
    }
    s *= js::max(0.0, js::min(1.0, velocity_modifier));
    s *= stamina_scale(stamina);
    s
}

pub fn fall_damage(fall_speed: f64) -> f64 {
    if fall_speed <= PLAYER_MAX_SAFE_FALL_SPEED {
        return 0.0;
    }
    (fall_speed - PLAYER_MAX_SAFE_FALL_SPEED) * (100.0 / (PLAYER_FATAL_FALL_SPEED - PLAYER_MAX_SAFE_FALL_SPEED))
}
