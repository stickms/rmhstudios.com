//! What a class carries, from the loadout builder's catalog (`/api/tf2-loadout/catalog`, `client/item-catalog.ts`):
//! a weapon for each slot in place of the stock one.

use crate::menu::{OFF, class_name};
use crate::{Msg, Tf2, t};
use kit::{Answer, Cx, Html, act, html};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tf2_loadout::catalog::TfClass;
use tf2_loadout::loadout::LoadoutEntry;
use tf2_play::loadout::{Goods, Kit};

#[derive(Default)]
pub struct Items {
    goods: Option<Arc<Goods>>,
}

#[derive(Serialize, Deserialize)]
pub struct Pick {
    pub slot: String,
    /// Empty for the stock item.
    pub item: String,
}

fn slots(class: &str) -> &'static [&'static str] {
    if class == "spy" { &["secondary", "melee", "building", "pda2"] } else { &["primary", "secondary", "melee"] }
}

impl Items {
    pub fn ask(cx: &mut Cx<Msg>) {
        cx.get("/api/tf2-loadout/models", |answer: Answer| {
            Msg::Models(if answer.ok() { answer.text } else { String::new() })
        });
    }
    /// The names of the models are here, or are not to be had.
    pub fn ask_catalog(models: String, cx: &mut Cx<Msg>) {
        cx.get("/api/tf2-loadout/catalog", move |answer: Answer| {
            let goods = answer.ok().then(|| Goods::read(&answer.text, &models)).flatten();
            Msg::Items(goods.map(|goods| Box::new(Items { goods: Some(Arc::new(goods)) })))
        });
    }

    /// What can be put in a class's slot, by name.
    fn fit(&self, class: TfClass, slot: &str) -> Vec<(i32, &str)> {
        let Some(goods) = &self.goods else { return Vec::new() };
        let fits = goods.index.catalog.items.iter().filter(|i| i.slot_for(class).is_some_and(|at| at.word() == slot));
        let mut all: Vec<(i32, &str)> = fits.map(|i| (i.id, i.name.as_str())).collect();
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
            let slots = loadout.iter().map(|(slot, item)| (slot.clone(), LoadoutEntry::plain(*item)));
            Some((TfClass::named(class)?, slots.collect()))
        });
        Kit { goods: self.items.goods.clone(), by_class: by_class.collect() }
    }

    pub(crate) fn loadout_view(&self) -> Html {
        let t = t();
        let class = self.choice.class.as_str();
        let Some(kind) = TfClass::named(class).filter(|_| self.items.goods.is_some()) else { return html! {} };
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
                            @for (id, name) in self.items.fit(kind, slot) {
                                option value=(id) selected[chosen.and_then(|c| c.get(*slot)) == Some(&id)] { (name) }
                            }
                        }
                    }
                }
            }
        }
    }
}
