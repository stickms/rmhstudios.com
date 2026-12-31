//! The assistant: what it is asked, and what becomes of what it proposes.

mod common;

use common::{HEALTH, bring, commands, device, editor, member};
use kit::headless::Stage;
use serde_json::{Value, json};
use tf2_hud::ai;
use tf2_hud::view::Tab;
use tf2_hud_editor::assistant::Msg as Ask;
use tf2_hud_editor::core::Question;
use tf2_hud_editor::{Editor, Msg};

const ROOT: &str = "Resource/UI/HudPlayerHealth.res";
const OTHER: &str = "resource/ui/scoreboard.res";

fn on(msg: Ask) -> Msg {
    Msg::Assistant(msg)
}

fn open() -> Stage<Editor> {
    let mut stage = editor(member(), "/tf2/hud-editor/editor");
    stage.send(Msg::Tab(Tab::Assistant));
    stage
}

/// What was sent last, with its number.
fn asked(stage: &mut Stage<Editor>) -> (Value, Value) {
    // What waited for its files comes in a moment.
    stage.wait(0.0);
    let mut all = commands(stage, "ask");
    assert_eq!(all.len(), 1);
    let one = all.remove(0);
    (one[0].clone(), serde_json::from_str(one[1].as_str().unwrap()).unwrap())
}

fn answer(stage: &mut Stage<Editor>, turn: &Value, status: u16, body: Value) {
    device(stage, "assistant:answer", json!([turn, status, body.to_string()]));
}

fn set(file: &str, key: &str, value: &str) -> Value {
    json!({ "file": file, "op": "set", "path": [ROOT, "HudPlayerHealth", key], "value": value })
}

fn wide(stage: &Stage<Editor>) -> bool {
    stage.game.core.text(HEALTH).unwrap().contains("\"300\"")
}

/// Asks for a wider panel, up to the offer.
fn offer(stage: &mut Stage<Editor>, changes: Value) {
    stage.send(on(Ask::Typed("Make it wider".into())));
    stage.press(&on(Ask::Enter));
    let (turn, _) = asked(stage);
    answer(stage, &turn, 200, json!({ "files": [HEALTH] }));
    bring(stage);
    let (turn, _) = asked(stage);
    answer(stage, &turn, 200, json!({ "summary": "Wider", "changes": changes, "malformed": 1 }));
}

#[test]
fn a_wish_finds_its_files_and_is_done_in_one_step() {
    let mut stage = open();
    stage.press(&on(Ask::Say("Make the health number bigger".into())));
    let (turn, first) = asked(&mut stage);
    assert_eq!(
        (&first["stage"], &first["message"], &first["history"]),
        (&json!("select"), &json!("Make the health number bigger"), &json!([]))
    );
    assert!(first["paths"].as_array().unwrap().contains(&json!(HEALTH)));
    assert!(stage.html.contains("Finding the right files…"));
    // A file that is not here yet is waited for.
    answer(&mut stage, &turn, 200, json!({ "files": [HEALTH, OTHER, "resource/ui/none.res"] }));
    stage.wait(0.0);
    assert!(stage.html.contains("Working out the changes…") && commands(&mut stage, "ask").is_empty());
    bring(&mut stage);
    let (turn, second) = asked(&mut stage);
    assert_eq!((&second["stage"], second["files"].as_array().unwrap().len()), (&json!("edit"), 2));
    assert_eq!(second["files"][0]["text"], json!(ai::excerpt(HEALTH, &stage.game.core.text(HEALTH).unwrap())));
    assert!(second.get("context").is_none());
    let changes = json!([set(HEALTH, "wide", "300"), set("resource/ui/unseen.res", "wide", "1"), { "file": 1 }]);
    answer(&mut stage, &turn, 200, json!({ "summary": "", "changes": changes, "malformed": 0 }));
    assert!(stage.html.contains("Here is what I would change.") && stage.html.contains("What would change"));
    assert!(stage.html.contains("HudPlayerHealth › wide") && stage.html.contains("2 suggested change"));
    assert!(!wide(&stage));

    let steps = stage.game.core.project.past.len();
    stage.press(&on(Ask::Apply(2)));
    assert!(wide(&stage) && stage.game.core.project.past.len() == steps + 1);
    assert_eq!(stage.game.core.project.past.last().unwrap().label, "AI: Here is what I would change.");
    assert!(stage.html.contains("What changed"));
    stage.press(&on(Ask::Undo(2)));
    assert!(!wide(&stage) && stage.html.contains("Not applied."));
    // The next wish carries what was said.
    stage.send(on(Ask::Say("And taller".into())));
    assert_eq!(asked(&mut stage).1["history"].as_array().unwrap().len(), 2);
}

