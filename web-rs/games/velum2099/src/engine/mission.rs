//! Courier runs and the police (`gameplay/MissionManager.ts`).

use std::f64::consts::PI;

use serde::{Deserialize, Serialize};

use super::vehicle::{Bump, Vehicle};
use super::world::{Hit, Solid, World, find_road_target};
use super::{At, Dice, Event, ToastKind, hypot};

const PICKUP_MIN: f64 = 70.0;
const PICKUP_MAX: f64 = 200.0;
const DROPOFF_MIN: f64 = 110.0;
const DROPOFF_MAX: f64 = 320.0;
const ARRIVE_RADIUS: f64 = 9.0;
const DELIVER_SPEED: f64 = 16.0;
const DELIVER_BUFFER: f64 = 22.0;
const HEAT_MAX: i32 = 5;
const BUST_RADIUS: f64 = 7.0;
pub const BUST_TIME: f64 = 3.5;
const ESCAPE_RADIUS: f64 = 78.0;
pub const ESCAPE_TIME: f64 = 6.0;
const SPAWN_DIST: f64 = 46.0;
const COLLISION_COOLDOWN: f64 = 1.2;
const POLICE_HP: i32 = 3;
const SPAWN_INTERVAL: f64 = 2.6;
const BOUNTY: i64 = 90;
/// The cruiser's box (`_policeSize`).
const POLICE: [f64; 3] = [1.9, 1.4, 3.9];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    #[default]
    #[serde(rename = "idle")]
    Idle,
    #[serde(rename = "pickup")]
    Pickup,
    #[serde(rename = "deliver")]
    Deliver,
}

