//! `sim/movement-types.ts`: the state `player_move` advances, and what it asks of the game.

use super::TF_MOVE_PARAMS;
use super::class_speeds::{class_eye_height, class_max_speed};
use crate::collision::{CollisionWorld, TraceFilter};
use crate::constants::{FL_ONGROUND, MOVETYPE_WALK, TEAM_UNASSIGNED, TF_CLASS_UNDEFINED, WL_NOTINWATER};
use crate::game::v::{Vec3, ZERO};
use crate::types::{NO_ENTITY, TraceResult};

// TF_COND_* bits that movement reads.
/// A material name; `None` is the TypeScript's `''`.
pub type SurfaceName = Option<std::sync::Arc<str>>;

pub const MOVE_COND_SHIELD_CHARGE: u32 = 1 << 0;
pub const MOVE_COND_CONTROL_STUNNED: u32 = 1 << 1;
pub const MOVE_COND_LOSER_STUNNED: u32 = 1 << 2;
pub const MOVE_COND_LOSER: u32 = 1 << 3;
pub const MOVE_COND_TAUNTING: u32 = 1 << 4;
pub const MOVE_COND_LOST_FOOTING: u32 = 1 << 5;
pub const MOVE_COND_AIR_CURRENT: u32 = 1 << 6;
pub const MOVE_COND_PARACHUTE_ACTIVE: u32 = 1 << 7;
pub const MOVE_COND_PARACHUTE_DEPLOYED: u32 = 1 << 8;
pub const MOVE_COND_BURNING: u32 = 1 << 9;
pub const MOVE_COND_BLAST_JUMPING: u32 = 1 << 10;
pub const MOVE_COND_SODAPOPPER_HYPE: u32 = 1 << 11;
pub const MOVE_COND_HALLOWEEN_SPEED_BOOST: u32 = 1 << 12;
pub const MOVE_COND_ROCKETPACK: u32 = 1 << 13;

// Observer modes (ObserverMode_t). Only ROAMING moves the player.
pub const OBS_MODE_NONE: i32 = 0;
pub const OBS_MODE_DEATHCAM: i32 = 1;
pub const OBS_MODE_FREEZECAM: i32 = 2;
pub const OBS_MODE_FIXED: i32 = 3;
pub const OBS_MODE_IN_EYE: i32 = 4;
pub const OBS_MODE_CHASE: i32 = 5;
pub const OBS_MODE_POI: i32 = 6;
pub const OBS_MODE_ROAMING: i32 = 7;

/// Item attributes that change movement. Stock values are the default.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct MoveAttributes {
    pub jump_height_mod: f64,
    pub air_control_mod: f64,
    pub blast_jump_air_control_mod: f64,
    pub air_dash_count: i32,
    pub air_dash_disabled: bool,
    pub no_jump: bool,
    pub no_duck: bool,
    pub cannot_swim: bool,
    pub swimming_mastery: bool,
    pub forward_pull: f64,
    pub hype_resets_on_jump: f64,
    pub parachute: bool,
    pub parachute_disabled: bool,
    pub agility_rune: bool,
    pub spin_while_stunned: bool,
}

impl Default for MoveAttributes {
    fn default() -> Self {
        Self {
            jump_height_mod: 1.0,
            air_control_mod: 1.0,
            blast_jump_air_control_mod: 1.0,
            air_dash_count: 1,
            air_dash_disabled: false,
            no_jump: false,
            no_duck: false,
            cannot_swim: false,
            swimming_mastery: false,
            forward_pull: 0.0,
            hype_resets_on_jump: 0.0,
            parachute: false,
            parachute_disabled: false,
            agility_rune: false,
            spin_while_stunned: false,
        }
    }
}

/// One player's movement state: all that persists between ticks.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct MoveState {
    pub class_index: i32,
    pub team: i32,
    pub move_type: i32,
    pub observer_mode: i32,
    pub dead: bool,
    pub origin: Vec3,
    pub velocity: Vec3,
    pub base_velocity: Vec3,
    pub view_offset_z: f64,
    pub punch_angle: Vec3,
    pub punch_angle_vel: Vec3,
    pub flags: u32,
    pub ground_entity: i32,
    pub fall_velocity: f64,
    pub gravity: f64,
    pub surface_friction: f64,
    pub surface_name: SurfaceName,
    pub max_speed: f64,
    pub old_buttons: u32,
    pub old_forward_move: f64,
    pub ducked: bool,
    pub ducking: bool,
    pub duck_time: f64,
    pub duck_timer: f64,
    pub air_ducked: i32,
    pub air_dash: i32,
    pub jumping: bool,
    pub scout_hype: f64,
    pub water_level: i32,
    pub water_type: u32,
    pub water_jump_time: f64,
    pub water_jump_vel: Vec3,
    pub swim_sound_time: f64,
    pub step_sound_time: f64,
    pub step_skip: i32,
    pub stuck_last: usize,
    pub passing_through_enemies: bool,
    pub game_moved: bool,
    pub conds: u32,
    pub stun_amount: f64,
    pub stun_forward_only: bool,
    pub stun_lerp_target: f64,
    pub last_movement_stun_change: f64,
    pub stun_needs_fade_out: bool,
    pub attrs: MoveAttributes,
}

