//! The pages as a reader has them, without a browser.

use std::path::Path;

use kit::cx::User;
use kit::headless::{Stage, cover};
use kit::{Live, Start};
use serde_json::{Value, json};
use tf2_hub::{Hub, Msg};

fn visitor(path: &str) -> Stage<Hub> {
    Stage::new(Start::with(None, &[]).at(path))
}

fn member(path: &str) -> Stage<Hub> {
    let user = User { id: "u1".into(), name: Some("Ada".into()), ..User::default() };
    Stage::new(Start::with(Some(user), &[]).at(path))
}

fn hud(id: &str, title: &str) -> Value {
    json!({
        "id": id, "slug": id, "title": title, "description": "<b>", "tags": ["minimal"], "visibility": "PUBLIC", "removed": false,
        "author": { "id": "a", "name": "Ada", "handle": null, "image": null }, "likeCount": 1200, "forkCount": 2, "downloadCount": 3,
        "fileCount": 1, "totalBytes": 9, "latestVersion": 1, "createdAt": "2026-01-01", "updatedAt": "2026-01-01",
        "forkOf": { "id": "f", "slug": "f", "title": "Old" }, "liked": false
    })
}

fn loadout(id: &str) -> Value {
    json!({
        "id": id, "slug": id, "title": "Winter", "description": "", "tfClass": "spy", "visibility": "UNLISTED", "removed": false,
        "slots": { "primary": { "item": 24, "paint": 5 }, "melee": { "item": 999_999 } }, "author": null, "likeCount": 0, "forkCount": 0,
        "createdAt": "", "updatedAt": "", "forkOf": null, "liked": false
    })
}

fn catalog() -> Value {
    json!({
        "v": 1, "source": { "label": "test", "hash": "", "builtAt": "", "hasIcons": false },
        "items": [{ "id": 24, "n": "Revolver", "t": "Revolver", "q": "strange", "s": "primary", "c": 256, "rt": "rare", "hr": 1 }],
        "paints": [{ "id": 5, "n": "Lime", "rgb": "#32cd32" }], "effects": [], "conflicts": {}
    })
}

/// To the oldest question.
fn answer(stage: &mut Stage<Hub>, status: u16, body: Value) {
    let path = stage.asked[0].path.clone();
    assert!(stage.answer(&path, status, body));
}

fn device(stage: &mut Stage<Hub>, name: &str, data: Value) {
    stage.device(Live::Event(name.into(), data.to_string()));
}

#[test]
fn the_cover_is_the_empty_page() {
    cover::<Hub>(&Path::new(env!("CARGO_MANIFEST_DIR")).join("cover.html"));
}

#[test]
fn the_menu_leads_everywhere() {
    let stage = visitor("/tf2");
    for to in ["/tf2/play", "/tf2/hud-editor", "/tf2/loadout", "/tf2/workshop?type=huds", "/apps"] {
        assert!(stage.html.contains(&format!("href=\"{to}\"")), "{to}");
    }
    assert!(stage.asked.is_empty());
}

#[test]
fn the_workshop_lists_sorts_and_searches() {
    let mut stage = visitor("/tf2/workshop");
    assert_eq!(stage.asked[0].path, "/api/tf2-hud/huds?sort=top&limit=24");
    assert_eq!(stage.html.matches("data-key=\"waiting-").count(), 6);
    answer(&mut stage, 200, json!({ "items": [hud("h1", "One")], "nextCursor": "c 2" }));
    assert!(stage.html.contains("fork of Old") && stage.html.contains("1,200") && stage.html.contains("&lt;b&gt;"));
    assert!(stage.html.contains("/tf2/hud-editor/editor?fork=h1"));

    // The end of the list comes near.
    device(&mut stage, "msg", json!("More"));
    assert_eq!(stage.asked[0].path, "/api/tf2-hud/huds?sort=top&cursor=c%202&limit=24");
    // Once: it is on its way.
    device(&mut stage, "msg", json!("More"));
    assert_eq!(stage.asked.len(), 1);
    answer(&mut stage, 200, json!({ "items": [hud("h2", "Two")], "nextCursor": null }));
    assert!(stage.html.contains(">One<") && stage.html.contains(">Two<") && !stage.html.contains("data-seen"));

    // Only what the reader stopped at is asked for.
    for text in ["g", "gl", " glass "] {
        stage.send(Msg::Typed(text.into()));
    }
    stage.wait(400.0);
    assert_eq!(stage.asked.len(), 1);
    assert_eq!(stage.asked[0].path, "/api/tf2-hud/huds?sort=top&q=glass&limit=24");
    stage.press(&Msg::Sort("forks".into()));
    // The first answer is to an older question.
    answer(&mut stage, 200, json!({ "items": [hud("h3", "Late")], "nextCursor": null }));
    assert!(!stage.html.contains("Late"));
    answer(&mut stage, 200, json!({ "items": [], "nextCursor": null }));
    assert!(stage.html.contains("No HUDs match “glass”."));
    stage.press(&Msg::Sort("new".into()));
    answer(&mut stage, 500, Value::Null);
    stage.press(&Msg::Again);
    assert_eq!(stage.asked.len(), 1);
}

