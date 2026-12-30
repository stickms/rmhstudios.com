//! `sim/movement.ts`: CGameMovement with CTFGameMovement's overrides. `player_move` advances one player
//! by one tick. The arithmetic is written in the TypeScript's order, which is what makes the two agree
//! to the bit; keep it that way, and change both together. The SDK deviations are listed there.

mod class_speeds;
mod types;

pub use class_speeds::*;
pub use types::*;

use crate::core::constants::*;
use crate::core::js;
use crate::core::types::{NO_ENTITY, SurfaceName, TraceResult, UserCmd, WORLD_ENTITY};
use crate::core::vec::{
    Vec3, ZERO, angle_vectors, cross, dot, length, length_2d, normalize, remap_clamped, simple_spline, vec3,
};
use std::sync::OnceLock;

pub const GAMEMOVEMENT_DUCK_TIME: f64 = 1000.0;
pub const TIME_TO_DUCK: f64 = 0.2;
pub const TIME_TO_UNDUCK: f64 = 0.2;
pub const TF_TIME_TO_DUCK: f64 = 0.3;
pub const TF_AIRDUCKED_COUNT: i32 = 2;
pub const TF_JUMP_IMPULSE: f64 = 289.0;
/// sqrt(2 × 800 × 45).
pub const TF_AIRDASH_IMPULSE: f64 = 268.328_157_299_974_7;
pub const BUNNYJUMP_MAX_SPEED_FACTOR: f64 = 1.2;
pub const TF_CLAMP_BACK_SPEED: f64 = 0.9;
pub const TF_CLAMP_BACK_SPEED_MIN: f64 = 100.0;
pub const TF_WATERJUMP_FORWARD: f64 = 30.0;
pub const TF_WATERJUMP_UP: f64 = 300.0;
const WATERJUMP_HEIGHT: f64 = 8.0;
pub const AIR_SPEED_CAP: f64 = 30.0;
pub const PLAYER_MAX_SAFE_FALL_SPEED: f64 = 580.0;
pub const PLAYER_MIN_BOUNCE_SPEED: f64 = 200.0;
pub const PLAYER_FALL_PUNCH_THRESHOLD: f64 = 350.0;
const NON_GROUND_SPEED: f64 = 250.0;
pub const MIN_STANDABLE_NORMAL_Z: f64 = 0.7;
pub const CL_FORWARDSPEED: f64 = 450.0;
pub const CL_BACKSPEED: f64 = 450.0;
pub const CL_SIDESPEED: f64 = 450.0;
pub const SV_MAXSPEED: f64 = 320.0;
pub const SV_NOCLIPSPEED: f64 = 5.0;
pub const SV_NOCLIPACCELERATE: f64 = 5.0;
pub const SV_SPECSPEED: f64 = 3.0;
pub const SV_SPECACCELERATE: f64 = 5.0;
const TF_PARACHUTE_MAXSPEED_XY: f64 = 300.0;
const TF_PARACHUTE_MAXSPEED_Z: f64 = -100.0;
const TF_PARACHUTE_MAXSPEED_ONFIRE_Z: f64 = -100.0;
const TF_PARACHUTE_AIRCONTROL: f64 = 2.5;
const TF_AIRCURRENT_FRICTION_MULT: f64 = 0.75;
const TF_AIRCURRENT_AIRCONTROL_MULT: f64 = 0.25;
const TF_LOST_FOOTING_RESTICK: f64 = 50.0;
const TF_LOST_FOOTING_FRICTION: f64 = 0.1;
const DIST_EPSILON: f64 = 0.03125;
const COORD_RESOLUTION: f64 = 1.0 / 32.0;
const MAX_CLIP_PLANES: usize = 5;
const NUM_BUMPS: usize = 4;
/// trunc(1 / 0.015).
const CHECK_STUCK_TICK_INTERVAL: i64 = 66;
const PUNCH_DAMPING: f64 = 9.0;
const PUNCH_SPRING_CONSTANT: f64 = 65.0;
/// Speed added along a re-hit plane's normal.
const DUPLICATE_PLANE_PUSH: f64 = 1.0 / 32.0;

/// TF2's movement parameters.
pub const TF_MOVE_PARAMS: MoveParams = MoveParams {
    gravity: SV_GRAVITY,
    sv_friction: SV_FRICTION,
    sv_stopspeed: SV_STOPSPEED,
    sv_accelerate: SV_ACCELERATE,
    sv_airaccelerate: SV_AIRACCELERATE,
    sv_maxvelocity: SV_MAXVELOCITY,
    sv_stepsize: SV_STEPSIZE,
    max_speed_cap: TF_MAX_SPEED,
    jump_impulse: TF_JUMP_IMPULSE,
    hull_min: VEC_HULL_MIN,
    hull_max: VEC_HULL_MAX,
    duck_hull_min: VEC_DUCK_HULL_MIN,
    duck_hull_max: VEC_DUCK_HULL_MAX,
    duck_view_z: VEC_DUCK_VIEW_Z,
    view_z: None,
    time_to_duck: TIME_TO_DUCK,
    time_to_unduck: TIME_TO_UNDUCK,
    max_safe_fall_speed: PLAYER_MAX_SAFE_FALL_SPEED,
    min_bounce_speed: PLAYER_MIN_BOUNCE_SPEED,
    fall_punch_threshold: PLAYER_FALL_PUNCH_THRESHOLD,
    water_jump_forward: TF_WATERJUMP_FORWARD,
    water_jump_up: TF_WATERJUMP_UP,
    tf_rules: true,
    hl2_jump_boost: false,
    duck_speed_fraction: None,
    bunny_jump_max_speed_factor: None,
};

const DT: f64 = TICK_INTERVAL;
const FRAME_MSEC: f64 = 1000.0 * TICK_INTERVAL;

/// gamemovement.cpp CreateStuckTable: 54 nudges, small then large.
fn stuck_table() -> &'static [Vec3; 54] {
    static TABLE: OnceLock<[Vec3; 54]> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut t = [ZERO; 54];
        let mut idx = 0;
        let mut put = |x, y, z| {
            t[idx] = vec3(x, y, z);
            idx += 1;
        };
        let small = [-0.125, 0.0, 0.125];
        for z in small {
            put(0.0, 0.0, z);
        }
        for y in small {
            put(0.0, y, 0.0);
        }
        for x in small {
            put(x, 0.0, 0.0);
        }
        let corner = [-0.125, 0.125];
        for x in corner {
            for y in corner {
                for z in corner {
                    put(x, y, z);
                }
            }
        }
        let zi = [0.0, 1.0, 6.0];
        let big = [-2.0, 0.0, 2.0];
        for z in zi {
            put(0.0, 0.0, z);
        }
        for y in big {
            put(0.0, y, 0.0);
        }
        for x in big {
            put(x, 0.0, 0.0);
        }
        for z in zi {
            for x in big {
                for y in big {
                    put(x, y, z);
                }
            }
        }
        t
    })
}

/// mathlib AlmostEqual at float precision.
fn almost_equal(a: f64, b: f64) -> bool {
    (a - b).abs() <= js::max(a.abs(), b.abs()) * 1.2e-6
}

fn did_hit(tr: &TraceResult) -> bool {
    tr.fraction < 1.0 || tr.all_solid || tr.start_solid
}

/// Advances one player by one tick (CTFGameMovement::ProcessMovement).
pub fn player_move<H: MoveHost + ?Sized>(state: &mut MoveState, cmd: &UserCmd, cx: &mut H) {
    let params = cx.params();
    let mut m = Mover {
        fmove: cmd.forward_move,
        smove: cmd.side_move,
        umove: cmd.up_move,
        buttons: cmd.buttons,
        old_buttons: state.old_buttons,
        command_number: cmd.command_number,
        view_angles: cmd.view_angles,
        speed_cropped: false,
        old_water_level: state.water_level,
        // The Scout's with headroom; check_parameters lowers it to the player's.
        max_speed: params.max_speed_cap,
        client_max_speed: state.max_speed,
        p: params,
        st: state,
        cx,
    };
    m.charge_move();
    m.stun_move();
    m.high_max_speed_move();
    m.tf_player_move();

    let (buttons, fmove) = (m.buttons, m.fmove);
    state.old_buttons = buttons;
    state.old_forward_move = fmove;
    state.game_moved = false;
}

/// This tick's move data (CMoveData); what persists is in `MoveState`.
struct Mover<'a, H: MoveHost + ?Sized> {
    st: &'a mut MoveState,
    cx: &'a mut H,
    p: MoveParams,
    fmove: f64,
    smove: f64,
    umove: f64,
    buttons: u32,
    old_buttons: u32,
    max_speed: f64,
    client_max_speed: f64,
    speed_cropped: bool,
    old_water_level: i32,
    command_number: i64,
    view_angles: Vec3,
}

