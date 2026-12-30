//! `entities/Player.ts`, without its drawing and its blinking.

use serde::{Deserialize, Serialize};

use super::collision::{resolve_x, resolve_y, tile, touching_wall};
use super::data::*;
use super::save::Run;
use super::{Events, Input, Rect, hypot};

kit::names!(
    /// What the body is doing.
    Anim { Idle = "idle", Running = "run", Jump = "jump", Fall = "fall", Dash = "dash", Wall = "wall", Spin = "spin",
        Down = "down" }
);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Player {
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    pub grounded: bool,
    pub facing: f64,
    pub coyote: f64,
    pub jump_buffer: f64,
    pub air_jumps: f64,
    pub dash_timer: f64,
    pub dash_cooldown: f64,
    pub dash_dir_x: f64,
    pub dash_dir_y: f64,
    pub wall_dir: f64,
    pub wall_stick: f64,
    pub wall_jump_lock: f64,
    pub invuln: f64,
    pub frozen: bool,
    pub anim: Anim,
    pub anim_time: f64,
    pub spin_timer: f64,
}

impl Default for Player {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            vx: 0.0,
            vy: 0.0,
            grounded: false,
            facing: 1.0,
            coyote: 0.0,
            jump_buffer: 0.0,
            air_jumps: 0.0,
            dash_timer: 0.0,
            dash_cooldown: 0.0,
            dash_dir_x: 1.0,
            dash_dir_y: 0.0,
            wall_dir: 0.0,
            wall_stick: 0.0,
            wall_jump_lock: 0.0,
            invuln: 0.0,
            frozen: false,
            anim: Anim::Idle,
            anim_time: 0.0,
            spin_timer: 0.0,
        }
    }
}

fn approach(value: f64, target: f64, by: f64) -> f64 {
    if value < target {
        (value + by).min(target)
    } else if value > target {
        (value - by).max(target)
    } else {
        target
    }
}

/// What the room lets the player do to it.
pub struct Around<'a> {
    pub grid: &'a mut Vec<String>,
    pub room: &'a str,
    pub save: &'a mut Run,
    pub events: &'a mut Events,
}

impl Player {
    pub fn rect(&self) -> Rect {
        Rect { x: self.x, y: self.y, w: PLAYER_W, h: PLAYER_H }
    }

    pub fn reset(&mut self, x: f64, y: f64, facing: f64) {
        // What the TypeScript's `reset` does not touch stays: the way of the last dash, frozen and the time.
        let (dash_dir_x, dash_dir_y, frozen, anim_time) =
            (self.dash_dir_x, self.dash_dir_y, self.frozen, self.anim_time);
        *self = Self { x, y, facing, dash_dir_x, dash_dir_y, frozen, anim_time, ..Self::default() };
    }

