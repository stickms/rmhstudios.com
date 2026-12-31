//! The cars pages (docs/web-rs.md): documents of their own frame, outside the site's.
#![recursion_limit = "256"]

mod app;
#[cfg(feature = "hydrate")]
pub mod browser;
#[cfg(feature = "ssr")]
pub mod pages;
