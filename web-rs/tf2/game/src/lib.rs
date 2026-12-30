//! `lib/tf2-game` in Rust: the simulation and the protocol, without a browser or a server around them.
//! Everything here is held to the TypeScript by recorded traces (`tests/`), bit for bit where a number
//! is computed. Module names follow the TypeScript file names.

pub mod core;
pub mod movement;
pub mod testworld;
