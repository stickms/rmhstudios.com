//! The game as a player has it: pages, presses, keys and frames, without a browser.

use std::collections::BTreeSet;
use std::path::Path;

use kit::cx::User;
use kit::headless::{Stage, cover};
use kit::js::mulberry32;
use kit::{Start, act};
use serde_json::{Value, json};
use vega::engine::data::{MapId, TargetMode, TowerType};
use vega::engine::sim::{Act, Sim};
use vega::ui::page::{Pointer, point};
use vega::ui::{Msg, Vega};

const RUN: &str = "rmh:vega:run";
const SCORE: &str = "/api/vega/score";
const CLAIM: &str = "/api/games/vega/assist-run";
const BOARD: &str = "/api/vega/leaderboard";

fn member() -> Option<User> {
    Some(User { id: "u1".into(), name: Some("Ada".into()), ..User::default() })
}

fn signed_in(kept: &[(&str, &str)]) -> Stage<Vega> {
    Stage::new(Start::with(member(), kept))
}

/// Begins a run whose claim says `profile`.
fn begin(stage: &mut Stage<Vega>, msg: Msg, profile: Value) {
    stage.press(&msg);
    assert!(stage.answer(CLAIM, 200, json!({ "profile": profile })));
}

fn plain() -> Value {
    json!({ "ranked": true, "holdToPress": false, "speedFloor": 1, "calmVisuals": false, "colorSafe": false, "noTimedInput": false })
}

/// Frames at `hz` for `ms`.
fn run_for(stage: &mut Stage<Vega>, ms: f64, hz: f64) {
    let frames = (ms * hz / 1000.0).round() as u32;
    for _ in 0..frames {
        stage.wait(1000.0 / hz);
        stage.frame();
    }
}

fn click(stage: &mut Stage<Vega>, cx: i32, cy: i32, mouse: bool) {
    point(Some(Pointer::over(cx, cy, mouse)));
    stage.send(Msg::Tap);
}

fn serum(stage: &Stage<Vega>) -> String {
    stage.html.split("color:var(--vg-mint)\">").nth(1).and_then(|s| s.split('<').next()).unwrap_or_default().into()
}

#[test]
fn the_cover_is_what_the_menu_begins_with() {
    cover::<Vega>(&Path::new(env!("CARGO_MANIFEST_DIR")).join("cover.html"));
}

#[test]
fn a_visitor_reads_the_files_and_the_manual() {
    let mut stage = Stage::<Vega>::new(Start::default());
    assert!(stage.html.contains("Sign In to Play") && stage.html.contains("Reading the files."));
    assert!(!stage.html.contains("data-vega-begin"));
    stage.answer(BOARD, 200, json!([{ "username": "Ada", "highestLoop": 12, "highestLevel": 4321, "updatedAt": "x" }]));
    assert!(stage.html.contains("4,321") && stage.html.contains(">01<"));
    stage.press(&Msg::Manual);
    assert!(stage.html.contains("Uncatalogued") && stage.html.contains("vg-brush"));
    stage.key("Escape");
    assert!(!stage.html.contains("aria-modal"));
    stage.press(&Msg::SignIn);
    assert_eq!(stage.gone.as_deref(), Some("/login"));
}

#[test]
fn a_run_is_the_same_at_60_120_and_240_hz() {
    let states: Vec<String> = [60.0, 120.0, 240.0]
        .into_iter()
        .map(|hz| {
            let mut stage = signed_in(&[("rmh:vega:tutorial-done", "1")]);
            begin(&mut stage, Msg::Begin, plain());
            stage.press(&Msg::Build(TowerType::Synapse));
            for (x, y) in [(5, 2), (7, 2), (8, 4), (9, 4)] {
                click(&mut stage, x, y, true);
            }
            stage.press(&Msg::Start);
            run_for(&mut stage, 8000.0, hz);
            stage.press(&Msg::Speed);
            run_for(&mut stage, 30_000.0, hz);
            // The wave is over and the run saved. The clock of the wall may differ by a frame.
            let mut save: Value = serde_json::from_str(&stage.stored[RUN]).unwrap();
            let elapsed = save["elapsedMs"].take().as_f64().unwrap();
            assert!(elapsed > 0.0 && elapsed < 39_000.0);
            save["seed"].take();
            save.to_string()
        })
        .collect();
    assert_eq!(states[0], states[1]);
    assert_eq!(states[0], states[2]);
    assert!(states[0].contains("\"wave\":1"), "{}", states[0]);
}

