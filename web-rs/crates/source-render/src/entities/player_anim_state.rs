//! Third-person player animation selection (render/entities/player-anim-state.ts): CMultiPlayerAnimState and
//! CTFPlayerAnimState over networked state. It decides activities, pose parameters, the feet yaw and gesture
//! requests; `player_renderer` plays them through an Animator.

pub use super::acttables::translate_activity;
use super::animator::{GESTURE_SLOT_ATTACK_AND_RELOAD, GESTURE_SLOT_FLINCH, GESTURE_SLOT_GRENADE, GESTURE_SLOT_JUMP};
use source_formats::math::js;

pub const MOVING_MINIMUM_SPEED: f64 = 0.5;
/// Airwalk when rising faster than this.
pub const AIRWALK_RISE_SPEED: f64 = 300.0;
/// Feet catch the eyes when they differ by more than this standing still.
pub const MAX_BODY_YAW: f64 = 45.0;
pub const BODY_YAW_RATE: f64 = 720.0;
const FADE_TURN_DEGREES: f64 = 60.0;
/// move_x and move_y approach their goal at this many units a second.
pub const MOVE_POSE_RATE: f64 = 6.0;
/// And body_yaw and body_pitch at this many degrees a second.
pub const AIM_POSE_RATE: f64 = BODY_YAW_RATE;

// PlayerAnimEvent_t.
pub const PLAYERANIMEVENT_ATTACK_PRIMARY: i32 = 0;
pub const PLAYERANIMEVENT_ATTACK_SECONDARY: i32 = 1;
pub const PLAYERANIMEVENT_ATTACK_GRENADE: i32 = 2;
pub const PLAYERANIMEVENT_RELOAD: i32 = 3;
pub const PLAYERANIMEVENT_RELOAD_LOOP: i32 = 4;
pub const PLAYERANIMEVENT_RELOAD_END: i32 = 5;
pub const PLAYERANIMEVENT_JUMP: i32 = 6;
pub const PLAYERANIMEVENT_SWIM: i32 = 7;
pub const PLAYERANIMEVENT_DIE: i32 = 8;
pub const PLAYERANIMEVENT_FLINCH_CHEST: i32 = 9;
pub const PLAYERANIMEVENT_SPAWN: i32 = 11;
pub const PLAYERANIMEVENT_CUSTOM_GESTURE: i32 = 20;
pub const PLAYERANIMEVENT_ATTACK_PRE: i32 = 23;
pub const PLAYERANIMEVENT_ATTACK_POST: i32 = 24;
pub const PLAYERANIMEVENT_DOUBLEJUMP: i32 = 27;

// The conditions this reads (ETFCond).
const TF_COND_AIMING: u32 = 0;
const TF_COND_ZOOMED: u32 = 1;

/// `cur` moved toward `goal` by at most `step`.
pub fn approach(goal: f64, cur: f64, step: f64) -> f64 {
    let d = goal - cur;
    if d > step {
        cur + step
    } else if d < -step {
        cur - step
    } else {
        goal
    }
}

pub fn angle_normalize(mut a: f64) -> f64 {
    a %= 360.0;
    if a > 180.0 {
        a -= 360.0;
    }
    if a < -180.0 {
        a += 360.0;
    }
    a
}

/// `approach` for angles in degrees, the short way round.
pub fn approach_angle(goal: f64, cur: f64, step: f64) -> f64 {
    let d = angle_normalize(goal - cur);
    if d > step {
        angle_normalize(cur + step)
    } else if d < -step {
        angle_normalize(cur - step)
    } else {
        goal
    }
}

/// ConvergeYawAngles.
pub fn converge_yaw(goal: f64, rate: f64, dt: f64, mut current: f64) -> f64 {
    let mut delta = goal - current;
    let delta_abs = delta.abs();
    delta = angle_normalize(delta);
    let scale = (delta_abs / FADE_TURN_DEGREES).clamp(0.01, 1.0);
    let step = rate * dt * scale;
    if delta_abs < step {
        current = goal;
    } else {
        current += step * if delta < 0.0 { -1.0 } else { 1.0 };
    }
    angle_normalize(current)
}

