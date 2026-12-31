//! RMH Med Schools (`features/medschools/`), drawn by Rust (docs/web-rs.md, "Med Schools").
//!
//! One component tree, [`app::App`], is drawn on the server with the answers of the site's public API, which go along in
//! the page. In the browser the same tree is mounted over it from the same answers (`browser.rs`), and from then on a
//! filter or a tab is a signal and a request, as in React. So nothing here may read the window while it is being drawn:
//! that goes into an `Effect`, which the server never runs, or through [`web`], which does nothing there.

#![recursion_limit = "512"]

pub mod app;
pub mod engine;
#[cfg(feature = "ssr")]
pub mod pages;
pub mod query;
pub mod shell;
pub mod ui;
pub mod views;
pub mod web;

#[cfg(feature = "hydrate")]
pub mod browser;
