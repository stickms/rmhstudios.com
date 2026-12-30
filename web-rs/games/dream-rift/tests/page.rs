//! The game as a player has it: pages, presses and keys, without a browser.

use std::path::Path;

use dream_rift::engine::data::{CharId, Difficulty};
use dream_rift::ui::{Msg, Rift, Screen, Submit, Tab, utc_day};
use kit::cx::{Live, User};
use kit::headless::{Stage, cover};
use kit::{Start, act};
use serde_json::{Value, json};

fn member() -> Option<User> {
    Some(User { id: "u1".into(), name: Some("Ada".into()), ..User::default() })
}

fn visitor() -> Stage<Rift> {
    Stage::new(Start::default())
}

/// Frames of a run, the given milliseconds apart.
fn play(stage: &mut Stage<Rift>, frames: usize) {
    for _ in 0..frames {
        stage.wait(50.0);
        stage.frame();
    }
}

#[test]
fn the_cover_is_what_the_title_begins_with() {
    cover::<Rift>(&Path::new(env!("CARGO_MANIFEST_DIR")).join("cover.html"));
    let begins = Rift::cover_text();
    assert!(visitor().html.starts_with(&begins[..60]));
}

trait Cover {
    fn cover_text() -> String;
}
impl Cover for Rift {
    fn cover_text() -> String {
        <Rift as kit::Game>::cover().into_string()
    }
}

#[test]
fn a_visitor_reads_the_rules_plays_and_pauses() {
    let mut stage = visitor();
    assert_eq!(stage.game.fx.playing, Some("menu"));
    stage.press(&Msg::Help(true));
    assert!(stage.html.contains("aria-modal"));
    stage.key("Escape");
    assert!(!stage.html.contains("aria-modal"));
    stage.press(&Msg::Single);
    stage.press(&Msg::Char(CharId::Mls));
    assert_eq!(stage.stored.get("dr.char").map(String::as_str), Some("mls"));
    stage.press(&Msg::Level(Difficulty::Easy));
    assert_eq!(stage.stored.get("dr.difficulty").map(String::as_str), Some("easy"));
    stage.press(&Msg::Enter);
    // A visitor claims nothing: the run begins at once.
    assert!(stage.asked.iter().all(|a| !a.path.contains("assist")));
    play(&mut stage, 3);
    assert!(stage.html.contains("data-canvas") && stage.html.contains("Stage Start") || stage.game.screen == Screen::Playing);
    assert!(stage.html.contains("Twilight Shrine"), "the stage says its name");
    stage.hands.keys = vec!["Escape".into()];
    play(&mut stage, 1);
    assert!(stage.html.contains("PAUSED"));
    stage.hands.keys.clear();
    play(&mut stage, 1);
    let frame = stage.game.playing.as_ref().and_then(|p| p.run.as_ref()).map(|r| r.world.frame);
    play(&mut stage, 5);
    assert_eq!(stage.game.playing.as_ref().and_then(|p| p.run.as_ref()).map(|r| r.world.frame), frame);
    stage.press(&Msg::Resume);
    play(&mut stage, 5);
    assert!(stage.game.playing.as_ref().and_then(|p| p.run.as_ref()).map(|r| r.world.frame) > frame);
    stage.send(Msg::Hidden);
    stage.press(&Msg::QuitRun);
    assert_eq!(stage.game.screen, Screen::Title);
}

/// Plays without moving until the ships are all gone.
fn die(stage: &mut Stage<Rift>) {
    for _ in 0..40_000 {
        if stage.game.screen == Screen::Results {
            return;
        }
        if let Some(run) = stage.game.playing.as_mut().and_then(|p| p.run.as_mut()) {
            run.world.players.iter_mut().for_each(|p| {
                p.lives = p.lives.min(1.0);
                p.invuln = 0;
                p.bombs = 0.0;
            });
        }
        play(stage, 1);
    }
    panic!("nobody dies");
}

