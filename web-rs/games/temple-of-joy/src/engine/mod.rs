//! The temple's rules, with no page in them: the TypeScript of `lib/temple-of-joy`, function for function.
//!
//! A [`State`] is the whole game. An [`Action`] is what happens to it, through [`State::apply`] (in place) or
//! [`State::after`]. Numbers are read from it by the methods in `rules`, written down by `numbers`, and saved and
//! loaded by `save`.

pub mod actions;
pub mod data;
pub mod math;
pub mod minigames;
pub mod numbers;
pub mod rules;
pub mod save;
pub mod state;
pub mod tables;
pub mod tick;
pub mod trophies;
pub mod val;

pub use actions::Action;
pub use state::State;
