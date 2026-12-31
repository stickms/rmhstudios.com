//! Which events of the animation scripts the game starts as the player's numbers change. A pulse goes on until its
//! `…Stop` runs, so what begins one has to end it too.

use crate::gate::{HEALTH_WARNING, low_ammo};
use crate::state::{Class, State};

const PULSES: [(&str, &str); 4] = [
    ("HudHealthBonusPulse", "HudHealthBonusPulseStop"),
    ("HudHealthDyingPulse", "HudHealthDyingPulseStop"),
    ("HudLowAmmoPulse", "HudLowAmmoPulseStop"),
    ("HudMedicCharged", "HudMedicChargedStop"),
];

/// Which of [`PULSES`] go on in a state.
fn going(state: &State) -> [bool; 4] {
    let State { health, max_health, .. } = *state;
    if health <= 0.0 {
        return [false; 4];
    }
    let charged = state.player_class == Class::Medic && state.charge >= 100.0;
    [health > max_health, health < max_health * HEALTH_WARNING, low_ammo(state), charged]
}

/// The events to start when `before` has become `now`. None before it when the play has just begun.
pub fn animations(before: Option<&State>, now: &State) -> Vec<&'static str> {
    let was = before.map_or([false; 4], going);
    let changes = PULSES.into_iter().zip(was.into_iter().zip(going(now)));
    let mut out: Vec<_> = changes
        .filter(|(_, (was, is))| was != is)
        .map(|((start, stop), (_, is))| if is { start } else { stop })
        .collect();
    // `CDamageAccountPanel` starts it when the player hurts somebody, never when he is hurt.
    let hurts = |state: &State| state.events.iter().any(|event| event == "damage");
    if before.is_some_and(|before| !hurts(before)) && hurts(now) {
        out.push("DamagedPlayer");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pulses_begin_and_end_with_what_they_are_about() {
        let full = State::default();
        let with = |health| State { health, ..State::default() };
        assert_eq!(animations(Some(&full), &with(150.0)), ["HudHealthBonusPulse"]);
        assert_eq!(animations(Some(&with(150.0)), &full), ["HudHealthBonusPulseStop"]);
        // 61 of 125 pulses, 62 does not.
        assert!(animations(Some(&full), &with(62.0)).is_empty());
        assert_eq!(animations(Some(&full), &with(61.0)), ["HudHealthDyingPulse"]);
        // Clip and reserve together: 14 of 38 is under 40% of it.
        let dry = State { ammo_clip: 1.0, ammo_reserve: 13.0, ..with(20.0) };
        assert_eq!(animations(None, &dry), ["HudHealthDyingPulse", "HudLowAmmoPulse"]);
        let dead = State { health: 0.0, ..dry.clone() };
        assert_eq!(animations(Some(&dry), &dead), ["HudHealthDyingPulseStop", "HudLowAmmoPulseStop"]);
    }
}
