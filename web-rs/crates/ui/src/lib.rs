//! The site's pages (docs/web-rs.md). Each draws the markup its React page draws, with the same classes, until that page
//! is deleted; `testing/integration/web-rs-parity.test.ts` compares the two.
//!
//! Everything is drawn on the server. What needs script is an island (`islands/`), and only islands are in the browser's
//! build: a page, the shell and the navigation never are.

#[cfg(feature = "hydrate")]
pub mod browser;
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
pub mod pages;
#[cfg(feature = "ssr")]
pub mod shell;

#[cfg(feature = "ssr")]
pub mod viewer;

#[cfg(feature = "ssr")]
pub use pages::{Page, find};
