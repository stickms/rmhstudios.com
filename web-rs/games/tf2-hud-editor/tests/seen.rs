//! The page of a HUD, and of a link to one.

mod common;

use common::{bring, commands, device, member};
use kit::cx::User;
use kit::headless::Stage;
use kit::{Start, act};
use serde_json::{Value, json};
use tf2_hud::project::{File, Index, Overlay};
use tf2_hud_editor::{Editor, Msg, io, seen};

fn hud(own: bool, visibility: &str) -> Value {
    json!({
        "id": "h1", "slug": "flat", "title": "Flat <HUD>", "description": "Clean", "tags": ["minimal"], "visibility": visibility, "removed": false,
        "author": { "id": "a", "name": "Ada", "handle": null, "image": null }, "likeCount": 3, "forkCount": 2, "downloadCount": 5, "fileCount": 2,
        "totalBytes": 9, "latestVersion": 4, "createdAt": "2026-01-01", "updatedAt": "2026-02-03", "forkOf": { "id": "f", "slug": "old", "title": "Old" },
        "liked": false, "manifest": [{ "path": common::HEALTH, "sha1": "0123456789012345678901234567890123456789", "size": 1 }, { "path": "resource/gone.res", "deleted": true }],
        "baseCommit": "", "isOwner": own, "shareToken": null, "viaShare": visibility == "PRIVATE"
    })
}

fn page(user: Option<User>, path: &str, api: &str, hud: Value) -> Stage<Editor> {
    let mut stage = Stage::new(Start::with(user, &[]).at(path));
    device(&mut stage, "media", json!(true));
    io::INDEX.set(Index::read(&String::from_utf8(common::base("manifest.json").unwrap()).unwrap()));
    device(&mut stage, "index", json!(null));
    assert!(stage.html.contains("Loading…"));
    assert!(stage.answer(api, 200, hud));
    device(&mut stage, "progress", json!([1, 2]));
    assert!(stage.html.contains("Downloading files 1/2…"));
    let mut overlay = Overlay::default();
    let text = String::from_utf8(common::base(common::HEALTH).unwrap()).unwrap();
    overlay.set(common::HEALTH, Some(File::text(text.replacen('{', "{ // mine", 1))));
    io::OVERLAY.set(Some(overlay));
    device(&mut stage, "hud", json!(true));
    bring(&mut stage);
    stage
}

fn offers(stage: &Stage<Editor>, msg: &Msg) -> bool {
    stage.presses().contains(&act(msg))
}

const PUBLIC: (&str, &str) = ("/tf2/hud-editor/h/flat", "/api/tf2-hud/huds/flat");

#[test]
fn a_visitor_looks_and_takes_a_copy() {
    let mut stage = page(None, PUBLIC.0, PUBLIC.1, hud(false, "PUBLIC"));
    for text in [
        "Flat &lt;HUD&gt;",
        "by Ada",
        "/tf2/hud-editor/h/old",
        "v4",
        "resource/gone.res",
        "role=\"application\"",
        "HUD page",
    ] {
        assert!(stage.html.contains(text), "{text}");
    }
    assert!(!offers(&stage, &Msg::Seen(seen::Msg::Reporting(true))) && !stage.html.contains("Open in editor"));
    stage.press(&Msg::Seen(seen::Msg::Like));
    assert!(stage.html.contains("Sign in to like HUDs.") && stage.asked.is_empty());
    // A panel is picked, and stays where it is.
    let scene = stage.game.core.scene().unwrap().clone();
    let one = scene.nodes.iter().find(|panel| panel.shown && !panel.is_frame && panel.rect.w > 40.0).unwrap();
    let at = json!({ "x": (one.rect.x + one.rect.w / 2.0) / 1920.0, "y": (one.rect.y + one.rect.h / 2.0) / 1080.0 });
    device(&mut stage, "preview:down", at);
    assert_eq!(stage.game.core.picked.len(), 1);
    device(&mut stage, "preview:move", json!({ "x": 0.1, "y": 0.1 }));
    device(&mut stage, "preview:key", json!({ "key": "ArrowLeft" }));
    assert!(stage.game.core.project.past.is_empty() && stage.html.contains("data-takes=\"\""));
    stage.press(&Msg::Seen(seen::Msg::Copy));
    assert_eq!(stage.gone.as_deref(), Some("/tf2/hud-editor/editor?fork=h1"));
}

#[test]
fn a_member_likes_and_reports() {
    let mut stage = page(member(), PUBLIC.0, PUBLIC.1, hud(false, "PUBLIC"));
    stage.press(&Msg::Seen(seen::Msg::Like));
    assert!(stage.answer("/api/tf2-hud/huds/h1/like", 200, json!({ "liked": true, "likeCount": 4 })));
    assert!(stage.html.contains("aria-label=\"Likes: 4\""));
    stage.press(&Msg::Seen(seen::Msg::Reporting(true)));
    // Nothing is sent without a reason.
    assert!(stage.html.contains("Misinformation") && !stage.presses().iter().any(|press| press.contains("Send")));
    stage.press_text(r#"{"Seen":{"Report":{"Reason":2}}}"#);
    stage.press_text(r#"{"Seen":{"Report":{"Details":" rude "}}}"#);
    stage.press_text(r#"{"Seen":{"Report":"Send"}}"#);
    let sent = stage.asked[0].sent();
    assert_eq!(sent, json!({ "entityType": "tf2-hud", "entityId": "h1", "reason": "HATE", "details": "rude" }));
    assert!(stage.answer("/api/moderation/report", 200, json!({ "success": true, "alreadyReported": true })));
    assert!(
        stage.html.contains("You already have an open report on this.") && stage.html.contains("/settings/security")
    );
}

#[test]
fn a_private_link_is_copied_through_this_device() {
    let mut stage = page(None, "/tf2/hud-editor/s/tok", "/api/tf2-hud/share/tok", hud(false, "PRIVATE"));
    assert!(stage.html.contains("Shared link") && !offers(&stage, &Msg::Seen(seen::Msg::Like)));
    stage.press(&Msg::Seen(seen::Msg::Copy));
    let draft = io::DRAFT.take().unwrap();
    assert_eq!((draft.meta.name.as_str(), draft.overlay.len()), ("Flat <HUD> (copy)", 1));
    let to = commands(&mut stage, "preview:copy");
    assert_eq!(to, [json!(format!("/tf2/hud-editor/editor?draft={}", draft.id))]);
}

#[test]
fn it_is_downloaded_and_counted() {
    let mut stage = page(None, PUBLIC.0, PUBLIC.1, hud(false, "PUBLIC"));
    stage.press(&Msg::Seen(seen::Msg::Download));
    assert_eq!(stage.asked[0].path, "/api/tf2-hud/huds/h1/download");
    stage.wait(1.0);
    assert!(stage.html.contains("Building…") && !offers(&stage, &Msg::Seen(seen::Msg::Download)));
}

#[test]
fn what_is_not_there_says_so() {
    let mut stage = Stage::<Editor>::new(Start::with(None, &[]).at("/tf2/hud-editor/h/none"));
    assert!(stage.answer("/api/tf2-hud/huds/none", 404, json!({})));
    assert!(stage.html.contains("could not be found") && stage.html.contains("Browse the workshop"));
}
