//! The game as a player has it: pages, presses and keys, without a browser.

use std::collections::BTreeSet;
use std::path::Path;

use kit::cx::{Hands, User};
use kit::headless::{Stage, cover};
use kit::js::mulberry32;
use kit::{Game, Start, act};
use nightrail::engine::game::{Input, Mode, Phase, Run, create};
use nightrail::engine::save::{KEY, META_KEY, Row, Unlocks, write_body};
use nightrail::engine::tables::Direction;
use nightrail::engine::{FIXED_STEP, LEVELS, level};
use nightrail::ui::scene::{Look, World};
use nightrail::ui::{Msg, Nightrail, Screen, Trick};
use serde_json::json;

const SAVE: &str = "/api/game-saves/nightrail";
const BOARD: &str = "/api/games/nightrail/leaderboard?limit=10";
const SCORE: &str = "/api/games/nightrail/score";
const ASSIST: &str = "/api/games/nightrail/assist-run";

type Play = Stage<Nightrail>;

fn member() -> User {
    User { id: "u1".into(), name: Some("Ada".into()), handle: Some("ada".into()), image: None }
}

fn signed_in(kept: &[(&str, &str)]) -> Play {
    Stage::new(Start::with(Some(member()), kept))
}

fn ride(stage: &mut Play, id: u8) {
    stage.press(&Msg::Show(Screen::LevelSelect));
    stage.press(&Msg::Start(id));
    assert!(stage.answer(ASSIST, 200, json!({ "profile": { "ranked": true, "holdToPress": false, "speedFloor": 1, "calmVisuals": false, "colorSafe": false, "noTimedInput": false } })));
    assert_eq!(stage.game.screen, Screen::Playing);
}

/// Frames at `rate` for `secs`, holding what `hands` holds.
fn frames(stage: &mut Play, rate: f64, secs: f64) {
    for _ in 0..(secs * rate).round() as usize {
        stage.now += 1000.0 / rate;
        stage.frame();
    }
}

fn hold(stage: &mut Play, keys: &[&str]) {
    stage.hands = Hands { keys: keys.iter().map(|k| (*k).to_owned()).collect(), ..Hands::default() };
}

#[test]
fn what_stands_before_the_script_is_the_first_thing_drawn() {
    cover::<Nightrail>(&Path::new(env!("CARGO_MANIFEST_DIR")).join("cover.html"));
}

#[test]
fn a_visitor_reads_the_tricks_and_is_asked_to_sign_in() {
    let mut stage: Play = Stage::new(Start::with(None, &[]));
    assert!(stage.html.contains("NIGHTRAIL") && stage.html.contains("Sign In to Play"));
    // No request of their own, and no way to ride.
    assert!(stage.asked.iter().all(|asked| asked.path == BOARD));
    stage.answer(BOARD, 200, json!({ "entries": [{ "rank": 1, "username": "<b>", "score": 12345, "userId": "x" }] }));
    assert!(stage.html.contains("&lt;b&gt;") && stage.html.contains("12,345"));
    stage.send(Msg::Show(Screen::LevelSelect));
    stage.send(Msg::Start(1));
    assert_eq!(stage.game.screen, Screen::Menu);
    stage.press(&Msg::Show(Screen::Tricktionary));
    for said in ["Lantern Drop", "Nightshift Spin", "0.90s", "850", "Ladder Kick"] {
        assert!(stage.html.contains(said), "{said}");
    }
    stage.press(&Msg::Show(Screen::Menu));
    stage.press(&Msg::Login);
    assert_eq!(stage.gone.as_deref(), Some("/login"));
    assert!(stage.html.contains("href=\"/games\""));
}

