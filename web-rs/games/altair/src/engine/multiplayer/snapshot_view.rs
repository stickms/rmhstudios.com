//! `multiplayer/snapshot-view.ts`, and `renderer.ts`'s `PlayerMarker`.

use kit::data::Text;

use super::snapshot::{DecodedPlayer, DecodedSnapshot};
use crate::engine::types::{GameWorld, PlayerEntity};

#[derive(Clone, Debug)]
pub struct PlayerMarker {
    pub player_id: String,
    pub name: String,
    pub color: String,
    pub class_id: Text,
    pub x: f64,
    pub y: f64,
    pub radius: f64,
    pub facing_x: f64,
    pub facing_y: f64,
    pub hp: f64,
    pub max_hp: f64,
    pub state: u8,
    pub down_timer: f64,
    pub revive: f64,
    pub is_local: bool,
}

#[derive(Clone, Debug)]
pub struct RosterEntry {
    pub name: String,
    pub color: String,
}

#[derive(Clone, Debug)]
pub struct BossView {
    pub def_id: Text,
    pub name: Text,
    pub title: Text,
    pub hp_frac: f64,
    pub color: Text,
}

#[derive(Default)]
pub struct SnapshotView {
    pub world: GameWorld,
    pub markers: Vec<PlayerMarker>,
    pub players: Vec<DecodedPlayer>,
    pub boss: Option<BossView>,
    pub local_entity: PlayerEntity,
    pub local_player_id: String,
    pub follow_id: String,
}

impl SnapshotView {
    pub fn new() -> Self {
        todo!()
    }
    pub fn set_local(&mut self, player_id: &str, class_id: &str) {
        todo!()
    }
    pub fn set_follow(&mut self, player_id: &str) {
        todo!()
    }
    pub fn followed_id(&self) -> &str {
        todo!()
    }
    /// (x, y)
    pub fn follow_target(&self) -> (f64, f64) {
        todo!()
    }
    /// `roster` is (player id, entry).
    pub fn apply(&mut self, snap: &DecodedSnapshot, roster: &[(String, RosterEntry)], dt: f64) {
        todo!()
    }
}

pub fn find_player<'a>(snap: Option<&'a DecodedSnapshot>, player_id: &str) -> Option<&'a DecodedPlayer> {
    todo!()
}
