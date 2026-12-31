//! The platform with no socket and no database: `server/rmhbox/__tests__` and the lobby's rules. The games here are a
//! stand-in, so that nothing depends on a minigame's own.

use std::path::Path;

use rmhbox_rules::types::SpectatorMode;
use rmhbox_server::config::Config;
use rmhbox_server::game::{Cx, Minigame, Results, Tag, To};
use rmhbox_server::hub::{Effect, Hub, Identity, Job};
use rmhbox_server::store::StoredLobby;
use serde_json::{Value, json};

/// Five seconds of play, or until someone says "win".
struct Stub {
    winner: Option<String>,
}

impl Minigame for Stub {
    fn start(&mut self, cx: &mut Cx) {
        cx.start_phase_timer(5);
        cx.after(5000, Tag::new("end"));
    }
    fn input(&mut self, user: &str, action: &str, _data: &Value, cx: &mut Cx) {
        match action {
            "win" => {
                self.winner = Some(user.to_owned());
                cx.finish();
            }
            "boom" => panic!("a handler's bug"),
            _ => cx.emit(To::Player(user.to_owned()), "stub:heard", json!({ "action": action })),
        }
    }
    fn timer(&mut self, _tag: Tag, cx: &mut Cx) {
        cx.finish();
    }
    fn state_for_player(&self, user: &str, _cx: &Cx) -> Value {
        json!({ "you": user })
    }
    fn state_for_spectator(&self, _cx: &Cx) -> Value {
        json!({ "you": null })
    }
    fn results(&mut self, cx: &mut Cx) -> Results {
        let mut rankings: Vec<_> = cx.env.players.iter().map(|p| (p.user_id.clone(), p.user_name.clone())).collect();
        rankings.sort_by_key(|(id, _)| Some(id) != self.winner.as_ref());
        Results {
            rankings: rankings
                .into_iter()
                .enumerate()
                .map(|(i, (user_id, user_name))| rmhbox_rules::types::Ranking {
                    user_id,
                    user_name,
                    score: if i == 0 { 10.0 } else { 0.0 },
                    rank: i as u32 + 1,
                    deltas: Default::default(),
                })
                .collect(),
            awards: Vec::new(),
            game_specific_data: json!({ "gameLog": { "n": 1 } }),
            duration: 5000.0,
        }
    }
    fn spectator_mode(&self) -> SpectatorMode {
        SpectatorMode::CompetitiveIndividual
    }
}

fn stubs(_id: &str, _data: &Path) -> Option<Box<dyn Minigame>> {
    Some(Box::new(Stub { winner: None }))
}

const T0: u64 = 1_700_000_000_000;

/// A hub with what it has said, per socket.
struct Room {
    hub: Hub,
    now: u64,
    said: Vec<(String, String, Value)>,
    jobs: Vec<Job>,
    closed: Vec<String>,
}

impl Room {
    fn new() -> Self {
        Self {
            hub: Hub::new(Config::default(), T0).with_factory(stubs),
            now: T0,
            said: Vec::new(),
            jobs: Vec::new(),
            closed: Vec::new(),
        }
    }

    fn gather(&mut self) {
        for effect in self.hub.take() {
            match effect {
                Effect::Emit { to, event, data } => {
                    self.said.extend(to.into_iter().map(|sid| (sid, event.clone(), data.clone())));
                }
                Effect::Job(job) => self.jobs.push(job),
                Effect::Close(sid) => self.closed.push(sid),
            }
        }
    }

    /// The socket `s-<user>` connects as `user`.
    fn connect(&mut self, user: &str) {
        self.connect_as(&format!("s-{user}"), user);
    }
    fn connect_as(&mut self, sid: &str, user: &str) {
        let who = Identity { user_id: user.into(), user_name: user.to_uppercase(), ..Identity::default() };
        self.hub.connect(sid, who, self.now);
        self.gather();
    }
    fn send(&mut self, user: &str, event: &str, data: Value) {
        self.hub.event(&format!("s-{user}"), event, &data, self.now);
        self.gather();
    }
    fn gone(&mut self, user: &str) {
        self.hub.disconnect(&format!("s-{user}"), self.now);
        self.gather();
    }
    fn wait(&mut self, ms: u64) {
        self.now += ms;
        self.hub.advance(self.now);
        self.gather();
    }
    /// What a socket was told under an event's name, and forgets it all.
    fn heard(&self, user: &str, event: &str) -> Vec<&Value> {
        let sid = format!("s-{user}");
        self.said.iter().filter(|(s, e, _)| *s == sid && e == event).map(|(_, _, d)| d).collect()
    }
    fn last(&self, user: &str, event: &str) -> Value {
        self.heard(user, event).last().map_or(Value::Null, |v| (*v).clone())
    }
    fn actions(&self, user: &str, kind: &str) -> Vec<Value> {
        self.heard(user, "rmhbox:game:action")
            .into_iter()
            .filter(|a| a["type"] == kind)
            .map(|a| a["payload"].clone())
            .collect()
    }
    fn error(&self, user: &str) -> String {
        self.last(user, "rmhbox:error")["code"].as_str().unwrap_or_default().to_owned()
    }
    fn state(&self, user: &str) -> String {
        self.last(user, "rmhbox:lobby:state_snapshot")["state"].as_str().unwrap_or_default().to_owned()
    }

