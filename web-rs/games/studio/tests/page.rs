//! The studio as a member has it: pages, presses, keys and fingers, without a browser.

use std::path::Path;

use kit::cx::User;
use kit::headless::{Stage, cover};
use kit::js::mulberry32;
use kit::{Game, Start, act};
use serde_json::json;
use studio::engine::app::Event;
use studio::engine::session::OpenTab;
use studio::engine::types::{ToolMode, TrackType, ViewMode};
use studio::ui::{MobileTab, Msg, Pad, Panel, Phase, PopMenu, Studio};

const PROJECTS: &str = "/api/studio/projects";

fn member(kept: &[(&str, &str)]) -> Stage<Studio> {
    let user = User { id: "u1".into(), name: Some("Ada".into()), ..User::default() };
    Stage::new(Start::with(Some(user), kept))
}

/// A visitor is here only by a share link.
fn visitor() -> Stage<Studio> {
    Stage::new(Start::with(None, &[]))
}

fn pad(name: &str, phase: Phase, x: f64, y: f64) -> Msg {
    Msg::Pad(Pad { pad: name.into(), phase, x, y, w: 800.0, h: 100.0, shift: false })
}

fn press(stage: &mut Stage<Studio>, name: &str, x: f64, y: f64) {
    stage.send(pad(name, Phase::Down, x, y));
    stage.send(pad(name, Phase::Up, x, y));
}

fn key(stage: &mut Stage<Studio>, pad: &str, key: &str, alt: bool) {
    stage.send(Msg::PadKey { pad: pad.into(), key: key.into(), alt, shift: false });
}

fn clip_id(stage: &Stage<Studio>) -> String {
    stage.game.app.store.clips.iter().next().expect("a clip").id.clone()
}

#[test]
fn the_cover_is_what_the_studio_begins_with() {
    cover::<Studio>(&Path::new(env!("CARGO_MANIFEST_DIR")).join("cover.html"));
}

#[test]
fn a_member_makes_a_clip_and_edits_its_notes() {
    let mut stage = member(&[]);
    assert!(stage.html.contains("No tracks yet") && stage.html.contains("Click to initialize audio"));
    stage.press(&Msg::AddTrack(TrackType::Midi));
    let track = stage.game.app.store.tracks[0].id.clone();
    assert!(stage.html.contains("MIDI 1") && stage.html.contains("aria-label=\"Undo Add track\""));
    stage.press(&Msg::Tool(ToolMode::Draw));
    let lane = ["lane:", &track].concat();
    press(&mut stage, &lane, 10.0, 20.0);
    let clip = clip_id(&stage);
    assert!(stage.html.contains("data-clip"));
    stage.send(Msg::ClipOpen(clip.clone()));
    assert!(stage.game.app.store.active_view == ViewMode::PianoRoll);
    assert!(stage.html.contains("Note grid.") && stage.html.contains("0 notes"));

    // By finger, then by keyboard.
    press(&mut stage, "grid", 5.0, f64::from(127 - 60) * 16.0 + 4.0);
    assert_eq!(stage.game.app.store.clips.get(&clip).map(|c| c.notes().len()), Some(1));
    key(&mut stage, "grid", "Enter", false);
    assert!(stage.html.contains("2 notes"));
    key(&mut stage, "grid", "ArrowLeft", true);
    key(&mut stage, "grid", " ", false);
    assert!(stage.html.contains("1 note selected"));
    key(&mut stage, "grid", "ArrowUp", false);
    assert!(stage.html.contains("aria-label=\"Undo Transpose notes\""));
    stage.press(&Msg::Action("edit.undo".into()));
    assert!(stage.html.contains("Undid Transpose notes"));

    stage.press(&Msg::Tool(ToolMode::Select));
    stage.send(pad("grid", Phase::Down, 0.0, 0.0));
    stage.send(pad("grid", Phase::Move, 700.0, 2000.0));
    stage.send(pad("grid", Phase::Up, 700.0, 2000.0));
    assert!(stage.html.contains("2 notes selected"));
}

