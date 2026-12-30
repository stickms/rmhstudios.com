//! The game as a player has it: pages, presses and keys, without a browser.

use std::collections::BTreeSet;
use std::path::Path;

use cursed_logic::engine::data::{Action, Pact};
use cursed_logic::engine::run::{Act, Play};
use cursed_logic::ui::{Hand, Msg, Terminal};
use kit::cx::User;
use kit::headless::{Stage, cover};
use kit::js::mulberry32;
use kit::{Game, Start};
use serde_json::{Value, json};

const SAVE: &str = "rmh:cursed-logic:run";
const TAUGHT: &str = "rmh:cursed-logic:tutorial-done";
const SCORE: &str = "/api/cursed-logic/score";
const BOARD: &str = "/api/cursed-logic/leaderboard";

fn member(kept: &[(&str, &str)]) -> Stage<Terminal> {
    let user = User { id: "u1".into(), name: Some("Ada".into()), ..User::default() };
    Stage::new(Start::with(Some(user), kept))
}

/// A run as the TypeScript game keeps it.
fn kept(play: &Play) -> String {
    json!({ "v": 1, "run": play.run, "rng": play.rng, "startedAt": 1_700_000_000_000_i64 }).to_string()
}

#[test]
fn the_cover_is_what_the_menu_begins_with() {
    cover::<Terminal>(&Path::new(env!("CARGO_MANIFEST_DIR")).join("cover.html"));
}

#[test]
fn a_visitor_learns_the_game() {
    let mut stage = Stage::<Terminal>::new(Start::with(None, &[("cursed-logic-shop", "{}"), (SAVE, "{}")]));
    assert!(stage.html.contains("href=\"/login?redirect=%2Fcursed-logic\"") && !stage.html.contains("Start run"));
    assert!(!stage.stored.contains_key("cursed-logic-shop"));
    stage.send(Msg::Start);
    assert!(stage.html.contains("THE LADDER"), "a run needs an account");
    stage.press(&Msg::Manual(true));
    stage.key("Escape");
    assert!(!stage.html.contains("aria-modal"));

    stage.press(&Msg::Training);
    stage.press(&Msg::Lesson);
    // Not the stance it waits for.
    stage.key("2");
    assert!(stage.html.contains("Not that one"));
    for key in ["1", "s", "2", "a", "1", "f", "2", "d", "1", "A"] {
        stage.key(key);
        assert!(!stage.html.contains("Not that one"), "{key}");
        stage.wait(2_100.0);
    }
    stage.wait(1_000.0);
    assert!(stage.html.contains("Finish training") && stage.html.contains("PROCESS TERMINATED"));
    stage.press(&Msg::Lesson);
    assert!(stage.html.contains("THE LADDER") && stage.html.contains("Replay training"));
    assert_eq!(stage.stored[TAUGHT], "1");
    assert_eq!(stage.stored[SAVE], "{}", "training writes no run");
    assert!(!stage.asked.iter().any(|asked| asked.path == SCORE));
}

#[test]
fn a_run_kept_on_the_device_goes_on() {
    let play = Play::new(77, &[Pact::Glass, Pact::Blackout]);
    let mut stage = member(&[(SAVE, &kept(&play))]);
    assert!(stage.html.contains("Resume run (sector 1)"));
    // A look at the training duel does not lose it.
    stage.press(&Msg::Training);
    stage.press(&Msg::Trained);
    stage.press(&Msg::Resume);
    let offer = play.run.duel.as_ref().map(|duel| duel.stance_offer.clone()).unwrap();
    stage.press(&Msg::Do(Act::Stance(offer[2])));
    let after = play.after(&Act::Stance(offer[2])).unwrap();
    let now: Value = serde_json::from_str(&stage.stored[SAVE]).unwrap();
    assert_eq!(now, serde_json::from_str::<Value>(&kept(&after)).unwrap());
    // From its manual to the training duel, and it waits.
    stage.press(&Msg::Manual(true));
    stage.press(&Msg::Training);
    stage.press(&Msg::Trained);
    assert!(stage.html.contains("Resume run (sector 1)"));
    stage.press(&Msg::Resume);
    stage.press(&Msg::Abandon);
    assert!(!stage.stored.contains_key(SAVE) && !stage.html.contains("Resume run"));
}

