//! RMHbox in Rust: the party games' pages. The messages and tables are `rmhbox-rules`, shared with the server.

pub mod activity;
pub mod app;
pub mod game;
pub mod games;
pub mod icons;
pub mod pad;
pub mod pages;
pub mod presets;
pub mod store;
pub mod view;
pub mod wire;

kit::page!(app::App);
