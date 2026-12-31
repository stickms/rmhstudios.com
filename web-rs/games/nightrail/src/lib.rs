//! Nightrail: an on-rails trick racer. Your courier train never slows: drift the bends, switch rails, land tricks,
//! deliver. `engine` has the rules, `ui` the screens and the picture. The React version (`features/nightrail/`) has the
//! same rules and the same words, and answers when Rust is turned off.

pub mod engine;
pub mod ui;

kit::page!(ui::Nightrail);
