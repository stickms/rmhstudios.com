//! The game as a player has it: pages, presses and keys, without a browser. Co-op's screens are `tests/coop.rs`'s.

use std::collections::BTreeSet;
use std::path::Path;

use altair::engine::store::GamePhase;
use altair::ui::{Altair, Msg, web};
use kit::cx::User;
use kit::headless::{Stage, cover};
use kit::js::mulberry32;
use kit::{Start, act};
use serde_json::{Value, json};

const META: &str = "/api/altair/meta";
const START: &str = "/api/altair/run/start";
const FINISH: &str = "/api/altair/run/finish";
const STATUS: &str = "/api/altair/run/status?runId=run12345";
const SCORE: &str = "/api/altair/score";

/// What the React page writes (`zustand`'s `persist`), with fields this page knows nothing of.
const META_KEPT: &str = r#"{"state":{"coins":5000,"upgrades":{"meta_max_hp":1,"meta_retired":3},"unlockedClasses":["knight","arcanist","ranger","skin_pack"],"doubleTimeUnlocked":false,"classFirstClears":["ranger"],"totalRunsPlayed":4,"bestTimeSurvived":700,"bestKills":90,"bossesDefeated":["hollow_king"],"bestiary":{"bat":{"encountered":2,"killed":1,"killedBy":0,"note":"x"}},"later":{"a":[1,2]}},"version":0}"#;
const SETTINGS_KEPT: &str = r#"{"state":{"keybinds":{"up":"KeyW","down":"KeyS","left":"KeyA","right":"KeyD","pause":"KeyP"},"doubleTime":false,"heat":2,"screenShake":false,"joystickSide":"right","zoomTiles":12,"masterVolume":1,"musicVolume":0.5,"sfxVolume":1,"later":true},"version":0}"#;

fn member() -> Option<User> {
    Some(User { id: "u1".into(), name: Some("Ada".into()), ..User::default() })
}

fn signed_in(kept: &[(&str, &str)]) -> Stage<Altair> {
    web::sent();
    Stage::new(Start::with(member(), kept))
}

fn stored(stage: &Stage<Altair>, key: &str) -> Value {
    serde_json::from_str::<Value>(&stage.stored[key]).unwrap()["state"].clone()
}

fn phase(stage: &mut Stage<Altair>) -> Option<GamePhase> {
    stage.game.run_mut().map(|run| run.store.phase)
}

fn frames(stage: &mut Stage<Altair>, n: usize) {
    for _ in 0..n {
        stage.wait(50.0);
        stage.frame();
    }
}

fn start_run(stage: &mut Stage<Altair>) {
    stage.press(&Msg::ClassSelect);
    stage.press(&Msg::Choose("knight".into()));
    stage.press(&Msg::Begin);
}

/// Stands still with one point of health until something reaches the player.
fn die(stage: &mut Stage<Altair>) {
    for _ in 0..4000 {
        match phase(stage) {
            Some(GamePhase::Dead) => return,
            Some(GamePhase::Upgrading) => stage.send(Msg::Pick(0)),
            Some(GamePhase::Paused) => stage.send(Msg::Pause),
            _ => {
                let run = stage.game.run_mut().expect("a run");
                (run.world.player.hp, run.store.revivals_remaining) = (run.world.player.hp.min(0.5), 0.0);
                frames(stage, 1);
            }
        }
    }
    panic!("nothing ever reached the player");
}

#[test]
fn the_cover_is_what_the_menu_begins_with() {
    cover::<Altair>(&Path::new(env!("CARGO_MANIFEST_DIR")).join("cover.html"));
}

