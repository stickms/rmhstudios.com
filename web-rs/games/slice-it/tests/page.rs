//! The game as a player has it: pages, presses and keys, without a browser.

use std::collections::BTreeSet;
use std::path::Path;

use kit::cx::User;
use kit::headless::{Stage, cover};
use kit::js::mulberry32;
use kit::tape::{Command, Track};
use kit::{Start, act};
use serde_json::{Value, json};
use slice_it::ui::settings::panel::{self, Range, Slot};
use slice_it::ui::{Msg, SliceIt, calibration, library, menu, play};

const SAVED: &str = "slice-it-storage";

fn member() -> Option<User> {
    Some(User { id: "u1".into(), name: Some("Ada".into()), ..User::default() })
}

fn of(msg: menu::Msg) -> Msg {
    Msg::Menu(msg)
}

fn set(msg: panel::Msg) -> Msg {
    of(menu::Msg::Panel(msg))
}

fn tap(msg: calibration::Msg) -> Msg {
    of(menu::Msg::Calibration(msg))
}

/// The settings as they were last written.
fn kept(stage: &Stage<SliceIt>) -> Value {
    serde_json::from_str::<Value>(&stage.stored[SAVED]).unwrap()
}

/// From the list to the results, through every part.
#[test]
fn a_picked_song_is_played_and_its_score_sent() {
    let mut stage = Stage::<SliceIt>::new(Start::with(member(), &[]));
    let song = json!({
        "id": "s1", "title": "One", "artist": "A", "audioUrl": "/a.ogg", "bpm": 120, "duration": 3, "runToken": "r",
        "analysisData": { "id": "s1", "bpm": 120, "analysisVersion": 4,
            "slices": [{ "id": "n1", "time": 1.0, "type": "STANDARD", "lane": 0 }] },
    });
    let list = stage.asked.iter().find(|asked| asked.path.starts_with("/api/slice-it/songs?")).unwrap().path.clone();
    assert!(stage.answer(&list, 200, json!({ "songs": [song.clone()], "nextCursor": null, "total": 1 })));
    stage.press(&Msg::Library(library::Msg::Pick("s1".into())));
    assert!(stage.html.contains("slice-rec") && stage.html.contains("slice-prec"), "the record, and the phone's");
    assert!(stage.html.contains("data-auto"), "a tablet's sheet opens with the pick");
    stage.press_text(r#"{"Library":{"Details":"Start"}}"#);
    assert!(stage.html.contains("data-slice-screen=\"play\""));
    assert!(stage.answer("/api/slice-it/songs/s1?difficulty=normal", 200, song));
    stage.music.track = Track::Ready;
    stage.music.duration = 3.0;
    stage.loaded();
    for _ in 0..3 {
        stage.wait(1000.0);
    }
    assert!(stage.tape.iter().any(|command| matches!(command, Command::Play(_))));
    (stage.music.begun, stage.music.playing, stage.music.at) = (true, true, 1.0);
    stage.wait(100.0);
    stage.key(" ");
    stage.send(Msg::Play(play::Msg::Press(0)));
    stage.music.at = 3.0;
    stage.frame();
    assert!(stage.html.contains("slice-results"));
    let sent = stage.asked.iter().find(|asked| asked.path == "/api/slice-it/score").unwrap().sent();
    assert_eq!((&sent["songId"], &sent["runToken"], &sent["notesResolved"]), (&json!("s1"), &json!("r"), &json!(1)));
    assert!(sent["score"].as_f64().unwrap() > 0.0);
    assert!(stage.answer("/api/slice-it/score", 200, json!({ "isNewBest": true })));
    stage.press(&Msg::Play(play::Msg::Menu));
    assert!(stage.html.contains("data-slice-screen=\"menu\"") && stage.html.contains("slice-nav--box"));
}

#[test]
fn the_cover_is_what_the_menu_begins_with() {
    cover::<SliceIt>(&Path::new(env!("CARGO_MANIFEST_DIR")).join("cover.html"));
    let begins = "<div class=\"slice-theme min-h-svh\"><div class=\"slice-theme contents\">";
    assert!(Stage::<SliceIt>::new(Start::default()).html.starts_with(begins));
}

#[test]
fn a_visitor_meets_the_sign_in_wall() {
    let stage = Stage::<SliceIt>::new(Start::default());
    assert!(stage.html.contains("slice-auth") && stage.html.contains("href=\"/login\""));
    assert!(stage.html.contains("href=\"/games\""));
}

#[test]
fn a_member_finds_the_menu_and_its_places() {
    let mut stage = Stage::<SliceIt>::new(Start::with(member(), &[]));
    assert!(!stage.html.contains("slice-auth"));
    assert!(stage.html.contains("slice-nav--box") && stage.html.contains("Slice through every beat."));
    stage.press(&of(menu::Msg::Go(menu::Solo::Daily)));
    assert_eq!(stage.game.menu.solo, menu::Solo::Daily);
    // A second press goes back.
    stage.press(&of(menu::Msg::Go(menu::Solo::Daily)));
    assert_eq!(stage.game.menu.solo, menu::Solo::Library);
    stage.press(&of(menu::Msg::Go(menu::Solo::Setlists)));
    assert_eq!(stage.game.menu.solo, menu::Solo::Setlists);
}

#[test]
fn settings_are_kept_as_react_keeps_them() {
    let mut stage = Stage::<SliceIt>::new(Start::with(member(), &[]));
    stage.press(&of(menu::Msg::Settings));
    assert!(stage.html.contains("System Configuration"));
    stage.send(set(panel::Msg::Slide(Range::Master, "40".into())));
    stage.send(set(panel::Msg::Slide(Range::Speed, "1.75".into())));
    stage.press(&set(panel::Msg::Offset(5)));
    stage.press(&set(panel::Msg::QuantColors));
    let state = &kept(&stage)["state"];
    assert_eq!(kept(&stage)["version"], 10);
    assert_eq!(state["volume"].as_f64(), Some(40.0));
    assert_eq!(state["scrollSpeed"].as_f64(), Some(1.8));
    assert_eq!(state["inputOffset"].as_f64(), Some(5.0));
    assert_eq!(state["quantColors"], json!(false));
    assert_eq!(state["keybinds"], json!({ "lane1": "ArrowLeft", "lane2": "ArrowRight" }));

    // A key is waited for, and the next one is the lane's.
    stage.press(&set(panel::Msg::Listen(Slot::Lane(0))));
    stage.key("a");
    assert_eq!(kept(&stage)["state"]["keybinds"]["lane1"], "a");
    stage.press(&set(panel::Msg::Listen(Slot::Extra(1))));
    stage.key("a");
    assert_eq!(kept(&stage)["state"]["extraBinds"], json!([[], ["a"]]));
    assert!(stage.html.contains("so Lane B never sees it"));
    stage.press(&set(panel::Msg::Unbind(1, "a".into())));
    assert_eq!(kept(&stage)["state"]["extraBinds"], json!([[], []]));
    // Escape gives up.
    stage.press(&set(panel::Msg::Listen(Slot::Lane(1))));
    stage.key("Escape");
    assert_eq!(kept(&stage)["state"]["keybinds"]["lane2"], "ArrowRight");

    stage.send(set(panel::Msg::PresetName("Practice".into())));
    stage.press(&set(panel::Msg::PresetSave));
    let id = kept(&stage)["state"]["modifierPresets"][0]["id"].as_str().unwrap().to_owned();
    stage.press(&set(panel::Msg::PresetApply(id.clone())));
    stage.press(&set(panel::Msg::PresetDelete(id)));
    assert_eq!(kept(&stage)["state"]["modifierPresets"], json!([]));

    stage.press(&set(panel::Msg::HitSound("tick.wav".into())));
    assert!(stage.html.contains("animate-spin"));
    stage.wait(400.0);
    stage.wait(400.0);
    assert_eq!(kept(&stage)["state"]["hitSound"], "tick.wav");
    stage.press(&set(panel::Msg::Close));
    assert!(!stage.html.contains("System Configuration"));
}

#[test]
fn an_older_save_is_brought_up_and_written_back() {
    let old = json!({ "state": { "volume": 30, "audioOffset": 120, "mirror": true, "later": 1 }, "version": 8 });
    let old = old.to_string();
    let stage = Stage::<SliceIt>::new(Start::with(member(), &[(SAVED, &old)]));
    let saved = kept(&stage);
    assert_eq!(saved["version"], 10);
    assert_eq!(saved["state"]["volume"].as_f64(), Some(30.0));
    assert_eq!(saved["state"]["audioOffset"].as_f64(), Some(0.0));
    assert_eq!(saved["state"]["musicVolume"].as_f64(), Some(100.0));
    assert!(saved["state"].get("mirror").is_none());
}

#[test]
fn taps_are_averaged_as_react_averages_them() {
    let mut stage = Stage::<SliceIt>::new(Start::with(member(), &[]));
    stage.press(&of(menu::Msg::Settings));
    stage.press(&set(panel::Msg::Calibrate));
    assert!(stage.html.contains("AUDIO CALIBRATION"));
    stage.press(&tap(calibration::Msg::Start));
    // With no Web Audio a click is heard as it is made: at 0, 500, 1000.
    stage.wait(40.0);
    stage.key(" ");
    stage.wait(530.0);
    stage.key(" ");
    // Early for the next beat counts backwards.
    stage.wait(400.0);
    stage.key(" ");
    // 40, 70, -30.
    assert!(stage.html.contains("Average Offset: 27ms"), "{}", stage.html);
    stage.press(&tap(calibration::Msg::Stop));
    assert!(stage.html.contains("Calibration stopped."));
    let beats = stage.sounds.len();
    stage.wait(2_000.0);
    assert_eq!(stage.sounds.len(), beats, "no click after stop");
    stage.press(&tap(calibration::Msg::Save));
    assert_eq!(kept(&stage)["state"]["audioOffset"].as_f64(), Some(27.0));
    assert!(!stage.html.contains("AUDIO CALIBRATION"));
}

/// Presses anything a page offers, answering nothing or with a refusal: every screen draws.
#[test]
fn anything_can_be_pressed_in_any_order() {
    let mut seen = BTreeSet::new();
    for seed in 0..16 {
        let mut dice = seed + 3;
        let mut stage = Stage::<SliceIt>::new(Start::with(member(), &[]));
        let list =
            stage.asked.iter().find(|asked| asked.path.starts_with("/api/slice-it/songs?")).unwrap().path.clone();
        let songs = json!([{ "id": "s1", "title": "One", "artist": "A", "audioUrl": "/a.ogg" }]);
        stage.answer(&list, 200, json!({ "songs": songs.clone(), "total": 1 }));
        for _ in 0..400 {
            let mut presses = stage.presses();
            // A song that is loading has nothing to press, as in React: what it waits for is then refused.
            if presses.is_empty() {
                while let Some(path) = stage.asked.first().map(|asked| asked.path.clone()) {
                    stage.answer(&path, 500, Value::Null);
                }
                stage.wait(1_000.0);
                presses = stage.presses();
            }
            assert!(!presses.is_empty(), "a page with no way on: {}", stage.html);
            let press = presses[(mulberry32(&mut dice) * presses.len() as f64) as usize].clone();
            // A message that waits for a field's text is only sent by the field.
            if press.contains("$value") {
                continue;
            }
            stage.press_text(&press);
            stage.wait(mulberry32(&mut dice) * 700.0);
            for (mark, name) in [
                ("System Configuration", "settings"),
                ("AUDIO CALIBRATION", "calibration"),
                ("data-slice-screen=\"play\"", "run"),
                ("slice-rec__title", "record"),
            ] {
                if stage.html.contains(mark) {
                    seen.insert(name);
                }
            }
            if let Some(path) = stage.asked.first().map(|asked| asked.path.clone()) {
                // The list is answered each time, or the first search would take the song away for good.
                if path.starts_with("/api/slice-it/songs?") {
                    stage.answer(&path, 200, json!({ "songs": songs, "total": 1 }));
                } else {
                    stage.answer(&path, 500, Value::Null);
                }
            }
        }
    }
    let all = ["calibration", "record", "run", "settings"];
    assert!(all.iter().all(|name| seen.contains(name)), "{seen:?}");
}

#[test]
fn a_message_reads_as_it_was_written() {
    for msg in [of(menu::Msg::Versus), set(panel::Msg::Listen(Slot::Extra(1))), tap(calibration::Msg::Tap)] {
        let text = act(&msg);
        assert_eq!(act(&kit::json::read::<Msg>(&text).unwrap()), text);
    }
}
