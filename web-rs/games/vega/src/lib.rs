//! Project Vega: a tower defense on a specimen slide. `engine` has the rules, `ui` the screens. The React version
//! (`features/vega/`) has the same rules and the same words, and answers when Rust is turned off.

pub mod engine;
pub mod ui;

kit::page!(ui::Vega);
