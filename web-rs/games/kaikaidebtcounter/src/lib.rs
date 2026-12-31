//! `/kaikaidebtcounter`: the counter, the log, the two desks, the form and the panel of charts. `engine` has the sums
//! (`lib/kaikai-debt/`), `ui` the page. The React version (`components/kaikai-debt/`) has the same words and answers
//! when Rust is turned off. The endpoints, what they accept and what they limit are Node's.

pub mod engine;
pub mod ui;

kit::page!(ui::App);
