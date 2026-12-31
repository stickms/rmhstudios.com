//! `game/input.ts`: the keyboard and the on-screen controls, as one command a tick.

use super::Punch;
use super::fighter::Input;
use super::maths::hypot;

/// The way a key moves, by `KeyboardEvent.code` (the place on the keyboard: WASD there, or the arrows).
fn moves(code: &str) -> Option<(f64, f64)> {
    match code {
        "KeyW" | "ArrowUp" => Some((0.0, -1.0)),
        "KeyS" | "ArrowDown" => Some((0.0, 1.0)),
        "KeyA" | "ArrowLeft" => Some((-1.0, 0.0)),
        "KeyD" | "ArrowRight" => Some((1.0, 0.0)),
        _ => None,
    }
}

pub fn punch_key(code: &str) -> Option<Punch> {
    match code {
        "KeyJ" => Some(Punch::Jab),
        "KeyK" => Some(Punch::Cross),
        "KeyL" => Some(Punch::Hook),
        "KeyU" => Some(Punch::Uppercut),
        _ => None,
    }
}

fn blocks(code: &str) -> bool {
    matches!(code, "Space" | "ShiftLeft" | "ShiftRight" | "ControlLeft" | "ControlRight")
}

/// What is written by the stick and the pad, and the punch that waits to be taken.
#[derive(Clone, Debug, Default)]
pub struct Controls {
    pub stick: (f64, f64),
    pub block: bool,
    pub punch: Option<Punch>,
    /// The punch keys that were down at the last tick: a punch is a key that newly goes down.
    was: Vec<String>,
}

impl Controls {
    /// Takes the punches that began since it was last asked. `held` are the keys down now.
    pub fn presses(&mut self, held: &[String]) {
        for code in held {
            if let Some(punch) = punch_key(code)
                && !self.was.contains(code)
            {
                self.punch = Some(punch);
            }
        }
        self.was.clear();
        self.was.extend(held.iter().filter(|code| punch_key(code).is_some()).cloned());
    }

    /// This tick's command. A punch is given once.
    pub fn consume(&mut self, held: &[String]) -> Input {
        let (mut mx, mut mz) = self.stick;
        for (x, z) in held.iter().filter_map(|code| moves(code)) {
            mx += x;
            mz += z;
        }
        let mag = hypot(mx, mz);
        if mag > 1.0 {
            mx /= mag;
            mz /= mag;
        }
        let block = self.block || held.iter().any(|code| blocks(code));
        Input { move_x: mx, move_z: mz, block, punch: self.punch.take() }
    }

    /// Nothing is held any more.
    pub fn release(&mut self) {
        *self = Self::default();
    }
}
