//! VELUM 2099: courier runs and police chases in a city made from its coordinates. `engine` has the rules, `ui` the
//! screens. The React version (`components/velum2099/`) answers the page: there is no `page.json` here until the city
//! is drawn in Rust.

pub mod engine;
pub mod scene;
mod sound;
pub mod ui;

kit::page!(ui::Velum);