#[test]
fn the_mixer_the_ruler_and_the_dividers_answer_to_keys() {
    let mut stage = member(&[]);
    stage.press(&Msg::AddTrack(TrackType::Midi));
    let track = stage.game.app.store.tracks[0].id.clone();
    key(&mut stage, &["fader:", &track].concat(), "ArrowDown", false);
    assert!((stage.game.app.store.tracks[0].volume - 0.79).abs() < 1e-9);
    key(&mut stage, "fader:master", "Home", false);
    assert!(stage.html.contains("-∞ dB"));
    key(&mut stage, &["knob:", &track].concat(), "ArrowRight", false);
    assert!((stage.game.app.store.tracks[0].pan - 0.01).abs() < 1e-9);
    key(&mut stage, &["knob:", &track].concat(), "Enter", false);
    assert_eq!(stage.game.app.store.tracks[0].pan, 0.0);
    key(&mut stage, "ruler", "ArrowRight", false);
    assert!(stage.html.contains("1.1.25"));
    key(&mut stage, "split:bottom", "ArrowUp", false);
    assert!(stage.html.contains("height:37.0%"));
    stage.press(&Msg::Mute(track.clone()));
    stage.press(&Msg::Solo(track.clone()));
    stage.press(&Msg::Arm(track));
    assert!(stage.game.app.store.tracks[0].armed);
    stage.press(&Msg::Menu(PopMenu::Record));
    assert!(stage.html.contains("Count-in bar"));
    stage.press(&Msg::CountIn);
    assert!(!stage.game.app.store.settings.record_count_in);
    assert!(stage.stored["rmh-studio-settings"].contains("\"recordCountIn\":false"));
    // Audio is not recorded.
    stage.send(Msg::AddTrack(TrackType::Audio));
    let audio = stage.game.app.store.tracks[1].id.clone();
    stage.press(&Msg::Arm(audio));
    assert!(stage.html.contains("Recording is for MIDI tracks"));
    stage.wait(4_100.0);
    assert!(!stage.html.contains("Recording is for MIDI tracks"));
}

#[test]
fn drums_are_stepped_in() {
    let mut stage = member(&[]);
    stage.press(&Msg::View(ViewMode::Pattern));
    stage.press(&Msg::NewPattern);
    assert!(stage.html.contains("Kick") && stage.html.contains("Pattern 1"));
    stage.press(&Msg::Step(0, 4));
    assert!(stage.game.app.store.patterns[0].tracks[0].steps[4].active);
}

#[test]
fn a_shortcut_is_bound_anew_and_escape_leaves_it() {
    let mut stage = member(&[]);
    stage.press(&Msg::Settings);
    stage.press(&Msg::Rebind("tool.draw".into()));
    assert!(stage.html.contains("Press a key..."));
    stage.send(Msg::Rebound("Space".into()));
    assert!(stage.html.contains("Conflicts with: Play / Pause"));
    stage.press(&Msg::Rebind("tool.erase".into()));
    stage.key("Escape");
    assert!(!stage.html.contains("Press a key..."));
    stage.press(&Msg::ResetKeys);
    assert!(stage.game.app.store.settings.keybind_overrides.is_empty());
}

#[test]
fn the_account_is_opened_and_shared_from() {
    let mut stage = member(&[]);
    stage.press(&Msg::Menu(PopMenu::Projects));
    stage.press(&Msg::Open(OpenTab::Account));
    let project = json!({ "projects": [{ "id": "p1", "name": "Night take", "sizeBytes": 2000, "revision": 3, "updatedAt": "2026-12-01T00:00:00Z" }], "limit": 25 });
    assert!(stage.answer(PROJECTS, 200, project));
    stage.press(&Msg::OpenTab(OpenTab::Account));
    assert!(stage.html.contains("Night take") && stage.html.contains("1 of 25 projects"));
    stage.key("Escape");
    assert!(!stage.html.contains("aria-modal"));

    stage.press(&Msg::Menu(PopMenu::Projects));
    stage.press(&Msg::Show(Panel::Links));
    let shares = json!({ "shares": [{ "token": "abcDEF123_-abcDEF12345", "name": "Demo", "openCount": 2, "createdAt": "2026-12-01", "revoked": false }], "limit": 20 });
    assert!(stage.answer("/api/studio/shares", 200, shares));
    assert!(stage.html.contains("opened 2 times"));
    stage.press(&Msg::StopSharing("abcDEF123_-abcDEF12345".into(), "Demo".into()));
    stage.press(&Msg::Sure(true));
    assert!(stage.asked.iter().any(|a| a.method == "DELETE" && a.path == "/api/studio/shares/abcDEF123_-abcDEF12345"));
}

#[test]
fn a_shared_project_is_a_visitors_to_read_and_open() {
    let mut stage = visitor();
    assert!(!stage.html.contains("Shared project"));
    let token = "abcDEF123_-abcDEF12345";
    stage.game.app.session.share_token = Some(token.into());
    stage.send(Msg::RetryShared);
    let path = ["/api/studio/shares/", token].concat();
    assert!(stage.answer(&path, 404, json!({})));
    assert!(stage.html.contains("This link no longer works."));
    stage.send(Msg::RetryShared);
    let share = json!({ "share": { "name": "Demo", "sharerName": "Ada", "trackCount": 1, "missingSamples": 0, "data": {
        "id": "p", "name": "Demo", "bpm": 90, "timeSignature": [4, 4], "tracks": [], "clips": {}, "patterns": [], "masterVolume": 1 } } });
    assert!(stage.answer(&path, 200, share));
    assert!(stage.html.contains("Shared by Ada") && !stage.html.contains(">Report<"));
    stage.press(&Msg::OpenShared);
    assert_eq!(stage.game.app.store.project_name, "Demo");
    assert!(!stage.html.contains("aria-modal"));
    stage.press(&Msg::Menu(PopMenu::Projects));
    assert!(stage.html.contains("Sign in to keep projects on your account") && !stage.html.contains("Save to account"));
}

