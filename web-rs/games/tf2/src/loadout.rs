//! What a class carries, from the loadout builder's catalog (`/api/tf2-loadout/catalog`, `client/item-catalog.ts`):
//! a weapon for each slot in place of the stock one.

use crate::menu::{OFF, class_name};
use crate::{CLASSES, Msg, Tf2, t};
use kit::{Answer, Cx, Html, act, html};
use serde::{Deserialize, Serialize};
use source_sim::constants::CLASS_NAMES;
use source_sim::game::items::schema::CatalogItem;
use std::collections::BTreeMap;
use std::sync::Arc;
use tf2_play::client::loadout::{Catalog, Kit};

#[derive(Deserialize)]
struct Listed {
    items: Vec<Item>,
}

#[derive(Deserialize)]
struct Item {
    id: i32,
    #[serde(default)]
    n: String,
    s: String,
    c: u32,
    #[serde(default)]
    o: BTreeMap<String, String>,
    #[serde(default)]
    ic: Option<String>,
    #[serde(default)]
    at: Vec<(String, serde_json::Value, i32)>,
}

#[derive(Default)]
pub struct Items {
    catalog: Arc<Catalog>,
    names: Arc<BTreeMap<i32, String>>,
}

#[derive(Serialize, Deserialize)]
pub struct Pick {
    pub slot: String,
    /// Empty for the stock item.
    pub item: String,
}

/// The catalog names the classes so.
fn catalog_word(class: &str) -> &str {
    if class == "heavyweapons" { "heavy" } else { class }
}

fn slots(class: &str) -> &'static [&'static str] {
    if class == "spy" { &["secondary", "melee", "building", "pda2"] } else { &["primary", "secondary", "melee"] }
}

impl Items {
    pub fn ask(cx: &mut Cx<Msg>) {
        cx.get("/api/tf2-loadout/catalog", |answer: Answer| {
            // Not `found`: an attribute's value is a number or a text, which the kit's reader does not take.
            let listed = answer.ok().then(|| serde_json::from_str::<Listed>(&answer.text).ok()).flatten();
            let items = listed.map(|listed| {
                let mut items = Items::default();
                let mut catalog = Catalog::new();
                let mut names = BTreeMap::new();
                for i in listed.items {
                    // Weapons alone: cosmetics are not drawn.
                    if i.ic.is_none() {
                        continue;
                    }
                    names.insert(i.id, i.n);
                    catalog.insert(i.id, CatalogItem { id: i.id, s: i.s, c: i.c, o: i.o, ic: i.ic, at: i.at });
                }
                (items.catalog, items.names) = (Arc::new(catalog), Arc::new(names));
                Box::new(items)
            });
            Msg::Items(items)
        });
    }

    /// What can be put in a class's slot, by name.
    fn fit(&self, class: &str, slot: &str) -> Vec<(i32, &str)> {
        let bit = CLASSES.iter().position(|(word, _)| *word == class).map_or(0, |at| 1u32 << at);
        let mut all: Vec<(i32, &str)> = self
            .catalog
            .values()
            .filter(|i| i.c & bit != 0 && i.o.get(catalog_word(class)).unwrap_or(&i.s) == slot)
            .filter_map(|i| Some((i.id, self.names.get(&i.id)?.as_str())))
            .collect();
        all.sort_by(|a, b| a.1.cmp(b.1).then(a.0.cmp(&b.0)));
        all.dedup_by(|a, b| a.1 == b.1);
        all
    }
}

impl Tf2 {
    pub(crate) fn pick(&mut self, pick: Pick, cx: &mut Cx<Msg>) {
        let loadout = self.choice.loadouts.entry(self.choice.class.clone()).or_default();
        match pick.item.parse() {
            Ok(id) => loadout.insert(pick.slot, id),
            Err(_) => loadout.remove(&pick.slot),
        };
        self.choice.keep(cx);
    }

    /// What the match's player is given.
    pub(crate) fn kit(&self) -> Kit {
        let by_class = self.choice.loadouts.iter().filter_map(|(class, loadout)| {
            let at = CLASS_NAMES.iter().position(|name| *name == catalog_word(class))?;
            Some((at as i32, loadout.clone()))
        });
        Kit { catalog: self.items.catalog.clone(), names: self.items.names.clone(), by_class: by_class.collect() }
    }

    pub(crate) fn loadout_view(&self) -> Html {
        let t = t();
        let class = self.choice.class.as_str();
        if self.items.catalog.is_empty() {
            return html! {};
        }
        let chosen = self.choice.loadouts.get(class);
        html! {
            section class="flex flex-col gap-2" data-key=(class) aria-labelledby="tf2-loadout" {
                h2 id="tf2-loadout" class="text-lg font-bold" { (t.s("loadout", "Loadout")) " · " (class_name(class)) }
                @for slot in slots(class) {
                    label class="flex items-center gap-2" {
                        span class="w-28" {
                            @match *slot {
                                "primary" => (t.s("rs_primary", "Primary")),
                                "secondary" => (t.s("rs_secondary", "Secondary")),
                                "melee" => (t.s("rs_melee", "Melee")),
                                "building" => (t.s("rs_sapper", "Sapper")),
                                _ => (t.s("rs_watch", "Watch")),
                            }
                        }
                        select class={ "min-h-11 min-w-0 flex-1 rounded border px-2 " (OFF) }
                            data-change=(act(&Msg::Pick(Pick { slot: (*slot).to_owned(), item: "$value".into() }))) {
                            option value="" { (t.s("rs_stock", "Stock")) }
                            @for (id, name) in self.items.fit(class, slot) {
                                option value=(id) selected[chosen.and_then(|c| c.get(*slot)) == Some(&id)] { (name) }
                            }
                        }
                    }
                }
            }
        }
    }
}