#[test]
fn a_visitor_plays_and_looks_and_is_asked_for_an_account_only_for_co_op() {
    web::sent();
    let mut stage = Stage::<Altair>::new(Start::default());
    assert!(!stage.answer(META, 401, json!({ "error": "Unauthorized" })), "a visitor is not asked for a save");
    assert!(stage.html.contains("altair-corridor") && stage.html.contains("0 coins"));

    stage.press(&Msg::Multiplayer);
    assert!(stage.html.contains("This part needs an account") && stage.gone.is_none());
    stage.key("Escape");
    assert!(!stage.html.contains("aria-modal"));

    stage.press(&Msg::Leaderboard);
    let row = json!([{ "username": "Ada", "totalGold": 1234, "gamesPlayed": 2, "totalXP": 1 }]);
    assert!(stage.answer("/api/altair/leaderboard?type=gold", 200, row));
    assert!(stage.html.contains("1,234") && stage.html.contains("2 runs"));
    stage.press(&Msg::CloseModal);
    stage.press(&Msg::PatchNotes);
    stage.press(&Msg::Note(0));
    stage.press(&Msg::CloseModal);

    stage.press(&Msg::OpenSettings);
    stage.send(Msg::Volume("music".into(), "0".into()));
    stage.press_text(&act(&Msg::Rebind("pause".into())));
    stage.key("q");
    assert_eq!(stored(&stage, "altair-settings")["musicVolume"], 0.0);
    stage.press(&Msg::ResetBinds);
    stage.press(&Msg::CloseSettings);

    stage.press(&Msg::Bestiary);
    assert!(stage.html.contains("???"));
    stage.press(&Msg::Codex(true));
    assert!(stage.html.contains("Meet this creature"));
    stage.press(&Msg::CloseBestiary);

    start_run(&mut stage);
    assert!(!stage.asked.iter().any(|asked| asked.path == START), "a visitor's run is this device's");
    frames(&mut stage, 40);
    assert!(stage.html.contains("data-canvas") && stage.html.contains("0:0"));
    stage.key("Escape");
    assert!(stage.html.contains("PAUSED"));
    let time = stage.game.run_mut().unwrap().world.time;
    frames(&mut stage, 10);
    assert_eq!(stage.game.run_mut().unwrap().world.time, time, "a paused run waits");
    stage.key("Escape");

    die(&mut stage);
    assert!(stage.html.contains("DEFEATED"));
    assert_eq!(stage.asked.iter().filter(|asked| asked.path == SCORE).count(), 1, "the score goes at once");
    stage.press(&Msg::ToMenu);
    assert_eq!(stage.asked.iter().filter(|asked| asked.path == SCORE).count(), 1, "and only once");
    let meta = stored(&stage, "altair-meta");
    assert_eq!(meta["totalRunsPlayed"], 1.0);
    assert!(meta["bestTimeSurvived"].as_f64().unwrap() > 0.0);
    assert!(meta["bestiary"].as_object().is_some_and(|seen| !seen.is_empty()));
    assert!(!web::sent().is_empty());
}

#[test]
fn a_members_save_from_the_react_page_is_read_and_nothing_of_it_is_lost() {
    let mut stage = signed_in(&[("altair-meta", META_KEPT), ("altair-settings", SETTINGS_KEPT)]);
    assert!(stage.html.contains("5000 coins") || stage.html.contains("5,000 coins"));
    // Ten minutes survived once opens the Plague Doctor.
    assert!(stored(&stage, "altair-meta")["unlockedClasses"].as_array().unwrap().contains(&json!("plague_doctor")));

    stage.press(&Msg::Shop);
    stage.press(&Msg::Buy("meta_max_hp".into()));
    let sent = web::sent().pop().expect("a purchase is sent at once");
    let body: Value = serde_json::from_str(&sent.body).unwrap();
    assert_eq!(body["upgrades"]["meta_max_hp"], 2.0);
    assert_eq!(body["upgrades"]["meta_retired"], 3, "an upgrade this page does not know is carried");
    assert!(body.get("later").is_none(), "what is sent is the ten fields");
    let kept = stored(&stage, "altair-meta");
    assert_eq!(kept["later"], json!({ "a": [1, 2] }));
    assert_eq!(kept["bestiary"]["bat"]["note"], "x");
    assert!(kept["unlockedClasses"].as_array().unwrap().contains(&json!("skin_pack")));
    let coins = kept["coins"].as_f64().unwrap();
    assert!(coins < 5000.0);
    // Refused: taken back.
    stage.press(&Msg::Buy("meta_might".into()));
    let before = [("coins", coins.to_string()), ("upgrades", kept["upgrades"].to_string())];
    stage.send(Msg::PurchaseSaved(before, false));
    assert_eq!(stored(&stage, "altair-meta")["coins"], coins);
    assert!(stored(&stage, "altair-meta")["upgrades"].get("meta_might").is_none());

    let settings = stored(&stage, "altair-settings");
    assert!(settings.is_null() || settings["later"] == true);
    stage.press(&Msg::Menu);
    stage.press(&Msg::OpenSettings);
    assert!(stage.html.contains("value=\"12\"") && !stage.html.contains("checked"));
    stage.send(Msg::Zoom("9".into()));
    let settings = stored(&stage, "altair-settings");
    assert_eq!(
        (&settings["zoomTiles"], &settings["later"], &settings["keybinds"]["pause"]),
        (&json!(9), &json!(true), &json!("KeyP"))
    );

    // The account's copy takes this device's place.
    assert!(stage.answer(
        META,
        200,
        json!({ "data": { "coins": 7, "upgrades": null, "unlockedClasses": ["knight"],
        "doubleTimeUnlocked": true, "classFirstClears": [], "totalRunsPlayed": 9, "bestTimeSurvived": 0,
        "bestKills": 0, "bossesDefeated": [], "bestiary": {} } })
    ));
    let kept = stored(&stage, "altair-meta");
    assert_eq!((&kept["coins"], &kept["upgrades"], &kept["totalRunsPlayed"]), (&json!(7), &json!({}), &json!(9)));
}