#[test]
fn a_members_run_is_claimed_scored_and_kept() {
    let mut stage = Stage::<Rift>::new(Start::with(member(), &[("dr.hi.bllm.normal", "10")]));
    stage.press(&Msg::Single);
    stage.press(&Msg::Enter);
    assert!(stage.html.contains("ENTERING THE RIFT"));
    assert!(stage.answer("/api/games/dream-rift/assist-run", 200, json!({ "profile": { "ranked": true } })));
    stage.hands.keys = vec!["z".into()];
    die(&mut stage);
    let sent = stage.asked.iter().find(|a| a.path == "/api/dream-rift/score").expect("a score").sent();
    assert_eq!(sent["character"], "bllm");
    assert_eq!(sent["difficulty"], "normal");
    assert_eq!(sent["stage"], 1);
    let score = sent["score"].as_f64().unwrap();
    assert_eq!(stage.stored["dr.hi.bllm.normal"], kit::js::short(score.max(10.0)));
    assert!(stage.html.contains("Saving your score"));
    assert!(stage.answer("/api/dream-rift/score", 200, json!({ "success": true, "ranked": false })));
    assert_eq!(stage.game.results.as_ref().unwrap().submit, Submit::Done);
    assert!(stage.html.contains("Run saved.") && stage.html.contains("Not ranked"));
    stage.press(&Msg::Retry);
    assert_eq!(stage.game.screen, Screen::Playing);
}

#[test]
fn the_daily_run_is_the_servers_and_filed() {
    let start = Start::with(member(), &[]);
    let mut stage = Stage::<Rift>::new(start);
    stage.game.pending = Some(dream_rift::ui::Pending::Daily);
    stage.press(&Msg::Single);
    stage.press(&Msg::Enter);
    let daily = json!({ "counted": true, "mutator": { "gameId": "dream-rift", "seed": 5,
        "modifier": { "id": "hard-mls", "options": { "difficulty": "hard", "character": "mls" } } } });
    assert!(stage.answer("/api/arcade/daily/start", 200, daily));
    assert!(stage.answer("/api/games/dream-rift/assist-run", 500, Value::Null));
    let playing = stage.game.playing.as_ref().unwrap();
    assert_eq!((playing.info.difficulty, playing.info.seed), (Difficulty::Hard, 5));
    die(&mut stage);
    let sent = stage.asked.iter().find(|a| a.path == "/api/arcade/runs").expect("the daily").sent();
    assert_eq!((&sent["kind"], &sent["gameId"]), (&json!("daily"), &json!("dream-rift")));
    assert!(stage.answer("/api/arcade/runs", 200, json!({ "counted": true, "best": null })));
    assert!(stage.html.contains("leaderboard."));
    assert_eq!(utc_day(1_798_675_200_000.0), "2026-12-31");
}

fn hear(stage: &mut Stage<Rift>, name: &str, data: Value) {
    stage.hear(Live::Event(name.into(), data.to_string()));
}

fn seat(slot: usize, id: &str, host: bool, ready: bool) -> Value {
    json!({ "socketId": id, "userId": "guest", "name": id, "avatarUrl": null, "slot": slot, "charId": "bllm",
        "ready": ready, "isHost": host })
}

fn with_hub() -> Stage<Rift> {
    Stage::new(Start::with(member(), &[("dr.char", "qln")]).on_hub())
}

fn emitted(stage: &Stage<Rift>, name: &str) -> Vec<Value> {
    let all = stage.emitted.iter().filter(|(n, _)| n == name);
    all.map(|(_, data)| serde_json::from_str(data).unwrap()).collect()
}

/// Into a lobby of two, as its host or its guest.
fn lobby(stage: &mut Stage<Rift>, host: bool) {
    stage.press(&Msg::Multi);
    assert_eq!(stage.joined.as_deref(), Some("/socket/"));
    // Asked for before the hub is there, and said when it is.
    stage.press(&Msg::Quickplay);
    stage.hear(Live::Connected { again: false });
    assert_eq!(emitted(stage, "dr:quickplay").len(), 1);
    let lobbies = json!({ "lobbies": [{ "code": "ABCD", "hostName": "Bo", "playerCount": 1, "maxPlayers": 4,
        "difficulty": "hard", "state": "waiting" }] });
    hear(stage, "dr:browseResult", lobbies);
    assert!(stage.html.contains("Bo&#39;s rift") || stage.html.contains("Bo's rift"));
    let players = json!({ "code": "ABCD", "hostSocketId": "a", "isPublic": true, "difficulty": "hard",
        "state": "waiting", "maxPlayers": 4, "players": [seat(0, "a", true, false), seat(1, "b", false, host)] });
    let me = if host { "a" } else { "b" };
    hear(stage, "dr:lobby", players);
    hear(stage, "dr:joined", json!({ "code": "ABCD", "yourSlot": 0, "selfId": me, "resumeToken": "t" }));
    assert_eq!(stage.game.screen, Screen::Room);
    assert_eq!(emitted(stage, "dr:setChar"), [json!({ "charId": "qln" })]);
}

