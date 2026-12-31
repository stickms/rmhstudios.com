//! House Always Wins: a casino metroidvania. `engine` has the rules, `ui` the screens. The React version
//! (`components/house-always-wins/`, `lib/house-always-wins/`) has the same rules and words, and answers when Rust is
//! turned off.

pub mod engine;
pub mod ui;

kit::page!(ui::Haw);
