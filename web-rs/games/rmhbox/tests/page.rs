//! The app as a player has it: every screen, the presses and what goes to the hub, without a browser.

use std::collections::BTreeSet;
use std::path::Path;

use kit::cx::User;
use kit::headless::{Stage, cover};
use kit::js::mulberry32;
use kit::{Live, Start};
use rmhbox::app::{App, Modal, Msg};
use rmhbox::pages::PageMsg;
use rmhbox_rules::{MINIGAMES, c2s, s2c};
use serde_json::{Value, json};

const LEADERBOARD: &str = "/api/rmhbox/leaderboard?period=all-time&metric=score&limit=10";

fn member() -> Option<User> {
    Some(User { id: "u1".into(), name: Some("Ada".into()), ..User::default() })
}

fn at(path: &str) -> Stage<App> {
    Stage::new(Start::with(member(), &[]).hubbed().at(path))
}

fn say(stage: &mut Stage<App>, event: &str, data: Value) {
    stage.hear(Live::Event(event.into(), data.to_string()));
}

fn sent(stage: &Stage<App>, event: &str) -> Option<Value> {
    let (_, data) = stage.emitted.iter().rev().find(|(name, _)| name == event)?;
    Some(serde_json::from_str(data).unwrap())
}

fn player(id: &str, name: &str, ready: bool) -> Value {
    json!({ "userId": id, "userName": name, "avatarUrl": null, "isConnected": true, "isReady": ready,
            "isAway": false, "score": 0, "roundScore": 0, "isHost": id == "u1" })
}

fn snapshot(state: &str, host: &str, seq: u64) -> Value {
    let game = (!matches!(state, "WAITING" | "VOTING" | "SESSION_RESULTS")).then(|| {
        json!({ "minigameId": "rhyme-time", "displayName": "Rhyme Time", "phase": "playing", "timeRemaining": null,
                "publicState": {}, "privateState": {}, "spectatorMode": "competitive-individual" })
    });
    json!({
        "lobbyId": "ABC234", "hostUserId": host, "state": state,
        "settings": { "isPublic": true, "maxPlayers": 8, "maxSpectators": 20, "allowMidGameJoin": true,
                      "allowSpectatorPromotion": true, "autoStartThreshold": null, "gameDurationOverride": null },
        "players": [player("u1", "Ada", true), player("u2", "Bo", false)],
        "spectators": [{ "userId": "u3", "userName": "Cy", "avatarUrl": null, "isConnected": true }],
        "currentGame": game, "selectedGame": null, "roundNumber": 1, "chat": [], "myRole": "player", "myUserId": "u1",
        "seq": seq, "matchHistory": [], "timer": null
    })
}

fn lobby(host: &str) -> Stage<App> {
    let mut stage = at("/rmhbox/ABC234");
    assert_eq!(stage.joined.as_deref(), Some("/rmhbox-ws/"));
    stage.hear(Live::Connected { again: false });
    assert_eq!(sent(&stage, c2s::LOBBY_JOIN), Some(json!({ "lobbyId": "ABC234" })));
    say(&mut stage, s2c::LOBBY_STATE_SNAPSHOT, snapshot("WAITING", host, 1));
    stage
}

fn action(stage: &mut Stage<App>, seq: u64, kind: &str, payload: Value) {
    say(stage, s2c::GAME_ACTION, json!({ "type": kind, "payload": payload, "seq": seq, "timestamp": 0 }));
}

#[test]
fn the_cover_is_the_ground_every_page_stands_on() {
    cover::<App>(&Path::new(env!("CARGO_MANIFEST_DIR")).join("cover.html"));
    assert!(at("/rmhbox").html.starts_with("<div class=\"app-theme app-wash rmhbox-theme app-light\""));
}

