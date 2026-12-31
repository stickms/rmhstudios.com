//! The listen server and its clock, against the TypeScript's with the same made-up match in both (`compare/listen.ts`).

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::{b64, bytes, compare};
use serde_json::{Value, json};
use tf2_net::control::{Command, PlayerInfo, Round, Summary};
use tf2_net::listen::{Beats, Failure, Hosting, Listen, Match, Out, Setup};
use tf2_net::session::{Ask, Packet, To};

/// `Game` of the comparison.
struct Game {
    at: i64,
    map: String,
    ids: Vec<i32>,
    out: Vec<Packet>,
    /// Outlives the match, which is dropped when it breaks.
    said: Rc<RefCell<Vec<Value>>>,
    broken: Option<String>,
}

impl Match for Game {
    fn add_player(&mut self, id: i32, info: &PlayerInfo) {
        self.said.borrow_mut().push(json!(["add", id, info.name, info.spectate]));
        if !self.ids.contains(&id) {
            self.ids.push(id);
        }
    }
    fn remove_player(&mut self, id: i32) {
        self.said.borrow_mut().push(json!(["remove", id]));
        self.ids.retain(|had| *had != id);
    }
    fn on_input(&mut self, id: i32, packet: &[u8]) {
        self.said.borrow_mut().push(json!(["input", id, b64(packet)]));
    }
    fn on_command(&mut self, id: i32, command: &Command) {
        let kind = match command {
            Command::Team(_) => "team",
            Command::Class(_) => "class",
            Command::Chat { .. } => "chat",
            Command::Voice { .. } => "voice",
            Command::Extra(_) => "extra",
            Command::Loadout { .. } => "loadout",
        };
        self.said.borrow_mut().push(json!(["command", id, kind]));
        if matches!(command, Command::Extra(extra) if extra.command == "boom") {
            self.broken = Some("boom".into());
        }
    }
    fn resync_player(&mut self, id: i32) {
        self.said.borrow_mut().push(json!(["resync", id]));
    }
    fn change_level(&mut self, map: &str) {
        self.map = map.into();
    }
    fn tick_count(&self) -> f64 {
        self.at as f64
    }
    fn tick(&mut self) {
        self.at += 1;
        let at = self.at;
        let data = |n: i32| vec![n as u8, at as u8, (at >> 8) as u8];
        if at % 2 == 0 {
            let to = self.ids.iter().map(|&id| Packet { to: To::Player(id), reliable: false, data: data(id) });
            self.out.extend(to);
        }
        if at % 5 == 0 {
            self.out.push(Packet { to: To::All, reliable: true, data: data(0) });
        }
    }
    fn take_packets(&mut self) -> Vec<Packet> {
        std::mem::take(&mut self.out)
    }
    fn summary(&mut self) -> Summary {
        Summary {
            map: self.map.clone(),
            tick: self.at as f64,
            round: Some(Round { state: format!("round {}", self.at / 90), time_left: None }),
            ..Default::default()
        }
    }
    fn failure(&mut self) -> Option<String> {
        self.broken.take()
    }
}

fn play(steps: &[Value]) -> Value {
    let mut listen: Listen<Game> = Listen::default();
    let mut got = Vec::new();
    let mut out = Vec::new();
    let said = Rc::new(RefCell::new(Vec::new()));
    for step in steps {
        let now = step[0].as_f64().unwrap();
        let word = |at: usize| step[at].as_str().unwrap();
        let id = |at: usize| step[at].as_i64().unwrap() as i32;
        let command = |at: usize| {
            let of: Value = serde_json::from_str(word(at)).unwrap();
            Command::read(&of).unwrap()
        };
        match word(1) {
            "start" => {
                let how = &step[2];
                let setup = Setup {
                    match_id: how["opts"]["matchId"].as_str().unwrap().into(),
                    map: how["opts"]["map"].as_str().unwrap().into(),
                    mode: how["opts"]["mode"].as_str().unwrap().into(),
                    name: how["opts"]["name"].as_str().unwrap().into(),
                    max_players: how["opts"]["maxPlayers"].as_i64().unwrap() as i32,
                };
                let beats = &how["beats"];
                let hosting = Hosting {
                    peers: beats.is_object().then(|| Beats {
                        upkeep_ms: beats["upkeepMs"].as_f64().unwrap(),
                        checkpoint_ms: beats["checkpointMs"].as_f64().unwrap(),
                    }),
                    restored: how["restored"] == true,
                    local_player: how["local"].as_i64().map(|id| id as i32),
                };
                let me = PlayerInfo { name: "Ada".into(), ..Default::default() };
                listen.start(setup, hosting, me, now, &mut out);
            }
            "loaded" => {
                let game = step[2].as_i64().map(|at| Game {
                    at,
                    map: "ctf_2fort".into(),
                    ids: Vec::new(),
                    out: Vec::new(),
                    said: said.clone(),
                    broken: None,
                });
                listen.loaded(game.ok_or_else(|| "no such map".into()), now, &mut out);
            }
            "level" => listen.level_changed(),
            "written" => listen.written_down(step[2].as_f64().map(|tick| (vec![0; 3], tick)), &mut out),
            "wake" => listen.wake(now, &mut out),
            "input" => listen.input(&bytes(&step[2]), &mut out),
            "command" => listen.command(command(2), &mut out),
            "pause" => listen.pause(step[2] == true, now),
            "changelevel" => listen.change_level(word(2), &mut out),
            "checkpoint" => listen.write_down(&mut out),
            "timescale" => listen.set_timescale(step[2].as_f64().unwrap_or(f64::NAN)),
            "peer-add" => {
                let info = PlayerInfo { name: word(3).into(), user_id: None, spectate: id(2) == 2 };
                listen.peer(Ask::Add(id(2), info), &mut out);
            }
            "peer-remove" => listen.peer(Ask::Remove(id(2)), &mut out),
            "peer-input" => listen.peer(Ask::Input(id(2), bytes(&step[3])), &mut out),
            "peer-command" => listen.peer(Ask::Command(id(2), command(3)), &mut out),
            "peer-resync" => listen.peer(Ask::Resync(id(2)), &mut out),
            "stop" => listen.stop(),
            other => panic!("{other}"),
        }
        got.append(&mut said.borrow_mut());
        for one in out.drain(..) {
            got.push(match one {
                Out::Load(_) => continue,
                Out::WriteDown => json!(["write"]),
                Out::Joined(info) => json!(["joined", serde_json::from_str::<Value>(&info.json()).unwrap()]),
                Out::Snapshot(data) => json!(["snapshot", b64(&data)]),
                Out::Events(data) => json!(["events", b64(&data)]),
                Out::Summary(s) => json!(["summary", s.map, s.tick]),
                Out::Peers { tick, packets } => {
                    let packet = |p: &Packet| {
                        let to = if let To::Player(id) = p.to { id } else { 0 };
                        json!([to, p.reliable, b64(&p.data)])
                    };
                    json!(["peers", tick, packets.iter().map(packet).collect::<Vec<_>>()])
                }
                Out::Upkeep => json!(["upkeep"]),
                Out::Checkpoint { tick, .. } => json!(["checkpoint", tick]),
                Out::Closed(why, text) => {
                    let why = if why == Failure::Map { "map-failed" } else { "server-error" };
                    json!(["closed", why, text])
                }
            });
        }
        got.push(json!(["next", listen.wake_at()]));
    }
    got.into()
}

#[test]
fn listen() {
    compare("listen", |ask| play(ask.as_array().unwrap()));
}
