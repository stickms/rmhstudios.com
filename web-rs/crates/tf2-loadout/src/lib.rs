//! The TF2 loadout previewer without its pages: catalog, rules, war paint, effects and the joints of worn items.
//!
//! It is `lib/tf2-loadout` of the TypeScript, and is held to it by `compare/` and `tests/`. The server's part (the
//! catalog's making, the sync of the game's files, what the assistant's model is told) stays there.
//!
//! JSON is read with [`kit::json`]: a few types here ask for a value as it is written, which only that gives.

pub mod api;
pub mod assistant;
pub mod bodygroups;
pub mod catalog;
pub mod drafts;
pub mod jiggle;
pub mod killstreak;
pub mod loadout;
pub mod math;
pub mod models;
pub mod named;
pub mod particles;
pub mod prefetch;
pub mod rules;
pub mod skeleton;
pub mod tables;
pub mod warpaint;
pub mod worn;
