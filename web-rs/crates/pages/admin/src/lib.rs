//! The admin desk. A part of the site's pages: `../registry` lists their addresses, and `site-ui` has what they are
//! drawn with, under the names its own modules have.

// The pages drawn as one deep view type ask the compiler for more than its usual depth.
#![recursion_limit = "256"]

pub mod admin;

pub(crate) use site_ui::page::*;
pub(crate) use site_ui::{address, dates, i18n, icons, link, ui, viewer};
