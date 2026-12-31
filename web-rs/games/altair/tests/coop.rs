//! Co-op as the page plays it: what goes to the hub, and what is shown for what it says.

use altair::ui::coop::Msg as Co;
use altair::ui::{Altair, Msg};
use kit::cx::User;
use kit::headless::Stage;
use kit::{Live, Start};
use serde_json::{Value, json};

fn stage(path: &str) -> Stage<Altair> {
    let user = User { id: "me".into(), name: Some("Ada".into()), ..User::default() };
    let mut stage = Stage::new(Start::with(Some(user), &[]).at(path).hubbed());
    stage.hear(Live::Connected { again: false });
    stage
}

fn hear(stage: &mut Stage<Altair>, event: &str, data: Value) {
    stage.hear(Live::Event(event.to_owned(), data.to_string()));
}

fn press(stage: &mut Stage<Altair>, msg: Co) {
    stage.press(&Msg::Coop(msg));
}

/// What went to the hub since it was last asked.
fn sent(stage: &mut Stage<Altair>) -> Vec<(String, Value)> {
    stage.emitted.drain(..).map(|(name, data)| (name, serde_json::from_str(&data).unwrap())).collect()
}

fn player(id: &str, host: bool, class: Option<&str>, ready: bool) -> Value {
    json!({ "userId": id, "userName": id.to_uppercase(), "avatarUrl": null, "isConnected": true, "isHost": host,
            "slot": if host { 0 } else { 1 }, "classId": class, "isReady": ready, "color": "#4A9EFF" })
}

fn lobby(state: &str, host: &str, players: Vec<Value>) -> Value {
    json!({ "lobbyId": "ABCDEF", "hostUserId": host, "state": state, "myUserId": "me", "seq": 1,
            "settings": { "maxPlayers": 4, "visibility": "private", "doubleTime": false, "dropInAllowed": true,
                          "dropInWindow": "first_10min" },
            "players": players, "chat": [], "runSeed": if state == "PLAYING" && host == "me" { Some(7) } else { None } })
}

fn playing(host: &str) -> Value {
    lobby(
        "PLAYING",
        host,
        vec![player("me", host == "me", Some("knight"), true), player("you", host == "you", Some("ranger"), true)],
    )
}

#[test]
fn a_visitor_is_sent_to_sign_in_and_joins_nothing() {
    let stage: Stage<Altair> = Stage::new(Start::with(None, &[]).at("/altair/multiplayer").hubbed());
    assert_eq!(stage.gone.as_deref(), Some("/login?callbackURL=%2Faltair%2Fmultiplayer"));
    assert!(stage.joined.is_none());
}

#[test]
fn the_list_browses_creates_and_joins() {
    let mut stage = stage("/altair/multiplayer");
    assert_eq!(stage.joined.as_deref(), Some("/socket/"));
    assert_eq!(sent(&mut stage), [("altair:lobby:browse".to_owned(), json!({}))]);
    stage.wait(10_000.0);
    assert_eq!(sent(&mut stage).len(), 1, "again after ten seconds");

    hear(
        &mut stage,
        "altair:lobby:browse_result",
        json!({ "lobbies": [
        { "lobbyId": "QWERTY", "hostName": "Bo", "playerCount": 1, "maxPlayers": 4, "doubleTime": true,
          "dropInAllowed": true, "state": "PLAYING" }] }),
    );
    assert!(stage.html.contains("QWERTY") && stage.html.contains("Host: Bo") && stage.html.contains("Drop-in"));

    press(&mut stage, Co::MaxPlayers(2));
    press(&mut stage, Co::Public(true));
    press(&mut stage, Co::Create);
    assert_eq!(
        sent(&mut stage),
        [(
            "altair:lobby:create".to_owned(),
            json!({ "settings": { "maxPlayers": 2,
        "visibility": "public", "doubleTime": false, "dropInAllowed": true, "dropInWindow": "first_10min" } })
        )]
    );

    stage.send(Msg::Coop(Co::Code("abc".into())));
    stage.send(Msg::Coop(Co::Join));
    assert!(sent(&mut stage).is_empty() && stage.html.contains("Room code must be 6 characters"));
    stage.send(Msg::Coop(Co::Code("abcdefgh".into())));
    stage.send(Msg::Coop(Co::Join));
    assert_eq!(sent(&mut stage), [("altair:lobby:join".to_owned(), json!({ "lobbyId": "ABCDEF" }))]);

    hear(&mut stage, "altair:lobby:created", json!({ "lobbyId": "ABCDEF" }));
    assert_eq!(stage.address.as_deref(), Some("/altair/multiplayer/ABCDEF"));
    assert_eq!(sent(&mut stage), [("altair:lobby:join".to_owned(), json!({ "lobbyId": "ABCDEF" }))]);
    stage.wait(30_000.0);
    assert!(sent(&mut stage).is_empty(), "the list no longer asks");
}

