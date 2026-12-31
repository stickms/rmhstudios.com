//! `sim/damage-push.ts`: DamageForce and ApplyPushFromDamage, the knockback of a hit and blast jumping.
//! The player is described by [`PushVictim`] and the answer says what to change.

use super::conditions::{Conditions, tf_cond};
use super::damage_info::*;
use crate::Vec3;
use crate::constants::*;

pub const TF_PLAYER_STICKY_JUMPED: u32 = 0x01;
pub const TF_PLAYER_ROCKET_JUMPED: u32 = 0x02;
/// Knocked into the air by an enemy's blast.
pub const TF_PLAYER_ENEMY_BLASTED_ME: u32 = 0x04;

const HULL_DUCK_Z: f64 = VEC_DUCK_HULL_MAX.z - VEC_DUCK_HULL_MIN.z;

/// Knockback speed from damage and hull size, capped at 1000.
pub fn damage_force(size: Vec3, damage: f64, scale: f64) -> f64 {
    let force = damage * ((48.0 * 48.0 * 82.0) / (size.x * size.y * size.z)) * scale;
    if force > 1000.0 { 1000.0 } else { force }
}

#[derive(Clone, Copy, Debug)]
pub struct PushVictim<'a> {
    pub id: i32,
    pub player_class: i32,
    pub origin: Vec3,
    pub mins: Vec3,
    pub maxs: Vec3,
    /// FL_* of the movement state.
    pub flags: u32,
    pub cond: &'a Conditions,
    /// The `damage_force_reduction` item attribute (1 without one).
    pub force_reduction: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Push {
    /// The velocity impulse (ApplyAbsVelocityImpulse).
    pub force: Vec3,
    /// The blast jump to set.
    pub rocket_jumped: bool,
    /// `move.air_ducked = 0`.
    pub reset_air_ducked: bool,
    /// `takenBlastDamageSinceLastMovement`.
    pub taken_blast: bool,
}

/// `dir` points from the victim toward the inflictor (normalized); the push goes the other way.
/// `sentry` is the inflictor's origin when it is a building. `None`: no push at all.
pub fn push_from_damage(victim: &PushVictim, info: &DamageInfo, dir: Vec3, sentry: Option<Vec3>) -> Option<Push> {
    let mut out = Push::default();
    let mut size =
        Vec3::new(victim.maxs.x - victim.mins.x, victim.maxs.y - victim.mins.y, victim.maxs.z - victim.mins.z);
    let towards = |f: f64| Vec3::new(dir.x * f, dir.y * f, dir.z * f);
    if info.attacker == victim.id {
        if size.z == HULL_DUCK_Z {
            size.z = 55.0; // ducking raises self blast force
        }
        let dmg = if info.damage_for_force != 0.0 { info.damage_for_force } else { info.damage };
        if victim.player_class == TF_CLASS_SOLDIER {
            if info.damage_type & DMG_BLAST != 0 {
                let scale = if victim.flags & FL_ONGROUND != 0 {
                    TF_DAMAGEFORCESCALE_SELF_SOLDIER_BADRJ
                } else {
                    TF_DAMAGEFORCESCALE_SELF_SOLDIER_RJ
                };
                out.force = towards(-damage_force(size, dmg, scale));
                out.rocket_jumped = true;
                out.reset_air_ducked = true;
            }
        } else {
            let scale = if victim.player_class == TF_CLASS_PYRO && info.custom_kill == TF_DMG_CUSTOM_FLARE_EXPLOSION {
                TF_DAMAGEFORCESCALE_PYRO_JUMP
            } else {
                DAMAGE_FORCE_SCALE_SELF
            };
            out.force = towards(-damage_force(size, dmg, scale));
            out.reset_air_ducked = true;
        }
    } else {
        if victim.cond.has(tf_cond::INVULNERABLE_HIDE_UNLESS_DAMAGED) {
            return None;
        }
        match sentry {
            Some(origin) if info.damage_type & DMG_BULLET != 0 => {
                // Sentry guns push harder; halved beyond their range.
                let mut mult = 16.0;
                let d = origin - victim.origin;
                if d.x * d.x + d.y * d.y + d.z * d.z > SENTRY_MAX_RANGE * SENTRY_MAX_RANGE {
                    mult *= 0.5;
                }
                out.force = towards(-damage_force(size, info.damage, mult));
            }
            _ => {
                out.force = towards(-damage_force(size, info.damage, TF_DAMAGEFORCESCALE_OTHER));
                if info.weapon_id == tf_weapon::COMPOUND_BOW {
                    out.force.z = 0.0;
                }
                if victim.player_class == TF_CLASS_HEAVYWEAPONS {
                    out.force.x *= 0.5;
                    out.force.y *= 0.5;
                    out.force.z *= 0.5;
                }
            }
        }
    }
    if info.attacker != victim.id {
        let reduce = victim.force_reduction;
        if reduce != 1.0 {
            out.force = Vec3::new(out.force.x * reduce, out.force.y * reduce, out.force.z * reduce);
        }
        out.taken_blast = info.damage_type & DMG_BLAST != 0;
    }
    Some(out)
}
