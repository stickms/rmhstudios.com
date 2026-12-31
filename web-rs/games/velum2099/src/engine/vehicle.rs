//! The car (`vehicle/Vehicle.ts`): steering, drift and what it runs into.

use std::f64::consts::PI;

use serde::{Deserialize, Serialize};

use super::Dice;
use super::world::{Hit, Solid};

const BRAKE_FORCE: f64 = 30.0;
const ACCELERATION: f64 = 18.0;
const FRICTION: f64 = 5.0;
pub const MAX_STEER: f64 = 0.65;
const STEER_SPEED: f64 = 2.8;
const STEER_RETURN: f64 = 4.5;
const DRIFT_STEER: f64 = 1.8;
const DRIFT_MAX_STEER: f64 = 1.0;
const DRIFT_LATERAL_FRICTION: f64 = 3.0;
const DRIFT_GRIP: f64 = 0.15;
const COOLDOWN: f64 = 0.3;
const HALF_WIDTH: f64 = 0.85;
const HALF_LENGTH: f64 = 2.1;
const HALF_HEIGHT: f64 = 0.65;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Keys {
    pub forward: bool,
    pub backward: bool,
    pub left: bool,
    pub right: bool,
    pub handbrake: bool,
}

/// The stick and buttons of a finger.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Touch {
    pub active: bool,
    pub steer: f64,
    pub throttle: f64,
    pub brake: f64,
    pub handbrake: bool,
    pub fire: bool,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Cooling {
    #[serde(skip)]
    mesh: u32,
    left: f64,
}

