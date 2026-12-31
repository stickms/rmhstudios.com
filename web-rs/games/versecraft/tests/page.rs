//! The game as a player has it: pages, presses and keys, without a browser.

use std::collections::BTreeSet;
use std::path::Path;

use kit::cx::User;
use kit::headless::{Stage, cover};
use kit::{Game, Start, act};
use serde_json::{Value, json};
use versecraft::engine::store::Act;
use versecraft::engine::types::Screen;
use versecraft::ui::{Dragged, Msg, Versecraft, menus};

const SLOT: &str = "versecraft-save-0";
const SAVE: &str = "/api/versecraft/save";
const WORLD: &str = "/api/versecraft/world";

fn member() -> Option<User> {
    Some(User { id: "u1".into(), name: Some("Ada".into()), ..User::default() })
}

fn visitor(kept: &[(&str, &str)]) -> Stage<Versecraft> {
    Stage::new(Start::with(None, kept))
}

fn screen(stage: &Stage<Versecraft>) -> Screen {
    stage.game.store.state.screen
}

fn go(stage: &mut Stage<Versecraft>, to: Screen) {
    stage.send(Msg::Do(Act::SetScreen(to)));
}

/// What slot 0 holds, as JSON.
fn saved(stage: &Stage<Versecraft>) -> Value {
    serde_json::from_str(&stage.stored[SLOT]).unwrap()
}

/// Begins a story. No writer answers, so the story is the one made on the device.
fn begin(stage: &mut Stage<Versecraft>) {
    stage.send(Msg::Do(Act::Start {
        seed: Some("MOON-1".into()),
        prompt: Some(String::new()),
        name: Some("Ada".into()),
    }));
    assert!(stage.answer(WORLD, 503, json!({})), "the world is asked for");
}

#[test]
fn the_cover_is_what_the_game_begins_with() {
    cover::<Versecraft>(&Path::new(env!("CARGO_MANIFEST_DIR")).join("cover.html"));
}

#[test]
fn a_visitor_reads_a_new_story_and_it_is_kept() {
    let mut stage = visitor(&[]);
    assert_eq!(screen(&stage), Screen::Menu);
    begin(&mut stage);
    assert_eq!((screen(&stage), stage.address.as_deref()), (Screen::Dialogue, Some("s=dialogue")));
    assert_eq!(saved(&stage)["state"]["seed"], "moon-1");
    // The line is written letter by letter; the first press finishes it, the next goes on.
    let at = stage.game.store.state.current_dialogue_index;
    assert!(stage.html.contains("animate-pulse"));
    stage.press(&Msg::Click);
    assert_eq!(stage.game.store.state.current_dialogue_index, at);
    assert!(!stage.html.contains("animate-pulse\""));
    // On through the chapter by the keyboard, a choice where one is asked.
    for _ in 0..600 {
        if screen(&stage) != Screen::Dialogue || stage.game.store.state.current_chapter_index > 0 {
            break;
        }
        stage.wait(20_000.0);
        match stage.presses().iter().find(|p| p.contains("\"choose\"")) {
            Some(choice) => {
                let choice = choice.clone();
                stage.press_text(&choice);
            }
            None => stage.key("Enter"),
        }
        stage.answer("/api/versecraft/chapter", 500, json!({}));
    }
    assert!(stage.game.store.state.playtime > 0.0);
    stage.send(Msg::Do(Act::Flush));
    assert_eq!(saved(&stage)["state"]["gameStarted"], true);
    assert!(!stage.asked.iter().any(|a| a.path == SAVE), "a visitor's story stays here");
}

