//! The rules. Nothing here knows of a page. It is the TypeScript engine (`features/cursed-logic/engine/`) step for step,
//! each draw of the generator included, so that a run saved by one goes on in the other; `tests/traces.rs` holds the two
//! together.

pub mod clash;
pub mod data;
pub mod protocol;
pub mod rng;
pub mod run;
pub mod score;
pub mod tables;
pub mod tutorial;
