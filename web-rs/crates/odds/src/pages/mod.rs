//! Each module lists its own pages.

use site_ui::Page;

mod extras;
mod shelf;

pub static PAGES: &[&[Page]] = &[extras::PAGES, shelf::PAGES];
