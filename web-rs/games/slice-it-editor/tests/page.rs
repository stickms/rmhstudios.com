//! The editor as its member has it: pages, presses, keys and the pointer, without a browser.

use std::collections::BTreeSet;
use std::path::Path;

use kit::cx::User;
use kit::headless::{Stage, cover};
use kit::js::mulberry32;
use kit::{Key, Pointer, Pointing, Start};
use serde_json::{Value, json};
use slice_it_editor::ui::{Editor, Msg, Op};

const SONG: &str = "/api/slice-it/songs/s1";
const SEED: &str = "/api/slice-it/charts";
const TIERS: [&str; 4] = ["easy", "normal", "hard", "expert"];

fn member() -> Start {
    let user = User { id: "u1".into(), name: Some("Ada".into()), ..User::default() };
    Start::with(Some(user), &[]).at("/slice-it/edit/s1")
}

fn note(id: &str, time: f64, lane: i32) -> Value {
    json!({ "id": id, "time": time, "type": "STANDARD", "lane": lane })
}

fn charts() -> Value {
    let charts: Vec<Value> = TIERS
        .iter()
        .map(|tier| {
            json!({ "id": format!("c-{tier}"), "songId": "s1", "authorId": "u1", "difficulty": tier, "keys": 2,
                "name": tier, "status": "draft", "isGenerated": false, "chartHash": "h", "updatedAt": "",
                "notes": [note("a", 2.0, 0), note("b", 4.0, 1)] })
        })
        .collect();
    json!({ "charts": charts })
}

fn open() -> Stage<Editor> {
    let mut stage = Stage::<Editor>::new(member());
    assert!(stage.html.contains("aria-busy=\"true\""));
    let song = json!({ "id": "s1", "title": "One", "artist": "Ada", "duration": 30, "bpm": 120, "audioUrl": "/a.ogg" });
    assert!(stage.answer(SONG, 200, song));
    assert_eq!(stage.asked[0].sent(), json!({ "songId": "s1", "keys": 2 }));
    assert!(stage.answer(SEED, 200, charts()));
    assert!(stage.html.contains("role=\"application\""));
    stage
}

fn ctrl(key: &str) -> Key {
    Key { key: key.into(), ctrl: true, ..Key::default() }
}

/// The writes under way, and what each sends.
fn writes(stage: &Stage<Editor>) -> Vec<(String, Value)> {
    stage.asked.iter().filter(|a| a.method == "PATCH").map(|a| (a.path.clone(), a.sent())).collect()
}

fn answer_writes(stage: &mut Stage<Editor>, status: u16) {
    for (path, _) in writes(stage) {
        assert!(stage.answer(&path, status, json!({ "error": "No room" })));
    }
}

fn dirty(stage: &Stage<Editor>) -> bool {
    stage.game.state.revision != stage.game.state.last_saved_revision
}

#[test]
fn a_visitor_is_told_why_and_nothing_is_written() {
    let mut stage = Stage::<Editor>::new(Start::with(None, &[]).at("/slice-it/edit/s1"));
    assert!(stage.answer(SONG, 200, json!({ "id": "s1" })));
    assert!(stage.answer(SEED, 401, json!({ "error": "Unauthorized" })));
    assert!(stage.html.contains("Unauthorized") && stage.html.contains("href=\"/slice-it\""));
    stage.wait(60_000.0);
    stage.send(Msg::Away);
    assert!(writes(&stage).is_empty());
}

#[test]
fn charts_that_cannot_be_read_are_never_written_over() {
    let mut stage = Stage::<Editor>::new(member());
    assert!(stage.answer(SONG, 200, json!({ "id": "s1" })));
    let mut strange = charts();
    strange["charts"][0]["notes"][0]["time"] = json!("soon");
    assert!(stage.answer(SEED, 200, strange));
    stage.wait(60_000.0);
    assert!(writes(&stage).is_empty() && !stage.html.contains("role=\"application\""));
}

