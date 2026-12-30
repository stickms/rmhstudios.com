//! The screens without a browser: what a visitor, a member and a player of a match see, and what goes out.

use std::collections::BTreeSet;
use std::path::Path;

use kit::headless::Stage;
use kit::{Live, Start, act};
use serde_json::{Value, json};
use synapse_storm::ui::{Drag, Msg, Press, Storm};

fn visitor() -> Stage<Storm> {
    Stage::new(Start::with(None, &[]))
}

fn member(kept: &[(&str, &str)]) -> Stage<Storm> {
    let user = json!({ "id": "u1", "name": "Ada" });
    Stage::new(Start::with(Some(serde_json::from_value(user).unwrap()), kept))
}

fn has(stage: &Stage<Storm>, what: &str) -> bool {
    stage.html.contains(what)
}

/// What was last sent under a name.
fn emitted(stage: &Stage<Storm>, name: &str) -> Option<Value> {
    let data = &stage.emitted.iter().rev().find(|(sent, _)| sent == name)?.1;
    Some(serde_json::from_str(data).unwrap())
}

fn event(stage: &mut Stage<Storm>, name: &str, data: Value) {
    stage.hear(Live::Event(name.into(), data.to_string()));
}

/// Lets cards run out until the run ends.
fn let_it_end(stage: &mut Stage<Storm>) {
    for _ in 0..3000 {
        if !has(stage, "class=\"game-board") {
            return;
        }
        stage.wait(100.0);
    }
    panic!("the run never ends");
}

#[test]
fn the_cover_is_the_first_of_the_menu() {
    kit::headless::cover::<Storm>(&Path::new(env!("CARGO_MANIFEST_DIR")).join("cover.html"));
}

#[test]
fn a_visitor_plays_a_run_to_its_end() {
    let mut stage = visitor();
    for part in ["SOLO NEURAL LINK", "Transmission Protocol:", "GLOBAL LEADERBOARD", "Loading..."] {
        assert!(has(&stage, part), "{part}");
    }
    assert!(!has(&stage, "MULTIPLAYER STORM"), "there is no hub here");
    assert!(stage.answer("/api/games/synapse-storm/leaderboard?limit=20", 200, json!({ "leaderboard": [] })));
    assert!(has(&stage, "No scores yet. Be the first!"));

    stage.press(&Msg::Start);
    assert!(has(&stage, "Preparing sequence..."));
    assert!(!stage.sounds.is_empty());
    stage.wait(1100.0);
    assert!(has(&stage, "puzzle-card"), "the first puzzle comes after a second");
    let_it_end(&mut stage);
    assert!(has(&stage, "NEURAL COLLAPSE"));
    assert!(stage.asked.iter().all(|a| a.method == "GET"), "a visitor's score is not sent");
    stage.press(&Msg::Menu);
    assert!(has(&stage, "SOLO NEURAL LINK"));
}

#[test]
fn a_members_run_is_told_to_the_server_and_scored() {
    let mut stage = member(&[]);
    assert!(stage.answer(
        "/api/settings/game-assists",
        200,
        json!({ "assists": { "holdToPress": false, "speedFloor": 0.5, "calmVisuals": true, "colorSafe": false, "noTimedInput": false }, "honouredBy": [] }),
    ));
    assert!(has(&stage, "Assists on: this run will not be ranked."));
    stage.press(&Msg::Start);
    assert!(!has(&stage, "class=\"game-board"), "the run waits for its assists");
    let profile = json!({ "profile": { "ranked": false, "holdToPress": false, "speedFloor": 1.0, "calmVisuals": true, "colorSafe": true, "noTimedInput": false } });
    assert!(stage.answer("/api/games/synapse-storm/assist-run", 200, profile));
    assert!(has(&stage, "data-assist-calm") && has(&stage, "data-assist-color-safe"));
    stage.wait(1100.0);
    let_it_end(&mut stage);
    let sent = stage.asked.iter().find(|a| a.path == "/api/games/synapse-storm/score").unwrap().sent();
    let names: BTreeSet<&str> = sent.as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(names, ["maxCombo", "peakDifficulty", "puzzlesSolved", "score", "totalTime"].into());
    let moment = json!({ "success": true, "ranked": false, "moment": { "kind": "pb", "score": 1200, "previous": 900, "rank": 4 } });
    assert!(stage.answer("/api/games/synapse-storm/score", 200, moment));
    for part in ["New personal best", "Previous best 900 · Rank #4", "Not ranked: assists were on."] {
        assert!(has(&stage, part), "{part}");
    }
    stage.press(&Msg::Share);
    assert!(has(&stage, "Preparing your card…"));
    assert!(stage.answer("/api/moments", 200, json!({ "id": "m1", "url": "https://rmh.test/m/m1" })));
    stage.press(&Msg::ShareCopy);
    stage.wait(1.0);
    assert_eq!(stage.copied, ["https://rmh.test/m/m1"]);
    assert!(has(&stage, "Link copied"));
    stage.key("Escape");
    assert!(!has(&stage, "aria-modal"));
}

