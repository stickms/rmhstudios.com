//! `sim/damage-info.ts`: CTakeDamageInfo and the constants it is written in.

use crate::Vec3;
use crate::constants::*;
use crate::types::NO_ENTITY;

pub const DMG_GENERIC: u32 = 0;
pub const DMG_CRUSH: u32 = 1 << 0;
pub const DMG_BULLET: u32 = 1 << 1;
pub const DMG_SLASH: u32 = 1 << 2;
pub const DMG_BURN: u32 = 1 << 3;
pub const DMG_VEHICLE: u32 = 1 << 4;
pub const DMG_FALL: u32 = 1 << 5;
pub const DMG_BLAST: u32 = 1 << 6;
pub const DMG_CLUB: u32 = 1 << 7;
pub const DMG_SHOCK: u32 = 1 << 8;
pub const DMG_SONIC: u32 = 1 << 9;
pub const DMG_ENERGYBEAM: u32 = 1 << 10;
pub const DMG_PREVENT_PHYSICS_FORCE: u32 = 1 << 11;
pub const DMG_NEVERGIB: u32 = 1 << 12;
pub const DMG_ALWAYSGIB: u32 = 1 << 13;
pub const DMG_DROWN: u32 = 1 << 14;
pub const DMG_PARALYZE: u32 = 1 << 15;
pub const DMG_NERVEGAS: u32 = 1 << 16;
pub const DMG_POISON: u32 = 1 << 17;
pub const DMG_RADIATION: u32 = 1 << 18;
pub const DMG_DROWNRECOVER: u32 = 1 << 19;
pub const DMG_ACID: u32 = 1 << 20;
pub const DMG_SLOWBURN: u32 = 1 << 21;
pub const DMG_REMOVENORAGDOLL: u32 = 1 << 22;
pub const DMG_PHYSGUN: u32 = 1 << 23;
pub const DMG_PLASMA: u32 = 1 << 24;
pub const DMG_AIRBOAT: u32 = 1 << 25;
pub const DMG_DISSOLVE: u32 = 1 << 26;
pub const DMG_BLAST_SURFACE: u32 = 1 << 27;
pub const DMG_DIRECT: u32 = 1 << 28;
pub const DMG_BUCKSHOT: u32 = 1 << 29;
pub const DMG_USE_HITLOCATIONS: u32 = DMG_AIRBOAT;
pub const DMG_HALF_FALLOFF: u32 = DMG_RADIATION;
pub const DMG_CRITICAL: u32 = DMG_ACID;
pub const DMG_RADIUS_MAX: u32 = DMG_ENERGYBEAM;
pub const DMG_IGNITE: u32 = DMG_PLASMA;
pub const DMG_USEDISTANCEMOD: u32 = DMG_SLOWBURN;
pub const DMG_NOCLOSEDISTANCEMOD: u32 = DMG_POISON;
pub const DMG_MELEE: u32 = DMG_BLAST_SURFACE;
pub const DMG_DONT_COUNT_DAMAGE_TOWARDS_CRIT_RATE: u32 = DMG_DISSOLVE;
pub const DMG_IGNORE_MAXHEALTH: u32 = DMG_BULLET;
pub const MASK_RADIUS_DAMAGE: u32 = CONTENTS_SOLID | CONTENTS_MOVEABLE | CONTENTS_WINDOW | CONTENTS_GRATE;
pub const TF_DMG_CUSTOM_NONE: i32 = 0;
pub const TF_DMG_CUSTOM_HEADSHOT: i32 = 1;
pub const TF_DMG_CUSTOM_BACKSTAB: i32 = 2;
pub const TF_DMG_CUSTOM_BURNING: i32 = 3;
pub const TF_DMG_WRENCH_FIX: i32 = 4;
pub const TF_DMG_CUSTOM_MINIGUN: i32 = 5;
pub const TF_DMG_CUSTOM_SUICIDE: i32 = 6;
pub const TF_DMG_CUSTOM_BURNING_FLARE: i32 = 8;
pub const TF_DMG_CUSTOM_TELEFRAG: i32 = 16;
pub const TF_DMG_CUSTOM_BURNING_ARROW: i32 = 17;
pub const TF_DMG_CUSTOM_DECAPITATION: i32 = 20;
pub const TF_DMG_CUSTOM_TAUNTATK_GRENADE: i32 = 21;
pub const TF_DMG_CUSTOM_BASEBALL: i32 = 22;
pub const TF_DMG_CUSTOM_CHARGE_IMPACT: i32 = 23;
pub const TF_DMG_CUSTOM_ROCKET_DIRECTHIT: i32 = 28;
pub const TF_DMG_CUSTOM_PLAYER_SENTRY: i32 = 30;
pub const TF_DMG_CUSTOM_STANDARD_STICKY: i32 = 31;
pub const TF_DMG_CUSTOM_CARRIED_BUILDING: i32 = 36;
pub const TF_DMG_CUSTOM_TRIGGER_HURT: i32 = 40;
pub const TF_DMG_CUSTOM_FLARE_EXPLOSION: i32 = 44;
pub const TF_DMG_CUSTOM_HEADSHOT_DECAPITATION: i32 = 51;
pub const TF_DMG_CUSTOM_BLEEDING: i32 = 34;
pub const TF_DMG_CUSTOM_PLASMA_CHARGED: i32 = 47;
pub const TF_DMG_CUSTOM_CLEAVER_CRIT: i32 = 55;
pub const TF_DMG_CUSTOM_AXTINGUISHER_BOOSTED: i32 = 83;
pub const TF_DEATH_FEIGN_DEATH: u32 = 0x20;

