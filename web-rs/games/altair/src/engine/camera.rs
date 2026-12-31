//! `engine/camera.ts`. Only `shake_camera`'s fields are touched by the sim; following the player is for drawing.

use std::f64::consts::PI;

use super::types::{Camera, PlayerEntity};

const CAMERA_LERP_SPEED: f64 = 5.0;
const SHAKE_DECAY: f64 = 8.0;

pub fn create_camera(width: f64, height: f64) -> Camera {
    Camera { width, height, ..Camera::default() }
}

/// The shake's jitter is `Math.random` in the TypeScript and is only drawn: give it a stream that is not the sim's.
pub fn update_camera(camera: &mut Camera, player: &PlayerEntity, delta: f64, cosmetic: &mut super::rng::Rng) {
    let t = 1.0 - (-CAMERA_LERP_SPEED * delta).exp();
    camera.x += (player.x - camera.x) * t;
    camera.y += (player.y - camera.y) * t;

    if camera.shake_duration > 0.0 {
        camera.shake_duration -= delta;
        if camera.shake_duration <= 0.0 {
            camera.shake_duration = 0.0;
            camera.shake_intensity = 0.0;
            camera.shake_x = 0.0;
            camera.shake_y = 0.0;
        } else {
            camera.shake_intensity *= (-SHAKE_DECAY * delta).exp();
            let angle = cosmetic.rand() * PI * 2.0;
            camera.shake_x = angle.cos() * camera.shake_intensity;
            camera.shake_y = angle.sin() * camera.shake_intensity;
        }
    }
}

/// The stronger of two shakes wins.
pub fn shake_camera(camera: &mut Camera, intensity: f64, duration: f64) {
    if intensity > camera.shake_intensity {
        camera.shake_intensity = intensity;
    }
    if duration > camera.shake_duration {
        camera.shake_duration = duration;
    }
}

pub fn world_to_screen(camera: &Camera, wx: f64, wy: f64) -> (f64, f64) {
    (wx - camera.x + camera.width / 2.0 + camera.shake_x, wy - camera.y + camera.height / 2.0 + camera.shake_y)
}

pub fn is_visible(camera: &Camera, wx: f64, wy: f64, margin: f64) -> bool {
    let half_w = camera.width / 2.0 + margin;
    let half_h = camera.height / 2.0 + margin;
    let dx = wx - camera.x;
    let dy = wy - camera.y;
    dx >= -half_w && dx <= half_w && dy >= -half_h && dy <= half_h
}
