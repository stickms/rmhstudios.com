//! Each module lists its own pages; nobody else's file has to change for a new one.

use site_ui::Page;

mod browse;
mod reckon;
mod shell;

pub static PAGES: &[&[Page]] = &[browse::PAGES, reckon::PAGES];
