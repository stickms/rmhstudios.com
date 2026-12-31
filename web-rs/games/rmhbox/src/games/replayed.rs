//! For the games' tests: hands a screen everything a recorded game (`crates/rmhbox-server/tests/traces`) said to one
//! member, drawing after each message, and returns what was drawn and the last results' `gameLog`.

use kit::json::{self, Raw};
use kit::{Cx, use_t};
use rmhbox_rules::types::LobbyView;
use serde_json::Value;

use crate::game::{Heard, Out, Screen, Seen};

pub fn replay<S: Screen>(
    trace: &str,
    spectator: bool,
    mut each: impl FnMut(&mut S, &Seen, &mut Out),
) -> (String, String) {
    let t = use_t("c-rmhbox");
    let (mut state, mut drawn, mut history) = (S::default(), String::new(), String::new());
    let mut lobby: Option<LobbyView<Raw>> = None;
    let mut me = String::new();
    for line in trace.lines() {
        let line: Value = serde_json::from_str(line).unwrap();
        if let Some(players) = line.get("players") {
            me = if spectator { "watcher".into() } else { players[0].as_str().unwrap().to_owned() };
            let seats: Vec<Value> = players
                .as_array()
                .unwrap()
                .iter()
                .enumerate()
                .map(|(i, id)| {
                    serde_json::json!({ "userId": id, "userName": id.as_str().unwrap().to_uppercase(), "avatarUrl": null,
                        "isConnected": true, "isReady": true, "isAway": false, "score": 0, "roundScore": 0,
                        "isHost": i == 0 })
                })
                .collect();
            let view = serde_json::json!({ "lobbyId": "TRACE1", "hostUserId": players[0], "state": "PLAYING",
                "settings": { "isPublic": false, "maxPlayers": 8, "maxSpectators": 20, "allowMidGameJoin": true,
                    "allowSpectatorPromotion": true, "autoStartThreshold": null, "gameDurationOverride": null },
                "players": seats, "spectators": [], "currentGame": null, "selectedGame": null, "roundNumber": 1,
                "chat": [], "myRole": if spectator { "spectator" } else { "player" }, "myUserId": me, "seq": 0,
                "matchHistory": [] });
            lobby = json::read(&view.to_string());
            state = S::default();
            continue;
        }
        let seen = Seen { me: &me, lobby: lobby.as_ref().unwrap(), t: &t, timer: Some((9, 30)) };
        for said in line["said"].as_array().unwrap() {
            let mut cx = Cx::new(0.0, 0.0, 1);
            let mut score = None;
            let mut out = Out { cx: &mut cx, lobby_id: "TRACE1", score: &mut score, volume: 1.0 };
            let data = said.get("data");
            if let Some(kind) = said.get("action") {
                let data = serde_json::json!({ "type": kind, "payload": said["payload"] }).to_string();
                state.hear(Heard::Action(&data), &seen, &mut out);
            } else if let (Some(to), Some(data)) = (said["to"].as_str(), data) {
                let mine = to == "lobby" || to == format!("player:{me}") || (spectator && to == "spectators");
                let data = data.to_string();
                match said["event"].as_str() {
                    Some("rmhbox:game:action") if mine => state.hear(Heard::Action(&data), &seen, &mut out),
                    Some("state") => state.hear(Heard::Snapshot(&data), &seen, &mut out),
                    Some("results") => {
                        let log = said["data"]["gameSpecificData"]["gameLog"].to_string();
                        history = S::history(&Raw(log), &seen).into_string();
                    }
                    _ => continue,
                }
            } else {
                continue;
            }
            each(&mut state, &seen, &mut out);
            drawn.push_str(&state.view(&seen).into_string());
        }
    }
    (drawn, history)
}