    pub fn update(&mut self, dt: f64, input: &Input, at: &mut Around) {
        if self.invuln > 0.0 {
            self.invuln -= dt;
        }
        if self.spin_timer > 0.0 {
            self.spin_timer -= dt;
        }
        if self.frozen {
            self.vx = 0.0;
            self.anim_time += dt;
            return;
        }
        let want_jump = input.jump();
        let hold_jump = input.jump_held();
        let left = input.left();
        let right = input.right();
        let move_dir = f64::from(i8::from(right) - i8::from(left));
        if self.dash_cooldown > 0.0 {
            self.dash_cooldown -= dt;
        }

        // Dash.
        if input.dash()
            && at.save.abilities.dash
            && self.dash_cooldown <= 0.0
            && self.dash_timer <= 0.0
            && self.air_jumps < 2.0
        {
            let mut dx = move_dir;
            let dy = f64::from(i8::from(input.down()) - i8::from(input.up()));
            if dx == 0.0 && dy == 0.0 {
                dx = self.facing;
            }
            let mut length = hypot(dx, dy);
            if length == 0.0 {
                length = 1.0;
            }
            self.dash_dir_x = dx / length;
            self.dash_dir_y = dy / length;
            self.dash_timer = DASH_TIME;
            self.dash_cooldown = DASH_COOLDOWN;
            self.invuln = self.invuln.max(DASH_TIME + 0.04);
            if dx != 0.0 {
                self.facing = if dx > 0.0 { 1.0 } else { -1.0 };
            }
            self.air_jumps = self.air_jumps.max(1.0);
            let (cx, cy) = (self.x + PLAYER_W / 2.0, self.y + PLAYER_H / 2.0);
            at.events.burst(color::NEON_CYAN, [cx, cy, 8.0, 60.0, 0.0, 0.25, 2.0]);
            at.events.sfx("dash");
        }

        if self.dash_timer > 0.0 {
            self.dash_timer -= dt;
            self.vx = self.dash_dir_x * DASH_SPEED;
            self.vy = self.dash_dir_y * DASH_SPEED * 0.85;
            at.events.trail(self.x + PLAYER_W / 2.0, self.y + PLAYER_H / 2.0, color::NEON_CYAN);
        } else {
            let accel = if self.grounded { ACCEL } else { AIR_ACCEL };
            if self.wall_jump_lock > 0.0 {
                self.wall_jump_lock -= dt;
            }
            if move_dir != 0.0 && self.wall_jump_lock <= 0.0 {
                self.vx = approach(self.vx, move_dir * RUN_SPEED, accel * dt);
                self.facing = if move_dir > 0.0 { 1.0 } else { -1.0 };
            } else if self.wall_jump_lock <= 0.0 {
                self.vx = approach(self.vx, 0.0, FRICTION * dt);
            }
        }

        // Coyote time and the buffered jump.
        if self.grounded {
            self.coyote = COYOTE_TIME;
            self.air_jumps = 0.0;
        } else {
            self.coyote -= dt;
        }
        if want_jump {
            self.jump_buffer = JUMP_BUFFER_TIME;
        } else {
            self.jump_buffer -= dt;
        }

        // The Card Grip.
        let can_grip = at.save.abilities.wall_grip;
        let mut sliding = false;
        if !self.grounded && self.dash_timer <= 0.0 && can_grip {
            let on_right = touching_wall(at.grid, self.rect(), 1);
            let on_left = touching_wall(at.grid, self.rect(), -1);
            let pushing = on_right && right || on_left && left;
            if (on_right || on_left) && self.vy > -20.0 {
                self.wall_dir = if on_right { 1.0 } else { -1.0 };
                if pushing || self.wall_stick > 0.0 {
                    sliding = true;
                    if pushing {
                        self.wall_stick = WALL_STICK_TIME;
                    } else {
                        self.wall_stick -= dt;
                    }
                    if self.vy > WALL_SLIDE_SPEED {
                        self.vy = WALL_SLIDE_SPEED;
                    }
                    self.air_jumps = 0.0;
                    // The page draws one in three of these, as the TypeScript does.
                    let x = self.x + if self.wall_dir > 0.0 { PLAYER_W } else { 0.0 };
                    at.events.dust(x, self.y + PLAYER_H, -self.wall_dir);
                }
            } else {
                self.wall_dir = 0.0;
            }
        } else {
            self.wall_dir = 0.0;
        }

        // Jump.
        if self.jump_buffer > 0.0 {
            if self.coyote > 0.0 {
                self.vy = JUMP_VELOCITY;
                self.jump_buffer = 0.0;
                self.coyote = 0.0;
                self.grounded = false;
                let (cx, feet) = (self.x + PLAYER_W / 2.0, self.y + PLAYER_H);
                at.events.burst("#5a5048", [cx, feet, 5.0, 40.0, 120.0, 0.25, 1.0]);
                at.events.sfx("jump");
            } else if sliding && can_grip {
                self.vy = WALL_JUMP_VY;
                self.vx = -self.wall_dir * WALL_JUMP_VX;
                self.facing = if self.wall_dir > 0.0 { -1.0 } else { 1.0 };
                self.wall_jump_lock = 0.12;
                self.wall_stick = 0.0;
                self.jump_buffer = 0.0;
                at.events.sfx("jump");
                let x = self.x + if self.wall_dir > 0.0 { PLAYER_W } else { 0.0 };
                at.events.burst(color::NEON_GREEN, [x, self.y + PLAYER_H / 2.0, 7.0, 70.0, 60.0, 0.3, 2.0]);
            } else if at.save.abilities.double_jump && self.air_jumps < 1.0 {
                self.vy = DOUBLE_JUMP_VELOCITY;
                self.air_jumps = 1.0;
                self.jump_buffer = 0.0;
                self.spin_timer = 0.42;
                let (cx, feet) = (self.x + PLAYER_W / 2.0, self.y + PLAYER_H);
                at.events.burst(color::CHIP, [cx, feet, 10.0, 90.0, 120.0, 0.4, 2.0]);
                at.events.sfx("doublejump");
            }
        }

        // Gravity.
        if self.dash_timer <= 0.0 {
            let mult = if self.vy < 0.0 && hold_jump { JUMP_HOLD_GRAVITY_MULT } else { 1.0 };
            self.vy += GRAVITY * mult * dt;
            if self.vy > MAX_FALL_SPEED {
                self.vy = MAX_FALL_SPEED;
            }
        }

        // Collision.
        let drop_through = input.down();
        let dx = self.vx * dt;
        let (x, vx, hit) = resolve_x(at.grid, self.rect(), dx);
        if hit != 0 && self.dash_timer > 0.0 {
            self.dash_break(at, hit);
        }
        self.x = x;
        if vx == 0.0 && self.dash_timer <= 0.0 {
            self.vx = 0.0;
        }
        let dy = self.vy * dt;
        let fall_speed = self.vy;
        let was_airborne = !self.grounded;
        let (y, vy, grounded) = resolve_y(at.grid, self.rect(), dy, drop_through);
        self.y = y;
        if vy == 0.0 {
            self.vy = 0.0;
        }
        self.grounded = grounded;
        if was_airborne && self.grounded && fall_speed > 150.0 {
            at.events.sfx("land");
        }

        self.animate(dt, move_dir, sliding, input);
    }

    fn dash_break(&mut self, at: &mut Around, way: i8) {
        let probe = if way > 0 { self.x + PLAYER_W + 1.0 } else { self.x - 1.0 };
        let col = tile(probe);
        for row in tile(self.y + 1.0)..=tile(self.y + PLAYER_H - 1.0) {
            if super::world::break_chip_wall(at.grid, at.room, at.save, col, row) {
                let (x, y) = (f64::from(col) * TILE + 8.0, f64::from(row) * TILE + 8.0);
                at.events.burst(color::CHIP, [x, y, 14.0, 120.0, 200.0, 0.5, 2.0]);
            }
        }
    }

    fn animate(&mut self, dt: f64, move_dir: f64, sliding: bool, input: &Input) {
        let next = if self.spin_timer > 0.0 {
            Anim::Spin
        } else if self.dash_timer > 0.0 {
            Anim::Dash
        } else if sliding {
            Anim::Wall
        } else if !self.grounded {
            if self.vy < -10.0 { Anim::Jump } else { Anim::Fall }
        } else if move_dir != 0.0 {
            Anim::Running
        } else if input.down() {
            Anim::Down
        } else {
            Anim::Idle
        };
        if next != self.anim {
            self.anim = next;
            self.anim_time = 0.0;
        } else {
            self.anim_time += dt;
        }
    }
}
