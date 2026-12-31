//! The catalog, the rules, what is worn and what is kept, against the TypeScript (`compare/rules.ts`).

mod common;

use common::{compare, json, near, read};
use kit::json::write;
use serde_json::{Value, json as value};
use tf2_loadout::assistant::{self, Wish};
use tf2_loadout::bodygroups;
use tf2_loadout::catalog::{Held, Index, ItemSlot, Quality, Rarity, TfClass, synced_icon_url};
use tf2_loadout::drafts::{DRAFTS_KEY, Drafts, LAST_CLASS_KEY, PRESETS_KEY, Presets};
use tf2_loadout::killstreak;
use tf2_loadout::loadout::{COSMETIC_SLOTS, LoadoutSlots, MAX_SEED, Placement, cosmetic_keys};
use tf2_loadout::models::{self, AnimIndex, MaterialExtras, ModelIds, Team};
use tf2_loadout::prefetch::{Prefetch, may_prefetch};
use tf2_loadout::rules::{self, Warning};
use tf2_loadout::worn::{self, InTaunt};

fn place(p: Placement) -> Value {
    [p.x, p.y, p.z, p.s].into_iter().map(near).collect()
}

fn dress(ask: &Value, tint: Option<&str>) -> Value {
    let extras: Vec<MaterialExtras> = read(&ask["extras"]);
    let ready: Vec<usize> = serde_json::from_value(ask["ready"].clone()).unwrap();
    let maps: Vec<bool> = serde_json::from_value(ask["maps"].clone()).unwrap();
    let team = if ask["blu"] == true { Team::Blu } else { Team::Red };
    let looks: Vec<Value> = extras
        .iter()
        .map(|extras| {
            let look = extras.dress(team, tint, |at| ready.contains(&at));
            let all = |parts: [f64; 3]| -> Value { parts.into_iter().map(near).collect() };
            let paint = look.paint.map(|paint| value!([all(paint.color), near(paint.replace), paint.masked]));
            let seen = extras.seen(ask["festive"] == true);
            value!([look.map, look.emissive, all(look.color.unwrap_or([1.0; 3])), paint, seen])
        })
        .collect();
    let war = models::war_paint_material(extras.iter().zip(maps));
    value!([models::team_textures(&extras), looks, war])
}

