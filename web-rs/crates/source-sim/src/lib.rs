//! The simulation the server and a predicting client share (lib/tf2-game/{core,world,sim,net}). No browser, no I/O: a
//! native game server links this crate and `source-formats` and nothing else. See docs/rust-source.md.

pub mod collision;
pub mod constants;
pub mod events;
pub mod game;
pub mod net;
pub mod random;
pub mod types;

pub use source_formats::math;
pub use source_formats::math::{QAngle, Vec3};
