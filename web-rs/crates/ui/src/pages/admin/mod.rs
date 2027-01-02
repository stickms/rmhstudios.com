//! The admin area. [`desk`] is the frame and its parts, with the guide to making a page; each other module is a page.

pub(crate) mod desk;

pub(super) mod alarms;
pub(super) mod appeals;
pub(super) mod bots;
pub(super) mod builds;
pub(super) mod census;
pub(super) mod communities;
pub(super) mod deletions;
pub(super) mod delight;
pub(super) mod feedback;
pub(super) mod flags;
pub(super) mod front;
pub(super) mod game_reports;
pub(super) mod guard;
pub(super) mod insights;
pub(super) mod jobs;
pub(super) mod keys;
mod kinds;
pub(super) mod lookup;
pub(super) mod market;
pub(super) mod media;
pub(super) mod medschools;
pub(super) mod money;
pub(super) mod numbers;
pub(super) mod ops;
mod parts;
pub(super) mod people;
mod perf_data;
pub(super) mod performance;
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
pub(super) mod reports;
pub(super) mod safety;
pub(super) mod security_reports;

use super::{PAGE, Page};

/// What every admin page's entry starts from.
pub(super) const ADMIN: Page =
    Page { admin: true, sheet: Some(desk::SHEET), description: "The RMH Studios control room. Admins only.", ..PAGE };
