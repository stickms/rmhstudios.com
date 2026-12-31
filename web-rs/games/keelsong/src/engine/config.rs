//! Tuning. Distances are metres, times are seconds. The hub steps the same numbers (`engine/config.ts`).

use serde::{Deserialize, Serialize};

pub const WORLD_RADIUS: f64 = 900.0;
pub const MAX_CREW: usize = 8;
/// Banked salt that lights the lantern and wins the expedition.
pub const LANTERN_GOAL: f64 = 400.0;
pub const TICK_HZ: f64 = 15.0;
pub const POSE_HZ: f64 = 15.0;

pub mod diver {
    pub const SNEAK: f64 = 2.2;
    pub const WALK: f64 = 5.0;
    pub const RUN: f64 = 9.0;
    pub const SATCHEL: f64 = 60.0;
    pub const CUT_PER_SECOND: f64 = 5.0;
    pub const REACH: f64 = 5.5;
    pub const HEALTH: f64 = 100.0;
    pub const WATER: f64 = 100.0;
    pub const RESPAWN: f64 = 5.0;
}
pub mod moth {
    pub const SPEED: f64 = 46.0;
    pub const BOOST: f64 = 66.0;
    pub const STORM_SPEED: f64 = 82.0;
    pub const CEILING: f64 = 130.0;
    pub const CHARGE: f64 = 100.0;
    pub const REACH: f64 = 7.0;
}
pub mod rake {
    pub const HOPPER: f64 = 120.0;
    pub const PER_SECOND: f64 = 6.0;
    pub const HOOK: f64 = 16.0;
    pub const BLOOM_REACH: f64 = 20.0;
    pub const REACH: f64 = 9.0;
    pub const REBUILD: f64 = 45.0;
}
pub mod buoy {
    pub const RINGS: f64 = 26.0;
    pub const COST: f64 = 10.0;
    pub const START: f64 = 2.0;
    pub const MAX: f64 = 4.0;
}
pub mod keelback {
    pub const PATROL: f64 = 11.0;
    pub const HUNT: f64 = 19.0;
    pub const CHARGE: f64 = 27.0;
    pub const BITE: f64 = 11.0;
    pub const BITE_HEIGHT: f64 = 30.0;
    pub const WARN: f64 = 2.4;
    pub const BREACH: f64 = 4.2;
    pub const REST: f64 = 15.0;
}
pub mod squall {
    pub const PERIOD: f64 = 210.0;
    pub const FIRST: f64 = 120.0;
    pub const SPEED: f64 = 15.0;
    pub const HALF_WIDTH: f64 = 110.0;
    pub const DAMAGE: f64 = 4.0;
}

pub const DAY_LENGTH: f64 = 600.0;
pub const DAY_START: f64 = 0.3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Upgrade {
    Cutter,
    Flask,
    Wings,
}

impl Upgrade {
    pub const ALL: [Self; 3] = [Self::Cutter, Self::Flask, Self::Wings];

    pub fn cost(self) -> f64 {
        match self {
            Self::Cutter => 60.0,
            Self::Flask => 40.0,
            Self::Wings => 80.0,
        }
    }
}
