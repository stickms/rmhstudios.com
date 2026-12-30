//! The admin area. [`desk`] is the frame and its parts, with the guide to making a page; each other module is a page.

pub(crate) mod desk;

pub(super) mod appeals;
pub(super) mod front;
mod kinds;
pub(super) mod numbers;
pub(super) mod records;

use super::{PAGE, Page};

/// What every admin page's entry starts from.
pub(super) const ADMIN: Page =
    Page { admin: true, sheet: Some(desk::SHEET), description: "The RMH Studios control room. Admins only.", ..PAGE };
