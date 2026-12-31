//! `lib/neon-driftway/constants.ts`. Lengths are metres, times seconds; speed is the engine's unit (km/h = speed × 0.5).

use kit::data::{List, Text};

use super::tables::{Behavior, Entry, Icons, Kind, Level, Paints, Sun, Template, Visuals};

pub const KMH_PER_UNIT: f64 = 0.5;
pub const MPS_PER_UNIT: f64 = KMH_PER_UNIT / 3.6;
pub const METRES_PER_DISTANCE: f64 = MPS_PER_UNIT / 0.01;

pub const LANE_WIDTH: f64 = 4.0;
pub const SHOULDER_WIDTH: f64 = 2.4;
pub const GUARDRAIL_HEIGHT: f64 = 0.95;

pub fn road_half(lanes: i32) -> f64 {
    f64::from(lanes) * LANE_WIDTH / 2.0
}
pub fn lane_center(lane: i32, lanes: i32) -> f64 {
    -road_half(lanes) + LANE_WIDTH * (f64::from(lane) + 0.5)
}
pub fn lane_at(x: f64, lanes: i32) -> i32 {
    (((x + road_half(lanes)) / LANE_WIDTH).floor() as i32).clamp(0, lanes - 1)
}

pub const CAR_WIDTH: f64 = 1.9;
pub const CAR_LENGTH: f64 = 4.5;
pub const CAR_HEIGHT: f64 = 1.32;
pub const EYE_HEIGHT: f64 = 1.16;
pub const EYE_X: f64 = -0.22;
pub const EYE_Z: f64 = 0.3;
pub const CAR_BODY_COLOR: Text = Text("#00c8ff");

pub const SPAWN_Z: f64 = 320.0;
pub const DESPAWN_Z: f64 = -45.0;
pub const SPAWN_GUARD_BAND: f64 = 70.0;

pub const V_MIN: f64 = 80.0;
pub const V_MAX_NORMAL: f64 = 700.0;
pub const V_MAX_BOOST: f64 = 900.0;
pub const ACCEL: f64 = 180.0;
pub const COAST_DECEL: f64 = 60.0;
pub const BRAKE_DECEL: f64 = 220.0;
pub const STEER_MAX_LATERAL: f64 = 13.0;
pub const STEER_RESPONSIVENESS: f64 = 8.0;
pub const BOOST_ACCEL: f64 = 300.0;
pub const BOOST_DRAIN: f64 = 35.0;
pub const BOOST_MAX: f64 = 100.0;
pub const BOOST_PAD_VALUE: f64 = 40.0;

pub const HITBOX_INSET: f64 = 0.18;
pub const CLOSE_CALL_BASE_RADIUS: f64 = 0.9;
pub const INVINCIBILITY_MS: f64 = 600.0;

pub const DISTANCE_MULTIPLIER: f64 = 0.5;
pub const SPEED_BONUS_FACTOR: f64 = 0.3;
pub const CLOSE_CALL_POINTS: f64 = 200.0;
pub const STREAK_STEP: f64 = 0.15;
pub const STREAK_CAP: i32 = 5;
pub const STREAK_WINDOW_MS: f64 = 2000.0;

pub const MAX_OBSTACLES: usize = 40;
pub const MAX_PARTICLES: usize = 160;

/// Drive this far to finish a level, and to open the next.
pub const LEVEL_COMPLETE_DISTANCE: f64 = 1500.0;

pub static LEVELS: List<Level> = kit::table!("levels");
pub static TEMPLATES: List<(Text, Template)> = kit::table!("templates");
pub static POOLS: List<List<Entry>> = kit::table!("pools");
pub static PAINTS: Paints = kit::table!("paints");
pub static ICONS: Icons = kit::table!("icons");

/// Level 1, 2 or 3; anything else is the first.
pub fn level(id: u8) -> &'static Level {
    &LEVELS.0[usize::from(id.clamp(1, 3) - 1)]
}

pub(super) fn template(key: &str) -> &'static Template {
    // The keys are the pools' own.
    TEMPLATES.0.iter().find(|(name, _)| name.0 == key).map_or(&TEMPLATES.0[0].1, |(_, template)| template)
}
