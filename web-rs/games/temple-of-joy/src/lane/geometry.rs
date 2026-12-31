//! `lib/temple-of-joy/lane.ts`: the lane in metres, the release, the hook and the count, function for function.
//! x is across (positive to the bowler's right), y up, z down the lane.

pub const LANE_LENGTH: f64 = 18.288;
pub const LANE_WIDTH: f64 = 1.0541;
pub const DECK_DEPTH: f64 = 1.5;
pub const GUTTER_WIDTH: f64 = 0.2365;
pub const GUTTER_DROP: f64 = 0.09;
pub const PIN_SPACING: f64 = 0.3048;
pub const PIN_HEIGHT: f64 = 0.381;
pub const PIN_RADIUS: f64 = 0.0605;
pub const PIN_MASS: f64 = 1.53;
pub const BALL_MASS: f64 = 7.2;
pub const PINS: usize = 10;

const SPEED_MIN: f64 = 6.4;
const SPEED_MAX: f64 = 12.6;
const AIM_SPAN: f64 = 0.72;
const SPIN_MAX: f64 = 34.0;
const HOOK_COEFFICIENT: f64 = 0.0052;
const UPRIGHT_MIN: f64 = 0.819;

/// The ten spots as `[x, z]` from the head pin.
pub fn pin_spots() -> [[f64; 2]; PINS] {
    let s = PIN_SPACING;
    let row = (s * 3.0_f64.sqrt()) / 2.0;
    [
        [0.0, 0.0],
        [-s / 2.0, row],
        [s / 2.0, row],
        [-s, 2.0 * row],
        [0.0, 2.0 * row],
        [s, 2.0 * row],
        [(-3.0 * s) / 2.0, 3.0 * row],
        [-s / 2.0, 3.0 * row],
        [s / 2.0, 3.0 * row],
        [(3.0 * s) / 2.0, 3.0 * row],
    ]
}

/// `clamp` of `lib/core/math.ts`: a value that is no number stays none.
pub fn clamp(v: f64, lo: f64, hi: f64) -> f64 {
    if v < lo {
        lo
    } else if v > hi {
        hi
    } else {
        v
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Release {
    pub position: [f64; 3],
    pub velocity: [f64; 3],
    pub angular: [f64; 3],
    pub radius: f64,
}

/// `release`, with the ball's radius in place of the globes it comes from (`bowlBallRadius`).
pub fn release(aim: f64, power: f64, spin: f64, radius: f64) -> Release {
    let a = clamp(aim, -1.0, 1.0);
    let p = clamp(power, 0.0, 1.0);
    let s = clamp(spin, -1.0, 1.0);
    let speed = SPEED_MIN + (SPEED_MAX - SPEED_MIN) * p;
    let x = a * AIM_SPAN * (LANE_WIDTH / 2.0 - radius);
    Release {
        position: [x, radius + 0.02, 0.0],
        velocity: [-a * 0.55, 0.0, speed],
        angular: [speed / radius, s * SPIN_MAX, 0.0],
        radius,
    }
}

/// Newtons along x from a spinning ball on the boards.
pub fn hook_force(spin_y: f64, on_lane: bool) -> f64 {
    if !on_lane {
        return 0.0;
    }
    spin_y * HOOK_COEFFICIENT * BALL_MASS
}

/// `rotation` is `[x, y, z, w]`.
pub fn pin_standing(rotation: [f64; 4], translation: [f64; 3]) -> bool {
    let upright = 1.0 - 2.0 * (rotation[0] * rotation[0] + rotation[2] * rotation[2]);
    if upright < UPRIGHT_MIN {
        return false;
    }
    if translation[1] < PIN_HEIGHT * 0.2 {
        return false;
    }
    if translation[0].abs() > LANE_WIDTH / 2.0 + 0.35 {
        return false;
    }
    true
}

pub fn count_standing(pins: &[([f64; 4], [f64; 3])]) -> usize {
    pins.iter().filter(|(rotation, translation)| pin_standing(*rotation, *translation)).count()
}
