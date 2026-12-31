//! Each module lists its own pages.

use site_ui::Page;

mod house;

pub static PAGES: &[&[Page]] = &[house::PAGES];
