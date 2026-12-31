//! Each module lists its own pages.

use site_ui::Page;

mod table;

pub static PAGES: &[&[Page]] = &[table::PAGES];
