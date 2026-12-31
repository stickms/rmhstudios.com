//! `lib/neon-driftway/assist-profile.ts`: what an assist profile does to a run.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Flags {
    pub active: bool,
    /// Fraction of real time the simulation runs at, 0.5 to 1. Always 1 online.
    pub speed_scale: f64,
    pub calm: bool,
    pub color_safe: bool,
}

/// `NO_NDW_ASSIST`.
pub const NONE: Flags = Flags { active: false, speed_scale: 1.0, calm: false, color_safe: false };

impl Default for Flags {
    fn default() -> Self {
        NONE
    }
}

/// `AssistProfile`, and `AssistSettings` where there is no `ranked`.
#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Profile {
    pub ranked: bool,
    pub speed_floor: f64,
    pub calm_visuals: bool,
    pub color_safe: bool,
}

/// A ranked profile (or none) is the plain game.
pub fn flags(profile: Option<&Profile>, multiplayer: bool) -> Flags {
    match profile {
        Some(p) if !p.ranked => Flags {
            active: true,
            speed_scale: if multiplayer { 1.0 } else { p.speed_floor.clamp(0.5, 1.0) },
            calm: p.calm_visuals,
            color_safe: p.color_safe,
        },
        _ => NONE,
    }
}

/// Online races take only the two visual assists, from the member's stored settings.
pub fn online_flags(settings: Option<&Profile>) -> Flags {
    match settings {
        Some(s) if s.calm_visuals || s.color_safe => {
            Flags { active: true, speed_scale: 1.0, calm: s.calm_visuals, color_safe: s.color_safe }
        }
        _ => NONE,
    }
}

impl Flags {
    pub fn lightning_allowed(self, reduced_motion: bool) -> bool {
        !reduced_motion && !self.calm
    }
    pub fn motion_effects_allowed(self, reduced_motion: bool) -> bool {
        !reduced_motion && !self.calm
    }
    pub fn crash_flash_scale(self) -> f64 {
        if self.calm { 0.0 } else { 1.0 }
    }
    pub fn bloom_target(self, target: f64) -> f64 {
        if self.calm { target.min(CALM_BLOOM_CAP) } else { target }
    }
}

pub const CALM_BLOOM_CAP: f64 = 0.3;
pub const COLOR_SAFE_BOOST: &str = "#0072b2";
pub const COLOR_SAFE_HAZARD: &str = "#e69f00";
pub const COLOR_SAFE_HAZARD_DARK: &str = "#1a1a1a";
