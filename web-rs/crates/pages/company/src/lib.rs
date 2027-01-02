//! The businesses, RMH Research, and what the site says of itself. A part of the site's pages: `../registry` lists
//! their addresses, and `site-ui` has what they are drawn with, under the names its own modules have.

// The pages drawn as one deep view type ask the compiler for more than its usual depth.
#![recursion_limit = "256"]

pub mod adaptive;
pub mod ai_practices;
pub mod brand_capital;
pub mod brand_datacenter;
pub mod brand_deeplink;
pub mod brand_pmc;
pub mod brand_rmhtech;
pub mod cookies;
pub mod copyright;
pub mod design;
pub mod elections;
pub mod legal;
pub mod privacy;
pub mod quotes;
pub mod ref_code;
pub mod research;
pub mod roadmap;
pub mod security;
pub mod site_history;
pub mod terms;

pub(crate) use site_ui::page::*;
pub(crate) use site_ui::{address, calc, dates, i18n, icons, layout, link, shell, ui, viewer};