#[test]
fn the_landing_page_creates_joins_and_browses() {
    let mut stage = at("/rmhbox");
    assert!(stage.html.contains("Create Lobby"));
    assert!(stage.answer(
        LEADERBOARD,
        200,
        json!({ "entries": [
        { "rank": 1, "userId": "u9", "userName": "Zed", "avatarUrl": null, "value": 1200 }] })
    ));
    assert!(stage.html.contains("Zed") && stage.html.contains("1,200"));
    stage.hear(Live::Connected { again: false });
    assert!(sent(&stage, c2s::LOBBY_BROWSE).is_some());
    say(
        &mut stage,
        s2c::LOBBY_BROWSE_RESULT,
        json!({ "lobbies": [
        { "lobbyId": "QRS567", "hostName": "Bo", "playerCount": 2, "maxPlayers": 8, "spectatorCount": 0,
          "state": "WAITING", "currentGame": null, "selectedGame": null, "roundNumber": 0 }] }),
    );
    stage.press(&Msg::JoinCode("QRS567".into()));
    assert_eq!(sent(&stage, c2s::LOBBY_JOIN), Some(json!({ "lobbyId": "QRS567" })));
    stage.send(Msg::JoinInput("ab".into()));
    stage.send(Msg::Join);
    assert!(stage.html.contains("Room code must be 6 characters"));
    stage.wait(5000.0);
    assert!(!stage.html.contains("Room code must be 6 characters"));
    stage.press(&Msg::Create);
    assert!(sent(&stage, c2s::LOBBY_CREATE).is_some());
    say(&mut stage, s2c::LOBBY_CREATED, json!({ "lobbyId": "ABC234" }));
    assert_eq!(stage.address.as_deref(), Some("/rmhbox/ABC234"));
    say(&mut stage, s2c::LOBBY_STATE_SNAPSHOT, snapshot("WAITING", "u1", 1));
    assert!(stage.html.contains("ABC234"));
    stage.press(&Msg::Leave);
    assert_eq!(stage.address.as_deref(), Some("/rmhbox"));
    assert_eq!(sent(&stage, c2s::LOBBY_LEAVE), Some(json!({ "lobbyId": "ABC234" })));
    // A snapshot that was on its way does not seat the leaver again.
    say(&mut stage, s2c::LOBBY_STATE_SNAPSHOT, snapshot("WAITING", "u1", 2));
    assert!(stage.html.contains("Create Lobby"));
}

