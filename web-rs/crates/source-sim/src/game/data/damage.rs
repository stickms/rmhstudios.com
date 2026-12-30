//! The formulas of `data/damage.ts`, `classes.ts` and `buildings.ts`.

use super::{building, crit, damage_spread, fall_damage as fall, health_regen, knockback, overheal, radius_damage};
use crate::Vec3;
use crate::game::damage_info::*;
use crate::game::v::js;

pub fn simple_spline(x: f64) -> f64 {
    let x2 = x * x;
    3.0 * x2 - 2.0 * x2 * x
}

pub fn simple_spline_remap_val_clamped(val: f64, a: f64, b: f64, c: f64, d: f64) -> f64 {
    if a == b {
        return if val >= b { d } else { c };
    }
    let t = js::min(1.0, js::max(0.0, (val - a) / (b - a)));
    c + (d - c) * simple_spline(t)
}

pub fn remap_val_clamped(val: f64, a: f64, b: f64, c: f64, d: f64) -> f64 {
    if a == b {
        return if val >= b { d } else { c };
    }
    let t = js::min(1.0, js::max(0.0, (val - a) / (b - a)));
    c + (d - c) * t
}

/// The crit chance multiplier from recent damage: quantised to a byte, then 1 to 4.
pub fn crit_chance_multiplier(recent_damage: f64) -> f64 {
    let byte = remap_val_clamped(recent_damage, 0.0, crit::crit_mod::DAMAGE, 0.0, 255.0).floor();
    remap_val_clamped(byte, 0.0, 255.0, 1.0, 4.0)
}

/// Chance per check (once a second) that a rapid-fire weapon starts a 2 s crit burst.
pub fn rapid_fire_crit_start_chance(crit_mult: f64) -> f64 {
    let total = js::min(0.99, js::max(0.01, crit::CHANCE_RAPID * crit_mult));
    let non_crit_duration = crit::RAPID_DURATION / total - crit::RAPID_DURATION;
    1.0 / non_crit_duration
}

#[derive(Clone, Copy, Debug)]
pub struct DistanceModInput {
    pub damage: f64,
    pub distance: f64,
    pub damage_type: u32,
    /// ETFWeaponType of the attacking weapon, −1 for none.
    pub weapon_id: i32,
    /// CRIT_NONE, CRIT_MINI or CRIT_FULL.
    pub crit: i32,
    /// Sniper rifles and sentries have their own; 512 otherwise.
    pub optimal_distance: Option<f64>,
    pub random01: Option<f64>,
}

/// Final damage of one hit of a player on another: ramp-up, fall-off, and crits.
pub fn apply_distance_and_crit(input: &DistanceModInput) -> f64 {
    let (damage_type, weapon_id) = (input.damage_type, input.weapon_id);
    let mut damage = input.damage;
    let is_crit = input.crit == CRIT_FULL;
    let short_range_increase = !is_crit;
    let long_range_decrease = input.crit == CRIT_NONE;
    let mut random_damage = input.damage * damage_spread::RANGE;
    let spread = damage_spread::RANDOM_SPREAD;
    let mut min = 0.5 - spread;
    let mut max = 0.5 + spread;
    // DMG_USEDISTANCEMOD and DMG_NOCLOSEDISTANCEMOD are TF's names for these bits.
    if damage_type & DMG_USEDISTANCEMOD != 0 {
        let optimal = input.optimal_distance.unwrap_or(damage_spread::OPTIMAL_DISTANCE);
        let distance = js::max(1.0, input.distance);
        let mut centre = remap_val_clamped(distance / optimal, 0.0, 2.0, 1.0, 0.0);
        if (centre > 0.5 && short_range_increase) || centre <= 0.5 {
            if damage_type & DMG_NOCLOSEDISTANCEMOD != 0 && centre > 0.5 {
                centre = 0.5 + ((centre - 0.5) / 0.5) * (damage_spread::NO_CLOSE_CENTRE_MAX - 0.5);
            }
            min = js::max(0.0, centre - spread);
            max = js::min(1.0, centre + spread);
        }
    }
    let roll =
        if damage_spread::DISABLE_SPREAD { min + spread } else { min + (max - min) * input.random01.unwrap_or(0.5) };
    use crate::game::damage_info::tf_weapon as w;
    match weapon_id {
        w::ROCKETLAUNCHER | w::ROCKETLAUNCHER_DIRECTHIT | w::PARTICLE_CANNON => {
            if roll > 0.5 {
                random_damage *= damage_spread::ROCKET_RAMP_UP_MULT;
            }
        }
        w::PIPEBOMBLAUNCHER | w::GRENADELAUNCHER | w::CANNON | w::STICKBOMB => {
            if damage_type & DMG_NOCLOSEDISTANCEMOD == 0 {
                random_damage *= damage_spread::GRENADE_RANGE_MULT;
            }
        }
        w::SCATTERGUN | w::SODA_POPPER | w::PEP_BRAWLER_BLASTER => {
            if roll > 0.5 {
                random_damage *= damage_spread::SCATTERGUN_RAMP_UP_MULT;
            }
        }
        _ => {}
    }
    let variance = simple_spline_remap_val_clamped(roll, 0.0, 1.0, -random_damage, random_damage);
    if (short_range_increase && variance > 0.0) || long_range_decrease {
        damage += variance;
    }
    if input.crit == CRIT_MINI {
        damage += (crit::MINI_CRIT_MULTIPLIER - 1.0) * damage;
    } else if is_crit {
        damage += (crit::MULTIPLIER - 1.0) * damage;
    }
    damage
}

