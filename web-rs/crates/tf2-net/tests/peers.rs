//! Hosts and members of matches between peers, against the TypeScript's controllers (`compare/peers.ts`): each is told
//! what theirs were told, when they were, and has to do and say the same in the same order.

mod common;

use common::{b64, bytes, compare, shown};
use serde_json::{Value, json};
use source_sim::net::clock::ClockEstimate;
use tf2_net::control::{Chat, Command, HeldSeat, PeerRow, PlayerInfo, PlayerSummary, Round, Summary};
use tf2_net::direct::{Act, Event};
use tf2_net::host::{self, Host, Net};
use tf2_net::join::{self, Joining};
use tf2_net::link::{Channel, Stats};
use tf2_net::session::{Ask, Packet, To};
use tf2_net::signal::{Candidate, Hosted, Room, event};

fn parsed(json: &str) -> Value {
    serde_json::from_str(json).unwrap()
}

fn channel(of: &Value) -> Channel {
    if of == 1 { Channel::Reliable } else { Channel::Unreliable }
}

fn on_channel(of: Channel) -> u8 {
    u8::from(of == Channel::Reliable)
}

fn candidate(c: &Candidate) -> Value {
    let mut out = json!({ "candidate": c.candidate });
    if let Some(mid) = &c.sdp_mid {
        out["sdpMid"] = json!(mid);
    }
    if let Some(line) = c.sdp_line {
        out["sdpMLineIndex"] = json!(line);
    }
    if let Some(fragment) = &c.username_fragment {
        out["usernameFragment"] = json!(fragment);
    }
    out
}

fn net(out: &mut Vec<Value>, net: Net) {
    match net {
        Net::Hub(emit) => out.push(json!(["hub", emit.event, parsed(&emit.data), emit.kept])),
        Net::Relay { packet, reliable } => out.push(json!(["relay", reliable, shown(&packet)])),
        Net::Direct(conn, act) => {
            let one = match act {
                Act::Dial { servers, offer } => {
                    let servers: Vec<Value> = servers
                        .iter()
                        .map(|s| {
                            let mut one = json!({ "urls": s.urls });
                            if let (Some(user), Some(credential)) = (&s.username, &s.credential) {
                                one["username"] = json!(user);
                                one["credential"] = json!(credential);
                            }
                            one
                        })
                        .collect();
                    out.push(json!(["dial", conn, servers]));
                    if !offer {
                        return;
                    }
                    json!(["offer", conn])
                }
                Act::Remote(kind, sdp) => json!(["remote", conn, kind.word(), sdp]),
                Act::Candidate(c) => json!(["candidate", conn, candidate(&c)]),
                Act::Answer => json!(["answer", conn]),
                Act::AskKind => json!(["ask kind", conn]),
                Act::Send(channel, data) => json!(["send", conn, on_channel(channel), shown(&data)]),
                Act::CloseChannels => json!(["close channels", conn]),
                Act::Close => json!(["close", conn]),
            };
            out.push(one);
        }
    }
}

fn conn_event(step: &[Value]) -> Event {
    let word = |at: usize| step[at].as_str().map(str::to_owned);
    match step[3].as_str().unwrap() {
        "described" => Event::Described(word(4).unwrap()),
        "failed" => Event::Failed,
        "gathered" => Event::Gathered((!step[4].is_null()).then(|| {
            let c = &step[4];
            Candidate {
                candidate: c["candidate"].as_str().unwrap().into(),
                sdp_mid: Some(c["sdpMid"].as_str().map(str::to_owned)),
                sdp_line: Some(c["sdpMLineIndex"].as_i64().map(|n| n as i32)),
                username_fragment: Some(c["usernameFragment"].as_str().map(str::to_owned)),
            }
        })),
        "remote" => Event::RemoteSet,
        "opened" => Event::Opened(channel(&step[4])),
        "kind" => Event::Kind { relayed: step[4] == true },
        "message" => Event::Message(channel(&step[4]), bytes(&step[5])),
        "buffered" => Event::Buffered(channel(&step[4]), step[5].as_u64().unwrap() as usize),
        "drained" => Event::Drained,
        "closed" => Event::Closed(channel(&step[4])),
        other => panic!("{other}"),
    }
}