pub struct PlayerAnimInput<'a> {
    /// Seconds, any monotonic clock.
    pub time: f64,
    pub dt: f64,
    /// Source velocity.
    pub vx: f64,
    pub vy: f64,
    pub vz: f64,
    pub on_ground: bool,
    pub ducked: bool,
    /// WL_*; swimming from 2.
    pub water_level: i32,
    pub eye_yaw: f64,
    pub eye_pitch: f64,
    /// TF_COND bit test.
    pub in_cond: &'a dyn Fn(u32) -> bool,
    /// The weapon's role suffix, empty for none.
    pub suffix: &'a str,
    pub is_minigun: bool,
    pub is_sniper_rifle: bool,
    /// Whether the model has an activity.
    pub has_activity: &'a dyn Fn(&str) -> bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GestureRequest {
    pub slot: usize,
    /// Translated.
    pub activity: String,
    pub auto_kill: bool,
    /// Restart only if not already playing (minigun fire).
    pub if_not_playing: bool,
}

/// Per-player state (CTFPlayerAnimState's members).
#[derive(Clone, Debug)]
pub struct TfPlayerAnimState {
    pub jumping: bool,
    pub first_jump_frame: bool,
    pub jump_start_time: f64,
    pub in_air_walk: bool,
    pub in_swim: bool,
    pub first_swim_frame: bool,
    pub hold_deployed_until: f64,
    pub estimate_yaw: f64,
    pub goal_feet_yaw: f64,
    pub current_feet_yaw: f64,
    pub last_aim_turn_time: f64,
    pub force_aim_yaw: bool,
    /// Set when the main sequence must restart.
    pub restart_main: bool,
    pub main_activity: String,
    pub translated_main: String,
    /// Pose parameters: `compute_*` write their goals here, `update` leaves the smoothed values.
    pub move_x: f64,
    pub move_y: f64,
    pub body_yaw: f64,
    pub body_pitch: f64,
    smooth: Option<[f64; 4]>,
    /// Gestures to start this frame.
    pub gestures: Vec<GestureRequest>,
}

impl Default for TfPlayerAnimState {
    fn default() -> Self {
        TfPlayerAnimState {
            jumping: false,
            first_jump_frame: false,
            jump_start_time: 0.0,
            in_air_walk: false,
            in_swim: false,
            first_swim_frame: true,
            hold_deployed_until: 0.0,
            estimate_yaw: 0.0,
            goal_feet_yaw: 0.0,
            current_feet_yaw: 0.0,
            last_aim_turn_time: 0.0,
            force_aim_yaw: false,
            restart_main: false,
            main_activity: "ACT_MP_STAND_IDLE".to_owned(),
            translated_main: "ACT_MP_STAND_IDLE".to_owned(),
            move_x: 0.0,
            move_y: 0.0,
            body_yaw: 0.0,
            body_pitch: 0.0,
            smooth: None,
            gestures: Vec::new(),
        }
    }
}

impl TfPlayerAnimState {
    pub fn reset(&mut self, eye_yaw: f64) {
        self.jumping = false;
        self.in_air_walk = false;
        self.in_swim = false;
        self.first_swim_frame = true;
        self.hold_deployed_until = 0.0;
        self.estimate_yaw = eye_yaw;
        self.goal_feet_yaw = eye_yaw;
        self.current_feet_yaw = eye_yaw;
        self.last_aim_turn_time = 0.0;
        self.gestures.clear();
        self.smooth = None;
    }

    /// Moves the posed parameters toward this frame's goals at their rates. The first after a reset takes them.
    pub fn smooth_pose_params(&mut self, dt: f64) {
        let goals = [self.move_x, self.move_y, self.body_yaw, self.body_pitch];
        let s = self.smooth.get_or_insert(goals);
        if dt > 0.0 {
            let m = MOVE_POSE_RATE * dt;
            let a = AIM_POSE_RATE * dt;
            s[0] = approach(goals[0], s[0], m);
            s[1] = approach(goals[1], s[1], m);
            s[2] = approach_angle(goals[2], s[2], a);
            s[3] = approach_angle(goals[3], s[3], a);
        }
        [self.move_x, self.move_y, self.body_yaw, self.body_pitch] = *s;
    }

    fn is_aiming(inp: &PlayerAnimInput) -> bool {
        (inp.in_cond)(TF_COND_AIMING)
    }

    fn in_duck(inp: &PlayerAnimInput) -> bool {
        inp.ducked && (inp.has_activity)(translate_activity("ACT_MP_CROUCHWALK", inp.suffix))
    }

    fn push(&mut self, slot: usize, activity: &str, auto_kill: bool) {
        self.gestures.push(GestureRequest { slot, activity: activity.to_owned(), auto_kill, if_not_playing: false });
    }

