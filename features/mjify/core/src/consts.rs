//! Every number the core shares with `features/mjify/engine/constants.ts` (marked [ts]) plus the reference's own sim
//! constants. Keep the [ts] values equal to the TypeScript file.

// [ts] Grid and solver
pub const SIDE_MIN: usize = 64;
pub const SIDE_MAX: usize = 256;
pub const PROXIMITY_MIN: i32 = 0;
pub const PROXIMITY_MAX: i32 = 50;
pub const SOLVER_SEED: u32 = 12345;
/// Fast solver: `max_dist` shrinks by this factor per generation, never below `MAX_DIST_FLOOR`.
pub const MAX_DIST_DECAY: f32 = 0.99;
pub const MAX_DIST_FLOOR: f32 = 2.0;
/// Fast solver: done once `max_dist` is under this and fewer than `DONE_SWAPS` swaps happened.
pub const DONE_MAX_DIST: u32 = 4;
pub const DONE_SWAPS: u32 = 10;

// [ts] Sim
pub const SIM_SPACE: f32 = 1024.0;
pub const APP_DST_FORCE: f32 = 0.13;
pub const SIM_STEP_MS: f64 = 1000.0 / 60.0;
pub const SIM_MAX_STEPS_PER_FRAME: u32 = 4;
pub const SIM_REST_EPSILON: f32 = 0.5;
pub const SIM_REST_FRAMES: u32 = 10;
pub const SIM_MAX_SECONDS: u32 = 45;

// Sim, the reference's constants (morph_sim.rs)
pub const DAMPING: f32 = 0.97;
pub const MAX_VELOCITY: f32 = 6.0;
pub const PERSONAL_SPACE: f32 = 0.95;
pub const ALIGNMENT_FACTOR: f32 = 0.8;
pub const STROKE_ATTRACTION: f32 = 0.8;
/// Wall margin is `cell * PERSONAL_SPACE * WALL_MARGIN_FACTOR`.
pub const WALL_MARGIN_FACTOR: f32 = 0.5;
pub const FACTOR_CAP: f32 = 1000.0;
/// Destination factor of a cell whose `dst_force` is 0.
pub const ZERO_FORCE_FACTOR: f32 = 0.1;
/// Frames per second the cell age counts in.
pub const AGE_RATE: f32 = 60.0;
/// Random nudge of two exactly coincident cells: `(r - 0.5) * NUDGE`.
pub const COINCIDENT_NUDGE: f32 = 0.1;

// [ts] GIF
pub const GIF_SIZE: usize = 400;
pub const GIF_FPS: u32 = 8;
pub const GIF_MAX_FRAMES: u32 = 140;
pub const GIF_MIN_FRAMES: u32 = 100;
pub const GIF_MAX_BYTES: usize = 10 * 1024 * 1024;
pub const GIF_WARMUP_STEPS: u32 = 20;
pub const GIF_STEPS_PER_FRAME: u32 = 7;
pub const GIF_DELAY_CS: u16 = 8;
pub const GIF_SLICE_FRAMES: u32 = 4;
/// The reference's size guard adds the raw frame size (not the encoded one) and this slack.
pub const GIF_FRAME_SLACK: usize = 32;
pub const GIF_PALETTE_COLORS: usize = 256;
pub const GIF_PALETTE_SAMPLEFAC: i32 = 1;

// [ts] Drawing mode
pub const DRAW_SIDE: usize = 128;
pub const DRAW_SWAPS_PER_PIXEL: u32 = 128;
pub const DRAW_RANGE: u32 = 32;
/// Cached heuristic bonus of a cell next to its own stroke.
pub const STROKE_REWARD: i64 = -10_000_000_000;