fn answer(ask: &Value) -> Value {
    let text = |name: &str| ask[name].as_str();
    let index = Index::new(read(&ask["catalog"]));
    let slots: LoadoutSlots = read(&ask["slots"]);
    let class = |name: &str| TfClass::named(text(name).unwrap()).unwrap();
    let (cls, other, key) = (class("cls"), class("other"), text("key").unwrap());
    let number = |name: &str| ask[name].as_i64().unwrap();
    let id = number("item") as i32;
    let item = index.item(id).unwrap();
    let ids = ModelIds::new(serde_json::from_value(ask["models"].clone()).unwrap());
    let all_ids =
        |items: Vec<&tf2_loadout::catalog::CatalogItem>| -> Vec<i32> { items.iter().map(|it| it.id).collect() };
    let rows = |slots: &LoadoutSlots| json(&slots.0);

    let keeps = text("keeps").map(|held| Held::named(held).map_or(InTaunt::Away, InTaunt::Keeps));
    let known: Vec<String> = serde_json::from_value(ask["known"].clone()).unwrap();
    let on = worn::worn(&index, &slots, &known, text("held").and_then(Held::named), keeps);
    let (equipped, removed) = rules::equip(&index, &slots, key, item, false);
    let clashes = rules::clashes(&index, &slots, key);
    let sample = worn::sample(&index, cls, |id| ids.has(&id.to_string()));
    let anims: AnimIndex = read(&ask["anims"]);
    let picked = text("picked");
    let message = text("message").unwrap();
    let suggested = assistant::suggest(&index, cls, message, &slots);
    let wishes: Vec<Wish> = ask["wishes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|wish| {
            let number = |name: &str| wish[name].as_i64().map(|n| n as i32);
            let slot = wish["slot"].as_str().map(str::to_owned);
            Wish { slot, item: number("item"), paint: number("paint"), effect: number("effect") }
        })
        .collect();
    let (actions, dropped) = assistant::check(&index, cls, &wishes, &slots);

    let mut drafts = Drafts::read(text("had"));
    let had = drafts.get(cls).is_some();
    drafts.set(cls, &slots);
    drafts.set(other, &equipped);
    // Written and read again, as a page that is opened anew does.
    let drafts = Drafts::read(Some(&drafts.text()));
    let mut presets = Presets::read(None);
    let mut kept = vec![json(had), json(drafts.get(cls).is_some())];
    kept.extend([rows(&drafts.get(cls).unwrap()), rows(&drafts.get(other).unwrap())]);
    let mut switch = |cls: TfClass, to: &str, now: &LoadoutSlots| {
        let next = presets.switch(cls, number(to) as usize, now).unwrap_or_default();
        presets = Presets::read(Some(&presets.text()));
        (rows(&next), json(presets.on(cls)))
    };
    kept.push(switch(cls, "first", &slots).0);
    kept.push(switch(other, "second", &equipped).0);
    // Asked again with nothing changed.
    kept.push(switch(cls, if cls == other { "second" } else { "first" }, &slots).1);
    let last = switch(cls, "second", &equipped);
    kept.extend([last.0, last.1]);
    let mut texts: Vec<Value> = vec![serde_json::from_str(&drafts.text()).unwrap()];
    if presets.text() != "{}" {
        texts.push(serde_json::from_str(&presets.text()).unwrap());
    }

    let p = &ask["place"];
    let part = |name: &str| p[name].as_f64();
    let fx = tf2_loadout::loadout::EffectPlacement { x: part("x"), y: part("y"), z: part("z"), s: part("s") };
    let fx = Placement::of(Some(&fx));

    value!({
        "class": {
            "stock": rows(&rules::stock(&index, cls)),
            "weapons": index.weapon_slots(cls),
            "items": all_ids(index.items_for(cls, key).collect()),
            "sample": [rows(&sample.slots), sample.cosmetics, sample.backpack],
            "variant": bodygroups::class_variant(cls),
        },
        "items": index.catalog.items.iter().map(|it| value!([
            [it.icon_url(), it.model_id(), it.slot_for(cls), it.tier_name(), it.quality.accent()],
            index.effects_for(it, cls).map(|effect| effect.id).collect::<Vec<_>>(),
            json([None, Some(0), Some(1), Some(7)].map(|style| bodygroups::of(it, style))),
            clashes(it),
            ids.pick(it.id, Some(cls), Some(1)),
            ids.pick(it.id, None, Some(2)),
            ids.pick(it.id, Some(cls), Some(0)),
        ])).collect::<Vec<_>>(),
        "slots": {
            "warnings": rules::warnings(&index, cls, &slots).into_iter().map(|warning| match warning {
                Warning::TooMany(count) => value!(["many", count]),
                Warning::Overlap(a, b) => value!(["over", a, b]),
                Warning::Twice(id) => value!(["twice", id]),
                Warning::WrongClass(id) => value!(["class", id]),
            }).collect::<Vec<_>>(),
            "problem": rules::problem(&index, cls, &slots),
            "supported": rows(&rules::supported(&index, &slots).unwrap_or_else(|| slots.clone())),
            "keys": cosmetic_keys(&slots, COSMETIC_SLOTS),
            "equip": [rows(&equipped), json(all_ids(removed))],
            "taunt": [
                json(worn::taunt(&slots).map(|entry| entry.item)),
                match worn::taunt_weapon(&index, id) {
                    InTaunt::Away => json("none"),
                    InTaunt::Keeps(held) => json(held),
                },
                json(worn::taunt_effect(&index, &slots).map(|effect| effect.id)),
            ],
            "groups": bodygroups::merge(on.iter().filter_map(|worn| worn.bodygroups.as_ref())),
            "worn": on.iter().map(|w| {
                let paint = w.paint.as_ref().map(|p| value!({ "script": p.script, "wear": p.wear, "seed": p.seed }));
                let effect = w.effect.as_ref().map(|fx| value!([fx.id, fx.suffix, place(fx.placement)]));
                value!([w.key, w.item, w.stance, w.style, w.bodygroups, w.tint, paint, w.festive, effect])
            }).collect::<Vec<_>>(),
        },
        "assistant": {
            "words": assistant::words(message),
            "wishes": { "actions": actions, "dropped": dropped },
            "suggested": suggested,
            "applied": rows(&assistant::apply(&index, &slots, &suggested)),
        },
        "models": [
            json(ids.class(cls)),
            json(anims.taunt(id, cls)),
            json(anims.of(cls)),
            json(models::clip_label(picked.unwrap_or(""))),
            json(anims.playing(cls, picked, Some(id), on.iter().find_map(|worn| worn.stance))),
        ],
        "dress": dress(ask, text("tint")),
        "drafts": kept,
        "texts": texts,
        "fx": [json(fx.compact()), place(fx)],
        "constants": (ask["constants"] == true).then(|| constants(ask["alpha"].as_f64().unwrap())),
    })
}

