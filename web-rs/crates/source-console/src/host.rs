//! What the running game lends the console (`ConsoleHost` and `ConsoleUi`). The page implements it; everything but
//! the settings and [`ConsoleHost::send`] has a way of doing nothing.

use source_play::client::{HudCommand, Stats};
use source_sim::Vec3;
use tf2_client::input::Action;
use tf2_client::settings::Settings;

use crate::entity_complete::Index;
use crate::net_graph::Counters;

/// Who runs the match.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Authority {
    /// This page: offline, or host of a room.
    Listen,
    /// Somebody else's room.
    Remote,
    /// Half-Life 2 or Portal.
    Single,
}

/// What a room's owner does to it.
#[derive(Clone, Debug, PartialEq)]
pub enum Admin {
    Kick(i32),
    /// Empty clears it.
    Password(String),
    Lock(bool),
    Say(String),
}

#[derive(Clone, Copy, Debug)]
pub struct Position {
    pub origin: Vec3,
    pub angles: Vec3,
    pub velocity: Vec3,
}

pub trait ConsoleHost {
    /// There is a game to send to.
    fn connected(&self) -> bool {
        true
    }
    fn send(&mut self, command: HudCommand);
    fn authority(&self) -> Authority {
        Authority::Listen
    }

    fn settings(&self) -> Settings;
    /// Saves the record and tells the game.
    fn set_settings(&mut self, settings: Settings);
    /// A `+` command went down or came up: written into the input as a key would.
    fn hold(&mut self, _action: Action, _down: bool) {}
    /// Something asked for once, as by a key.
    fn impulse(&mut self, _action: Action) {}
    /// Opens the cfg editor of the panel.
    fn edit_file(&mut self, _name: &str) {}

    fn stats(&self) -> Option<Stats> {
        None
    }
    fn net_counters(&self) -> Option<Counters> {
        None
    }
    fn position(&self) -> Option<Position> {
        None
    }
    /// False when there is no view to take a picture of.
    fn screenshot(&mut self) -> bool {
        false
    }
    /// 0 is the display's rate.
    fn set_fps_max(&mut self, _fps: i32) {}
    fn set_third_person(&mut self, _on: bool) {}
    fn set_view_angles(&mut self, _angles: Vec3) {}
    /// The published maps.
    fn maps(&self) -> Vec<String> {
        Vec::new()
    }
    /// A listen server moves the match; false when this one cannot.
    fn change_level(&mut self, _map: &str) -> bool {
        false
    }
    /// Joins a room by its code, already checked.
    fn connect(&mut self, _code: &str) {}
    /// False when there is nothing to retry.
    fn retry(&mut self) -> bool {
        false
    }
    /// False when there is no room to administer.
    fn admin(&mut self, _action: Admin) -> bool {
        false
    }
    fn is_admin(&self) -> bool {
        false
    }
    /// (id, name) of the room's other players.
    fn players(&self) -> Vec<(i32, String)> {
        Vec::new()
    }
    fn bot_names(&self) -> Vec<String> {
        Vec::new()
    }
    fn local_team(&self) -> Option<i32> {
        None
    }
    fn entity_index(&self) -> Option<Index> {
        None
    }
    /// A replicated server variable arrived (`sv_gravity` reaches the predicting client).
    fn apply_replicated(&mut self, _name: &str, _value: &str) {}
}
