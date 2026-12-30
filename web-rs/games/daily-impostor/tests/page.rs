//! The page as a player has it: presses without a browser, for a visitor and for a member with a save.

use daily::persist::KEY;
use kit::cx::User;
use kit::headless::Stage;
use kit::js::mulberry32;
use kit::{Game, Start};
use serde_json::{Value, json};
use daily_impostor::Page;
use daily_impostor::ui::Msg;

type Wire = daily::shell::Msg<Msg>;

/// Noon in New York of the day `Stage` begins on (15 January 2027).
const DAY: &str = "2027-01-15";
const PUZZLE: &str = "/api/daily-puzzles/puzzle?gameMode=impostor&date=2027-01-15";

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
    for guess in 0..2 {
        for i in 0..5 {
            if stage.html.contains("Lock In Guess") && stage.presses().contains(&kit::act(&own(Msg::Toggle(i)))) {
                let locked = stage.presses().contains(&kit::act(&own(Msg::LockIn)));
                if !locked {
                    stage.press(&own(Msg::Toggle(i)));
                }
            }
        }
        if stage.html.contains("Lock In Guess") {
            stage.press(&own(Msg::LockIn));
        }
        assert!(guess == 1 || stage.html.contains("Guess again") || stage.html.contains("impostors found"));
    }
    assert!(stage.html.contains("impostors found"));
}

#[test]
fn a_visitor_finishes_and_it_is_kept_on_the_device() {
    let mut stage = loaded(false, &[]);
    play_to_the_end(&mut stage);
    let store: Value = serde_json::from_str(&stage.stored[KEY]).unwrap();
    assert!(store["results"]["impostor"][DAY]["completedAt"].as_str().unwrap().starts_with("2027-01-15T"));
    assert!(stage.html.contains("All Puzzles") && stage.html.contains("to save your score"));
    assert!(!stage.asked.iter().any(|a| a.method == "POST"), "a visitor sends nothing");
    stage.send(daily::shell::Msg::Copy);
    assert!(stage.copied.as_deref().unwrap().contains("https://rmhstudios.com/daily/impostor"));
}

#[test]
fn a_members_saved_run_is_shown_and_the_store_is_left_whole() {
    let store = json!({ "version": 1, "other": [1], "results": {
        "impostor": { DAY: { "puzzleDate": DAY, "score": 100, "timeSeconds": null,
            "resultJson": json!({ "foundFakes": ["one", "two"], "guessNumber": 1, "confirmedReal": [] }), "completedAt": "2027-01-15T15:00:00.000Z" } },
        "later-mode": { "x": { "y": 2 } } } })
    .to_string();
    let mut stage = loaded(true, &[(KEY, &store)]);
    assert!(stage.html.contains("100 pts") && stage.html.contains("first guess"));
    assert!(stage.asked.iter().any(|a| a.path.starts_with("/api/daily-puzzles/leaderboard")));
    assert!(stage.answer("/api/daily-puzzles/results?gameMode=impostor", 200, json!({ "results": {} })));
    assert_eq!(stage.stored[KEY], store, "nothing was rewritten");
}

#[test]
fn a_score_saved_elsewhere_shows_the_score_alone() {
    let mut stage = loaded(true, &[]);
    assert!(stage.answer(
        "/api/daily-puzzles/results?gameMode=impostor&date=2027-01-15",
        200,
        json!({ "result": { "puzzleDate": DAY, "score": 40, "timeSeconds": null, "resultJson": null, "completedAt": "x" } }),
    ));
    assert!(stage.html.contains("Played on another device") == false);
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
