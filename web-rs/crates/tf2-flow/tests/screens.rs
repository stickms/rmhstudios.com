//! The screens behind the main menu, and the presses on them (`compare/screens.ts`).

mod common;

use common::{at, compare, json, list, said, screen, text, usual};
use serde_json::{Value, json};
use tf2_flow::menus::{Screen, Shown, Step, Store, Tab, View, Worn, class_of};
use tf2_flow::others::Contracts;
use tf2_flow::players::{self, Player};
use tf2_loadout::catalog::{CatalogItem, Quality};

const NAMES: [&str; 9] = [
    "Zapper",
    "beret",
    "Xäxte",
    "Taunt: The 'Test'",
    "Ein sehr langer Name für einen Gegenstand",
    "Axe",
    "axe",
    "Hut-2",
    "\"q\"",
];
const KINDS: [&str; 5] = ["Shotgun", "Hat", "Wrench", "Taunt", "Krüge"];
const SLOTS: [&str; 10] =
    ["primary", "secondary", "melee", "building", "pda", "pda2", "head", "misc", "taunt", "action"];
const RARITIES: [&str; 6] = ["common", "uncommon", "rare", "mythical", "legendary", "ancient"];

fn items(count: usize, seed: usize) -> Vec<CatalogItem> {
    let item = |i: usize| {
        let k = (i * 31 + seed * 17) % 1009;
        let quality = match k % 13 {
            5 => "normal",
            7 => "unusual",
            8 => "strange",
            9 => "decorated",
            12 => "vintage",
            _ => "unique",
        };
        let rarity = (k % 6 == 1).then(|| RARITIES[k % 6]);
        serde_json::from_value(json!({
            "id": i * 3 + 1,
            "n": format!("{} {}", NAMES[k % 9], k % 50),
            "t": KINDS[k % 5],
            "q": quality,
            "s": SLOTS[(k >> 1) % 10],
            "c": if k.is_multiple_of(4) { 511 } else { k * 13 % 512 },
            "rt": rarity,
        }))
        .unwrap()
    };
    (0..count).map(item).collect()
}

fn plain(view: &View) -> Value {
    let kind = |kind: &str| json!({ "kind": kind });
    let mut out = match view {
        View::Items { help } => json!({ "kind": "items", "help": help }),
        View::Contracts(page) => json!({ "kind": "contracts", "screen": page }),
        View::Stats { tip } => json!({ "kind": "stats", "tip": tip }),
        View::Backpack { page, .. } => json!({ "kind": "backpack", "page": page }),
        View::Crafting { filter, recipe } => json!({ "kind": "crafting", "filter": filter, "recipe": recipe }),
        View::Armory { page, pick, .. } => json!({ "kind": "armory", "page": page, "pick": pick }),
        View::Trading => kind("trading"),
        View::Loadout { class, taunts } => json!({ "kind": "loadout", "cls": class, "taunts": taunts }),
        View::Quit => kind("quit"),
        View::Coach => kind("coach"),
        View::Replays => kind("replays"),
        View::Workshop => kind("workshop"),
        View::Dialog(which) => json!({ "kind": which }),
        View::Players(view) => json(view),
        View::Store(store) => json!({
            "kind": "store", "tab": format!("{:?}", store.tab).to_lowercase(), "sub": store.sub, "cls": store.class,
            "page": store.page, "cart": store.cart, "checkout": store.checkout,
        }),
    };
    if let Some((_, list)) = view.list() {
        out.as_object_mut().unwrap().extend(json(list).as_object().unwrap().clone());
    }
    out
}

#[test]
fn the_screens_are_the_typescripts() {
    compare("screens", |ask| {
        if ask["classes"].is_array() {
            return list(&ask["classes"])
                .iter()
                .map(|raw| json!(class_of(text(raw)).map_or(-1, |at| at as i64)))
                .collect();
        }
        if ask["opened"].is_null() {
            assert_eq!(View::open(text(&ask["command"])), None);
            return Value::Null;
        }
        let from = &ask["from"];
        let mut view = match text(&ask["opened"]) {
            "loadout" => View::Loadout { class: at(&from["cls"]), taunts: from["taunts"] == true },
            "stats" => View::Stats { tip: 0.0 },
            "trading" => View::Trading,
            command => View::open(command).unwrap(),
        };
        assert_eq!(plain(&view).to_string().replace("0.0", "0"), from.to_string());
        let items = items(at(&ask["size"]), at(&ask["seed"]));
        let mut did = Vec::new();
        for command in list(&ask["steps"]) {
            did.push(match view.step(text(command), &items) {
                None => json!("nothing"),
                Some(Step::Close) => json!("closes"),
                Some(Step::To(next)) => {
                    view = next;
                    plain(&view)
                }
            });
        }
        let worn: Vec<_> = list(&ask["worn"])
            .iter()
            .map(|slot| Worn {
                key: text(&slot["key"]),
                label: text(&slot["label"]),
                item: slot["item"].as_u64().map(|at| &items[at as usize]),
                quality: serde_json::from_value::<Option<Quality>>(slot["quality"].clone()).unwrap(),
            })
            .collect();
        let players = ask["players"].as_array().map(|all| {
            let number = |of: &Value| of.as_i64().unwrap() as i32;
            let player = |one: &Value| Player {
                name: text(&one["name"]).to_owned(),
                team: number(&one["team"]),
                score: number(&one["score"]),
                bot: one["bot"] == true,
                is_local: one["isLocal"] == true,
            };
            all.iter().map(player).collect::<Vec<_>>()
        });
        let shown = Screen {
            common: screen(ask),
            view: &view,
            items: &items,
            preset: at(&ask["preset"]),
            worn: &worn,
            players: players.as_deref(),
            in_game: ask["inGame"] == true,
        }
        .make();
        let icons = shown
            .as_ref()
            .map(|shown| shown.icons.iter().map(|icon| json!([icon.item.id, icon.rect])).collect::<Vec<_>>());
        json!({
            "did": did,
            "made": shown.as_ref().map(|shown| said(&shown.made)),
            "icons": icons,
            "field": shown.as_ref().and_then(|shown| shown.field),
        })
    });
}

