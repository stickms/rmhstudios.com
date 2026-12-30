//! Each module lists its own pages; nobody else's file has to change for a new one.

use site_ui::Page;

mod desk;
mod front;
mod jobs;
mod manage;
mod shell;

pub static PAGES: &[&[Page]] = &[front::PAGES, jobs::PAGES, desk::PAGES, manage::PAGES];
