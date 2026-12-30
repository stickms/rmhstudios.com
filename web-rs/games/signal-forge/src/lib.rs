//! Signal Forge: a deck of waveform cards against the machines of a living forge. `engine` has the rules, `ui` the
//! screens. The React version (`features/signal-forge/`) has the same rules and the same words, and answers when Rust is
//! turned off.

pub mod engine;
pub mod ui;

kit::page!(ui::Forge);