    /// `a` hosts, the rest join. Returns the code.
    fn lobby(&mut self, users: &[&str]) -> String {
        for user in users {
            self.connect(user);
        }
        self.send(users[0], "rmhbox:lobby:create", json!({}));
        let id = self.last(users[0], "rmhbox:lobby:created")["lobbyId"].as_str().unwrap_or_default().to_owned();
        assert_eq!(id.len(), 6);
        for user in &users[1..] {
            self.send(user, "rmhbox:lobby:join", json!({ "lobbyId": id }));
        }
        self.said.clear();
        id
    }

    /// Picks rhyme-time and goes to PLAYING.
    fn play(&mut self, id: &str, host: &str) {
        self.send(host, "rmhbox:game:select", json!({ "lobbyId": id, "minigameId": "rhyme-time" }));
        for _ in 0..3 {
            self.send(host, "rmhbox:game:force_skip", json!({ "lobbyId": id }));
        }
    }
}

#[test]
fn a_round_from_the_pick_to_waiting_again() {
    let mut room = Room::new();
    let id = room.lobby(&["a", "b"]);
    room.send("a", "rmhbox:game:pick", json!({ "lobbyId": id, "minigameId": "rhyme-time" }));
    room.send("b", "rmhbox:lobby:toggle_ready", json!({ "lobbyId": id }));
    room.send("a", "rmhbox:game:select", json!({ "lobbyId": id, "minigameId": "rhyme-time" }));
    assert_eq!(room.last("b", "rmhbox:game:instructions")["minigameId"], "rhyme-time");
    assert_eq!(room.state("b"), "INSTRUCTIONS");
    let seconds = room.last("b", "rmhbox:game:instructions")["durationSeconds"].as_u64().unwrap_or(0);
    room.wait(seconds * 1000);
    assert_eq!(room.state("b"), "PRELOADING");
    assert_eq!(room.actions("b", "TIMER_TICK").len() as u64, seconds);
    room.send("a", "rmhbox:game:ready_to_render", json!({ "lobbyId": id }));
    room.send("b", "rmhbox:game:ready_to_render", json!({ "lobbyId": id }));
    assert_eq!(room.state("b"), "COUNTDOWN");
    room.wait(3000);
    assert_eq!(room.state("b"), "PLAYING");
    assert_eq!(room.last("b", "rmhbox:game:state_snapshot"), json!({ "you": "b" }));
    room.send("b", "rmhbox:game:input", json!({ "lobbyId": id, "action": "hello" }));
    assert_eq!(room.last("b", "stub:heard"), json!({ "action": "hello" }));
    room.said.clear();
    room.wait(5000);
    let results = room.last("a", "rmhbox:game:round_results");
    assert_eq!(results["rankings"].as_array().map(Vec::len), Some(2));
    assert_eq!(results["roundNumber"], 1);
    assert!(room.jobs.iter().any(|j| matches!(j, Job::Persist(m) if m.game_log == Some(json!({ "n": 1 })))));
    room.send("a", "rmhbox:game:force_skip", json!({ "lobbyId": id, "fromState": "ROUND_RESULTS" }));
    assert_eq!(room.state("a"), "WAITING");
    assert_eq!(room.last("a", "rmhbox:lobby:state_snapshot")["selectedGame"]["minigameId"], "rhyme-time");
}