fn started(stage: &mut Stage<Rift>, your_slot: usize) {
    let roster = json!([
        { "slot": 0, "userId": "u1", "name": "Ada", "charId": "qln", "isHost": true },
        { "slot": 1, "userId": "guest", "name": "Bo", "charId": "mls", "isHost": false }
    ]);
    let data = json!({ "seed": 42, "difficulty": "easy", "stageIndex": 0, "roster": roster, "yourSlot": your_slot,
        "runId": "run-1" });
    hear(stage, "dr:start", data);
}

#[test]
fn a_host_starts_relays_and_files_the_squad() {
    let mut stage = with_hub();
    lobby(&mut stage, true);
    stage.press(&Msg::HostLevel(Difficulty::Easy));
    assert_eq!(emitted(&stage, "dr:setSettings"), [json!({ "difficulty": "easy" })]);
    stage.press(&Msg::Kick(1));
    stage.press(&Msg::CopyLink);
    assert_eq!(stage.game.fx.copied.as_deref(), Some("https://rmhstudios.com/dream-rift?lobby=ABCD"));
    stage.press(&Msg::StartRun);
    started(&mut stage, 0);
    assert_eq!(stage.game.screen, Screen::Playing);
    assert!(stage.answer("/api/settings/game-assists", 200, json!({ "assists": { "calmVisuals": true } })));
    play(&mut stage, 6);
    let relayed = emitted(&stage, "dr:relay");
    assert!(relayed.iter().any(|r| r["k"] == "p" && r["slot"] == 0 && r["d"]["x"].is_number()));
    assert!(relayed.iter().any(|r| r["k"] == "cmd" || r["k"] == "comment"));
    let ship = json!({ "k": "p", "slot": 1, "d": { "x": 100, "y": 200, "f": 1, "fo": 0, "l": 3, "b": 2, "d": 0, "s": 500, "p": 3, "m": 1 } });
    hear(&mut stage, "dr:relay", ship);
    let run = stage.game.playing.as_ref().and_then(|p| p.run.as_ref()).unwrap();
    assert_eq!((run.world.players[1].x, run.world.players[1].score), (100.0, 500.0));
    // The connection drops and comes back: the seat is asked for.
    stage.hear(Live::Lost);
    assert!(stage.html.contains("Reconnecting"));
    stage.hear(Live::Connected { again: true });
    assert_eq!(emitted(&stage, "dr:resume"), [json!({ "code": "ABCD", "token": "t" })]);
    hear(&mut stage, "dr:resumed", json!({ "code": "ABCD", "yourSlot": 0, "selfId": "c", "resumeToken": "t" }));
    assert!(!stage.html.contains("Reconnecting"));
    stage.wait(30_000.0);
    assert_eq!(stage.game.screen, Screen::Playing);
    // Both fall.
    if let Some(run) = stage.game.playing.as_mut().and_then(|p| p.run.as_mut()) {
        for p in &mut run.world.players {
            (p.lives, p.dead) = (0.0, true);
        }
    }
    play(&mut stage, 120);
    assert_eq!(stage.game.screen, Screen::Results);
    let squad = stage.asked.iter().find(|a| a.path == "/api/dream-rift/coop").expect("the squad's record").sent();
    assert_eq!(squad["runId"], "run-1");
    assert_eq!(squad["players"].as_array().unwrap().len(), 2);
    assert_eq!(squad["cleared"], false);
    stage.press(&Msg::Menu);
    assert_eq!(emitted(&stage, "dr:leave").len(), 1);
    assert_eq!(stage.game.screen, Screen::Browser);
}

