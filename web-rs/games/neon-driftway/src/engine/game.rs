//! `lib/neon-driftway/game.ts`, function for function, in its order of draws and of sums. The names of the state are
//! those `trace.ts` writes.

use kit::data::Text;
use kit::js::mulberry32;
use serde::{Deserialize, Serialize};

use super::assist::{self, Flags};
use super::constants::*;
use super::tables::{Behavior, Entry, Kind, Level};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    #[default]
    Menu,
    Countdown,
    Playing,
    Paused,
    GameOver,
    LevelComplete,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Input {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    /// Analog steering, -1 to 1: head steering in a viewer.
    pub steer: f64,
    pub boost: bool,
    pub pause: bool,
    pub restart: bool,
    pub ability: bool,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Car {
    pub x: f64,
    pub vx: f64,
    pub width: f64,
    pub length: f64,
    pub height: f64,
    pub speed: f64,
    pub yaw: f64,
    pub roll: f64,
    pub pitch: f64,
    pub hp: i32,
    pub max_hp: i32,
    pub invincible_until: f64,
    pub boost_meter: f64,
    pub ability_charges: i32,
    pub body_color: Text,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Obstacle {
    pub id: u32,
    pub active: bool,
    pub x: f64,
    pub z: f64,
    pub width: f64,
    pub height: f64,
    pub length: f64,
    #[serde(rename = "type")]
    pub kind: Kind,
    pub lane: i32,
    pub vx: f64,
    pub speed: f64,
    pub color: Text,
    pub damage: i32,
    pub behavior: Behavior,
    pub signaling: bool,
    pub signal_timer: f64,
    pub target_lane: i32,
    pub close_called: bool,
    pub is_traffic: bool,
    pub grip_penalty: f64,
    pub drift_impulse: f64,
    pub yaw: f64,
    pub spin: f64,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Particle {
    pub active: bool,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub vx: f64,
    pub vy: f64,
    pub vz: f64,
    pub life: f64,
    pub max_life: f64,
    pub color: Text,
    pub size: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Popup {
    pub text: String,
    pub anchor: f64,
    pub life: f64,
    pub max_life: f64,
    pub color: Text,
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunStats {
    pub score: f64,
    pub distance: f64,
    pub time_survived_ms: f64,
    pub max_speed: f64,
    pub close_calls: u32,
    pub level: u8,
}

/// Another car on the road: a racer of the lobby, or the ghost.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Remote {
    pub id: String,
    pub name: String,
    pub x: f64,
    pub speed: f64,
    pub distance: f64,
    pub score: f64,
    pub lane: i32,
    pub prev_x: f64,
    pub target_x: f64,
    pub prev_distance: f64,
    pub target_distance: f64,
    /// Milliseconds since 1970.
    pub last_update: f64,
}

/// What can be done to the engine: its one door for the traces.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Act {
    Start {
        level: u8,
        seed: u32,
    },
    /// `update(dt, input)`, so many times.
    Step {
        dt: f64,
        input: Input,
        frames: u32,
    },
    Pause,
    Resume,
    Continue,
    Slowdown,
    Assist(Flags),
    Multiplayer(bool),
    /// A run made strong or far along, for the traces alone.
    Skip {
        distance: f64,
        hp: i32,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Engine {
    pub state: Phase,
    pub level_id: u8,
    pub car: Car,
    pub obstacles: Vec<Obstacle>,
    pub particles: Vec<Particle>,
    pub popups: Vec<Popup>,
    pub elapsed_ms: f64,
    pub countdown_timer: f64,
    pub score: f64,
    pub distance: f64,
    pub close_calls: u32,
    pub close_call_streak: i32,
    pub last_close_call_time: f64,
    pub streak_multiplier: f64,
    pub grip: f64,
    pub grip_timer: f64,
    pub headlight_flicker_dim: bool,
    pub flicker_timer: f64,
    pub assist: Flags,
    pub spawn_timer: f64,
    pub boost_spawn_timer: f64,
    pub world_z: f64,
    pub shake_x: f64,
    pub shake_y: f64,
    pub shake_magnitude: f64,
    pub shake_duration: f64,
    pub shake_timer: f64,
    pub max_speed: f64,
    pub speed_sum: f64,
    pub speed_samples: u32,
    /// The seeded generator that lays the road.
    pub rng: i32,
    pub seed: u32,
    pub continued_endless: bool,
    pub prev_pause: bool,
    pub is_multiplayer: bool,
    pub is_slowed: bool,
    pub slow_until: f64,
    pub ability_spawn_timer: f64,
    /// `Math.random()` of sparks, splashes and shake.
    pub noise: i32,
    /// Not the rules': who else is on the road.
    #[serde(skip)]
    pub remote: Vec<Remote>,
}

const ABILITY_SPAWN_MIN_ELAPSED: f64 = 10_000.0;
const ABILITY_SPAWN_GUARANTEE_INTERVAL: f64 = 15_000.0;
const MAX_ABILITY_CHARGES: i32 = 3;

/// `lerp` with `t` held to 1.
fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t.min(1.0)
}

/// `clamp` of `lib/core/math`: `min(max(v, lo), hi)`, which a bound the wrong way round does not break.
fn clamp(v: f64, lo: f64, hi: f64) -> f64 {
    v.max(lo).min(hi)
}

/// `Math.sin` and `Math.cos` to single precision. Their last bits differ between one machine's library and another's,
/// V8's included; to this precision they agree, and `trace.ts` asks the TypeScript for the same.
fn sine(x: f64) -> f64 {
    f64::from(x.sin() as f32)
}
fn cosine(x: f64) -> f64 {
    f64::from(x.cos() as f32)
}

/// `Math.round`.
pub fn round(x: f64) -> f64 {
    let floor = x.floor();
    if x - floor >= 0.5 { floor + 1.0 } else { floor }
}

#[allow(clippy::too_many_arguments)]
fn footprint_overlap(ax: f64, az: f64, aw: f64, al: f64, bx: f64, bz: f64, bw: f64, bl: f64, inset: f64) -> bool {
    let a_left = ax - aw / 2.0 + inset;
    let a_right = ax + aw / 2.0 - inset;
    let a_back = az - al / 2.0 + inset;
    let a_front = az + al / 2.0 - inset;
    let b_left = bx - bw / 2.0;
    let b_right = bx + bw / 2.0;
    let b_back = bz - bl / 2.0;
    let b_front = bz + bl / 2.0;
    a_left < b_right && a_right > b_left && a_back < b_front && a_front > b_back
}

impl Default for Engine {
    fn default() -> Self {
        Self {
            state: Phase::Menu,
            level_id: 1,
            car: Car::default(),
            obstacles: (0..MAX_OBSTACLES as u32).map(|id| Obstacle { id, ..Obstacle::default() }).collect(),
            particles: vec![Particle::default(); MAX_PARTICLES],
            popups: Vec::new(),
            elapsed_ms: 0.0,
            countdown_timer: 0.0,
            score: 0.0,
            distance: 0.0,
            close_calls: 0,
            close_call_streak: 0,
            last_close_call_time: 0.0,
            streak_multiplier: 1.0,
            grip: 1.0,
            grip_timer: 0.0,
            headlight_flicker_dim: false,
            flicker_timer: 0.0,
            assist: assist::NONE,
            spawn_timer: 0.0,
            boost_spawn_timer: 0.0,
            world_z: 0.0,
            shake_x: 0.0,
            shake_y: 0.0,
            shake_magnitude: 0.0,
            shake_duration: 0.0,
            shake_timer: 0.0,
            max_speed: 0.0,
            speed_sum: 0.0,
            speed_samples: 0,
            rng: 0,
            seed: 0,
            continued_endless: false,
            prev_pause: false,
            is_multiplayer: false,
            is_slowed: false,
            slow_until: 0.0,
            ability_spawn_timer: 0.0,
            noise: 0,
            remote: Vec::new(),
        }
    }
}

impl Engine {
    pub fn level(&self) -> &'static Level {
        level(self.level_id)
    }

    pub fn road_half_width(&self) -> f64 {
        road_half(self.level().lanes)
    }

    pub fn current_lane(&self) -> i32 {
        lane_at(self.car.x, self.level().lanes)
    }

    fn next(&mut self) -> f64 {
        mulberry32(&mut self.rng)
    }
    fn float(&mut self, min: f64, max: f64) -> f64 {
        min + self.next() * (max - min)
    }
    fn int(&mut self, min: i32, max: i32) -> i32 {
        self.float(f64::from(min), f64::from(max) + 1.0).floor() as i32
    }
    /// `Math.random()`.
    fn random(&mut self) -> f64 {
        mulberry32(&mut self.noise)
    }

    pub fn start_level(&mut self, level_id: u8, seed: u32) {
        self.level_id = level_id.clamp(1, 3);
        let level = self.level();
        self.seed = seed;
        self.rng = seed as i32;
        self.car = Car {
            width: CAR_WIDTH,
            length: CAR_LENGTH,
            height: CAR_HEIGHT,
            speed: V_MIN,
            hp: level.hp,
            max_hp: level.hp,
            body_color: CAR_BODY_COLOR,
            ..Car::default()
        };
        for o in &mut self.obstacles {
            o.active = false;
        }
        for p in &mut self.particles {
            p.active = false;
        }
        self.popups.clear();
        self.elapsed_ms = 0.0;
        self.score = 0.0;
        self.distance = 0.0;
        self.close_calls = 0;
        self.close_call_streak = 0;
        self.last_close_call_time = 0.0;
        self.streak_multiplier = 1.0;
        self.grip = 1.0;
        self.grip_timer = 0.0;
        self.headlight_flicker_dim = false;
        self.flicker_timer = 0.0;
        self.spawn_timer = 0.0;
        self.boost_spawn_timer = 0.0;
        self.world_z = 0.0;
        self.shake_x = 0.0;
        self.shake_y = 0.0;
        self.shake_magnitude = 0.0;
        self.shake_duration = 0.0;
        self.shake_timer = 0.0;
        self.max_speed = 0.0;
        self.speed_sum = 0.0;
        self.speed_samples = 0;
        self.continued_endless = false;
        self.prev_pause = false;
        self.is_slowed = false;
        self.slow_until = 0.0;
        self.ability_spawn_timer = 0.0;
        self.countdown_timer = 3.0;
        self.state = Phase::Countdown;
    }

    pub fn set_assist(&mut self, flags: Flags) {
        self.assist = flags;
        if flags.calm {
            (self.shake_x, self.shake_y, self.shake_magnitude, self.shake_timer) = (0.0, 0.0, 0.0, 0.0);
            self.headlight_flicker_dim = false;
        }
    }

    pub fn update(&mut self, dt: f64, input: &Input) {
        // The speed floor scales the whole simulation's clock (solo only).
        let dt = dt.min(0.033) * self.assist.speed_scale;

        if self.state == Phase::Countdown {
            self.countdown_timer -= dt;
            if self.countdown_timer <= 0.0 {
                self.state = Phase::Playing;
            }
            return;
        }

        if self.state == Phase::Playing {
            if input.pause && !self.prev_pause && !self.is_multiplayer {
                self.state = Phase::Paused;
                self.prev_pause = input.pause;
                return;
            }
            self.prev_pause = input.pause;
            self.elapsed_ms += dt * 1000.0;
            self.update_car(dt, input);

            if self.distance >= LEVEL_COMPLETE_DISTANCE && !self.continued_endless {
                self.state = Phase::LevelComplete;
                self.score = round(self.score);
                return;
            }

            self.spawn_obstacles(dt);
            self.update_obstacles(dt);
            self.check_collisions();
            self.update_close_call_detection();
            self.update_score(dt);
            self.update_particles(dt);
            self.update_popups(dt);
            self.update_shake(dt);
            if self.level().grip_enabled {
                self.update_grip(dt);
            }
            if self.level().headlights_enabled {
                self.update_headlights(dt);
            }
            if self.is_slowed && self.elapsed_ms >= self.slow_until {
                self.is_slowed = false;
            }
            self.max_speed = self.max_speed.max(self.car.speed);
            self.speed_sum += self.car.speed;
            self.speed_samples += 1;
        }

        if self.state == Phase::Paused {
            if input.pause && !self.prev_pause {
                self.state = Phase::Playing;
            }
            self.prev_pause = input.pause;
        }
    }

    pub fn resume(&mut self) -> bool {
        if self.state != Phase::Paused {
            return false;
        }
        self.state = Phase::Playing;
        self.prev_pause = true;
        true
    }

    /// Pauses a running solo race. A race with others cannot pause.
    pub fn pause(&mut self) -> bool {
        if self.state != Phase::Playing || self.is_multiplayer {
            return false;
        }
        self.state = Phase::Paused;
        true
    }

    pub fn continue_endless(&mut self) -> bool {
        if self.state != Phase::LevelComplete {
            return false;
        }
        self.continued_endless = true;
        self.state = Phase::Playing;
        true
    }

    /// The hub says another racer's ability found this car. Slowdowns do not stack.
    pub fn apply_slowdown(&mut self) -> bool {
        if self.is_slowed {
            return false;
        }
        self.is_slowed = true;
        self.slow_until = self.elapsed_ms + 3000.0;
        self.popups.push(Popup {
            text: "SLOWED!".into(),
            anchor: 0.0,
            life: 1.0,
            max_life: 1.0,
            color: Text("#4488ff"),
        });
        true
    }

    pub fn run_stats(&self) -> RunStats {
        RunStats {
            score: round(self.score),
            distance: round(self.distance),
            time_survived_ms: round(self.elapsed_ms),
            max_speed: round(self.max_speed),
            close_calls: self.close_calls,
            level: self.level_id,
        }
    }

    fn update_car(&mut self, dt: f64, input: &Input) {
        let half = self.road_half_width();
        let grip_enabled = self.level().grip_enabled;
        let (grip, slowed) = (self.grip, self.is_slowed);
        let car = &mut self.car;

        if input.up {
            car.speed += ACCEL * dt;
        } else {
            car.speed -= COAST_DECEL * dt;
        }
        if input.down {
            car.speed -= BRAKE_DECEL * dt;
        }
        if input.boost && car.boost_meter > 0.0 {
            car.speed += BOOST_ACCEL * dt;
            car.boost_meter -= BOOST_DRAIN * dt;
        }
        car.boost_meter = clamp(car.boost_meter, 0.0, BOOST_MAX);
        let mut max_speed = if input.boost && car.boost_meter > 0.0 { V_MAX_BOOST } else { V_MAX_NORMAL };
        if slowed {
            max_speed = V_MAX_NORMAL * 0.6;
        }
        car.speed = clamp(car.speed, V_MIN, max_speed);

        // Buttons and the analog axis add; a value that is no number would poison `x` for good.
        let axis = if input.steer.is_finite() { input.steer } else { 0.0 };
        let buttons = f64::from(i32::from(input.right) - i32::from(input.left));
        let steer_input = clamp(buttons + axis, -1.0, 1.0);
        let speed_norm = (car.speed - V_MIN) / (V_MAX_BOOST - V_MIN);
        let steer_scale = 1.0 - speed_norm * 0.25;
        let effective_grip = if grip_enabled { grip } else { 1.0 };
        let target_vx = steer_input * STEER_MAX_LATERAL * steer_scale * effective_grip;
        car.vx = lerp(car.vx, target_vx, STEER_RESPONSIVENESS * dt);
        car.x += car.vx * dt;

        let limit = half - car.width / 2.0;
        if car.x < -limit {
            car.x = -limit;
            car.vx = 0.0;
        }
        if car.x > limit {
            car.x = limit;
            car.vx = 0.0;
        }

        let lateral_norm = clamp(car.vx / STEER_MAX_LATERAL, -1.0, 1.0);
        car.yaw = lerp(car.yaw, -lateral_norm * 0.13, 7.0 * dt);
        car.roll = lerp(car.roll, lateral_norm * 0.055, 5.0 * dt);
        let longitudinal = (if input.up { 1.0 } else { 0.0 }) - (if input.down { 1.4 } else { 0.0 })
            + (if input.boost && car.boost_meter > 0.0 { 0.6 } else { 0.0 });
        car.pitch = lerp(car.pitch, -longitudinal * 0.022, 4.0 * dt);

        self.distance += car.speed * dt * 0.01;
        self.world_z += car.speed * MPS_PER_UNIT * dt;
    }

    fn difficulty_progress(&self) -> f64 {
        if self.distance <= LEVEL_COMPLETE_DISTANCE {
            return self.distance / LEVEL_COMPLETE_DISTANCE;
        }
        let extra = (self.distance - LEVEL_COMPLETE_DISTANCE) / 1000.0;
        1.0 + extra * 0.5
    }

    fn current_spawn_rate(&self) -> f64 {
        let p = self.difficulty_progress();
        let level = self.level();
        if p <= 1.0 {
            return level.base_spawn_rate + p * (level.max_spawn_rate - level.base_spawn_rate);
        }
        level.max_spawn_rate * (1.0 + (p - 1.0) * 0.4)
    }

    fn spawn_obstacles(&mut self, dt: f64) {
        self.spawn_timer += dt;
        self.boost_spawn_timer += dt;
        let interval = 1.0 / self.current_spawn_rate();
        if self.spawn_timer < interval {
            return;
        }
        self.spawn_timer -= interval;

        let distance = self.distance;
        let pool: Vec<&Entry> = POOLS.0[usize::from(self.level_id - 1)]
            .0
            .iter()
            .filter(|e| e.min_distance.is_none_or(|min| distance >= min))
            .collect();
        if pool.is_empty() {
            return;
        }

        let force_boost = self.distance > 50.0 && self.boost_spawn_timer >= 6.0;

        let online = self.is_multiplayer && self.elapsed_ms >= ABILITY_SPAWN_MIN_ELAPSED;
        let mut force_ability = false;
        if online {
            self.ability_spawn_timer += dt;
            if self.ability_spawn_timer >= ABILITY_SPAWN_GUARANTEE_INTERVAL / 1000.0 {
                force_ability = true;
                self.ability_spawn_timer = 0.0;
            }
        }

        let mut choices: Vec<(&str, f64)> = pool.iter().map(|e| (e.key.0, e.weight)).collect();
        if online && !force_ability {
            choices.push(("ability_slowdown", 3.0));
        }

        let chosen = if force_ability {
            "ability_slowdown"
        } else if force_boost {
            "boost_pad"
        } else {
            let total: f64 = choices.iter().fold(0.0, |sum, choice| sum + choice.1);
            let mut r = self.next() * total;
            let mut picked = choices[choices.len() - 1].0;
            for (key, weight) in &choices {
                r -= weight;
                if r <= 0.0 {
                    picked = key;
                    break;
                }
            }
            picked
        };
        let tmpl = template(chosen);

        let lanes = self.level().lanes;
        let mut lane = self.int(0, lanes - 1);
        let mut occupied = 0_u32;
        for o in self.obstacles.iter().filter(|o| o.active && o.z > SPAWN_Z - SPAWN_GUARD_BAND) {
            occupied |= 1 << o.lane.clamp(0, 31);
        }
        let taken = occupied.count_ones() as i32;
        for _ in 0..6 {
            if occupied & (1 << lane) == 0 || taken >= lanes - 1 {
                break;
            }
            lane = self.int(0, lanes - 1);
        }
        if taken >= lanes - 1 && occupied & (1 << lane) != 0 {
            return;
        }

        let jitter = self.float(-LANE_WIDTH * 0.3, LANE_WIDTH * 0.3);
        let x = lane_center(lane, lanes) + jitter;

        let Some(at) = self.obstacles.iter().position(|o| !o.active) else { return };
        let mut slot = Obstacle {
            id: self.obstacles[at].id,
            active: true,
            x,
            z: SPAWN_Z + tmpl.length / 2.0,
            width: tmpl.width,
            height: tmpl.height,
            length: tmpl.length,
            kind: tmpl.kind,
            lane,
            color: tmpl.color,
            damage: tmpl.damage,
            is_traffic: tmpl.is_traffic,
            behavior: tmpl.behavior,
            grip_penalty: tmpl.grip_penalty,
            drift_impulse: tmpl.drift_impulse,
            target_lane: lane,
            ..Obstacle::default()
        };
        if tmpl.is_traffic {
            slot.speed = self.car.speed * tmpl.speed_factor;
            let palette = if chosen == "traffic_truck" { PAINTS.truck } else { PAINTS.traffic };
            slot.color = palette.0[self.int(0, palette.0.len() as i32 - 1) as usize];
        } else if tmpl.kind == Kind::Debris {
            slot.yaw = self.float(0.0, std::f64::consts::PI);
            slot.spin = self.float(-1.4, 1.4);
        }
        self.obstacles[at] = slot;

        if chosen == "boost_pad" {
            self.boost_spawn_timer = 0.0;
        }
    }

    fn update_obstacles(&mut self, dt: f64) {
        let car_speed = self.car.speed;
        let lanes = self.level().lanes;
        for i in 0..self.obstacles.len() {
            if !self.obstacles[i].active {
                continue;
            }
            let mut o = self.obstacles[i];
            o.z -= (car_speed - o.speed) * MPS_PER_UNIT * dt;
            if o.is_traffic || o.behavior == Behavior::Weave {
                self.update_traffic_behavior(&mut o, dt, lanes);
            }
            if o.spin != 0.0 {
                o.yaw += o.spin * dt;
            }
            if o.z < DESPAWN_Z {
                o.active = false;
            }
            self.obstacles[i] = o;
        }
    }

    fn update_traffic_behavior(&mut self, o: &mut Obstacle, dt: f64, lanes: i32) {
        let prev_x = o.x;

        if o.behavior == Behavior::SignalAndChange {
            o.signal_timer += dt;
            let telegraph = if self.level_id == 3 { 0.6 } else { 0.7 };
            if !o.signaling && o.z < SPAWN_Z * 0.8 && o.signal_timer > 1.5 {
                o.signaling = true;
                o.signal_timer = 0.0;
                let dir = if self.next() > 0.5 { 1 } else { -1 };
                o.target_lane = (o.lane + dir).clamp(0, lanes - 1);
            }
            if o.signaling {
                o.signal_timer += dt;
                if o.signal_timer > telegraph {
                    let target = lane_center(o.target_lane, lanes);
                    o.x = lerp(o.x, target, 4.0 * dt);
                    if (o.x - target).abs() < 0.08 {
                        o.lane = o.target_lane;
                        o.signaling = false;
                        o.signal_timer = 0.0;
                    }
                }
            }
        }

        if o.behavior == Behavior::ChaseBias {
            o.signal_timer += dt;
            if o.signal_timer > 2.0 && o.z > 0.0 && o.z < SPAWN_Z * 0.6 {
                o.signaling = true;
                o.signal_timer = 0.0;
                let car_lane = lane_at(self.car.x, lanes);
                let dir = (car_lane - o.lane).signum();
                o.target_lane = (o.lane + dir).clamp(0, lanes - 1);
            }
            if o.signaling {
                let target = lane_center(o.target_lane, lanes);
                o.x = lerp(o.x, target, 3.5 * dt);
                if (o.x - target).abs() < 0.08 {
                    o.lane = o.target_lane;
                    o.signaling = false;
                }
            }
        }

        if o.behavior == Behavior::Drift {
            o.x += sine(o.z * 0.08) * 1.4 * dt;
        }

        if o.behavior == Behavior::Weave {
            o.x += sine((self.elapsed_ms + f64::from(o.id) * 50.0) * 0.004) * 3.6 * dt;
            let limit = self.road_half_width() - o.width / 2.0;
            o.x = clamp(o.x, -limit, limit);
        }

        // Lean into the manoeuvre so lane changes read at a distance.
        o.vx = if dt > 0.0 { (o.x - prev_x) / dt } else { 0.0 };
        o.yaw = lerp(o.yaw, clamp(-o.vx * 0.05, -0.14, 0.14), 6.0 * dt);
    }

    fn check_collisions(&mut self) {
        let now = self.elapsed_ms;
        let grip_enabled = self.level().grip_enabled;
        for i in 0..self.obstacles.len() {
            let o = self.obstacles[i];
            if !o.active {
                continue;
            }
            if o.z.abs() > (self.car.length + o.length) / 2.0 + 1.0 {
                continue;
            }
            let car = &self.car;
            if !footprint_overlap(car.x, 0.0, car.width, car.length, o.x, o.z, o.width, o.length, HITBOX_INSET) {
                continue;
            }

            match o.kind {
                Kind::AbilitySlowdown => {
                    if self.car.ability_charges < MAX_ABILITY_CHARGES {
                        self.car.ability_charges += 1;
                        self.pickup("ABILITY +1".into(), o.x, "#b040ff");
                    }
                    self.obstacles[i].active = false;
                    continue;
                }
                Kind::BoostPad => {
                    self.car.boost_meter = (self.car.boost_meter + BOOST_PAD_VALUE).min(BOOST_MAX);
                    self.pickup("BOOST +40".into(), o.x, "#ff00ff");
                    self.obstacles[i].active = false;
                    continue;
                }
                Kind::Puddle => {
                    if grip_enabled {
                        self.grip = 1.0 - o.grip_penalty;
                        self.grip_timer = 1.2;
                        self.spawn_water_splash(o.x, o.z);
                    }
                    self.obstacles[i].active = false;
                    continue;
                }
                Kind::HydroStrip => {
                    if grip_enabled {
                        let dir = if self.next() > 0.5 { 1.0 } else { -1.0 };
                        self.car.vx += dir * o.drift_impulse;
                        self.spawn_water_splash(o.x, o.z);
                    }
                    self.obstacles[i].active = false;
                    continue;
                }
                _ => {}
            }

            if now < self.car.invincible_until {
                continue;
            }
            self.car.hp -= o.damage;
            self.car.invincible_until = now + INVINCIBILITY_MS;
            self.obstacles[i].active = false;
            self.trigger_shake(f64::from(o.damage * 3), 260.0);
            self.spawn_collision_sparks(o.x, o.z);
            if self.car.hp <= 0 {
                self.car.hp = 0;
                self.state = Phase::GameOver;
                self.score = round(self.score);
                return;
            }
        }
    }

    fn pickup(&mut self, text: String, x: f64, color: &'static str) {
        let anchor = self.anchor_of(x);
        self.popups.push(Popup { text, anchor, life: 0.8, max_life: 0.8, color: Text(color) });
    }

    /// The gap between the two hulls as the obstacle goes past behind the driver.
    fn update_close_call_detection(&mut self) {
        let threshold = CLOSE_CALL_BASE_RADIUS * self.level().close_call_radius_multiplier;
        for i in 0..self.obstacles.len() {
            let o = self.obstacles[i];
            if !o.active || o.close_called {
                continue;
            }
            if matches!(o.kind, Kind::Puddle | Kind::HydroStrip | Kind::BoostPad | Kind::AbilitySlowdown) {
                continue;
            }
            if o.z + o.length / 2.0 > -self.car.length / 2.0 {
                continue;
            }
            let gap = (o.x - self.car.x).abs() - (o.width + self.car.width) / 2.0;
            self.obstacles[i].close_called = true;
            if gap > threshold {
                continue;
            }
            self.close_calls += 1;
            let now = self.elapsed_ms;
            if now - self.last_close_call_time < STREAK_WINDOW_MS {
                self.close_call_streak += 1;
            } else {
                self.close_call_streak = 1;
            }
            self.last_close_call_time = now;
            let capped = self.close_call_streak.min(STREAK_CAP);
            self.streak_multiplier = 1.0 + f64::from(capped) * STREAK_STEP;
            let points = round(CLOSE_CALL_POINTS * self.streak_multiplier);
            let text = if self.close_call_streak > 1 {
                format!("CLOSE CALL x{} +{}", self.close_call_streak, points as i64)
            } else {
                format!("CLOSE CALL +{}", points as i64)
            };
            let anchor = self.anchor_of(o.x);
            self.popups.push(Popup { text, anchor, life: 1.2, max_life: 1.2, color: Text("#ffff00") });
            self.score += points;
        }
    }

    fn anchor_of(&self, x: f64) -> f64 {
        clamp((x - self.car.x) / self.road_half_width(), -1.0, 1.0)
    }

    fn update_score(&mut self, dt: f64) {
        let speed_norm = (self.car.speed - V_MIN) / (V_MAX_BOOST - V_MIN);
        let speed_mult = 1.0 + speed_norm * SPEED_BONUS_FACTOR;
        self.score += self.car.speed * dt * 0.01 * DISTANCE_MULTIPLIER * speed_mult;
    }

    fn update_grip(&mut self, dt: f64) {
        if self.grip_timer > 0.0 {
            self.grip_timer -= dt;
            if self.grip_timer <= 0.0 {
                self.grip = 1.0;
            }
        }
    }

    fn update_headlights(&mut self, dt: f64) {
        if self.assist.calm {
            self.headlight_flicker_dim = false;
            return;
        }
        self.flicker_timer += dt;
        if self.flicker_timer > 0.8 {
            self.flicker_timer = 0.0;
            self.headlight_flicker_dim = !self.headlight_flicker_dim;
        }
    }

    fn free_particle(&self) -> Option<usize> {
        self.particles.iter().position(|p| !p.active)
    }

    fn spawn_collision_sparks(&mut self, x: f64, z: f64) {
        for _ in 0..18 {
            let Some(at) = self.free_particle() else { break };
            let angle = self.random() * std::f64::consts::PI * 2.0;
            let speed = 3.0 + self.random() * 9.0;
            let y = 0.7 + self.random() * 0.5;
            let vy = 1.5 + self.random() * 5.0;
            let life = 0.4 + self.random() * 0.35;
            let size = 0.09 + self.random() * 0.12;
            self.particles[at] = Particle {
                active: true,
                x,
                y,
                z,
                vx: cosine(angle) * speed,
                vy,
                vz: sine(angle) * speed - 6.0,
                life,
                max_life: life,
                color: Text("#ffaa00"),
                size,
            };
        }
    }

    fn spawn_water_splash(&mut self, x: f64, z: f64) {
        for _ in 0..14 {
            let Some(at) = self.free_particle() else { break };
            let angle = self.random() * std::f64::consts::PI * 2.0;
            let speed = 1.5 + self.random() * 4.0;
            let px = x + (self.random() - 0.5) * 1.6;
            let vy = 2.5 + self.random() * 3.5;
            let life = 0.35 + self.random() * 0.25;
            let size = 0.12 + self.random() * 0.14;
            self.particles[at] = Particle {
                active: true,
                x: px,
                y: 0.05,
                z,
                vx: cosine(angle) * speed,
                vy,
                vz: sine(angle) * speed - 4.0,
                life,
                max_life: life,
                color: Text("#6699dd"),
                size,
            };
        }
    }

    fn update_particles(&mut self, dt: f64) {
        for p in self.particles.iter_mut().filter(|p| p.active) {
            p.vy -= 14.0 * dt;
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            p.z += p.vz * dt;
            p.life -= dt;
            if p.life <= 0.0 || p.y < -0.5 {
                p.active = false;
            }
        }
    }

    fn update_popups(&mut self, dt: f64) {
        for p in &mut self.popups {
            p.life -= dt;
        }
        self.popups.retain(|p| p.life > 0.0);
    }

    fn trigger_shake(&mut self, requested: f64, duration_ms: f64) {
        let magnitude = if self.assist.calm { 0.0 } else { requested };
        if magnitude <= 0.0 {
            return;
        }
        self.shake_magnitude = self.shake_magnitude.max(magnitude);
        self.shake_duration = duration_ms / 1000.0;
        self.shake_timer = self.shake_duration;
    }

    fn update_shake(&mut self, dt: f64) {
        if self.shake_timer > 0.0 {
            self.shake_timer -= dt;
            let falloff = self.shake_timer.max(0.0) / self.shake_duration;
            let intensity = falloff * self.shake_magnitude * 0.012;
            // Plus zero: script writes `-0` as `0`.
            self.shake_x = (self.random() - 0.5) * intensity + 0.0;
            self.shake_y = (self.random() - 0.5) * intensity + 0.0;
            if self.shake_timer <= 0.0 {
                self.shake_magnitude = 0.0;
            }
        } else {
            self.shake_x = 0.0;
            self.shake_y = 0.0;
        }
    }

    /// The one door: the engine after an act, or None for an act that is refused.
    pub fn after(&self, act: &Act) -> Option<Self> {
        let mut next = self.clone();
        let done = match *act {
            Act::Start { level, seed } => {
                next.start_level(level, seed);
                true
            }
            Act::Step { dt, input, frames } => {
                for _ in 0..frames {
                    next.update(dt, &input);
                }
                true
            }
            Act::Pause => next.pause(),
            Act::Resume => next.resume(),
            Act::Continue => next.continue_endless(),
            Act::Slowdown => next.apply_slowdown(),
            Act::Assist(flags) => {
                next.set_assist(flags);
                true
            }
            Act::Multiplayer(on) => {
                next.is_multiplayer = on;
                true
            }
            Act::Skip { distance, hp } => {
                next.distance = distance;
                next.car.hp = hp;
                next.car.max_hp = hp;
                true
            }
        };
        done.then_some(next)
    }
}
