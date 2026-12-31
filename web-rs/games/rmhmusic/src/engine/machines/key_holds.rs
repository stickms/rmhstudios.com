//! `machines/key-holds.ts`: who is holding which on-screen piano key. Several pointers and keyboard focus can hold
//! notes at once, a held pointer slides from key to key, and a note sounds while anyone holds it.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct State {
    /// pointerId → the note that pointer is holding.
    pub pointers: BTreeMap<i32, i32>,
    /// Pointers pressed on the keyboard and not yet lifted or gone off it.
    pub down: Vec<i32>,
    /// Notes held by keyboard focus.
    pub focus: Vec<i32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Event {
    PointerDown { pointer: i32, midi: i32, primary: bool },
    PointerEnter { pointer: i32, midi: i32, pressed: bool },
    PointerOff { pointer: i32, midi: i32 },
    PointerLift { pointer: i32 },
    PointerExit { pointer: i32 },
    KeyDown { midi: i32, key: String, repeat: bool },
    KeyUp { midi: i32, key: String },
    Blur { midi: i32 },
    ReleaseAll,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Effect {
    Press { midi: i32 },
    Release { midi: i32 },
}

fn plays(key: &str) -> bool {
    key == " " || key == "Enter"
}

impl State {
    /// Every note held by anyone, in the order the TypeScript's `Set` has them.
    pub fn held(&self) -> Vec<i32> {
        let mut out: Vec<i32> = Vec::new();
        for &midi in self.focus.iter().chain(self.pointers.values()) {
            if !out.contains(&midi) {
                out.push(midi);
            }
        }
        out
    }

    pub fn step(&mut self, event: Event) -> Vec<Effect> {
        let before = self.held();
        match event {
            Event::PointerDown { pointer, midi, primary } => {
                if primary {
                    self.pointers.insert(pointer, midi);
                    if !self.down.contains(&pointer) {
                        self.down.push(pointer);
                    }
                }
            }
            // A glissando: only a pointer pressed on the keyboard, and still pressed, plays.
            Event::PointerEnter { pointer, midi, pressed } => {
                if pressed && self.down.contains(&pointer) {
                    self.pointers.insert(pointer, midi);
                }
            }
            Event::PointerOff { pointer, midi } => {
                if self.pointers.get(&pointer) == Some(&midi) {
                    self.pointers.remove(&pointer);
                }
            }
            Event::PointerLift { pointer } | Event::PointerExit { pointer } => self.down.retain(|&p| p != pointer),
            Event::KeyDown { midi, key, repeat } => {
                if plays(&key) && !repeat && !self.focus.contains(&midi) {
                    self.focus.push(midi);
                }
            }
            Event::KeyUp { midi, key } => {
                if plays(&key) {
                    self.focus.retain(|&m| m != midi);
                }
            }
            Event::Blur { midi } => self.focus.retain(|&m| m != midi),
            Event::ReleaseAll => *self = Self::default(),
        }
        let after = self.held();
        let released = before.iter().filter(|m| !after.contains(m)).map(|&midi| Effect::Release { midi });
        let pressed = after.iter().filter(|m| !before.contains(m)).map(|&midi| Effect::Press { midi });
        released.chain(pressed).collect()
    }
}