fn stats(s: &Stats) -> Value {
    json!([
        s.rtt_ms,
        s.jitter_ms,
        s.loss,
        s.sent_bytes,
        s.received_bytes,
        s.sent_packets,
        s.received_packets,
        s.dropped,
        s.oversize,
        s.largest_unreliable,
        s.reliable_waiting,
        s.traffic_loss,
        s.traffic_choke,
        s.traffic_jitter_ms,
        s.traffic_received,
        s.choked,
    ])
}

fn chat(line: &Chat) -> Value {
    json!(["chat", parsed(&line.json())])
}

fn info(of: &PlayerInfo) -> Value {
    let mut out = json!({ "name": of.name, "userId": of.user_id });
    if of.spectate {
        out["spectate"] = json!(true);
    }
    out
}

fn ask(of: Ask) -> Value {
    match of {
        Ask::Add(id, who) => json!(["match", "add", id, info(&who)]),
        Ask::Remove(id) => json!(["match", "remove", id, null]),
        Ask::Input(id, packet) => json!(["match", "input", id, shown(&packet)]),
        Ask::Command(id, command) => json!(["match", "command", id, parsed(&command.json())]),
        Ask::Resync(id) => json!(["match", "resync", id, null]),
    }
}

fn summary(text: &str) -> Summary {
    let of = parsed(text);
    let int = |v: &Value| v.as_i64().unwrap() as i32;
    let word = |v: &Value| v.as_str().unwrap().to_owned();
    Summary {
        map: word(&of["map"]),
        mode: word(&of["mode"]),
        tick: of["tick"].as_f64().unwrap(),
        players: of["players"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| PlayerSummary {
                id: int(&p["id"]),
                entity: p.get("entity").map(int),
                name: word(&p["name"]),
                team: int(&p["team"]),
                class: int(&p["cls"]),
                score: p["score"].as_f64().unwrap(),
                bot: p["bot"] == true,
            })
            .collect(),
        scores: [of["teamScores"][0].as_f64().unwrap(), of["teamScores"][1].as_f64().unwrap()],
        round: (!of["round"].is_null())
            .then(|| Round { state: word(&of["round"]["state"]), time_left: of["round"]["timeLeft"].as_f64() }),
    }
}

