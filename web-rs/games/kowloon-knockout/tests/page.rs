//! The screens, pressed: by a visitor alone, in a room as the hub tells it, and in any order.

use std::path::Path;

use kit::headless::{self, Stage};
use kit::{Live, Start};
use kowloon_knockout::ui::{App, Msg, Screen};
use serde_json::json;

fn stage(kept: &[(&str, &str)]) -> Stage<App> {
    Stage::new(Start::with(None, kept))
}

/// Frames, sixty a second.
fn frames(stage: &mut Stage<App>, many: u32) {
    for _ in 0..many {
        stage.now += 1000.0 / 60.0;
        stage.frame();
    }
}

fn event(stage: &mut Stage<App>, name: &str, data: serde_json::Value) {
    stage.hear(Live::Event(name.to_owned(), data.to_string()));
}

#[test]
fn a_visitor_fights_to_a_result_and_again() {
    let mut s = stage(&[]);
    s.press(&Msg::Panel(kowloon_knockout::ui::Panel::Combos));
    assert!(s.html.contains("FURY COMBO"));
    s.press(&Msg::Fight);
    s.key("ArrowRight");
    assert!(s.html.contains("SILVER VIPER"));
    s.press(&Msg::Next);
    assert_eq!(s.game.screen, Screen::Fight);
    assert!(s.html.contains("ROUND 1") && s.html.contains("CPU 2"));
    // Nobody touches the keys: the computer wins it.
    for _ in 0..2000 {
        if s.game.screen != Screen::Fight {
            break;
        }
        frames(&mut s, 60);
        s.wait(0.0);
    }
    s.wait(2000.0);
    assert_eq!(s.game.screen, Screen::Result);
    assert!(s.html.contains("FIGHT AGAIN"));
    s.press(&Msg::Again);
    assert_eq!(s.game.screen, Screen::Select);
}

#[test]
fn what_react_kept_is_read_and_written_as_it_writes_it() {
    let graphics = r#"{"state":{"preference":"low","menuFighters":"off"},"version":0}"#;
    let kept = [("kk-graphics", graphics), ("kk-fighter-model", "tf2_heavy"), ("kk-hand", "left")];
    let mut s = stage(&kept);
    assert_eq!(s.game.graphics.preference, "low");
    assert!(s.game.lefty);
    s.press(&Msg::Panel(kowloon_knockout::ui::Panel::Graphics));
    s.press(&Msg::Quality(2));
    assert_eq!(s.stored["kk-graphics"], r#"{"state":{"preference":"high","menuFighters":"off"},"version":0}"#);
    // Until the site has said what it holds, the choice is kept.
    assert_eq!(s.game.model, "tf2_heavy");
    for game in ["hl2", "portal", "csgo"] {
        assert!(s.answer(&format!("/api/{game}-game/assets/mdl/index.json"), 404, json!(null)));
    }
    assert!(s.answer("/api/tf2-loadout/models", 200, json!({ "ids": ["class_scout"] })));
    // The site does not hold the Heavy.
    assert_eq!(s.stored["kk-fighter-model"], "ybot");
    s.press(&Msg::Fight);
    s.press(&Msg::Models);
    assert!(s.html.contains("Scout") && !s.html.contains("Heavy"));
    s.press(&Msg::Model("tf2_scout".to_owned()));
    assert_eq!(s.stored["kk-fighter-model"], "tf2_scout");
}

#[test]
fn the_training_room_measures_a_punch() {
    let mut s = stage(&[]);
    s.press(&Msg::Training);
    frames(&mut s, 2);
    s.press(&Msg::Spacing);
    s.press(&Msg::Record);
    frames(&mut s, 3);
    s.press(&Msg::Stop);
    s.press(&Msg::Play);
    s.send(Msg::Punch(kowloon_knockout::engine::Punch::Jab));
    frames(&mut s, 60);
    assert!(s.html.contains("Whiff") && s.html.contains("JAB"), "{}", s.html);
    s.press(&Msg::Exit);
    assert_eq!(s.game.screen, Screen::Menu);
}

fn lobby(you: u8) -> serde_json::Value {
    json!({
        "you": you, "hostSeat": 0, "code": "ABC123", "isPublic": true, "mode": "ffa", "arenaSize": 2, "maxRounds": 3,
        "resumeToken": "secret",
        "seats": [
            { "seat": 0, "className": "stone_tiger", "team": 0, "name": "P1", "modelId": "ybot", "connected": true, "human": true },
            { "seat": 1, "className": "jade_dragon", "team": 1, "name": "P2", "modelId": "ybot", "connected": true, "human": true },
        ],
    })
}

fn start(you: u8) -> serde_json::Value {
    json!({
        "you": you, "mode": "ffa", "maxRounds": 3, "aiDifficulty": 0.6, "resumeToken": "secret",
        "seats": [
            { "seat": 0, "className": "stone_tiger", "modelId": "ybot", "team": 0, "kind": "human", "name": "P1" },
            { "seat": 1, "className": "jade_dragon", "modelId": "ybot", "team": 1, "kind": "human", "name": "P2" },
        ],
    })
}

fn sent<'a>(s: &'a Stage<App>, name: &str) -> Vec<&'a str> {
    s.emitted.iter().filter(|(had, _)| had == name).map(|(_, data)| data.as_str()).collect()
}

