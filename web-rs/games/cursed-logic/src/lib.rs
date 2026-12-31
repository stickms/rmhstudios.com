//! Cursed Logic: a turn-based duel against Protocols whose tells may lie. `engine` has the rules, `ui` the screens. The
//! React version (`features/cursed-logic/`) has the same rules and the same words, and answers when Rust is turned off.

pub mod engine;
pub mod ui;

kit::page!(ui::Terminal);
