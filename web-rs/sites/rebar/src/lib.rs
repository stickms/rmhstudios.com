//! The `rebar` brand site (Rebar & Rutabaga), drawn by Rust with the stylesheets and class names its React pages have.

#[cfg(feature = "ssr")]
mod collage;
#[cfg(feature = "ssr")]
mod data;
// The script redraws the outlines that move, so it has the noise too.
#[cfg(any(feature = "ssr", all(feature = "browser", target_arch = "wasm32")))]
#[cfg_attr(not(feature = "ssr"), allow(dead_code))]
mod organic;
#[cfg(feature = "ssr")]
mod pages;
#[cfg(feature = "ssr")]
mod shell;
#[cfg(feature = "ssr")]
pub use pages::PAGES;

#[cfg(all(feature = "browser", target_arch = "wasm32"))]
mod browser;
