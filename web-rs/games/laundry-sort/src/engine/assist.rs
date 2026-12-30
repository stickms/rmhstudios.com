//! What the member's assists do to a round (`assist-profile.ts`). The server decides which solo rounds are assisted.

use serde::Deserialize;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Assists {
    /// Every garment and its bin carry a bold mark, so that no sort needs its colour.
    pub color_safe: bool,
    /// A round alone without a clock, which the player ends.
    pub untimed: bool,
}

/// A run's profile, as `POST /api/games/laundry-sort/assist-run` gives it.
#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Profile {
    /// None where the answer does not say: it is then as it would be for the member's page, not ranked.
    pub ranked: Option<bool>,
    pub color_safe: bool,
    pub no_timed_input: bool,
}

impl Profile {
    /// A ranked profile is the plain game.
    pub fn alone(self) -> Assists {
        if self.ranked == Some(true) {
            return Assists::default();
        }
        Assists { color_safe: self.color_safe, untimed: self.no_timed_input }
    }
}

/// What a member asked for in the settings.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub hold_to_press: bool,
    pub speed_floor: f64,
    pub calm_visuals: bool,
    pub color_safe: bool,
    pub no_timed_input: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self { hold_to_press: false, speed_floor: 1.0, calm_visuals: false, color_safe: false, no_timed_input: false }
    }
}

impl Settings {
    pub fn any(self) -> bool {
        self.hold_to_press
            || self.calm_visuals
            || self.color_safe
            || self.no_timed_input
            || self.speed_floor < 1.0
    }
    /// A race's clock is everybody's, so it stays.
    pub fn in_a_race(self) -> Assists {
        Assists { color_safe: self.color_safe, untimed: false }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ranked_run_is_the_plain_game() {
        let all = Profile { ranked: Some(true), color_safe: true, no_timed_input: true };
        assert_eq!(all.alone(), Assists::default());
        let some = Profile { ranked: Some(false), color_safe: true, no_timed_input: false };
        assert_eq!(some.alone(), Assists { color_safe: true, untimed: false });
        let settings = Settings { color_safe: true, no_timed_input: true, ..Settings::default() };
        assert_eq!(settings.in_a_race(), Assists { color_safe: true, untimed: false });
        assert!(settings.any() && !Settings::default().any());
    }
}
