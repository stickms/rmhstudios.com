//! What players carry and wear besides stock (`sim/items/loadout.ts` and `sim/items/command.ts`): the loadout builder's
//! catalog as the match, the picture and the HUD read it, and the check of a loadout that a player sends. Every host
//! checks, its own player's too, and refuses what a saved loadout may not have and what the game would not do.

use crate::client::Tf2Client;
use serde::Deserialize;
use source_sim::events::{LoadoutEvent, Recipients, SimEvent};
use source_sim::game::data::{UNLOCK_WEAPON_SCRIPTS, WEAPON_SCRIPTS};
use source_sim::game::items::public::PublicItem;
use source_sim::game::items::schema::{Catalog, CatalogItem, Loadout, weapon_for_item};
use source_sim::game::rules::{GR_STATE_TEAM_WIN, LIFE_ALIVE};
use source_sim::game::world::World;
use std::borrow::Cow;
use std::sync::Arc;
use tf2_client::hud::Items;
use tf2_client::hud::source::{Held, Stock, Worn};
use tf2_loadout::catalog::{Index, TfClass};
use tf2_loadout::loadout::{LoadoutEntry, LoadoutSlots};
use tf2_loadout::models::ModelIds;
use tf2_loadout::rules;
use tf2_net::control::Command;

/// The items there are.
pub struct Goods {
    pub index: Arc<Index>,
    /// The simulation's.
    pub items: Arc<Catalog>,
    /// The names of the models there are.
    pub models: ModelIds,
}

impl Goods {
    /// From the texts of `/api/tf2-loadout/catalog` and `/api/tf2-loadout/models`. Without the second nothing but stock
    /// has a look of its own.
    pub fn read(catalog: &str, models: &str) -> Option<Self> {
        #[derive(Deserialize)]
        struct Listed {
            items: Vec<CatalogItem>,
        }
        let index = Index::new(serde_json::from_str(catalog).ok()?);
        let listed: Listed = serde_json::from_str(catalog).ok()?;
        let items = Arc::new(listed.items.into_iter().map(|item| (item.id, item)).collect());
        Some(Self { index: Arc::new(index), items, models: serde_json::from_str(models).unwrap_or_default() })
    }
}

/// What this page's player brings.
#[derive(Clone, Default)]
pub struct Kit {
    pub goods: Option<Arc<Goods>>,
    pub by_class: Vec<(TfClass, LoadoutSlots)>,
}

impl Kit {
    pub fn items(&self) -> Arc<Catalog> {
        self.goods.as_ref().map(|goods| goods.items.clone()).unwrap_or_default()
    }
}

/// What the HUD knows of items: the stock ones, and the catalog's.
impl Items for Kit {
    fn held(&self, defindex: i32, class: i32) -> Option<Held> {
        Stock.held(defindex, class).or_else(|| {
            let (stats, attributes) = weapon_for_item(&self.goods.as_ref()?.items, defindex, class)?;
            let script =
                WEAPON_SCRIPTS.get(&stats.classname).or_else(|| UNLOCK_WEAPON_SCRIPTS.get(&stats.classname))?;
            Some(Held { script, max_clip: stats.max_clip, attributes: Cow::Owned(attributes) })
        })
    }
    fn name(&self, defindex: i32) -> Option<Cow<'_, str>> {
        self.goods.as_ref()?.index.item(defindex).map(|item| Cow::Borrowed(item.name.as_str()))
    }
    fn worn(&self, _: &str, _: i32) -> Vec<Worn> {
        Vec::new()
    }
    fn primary(&self, _: &str) -> Option<i32> {
        None
    }
}

/// A class by the game's number.
pub fn class_of(number: i32) -> Option<TfClass> {
    let name = source_sim::constants::CLASS_NAMES.get(usize::try_from(number).ok()?)?;
    TfClass::named(name)
}
fn number_of(class: TfClass) -> i32 {
    let at = source_sim::constants::CLASS_NAMES.iter().position(|name| *name == class.word());
    at.map_or(0, |at| at as i32)
}

fn public(entry: &LoadoutEntry) -> PublicItem {
    let painted = entry.kit.is_some() || entry.wear.is_some() || entry.seed.is_some();
    PublicItem {
        item: entry.item,
        worn: false,
        style: entry.style,
        paint: entry.paint,
        effect: entry.effect,
        festive: entry.festive == Some(true),
        kit: painted.then(|| (entry.kit.unwrap_or(0), entry.wear.unwrap_or(1), entry.seed.unwrap_or(0))),
        sheen: entry.sheen,
        streaker: entry.streaker,
    }
}

/// `checkGameLoadout`: the loadout as the match takes it, or why not. Taunts are dropped, and where an effect was moved
/// to; the cosmetics are numbered anew from 1.
pub fn check(goods: Option<&Goods>, class: TfClass, slots: &LoadoutSlots) -> Result<Loadout, &'static str> {
    let index = &goods.ok_or("no-catalog")?.index;
    let kept = slots.iter().filter(|(key, _)| !key.starts_with("taunt"));
    let clean: LoadoutSlots = kept.map(|(key, entry)| (key.clone(), LoadoutEntry { fx: None, ..*entry })).collect();
    if rules::problem(index, class, &clean).is_some() {
        return Err("invalid");
    }
    if !rules::warnings(index, class, &clean).is_empty() {
        return Err("rules");
    }
    let mut out = Loadout::new();
    let mut cosmetics = Vec::new();
    for (key, entry) in clean.iter() {
        match key.strip_prefix("cosmetic") {
            Some(number) => cosmetics.push((number.parse::<u32>().unwrap_or(0), public(entry))),
            None => _ = out.insert(key.clone(), public(entry)),
        }
    }
    cosmetics.sort_by_key(|(number, _)| *number);
    for (at, (_, item)) in cosmetics.into_iter().enumerate() {
        out.insert(format!("cosmetic{}", at + 1), item);
    }
    Ok(out)
}

