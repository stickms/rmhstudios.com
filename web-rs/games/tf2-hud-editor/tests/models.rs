//! Classes and items in the panels made for them.

mod common;

use common::{bring, device, editor};
use kit::headless::Stage;
use serde_json::{Value, json};
use tf2_hud::scene::{Shows, shows};
use tf2_hud_editor::{Editor, Msg, toolbar};
use tf2_loadout::catalog::CATALOG_URL;
use tf2_loadout::models::{MODELS_URL, anims_url};

fn tool(stage: &mut Stage<Editor>, msg: toolbar::Msg) {
    stage.send(Msg::Toolbar(msg));
    bring(stage);
}

fn on(page: &str) -> Stage<Editor> {
    let mut stage = editor(None, "/tf2/hud-editor/editor");
    tool(&mut stage, toolbar::Msg::Page(page.into()));
    stage
}

/// A few things a Scout has with him, of which the bat has no model.
fn catalog() -> Value {
    let item = |id: u32, slot: &str| {
        json!({ "id": id, "name": format!("Item {id}"), "slot": slot, "classes": ["scout"], "q": "unique", "icon": null })
    };
    let mut items = vec![item(13, "primary"), item(23, "secondary"), item(0, "melee")];
    items.extend((100..120).map(|id| item(id, "head")));
    json!({ "generatedAt": "", "items": items, "paints": [], "effects": [], "qualities": [], "kits": [] })
}

fn came(stage: &mut Stage<Editor>, ids: Value) {
    assert!(stage.answer(CATALOG_URL, 200, catalog()), "the catalog is asked for");
    assert!(stage.answer(MODELS_URL, 200, json!({ "ids": ids })));
}

fn all_ids() -> Value {
    let mut ids: Vec<String> = (100..120).chain([13, 23]).map(|id| id.to_string()).collect();
    ids.extend(["scout", "soldier", "heavy", "medic"].map(|class| format!("class_{class}")));
    json!(ids)
}

fn canvases(html: &str) -> Vec<&str> {
    html.split("id=\"stage-").skip(1).filter_map(|rest| rest.split('"').next()).collect()
}

#[test]
fn a_class_stands_in_its_panel() {
    let mut stage = on("classselect");
    let scene = stage.game.core.scene().unwrap().clone();
    let is_player = |panel: &&tf2_hud::scene::Panel| panel.shown && shows(&panel.control) == Some(Shows::Player);
    let panel = scene.nodes.iter().find(is_player).expect("the page has a panel for a class").clone();
    assert!(canvases(&stage.html).is_empty());
    came(&mut stage, all_ids());
    assert_eq!(canvases(&stage.html), [panel.id.as_str()]);
    assert!(stage.answer(&anims_url(), 200, json!({ "idle": "idle", "clips": {}, "taunts": {} })));
    // The box with the panel's name stays on the canvas until he is there.
    let turn = |stage: &Stage<Editor>| stage.game.preview.shown(&stage.game.core);
    let before = turn(&stage);
    device(&mut stage, "preview:model", json!([panel.id, "ready"]));
    assert!(before != turn(&stage), "the canvas is painted without the box");
    // A browser that cannot has none of it.
    device(&mut stage, "preview:model", json!([panel.id, "none"]));
    assert!(canvases(&stage.html).is_empty());
    tool(&mut stage, toolbar::Msg::Page("mainmenu".into()));
    assert!(canvases(&stage.html).is_empty());
}

#[test]
fn a_few_items_are_models_and_the_rest_pictures() {
    let mut stage = on("loadout");
    came(&mut stage, all_ids());
    let had = canvases(&stage.html).into_iter().map(str::to_owned).collect::<Vec<_>>();
    assert_eq!(had.len(), 4, "{had:?}");
    let pictures = |stage: &Stage<Editor>| stage.html.matches("class=\"absolute p-0.5\"").count();
    let before = pictures(&stage);
    assert!(before >= 4, "an item is a picture until its model is there: {before}");
    let scene = stage.game.core.scene().unwrap().clone();
    let item = had.iter().find(|id| {
        let panel = scene.nodes.iter().find(|panel| panel.id == **id).unwrap();
        assert!(panel.rect.w >= 56.0 && panel.rect.h >= 56.0);
        shows(&panel.control) == Some(Shows::Item)
    });
    device(&mut stage, "preview:model", json!([item.unwrap(), "ready"]));
    assert_eq!(pictures(&stage), before - 1);
    // Turned off, there are neither.
    tool(&mut stage, toolbar::Msg::Models);
    assert_eq!((canvases(&stage.html).len(), pictures(&stage)), (0, 0));
}

#[test]
fn a_player_behind_the_hud_is_one_of_the_few() {
    let mut stage = on("gameplay");
    assert!(!stage.answer(CATALOG_URL, 200, catalog()), "megabytes that this page needs not");
    tool(&mut stage, toolbar::Msg::Player);
    came(&mut stage, all_ids());
    assert_eq!(canvases(&stage.html), ["behind"]);
    let (behind, hud) = (stage.html.find("stage-behind"), stage.html.find("data-canvas"));
    assert!(behind < hud, "he is under the HUD");
    tool(&mut stage, toolbar::Msg::Page("loadout".into()));
    let all = canvases(&stage.html);
    assert_eq!((all.len(), all[0]), (4, "behind"));
}
