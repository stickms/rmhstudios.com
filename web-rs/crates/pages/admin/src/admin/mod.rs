//! The admin area. [`desk`] is the frame and its parts, with the guide to making a page; each other module is a page.

pub mod desk;

pub mod alarms;
pub mod appeals;
pub mod bots;
pub mod builds;
pub mod census;
pub mod communities;
pub mod deletions;
pub mod delight;
pub mod feedback;
pub mod flags;
pub mod front;
pub mod game_reports;
pub mod guard;
pub mod insights;
pub mod jobs;
pub mod keys;
mod kinds;
pub mod lookup;
pub mod market;
pub mod media;
pub mod medschools;
pub mod money;
pub mod numbers;
pub mod ops;
mod parts;
pub mod people;
mod perf_data;
pub mod performance;
pub mod play;
pub mod pub_albums;
pub mod pub_blog;
pub mod pub_email;
pub mod pub_library;
pub mod pub_notes;
pub mod pub_reading;
pub mod puzzles;
pub mod queues;
pub mod records;
pub mod reports;
pub mod safety;
pub mod security_reports;
mod speed;

use super::{PAGE, Page};

/// What every admin page's entry starts from.
pub const ADMIN: Page =
    Page { admin: true, sheet: Some(desk::SHEET), description: "The RMH Studios control room. Admins only.", ..PAGE };
