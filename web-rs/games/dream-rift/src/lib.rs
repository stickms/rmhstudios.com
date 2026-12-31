//! Dream Rift: a danmaku bullet hell, alone or with up to three others. `engine` has the rules, `ui` the screens. The
//! React version (`features/dream-rift/`) has the same rules and the same words, speaks to the same hub and endpoints
//! and reads the same storage, and answers when Rust is turned off.

pub mod engine;
pub mod ui;

kit::page!(ui::Rift);