#[test]
fn the_host_picks_sets_up_and_starts() {
    let mut stage = lobby("u1");
    assert!(stage.html.contains("Pick a game first"));
    stage.press(&Msg::Open(Modal::Picker));
    for game in MINIGAMES {
        assert!(stage.html.contains(game.display_name), "{}", game.id);
    }
    stage.press(&Msg::Pick("rhyme-time".into()));
    assert_eq!(sent(&stage, c2s::GAME_PICK), Some(json!({ "lobbyId": "ABC234", "minigameId": "rhyme-time" })));
    action(&mut stage, 2, "GAME_PICKED", json!({ "minigameId": "rhyme-time", "displayName": "Rhyme Time" }));
    // The host's default preset fills the form once.
    assert!(stage.answer(
        "/api/rmhbox/presets?minigame=rhyme-time",
        200,
        json!({ "presets": [{ "id": "p1", "minigameId": "rhyme-time", "name": "Quick", "values": { "totalRounds": 2 },
                              "isDefault": true, "reset": false }] })
    ));
    assert_eq!(
        sent(&stage, c2s::GAME_UPDATE_SETTINGS),
        Some(json!({ "lobbyId": "ABC234", "settings": { "totalRounds": 2 } }))
    );
    stage.press(&Msg::Open(Modal::GameSettings));
    stage.send(Msg::Setting("inputDuration".into(), "43".into()));
    assert_eq!(sent(&stage, c2s::GAME_UPDATE_SETTINGS).unwrap()["settings"]["inputDuration"], 45);
    stage.send(Msg::Setting("totalRounds".into(), "99".into()));
    assert_eq!(sent(&stage, c2s::GAME_UPDATE_SETTINGS).unwrap()["settings"]["totalRounds"], 5);
    stage.press(&Msg::ResetSettings);
    stage.key("Escape");
    assert!(!stage.html.contains("aria-modal"));
    stage.press(&Msg::Public);
    assert_eq!(
        sent(&stage, c2s::LOBBY_UPDATE_SETTINGS),
        Some(json!({ "lobbyId": "ABC234", "settings": { "isPublic": false } }))
    );
    // Not all are ready: it asks twice.
    stage.press(&Msg::Start);
    assert!(sent(&stage, c2s::GAME_SELECT).is_none());
    stage.press(&Msg::Start);
    assert_eq!(sent(&stage, c2s::GAME_SELECT), Some(json!({ "lobbyId": "ABC234", "minigameId": "rhyme-time" })));
    stage.press(&Msg::Kick("u2".into()));
    assert_eq!(sent(&stage, c2s::LOBBY_KICK), Some(json!({ "lobbyId": "ABC234", "targetUserId": "u2" })));
    stage.send(Msg::ChatInput("  hi ".into()));
    stage.send(Msg::Chat);
    assert_eq!(sent(&stage, c2s::LOBBY_CHAT), Some(json!({ "lobbyId": "ABC234", "content": "hi" })));
    action(
        &mut stage,
        3,
        "CHAT_MESSAGE",
        json!({ "id": "m1", "userId": "u2", "userName": "Bo", "content": "yo",
        "timestamp": 1, "type": "user" }),
    );
    assert!(stage.html.contains("yo"));
    // An old number changes nothing.
    action(&mut stage, 3, "PLAYER_LEFT", json!({ "userId": "u2" }));
    assert!(stage.html.contains(">Bo<"));
    action(&mut stage, 4, "PLAYER_LEFT", json!({ "userId": "u2" }));
    assert!(!stage.html.contains("/rmhbox/players/u2"));
}

#[test]
fn a_guest_readies_and_reads_the_settings() {
    let mut stage = lobby("u2");
    assert!(stage.html.contains("Waiting for host to pick"));
    action(&mut stage, 2, "GAME_PICKED", json!({ "minigameId": "rhyme-time", "displayName": "Rhyme Time" }));
    stage.press(&Msg::Ready);
    assert_eq!(sent(&stage, c2s::LOBBY_TOGGLE_READY), Some(json!({ "lobbyId": "ABC234" })));
    stage.press(&Msg::Open(Modal::GameSettings));
    assert!(stage.html.contains("Only the host can change game settings."));
    assert!(!stage.asked.iter().any(|a| a.path.starts_with("/api/rmhbox/presets")));
}

