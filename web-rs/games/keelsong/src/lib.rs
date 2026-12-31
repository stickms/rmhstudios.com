//! Keelsong: co-op survival on a dried-up sea floor. `engine` has the rules, `ui` the screens and the scene. The React
//! version (`features/keelsong/`) has the same rules and the same words, and answers when Rust is turned off; its
//! engine also runs on the hub.

// The scene's 6.28 and 3.14 are the numbers React writes; tau and pi would move every pebble.
#![allow(clippy::approx_constant)]

pub mod engine;
pub mod ui;

kit::page!(ui::Keelsong);