fn constants(alpha: f64) -> Value {
    use Rarity::{Ancient, Common, Legendary, Mythical, Rare, Uncommon};
    let color = |id: i32, team: i32| {
        killstreak::sheen_color(id, Team::of(team)).map(|rgb| rgb.into_iter().map(near).collect::<Value>())
    };
    let slots = "primary secondary melee building pda pda2 head misc taunt action";
    value!([
        json([Common, Uncommon, Rare, Mythical, Legendary, Ancient].map(|r| [r.color(alpha), r.background()])),
        json([0, 1, 4, 7, 8].map(|id| [2, 3].map(|team| color(id, team)))),
        json([2001, 2002, 2008].map(|id| [4, 5, 9, 10].map(|kills| killstreak::killstreaker_system(id, kills)))),
        killstreak::killstreaker_systems().collect::<Vec<_>>(),
        [models::model_url("5"), models::anim_url(TfClass::Spy, "x"), synced_icon_url(5)],
        [
            MAX_SEED as usize,
            assistant::MAX_MESSAGE,
            assistant::MAX_HISTORY,
            assistant::MAX_HISTORY_TEXT,
            Quality::Decorated as usize + 1,
        ],
        slots.split(' ').map(|slot| Held::named(slot).is_some()).collect::<Vec<_>>(),
    ])
}

#[test]
fn as_the_typescript() {
    compare("rules", answer);
}

#[test]
fn drafts_of_others_are_left_as_they_are() {
    let text = r#"{"spy":{"melee":{"item":4,"later":[1]}},"civilian":{"x":"y"},
        "scout":{"primary":{"item":"13"},"melee":{"item":0}}}"#;
    let mut drafts = Drafts::read(Some(text));
    assert_eq!(drafts.get(TfClass::Heavy), None);
    // One slot that cannot be read is empty, and the rest of the class is there.
    let scout = drafts.get(TfClass::Scout).unwrap();
    assert_eq!(write(&scout).unwrap(), r#"{"melee":{"item":0}}"#);
    drafts.set(TfClass::Scout, &LoadoutSlots::default());
    assert_eq!(drafts.get(TfClass::Scout), Some(LoadoutSlots::default()));
    let kept = r#"{"spy":{"melee":{"item":4,"later":[1]}},"civilian":{"x":"y"},"scout":{}}"#;
    assert_eq!(drafts.text(), kept);
    assert_eq!(
        [LAST_CLASS_KEY, DRAFTS_KEY, PRESETS_KEY],
        ["rmh-tf2-loadout-class", "rmh-tf2-loadout-drafts", "rmh-tf2-loadout-presets"]
    );
}

#[test]
fn only_the_latest_wishes_are_fetched() {
    let mut fetch = Prefetch::default();
    fetch.ask(["a", "b", "a"].map(str::to_owned));
    assert_eq!([fetch.take(), fetch.take(), fetch.take()], [Some("a".into()), Some("b".into()), None]);
    fetch.ask((0..8).map(|i| i.to_string()));
    fetch.done("a", true);
    assert_eq!(fetch.take().as_deref(), Some("2"));
    fetch.done("b", false);
    // One that came is not asked for again; one that did not, or was dropped, is.
    fetch.ask(["a", "b", "0"].map(str::to_owned));
    let mut left = Vec::new();
    while let Some(url) = fetch.take() {
        fetch.done(&url, true);
        left.push(url);
    }
    assert_eq!(left, ["4", "5", "6", "7", "b", "0"]);
    assert!(may_prefetch(false, false, "4g") && may_prefetch(false, false, ""));
    assert!(!may_prefetch(true, false, "") && !may_prefetch(false, true, "") && !may_prefetch(false, false, "slow-2g"));
}

#[test]
fn a_group_nothing_picks_shows_its_first_version() {
    let hat = tf2_loadout::catalog::Bodygroups::from_iter([("hat".to_owned(), 1)]);
    let shown =
        [("hat", 0), ("hat", 1), ("headphones", 0)].map(|(group, version)| bodygroups::shows(&hat, group, version));
    assert_eq!(shown, [false, true, true]);
    assert!(ItemSlot::Head.cosmetic());
}
