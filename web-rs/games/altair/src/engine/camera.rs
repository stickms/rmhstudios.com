//! `engine/camera.ts`.

use super::types::{Camera, PlayerEntity};

pub fn create_camera(width: f64, height: f64) -> Camera {
    todo!()
}
/// The shake's jitter is `Math.random` in the TypeScript and is only drawn: give it a stream that is not the sim's.
pub fn update_camera(camera: &mut Camera, player: &PlayerEntity, delta: f64, cosmetic: &mut super::rng::Rng) {
    todo!()
}
pub fn shake_camera(camera: &mut Camera, intensity: f64, duration: f64) {
    todo!()
}
pub fn world_to_screen(camera: &Camera, wx: f64, wy: f64) -> (f64, f64) {
    todo!()
}
pub fn is_visible(camera: &Camera, wx: f64, wy: f64, margin: f64) -> bool {
    todo!()
}
