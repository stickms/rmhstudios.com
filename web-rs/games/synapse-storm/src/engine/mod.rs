//! The rules. Nothing here knows of a page. It is the TypeScript (`features/synapse-storm/engine/`) step for step, each
//! draw of its generator included: a seeded match spawns the same puzzles for a Rust player and a React one.
//! `tests/traces.rs` holds the two together.

pub mod data;
pub mod deterministic;
pub mod dice;
pub mod generator;
pub mod run;
pub mod tables;
pub mod types;
