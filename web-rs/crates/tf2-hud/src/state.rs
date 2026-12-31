//! The match a HUD is tried on: who plays, how they stand and what is going on. Every number can be set.

use kit::data::{List, Text};
use kit::table;
use serde::{Deserialize, Serialize};

use crate::tables::Play;
pub use crate::tables::{Class, ClassStats, Event, Patch, Preset, Team, Weapon};

pub static PLAY: Play = table!("play");
pub const CLASSES: [Class; 9] = [
    Class::Scout,
    Class::Soldier,
    Class::Pyro,
    Class::Demoman,
    Class::Heavy,
    Class::Engineer,
    Class::Medic,
    Class::Sniper,
    Class::Spy,
];

impl Class {
    pub fn stats(self) -> &'static ClassStats {
        PLAY.classes.iter().find(|stats| stats.id == self).unwrap_or(&PLAY.classes[0])
    }
}

/// As the page keeps it on the device, and as the game gives it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct State {
    pub player_class: Class,
    pub team: Team,
    pub health: f64,
    pub max_health: f64,
    pub ammo_clip: f64,
    pub ammo_reserve: f64,
    /// What the weapon in hand holds. None is what the class's own does; one without ammunition holds 0 and 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_clip: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_reserve: Option<f64>,
    pub metal: f64,
    /// The Medic's charge, to 100.
    pub charge: f64,
    pub red_score: f64,
    pub blue_score: f64,
    pub round_seconds: f64,
    pub player_name: String,
    pub currency: f64,
    /// How full the other bars are, to 100.
    pub progress: f64,
    /// A [`Weapon`]'s id, or `auto` for the class's own.
    pub weapon: String,
    /// Stickybombs lying about.
    pub pipes: f64,
    /// How full the weapon's meter is, to 100.
    pub meter: f64,
    /// 0 is no sentry.
    pub sentry_level: f64,
    /// Ids of [`PLAY`]'s events and situations that are on.
    pub events: Vec<String>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            player_class: Class::Scout,
            team: Team::Red,
            health: 125.0,
            max_health: 125.0,
            ammo_clip: 6.0,
            ammo_reserve: 32.0,
            max_clip: None,
            max_reserve: None,
            metal: 200.0,
            charge: 85.0,
            red_score: 2.0,
            blue_score: 1.0,
            round_seconds: 272.0,
            player_name: "RMH Player".into(),
            currency: 1250.0,
            progress: 60.0,
            weapon: "auto".into(),
            pipes: 4.0,
            meter: 70.0,
            sentry_level: 2.0,
            events: Vec::new(),
        }
    }
}

impl State {
    /// With what a page or a button sets.
    pub fn with(mut self, patch: &Patch) -> Self {
        fn put<T: Copy>(to: &mut T, from: Option<T>) {
            if let Some(from) = from {
                *to = from;
            }
        }
        put(&mut self.player_class, patch.player_class);
        put(&mut self.team, patch.team);
        for (to, from) in [
            (&mut self.health, patch.health),
            (&mut self.max_health, patch.max_health),
            (&mut self.ammo_clip, patch.ammo_clip),
            (&mut self.ammo_reserve, patch.ammo_reserve),
            (&mut self.metal, patch.metal),
            (&mut self.charge, patch.charge),
            (&mut self.red_score, patch.red_score),
            (&mut self.blue_score, patch.blue_score),
            (&mut self.round_seconds, patch.round_seconds),
            (&mut self.currency, patch.currency),
            (&mut self.progress, patch.progress),
            (&mut self.pipes, patch.pipes),
            (&mut self.meter, patch.meter),
            (&mut self.sentry_level, patch.sentry_level),
        ] {
            put(to, from);
        }
        if let Some(Text(weapon)) = patch.weapon {
            self.weapon = weapon.into();
        }
        if let Some(List(events)) = patch.events {
            self.events = events.iter().map(|event| event.0.to_owned()).collect();
        }
        self
    }
}
