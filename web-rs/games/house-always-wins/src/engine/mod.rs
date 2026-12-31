//! The rules, with no page in them: `lib/house-always-wins/` function for function, in its order of draws and sums.
//! `tests/traces.rs` holds every state to the TypeScript engine's.

pub mod cloud;
pub mod collision;
pub mod data;
pub mod dialogue;
pub mod ng;
pub mod player;
pub mod poker;
pub mod quests;
pub mod save;
pub mod sim;
pub mod tables;
pub mod world;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub fn hits(self, other: Rect) -> bool {
        self.x < other.x + other.w
            && self.x + self.w > other.x
            && self.y < other.y + other.h
            && self.y + self.h > other.y
    }

    pub fn pad(self, by: f64) -> Rect {
        Rect { x: self.x - by, y: self.y - by, w: self.w + by * 2.0, h: self.h + by * 2.0 }
    }
}

/// `clamp` of `lib/core/math`: a low bound above the high one gives the low for what is under it.
pub fn clamp(v: f64, low: f64, high: f64) -> f64 {
    if v < low {
        low
    } else if v > high {
        high
    } else {
        v
    }
}

pub fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

/// `Math.hypot` of two.
pub fn hypot(a: f64, b: f64) -> f64 {
    let (a, b) = (a.abs(), b.abs());
    let most = a.max(b);
    if most == 0.0 {
        return 0.0;
    }
    let (a, b) = (a / most, b / most);
    let (mut sum, mut lost) = (0.0, 0.0);
    for part in [a * a, b * b] {
        let summand = part - lost;
        let next = sum + summand;
        lost = (next - sum) - summand;
        sum = next;
    }
    sum.sqrt() * most
}

/// The keys held, and those that went down since the last step (`input.ts`), by `KeyboardEvent.code`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Input {
    pub held: Vec<String>,
    pub pressed: Vec<String>,
}

impl Input {
    pub fn holds(&self, code: &str) -> bool {
        self.held.iter().any(|key| key == code)
    }

    pub fn was(&self, code: &str) -> bool {
        self.pressed.iter().any(|key| key == code)
    }

    pub fn left(&self) -> bool {
        self.holds("ArrowLeft") || self.holds("KeyA")
    }
    pub fn right(&self) -> bool {
        self.holds("ArrowRight") || self.holds("KeyD")
    }
    pub fn up(&self) -> bool {
        self.holds("ArrowUp") || self.holds("KeyW")
    }
    pub fn down(&self) -> bool {
        self.holds("ArrowDown") || self.holds("KeyS")
    }
    pub fn jump(&self) -> bool {
        self.was("Space") || self.was("KeyK") || self.was("ArrowUp")
    }
    pub fn jump_held(&self) -> bool {
        self.holds("Space") || self.holds("KeyK") || self.holds("ArrowUp")
    }
    pub fn dash(&self) -> bool {
        self.was("ShiftLeft") || self.was("ShiftRight") || self.was("KeyJ")
    }
    pub fn interact(&self) -> bool {
        self.was("KeyE")
    }
}

/// What a step did besides changing the state: what is seen, heard and saved. In the order it happened.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Event {
    pub k: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub t: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub c: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub n: Option<Vec<f64>>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Events(pub Vec<Event>);

impl Events {
    fn push(&mut self, k: &str, t: Option<&str>, c: Option<&str>, n: Option<Vec<f64>>) {
        self.0.push(Event { k: k.to_owned(), t: t.map(str::to_owned), c: c.map(str::to_owned), n });
    }
    pub fn note(&mut self, k: &str, t: &str) {
        self.push(k, Some(t), None, None);
    }
    pub fn mark(&mut self, k: &str) {
        self.push(k, None, None, None);
    }
    pub fn sfx(&mut self, name: &str) {
        self.note("sfx", name);
    }
    pub fn toast(&mut self, text: &str, color: &str) {
        self.push("toast", Some(text), Some(color), None);
    }
    /// `[x, y, count, speed, gravity, life, size]` (`Particles.burst`).
    pub fn burst(&mut self, color: &str, n: [f64; 7]) {
        self.push("burst", None, Some(color), Some(n.to_vec()));
    }
    pub fn trail(&mut self, x: f64, y: f64, color: &str) {
        self.push("trail", None, Some(color), Some(vec![x, y]));
    }
    pub fn dust(&mut self, x: f64, y: f64, way: f64) {
        self.push("dust", None, None, Some(vec![x, y, way]));
    }
}
