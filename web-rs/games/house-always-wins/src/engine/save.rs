//! The run, as `lib/store/houseAlwaysWinsStore.ts` keeps it and writes it.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::Events;

/// The `version` zustand writes beside the state.
pub const VERSION: f64 = 2.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Abilities {
    pub double_jump: bool,
    pub dash: bool,
    pub wall_grip: bool,
}

impl Abilities {
    pub fn has(&self, id: &str) -> bool {
        match id {
            "doubleJump" => self.double_jump,
            "dash" => self.dash,
            "wallGrip" => self.wall_grip,
            _ => false,
        }
    }

    fn grant(&mut self, id: &str) {
        match id {
            "doubleJump" => self.double_jump = true,
            "dash" => self.dash = true,
            "wallGrip" => self.wall_grip = true,
            _ => {}
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Run {
    pub debt: f64,
    pub chips: f64,
    pub keys: f64,
    pub abilities: Abilities,
    pub flags: BTreeMap<String, bool>,
    pub intro_seen: bool,
    pub checkpoint_room: String,
    pub checkpoint_id: String,
    pub deaths: f64,
    pub visited_rooms: BTreeMap<String, bool>,
}

impl Default for Run {
    fn default() -> Self {
        Self {
            debt: 0.0,
            chips: 0.0,
            keys: 0.0,
            abilities: Abilities::default(),
            flags: BTreeMap::new(),
            intro_seen: false,
            checkpoint_room: "lobby".to_owned(),
            checkpoint_id: "spawn".to_owned(),
            deaths: 0.0,
            visited_rooms: BTreeMap::new(),
        }
    }
}

impl Run {
    pub fn add_debt(&mut self, amount: f64) {
        self.debt = (self.debt + amount).max(0.0);
    }

    /// Returns what was paid.
    pub fn pay_debt(&mut self, amount: f64) -> f64 {
        let pay = amount.min(self.chips).min(self.debt);
        if pay <= 0.0 {
            return 0.0;
        }
        self.chips -= pay;
        self.debt -= pay;
        pay
    }

    pub fn spend_chips(&mut self, amount: f64) -> bool {
        let can = self.chips >= amount;
        if can {
            self.chips -= amount;
        }
        can
    }

    pub fn grant(&mut self, ability: &str) {
        self.abilities.grant(ability);
    }

    pub fn flag(&self, key: &str) -> bool {
        self.flags.get(key).copied().unwrap_or(false)
    }

    pub fn set_flag(&mut self, key: &str, value: bool) {
        self.flags.insert(key.to_owned(), value);
    }

    pub fn mark_visited(&mut self, room: &str, events: &mut Events) {
        if !self.visited_rooms.get(room).copied().unwrap_or(false) {
            self.visited_rooms.insert(room.to_owned(), true);
        }
        events.note("save", "room");
    }

    pub fn set_checkpoint(&mut self, room: &str, id: &str, events: &mut Events) {
        room.clone_into(&mut self.checkpoint_room);
        id.clone_into(&mut self.checkpoint_id);
        events.note("save", "point");
    }
}