impl<H: MoveHost + ?Sized> Mover<'_, H> {
    fn on_ground(&self) -> bool {
        self.st.ground_entity != NO_ENTITY
    }
    fn has_cond(&self, bit: u32) -> bool {
        self.st.conds & bit != 0
    }
    fn is_observer(&self) -> bool {
        self.st.move_type == MOVETYPE_OBSERVER
    }
    fn in_water(&self) -> bool {
        self.st.water_level > WL_FEET
    }
    fn gravity_scale(&self) -> f64 {
        if self.st.gravity != 0.0 && !self.st.gravity.is_nan() {
            self.st.gravity
        } else {
            1.0
        }
    }
    fn stand_eye_height(&self) -> f64 {
        self.p.view_z.unwrap_or_else(|| class_eye_height(self.st.class_index))
    }
    fn surface(&self, name: &SurfaceName) -> SurfaceProps {
        self.cx.surface_props(name.as_deref().unwrap_or(""))
    }

    /// GetPlayerMins/GetPlayerMaxs: observer, duck or standing hull.
    fn hull(&self) -> (Vec3, Vec3) {
        if self.is_observer() {
            (VEC_OBS_HULL_MIN, VEC_OBS_HULL_MAX)
        } else if self.st.ducked {
            (self.p.duck_hull_min, self.p.duck_hull_max)
        } else {
            (self.p.hull_min, self.p.hull_max)
        }
    }

    fn duck_hull_delta_z(&self) -> f64 {
        self.p.hull_max.z - self.p.hull_min.z - (self.p.duck_hull_max.z - self.p.duck_hull_min.z)
    }

    /// Enemy team contents block us unless passing through.
    fn solid_mask(&self) -> u32 {
        let mut mask = 0;
        if !self.st.passing_through_enemies {
            if self.st.team == TF_TEAM_RED {
                mask = CONTENTS_BLUETEAM;
            } else if self.st.team == TF_TEAM_BLUE {
                mask = CONTENTS_REDTEAM;
            }
        }
        mask | MASK_PLAYERSOLID
    }

    /// TracePlayerBBox.
    fn trace(&self, start: Vec3, end: Vec3, mask: u32) -> TraceResult {
        let (mins, maxs) = self.hull();
        let mut out = TraceResult::default();
        self.cx.trace_hull(start, end, mins, maxs, mask, &mut out);
        out
    }

    /// The entity we overlap at `pos`, or NO_ENTITY.
    fn test_position(&self, pos: Vec3) -> i32 {
        let out = self.trace(pos, pos, self.solid_mask());
        if out.start_solid || out.all_solid {
            return if out.entity == NO_ENTITY {
                WORLD_ENTITY
            } else {
                out.entity
            };
        }
        NO_ENTITY
    }

    fn end_charge(&mut self) {
        if self.has_cond(MOVE_COND_SHIELD_CHARGE) {
            self.st.conds &= !MOVE_COND_SHIELD_CHARGE;
            self.cx.on_charge_end(self.st);
        }
    }

    /// ChargeMove: a charging Demoman runs forward at 750, buttons locked.
    fn charge_move(&mut self) {
        if !self.has_cond(MOVE_COND_SHIELD_CHARGE) {
            return;
        }
        self.max_speed = TF_MAX_CHARGE_SPEED;
        let old = self.buttons;
        self.fmove = TF_MAX_CHARGE_SPEED;
        self.smove = 0.0;
        self.umove = 0.0;
        self.buttons = if old & IN_ATTACK2 != 0 { IN_ATTACK2 } else { 0 };
        if old & IN_ATTACK != 0 {
            self.buttons |= IN_ATTACK;
        }
    }

    /// StunMove: control stuns and the lerped movement slow.
    fn stun_move(&mut self) {
        if self.has_cond(MOVE_COND_CONTROL_STUNNED) || self.has_cond(MOVE_COND_LOSER_STUNNED) {
            let attack_down = self.buttons & (IN_ATTACK | IN_ATTACK2) != 0;
            self.buttons = 0;
            if attack_down && self.st.attrs.spin_while_stunned {
                self.buttons = IN_ATTACK2;
            }
            if self.has_cond(MOVE_COND_CONTROL_STUNNED) {
                self.fmove = 0.0;
                self.smove = 0.0;
                self.umove = 0.0;
            }
        }
        let amount = self.st.stun_amount;
        if amount != 0.0 && !amount.is_nan() {
            if self.st.stun_lerp_target != amount {
                self.st.last_movement_stun_change = self.cx.curtime();
                self.st.stun_lerp_target = amount;
                self.st.stun_needs_fade_out = true;
            }
            self.fmove *= 1.0 - amount;
            self.smove *= 1.0 - amount;
            if self.st.stun_forward_only {
                self.fmove = 0.0;
            }
        } else if self.st.last_movement_stun_change != 0.0 {
            if self.st.stun_needs_fade_out {
                self.st.last_movement_stun_change = self.cx.curtime();
                self.st.stun_needs_fade_out = false;
            }
            let cur = remap_clamped(self.cx.curtime() - self.st.last_movement_stun_change, 0.2, 0.0, 0.0, 1.0);
            if cur != 0.0 {
                let r = self.st.stun_lerp_target * cur;
                self.fmove *= 1.0 - r;
                self.smove *= 1.0 - r;
                if self.st.stun_forward_only {
                    self.fmove = 0.0;
                }
            } else {
                self.st.stun_lerp_target = 0.0;
                self.st.last_movement_stun_change = 0.0;
            }
        }
    }

    /// HighMaxSpeedMove: full-key input reaches speeds above 450.
    fn high_max_speed_move(&mut self) {
        let ms = self.st.max_speed;
        if self.fmove.abs() < ms {
            if almost_equal(self.fmove, CL_FORWARDSPEED) {
                self.fmove = ms;
            } else if almost_equal(self.fmove, -CL_BACKSPEED) {
                self.fmove = -ms;
            }
        }
        if self.smove.abs() < ms {
            if almost_equal(self.smove, CL_SIDESPEED) {
                self.smove = ms;
            } else if almost_equal(self.smove, -CL_SIDESPEED) {
                self.smove = -ms;
            }
        }
    }

    /// CTFGameMovement::PlayerMove: the base move, then splash and charge bookkeeping.
    fn tf_player_move(&mut self) {
        if self.has_cond(MOVE_COND_LOST_FOOTING) {
            self.client_max_speed = self.max_speed;
        }
        self.base_player_move();

        let new_level = self.st.water_level;
        if self.old_water_level != new_level {
            let mut splash = false;
            if self.old_water_level == WL_NOTINWATER {
                if self.st.velocity.z <= -200.0 {
                    splash = true;
                } else {
                    let from = self.st.origin;
                    let mut to = from;
                    to.z -= 20.0;
                    let filter = |e: i32, mk: u32| self.cx.filter(e, mk);
                    let mut tr = TraceResult::default();
                    self.cx.world().trace_line(from, to, MASK_SOLID, Some(&filter), &mut tr);
                    if tr.fraction >= 1.0 {
                        splash = true;
                    }
                }
            }
            let old = self.old_water_level;
            self.cx.on_water_level_change(self.st, old, new_level, splash);
        }
        if length(self.st.velocity) < 300.0 {
            self.end_charge();
        }
    }

    /// CGameMovement::PlayerMove.
    fn base_player_move(&mut self) {
        self.check_parameters();
        self.reduce_timers();

        let mt = self.st.move_type;
        if mt != MOVETYPE_NOCLIP
            && mt != MOVETYPE_NONE
            && mt != MOVETYPE_OBSERVER
            && !self.st.dead
            && self.check_interval()
            && self.check_stuck()
        {
            return;
        }

        if mt != MOVETYPE_WALK || self.st.game_moved {
            self.categorize_position();
        } else if self.st.velocity.z > NON_GROUND_SPEED {
            self.set_ground_entity(None);
        }

        self.old_water_level = self.st.water_level;

        if !self.on_ground() {
            self.st.fall_velocity = -self.st.velocity.z;
        }

        self.update_step_sound();

        if !self.is_observer() {
            self.duck();
        }

        match mt {
            MOVETYPE_NOCLIP => self.full_noclip_move(SV_NOCLIPSPEED, SV_NOCLIPACCELERATE),
            MOVETYPE_WALK => self.full_walk_move(),
            MOVETYPE_OBSERVER => self.full_observer_move(),
            _ => {}
        }
    }

    /// CheckParameters: clamp input to the max speed, freeze, punch decay.
    fn check_parameters(&mut self) {
        let mt = self.st.move_type;
        if mt != MOVETYPE_NOCLIP && mt != MOVETYPE_OBSERVER {
            let spd = self.fmove * self.fmove + self.smove * self.smove + self.umove * self.umove;
            if self.client_max_speed != 0.0 {
                self.max_speed = js::min(self.client_max_speed, self.max_speed);
            }
            if self.st.surface_name.is_some() {
                let factor = self.surface(&self.st.surface_name).max_speed_factor;
                self.max_speed *= factor;
            }
            if spd != 0.0 && spd > self.max_speed * self.max_speed {
                let ratio = self.max_speed / spd.sqrt();
                self.fmove *= ratio;
                self.smove *= ratio;
                self.umove *= ratio;
            }
        }
        if self.st.flags & FL_FROZEN != 0 || self.st.dead {
            self.fmove = 0.0;
            self.smove = 0.0;
            self.umove = 0.0;
        }
        self.decay_punch_angle();
        if self.st.dead {
            self.st.view_offset_z = VEC_DEAD_VIEW_Z;
        }
    }

    /// DecayPunchAngle: a damped spring back to zero.
    fn decay_punch_angle(&mut self) {
        let p = &mut self.st.punch_angle;
        let pv = &mut self.st.punch_angle_vel;
        if p.x * p.x + p.y * p.y + p.z * p.z > 0.001 || pv.x * pv.x + pv.y * pv.y + pv.z * pv.z > 0.001 {
            p.x += pv.x * DT;
            p.y += pv.y * DT;
            p.z += pv.z * DT;
            let damping = js::max(0.0, 1.0 - PUNCH_DAMPING * DT);
            pv.x *= damping;
            pv.y *= damping;
            pv.z *= damping;
            let spring = js::min(js::max(PUNCH_SPRING_CONSTANT * DT, 0.0), 2.0);
            pv.x -= p.x * spring;
            pv.y -= p.y * spring;
            pv.z -= p.z * spring;
            p.x = js::min(js::max(p.x, -89.0), 89.0);
            p.y = js::min(js::max(p.y, -179.0), 179.0);
            p.z = js::min(js::max(p.z, -89.0), 89.0);
        } else {
            *p = ZERO;
            *pv = ZERO;
        }
    }

    fn reduce_timers(&mut self) {
        if self.st.duck_time > 0.0 {
            self.st.duck_time = js::max(0.0, self.st.duck_time - FRAME_MSEC);
        }
        if self.st.swim_sound_time > 0.0 {
            self.st.swim_sound_time = js::max(0.0, self.st.swim_sound_time - FRAME_MSEC);
        }
    }

    /// CheckInterval(STUCK): every second, or every tick while stuck.
    fn check_interval(&self) -> bool {
        let interval = if self.st.stuck_last != 0 {
            1
        } else {
            CHECK_STUCK_TICK_INTERVAL
        };
        (self.command_number + self.cx.entity_index()).rem_euclid(interval) == 0
    }

    /// CheckStuck. True when still stuck.
    fn check_stuck(&mut self) -> bool {
        self.st.passing_through_enemies = false;
        let tr = self.trace(self.st.origin, self.st.origin, self.solid_mask());
        if tr.start_solid && tr.entity != WORLD_ENTITY && tr.entity != NO_ENTITY && self.cx.is_player(tr.entity) {
            // Inside an enemy: stop colliding with enemies until clear of them.
            self.st.passing_through_enemies = true;
            let tr = self.trace(self.st.origin, self.st.origin, self.solid_mask());
            if !did_hit(&tr) {
                return false;
            }
        }
        if self.test_position(self.st.origin) == NO_ENTITY {
            self.st.stuck_last = 0;
            return false;
        }
        let base = self.st.origin;
        self.st.stuck_last = 0;
        let table = stuck_table();
        for _ in 0..table.len() {
            let off = table[self.st.stuck_last % table.len()];
            self.st.stuck_last += 1;
            let test = vec3(base.x + off.x, base.y + off.y, base.z + off.z);
            if self.test_position(test) == NO_ENTITY {
                self.st.stuck_last = 0;
                self.st.origin = test;
                return false;
            }
        }
        true
    }

    /// SetGroundEntity.
    fn set_ground_entity(&mut self, tr: Option<&TraceResult>) {
        let new_ground = tr.map_or(NO_ENTITY, |t| t.entity);
        let old_ground = self.st.ground_entity;
        if old_ground == NO_ENTITY && new_ground != NO_ENTITY {
            // Subtract ground velocity at the instant we land.
            let g = self.entity_velocity(new_ground);
            self.st.base_velocity.x -= g.x;
            self.st.base_velocity.y -= g.y;
            self.st.base_velocity.z = g.z;
        } else if old_ground != NO_ENTITY && new_ground == NO_ENTITY {
            // Carry the ground's velocity into the jump.
            let g = self.entity_velocity(old_ground);
            self.st.base_velocity.x += g.x;
            self.st.base_velocity.y += g.y;
            self.st.base_velocity.z = g.z;
        }
        self.st.ground_entity = new_ground;
        match tr {
            Some(tr) if new_ground != NO_ENTITY => {
                self.st.flags |= FL_ONGROUND;
                self.categorize_ground_surface(tr);
                self.st.water_jump_time = 0.0;
                self.st.velocity.z = 0.0;
                // TF: landing resets the air jumps and air ducks.
                self.st.air_dash = 0;
                self.st.air_ducked = 0;
            }
            _ => self.st.flags &= !FL_ONGROUND,
        }
    }

    fn entity_velocity(&self, entity: i32) -> Vec3 {
        if entity != WORLD_ENTITY && entity != NO_ENTITY {
            self.cx.entity_velocity(entity)
        } else {
            ZERO
        }
    }

    fn categorize_ground_surface(&mut self, tr: &TraceResult) {
        self.st.surface_name = Some(match &tr.surface_name {
            Some(n) if !n.is_empty() => n.clone(),
            _ => "default".into(),
        });
        // vphysics friction 0.8 is "normal"; players treat it as 1.
        self.st.surface_friction = js::min(1.0, self.surface(&self.st.surface_name).friction * 1.25);
    }

    /// CategorizePosition: water level, then what we stand on (TF folds StayOnGround in here).
    fn categorize_position(&mut self) {
        if self.is_observer() {
            return;
        }
        self.st.surface_friction = 1.0;
        self.check_water();

        if self.st.velocity.z > NON_GROUND_SPEED {
            self.set_ground_entity(None);
            return;
        }

        let start = self.st.origin;
        let mut end = start;
        end.z -= 2.0;

        let underwater = self.st.water_level >= WL_EYES;
        let mut move_to_end_pos = false;
        if self.st.move_type == MOVETYPE_WALK && self.on_ground() && !underwater {
            end.z -= self.p.sv_stepsize;
            move_to_end_pos = true;
        }

        let mut tr = self.trace(start, end, self.solid_mask());

        let mut in_air = false;
        let mut ground_friction_mult = 1.0;
        let mut air_friction_mult = 1.0;
        if self.has_cond(MOVE_COND_AIR_CURRENT) {
            air_friction_mult *= TF_AIRCURRENT_FRICTION_MULT;
        }

        if self.has_cond(MOVE_COND_LOST_FOOTING) {
            let n = tr.plane.normal;
            let v = self.st.velocity;
            let away = dot(v, n);
            if away > 0.0 {
                in_air = true;
            } else {
                let sx = v.x - n.x * away;
                let sy = v.y - n.y * away;
                let sz = v.z - n.z * away;
                if (sx * sx + sy * sy + sz * sz).sqrt() >= TF_LOST_FOOTING_RESTICK {
                    ground_friction_mult *= TF_LOST_FOOTING_FRICTION;
                } else {
                    self.st.conds &= !MOVE_COND_LOST_FOOTING;
                }
            }
        }

        if !in_air && tr.plane.normal.z < MIN_STANDABLE_NORMAL_Z {
            // Steep: see if any quarter of the box finds a standable plane.
            self.trace_for_ground(start, end, &mut tr);
            if tr.plane.normal.z < MIN_STANDABLE_NORMAL_Z {
                in_air = true;
                if self.st.velocity.z > 0.0 && self.st.move_type != MOVETYPE_NOCLIP {
                    self.st.surface_friction = 0.25;
                }
            }
        } else if !in_air
            && move_to_end_pos
            && !tr.start_solid
            && tr.fraction > 0.0
            && tr.fraction < 1.0
            && (self.st.origin.z - tr.end_pos.z).abs() > 0.5 * COORD_RESOLUTION
        {
            self.st.origin.z = tr.end_pos.z;
        }

        self.set_ground_entity(if in_air { None } else { Some(&tr) });
        self.st.surface_friction *= if in_air {
            air_friction_mult
        } else {
            ground_friction_mult
        };
    }

    /// TracePlayerBBoxForGround: the four quarter-boxes, keeping the original fraction and end.
    fn trace_for_ground(&self, start: Vec3, end: Vec3, pm: &mut TraceResult) {
        let fraction = pm.fraction;
        let end_pos = pm.end_pos;
        let mask = self.solid_mask();
        let (hull_mins, hull_maxs) = self.hull();
        for q in 0..4 {
            let mut mins = hull_mins;
            let mut maxs = hull_maxs;
            match q {
                0 => {
                    maxs.x = js::min(0.0, hull_maxs.x);
                    maxs.y = js::min(0.0, hull_maxs.y);
                }
                1 => {
                    mins.x = js::max(0.0, hull_mins.x);
                    mins.y = js::max(0.0, hull_mins.y);
                }
                2 => {
                    mins.y = js::max(0.0, hull_mins.y);
                    maxs.x = js::min(0.0, hull_maxs.x);
                }
                _ => {
                    mins.x = js::max(0.0, hull_mins.x);
                    maxs.y = js::min(0.0, hull_maxs.y);
                }
            }
            self.cx.trace_hull(start, end, mins, maxs, mask, pm);
            if pm.entity != NO_ENTITY && pm.plane.normal.z >= MIN_STANDABLE_NORMAL_Z {
                break;
            }
        }
        pm.fraction = fraction;
        pm.end_pos = end_pos;
    }

    /// CheckWater: feet, eyes, then waist (+12). True at waist depth or more.
    fn check_water(&mut self) -> bool {
        let (mins, maxs) = self.hull();
        let mut point = vec3(
            self.st.origin.x + (mins.x + maxs.x) * 0.5,
            self.st.origin.y + (mins.y + maxs.y) * 0.5,
            self.st.origin.z + mins.z + 1.0,
        );
        let mut wl = WL_NOTINWATER;
        let mut wt = 0;
        let mut contents = self.cx.world().point_contents(point);
        if contents & MASK_WATER != 0 {
            self.st.jumping = false;
            wt = contents;
            wl = WL_FEET;
            let waist_z = self.st.origin.z + (mins.z + maxs.z) * 0.5 + 12.0;
            point.z = self.st.origin.z + self.st.view_offset_z;
            contents = self.cx.world().point_contents(point);
            if contents & MASK_WATER != 0 {
                wl = WL_EYES;
            } else {
                point.z = waist_z;
                if self.cx.world().point_contents(point) & MASK_WATER != 0 {
                    wl = WL_WAIST;
                }
            }
        }
        self.st.water_level = wl;
        self.st.water_type = wt;
        wl > WL_FEET
    }

    /// CheckWaterJump: hop out onto a ledge in front of us.
    fn check_water_jump(&mut self) {
        let jump_down = self.buttons & IN_JUMP != 0;
        let (fwd, right, _) = angle_vectors(self.view_angles);
        if self.st.water_jump_time != 0.0 {
            return;
        }
        if self.st.velocity.z < -180.0 {
            return;
        }
        let mut flat_vel = vec3(self.st.velocity.x, self.st.velocity.y, 0.0);
        let cur_speed = normalize(&mut flat_vel);
        let mut flat_fwd = vec3(
            fwd.x * self.fmove + right.x * self.smove,
            fwd.y * self.fmove + right.y * self.smove,
            0.0,
        );
        normalize(&mut flat_fwd);
        // Backing into the water from steps: don't pop forward.
        if cur_speed != 0.0 && dot(flat_vel, flat_fwd) < 0.0 && !jump_down {
            return;
        }
        let (mins, maxs) = self.hull();
        let mut start = vec3(
            self.st.origin.x + (mins.x + maxs.x) * 0.5,
            self.st.origin.y + (mins.y + maxs.y) * 0.5,
            self.st.origin.z + (mins.z + maxs.z) * 0.5,
        );
        let forward = self.p.water_jump_forward;
        let mut end = vec3(start.x + flat_fwd.x * forward, start.y + flat_fwd.y * forward, start.z);
        let mask = self.solid_mask();
        let tr = self.trace(start, end, mask);
        if tr.fraction < 1.0 {
            // Solid at the waist: is it open at eye level?
            start.z = self.st.origin.z + self.st.view_offset_z + WATERJUMP_HEIGHT;
            end = vec3(start.x + flat_fwd.x * forward, start.y + flat_fwd.y * forward, start.z);
            self.st.water_jump_vel = vec3(
                -50.0 * tr.plane.normal.x,
                -50.0 * tr.plane.normal.y,
                -50.0 * tr.plane.normal.z,
            );
            let tr = self.trace(start, end, mask);
            if tr.fraction == 1.0 {
                // Would we land on something standable?
                start = end;
                end.z -= 1024.0;
                let tr = self.trace(start, end, mask);
                if tr.fraction < 1.0 && tr.plane.normal.z >= MIN_STANDABLE_NORMAL_Z {
                    self.st.velocity.z = self.p.water_jump_up;
                    self.old_buttons |= IN_JUMP;
                    self.st.flags |= FL_WATERJUMP;
                    self.st.water_jump_time = 2000.0;
                }
            }
        }
    }

    /// WaterJump: keep pushing forward while hopping out.
    fn water_jump(&mut self) {
        if self.st.water_jump_time > 10000.0 {
            self.st.water_jump_time = 10000.0;
        }
        if self.st.water_jump_time == 0.0 {
            return;
        }
        self.st.water_jump_time -= 1000.0 * DT;
        if self.st.water_jump_time <= 0.0 || self.st.water_level == 0 {
            self.st.water_jump_time = 0.0;
            self.st.flags &= !FL_WATERJUMP;
        }
        self.st.velocity.x = self.st.water_jump_vel.x;
        self.st.velocity.y = self.st.water_jump_vel.y;
    }

    /// In water the jump key swims up. True when a jump may happen.
    fn check_water_jump_button(&mut self) -> bool {
        if self.st.water_jump_time != 0.0 {
            // The SDK subtracts seconds from a millisecond timer here; kept as is.
            self.st.water_jump_time -= DT;
            if self.st.water_jump_time < 0.0 {
                self.st.water_jump_time = 0.0;
            }
            return false;
        }
        if self.st.water_level >= WL_WAIST {
            self.set_ground_entity(None);
            if self.st.attrs.cannot_swim {
                return false;
            }
            if self.st.water_type & CONTENTS_SLIME != 0 {
                self.st.velocity.z = 80.0;
            } else if self.st.water_type & CONTENTS_WATER != 0 {
                self.st.velocity.z = 100.0;
            }
            if self.st.swim_sound_time <= 0.0 {
                self.st.swim_sound_time = 1000.0;
                self.cx.on_swim_sound(self.st);
            }
            return false;
        }
        true
    }

    /// WaterMove: 3-D wish direction, 0.8 speed, water friction.
    fn water_move(&mut self) {
        let (fwd, right, _) = angle_vectors(self.view_angles);
        let (fmove, smove, umove) = (self.fmove, self.smove, self.umove);
        let mut wishvel = vec3(
            fwd.x * fmove + right.x * smove,
            fwd.y * fmove + right.y * smove,
            fwd.z * fmove + right.z * smove,
        );
        if self.st.attrs.cannot_swim {
            wishvel.x *= 0.1;
            wishvel.y *= 0.1;
            wishvel.z = -60.0;
        } else if self.buttons & IN_JUMP != 0 {
            if self.st.water_level == WL_EYES {
                wishvel.z += self.client_max_speed;
            }
        } else if fmove == 0.0 && smove == 0.0 && umove == 0.0 {
            wishvel.z -= 60.0; // sink when idle
        } else {
            wishvel.z += umove;
        }
        let mut wishdir = wishvel;
        let mut wishspeed = normalize(&mut wishdir);
        if wishspeed > self.max_speed {
            let s = self.max_speed / wishspeed;
            wishvel.x *= s;
            wishvel.y *= s;
            wishvel.z *= s;
            wishspeed = self.max_speed;
        }
        if !self.st.attrs.swimming_mastery {
            wishspeed *= 0.8;
        }

        let speed = length(self.st.velocity);
        let mut new_speed = 0.0;
        if speed != 0.0 && !speed.is_nan() {
            new_speed = speed - DT * speed * self.p.sv_friction * self.st.surface_friction;
            if new_speed < 0.1 {
                new_speed = 0.0;
            }
            let s = new_speed / speed;
            let v = &mut self.st.velocity;
            v.x *= s;
            v.y *= s;
            v.z *= s;
        }

        if wishspeed >= 0.1 {
            let add_speed = wishspeed - new_speed;
            if add_speed > 0.0 {
                normalize(&mut wishvel);
                let mut accel_speed = self.p.sv_accelerate * wishspeed * DT * self.st.surface_friction;
                if accel_speed > add_speed {
                    accel_speed = add_speed;
                }
                let v = &mut self.st.velocity;
                v.x += accel_speed * wishvel.x;
                v.y += accel_speed * wishvel.y;
                v.z += accel_speed * wishvel.z;
            }
        }

        self.add_base_velocity();

        // Assume a stair or slope: press down from a step above the destination.
        let dest = vec3(
            self.st.origin.x + DT * self.st.velocity.x,
            self.st.origin.y + DT * self.st.velocity.y,
            self.st.origin.z + DT * self.st.velocity.z,
        );
        let mask = self.solid_mask();
        let tr = self.trace(self.st.origin, dest, mask);
        if tr.fraction == 1.0 {
            let mut start = dest;
            start.z += self.p.sv_stepsize + 1.0;
            let tr = self.trace(start, dest, mask);
            if !tr.start_solid && !tr.all_solid {
                self.st.origin = tr.end_pos;
                self.remove_base_velocity();
                return;
            }
            self.try_player_move(None, 0.0);
        } else {
            if !self.on_ground() {
                self.try_player_move(None, 0.0);
                self.remove_base_velocity();
                return;
            }
            self.step_move(dest, &tr);
        }
        self.remove_base_velocity();
    }

    fn full_walk_move_underwater(&mut self) {
        if self.st.water_level == WL_WAIST {
            self.check_water_jump();
        }
        // Falling again: no longer jumping out of the water.
        if self.st.velocity.z < 0.0 && self.st.water_jump_time != 0.0 {
            self.st.water_jump_time = 0.0;
        }
        if self.buttons & IN_JUMP != 0 {
            self.check_jump_button();
        } else {
            self.old_buttons &= !IN_JUMP;
        }
        self.water_move();
        self.categorize_position();
        if self.on_ground() {
            self.st.velocity.z = 0.0;
        }
    }

    /// FullWalkMove.
    fn full_walk_move(&mut self) {
        if !self.in_water() {
            if self.has_cond(MOVE_COND_PARACHUTE_ACTIVE) && self.st.velocity.z < 0.0 {
                let fall = if self.has_cond(MOVE_COND_BURNING) {
                    TF_PARACHUTE_MAXSPEED_ONFIRE_Z
                } else {
                    TF_PARACHUTE_MAXSPEED_Z
                };
                let v = &mut self.st.velocity;
                v.z = js::max(v.z, fall);
                // Damp rather than clamp the horizontal speed.
                let drag = TF_PARACHUTE_MAXSPEED_XY;
                let sx = v.x.abs();
                let sy = v.y.abs();
                let rx = if sx > drag { (sx - drag) / 3.0 - 10.0 } else { 0.0 };
                let ry = if sy > drag { (sy - drag) / 3.0 - 10.0 } else { 0.0 };
                v.x = js::min(js::max(v.x, -drag - rx), drag + rx);
                v.y = js::min(js::max(v.y, -drag - ry), drag + ry);
            }
            self.start_gravity();
        }

        // Leaping out of the water: just update the counters.
        if self.st.water_jump_time != 0.0 {
            self.water_jump();
            self.try_player_move(None, 0.0);
            self.check_water();
            return;
        }

        if self.in_water() {
            self.full_walk_move_underwater();
            return;
        }

        if self.buttons & IN_JUMP != 0 {
            self.check_jump_button();
        } else {
            self.old_buttons &= !IN_JUMP;
        }

        self.check_velocity();

        if self.on_ground() {
            self.st.velocity.z = 0.0;
            self.friction();
            self.walk_move();
        } else {
            self.air_move();
        }

        self.categorize_position();

        if !self.in_water() {
            self.finish_gravity();
        }
        if self.on_ground() {
            self.st.velocity.z = 0.0;
        }

        self.check_falling();
        self.check_velocity();
    }

    fn friction(&mut self) {
        if self.st.water_jump_time != 0.0 {
            return;
        }
        let speed = length(self.st.velocity);
        if speed < 0.1 {
            return;
        }
        let mut drop = 0.0;
        if self.on_ground() {
            let fr = self.p.sv_friction * self.st.surface_friction;
            // Bleed at least the stop speed's worth.
            let control = if speed < self.p.sv_stopspeed {
                self.p.sv_stopspeed
            } else {
                speed
            };
            drop += control * fr * DT;
        }
        let mut new_speed = speed - drop;
        if new_speed < 0.0 {
            new_speed = 0.0;
        }
        if new_speed != speed {
            let s = new_speed / speed;
            let v = &mut self.st.velocity;
            v.x *= s;
            v.y *= s;
            v.z *= s;
        }
    }

    fn can_accelerate(&self) -> bool {
        if self.is_observer() {
            return true;
        }
        if self.st.dead {
            return false;
        }
        self.st.water_jump_time == 0.0
    }

    fn accelerate(&mut self, dir: Vec3, wishspeed: f64, accel: f64) {
        if !self.can_accelerate() {
            return;
        }
        let current = dot(self.st.velocity, dir);
        let add_speed = wishspeed - current;
        if add_speed <= 0.0 {
            return;
        }
        let mut accel_speed = accel * DT * wishspeed * self.st.surface_friction;
        if accel_speed > add_speed {
            accel_speed = add_speed;
        }
        let v = &mut self.st.velocity;
        v.x += accel_speed * dir.x;
        v.y += accel_speed * dir.y;
        v.z += accel_speed * dir.z;
    }

    /// Forward and right flattened onto the ground plane.
    fn flat_view_vectors(&self) -> (Vec3, Vec3) {
        let (mut fwd, mut right, _) = angle_vectors(self.view_angles);
        fwd.z = 0.0;
        right.z = 0.0;
        normalize(&mut fwd);
        normalize(&mut right);
        (fwd, right)
    }

    /// WalkMove.
    fn walk_move(&mut self) {
        let (fwd, right) = self.flat_view_vectors();
        let mut wishdir = vec3(
            fwd.x * self.fmove + right.x * self.smove,
            fwd.y * self.fmove + right.y * self.smove,
            0.0,
        );
        let mut wishspeed = normalize(&mut wishdir);
        wishspeed = js::min(js::max(wishspeed, 0.0), self.max_speed);

        self.st.velocity.z = 0.0;

        let mut accel = self.p.sv_accelerate;
        let fr = self.p.sv_friction * self.st.surface_friction;
        // Below this wish speed friction would win; scale acceleration so we can still move.
        let wish_threshold = (100.0 * fr) / self.p.sv_accelerate;
        if wishspeed > 0.0 && wishspeed < wish_threshold && !self.has_cond(MOVE_COND_LOST_FOOTING) {
            let spd = length(self.st.velocity);
            let control = if spd < self.p.sv_stopspeed {
                self.p.sv_stopspeed
            } else {
                spd
            };
            accel = (control * fr) / wishspeed + 1.0;
        }

        self.accelerate(wishdir, wishspeed, accel);

        // Clamp the horizontal speed.
        let max_speed = self.max_speed;
        let v = &mut self.st.velocity;
        let mut new_speed = length(*v);
        if new_speed > max_speed {
            let s = max_speed / new_speed;
            v.x *= s;
            v.y *= s;
        }

        let pull = self.st.attrs.forward_pull;
        if pull > 0.0 {
            v.x += fwd.x * pull;
            v.y += fwd.y * pull;
            v.z += fwd.z * pull;
            if length_2d(*v) > max_speed {
                normalize(v);
                v.x *= max_speed;
                v.y *= max_speed;
                v.z *= max_speed;
            }
        }

        // Backpedalling runs at 90 % of max speed (above a 100 u/s floor).
        if self.p.tf_rules && length(*v) > TF_CLAMP_BACK_SPEED_MIN {
            let fdot = dot(fwd, *v);
            if fdot < 0.0 {
                let mut bx = fwd.x * fdot;
                let mut by = fwd.y * fdot;
                let mut bz = fwd.z * fdot;
                let rdot = dot(right, *v);
                let back_speed = (bx * bx + by * by + bz * bz).sqrt();
                let max_back = max_speed * TF_CLAMP_BACK_SPEED;
                if back_speed > max_back {
                    let s = max_back / back_speed;
                    bx *= s;
                    by *= s;
                    bz *= s;
                }
                v.x = bx + right.x * rdot;
                v.y = by + right.y * rdot;
                v.z = bz + right.z * rdot;
                new_speed = length(*v);
                if new_speed > max_speed {
                    let s = max_speed / new_speed;
                    v.x *= s;
                    v.y *= s;
                }
            }
        }

        self.add_base_velocity();

        if length(self.st.velocity) < 1.0 {
            self.st.velocity = ZERO;
            return;
        }

        let dest = vec3(
            self.st.origin.x + self.st.velocity.x * DT,
            self.st.origin.y + self.st.velocity.y * DT,
            self.st.origin.z,
        );
        let tr = self.trace(self.st.origin, dest, self.solid_mask());
        if tr.fraction == 1.0 {
            self.st.origin = tr.end_pos;
            self.remove_base_velocity();
            return;
        }
        if tr.entity != WORLD_ENTITY && tr.entity != NO_ENTITY && self.cx.is_player(tr.entity) {
            self.end_charge();
        }
        self.step_move(dest, &tr);
        self.remove_base_velocity();
    }

    fn add_base_velocity(&mut self) {
        self.st.velocity.x += self.st.base_velocity.x;
        self.st.velocity.y += self.st.base_velocity.y;
        self.st.velocity.z += self.st.base_velocity.z;
    }

    fn remove_base_velocity(&mut self) {
        self.st.velocity.x -= self.st.base_velocity.x;
        self.st.velocity.y -= self.st.base_velocity.y;
        self.st.velocity.z -= self.st.base_velocity.z;
    }

    /// StepMove: the high road (up, across, down) and the low road (a plain slide); the further wins.
    fn step_move(&mut self, dest: Vec3, trace: &TraceResult) {
        let step_pos = self.st.origin;
        let step_vel = self.st.velocity;
        let mask = self.solid_mask();

        let mut low_road = false;
        let mut up_road = true;

        // High road: up by the step height…
        let mut end = self.st.origin;
        end.z += self.p.sv_stepsize + DIST_EPSILON;
        let tr = self.trace(self.st.origin, end, mask);
        if !tr.start_solid && !tr.all_solid {
            self.st.origin = tr.end_pos;
        }
        // …across…
        self.try_player_move(None, 0.0);
        // …and back down.
        end = self.st.origin;
        end.z -= self.p.sv_stepsize + DIST_EPSILON;
        let tr = self.trace(self.st.origin, end, mask);
        if !tr.start_solid && !tr.all_solid {
            self.st.origin = tr.end_pos;
        }

        let o = self.st.origin;
        if (tr.fraction != 1.0 && tr.plane.normal.z < MIN_STANDABLE_NORMAL_Z)
            || (o.x == step_pos.x && o.y == step_pos.y && o.z == step_pos.z)
        {
            low_road = true;
            up_road = false;
        }

        // `up_road` is never true here, as in the TypeScript: the high road stands when it was good.
        if low_road {
            let (step_up_pos, step_up_vel) = (self.st.origin, self.st.velocity);
            self.st.origin = step_pos;
            self.st.velocity = step_vel;
            self.try_player_move(Some((dest, trace)), 0.0);
            let (down_pos, down_vel) = (self.st.origin, self.st.velocity);
            if up_road {
                let dx = step_up_pos.x - step_pos.x;
                let dy = step_up_pos.y - step_pos.y;
                let up_dist = dx * dx + dy * dy;
                let dx = down_pos.x - step_pos.x;
                let dy = down_pos.y - step_pos.y;
                if up_dist >= dx * dx + dy * dy {
                    self.st.origin = step_up_pos;
                    self.st.velocity = step_up_vel;
                    self.st.velocity.z = down_vel.z;
                }
            }
        }
    }

    /// TryPlayerMove: move for the rest of the tick, sliding along planes. Returns the blocked flags
    /// (1 floor, 2 wall, 4 trapped).
    fn try_player_move(&mut self, first: Option<(Vec3, &TraceResult)>, slide_mult: f64) -> i32 {
        let mut blocked = 0;
        let mut num_planes = 0;
        let mut original = self.st.velocity;
        let primal = self.st.velocity;
        let mut all_fraction = 0.0;
        let mut time_left = DT;
        let mut new_vel;
        let mut planes = [ZERO; MAX_CLIP_PLANES];
        let mask = self.solid_mask();

        for _ in 0..NUM_BUMPS {
            if length(self.st.velocity) == 0.0 {
                break;
            }
            let end = vec3(
                self.st.origin.x + time_left * self.st.velocity.x,
                self.st.origin.y + time_left * self.st.velocity.y,
                self.st.origin.z + time_left * self.st.velocity.z,
            );
            // StepMove's low road already traced exactly this move.
            let pm = match first {
                Some((dest, tr)) if end.x == dest.x && end.y == dest.y && end.z == dest.z => tr.clone(),
                _ => self.trace(self.st.origin, end, mask),
            };

            all_fraction += pm.fraction;

            // Trapped in a solid: stop dead.
            if pm.all_solid {
                self.st.velocity = ZERO;
                return 4;
            }

            if pm.fraction > 0.0 {
                if pm.fraction == 1.0 {
                    // A swept box can end inside terrain; refuse a move that would get us stuck.
                    let stuck = self.trace(pm.end_pos, pm.end_pos, mask);
                    if stuck.start_solid || stuck.fraction != 1.0 {
                        self.st.velocity = ZERO;
                        break;
                    }
                }
                self.st.origin = pm.end_pos;
                original = self.st.velocity;
                num_planes = 0;
            }

            if pm.fraction == 1.0 {
                break;
            }

            if pm.plane.normal.z > MIN_STANDABLE_NORMAL_Z {
                blocked |= 1;
            }
            if pm.plane.normal.z == 0.0 {
                blocked |= 2;
            }

            time_left -= time_left * pm.fraction;

            // Re-hitting a plane we already slid along: push off it (the "ramp bug").
            let n = pm.plane.normal;
            if pm.fraction == 0.0 && planes[..num_planes].iter().any(|p| dot(n, *p) > 0.99999) {
                let v = &mut self.st.velocity;
                v.x += n.x * DUPLICATE_PLANE_PUSH;
                v.y += n.y * DUPLICATE_PLANE_PUSH;
                v.z += n.z * DUPLICATE_PLANE_PUSH;
                continue;
            }

            if num_planes >= MAX_CLIP_PLANES {
                self.st.velocity = ZERO;
                break;
            }

            planes[num_planes] = n;
            num_planes += 1;

            if num_planes == 1 && self.st.move_type == MOVETYPE_WALK && !self.on_ground() {
                // In the air, reflect off the first plane only.
                let p = planes[0];
                new_vel = if p.z > MIN_STANDABLE_NORMAL_Z {
                    clip_velocity(original, p, 1.0, slide_mult)
                } else {
                    clip_velocity(original, p, 1.0 + SV_BOUNCE * (1.0 - self.st.surface_friction), slide_mult)
                };
                self.st.velocity = new_vel;
                original = new_vel;
            } else {
                let mut i = 0;
                while i < num_planes {
                    self.st.velocity = clip_velocity(original, planes[i], 1.0, slide_mult);
                    let against = (0..num_planes).any(|j| j != i && dot(self.st.velocity, planes[j]) < 0.0);
                    if !against {
                        break;
                    }
                    i += 1;
                }
                if i == num_planes {
                    // Go along the crease of two planes, or stop.
                    if num_planes != 2 {
                        self.st.velocity = ZERO;
                        break;
                    }
                    let mut dir = cross(planes[0], planes[1]);
                    normalize(&mut dir);
                    let d = dot(dir, self.st.velocity);
                    self.st.velocity = vec3(dir.x * d, dir.y * d, dir.z * d);
                }
                // Turned back against the original velocity: stop, to avoid jitter in corners.
                if dot(self.st.velocity, primal) <= 0.0 {
                    self.st.velocity = ZERO;
                    break;
                }
            }
        }

        if all_fraction == 0.0 {
            self.st.velocity = ZERO;
        }

        // Slammed into a wall?
        let lateral_stop = length_2d(primal) - length_2d(self.st.velocity);
        let mut slam = 0.0;
        if lateral_stop > self.p.max_safe_fall_speed * 2.0 {
            slam = 1.0;
        } else if lateral_stop > self.p.max_safe_fall_speed {
            slam = 0.85;
        }
        self.rough_landing_effects(slam);
        blocked
    }

    fn air_speed_cap(&self) -> f64 {
        if self.has_cond(MOVE_COND_SHIELD_CHARGE) {
            return TF_MAX_CHARGE_SPEED;
        }
        let mut cap = AIR_SPEED_CAP;
        if self.has_cond(MOVE_COND_PARACHUTE_ACTIVE) {
            cap *= TF_PARACHUTE_AIRCONTROL;
        }
        let mut control = self.st.attrs.air_control_mod;
        if self.has_cond(MOVE_COND_BLAST_JUMPING) {
            control *= self.st.attrs.blast_jump_air_control_mod;
        }
        if self.has_cond(MOVE_COND_ROCKETPACK) {
            cap *= 0.5;
        }
        cap * control
    }

    /// AirAccelerate: wish speed capped at 30, acceleration from the full wish.
    fn air_accelerate(&mut self, dir: Vec3, wishspeed: f64, accel: f64) {
        if self.st.dead || self.st.water_jump_time != 0.0 {
            return;
        }
        let mut wishspd = wishspeed;
        let cap = self.air_speed_cap();
        if wishspd > cap {
            wishspd = cap;
        }
        let current = dot(self.st.velocity, dir);
        let add_speed = wishspd - current;
        if add_speed <= 0.0 {
            return;
        }
        let mut accel_speed = accel * wishspeed * DT * self.st.surface_friction;
        if accel_speed > add_speed {
            accel_speed = add_speed;
        }
        let v = &mut self.st.velocity;
        v.x += accel_speed * dir.x;
        v.y += accel_speed * dir.y;
        v.z += accel_speed * dir.z;
    }

    /// AirMove.
    fn air_move(&mut self) {
        let (fwd, right) = self.flat_view_vectors();
        let wishvel = vec3(
            fwd.x * self.fmove + right.x * self.smove,
            fwd.y * self.fmove + right.y * self.smove,
            0.0,
        );
        let mut wishdir = wishvel;
        let mut wishspeed = normalize(&mut wishdir);
        if wishspeed != 0.0 && wishspeed > self.max_speed {
            wishspeed = self.max_speed;
        }
        let mut air_accel = self.p.sv_airaccelerate;
        let mut wall_slide = 0.0;
        if self.has_cond(MOVE_COND_AIR_CURRENT) {
            air_accel *= TF_AIRCURRENT_AIRCONTROL_MULT;
            wall_slide = js::min(js::max(1.0 - TF_AIRCURRENT_FRICTION_MULT, 0.0), 1.0);
        }
        self.air_accelerate(wishdir, wishspeed, air_accel);

        let pull = self.st.attrs.forward_pull;
        if pull > 0.0 {
            let max_speed = self.max_speed;
            let v = &mut self.st.velocity;
            v.x += fwd.x * pull;
            v.y += fwd.y * pull;
            if length_2d(*v) > max_speed {
                let s = max_speed / length_2d(*v);
                v.x *= s;
                v.y *= s;
            }
        }
        self.add_base_velocity();
        self.try_player_move(None, wall_slide);
        self.remove_base_velocity();
    }

    fn start_gravity(&mut self) {
        let g = self.gravity_scale();
        self.st.velocity.z -= g * self.p.gravity * 0.5 * DT;
        self.st.velocity.z += self.st.base_velocity.z * DT;
        self.st.base_velocity.z = 0.0;
        self.check_velocity();
    }

    fn finish_gravity(&mut self) {
        if self.st.water_jump_time != 0.0 {
            return;
        }
        let g = self.gravity_scale();
        self.st.velocity.z -= g * self.p.gravity * DT * 0.5;
        self.check_velocity();
    }

    /// Drop NaNs, clamp each axis to sv_maxvelocity.
    fn check_velocity(&mut self) {
        let max = self.p.sv_maxvelocity;
        let fix = |v: &mut f64| {
            if v.is_nan() {
                *v = 0.0;
            }
        };
        fix(&mut self.st.velocity.x);
        fix(&mut self.st.velocity.y);
        fix(&mut self.st.velocity.z);
        fix(&mut self.st.origin.x);
        fix(&mut self.st.origin.y);
        fix(&mut self.st.origin.z);
        let v = &mut self.st.velocity;
        for axis in [&mut v.x, &mut v.y, &mut v.z] {
            *axis = if *axis > max {
                max
            } else if *axis < -max {
                -max
            } else {
                *axis
            };
        }
    }

    fn can_air_dash(&self) -> bool {
        if self.has_cond(MOVE_COND_HALLOWEEN_SPEED_BOOST) {
            return true;
        }
        if self.st.class_index != TF_CLASS_SCOUT {
            return false;
        }
        if self.has_cond(MOVE_COND_SODAPOPPER_HYPE) {
            return self.st.air_dash < 5;
        }
        if self.st.air_dash >= self.st.attrs.air_dash_count {
            return false;
        }
        !self.st.attrs.air_dash_disabled
    }

    /// AirDash: the Scout's air jump replaces velocity outright.
    fn air_dash(&mut self) {
        let mut jump_mod = self.st.attrs.jump_height_mod;
        let reset = self.st.attrs.hype_resets_on_jump;
        if reset != 0.0 && !self.has_cond(MOVE_COND_SODAPOPPER_HYPE) {
            self.st.scout_hype = js::min(js::max(self.st.scout_hype - reset, 0.0), 100.0);
        }
        if self.st.attrs.agility_rune {
            jump_mod *= 1.8;
        }
        let dash_z = TF_AIRDASH_IMPULSE * jump_mod;
        let (fwd, right) = self.flat_view_vectors();
        self.st.velocity = vec3(
            fwd.x * self.fmove + right.x * self.smove,
            fwd.y * self.fmove + right.y * self.smove,
            dash_z,
        );
        self.st.air_dash += 1;
    }

    /// PreventBunnyJumping: cap jump-off speed at `factor` × max speed.
    fn prevent_bunny_jumping(&mut self, factor: f64) {
        let max_scaled = factor * self.st.max_speed;
        if max_scaled <= 0.0 {
            return;
        }
        let spd = length(self.st.velocity);
        if spd <= max_scaled {
            return;
        }
        let f = max_scaled / spd;
        let v = &mut self.st.velocity;
        v.x *= f;
        v.y *= f;
        v.z *= f;
    }

    /// CheckJumpButton under HL2_DLL: a share of the forward move added along the flat view.
    fn hl2_jump_boost(&mut self) {
        let (mut fwd, _, _) = angle_vectors(self.view_angles);
        fwd.z = 0.0;
        normalize(&mut fwd);
        let perc = if !self.cx.sprinting() && !self.st.ducked {
            0.5
        } else {
            0.1
        };
        let mut add = (self.fmove * perc).abs();
        let max_s = self.max_speed + self.max_speed * perc;
        let new_speed = add + length_2d(self.st.velocity);
        if new_speed > max_s {
            add -= new_speed - max_s;
        }
        if self.fmove < 0.0 {
            add *= -1.0;
        }
        self.st.velocity.x += fwd.x * add;
        self.st.velocity.y += fwd.y * add;
    }

    fn toggle_parachute(&mut self) {
        if self.old_buttons & IN_JUMP != 0 || !self.st.attrs.parachute {
            return;
        }
        if self.has_cond(MOVE_COND_PARACHUTE_ACTIVE) {
            self.st.conds &= !MOVE_COND_PARACHUTE_ACTIVE;
        } else if !self.on_ground()
            && !self.st.attrs.parachute_disabled
            && !self.has_cond(MOVE_COND_PARACHUTE_DEPLOYED)
        {
            self.st.conds |= MOVE_COND_PARACHUTE_ACTIVE | MOVE_COND_PARACHUTE_DEPLOYED;
        }
    }

    /// CheckJumpButton. True when a jump or air dash happened.
    fn check_jump_button(&mut self) -> bool {
        if self.st.dead || !self.check_water_jump_button() {
            return false;
        }
        // CTFPlayer::CanJump
        if self.has_cond(MOVE_COND_TAUNTING) || self.st.attrs.no_jump {
            return false;
        }
        let grounded = self.on_ground();
        let mut do_air_dash = false;
        self.toggle_parachute();

        // Cannot jump while ducked, unless a Scout in the air (TF only).
        if self.p.tf_rules
            && self.st.flags & FL_DUCKING != 0
            && !(self.st.class_index == TF_CLASS_SCOUT && !grounded)
        {
            return false;
        }
        if self.st.ducking && self.st.flags & FL_DUCKING != 0 {
            return false;
        }
        // Cannot jump again until the button has been released.
        if self.old_buttons & IN_JUMP != 0 {
            return false;
        }
        if !grounded {
            if self.can_air_dash() {
                do_air_dash = true;
            } else {
                self.old_buttons |= IN_JUMP;
                return false;
            }
        }
        if do_air_dash {
            self.air_dash();
            self.st.air_ducked = 0;
            self.cx.on_jump(self.st, true);
            return true;
        }

        let bunny_cap = self.p.bunny_jump_max_speed_factor.unwrap_or(if self.p.tf_rules {
            BUNNYJUMP_MAX_SPEED_FACTOR
        } else {
            0.0
        });
        if bunny_cap > 0.0 {
            self.prevent_bunny_jumping(bunny_cap);
        }

        if let Some(name) = self.st.surface_name.clone() {
            self.cx.on_footstep(self.st, &name, 1.0);
        }
        self.st.jumping = true;
        self.set_ground_entity(None);

        let ground_factor = if self.st.surface_name.is_some() {
            self.surface(&self.st.surface_name).jump_factor
        } else {
            1.0
        };
        let mut jump_mod = self.st.attrs.jump_height_mod;
        if self.st.attrs.agility_rune {
            jump_mod *= 1.8;
        }
        let mul = self.p.jump_impulse * jump_mod * ground_factor * self.cx.jump_impulse_scale();

        // Ducking sets the speed outright; standing adds to it.
        if self.st.ducking || self.st.flags & FL_DUCKING != 0 {
            self.st.velocity.z = mul;
        } else {
            self.st.velocity.z += mul;
        }
        if self.p.hl2_jump_boost {
            self.hl2_jump_boost();
        }
        self.finish_gravity();
        self.old_buttons |= IN_JUMP;
        self.cx.on_jump(self.st, false);
        true
    }

    /// CheckFalling.
    fn check_falling(&mut self) {
        if self.on_ground() && !self.st.dead && self.st.jumping {
            self.st.jumping = false;
        }
        if !self.on_ground() || self.st.fall_velocity <= 0.0 {
            return;
        }
        if !self.st.dead && self.st.fall_velocity >= self.p.fall_punch_threshold {
            let mut fvol = 0.5;
            if self.st.water_level <= 0 {
                // Landing on something moving down softens the impact.
                let g = self.entity_velocity(self.st.ground_entity);
                if g.z < 0.0 {
                    self.st.fall_velocity = js::max(0.1, self.st.fall_velocity + g.z);
                }
                if self.st.fall_velocity > self.p.max_safe_fall_speed {
                    let speed = self.st.fall_velocity;
                    self.cx.on_fall_damage(self.st, speed);
                    fvol = 1.0;
                } else if self.st.fall_velocity > self.p.max_safe_fall_speed / 2.0 {
                    fvol = 0.85;
                } else if self.st.fall_velocity < self.p.min_bounce_speed {
                    fvol = 0.0;
                }
            }
            self.rough_landing_effects(fvol);
        }
        let speed = self.st.fall_velocity;
        self.cx.on_land(self.st, speed);
        self.st.fall_velocity = 0.0;
    }

    /// PlayerRoughLandingEffects: a step sound and a view roll.
    fn rough_landing_effects(&mut self, volume: f64) {
        let mut fvol = volume;
        // Scouts only rumble when they take damage.
        if self.st.class_index == TF_CLASS_SCOUT && fvol < 1.0 {
            fvol = 0.0;
        }
        if fvol <= 0.0 {
            return;
        }
        self.st.step_sound_time = 400.0;
        if let Some(name) = self.st.surface_name.clone() {
            self.cx.on_footstep(self.st, &name, fvol);
        }
        self.st.punch_angle.z = self.st.fall_velocity * 0.013;
        if self.st.punch_angle.x > 8.0 {
            self.st.punch_angle.x = 8.0;
        }
    }

    /// UpdateStepSound.
    fn update_step_sound(&mut self) {
        if self.st.step_sound_time > 0.0 {
            self.st.step_sound_time = js::max(0.0, self.st.step_sound_time - FRAME_MSEC);
        }
        if self.st.step_sound_time > 0.0 || self.st.flags & FL_FROZEN != 0 {
            return;
        }
        if self.st.move_type == MOVETYPE_NOCLIP || self.st.move_type == MOVETYPE_OBSERVER {
            return;
        }
        let speed = length(self.st.velocity);
        let ground_speed = length_2d(self.st.velocity);
        let ms = self.st.max_speed;
        let ducked = self.st.flags & FL_DUCKING != 0;
        let (vel_walk, vel_run) = if ducked {
            let loser = self.has_cond(MOVE_COND_LOSER);
            (
                if loser { 0.0 } else { ms * 0.25 },
                if loser { 0.0 } else { ms * 0.3 },
            )
        } else {
            (ms * 0.3, ms * 0.8)
        };
        if speed < vel_walk || !(self.on_ground() && ground_speed > 0.0001) {
            return;
        }
        let walking = speed < vel_run;
        let name: std::sync::Arc<str>;
        let fvol;
        if self.st.water_level == WL_WAIST {
            if self.st.step_skip == 0 {
                self.st.step_skip += 1;
                return;
            }
            let was = self.st.step_skip;
            self.st.step_skip += 1;
            if was == 3 {
                self.st.step_skip = 0;
            }
            name = "wade".into();
            fvol = 0.65;
            self.st.step_sound_time = remap_clamped(ms, 200.0, 450.0, 600.0, 400.0);
        } else {
            if self.st.water_level == WL_FEET {
                name = "water".into();
            } else {
                match &self.st.surface_name {
                    Some(n) => name = n.clone(),
                    None => return,
                }
            }
            fvol = if walking { 0.2 } else { 0.5 };
            self.st.step_sound_time =
                remap_clamped(ms, 200.0, 450.0, 400.0, 200.0) + if walking { 100.0 } else { 0.0 };
        }
        if ducked {
            self.st.step_sound_time += 100.0;
        }
        self.cx.on_footstep(self.st, &name, fvol);
    }

    fn set_ducked_eye_offset(&mut self, frac: f64) {
        let more = self.p.duck_hull_min.z - self.p.hull_min.z;
        self.st.view_offset_z = (self.p.duck_view_z - more) * frac + self.stand_eye_height() * (1.0 - frac);
    }

    /// A third of the input when crouched on ground.
    fn handle_ducking_speed_crop(&mut self) {
        if !self.speed_cropped && self.st.flags & FL_DUCKING != 0 && self.on_ground() {
            let frac = self.p.duck_speed_fraction.unwrap_or(0.33333333);
            self.fmove *= frac;
            self.smove *= frac;
            self.umove *= frac;
            self.speed_cropped = true;
            if self.has_cond(MOVE_COND_LOSER) {
                self.fmove = 0.0;
                self.smove = 0.0;
                self.umove = 0.0;
            }
        }
    }

    /// Nudge up (or stay) out of a solid, up to 36 units.
    fn fix_crouch_stuck(&mut self, upward: bool) {
        if self.test_position(self.st.origin) == NO_ENTITY {
            return;
        }
        let was = self.st.origin;
        let dir = if upward { 1.0 } else { 0.0 };
        for _ in 0..36 {
            self.st.origin.z += dir;
            if self.test_position(self.st.origin) == NO_ENTITY {
                return;
            }
        }
        self.st.origin = was;
    }

    /// Room for the standing hull (lowered by 20 in the air).
    fn can_unduck(&mut self) -> bool {
        let mut to = self.st.origin;
        if !self.on_ground() {
            to.z -= self.duck_hull_delta_z();
        }
        let saved = self.st.ducked;
        self.st.ducked = false;
        let tr = self.trace(self.st.origin, to, self.solid_mask());
        self.st.ducked = saved;
        !(tr.start_solid || tr.fraction != 1.0)
    }

    fn finish_duck(&mut self) {
        if self.st.flags & FL_DUCKING != 0 {
            return;
        }
        self.st.flags |= FL_DUCKING;
        self.st.ducked = true;
        self.st.ducking = false;
        self.st.view_offset_z = self.p.duck_view_z;
        if self.on_ground() {
            self.st.origin.z -= self.p.duck_hull_min.z - self.p.hull_min.z;
        } else {
            self.st.origin.z += self.duck_hull_delta_z();
        }
        self.fix_crouch_stuck(true);
        self.categorize_position();
    }

    fn finish_unduck(&mut self) {
        if self.on_ground() {
            self.st.origin.z += self.p.duck_hull_min.z - self.p.hull_min.z;
        } else {
            self.st.origin.z -= self.duck_hull_delta_z();
        }
        self.st.ducked = false;
        self.st.flags &= !FL_DUCKING;
        self.st.ducking = false;
        self.st.view_offset_z = self.stand_eye_height();
        self.st.duck_time = 0.0;
        self.categorize_position();
    }

    /// No ducking in water, a re-duck lockout, two air ducks.
    fn duck_overrides(&mut self) {
        let grounded = self.on_ground();
        if (self.st.water_level >= WL_FEET && !grounded) || self.st.water_level >= WL_EYES {
            self.buttons &= !IN_DUCK;
        }
        if !self.p.tf_rules {
            return;
        }
        if self.cx.curtime() < self.st.duck_timer && grounded {
            self.buttons &= !IN_DUCK;
        }
        if self.st.ducked && self.st.ducking {
            self.buttons &= !IN_DUCK;
        }
        if !grounded && self.st.air_ducked >= TF_AIRDUCKED_COUNT {
            self.buttons &= !IN_DUCK;
        }
    }

    fn on_duck(&mut self, pressed: u32) {
        let in_air = !self.on_ground();
        let in_duck = self.st.flags & FL_DUCKING != 0;
        if pressed & IN_DUCK != 0 && !in_duck {
            self.st.duck_time = GAMEMOVEMENT_DUCK_TIME;
            self.st.ducking = true;
        }
        if self.st.ducking {
            let secs = js::max(0.0, GAMEMOVEMENT_DUCK_TIME - self.st.duck_time) * 0.001;
            if secs > self.p.time_to_duck || in_duck || in_air {
                self.finish_duck();
            } else {
                self.set_ducked_eye_offset(simple_spline(secs / self.p.time_to_duck));
            }
        }
    }

    fn on_unduck(&mut self, released: u32) {
        let in_air = !self.on_ground();
        let in_duck = self.st.flags & FL_DUCKING != 0;
        if released & IN_DUCK != 0 {
            self.st.duck_timer = self.cx.curtime() + TF_TIME_TO_DUCK;
            if in_air {
                self.st.air_ducked += 1;
            }
        }
        if released & IN_DUCK != 0 {
            if in_duck {
                self.st.duck_time = GAMEMOVEMENT_DUCK_TIME;
            } else if self.st.ducking && !self.st.ducked {
                // Released before fully ducked: reverse from the same eye height.
                let unduck_ms = 1000.0 * self.p.time_to_unduck;
                let duck_ms = 1000.0 * self.p.time_to_duck;
                let elapsed = GAMEMOVEMENT_DUCK_TIME - self.st.duck_time;
                let frac = elapsed / duck_ms;
                self.st.duck_time = GAMEMOVEMENT_DUCK_TIME - unduck_ms + frac * unduck_ms;
            }
        }
        if self.can_unduck() {
            if self.st.ducking || self.st.ducked {
                let secs = js::max(0.0, GAMEMOVEMENT_DUCK_TIME - self.st.duck_time) * 0.001;
                if secs > self.p.time_to_unduck || in_air {
                    self.finish_unduck();
                } else {
                    self.set_ducked_eye_offset(simple_spline(1.0 - secs / self.p.time_to_unduck));
                    self.st.ducking = true;
                }
            }
        } else if self.st.duck_time != GAMEMOVEMENT_DUCK_TIME {
            // Under something: stay ducked and restart the timer for when we get out.
            self.set_ducked_eye_offset(1.0);
            self.st.duck_time = GAMEMOVEMENT_DUCK_TIME;
            self.st.ducked = true;
            self.st.ducking = false;
            self.st.flags |= FL_DUCKING;
        }
    }

    /// CTFGameMovement::Duck.
    fn duck(&mut self) {
        self.duck_overrides();
        let changed = self.old_buttons ^ self.buttons;
        let pressed = changed & self.buttons;
        let released = changed & self.old_buttons;
        if self.buttons & IN_DUCK != 0 {
            self.old_buttons |= IN_DUCK;
        } else {
            self.old_buttons &= !IN_DUCK;
        }
        let stand_eye = self.stand_eye_height();
        if self.st.dead {
            self.st.view_offset_z = stand_eye;
            return;
        }
        self.handle_ducking_speed_crop();
        let in_duck = self.st.flags & FL_DUCKING != 0;
        if self.buttons & IN_DUCK != 0 || self.st.ducking || in_duck {
            if self.buttons & IN_DUCK != 0 && !self.st.attrs.no_duck {
                self.on_duck(pressed);
            } else {
                self.on_unduck(released);
            }
        } else if (self.st.view_offset_z - stand_eye).abs() > 0.1 {
            // Self-heal a view height left at the ducked height.
            self.set_ducked_eye_offset(0.0);
        }
    }

    /// FullNoClipMove: fly through everything.
    fn full_noclip_move(&mut self, factor: f64, max_accel: f64) {
        let max_speed = SV_MAXSPEED * factor;
        let (mut fwd, mut right, _) = angle_vectors(self.view_angles);
        let mut f = factor;
        if self.buttons & IN_SPEED != 0 {
            f /= 2.0;
        }
        let fm = self.fmove * f;
        let sm = self.smove * f;
        normalize(&mut fwd);
        normalize(&mut right);
        let mut wishvel = vec3(
            fwd.x * fm + right.x * sm,
            fwd.y * fm + right.y * sm,
            fwd.z * fm + right.z * sm + self.umove * f,
        );
        let mut wishdir = wishvel;
        let mut wishspeed = normalize(&mut wishdir);
        if wishspeed > max_speed {
            let s = max_speed / wishspeed;
            wishvel.x *= s;
            wishvel.y *= s;
            wishvel.z *= s;
            wishspeed = max_speed;
        }
        if max_accel > 0.0 {
            self.accelerate(wishdir, wishspeed, max_accel);
            let spd = length(self.st.velocity);
            if spd < 1.0 {
                self.st.velocity = ZERO;
                return;
            }
            // Bleed off speed, at least a quarter of max speed's worth.
            let control = if spd < max_speed / 4.0 { max_speed / 4.0 } else { spd };
            let drop = control * self.p.sv_friction * self.st.surface_friction * DT;
            let s = js::max(0.0, spd - drop) / spd;
            let v = &mut self.st.velocity;
            v.x *= s;
            v.y *= s;
            v.z *= s;
        } else {
            self.st.velocity = wishvel;
        }
        self.st.origin.x += self.st.velocity.x * DT;
        self.st.origin.y += self.st.velocity.y * DT;
        self.st.origin.z += self.st.velocity.z * DT;
        if max_accel < 0.0 {
            self.st.velocity = ZERO;
        }
    }

    fn full_observer_move(&mut self) {
        if self.st.observer_mode != OBS_MODE_ROAMING {
            return;
        }
        self.full_noclip_move(SV_SPECSPEED, SV_SPECACCELERATE);
    }
}

/// ClipVelocity: slide `v` along a plane.
fn clip_velocity(v: Vec3, normal: Vec3, overbounce: f64, redirect: f64) -> Vec3 {
    let into = dot(v, normal);
    let backoff = into * overbounce;
    let mut out = vec3(
        v.x - normal.x * backoff,
        v.y - normal.y * backoff,
        v.z - normal.z * backoff,
    );
    // Make sure we aren't still moving through the plane.
    let adjust = dot(out, normal);
    if adjust < 0.0 {
        out.x -= normal.x * adjust;
        out.y -= normal.y * adjust;
        out.z -= normal.z * adjust;
    }
    if redirect > 0.0 {
        let len = length(out);
        if len > 0.0 {
            let s = (-1.0 * into * redirect + len) / len;
            out.x *= s;
            out.y *= s;
            out.z *= s;
        }
    }
    out
}