#[test]
fn a_member_finds_their_lines_from_here_and_from_the_account() {
    let kept = [(KEY, "[1,3]"), (META_KEY, "{\"owner\":\"u1\",\"at\":1}")];
    let mut stage = signed_in(&kept);
    assert!(stage.game.unlocked.has(3) && !stage.game.unlocked.has(2));
    assert!(stage.answer(
        SAVE,
        200,
        json!({ "saveData": [1, 2, "junk", 9, 2.5], "updatedAt": "2026-01-02T03:04:05.000Z" })
    ));
    assert_eq!(stage.game.unlocked.list(), [1, 2, 3]);
    assert_eq!(stage.stored[KEY], "[1,2,3]");
    // The account is caught up, and only over the row that was read.
    let sent = stage.asked.iter().find(|asked| asked.path == SAVE).expect("a write");
    assert_eq!(sent.method, "POST");
    assert_eq!(sent.sent(), json!({ "saveData": [1, 2, 3], "expectedUpdatedAt": "2026-01-02T03:04:05.000Z" }));
    // Another device wrote meanwhile: nothing more is sent.
    assert!(stage.answer(SAVE, 409, json!({ "error": "Save changed elsewhere" })));
    assert!(!stage.asked.iter().any(|asked| asked.path == SAVE));
}

#[test]
fn an_account_that_cannot_be_read_is_not_written_over() {
    for (status, body) in
        [(500, json!({})), (401, json!({})), (0, json!({})), (200, json!({ "saveData": [1], "updatedAt": "never" }))]
    {
        let mut stage = signed_in(&[(KEY, "[1,2]")]);
        assert!(stage.answer(SAVE, status, body));
        assert!(!stage.asked.iter().any(|asked| asked.path == SAVE), "{status}");
        assert_eq!(stage.game.unlocked.list(), [1, 2]);
    }
    assert!(write_body(Unlocks::default(), &Row::Unknown).is_none());
}

#[test]
fn another_members_copy_is_not_read() {
    let kept = [(KEY, "[1,2,3,4,5]"), (META_KEY, "{\"owner\":\"someone\",\"at\":1}")];
    let mut stage = signed_in(&kept);
    assert_eq!(stage.game.unlocked.list(), [1]);
    assert!(stage.answer(SAVE, 200, json!({ "saveData": null, "updatedAt": null })));
    assert!(!stage.asked.iter().any(|asked| asked.path == SAVE), "nothing of theirs is written for this member");
    // What is not a list is the first line.
    assert_eq!(Unlocks::parse("{\"a\":1}"), Some(Unlocks::default()));
    assert_eq!(Unlocks::parse("not json"), None);
}

/// Rides to the end, steering nowhere. Line 1 has its crates to lose, so give it plenty.
fn to_the_end(stage: &mut Play, cargo: i32) {
    stage.game.run.train.cargo = cargo;
    stage.game.run.train.max_cargo = cargo;
    for _ in 0..600 {
        frames(stage, 60.0, 1.0);
        if stage.game.screen != Screen::Playing {
            return;
        }
    }
    panic!("the run does not end");
}

