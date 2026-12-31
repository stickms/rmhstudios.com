//! Kowloon Knockout (docs/rust-games.md). The rules are `engine`, what goes over the hub is `net`, the screens are `ui`.
//!
//! The React page (`components/kowloon-knockout`) still answers `/kowloon-knockout`: the crate has no `page.json`
//! until the 3D arena can be drawn (`scene.rs`, which is not built yet).

pub mod engine;
pub mod net;
pub mod ui;

kit::page!(ui::App);