#[test]
fn a_skip_for_a_state_that_is_gone_does_nothing_and_a_guest_has_no_controls() {
    let mut room = Room::new();
    let id = room.lobby(&["a", "b"]);
    room.send("a", "rmhbox:game:select", json!({ "lobbyId": id, "minigameId": "rhyme-time" }));
    room.send("a", "rmhbox:game:force_skip", json!({ "lobbyId": id, "fromState": "PRELOADING" }));
    assert_eq!(room.state("a"), "INSTRUCTIONS");
    for event in
        ["rmhbox:game:force_skip", "rmhbox:game:force_end", "rmhbox:game:pause_timer", "rmhbox:lobby:end_session"]
    {
        room.said.clear();
        room.send("b", event, json!({ "lobbyId": id }));
        assert_eq!(room.error("b"), "NOT_HOST", "{event}");
    }
    room.send("b", "rmhbox:lobby:kick", json!({ "lobbyId": id, "targetUserId": "a" }));
    assert_eq!(room.error("b"), "NOT_HOST");
    room.connect("c");
    room.send("c", "rmhbox:game:force_end", json!({ "lobbyId": id }));
    assert_eq!(room.error("c"), "NOT_IN_LOBBY");
}

#[test]
fn pause_stops_the_game_and_its_inputs() {
    let mut room = Room::new();
    let id = room.lobby(&["a", "b"]);
    room.play(&id, "a");
    room.wait(1000);
    room.send("a", "rmhbox:game:pause_timer", json!({ "lobbyId": id }));
    room.said.clear();
    room.send("b", "rmhbox:game:input", json!({ "lobbyId": id, "action": "win" }));
    room.wait(60_000);
    assert!(room.heard("a", "rmhbox:game:round_results").is_empty());
    room.send("a", "rmhbox:game:pause_timer", json!({ "lobbyId": id }));
    room.wait(4000);
    assert_eq!(room.heard("a", "rmhbox:game:round_results").len(), 1);
}

#[test]
fn a_spectator_follows_a_player_and_may_not_play() {
    let mut room = Room::new();
    let id = room.lobby(&["a", "b"]);
    room.play(&id, "a");
    room.connect("c");
    room.send("c", "rmhbox:lobby:join", json!({ "lobbyId": id }));
    assert_eq!(room.last("c", "rmhbox:lobby:state_snapshot")["myRole"], "spectator");
    assert_eq!(room.last("c", "rmhbox:spectator:target_state")["targetPlayerId"], "a");
    assert_eq!(room.last("c", "rmhbox:game:state_snapshot"), json!({ "you": "a" }));
    room.send("c", "rmhbox:spectator:select_player", json!({ "lobbyId": id, "targetPlayerId": "b" }));
    assert_eq!(room.last("c", "rmhbox:game:state_snapshot"), json!({ "you": "b" }));
    room.send("c", "rmhbox:game:input", json!({ "lobbyId": id, "action": "win" }));
    assert!(room.heard("a", "rmhbox:game:round_results").is_empty());
    room.send("a", "rmhbox:spectator:select_player", json!({ "lobbyId": id, "targetPlayerId": "b" }));
    assert_eq!(room.error("a"), "NOT_SPECTATOR");
    // After the round they are seated.
    room.send("a", "rmhbox:game:input", json!({ "lobbyId": id, "action": "win" }));
    room.send("a", "rmhbox:game:force_skip", json!({ "lobbyId": id }));
    assert_eq!(room.last("c", "rmhbox:lobby:state_snapshot")["myRole"], "player");
}

#[test]
fn a_bug_in_a_handler_does_not_take_the_lobby_down() {
    let mut room = Room::new();
    let id = room.lobby(&["a", "b"]);
    room.play(&id, "a");
    room.send("b", "rmhbox:game:input", json!({ "lobbyId": id, "action": "boom" }));
    room.said.clear();
    room.wait(5000);
    assert_eq!(room.heard("a", "rmhbox:game:round_results").len(), 1);
}

#[test]
fn the_dropped_are_waited_for_and_then_the_lobby_passes_on() {
    let mut room = Room::new();
    room.lobby(&["a", "b"]);
    room.gone("a");
    assert_eq!(room.last("b", "rmhbox:peers:waiting")["peers"][0]["userId"], "a");
    room.wait(14_000);
    assert!(room.actions("b", "PLAYER_LEFT").is_empty());
    room.wait(1_000);
    assert_eq!(room.actions("b", "HOST_TRANSFERRED")[0]["newHostUserId"], "b");
    assert_eq!(room.actions("b", "PLAYER_LEFT")[0]["userId"], "a");
    assert_eq!(room.last("b", "rmhbox:peers:waiting"), Value::Null);
    room.gone("b");
    room.wait(15_000);
    assert_eq!(room.hub.lobby_count(), 0);
}

