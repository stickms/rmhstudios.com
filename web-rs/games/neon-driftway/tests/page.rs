//! The game as a player has it: pages, presses and keys, without a browser.

use std::collections::BTreeSet;
use std::path::Path;

use kit::cx::User;
use kit::headless::{Stage, cover};
use kit::js::mulberry32;
use kit::{Game, Key, Live, Start};
use neon_driftway::Driftway;
use neon_driftway::engine::game::{Obstacle, Phase};
use neon_driftway::engine::tables::Kind;
use neon_driftway::ui::{Moment, Msg, Photo, Screen, View};
use serde_json::{Value, json};

const BOARD: &str = "/api/neon-driftway/leaderboard";
const SCORE: &str = "/api/neon-driftway/score";
const SAVE: &str = "/api/game-saves/neon-driftway";
const RUN: &str = "/api/games/neon-driftway/assist-run";
const GHOST: &str = "/api/replays/ghost";

fn member() -> Option<User> {
    Some(User { id: "u1".into(), name: Some("Ada".into()), ..User::default() })
}

fn signed_in(save: Value) -> Stage<Driftway> {
    let mut stage = Stage::new(Start::with(member(), &[]));
    assert!(stage.answer(SAVE, 200, json!({ "saveData": save })));
    assert!(stage.answer(BOARD, 200, json!([{ "username": "Bo", "highScore": 1200 }])));
    stage
}

fn frames(stage: &mut Stage<Driftway>, count: usize) {
    for _ in 0..count {
        stage.wait(16.0);
        stage.frame();
    }
}

/// Through the tracks to the countdown's end on `level`.
fn drive(stage: &mut Stage<Driftway>, level: u8) {
    stage.press(&Msg::ToLevels);
    stage.press(&Msg::StartLevel(level));
    let profile = json!({ "profile": { "ranked": true, "speedFloor": 1, "calmVisuals": false, "colorSafe": false } });
    assert!(stage.answer(RUN, 200, profile));
    frames(stage, 220);
    assert_eq!(stage.game.engine.state, Phase::Playing);
}

/// A key by its place on the keyboard (`Stage::key` has none).
fn key(stage: &mut Stage<Driftway>, code: &str) {
    let key = Key { key: code.into(), code: code.into(), repeat: false, dialog: false };
    if let Some(msg) = stage.game.key(&key) {
        stage.send(msg);
    }
}

/// A barrier in front of a car that has one point left.
fn crash(stage: &mut Stage<Driftway>) {
    stage.game.engine.car.hp = 1;
    let x = stage.game.engine.car.x;
    stage.game.engine.obstacles[0] =
        Obstacle { active: true, x, z: 3.0, width: 3.0, height: 1.0, length: 1.0, damage: 1, ..Obstacle::default() };
    frames(stage, 40);
    assert_eq!(stage.game.screen, Screen::GameOver);
}

#[test]
fn the_cover_is_what_the_menu_begins_with() {
    cover::<Driftway>(&Path::new(env!("CARGO_MANIFEST_DIR")).join("cover.html"));
    let stage = Stage::<Driftway>::new(Start::default());
    let cover = <Driftway as Game>::cover().into_string();
    assert!(stage.html.starts_with(cover.trim_end_matches("</div>")), "{}", &stage.html[..200]);
}

#[test]
fn a_visitor_is_asked_to_sign_in() {
    let mut stage = Stage::<Driftway>::new(Start::default());
    assert!(stage.html.contains("Sign In to Play"));
    assert!(!stage.asked.iter().any(|a| a.path == SAVE));
    stage.press(&Msg::SignIn);
    assert_eq!(stage.gone.as_deref(), Some("/login"));
}

