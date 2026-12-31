//! `constants.ts`: what Half-Life 2 (hl2_player.cpp, shareddefs.h) and Portal (public behaviour) set.

use source_formats::math::{Vec3, vec3};
use source_sim::game::movement::MoveParams;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpGame {
    Hl2,
    Portal,
}

impl SpGame {
    pub fn id(self) -> &'static str {
        match self {
            SpGame::Hl2 => "hl2",
            SpGame::Portal => "portal",
        }
    }

    pub fn from_id(id: &str) -> Option<SpGame> {
        [SpGame::Hl2, SpGame::Portal].into_iter().find(|g| g.id() == id)
    }
}

pub const SP_GRAVITY: f64 = 600.0;
/// CGameMovement::CheckJumpButton with g_bMovementOptimizations: "approx. 21 units".
pub const HL2_JUMP_IMPULSE: f64 = 160.0;
pub const GAMEMOVEMENT_JUMP_HEIGHT: f64 = 21.0;
pub const HL2_WALK_SPEED: f64 = 150.0;
pub const HL2_NORM_SPEED: f64 = 190.0;
pub const HL2_SPRINT_SPEED: f64 = 320.0;
/// Portal has no sprint.
pub const PORTAL_NORM_SPEED: f64 = 175.0;
pub const PORTAL_WALK_SPEED: f64 = 150.0;

pub const PLAYER_FATAL_FALL_SPEED: f64 = 922.5;
pub const PLAYER_MAX_SAFE_FALL_SPEED: f64 = 526.5;
pub const PLAYER_MIN_BOUNCE_SPEED: f64 = 173.0;
pub const PLAYER_FALL_PUNCH_THRESHOLD: f64 = 303.0;
/// Damage per unit/s past the safe speed (CSingleplayRules::FlPlayerFallDamage).
pub const DAMAGE_FOR_FALL_SPEED: f64 = 100.0 / (PLAYER_FATAL_FALL_SPEED - PLAYER_MAX_SAFE_FALL_SPEED);

pub const HL2_VIEW_Z: f64 = 64.0;
pub const HL2_HULL_MIN: Vec3 = vec3(-16.0, -16.0, 0.0);
pub const HL2_HULL_MAX: Vec3 = vec3(16.0, 16.0, 72.0);
pub const HL2_DUCK_HULL_MIN: Vec3 = vec3(-16.0, -16.0, 0.0);
pub const HL2_DUCK_HULL_MAX: Vec3 = vec3(16.0, 16.0, 36.0);
pub const HL2_DUCK_VIEW_Z: f64 = 28.0;
pub const HL2_DEAD_VIEW_Z: f64 = 14.0;

pub const HL2_MOVE_PARAMS: MoveParams = MoveParams {
    gravity: SP_GRAVITY,
    sv_friction: 4.0,
    sv_stopspeed: 100.0,
    sv_accelerate: 10.0,
    sv_airaccelerate: 10.0,
    sv_maxvelocity: 3500.0,
    sv_stepsize: 18.0,
    max_speed_cap: 320.0,
    jump_impulse: HL2_JUMP_IMPULSE,
    hull_min: HL2_HULL_MIN,
    hull_max: HL2_HULL_MAX,
    duck_hull_min: HL2_DUCK_HULL_MIN,
    duck_hull_max: HL2_DUCK_HULL_MAX,
    duck_view_z: HL2_DUCK_VIEW_Z,
    view_z: Some(HL2_VIEW_Z),
    time_to_duck: 0.4,
    time_to_unduck: 0.2,
    max_safe_fall_speed: PLAYER_MAX_SAFE_FALL_SPEED,
    min_bounce_speed: PLAYER_MIN_BOUNCE_SPEED,
    fall_punch_threshold: PLAYER_FALL_PUNCH_THRESHOLD,
    water_jump_forward: 24.0,
    water_jump_up: 256.0,
    tf_rules: false,
    hl2_jump_boost: true,
    duck_speed_fraction: None,
    bunny_jump_max_speed_factor: None,
};

/// Half-Life 2's without the forward jump boost.
pub const PORTAL_MOVE_PARAMS: MoveParams = MoveParams { hl2_jump_boost: false, ..HL2_MOVE_PARAMS };

/// Suit power drains and recharges by the second.
pub const SUITPOWER_CHARGE_RATE: f64 = 12.5;
pub const SUIT_SPRINT_DRAIN: f64 = 12.5;
pub const SUIT_FLASHLIGHT_DRAIN: f64 = 2.222;
pub const SUITPOWER_BEGIN_RECHARGE_DELAY: f64 = 0.5;
pub const SUIT_SPRINT_MIN_POWER: f64 = 10.0;

/// The heaviest object a hand lifts, kg. Portal's cube weighs 40.
pub const PLAYER_MAX_LIFT_MASS: f64 = 35.0;
pub const PORTAL_MAX_LIFT_MASS: f64 = 85.0;
pub const PLAYER_THROW_FORCE: f64 = 1000.0;
pub const PLAYER_USE_RANGE: f64 = 80.0;

pub const DMG_GENERIC: u32 = 0;
pub const DMG_CRUSH: u32 = 1 << 0;
pub const DMG_BULLET: u32 = 1 << 1;
pub const DMG_SLASH: u32 = 1 << 2;
pub const DMG_BURN: u32 = 1 << 3;
pub const DMG_FALL: u32 = 1 << 5;
pub const DMG_BLAST: u32 = 1 << 6;
pub const DMG_CLUB: u32 = 1 << 7;
pub const DMG_SHOCK: u32 = 1 << 8;
pub const DMG_DROWN: u32 = 1 << 14;
pub const DMG_RADIATION: u32 = 1 << 18;
pub const DMG_DISSOLVE: u32 = 1 << 20;

/// Slot 1, as a listen server's first client.
pub const PLAYER_ENTITY_ID: i32 = 1;