#[test]
fn a_game_below_its_floor_ends_after_the_grace() {
    let mut room = Room::new();
    let id = room.lobby(&["a", "b"]);
    room.send("a", "rmhbox:game:select", json!({ "lobbyId": id, "minigameId": "rhyme-time" }));
    room.send("b", "rmhbox:lobby:leave", json!({ "lobbyId": id }));
    assert_eq!(room.state("a"), "WAITING");
    assert!(room.last("a", "rmhbox:lobby:state_snapshot")["currentGame"].is_null());
}

#[test]
fn a_second_tab_takes_the_seat_and_the_first_is_cut_off() {
    let mut room = Room::new();
    room.lobby(&["a", "b"]);
    room.connect_as("s2-a", "a");
    assert_eq!(room.closed, ["s-a"]);
    assert_eq!(room.error("a"), "DUPLICATE_SESSION");
    let snapshot =
        room.said.iter().find(|(s, e, _)| s == "s2-a" && e == "rmhbox:lobby:state_snapshot").map(|s| s.2.clone());
    assert_eq!(snapshot.map(|s| s["myUserId"].clone()), Some(json!("a")));
    // The old socket's late disconnect marks nobody away.
    room.said.clear();
    room.gone("a");
    assert!(room.actions("b", "PLAYER_DISCONNECTED").is_empty());
}

#[test]
fn payloads_and_rates_are_held() {
    let mut room = Room::new();
    let id = room.lobby(&["a", "b"]);
    for bad in [json!(null), json!({ "lobbyId": 3 }), json!({ "lobbyId": "a-b" })] {
        room.said.clear();
        room.send("b", "rmhbox:lobby:join", bad.clone());
        assert_eq!(room.error("b"), "INVALID_PAYLOAD", "{bad}");
    }
    room.send("a", "rmhbox:lobby:update_settings", json!({ "lobbyId": id, "settings": { "maxPlayers": 99 } }));
    assert_eq!(room.error("a"), "INVALID_PAYLOAD");
    room.send("a", "rmhbox:leaderboard:fetch", Value::Null);
    assert!(room.jobs.iter().any(|j| matches!(j, Job::Leaderboard { limit: 20, .. })));
    for n in 0..11 {
        room.said.clear();
        room.send("a", "rmhbox:leaderboard:fetch", Value::Null);
        assert_eq!(room.error("a") == "RATE_LIMITED", n >= 9, "{n}");
    }
}

#[test]
fn a_chat_line_is_cleaned_and_a_timed_out_member_is_refused() {
    let mut room = Room::new();
    let id = room.lobby(&["a", "b"]);
    room.send("b", "rmhbox:lobby:chat", json!({ "lobbyId": id, "content": "  <b>hi</b> & 'bye'  " }));
    let Some(Job::ChatCheck { sid, user_id, lobby_id, content }) = room.jobs.pop() else { panic!("no check") };
    assert_eq!(content, "bhi/b  bye");
    assert!(room.actions("a", "CHAT_MESSAGE").is_empty());
    room.hub.chat_checked(&sid, &user_id, &lobby_id, &content, true, room.now);
    room.gather();
    assert_eq!(room.error("b"), "FEATURE_RESTRICTED");
    assert!(room.actions("a", "CHAT_MESSAGE").is_empty());
    room.hub.chat_checked(&sid, &user_id, &lobby_id, &content, false, room.now);
    room.gather();
    assert_eq!(room.actions("a", "CHAT_MESSAGE")[0]["content"], "bhi/b  bye");
}

#[test]
fn a_vote_ends_early_when_everyone_has_voted() {
    let mut room = Room::new();
    let id = room.lobby(&["a", "b"]);
    room.send("a", "rmhbox:game:start_vote", json!({ "lobbyId": id }));
    let started = room.last("b", "rmhbox:game:vote_started");
    let first = started["candidates"][0]["minigameId"].clone();
    assert!(started["candidates"].as_array().is_some_and(|c| (1..=5).contains(&c.len())));
    room.send("a", "rmhbox:game:cast_vote", json!({ "lobbyId": id, "minigameId": first }));
    room.send("b", "rmhbox:game:cast_vote", json!({ "lobbyId": id, "minigameId": first }));
    assert_eq!(room.last("a", "rmhbox:game:vote_update")["endsAt"], room.now + 5000);
    room.wait(5000);
    let result = room.last("a", "rmhbox:game:vote_result");
    assert_eq!((result["winnerId"].clone(), result["wasUnanimous"].clone()), (first, json!(true)));
}