#[test]
fn a_run_that_is_no_run_is_left_alone() {
    let play = Play::new(5, &[]);
    let mut over = play.clone();
    over.run.stage = cursed_logic::engine::run::Stage::Over;
    let old = kept(&play).replace("\"v\":1", "\"v\":0");
    for save in [old.as_str(), "{", "null", &kept(&over), r#"{"v":1,"run":{"mode":"run"},"rng":1,"startedAt":0}"#] {
        assert!(!member(&[(SAVE, save)]).html.contains("Resume run"), "{save}");
    }
}

#[test]
fn a_clash_is_shown_step_by_step() {
    let mut stage = member(&[("rmh:cursed-logic:settings", r#"{"minigames":false}"#)]);
    stage.press(&Msg::Start);
    stage.key("1");
    stage.sounds.clear();
    // Held down, a key is one press.
    stage.key("r");
    assert!(stage.html.contains("checked"));
    stage.press(&Msg::Commit(Action::Strike));
    assert!(stage.html.contains("···") && !stage.presses().iter().any(|press| press.contains("{\"Commit\"")));
    stage.wait(530.0);
    assert!(!stage.html.contains("···"));
    stage.wait(530.0);
    assert!(stage.html.contains("data-key=\"r-1\"") && stage.html.contains("data-key=\"foe-1\""));
    assert!(stage.sounds.len() >= 3);
    stage.wait(1_100.0);
    assert!(stage.html.contains("Choose a stance.") && stage.html.contains("Round 2"));
}

/// Plays until a small game of this name is on.
fn until(name: &str) -> Stage<Terminal> {
    for seed in 1..400 {
        let mut stage = member(&[(SAVE, &kept(&Play::new(seed, &[])))]);
        stage.press(&Msg::Resume);
        for key in ["1", if name == "choice" { "d" } else { "a" }] {
            stage.key(key);
        }
        stage.wait(1_050.0);
        if stage.html.contains(&format!("data-key=\"{name}\"")) {
            return stage;
        }
    }
    panic!("no {name} in 400 runs");
}

/// Thirty frames a second.
fn frames(stage: &mut Stage<Terminal>, ms: f64) {
    let end = stage.now + ms;
    while stage.now < end {
        stage.wait(33.0);
        stage.frame();
    }
}

#[test]
fn the_small_games_are_won_and_lost() {
    // The bar is in the zone halfway.
    let mut stage = until("press");
    frames(&mut stage, 470.0);
    stage.key(" ");
    assert!(stage.html.contains("Hit!"));
    stage.wait(450.0);
    assert!(stage.html.contains("data-key=\"r-1\""));
    let mut stage = until("press");
    frames(&mut stage, 1_000.0);
    assert!(stage.html.contains("Miss"));

    let mut stage = until("hold");
    frames(&mut stage, 300.0);
    assert!(!stage.html.contains("data-up"), "nothing is held yet");
    stage.send(Msg::Hand(Hand::Grip));
    assert!(stage.html.contains("data-up") && stage.html.contains("Brace (3)"));
    stage.send(Msg::Hand(Hand::Brace));
    assert!(stage.html.contains("Brace (2)"));
    stage.send(Msg::Hand(Hand::Let));
    assert!(stage.html.contains("Lost grip") && !stage.html.contains("data-up"));
    // The click that follows a press begins nothing.
    stage.send(Msg::Hand(Hand::Grip));
    stage.wait(350.0);
    assert!(stage.html.contains("data-key=\"r-1\""));

    let mut stage = until("choice");
    frames(&mut stage, 200.0);
    stage.press(&Msg::Hand(Hand::Choose(1)));
    assert!(stage.html.contains("Recovered") || stage.html.contains("Staggered"));
    let mut stage = until("choice");
    frames(&mut stage, 1_000.0);
    assert!(stage.html.contains("Too slow"));
    stage.wait(400.0);
    assert!(!stage.html.contains("cl-mini") && !stage.game.moving());
}

/// Presses anything a page offers, for whole runs: every screen draws, and every press is one the game knows.
#[test]
fn anything_can_be_pressed_in_any_order() {
    let threads: Vec<_> = (0..4).map(|part| std::thread::spawn(move || press_anything(part))).collect();
    let (mut seen, mut ended) = (BTreeSet::new(), 0);
    for thread in threads {
        let (some, ends) = thread.join().unwrap();
        seen.extend(some);
        ended += ends;
    }
    assert!(seen.len() == 10 && ended >= 16, "{ended} ended, seen {seen:?}");
}

/// Six runs. Gives what was seen and how many runs ended.
fn press_anything(part: u32) -> (BTreeSet<&'static str>, i32) {
    let mut dice = part as i32 + 11;
    let (mut seen, mut ended) = (BTreeSet::new(), 0);
    for round in 0..6 {
        let mut play = Play::new(round * 7919 + part, &[Pact::Double, Pact::Chaos]);
        match round {
            0 => {}
            // At the root, near its end.
            1 => (play.run.sector, play.run.max_integrity, play.run.integrity) = (5, 90, 90),
            _ => (play.run.integrity, play.run.max_integrity, play.run.decoders) = (400, 400, 2),
        }
        let mut stage = member(&[(SAVE, &kept(&play)), (TAUGHT, "1")]);
        stage.press(&Msg::Resume);
        for _ in 0..900 {
            let presses = stage.presses();
            let out = ["Abandon", "ToMenu", "Training", "Again"];
            let ways: Vec<_> = presses.iter().filter(|press| !out.iter().any(|way| press.contains(way))).collect();
            if !ways.is_empty() {
                stage.press_text(ways[(mulberry32(&mut dice) * ways.len() as f64) as usize]);
            }
            let ms = mulberry32(&mut dice) * 900.0;
            if stage.game.moving() {
                frames(&mut stage, ms)
            } else {
                stage.wait(ms)
            }
            for screen in ["duel", "milestone", "shop", "won", "summary", "press", "hold", "choice", "manual"] {
                if stage.html.contains(&format!("data-key=\"{screen}\"")) {
                    seen.insert(screen);
                }
            }
            if stage.html.contains("data-key=\"summary\"") {
                ended += 1;
                if stage.html.contains("ROOT ACCESS") {
                    seen.insert("victory");
                }
                ends_well(&mut stage);
                break;
            }
        }
    }
    (seen, ended)
}

fn ends_well(stage: &mut Stage<Terminal>) {
    assert!(!stage.stored.contains_key(SAVE), "a run that is over is not kept");
    let asked = stage.asked.iter().find(|asked| asked.path == SCORE).expect("a finished run is sent");
    assert!(asked.sent()["durationMs"].as_f64() > Some(0.0));
    let moment = json!({ "kind": "pb", "rank": 3 });
    stage.answer(SCORE, 200, json!({ "success": true, "ranked": true, "moment": moment, "unlocked": ["a", "b"] }));
    assert!(stage.html.contains("New personal best. Rank 3. 2 achievements unlocked."));
    let row = json!({
        "rank": 1, "username": "<Ada>", "score": 1234, "duels": 9, "sector": 5, "victory": true, "pacts": 2
    });
    while stage.answer(BOARD, 200, json!({ "entries": [row] })) {}
    assert!(stage.html.contains("&lt;Ada&gt;") && stage.html.contains("ROOT +2") && stage.html.contains("1,234"));
    stage.press(&Msg::Again);
    assert!(stage.html.contains("Round 1"));
}
