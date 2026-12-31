//! Turning around a thing, by the rules of three.js's `OrbitControls`: what is dragged keeps going for a moment.

use std::f32::consts::{PI, TAU};

use gl::{Camera, Vec2, Vec3, vec3};

/// What somebody does, in pixels of the page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Press {
    /// A drag with one finger or the first button.
    Turn(Vec2),
    /// A drag with two fingers or the second button.
    Shift(Vec2),
    /// Farther than 1, nearer below it.
    Zoom(f32),
}

/// What is left after a sixtieth of a second of what a drag began.
const KEPT: f32 = 0.95;
/// What a key does, in pixels of a drag.
const KEY: f32 = 60.0;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Place {
    target: Vec3,
    /// Around the upright axis from +Z, and down from above.
    turn: f32,
    down: f32,
    far: f32,
}

impl Place {
    fn way(&self) -> Vec3 {
        vec3(self.down.sin() * self.turn.sin(), self.down.cos(), self.down.sin() * self.turn.cos())
    }
}

#[derive(Clone, Debug)]
pub struct Orbit {
    at: Place,
    first: Place,
    fov: f32,
    /// The least and most from the target, and from straight above.
    far: [f32; 2],
    down: [f32; 2],
    /// How much is still to come of a turn and of a shift.
    turning: Vec2,
    shifting: Vec3,
    /// The canvas's height in pixels of the page.
    pub height: f32,
    pub touched: bool,
}

impl Orbit {
    /// Looks at `target` from `eye`. The distance and the height it may have are parts of `far`.
    pub fn new(fov: f32, target: Vec3, eye: Vec3, far: [f32; 2], down: [f32; 2]) -> Self {
        let off = eye - target;
        let away = off.length().max(1e-4);
        let at = Place { target, turn: off.x.atan2(off.z), down: (off.y / away).clamp(-1.0, 1.0).acos(), far: away };
        Self {
            at,
            first: at,
            fov,
            far,
            down,
            turning: Vec2::ZERO,
            shifting: Vec3::ZERO,
            height: 1.0,
            touched: false,
        }
    }

    pub fn press(&mut self, press: Press) {
        self.touched = true;
        let high = self.height.max(1.0);
        match press {
            Press::Turn(by) => self.turning -= by * (TAU / high),
            Press::Shift(by) => {
                // As far as the finger went, at the target's distance.
                let one = 2.0 * self.at.far * (self.fov.to_radians() / 2.0).tan() / high;
                let camera = self.camera(1.0, 2.0);
                self.shifting += (camera.rot * vec3(-by.x, by.y, 0.0)) * one;
            }
            Press::Zoom(by) => self.at.far = (self.at.far * by).clamp(self.far[0], self.far[1]),
        }
    }

    /// The keys' share: arrows turn, plus and minus go nearer and away, and 0 goes back. False for any other.
    pub fn key(&mut self, key: &str) -> bool {
        let turn = |x, y| Press::Turn(Vec2::new(x, y) * KEY);
        self.press(match key {
            "ArrowLeft" => turn(1.0, 0.0),
            "ArrowRight" => turn(-1.0, 0.0),
            "ArrowUp" => turn(0.0, 1.0),
            "ArrowDown" => turn(0.0, -1.0),
            "+" | "=" => Press::Zoom(0.9),
            "-" | "_" => Press::Zoom(1.0 / 0.9),
            "0" | "Home" => {
                self.reset();
                return true;
            }
            _ => return false,
        });
        true
    }

    /// Back to the view it began with.
    pub fn reset(&mut self) {
        (self.at, self.touched) = (self.first, false);
        (self.turning, self.shifting) = (Vec2::ZERO, Vec3::ZERO);
    }

    /// Goes on by `dt` seconds. With `still` it stops where the hand does.
    pub fn step(&mut self, dt: f32, still: bool) {
        // The page's frames may come at any pace: a drag ends in the same place at all of them.
        let kept = if still { 0.0 } else { KEPT.powf(dt * 60.0) };
        let part = 1.0 - kept;
        self.at.turn += self.turning.x * part;
        self.at.down = (self.at.down + self.turning.y * part).clamp(self.down[0].max(1e-4), self.down[1].min(PI - 1e-4));
        self.at.target += self.shifting * part;
        self.at.far = self.at.far.clamp(self.far[0], self.far[1]);
        self.turning *= kept;
        self.shifting *= kept;
        if self.turning.length_squared() < 1e-9 && self.shifting.length_squared() < 1e-9 * self.at.far * self.at.far {
            (self.turning, self.shifting) = (Vec2::ZERO, Vec3::ZERO);
        }
    }

    pub fn moving(&self) -> bool {
        self.turning != Vec2::ZERO || self.shifting != Vec3::ZERO
    }

    /// `near` and `far` are how far it sees.
    pub fn camera(&self, near: f32, far: f32) -> Camera {
        let eye = self.at.target + self.at.way() * self.at.far;
        Camera::new(self.fov, near, far).look(eye, self.at.target)
    }
    /// How far it was at first.
    pub fn away(&self) -> f32 {
        self.first.far
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn orbit() -> Orbit {
        let mut out = Orbit::new(30.0, Vec3::Y, vec3(0.0, 1.0, 4.0), [2.0, 8.0], [PI / 3.0, PI * 2.0 / 3.0]);
        out.height = 400.0;
        out
    }
    fn eye(of: &Orbit) -> Vec3 {
        of.camera(0.1, 10.0).at
    }

    #[test]
    fn a_drag_ends_where_it_was_meant_to_at_any_pace() {
        // A quarter of the height is a quarter of the way round, and the model follows the finger.
        for pace in [1.0 / 30.0, 1.0 / 144.0] {
            let mut orbit = orbit();
            orbit.press(Press::Turn(Vec2::new(100.0, 0.0)));
            for _ in 0..600 {
                orbit.step(pace, false);
            }
            assert!((eye(&orbit) - vec3(-4.0, 1.0, 0.0)).length() < 0.01, "{:?}", eye(&orbit));
            assert!(!orbit.moving());
        }
        let mut orbit = orbit();
        orbit.press(Press::Turn(Vec2::new(100.0, 0.0)));
        orbit.step(0.001, true);
        assert!(!orbit.moving() && (eye(&orbit).x + 4.0).abs() < 0.01);
    }

    #[test]
    fn it_stays_within_its_bounds_and_goes_back() {
        let mut orbit = orbit();
        orbit.press(Press::Zoom(100.0));
        orbit.press(Press::Turn(Vec2::new(0.0, 4000.0)));
        orbit.press(Press::Shift(Vec2::new(0.0, 200.0)));
        orbit.step(1.0, true);
        let target = orbit.at.target;
        assert!(((eye(&orbit) - target).length() - 8.0).abs() < 1e-4 && (orbit.at.down - PI / 3.0).abs() < 1e-4);
        assert!(target.y > 1.0, "the model follows the finger down: {target:?}");
        assert!(orbit.key("ArrowLeft") && !orbit.key("a") && orbit.key("0"));
        assert_eq!((eye(&orbit), orbit.touched), (vec3(0.0, 1.0, 4.0), false));
    }
}
