//! `game/fighters/fighter.ts`.

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::ai::Memory;
use super::combat::{COMBO_WINDOW_MS, calculate_damage, hit_frame};
use super::maths::{atan2, cos, hypot, number, sin};
use super::{Class, Punch, Stats, fighter_def, punch_def};

pub const ARENA_RADIUS: f64 = 7.2;
pub const FIGHTER_RADIUS: f64 = 0.5;
pub const MOVE_SPEED_SCALE: f64 = 0.045;
pub const RANGE_SCALE: f64 = 0.032;
pub const KNOCKBACK_SCALE: f64 = 0.05;
pub const HIT_ARC_COS: f64 = 0.4;

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum State {
    #[default]
    Idle,
    Walking,
    Punching,
    Blocking,
    Hit,
    Stunned,
    KnockedOut,
}

impl State {
    /// Free to begin something.
    pub fn free(self) -> bool {
        matches!(self, Self::Idle | Self::Walking | Self::Blocking)
    }
}

/// One tick of intent for a fighter.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Input {
    pub move_x: f64,
    pub move_z: f64,
    pub block: bool,
    pub punch: Option<Punch>,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq)]
pub struct Thrown {
    #[serde(rename = "type")]
    pub kind: Punch,
    pub time: f64,
}

/// `currentPunch`, which the state holds as the whole definition.
fn write_punch<S: Serializer>(punch: &Option<Punch>, to: S) -> Result<S::Ok, S::Error> {
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Whole {
        #[serde(rename = "type")]
        kind: Punch,
        base_damage: f64,
        speed: f64,
        range: f64,
        stamina_cost: f64,
        knockback: f64,
        stun_frames: f64,
    }
    punch
        .map(|punch| {
            let def = punch_def(punch);
            Whole {
                kind: def.kind,
                base_damage: def.base_damage,
                speed: def.speed,
                range: def.range,
                stamina_cost: def.stamina_cost,
                knockback: def.knockback,
                stun_frames: def.stun_frames,
            }
        })
        .serialize(to)
}

fn read_punch<'de, D: Deserializer<'de>>(from: D) -> Result<Option<Punch>, D::Error> {
    #[derive(Deserialize)]
    struct Named {
        #[serde(rename = "type")]
        kind: Punch,
    }
    Ok(Option::<Named>::deserialize(from)?.map(|named| named.kind))
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Fighter {
    pub seat: u8,
    pub team: u8,
    #[serde(rename = "isAI")]
    pub is_ai: bool,
    pub is_local: bool,
    #[serde(serialize_with = "number")]
    pub x: f64,
    #[serde(serialize_with = "number")]
    pub z: f64,
    #[serde(serialize_with = "number")]
    pub yaw: f64,
    #[serde(serialize_with = "number")]
    pub vx: f64,
    #[serde(serialize_with = "number")]
    pub vz: f64,
    pub state: State,
    pub state_frame: i32,
    #[serde(serialize_with = "number")]
    pub health: f64,
    #[serde(serialize_with = "number")]
    pub stamina: f64,
    pub stats: Stats,
    pub class_name: Class,
    #[serde(serialize_with = "write_punch", deserialize_with = "read_punch")]
    pub current_punch: Option<Punch>,
    pub punch_frame: i32,
    pub buffered_punch: Option<Punch>,
    pub hit_cooldown: i32,
    pub block_held: bool,
    pub combo_history: Vec<Thrown>,
    pub punch_connected: bool,
    pub knockout_timer: i32,
    pub hit_flash: i32,
    pub display_name: String,
    pub sprite_color: String,
    pub sprite_accent_color: String,
    pub alive: bool,
    pub round_wins: u32,
    /// The computer's memory of this fighter, which lasts as long as the match.
    #[serde(skip)]
    pub memory: Option<Memory>,
}

/// What a fighter is made from.
pub struct Make<'a> {
    pub seat: u8,
    pub class: Class,
    pub team: u8,
    pub is_ai: bool,
    pub is_local: bool,
    pub at: (f64, f64),
    pub name: &'a str,
}