#[test]
fn a_run_ends_in_a_score_and_a_best_keeps_its_ghost() {
    let mut stage = signed_in(json!([1, 2]));
    assert!(stage.html.contains("Bo"));
    drive(&mut stage, 2);
    assert!(stage.asked.iter().any(|a| a.path.starts_with("/api/replays/ghost?game=neon-driftway&level=2&vs=pb")));
    stage.hands.keys = vec!["KeyW".into(), "KeyD".into()];
    let before = stage.game.engine.car.x;
    frames(&mut stage, 120);
    assert!(stage.game.engine.car.x > before && stage.game.engine.car.speed > 80.0);
    key(&mut stage, "Escape");
    assert_eq!(stage.game.engine.state, Phase::Paused);
    assert!(stage.html.contains("PAUSED"));
    key(&mut stage, "Escape");
    assert_eq!(stage.game.engine.state, Phase::Playing);
    crash(&mut stage);
    let sent = stage.asked.iter().find(|a| a.path == SCORE).expect("a score").sent();
    assert_eq!((sent["username"].as_str(), sent["level"].as_u64()), (Some("Ada"), Some(2)));
    let moment = json!({ "kind": "pb", "score": sent["score"], "previous": 1, "rank": 3 });
    assert!(stage.answer(SCORE, 200, json!({ "success": true, "ranked": true, "moment": moment })));
    let ghost = stage.asked.iter().find(|a| a.path == GHOST).expect("a ghost").sent();
    assert_eq!(ghost["data"]["level"], 2);
    assert!(ghost["data"]["samples"].as_array().is_some_and(|s| s.len() >= 10));
    assert!(stage.html.contains("CRASHED") && stage.html.contains("personal best"));
    // The card of a best: its confetti once, and a share link only when asked for.
    assert!(stage.html.contains("Previous best 1 · Rank #3") && stage.html.contains("ndw-confetti"));
    assert!(!stage.asked.iter().any(|a| a.path == "/api/moments"));
    stage.wait(3300.0);
    assert!(!stage.html.contains("ndw-confetti"));
    stage.press(&Msg::Moment(Moment::Share));
    let asked = stage.asked.iter().find(|a| a.path == "/api/moments").expect("a moment").sent();
    assert_eq!((asked["kind"].as_str(), asked["payload"]["title"].as_str()), (Some("arcade"), Some("Neon Driftway")));
    let made = json!({ "id": "m1", "url": "https://rmhstudios.com/m/m1" });
    assert!(stage.answer("/api/moments", 200, made));
    assert!(stage.html.contains("/api/og/moment/m1?variant=story"));
    stage.press(&Msg::Moment(Moment::Feed));
    assert_eq!(
        stage.gone.as_deref(),
        Some("/share?title=&text=".to_owned() + &shared(&asked) + "&url=https%3A%2F%2Frmhstudios.com%2Fm%2Fm1")
            .as_deref()
    );
    stage.press(&Msg::Moment(Moment::Dismiss));
    assert!(!stage.html.contains("data-key=\"moment\"") && stage.html.contains("CRASHED"));
}

/// The shared value as an address writes it: digits, and no separator above 999 as it stands.
fn shared(asked: &Value) -> String {
    asked["payload"]["value"].as_str().unwrap().replace(',', "%2C")
}

#[test]
fn photo_mode_pauses_and_leaves_the_run_paused() {
    let mut stage = signed_in(json!([1]));
    drive(&mut stage, 1);
    key(&mut stage, "Escape");
    assert!(stage.html.contains("Press P for photo mode"));
    key(&mut stage, "Escape");
    key(&mut stage, "KeyP");
    assert_eq!(stage.game.engine.state, Phase::Paused);
    assert!(stage.html.contains("Take photo") && !stage.html.contains("PAUSED"));
    stage.send(Msg::Photo(Photo::Set { key: 0, value: "500".into() }));
    stage.send(Msg::Photo(Photo::Set { key: 3, value: "nothing".into() }));
    let camera = stage.game.photo.as_ref().unwrap().camera;
    assert_eq!((camera.yaw, camera.fov), (180.0, 62.0));
    stage.press(&Msg::Photo(Photo::Look(1)));
    stage.press(&Msg::Photo(Photo::Take));
    assert_eq!(stage.game.photo.as_ref().unwrap().wanted, Some("grayscale(1) contrast(1.25)"));
    stage.press(&Msg::Photo(Photo::Reset));
    assert_eq!(stage.game.photo.as_ref().unwrap().camera.yaw, 0.0);
    // Escape closes the panel and does not unpause.
    key(&mut stage, "Escape");
    assert!(stage.game.photo.is_none());
    assert_eq!(stage.game.engine.state, Phase::Paused);
    key(&mut stage, "KeyP");
    key(&mut stage, "KeyP");
    assert!(stage.game.photo.is_none());
}

