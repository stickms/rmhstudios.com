//! Pages of their own frame (docs/web-rs.md).
#![recursion_limit = "256"]

#[cfg(feature = "hydrate")]
pub mod browser;
#[cfg(feature = "ssr")]
pub mod pages;