#[test]
fn a_guest_follows_the_host_and_leaves_when_it_does() {
    let mut stage = with_hub();
    lobby(&mut stage, false);
    stage.press(&Msg::Ready);
    assert_eq!(emitted(&stage, "dr:ready"), [json!({ "ready": true })]);
    started(&mut stage, 1);
    stage.hands.keys = vec!["z".into()];
    play(&mut stage, 3);
    hear(&mut stage, "dr:relay", json!({ "k": "cmd", "d": { "t": "phase", "phase": "preDialogue" } }));
    assert!(stage.html.contains("tap / Z to continue"));
    stage.press(&Msg::Advance);
    play(&mut stage, 1);
    assert!(emitted(&stage, "dr:relay").iter().any(|r| r == &json!({ "k": "advance" })));
    hear(&mut stage, "dr:peerLeft", json!({ "slot": 0 }));
    assert_eq!(stage.game.screen, Screen::Browser);
    assert!(stage.html.contains("The host left"));
}

#[test]
fn a_lost_seat_ends_the_run_and_a_kick_the_stay() {
    let mut stage = with_hub();
    lobby(&mut stage, false);
    started(&mut stage, 1);
    stage.hear(Live::Lost);
    stage.wait(19_000.0);
    assert!(stage.html.contains("Connection lost, so you left the run."));
    hear(&mut stage, "dr:kicked", Value::Null);
    assert!(stage.html.contains("You were removed"));
}

#[test]
fn an_invite_link_joins_and_a_phone_pairs() {
    let mut stage = Stage::<Rift>::new(Start::with(None, &[]).on_hub().asked("lobby=WXYZ"));
    assert_eq!(stage.game.screen, Screen::Browser);
    stage.hear(Live::Connected { again: false });
    assert_eq!(emitted(&stage, "dr:join"), [json!({ "code": "WXYZ" })]);
    stage.press(&Msg::Back);
    stage.press(&Msg::Single);
    stage.press(&Msg::Enter);
    stage.press(&Msg::Pad(true));
    stage.hear(Live::Connected { again: false });
    hear(&mut stage, "controller:hosted", json!({ "code": "QR2345" }));
    assert!(stage.html.contains("QR2345") && stage.html.contains("<svg viewBox=\"0 0 "));
    hear(&mut stage, "controller:connected", json!({ "slot": 0 }));
    hear(&mut stage, "controller:input", json!({ "slot": 0, "b": "a", "down": true }));
    assert_eq!(stage.game.fx.pad_held(), ["a"]);
    hear(&mut stage, "controller:left", json!({ "slot": 0 }));
    assert!(stage.game.fx.pad_held().is_empty());
    stage.press(&Msg::Pad(false));
}

#[test]
fn keys_are_rebound_and_stored_as_react_reads_them() {
    let mut stage = Stage::<Rift>::new(Start::with(None, &[("dr.binds", "{\"shot\":[\"v\",3],\"up\":[]}")]));
    assert_eq!(stage.game.prefs.bindings.shot, ["v"]);
    assert_eq!(stage.game.prefs.bindings.up, ["ArrowUp", "w"]);
    stage.press(&Msg::Settings);
    stage.press(&Msg::Capture(5));
    stage.key("V");
    let kept: Value = serde_json::from_str(&stage.stored["dr.binds"]).unwrap();
    assert_eq!((&kept["bomb"], &kept["shot"]), (&json!(["v"]), &json!([])));
    stage.press(&Msg::ResetKeys);
    stage.send(Msg::MusicVolume("0.25".into()));
    stage.send(Msg::SfxOn("false".into()));
    stage.send(Msg::Hitbox("true".into()));
    assert_eq!(stage.stored["dr.musicVol"], "0.25");
    assert_eq!(stage.stored["dr.sfxOn"], "0");
    assert_eq!(stage.stored["dr.showHitbox"], "1");
}