#[test]
fn an_edit_is_saved_as_the_server_takes_it_and_undone() {
    let mut stage = open();
    stage.chord(ctrl("a"));
    stage.key("ArrowRight");
    assert!(dirty(&stage) && stage.html.contains("Normal •"));
    stage.chord(ctrl("s"));
    let sent = writes(&stage);
    let normal = sent.iter().find(|(path, _)| path == "/api/slice-it/charts/c-normal").unwrap();
    assert_eq!(normal.1["kind"], "manual");
    let first = &normal.1["notes"][0];
    assert_eq!((&first["id"], first["time"].as_f64(), &first["lane"]), (&json!("a"), Some(2.0), &json!(1)));
    assert_eq!(normal.1["timingPoints"], json!([{ "time": 0, "bpm": 120, "meter": 4 }]), "the song's own tempo");
    assert!(normal.1.get("label").is_none());
    answer_writes(&mut stage, 200);
    assert!(!dirty(&stage) && stage.html.contains("Chart saved") && !stage.html.contains("Normal •"));
    stage.chord(ctrl("z"));
    assert_eq!(stage.game.state.charts.normal.notes[0].lane, 0);
    assert!(dirty(&stage), "undoing is a change to save");
}

#[test]
fn a_save_that_fails_keeps_everything_for_the_next() {
    let mut stage = open();
    stage.chord(ctrl("a"));
    stage.key("Delete");
    stage.wait(20_000.0);
    let first = writes(&stage).len();
    assert!(first > 0);
    answer_writes(&mut stage, 500);
    assert!(dirty(&stage) && stage.game.state.charts.normal.dirty && !stage.game.state.saving);
    assert!(stage.html.contains("No room"));
    stage.wait(20_000.0);
    assert_eq!(writes(&stage).len(), first);
}

#[test]
fn what_is_edited_while_a_save_is_away_is_saved_next() {
    let mut stage = open();
    stage.chord(ctrl("a"));
    stage.key("ArrowRight");
    stage.send(Msg::Save);
    // A note moves and the tempo changes while the writes are on their way.
    stage.key("ArrowLeft");
    stage.send(Msg::Bpm(0, "90".into()));
    let under_way = writes(&stage).len();
    stage.send(Msg::Save);
    assert_eq!(writes(&stage).len(), under_way, "one save at a time");
    answer_writes(&mut stage, 200);
    assert!(dirty(&stage));
    stage.send(Msg::Save);
    let sent = writes(&stage);
    assert_eq!(sent.len(), 4, "the timing map is on every chart: {sent:?}");
    assert!(sent.iter().all(|(_, body)| body["timingPoints"][0]["bpm"] == 90));
}

#[test]
fn publishing_saves_first_and_a_failed_save_publishes_nothing() {
    let mut stage = open();
    stage.chord(ctrl("a"));
    stage.key("ArrowRight");
    stage.send(Msg::Publish);
    assert!(!stage.asked.iter().any(|a| a.method == "POST" && a.path.starts_with("/api/slice-it/charts/")));
    answer_writes(&mut stage, 500);
    assert!(!stage.asked.iter().any(|a| a.method == "POST" && a.path.starts_with("/api/slice-it/charts/")));
    stage.send(Msg::Publish);
    answer_writes(&mut stage, 200);
    let asked = stage.asked.iter().find(|a| a.path == "/api/slice-it/charts/c-normal").unwrap();
    assert_eq!((asked.method, asked.sent()), ("POST", json!({ "status": "public" })));
    let mut answer = charts()["charts"][1].clone();
    answer["status"] = json!("public");
    assert!(stage.answer("/api/slice-it/charts/c-normal", 200, answer));
    assert!(stage.html.contains("Return to draft"));
}

#[test]
fn a_named_version_is_saved_and_a_stored_one_restored_and_taken_back() {
    let mut stage = open();
    stage.send(Msg::Versions(true));
    let list = "/api/slice-it/charts/c-normal/revisions?limit=50";
    let rows = json!({ "revisions": [{ "id": "r1", "kind": "manual", "label": "Before", "noteCount": 1,
        "createdAt": "2026-12-30T10:00:00Z" }] });
    assert!(stage.answer(list, 200, rows.clone()));
    assert!(stage.html.contains("Before") && stage.html.contains("1 note"));
    stage.press(&Msg::NameAsk);
    stage.press(&Msg::NameOk);
    assert!(stage.html.contains("Enter a name."));
    stage.send(Msg::Name(" Mine ".into()));
    stage.press(&Msg::NameOk);
    let sent = writes(&stage);
    assert_eq!(sent.len(), 1, "only the open difficulty, though nothing changed");
    assert_eq!((&sent[0].1["label"], &sent[0].1["kind"]), (&json!("Mine"), &json!("manual")));
    answer_writes(&mut stage, 200);
    assert!(stage.answer(list, 200, rows));
    stage.press(&Msg::VersionRestore("r1".into()));
    let old =
        json!({ "id": "r1", "kind": "manual", "createdAt": "2026-12-30T10:00:00Z", "notes": [note("z", 9.0, 0)] });
    assert!(stage.answer("/api/slice-it/charts/c-normal/revisions/r1", 200, old));
    assert_eq!(stage.game.state.charts.normal.notes.len(), 1);
    stage.press(&Msg::ToastUndo);
    assert_eq!(stage.game.state.charts.normal.notes.len(), 2);
}

