//! The game as a player has it: pages, presses and keys, without a browser.

use std::collections::BTreeSet;
use std::path::Path;

use kit::cx::User;
use kit::data::Text;
use kit::headless::{Stage, cover};
use kit::js::mulberry32;
use kit::{Start, act};
use serde_json::{Value, json};
use signal_forge::engine::run::Action;
use signal_forge::engine::save::{self, Meta};
use signal_forge::engine::state::{Mode, Phase, Run};
use signal_forge::ui::{Forge, Msg, Overlay, Tab};

const SAVE: &str = "/api/signal-forge/save";
const LOAD: &str = "/api/signal-forge/load";
const SCORE: &str = "/api/signal-forge/score";

fn member() -> Option<User> {
    Some(User { id: "u1".into(), name: Some("Ada".into()), ..User::default() })
}

fn signed_in(saved: Option<Value>) -> Stage<Forge> {
    let mut stage = Stage::new(Start::with(member(), &[]));
    let answer = match saved {
        Some(state) => json!({ "hasSavedRun": true, "runState": state }),
        None => json!({ "hasSavedRun": false }),
    };
    assert!(stage.answer(LOAD, 200, answer));
    stage
}

fn saved(run: Option<&Run>, meta: Meta) -> Value {
    serde_json::to_value(save::write(run, meta)).unwrap()
}

/// The run as it was last sent to the account.
fn sent(stage: &Stage<Forge>) -> Value {
    let last = stage.asked.iter().rev().find(|asked| asked.path == SAVE);
    last.expect("a save under way").sent()["runState"].clone()
}

#[test]
fn the_cover_is_what_the_menu_begins_with() {
    cover::<Forge>(&Path::new(env!("CARGO_MANIFEST_DIR")).join("cover.html"));
    let begins = "<div class=\"sf-page\"><div class=\"sf-root\"><div class=\"sf-backdrop\"";
    assert!(Stage::<Forge>::new(Start::default()).html.starts_with(begins));
}