#[test]
fn a_lobby_is_waited_in() {
    let mut stage = stage("/altair/multiplayer/ABCDEF");
    assert_eq!(sent(&mut stage), [("altair:lobby:join".to_owned(), json!({ "lobbyId": "ABCDEF" }))]);
    assert!(stage.html.contains("Joining lobby ABCDEF..."));
    hear(&mut stage, "altair:lobby:state_snapshot", lobby("WAITING", "me", vec![player("me", true, None, false)]));
    assert!(stage.html.contains("Players (1/4)") && stage.html.contains("Co-op needs at least 2 players."));

    press(&mut stage, Co::Picker);
    press(&mut stage, Co::Class("knight".into()));
    assert_eq!(
        sent(&mut stage),
        [("altair:class:select".to_owned(), json!({ "lobbyId": "ABCDEF", "classId": "knight" }))]
    );

    let both = vec![player("me", true, Some("knight"), false), player("you", false, Some("ranger"), true)];
    hear(&mut stage, "altair:lobby:state_snapshot", lobby("WAITING", "me", both));
    press(&mut stage, Co::Ready);
    press(&mut stage, Co::Transfer("you".into()));
    press(&mut stage, Co::Kick("you".into()));
    press(&mut stage, Co::Edit);
    press(&mut stage, Co::SetMax(3));
    stage.send(Msg::Coop(Co::Chat("  hello ".into())));
    stage.send(Msg::Coop(Co::SendChat));
    let said = sent(&mut stage);
    assert_eq!(said[0].1, json!({ "lobbyId": "ABCDEF", "ready": true }));
    assert_eq!(said[1].1, json!({ "lobbyId": "ABCDEF", "targetUserId": "you" }));
    assert_eq!(said[3].1, json!({ "lobbyId": "ABCDEF", "settings": { "maxPlayers": 3 } }));
    assert_eq!(said[4], ("altair:lobby:chat".to_owned(), json!({ "lobbyId": "ABCDEF", "text": "hello" })));

    press(&mut stage, Co::Copy);
    stage.wait(0.0);
    assert_eq!(stage.copied.last().map(String::as_str), Some("/altair/multiplayer/ABCDEF"));
    assert!(stage.html.contains("Copied!"));
    stage.wait(2000.0);
    assert!(stage.html.contains("Copy Invite"));

    hear(&mut stage, "altair:error", json!({ "code": "NOT_HOST", "message": "x" }));
    assert!(stage.html.contains("Only the host can do that."));
    hear(&mut stage, "altair:lobby:kicked", json!({ "reason": "Kicked by host" }));
    assert!(stage.html.contains("You were kicked from the lobby"));
    assert_eq!(stage.address.as_deref(), Some("/altair/multiplayer"));
}

