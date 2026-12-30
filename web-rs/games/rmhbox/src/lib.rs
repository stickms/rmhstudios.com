//! RMHbox in Rust: the party games' pages. The messages and tables are `rmhbox-rules`, shared with the server.

pub mod app;
pub mod game;
pub mod games;

kit::page!(app::App);
