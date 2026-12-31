//! The rules, with no page in them.

pub mod assist;
pub mod data;
pub mod director;
pub mod keys;
pub mod lobby;
pub mod math;
pub mod patterns;
pub mod pool;
pub mod rng;
pub mod tables;
pub mod world;

pub const PLAYFIELD_W: f64 = 384.0;
pub const PLAYFIELD_H: f64 = 448.0;
pub const SIDEBAR_W: f64 = 184.0;
pub const CANVAS_W: f64 = PLAYFIELD_W + SIDEBAR_W;
pub const CANVAS_H: f64 = PLAYFIELD_H;
pub const FPS: f64 = 60.0;
pub const MAX_CATCHUP_FRAMES: u32 = 5;
pub const POWER_MAX: f64 = 128.0;
