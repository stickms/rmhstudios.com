//! Where the eye is: the two renderers' cameras, which also say where the mouse points in the arena.

use gl::{Camera, Vec2, Vec3, vec3};

use crate::engine::consts::*;
use crate::engine::game::Game;

pub const FOV: f32 = 45.0;
const CAM_HEIGHT: f64 = 560.0;
pub const CAM_BACK: f64 = 150.0;

/// The part of the arena the flat renderer shows, and its pixels for one of the arena's.
pub const VIEW_W: f64 = ARENA_W * 0.4;
pub const VIEW_H: f64 = ARENA_H * 0.4;

pub fn flat_scale() -> f64 {
    (CANVAS_WIDTH / VIEW_W).min(CANVAS_HEIGHT / VIEW_H)
}

/// A point of the flat renderer's 1280 × 720 in the arena.
pub fn flat_aim(x: f64, y: f64, game: &Game) -> (f64, f64) {
    let p = game.player;
    let scale = flat_scale();
    let wx = (p.x - VIEW_W / 2.0) + (x - CANVAS_WIDTH / 2.0) / scale + VIEW_W / 2.0;
    let wy = (p.y - VIEW_H / 2.0) + (y - CANVAS_HEIGHT / 2.0) / scale + VIEW_H / 2.0;
    (wx.clamp(0.0, ARENA_W), wy.clamp(0.0, ARENA_H))
}

pub fn flat_to_canvas(x: f64, y: f64, game: &Game) -> (f64, f64) {
    let p = game.player;
    let scale = flat_scale();
    (
        (x - (p.x - VIEW_W / 2.0)) * scale + (CANVAS_WIDTH - VIEW_W * scale) / 2.0,
        (y - (p.y - VIEW_H / 2.0)) * scale + (CANVAS_HEIGHT - VIEW_H * scale) / 2.0,
    )
}

/// The scene's camera and what it remembers from frame to frame (`renderer3d.ts`).
#[derive(Clone, Copy, Debug)]
pub struct Chase {
    pub time: f64,
    focus_x: f64,
    focus_z: f64,
    height: f64,
    punch: f64,
    detonations: f64,
    /// The pulse of colour fringe after a blast.
    pub ca: f64,
    pub flash: f64,
    pub muzzle: f64,
    fire_timer: f64,
    pub boss_flash: f64,
    slow_mo: f64,
    eye: (f64, f64, f64),
    target: (f64, f64),
}

impl Default for Chase {
    fn default() -> Self {
        Self {
            time: 0.0,
            focus_x: ARENA_HW,
            focus_z: ARENA_HH,
            height: CAM_HEIGHT,
            punch: 0.0,
            detonations: 0.0,
            ca: 0.0,
            flash: 0.0,
            muzzle: 0.0,
            fire_timer: 0.0,
            boss_flash: 0.0,
            slow_mo: 0.0,
            eye: (ARENA_HW, CAM_HEIGHT, ARENA_HH + CAM_BACK),
            target: (ARENA_HW, ARENA_HH),
        }
    }
}

impl Chase {
    /// A frame of `dt` seconds.
    pub fn follow(&mut self, game: &Game, dt: f64, reduced: bool) {
        self.time += dt;
        let p = game.player;
        if game.detonations != self.detonations {
            self.detonations = game.detonations;
            self.ca = 1.0;
            self.punch = 22.0;
            self.flash = 11.0;
        }
        self.ca = (self.ca - dt * 3.0).max(0.0);
        self.punch = (self.punch - dt * 120.0).max(0.0);
        self.flash = (self.flash - dt * 28.0).max(0.0);
        if p.fire_timer > self.fire_timer + 0.001 {
            self.muzzle = 2.2;
        }
        self.fire_timer = p.fire_timer;
        self.muzzle = (self.muzzle - dt * 22.0).max(0.0);

        let boss = game.enemies.iter().any(|e| e.active && e.is_boss);
        let k = 1.0 - libm::exp(-9.0 * dt);
        let lookahead = 14.0;
        self.focus_x += (p.x + crate::engine::jsmath::cos(p.aim_angle) * lookahead - self.focus_x) * k;
        self.focus_z += (p.y + crate::engine::jsmath::sin(p.aim_angle) * lookahead - self.focus_z) * k;
        let height =
            CAM_HEIGHT + if boss { 40.0 } else { 0.0 } - self.punch * if reduced { 0.3 } else { 1.0 };
        self.height += (height - self.height) * k;
        let shake = if reduced { 0.25 } else { 0.5 };
        let (sx, sz) = (game.shake_x * shake, game.shake_y * shake);
        self.eye = (self.focus_x + sx, self.height, self.focus_z + CAM_BACK + sz);
        self.target = (self.focus_x + sx, self.focus_z + sz);

        // The white flash as a boss dies.
        if game.slow_mo_timer > self.slow_mo + 1e-4 {
            self.boss_flash = 1.0;
        }
        self.slow_mo = game.slow_mo_timer;
        if game.assist.calm {
            self.boss_flash = 0.0;
        }
        self.boss_flash = (self.boss_flash - dt * 3.0).max(0.0);
    }