/// What the police did, for the story (`onEvent`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Said {
    Escaped,
    Busted,
    CopDestroyed,
    HeatRaised,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Contract {
    pub pickup: At,
    pub drop: At,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Cop {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub rot: f64,
    pub speed: f64,
    pub hp: i32,
    /// Shot and still driving: its body is drawn red.
    pub hit: bool,
    #[serde(skip)]
    pub mesh: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Blast {
    pub pos: [f64; 3],
    pub life: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Mission {
    pub story_mode: bool,
    pub credits: i64,
    pub best: i64,
    pub combo: f64,
    pub contract: Option<Contract>,
    route: Option<Contract>,
    pub phase: Phase,
    pub is_drug: bool,
    pub target_color: u32,
    pub target: Option<At>,
    pub time_left: Option<f64>,
    pub time_max: Option<f64>,
    next_delay: f64,
    pub heat: i32,
    pub police: Vec<Cop>,
    pub cops_busted: i32,
    pub bust_timer: f64,
    pub escape_timer: f64,
    collision_cd: f64,
    spawn_cd: f64,
    pub light_t: f64,
    /// `true` busted, `false` escaped, for one look of the HUD.
    pub last_event: Option<bool>,
    pub blasts: Vec<Blast>,
    /// Where the beacon stands, when it is shown.
    pub beacon: Option<At>,
    #[serde(skip)]
    pub said: Vec<Said>,
}

impl Mission {
    pub fn new(best: i64) -> Self {
        Self {
            story_mode: false,
            credits: 0,
            best,
            combo: 1.0,
            contract: None,
            route: None,
            phase: Phase::Idle,
            is_drug: false,
            target_color: 0x00ffd5,
            target: None,
            time_left: None,
            time_max: None,
            next_delay: 0.0,
            heat: 0,
            police: Vec::new(),
            cops_busted: 0,
            bust_timer: 0.0,
            escape_timer: 0.0,
            collision_cd: 0.0,
            spawn_cd: 0.0,
            light_t: 0.0,
            last_event: None,
            blasts: Vec::new(),
            beacon: None,
            said: Vec::new(),
        }
    }

    pub fn start_session(&mut self, car: &Vehicle, dice: Dice, out: &mut Vec<Event>) {
        self.credits = 0;
        self.combo = 1.0;
        self.heat = 0;
        self.last_event = None;
        self.clear_police();
        if self.story_mode {
            return;
        }
        self.offer(true, car, dice, out);
        toast(out, "接单 — 前往取货点  ·  PICK UP CARGO", ToastKind::Info);
    }

    /// A route from the board beside the game (`ContractDock`).
    pub fn set_contract(&mut self, contract: Option<Contract>, out: &mut Vec<Event>) {
        self.contract = contract;
        if contract.is_none() || self.story_mode {
            return;
        }
        self.phase = Phase::Idle;
        self.target = None;
        self.time_left = None;
        self.time_max = None;
        self.beacon = None;
        self.next_delay = 0.3;
        toast(out, "合约已接 — 前往取货点  ·  CONTRACT ACCEPTED", ToastKind::Info);
    }

    pub fn command_wanted(&mut self, level: i32, message: Option<&str>, out: &mut Vec<Event>) {
        let target = level.clamp(0, HEAT_MAX);
        if target > self.heat {
            self.raise(target - self.heat, message, out);
        }
    }

    pub fn clear_pursuit(&mut self) {
        self.clear_police();
        self.heat = 0;
    }

    pub fn suspend(&mut self) {
        self.clear_police();
        self.heat = 0;
        self.beacon = None;
        self.phase = Phase::Idle;
        self.target = None;
        self.time_left = None;
        self.time_max = None;
    }

    fn show_beacon(&mut self, at: At, color: u32) {
        self.target_color = color;
        self.beacon = Some(at);
    }

    fn offer(&mut self, immediate: bool, car: &Vehicle, dice: Dice, out: &mut Vec<Event>) {
        let (x, z) = (car.pos[0], car.pos[2]);
        let found = match self.contract {
            Some(c) => Some(c.pickup),
            None => find_road_target(x, z, PICKUP_MIN, PICKUP_MAX, dice)
                .or_else(|| find_road_target(x, z, 40.0, PICKUP_MAX + 120.0, dice)),
        };
        let Some(t) = found else {
            self.next_delay = 2.0;
            return;
        };
        self.is_drug = self.contract.is_none() && dice() < 0.4;
        self.phase = Phase::Pickup;
        self.target = Some(t);
        self.time_left = None;
        self.time_max = None;
        self.show_beacon(t, if self.is_drug { 0x39ff14 } else { 0x00ffd5 });
        if self.is_drug {
            toast(out, "违禁品订单 — 高额报酬  ·  DRUG RUN", ToastKind::Info);
        } else if !immediate {
            toast(out, "新订单 — 前往取货点  ·  NEW FARE", ToastKind::Info);
        }
    }

    fn begin_dropoff(&mut self, dice: Dice, out: &mut Vec<Event>) {
        let Some(from) = self.target else { return };
        let found = match self.contract {
            Some(c) => Some(c.drop),
            None => find_road_target(from.x, from.z, DROPOFF_MIN, DROPOFF_MAX, dice)
                .or_else(|| find_road_target(from.x, from.z, 60.0, DROPOFF_MAX + 160.0, dice)),
        };
        let Some(t) = found else {
            self.complete_delivery(out);
            return;
        };
        self.route = Some(Contract { pickup: from, drop: t });
        let dist = hypot(t.x - from.x, t.z - from.z);
        self.phase = Phase::Deliver;
        self.target = Some(t);
        self.time_max = Some(dist / DELIVER_SPEED + DELIVER_BUFFER);
        self.time_left = self.time_max;
        self.show_beacon(t, if self.is_drug { 0xaaff00 } else { 0xff2bd0 });
        if self.is_drug {
            toast(out, "毒品到手 — 警方已盯上你！·  DEAL MADE — HEAT UP", ToastKind::Bad);
            self.raise(1, Some("毒品交易暴露 — 警方追缉！·  NARCS ON YOU"), out);
        } else {
            toast(out, "已取货 — 限时送达！·  CARGO SECURED", ToastKind::Good);
        }
    }

    fn complete_delivery(&mut self, out: &mut Vec<Event>) {
        if self.phase == Phase::Idle {
            return;
        }
        let left = self.time_left.unwrap_or(0.0);
        let dist_bonus = match self.time_max {
            Some(max) if max != 0.0 => kit::js::round((max - left) * 4.0),
            _ => 0,
        };
        let time_bonus = kit::js::round(left * 10.0).max(0);
        let base = if self.is_drug { 450 } else { 250 };
        let mult = if self.is_drug { 1.8 } else { 1.0 };
        let reward = i64::from(kit::js::round(f64::from(base + time_bonus + dist_bonus) * mult * self.combo));
        self.credits += reward;
        let tag = if self.is_drug { "DEAL DONE" } else { "DELIVERED" };
        let combo = one_decimal(self.combo);
        toast(out, format!("送达完成  +¥{reward}  (x{combo})  ·  {tag}"), ToastKind::Good);
        self.combo = (self.combo + 0.5).min(4.0);
        self.save_best();
        if let (false, Some(max), Some(route)) = (self.is_drug, self.time_max, self.route)
            && max != 0.0
        {
            out.push(Event::Delivered {
                pickup_x: kit::js::round(route.pickup.x),
                pickup_z: kit::js::round(route.pickup.z),
                drop_x: kit::js::round(route.drop.x),
                drop_z: kit::js::round(route.drop.z),
                seconds: max - left,
                contract: self.contract.is_some(),
            });
        }
        self.contract = None;
        self.route = None;
        self.end_delivery(2.2);
    }

    fn fail_delivery(&mut self, out: &mut Vec<Event>) {
        if self.phase != Phase::Deliver {
            return;
        }
        let penalty = self.credits.min(80);
        self.credits -= penalty;
        self.combo = 1.0;
        if self.contract.is_some() {
            out.push(Event::ContractFailed);
        }
        self.contract = None;
        self.route = None;
        toast(out, format!("超时未送达  ·  TIMED OUT  -¥{penalty}  ·  FARE LOST"), ToastKind::Bad);
        self.end_delivery(2.8);
    }

    fn end_delivery(&mut self, delay: f64) {
        self.phase = Phase::Idle;
        self.target = None;
        self.time_left = None;
        self.time_max = None;
        self.beacon = None;
        self.next_delay = delay;
    }

    pub fn report_collisions(&mut self, bumps: &[Bump], out: &mut Vec<Event>) {
        if bumps.is_empty() || self.collision_cd > 0.0 {
            return;
        }
        if bumps.iter().any(|b| b.kind == Hit::Traffic) {
            self.collision_cd = COLLISION_COOLDOWN;
            self.raise(1, Some("肇事逃逸 — 警方介入！·  HIT & RUN"), out);
        }
    }

    fn raise(&mut self, amount: i32, message: Option<&str>, out: &mut Vec<Event>) {
        let before = self.heat;
        self.heat = (self.heat + amount).min(HEAT_MAX);
        if self.heat <= before {
            return;
        }
        let stars = format!("通缉等级 ★{}  ·  WANTED", self.heat);
        if before == 0 {
            self.spawn_cd = 0.4;
            toast(out, message.map(str::to_owned).unwrap_or(stars), ToastKind::Bad);
        } else {
            toast(out, stars, ToastKind::Bad);
        }
        self.escape_timer = 0.0;
        self.said.push(Said::HeatRaised);
    }

    fn spawn_police(&mut self, car: &Vehicle, world: &mut World, dice: Dice) {
        let angle = dice() * PI * 2.0;
        let x = car.pos[0] + libm::cos(angle) * SPAWN_DIST;
        let z = car.pos[2] + libm::sin(angle) * SPAWN_DIST;
        let y = world.ground_height(x, z);
        let mesh = world.next_mesh();
        self.police.push(Cop { x, y, z, rot: angle, speed: 0.0, hp: POLICE_HP, hit: false, mesh });
    }

    fn clear_police(&mut self) {
        self.police.clear();
        self.bust_timer = 0.0;
        self.escape_timer = 0.0;
        self.spawn_cd = 0.0;
        self.blasts.clear();
    }

    fn pursue(&mut self, dt: f64, car: &Vehicle, world: &mut World, dice: Dice, out: &mut Vec<Event>) {
        if self.heat > 0 {
            self.spawn_cd -= dt;
            if (self.police.len() as i32) < self.heat && self.spawn_cd <= 0.0 {
                self.spawn_police(car, world, dice);
                self.spawn_cd = SPAWN_INTERVAL;
            }
        }
        let chase = car.max_speed * (0.82 + 0.035 * f64::from(self.heat));
        let mut nearest = f64::INFINITY;
        for blast in &mut self.blasts {
            blast.life -= dt;
        }
        self.blasts.retain(|b| b.life > 0.0);
        self.light_t += dt;
        for cop in &mut self.police {
            let dx = car.pos[0] - cop.x;
            let dz = car.pos[2] - cop.z;
            let dist = hypot(dx, dz);
            nearest = nearest.min(dist);
            let mut turn = libm::atan2(-dx, -dz) - cop.rot;
            while turn > PI {
                turn -= PI * 2.0;
            }
            while turn < -PI {
                turn += PI * 2.0;
            }
            cop.rot += turn.min(2.4 * dt).max(-2.4 * dt);
            let target = if dist < 5.0 { chase * 0.3 } else { chase };
            cop.speed += (target - cop.speed) * (1.5 * dt).min(1.0);
            cop.x += -libm::sin(cop.rot) * cop.speed * dt;
            cop.z += -libm::cos(cop.rot) * cop.speed * dt;
            keep_out(cop, world);
            let ground = world.ground_height(cop.x, cop.z);
            cop.y += (ground - cop.y) * (8.0 * dt).min(1.0);
        }
        if self.police.is_empty() {
            return;
        }
        if nearest < BUST_RADIUS {
            self.bust_timer += dt;
            self.escape_timer = 0.0;
            if self.bust_timer >= BUST_TIME {
                self.busted(out);
            }
        } else {
            self.bust_timer = (self.bust_timer - dt * 0.5).max(0.0);
        }
        if nearest > ESCAPE_RADIUS {
            self.escape_timer += dt;
            if self.escape_timer >= ESCAPE_TIME {
                self.escaped(out);
            }
        } else {
            self.escape_timer = (self.escape_timer - dt * 0.4).max(0.0);
        }
    }

    pub fn police_solids(&self, out: &mut Vec<Solid>) {
        for cop in &self.police {
            out.push(Solid::turned([cop.x, cop.y, cop.z], cop.rot, POLICE, Hit::Police, cop.mesh));
        }
    }

    pub fn damage(&mut self, i: usize, amount: i32, out: &mut Vec<Event>) {
        let cop = &mut self.police[i];
        cop.hp -= amount;
        if cop.hp > 0 {
            cop.hit = true;
            return;
        }
        let cop = self.police.remove(i);
        self.blasts.push(Blast { pos: [cop.x, cop.y + 0.8, cop.z], life: 0.5 });
        self.cops_busted += 1;
        let bounty = BOUNTY + i64::from(self.heat) * 20;
        self.credits += bounty;
        self.save_best();
        toast(out, format!("击毁警车  +¥{bounty}  ·  COP DOWN"), ToastKind::Good);
        self.said.push(Said::CopDestroyed);
        self.raise(1, None, out);
        self.escape_timer = 0.0;
    }

    fn busted(&mut self, out: &mut Vec<Event>) {
        let penalty = self.credits.min(150 + i64::from(self.heat) * 40);
        self.credits -= penalty;
        self.combo = 1.0;
        self.last_event = Some(true);
        toast(out, format!("被捕！  -¥{penalty}  ·  BUSTED"), ToastKind::Bad);
        self.heat = 0;
        self.clear_police();
        self.said.push(Said::Busted);
        if self.phase != Phase::Idle {
            self.end_delivery(2.5);
        }
    }

    fn escaped(&mut self, out: &mut Vec<Event>) {
        let bonus = 120 * i64::from(self.heat);
        self.credits += bonus;
        self.last_event = Some(false);
        toast(out, format!("成功甩开警方  +¥{bonus}  ·  ESCAPED"), ToastKind::Good);
        self.heat = 0;
        self.clear_police();
        self.said.push(Said::Escaped);
        self.save_best();
    }

    pub fn update(&mut self, dt: f64, car: &Vehicle, world: &mut World, dice: Dice, out: &mut Vec<Event>) {
        if self.collision_cd > 0.0 {
            self.collision_cd -= dt;
        }
        if !self.story_mode && self.phase == Phase::Idle {
            self.next_delay -= dt;
            if self.next_delay <= 0.0 {
                self.offer(false, car, dice, out);
            }
        }
        if let Some(t) = self.target
            && self.phase != Phase::Idle
        {
            let dist = hypot(car.pos[0] - t.x, car.pos[2] - t.z);
            if self.phase == Phase::Deliver {
                let left = self.time_left.unwrap_or(0.0) - dt;
                self.time_left = Some(left);
                if left <= 0.0 {
                    self.fail_delivery(out);
                }
            }
            if self.target.is_some() && dist < ARRIVE_RADIUS {
                if self.phase == Phase::Pickup {
                    self.begin_dropoff(dice, out);
                } else if self.phase == Phase::Deliver {
                    self.complete_delivery(out);
                }
            }
        }
        self.pursue(dt, car, world, dice, out);
    }

    fn save_best(&mut self) {
        if !self.story_mode && self.credits > self.best {
            self.best = self.credits;
        }
    }
}

/// A cruiser does not drive through walls (`_resolveCarVsStatic`).
fn keep_out(cop: &mut Cop, world: &World) {
    const R: f64 = 1.7;
    let (px, pz) = (cop.x, cop.z);
    for s in world.nearby_static(px, pz, 8.0) {
        let cx = px.min(s.max[0]).max(s.min[0]);
        let cz = pz.min(s.max[2]).max(s.min[2]);
        let (dx, dz) = (px - cx, pz - cz);
        let d2 = dx * dx + dz * dz;
        if d2 >= R * R {
            continue;
        }
        if d2 > 1e-6 {
            let d = d2.sqrt();
            let push = R - d;
            cop.x += (dx / d) * push;
            cop.z += (dz / d) * push;
        } else {
            let ox = (px - s.min[0]).min(s.max[0] - px);
            let oz = (pz - s.min[2]).min(s.max[2] - pz);
            if ox < oz {
                cop.x += if px - (s.min[0] + s.max[0]) * 0.5 < 0.0 { -1.0 } else { 1.0 } * (ox + R);
            } else {
                cop.z += if pz - (s.min[2] + s.max[2]) * 0.5 < 0.0 { -1.0 } else { 1.0 } * (oz + R);
            }
        }
        cop.speed *= 0.85;
    }
}

/// `toFixed(1)` of a number from 0 up.
pub fn one_decimal(x: f64) -> String {
    let tenths = (x * 10.0).round() as i64;
    format!("{}.{}", tenths / 10, tenths % 10)
}

pub fn toast(out: &mut Vec<Event>, text: impl Into<String>, kind: ToastKind) {
    out.push(Event::Toast(text.into(), kind));
}