#[test]
fn a_delivery_opens_the_next_line_and_is_scored() {
    let mut stage = signed_in(&[]);
    assert!(stage.answer(SAVE, 200, json!({ "saveData": null, "updatedAt": null })));
    ride(&mut stage, 1);
    assert!(stage.html.contains("countdown-value") && stage.html.contains("Trick pad"));
    assert!(stage.game.playing());
    frames(&mut stage, 60.0, 4.0);
    assert!(stage.html.contains("data-hud=\"speed\"") && !stage.html.contains("countdown-value"));
    to_the_end(&mut stage, 99);
    assert_eq!(stage.game.screen, Screen::RunComplete);
    assert!(stage.html.contains("DELIVERED") && stage.html.contains("Score submitted!"));
    assert_eq!(stage.stored[KEY], "[1,2]");
    let write = stage.asked.iter().find(|asked| asked.path == SAVE).expect("the line is written");
    assert_eq!(write.sent(), json!({ "saveData": [1, 2], "expectedUpdatedAt": null }));
    let score = stage.asked.iter().find(|asked| asked.path == SCORE).expect("the score");
    let sent = score.sent();
    let stats = stage.game.stats.clone().unwrap();
    assert_eq!(
        sent,
        json!({ "score": stats.score as i64, "progress": stats.distance as i64, "durationMs": stats.time_ms as i64,
                "username": "ada", "meta": { "level": 1 } })
    );
    // Within what the catalog lets the server take.
    assert!(
        stats.score <= 4_000_000.0 && stats.score / (stats.time_ms / 1000.0) <= 12_000.0 && stats.time_ms >= 5_000.0
    );
    // Another device had opened more: they are read, folded in and written once more.
    assert!(stage.answer(SAVE, 409, json!({})));
    assert!(stage.answer(SAVE, 200, json!({ "saveData": [1, 4], "updatedAt": "2026-01-02T03:04:05.000Z" })));
    let write = stage.asked.iter().find(|asked| asked.path == SAVE).expect("written again");
    assert_eq!(write.sent(), json!({ "saveData": [1, 2, 4], "expectedUpdatedAt": "2026-01-02T03:04:05.000Z" }));

    assert!(stage.answer(SCORE, 200, json!({ "success": true, "ranked": false, "moment": { "kind": "pb", "score": stats.score, "previous": 100, "rank": 4 } })));
    for said in ["Not ranked: assists were on.", "New personal best", "Rank #4", "past your last one"] {
        assert!(stage.html.contains(said), "{said}");
    }
    stage.press(&Msg::ShareOpen);
    assert!(stage.html.contains("aria-modal=\"true\""));
    assert!(stage.answer("/api/moments", 200, json!({ "id": "m", "url": "https://x.test/m/1" })));
    stage.press(&Msg::ShareCopy);
    assert_eq!(stage.game.wants.copy.as_deref(), Some("https://x.test/m/1"));
    stage.press(&Msg::ShareFeed);
    assert!(stage.gone.as_deref().unwrap().ends_with("url=https%3A%2F%2Fx.test%2Fm%2F1"));
    stage.press(&Msg::ShareClose);
    stage.press(&Msg::DismissMoment);
    assert!(!stage.html.contains("result-moment"));

    // The biggest combo of the run goes up for the week's vote.
    stage.game.stats.as_mut().unwrap().best_combo = 900.0;
    stage.game.stats.as_mut().unwrap().best_combo_chain =
        Some(vec![kit::data::Text("Signal Flare"), kit::data::Text("Drift")]);
    stage.game.stats.as_mut().unwrap().best_combo_multiplier = Some(2.04);
    stage.send(Msg::DismissMoment);
    stage.press(&Msg::EnterTrick);
    let asked = stage.asked.iter().find(|asked| asked.path == "/api/nightrail/tricks").expect("a trick");
    assert_eq!(asked.sent(), json!({ "level": 1, "score": 900, "multiplier": 2, "chain": ["Signal Flare", "Drift"] }));
    assert!(stage.answer("/api/nightrail/tricks", 422, json!({ "error": "score-not-recorded" })));
    assert!(stage.html.contains("Try again in a moment") && stage.game.trick == Trick::Idle);
    stage.press(&Msg::EnterTrick);
    assert!(stage.answer("/api/nightrail/tricks", 200, json!({ "id": "t", "kept": true })));
    assert!(stage.html.contains("bigger trick") && stage.game.trick == Trick::Done);

    stage.press(&Msg::Restart);
    assert!(stage.answer(ASSIST, 500, json!({})));
    assert_eq!((stage.game.screen, stage.game.run.level.id, stage.game.run.assist.active), (Screen::Playing, 1, false));
}

#[test]
fn a_wreck_is_scored_and_opens_nothing() {
    let mut stage = signed_in(&[]);
    ride(&mut stage, 1);
    to_the_end(&mut stage, 1);
    assert_eq!(stage.game.screen, Screen::Crashed);
    assert!(stage.html.contains("CARGO LOST") && !stage.game.unlocked.has(2));
    assert!(stage.asked.iter().any(|asked| asked.path == SCORE));
}