/// What was run into, and how far the car was pushed.
#[derive(Clone, Copy, Debug)]
pub struct Bump {
    pub kind: Hit,
    pub push: [f64; 2],
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Vehicle {
    pub pos: [f64; 3],
    /// Heading.
    pub ry: f64,
    pub velocity: f64,
    pub lateral: f64,
    pub steer: f64,
    pub throttle: f64,
    pub brake: f64,
    pub handbrake: bool,
    pub drifting: bool,
    /// How far the body is drawn turned past the heading.
    pub drift_angle: f64,
    pub ground_y: f64,
    pub max_speed: f64,
    pub drift_kick: f64,
    pub cooling: Vec<Cooling>,
}

impl Default for Vehicle {
    fn default() -> Self {
        Self {
            pos: [0.0; 3],
            ry: 0.0,
            velocity: 0.0,
            lateral: 0.0,
            steer: 0.0,
            throttle: 0.0,
            brake: 0.0,
            handbrake: false,
            drifting: false,
            drift_angle: 0.0,
            ground_y: 0.0,
            max_speed: 55.0,
            drift_kick: 0.35,
            cooling: Vec::new(),
        }
    }
}

/// `v.applyEuler` for a turn about y, through the quaternion as three.js goes, so that the last bit agrees.
pub fn turned(v: [f64; 3], ry: f64) -> [f64; 3] {
    let (qy, qw) = (libm::sin(ry / 2.0), libm::cos(ry / 2.0));
    let [vx, vy, vz] = v;
    let tx = 2.0 * (qy * vz);
    let ty = 0.0;
    let tz = 2.0 * -(qy * vx);
    [vx + qw * tx + qy * tz, vy + qw * ty, vz + qw * tz - qy * tx]
}

/// Two axes of a footprint, each with its half length.
type Axes = [(f64, f64, f64); 2];

/// Separating axes on the ground: the way out, from the obstacle to the car, and how deep.
fn sat(car: Axes, other: Axes, dx: f64, dz: f64) -> Option<(f64, f64, f64)> {
    let mut best = (f64::INFINITY, 0.0, 0.0);
    for (ax, az, _) in [car[0], car[1], other[0], other[1]] {
        let reach = |axes: Axes| {
            (axes[0].0 * ax + axes[0].1 * az).abs() * axes[0].2 + (axes[1].0 * ax + axes[1].1 * az).abs() * axes[1].2
        };
        let dist = dx * ax + dz * az;
        let overlap = reach(car) + reach(other) - dist.abs();
        if overlap <= 0.0 {
            return None;
        }
        if overlap < best.0 {
            let s = if dist < 0.0 { -1.0 } else { 1.0 };
            best = (overlap, ax * s, az * s);
        }
    }
    Some((best.1, best.2, best.0))
}

/// What a collision moves that is not the car.
pub trait Pushed {
    fn push(&mut self, kind: Hit, mesh: u32, by: [f64; 3]);
}

impl Vehicle {
    pub fn update(&mut self, dt: f64, keys: Keys, m: Touch, dice: Dice) {
        let touch_steer = m.active && m.steer.abs() > 0.02;
        let touch_drive = m.active && (m.throttle > 0.02 || m.brake > 0.02);
        self.throttle = if touch_drive { m.throttle.min(1.0) } else { f64::from(u8::from(keys.forward)) };
        self.brake = if touch_drive { m.brake.min(1.0) } else { f64::from(u8::from(keys.backward)) };
        self.handbrake = keys.handbrake || (m.active && m.handbrake);

        let was = self.drifting;
        self.drifting = self.handbrake && self.velocity.abs() > 3.0;
        if self.drifting && !was {
            let way = if self.steer != 0.0 {
                self.steer.signum()
            } else if dice() < 0.5 {
                1.0
            } else {
                -1.0
            };
            self.lateral += way * self.velocity.abs() * self.drift_kick;
        }

        let most = if self.drifting { DRIFT_MAX_STEER } else { MAX_STEER };
        let speed = if self.drifting { STEER_SPEED * DRIFT_STEER } else { STEER_SPEED };
        if touch_steer {
            let target = m.steer.clamp(-1.0, 1.0) * most;
            if self.steer < target {
                self.steer = (self.steer + speed * dt).min(target);
            } else if self.steer > target {
                self.steer = (self.steer - speed * dt).max(target);
            }
        } else if keys.left {
            self.steer = (self.steer + speed * dt).min(most);
        } else if keys.right {
            self.steer = (self.steer - speed * dt).max(-most);
        } else if self.steer > 0.0 {
            self.steer = (self.steer - STEER_RETURN * dt).max(0.0);
        } else if self.steer < 0.0 {
            self.steer = (self.steer + STEER_RETURN * dt).min(0.0);
        }

        if self.throttle > 0.0 {
            self.velocity += ACCELERATION * self.throttle * dt;
        }
        if self.brake > 0.0 {
            self.velocity -= BRAKE_FORCE * self.brake * dt;
        }

        if self.drifting {
            self.velocity *= libm::pow(0.55, dt);
            self.lateral += self.steer * self.velocity.abs() * dt * 1.2;
        } else if self.lateral.abs() > 0.01 {
            self.lateral *= libm::pow(DRIFT_GRIP, dt);
            if self.lateral.abs() < 0.5 {
                self.lateral *= libm::pow(0.01, dt);
            }
        }

        let grip = if self.drifting { DRIFT_LATERAL_FRICTION * 0.3 } else { DRIFT_LATERAL_FRICTION };
        if self.lateral > 0.0 {
            self.lateral = (self.lateral - grip * dt).max(0.0);
        } else if self.lateral < 0.0 {
            self.lateral = (self.lateral + grip * dt).min(0.0);
        }
        let most_sideways = self.velocity.abs() * 0.5;
        self.lateral = self.lateral.min(most_sideways).max(-most_sideways);

        if self.throttle == 0.0 && self.brake == 0.0 && !self.drifting {
            if self.velocity > 0.0 {
                self.velocity = (self.velocity - FRICTION * dt).max(0.0);
            } else if self.velocity < 0.0 {
                self.velocity = (self.velocity + FRICTION * dt).min(0.0);
            }
        }
        self.velocity = self.velocity.min(self.max_speed).max(-self.max_speed * 0.3);

        let turning = (self.velocity.abs() / 5.0).min(1.0);
        let sign = if self.velocity >= 0.0 { 1.0 } else { -1.0 };
        let rate = if self.drifting { 2.0 } else { 1.5 };
        self.ry += self.steer * sign * turning * dt * rate;

        for (axis, amount) in [([0.0, 0.0, -1.0], self.velocity * dt), ([1.0, 0.0, 0.0], self.lateral * dt)] {
            let way = turned(axis, self.ry);
            for i in 0..3 {
                self.pos[i] += way[i] * amount;
            }
        }
        let smooth = 1.0 - libm::exp(-12.0 * dt);
        self.pos[1] += (self.ground_y - self.pos[1]) * smooth;

        let lean = if self.drifting { libm::atan2(self.lateral, self.velocity.abs().max(1.0)) * 0.5 } else { 0.0 };
        self.drift_angle += (lean - self.drift_angle) * (8.0 * dt).min(1.0);
    }