/// CheckInstantLoadoutRespawn: whether a new loadout may go on right now.
fn may_change_now(world: &World, id: i32) -> bool {
    let (Some(p), Some(rules)) = (world.tf_player(id), world.rules()) else { return false };
    let lost = rules.state == GR_STATE_TEAM_WIN && world.entity(id).is_none_or(|e| rules.winning_team != e.team);
    p.life_state == LIFE_ALIVE && p.own_respawn_room_count > 0 && !rules.in_stalemate() && !lost
}

/// `applyLoadoutCommand`: put on at once in the player's own respawn room, else with the next life. The player is told.
pub fn apply(world: &mut World, goods: Option<&Goods>, id: i32, class: TfClass, slots: &LoadoutSlots) {
    let number = number_of(class);
    let (status, reason) = match check(goods, class, slots) {
        Err(why) => ("refused", Some(why.to_owned())),
        Ok(loadout) => {
            let Some(p) = world.tf_player_mut(id) else { return };
            p.set_class_loadout(number, Some(loadout));
            if number == p.player_class && may_change_now(world, id) {
                world.with_rules(|world, rules| rules.respawn_now(world, id, true));
                ("applied", None)
            } else {
                ("pending", None)
            }
        }
    };
    let recipients = Recipients { to: Some(id), ..Recipients::default() };
    world.events.push(SimEvent::Loadout(LoadoutEvent { recipients, player: id, class: number, status, reason }));
}

impl Tf2Client {
    pub fn with_kit(mut self, kit: Kit) -> Self {
        self.kit = kit;
        self
    }

    /// To the match, before the class is chosen: they are worn from the first life.
    pub(crate) fn send_loadouts(&mut self, now: f64) {
        for (class, slots) in self.kit.by_class.clone() {
            self.ask(Command::Loadout { class: class.word(), slots }, now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn goods() -> Goods {
        let item = |id: i32, slot: &str, classes: i32, more: &str| {
            format!(r#"{{"id":{id},"n":"Item {id}","t":"","q":"unique","s":"{slot}","c":{classes}{more}}}"#)
        };
        let items = [
            item(1001, "primary", 2, r#","ic":"tf_weapon_rocketlauncher","wk":"rocket""#),
            item(1002, "head", 511, r#","p":1,"r":["hat"]"#),
            item(1003, "head", 511, r#","r":["hat"]"#),
            item(1004, "misc", 511, ""),
            item(1005, "misc", 511, ""),
            item(1006, "misc", 511, ""),
            item(1007, "taunt", 511, ""),
        ];
        let text = format!(
            r##"{{"source":{{"label":"","hash":"","builtAt":"","hasIcons":false}},"items":[{}],
            "paints":[{{"id":5,"n":"A","rgb":"#ff0000","rgb2":"#0000ff"}}],
            "effects":[{{"id":13,"n":"B","category":"cosmetic"}}],"kits":[],"conflicts":{{}}}}"##,
            items.join(",")
        );
        Goods::read(&text, r#"{"ids":["1001","1002"]}"#).expect("a catalog")
    }

    #[test]
    fn a_loadout_that_the_game_would_not_have_is_refused() {
        let goods = goods();
        let ask = |class, slots: &[(&str, LoadoutEntry)]| {
            let slots = slots.iter().map(|(key, entry)| ((*key).to_owned(), *entry)).collect();
            check(Some(&goods), class, &slots)
        };
        let plain = LoadoutEntry::plain;
        let soldier = TfClass::Soldier;
        assert_eq!(check(None, soldier, &LoadoutSlots::default()), Err("no-catalog"));
        for (slots, why) in [
            (vec![("primary", plain(9999))], "invalid"),
            (vec![("secondary", plain(1001))], "invalid"),
            (vec![("hat", plain(1002))], "invalid"),
            (vec![("cosmetic1", LoadoutEntry { paint: Some(5), ..plain(1003) })], "invalid"),
            (vec![("cosmetic1", LoadoutEntry { paint: Some(6), ..plain(1002) })], "invalid"),
            (vec![("cosmetic1", LoadoutEntry { sheen: Some(1), ..plain(1002) })], "invalid"),
            (vec![("cosmetic1", plain(1002)), ("cosmetic2", plain(1003))], "rules"),
            (vec![("cosmetic1", plain(1004)), ("cosmetic2", plain(1004))], "rules"),
            (
                vec![
                    ("cosmetic1", plain(1002)),
                    ("cosmetic2", plain(1004)),
                    ("cosmetic3", plain(1005)),
                    ("cosmetic4", plain(1006)),
                ],
                "rules",
            ),
        ] {
            assert_eq!(ask(soldier, &slots), Err(why), "{slots:?}");
        }
        assert_eq!(ask(TfClass::Scout, &[("primary", plain(1001))]), Err("invalid"));

        let hat = LoadoutEntry { paint: Some(5), effect: Some(13), ..plain(1002) };
        let good = ask(soldier, &[("cosmetic7", hat), ("taunt1", plain(9999)), ("cosmetic2", plain(1004))]);
        let good = good.expect("a loadout");
        assert_eq!(good.len(), 2);
        assert_eq!(good["cosmetic1"].item, 1004);
        assert_eq!(good["cosmetic2"].encode('C'), "C1002p5e13");
    }
}
