//! `engine/interpolation.ts`. Render only. Positions are saved by place in the world's lists, not by reference.

use super::types::GameWorld;

#[derive(Clone, Debug, Default)]
pub struct RenderInterpolator {
    /// Positions before the last step, by entity id.
    pub previous: std::collections::HashMap<u32, (f64, f64)>,
    pub saved: Vec<(f64, f64)>,
}

impl RenderInterpolator {
    pub fn capture(&mut self, world: &GameWorld) {
        todo!()
    }
    pub fn apply(&mut self, world: &mut GameWorld, alpha: f64) {
        todo!()
    }
    pub fn restore(&mut self, world: &mut GameWorld) {
        todo!()
    }
}
