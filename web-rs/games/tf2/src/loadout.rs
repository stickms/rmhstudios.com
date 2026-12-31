//! What a class carries, from the loadout builder's catalog (`/api/tf2-loadout/catalog`, `client/item-catalog.ts`):
//! a weapon for each slot in place of the stock one, and what is worn, with its paint. A choice follows the builder's
//! rules (`tf2_loadout::rules`), which the host checks again.

use crate::menu::{OFF, class_name};
use crate::{Msg, Tf2, t};
use kit::{Answer, Cx, Html, act, html};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tf2_loadout::catalog::TfClass;
use tf2_loadout::loadout::{COSMETIC_SLOTS, LoadoutEntry, LoadoutSlots, accepts, cosmetic_key};
use tf2_loadout::rules;
use tf2_play::loadout::{Goods, Kit};

#[derive(Default)]
pub struct Items {
    goods: Option<Arc<Goods>>,
}

#[derive(Serialize, Deserialize)]
pub struct Pick {
    pub slot: String,
    /// Empty for the stock item, or for no paint.
    pub item: String,
    /// `item` is a paint's id, for what is in the slot.
    #[serde(default)]
    pub paint: bool,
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
        let fits = goods.index.catalog.items.iter().filter(|i| i.slot_for(class).is_some_and(|at| accepts(slot, at)));
        let mut all: Vec<(i32, &str)> = fits.map(|i| (i.id, i.name.as_str())).collect();
        all.sort_by(|a, b| a.1.cmp(b.1).then(a.0.cmp(&b.0)));
        all.dedup_by(|a, b| a.1 == b.1);
        all
    }
}

impl Tf2 {
    /// What is chosen for a class, as the game takes it: without what its items do not take.
    fn chosen(&self, class: &str) -> LoadoutSlots {
        let paints = self.choice.paints.get(class);
        let entry = |(slot, item): (&String, &i32)| {
            let paint = paints.and_then(|paints| paints.get(slot)).copied();
            (slot.clone(), LoadoutEntry { paint, ..LoadoutEntry::plain(*item) })
        };
        let slots: LoadoutSlots = self.choice.loadouts.get(class).into_iter().flatten().map(entry).collect();
        let supported = self.items.goods.as_ref().and_then(|goods| rules::supported(&goods.index, &slots));
        supported.unwrap_or(slots)
    }

    pub(crate) fn pick(&mut self, pick: Pick, cx: &mut Cx<Msg>) {
        let class = self.choice.class.clone();
        let id: Option<i32> = pick.item.parse().ok();
        if pick.paint {
            let paints = self.choice.paints.entry(class).or_default();
            match id {
                Some(id) => paints.insert(pick.slot, id),
                None => paints.remove(&pick.slot),
            };
            return self.choice.keep(cx);
        }
        // What cannot be worn with the new item comes off.
        let mut off = Vec::new();
        if let (Some(goods), Some(id)) = (&self.items.goods, id)
            && let Some(item) = goods.index.item(id)
        {
            let had = self.chosen(&class);
            let (next, _) = rules::equip(&goods.index, &had, &pick.slot, item, false);
            off.extend(had.iter().filter(|(key, _)| next.get(key).is_none()).map(|(key, _)| key.clone()));
        }
        let loadout = self.choice.loadouts.entry(class.clone()).or_default();
        let paints = self.choice.paints.entry(class).or_default();
        for key in off {
            loadout.remove(&key);
            paints.remove(&key);
        }
        if loadout.get(&pick.slot) != id.as_ref() {
            paints.remove(&pick.slot);
        }
        match id {
            Some(id) => loadout.insert(pick.slot, id),
            None => loadout.remove(&pick.slot),
        };
        self.choice.keep(cx);
    }

    /// What the match's player is given.
    pub(crate) fn kit(&self) -> Kit {
        let by_class =
            self.choice.loadouts.keys().filter_map(|class| Some((TfClass::named(class)?, self.chosen(class))));
        Kit { goods: self.items.goods.clone(), by_class: by_class.collect() }
    }

    /// The paint of what is in a slot, when it takes one.
    fn paint_view(&self, class: &str, slot: &str) -> Html {
        let t = t();
        let chosen = self.choice.loadouts.get(class).and_then(|loadout| loadout.get(slot));
        let Some(goods) = &self.items.goods else { return html! {} };
        if !chosen.and_then(|id| goods.index.item(*id)).is_some_and(|item| item.paintable) {
            return html! {};
        }
        let paint = self.choice.paints.get(class).and_then(|paints| paints.get(slot));
        html! {
            label class="flex items-center gap-2" data-key={ "paint-" (slot) } {
                span class="w-28" { (t.s("rs_paint", "Paint")) }
                select class={ "min-h-11 min-w-0 flex-1 rounded border px-2 " (OFF) }
                    data-change=(act(&Msg::Pick(Pick { slot: slot.to_owned(), item: "$value".into(), paint: true }))) {
                    option value="" { (t.s("ch_none", "None")) }
                    @for had in &goods.index.catalog.paints {
                        option value=(had.id) selected[paint == Some(&had.id)] { (had.name) }
                    }
                }
            }
        }
    }

    /// A slot's list, with the stock item or nothing first.
    fn slot_view(&self, class: &str, slot: &str, label: &str, usual: &str, all: &[(i32, &str)]) -> Html {
        let chosen = self.choice.loadouts.get(class).and_then(|loadout| loadout.get(slot));
        html! {
            label class="flex items-center gap-2" data-key=(slot) {
                span class="w-28" { (label) }
                select class={ "min-h-11 min-w-0 flex-1 rounded border px-2 " (OFF) }
                    data-change=(act(&Msg::Pick(Pick { slot: slot.to_owned(), item: "$value".into(), paint: false }))) {
                    option value="" { (usual) }
                    @for (id, name) in all {
                        option value=(id) selected[chosen == Some(id)] { (name) }
                    }
                }
            }
            (self.paint_view(class, slot))
        }
    }

    pub(crate) fn loadout_view(&self) -> Html {
        let t = t();
        let class = self.choice.class.as_str();
        let Some(kind) = TfClass::named(class).filter(|_| self.items.goods.is_some()) else { return html! {} };
        html! {
            section class="flex flex-col gap-2" data-key=(class) aria-labelledby="tf2-loadout" {
                h2 id="tf2-loadout" class="text-lg font-bold" { (t.s("loadout", "Loadout")) " · " (class_name(class)) }
                @for slot in slots(class) {
                    @let label = match *slot {
                        "primary" => t.s("rs_primary", "Primary"),
                        "secondary" => t.s("rs_secondary", "Secondary"),
                        "melee" => t.s("rs_melee", "Melee"),
                        "building" => t.s("rs_sapper", "Sapper"),
                        _ => t.s("rs_watch", "Watch"),
                    };
                    (self.slot_view(class, slot, label, t.s("rs_stock", "Stock"), &self.items.fit(kind, slot)))
                }
                // The lists are long, and nobody sees them under a match, whose frames draw this page too.
                @if !self.shell.playing() {
                    @let worn = self.items.fit(kind, &cosmetic_key(1));
                    @for number in 1..=COSMETIC_SLOTS {
                        @let label = t.with("rs_cosmetic_n", "Cosmetic {{n}}", &[("n", &number)]);
                        (self.slot_view(class, &cosmetic_key(number), &label, t.s("ch_none", "None"), &worn))
                    }
                }
            }
        }
    }
}
