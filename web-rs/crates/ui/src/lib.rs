//! The site's pages (docs/web-rs.md). Each draws the markup its React page draws, with the same classes, until that page
//! is deleted; `testing/integration/web-rs-parity.test.ts` compares the two.

pub mod i18n;
#[rustfmt::skip] // generated
pub mod icons;
pub mod layout;
pub mod link;
pub mod nav;
pub mod pages;
pub mod shell;

pub use pages::{Page, find};