#[test]
fn a_poem_moment_is_given() {
    let mut stage = visitor(&[]);
    begin(&mut stage);
    for _ in 0..600 {
        if screen(&stage) == Screen::GenPoem {
            break;
        }
        stage.wait(20_000.0);
        match stage.presses().iter().find(|p| p.contains("\"choose\"")) {
            Some(choice) => {
                let choice = choice.clone();
                stage.press_text(&choice);
            }
            None => stage.key(" "),
        }
        stage.answer("/api/versecraft/chapter", 500, json!({}));
    }
    assert_eq!(screen(&stage), Screen::GenPoem);
    let words: Vec<String> =
        stage.game.store.state.current_gen_poem.as_ref().unwrap().words.iter().take(3).map(|w| w.id.clone()).collect();
    for word in &words {
        stage.press(&Msg::Pick(word.clone()));
    }
    stage.press(&Msg::Give);
    assert!(stage.html.contains("closeness") && stage.game.store.state.total_poems_written == 1.0);
    stage.press(&Msg::Do(Act::AdvanceChapter));
    stage.answer("/api/versecraft/chapter", 500, json!({}));
    let s = &stage.game.store.state;
    assert_eq!(
        (s.screen, s.current_chapter_index),
        (Screen::Dialogue, 2),
        "{} {:?}",
        s.gen_loading,
        stage.asked.iter().map(|a| &a.path).collect::<Vec<_>>()
    );
}

/// Plays the written story until a screen of this name is on.
fn story_until(stage: &mut Stage<Versecraft>, wanted: Screen) {
    for _ in 0..600 {
        if screen(stage) == wanted {
            return;
        }
        stage.wait(20_000.0);
        match stage.presses().iter().find(|p| p.contains("storyChoose")) {
            Some(choice) => {
                let choice = choice.clone();
                stage.press_text(&choice);
            }
            None => stage.key("Enter"),
        }
    }
    panic!("no {wanted:?}");
}