#[test]
fn a_round_goes_from_the_vote_to_the_results() {
    let mut stage = lobby("u1");
    action(&mut stage, 2, "STATE_CHANGED", json!({ "state": "VOTING" }));
    say(
        &mut stage,
        s2c::GAME_VOTE_STARTED,
        json!({ "durationSeconds": 30, "endsAt": 1_800_000_030_000.0_f64,
        "candidates": [{ "minigameId": "rhyme-time", "displayName": "Rhyme Time", "description": "d",
                         "category": "word", "icon": "mic-vocal", "playerRange": "2-16" }] }),
    );
    stage.press(&Msg::Vote("rhyme-time".into()));
    assert_eq!(sent(&stage, c2s::GAME_CAST_VOTE).unwrap()["minigameId"], "rhyme-time");
    say(&mut stage, s2c::GAME_VOTE_UPDATE, json!({ "tallies": { "rhyme-time": 2 } }));
    stage.wait(2000.0);
    assert!(stage.html.contains("28s"));

    action(&mut stage, 3, "STATE_CHANGED", json!({ "state": "GAME_SETTINGS" }));
    say(
        &mut stage,
        s2c::GAME_SETTINGS_OPENED,
        json!({ "minigameId": "rhyme-time", "displayName": "Rhyme Time",
        "schema": [], "currentValues": { "totalRounds": 3, "inputDuration": 60 }, "mode": "post-vote" }),
    );
    action(&mut stage, 4, "TIMER_START", json!({ "totalDuration": 30, "timeRemaining": 30 }));
    assert!(stage.html.contains("Starting in 30s"));
    stage.press(&Msg::ConfirmSettings);

    action(&mut stage, 5, "STATE_CHANGED", json!({ "state": "INSTRUCTIONS" }));
    say(
        &mut stage,
        s2c::GAME_INSTRUCTIONS,
        json!({ "title": "Rhyme Time", "description": "Rhyme.", "rules": [],
        "tips": ["Quick"], "durationSeconds": 15 }),
    );
    stage.press(&Msg::Skip);
    assert_eq!(sent(&stage, c2s::GAME_FORCE_SKIP).unwrap()["fromState"], "INSTRUCTIONS");

    action(&mut stage, 6, "STATE_CHANGED", json!({ "state": "PRELOADING" }));
    assert_eq!(sent(&stage, c2s::GAME_READY_TO_RENDER), Some(json!({ "lobbyId": "ABC234" })));
    say(
        &mut stage,
        s2c::GAME_PRELOAD_PROGRESS,
        json!({ "players": [
        { "userId": "u1", "userName": "Ada", "ready": true }, { "userId": "u2", "userName": "Bo", "ready": false }] }),
    );
    assert!(stage.html.contains("1 / 2 players ready"));

    action(&mut stage, 7, "STATE_CHANGED", json!({ "state": "COUNTDOWN" }));
    action(&mut stage, 8, "TIMER_START", json!({ "totalDuration": 3, "timeRemaining": 3 }));
    action(&mut stage, 9, "TIMER_TICK", json!({ "timeRemaining": 2 }));
    assert!(stage.html.contains(">2</div>"));

    action(
        &mut stage,
        10,
        "GAME_SELECTED",
        json!({ "game": { "minigameId": "rhyme-time",
        "displayName": "Rhyme Time", "phase": "playing", "timeRemaining": null, "publicState": {},
        "privateState": {}, "spectatorMode": "competitive-individual" } }),
    );
    action(&mut stage, 11, "STATE_CHANGED", json!({ "state": "PLAYING" }));
    assert_eq!(sent(&stage, c2s::GAME_SYNC_REQUEST), Some(json!({ "lobbyId": "ABC234" })));
    action(&mut stage, 12, "MINIGAME_ROUND", json!({ "current": 2, "total": 3 }));
    assert!(stage.html.contains("Round 2/3"));
    action(&mut stage, 13, "TIMER_START", json!({ "totalDuration": 60, "timeRemaining": 60 }));
    stage.press(&Msg::Pause);
    action(&mut stage, 14, "TIMER_PAUSED", json!({ "timeRemaining": 41 }));
    assert!(stage.html.contains("Resume timer"));
    stage.press(&Msg::Open(Modal::Host));
    stage.press(&Msg::ForceEnd);
    assert_eq!(sent(&stage, c2s::GAME_FORCE_END), Some(json!({ "lobbyId": "ABC234" })));

    action(&mut stage, 15, "STATE_CHANGED", json!({ "state": "ROUND_RESULTS" }));
    let ranking = |id: &str, name: &str, rank: u32| json!({ "userId": id, "userName": name, "score": 50 - rank, "rank": rank, "deltas": {} });
    let standing = |id: &str, name: &str, rank: u32| json!({ "userId": id, "userName": name, "totalScore": 90, "wins": 1, "rank": rank });
    say(
        &mut stage,
        s2c::GAME_ROUND_RESULTS,
        json!({ "minigameId": "rhyme-time", "roundNumber": 1,
        "rankings": [ranking("u1", "Ada", 1), ranking("u2", "Bo", 2)],
        "awards": [{ "userId": "u2", "title": "Speedster", "description": "Fast", "icon": "zap" }],
        "sessionStandings": [standing("u1", "Ada", 1)] }),
    );
    assert!(stage.html.contains("Speedster") && stage.html.contains("49 pts"));
    stage.press(&Msg::Skip);
    assert_eq!(sent(&stage, c2s::GAME_FORCE_SKIP).unwrap()["fromState"], "ROUND_RESULTS");

    action(&mut stage, 16, "STATE_CHANGED", json!({ "state": "SESSION_RESULTS" }));
    say(
        &mut stage,
        s2c::GAME_SESSION_RESULTS,
        json!({ "standings": [standing("u1", "Ada", 1)], "matchHistory": [
        { "matchId": "m", "minigameDisplayName": "Rhyme Time", "playerCount": 2, "winnerUserName": "Ada" }] }),
    );
    assert!(stage.html.contains("Session Complete!") && stage.html.contains("2 players"));
    stage.press(&Msg::BackToLobby);
    assert_eq!(stage.address.as_deref(), Some("/rmhbox"));
}