#[test]
fn a_room_is_made_played_as_host_and_returned_to() {
    let mut s = stage(&[]);
    s.press(&Msg::Versus);
    s.press(&Msg::Next);
    assert_eq!(s.joined.as_deref(), Some("/socket/"));
    s.hear(Live::Connected { again: false });
    assert_eq!(sent(&s, "kk:list_lobbies"), ["{}"]);
    s.press(&Msg::Create);
    assert!(sent(&s, "kk:create_room")[0].contains(r#""fighterClass":"jade_dragon""#));
    event(&mut s, "kk:room_created", json!({ "code": "ABC123", "seat": 0 }));
    event(&mut s, "kk:lobby_update", lobby(0));
    s.press(&Msg::Start);
    event(&mut s, "kk:match_start", start(0));
    event(&mut s, "kk:input", json!({ "seat": 1, "input": [100, 0, 0, 1] }));
    frames(&mut s, 30);
    assert!(!sent(&s, "kk:snapshot").is_empty() && sent(&s, "kk:input").is_empty());
    s.hear(Live::Lost);
    assert!(s.html.contains("Reconnecting to the match"));
    s.hear(Live::Connected { again: true });
    assert_eq!(sent(&s, "kk:resume"), [r#"{"code":"ABC123","token":"secret"}"#]);
    event(&mut s, "kk:resumed", json!({ "you": 0, "resumeToken": "secret" }));
    assert!(!s.html.contains("Reconnecting to the match"));
    event(&mut s, "kk:lobby_update", lobby(0));
    assert_eq!(s.game.screen, Screen::Lobby);
    s.press(&Msg::Leave);
    assert_eq!(sent(&s, "kk:leave"), ["{}"]);
    assert_eq!(s.joined, None);
}

#[test]
fn a_guest_sends_inputs_and_draws_what_the_host_says() {
    use kowloon_knockout::engine::world::{Config, World};
    use kowloon_knockout::net::protocol::encode_snapshot;
    let mut s = stage(&[]);
    s.press(&Msg::Versus);
    s.press(&Msg::Next);
    s.hear(Live::Connected { again: false });
    event(&mut s, "kk:lobby_update", lobby(1));
    assert!(s.html.contains("WAITING FOR HOST"));
    event(&mut s, "kk:match_start", start(1));
    // An input is said when something changes, and five times a second besides.
    frames(&mut s, 20);
    assert!(!sent(&s, "kk:input").is_empty() && sent(&s, "kk:snapshot").is_empty());
    let config: Config = serde_json::from_value(json!({
        "mode": "ffa", "maxRounds": 3, "aiDifficulty": 0.6,
        "seats": [
            { "seat": 0, "className": "stone_tiger", "team": 0, "kind": "human-local", "displayName": "P1" },
            { "seat": 1, "className": "jade_dragon", "team": 1, "kind": "remote", "displayName": "P2" },
        ],
    }))
    .expect("a match");
    let mut world = World::new(&config);
    world.round = 2;
    let said = kit::json::write(&encode_snapshot(&world, &[])).expect("a snapshot");
    s.hear(Live::Event("kk:snapshot".to_owned(), said));
    frames(&mut s, 1);
    assert!(s.html.contains("ROUND 2"));
    event(&mut s, "kk:error", json!({ "message": "Host left the room" }));
    assert_eq!(s.game.screen, Screen::Lobby);
    assert!(s.html.contains("The host left"));
}

/// Presses whatever is there, in an order of dice, and names each screen it must have seen.
#[test]
fn anything_may_be_pressed_in_any_order() {
    let mut s = stage(&[]);
    let mut dice = 1;
    let mut seen = [false; 5];
    for turn in 0..4000 {
        let presses = s.presses();
        let n = kit::js::mulberry32(&mut dice);
        if !presses.is_empty() {
            let pick = presses[(n * presses.len() as f64) as usize].clone();
            s.press_text(&pick);
        }
        if s.joined.is_some() && turn % 7 == 0 {
            let what = (kit::js::mulberry32(&mut dice) * 6.0) as u32;
            match what {
                0 => s.hear(Live::Connected { again: false }),
                1 => event(&mut s, "kk:lobby_update", lobby(0)),
                2 => event(&mut s, "kk:match_start", start(1)),
                3 => event(&mut s, "kk:match_start", start(0)),
                4 => event(&mut s, "kk:error", json!({ "message": "Room not found" })),
                _ => s.hear(Live::Lost),
            }
        }
        frames(&mut s, 5);
        s.wait(100.0);
        seen[s.game.screen as usize] = true;
    }
    assert!(seen[..4] == [true; 4], "{seen:?}");
}

#[test]
fn the_cover_is_what_is_drawn_first() {
    headless::cover::<App>(&Path::new(env!("CARGO_MANIFEST_DIR")).join("cover.html"));
}

#[test]
fn what_is_drawn_behind_the_screens_keeps_time() {
    let mut s = stage(&[]);
    // The menu's street is painted at the first frame, with nobody on it until the site has said what it holds.
    frames(&mut s, 3);
    assert!(s.html.contains("data-ready=\"true\""));
    for game in ["hl2", "portal", "csgo"] {
        assert!(s.answer(&format!("/api/{game}-game/assets/mdl/index.json"), 404, json!(null)));
    }
    assert!(s.answer("/api/tf2-loadout/models", 200, json!({ "ids": [] })));
    frames(&mut s, 600);
    s.press(&Msg::Fight);
    frames(&mut s, 30);
    assert!(s.html.contains("kk-model-preview"));
    s.press(&Msg::Next);
    frames(&mut s, 900);
    s.key("KeyG");
    assert!(!s.html.contains("kk-overlay"));
}
