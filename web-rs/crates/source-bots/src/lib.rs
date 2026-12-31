//! Bots (lib/tf2-game/bots): the navigation mesh, made from a map's collision or read from `nav.bin` ([`nav`]), the way
//! to a place and the keys that walk it ([`path`]), and TFBot's brain ([`brain`]). No browser, no clock and no chance
//! but a stream of its own: a match with bots runs the same everywhere.
//!
//! Numbers are held to the TypeScript's bit by bit (`tests/`). The arrays it keeps as `Float32Array` are `f32` here,
//! and what is reckoned from them is `f64`, as there.

pub mod brain;
pub mod nav;
pub mod path;
pub mod sim;
