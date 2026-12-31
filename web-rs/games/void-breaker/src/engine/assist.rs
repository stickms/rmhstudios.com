//! What an assist profile does to a run (`engine/assist-profile.ts`). The server says which profile a run has.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Flags {
    pub active: bool,
    pub clock_scale: f64,
    pub calm: bool,
    pub color_safe: bool,
    pub hold_repeat: bool,
    pub untimed: bool,
}

impl Default for Flags {
    fn default() -> Self {
        Self { active: false, clock_scale: 1.0, calm: false, color_safe: false, hold_repeat: false, untimed: false }
    }
}

/// `AssistProfile` of `lib/game/assist.ts`.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Profile {
    pub ranked: bool,
    pub speed_floor: Option<f64>,
    pub calm_visuals: bool,
    pub color_safe: bool,
    pub hold_to_press: bool,
    pub no_timed_input: bool,
}

impl Flags {
    /// A ranked profile is the plain game.
    pub fn of(profile: &Profile) -> Self {
        if profile.ranked {
            return Self::default();
        }
        Self {
            active: true,
            clock_scale: 1.0_f64.min(0.5_f64.max(profile.speed_floor.unwrap_or(1.0))),
            calm: profile.calm_visuals,
            color_safe: profile.color_safe,
            hold_repeat: profile.hold_to_press,
            untimed: profile.no_timed_input,
        }
    }

    /// Whether an ability key acts: a fresh press does, and a held one under hold-to-press.
    pub fn triggers(self, pressed: bool, was: bool) -> bool {
        pressed && (self.hold_repeat || !was)
    }

    /// When a hit flash ends; 0 for none.
    pub fn flash_until(self, elapsed_ms: f64) -> f64 {
        if self.calm { 0.0 } else { elapsed_ms + 80.0 }
    }
}
