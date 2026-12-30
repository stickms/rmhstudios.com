//! The engine's and the game's constants (core/constants.ts, and HITGROUP_* of core/types.ts).

use source_formats::math::{Vec3, vec3};

/// Server tick: TF2 runs at 66.67 Hz (interval_per_tick 0.015).
pub const TICK_INTERVAL: f64 = 0.015;
/// Player entity ids are 1…MAX_PLAYERS.
pub const MAX_PLAYERS: usize = 32;
pub const TICK_RATE: f64 = 1.0 / TICK_INTERVAL;
/// Metres per Source unit (1 unit = 1 inch), shared with the loadout viewer.
pub const SOURCE_UNIT_METRES: f64 = 0.01905;
pub const SV_GRAVITY: f64 = 800.0;
pub const SV_FRICTION: f64 = 4.0;
pub const SV_STOPSPEED: f64 = 100.0;
pub const SV_ACCELERATE: f64 = 10.0;
pub const SV_AIRACCELERATE: f64 = 10.0;
pub const SV_WATERACCELERATE: f64 = 10.0;
pub const SV_WATERFRICTION: f64 = 1.0;
pub const SV_MAXVELOCITY: f64 = 3500.0;
pub const SV_STEPSIZE: f64 = 18.0;
pub const SV_BOUNCE: f64 = 0.0;
pub const SV_BACKSPEED: f64 = 0.6;
pub const VEC_HULL_MIN: Vec3 = vec3(-24.0, -24.0, 0.0);
pub const VEC_HULL_MAX: Vec3 = vec3(24.0, 24.0, 82.0);
pub const VEC_DUCK_HULL_MIN: Vec3 = vec3(-24.0, -24.0, 0.0);
pub const VEC_DUCK_HULL_MAX: Vec3 = vec3(24.0, 24.0, 62.0);
pub const VEC_DUCK_VIEW_Z: f64 = 45.0;
pub const VEC_OBS_HULL_MIN: Vec3 = vec3(-10.0, -10.0, -10.0);
pub const VEC_OBS_HULL_MAX: Vec3 = vec3(10.0, 10.0, 10.0);
pub const TF_PLAYER_MAX_SAFE_FALL_SPEED: f64 = 650.0;
pub const TEAM_UNASSIGNED: i32 = 0;
pub const TEAM_SPECTATOR: i32 = 1;
pub const TF_TEAM_RED: i32 = 2;
pub const TF_TEAM_BLUE: i32 = 3;
pub const TF_CLASS_UNDEFINED: i32 = 0;
pub const TF_CLASS_SCOUT: i32 = 1;
pub const TF_CLASS_SNIPER: i32 = 2;
pub const TF_CLASS_SOLDIER: i32 = 3;
pub const TF_CLASS_DEMOMAN: i32 = 4;
pub const TF_CLASS_MEDIC: i32 = 5;
pub const TF_CLASS_HEAVYWEAPONS: i32 = 6;
pub const TF_CLASS_PYRO: i32 = 7;
pub const TF_CLASS_SPY: i32 = 8;
pub const TF_CLASS_ENGINEER: i32 = 9;
pub const TF_CLASS_COUNT: i32 = 10;
pub const IN_ATTACK: u32 = 1 << 0;
pub const IN_JUMP: u32 = 1 << 1;
pub const IN_DUCK: u32 = 1 << 2;
pub const IN_FORWARD: u32 = 1 << 3;
pub const IN_BACK: u32 = 1 << 4;
pub const IN_USE: u32 = 1 << 5;
pub const IN_MOVELEFT: u32 = 1 << 9;
pub const IN_MOVERIGHT: u32 = 1 << 10;
pub const IN_ATTACK2: u32 = 1 << 11;
pub const IN_RELOAD: u32 = 1 << 13;
pub const IN_SCORE: u32 = 1 << 16;
pub const IN_SPEED: u32 = 1 << 17;
/// +attack3 (special attack, e.g. the Medic's call / Hype).
pub const IN_ATTACK3: u32 = 1 << 25;
pub const CONTENTS_EMPTY: u32 = 0;
pub const CONTENTS_SOLID: u32 = 0x1;
pub const CONTENTS_WINDOW: u32 = 0x2;
pub const CONTENTS_AUX: u32 = 0x4;
pub const CONTENTS_GRATE: u32 = 0x8;
pub const CONTENTS_SLIME: u32 = 0x10;
pub const CONTENTS_WATER: u32 = 0x20;
pub const CONTENTS_BLOCKLOS: u32 = 0x40;
pub const CONTENTS_OPAQUE: u32 = 0x80;
/// TF2 uses TEAM1/TEAM2 as "blocks RED" / "blocks BLUE" (respawn room visualizers).
pub const CONTENTS_TEAM1: u32 = 0x800;
pub const CONTENTS_TEAM2: u32 = 0x1000;
pub const CONTENTS_REDTEAM: u32 = CONTENTS_TEAM1;
pub const CONTENTS_BLUETEAM: u32 = CONTENTS_TEAM2;
pub const CONTENTS_IGNORE_NODRAW_OPAQUE: u32 = 0x2000;
pub const CONTENTS_MOVEABLE: u32 = 0x4000;
pub const CONTENTS_AREAPORTAL: u32 = 0x8000;
pub const CONTENTS_PLAYERCLIP: u32 = 0x10000;
pub const CONTENTS_MONSTERCLIP: u32 = 0x20000;
pub const CONTENTS_ORIGIN: u32 = 0x1000000;
pub const CONTENTS_MONSTER: u32 = 0x2000000;
pub const CONTENTS_DEBRIS: u32 = 0x4000000;
pub const CONTENTS_DETAIL: u32 = 0x8000000;
pub const CONTENTS_TRANSLUCENT: u32 = 0x10000000;
pub const CONTENTS_LADDER: u32 = 0x20000000;
pub const CONTENTS_HITBOX: u32 = 0x40000000;
pub const MASK_ALL: u32 = 0xffff_ffff;
pub const MASK_SOLID: u32 = CONTENTS_SOLID | CONTENTS_MOVEABLE | CONTENTS_WINDOW | CONTENTS_MONSTER | CONTENTS_GRATE;
pub const MASK_PLAYERSOLID: u32 = MASK_SOLID | CONTENTS_PLAYERCLIP;
pub const MASK_NPCSOLID: u32 = MASK_SOLID | CONTENTS_MONSTERCLIP;
pub const MASK_WATER: u32 = CONTENTS_WATER | CONTENTS_MOVEABLE | CONTENTS_SLIME;
pub const MASK_OPAQUE: u32 = CONTENTS_SOLID | CONTENTS_MOVEABLE | CONTENTS_OPAQUE;
pub const MASK_VISIBLE: u32 = MASK_OPAQUE | CONTENTS_IGNORE_NODRAW_OPAQUE;
pub const MASK_BLOCKLOS: u32 = CONTENTS_SOLID | CONTENTS_MOVEABLE | CONTENTS_BLOCKLOS;
pub const MASK_SHOT: u32 =
    CONTENTS_SOLID | CONTENTS_MOVEABLE | CONTENTS_MONSTER | CONTENTS_WINDOW | CONTENTS_DEBRIS | CONTENTS_HITBOX;
