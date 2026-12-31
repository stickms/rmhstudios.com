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
