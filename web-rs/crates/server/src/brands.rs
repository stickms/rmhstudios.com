//! The brand sites (web-rs/sites/): their pages are `Page`s like the site's, each in a frame of its own, with the script
//! of its own site (`scripts/web-rs/sites.mjs`) and nothing of the site's.

use site_ui::{Address, Page};

const SITES: [&[Page]; 3] = [brand_cars::PAGES, brand_fashion::PAGES, brand_rebar::PAGES];

/// None has an address per language.
pub fn find(path: &str, query: Option<&str>) -> Option<(&'static Page, Address, Option<&'static str>)> {
    SITES
        .into_iter()
        .flatten()
        .find_map(|page| Address::matched(page.path, path, query).map(|address| (page, address, None)))
}

/// The site a route key (`brand:cars/index`) is of.
pub fn site(route: &str) -> Option<&str> {
    Some(route.strip_prefix("brand:")?.split('/').next().unwrap_or_default())
}
