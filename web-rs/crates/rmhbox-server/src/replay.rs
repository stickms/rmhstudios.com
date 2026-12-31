//! Plays a recorded game (`traces/drive.ts` recorded it from the TypeScript handler) on the Rust one, and holds what it
//! says to what the TypeScript said.

use std::path::Path;

use rmhbox_rules::types::{LobbySettings, SettingValues};
use serde::Deserialize;
use serde_json::Value;

use crate::game::{Env, Host, Member, Out, To};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Config {
    game: String,
    seed: i32,
    start: u64,
    players: Vec<String>,
    host: String,
    settings: SettingValues,
    #[serde(default)]
    prior_games: u32,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
enum Step {
    #[serde(rename_all = "camelCase")]
    Input {
        at: u64,
        user: String,
        action: String,
        data: Value,
    },
    Vote {
        at: u64,
        user: String,
        data: Value,
    },
    Skip {
        at: u64,
    },
    Pause {
        at: u64,
    },
    Resume {
        at: u64,
    },
    Disconnect {
        at: u64,
        user: String,
    },
    Reconnect {
        at: u64,
        user: String,
    },
    Join {
        at: u64,
        user: String,
    },
    ForceEnd {
        at: u64,
    },
    /// The answer to the oldest request not yet answered.
    Answer {
        at: u64,
        data: Value,
    },
    Wait {
        at: u64,
    },
    /// The state one member (null: a spectator) would be sent now.
    State {
        at: u64,
        user: Option<String>,
    },
    Results {
        at: u64,
    },
}

impl Step {
    fn at(&self) -> u64 {
        match self {
            Step::Input { at, .. }
            | Step::Vote { at, .. }
            | Step::Skip { at }
            | Step::Pause { at }
            | Step::Resume { at }
            | Step::Disconnect { at, .. }
            | Step::Reconnect { at, .. }
            | Step::Join { at, .. }
            | Step::ForceEnd { at }
            | Step::Answer { at, .. }
            | Step::Wait { at }
            | Step::State { at, .. }
            | Step::Results { at } => *at,
        }
    }
}

/// Numbers as `JSON.stringify` would write them, absent and null kept apart, keys in no order.
fn plain(value: &Value) -> Value {
    match value {
        Value::Number(n) => match n.as_f64() {
            Some(f) if f.fract() == 0.0 && f.abs() < 9e15 => Value::from(f as i64),
            _ => value.clone(),
        },
        Value::Array(items) => items.iter().map(plain).collect(),
        Value::Object(map) => Value::Object(map.iter().map(|(k, v)| (k.clone(), plain(v))).collect()),
        _ => value.clone(),
    }
}

fn said(at: u64, out: Vec<Out>, into: &mut Vec<Value>, requests: &mut Vec<crate::game::Tag>) -> bool {
    let mut finished = false;
    for out in out {
        match out {
            Out::Send { to, event, data } => {
                let to = match to {
                    To::Lobby => "lobby".to_owned(),
                    To::Players => "players".to_owned(),
                    To::Spectators => "spectators".to_owned(),
                    To::Player(id) => format!("player:{id}"),
                    To::Followers(id) => format!("followers:{id}"),
                };
                into.push(serde_json::json!({ "at": at, "to": to, "event": event, "data": data }));
            }
            Out::Action { kind, payload } => {
                into.push(serde_json::json!({ "at": at, "action": kind, "payload": payload }));
            }
            Out::Request { tag, request } => {
                requests.push(tag);
                into.push(serde_json::json!({ "at": at, "request": format!("{request:?}").split(' ').next() }));
            }
            Out::Finish => {
                into.push(serde_json::json!({ "at": at, "finish": true }));
                finished = true;
            }
        }
    }
    finished
}

/// A trace file's lines: the config, then for each step `{"step":…,"said":[…]}`; the first step is the start. Panics
/// with the first difference. Returns the number of steps and of things said.
#[allow(clippy::unwrap_used, clippy::panic)]
pub fn replay(trace: &str, data: &Path) -> (usize, usize) {
    #[derive(Deserialize)]
    struct Line {
        step: Option<Step>,
        said: Vec<Value>,
    }
    let mut lines = trace.lines().filter(|line| !line.is_empty()).peekable();
    let (mut steps, mut compared, mut games) = (0, 0, 0);
    while let Some(first) = lines.next() {
        games += 1;
        let config: Config = serde_json::from_str(first).unwrap();
        let env = Env {
            lobby_id: "TRACE1".into(),
            players: config
                .players
                .iter()
                .map(|id| Member {
                    user_id: id.clone(),
                    user_name: id.to_uppercase(),
                    avatar_url: None,
                    is_connected: true,
                })
                .collect(),
            host_id: config.host,
            game_settings: config.settings,
            lobby_settings: LobbySettings {
                is_public: false,
                max_players: 8,
                max_spectators: 20,
                allow_mid_game_join: true,
                allow_spectator_promotion: true,
                auto_start_threshold: None,
                game_duration_override: None,
            },
            prior_games: config.prior_games,
        };
        let mut env = env;
        let game = crate::games::create(&config.game, data).unwrap_or_else(|| panic!("no game {}", config.game));
        let mut host = Host::new(game, config.seed, config.start);
        let mut requests = Vec::new();
        let mut number = 0;
        while let Some(line) = lines.peek() {
            if !line.starts_with("{\"step\"") {
                break;
            }
            let line: Line = serde_json::from_str(lines.next().unwrap()).unwrap();
            let mut heard = Vec::new();
            match &line.step {
                None => {
                    let out = host.start(&env);
                    said(host.now, out, &mut heard, &mut requests);
                }
                Some(step) => {
                    let mut out = Vec::new();
                    while host.step(&env, step.at(), &mut out) {
                        said(host.now, std::mem::take(&mut out), &mut heard, &mut requests);
                    }
                    host.now = host.now.max(step.at());
                    let out = match step {
                        Step::Input { user, action, data, .. } => {
                            host.with(&env, |g, cx| g.input(user, action, data, cx)).1
                        }
                        Step::Vote { user, data, .. } => host.with(&env, |g, cx| g.audience_vote(user, data, cx)).1,
                        Step::Skip { .. } => host.with(&env, |g, cx| g.host_skip(cx)).1,
                        Step::Pause { .. } => host.pause(&env),
                        Step::Resume { .. } => host.resume(&env),
                        Step::Disconnect { user, .. } => {
                            env.players.iter_mut().filter(|p| p.user_id == *user).for_each(|p| p.is_connected = false);
                            host.with(&env, |g, cx| g.player_disconnect(user, cx)).1
                        }
                        Step::Reconnect { user, .. } => {
                            env.players.iter_mut().filter(|p| p.user_id == *user).for_each(|p| p.is_connected = true);
                            host.with(&env, |g, cx| g.player_reconnect(user, cx)).1
                        }
                        Step::Join { user, .. } => {
                            env.players.push(Member {
                                user_id: user.clone(),
                                user_name: user.to_uppercase(),
                                avatar_url: None,
                                is_connected: true,
                            });
                            host.with(&env, |g, cx| g.player_join(user, cx)).1
                        }
                        Step::ForceEnd { .. } => host.with(&env, |g, cx| g.force_end("host", cx)).1,
                        Step::Answer { data, .. } => {
                            let tag = requests.remove(0);
                            host.with(&env, |g, cx| g.answered(tag, data.clone(), cx)).1
                        }
                        Step::Wait { .. } => Vec::new(),
                        Step::State { user, .. } => {
                            let (state, mut out) = host.with(&env, |g, cx| match user {
                                Some(user) => g.state_for_player(user, cx),
                                None => g.state_for_spectator(cx),
                            });
                            out.push(Out::Send { to: To::Lobby, event: "state".into(), data: state });
                            out
                        }
                        Step::Results { .. } => {
                            let (results, mut out) = host.with(&env, |g, cx| g.results(cx));
                            let data = serde_json::to_value(results).unwrap();
                            out.push(Out::Send { to: To::Lobby, event: "results".into(), data });
                            out
                        }
                    };
                    said(host.now, out, &mut heard, &mut requests);
                }
            }
            let expected: Vec<Value> = line.said.iter().map(plain).collect();
            let heard: Vec<Value> = heard.iter().map(plain).collect();
            for i in 0..expected.len().max(heard.len()) {
                assert!(
                    expected.get(i) == heard.get(i),
                    "{} game {games}, step {number}, message {i}\nTypeScript: {}\nRust:       {}",
                    config.game,
                    expected.get(i).map_or("nothing".into(), Value::to_string),
                    heard.get(i).map_or("nothing".into(), Value::to_string),
                );
            }
            compared += heard.len();
            steps += 1;
            number += 1;
        }
    }
    (steps, compared)
}