#[test]
fn practice_is_of_cards_a_run_has_met() {
    let book = "{\"reached\":{\"0.mid.0\":1},\"stats\":{\"0.mid.0\":{\"attempts\":2,\"captures\":1}}}";
    let mut stage = Stage::<Rift>::new(Start::with(None, &[("dr.practice.v1", book)]));
    stage.press(&Msg::PracticeMenu);
    assert!(stage.html.contains("1 / 2 captured") && stage.html.contains("Not yet reached"));
    stage.press(&Msg::Practise(0, false, 0));
    play(&mut stage, 40);
    // One hit ends an attempt.
    for _ in 0..4000 {
        if stage.game.screen == Screen::Practice {
            break;
        }
        play(&mut stage, 1);
    }
    assert_eq!(stage.game.screen, Screen::Practice);
    let kept: Value = serde_json::from_str(&stage.stored["dr.practice.v1"]).unwrap();
    assert_eq!(kept["stats"]["0.mid.0"]["attempts"], 3);
}

#[test]
fn the_boards_and_a_members_runs() {
    let mut stage = Stage::<Rift>::new(Start::with(member(), &[]));
    stage.press(&Msg::Leaderboard);
    let rows = json!([{ "username": "Cy", "highScoreNormal": 12345, "bestStage": 3, "character": "mls",
        "spellsCaptured": 2, "account": { "id": "u9", "handle": "cy", "name": "Cy", "image": null } }]);
    assert!(stage.answer("/api/dream-rift/leaderboard?difficulty=normal", 200, rows));
    assert!(stage.html.contains("12,345") && stage.html.contains("href=\"/u/cy\"") && stage.html.contains("Mira"));
    stage.press(&Msg::Board(Tab::Coop));
    let squads = json!([{ "combinedScore": 900, "timeSurvived": 65, "stageReached": 2, "cleared": false, "playerCount": 2,
        "createdAt": "x", "players": [{ "kind": "deleted", "name": null, "handle": null, "image": null, "charId": "qln", "score": 1 }] }]);
    assert!(stage.answer("/api/dream-rift/coop?difficulty=normal&metric=combined", 200, squads));
    assert!(stage.html.contains("Deleted user") && stage.html.contains("1:05"));
    stage.press(&Msg::Back);
    stage.press(&Msg::Multi);
    stage.press(&Msg::Mine(true));
    let page = json!({ "runs": [{ "id": "r1", "difficulty": "hard", "endedAt": "2026-12-01T00:00:00Z", "combinedScore": 1000,
        "timeSurvived": 70, "stageReached": 3, "cleared": true, "playerCount": 2, "createdAt": "x",
        "players": [{ "kind": "player", "name": "Di", "handle": null, "image": null, "charId": "qln", "score": 1 }] }],
        "nextCursor": "a b" });
    assert!(stage.answer("/api/dream-rift/coop/mine", 200, page));
    assert!(stage.html.contains("Di"));
    stage.press(&Msg::MineMore);
    assert!(stage.answer("/api/dream-rift/coop/mine?cursor=a%20b", 500, Value::Null));
    assert!(stage.html.contains("Di"), "the rows shown stay");
    stage.key("Escape");
    assert!(!stage.html.contains("aria-modal"));
}

#[test]
fn anything_pressed_in_any_order_is_a_page() {
    let mut seen = std::collections::BTreeSet::new();
    let mut dice = 5;
    for member_too in [false, true] {
        let mut stage = Stage::<Rift>::new(if member_too { Start::with(member(), &[]).on_hub() } else { Start::default() });
        for step in 0..1500 {
            let presses = stage.presses();
            let pick = (kit::js::mulberry32(&mut dice) * presses.len() as f64) as usize;
            if let Some(msg) = presses.get(pick)
                && *msg != act(&Msg::Quit)
                && !msg.contains("$value")
            {
                stage.press_text(msg);
            }
            if stage.joined.is_some() && step % 7 == 0 {
                stage.hear(Live::Connected { again: false });
            }
            if stage.game.screen == Screen::Playing {
                play(&mut stage, 2);
                stage.answer("/api/games/dream-rift/assist-run", 200, json!({ "profile": { "ranked": true } }));
            }
            seen.insert(format!("{:?}", stage.game.screen));
        }
    }
    for screen in ["Title", "CharSelect", "Browser", "Leaderboard", "Practice", "Settings", "Playing"] {
        assert!(seen.contains(screen), "{screen} never came up");
    }
}
