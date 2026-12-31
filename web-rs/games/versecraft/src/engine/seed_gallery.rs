//! `seed-gallery.ts`: a row of the gallery and what may be published.

use serde::Deserialize;

pub const SEEDS: &str = "/api/versecraft/seeds";
pub const RATE: &str = "/api/versecraft/seeds/rate";
pub const FORK: &str = "/api/versecraft/seeds/fork";

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Listing {
    pub id: String,
    pub seed: String,
    pub title: String,
    pub author: Option<String>,
    pub average: f64,
    pub rating_count: f64,
    pub forks: f64,
    pub my_stars: f64,
    pub mine: bool,
}

/// The answer to `GET /api/versecraft/seeds?sort=top|new`.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Listings {
    pub listings: Vec<Listing>,
}

/// Whether the server would take this title (3 to 80 characters without the spaces around it).
pub fn title_fits(title: &str) -> bool {
    (3..=80).contains(&title.trim().encode_utf16().count())
}
