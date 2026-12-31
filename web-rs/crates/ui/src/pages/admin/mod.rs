//! The admin area. [`desk`] is the frame and its parts, with the guide to making a page; each other module is a page.

pub(crate) mod desk;

pub(super) mod alarms;
pub(super) mod appeals;
pub(super) mod bots;
pub(super) mod census;
pub(super) mod communities;
pub(super) mod deletions;
pub(super) mod delight;
pub(super) mod feedback;
pub(super) mod flags;
pub(super) mod front;
pub(super) mod insights;
pub(super) mod jobs;
pub(super) mod keys;
mod kinds;
pub(super) mod lookup;
pub(super) mod market;
pub(super) mod media;
pub(super) mod money;
pub(super) mod numbers;
pub(super) mod people;
mod perf_data;
pub(super) mod performance;
pub(super) mod records;
pub(super) mod reports;
pub(super) mod safety;
pub(super) mod security_reports;

use super::{PAGE, Page};

/// What every admin page's entry starts from.
pub(super) const ADMIN: Page =
    Page { admin: true, sheet: Some(desk::SHEET), description: "The RMH Studios control room. Admins only.", ..PAGE };