fn play_host(options: &Value, wall: f64, steps: &[Value]) -> Vec<Value> {
    let r = &options["room"];
    let room = Room {
        game: None,
        map: r["map"].as_str().unwrap().into(),
        mode: r["mode"].as_str().map(str::to_owned),
        max_players: r["maxPlayers"].as_i64().unwrap() as i32,
        bot_count: r["botCount"].as_i64().unwrap() as i32,
        bot_difficulty: r["botDifficulty"].as_str().unwrap().into(),
        name: r["name"].as_str().unwrap().into(),
        private: r["private"].as_bool(),
        instant_respawn: None,
    };
    let local = options["local"].as_i64().unwrap() as i32;
    let mut host = Host::new(room, host::Options { local_player: local, servers: None, wall_ms: wall });
    let mut out = Vec::new();
    let mut got = Vec::new();
    for step in steps {
        let step = step.as_array().unwrap();
        let now = step[0].as_f64().unwrap();
        while let Some(at) = host.wake_at().filter(|at| *at <= now) {
            host.wake(at, &mut out);
        }
        let word = |at: usize| step[at].as_str().unwrap();
        let id = |at: usize| step[at].as_i64().unwrap() as i32;
        let mut look = false;
        match word(1) {
            "start" => host.start(&mut out),
            "promoted" => host.start_promoted(Hosted::read(&parsed(word(2))).unwrap(), now, &mut out),
            "restored" => {
                let seat = |s: &Value| HeldSeat {
                    player_id: s["playerId"].as_i64().unwrap() as i32,
                    user_id: s["userId"].as_str().map(str::to_owned),
                    name: s["name"].as_str().unwrap().into(),
                };
                host.seats_restored(parsed(word(2)).as_array().unwrap().iter().map(seat).collect(), now, &mut out);
            }
            "hub" => host.on_hub(word(2), &parsed(word(3)), now, &mut out),
            "connected" => host.hub_connected(&mut out),
            "relay" => host.on_relay(&bytes(&step[2]), now, &mut out),
            "conn" => host.on_event(step[2].as_u64().unwrap() as u32, conn_event(step), now, &mut out),
            "upkeep" => host.upkeep(now, &mut out),
            "deliver" => {
                let packet = |p: &Value| Packet {
                    to: if p[0] == 0 { To::All } else { To::Player(p[0].as_i64().unwrap() as i32) },
                    reliable: p[1] == true,
                    data: bytes(&p[2]),
                };
                let packets: Vec<Packet> = step[3].as_array().unwrap().iter().map(packet).collect();
                host.deliver(step[2].as_f64().unwrap(), &packets, now, &mut out);
            }
            "summary" => host.on_summary(summary(word(2)), now, &mut out),
            "checkpoint" => host.on_checkpoint(&bytes(&step[2]), now, &mut out),
            "chat" => {
                if !host.chat(word(2), step[3] == true, now, &mut out) {
                    let command = Command::Chat { text: word(2).into(), team_only: step[3] == true };
                    out.push(host::Out::Match(Ask::Command(local, command)));
                }
            }
            "say" => host.server_say(word(2), now, &mut out),
            "kick" => host.kick(id(2), now, &mut out),
            "transfer" => host.transfer(id(2), now, &mut out),
            "stop" => host.stop(now, &mut out),
            "look" => look = true,
            "end" => {}
            other => panic!("{other}"),
        }
        for one in out.drain(..) {
            match one {
                host::Out::Net(one) => net(&mut got, one),
                host::Out::Match(one) => got.push(ask(one)),
                host::Out::Checkpoint => got.push(json!(["checkpoint"])),
                host::Out::Hosted(h) => got.push(json!(["hosted", h.code, h.host_name])),
                host::Out::Chat(line) => got.push(chat(&line)),
                host::Out::Seats => got.push(json!(["seats"])),
                host::Out::Refused(code) => got.push(json!(["refused", code])),
                host::Out::Transferred(ok) => got.push(json!(["transferred", ok])),
            }
        }
        if look {
            let seats: Vec<Value> = host
                .seats()
                .iter()
                .map(|s| {
                    json!([
                        s.player_id,
                        s.user_id,
                        s.name,
                        s.peer_id,
                        s.path.map(|p| p.word()),
                        s.in_match,
                        s.dropped_at,
                        s.ping_ms,
                        s.loss,
                        s.can_host
                    ])
                })
                .collect();
            let rows: Vec<Value> = host.rows().iter().map(|r| json!([r.entity, r.ping_ms, r.loss])).collect();
            let links: Vec<Value> = host.link_stats().iter().map(|(id, r, s)| json!([id, r, stats(s)])).collect();
            got.push(json!(["look", seats, host.successor(), rows, links]));
        }
    }
    got
}

fn row(r: &PeerRow) -> Value {
    json!([r.entity, r.path.word(), r.ping_ms, r.loss])
}

