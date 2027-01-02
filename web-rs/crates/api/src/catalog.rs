//! What the site's own catalogues say (`lib/shop/catalog.ts`, `lib/themes/official.ts`, `lib/builds/curated.ts`). They
//! come with the build.

use std::collections::HashMap;

use serde::Deserialize;

use crate::js::Json;

/// `SHOP_ITEMS`, in their order.
#[derive(Clone, Default, Deserialize)]
#[serde(from = "Vec<Json>")]
pub struct Shop {
    pub items: Vec<Json>,
    places: HashMap<String, usize>,
}

impl From<Vec<Json>> for Shop {
    fn from(items: Vec<Json>) -> Shop {
        let id = |(place, item): (usize, &Json)| Some((item.get("id")?.as_str()?.to_owned(), place));
        Shop { places: items.iter().enumerate().filter_map(id).collect(), items }
    }
}

impl Shop {
    /// `getShopItem`.
    pub fn item(&self, id: &str) -> Option<&Json> {
        self.places.get(id).map(|place| &self.items[*place])
    }

    /// A text of an item: its `name`, its `kind`.
    pub fn text(&self, id: &str, field: &str) -> Option<&str> {
        self.item(id)?.get(field)?.as_str()
    }
}

/// These fields of an object, in this order, without those it does not have.
pub fn pick(item: &Json, names: &[&str]) -> Vec<(String, Json)> {
    names.iter().filter_map(|name| Some(((*name).to_owned(), item.get(name)?.clone()))).collect()
}

/// The site's own themes, as a list of themes shows them, and what is drawn for tokens that cannot be read.
#[derive(Clone, Default, Deserialize)]
pub struct Themes {
    pub official: HashMap<String, Json>,
    pub fallback: Json,
}

#[derive(Clone, Deserialize)]
pub struct Title {
    pub title: String,
    pub hue: f64,
    /// Where its name comes among all, as readers sort them.
    pub place: usize,
    /// The names of its cards.
    pub cards: Vec<String>,
}

/// The catalogues and data files of the school pages, as the build has them (`med` in `scripts/web-rs/bridge.ts`).
#[derive(Clone, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SchoolPages {
    /// The kinds of the report facts, then of the curriculum facts, each in the page's order.
    pub fact_kinds: Vec<String>,
    pub curriculum_kinds: Vec<String>,
    /// The kinds of a class profile's figures.
    pub profile_kinds: Vec<String>,
    /// The name of each report, by its id.
    pub msar_reports: HashMap<String, String>,
    pub msar_page_url: String,
    /// The themes of a secondary prompt, in the order they are shown.
    pub theme_ids: Vec<String>,
    /// A school's own pages, by its slug.
    pub links: HashMap<String, SchoolLinks>,
    /// The clock a school of each state keeps.
    pub state_zones: HashMap<String, String>,
}

#[derive(Clone, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SchoolLinks {
    pub website_url: Option<String>,
    pub admissions_url: Option<String>,
    pub mdphd_url: Option<String>,
}

/// What the build knows of the site's mail (`mail` in `scripts/web-rs/bridge.ts`).
#[derive(Clone, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Mail {
    pub site: String,
    pub brand: crate::brand::Brand,
    /// `systemFor(EMAIL_REWRITE)`, its id, version and ceiling.
    pub rewrite: String,
    pub rewrite_id: String,
    pub rewrite_version: i32,
    pub rewrite_most: usize,
    /// `SAFETY_FRAME`.
    pub safety: String,
}

/// One of `INSTRUMENTS`, from the build.
#[derive(Clone, Default, Deserialize)]
pub struct Instrument {
    pub symbol: String,
    pub name: String,
    pub kind: String,
}

/// `ComputePack`.
#[derive(Clone, Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pack {
    pub id: String,
    pub name: String,
    pub coins: i64,
    pub ai_micros: i32,
    pub image_gens: i32,
    pub library_slots: i32,
}
