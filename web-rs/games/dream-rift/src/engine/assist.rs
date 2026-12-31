//! What an assist profile does to a run (`engine/assist-profile.ts`, `lib/game/assist.ts`).

use super::data::{DifficultyMul, GAME};
use super::world::Input;
use serde::Deserialize;

/// The profile the server hands out at a run's start, and the member's stored settings: the same names.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub ranked: bool,
    pub hold_to_press: bool,
    pub speed_floor: f64,
    pub calm_visuals: bool,
    pub color_safe: bool,
    pub no_timed_input: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            ranked: false,
            hold_to_press: false,
            speed_floor: 1.0,
            calm_visuals: false,
            color_safe: false,
            no_timed_input: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flags {
    /// A gameplay assist is on: the run is not ranked.
    pub active: bool,
    pub clock_scale: f64,
    pub calm: bool,
    pub color_safe: bool,
    pub hold_toggle: bool,
    pub untimed: bool,
}

pub const NONE: Flags =
    Flags { active: false, clock_scale: 1.0, calm: false, color_safe: false, hold_toggle: false, untimed: false };

impl Default for Flags {
    fn default() -> Self {
        NONE
    }
}

/// Solo, practice and the daily: every assist. A ranked profile is the plain game.
pub fn solo(p: &Settings) -> Flags {
    if p.ranked {
        return NONE;
    }
    Flags {
        active: true,
        clock_scale: p.speed_floor.clamp(0.5, 1.0),
        calm: p.calm_visuals,
        color_safe: p.color_safe,
        hold_toggle: p.hold_to_press,
        untimed: p.no_timed_input,
    }
}

/// Co-op: one simulation for all, so only what this screen draws changes.
pub fn coop(p: &Settings) -> Flags {
    Flags { calm: p.calm_visuals, color_safe: p.color_safe, ..NONE }
}

/// The largest graze radius of the four difficulties.
pub fn untimed_graze_radius() -> f64 {
    GAME.difficulty.0.iter().map(|(_, d): &(_, DifficultyMul)| d.graze_radius).fold(0.0, f64::max)
}

pub const UNTIMED_DEATHBOMB_FRAMES: i32 = 24;
pub const CALM_FLASH_CAP: f64 = 0.1;

#[derive(Clone, Copy, Debug, Default)]
pub struct Hold {
    pub focus_on: bool,
    pub focus_was_down: bool,
}

/// Hold-to-press: fire is automatic, and focus is turned on and off by each press.
pub fn hold_toggle(mut frame: Input, state: &mut Hold, flags: Flags) -> Input {
    if !flags.hold_toggle {
        return frame;
    }
    if frame.focus && !state.focus_was_down {
        state.focus_on = !state.focus_on;
    }
    state.focus_was_down = frame.focus;
    frame.shot = true;
    frame.focus = state.focus_on;
    frame
}
