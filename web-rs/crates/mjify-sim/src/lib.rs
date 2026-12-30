//! The solver and the physics sim of MJify's core (`features/mjify/core`), compiled into the Rust pages' browser code for
//! the idle takeover. The source is the core's own; the core itself is not depended on because its exported functions
//! would all be kept in the main file of every page.
#![allow(dead_code, clippy::all)]

#[rustfmt::skip]
#[path = "../../../../features/mjify/core/src/consts.rs"]
pub mod consts;
#[rustfmt::skip]
#[path = "../../../../features/mjify/core/src/cost.rs"]
pub mod cost;
#[rustfmt::skip]
#[path = "../../../../features/mjify/core/src/rng.rs"]
pub mod rng;
#[rustfmt::skip]
#[path = "../../../../features/mjify/core/src/sim.rs"]
pub mod sim;
#[rustfmt::skip]
#[path = "../../../../features/mjify/core/src/solver_fast.rs"]
pub mod solver_fast;
