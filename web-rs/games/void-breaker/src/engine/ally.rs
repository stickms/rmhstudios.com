//! The friend who joins at wave 15 (`engine/allyController.ts`).

use kit::js::mulberry32;

use super::jsmath::{atan2, hypot};
use super::map::{Obstacle, resolve};
use super::state::{Enemy, Projectile};

const REVIVE_TIME: f64 = 8.0;
const FOLLOW_DIST: f64 = 110.0;
const VISION_RANGE: f64 = 320.0;
pub const ALLY_HP: f64 = 6.0;
const SPEED: f64 = 175.0;
const FIRE_RATE: f64 = 0.65;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AllyState {
    Follow,
    Attack,
    Downed,
}

impl AllyState {
    pub fn word(self) -> &'static str {
        match self {
            Self::Follow => "follow",
            Self::Attack => "attack",
            Self::Downed => "downed",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Ally {
    pub active: bool,
    pub x: f64,
    pub y: f64,
    pub radius: f64,
    pub hp: f64,
    pub max_hp: f64,
    pub state: AllyState,
    pub revive_timer: f64,
    pub fire_timer: f64,
    pub aim_angle: f64,
    pub phase: f64,
}

impl Default for Ally {
    fn default() -> Self {
        Self {
            active: false,
            x: 0.0,
            y: 0.0,
            radius: 9.0,
            hp: ALLY_HP,
            max_hp: ALLY_HP,
            state: AllyState::Follow,
            revive_timer: 0.0,
            fire_timer: 0.0,
            aim_angle: 0.0,
            phase: 0.0,
        }
    }
}

/// What a step of the ally asks of the game.
#[derive(Default)]
pub struct Did {
    pub fire: Option<(f64, f64, f64)>,
    pub downed: bool,
}

impl Ally {
    pub fn spawn(&mut self, px: f64, py: f64) {
        self.active = true;
        self.x = px + 80.0;
        self.y = py;
        self.hp = ALLY_HP;
        self.state = AllyState::Follow;
        self.fire_timer = 1.0;
        self.revive_timer = 0.0;
    }

    /// The shot it fires goes into the pool before it looks for what hits it, as `onFire` does: the game gives that
    /// as `shoot`.
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        dt: f64,
        px: f64,
        py: f64,
        enemies: &[Enemy],
        projectiles: &mut [Projectile],
        obstacles: &[Obstacle],
        rng: &mut i32,
        mut shoot: impl FnMut(&mut [Projectile], f64, f64, f64),
    ) -> bool {
        if !self.active {
            return false;
        }
        self.phase += dt;
        if self.state == AllyState::Downed {
            self.revive_timer -= dt;
            if self.revive_timer <= 0.0 {
                self.state = AllyState::Follow;
                self.hp = (ALLY_HP * 0.4).ceil();
            }
            return false;
        }
        let mut nearest: Option<(f64, f64)> = None;
        let mut nearest_dist = f64::INFINITY;
        for e in enemies {
            if !e.active || !e.alive() {
                continue;
            }
            // Bosses are left alone four times in five.
            if e.is_boss && mulberry32(rng) < 0.80 {
                continue;
            }
            let d = hypot(e.x - self.x, e.y - self.y);
            if d < nearest_dist && d < VISION_RANGE {
                nearest_dist = d;
                nearest = Some((e.x, e.y));
            }
        }
        if nearest.is_some() && self.state == AllyState::Follow {
            self.state = AllyState::Attack;
        }
        if nearest.is_none() && self.state == AllyState::Attack {
            self.state = AllyState::Follow;
        }
        let dist_to_player = hypot(px - self.x, py - self.y);
        match nearest {
            Some((nx, ny)) if self.state == AllyState::Attack => {
                let (dx, dy) = (nx - self.x, ny - self.y);
                let len = hypot(dx, dy);
                if len > 50.0 {
                    self.x += (dx / len) * SPEED * 0.55 * dt;
                    self.y += (dy / len) * SPEED * 0.55 * dt;
                }
                self.aim_angle = atan2(ny - self.y, nx - self.x);
                self.fire_timer -= dt;
                if self.fire_timer <= 0.0 {
                    self.fire_timer = FIRE_RATE;
                    shoot(projectiles, self.x, self.y, self.aim_angle);
                }
            }
            _ => {
                if dist_to_player > FOLLOW_DIST + 25.0 {
                    let (dx, dy) = (px - self.x, py - self.y);
                    let len = hypot(dx, dy);
                    self.x += (dx / len) * SPEED * dt;
                    self.y += (dy / len) * SPEED * dt;
                }
            }
        }
        (self.x, self.y) = resolve(self.x, self.y, self.radius, obstacles);
        let mut downed = false;
        for proj in projectiles.iter_mut() {
            if !proj.active || proj.is_player {
                continue;
            }
            if hypot(proj.x - self.x, proj.y - self.y) < proj.radius + self.radius {
                proj.active = false;
                self.hp -= proj.damage;
                if self.hp <= 0.0 {
                    self.hp = 0.0;
                    self.state = AllyState::Downed;
                    self.revive_timer = REVIVE_TIME;
                    downed = true;
                }
                break;
            }
        }
        downed
    }
}