#[test]
fn a_mix_is_refused_with_nothing_on_it_and_named_as_typed() {
    let mut stage = member(&[]);
    stage.press(&Msg::Menu(PopMenu::Projects));
    stage.press(&Msg::OpenExport);
    assert!(stage.html.contains("There is nothing to export") && stage.html.contains("value=\"Untitled Project\""));
    stage.send(Msg::FileName("late night".into()));
    stage.key("Escape");
    assert!(!stage.html.contains("aria-modal"));
    stage.press(&Msg::Menu(PopMenu::Projects));
    stage.press(&Msg::ExportMidi);
    assert!(stage.html.contains("no MIDI or pattern notes"));
}

#[test]
fn a_challenge_is_entered_and_voted_on() {
    let mut stage = member(&[]);
    stage.press(&Msg::Challenges);
    let challenge = json!({ "id": "c1", "title": "Flip it", "brief": "", "sampleName": "horn", "sampleUrl": "/a.wav",
        "endsAt": "2027-01-01T00:00:00Z", "votingEndsAt": "2027-01-02T00:00:00Z", "phase": "open", "entryCount": 1 });
    assert!(stage.answer("/api/studio/challenges", 200, json!({ "challenges": [challenge] })));
    stage.press(&Msg::Challenge("c1".into()));
    let mut detail = challenge.clone();
    detail["entries"] = json!([]);
    assert!(stage.answer("/api/studio/challenges/c1", 200, detail));
    stage.send(Msg::EntryTitle("Mine".into()));
    stage.send(Msg::EntryLink("https://example.test/a".into()));
    stage.press(&Msg::Submit);
    let sent = stage.asked.iter().find(|a| a.path == "/api/studio/challenges/c1/entry").expect("sent").sent();
    assert_eq!(sent, json!({ "title": "Mine", "linkUrl": "https://example.test/a" }));
    assert!(stage.answer("/api/studio/challenges/c1/entry", 200, json!({})));
    assert!(stage.html.contains("Entry submitted"));
}

#[test]
fn a_phone_has_tabs_and_a_shut_transport() {
    let mut stage = member(&[]);
    stage.send(Msg::Mobile(true));
    assert!(stage.html.contains("Arrange") && !stage.html.contains("Audio Ready"));
    stage.press(&Msg::Tab(MobileTab::Samples));
    assert!(stage.html.contains("My Samples"));
    stage.press(&Msg::Tab(MobileTab::Settings));
    assert!(stage.html.contains("Keyboard Shortcuts"));
    stage.press(&Msg::Tab(MobileTab::Drums));
    assert!(stage.html.contains("No patterns yet"));
    stage.press(&Msg::Expand);
    assert!(stage.html.contains("Projects"));
    stage.send(Msg::Heard(Event::AudioReady(48_000.0)));
}

#[test]
fn anything_pressed_in_any_order_draws_a_page() {
    let mut seen = std::collections::BTreeSet::new();
    for seed in 0..60 {
        let mut stage = member(&[]);
        let mut dice = seed;
        stage.send(Msg::AddTrack(TrackType::Midi));
        for step in 0..150 {
            let all = stage.presses();
            let at = (mulberry32(&mut dice) * all.len() as f64) as usize;
            if let Some(msg) = all.get(at) {
                stage.press_text(msg);
            }
            if step % 7 == 0 {
                stage.key("Escape");
            }
            if step % 11 == 0 {
                stage.wait(5_000.0);
            }
            for (name, mark) in [
                ("piano", "no-clip"),
                ("mixer", "data-key=\"mixer\""),
                ("drums", "patterns"),
                ("keys", "keybinds"),
                ("samples", "data-key=\"samples\""),
                ("dialog", "aria-modal"),
            ] {
                if stage.html.contains(mark) {
                    seen.insert(name);
                }
            }
        }
        assert!(!stage.html.is_empty() && !act(&Msg::CloseMenu).is_empty());
    }
    assert_eq!(seen.len(), 6, "{seen:?}");
}

#[test]
fn the_name_is_the_catalogs() {
    assert_eq!(<Studio as Game>::ID, "studio");
}