impl Fighter {
    pub fn new(make: &Make) -> Self {
        let def = fighter_def(make.class);
        let (x, z) = make.at;
        Self {
            seat: make.seat,
            team: make.team,
            is_ai: make.is_ai,
            is_local: make.is_local,
            x,
            z,
            yaw: atan2(-z, -x),
            vx: 0.0,
            vz: 0.0,
            state: State::Idle,
            state_frame: 0,
            health: def.stats.max_health,
            stamina: def.stats.stamina,
            stats: def.stats,
            class_name: make.class,
            current_punch: None,
            punch_frame: 0,
            buffered_punch: None,
            hit_cooldown: 0,
            block_held: false,
            combo_history: Vec::new(),
            punch_connected: false,
            knockout_timer: 0,
            hit_flash: 0,
            display_name: make.name.to_owned(),
            sprite_color: def.color.0.to_owned(),
            sprite_accent_color: def.accent.0.to_owned(),
            alive: true,
            round_wins: 0,
            memory: None,
        }
    }

    pub fn integrate_movement(&mut self, cmd: &Input) {
        if !self.state.free() {
            self.vx = 0.0;
            self.vz = 0.0;
            return;
        }
        let (mut mx, mut mz) = (cmd.move_x, cmd.move_z);
        let mag = hypot(mx, mz);
        if mag > 1.0 {
            mx /= mag;
            mz /= mag;
        }
        let block = if self.state == State::Blocking { 0.4 } else { 1.0 };
        let speed = self.stats.move_speed * MOVE_SPEED_SCALE * block;
        self.vx = mx * speed;
        self.vz = mz * speed;
        (self.x, self.z) = clamp_to_arena(self.x + self.vx, self.z + self.vz);
        if self.state == State::Idle && mag > 0.05 {
            self.state = State::Walking;
        } else if self.state == State::Walking && mag <= 0.05 {
            self.state = State::Idle;
        }
    }

    pub fn face_toward(&mut self, tx: f64, tz: f64) {
        let (dx, dz) = (tx - self.x, tz - self.z);
        if dx.abs() > 1e-4 || dz.abs() > 1e-4 {
            self.yaw = atan2(dz, dx);
        }
    }

    pub fn forward(&self) -> (f64, f64) {
        (cos(self.yaw), sin(self.yaw))
    }

    pub fn start_punch(&mut self, punch: Punch) -> bool {
        let def = punch_def(punch);
        if !self.state.free() || self.stamina < def.stamina_cost {
            return false;
        }
        self.state = State::Punching;
        self.state_frame = 0;
        self.current_punch = Some(punch);
        self.punch_frame = 0;
        self.stamina -= def.stamina_cost;
        self.punch_connected = false;
        self.vx = 0.0;
        self.vz = 0.0;
        true
    }

    /// A punch that landed, for the combos.
    pub fn record_punch_connected(&mut self, now: f64) {
        let Some(punch) = self.current_punch else { return };
        if self.punch_connected {
            return;
        }
        self.punch_connected = true;
        self.combo_history.push(Thrown { kind: punch, time: now });
        if self.combo_history.len() > 6 {
            self.combo_history.drain(..self.combo_history.len() - 6);
        }
    }

    /// One frame of the fighter's state machine.
    pub fn update(&mut self, now: f64) {
        self.state_frame += 1;
        self.hit_cooldown -= i32::from(self.hit_cooldown > 0);
        self.hit_flash -= i32::from(self.hit_flash > 0);
        if self.state != State::Punching {
            self.stamina = self.stats.stamina.min(self.stamina + self.stats.stamina_regen);
        }
        self.combo_history.retain(|thrown| now - thrown.time < COMBO_WINDOW_MS * 6.0);
        match self.state {
            State::Punching => {
                let Some(punch) = self.current_punch else {
                    self.state = State::Idle;
                    return;
                };
                self.punch_frame += 1;
                if self.punch_frame >= punch_def(punch).commit {
                    if !self.punch_connected {
                        self.combo_history.clear();
                    }
                    self.state = State::Idle;
                    self.current_punch = None;
                    self.punch_frame = 0;
                    self.state_frame = 0;
                    self.punch_connected = false;
                    if let Some(queued) = self.buffered_punch.take() {
                        self.start_punch(queued);
                    }
                }
            }
            State::Hit if self.state_frame >= 12 => self.rest(),
            State::Stunned if self.state_frame >= 30 => self.rest(),
            State::KnockedOut => self.knockout_timer -= 1,
            State::Blocking if !self.block_held => self.rest(),
            _ => {}
        }
    }

