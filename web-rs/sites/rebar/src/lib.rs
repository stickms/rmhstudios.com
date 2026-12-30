//! The `rebar` brand site (Rebar & Rutabaga), drawn by Rust with the stylesheets and class names its React pages have.

#[cfg(feature = "ssr")]
mod collage;
#[cfg(feature = "ssr")]
mod data;
#[cfg(feature = "ssr")]
mod organic;
#[cfg(feature = "ssr")]
mod pages;
#[cfg(feature = "ssr")]
mod shell;
#[cfg(feature = "ssr")]
pub use pages::PAGES;

#[cfg(all(feature = "browser", target_arch = "wasm32"))]
mod browser;
