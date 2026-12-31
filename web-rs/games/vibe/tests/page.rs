//! The screens, told by the host what it would tell them, without a browser.

use std::path::Path;

use kit::cx::User;
use kit::headless::{Stage, cover};
use kit::{Live, Start};
use serde_json::{Value, json};
use vibe::{App, Msg};

fn stage(path: &str) -> Stage<App> {
    let user = User { id: "u1".into(), ..User::default() };
    Stage::new(Start::with(Some(user), &[]).at(path))
}

fn tell(stage: &mut Stage<App>, name: &str, data: Value) {
    stage.device(Live::Event(name.into(), data.to_string()));
}

fn view(status: &str, can_edit: bool) -> Value {
    json!({ "id": "p1", "title": "Neon", "status": status, "canEdit": can_edit, "owner": "Ada" })
}

#[test]
fn the_cover_is_what_the_page_begins_with() {
    cover::<App>(&Path::new(env!("CARGO_MANIFEST_DIR")).join("cover.html"));
}

#[test]
fn the_frame_is_no_wider_than_reacts() {
    let react = include_str!("../../../../components/rmhvibe/VibeFrame.tsx");
    let host = include_str!("../js/host.ts");
    let sandbox = "'allow-scripts allow-forms allow-modals allow-pointer-lock';";
    assert!(react.contains(&["VIEWER_SANDBOX = ", sandbox].concat()));
    assert!(host.contains(&["SANDBOX = ", sandbox].concat()));
    assert!(!host.contains("allow-same-origin") && host.contains("el.src = FRAME_URL"));
}

#[test]
fn the_owner_customizes_and_anybody_else_remixes() {
    let mut mine = stage("/v/neon");
    tell(&mut mine, "view", view("ready", true));
    assert!(mine.html.contains("Customize") && mine.html.contains("by Ada"));
    mine.press(&Msg::Panel);
    mine.send(Msg::Prompt("darker".into()));
    mine.press(&Msg::Submit);
    assert!(mine.html.contains("Reimagining"));
    tell(&mut mine, "customize-failed", json!("lost"));
    assert!(mine.html.contains("Lost the connection"));
    tell(&mut mine, "knobs", json!([{ "key": "hue", "label": "Hue", "kind": "color", "value": "#ff0000" }]));
    mine.press(&Msg::Tweaks);
    assert!(mine.html.contains("tweak-hue") && mine.html.contains(">Save<"));

    let mut theirs = stage("/v/neon");
    tell(&mut theirs, "view", view("ready", false));
    assert!(theirs.html.contains("Remix"));
    tell(&mut theirs, "knobs", json!([{ "key": "hue", "label": "Hue", "kind": "color", "value": "#ff0000" }]));
    theirs.press(&Msg::Tweaks);
    assert!(!theirs.html.contains(">Save<"));
}

#[test]
fn what_is_not_ready_says_so() {
    let mut page = stage("/v/neon");
    tell(&mut page, "view", view("generating", false));
    assert!(page.html.contains("Building your vibe"));
    tell(&mut page, "view", view("removed", false));
    assert!(page.html.contains("removed by site moderation"));
    let mut gone = stage("/v/none");
    tell(&mut gone, "view-failed", json!(true));
    assert!(gone.html.contains("Vibe not found"));
}

#[test]
fn a_new_page_shows_the_build() {
    let mut page = stage("/v/new");
    assert!(page.html.contains("Warming up"));
    tell(&mut page, "build", json!({ "started": true, "files": [{ "name": "App.tsx" }], "writing": "App.tsx" }));
    assert!(page.html.contains("App.tsx"));
    tell(&mut page, "preview", json!({ "done": 0, "total": 2 }));
    assert!(page.html.contains("vibe-frames") && page.html.contains("Writing App.tsx"));
    tell(&mut page, "failed", json!(""));
    assert!(page.html.contains("Couldn&#x27;t create") || page.html.contains("Couldn't create"));
}
