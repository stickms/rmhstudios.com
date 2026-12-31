//! Saving to an account: what is sent, and what becomes of it when things go another way.

mod common;

use common::{HEALTH, bring, commands, device, edit, editor, member};
use kit::headless::Stage;
use serde_json::{Value, json};
use tf2_hud::drafts::Visibility;
use tf2_hud::project::{File, Meta, Overlay};
use tf2_hud_editor::core::Saving;
use tf2_hud_editor::save::{Link, Msg as Save};
use tf2_hud_editor::{Editor, Msg, Over, io};

const CHECK: &str = "/api/tf2-hud/blobs/check";
const HUDS: &str = "/api/tf2-hud/huds";

fn hud(id: &str, visibility: &str) -> Value {
    json!({ "id": id, "slug": format!("{id}-slug"), "title": "x", "visibility": visibility, "isOwner": true, "shareToken": null })
}

/// The editor with a HUD of the account in it, and an edit made.
fn saved(files: usize) -> Stage<Editor> {
    let mut stage = editor(member(), "/tf2/hud-editor/editor");
    load(&mut stage, "h1", files);
    stage.asked.clear();
    stage
}

/// Another HUD of the account is opened.
fn load(stage: &mut Stage<Editor>, id: &str, files: usize) {
    let mut overlay = Overlay::default();
    for at in 0..files {
        overlay.set(&format!("resource/ui/{id}{at}.res"), Some(File::text(format!("\"{id}\" {{ a {at} }}"))));
    }
    stage.game.core.load(format!("draft-{id}"), Meta { name: id.into(), ..Meta::default() }, overlay);
    stage.game.core.saved_as(id, Some(&format!("{id}-slug")));
    stage.send(Msg::Close);
    bring(stage);
}

fn rename(stage: &mut Stage<Editor>, name: &str) {
    stage.send(Msg::Name(name.into()));
}

fn asked<'a>(stage: &'a Stage<Editor>, method: &str, path: &str) -> Vec<&'a kit::headless::Asked<Msg>> {
    stage.asked.iter().filter(|asked| asked.method == method && asked.path == path).collect()
}

/// The account lacks all it is asked about.
fn lacks_all(stage: &mut Stage<Editor>) {
    let hashes = asked(stage, "POST", CHECK)[0].sent()["hashes"].clone();
    assert!(stage.answer(CHECK, 200, json!({ "missing": hashes })));
}

