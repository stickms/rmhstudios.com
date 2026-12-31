//! The page as a player has it: presses without a browser, for a visitor and for a member with a save.

use daily::persist::KEY;
use daily_lights_out::ui::{LightsOut, Msg};
use kit::Start;
use kit::cx::User;
use kit::headless::Stage;
use kit::js::mulberry32;
use serde_json::{Value, json};

const DAY: &str = "2027-01-15";
const SAVE: &str = "rmh-daily-puzzle";
const HISTORY: &str = "rmh-puzzle-history";

fn start(user: bool, kept: &[(&str, &str)]) -> Stage<LightsOut> {
    let user = user.then(|| User { id: "u1".into(), name: Some("Ada".into()), ..User::default() });
    Stage::new(Start::with(user, kept))
}

fn solve(stage: &mut Stage<LightsOut>) {
    let presses = stage.game.shape().solve(stage.game.grid()).unwrap();
    for (r, c) in presses {
        stage.press(&Msg::Press(r, c));
    }
}

#[test]
fn a_visitor_solves_the_day() {
    let old = json!([{ "dateKey": "2027-01-01", "moves": 9, "solved": true, "dnf": false, "hintUsed": false,
        "shapeLabel": "3×3", "extra": 1 }])
    .to_string();
    let mut stage = start(false, &[(HISTORY, &old)]);
    assert_eq!(stage.game.date(), DAY);
    stage.press(&Msg::Hint);
    stage.wait(2_500.0);
    solve(&mut stage);
    let save: Value = serde_json::from_str(&stage.stored[SAVE]).unwrap();
    assert!(save["solved"] == true && save["dateKey"] == DAY && save["optimalMoves"].is_number());
    let history: Value = serde_json::from_str(&stage.stored[HISTORY]).unwrap();
    assert_eq!(history[0]["dateKey"], DAY);
    assert_eq!(history[1]["extra"], 1, "what is not known stays");
    assert!(stage.html.contains("Perfect!") && stage.html.contains("Sign in to save a replay"));
    stage.send(Msg::Copy);
    assert!(stage.copied.last().map(String::as_str).unwrap().contains("Perfect! 💡"));
}

#[test]
fn a_member_saves_a_replay_and_sends_the_score() {
    let mut stage = start(true, &[]);
    solve(&mut stage);
    assert!(stage.asked.iter().any(|a| a.method == "POST" && a.path == "/api/daily-puzzles/score"));
    let sent = stage.asked.iter().find(|a| a.method == "POST").unwrap().sent();
    assert!(
        sent["moves"].is_number()
            && sent["resultJson"]["optimalMoves"].is_number()
            && sent.get("timeSeconds").is_none()
    );
    stage.press(&Msg::SaveReplay);
    assert!(stage.answer("/api/replays", 200, json!({ "id": "r1", "score": 3, "url": "/replays/r1" })));
    assert!(stage.html.contains("href=\"/replays/r1\""));
}

#[test]
fn a_run_already_kept_is_shown() {
    let save = json!({ "dateKey": DAY, "moves": 11, "solved": true, "dnf": true, "optimalMoves": 4 }).to_string();
    let stage = start(true, &[(SAVE, &save)]);
    assert!(stage.html.contains("Did Not Finish"));
    assert!(!stage.stored.contains_key(KEY));
}

#[test]
fn the_server_run_of_another_device_is_taken() {
    let mut stage = start(true, &[]);
    assert!(stage.answer(
        "/api/daily-puzzles/results?gameMode=lights-out&date=2027-01-15",
        200,
        json!({ "result": { "puzzleDate": DAY, "score": 6, "timeSeconds": null, "completedAt": "x",
            "resultJson": { "moves": 6, "hintUsed": true, "dnf": false, "optimalMoves": 4 } } }),
    ));
    assert!(stage.html.contains("Solved in 6 moves"));
    assert_eq!(serde_json::from_str::<Value>(&stage.stored[SAVE]).unwrap()["moves"], 6);
}

#[test]
fn anything_pressed_in_any_order_stands() {
    for seed in 0..60 {
        let mut dice = seed;
        let mut stage = start(seed % 2 == 0, &[]);
        for _ in 0..80 {
            let presses = stage.presses();
            let at = (mulberry32(&mut dice) * presses.len() as f64) as usize;
            stage.press_text(&presses[at]);
            stage.wait(300.0);
        }
    }
}