#[test]
fn a_guest_sends_intent_draws_snapshots_and_picks() {
    let mut stage = stage("/altair/multiplayer/ABCDEF");
    hear(&mut stage, "altair:game:countdown", json!({ "seconds": 5 }));
    let players = vec![player("me", false, Some("knight"), true), player("you", true, Some("ranger"), true)];
    hear(&mut stage, "altair:lobby:state_snapshot", lobby("COUNTDOWN", "you", players));
    assert!(stage.html.contains("Game starts in"));
    hear(&mut stage, "altair:game:started", json!({ "tick": 0 }));
    hear(&mut stage, "altair:lobby:state_snapshot", playing("you"));
    assert!(stage.html.contains("data-role=\"guest\"") && stage.html.contains("Waiting for the host..."));
    assert!(stage.metronome.is_some());
    sent(&mut stage);

    stage.hands.keys = vec!["KeyD".into()];
    stage.beat(60);
    let inputs = sent(&mut stage);
    assert_eq!(inputs.len(), 20, "20 Hz");
    assert_eq!(inputs[0], ("altair:game:input".to_owned(), json!({ "seq": 0, "dx": 1, "dy": 0 })));

    let snapshot = json!({ "tick": 3, "time": 65, "sharedKills": 4, "bossActive": false, "bossWarning": null,
        "players": [{ "playerId": "me", "x": 0, "y": 0, "hp": 30, "maxHp": 120, "fx": 100, "fy": 0, "state": 1,
            "downTimer": 20, "revive": 0, "invuln": false, "classId": "knight", "slot": 1, "level": 2, "kills": 4,
            "coins": 0, "levelUpPending": true }],
        "enemies": [], "projectiles": [], "pickups": [] });
    hear(&mut stage, "altair:game:state_snapshot", snapshot);
    stage.wait(200.0);
    stage.frame();
    assert!(stage.html.contains("1:05") && stage.html.contains("Choosing...") && stage.html.contains("You are down."));

    hear(
        &mut stage,
        "altair:game:level_up_offer",
        json!({ "level": 2, "remaining": 10, "choices": [
        { "type": "new_weapon", "weaponId": "broad_sword" }, { "type": "gold", "amount": 25 }] }),
    );
    assert!(stage.html.contains("LEVEL 2") && stage.html.contains("+25 Gold"));
    stage.key("2");
    assert_eq!(sent(&mut stage), [("altair:game:level_up_choice".to_owned(), json!({ "choiceIndex": 1 }))]);
    assert!(!stage.html.contains("LEVEL 2"));

    stage.key("Escape");
    assert!(stage.html.contains("The run keeps going while this is open."));
    stage.key("Escape");
    hear(&mut stage, "altair:game:event", json!({ "type": "host_disconnected", "timestamp": 1 }));
    assert!(stage.html.contains("The host lost connection."));
    stage.hear(Live::Lost);
    assert!(stage.html.contains("Connection lost. Reconnecting..."), "the match stays");
    stage.hear(Live::Connected { again: true });
    assert_eq!(sent(&mut stage), [("altair:lobby:join".to_owned(), json!({ "lobbyId": "ABCDEF" }))]);

    hear(
        &mut stage,
        "altair:game:results",
        json!({ "lobbyId": "ABCDEF", "victory": false, "sharedKills": 4,
        "timeSurvived": 65, "bossesDefeated": [], "doubleTime": false, "endedReason": "host_left", "players": [
        { "userId": "me", "userName": "ME", "classId": "knight", "slot": 1, "level": 2, "kills": 4,
          "coinsEarned": 0, "timeSurvived": 65, "revivesGiven": 0, "revivesReceived": 0, "wasDowned": true,
          "wasAliveAtEnd": false, "coinBreakdown": {} }] }),
    );
    hear(&mut stage, "altair:lobby:state_snapshot", lobby("RESULTS", "me", vec![player("me", true, None, false)]));
    assert!(stage.html.contains("RUN ENDED") && stage.html.contains("4 kills | 1:05 survived"));
    assert!(stage.metronome.is_none());
    stage.wait(3000.0);
    assert!(stage.html.contains("Back to the lobby in 12s"));
    press(&mut stage, Co::Leave);
    assert_eq!(sent(&mut stage)[0].0, "altair:lobby:leave");
}

#[test]
fn the_host_simulates_and_sends_snapshots_at_20_hz() {
    let mut stage = stage("/altair/multiplayer/ABCDEF");
    hear(&mut stage, "altair:game:started", json!({ "tick": 0 }));
    hear(&mut stage, "altair:lobby:state_snapshot", playing("me"));
    assert!(stage.html.contains("data-role=\"host\""));
    sent(&mut stage);
    stage.beat(61);
    let out = sent(&mut stage);
    let snapshots: Vec<_> = out.iter().filter(|(name, _)| name == "altair:game:state_snapshot").collect();
    assert!((19..=21).contains(&snapshots.len()), "{}", snapshots.len());
    assert_eq!(snapshots[0].1["players"].as_array().unwrap().len(), 2);
    hear(&mut stage, "altair:game:input", json!({ "userId": "you", "seq": 0, "dx": 1, "dy": 0 }));
    stage.beat(30);
    let after = sent(&mut stage);
    let last = after.iter().rev().find(|(name, _)| name == "altair:game:state_snapshot").unwrap();
    let x = |shot: &Value| {
        shot["players"].as_array().unwrap().iter().find(|p| p["playerId"] == "you").unwrap()["x"].as_f64().unwrap()
    };
    assert!(x(&last.1) > x(&snapshots[0].1), "the guest walked");
    stage.frame();
    assert!(stage.html.contains("data-testid=\"coop-time\""));
}

#[test]
fn a_reloaded_host_page_has_lost_the_match() {
    let mut stage = stage("/altair/multiplayer/ABCDEF");
    hear(&mut stage, "altair:lobby:state_snapshot", playing("me"));
    assert!(stage.html.contains("This match was lost") && stage.metronome.is_none());
}
