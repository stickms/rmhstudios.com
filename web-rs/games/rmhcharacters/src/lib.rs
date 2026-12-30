//! RMHCharacters: a D&D 5e (2024) and Pathfinder 2e (Remaster) character builder. `engine` has the rules, `ui` the
//! screens. The React version (`features/rmhcharacters/`) has the same rules and the same words, and answers when Rust is
//! turned off.

pub mod engine;
pub mod ui;

kit::page!(ui::App);