#[test]
fn the_pointer_places_drags_and_erases() {
    let mut stage = open();
    stage.send(Msg::Tool(slice_it_editor::editor::types::EditorTool::Place));
    let at = |what, x, y| Pointer {
        on: "timeline".into(),
        what,
        x,
        y,
        width: 800.0,
        height: 500.0,
        primary: true,
        ..Pointer::default()
    };
    // The playhead is at 0.78 of the height; 260 pixels a second.
    stage.pointer(&at(Pointing::Down, 266.0, 390.0 - 260.0));
    stage.pointer(&at(Pointing::Up, 266.0, 390.0 - 260.0));
    let notes = stage.game.state.charts.normal.notes.len();
    assert_eq!(notes, 3);
    stage.pointer(&Pointer { button: 2, ..at(Pointing::Down, 266.0, 390.0 - 260.0) });
    stage.pointer(&at(Pointing::Up, 266.0, 390.0 - 260.0));
    assert_eq!(stage.game.state.charts.normal.notes.len(), 2);
    stage.pointer(&Pointer { dy: -260.0, ..at(Pointing::Wheel, 200.0, 100.0) });
    assert_eq!(stage.game.state.playhead, 1.0);
}

#[test]
fn the_keys_open_and_move_through_what_is_there() {
    let mut stage = open();
    stage.key("?");
    assert!(stage.html.contains("Keyboard shortcuts") && stage.html.contains("aria-modal"));
    stage.key("Escape");
    assert!(!stage.html.contains("aria-modal"));
    stage.press(&Msg::Menu(true));
    assert!(stage.html.contains("role=\"menu\""));
    stage.key("Escape");
    assert!(!stage.html.contains("role=\"menu\""));
    // Tab changes the difficulty only on the timeline, and leaves it after the last.
    let tab = |at: &str| Key { key: "Tab".into(), at: at.into(), ..Key::default() };
    assert!(kit::Game::key(&stage.game, &tab("")).is_none());
    stage.chord(tab("timeline"));
    stage.chord(tab("timeline"));
    assert!(stage.html.contains("aria-selected=\"true\" tabindex=\"0\""));
    assert!(kit::Game::key(&stage.game, &tab("timeline")).is_none());
    // A playtest takes the keyboard.
    stage.key(" ");
    assert!(stage.game.state.playtesting);
    assert!(kit::Game::key(&stage.game, &ctrl("z")).is_none());
    stage.key("Escape");
    assert!(!stage.game.state.playtesting);
}

#[test]
fn any_press_and_key_leaves_a_page_that_can_be_drawn() {
    let mut stage = open();
    let mut dice = 7;
    let mut seen = BTreeSet::new();
    let keys = ["a", "Delete", "ArrowUp", "ArrowLeft", "Escape", "?", "1", "3", " ", "[", "]", "PageUp", "End", "e"];
    for i in 0..1500 {
        let roll = |n: usize, dice: &mut i32| ((mulberry32(dice) * n as f64) as usize).min(n - 1);
        match roll(6, &mut dice) {
            0 => {
                let key = keys[roll(keys.len(), &mut dice)];
                let held = roll(4, &mut dice) == 0;
                stage.chord(Key {
                    key: key.into(),
                    ctrl: held,
                    dialog: stage.html.contains("aria-modal"),
                    ..Key::default()
                });
            }
            1 => stage.send(Msg::Run([Op::Copy, Op::Paste, Op::Mirror, Op::Duplicate][roll(4, &mut dice)])),
            _ => {
                let presses = stage.presses();
                if !presses.is_empty() {
                    stage.press_text(&presses[roll(presses.len(), &mut dice)]);
                }
            }
        }
        if i % 50 == 0 {
            stage.wait(400.0);
            stage.frame();
        }
        for screen in ["data-slot=\"dialog-content\"", "role=\"menu\"", "data-key=\"timing\""] {
            if stage.html.contains(screen) {
                seen.insert(screen);
            }
        }
    }
    assert_eq!(seen.len(), 3, "{seen:?}");
}

#[test]
fn the_cover_is_the_frame_with_no_words() {
    cover::<Editor>(&Path::new(env!("CARGO_MANIFEST_DIR")).join("cover.html"));
}
