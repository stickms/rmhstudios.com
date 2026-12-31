//! The rules, with no page in them.

pub mod assist;
pub mod game;
pub mod save;
pub mod tables;
pub mod track;

use kit::data::{List, Map, Text};
use tables::{Direction, FeatureDef, FeatureKind, Level, Scenery, Segment, Spin, TrickDef, Visuals};

pub static LEVELS: List<Level> = kit::table!("levels");
// The spins are whole turns, written out by the table.
#[allow(clippy::approx_constant)]
pub static TRICKS: List<TrickDef> = kit::table!("tricks");
pub static ICONS: Map<Text> = kit::table!("icons");

/// The line with this number.
pub fn level(id: u8) -> Option<&'static Level> {
    LEVELS.0.iter().find(|level| level.id == id)
}

/// The first line, which is always open.
#[allow(clippy::indexing_slicing)]
pub fn first_level() -> &'static Level {
    &LEVELS.0[0]
}

// ── Tuning (`constants.ts`). Metres, seconds, radians. ──────────────────────────────────────────────────────────────

pub const RAIL_SPACING: f64 = 3.2;
pub const SWITCH_TIME: f64 = 0.22;
pub const AIR_SWITCH_TIME: f64 = 0.12;
pub const TRAIN_HEIGHT: f64 = 2.6;
pub const TRAIN_LENGTH: f64 = 9.0;
pub const ACCEL: f64 = 4.2;
pub const BOOST_ACCEL: f64 = 16.0;
pub const DRAG: f64 = 0.06;
pub const CORNER_SCRUB: f64 = 9.0;
pub const DRIFT_SCRUB_RELIEF: f64 = 0.12;
pub const GRADE_ACCEL: f64 = 9.81;
pub const DRIFT_CHARGE_RATE: f64 = 0.85;
pub const DRIFT_DECAY_RATE: f64 = 1.4;
pub const DRIFT_MIN_PAYOUT: f64 = 0.25;
pub const DRIFT_BOOST_SECONDS: f64 = 1.9;
pub const DRIFT_POINTS: f64 = 400.0;
pub const DRIFT_WRONG_WAY_PENALTY: f64 = 14.0;
pub const CHARM_BOOST: f64 = 0.08;
pub const BOOSTPAD_BOOST: f64 = 0.5;
pub const BOOST_DRAIN: f64 = 0.55;
pub const BOOST_SPEED_CAP: f64 = 1.35;
pub const JUMP_MIN_VELOCITY: f64 = 7.5;
pub const JUMP_MAX_VELOCITY: f64 = 15.5;
pub const JUMP_CHARGE_TIME: f64 = 0.42;
pub const GRAVITY: f64 = 26.0;
pub const KICKER_BOOST: f64 = 9.0;
pub const LANDING_TOLERANCE: f64 = 0.45;
pub const MULT_PER_TRICK: f64 = 0.5;
pub const MULT_PER_GRIND_SECOND: f64 = 0.6;
pub const MAX_MULTIPLIER: f64 = 20.0;
pub const REPEAT_FALLOFF: f64 = 0.5;
pub const COMBO_GRACE: f64 = 1.6;
pub const GRIND_POINTS_PER_SECOND: f64 = 260.0;
pub const GRIND_BALANCE_DRIFT: f64 = 1.15;
pub const GRIND_BALANCE_CORRECT: f64 = 2.6;
pub const CRASH_CARGO_COST: i32 = 1;
pub const CRASH_SPEED_KEPT: f64 = 0.45;
pub const CRASH_IMMUNITY: f64 = 1.4;
pub const CHECKPOINT_CARGO: i32 = 1;
pub const CARGO_DELIVERY_POINTS: f64 = 1500.0;
pub const CHARM_POINTS: f64 = 100.0;
pub const DISTANCE_POINTS: f64 = 2.0;
pub const PAR_TIME_BONUS: f64 = 8000.0;
pub const FIXED_STEP: f64 = 1.0 / 120.0;
pub const MAX_STEPS_PER_FRAME: u32 = 8;
pub const COUNTDOWN_SECONDS: f64 = 3.0;
pub const MAX_PARTICLES: usize = 220;
pub const MAX_POPUPS: usize = 12;
