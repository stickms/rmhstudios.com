//! Void Breaker: an arena shooter. `engine` has the rules, `ui` the screens. The React version
//! (`features/void-breaker/`) has the same rules and the same words, and answers when Rust is turned off.

pub mod engine;
pub mod ui;

kit::page!(ui::Breaker);
