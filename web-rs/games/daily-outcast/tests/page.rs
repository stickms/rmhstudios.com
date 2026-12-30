//! The page as a player has it: presses without a browser, for a visitor and for a member with a save.

use daily::persist::KEY;
use kit::cx::User;
use kit::headless::Stage;
use kit::js::mulberry32;
use kit::{Game, Start};
use serde_json::{Value, json};
use daily_outcast::Page;
use daily_outcast::ui::Msg;

type Wire = daily::shell::Msg<Msg>;

/// Noon in New York of the day `Stage` begins on (15 January 2027).
const DAY: &str = "2027-01-15";
const PUZZLE: &str = "/api/daily-puzzles/puzzle?gameMode=outcast&date=2027-01-15";

fn start(user: bool, kept: &[(&str, &str)]) -> Stage<Page> {
    let user = user.then(|| User { id: "u1".into(), name: Some("Ada".into()), ..User::default() });
    Stage::new(Start::with(user, kept))
}

fn own(msg: Msg) -> Wire {
    daily::shell::Msg::Own(msg)
}

/// The site has no puzzle of its own: the built-in one.
fn loaded(user: bool, kept: &[(&str, &str)]) -> Stage<Page> {
    let mut stage = start(user, kept);
    assert_eq!(stage.game.date(), DAY);
    assert!(stage.answer(PUZZLE, 404, Value::Null));
    stage
}

fn play_to_the_end(stage: &mut Stage<Page>) {
    for _ in 0..5 {
        stage.press(&own(Msg::Pick(0)));
        stage.press(&own(Msg::Next));
    }
    assert!(stage.html.contains("/ 175") && !stage.stored.contains_key("rmh-outcast-progress:2027-01-15"));
}

#[test]
fn a_visitor_finishes_and_it_is_kept_on_the_device() {
    let mut stage = loaded(false, &[]);
    play_to_the_end(&mut stage);
    let store: Value = serde_json::from_str(&stage.stored[KEY]).unwrap();
    assert!(store["results"]["outcast"][DAY]["completedAt"].as_str().unwrap().starts_with("2027-01-15T"));
    assert!(stage.html.contains("All Puzzles") && stage.html.contains("to save your score"));
    assert!(!stage.asked.iter().any(|a| a.method == "POST"), "a visitor sends nothing");
    stage.send(daily::shell::Msg::Copy);
    assert!(stage.copied.as_deref().unwrap().contains("https://rmhstudios.com/daily/outcast"));
}

#[test]
fn a_members_saved_run_is_shown_and_the_store_is_left_whole() {
    let store = json!({ "version": 1, "other": [1], "results": {
        "outcast": { DAY: { "puzzleDate": DAY, "score": 175, "timeSeconds": null,
            "resultJson": json!({ "correctRounds": [true, true, true, true, true], "selectedNames": ["a", "b", "c", "d", "e"] }), "completedAt": "2027-01-15T15:00:00.000Z" } },
        "later-mode": { "x": { "y": 2 } } } })
    .to_string();
    let mut stage = loaded(true, &[(KEY, &store)]);
    assert!(stage.html.contains("175 / 175") && stage.html.contains("streak bonus"));
    assert!(stage.asked.iter().any(|a| a.path.starts_with("/api/daily-puzzles/leaderboard")));
    assert!(stage.answer("/api/daily-puzzles/results?gameMode=outcast", 200, json!({ "results": {} })));
    assert_eq!(stage.stored[KEY], store, "nothing was rewritten");
}

#[test]
fn a_score_saved_elsewhere_shows_the_score_alone() {
    let mut stage = loaded(true, &[]);
    assert!(stage.answer(
        "/api/daily-puzzles/results?gameMode=outcast&date=2027-01-15",
        200,
        json!({ "result": { "puzzleDate": DAY, "score": 40, "timeSeconds": null, "resultJson": null, "completedAt": "x" } }),
    ));
    assert!(stage.html.contains("Played on another device") == true);
}

#[test]
fn anything_pressed_in_any_order_stands() {
    for seed in 0..60 {
        let mut dice = seed;
        let mut stage = loaded(seed % 2 == 0, &[]);
        for _ in 0..80 {
            let presses = stage.presses();
            if presses.is_empty() {
                break;
            }
            let at = (mulberry32(&mut dice) * presses.len() as f64) as usize;
            stage.press_text(&presses[at]);
            stage.wait(700.0);
            if stage.game.date() != DAY {
                break;
            }
        }
    }
}

#[test]
fn a_half_played_day_goes_on() {
    let kept = json!({ "correctRounds": [true, false], "selectedNames": ["a", "b"] }).to_string();
    let mut stage = loaded(false, &[("rmh-outcast-progress:2027-01-15", &kept)]);
    assert!(stage.html.contains("Round 2/5") && stage.html.contains("Red herring"));
    stage.press(&own(Msg::Next));
    stage.press(&own(Msg::Pick(1)));
    let now: Value = serde_json::from_str(&stage.stored["rmh-outcast-progress:2027-01-15"]).unwrap();
    assert_eq!(now["correctRounds"].as_array().unwrap().len(), 3);
}
