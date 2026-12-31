//! The rules and the cloth. Nothing here knows of a page. It is the TypeScript engine
//! (`features/laundry-sort/engine/`) step for step: its draws, and its sums in their order and in their precision, so
//! that one seed is the same laundry on both pages; `tests/traces.rs` holds the two together.

pub mod arena;
pub mod assist;
pub mod data;
pub mod protocol;
pub mod rng;
pub mod round;
pub mod script;
pub mod shell;
pub mod solver;
pub mod tables;
pub mod topology;