#[test]
fn a_visitor_can_learn_and_look_but_not_play() {
    let mut stage = Stage::<Forge>::new(Start::default());
    assert!(stage.html.contains("href=\"/login\""));
    assert!(!stage.asked.iter().any(|asked| asked.path == LOAD));
    for tab in [Tab::Cards, Tab::Relics, Tab::Enemies, Tab::Ascension] {
        stage.send(Msg::Open(Overlay::Codex(tab)));
    }
    stage.key("Escape");
    assert!(!stage.html.contains("aria-modal"));
    stage.press(&Msg::Tutorial);
    // The first card fits the phrase, and must wait for its step.
    stage.key("1");
    for _ in 0..3 {
        stage.press_text(r#"{"Teach":"Next"}"#);
    }
    for _ in 0..3 {
        stage.key("1");
    }
    assert!(stage.html.contains("sf-fx-burst"));
    stage.wait(600.0);
    assert!(!stage.html.contains("sf-fx-"), "effects go when they are over");
    for _ in 0..2 {
        stage.press_text(r#"{"Teach":"Next"}"#);
    }
    for key in ["1", "v", "e"] {
        stage.key(key);
    }
    for _ in 0..2 {
        stage.press_text(r#"{"Teach":"Next"}"#);
    }
    assert!(stage.html.contains("sf-menu"));
    assert_eq!(stage.stored["rmh:signal-forge:tutorial-done"], "1");
    assert!(!stage.asked.iter().any(|asked| asked.path == SAVE), "nothing of a visitor's is sent");
}

#[test]
fn a_run_saved_before_goes_on() {
    let run = Run::new(77, 2, Mode::Timed).after(&Action::Node { lane: 1 }).unwrap();
    let meta = Meta { ascension_unlocked: 3, wins: 3, runs: 5, tutorial_done: true };
    let mut stage = signed_in(Some(saved(Some(&run), meta)));
    assert!(stage.html.contains("Continue: Act 1, floor 1"));
    assert!(stage.html.contains("3 wins in 5 runs"));
    stage.press(&Msg::Continue);
    assert!(stage.html.contains("sf-combat") && stage.html.contains("sf-beat-sweep"));
    assert!(kit::json::read::<Run>(&sent(&stage)["run"].to_string()).unwrap() == run, "the save is the run");
    // The metronome: 80 beats a minute, the first at once, every fourth louder.
    stage.sounds.clear();
    stage.wait(3_100.0);
    let loud = stage.sounds.iter().filter(|s| s.pitch[0].1 == 1320.0).count();
    assert_eq!((stage.sounds.len(), loud), (5, 2));
    // Looking away pauses, and the menu keeps the run.
    stage.send(kit::Game::away(&stage.game).unwrap());
    assert!(stage.html.contains("Paused"));
    stage.press(&Msg::ToMenu);
    assert!(stage.html.contains("Continue: Act 1, floor 1"));
}

#[test]
fn an_old_run_is_retired_and_said_so() {
    let mut stage = signed_in(Some(json!({ "floor": 12, "playerHp": 30, "score": 9000 })));
    assert!(stage.html.contains("floor 12, score 9,000"));
    stage.press(&Msg::Dismiss);
    assert!(!stage.html.contains("sf-notice"));
    assert_eq!(sent(&stage)["run"], Value::Null);
}

#[test]
fn saves_go_one_at_a_time_and_the_newest_wins() {
    let mut stage = signed_in(None);
    stage.press(&Msg::NewRun(0));
    stage.press(&Msg::Do(Action::Node { lane: 0 }));
    stage.key("e");
    let saves = |stage: &Stage<Forge>| stage.asked.iter().filter(|asked| asked.path == SAVE).count();
    assert_eq!(saves(&stage), 1);
    stage.answer(SAVE, 200, json!({ "success": true }));
    assert_eq!(saves(&stage), 0);
    stage.wait(4_000.0);
    assert_eq!(sent(&stage)["run"]["combat"]["turn"], 2);
    // One that is lost is sent again.
    stage.answer(SAVE, 429, Value::Null);
    stage.wait(11_000.0);
    assert_eq!(saves(&stage), 1);
    // A reader whose save could not be read must not have it overwritten.
    let mut lost = Stage::<Forge>::new(Start::with(member(), &[]));
    lost.send(Msg::Tutorial);
    lost.press_text(r#"{"Teach":"Skip"}"#);
    assert_eq!(saves(&lost), 0);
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
    let all = [
        Phase::Map,
        Phase::Combat,
        Phase::Reward,
        Phase::Shop,
        Phase::Rest,
        Phase::Event,
        Phase::Pick,
        Phase::Treasure,
        Phase::BossReward,
    ];
    let missing: Vec<_> = all.iter().filter(|phase| !seen.contains(&format!("{phase:?}"))).collect();
    assert!(missing.is_empty() && ended >= 10, "never shown: {missing:?}, {ended} ended, {seen:?}");
}

/// Six runs. Gives the screens seen and how many runs ended.
fn press_anything(part: i32) -> (BTreeSet<String>, i32) {
    let mut dice = part + 11;
    let (mut seen, mut ended) = (BTreeSet::new(), 0);
    for round in 0..6 {
        let mode = if round % 2 == 0 { Mode::Timed } else { Mode::Steady };
        let mut run = Run::new((round * 7919 + part) as u32, (round * 4 + part) % 11, mode);
        if round > 0 {
            (run.hp, run.max_hp, run.gold) = (400, 400, 500);
            for id in ["trip_hammer", "sunforge", "buzzkill", "prism", "hammerfall", "drop_forge", "overclock"] {
                run.gain(Text(id));
            }
        }
        let meta = Meta { ascension_unlocked: 10, ..Meta::default() };
        let mut stage = signed_in(Some(saved(Some(&run), meta)));
        stage.press(&Msg::Continue);
        for _ in 0..1200 {
            let presses = stage.presses();
            // Not out of the run.
            let out = ["Menu", "Abandon", "Flag", "Again"];
            let ways: Vec<_> = presses.iter().filter(|press| !out.iter().any(|way| press.contains(way))).collect();
            assert!(!ways.is_empty(), "a page with no way on: {}", stage.html);
            // The hand first, then the end of the turn.
            let cards: Vec<_> = ways.iter().filter(|press| press.contains("Play")).copied().collect();
            let from = if !cards.is_empty() && mulberry32(&mut dice) < 0.7 { &cards } else { &ways };
            let press = from[(mulberry32(&mut dice) * from.len() as f64) as usize].clone();
            stage.press_text(&press);
            stage.wait(mulberry32(&mut dice) * 900.0);
            stage.answer(SAVE, 200, json!({ "success": true }));
            let key = stage.html.split("sf-stage\" data-key=\"").nth(1).and_then(|key| key.split('"').next());
            seen.insert(key.and_then(|key| key.rsplit('-').next()).unwrap_or_default().to_owned());
            if stage.html.contains("sf-end ") {
                ended += 1;
                let scored = json!({ "ranked": true, "achievements": ["game.signal_forge.first_run"] });
                assert!(stage.answer(SCORE, 200, scored), "a finished run is sent");
                assert!(stage.html.contains("Score recorded.") && stage.html.contains("Strike the Anvil"));
                stage.press(&Msg::Again);
                break;
            }
        }
    }
    (seen, ended)
}

#[test]
fn a_message_reads_as_it_was_written() {
    for msg in [Msg::Do(Action::Rest { choice: signal_forge::engine::run::Resting::Heal }), Msg::Play(3), Msg::Vent] {
        let text = act(&msg);
        assert_eq!(act(&kit::json::read::<Msg>(&text).unwrap()), text);
    }
}