impl MoveState {
    /// A fresh, standing, airborne state for a class at the origin (`createMoveState`).
    pub fn new(class_index: i32, team: i32) -> Self {
        Self {
            class_index,
            team,
            move_type: MOVETYPE_WALK,
            observer_mode: OBS_MODE_NONE,
            dead: false,
            origin: ZERO,
            velocity: ZERO,
            base_velocity: ZERO,
            view_offset_z: class_eye_height(class_index),
            punch_angle: ZERO,
            punch_angle_vel: ZERO,
            flags: 0,
            ground_entity: NO_ENTITY,
            fall_velocity: 0.0,
            gravity: 0.0,
            surface_friction: 1.0,
            surface_name: None,
            max_speed: class_max_speed(class_index),
            old_buttons: 0,
            old_forward_move: 0.0,
            ducked: false,
            ducking: false,
            duck_time: 0.0,
            duck_timer: 0.0,
            air_ducked: 0,
            air_dash: 0,
            jumping: false,
            scout_hype: 0.0,
            water_level: WL_NOTINWATER,
            water_type: 0,
            water_jump_time: 0.0,
            water_jump_vel: ZERO,
            swim_sound_time: 0.0,
            step_sound_time: 0.0,
            step_skip: 0,
            stuck_last: 0,
            passing_through_enemies: false,
            game_moved: true,
            conds: 0,
            stun_amount: 0.0,
            stun_forward_only: false,
            stun_lerp_target: 0.0,
            last_movement_stun_change: 0.0,
            stun_needs_fade_out: false,
            attrs: MoveAttributes::default(),
        }
    }

    pub fn is_on_ground(&self) -> bool {
        self.flags & FL_ONGROUND != 0
    }
}

impl Default for MoveState {
    fn default() -> Self {
        Self::new(TF_CLASS_UNDEFINED, TEAM_UNASSIGNED)
    }
}

/// Ground-surface physics (surfaceproperties.txt).
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SurfaceProps {
    pub friction: f64,
    pub jump_factor: f64,
    pub max_speed_factor: f64,
}

impl Default for SurfaceProps {
    fn default() -> Self {
        Self { friction: 0.8, jump_factor: 1.0, max_speed_factor: 1.0 }
    }
}

/// The convars, hulls and rule switches movement reads, so another Source game can reuse it.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct MoveParams {
    pub gravity: f64,
    pub sv_friction: f64,
    pub sv_stopspeed: f64,
    pub sv_accelerate: f64,
    pub sv_airaccelerate: f64,
    pub sv_maxvelocity: f64,
    pub sv_stepsize: f64,
    pub max_speed_cap: f64,
    pub jump_impulse: f64,
    pub hull_min: Vec3,
    pub hull_max: Vec3,
    pub duck_hull_min: Vec3,
    pub duck_hull_max: Vec3,
    pub duck_view_z: f64,
    pub view_z: Option<f64>,
    pub time_to_duck: f64,
    pub time_to_unduck: f64,
    pub max_safe_fall_speed: f64,
    pub min_bounce_speed: f64,
    pub fall_punch_threshold: f64,
    pub water_jump_forward: f64,
    pub water_jump_up: f64,
    pub tf_rules: bool,
    pub hl2_jump_boost: bool,
    pub duck_speed_fraction: Option<f64>,
    pub bunny_jump_max_speed_factor: Option<f64>,
}

impl Default for MoveParams {
    fn default() -> Self {
        TF_MOVE_PARAMS
    }
}

/// Everything `player_move` needs from outside for one tick: the TypeScript's MoveContext. The world
/// comes with its filter already applied. Events are given the state, which the game may change.
pub trait MoveHost {
    fn world(&self) -> &dyn CollisionWorld;
    /// Passes the mover (and anything else the game wants) through.
    fn filter(&self, _entity: i32, _mask: u32) -> bool {
        true
    }
    fn curtime(&self) -> f64;
    fn params(&self) -> MoveParams {
        TF_MOVE_PARAMS
    }
    fn sprinting(&self) -> bool {
        false
    }
    fn jump_impulse_scale(&self) -> f64 {
        1.0
    }
    /// Entity index of the mover; staggers the periodic stuck check.
    fn entity_index(&self) -> i64 {
        0
    }
    fn is_player(&self, _entity: i32) -> bool {
        false
    }
    /// Moving ground such as trains.
    fn entity_velocity(&self, _entity: i32) -> Vec3 {
        ZERO
    }
    fn surface_props(&self, _name: &str) -> SurfaceProps {
        SurfaceProps::default()
    }

    fn on_land(&mut self, _state: &mut MoveState, _fall_speed: f64) {}
    fn on_fall_damage(&mut self, _state: &mut MoveState, _fall_speed: f64) {}
    fn on_jump(&mut self, _state: &mut MoveState, _is_air_dash: bool) {}
    fn on_footstep(&mut self, _state: &mut MoveState, _surface: &str, _volume: f64) {}
    fn on_water_level_change(&mut self, _state: &mut MoveState, _old: i32, _new: i32, _splash: bool) {}
    fn on_swim_sound(&mut self, _state: &mut MoveState) {}
    fn on_charge_end(&mut self, _state: &mut MoveState) {}

    fn trace_hull(&self, start: Vec3, end: Vec3, mins: Vec3, maxs: Vec3, mask: u32, out: &mut TraceResult) {
        let filter = |e: i32, m: u32| self.filter(e, m);
        self.world().trace_hull(start, end, mins, maxs, mask, Some(&filter as TraceFilter), out);
    }
}

/// The plain context: a world, a time, and nobody listening.
pub struct PlainHost<'a> {
    pub world: &'a dyn CollisionWorld,
    pub curtime: f64,
}

impl MoveHost for PlainHost<'_> {
    fn world(&self) -> &dyn CollisionWorld {
        self.world
    }
    fn curtime(&self) -> f64 {
        self.curtime
    }
}