#[test]
fn a_spectator_joins_and_follows() {
    let mut stage = at("/rmhbox/ABC234");
    stage.hear(Live::Connected { again: false });
    let mut seen = snapshot("PLAYING", "u2", 1);
    seen["myRole"] = "spectator".into();
    say(&mut stage, s2c::LOBBY_STATE_SNAPSHOT, seen);
    say(
        &mut stage,
        s2c::SPECTATOR_TARGET_STATE,
        json!({ "targetPlayerId": "u1", "targetPlayerName": "Ada",
        "availablePlayers": [{ "userId": "u1", "userName": "Ada" }, { "userId": "u2", "userName": "Bo" }] }),
    );
    stage.press(&Msg::Spectators);
    stage.press(&Msg::Watch("u2".into()));
    assert_eq!(sent(&stage, c2s::SPECTATOR_SELECT_PLAYER).unwrap()["targetPlayerId"], "u2");
    action(&mut stage, 2, "STATE_CHANGED", json!({ "state": "ROUND_RESULTS" }));
    stage.press(&Msg::Join2);
    assert!(sent(&stage, c2s::LOBBY_REQUEST_PROMOTION).is_some());
}

#[test]
fn a_lost_line_says_so_and_a_missing_lobby_goes_home() {
    let mut stage = lobby("u1");
    stage.hear(Live::Lost);
    assert!(stage.html.contains("Retry"));
    stage.hear(Live::Connected { again: true });
    assert!(!stage.html.contains("Retry"));
    say(&mut stage, s2c::ERROR, json!({ "code": "LOBBY_NOT_FOUND", "message": "No such lobby." }));
    assert_eq!(stage.address.as_deref(), Some("/rmhbox"));
    assert!(stage.html.contains("No such lobby."));
}