#[test]
fn a_finger_previews_then_places_and_the_keyboard_does_it_all() {
    let mut stage = signed_in(&[("rmh:vega:tutorial-done", "1")]);
    begin(&mut stage, Msg::Begin, plain());
    stage.press(&Msg::Build(TowerType::Synapse));
    click(&mut stage, 5, 2, false);
    assert_eq!(serum(&stage), "260", "the first tap only previews");
    click(&mut stage, 5, 2, false);
    assert_eq!(serum(&stage), "200");
    click(&mut stage, 5, 2, false);
    assert!(stage.html.contains("data-vega-selected"));
    stage.press(&Msg::Mode(TargetMode::Last));
    stage.key("t");
    assert!(stage.html.contains("First</button>"));
    stage.key("u");
    assert_eq!(serum(&stage), "120");
    stage.key("Delete");
    assert_eq!(serum(&stage), "218");
    // Digits choose, arrows move, Enter places, Escape cancels, then pauses.
    stage.key("2");
    assert!(stage.html.contains("A sedative field"));
    for key in ["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown", "Enter"] {
        stage.key(key);
    }
    assert_eq!(serum(&stage), "128");
    stage.key("Escape");
    stage.key("Escape");
    assert!(stage.html.contains("aria-modal") && stage.html.contains("Paused"));
    stage.key("Escape");
    assert!(!stage.html.contains("aria-modal"));
    stage.key("f");
    assert!(stage.html.contains("aria-pressed=\"true\" aria-label=\"Double speed\""));
    stage.key(" ");
    stage.wait(20.0);
    stage.frame();
    assert!(stage.html.contains("Wave 1 admitted.") && stage.html.contains("Wave 1 in progress"));
    // Looking away pauses; the pause holds the clock.
    stage.send(kit::Game::away(&stage.game).unwrap());
    let before = stage.html.clone();
    run_for(&mut stage, 5000.0, 60.0);
    assert_eq!(before, stage.html);
}

#[test]
fn a_run_is_saved_resumed_lost_and_filed_as_the_typescript_files_it() {
    let mut stage = signed_in(&[("rmh:vega:tutorial-done", "1")]);
    begin(&mut stage, Msg::Begin, plain());
    stage.key("1");
    click(&mut stage, 5, 2, true);
    stage.press(&Msg::Start);
    run_for(&mut stage, 60_000.0, 60.0);
    let kept = stage.stored[RUN].clone();
    let save: Value = serde_json::from_str(&kept).unwrap();
    assert_eq!((save["v"].clone(), save["wave"].clone()), (json!(1), json!(1)));
    let keys: BTreeSet<&str> = save.as_object().unwrap().keys().map(String::as_str).collect();
    let want =
        ["elapsedMs", "integrity", "map", "score", "seed", "serum", "stats", "towers", "v", "victoryShown", "wave"];
    assert_eq!(keys, BTreeSet::from(want));
    // The catalogue was written, and is read by the manual.
    assert!(stage.stored["rmh:vega:catalogued"].contains("ANXIETY"));

    let mut again = signed_in(&[(RUN, &kept), ("rmh:vega:tutorial-done", "1")]);
    assert!(again.html.contains("Resume: Intake Ward, after wave 1"));
    begin(&mut again, Msg::Resume, plain());
    again.frame();
    assert!(again.html.contains("Case reopened after wave 1."));
    // Lost: nothing more is built, and every wave is called at once.
    for _ in 0..4000 {
        if again.html.contains("vg-end-title") {
            break;
        }
        if again.presses().contains(&act(&Msg::Start)) {
            again.press(&Msg::Start);
        }
        run_for(&mut again, 1000.0, 30.0);
    }
    assert!(again.html.contains("Containment lost") && again.html.contains("Filing the report."));
    assert!(!again.stored.contains_key(RUN));
    let body = again.asked.iter().find(|a| a.path == SCORE).unwrap().sent();
    let keys = |v: &Value| v.as_object().unwrap().keys().cloned().collect::<BTreeSet<_>>();
    assert_eq!(keys(&body), ["cleared", "durationMs", "facts", "map", "score"].map(String::from).into());
    let facts = ["biobankIncome", "bossesKilled", "earlyCalls", "integrityLost", "maxTier", "typesBuilt"];
    assert_eq!(keys(&body["facts"]), facts.map(String::from).into());
    for (key, value) in body.as_object().unwrap().iter().chain(body["facts"].as_object().unwrap()) {
        let whole = value.is_u64();
        assert!(whole || matches!(key.as_str(), "map" | "facts" | "typesBuilt"), "{key}: {value}");
    }
    again.answer(
        SCORE,
        200,
        json!({ "success": true, "isRecord": true, "bestScore": 1, "bestWave": 1, "unlocked": [], "ranked": true }),
    );
    assert!(again.html.contains("Report filed. A new personal best.") && again.html.contains("Achievements this run"));
    assert_eq!(again.asked.iter().filter(|a| a.path == BOARD).count(), 2, "the board is read again");
    begin(&mut again, Msg::Again, plain());
    assert!(again.html.contains("Start wave 1"));
}

