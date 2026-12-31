//! `engine/rng.ts`: mulberry32. The sim is always seeded here (no `Math.random`), and its stream is `GameWorld::rng`.
//! A function without the world takes `&mut Rng`; give it `&mut world.rng` (a field borrow, so `&world.weapons` may be
//! lent beside it).

/// One stream. Draws in the TypeScript's order, one for each `rand()`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rng {
    state: i32,
}

impl Rng {
    pub fn new(seed: u32) -> Self {
        Self { state: seed as i32 }
    }
    /// `rand()`: in [0, 1).
    pub fn rand(&mut self) -> f64 {
        kit::js::mulberry32(&mut self.state)
    }
}