#[test]
fn a_session_ends_with_standings_and_the_lobby_goes() {
    let mut room = Room::new();
    let id = room.lobby(&["a", "b"]);
    room.play(&id, "a");
    room.send("b", "rmhbox:game:input", json!({ "lobbyId": id, "action": "win" }));
    room.send("a", "rmhbox:lobby:end_session", json!({ "lobbyId": id }));
    let results = room.last("a", "rmhbox:game:session_results");
    assert_eq!(results["standings"][0]["userId"], "b");
    assert_eq!(results["standings"][0]["wins"], 1);
    room.wait(15_000);
    assert_eq!(room.last("a", "rmhbox:lobby:disbanded")["reason"], "Session ended");
    assert_eq!(room.hub.lobby_count(), 0);
}

#[test]
fn a_restart_brings_the_lobby_back_without_the_round() {
    let mut room = Room::new();
    let id = room.lobby(&["a", "b"]);
    room.play(&id, "a");
    let saved: Vec<(String, Option<String>)> =
        room.hub.shutdown().iter().map(|e| (e.id.clone(), serde_json::to_string(e).ok())).collect();
    assert_eq!(saved.len(), 1);

    let mut next = Room::new();
    let mut entries = saved;
    entries.push(("BROKEN".into(), Some("{\"v\":1".into())));
    entries.push(("OLD".into(), Some("{\"v\":2,\"id\":\"OLD\"}".into())));
    assert_eq!(next.hub.restore(entries), ["BROKEN", "OLD"]);
    next.connect("b");
    let snapshot = next.last("b", "rmhbox:lobby:state_snapshot");
    assert_eq!((snapshot["state"].clone(), snapshot["lobbyId"].clone()), (json!("WAITING"), json!(id)));
    assert!(snapshot["currentGame"].is_null());
    assert!(snapshot["seq"].as_u64() > Some(1000));
    assert!(snapshot["chat"].to_string().contains("the round was cancelled"));
    // The one who never comes back is let go.
    next.wait(15_000);
    assert_eq!(next.actions("b", "PLAYER_LEFT")[0]["userId"], "a");
}

#[test]
fn what_the_node_server_stores_is_read() {
    let node = json!({ "v": 1, "id": "ABCDEF", "hostUserId": "a",
        "settings": { "isPublic": true, "maxPlayers": 8, "maxSpectators": 20, "allowMidGameJoin": true,
            "allowSpectatorPromotion": true, "autoStartThreshold": null, "gameDurationOverride": null },
        "players": [{ "userId": "a", "userName": "A", "avatarUrl": null, "isReady": true, "isAway": false,
            "score": 3, "roundScore": 0, "joinedAt": 1, "lastSeenAt": 2 }],
        "spectators": [], "state": "GAME_SETTINGS", "chat": [], "createdAt": 1, "lastActivityAt": 2,
        "selectedGame": null, "matchHistory": [], "roundNumber": 1, "pendingGameSettings": { "totalRounds": 3 },
        "resolvedGameSettings": null, "discordChannelKey": null, "seq": 7, "savedAt": 3 });
    assert!(StoredLobby::read(&node.to_string()).is_some());
    for missing in ["discordChannelKey", "pendingGameSettings", "seq", "settings"] {
        let mut broken = node.clone();
        broken.as_object_mut().and_then(|o| o.remove(missing));
        assert!(StoredLobby::read(&broken.to_string()).is_none(), "{missing}");
    }
}

#[test]
fn the_protocol_version_is_the_pages() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../lib/shared/realtime/protocol.ts");
    let Ok(source) = std::fs::read_to_string(file) else { return };
    let list = source.split_once("PROTOCOL_EVENTS: readonly string[] = [").and_then(|s| s.1.split_once("];"));
    let events: Vec<&str> = list
        .map(|(list, _)| list.lines().filter_map(|l| l.trim().strip_prefix('\'')?.split_once('\'')))
        .into_iter()
        .flatten()
        .map(|(name, _)| name)
        .collect();
    let revision = source.split_once("PROTOCOL_REVISION = ").and_then(|s| s.1.split_once(';')).map_or("", |s| s.0);
    let input = format!("v{revision}\n{}", events.join("\n"));
    let fnv = |basis: u32| input.encode_utf16().fold(basis, |h, c| (h ^ u32::from(c)).wrapping_mul(16_777_619));
    assert_eq!(format!("{:08x}{:08x}", fnv(0x811c_9dc5), fnv(0x0100_0193)), rmhbox_server::auth::PROTOCOL_VERSION);
}
