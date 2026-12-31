//! The laser on the hood (`gameplay/Weapon.ts`).

use serde::{Deserialize, Serialize};

use super::mission::{Mission, toast};
use super::vehicle::Vehicle;
use super::{Event, ToastKind};

const BOLT_SPEED: f64 = 150.0;
const BOLT_LIFE: f64 = 1.1;
const INTERVAL: f64 = 0.16;
const HIT_RADIUS: f64 = 3.2;
const HEAT_PER_SHOT: f64 = 0.13;
const COOL: f64 = 0.35;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Bolt {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub ry: f64,
    dx: f64,
    dz: f64,
    life: f64,
    pub alive: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Weapon {
    cooldown: f64,
    pub heat: f64,
    pub overheated: bool,
    pub bolts: Vec<Bolt>,
    /// The spent ones, the last first to be used again.
    pool: Vec<usize>,
}

impl Weapon {
    pub fn fire(&mut self, car: &Vehicle, out: &mut Vec<Event>) -> bool {
        if self.cooldown > 0.0 || self.overheated {
            return false;
        }
        self.cooldown = INTERVAL;
        let ry = car.ry;
        let (dx, dz) = (-libm::sin(ry), -libm::cos(ry));
        let bolt = Bolt {
            x: car.pos[0] + dx * 3.2,
            y: car.pos[1] + 0.7,
            z: car.pos[2] + dz * 3.2,
            ry,
            dx,
            dz,
            life: BOLT_LIFE,
            alive: true,
        };
        match self.pool.pop() {
            Some(i) => self.bolts[i] = bolt,
            None => self.bolts.push(bolt),
        }
        self.heat = (self.heat + HEAT_PER_SHOT).min(1.0);
        if self.heat >= 1.0 {
            self.overheated = true;
            toast(out, "激光过热 — 冷却中  ·  LASER OVERHEAT", ToastKind::Bad);
        }
        true
    }

    pub fn update(&mut self, dt: f64, mission: &mut Mission, out: &mut Vec<Event>) {
        if self.cooldown > 0.0 {
            self.cooldown -= dt;
        }
        self.heat = (self.heat - COOL * dt).max(0.0);
        if self.overheated && self.heat <= 0.25 {
            self.overheated = false;
        }
        for (i, b) in self.bolts.iter_mut().enumerate() {
            if !b.alive {
                continue;
            }
            b.x += b.dx * BOLT_SPEED * dt;
            b.z += b.dz * BOLT_SPEED * dt;
            b.life -= dt;
            if b.life <= 0.0 {
                b.alive = false;
                self.pool.push(i);
                continue;
            }
            let hit = mission.police.iter().position(|cop| {
                let (dx, dz) = (cop.x - b.x, cop.z - b.z);
                dx * dx + dz * dz < HIT_RADIUS * HIT_RADIUS
            });
            if let Some(cop) = hit {
                mission.damage(cop, 1, out);
                b.alive = false;
                self.pool.push(i);
            }
        }
    }
}
