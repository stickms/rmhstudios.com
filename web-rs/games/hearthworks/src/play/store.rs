//! The town being played, and what was asked of it since it last moved. The React store also runs a world shared with
//! other players; that is not in Rust.

use serde::{Deserialize, Serialize};

use crate::engine::ids::*;
use crate::engine::types::{Command, Event, World};
use crate::engine::{create_world, step_world};

/// The player who plays alone.
pub const PLAYER: &str = "local";
/// The island a new town is on.
pub const SEED: f64 = 20261104.0;
pub const SIZE: f64 = 32.0;
/// A tab in the background can hand over seconds at once: no more is caught up than this.
const MOST_STEP_MS: f64 = 250.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Tool {
    #[default]
    Inspect,
    Build {
        building: BuildingId,
    },
    Remove,
    Hire,
    Plant {
        crop: CropId,
    },
    Harvest,
    /// Drag to lay road.
    Road,
    /// Drag a rectangle to zone.
    Zone {
        zone: ZoneId,
    },
    Utility {
        utility: UtilityId,
    },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ViewKind {
    #[default]
    Iso,
    Third,
}

#[derive(Debug)]
pub struct Store {
    pub world: World,
    /// Bumped when something that can be seen changed.
    pub rev: u64,
    /// Bumped when another world takes this one's place.
    pub worlds: u64,
    pub view: ViewKind,
    pub tool: Tool,
    pub pending: Vec<Command>,
}

impl Store {
    pub fn new(seed: f64, size: f64) -> Self {
        let mut world = create_world(seed, size);
        step_world(&mut world, 0.0, &[join()]);
        Self { world, rev: 0, worlds: 0, view: ViewKind::Iso, tool: Tool::Inspect, pending: Vec::new() }
    }

    /// A command of this player's, carried out when the world next moves.
    pub fn dispatch(&mut self, command: Command) {
        self.pending.push(command);
    }

    /// Moves the town on, and says what happened.
    pub fn advance(&mut self, dt_ms: f64) -> Vec<Event> {
        let commands = std::mem::take(&mut self.pending);
        let events = step_world(&mut self.world, dt_ms.min(MOST_STEP_MS), &commands);
        if !events.is_empty() || !commands.is_empty() {
            self.rev += 1;
        }
        events
    }

    pub fn toggle_view(&mut self) {
        self.view = match self.view {
            ViewKind::Iso => ViewKind::Third,
            ViewKind::Third => ViewKind::Iso,
        };
    }

    pub fn replace_world(&mut self, mut next: World) {
        step_world(&mut next, 0.0, &[join()]);
        self.world = next;
        self.rev += 1;
        self.worlds += 1;
        self.pending.clear();
    }
}

impl Default for Store {
    fn default() -> Self {
        Self::new(SEED, SIZE)
    }
}

pub fn me() -> String {
    PLAYER.to_owned()
}

fn join() -> Command {
    Command::Join { player_id: me() }
}