#[test]
fn undo_is_offered_only_for_the_last_edit() {
    let mut stage = open();
    offer(&mut stage, json!([set(HEALTH, "wide", "300")]));
    assert!(stage.html.contains("1 suggested change"));
    stage.press(&on(Ask::Apply(2)));
    common::edit(&mut stage, HEALTH, "\"300\"", "\"310\"");
    assert!(!stage.presses().contains(&kit::act(&on(Ask::Undo(2)))));
    stage.send(on(Ask::Undo(2)));
    assert!(stage.game.core.text(HEALTH).unwrap().contains("\"310\""));

    let mut stage = open();
    offer(&mut stage, json!([set(HEALTH, "wide", "300")]));
    stage.press(&on(Ask::Discard(2)));
    stage.send(on(Ask::Apply(2)));
    assert!(!wide(&stage));
    // What is so already is nothing to do.
    let mut stage = open();
    offer(&mut stage, json!([set(HEALTH, "wide", "250")]));
    assert!(stage.html.contains("Nothing in the files needs to change.") && !stage.html.contains("Apply to my HUD"));
}

#[test]
fn a_stopped_wish_is_not_listened_to() {
    let mut stage = open();
    stage.send(on(Ask::Say("one".into())));
    let (old, _) = asked(&mut stage);
    stage.send(on(Ask::Say("two".into())));
    assert!(commands(&mut stage, "ask").is_empty(), "one at a time");
    stage.press(&on(Ask::Stop));
    answer(&mut stage, &old, 200, json!({ "files": [HEALTH] }));
    assert!(commands(&mut stage, "ask").is_empty() && !stage.html.contains("Working out"));
    stage.send(on(Ask::Say("three".into())));
    let (new, _) = asked(&mut stage);
    answer(&mut stage, &old, 500, json!({}));
    assert!(stage.html.contains("Finding the right files…"));
    answer(&mut stage, &new, 200, json!({ "files": [] }));
    assert!(stage.html.contains("I could not tell which part"));
}

#[test]
fn what_goes_wrong_is_said() {
    for (status, body, words) in [
        (402, json!({}), "monthly"),
        (429, json!({}), "Too many requests."),
        (0, json!(""), "Something went wrong asking the assistant."),
        (200, json!("x"), "Something went wrong asking the assistant."),
        (200, json!({ "unavailable": true, "reason": "failed" }), "The assistant is not available right now."),
        (401, json!({}), "Use the HUD assistant needs an account"),
    ] {
        let mut stage = open();
        stage.send(on(Ask::Say("x".into())));
        let (turn, _) = asked(&mut stage);
        answer(&mut stage, &turn, status, body);
        let words = if status == 402 { "AI allowance." } else { words };
        assert!(stage.html.contains(words), "{status}");
        assert!(!stage.html.contains("Finding the right files…"));
    }
    let mut stage = editor(None, "/tf2/hud-editor/editor");
    stage.send(Msg::Tab(Tab::Assistant));
    stage.press(&on(Ask::Say("Make the health number bigger".into())));
    assert!(stage.html.contains("needs an account") && commands(&mut stage, "ask").is_empty());
    stage.press(&on(Ask::Unsigned));
    assert!(!stage.html.contains("needs an account"));
}

#[test]
fn a_question_from_elsewhere_brings_its_files() {
    let mut stage = open();
    let about = ai::problem_context(HEALTH, "bad", "A panel is off the screen", Some(3));
    stage.game.core.question = Some(Question { prompt: "Fix it".into(), send: true, about: Some(about.clone()) });
    stage.send(Msg::Close);
    let (_, body) = asked(&mut stage);
    assert_eq!(
        (&body["stage"], &body["context"], &body["files"][0]["path"]),
        (&json!("edit"), &json!(about.notes), &json!(HEALTH))
    );
    assert!(stage.html.contains("About: A panel is off the screen"));
    // While that one runs another waits in the field.
    stage.game.core.question = Some(Question { prompt: "More".into(), send: true, about: None });
    stage.send(Msg::Close);
    assert!(stage.html.contains("value=\"More\"") && commands(&mut stage, "ask").is_empty());

    // On a phone it is a sheet.
    device(&mut stage, "media", json!(false));
    stage.press(&Msg::Over(tf2_hud_editor::Over::Assistant));
    assert!(stage.html.contains("app-sheet") && stage.html.contains("HUD assistant"));
}
