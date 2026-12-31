//! `sim/class-speeds.ts`: per-class movement numbers and TeamFortress_CalculateMaxSpeed.

use crate::constants::*;
use crate::game::v::js;
use crate::game::v::remap_clamped;

/// scripts/playerclasses/*.ctx "speed_max", indexed by ETFClass.
pub const CLASS_MAX_SPEED: [f64; 10] = [0.0, 400.0, 300.0, 240.0, 280.0, 320.0, 230.0, 300.0, 320.0, 300.0];
/// "health_max" (fall damage scales with it).
pub const CLASS_MAX_HEALTH: [f64; 10] = [0.0, 125.0, 125.0, 200.0, 175.0, 150.0, 300.0, 175.0, 125.0, 125.0];
/// g_TFClassViewVectors[class].z.
pub const CLASS_EYE_HEIGHT: [f64; 10] = [72.0, 65.0, 75.0, 68.0, 68.0, 75.0, 75.0, 68.0, 75.0, 68.0];

pub const VEC_VIEW_Z: f64 = 72.0;
pub const VEC_DEAD_VIEW_Z: f64 = 14.0;
/// 400 × 1.3: CTFGameMovement::ProcessMovement caps every player here.
pub const TF_MAX_SPEED: f64 = 400.0 * 1.3;
pub const TF_MAX_CHARGE_SPEED: f64 = 750.0;
pub const TF_WHIP_SPEED_INCREASE: f64 = 105.0;
pub const TF_SPY_MAX_CLOAKED_SPEED: f64 = 999.0;
pub const TF_FALL_DAMAGE_SAFE_SPEED: f64 = 650.0;

/// Classes in menu order.
pub const ALL_CLASSES: [i32; 9] = [
    TF_CLASS_SCOUT,
    TF_CLASS_SOLDIER,
    TF_CLASS_PYRO,
    TF_CLASS_DEMOMAN,
    TF_CLASS_HEAVYWEAPONS,
    TF_CLASS_ENGINEER,
    TF_CLASS_MEDIC,
    TF_CLASS_SNIPER,
    TF_CLASS_SPY,
];

fn valid_class(c: i32) -> bool {
    c > TF_CLASS_UNDEFINED && c < TF_CLASS_COUNT
}

fn class_value(table: &[f64; 10], class_index: i32, otherwise: f64) -> f64 {
    if valid_class(class_index) { table[class_index as usize] } else { otherwise }
}

pub fn class_max_speed(class_index: i32) -> f64 {
    class_value(&CLASS_MAX_SPEED, class_index, 0.0)
}

pub fn class_max_health(class_index: i32) -> f64 {
    class_value(&CLASS_MAX_HEALTH, class_index, 0.0)
}

pub fn class_eye_height(class_index: i32) -> f64 {
    class_value(&CLASS_EYE_HEIGHT, class_index, VEC_VIEW_Z)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum TeamWin {
    #[default]
    None,
    Winner,
    Loser,
}

/// What TeamFortress_CalculateMaxSpeed reads. `None` is the TypeScript's missing field.
#[derive(Clone, Copy, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct MaxSpeedInput {
    pub class_index: i32,
    pub is_observer: bool,
    pub observer_roaming: bool,
    /// CanPlayerMove() is false (a frozen restart or countdown).
    pub cannot_move: bool,
    /// The class disguised as (0 = not disguised).
    pub disguise_class: i32,
    pub stealthed: bool,
    pub aiming: bool,
    pub aiming_with_bow: bool,
    pub aiming_speed_mult: Option<f64>,
    pub speed_boost: bool,
    pub team_win: TeamWin,
    pub weapon_speed_mod: Option<f64>,
    pub sword_speed_mod: Option<f64>,
    pub shield_charging: bool,
    pub carrying_object: bool,
    pub loser_stunned: bool,
    pub stun_by_trigger: bool,
    pub move_speed_mult: Option<f64>,
    pub heal_target_max_speed: Option<f64>,
    pub active_weapon_speed_mult: Option<f64>,
    pub heavy_energy_buff: bool,
    pub baby_face_hype: Option<f64>,
}

pub fn calculate_max_speed(input: &MaxSpeedInput) -> f64 {
    let cls = input.class_index;
    if input.is_observer {
        return if input.observer_roaming { CLASS_MAX_SPEED[TF_CLASS_SCOUT as usize] } else { 0.0 };
    }
    // Never 0: other code reads 0 as "use the default speed".
    if !valid_class(cls) || input.cannot_move {
        return 1.0;
    }
    let default_speed = class_max_speed(cls);
    let mut speed = default_speed;
    let disguise = input.disguise_class;
    if disguise != 0 && !input.stealthed {
        speed = js::min(class_max_speed(disguise), speed);
    }
    if input.aiming {
        let mut aim_max = if cls == TF_CLASS_HEAVYWEAPONS {
            110.0
        } else if input.aiming_with_bow {
            160.0
        } else {
            80.0
        };
        aim_max *= input.aiming_speed_mult.unwrap_or(1.0);
        speed = js::min(speed, aim_max);
    }
    if input.speed_boost && speed > 0.0 {
        speed += js::min(speed * 0.4, TF_WHIP_SPEED_INCREASE);
    }
    if input.stealthed && speed > TF_SPY_MAX_CLOAKED_SPEED {
        speed = TF_SPY_MAX_CLOAKED_SPEED;
    }
    match input.team_win {
        TeamWin::Winner => speed *= 1.1,
        TeamWin::Loser => speed *= 0.9,
        TeamWin::None => {}
    }
    speed *= input.weapon_speed_mod.unwrap_or(1.0);
    if cls == TF_CLASS_DEMOMAN {
        speed *= input.sword_speed_mod.unwrap_or(1.0);
        if input.shield_charging {
            speed = TF_MAX_CHARGE_SPEED;
        }
    }
    if input.carrying_object {
        speed *= 0.9;
    }
    if input.loser_stunned {
        speed *= if input.stun_by_trigger { 0.75 } else { 0.5 };
    }
    speed *= input.move_speed_mult.unwrap_or(1.0);
    if cls == TF_CLASS_MEDIC
        && let Some(target) = input.heal_target_max_speed
    {
        speed = js::max(speed, target);
    }
    speed *= input.active_weapon_speed_mult.unwrap_or(1.0);
    if cls == TF_CLASS_HEAVYWEAPONS && input.heavy_energy_buff {
        speed = js::min(speed * 1.3, default_speed * 1.35);
    }
    if cls == TF_CLASS_SCOUT
        && let Some(hype) = input.baby_face_hype
    {
        speed *= remap_clamped(hype, 0.0, 100.0, 1.0, 1.45);
    }
    speed
}

/// CTFGameRules::FlPlayerFallDamage: 5 per 300 u/s, scaled by max health / 100 and a spread.
pub fn tf_fall_damage(fall_speed: f64, max_health: f64, spread: f64) -> f64 {
    if fall_speed <= TF_FALL_DAMAGE_SAFE_SPEED {
        return 0.0;
    }
    5.0 * (fall_speed / 300.0) * (max_health / 100.0) * spread
}
