//! The rules. Nothing here knows of a page. It is the TypeScript engine (`features/signal-forge/engine/`) step for step,
//! each draw of the generator included, so that a run saved by one goes on in the other; `tests/traces.rs` holds the two
//! together.

pub mod balance;
pub mod combat;
pub mod data;
pub mod facts;
pub mod run;
pub mod save;
pub mod state;
pub mod tables;
pub mod tutorial;
