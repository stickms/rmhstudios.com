//! Each module lists its own pages; nobody else's file has to change for a new one.

use site_ui::Page;

mod drive;
mod ride;
mod shell;

pub static PAGES: &[&[Page]] = &[ride::PAGES, drive::PAGES];