fn play_member(options: &Value, steps: &[Value]) -> Vec<Value> {
    let options = (
        options["code"].as_str().unwrap(),
        join::Options {
            game: Some("tf2"),
            spectate: options["spectate"] == true,
            can_host: options["canHost"] == true,
            password: options["password"].as_str().map(str::to_owned),
            servers: None,
        },
    );
    let mut member = Joining::new(options.0, options.1);
    let mut out = Vec::new();
    let mut got = Vec::new();
    for step in steps {
        let step = step.as_array().unwrap();
        let now = step[0].as_f64().unwrap();
        let mut at = now;
        while let Some(due) = member.wake_at().filter(|at| *at <= now) {
            at = due;
            member.wake(at, &mut out);
            say(&mut got, &mut out, at);
        }
        let _ = at;
        let word = |at: usize| step[at].as_str().unwrap();
        let mut look = false;
        match word(1) {
            "start" => member.start(now, &mut out),
            "hub" => member.on_hub(word(2), &parsed(word(3)), now, &mut out),
            "connected" => member.hub_connected(&mut out),
            "relay" => member.on_relay(&bytes(&step[2]), now, &mut out),
            "conn" => member.on_event(step[2].as_u64().unwrap() as u32, conn_event(step), now, &mut out),
            "input" => member.send_input(&bytes(&step[2]), now, &mut out),
            "command" => {
                // Our own commands are not checked before they leave. The host does that.
                let of = parsed(word(2));
                match Command::read(&of) {
                    Some(command) => member.command(command, now, &mut out),
                    None => got.push(json!(["not a command"])),
                }
            }
            "stop" => member.stop(now, &mut out),
            "look" => look = true,
            "end" => {}
            other => panic!("{other}"),
        }
        say(&mut got, &mut out, now);
        if look {
            got.push(json!([
                "look",
                member.path().map(|p| p.word()),
                member.stats().map(stats),
                member.ping_ms(),
                member.connect_ms,
                member.migrations,
                member.checkpoint().map(|(bytes, _)| bytes)
            ]));
        }
    }
    got
}

fn say(got: &mut Vec<Value>, out: &mut Vec<join::Out>, now: f64) {
    let clock = |e: ClockEstimate| json!(["clock", e.rtt_ms, e.tick_at(now)]);
    for one in out.drain(..) {
        match one {
            join::Out::Net(one) => net(got, one),
            join::Out::Admitted(a) => {
                got.push(json!(["admitted", a.peer_id, a.host, a.map, a.mode, a.max_players]));
            }
            join::Out::Connected(path) => got.push(json!(["path", path.word()])),
            join::Out::Joined(info) => got.push(json!(["joined", parsed(&info.json())])),
            join::Out::Snapshot(data) => got.push(json!(["snapshot", shown(&data)])),
            join::Out::Events(data) => got.push(json!(["events", shown(&data)])),
            join::Out::Chat(line) => got.push(chat(&line)),
            join::Out::Peers(rows) => got.push(json!(["peers", rows.iter().map(row).collect::<Vec<_>>()])),
            join::Out::Clock(e) => got.push(clock(e)),
            join::Out::Reconnecting => got.push(json!(["reconnecting"])),
            join::Out::Migrating(host) => got.push(json!(["migrating", host])),
            join::Out::Promoted { hosted, previous_host, checkpoint } => {
                got.push(json!(["promoted", hosted.code, previous_host, checkpoint.map(|c| shown(&c))]));
            }
            join::Out::Ended(why) => got.push(json!(["ended", why.word()])),
        }
    }
}

#[test]
fn peers() {
    assert_eq!(b64(b"any carnal pleas"), "YW55IGNhcm5hbCBwbGVhcw==");
    assert_eq!(event::HOST, "tf2:p2p:host");
    compare("peers", |ask| {
        let wall = ask["wall"].as_f64().unwrap();
        let actors = ask["actors"].as_array().unwrap().iter();
        actors
            .map(|actor| {
                let steps = actor["steps"].as_array().unwrap();
                match actor["kind"].as_str().unwrap() {
                    "host" => play_host(&actor["options"], wall, steps),
                    _ => play_member(&actor["options"], steps),
                }
            })
            .map(Value::from)
            .collect()
    });
}
