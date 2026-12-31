//! What an assist profile does to a run (`assist-profile.ts`). The server decides which runs are assisted.

use serde::{Deserialize, Serialize};

use super::tables::Direction;

/// The flags a run is ridden with.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Flags {
    pub active: bool,
    /// Fraction of the line's speed the train may reach, 0.5 to 1.
    pub speed_scale: f64,
    pub calm: bool,
    pub color_safe: bool,
    pub hold_repeat: bool,
    pub untimed: bool,
}

impl Default for Flags {
    fn default() -> Self {
        NONE
    }
}

pub const NONE: Flags =
    Flags { active: false, speed_scale: 1.0, calm: false, color_safe: false, hold_repeat: false, untimed: false };

/// The profile as `POST /api/games/nightrail/assist-run` hands it over.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub ranked: bool,
    pub hold_to_press: bool,
    pub speed_floor: f64,
    pub calm_visuals: bool,
    pub color_safe: bool,
    pub no_timed_input: bool,
}

/// A ranked profile, or none, is the plain game.
pub fn flags(profile: Option<Profile>) -> Flags {
    match profile {
        Some(p) if !p.ranked => Flags {
            active: true,
            speed_scale: p.speed_floor.clamp(0.5, 1.0),
            calm: p.calm_visuals,
            color_safe: p.color_safe,
            hold_repeat: p.hold_to_press,
            untimed: p.no_timed_input,
        },
        _ => NONE,
    }
}

pub const UNTIMED_TRICK_BUFFER: f64 = 0.6;
pub const UNTIMED_TOLERANCE_SCALE: f64 = 1.6;
pub const UNTIMED_GRACE_SCALE: f64 = 2.0;

pub fn trick_buffer(flags: &Flags) -> f64 {
    if flags.untimed { UNTIMED_TRICK_BUFFER } else { 0.0 }
}

pub fn landing_tolerance(base: f64, flags: &Flags) -> f64 {
    if flags.untimed { base * UNTIMED_TOLERANCE_SCALE } else { base }
}

pub fn combo_grace(base: f64, flags: &Flags) -> f64 {
    if flags.untimed { base * UNTIMED_GRACE_SCALE } else { base }
}

pub fn capped_speed(speed: f64, flags: &Flags) -> f64 {
    speed * flags.speed_scale
}

/// The trick the frame feeds the rules: a fresh press, or a held one under hold-to-press.
pub fn trick_input(fresh: Option<Direction>, held: Option<Direction>, flags: &Flags) -> Option<Direction> {
    fresh.or(if flags.hold_repeat { held } else { None })
}