    fn bounds(&self) -> ([f64; 3], [f64; 3]) {
        let (cos, sin) = (libm::cos(self.ry).abs(), libm::sin(self.ry).abs());
        let ext_x = HALF_WIDTH * cos + HALF_LENGTH * sin;
        let ext_z = HALF_WIDTH * sin + HALF_LENGTH * cos;
        let [x, y, z] = self.pos;
        ([x - ext_x, y, z - ext_z], [x + ext_x, y + HALF_HEIGHT * 2.0, z + ext_z])
    }

    /// `checkCollisions`: what was newly hit.
    pub fn collide(&mut self, solids: &[Solid], dt: f64, world: &mut impl Pushed) -> Vec<Bump> {
        let mut bounds = self.bounds();
        let (ca, sa) = (libm::cos(self.ry), libm::sin(self.ry));
        let axes: Axes = [(ca, -sa, HALF_WIDTH), (sa, ca, HALF_LENGTH)];
        for c in &mut self.cooling {
            c.left -= dt;
        }
        self.cooling.retain(|c| c.left > 0.0);

        let mut bumps = Vec::new();
        let mut pushed = false;
        for col in solids {
            if pushed {
                bounds = self.bounds();
            }
            if (0..3).any(|i| col.max[i] < bounds.0[i] || col.min[i] > bounds.1[i]) {
                continue;
            }
            let other: Axes = match col.obb {
                Some([angle, hw, hd]) => {
                    let (cb, sb) = (libm::cos(angle), libm::sin(angle));
                    [(cb, -sb, hw), (sb, cb, hd)]
                }
                None => [(1.0, 0.0, (col.max[0] - col.min[0]) * 0.5), (0.0, 1.0, (col.max[2] - col.min[2]) * 0.5)],
            };
            let (cx, cz) = ((col.min[0] + col.max[0]) * 0.5, (col.min[2] + col.max[2]) * 0.5);
            let Some((nx, nz, depth)) = sat(axes, other, self.pos[0] - cx, self.pos[2] - cz) else { continue };
            let depth = depth + 0.05;
            let (px, pz) = (nx * depth, nz * depth);
            let new = !self.cooling.iter().any(|c| c.mesh == col.mesh);
            match col.kind {
                Hit::Building | Hit::Barrier | Hit::Pole => {
                    self.pos[0] += px;
                    self.pos[2] += pz;
                    pushed = true;
                    if self.velocity.abs() > 0.1 {
                        let way = turned([0.0, 0.0, -1.0], self.ry);
                        let dot = way[0] * nx + way[2] * nz;
                        if dot < 0.0 {
                            self.velocity *= (1.0 + dot).max(0.0);
                        }
                    }
                }
                Hit::Traffic => {
                    self.pos[0] += px * 1.5;
                    self.pos[2] += pz * 1.5;
                    pushed = true;
                    if new {
                        self.velocity *= 0.2;
                        world.push(col.kind, col.mesh, [-(px * 0.5), 0.0, -(pz * 0.5)]);
                    }
                }
                Hit::Police => {
                    self.pos[0] += px;
                    self.pos[2] += pz;
                    pushed = true;
                    if new {
                        self.velocity *= 0.45;
                        world.push(col.kind, col.mesh, [-(px * 0.7), 0.0, -(pz * 0.7)]);
                    }
                }
                Hit::Cone => {
                    if new {
                        self.velocity *= 0.9;
                        world.push(col.kind, col.mesh, [-(nx * (depth + 0.6) * 3.0), 0.2, -(nz * (depth + 0.6) * 3.0)]);
                    }
                }
            }
            if new {
                self.cooling.push(Cooling { mesh: col.mesh, left: COOLDOWN });
                bumps.push(Bump { kind: col.kind, push: [px, pz] });
            }
        }
        bumps
    }

    pub fn speed_kmh(&self) -> f64 {
        self.velocity.abs() * 3.6
    }

    /// The heading brought into a half turn either way, for what only draws it.
    pub fn heading(&self) -> f64 {
        (self.ry + PI).rem_euclid(2.0 * PI) - PI
    }
}