/// The same hands at the same times give the same run on a screen of 60, 120, 144 or 240 frames.
#[test]
fn every_screen_rides_the_same_run() {
    let script: [(&[&str], f64); 7] = [
        (&[], 3.5),
        (&["KeyA"], 0.5),
        (&["Space"], 0.4),
        (&["ArrowUp"], 0.6),
        (&["ShiftLeft", "KeyW"], 2.0),
        (&["KeyD"], 0.25),
        (&[], 2.75),
    ];
    let runs: Vec<(u32, i64, Phase, Vec<u32>)> = [60.0, 120.0, 144.0, 240.0]
        .into_iter()
        .map(|rate| {
            let mut stage = signed_in(&[]);
            ride(&mut stage, 1);
            let mut rails = Vec::new();
            for (keys, secs) in script {
                hold(&mut stage, keys);
                frames(&mut stage, rate, secs);
                rails.push(stage.game.run.train.rail);
            }
            let run = &stage.game.run;
            (run.train.rail, run.train.s.round() as i64, run.phase, rails)
        })
        .collect();
    let first = &runs[0];
    assert_eq!(first.3, [1, 0, 0, 0, 0, 1, 1], "a press moves one rail");
    for other in &runs[1..] {
        assert_eq!((other.0, other.2, &other.3), (first.0, first.2, &first.3));
        // A frame's length apart at the ends of each hold.
        assert!((other.1 - first.1).abs() <= 3, "{runs:?}");
    }
}

#[test]
fn keys_and_thumbs_drive_and_pause() {
    let mut stage = signed_in(&[]);
    ride(&mut stage, 1);
    frames(&mut stage, 60.0, 3.5);
    stage.game.pads.borrow_mut().down(1, Some("jump"), false, 0.0, 0.0);
    frames(&mut stage, 60.0, 0.3);
    stage.game.pads.borrow_mut().up(1, 0.0, 0.0);
    frames(&mut stage, 60.0, 0.05);
    assert_eq!(stage.game.run.train.mode, Mode::Airborne);
    stage.game.pads.borrow_mut().down(2, Some("pad"), false, 50.0, 50.0);
    stage.game.pads.borrow_mut().moved(2, 50.0, 10.0);
    frames(&mut stage, 60.0, 0.05);
    assert_eq!(stage.game.run.train.trick.map(|t| t.direction), Some(Direction::Up));

    stage.key("Escape");
    frames(&mut stage, 60.0, 0.2);
    assert_eq!(stage.game.run.phase, Phase::Paused);
    assert!(stage.html.contains("PAUSED") && !stage.game.playing());
    stage.key("Escape");
    assert_eq!(stage.game.run.phase, Phase::Playing);
    stage.key("Escape");
    stage.press(&Msg::Resume);
    assert_eq!(stage.game.run.phase, Phase::Playing);
    stage.send(stage.game.away().unwrap());
    assert_eq!(stage.game.run.phase, Phase::Paused);
    stage.press(&Msg::Resume);
    stage.game.pads.borrow_mut().blurred = true;
    frames(&mut stage, 60.0, 0.1);
    assert_eq!(stage.game.run.phase, Phase::Paused);
    stage.press(&Msg::Resume);

    stage.press(&Msg::PhotoOpen);
    assert!(stage.html.contains("Take photo") && !stage.html.contains("data-hud"));
    assert_eq!(stage.game.run.phase, Phase::Paused);
    stage.send(Msg::PhotoCam(3, "999".into()));
    stage.press(&Msg::PhotoLook(1));
    stage.press(&Msg::PhotoTake);
    let photo = stage.game.photo.as_ref().unwrap();
    assert_eq!((photo.camera.fov, photo.look, photo.busy, stage.game.wants.photo), (100.0, 1, true, true));
    stage.key("Escape");
    assert!(stage.game.photo.is_none() && stage.html.contains("data-hud"));
}

