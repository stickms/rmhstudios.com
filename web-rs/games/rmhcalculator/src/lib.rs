//! RMH Calculator: a scientific and graphing calculator whose answers a model computes, and a notebook computed on the
//! device. `engine` has the sums, `ui` the screens. The React version (`components/rmhcalculator/`) shows the same, and
//! answers when Rust is turned off.

pub mod engine;
pub mod ui;

kit::page!(ui::App);