#[test]
fn a_save_that_cannot_be_read_is_left_alone() {
    let stage = signed_in(&[(RUN, "{\"v\":1,\"map\":\"attic\"}")]);
    assert!(!stage.html.contains("Resume:"));
    assert_eq!(stage.stored[RUN], "{\"v\":1,\"map\":\"attic\"}");
}

#[test]
fn an_assisted_run_says_so_pauses_openly_and_is_slowed() {
    let mut stage = signed_in(&[("rmh:vega:tutorial-done", "1")]);
    let profile = json!({ "ranked": false, "holdToPress": false, "speedFloor": 0.5, "calmVisuals": true, "colorSafe": true, "noTimedInput": true });
    begin(&mut stage, Msg::Begin, profile);
    assert!(stage.html.contains("Assists on: this run is not ranked"));
    stage.press(&Msg::Pause);
    assert!(stage.html.contains("vega-paused-strip") && !stage.html.contains("aria-modal"));
    stage.key("1");
    click(&mut stage, 5, 2, true);
    assert_eq!(serum(&stage), "200", "a paused run is played on");
    stage.press(&Msg::Abandon);
    assert!(stage.html.contains("Not ranked: assists were on"));
    // Nothing cleared: nothing is sent.
    assert!(!stage.asked.iter().any(|a| a.path == SCORE));
}

