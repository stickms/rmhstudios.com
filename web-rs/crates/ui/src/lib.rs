//! The site's pages (docs/web-rs.md). Each draws the markup its React page draws, with the same classes, until that page
//! is deleted; `testing/integration/web-rs-parity.test.ts` compares the two.
//!
//! What the pages are drawn with is here, and what the browser runs. The pages themselves are in crates of their own
//! (`../pages/`), which the browser's build never compiles.
//!
//! Everything is drawn on the server. What needs script is an island (`islands/`), and only islands are in the browser's
//! build: a page, the shell and the navigation never are.

// The pages drawn as one deep view type ask the compiler for more than its usual depth.
#![recursion_limit = "256"]

/// Where the browser asks what a refused request says (`rmh-web`'s `refusal.rs`).
pub const REFUSAL: &str = "/api/rs/refusal";

pub mod address;
pub mod avatar;
#[cfg(feature = "hydrate")]
pub mod browser;
pub mod calc;
pub mod dates;
pub mod fibres;
pub mod ground;
pub mod i18n;
#[rustfmt::skip] // generated
pub mod icons;
pub mod islands;
#[cfg(feature = "ssr")]
pub mod layout;
#[cfg(feature = "ssr")]
pub mod link;
#[cfg(feature = "ssr")]
pub mod nav;
#[cfg(feature = "ssr")]
pub mod page;
#[cfg(feature = "ssr")]
pub mod shell;
#[cfg(feature = "ssr")]
pub mod titles;
pub mod ui;
#[cfg(feature = "ssr")]
pub mod viewer;

#[cfg(feature = "ssr")]
pub use address::Address;
#[cfg(feature = "ssr")]
pub use page::Page;
