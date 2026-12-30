//! The admin area. [`desk`] is the frame and its parts, with the guide to making a page; each other module is a page.

pub(crate) mod desk;

pub(super) mod appeals;
pub(super) mod front;
mod kinds;
pub(super) mod medschools;
mod member;
pub(super) mod numbers;
pub(super) mod ops;
mod parts;
pub(super) mod people;
pub(super) mod play;
pub(super) mod pub_albums;
pub(super) mod pub_blog;
pub(super) mod pub_email;
pub(super) mod pub_library;
pub(super) mod pub_notes;
pub(super) mod pub_reading;
pub(super) mod puzzles;
pub(super) mod queues;
pub(super) mod records;
pub(super) mod safety;

use super::{PAGE, Page};

/// What every admin page's entry starts from.
pub(super) const ADMIN: Page =
    Page { admin: true, sheet: Some(desk::SHEET), description: "The RMH Studios control room. Admins only.", ..PAGE };