#[test]
fn lost_graphics_are_said_and_the_run_waits() {
    let mut stage = signed_in(json!([1]));
    drive(&mut stage, 1);
    stage.game.lost = true;
    frames(&mut stage, 1);
    assert_eq!(stage.game.engine.state, Phase::Paused);
    assert!(stage.html.contains("The browser reset the graphics."));
    stage.press(&Msg::Reload);
    assert_eq!(stage.gone.as_deref(), Some("/neon-driftway"));
}

#[test]
fn an_assisted_run_is_slowed_and_said_to_be() {
    let mut stage = signed_in(Value::Null);
    stage.press(&Msg::ToLevels);
    stage.press(&Msg::StartLevel(1));
    let profile = json!({ "profile": { "ranked": false, "speedFloor": 0.6, "calmVisuals": true, "colorSafe": false } });
    assert!(stage.answer(RUN, 200, profile));
    assert_eq!(stage.game.engine.assist.speed_scale, 0.6);
    assert!(stage.html.contains("Speed floor 60%"));
    frames(&mut stage, 340);
    crash(&mut stage);
    assert!(stage.answer(SCORE, 200, json!({ "success": true, "ranked": false, "moment": null })));
    assert!(stage.html.contains("Assisted, not ranked"));
    assert!(!stage.asked.iter().any(|a| a.path == GHOST));
}

#[test]
fn finishing_a_level_opens_the_next_here_and_on_the_account() {
    let mut stage = signed_in(Value::Null);
    drive(&mut stage, 1);
    stage.game.engine.distance = 1499.9;
    frames(&mut stage, 20);
    assert_eq!(stage.game.screen, Screen::LevelComplete);
    assert_eq!(stage.stored.get("neon-driftway.unlocks").map(String::as_str), Some("[1,2]"));
    assert!(stage.stored.get("neon-driftway.unlocks::meta").is_some_and(|m| m.contains("\"owner\":\"u1\"")));
    let sent = stage.asked.iter().find(|a| a.path == SAVE).expect("a save").sent();
    assert_eq!(sent, json!({ "saveData": [1, 2] }));
    frames(&mut stage, 10);
    stage.press(&Msg::Continue);
    assert_eq!(stage.game.engine.state, Phase::Playing);
    assert!(stage.game.engine.continued_endless);
}