/// One upload is done. Gives its hash.
fn sent(stage: &mut Stage<Editor>, one: &Value, status: u16) {
    device(
        stage,
        "save:sent",
        json!([one[0], status, if status == 200 { "" } else { r#"{"error":"Over the limit"}"# }]),
    );
}

fn send_all(stage: &mut Stage<Editor>) {
    loop {
        let uploads = commands(stage, "upload");
        if uploads.is_empty() {
            return;
        }
        for one in uploads {
            assert!(io::take(one[1].as_str().unwrap()).is_some());
            sent(stage, &one, 200);
        }
    }
}

#[test]
fn a_first_save_sends_what_is_missing_and_makes_a_hud() {
    let mut stage = editor(member(), "/tf2/hud-editor/editor");
    edit(&mut stage, HEALTH, "\"250\"", "\"300\"");
    rename(&mut stage, "Mine");
    stage.game.core.fork_of = Some("f1".into());
    stage.press(&Msg::Over(Over::Save));
    assert!(stage.html.contains("Save once to get share links."));
    stage.press(&Msg::Menu("visibility".into()));
    stage.press(&Msg::Save(Save::Visibility(Visibility::Unlisted)));
    stage.send(Msg::Save(Save::Tags(" Dark, , MINIMAL ".into())));
    stage.send(Msg::Save(Save::Message("first".into())));
    stage.press(&Msg::Save(Save::Save));
    assert_eq!(stage.game.core.saving, Saving::Now);
    // It cannot be closed, or pressed again.
    assert!(!stage.presses().iter().any(|press| press.contains("Away") || press.contains(r#"{"Save":"Save"}"#)));

    lacks_all(&mut stage);
    let uploads = commands(&mut stage, "upload");
    assert_eq!(uploads.len(), 1);
    let bytes = io::take(uploads[0][1].as_str().unwrap()).unwrap();
    assert!(String::from_utf8(bytes).unwrap().contains("\"300\""));
    assert!(stage.html.contains("Uploading 0/1…") && asked(&stage, "POST", HUDS).is_empty());
    sent(&mut stage, &uploads[0], 200);

    let body = asked(&stage, "POST", HUDS)[0].sent();
    assert_eq!(
        (&body["title"], &body["visibility"], &body["forkOfId"], &body["message"]),
        (&json!("Mine"), &json!("UNLISTED"), &json!("f1"), &json!("first"))
    );
    assert_eq!(body["tags"], json!(["dark", "minimal"]));
    assert_eq!(body["manifest"][0]["path"], HEALTH);
    assert!(!body["baseCommit"].as_str().unwrap().is_empty() && body.get("autosave").is_none());
    assert!(stage.answer(HUDS, 201, hud("h9", "UNLISTED")));
    let core = &stage.game.core;
    assert_eq!(
        (core.remote.as_deref(), core.slug.as_deref(), core.saving),
        (Some("h9"), Some("h9-slug"), Saving::Saved)
    );
    assert!(
        stage.html.contains("Saved to your account")
            && stage.html.contains("https://site.test/tf2/hud-editor/h/h9-slug")
    );
    assert!(stage.html.contains("Save new version"));
    // The draft on this device learns which HUD it is.
    stage.wait(1.0);
    assert_eq!(io::DRAFT.take().unwrap().remote_id.as_deref(), Some("h9"));
}

#[test]
fn four_files_go_at_once_and_files_are_asked_about_by_the_hundred() {
    let mut stage = saved(510);
    rename(&mut stage, "New name");
    stage.send(Msg::QuickSave);
    assert_eq!(asked(&stage, "POST", CHECK)[0].sent()["hashes"].as_array().unwrap().len(), 500);
    let first = asked(&stage, "POST", CHECK)[0].sent()["hashes"].clone();
    assert!(stage.answer(CHECK, 200, json!({ "missing": first.as_array().unwrap()[..5] })));
    assert_eq!(asked(&stage, "POST", CHECK)[0].sent()["hashes"].as_array().unwrap().len(), 10);
    assert!(stage.answer(CHECK, 200, json!({ "missing": [] })));
    let uploads = commands(&mut stage, "upload");
    assert_eq!(uploads.len(), 4);
    sent(&mut stage, &uploads[0], 200);
    assert_eq!(commands(&mut stage, "upload").len(), 1);
    for one in &uploads[1..] {
        assert!(asked(&stage, "PUT", "/api/tf2-hud/huds/h1").is_empty());
        sent(&mut stage, one, 200);
    }
    sent(&mut stage, &uploads[0], 200);
    assert_eq!(asked(&stage, "PUT", "/api/tf2-hud/huds/h1").len(), 1);
}

#[test]
fn no_answer_is_an_error_and_never_a_save() {
    let path = "/api/tf2-hud/huds/h1";
    // At each step: the question, an upload, the save; and answers that say nothing.
    for (step, status, answer) in [
        (0, 0, json!("")),
        (0, 200, json!({})),
        (1, 0, json!("")),
        (2, 0, json!("")),
        (2, 500, json!({ "error": "Down" })),
        (2, 200, json!({})),
        (2, 200, json!("<html>")),
        (2, 200, hud("other", "PRIVATE")),
    ] {
        let mut stage = saved(1);
        rename(&mut stage, "New name");
        stage.send(Msg::QuickSave);
        if step == 0 {
            assert!(stage.answer(CHECK, status, answer.clone()));
        } else {
            lacks_all(&mut stage);
            let one = commands(&mut stage, "upload").remove(0);
            sent(&mut stage, &one, if step == 1 { status } else { 200 });
            if step == 2 {
                assert!(stage.answer(path, status, answer.clone()));
            }
        }
        assert_eq!(stage.game.core.saving, Saving::Failed, "{step} {status} {answer}");
        assert!(!stage.html.contains("Saved to your account") && stage.html.contains("role=\"alert\""));
        assert_eq!(stage.game.core.remote.as_deref(), Some("h1"));
        // Later it is tried again by itself.
        stage.asked.clear();
        stage.wait(14_000.0);
        assert!(stage.asked.is_empty());
        stage.wait(1_500.0);
        assert_eq!(asked(&stage, "POST", CHECK).len(), 1);
    }
}

#[test]
fn an_edit_made_while_a_save_runs_leaves_the_hud_changed() {
    let mut stage = saved(1);
    rename(&mut stage, "First");
    stage.wait(4_000.0);
    assert!(stage.answer(CHECK, 200, json!({ "missing": [] })));
    rename(&mut stage, "Second");
    assert_eq!(stage.game.core.saving, Saving::Changed);
    let put = asked(&stage, "PUT", "/api/tf2-hud/huds/h1")[0].sent();
    assert_eq!((&put["title"], &put["autosave"]), (&json!("First"), &json!(true)));
    assert!(stage.answer("/api/tf2-hud/huds/h1", 200, hud("h1", "PRIVATE")));
    assert_eq!(stage.game.core.saving, Saving::Changed);
    assert!(!stage.html.contains("Saved to your account"), "it is done quietly");
    // And it follows.
    stage.wait(4_000.0);
    assert!(stage.answer(CHECK, 200, json!({ "missing": [] })));
    assert_eq!(asked(&stage, "PUT", "/api/tf2-hud/huds/h1")[0].sent()["title"], "Second");
    assert!(stage.answer("/api/tf2-hud/huds/h1", 200, hud("h1", "PRIVATE")));
    assert_eq!(stage.game.core.saving, Saving::Saved);
    stage.wait(30_000.0);
    assert!(stage.asked.is_empty());
}

#[test]
fn two_saves_never_run_at_once() {
    let mut stage = saved(1);
    rename(&mut stage, "First");
    stage.wait(4_000.0);
    rename(&mut stage, "Second");
    stage.send(Msg::QuickSave);
    stage.send(Msg::QuickSave);
    stage.send(Msg::Over(Over::Save));
    stage.send(Msg::Save(Save::Save));
    stage.wait(20_000.0);
    assert_eq!(asked(&stage, "POST", CHECK).len(), 1);
    assert!(stage.answer(CHECK, 200, json!({ "missing": [] })));
    assert_eq!(stage.asked.iter().filter(|asked| asked.method == "PUT").count(), 1);
    // What was asked for meanwhile follows at once, and then the author is told.
    let at = stage.asked.iter().position(|asked| asked.method == "PUT").unwrap();
    let put = stage.asked.remove(at);
    stage.asked.clear();
    stage.asked.push(put);
    assert!(stage.answer("/api/tf2-hud/huds/h1", 200, hud("h1", "PRIVATE")));
    assert!(!stage.html.contains("Saved to your account"));
    assert!(stage.answer(CHECK, 200, json!({ "missing": [] })));
    assert_eq!(asked(&stage, "PUT", "/api/tf2-hud/huds/h1")[0].sent()["title"], "Second");
    assert!(stage.answer("/api/tf2-hud/huds/h1", 200, hud("h1", "PRIVATE")));
    assert!(stage.html.contains("Saved to your account"));
}

#[test]
fn nothing_of_one_hud_is_sent_under_the_id_of_another() {
    let mut stage = saved(1);
    rename(&mut stage, "One");
    stage.send(Msg::QuickSave);
    lacks_all(&mut stage);
    // Another is opened, and edited, while the first is on its way.
    load(&mut stage, "h2", 2);
    rename(&mut stage, "Two");
    send_all(&mut stage);
    let put = &asked(&stage, "PUT", "/api/tf2-hud/huds/h1")[0].sent();
    assert_eq!((&put["title"], &put["manifest"][0]["path"]), (&json!("One"), &json!("resource/ui/h10.res")));
    assert!(asked(&stage, "PUT", "/api/tf2-hud/huds/h2").is_empty());
    assert!(stage.answer("/api/tf2-hud/huds/h1", 200, hud("h1", "PRIVATE")));
    let core = &stage.game.core;
    assert_eq!(
        (core.remote.as_deref(), core.slug.as_deref(), core.saving),
        (Some("h2"), Some("h2-slug"), Saving::Changed)
    );
    // The other has its own save after that.
    stage.wait(4_000.0);
    assert!(stage.answer(CHECK, 200, json!({ "missing": [] })));
    let put = &asked(&stage, "PUT", "/api/tf2-hud/huds/h2")[0].sent();
    assert_eq!((&put["title"], put["manifest"].as_array().unwrap().len()), (&json!("Two"), 2));

    // The same for a first save: what came of it is not taken for the project that is open now.
    let mut stage = editor(member(), "/tf2/hud-editor/editor");
    rename(&mut stage, "New");
    stage.press(&Msg::Over(Over::Save));
    stage.press(&Msg::Save(Save::Save));
    load(&mut stage, "h2", 1);
    assert!(stage.answer(HUDS, 201, hud("h3", "PRIVATE")));
    assert_eq!(stage.game.core.remote.as_deref(), Some("h2"));
}

#[test]
fn the_dialog_says_what_the_account_has_and_changes_only_what_was_chosen() {
    let mut stage = saved(1);
    stage.press(&Msg::Over(Over::Save));
    // Before the account has said who sees it, a save does not change that.
    stage.press(&Msg::Save(Save::Save));
    assert!(stage.answer(CHECK, 200, json!({ "missing": [] })));
    assert!(asked(&stage, "PUT", "/api/tf2-hud/huds/h1")[0].sent().get("visibility").is_none());
    let at = stage.asked.iter().position(|asked| asked.method == "PUT").unwrap();
    let put = stage.asked.remove(at);
    stage.asked.insert(0, put);
    assert!(stage.answer("/api/tf2-hud/huds/h1", 200, hud("h1", "PUBLIC")));
    assert_eq!(stage.asked.iter().filter(|asked| asked.method == "PUT").count(), 0);
    let versions = json!([{ "number": 3, "message": "", "createdAt": "2026-01-02" }, { "number": 2, "message": "two", "createdAt": "" }]);
    while stage.answer("/api/tf2-hud/huds/h1/versions", 200, versions.clone()) {}
    assert!(
        stage.html.contains("Public — shown in the workshop")
            && stage.html.contains("v3 · no note")
            && stage.html.contains("v2 · two")
    );

    stage.press(&Msg::Save(Save::Copy(Link::Public)));
    assert_eq!(commands(&mut stage, "copy"), [json!("https://site.test/tf2/hud-editor/h/h1-slug")]);
    device(&mut stage, "copied", json!(true));
    assert!(stage.html.contains("Copied"));

    stage.press(&Msg::Save(Save::Share));
    assert!(stage.answer("/api/tf2-hud/huds/h1/share", 200, json!({ "token": "tok" })));
    assert!(stage.html.contains("https://site.test/tf2/hud-editor/s/tok"));
    stage.press(&Msg::Save(Save::Revoke));
    assert!(stage.answer("/api/tf2-hud/huds/h1/share", 500, json!({ "error": "Down" })));
    assert!(stage.html.contains("/s/tok") && stage.html.contains("Down"), "it is still there");
    stage.press(&Msg::Save(Save::Revoke));
    assert_eq!(stage.asked.last().unwrap().method, "DELETE");
    assert!(stage.answer("/api/tf2-hud/huds/h1/share", 204, json!("")));
    assert!(!stage.html.contains("/s/tok") && stage.html.contains("Link revoked"));

    stage.press(&Msg::Save(Save::Restore(2)));
    assert!(stage.answer("/api/tf2-hud/huds/h1/versions/2", 200, hud("h1", "PUBLIC")));
    assert!(stage.html.contains("Restored v2 as a new version"));

    // Another choice is said after the files are saved.
    stage.asked.clear();
    stage.send(Msg::Save(Save::Visibility(Visibility::Private)));
    stage.press(&Msg::Save(Save::Save));
    assert!(stage.answer(CHECK, 200, json!({ "missing": [] })));
    assert!(stage.answer("/api/tf2-hud/huds/h1", 200, hud("h1", "PUBLIC")));
    assert_eq!(asked(&stage, "PUT", "/api/tf2-hud/huds/h1")[0].sent(), json!({ "visibility": "PRIVATE" }));
    assert!(stage.answer("/api/tf2-hud/huds/h1", 200, hud("h1", "PRIVATE")));
    assert!(!stage.html.contains("/h/h1-slug"));
}

#[test]
fn autosave_can_be_switched_off_and_a_visitor_is_asked_to_sign_in() {
    let mut stage = saved(1);
    rename(&mut stage, "Name");
    stage.send(Msg::Save(Save::Autosave));
    stage.wait(60_000.0);
    assert!(stage.asked.is_empty());
    stage.send(Msg::Save(Save::Autosave));
    stage.wait(4_000.0);
    assert_eq!(asked(&stage, "POST", CHECK).len(), 1);

    let mut stage = editor(None, "/tf2/hud-editor/editor");
    rename(&mut stage, "Name");
    stage.press(&Msg::Over(Over::Save));
    assert!(stage.html.contains("Save HUDs to your account needs an account"));
    let back = format!("%2Ftf2%2Fhud-editor%2Feditor%3Fdraft%3D{}", stage.game.core.draft);
    assert!(stage.html.contains(&back), "{back}");
    stage.press(&Msg::Away);
    assert!(!stage.html.contains("needs an account") && stage.asked.is_empty());
}