fn show<'a>(view: &'a View, items: &'a [CatalogItem], worn: &'a [Worn<'a>]) -> Shown<'a> {
    Screen { common: usual(), view, items, preset: 0, worn, players: None, in_game: false }.make().unwrap()
}
fn commands(shown: &Shown) -> Vec<String> {
    shown.made.targets.iter().map(|target| target.command().to_owned()).collect()
}
fn walk(view: View, steps: &[&str], items: &[CatalogItem]) -> View {
    steps.iter().fold(view, |view, command| match view.step(command, items) {
        Some(Step::To(next)) => next,
        other => panic!("{command}: {other:?}"),
    })
}

/// Of the main menu's own buttons each opens a screen, and that has a way out.
#[test]
fn every_screen_has_a_way_out() {
    let items = items(60, 1);
    let open = [
        "open_charinfo",
        "open_charinfo_backpack",
        "open_charinfo_crafting",
        "open_charinfo_armory",
        "open_store",
        "questlog",
        "opensteamworkshopdialog",
        "openachievementsdialog",
        "openloadsingleplayercommentarydialog",
    ];
    let views = open.iter().map(|command| View::open(command).unwrap());
    for view in views.chain([View::Stats { tip: 0.0 }, View::Trading, View::Loadout { class: 2, taunts: false }]) {
        let ways = commands(&show(&view, &items, &[]));
        let is_out = |command: &String| {
            matches!(view.step(command, &items), Some(Step::Close | Step::To(View::Items { help: None })))
        };
        assert!(ways.iter().any(is_out), "{view:?}: {ways:?}");
    }
}

#[test]
fn the_cart_is_kept_on_the_way_back() {
    let items = items(60, 1);
    let view = walk(View::open("open_store").unwrap(), &["_buy 4", "viewcart"], &items);
    assert_eq!(view, View::Store(Store { cart: vec![4], checkout: true, ..Store::default() }));
    let view = walk(view, &["back", "_tab 2"], &items);
    assert_eq!(view, View::Store(Store { cart: vec![4], tab: Tab::Cosmetics, ..Store::default() }));
    assert_eq!(view.step("back", &items), Some(Step::Close));
}

#[test]
fn only_an_open_list_can_be_pressed() {
    let items = items(200, 1);
    let shop = walk(View::open("open_store").unwrap(), &["_tab 2"], &items);
    for (view, name) in [
        (View::open("open_charinfo_backpack").unwrap(), "sortbycombobox"),
        (View::open("open_charinfo_armory").unwrap(), "filtercombobox"),
        (shop, "sortfiltercombobox"),
    ] {
        let drop = ["_drop ", name].concat();
        assert!(commands(&show(&view, &items, &[])).contains(&drop), "{name}");
        let open = walk(view, &[&drop], &items);
        let lines = commands(&show(&open, &items, &[]));
        assert!(
            lines.len() > 3 && lines.iter().all(|line| line.starts_with(&["_pick ", name, " "].concat())),
            "{name}"
        );
    }
}

#[test]
fn a_slot_is_named_by_what_is_in_it() {
    let items = items(9, 1);
    let slot = |key, label, item| Worn { key, label, item, quality: None };
    let worn = [
        slot("primary", "Primary", items.first()),
        slot("cosmetic1", "Cosmetic 1", None),
        slot("taunt1", "Taunt 1", None),
    ];
    let labels = |taunts| -> Vec<String> {
        let view = View::Loadout { class: 2, taunts };
        let made = show(&view, &items, &worn).made;
        let slots = made.targets.into_iter().filter(|target| target.command().starts_with("_slot"));
        slots.map(|target| target.label).collect()
    };
    assert_eq!(labels(false), [["Primary: ", &items[0].name].concat(), "Cosmetic 1".into()]);
    assert_eq!(labels(true), ["Taunt 1"]);
}

/// What another page sends, or a file has written, must not stop this one.
#[test]
fn odd_numbers_end_well() {
    let items = items(30, 3);
    let far = usize::MAX;
    let views = [
        View::Backpack { page: far, list: Default::default() },
        View::Armory { page: far, pick: far, list: Default::default() },
        View::Crafting { filter: far, recipe: far },
        View::Loadout { class: far, taunts: true },
        View::Stats { tip: f64::NAN },
        View::Items { help: Some(far) },
        View::Contracts(Contracts::Map),
        View::Players(players::View::Mute { pick: far, muted: vec![far] }),
        View::Players(players::View::Report { pick: far, reason: far, drop: true }),
        View::Players(players::View::Vote { issue: far, pick: Some(far), reason: far, drop: true }),
        View::Store(Store { sub: far, class: far, page: far, ..Store::default() }),
        View::Store(Store { tab: Tab::Weapons, sub: far, class: far, page: far, ..Store::default() }),
    ];
    for view in views {
        show(&view, &items, &[Worn { key: "taunt99999999999999999999", label: "", item: None, quality: None }]);
        for command in
            ["nextpage", "nextpageskip", "_cell 99999999999999999999999", "goto_page_é", "_tab -1", "_remove 1e9"]
        {
            let _ = view.step(command, &items);
        }
    }
}