#[test]
fn the_pages_of_lists_show_what_the_api_answers() {
    let mut stage = at("/rmhbox/minigames");
    stage.press(&Msg::Open(Modal::Board("rhyme-time".into())));
    assert!(stage.answer(
        "/api/rmhbox/leaderboard?minigame=rhyme-time&period=all-time&limit=20",
        200,
        json!({ "entries": [], "userRank": 4 })
    ));
    assert!(stage.html.contains("#4"));
    stage.press(&Msg::Page(PageMsg::Period(true)));
    stage.press(&Msg::Close);
    stage.press(&Msg::Go("/rmhbox/minigames/rhyme-time/history".into()));
    assert!(stage.answer(
        "/api/rmhbox/history?minigame=rhyme-time&limit=20&offset=0",
        200,
        json!({ "total": 41,
        "matches": [{ "id": "m1", "minigameId": "rhyme-time", "startedAt": "2026-01-02T03:04:05Z",
            "durationMs": 65000, "playerCount": 2,
            "players": [{ "userId": "u1", "userName": "Ada", "rank": 1, "score": 9 }] }] })
    ));
    assert!(stage.html.contains("1m 5s") && stage.html.contains("1–20 of 41"));
    stage.press(&Msg::Page(PageMsg::Expand("m1".into())));
    assert!(stage.answer("/api/rmhbox/history?matchId=m1", 200, json!({ "match": { "gameLog": null } })));
    assert!(stage.html.contains("Game log not available."));
    stage.send(Msg::Page(PageMsg::Search("zz".into())));
    assert!(stage.html.contains("No matches found."));

    let mut stage = at("/rmhbox/players/u1");
    assert!(stage.answer(
        "/api/rmhbox/stats?userId=u1",
        200,
        json!({ "access": "full",
        "player": { "id": "u1", "name": "Ada", "image": null },
        "global": { "totalGamesPlayed": 3, "totalWins": 1, "totalScore": 9, "totalPlayTimeMs": 3900000,
            "currentWinStreak": 0, "bestWinStreak": 1, "winRate": 33.333, "favoriteMinigame": "rhyme-time" },
        "minigames": { "rhyme-time": { "gamesPlayed": 3, "wins": 1, "bestScore": 9, "averageRank": null } },
        "recentMatches": [{ "matchId": "m1", "minigameId": "rhyme-time", "rank": 2, "score": 9, "playerCount": 4,
            "playedAt": "2026-01-02T03:04:05Z" }] })
    ));
    assert!(stage.html.contains("33.33%") && stage.html.contains("2nd of 4") && stage.html.contains("1 hr 5 min"));

    let mut stage = at("/rmhbox/players/gone");
    assert!(stage.answer("/api/rmhbox/stats?userId=gone", 404, json!({ "error": "no" })));
    assert!(stage.html.contains("Player not found"));
}

#[test]
fn a_phone_is_a_controller_on_the_sites_hub() {
    let mut stage = Stage::<App>::new(Start::default().hubbed().at("/controller/abcd"));
    assert_eq!(stage.joined.as_deref(), Some("/socket/"));
    stage.hear(Live::Connected { again: false });
    assert_eq!(sent(&stage, "controller:join"), Some(json!({ "code": "ABCD" })));
    say(&mut stage, "controller:joined", json!({ "slot": 0 }));
    assert!(stage.html.contains("Player 1") && stage.html.contains("data-touch=\"pad-a\""));
    stage.send(Msg::Pad(rmhbox::pad::PadMsg::Press("a".into(), true)));
    assert_eq!(sent(&stage, "controller:input"), Some(json!({ "b": "a", "down": true })));
    say(&mut stage, "controller:closed", json!(null));
    assert!(stage.html.contains("The screen closed the session."));
}

#[test]
fn presses_in_any_order_break_nothing() {
    let mut seen = BTreeSet::new();
    for seed in 0..24 {
        let mut state = seed;
        let mut stage = lobby(if seed % 3 == 0 { "u2" } else { "u1" });
        for step in 0..200 {
            let presses = stage.presses();
            if presses.is_empty() {
                break;
            }
            let pick = (mulberry32(&mut state) * presses.len() as f64) as usize;
            stage.press_text(&presses[pick]);
            stage.wait(if step % 7 == 0 { 1500.0 } else { 10.0 });
            for word in ["Create Lobby", "Pick a Game", "Settings", "Host Controls", "Minigames", "ABC234"] {
                if stage.html.contains(word) {
                    seen.insert(word);
                }
            }
        }
    }
    assert!(seen.len() >= 5, "{seen:?}");
}

// Inside Discord.

fn discord_session(channel: Option<&str>, me: &str) -> kit::discord::Event {
    let user = kit::discord::User { id: me.into(), username: "ada".into(), ..Default::default() };
    let first = kit::discord::User { id: "d1".into(), username: "grace".into(), ..Default::default() };
    kit::discord::Event::Ready(Box::new(kit::discord::Session {
        user: user.clone(),
        access_token: "SECRET".into(),
        channel_id: channel.map(Into::into),
        instance_id: "i".into(),
        participants: vec![first, user],
        ..Default::default()
    }))
}

