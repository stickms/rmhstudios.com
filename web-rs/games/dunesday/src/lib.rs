//! Dunesday 7, the marathon planner as a desktop (docs/rust-dunesday.md). `engine` has the rules, `ui` the desktop and
//! `apps` one module for each program. The React version (`components/dunesday/`) answers until every app is here.

pub mod apps;
pub mod engine;
pub mod ui;

kit::page!(ui::Dunesday);