/// A member's run the server issued, up to the game over screen.
fn issued() -> Stage<Altair> {
    let mut stage = signed_in(&[]);
    start_run(&mut stage);
    let loadout =
        json!({ "rerolls": 1, "banishes": 0, "revival": 0, "extraChoice": false, "catalystAffinity": 0, "greed": 0 });
    assert!(stage.answer(
        START,
        200,
        json!({ "runId": "run12345", "seed": 99, "classId": "knight", "doubleTime": false, "loadout": loadout })
    ));
    assert_eq!(stage.game.run_mut().unwrap().setup.seed, 99);
    frames(&mut stage, 5);
    die(&mut stage);
    assert!(!stage.asked.iter().any(|asked| asked.path == SCORE), "a verified run is scored from its replay");
    stage.press(&Msg::ToMenu);
    stage.wait(1.0);
    stage
}

#[test]
fn a_finished_run_is_handed_in_and_its_verdict_waited_for() {
    let mut stage = issued();
    let finish = stage.asked.iter().find(|asked| asked.path == FINISH).expect("the log is handed in").sent();
    assert_eq!((&finish["runId"], &finish["log"]["enc"]), (&json!("run12345"), &json!("gzip-b64")));
    assert_eq!(finish["claim"]["victory"], false);
    let log: Value = serde_json::from_str(finish["log"]["data"].as_str().unwrap()).unwrap();
    assert_eq!((&log["seed"], &log["end"], &log["classId"]), (&json!(99), &json!("dead"), &json!("knight")));
    assert!(log["steps"].as_f64().unwrap() > 5.0);
    assert!(stage.answer(FINISH, 202, json!({ "status": "queued" })));
    stage.wait(2_000.0);
    assert!(stage.answer(STATUS, 200, json!({ "status": "submitted", "coins": 0 })));
    stage.wait(3_000.0);
    stage.asked.retain(|asked| asked.path != META);
    assert!(stage.answer(STATUS, 200, json!({ "status": "verified", "coins": 3 })));
    assert!(stage.asked.iter().any(|asked| asked.path == META), "the coins are the server's to say");
}

#[test]
fn a_run_the_server_cannot_check_is_paid_once_the_old_way() {
    let mut stage = issued();
    let had = stored(&stage, "altair-meta")["coins"].as_f64().unwrap();
    web::sent();
    assert!(stage.answer(FINISH, 202, json!({ "status": "unverified" })));
    assert!(stage.asked.iter().any(|asked| asked.path == SCORE));
    let sent = web::sent().pop().unwrap();
    assert_eq!(sent.fallback_run.as_deref(), Some("run12345"));
    assert!(stored(&stage, "altair-meta")["coins"].as_f64().unwrap() >= had);
}