#[test]
fn loadouts_show_their_items() {
    let mut stage = visitor("/tf2/workshop?type=loadouts");
    assert_eq!(stage.asked[0].path, "/api/tf2-loadout/loadouts?sort=top&limit=24");
    answer(&mut stage, 200, json!({ "items": [loadout("l1")], "nextCursor": null }));
    assert!(!stage.html.contains("Revolver"), "the catalog is not there yet");
    answer(&mut stage, 200, catalog());
    assert!(
        stage.html.contains("title=\"Revolver\"")
            && stage.html.contains("#32cd32")
            && stage.html.contains("Halloween only")
    );
    stage.press(&Msg::Menu("class".into()));
    stage.press(&Msg::Class("medic".into()));
    assert!(!stage.html.contains("role=\"listbox\""));
    assert_eq!(stage.asked[0].path, "/api/tf2-loadout/loadouts?sort=top&tfClass=medic&limit=24");
    stage.press(&Msg::Loadouts(false));
    assert_eq!(stage.commands.last().unwrap().1, "\"/tf2/workshop?type=huds\"");
}

#[test]
fn a_visitor_has_drafts_and_no_huds() {
    let mut stage = visitor("/tf2/hud-editor/mine");
    assert!(stage.asked.is_empty() && stage.html.contains("callbackURL=%2Ftf2%2Fhud-editor%2Fmine"));
    device(
        &mut stage,
        "drafts",
        json!([
            { "id": "d1", "name": "Glass HUD", "updated": 1.8e12, "files": 3 }, { "id": "d2", "name": "Other", "updated": 1.7e12, "files": 1 }
        ]),
    );
    stage.press(&Msg::Unsigned);
    assert!(!stage.html.contains("aria-modal"));
    stage.send(Msg::Typed("GLASS".into()));
    assert!(stage.html.contains("Glass HUD") && !stage.html.contains("Other"));
    stage.press(&Msg::Forget("d1".into()));
    assert_eq!(stage.commands.last().unwrap(), &("forget".to_owned(), "\"d1\"".to_owned()));
    assert!(stage.html.contains("No local drafts."));
}

#[test]
fn a_member_deletes_after_a_question() {
    let mut stage = member("/tf2/hud-editor/mine");
    assert_eq!(stage.asked[0].path, "/api/tf2-hud/huds?mine=true&sort=new&limit=24");
    answer(&mut stage, 200, json!({ "items": [hud("h1", "One")], "nextCursor": null }));
    stage.press(&Msg::Remove("h1".into()));
    assert!(stage.html.contains("Delete “One”?") && stage.asked.is_empty());
    stage.press(&Msg::Keep);
    stage.press(&Msg::Remove("h1".into()));
    stage.press(&Msg::Removes);
    assert_eq!((stage.asked[0].method, stage.asked[0].path.as_str()), ("DELETE", "/api/tf2-hud/huds/h1"));
    answer(&mut stage, 500, Value::Null);
    assert!(stage.html.contains("Could not delete that HUD.") && stage.html.contains(">One<"));
    stage.press(&Msg::Remove("h1".into()));
    stage.press(&Msg::Removes);
    answer(&mut stage, 200, Value::Null);
    assert!(stage.html.contains("Nothing saved yet."));
    stage.wait(7_000.0);
    assert!(!stage.html.contains("Could not delete"));
}

#[test]
fn a_zip_becomes_a_draft() {
    let mut stage = visitor("/tf2/hud-editor");
    device(&mut stage, "msg", json!("Import"));
    assert!(stage.html.contains("Importing…"));
    device(&mut stage, "refused", json!("That file is not a valid zip archive"));
    assert!(stage.html.contains("not a valid zip") && stage.html.contains("Upload a zip"));
    device(&mut stage, "msg", json!("Import"));
    device(&mut stage, "imported", json!("a b"));
    assert_eq!(stage.gone.as_deref(), Some("/tf2/hud-editor/editor?draft=a%20b"));
}
