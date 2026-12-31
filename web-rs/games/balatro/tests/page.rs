//! The page as a player has it, without a browser: the stages of a boot, the toolbar, the invite dialog and toasts.

use std::path::Path;

use balatro::engine::entry::{HubState, Invited, MpViewState};
use balatro::engine::pack::Phase;
use balatro::ui::{Ask, Balatro, Failure, Msg, Notice};
use kit::Start;
use kit::cx::User;
use kit::headless::{Stage, cover};
use serde_json::json;

fn member(kept: &[(&str, &str)]) -> Stage<Balatro> {
    let user = User { id: "u1".into(), name: Some("Ada".into()), ..User::default() };
    Stage::new(Start::with(Some(user), kept))
}

fn lobby(invite_open: bool) -> MpViewState {
    MpViewState {
        active: true,
        hub: Some(HubState::Connected),
        code: Some("AB12CD".into()),
        invite_open,
        ..MpViewState::default()
    }
}

#[test]
fn the_cover_is_what_the_page_begins_with() {
    cover::<Balatro>(&Path::new(env!("CARGO_MANIFEST_DIR")).join("cover.html"));
}

#[test]
fn opening_the_page_starts_the_game() {
    let stage = member(&[]);
    assert_eq!(stage.game.asked, [Ask::Start { invite: None, rejoin: false }]);
    assert!(stage.html.contains("id=\"canvas\"") && stage.html.contains("Downloading"));
    let stage = member(&[("rmh-balatro-mp-rejoin", "run-1")]);
    assert_eq!(stage.game.asked, [Ask::Start { invite: None, rejoin: true }]);
}

#[test]
fn the_save_tools_wait_for_the_running_game() {
    let mut stage = member(&[]);
    assert!(!stage.presses().contains(&kit::act(&Msg::Export)));
    stage.send(Msg::Export);
    stage.send(Msg::Phase(Phase::Unpack, 0.5));
    assert!(stage.html.contains("Unpacking") && stage.html.contains("scaleX(0.5)"));
    stage.send(Msg::Phase(Phase::Start, 0.0));
    assert!(stage.html.contains("Starting") && stage.html.contains("scaleX(1)"));
    stage.send(Msg::Running);
    assert!(!stage.html.contains("balatro-boot") && stage.html.contains("Turn your phone sideways"));
    stage.press(&Msg::Export);
    stage.press(&Msg::Import);
    stage.press(&Msg::Fullscreen);
    stage.press(&Msg::Quit);
    stage.press(&Msg::DismissHint);
    assert!(!stage.html.contains("Turn your phone sideways"));
    assert_eq!(stage.game.asked[1..], [Ask::Export, Ask::PickFile, Ask::Fullscreen, Ask::Quit, Ask::RememberHint]);
    stage.send(Msg::Fullscreened(true));
    assert!(stage.html.contains("aria-pressed=\"true\"") && stage.html.contains("Exit fullscreen (Esc)"));
}

#[test]
fn a_boot_that_fails_says_why_and_offers_the_way_out() {
    for (failure, words) in [
        (Failure::WebGl, "WebGL turned off"),
        (Failure::SignedOut, "Your session ended"),
        (Failure::Boot, "could not start"),
    ] {
        let mut stage = member(&[]);
        stage.send(Msg::Failed(failure));
        assert!(stage.html.contains(words) && stage.html.contains("href=\"/games\""));
        assert!(!stage.html.contains("balatro-toolbar"));
    }
}

#[test]
fn a_toast_passes_and_an_import_reloads() {
    let mut stage = member(&[]);
    stage.send(Msg::Notice(Notice::ImportDone));
    assert!(stage.html.contains("Saves imported"));
    stage.wait(900.0);
    assert_eq!(stage.game.asked.last(), Some(&Ask::Reload));
    stage.send(Msg::Notice(Notice::Link("https://x.test/<b>".into())));
    assert!(stage.html.contains("https://x.test/&lt;b&gt;"));
    stage.wait(4_100.0);
    assert!(!stage.html.contains("balatro-toast "));
}

#[test]
fn a_lobby_has_an_invite_dialog_with_the_friends_online() {
    let mut stage = member(&[]);
    stage.send(Msg::Running);
    stage.send(Msg::Mp(lobby(false)));
    assert!(stage.html.contains("Online") && !stage.html.contains("aria-modal"));
    stage.press(&Msg::InviteToggle);
    assert!(stage.html.contains("aria-modal") && stage.html.contains("AB12CD"));
    assert_eq!(stage.game.asked.last(), Some(&Ask::InviteOpen(true)));
    assert!(stage.html.contains("Loading friends"));
    let friends = json!({ "ok": true, "activeFriends": [
        { "user": { "id": "f1", "name": null, "username": "bo", "handle": null, "image": null }, "activity": null },
    ] });
    assert!(stage.answer("/api/pulse", 200, friends));
    assert!(stage.html.contains("Invite bo"));
    stage.press(&Msg::Invite("f1".into()));
    let mut mp = lobby(true);
    mp.invited = vec![("f1".into(), Invited::Sent)];
    stage.send(Msg::Mp(mp));
    assert!(stage.html.contains("Invited") && !stage.presses().contains(&kit::act(&Msg::Invite("f1".into()))));
    // A throttled answer takes nothing away, and the next is asked in a minute.
    stage.wait(60_000.0);
    assert!(stage.answer("/api/pulse", 200, json!({ "ok": true, "throttled": true })));
    assert!(stage.html.contains("Invited"));
    stage.press(&Msg::Copy);
    assert_eq!(stage.game.asked.last(), Some(&Ask::Copy("AB12CD".into())));
    stage.send(Msg::Copied);
    assert!(stage.html.contains("Link copied"));
    stage.wait(2_100.0);
    assert!(stage.html.contains("Copy invite link"));
    stage.key("Escape");
    assert!(!stage.html.contains("aria-modal"));
    stage.wait(120_000.0);
    assert!(!stage.answer("/api/pulse", 200, json!({})), "a closed dialog asks no more");
}