#[test]
fn the_written_story_has_its_puzzles() {
    let mut stage = visitor(&[]);
    stage.send(Msg::Do(Act::NewGame));
    // A story without a world is the written one.
    stage.send(Msg::Do(Act::Load { local: Some(r#"{"state":{"mode":"legacy","gameStarted":true}}"#.into()) }));
    story_until(&mut stage, Screen::PuzzleWordSelect);
    // The first poem's tutorial holds the keyboard until it is done.
    assert!(stage.html.contains("aria-modal"));
    stage.press(&Msg::Tutorial(Some(1)));
    assert!(stage.html.contains("Reading the Room"));
    stage.key("Escape");
    assert!(!stage.html.contains("aria-modal"));
    let puzzle = stage.game.store.state.current_puzzle.clone().unwrap();
    let most = puzzle.required_word_count.unwrap() as usize;
    for word in puzzle.word_pool.unwrap().iter().take(most) {
        stage.press(&Msg::Do(Act::ToggleWord(word.id.clone())));
    }
    stage.press(&Msg::Do(Act::SubmitWords));
    assert_eq!(screen(&stage), Screen::Presentation);
    assert!(!stage.html.contains("Continue"), "the poem is shown first");
    stage.wait(3_600.0);
    stage.press(&Msg::Do(Act::ClosePresentation));
    assert_eq!(screen(&stage), Screen::Dialogue);
}

#[test]
fn lines_are_arranged_by_arrows_keys_and_a_drag() {
    let mut stage = visitor(&[]);
    let line = |id: &str| {
        format!(
            r#"{{"id":"{id}","text":"{id}","flowsWellAfter":[],"flowsWellBefore":[],"clashesWith":[],"strongOpener":false,"strongCloser":false,"emotionalIntensity":1,"toneShift":0}}"#
        )
    };
    let puzzle = format!(
        r#"{{"id":"p","type":"line_arrange","theme":"T","promptText":"","lines":[{},{},{}],"optimalOrders":[["a","b","c"]]}}"#,
        line("a"),
        line("b"),
        line("c")
    );
    stage.send(Msg::Do(Act::StartPuzzle(puzzle)));
    let order = |stage: &Stage<Versecraft>| stage.game.store.state.arranged_line_ids.join("");
    stage.press(&Msg::Move(0, 1));
    assert_eq!(order(&stage), "bac");
    stage.key_at("ArrowDown", "line:a");
    assert_eq!(order(&stage), "bca");
    let at = |phase: &str, y: f64, top: f64| Msg::Drag {
        id: "b".into(),
        drag: Dragged { phase: phase.into(), at: vec![0.0, y, 0.0, 0.0, top, 44.0, top + 60.0, 800.0, 600.0] },
    };
    assert!(stage.html.contains("data-drag="));
    stage.send(at("down", 30.0, 0.0));
    stage.send(at("move", 70.0, 0.0));
    assert_eq!(order(&stage), "cba");
    // Still inside its new place, it stays.
    stage.send(at("move", 72.0, 68.0));
    assert_eq!(order(&stage), "cba");
    stage.send(at("move", 40.0, 68.0));
    assert_eq!(order(&stage), "bca");
    stage.send(at("up", 40.0, 0.0));
    stage.send(at("move", 500.0, 0.0));
    assert_eq!(order(&stage), "bca");
    stage.press(&Msg::Do(Act::SubmitLines));
    assert_eq!(screen(&stage), Screen::Presentation);
}

#[test]
fn a_member_goes_on_from_the_account_or_the_device() {
    let mut first = visitor(&[]);
    begin(&mut first);
    let kept = first.stored[SLOT].clone();
    let state = saved(&first)["state"].clone();

    // A reload with the screen in the address takes slot 0 up again.
    let start = Start::with(member(), &[(SLOT, &kept)]).asked("s=journal");
    let stage = Stage::<Versecraft>::new(start);
    assert_eq!((screen(&stage), stage.game.store.state.seed.as_str()), (Screen::Journal, "moon-1"));

    // The account is asked, and asked once more when it does not answer.
    let mut stage = Stage::<Versecraft>::new(Start::with(member(), &[]));
    while stage.answer(SAVE, 200, json!({ "saveData": null })) {}
    stage.send(Msg::Do(Act::Continue { local: None }));
    assert!(stage.answer(SAVE, 502, json!({})));
    stage.wait(1_100.0);
    assert!(stage.answer(SAVE, 200, json!({ "saveData": state, "progress": null })));
    assert_eq!((screen(&stage), stage.game.store.state.seed.as_str()), (Screen::Dialogue, "moon-1"));

    // With no answer at all, the device's own.
    let mut stage = Stage::<Versecraft>::new(Start::with(member(), &[(SLOT, &kept)]));
    stage.send(Msg::Do(Act::Continue { local: Some(kept.clone()) }));
    stage.wait(45_000.0);
    assert_eq!(screen(&stage), Screen::Dialogue);
}

#[test]
fn a_save_to_the_account_waits_and_is_sent_once() {
    let mut stage = Stage::<Versecraft>::new(Start::with(member(), &[]));
    begin(&mut stage);
    let posts = |stage: &Stage<Versecraft>| stage.asked.iter().filter(|a| a.path == SAVE && a.method == "POST").count();
    stage.send(Msg::Do(Act::Flush));
    stage.send(Msg::Do(Act::Flush));
    assert_eq!(posts(&stage), 0);
    stage.wait(2_100.0);
    assert_eq!(posts(&stage), 1);
    let sent = stage.asked.iter().find(|a| a.method == "POST" && a.path == SAVE).unwrap().sent();
    assert_eq!(sent["saveData"]["seed"], "moon-1");
}

#[test]
fn anything_pressed_in_any_order_reaches_every_screen() {
    let mut stage = visitor(&[]);
    begin(&mut stage);
    let mut seen = BTreeSet::new();
    let mut dice = 11;
    for turn in 0..3_000 {
        seen.insert(format!("{:?}", screen(&stage)));
        stage.wait(if turn % 7 == 0 { 20_000.0 } else { 900.0 });
        stage.answer("/api/versecraft/chapter", 500, json!({}));
        stage.answer(WORLD, 500, json!({}));
        let presses: Vec<String> = stage.presses().into_iter().filter(|p| !p.contains("Quit")).collect();
        if presses.is_empty() || turn % 97 == 96 {
            go(&mut stage, Screen::Menu);
            continue;
        }
        let i = (kit::js::mulberry32(&mut dice) * presses.len() as f64) as usize;
        stage.press_text(&presses[i]);
    }
    for wanted in [Screen::Menu, Screen::Dialogue, Screen::Cast, Screen::Settings, Screen::WorldSetup] {
        assert!(seen.contains(&format!("{wanted:?}")), "{wanted:?} of {seen:?}");
    }
    let _ = (act(&Msg::Menu(menus::Msg::Back)), Versecraft::ID);
}
