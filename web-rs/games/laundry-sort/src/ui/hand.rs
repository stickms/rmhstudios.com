//! The player's hand (`PointerRig.tsx`): a mouse, a finger, a pen or the keyboard.
//!
//! One at a time, whatever a screen can feel: a mouse is one, and all play for one board. The first finger on the room
//! has the hand until it lifts. Held down and drawn through the laundry, it gathers whatever it passes.

use kit::Hands;

use crate::engine::data::{ASPECT, RULES};
use crate::engine::round::Round;
use crate::engine::script::hypot;
use crate::engine::solver::Ray;

/// On a screen that goes from -1 to 1 both ways: how far the keys go in a second, and how near each other a sweep
/// feels for cloth, at most so often a frame.
const KEY_SPEED: f64 = 1.5;
const SWEEP_STEP: f64 = 0.04;
const MOST_STEPS: f64 = 12.0;
/// What `data-touch` calls the room.
pub const ROOM: &str = "room";

type Point = (f64, f64);

pub struct Hand {
    /// The one that has the room, and where it was last.
    finger: Option<(i32, Point)>,
    /// Where the keys stand.
    pub cursor: Point,
    /// The keys have the hand closed.
    pub closed: bool,
    /// The keys were used last: their ring is shown.
    pub keys: bool,
    /// The room's size on the page.
    pub size: Point,
}

impl Default for Hand {
    fn default() -> Self {
        Self { finger: None, cursor: (0.0, 0.15), closed: false, keys: false, size: (1280.0, 720.0) }
    }
}

/// The ray through a point of the screen.
pub fn ray(at: Point) -> Ray {
    let camera = &RULES.camera;
    let minus = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let unit = |v: [f64; 3]| {
        let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        v.map(|part| part / length)
    };
    let ahead = unit(minus(camera.target, camera.position));
    // It stands level: its right is the room's.
    let right = unit([-ahead[2], 0.0, ahead[0]]);
    let up = [
        right[1] * ahead[2] - right[2] * ahead[1],
        right[2] * ahead[0] - right[0] * ahead[2],
        right[0] * ahead[1] - right[1] * ahead[0],
    ];
    let half = (camera.fov.to_radians() / 2.0).tan();
    let (x, y) = (at.0 * half * ASPECT, at.1 * half);
    let way = [0, 1, 2].map(|a| ahead[a] + right[a] * x + up[a] * y);
    Ray { from: camera.position, way: unit(way) }
}

fn sweep(round: &mut Round, from: Point, to: Point) {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let steps = (hypot([dx, dy]) / SWEEP_STEP).ceil().clamp(1.0, MOST_STEPS);
    for step in 1..=steps as i32 {
        let t = f64::from(step) / steps;
        round.grab(&ray((from.0 + dx * t, from.1 + dy * t)));
    }
}

impl Hand {
    /// An open hand, over a room as large as before.
    pub fn anew(&self) -> Self {
        Self { size: self.size, ..Self::default() }
    }

    /// Where a finger is on the screen, -1 to 1.
    fn place(&self, hands: &Hands, id: i32) -> Option<Point> {
        let finger = hands.fingers.iter().find(|finger| finger.id == id)?;
        Some((finger.at.0 / self.size.0 * 2.0, -finger.at.1 / self.size.1 * 2.0))
    }

    pub fn press(&mut self, round: &mut Round, hands: &Hands, id: i32) {
        if self.finger.is_some() {
            return;
        }
        let Some(at) = self.place(hands, id) else { return };
        // It has the room whether or not there is cloth under it: a press on nothing begins a sweep.
        self.finger = Some((id, at));
        // What the keys held is now the finger's.
        (self.keys, self.closed) = (false, false);
        round.grab(&ray(at));
    }

    pub fn lift(&mut self, round: &mut Round, id: i32) {
        if self.finger.is_some_and(|(held, _)| held == id) {
            self.open(round);
        }
    }

    /// Space or Enter: the hand closes, cloth or not, and opens again.
    pub fn toggle(&mut self, round: &mut Round) {
        self.keys = true;
        if self.closed {
            self.closed = false;
            round.world.release();
        } else if self.finger.is_none() {
            self.closed = true;
            round.grab(&ray(self.cursor));
        }
    }

    /// Lets go of everything.
    pub fn open(&mut self, round: &mut Round) {
        self.finger = None;
        self.closed = false;
        round.world.release();
    }

    /// Before each frame's time passes.
    pub fn frame(&mut self, round: &mut Round, hands: &Hands, seconds: f64) {
        if let Some((id, was)) = self.finger {
            match self.place(hands, id) {
                Some(at) => {
                    if at != was {
                        round.world.aim(&ray(at));
                        sweep(round, was, at);
                        self.finger = Some((id, at));
                    }
                }
                // Lifted where nobody heard of it: over another window.
                None => self.open(round),
            }
        }
        let held = |a, b| f64::from(u8::from(hands.holds(a) || hands.holds(b)));
        let x = held("ArrowRight", "KeyD") - held("ArrowLeft", "KeyA");
        let y = held("ArrowUp", "KeyW") - held("ArrowDown", "KeyS");
        if x != 0.0 || y != 0.0 {
            self.keys = true;
            let (from, step) = (self.cursor, KEY_SPEED * seconds.min(0.05));
            let keep = |v: f64| v.clamp(-0.98, 0.98);
            self.cursor = (keep(from.0 + x * step), keep(from.1 + y * step));
            if self.closed {
                sweep(round, from, self.cursor);
            }
        }
        if self.closed {
            round.world.aim(&ray(self.cursor));
        }
    }

    /// Where the keys' ring stands: in the middle of the room's depth.
    pub fn ring(&self) -> Option<[f64; 2]> {
        let Ray { from, way } = ray(self.cursor);
        let t = -from[2] / way[2];
        (self.keys && t > 0.0).then(|| [from[0] + way[0] * t, from[1] + way[1] * t])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ray_goes_where_the_camera_sees_it() {
        let camera = &RULES.camera;
        let v = |a: [f64; 3]| gl::Vec3::from_array(a.map(|v| v as f32));
        let eye = gl::Camera::new(camera.fov as f32, 0.1, 60.0).look(v(camera.position), v(camera.target));
        for at in [(0.0, 0.0), (0.7, -0.4), (-0.98, 0.98)] {
            let theirs = eye.ray(gl::vec2(at.0 as f32, at.1 as f32), ASPECT as f32).way;
            assert!((v(ray(at).way) - theirs).length() < 1e-5, "{at:?}");
        }
    }
}