    fn rest(&mut self) {
        self.state = State::Idle;
        self.state_frame = 0;
    }

    pub fn set_blocking(&mut self, blocking: bool) {
        self.block_held = blocking;
        if blocking && matches!(self.state, State::Idle | State::Walking) {
            self.state = State::Blocking;
            self.state_frame = 0;
        } else if !blocking && self.state == State::Blocking {
            self.rest();
        }
    }

    /// True on the one frame a punch can connect.
    pub fn is_hit_frame(&self) -> bool {
        self.state == State::Punching && self.current_punch.is_some_and(|punch| self.punch_frame == hit_frame(punch))
    }

    /// A fresh round.
    pub fn reset(&mut self, x: f64, z: f64) {
        self.x = x;
        self.z = z;
        self.yaw = atan2(-z, -x);
        self.vx = 0.0;
        self.vz = 0.0;
        self.health = self.stats.max_health;
        self.stamina = self.stats.stamina;
        self.rest();
        self.current_punch = None;
        self.punch_frame = 0;
        self.buffered_punch = None;
        self.hit_cooldown = 0;
        self.hit_flash = 0;
        self.block_held = false;
        self.combo_history.clear();
        self.punch_connected = false;
        self.knockout_timer = 0;
        self.alive = true;
    }
}

pub fn clamp_to_arena(x: f64, z: f64) -> (f64, f64) {
    let r = hypot(x, z);
    let max = ARENA_RADIUS - FIGHTER_RADIUS;
    if r <= max || r == 0.0 {
        return (x, z);
    }
    let s = max / r;
    (x * s, z * s)
}

/// What a hit did.
#[derive(Clone, Copy, Default)]
pub struct Landed {
    pub damage: f64,
    pub blocked: bool,
    pub ko: bool,
}

pub fn apply_hit(target: &mut Fighter, attacker: &Fighter, multiplier: f64) -> Landed {
    let none = Landed::default();
    let Some(punch) = attacker.current_punch else { return none };
    if target.hit_cooldown > 0 || !target.alive || target.state == State::KnockedOut {
        return none;
    }
    // A block counts only if the target roughly faces the attacker.
    let (to_x, to_z) = (attacker.x - target.x, attacker.z - target.z);
    let (fx, fz) = target.forward();
    let facing = fx * to_x + fz * to_z > 0.0;
    let blocking = target.block_held && target.state == State::Blocking && facing;
    let def = punch_def(punch);
    let damage = calculate_damage(def, attacker.stats.power, target.stats.defense, multiplier, blocking);
    target.health = (target.health - damage).max(0.0);
    target.hit_cooldown = 10;
    target.hit_flash = if blocking { 4 } else { 8 };
    if blocking {
        target.state_frame = 0;
        return Landed { damage, blocked: true, ko: false };
    }
    let len = hypot(-to_x, -to_z);
    let len = if len == 0.0 { 1.0 } else { len };
    let kb = def.knockback * KNOCKBACK_SCALE;
    (target.x, target.z) = clamp_to_arena(target.x + (-to_x / len) * kb, target.z + (-to_z / len) * kb);
    target.state_frame = 0;
    target.buffered_punch = None;
    if target.health <= 0.0 {
        target.state = State::KnockedOut;
        target.knockout_timer = 600;
        target.alive = false;
        return Landed { damage, blocked: false, ko: true };
    }
    target.state = State::Hit;
    Landed { damage, blocked: false, ko: false }
}
