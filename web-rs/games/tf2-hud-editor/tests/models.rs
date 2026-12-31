//! Classes and items in the panels made for them.

mod common;

use common::{bring, device, edit, editor};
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
    let item =
        |id: u32, slot: &str| json!({ "id": id, "n": format!("Item {id}"), "t": "", "q": "unique", "s": slot, "c": 1 });
    let mut items = vec![item(13, "primary"), item(23, "secondary"), item(0, "melee")];
    items.extend((100..120).map(|id| item(id, "head")));
    let source = json!({ "label": "", "hash": "", "builtAt": "", "hasIcons": false });
    json!({ "source": source, "items": items, "paints": [], "effects": [], "conflicts": {} })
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
    // The room behind him is a model too, and nobody stands in for it.
    let named = |name: &str| scene.nodes.iter().find(|panel| panel.shown && panel.name == name).unwrap().clone();
    let panel = named("TFPlayerModel");
    assert_eq!(shows(&named("MenuBG").control), Some(Shows::Player));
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

/// The page an item is looked at on, with more of them than a browser can show.
fn many(stage: &mut Stage<Editor>) {
    let one = |at: usize| {
        let side = if at == 0 { 20 } else { 60 };
        format!(
            "\"Many{at}\" {{ \"ControlName\" \"CItemModelPanel\" \"wide\" \"{side}\" \"tall\" \"{side}\" \"visible\" \"1\" }}\n"
        )
    };
    let more: String = (0..6).map(one).collect();
    edit(stage, "resource/ui/econ/inspectionpanel.res", "\"ItemName\"", &(more + "\"ItemName\""));
}

#[test]
fn a_few_items_are_models_and_the_rest_pictures() {
    let mut stage = on("inspect");
    many(&mut stage);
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
    tool(&mut stage, toolbar::Msg::Page("inspect".into()));
    many(&mut stage);
    let all = canvases(&stage.html);
    assert_eq!((all.len(), all[0]), (4, "behind"));
}