fn inside(path: &str) -> Stage<App> {
    Stage::new(Start::with(None, &[]).hubbed().at(path))
}

fn told(stage: &Stage<App>, name: &str) -> Vec<String> {
    stage.commands.iter().filter(|(n, _)| n == name).map(|(_, data)| data.clone()).collect()
}

#[test]
fn the_activity_joins_its_voice_channels_lobby_and_says_where_it_is() {
    let mut stage = inside("/discord/rmhbox?frame_id=f&instance_id=i&platform=desktop");
    assert!(told(&stage, "discord:start").len() == 1 && stage.joined.is_none());
    assert!(stage.html.contains("Connecting to Discord..."));
    stage.send(Msg::Discord(discord_session(Some("42"), "d2")));
    assert_eq!(stage.joined.as_deref(), Some("/rmhbox-ws/"));
    stage.hear(Live::Connected { again: false });
    assert_eq!(sent(&stage, c2s::LOBBY_AUTO_JOIN), Some(Value::Null));
    assert!(stage.html.contains("Party games for Discord"));
    assert!(told(&stage, "discord:setActivity").last().unwrap().contains("Picking a lobby"));
    say(&mut stage, s2c::LOBBY_STATE_SNAPSHOT, snapshot("WAITING", "u1", 1));
    let presence = told(&stage, "discord:setActivity").pop().unwrap();
    assert!(presence.contains(r#""partySize":[2,8]"#) && presence.contains("Room ABC234"), "{presence}");
    assert!(!stage.html.contains("SECRET"));
    // A small window: its own screen, and the others are told.
    stage.send(Msg::Discord(kit::discord::Event::Layout(1)));
    assert!(sent(&stage, c2s::PLAYER_AWAY).is_some() && stage.html.contains("Lobby ABC234"));
    say(&mut stage, s2c::LOBBY_STATE_SNAPSHOT, snapshot("SESSION_RESULTS", "u1", 2));
    assert!(stage.html.contains("Back to Lobby Browser"));
    stage.send(Msg::BackToLobby);
    assert!(sent(&stage, c2s::LOBBY_LEAVE).is_some() && stage.html.contains("Party games for Discord"));
}

#[test]
fn the_activitys_root_asks_for_a_launch_then_offers_the_games() {
    let mut stage = inside("/discord?frame_id=f&instance_id=i&platform=desktop");
    stage.send(Msg::Discord(discord_session(Some("42"), "d2")));
    assert_eq!(stage.asked[0].path, "/api/discord/vibe-launch?channelId=42");
    assert!(!stage.html.contains("What are we playing?"));
    stage.send(Msg::Launched(None));
    let page = stage.html.clone();
    assert!(page.contains("What are we playing?") && page.contains("2 people in this Activity"));
    assert!(page.contains("grace started this Activity"));
    stage.send(Msg::Gateway("slice-it".into()));
    assert_eq!(stage.gone.as_deref(), Some("/discord?frame_id=f&instance_id=i&platform=desktop&game=slice-it&react=1"));
    stage.send(Msg::Gateway("lights-out".into()));
    assert_eq!(stage.gone.as_deref(), Some("/discord/lights-out?frame_id=f&instance_id=i&platform=desktop"));
    assert!(stage.joined.is_none());
    stage.send(Msg::Gateway("rmhbox".into()));
    assert_eq!(stage.joined.as_deref(), Some("/rmhbox-ws/"));

    let mut failed = inside("/discord");
    failed.send(Msg::Discord(kit::discord::Event::Failed("Token exchange failed".into())));
    assert!(failed.html.contains("Connection Failed") && failed.html.contains("Token exchange failed"));
}