#[test]
fn leaving_the_page_finishes_the_run() {
    let mut stage = signed_in(&[]);
    start_run(&mut stage);
    // The server does not answer in time: the run is this device's.
    stage.wait(5_100.0);
    frames(&mut stage, 3);
    web::sent();
    stage.send(Msg::Leaving);
    assert!(stage.html.contains("altair-corridor"));
    assert!(web::sent().iter().any(|save| save.keepalive));
    assert!(stage.asked.iter().any(|asked| asked.path == SCORE));
}

#[test]
fn a_full_clear_pays_the_first_time_and_opens_double_time() {
    let mut stage = signed_in(&[]);
    start_run(&mut stage);
    stage.wait(5_100.0);
    frames(&mut stage, 2);
    for _ in 0..50 {
        let run = stage.game.run_mut().unwrap();
        run.world.time = run.world.time.max(1_201.0);
        run.world.boss_active = false;
        run.world.enemies.clear();
        run.rt.boss_state = None;
        for boss in &altair::engine::data::BOSSES {
            if !run.rt.wave_state.boss_spawned.contains(&boss.id) {
                run.rt.wave_state.boss_spawned.push(boss.id);
            }
        }
        frames(&mut stage, 1);
        if phase(&mut stage) == Some(GamePhase::Victory) {
            break;
        }
    }
    assert!(stage.html.contains("VICTORY"), "no victory: {:?}", phase(&mut stage));
    stage.press(&Msg::Again);
    let meta = stored(&stage, "altair-meta");
    assert_eq!((&meta["doubleTimeUnlocked"], &meta["classFirstClears"]), (&json!(true), &json!(["knight"])));
    assert!(meta["coins"].as_f64().unwrap() >= 350.0, "the completion and the first clear");
}

/// Presses anything the page offers: every screen draws, and every press is one the game knows.
#[test]
fn anything_can_be_pressed_in_any_order() {
    let mut seen = BTreeSet::new();
    let mut dice = 5;
    for round in 0..6 {
        let mut stage =
            if round % 2 == 0 { signed_in(&[("altair-meta", META_KEPT)]) } else { Stage::new(Start::default()) };
        for turn in 0..700 {
            let presses = stage.presses();
            // Not out of co-op's door, which is another screen's, nor out of the game.
            let ways: Vec<_> = presses.iter().filter(|p| !p.contains("Multiplayer") && !p.contains("Quit\"")).collect();
            assert!(!ways.is_empty(), "a page with no way on: {}", stage.html);
            let press = ways[(mulberry32(&mut dice) * ways.len() as f64) as usize].clone();
            stage.press_text(&press);
            frames(&mut stage, 1 + (mulberry32(&mut dice) * 4.0) as usize);
            if turn % 97 == 96 && phase(&mut stage) == Some(GamePhase::Playing) {
                die(&mut stage);
            }
            stage.answer(START, 500, Value::Null);
            stage.answer("/api/altair/heat", 200, json!({ "unlocked": 2, "max": 20 }));
            stage.answer(
                "/api/altair/runs?kind=solo",
                200,
                json!({ "kind": "solo", "nextCursor": "a b", "runs": [{ "id": "r",
                "classId": "knight", "doubleTime": true, "issuedAt": "2026-01-01T00:00:00Z", "status": "rejected",
                "reason": "timeout", "result": null, "coinsCredited": 0, "firstClear": false }] }),
            );
            stage.answer("/api/altair/runs?kind=coop", 401, Value::Null);
            stage.answer(
                "/api/altair/leaderboard?type=coop-wins",
                200,
                json!([{ "username": "Bo", "totalCoopWins": 1, "totalRevivesGiven": 2, "totalCoopRuns": 3 }]),
            );
            stage.answer("/api/altair/coop-place?type=coop-wins", 200, json!({ "place": 34, "value": 1, "runs": 2 }));
            for name in [
                "altair-corridor",
                "data-key=\"class-select\"",
                "data-key=\"shop\"",
                "data-key=\"settings\"",
                "data-key=\"bestiary\"",
                "data-key=\"codex\"",
                "data-key=\"runs\"",
                "data-key=\"leaderboard\"",
                "data-key=\"patch-notes\"",
                "data-key=\"paused\"",
                "data-key=\"level-up\"",
                "data-key=\"game-over\"",
            ] {
                if stage.html.contains(name) {
                    seen.insert(name);
                }
            }
        }
    }
    assert!(seen.len() >= 11, "only {seen:?}");
}
