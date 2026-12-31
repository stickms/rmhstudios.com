//! `combat.ts`: damage and accuracy as pure functions: hit groups, armour, range, inaccuracy and spread, recoil, and
//! shooting through walls.

use crate::constants::*;
use crate::data::{Inaccuracy, RecoilParams, RecoilTable, WeaponInfo};
use crate::math;
use crate::tables::TABLES;
use source_sim::constants::*;
use source_sim::game::v::js;
use source_sim::random::UniformRandomStream;
use std::f64::consts::PI;

// ── Hit groups and armour ────────────────────────────────────────────────

pub fn hit_group_multiplier(group: i32) -> f64 {
    match group {
        HITGROUP_HEAD => 4.0,
        HITGROUP_STOMACH => 1.25,
        HITGROUP_LEFTLEG | HITGROUP_RIGHTLEG => 0.75,
        _ => 1.0,
    }
}

/// The head only with a helmet, the legs never.
pub fn armor_covers(group: i32, helmet: bool) -> bool {
    match group {
        HITGROUP_LEFTLEG | HITGROUP_RIGHTLEG => false,
        HITGROUP_HEAD => helmet,
        _ => true,
    }
}

/// What a hit takes of health, and of the armour.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ArmorResult {
    pub health: f64,
    pub armor: f64,
}

/// `damage` is already scaled by the hit group. When it costs more armour than is left, the armour is used up and the
/// rest reaches health.
pub fn apply_armor(damage: f64, group: i32, armor: f64, helmet: bool, armor_ratio: f64) -> ArmorResult {
    if armor <= 0.0 || !armor_covers(group, helmet) {
        return ArmorResult { health: damage, armor: 0.0 };
    }
    let mut health = damage * armor_ratio * ARMOR_RATIO_SCALE;
    let mut lost = (damage - health) * ARMOR_BONUS;
    if lost > armor {
        lost = armor;
        health = damage - lost / ARMOR_BONUS;
    }
    ArmorResult { health: js::max(0.0, health), armor: js::max(0.0, lost) }
}

pub fn range_damage(damage: f64, range_modifier: f64, distance: f64) -> f64 {
    damage * math::pow(range_modifier, distance / RANGE_FALLOFF_UNIT)
}

// ── Inaccuracy ───────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AccuracyState {
    pub on_ground: bool,
    pub ducked: bool,
    /// Over the ground, units a second.
    pub speed: f64,
    pub weapon_speed: f64,
    pub zoomed: bool,
    /// What firing and landing left (thousandths of a radian).
    pub penalty: f64,
}

pub fn inaccuracy_table(info: &WeaponInfo, zoomed: bool) -> &Inaccuracy {
    if zoomed && info.zoom_levels > 0 { &info.inaccuracy_alt } else { &info.inaccuracy }
}

/// Thousandths of a radian, before the spread.
pub fn inaccuracy(info: &WeaponInfo, s: &AccuracyState) -> f64 {
    let t = inaccuracy_table(info, s.zoomed);
    let mut v = if s.ducked { t.crouch } else { t.stand };
    if !s.on_ground {
        v += t.jump;
    } else if s.weapon_speed > 0.0 {
        let lo = s.weapon_speed * MOVE_INACCURACY_START;
        let hi = s.weapon_speed * MOVE_INACCURACY_FULL;
        let f = if s.speed <= lo {
            0.0
        } else if s.speed >= hi {
            1.0
        } else {
            (s.speed - lo) / (hi - lo)
        };
        v += t.moving * f;
    }
    v + s.penalty
}

/// The penalty goes down to a tenth over the weapon's recovery time.
pub fn recover_penalty(penalty: f64, info: &WeaponInfo, ducked: bool, dt: f64) -> f64 {
    let t = js::max(0.01, if ducked { info.recovery_crouch } else { info.recovery_stand });
    let out = penalty * math::exp((-dt * std::f64::consts::LN_10) / t);
    if out < 1e-4 { 0.0 } else { out }
}

/// The most pellets a shot has.
pub const MAX_PELLETS: usize = 16;