#[test]
fn another_members_save_is_not_ours() {
    let kept = [("neon-driftway.unlocks", "[1,2,3]"), ("neon-driftway.unlocks::meta", r#"{"owner":"u2","at":1}"#)];
    let stage = Stage::<Driftway>::new(Start::with(member(), &kept));
    assert_eq!(stage.game.unlocked.0, [1]);
}

fn lobby() -> Stage<Driftway> {
    let mut stage = signed_in(json!([1]));
    stage.game.has_hub = true;
    stage.send(Msg::ToMenu);
    stage.press(&Msg::MultiplayerMenu);
    assert_eq!(stage.joined.as_deref(), Some("/socket/"));
    stage.hear(Live::Event("$id".into(), "\"me\"".into()));
    stage.hear(Live::Connected { again: false });
    stage
}

fn event(stage: &mut Stage<Driftway>, name: &str, data: Value) {
    stage.hear(Live::Event(name.into(), data.to_string()));
}

#[test]
fn a_race_goes_as_the_hub_says() {
    use neon_driftway::ui::Lobby;
    let mut stage = lobby();
    stage.press(&Msg::Lobby(Lobby::Create));
    let (name, data) = stage.emitted.last().cloned().expect("a join");
    assert_eq!(name, "ndw:joinLobby");
    let room = serde_json::from_str::<Value>(&data).unwrap()["roomId"].as_str().unwrap().to_owned();
    event(
        &mut stage,
        "ndw:lobbyState",
        json!({
            "roomId": room, "gameStarted": false, "levelId": 1,
            "players": [{ "id": "me", "name": "Ada", "ready": false, "isHost": true }],
        }),
    );
    stage.press(&Msg::Lobby(Lobby::Level(3)));
    stage.press(&Msg::Lobby(Lobby::Start));
    assert_eq!(stage.emitted.last().map(|e| e.0.as_str()), Some("ndw:startGame"));
    event(&mut stage, "ndw:startCountdown", json!({ "countdownSeconds": 3, "levelId": 3 }));
    assert!(stage.html.contains("Race starting in"));
    stage.wait(3000.0);
    event(&mut stage, "ndw:gameStarted", json!({ "levelId": 3 }));
    assert_eq!(stage.game.screen, Screen::Racing);
    frames(&mut stage, 260);
    for wanted in ["ndw:playerUpdate", "ndw:scoreUpdate"] {
        assert!(stage.emitted.iter().any(|e| e.0 == wanted), "{wanted}");
    }
    event(
        &mut stage,
        "ndw:playerUpdate",
        json!({ "id": "o", "name": "Bo", "x": 1.0, "speed": 90, "distance": 4, "score": 9, "lane": 2 }),
    );
    frames(&mut stage, 1);
    assert!(stage.html.contains("Bo"));
    // A pickup is told to the hub, which counts it.
    assert!(!stage.emitted.iter().any(|e| e.0 == "ndw:abilityPickup"));
    let x = stage.game.engine.car.x;
    stage.game.engine.car.hp = 100;
    stage.game.engine.obstacles[0] = Obstacle {
        active: true,
        x,
        z: 1.0,
        width: 3.0,
        height: 1.0,
        length: 1.0,
        kind: Kind::AbilitySlowdown,
        ..Obstacle::default()
    };
    frames(&mut stage, 2);
    assert_eq!(stage.emitted.iter().filter(|e| e.0 == "ndw:abilityPickup").count(), 1);
    key(&mut stage, "KeyE");
    assert_eq!(stage.emitted.last().map(|e| e.0.as_str()), Some("ndw:abilityUsed"));
    assert_eq!(stage.game.engine.car.ability_charges, 0);
    // Aimed at somebody else, then at us.
    event(&mut stage, "ndw:slowdownApplied", json!({ "senderId": "o", "senderName": "Bo", "targetId": "o" }));
    assert!(!stage.game.engine.is_slowed);
    event(&mut stage, "ndw:slowdownApplied", json!({ "senderId": "o", "senderName": "Bo", "targetId": "me" }));
    assert!(stage.game.engine.is_slowed);
    key(&mut stage, "Escape");
    assert_eq!(stage.game.engine.state, Phase::Playing, "a race cannot pause");
    stage.game.engine.car.hp = 1;
    let x = stage.game.engine.car.x;
    stage.game.engine.obstacles[0] =
        Obstacle { active: true, x, z: 3.0, width: 3.0, height: 1.0, length: 1.0, damage: 1, ..Obstacle::default() };
    frames(&mut stage, 60);
    assert_eq!(stage.game.screen, Screen::RaceOver);
    assert!(stage.emitted.iter().any(|e| e.0 == "ndw:playerFinished"));
    assert!(!stage.asked.iter().any(|a| a.path == SCORE), "a race posts no score");
    event(&mut stage, "ndw:gameOver", json!({ "rankings": [{ "id": "me", "name": "Ada", "score": 5, "rank": 1 }] }));
    assert!(stage.html.contains("Final Rankings") && stage.html.contains("(You)"));
}

#[test]
fn several_fingers_hold_several_buttons() {
    use neon_driftway::ui::{Pad, Zone};
    let mut stage = signed_in(json!([1]));
    stage.game.device.touch = true;
    drive(&mut stage, 1);
    stage.game.zones = vec![
        Zone { pad: Pad::Left, x: 0.0, y: 0.0, w: 10.0, h: 10.0 },
        Zone { pad: Pad::Up, x: 20.0, y: 0.0, w: 10.0, h: 10.0 },
    ];
    stage.send(Msg::Finger { id: 1, x: 5.0, y: 5.0, down: true });
    stage.send(Msg::Finger { id: 2, x: 25.0, y: 5.0, down: true });
    assert!(stage.game.holds(Pad::Left) && stage.game.holds(Pad::Up));
    stage.send(Msg::Finger { id: 1, x: 5.0, y: 5.0, down: false });
    assert!(!stage.game.holds(Pad::Left) && stage.game.holds(Pad::Up));
    stage.press(&Msg::TouchPause);
    stage.send(Msg::Finger { id: 3, x: 200.0, y: 200.0, down: true });
    stage.send(Msg::Finger { id: 3, x: 200.0, y: 200.0, down: false });
    assert_eq!(stage.game.engine.state, Phase::Playing);
}

#[test]
fn a_viewer_draws_two_panels_and_holds_the_throttle() {
    let mut stage = signed_in(json!([1]));
    drive(&mut stage, 1);
    stage.send(Msg::SelectView(View::Vr));
    let speed = stage.game.engine.car.speed;
    frames(&mut stage, 30);
    assert!(stage.game.engine.car.speed > speed || stage.game.view_mode != View::Vr);
}

#[test]
fn anything_pressed_in_any_order_stays_a_page() {
    let mut screens = BTreeSet::new();
    let mut dice = 11;
    for game in 0..6 {
        let mut stage = signed_in(json!([1, 2, 3]));
        stage.game.has_hub = game % 2 == 0;
        stage.send(Msg::ToMenu);
        for _ in 0..500 {
            let presses = stage.presses();
            let roll = mulberry32(&mut dice);
            if roll < 0.55 && !presses.is_empty() {
                let at = (mulberry32(&mut dice) * presses.len() as f64) as usize;
                stage.press_text(&presses[at.min(presses.len() - 1)]);
            } else if roll < 0.65 {
                let paths: Vec<String> = stage.asked.iter().map(|a| a.path.clone()).collect();
                if let Some(path) = paths.first() {
                    let body = if path.starts_with("/api/replays/ghost/friends") {
                        json!({ "friends": [{ "userId": "f", "name": "Cy", "handle": "cy", "timeMs": 61000 }] })
                    } else if path == RUN {
                        json!({ "profile": { "ranked": true } })
                    } else {
                        Value::Null
                    };
                    stage.answer(path, if roll < 0.57 { 500 } else { 200 }, body);
                }
            } else if roll < 0.68 && stage.game.screen == Screen::Playing && stage.game.engine.state == Phase::Playing {
                stage.game.engine.distance = 1499.999;
                frames(&mut stage, 2);
            } else if roll < 0.7 && stage.game.screen == Screen::Playing && stage.game.engine.state == Phase::Playing {
                crash(&mut stage);
            } else {
                frames(&mut stage, 30);
            }
            screens.insert(format!("{:?}", stage.game.screen));
        }
    }
    for screen in ["Menu", "LevelSelect", "Playing", "GameOver", "LevelComplete", "Multiplayer"] {
        assert!(screens.contains(screen), "{screen} of {screens:?}");
    }
}