    pub fn camera(&self) -> Camera {
        let eye = vec3(self.eye.0 as f32, self.eye.1 as f32, self.eye.2 as f32);
        let target = vec3(self.target.0 as f32, 0.0, self.target.1 as f32);
        let mut camera = Camera::new(FOV, 1.0, 6000.0).look(eye, target);
        camera.aspect = Some((CANVAS_WIDTH / CANVAS_HEIGHT) as f32);
        camera
    }

    /// The point of the arena under a point of the 1280 × 720.
    pub fn aim(&self, x: f64, y: f64) -> (f64, f64) {
        let on = Vec2::new((x / CANVAS_WIDTH * 2.0 - 1.0) as f32, -((y / CANVAS_HEIGHT * 2.0 - 1.0) as f32));
        let ray = self.camera().ray(on, (CANVAS_WIDTH / CANVAS_HEIGHT) as f32);
        match ray.plane(Vec3::ZERO, Vec3::Y) {
            Some(distance) => {
                let hit = ray.at(distance);
                (f64::from(hit.x).clamp(0.0, ARENA_W), f64::from(hit.z).clamp(0.0, ARENA_H))
            }
            None => (ARENA_HW, ARENA_HH),
        }
    }

    /// Where a point of the floor is on the 1280 × 720. None behind the eye.
    pub fn to_canvas(&self, x: f64, y: f64) -> Option<(f64, f64)> {
        let seen = self.camera().project(vec3(x as f32, 0.0, y as f32), (CANVAS_WIDTH / CANVAS_HEIGHT) as f32)?;
        (seen.z <= 1.0).then(|| {
            (
                (f64::from(seen.x) + 1.0) / 2.0 * CANVAS_WIDTH,
                (1.0 - f64::from(seen.y)) / 2.0 * CANVAS_HEIGHT,
            )
        })
    }
}

/// The run as it stood between the last two steps, `k` of the way from `before`: what a screen quicker than the steps
/// is shown.
pub fn between(before: &Game, now: &Game, k: f64) -> Game {
    let mut shown = now.clone();
    // A jump is not glided over.
    let ease = |was: f64, is: f64| if (is - was).abs() < 60.0 { was + (is - was) * k } else { is };
    shown.player.x = ease(before.player.x, now.player.x);
    shown.player.y = ease(before.player.y, now.player.y);
    for (to, was) in shown.enemies.iter_mut().zip(&before.enemies) {
        if to.active && was.active && to.id == was.id {
            (to.x, to.y) = (ease(was.x, to.x), ease(was.y, to.y));
        }
    }
    for (to, was) in shown.projectiles.iter_mut().zip(&before.projectiles) {
        if to.active && was.active && to.is_player == was.is_player {
            (to.x, to.y) = (ease(was.x, to.x), ease(was.y, to.y));
        }
    }
    for (to, was) in shown.shards.iter_mut().zip(&before.shards) {
        if to.active && was.active {
            (to.x, to.y) = (ease(was.x, to.x), ease(was.y, to.y));
        }
    }
    for (to, was) in shown.particles.iter_mut().zip(&before.particles) {
        if to.active && was.active {
            (to.x, to.y) = (ease(was.x, to.x), ease(was.y, to.y));
        }
    }
    shown
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_mouse_points_at_is_drawn_under_it() {
        let chase = Chase::default();
        let (x, y) = chase.aim(900.0, 200.0);
        let seen = chase.to_canvas(x, y).unwrap();
        assert!((seen.0 - 900.0).abs() < 1.0 && (seen.1 - 200.0).abs() < 1.0, "{seen:?}");
        let mut game = Game::new(1);
        game.start();
        let (x, y) = flat_aim(900.0, 200.0, &game);
        let seen = flat_to_canvas(x, y, &game);
        assert!((seen.0 - 900.0).abs() < 1e-9 && (seen.1 - 200.0).abs() < 1e-9);
    }
}