/// Each pellet's offset from the aim, in radians right and up: one draw for the whole shot's inaccuracy and one for
/// each pellet's spread.
pub fn shot_offsets(
    stream: &mut UniformRandomStream,
    inaccuracy: f64,
    spread: f64,
    pellets: usize,
) -> [[f64; 2]; MAX_PELLETS] {
    const TWO_PI: f64 = PI * 2.0;
    let mut out = [[0.0; 2]; MAX_PELLETS];
    let r1 = stream.random_float(0.0, 1.0);
    let a1 = stream.random_float(0.0, TWO_PI);
    let ix = js::cos(a1) * r1 * inaccuracy;
    let iy = js::sin(a1) * r1 * inaccuracy;
    for o in out.iter_mut().take(pellets) {
        let r2 = stream.random_float(0.0, 1.0);
        let a2 = stream.random_float(0.0, TWO_PI);
        *o = [(ix + js::cos(a2) * r2 * spread) * INACCURACY_UNIT, (iy + js::sin(a2) * r2 * spread) * INACCURACY_UNIT];
    }
    out
}

// ── Recoil ───────────────────────────────────────────────────────────────

/// A weapon's spray pattern: a seeded walk inside the angle's variance, whose first shots climb nearly straight.
pub fn build_recoil_table(seed: f64, p: &RecoilParams) -> RecoilTable {
    let mut out = [0.0f32; RECOIL_TABLE_SIZE * 2];
    let mut rng = UniformRandomStream::new(js::to_int32(seed));
    let mut a = p.angle;
    for i in 0..RECOIL_TABLE_SIZE {
        let freedom = js::min(1.0, i as f64 / 5.0);
        a += rng.random_float(-p.angle_variance, p.angle_variance) * 0.35 * freedom;
        let lo = p.angle - p.angle_variance;
        let hi = p.angle + p.angle_variance;
        if a < lo {
            a = lo + (lo - a) * 0.5;
        }
        if a > hi {
            a = hi - (a - hi) * 0.5;
        }
        let m = p.magnitude + rng.random_float(-p.magnitude_variance, p.magnitude_variance);
        out[i * 2] = a as f32;
        out[i * 2 + 1] = js::max(0.0, m) as f32;
    }
    out
}

pub fn recoil_table(info: &WeaponInfo, zoomed: bool) -> &RecoilTable {
    &info.recoil_tables[usize::from(zoomed && info.zoom_levels > 0)]
}

/// The aim punch (degrees: `x` pitch, `y` yaw) and its velocity.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AimPunch {
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
}

impl AimPunch {
    /// One shot's kick, by its place in the spray.
    pub fn kick(&mut self, table: &RecoilTable, recoil_index: f64) {
        let i = (js::max(0.0, recoil_index.floor()) as usize % RECOIL_TABLE_SIZE) * 2;
        let a = (f64::from(table[i]) * PI) / 180.0;
        let m = f64::from(table[i + 1]) * RECOIL_MAGNITUDE_UNIT;
        // Up is negative pitch; a positive angle drifts right, which is negative yaw.
        self.vx -= js::cos(a) * m;
        self.vy -= js::sin(a) * m;
    }

    pub fn decay(&mut self, dt: f64) {
        self.x += self.vx * dt;
        self.y += self.vy * dt;
        let vd = math::exp(-WEAPON_RECOIL_VEL_DECAY * dt);
        self.vx *= vd;
        self.vy *= vd;
        let len = js::hypot(&[self.x, self.y]);
        if len > 0.0 {
            let next = js::max(0.0, len * math::exp(-WEAPON_RECOIL_DECAY_EXP * dt) - WEAPON_RECOIL_DECAY_LIN * dt);
            let s = next / len;
            self.x *= s;
            self.y *= s;
        }
        if self.vx.abs() < 1e-4 && self.vy.abs() < 1e-4 {
            self.vx = 0.0;
            self.vy = 0.0;
        }
    }
}

// ── Through walls ────────────────────────────────────────────────────────

/// By words in the material's name: a map's manifest does not say what its surfaces are.
pub fn material_penetration(material: &str) -> f64 {
    let lower = material.to_ascii_lowercase();
    TABLES
        .material_penetration
        .iter()
        .find(|(words, _)| words.iter().any(|w| lower.contains(w.as_str())))
        .map_or(DEFAULT_PENETRATION_MODIFIER, |m| m.1)
}

/// How many surfaces a bullet may pass.
pub fn max_penetrations(power: f64) -> i32 {
    js::max(0.0, (power * 2.0).floor()) as i32
}

/// How deep a bullet goes, in units.
pub fn penetration_depth(power: f64, material: &str) -> f64 {
    PENETRATION_DEPTH_PER_POWER * power * material_penetration(material)
}

/// 0 when it cannot get through.
pub fn damage_after_penetration(damage: f64, thickness: f64, depth: f64) -> f64 {
    if depth <= 0.0 || thickness > depth {
        return 0.0;
    }
    damage * PENETRATION_DAMAGE_KEEP * (1.0 - thickness / depth)
}