/// Blast damage at `distance`: linear from full at the centre to damage × falloff at the radius.
pub fn radius_damage_at(damage: f64, radius: f64, distance: f64, damage_type: u32) -> f64 {
    let falloff = if damage_type & DMG_RADIUS_MAX != 0 {
        0.0
    } else if damage_type & DMG_HALF_FALLOFF != 0 {
        radius_damage::HALF_FALLOFF
    } else if radius != 0.0 {
        damage / radius
    } else {
        1.0
    };
    remap_val_clamped(distance, 0.0, radius, damage, damage * falloff)
}

/// Push speed from damage and hull size, capped.
pub fn table_damage_force(size: Vec3, damage: f64, scale: f64) -> f64 {
    let force = damage * ((48.0 * 48.0 * 82.0) / (size.x * size.y * size.z)) * scale;
    js::min(force, knockback::MAX_FORCE)
}

/// Fall damage for a landing at `fall_speed`; `random01` picks within the 0.8 to 1.2 spread.
pub fn table_fall_damage(fall_speed: f64, max_health: f64, random01: f64) -> f64 {
    if fall_speed <= fall::MAX_SAFE_SPEED {
        return 0.0;
    }
    let spread = fall::RANDOM_MIN + (fall::RANDOM_MAX - fall::RANDOM_MIN) * random01;
    fall::PER_SPEED * fall_speed * (max_health / 100.0) * spread
}

/// Medic regeneration per tick.
pub fn medic_regen_per_tick(time_since_damage: f64, healing_hurt_patient: bool) -> f64 {
    let t = js::min(
        1.0,
        js::max(
            0.0,
            (time_since_damage - health_regen::MEDIC_RAMP_START)
                / (health_regen::MEDIC_RAMP_END - health_regen::MEDIC_RAMP_START),
        ),
    );
    let scale = 1.0 + (health_regen::MEDIC_RAMP_MAX_MULT - 1.0) * t;
    let bonus = if healing_hurt_patient { health_regen::MEDIC_HEALING_BONUS } else { 0.0 };
    (health_regen::MEDIC_AMOUNT + bonus) * scale
}

/// The most overheal a max health takes.
pub fn max_buffed_health(max_health: f64) -> f64 {
    ((max_health * overheal::MAX_MULT) / overheal::ROUND_TO).floor() * overheal::ROUND_TO
}

/// A building's health at a level. The power is at most 1.2², so a product.
pub fn building_max_health(base_health: f64, level: i32) -> f64 {
    if level <= 1 {
        return base_health;
    }
    let mut mult = 1.0;
    for _ in 1..level {
        mult *= building::LEVEL_HEALTH_MULT;
    }
    (base_health * mult).trunc()
}