pub const MASK_SHOT_HULL: u32 =
    CONTENTS_SOLID | CONTENTS_MOVEABLE | CONTENTS_MONSTER | CONTENTS_WINDOW | CONTENTS_DEBRIS | CONTENTS_GRATE;
pub const MASK_SOLID_BRUSHONLY: u32 = CONTENTS_SOLID | CONTENTS_MOVEABLE | CONTENTS_WINDOW | CONTENTS_GRATE;
pub const MASK_PLAYERSOLID_BRUSHONLY: u32 = MASK_SOLID_BRUSHONLY | CONTENTS_PLAYERCLIP;
pub const SURF_LIGHT: u32 = 0x0001;
pub const SURF_SKY2D: u32 = 0x0002;
pub const SURF_SKY: u32 = 0x0004;
pub const SURF_WARP: u32 = 0x0008;
pub const SURF_TRANS: u32 = 0x0010;
pub const SURF_TRIGGER: u32 = 0x0040;
pub const SURF_NODRAW: u32 = 0x0080;
pub const SURF_HINT: u32 = 0x0100;
pub const SURF_SKIP: u32 = 0x0200;
pub const SURF_NOLIGHT: u32 = 0x0400;
pub const SURF_BUMPLIGHT: u32 = 0x0800;
pub const SURF_HITBOX: u32 = 0x8000;
pub const FL_ONGROUND: u32 = 1 << 0;
pub const FL_DUCKING: u32 = 1 << 1;
pub const FL_WATERJUMP: u32 = 1 << 2;
pub const FL_FROZEN: u32 = 1 << 5;
pub const FL_INWATER: u32 = 1 << 9;
pub const FL_GODMODE: u32 = 1 << 15;
pub const FL_NOTARGET: u32 = 1 << 16;
/// Water levels (const.h WL_*).
pub const WL_NOTINWATER: i32 = 0;
pub const WL_FEET: i32 = 1;
pub const WL_WAIST: i32 = 2;
pub const WL_EYES: i32 = 3;
/// Movement types used by the simulation (subset of MoveType_t).
pub const MOVETYPE_NONE: i32 = 0;
pub const MOVETYPE_WALK: i32 = 2;
pub const MOVETYPE_FLY: i32 = 4;
pub const MOVETYPE_FLYGRAVITY: i32 = 5;
pub const MOVETYPE_NOCLIP: i32 = 8;
pub const MOVETYPE_OBSERVER: i32 = 10;

// --- Hit groups (shareddefs.h) ----------------------------------------------
pub const HITGROUP_GENERIC: i32 = 0;
pub const HITGROUP_HEAD: i32 = 1;
pub const HITGROUP_CHEST: i32 = 2;
pub const HITGROUP_STOMACH: i32 = 3;
pub const HITGROUP_LEFTARM: i32 = 4;
pub const HITGROUP_RIGHTARM: i32 = 5;
pub const HITGROUP_LEFTLEG: i32 = 6;
pub const HITGROUP_RIGHTLEG: i32 = 7;

pub const CLASS_NAMES: [&str; 10] =
    ["", "scout", "sniper", "soldier", "demoman", "medic", "heavy", "pyro", "spy", "engineer"];
/// The class menu's order (keys 1 to 9).
pub const CLASS_MENU_ORDER: [usize; 9] = [1, 3, 7, 4, 6, 9, 5, 2, 8];

pub fn time_to_ticks(t: f64) -> i32 {
    (0.5 + t / TICK_INTERVAL).floor() as i32
}
pub fn ticks_to_time(ticks: i32) -> f64 {
    ticks as f64 * TICK_INTERVAL
}
pub fn enemy_team(team: i32) -> i32 {
    match team {
        TF_TEAM_RED => TF_TEAM_BLUE,
        TF_TEAM_BLUE => TF_TEAM_RED,
        _ => team,
    }
}
