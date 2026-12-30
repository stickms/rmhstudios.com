//! The `cars` brand site, drawn by Rust with the stylesheets and class names its React pages have.

// The pages drawn as one deep view type ask the compiler for more than its usual depth.
#![recursion_limit = "256"]

#[cfg(any(feature = "ssr", all(feature = "browser", target_arch = "wasm32")))]
mod data;
#[cfg(feature = "ssr")]
mod pages;
#[cfg(feature = "ssr")]
pub use pages::PAGES;

#[cfg(all(feature = "browser", target_arch = "wasm32"))]
mod browser;
