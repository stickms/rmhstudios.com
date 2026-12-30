//! A run without a browser: the load, the count, the notes, the results and the score that is sent.

use kit::Start;
use kit::cx::User;
use kit::headless::Stage;
use kit::tape::{Command, Samples, Track};
use serde_json::json;

use super::Msg;
use crate::ui::{Intent, Msg as Root, SliceIt};

fn play(msg: Msg) -> Root {
    Root::Play(msg)
}

/// A member whose solo run of a one-note song has been asked for, loaded and counted in.
fn begun() -> Stage<SliceIt> {
    let user = User { id: "u1".into(), ..User::default() };
    let mut stage = Stage::<SliceIt>::new(Start::with(Some(user), &[]));
    stage.game.shared.ask(Intent::StartRun { song_id: "s1".into(), chart_id: None, multiplayer: false });
    // Any message carries the intent out.
    stage.send(play(Msg::Nothing));
    let song = json!({
        "id": "s1", "title": "One", "artist": "A", "audioUrl": "/a.ogg", "bpm": 120, "runToken": "r",
        "analysisData": { "id": "s1", "bpm": 120, "analysisVersion": 4,
            "slices": [{ "id": "n1", "time": 1.0, "type": "STANDARD", "lane": 0 }] },
    });
    assert!(stage.answer("/api/slice-it/songs/s1?difficulty=normal", 200, song));
    assert!(stage.tape.contains(&Command::Load("/a.ogg".into())));
    stage.music.track = Track::Ready;
    stage.music.duration = 3.0;
    stage.loaded();
    for _ in 0..3 {
        stage.wait(1000.0);
    }
    assert!(stage.tape.iter().any(|command| matches!(command, Command::Play(_))));
    stage
}

#[test]
fn a_finished_run_sends_its_score_once() {
    let mut stage = begun();
    stage.music.begun = true;
    stage.music.playing = true;
    stage.music.at = 1.0;
    stage.wait(100.0);
    stage.send(play(Msg::Press(0)));
    stage.music.at = 3.0;
    stage.frame();
    assert!(stage.html.contains("slice-results"));
    let sent = stage.asked.iter().find(|asked| asked.path == "/api/slice-it/score").map(|asked| asked.sent());
    let sent = sent.unwrap_or_default();
    assert_eq!((&sent["songId"], &sent["runToken"], &sent["notesResolved"]), (&json!("s1"), &json!("r"), &json!(1)));
    assert!(sent.get("practiceAids").is_none() && sent.get("chartId").is_none());
    assert!(stage.answer("/api/slice-it/score", 200, json!({ "isNewBest": true, "previousBest": 1 })));
    assert!(stage.html.contains("slice-results__best"));
    assert!(stage.asked.iter().any(|asked| asked.path == "/api/slice-it/replay"));
    stage.press(&play(Msg::Menu));
    assert!(!super::on(&stage.game.play, &stage.game.shared));
}

#[test]
fn a_paused_run_offers_its_controls_and_quits() {
    let mut stage = begun();
    stage.send(play(Msg::Escape));
    assert!(stage.html.contains("PAUSED"));
    stage.press(&play(Msg::Offset(5)));
    stage.press(&play(Msg::Listen(0)));
    stage.send(play(Msg::Captured("KeyQ".into())));
    assert_eq!(stage.game.shared.settings.keybinds.lane1, "KeyQ");
    stage.press(&play(Msg::Resume));
    stage.press(&play(Msg::Gear));
    stage.press(&play(Msg::Quit));
    assert!(!stage.html.contains("slice-canvas-root"));
}

#[test]
fn a_song_with_no_chart_is_analysed_posted_back_and_played() {
    let user = User { id: "u1".into(), ..User::default() };
    let mut stage = Stage::<SliceIt>::new(Start::with(Some(user), &[]));
    stage.game.shared.ask(Intent::StartRun { song_id: "s1".into(), chart_id: None, multiplayer: false });
    stage.send(play(Msg::Nothing));
    let song = json!({ "id": "s1", "title": "One", "artist": "A", "audioUrl": "/a.ogg", "bpm": 0 });
    assert!(stage.answer("/api/slice-it/songs/s1?difficulty=normal", 200, song));
    stage.music.track = Track::Ready;
    stage.music.duration = 8.0;
    // A click every half second.
    let clicks = (0..8 * 22050).map(|i| if i % 11025 < 100 { 0.8 } else { 0.0 }).collect();
    stage.samples = Some(Samples { rate: 22050.0, channels: vec![clicks] });
    stage.loaded();
    stage.wait(50.0);
    let sent = stage.asked.iter().find(|asked| asked.path == "/api/slice-it/songs/s1/patch-analysis");
    let sent = sent.map(|asked| asked.sent()).unwrap_or_default();
    let map = &sent["analysisData"];
    assert_eq!(
        (&map["id"], &map["audioUrl"], &map["analysisVersion"].as_f64()),
        (&json!("s1"), &json!(""), &Some(4.0))
    );
    assert!(map["slices"]["normal"].as_array().is_some_and(|notes| !notes.is_empty()));
    for _ in 0..3 {
        stage.wait(1000.0);
    }
    assert!(stage.tape.iter().any(|command| matches!(command, Command::Play(_))));
}
