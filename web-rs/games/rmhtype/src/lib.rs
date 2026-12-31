//! RMHType: typing practice, lessons, a daily passage and races. `engine` has the sums a run is scored by, `ui` the
//! screens. The React version (`components/rmhtype/`, `lib/rmhtype/`) has the same rules and the same words, and answers
//! when Rust is turned off and whenever a visitor who is not signed in asks. The race hub and the APIs are Node's.

pub mod engine;
pub mod ui;

kit::page!(ui::App);