#[test]
fn what_is_set_is_kept_as_react_keeps_it() {
    let mut stage = member(&[
        ("synapse-storm-settings", r#"{"musicVolume":0.5,"sfxVolume":0}"#),
        ("synapse-storm:custom-storm", r#"["fling","math","nothing"]"#),
    ]);
    stage.press(&Msg::ToggleSettings);
    assert!(has(&stage, "--val:50%"));
    stage.send(Msg::Sfx("40".into()));
    assert_eq!(stage.stored["synapse-storm-settings"], r#"{"musicVolume":0.5,"sfxVolume":0.4}"#);
    stage.press(&Msg::ToggleCustom);
    stage.send(Msg::Pick(synapse_storm::engine::types::Category::Meta));
    stage.press(&Msg::Custom);
    assert_eq!(stage.stored["synapse-storm:custom-storm"], r#"["fling","math","meta"]"#);
    assert!(stage.answer("/api/games/synapse-storm/assist-run", 500, json!({})));
    stage.wait(1100.0);
    let_it_end(&mut stage);
    assert!(has(&stage, "Training storm: unranked, so this score was not submitted."));
    assert!(!stage.asked.iter().any(|a| a.path == "/api/games/synapse-storm/score"));
}

/// Presses anything, types, drags and waits, in an order drawn by a seed: every screen of a run alone comes up.
#[test]
fn anything_in_any_order() {
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for seed in 0..40u32 {
        let mut state = seed as i32 * 977 + 5;
        let mut draw = move |n: usize| (kit::js::mulberry32(&mut state) * n as f64) as usize;
        let mut stage = visitor();
        stage.press(&Msg::Start);
        for _ in 0..600 {
            for class in [
                "puzzle-expression",
                "pattern-sequence",
                "puzzle-prompt",
                "shape-grid",
                "memory-sequence",
                "color-input-controls",
                "shape-input-controls",
                "puzzle-text-input",
                "reaction-field",
                "minigame-go-btn",
                "minigame-whack-target",
                "minigame-shapes",
                "minigame-double-tap",
                "minigame-countdown-btn",
                "minigame-tap-fast",
                "fling-hint",
                "powerup-slider",
                "CLICK ME!",
                "HOLD!",
                "solve-effect",
                "game-over",
            ] {
                if has(&stage, class) {
                    seen.insert(class.to_owned());
                }
            }
            let presses: Vec<String> = stage.presses().into_iter().filter(|p| p.contains("\"Card\"")).collect();
            match draw(10) {
                0..=4 if !presses.is_empty() => stage.press_text(&presses[draw(presses.len())]),
                5 => {
                    // What is not a press: a field, a form, a thrown card and a held button.
                    let ids: Vec<String> = stage
                        .html
                        .split("class=\"puzzle-card")
                        .skip(1)
                        .filter_map(|card| Some(card.split("data-key=\"").nth(1)?.split('"').next()?.to_owned()))
                        .collect();
                    if ids.is_empty() {
                        continue;
                    }
                    let id = ids[draw(ids.len())].clone();
                    match draw(6) {
                        0 => stage.send(Msg::Card(id, Press::Type(["a", "12", "x", "radar"][draw(4)].into()))),
                        1 => stage.send(Msg::Card(id, Press::Submit)),
                        2 => {
                            let drag = |phase: &str, x: f64, t: f64| Drag {
                                phase: phase.into(),
                                at: vec![x, 100.0, t, 80.0, 80.0, 300.0, 300.0, 800.0, 600.0],
                            };
                            stage.send(Msg::Drag(id.clone(), drag("down", 100.0, 0.0)));
                            for i in 1..5 {
                                stage.send(Msg::Drag(
                                    id.clone(),
                                    drag("move", 100.0 + f64::from(i) * 30.0, f64::from(i) * 10.0),
                                ));
                            }
                            stage.send(Msg::Drag(id, drag("up", 220.0, 45.0)));
                            for _ in 0..5 {
                                stage.frame();
                            }
                        }
                        3 => stage.send(Msg::HoldPower(id)),
                        4 => stage.send(Msg::Card(id, Press::HoldDown)),
                        _ => stage.send(Msg::Card(id, Press::Slide("100".into()))),
                    }
                }
                _ => stage.wait(100.0 + draw(900) as f64),
            }
            if has(&stage, "game-over") {
                seen.insert("game-over".into());
                stage.press(&Msg::Restart);
            }
        }
    }
    assert!(seen.len() >= 20, "{seen:?}");
}

fn lobby(players: Value, host: &str) -> Value {
    json!({ "lobbyId": "l", "code": "AB2CD", "status": "WAITING", "players": players, "hostUserId": host })
}

#[test]
fn a_match_from_the_callsign_to_the_rankings() {
    let mut stage = Stage::<Storm>::new(Start::with(None, &[]).on_hub());
    stage.press(&Msg::Multi);
    assert!(has(&stage, "Enter your callsign"));
    let guest = stage.stored["ss_mp_userId"].clone();
    assert!(guest.starts_with("guest-"));
    stage.send(Msg::Name("Bo".into()));
    assert_eq!(stage.stored["ss_mp_displayName"], "Bo");
    stage.send(Msg::Connect);
    assert_eq!(stage.joined.as_deref(), Some("/socket/"));
    assert!(has(&stage, "Establishing neural link..."));
    stage.hear(Live::Connected { again: false });
    assert!(emitted(&stage, "ss:timeSync").unwrap()["clientTime"].is_number());
    stage.press(&Msg::Create);
    assert_eq!(emitted(&stage, "ss:createLobby").unwrap(), json!({ "userId": guest, "displayName": "Bo" }));
    let me = json!({ "id": "s1", "userId": "guest:s1", "displayName": "Bo", "isReady": false, "isHost": true });
    event(&mut stage, "ss:lobbyUpdate", lobby(json!([me]), "guest:s1"));
    for part in ["NEURAL LOBBY", "AB2CD", "NEURAL OPERATIVES (1/8)", "START MATCH"] {
        assert!(has(&stage, part), "{part}");
    }
    stage.press(&Msg::CopyLink);
    stage.wait(1.0);
    assert_eq!(stage.copied, ["https://rmh.test/synapse-storm?lobby=AB2CD"]);
    stage.press(&Msg::StartMatch);
    assert_eq!(emitted(&stage, "ss:startMatch").unwrap(), json!({ "code": "AB2CD", "userId": guest }));
    let start = 1_800_000_000_000.0 + stage.now + 3000.0;
    event(&mut stage, "ss:countdown", json!({ "countdownEndsAt": start }));
    assert!(has(&stage, "INITIALIZING STORM"));
    stage.wait(3000.0);
    assert!(!has(&stage, "INITIALIZING STORM"));
    let row = json!({ "userId": "guest:s1", "displayName": "Bo", "score": 0, "maxCombo": 0, "puzzlesSolved": 0, "puzzlesMissed": 0, "finished": false });
    event(
        &mut stage,
        "ss:matchStart",
        json!({ "matchId": "m1", "seed": 42, "startAt": start, "status": "RUNNING", "leaderboard": [row] }),
    );
    assert!(has(&stage, "game-board") && has(&stage, "LIVE"));
    stage.wait(1500.0);
    assert!(has(&stage, "data-key=\"m-0\""), "the seed's first puzzle");
    let report = emitted(&stage, "ss:scoreUpdate").unwrap();
    assert_eq!((report["matchId"].as_str(), report["displayName"].as_str()), (Some("m1"), Some("Bo")));
    let_it_end(&mut stage);
    assert_eq!(emitted(&stage, "ss:finishMatch").unwrap()["puzzlesMissed"], 5);
    assert!(has(&stage, "MATCH COMPLETE") && has(&stage, "PLAY AGAIN"));
    event(&mut stage, "ss:matchFinished", json!({ "leaderboard": [row] }));
    assert!(has(&stage, "#1 / 1"));
    stage.press(&Msg::ReturnToLobby);
    stage.hear(Live::Event("ss:returnToLobby".into(), String::new()));
    assert!(has(&stage, "NEURAL LOBBY"));
    // The connection drops: the seat is taken again when it is back.
    stage.hear(Live::Lost);
    stage.emitted.clear();
    stage.hear(Live::Connected { again: true });
    assert_eq!(emitted(&stage, "ss:joinLobby").unwrap()["code"], "AB2CD");
    stage.press(&Msg::LeaveLobby);
    assert!(has(&stage, "Enter your callsign") && !stage.stored.contains_key("ss_mp_lobbyCode"));
    stage.press(&Msg::Back);
    assert!(has(&stage, "SOLO NEURAL LINK") && stage.joined.is_none());
}

#[test]
fn an_invite_joins_once_there_is_a_connection() {
    let start = Start::with(None, &[("ss_mp_displayName", "Bo")]).on_hub().asked("lobby=ab2cd");
    let mut stage = Stage::<Storm>::new(start);
    assert_eq!(stage.address.as_deref(), Some("/synapse-storm"));
    stage.hear(Live::Connected { again: false });
    assert_eq!(emitted(&stage, "ss:joinLobby").unwrap()["code"], "AB2CD");
    event(&mut stage, "ss:error", json!({ "message": "Lobby not found" }));
    assert!(has(&stage, "Lobby not found"));
}

#[test]
fn a_members_matches_and_rivals() {
    let user = serde_json::from_value(json!({ "id": "u1" })).unwrap();
    let mut stage = Stage::<Storm>::new(Start::with(Some(user), &[]).on_hub());
    stage.press(&Msg::Multi);
    stage.press(&Msg::OpenMatches);
    assert!(has(&stage, "Loading your matches"));
    let found = json!({ "matches": [{ "id": "a", "endedAt": "2026-12-01T10:00:00Z", "place": 1, "players": 2, "score": 1200,
        "maxCombo": 4, "solved": 9, "missed": 5, "finished": false, "others": [{ "kind": "deleted", "name": null }] }], "nextCursor": "c d" });
    assert!(stage.answer("/api/games/synapse-storm/matches", 200, found));
    for part in ["Place 1 of 2", "Score 1,200", "Left early", "Deleted user", "Show more"] {
        assert!(has(&stage, part), "{part}");
    }
    stage.press(&Msg::MoreMatches);
    assert!(stage.answer(
        "/api/games/synapse-storm/matches?cursor=c%20d",
        429,
        json!({ "error": "x", "code": "RATE_LIMITED" })
    ));
    assert!(has(&stage, "Slow down for a moment") && has(&stage, "Place 1 of 2"));
    stage.press(&Msg::RivalsTab);
    let rival = json!({ "rivals": [{ "key": "k1", "name": "Cy", "matches": 3, "wins": 2, "losses": 1, "ties": 0, "lastAt": "2026-12-02T10:00:00Z" }] });
    assert!(stage.answer("/api/games/synapse-storm/rivals", 200, rival));
    assert!(has(&stage, "3 matches · 2 wins · 1 loss"));
    stage.press(&Msg::OpenRival(0));
    assert!(has(&stage, "Matches with \u{2068}Cy\u{2069}"));
    assert!(stage.answer("/api/games/synapse-storm/matches?with=k1", 401, json!({})));
    assert!(has(&stage, "Sign in to see your matches"));
    stage.press(&Msg::CloseMatches);
    assert!(has(&stage, "Enter your callsign"));
}

#[test]
fn a_press_is_written_as_the_page_reads_it() {
    assert_eq!(act(&Msg::Drag("m-1".into(), Drag::default())), r#"{"Drag":["m-1",{"phase":"","at":[]}]}"#);
}
