//! `engine/input.ts` without the DOM (`ui` fills it from `cx.hands` and touch).

use super::types::InputState;

pub fn create_input_state() -> InputState {
    InputState::default()
}

/// The touch pad's vector, each part in [-1, 1].
pub fn set_mobile_input(input: &mut InputState, dx: f64, dy: f64) {
    input.dx = dx;
    input.dy = dy;
}

/// `getMovementVector`: the pad when it is touched, else the keys; never longer than 1. `(dx, dy)`.
pub fn get_movement_vector(input: &InputState) -> (f64, f64) {
    if input.dx != 0.0 || input.dy != 0.0 {
        let len = (input.dx * input.dx + input.dy * input.dy).sqrt();
        return if len > 0.0 { (input.dx / len, input.dy / len) } else { (0.0, 0.0) };
    }
    let has = |name: &str| input.keys.iter().any(|k| k == name);
    let (mut kx, mut ky) = (0.0_f64, 0.0_f64);
    if has("w") || has("arrowup") {
        ky -= 1.0;
    }
    if has("s") || has("arrowdown") {
        ky += 1.0;
    }
    if has("a") || has("arrowleft") {
        kx -= 1.0;
    }
    if has("d") || has("arrowright") {
        kx += 1.0;
    }
    let len = (kx * kx + ky * ky).sqrt();
    if len > 0.0 { (kx / len, ky / len) } else { (0.0, 0.0) }
}
