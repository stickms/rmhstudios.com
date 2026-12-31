//! A small stand-in for a match: keys and time change the numbers a HUD shows.

use kit::data::Text;

use crate::gate::{weapon, weapons};
use crate::state::{Class, State};
use crate::tables::Patch;

/// An event that is on the screen for a moment: a number for the damage, a word about a streak.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pulse {
    pub event: &'static str,
    pub ms: f64,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Pressed {
    pub patch: Patch,
    pub pulse: Option<Pulse>,
}

/// The keys that do something, with what they do.
pub const KEYS: [(&str, &str); 9] = [
    ("1 2 3", "Switch weapon"),
    ("F / click", "Fire"),
    ("R", "Reload"),
    ("H", "Take damage"),
    ("J", "Heal"),
    ("K", "Die / respawn"),
    ("N", "Kill (streak)"),
    ("T", "Target ID"),
    ("A", "Alert"),
];

/// As after a spawn: the clip and the reserve are full.
pub fn fresh(class: Class) -> Patch {
    let stats = class.stats();
    Patch { ammo_clip: Some(stats.clip), ammo_reserve: Some(stats.reserve), ..Patch::default() }
}

/// How much a hit takes, and how much a kit gives.
const HIT: f64 = 25.0;

/// What a key or a click (`fire`) changes. None when it does nothing now.
pub fn press(state: &State, key: &str) -> Option<Pressed> {
    let none = Patch::default();
    let on = |event, ms| Some(Pressed { patch: none, pulse: Some(Pulse { event, ms }) });
    let clip = state.player_class.stats().clip;
    let key = key.to_ascii_lowercase();
    if state.health <= 0.0 {
        let alive = Patch { health: Some(state.max_health), ..fresh(state.player_class) };
        return (key == "k").then_some(Pressed { patch: alive, pulse: None });
    }
    let patch = match key.as_str() {
        "k" => Patch { health: Some(0.0), ..none },
        "1" | "2" | "3" => {
            let at = usize::from(key.as_bytes()[0] - b'1');
            let weapon = weapons(state.player_class).nth(at).filter(|weapon| weapon.id.0 != state.weapon)?;
            Patch { weapon: Some(Text(weapon.id.0)), ..none }
        }
        "f" | "fire" => {
            // Without a clip a weapon draws straight from the reserve.
            let from = if clip > 0.0 { state.ammo_clip } else { state.ammo_reserve };
            let left = Some(from).filter(|from| *from > 0.0)? - 1.0;
            let meter = weapon(state).and_then(|weapon| weapon.meter).map(|_| (state.meter - 10.0).clamp(0.0, 100.0));
            let (ammo_clip, ammo_reserve) = if clip > 0.0 { (Some(left), None) } else { (None, Some(left)) };
            Patch { ammo_clip, ammo_reserve, meter, ..none }
        }
        "r" => {
            let take = (clip - state.ammo_clip).min(state.ammo_reserve);
            if clip <= 0.0 || take <= 0.0 {
                return None;
            }
            let (ammo_clip, ammo_reserve) = (Some(state.ammo_clip + take), Some(state.ammo_reserve - take));
            Patch { ammo_clip, ammo_reserve, ..none }
        }
        "h" => {
            let patch = Patch { health: Some((state.health - HIT).max(0.0)), ..none };
            return Some(Pressed { patch, pulse: Some(Pulse { event: "damage", ms: 1500.0 }) });
        }
        "j" => {
            let health = (state.health + HIT).min(state.max_health);
            if health == state.health {
                return None;
            }
            Patch { health: Some(health), ..none }
        }
        "n" => return on("killstreak", 3000.0),
        "t" => return on("targetid", 3000.0),
        "a" => return on("alert", 3000.0),
        _ => return None,
    };
    Some(Pressed { patch, pulse: None })
}

/// What time changes: the round's clock runs down, a Medic's charge grows and a weapon's meter fills. None when
/// nothing does, so a clock that stands still draws nothing. Once a second is often enough: the clock shows no less.
pub fn tick(state: &State, seconds: f64) -> Option<Patch> {
    let alive = state.health > 0.0;
    let round_seconds = (state.round_seconds > 0.0).then(|| (state.round_seconds - seconds).max(0.0));
    let charges = alive && state.player_class == Class::Medic && state.charge < 100.0;
    let charge = charges.then(|| (state.charge + seconds * 2.5).min(100.0));
    let fills = alive && state.meter < 100.0 && weapon(state).is_some_and(|weapon| weapon.meter.is_some());
    let meter = fills.then(|| (state.meter + seconds * 5.0).min(100.0));
    let any = round_seconds.or(charge).or(meter).is_some();
    any.then(|| Patch { round_seconds, charge, meter, ..Patch::default() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_magazine_is_fired_and_filled() {
        let state = State { ammo_clip: 1.0, ammo_reserve: 10.0, ..State::default() };
        assert_eq!(press(&state, "F").unwrap().patch.ammo_clip, Some(0.0));
        let empty = State { ammo_clip: 0.0, ..state };
        assert!(press(&empty, "f").is_none());
        let patch = press(&empty, "r").unwrap().patch;
        assert_eq!((patch.ammo_clip, patch.ammo_reserve), (Some(6.0), Some(4.0)));
        assert_eq!(press(&empty, "2").unwrap().patch.weapon, Some(Text("bonk")));
    }

    #[test]
    fn time_that_changes_nothing() {
        let still = State { round_seconds: 0.0, weapon: "scattergun".into(), ..State::default() };
        assert!(tick(&still, 1.0).is_none());
        let medic = State { player_class: Class::Medic, charge: 99.0, ..still };
        assert_eq!(tick(&medic, 1.0).unwrap().charge, Some(100.0));
    }
}
