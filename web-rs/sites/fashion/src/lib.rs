//! The `fashion` brand site, drawn by Rust with the stylesheets and class names its React pages have.

#[cfg(feature = "ssr")]
mod data;
#[cfg(feature = "ssr")]
mod html;
#[cfg(any(test, all(feature = "browser", target_arch = "wasm32")))]
// The tests walk only the seeded layout.
#[cfg_attr(test, allow(dead_code))]
mod momentum_math;
#[cfg(feature = "ssr")]
mod pages;
#[cfg(feature = "ssr")]
mod plate;
#[cfg(any(feature = "ssr", all(feature = "browser", target_arch = "wasm32")))]
mod salons;
#[cfg(feature = "ssr")]
pub use pages::PAGES;

#[cfg(all(feature = "browser", target_arch = "wasm32"))]
mod browser;
