//! Synapse Storm: a storm of small puzzles, each on its own clock, alone or against others over the site's hub.
//! `engine` has the rules, `ui` the screens. The React version (`features/synapse-storm/`) has the same rules and the
//! same words, and answers when Rust is turned off.

pub mod engine;
pub mod ui;

kit::page!(ui::Storm);