#[test]
fn a_refused_report_and_a_lost_one_say_which() {
    for (status, said) in [(400, "The board refused this report."), (0, "Could not reach the board.")] {
        // A run one wave in, saved, then given up.
        let mut sim = Sim::new(MapId::Intake, 5);
        sim = sim.after(&Act::Place { r#type: TowerType::Synapse, cx: 5, cy: 2 }).unwrap();
        sim.wave = 3;
        sim.cleared = 3;
        let save = serde_json::to_string(&sim.save(1000.0).unwrap()).unwrap();
        let mut stage = signed_in(&[(RUN, &save), ("rmh:vega:tutorial-done", "1")]);
        begin(&mut stage, Msg::Resume, Value::Null);
        stage.press(&Msg::Pause);
        stage.press(&Msg::Abandon);
        assert!(stage.answer(SCORE, status, Value::Null));
        assert!(stage.html.contains(said), "{said}");
    }
}

#[test]
fn the_tutorial_goes_step_by_step_and_is_remembered() {
    let mut stage = signed_in(&[]);
    begin(&mut stage, Msg::Tutorial, plain());
    let at = |stage: &Stage<Vega>, step: &str| {
        assert!(stage.html.contains(&format!("data-vega-tutorial=\"{step}\"")), "{step}")
    };
    at(&stage, "welcome");
    stage.press(&Msg::TutorialNext);
    at(&stage, "select");
    stage.press(&Msg::Build(TowerType::Synapse));
    at(&stage, "place");
    click(&mut stage, 5, 2, true);
    at(&stage, "start");
    stage.press(&Msg::Start);
    stage.wait(20.0);
    stage.frame();
    at(&stage, "watch");
    run_for(&mut stage, 60_000.0, 60.0);
    at(&stage, "upgrade");
    click(&mut stage, 5, 2, true);
    stage.press(&Msg::Upgrade);
    at(&stage, "integrity");
    stage.press(&Msg::TutorialNext);
    assert!(!stage.html.contains("data-vega-tutorial"));
    assert_eq!(stage.stored["rmh:vega:tutorial-done"], "1");
}

/// Presses anything a page offers: every screen draws, and every press is one the game knows.
#[test]
fn anything_can_be_pressed_in_any_order() {
    let mut dice = 3;
    let mut seen = BTreeSet::new();
    for round in 0..10 {
        let mut stage = signed_in(&[]);
        for _ in 0..600 {
            let r = mulberry32(&mut dice);
            if r < 0.35 {
                point(Some(Pointer::over(
                    (mulberry32(&mut dice) * 20.0) as i32,
                    (mulberry32(&mut dice) * 13.0) as i32,
                    round % 2 == 0,
                )));
                if stage.html.contains("data-board") {
                    stage.send(Msg::Tap);
                }
            } else if r < 0.45 {
                let keys = ["Escape", "1", "3", "8", "ArrowUp", "Enter", " ", "u", "Delete", "t", "f"];
                stage.key(keys[(mulberry32(&mut dice) * keys.len() as f64) as usize]);
            } else if r < 0.6 {
                run_for(&mut stage, mulberry32(&mut dice) * 20_000.0, 10.0);
            } else {
                let presses = stage.presses();
                if !presses.is_empty() {
                    let press = presses[(mulberry32(&mut dice) * presses.len() as f64) as usize].clone();
                    // Rarely out of the run.
                    let out = ["Quit", "Abandon", "CloseCase"].iter().any(|way| press.contains(way));
                    if !out || mulberry32(&mut dice) < 0.1 {
                        stage.press_text(&press);
                    }
                }
            }
            stage.answer(CLAIM, 200, json!({ "profile": plain() }));
            stage.answer(SCORE, 200, json!({ "ranked": true, "isRecord": false }));
            for (name, mark) in [
                ("end", "vg-end-title"),
                ("victory", "vg-victory-title"),
                ("manual", "vg-manual-title"),
                ("pause", "vg-pause-title"),
                ("selected", "data-vega-selected"),
                ("dossier", "vg-card"),
                ("boss", "is-boss"),
            ] {
                if stage.html.contains(mark) {
                    seen.insert(name);
                }
            }
        }
    }
    let missing: Vec<_> =
        ["end", "manual", "pause", "selected", "dossier"].into_iter().filter(|n| !seen.contains(n)).collect();
    assert!(missing.is_empty(), "never shown: {missing:?}");
}

#[test]
fn a_message_reads_as_it_was_written() {
    for msg in [Msg::Build(TowerType::Echo), Msg::Mode(TargetMode::Strong), Msg::Map(MapId::Vault), Msg::Tap] {
        let text = act(&msg);
        assert_eq!(act(&kit::json::read::<Msg>(&text).unwrap()), text);
    }
}

#[test]
fn containment_is_said_and_goes_on_into_overtime_or_is_filed() {
    // A ward full of instruments at tier III, one wave short, with more integrity than a wave can take.
    let mut sim = Sim::new(MapId::Intake, 9);
    sim.serum = 1_000_000.0;
    let benches: Vec<_> = sim.grid().benches().collect();
    for (i, (cx, cy)) in benches.into_iter().step_by(3).enumerate() {
        let kind = if i % 2 == 0 { TowerType::Lobotomizer } else { TowerType::Cautery };
        sim.place(kind, cx, cy).unwrap();
    }
    for id in sim.towers.iter().map(|t| t.id).collect::<Vec<_>>() {
        sim.upgrade(id).unwrap();
        sim.upgrade(id).unwrap();
    }
    (sim.wave, sim.cleared, sim.integrity) = (39, 39, 1000.0);
    let save = serde_json::to_string(&sim.save(0.0).unwrap()).unwrap();
    for close in [false, true] {
        let mut stage = signed_in(&[(RUN, &save), ("rmh:vega:tutorial-done", "1")]);
        begin(&mut stage, Msg::Resume, plain());
        stage.press(&Msg::Start);
        for _ in 0..600 {
            if stage.html.contains("vg-victory-title") {
                break;
            }
            run_for(&mut stage, 1000.0, 30.0);
        }
        assert!(stage.html.contains("Containment achieved") && stage.html.contains("aria-modal"));
        if close {
            stage.press(&Msg::CloseCase);
            assert!(stage.html.contains("Contained, then filed"));
            assert_eq!(stage.asked.iter().find(|a| a.path == SCORE).unwrap().sent()["cleared"], 40);
        } else {
            stage.press(&Msg::Overtime);
            assert!(!stage.html.contains("aria-modal") && stage.html.contains("Start wave 41"));
        }
    }
}