    /// HandleJumping.
    fn handle_jumping(&mut self, inp: &PlayerAnimInput) -> Option<&'static str> {
        let duck = Self::in_duck(inp);
        if inp.is_minigun && Self::is_aiming(inp) {
            return None; // a firing heavy never jumps or airwalks
        }
        let mut act = None;
        if (inp.vz > AIRWALK_RISE_SPEED || self.in_air_walk) && !duck {
            if inp.on_ground && self.in_air_walk {
                self.in_air_walk = false;
                self.restart_main = true;
                self.push(GESTURE_SLOT_JUMP, translate_activity("ACT_MP_JUMP_LAND", inp.suffix), true);
            } else if inp.water_level >= 2 {
                self.in_air_walk = false;
                self.restart_main = true;
            } else if !inp.on_ground {
                act = Some("ACT_MP_AIRWALK");
                self.in_air_walk = true;
            }
        } else if self.jumping {
            if self.first_jump_frame {
                self.first_jump_frame = false;
                self.restart_main = true;
            }
            if inp.water_level >= 2 {
                self.jumping = false;
                self.restart_main = true;
            } else if inp.time - self.jump_start_time > 0.2 && inp.on_ground {
                self.jumping = false;
                self.restart_main = true;
                self.push(GESTURE_SLOT_JUMP, translate_activity("ACT_MP_JUMP_LAND", inp.suffix), true);
            }
            if self.jumping {
                act =
                    Some(if inp.time - self.jump_start_time > 0.5 { "ACT_MP_JUMP_FLOAT" } else { "ACT_MP_JUMP_START" });
            }
        }
        if self.jumping || self.in_air_walk { act } else { None }
    }

    /// HandleDucking.
    fn handle_ducking(&self, inp: &PlayerAnimInput, speed: f64) -> Option<&'static str> {
        if !Self::in_duck(inp) {
            return None;
        }
        let aiming = Self::is_aiming(inp);
        Some(if speed < MOVING_MINIMUM_SPEED {
            if aiming || self.hold_deployed_until > inp.time {
                "ACT_MP_CROUCH_DEPLOYED_IDLE"
            } else {
                "ACT_MP_CROUCH_IDLE"
            }
        } else if aiming && !inp.is_minigun {
            "ACT_MP_CROUCH_DEPLOYED"
        } else {
            "ACT_MP_CROUCHWALK"
        })
    }

    /// HandleSwimming.
    fn handle_swimming(&mut self, inp: &PlayerAnimInput) -> Option<&'static str> {
        if inp.water_level >= 2 {
            if self.first_swim_frame {
                self.restart_main = true;
                self.first_swim_frame = false;
            }
            self.in_swim = true;
            let zoomed = inp.is_sniper_rifle && (inp.in_cond)(TF_COND_ZOOMED);
            if Self::is_aiming(inp) && (inp.is_minigun || zoomed) {
                return Some("ACT_MP_SWIM_DEPLOYED");
            }
            return Some("ACT_MP_SWIM");
        }
        self.in_swim = false;
        self.first_swim_frame = true;
        None
    }

    /// HandleMoving.
    fn handle_moving(&mut self, inp: &PlayerAnimInput, speed: f64) -> &'static str {
        let moving = speed > MOVING_MINIMUM_SPEED;
        if moving {
            self.hold_deployed_until = 0.0;
        }
        if Self::is_aiming(inp) {
            if moving { "ACT_MP_DEPLOYED" } else { "ACT_MP_DEPLOYED_IDLE" }
        } else if self.hold_deployed_until > inp.time {
            "ACT_MP_DEPLOYED_IDLE"
        } else if moving {
            "ACT_MP_RUN"
        } else {
            "ACT_MP_STAND_IDLE"
        }
    }

    /// CalcMainActivity.
    pub fn calc_main_activity(&mut self, inp: &PlayerAnimInput) -> &'static str {
        let speed = js::hypot(&[inp.vx, inp.vy]);
        if let Some(a) = self.handle_jumping(inp) {
            return a;
        }
        if let Some(a) = self.handle_ducking(inp, speed) {
            return a;
        }
        if let Some(a) = self.handle_swimming(inp) {
            return a;
        }
        self.handle_moving(inp, speed)
    }

    /// Base to model activity: the swim translation, then the weapon's table (TranslateActivity).
    pub fn translate(&self, base: &str, inp: &PlayerAnimInput) -> String {
        let act = match base {
            "ACT_MP_ATTACK_STAND_PRIMARYFIRE" if self.in_swim => "ACT_MP_ATTACK_SWIM_PRIMARYFIRE",
            "ACT_MP_ATTACK_STAND_SECONDARYFIRE" if self.in_swim => "ACT_MP_ATTACK_SWIM_SECONDARYFIRE",
            "ACT_MP_ATTACK_STAND_GRENADE" if self.in_swim => "ACT_MP_ATTACK_SWIM_GRENADE",
            "ACT_MP_RELOAD_STAND" if self.in_swim => "ACT_MP_RELOAD_SWIM",
            other => other,
        };
        let t = translate_activity(act, inp.suffix);
        if (inp.has_activity)(t) { t.to_owned() } else { act.to_owned() }
    }

    /// EstimateYaw.
    fn estimate_yaw_update(&mut self, inp: &PlayerAnimInput, entity_yaw: f64) {
        if inp.dt <= 0.0 {
            return;
        }
        if inp.vx == 0.0 && inp.vy == 0.0 {
            let mut d = angle_normalize(entity_yaw - self.estimate_yaw);
            d *= if inp.dt < 0.25 { inp.dt * 4.0 } else { inp.dt };
            self.estimate_yaw = angle_normalize(self.estimate_yaw + d);
        } else {
            self.estimate_yaw = ((js::atan2(inp.vy, inp.vx) * 180.0) / std::f64::consts::PI).clamp(-180.0, 180.0);
        }
    }

    /// ComputePoseParam_MoveYaw (9-way). `ground_speed_at(x, y)` is the main sequence's ground speed there.
    pub fn compute_move_yaw(
        &mut self,
        inp: &PlayerAnimInput,
        entity_yaw: f64,
        ground_speed_at: &mut dyn FnMut(f64, f64) -> f64,
    ) {
        self.estimate_yaw_update(inp, entity_yaw);
        let speed = js::hypot(&[inp.vx, inp.vy]);
        if speed <= MOVING_MINIMUM_SPEED {
            self.move_x = 0.0;
            self.move_y = 0.0;
            return;
        }
        let yaw = angle_normalize(-(angle_normalize(inp.eye_yaw) - self.estimate_yaw));
        let mut x = js::cos((yaw * std::f64::consts::PI) / 180.0);
        let mut y = -js::sin((yaw * std::f64::consts::PI) / 180.0);
        let inv = x.abs().max(y.abs());
        if inv != 0.0 {
            x /= inv;
            y /= inv;
        }
        let max_speed = ground_speed_at(x, y);
        if max_speed > speed {
            x *= speed / max_speed;
            y *= speed / max_speed;
        }
        self.move_x = x;
        self.move_y = y;
    }

    /// ComputePoseParam_AimYaw: the feet lag and the torso twists.
    pub fn compute_aim_yaw(&mut self, inp: &PlayerAnimInput) {
        let moving = js::hypot(&[inp.vx, inp.vy, inp.vz]) > 1.0;
        let eye_yaw = angle_normalize(inp.eye_yaw);
        if moving || self.force_aim_yaw {
            self.goal_feet_yaw = eye_yaw;
        } else if self.last_aim_turn_time <= 0.0 {
            self.goal_feet_yaw = eye_yaw;
            self.current_feet_yaw = eye_yaw;
            self.last_aim_turn_time = inp.time;
        } else {
            let d = angle_normalize(self.goal_feet_yaw - eye_yaw);
            if d.abs() > MAX_BODY_YAW {
                self.goal_feet_yaw += MAX_BODY_YAW * if d > 0.0 { -1.0 } else { 1.0 };
            }
        }
        self.goal_feet_yaw = angle_normalize(self.goal_feet_yaw);
        if self.goal_feet_yaw != self.current_feet_yaw {
            if self.force_aim_yaw {
                self.current_feet_yaw = self.goal_feet_yaw;
            } else {
                self.current_feet_yaw = converge_yaw(self.goal_feet_yaw, BODY_YAW_RATE, inp.dt, self.current_feet_yaw);
                self.last_aim_turn_time = inp.time;
            }
        }
        self.body_yaw = -angle_normalize(eye_yaw - self.current_feet_yaw);
        self.force_aim_yaw = false;
    }

    /// ComputePoseParam_AimPitch.
    pub fn compute_aim_pitch(&mut self, inp: &PlayerAnimInput) {
        self.body_pitch = -angle_normalize(inp.eye_pitch);
    }

    fn start_jump(&mut self, time: f64) {
        self.jumping = true;
        self.first_jump_frame = true;
        self.jump_start_time = time;
        self.restart_main = true;
    }

    /// DoAnimationEvent: gesture requests.
    pub fn do_animation_event(&mut self, event: i32, inp: &PlayerAnimInput) {
        let duck = Self::in_duck(inp);
        let by_pose = |swim: bool, what: &str| {
            let pose = if swim {
                "SWIM"
            } else if duck {
                "CROUCH"
            } else {
                "STAND"
            };
            format!("ACT_MP_ATTACK_{pose}_{what}")
        };
        let g = |this: &mut Self, base: &str, auto_kill: bool, if_not_playing: bool| {
            let activity = this.translate(base, inp);
            this.gestures.push(GestureRequest {
                slot: GESTURE_SLOT_ATTACK_AND_RELOAD,
                activity,
                auto_kill,
                if_not_playing,
            });
        };
        match event {
            PLAYERANIMEVENT_ATTACK_PRIMARY => {
                if inp.is_minigun {
                    let base = by_pose(self.in_swim, "PRIMARYFIRE");
                    g(self, &base, true, true);
                } else if inp.is_sniper_rifle && (inp.in_cond)(TF_COND_ZOOMED) {
                    let base = if duck {
                        "ACT_MP_ATTACK_CROUCH_PRIMARYFIRE_DEPLOYED"
                    } else {
                        "ACT_MP_ATTACK_STAND_PRIMARYFIRE_DEPLOYED"
                    };
                    g(self, base, true, false);
                    self.hold_deployed_until = inp.time + 2.0;
                } else {
                    let base = by_pose(false, "PRIMARYFIRE");
                    g(self, &base, true, false);
                }
            }
            PLAYERANIMEVENT_ATTACK_SECONDARY => {
                let base = by_pose(inp.water_level >= 2, "SECONDARYFIRE");
                g(self, &base, true, false);
            }
            PLAYERANIMEVENT_ATTACK_GRENADE => {
                let a = self.translate("ACT_MP_ATTACK_STAND_GRENADE", inp);
                self.push(GESTURE_SLOT_GRENADE, &a, true);
            }
            PLAYERANIMEVENT_ATTACK_PRE => {
                let base = by_pose(self.in_swim && inp.is_minigun, "PREFIRE");
                g(self, &base, inp.is_minigun, false);
            }
            PLAYERANIMEVENT_ATTACK_POST => {
                let base = by_pose(self.in_swim && inp.is_minigun, "POSTFIRE");
                g(self, &base, true, false);
            }
            PLAYERANIMEVENT_RELOAD | PLAYERANIMEVENT_RELOAD_LOOP | PLAYERANIMEVENT_RELOAD_END => {
                let tail = match event {
                    PLAYERANIMEVENT_RELOAD_LOOP => "_LOOP",
                    PLAYERANIMEVENT_RELOAD_END => "_END",
                    _ => "",
                };
                let pose = if self.in_air_walk {
                    "AIRWALK"
                } else if inp.ducked {
                    "CROUCH"
                } else if self.in_swim {
                    "SWIM"
                } else {
                    "STAND"
                };
                g(self, &format!("ACT_MP_RELOAD_{pose}{tail}"), true, false);
            }
            PLAYERANIMEVENT_JUMP => self.start_jump(inp.time),
            PLAYERANIMEVENT_DOUBLEJUMP => {
                if !self.jumping {
                    self.start_jump(inp.time);
                }
                self.in_air_walk = false;
                self.push(GESTURE_SLOT_JUMP, "ACT_MP_DOUBLEJUMP", true);
            }
            PLAYERANIMEVENT_SPAWN => self.reset(inp.eye_yaw),
            PLAYERANIMEVENT_FLINCH_CHEST => {
                let a = self.translate("ACT_MP_GESTURE_FLINCH", inp);
                self.push(GESTURE_SLOT_FLINCH, &a, true);
            }
            _ => {}
        }
    }

    /// One update: the main activity, then the pose parameters. Returns the feet yaw to draw at.
    pub fn update(
        &mut self,
        inp: &PlayerAnimInput,
        entity_yaw: f64,
        ground_speed_at: &mut dyn FnMut(f64, f64) -> f64,
    ) -> f64 {
        self.main_activity = self.calc_main_activity(inp).to_owned();
        self.translated_main = self.translate(&self.main_activity, inp);
        self.compute_move_yaw(inp, entity_yaw, ground_speed_at);
        self.compute_aim_pitch(inp);
        self.compute_aim_yaw(inp);
        self.smooth_pose_params(inp.dt);
        self.current_feet_yaw
    }
}