#[test]
fn assists_slow_the_run_and_say_so() {
    let mut stage = signed_in(&[]);
    assert!(stage.answer(
        "/api/settings/game-assists",
        200,
        json!({ "assists": { "speedFloor": 0.5 }, "honouredBy": [] })
    ));
    assert!(stage.html.contains("assist-start-notice"));
    stage.press(&Msg::Show(Screen::LevelSelect));
    stage.press(&Msg::Start(1));
    // A second press while the first is in flight does nothing.
    stage.press(&Msg::Start(1));
    assert_eq!(stage.asked.iter().filter(|asked| asked.path == ASSIST).count(), 1);
    assert!(stage.answer(ASSIST, 200, json!({ "profile": { "ranked": false, "holdToPress": true, "speedFloor": 0.5, "calmVisuals": true, "colorSafe": true, "noTimedInput": true } })));
    assert!(stage.html.contains("nightrail-assist-line"));
    frames(&mut stage, 60.0, 10.0);
    assert!(stage.game.run.train.speed <= stage.game.run.level.max_speed * 0.5);
}

#[test]
fn anything_pressed_in_any_order() {
    let mut dice = 11;
    let mut seen = BTreeSet::new();
    let mut stage = signed_in(&[(KEY, "[1,2,3,4,5]")]);
    for _ in 0..3000 {
        let presses = stage.presses();
        let ways: Vec<&String> = presses.iter().filter(|p| **p != act(&Msg::Login)).collect();
        if !ways.is_empty() && mulberry32(&mut dice) < 0.3 {
            let press = ways[(mulberry32(&mut dice) * ways.len() as f64) as usize].clone();
            stage.press_text(&press);
        }
        stage.answer(ASSIST, 200, json!({}));
        stage.answer(SCORE, 200, json!({ "success": true, "ranked": true, "moment": null }));
        let keys: [&[&str]; 8] =
            [&[], &["KeyA"], &["KeyD"], &["Space"], &["Escape"], &["ArrowDown"], &["ShiftLeft"], &[]];
        let held = keys[(mulberry32(&mut dice) * 8.0) as usize];
        hold(&mut stage, held);
        if held == ["Escape"] {
            stage.key("Escape");
        }
        frames(&mut stage, 10.0, 0.5);
        seen.insert(format!("{:?}", stage.game.screen));
    }
    for screen in ["Menu", "LevelSelect", "Tricktionary", "Playing", "Crashed"] {
        assert!(seen.contains(screen), "{seen:?}");
    }
}

/// The picture is data: every line is built and moved through without a browser.
#[test]
fn every_line_has_its_picture() {
    let mut world = World::new();
    for line in &LEVELS {
        let mut run: Run = create(line, 1);
        for step in 0..40 {
            run.train.s = run.length * f64::from(step) / 39.0;
            run.train.boost_time = 1.0;
            run.particles.clear();
            let train = run.train.clone();
            let look = Look {
                run: &run,
                train,
                dt: 1.0 / 60.0,
                aspect: 0.5,
                reduced: false,
                calm: false,
                color_safe: step % 2 == 0,
                photo: None,
            };
            let frame = world.frame(&look);
            let eye = frame.views[0].camera;
            assert!(eye.at.is_finite() && eye.rot.is_finite() && eye.fov > 40.0, "line {} at {step}", line.id);
        }
        let [_, _, crates, scenery] = world.shown();
        assert_eq!(crates, line.cargo as usize, "line {}", line.id);
        assert!(scenery > 0 || line.id == 5, "line {}", line.id);
    }
    assert!(level(6).is_none());
    let mut run = create(level(1).unwrap(), 1);
    run.step(&Input::default(), FIXED_STEP);
    assert!(run.prev_pose.is_some());
}