pub const CRIT_NONE: i32 = 0;
pub const CRIT_MINI: i32 = 1;
pub const CRIT_FULL: i32 = 2;
pub const TF_DAMAGE_CRIT_MULTIPLIER: f64 = 3.0;
pub const TF_DAMAGE_MINICRIT_MULTIPLIER: f64 = 1.35;
pub const TF_DAMAGE_RANGE: f64 = 0.5;
pub const TF_DAMAGE_OPTIMAL_DISTANCE: f64 = 512.0;
pub const SENTRY_MAX_RANGE: f64 = 1100.0;
pub const DAMAGE_FORCE_SCALE_SELF: f64 = 9.0;
pub const TF_DAMAGEFORCESCALE_OTHER: f64 = 6.0;
pub const TF_DAMAGEFORCESCALE_SELF_SOLDIER_RJ: f64 = 10.0;
pub const TF_DAMAGEFORCESCALE_SELF_SOLDIER_BADRJ: f64 = 5.0;
pub const TF_DAMAGEFORCESCALE_PYRO_JUMP: f64 = 8.5;
pub const TF_DAMAGESCALE_SELF_SOLDIER: f64 = 0.6;
pub const TF_SELF_GRENADE_DAMAGE_SCALE: f64 = 0.75;

/// ETFWeaponType ids the damage rules switch on.
pub mod tf_weapon {
    pub const NONE: i32 = 0;
    pub const BAT: i32 = 1;
    pub const BOTTLE: i32 = 3;
    pub const FIREAXE: i32 = 4;
    pub const CLUB: i32 = 5;
    pub const KNIFE: i32 = 7;
    pub const FISTS: i32 = 8;
    pub const SHOVEL: i32 = 9;
    pub const WRENCH: i32 = 10;
    pub const BONESAW: i32 = 11;
    pub const SHOTGUN_PRIMARY: i32 = 12;
    pub const SHOTGUN_SOLDIER: i32 = 13;
    pub const SHOTGUN_HWG: i32 = 14;
    pub const SHOTGUN_PYRO: i32 = 15;
    pub const SCATTERGUN: i32 = 16;
    pub const SNIPERRIFLE: i32 = 17;
    pub const MINIGUN: i32 = 18;
    pub const SMG: i32 = 19;
    pub const SYRINGEGUN_MEDIC: i32 = 20;
    pub const ROCKETLAUNCHER: i32 = 22;
    pub const GRENADELAUNCHER: i32 = 23;
    pub const PIPEBOMBLAUNCHER: i32 = 24;
    pub const FLAMETHROWER: i32 = 25;
    pub const PISTOL: i32 = 41;
    pub const PISTOL_SCOUT: i32 = 42;
    pub const REVOLVER: i32 = 43;
    pub const PDA_ENGINEER_BUILD: i32 = 46;
    pub const PDA_ENGINEER_DESTROY: i32 = 47;
    pub const PDA_SPY: i32 = 48;
    pub const BUILDER: i32 = 49;
    pub const MEDIGUN: i32 = 50;
    pub const SENTRY_BULLET: i32 = 54;
    pub const SENTRY_ROCKET: i32 = 55;
    pub const DISPENSER: i32 = 56;
    pub const INVIS: i32 = 57;
    pub const FLAREGUN: i32 = 58;
    pub const COMPOUND_BOW: i32 = 61;
    pub const SWORD: i32 = 64;
    pub const ROCKETLAUNCHER_DIRECTHIT: i32 = 65;
    pub const STICKBOMB: i32 = 74;
    pub const SODA_POPPER: i32 = 76;
    pub const SNIPERRIFLE_DECAP: i32 = 77;
    pub const PARTICLE_CANNON: i32 = 79;
    pub const PEP_BRAWLER_BLASTER: i32 = 85;
    pub const CANNON: i32 = 91;
    pub const SNIPERRIFLE_CLASSIC: i32 = 99;
}

pub fn is_headshot(custom: i32) -> bool {
    custom == TF_DMG_CUSTOM_HEADSHOT || custom == TF_DMG_CUSTOM_HEADSHOT_DECAPITATION
}

pub fn is_sniper_rifle_id(id: i32) -> bool {
    matches!(id, tf_weapon::SNIPERRIFLE | tf_weapon::SNIPERRIFLE_DECAP | tf_weapon::SNIPERRIFLE_CLASSIC)
}

/// CTakeDamageInfo.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DamageInfo {
    pub attacker: i32,
    pub inflictor: i32,
    pub weapon_id: i32,
    pub weapon_def_index: i32,
    pub kill_icon: String,
    pub damage: f64,
    pub base_damage: f64,
    pub damage_for_force: f64,
    pub max_damage: f64,
    pub damage_type: u32,
    pub custom_kill: i32,
    pub crit_type: i32,
    pub position: Vec3,
    pub force: Vec3,
    pub reported_position: Vec3,
    pub damaged_other_players: i32,
    pub damage_bonus: f64,
    pub direct_hit_entity: i32,
    pub hit_group: i32,
    pub afterburn: f64,
}

impl Default for DamageInfo {
    fn default() -> Self {
        Self {
            attacker: NO_ENTITY,
            inflictor: NO_ENTITY,
            weapon_id: 0,
            weapon_def_index: -1,
            kill_icon: String::new(),
            damage: 0.0,
            base_damage: 0.0,
            damage_for_force: 0.0,
            max_damage: 0.0,
            damage_type: 0,
            custom_kill: 0,
            crit_type: CRIT_NONE,
            position: Vec3::ZERO,
            force: Vec3::ZERO,
            reported_position: Vec3::ZERO,
            damaged_other_players: 0,
            damage_bonus: 0.0,
            direct_hit_entity: NO_ENTITY,
            hit_group: 0,
            afterburn: 0.0,
        }
    }
}
