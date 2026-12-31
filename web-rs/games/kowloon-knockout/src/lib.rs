//! Kowloon Knockout (docs/rust-games.md). The rules are `engine`, what goes over the hub is `net`, the screens are `ui`,
//! what is drawn is `scene`.

pub mod engine;
pub mod net;
pub mod scene;
pub mod ui;

kit::page!(ui::App);
