//! A control-point match played on the server over its WebSocket: two clients join with tickets, one takes the
//! point and its team wins the round; and who is turned away.

use serde_json::{Value, json};
use source_formats::keyvalues::BspEntity;
use source_server::door::*;
use source_server::host::{MatchHost, MatchOptions, Tf2MatchHost};
use source_server::level::Level;
use source_server::server::Server;
use source_server::ticket::{Secret, Ticket};
use source_sim::Vec3;
use source_sim::game::testworld::{BrushWorld, box_brush};
use source_sim::game::world::Map;
use source_sim::net::protocol::{ReliableMessage, decode_reliable};
use source_sim::net::snapshot::{NetValue, SnapshotFrame, decode_snapshot};
use source_sim::net::string_table::ClientStringTable;
use source_sim::net::usercmd_codec::{InputPacket, encode_input_packet};
use source_sim::types::UserCmd;
use std::collections::BTreeMap;
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use tungstenite::{Message, WebSocket};

const ROOM: &str = "ABCDEF";

fn level() -> Level {
    let v = Vec3::new;
    let boxes = [
        (v(-900.0, -256.0, -64.0), v(900.0, 256.0, 0.0)),
        (v(-964.0, -256.0, 0.0), v(-900.0, 256.0, 512.0)),
        (v(900.0, -256.0, 0.0), v(964.0, 256.0, 512.0)),
        (v(-900.0, -320.0, 0.0), v(900.0, -256.0, 512.0)),
        (v(-900.0, 256.0, 0.0), v(900.0, 320.0, 512.0)),
    ];
    let models = [(v(-80.0, -100.0, 0.0), v(80.0, 100.0, 120.0))];
    let entity = |class: &str, kv: &[(&str, &str)]| BspEntity {
        props: std::iter::once(("classname", class))
            .chain(kv.iter().copied())
            .map(|(k, v)| (k.into(), v.into()))
            .collect(),
    };
    let entities = vec![
        entity("worldspawn", &[]),
        entity("info_player_teamspawn", &[("origin", "-350 0 8"), ("TeamNum", "2"), ("angles", "0 0 0")]),
        entity("info_player_teamspawn", &[("origin", "350 0 8"), ("TeamNum", "3"), ("angles", "0 180 0")]),
        entity(
            "team_control_point",
            &[("targetname", "cp0"), ("origin", "0 0 0"), ("point_default_owner", "0"), ("point_index", "0")],
        ),
        entity(
            "trigger_capture_area",
            &[
                ("model", "*1"),
                ("area_cap_point", "cp0"),
                ("area_time_to_cap", "1"),
                ("team_cancap_2", "1"),
                ("team_cancap_3", "1"),
                ("team_numcap_2", "1"),
                ("team_numcap_3", "1"),
                ("team_startcap_2", "1"),
            ],
        ),
        entity("team_control_point_master", &[("targetname", "master")]),
    ];
    Level {
        map: Map::Brushes(Box::new(BrushWorld::new(boxes.iter().map(|&(a, b)| box_brush(a, b)).collect(), &models))),
        entities,
        pvs: None,
    }
}

fn secret() -> Secret {
    Secret::new(b"a secret of thirty-two bytes or more").unwrap()
}

fn ticket(user: &str, room: &str) -> String {
    secret().sign(&Ticket { sub: user.into(), name: format!("{user} name"), room: room.into(), exp: u64::MAX })
}

struct Client {
    ws: WebSocket<TcpStream>,
    strings: ClientStringTable,
    frames: BTreeMap<u64, Arc<SnapshotFrame>>,
    ack: f64,
    me: (f64, f64),
    command: i32,
    events: Vec<(String, Vec<(String, source_sim::net::event_codec::Value)>)>,
    controls: Vec<Value>,
    closed: bool,
}

impl Client {
    fn connect(port: u16) -> Self {
        let stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        let (ws, _) = tungstenite::client(format!("ws://127.0.0.1:{port}/"), stream).unwrap();
        ws.get_ref().set_read_timeout(Some(Duration::from_millis(5))).unwrap();
        Self {
            ws,
            strings: ClientStringTable::default(),
            frames: BTreeMap::new(),
            ack: 0.0,
            me: (0.0, 0.0),
            command: 0,
            events: Vec::new(),
            controls: Vec::new(),
            closed: false,
        }
    }

    fn control(&mut self, body: Value) {
        let mut data = vec![TAG_CONTROL];
        data.extend(body.to_string().into_bytes());
        let _ = self.ws.send(Message::Binary(data.into()));
    }

    fn read(&mut self) {
        loop {
            match self.ws.read() {
                Ok(Message::Binary(data)) => self.packet(&data),
                Ok(Message::Close(_)) => self.closed = true,
                Ok(_) => {}
                Err(tungstenite::Error::Io(e))
                    if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) =>
                {
                    break;
                }
                Err(_) => {
                    self.closed = true;
                    break;
                }
            }
        }
    }

    fn packet(&mut self, data: &[u8]) {
        match data[0] {
            TAG_CONTROL => self.controls.push(serde_json::from_slice(&data[1..]).unwrap()),
            TAG_EVENTS => {
                let packet = decode_reliable(&data[1..], &mut self.strings).expect("a reliable packet");
                for m in packet.messages {
                    if let ReliableMessage::Event(e) = m {
                        self.events.push((e.kind, e.fields));
                    }
                }
            }
            TAG_SNAPSHOT => {
                let strings = &self.strings;
                let frames = &self.frames;
                let d = decode_snapshot(&data[1..], &|t| frames.get(&(t as u64)).cloned(), &|id| {
                    strings.get(id).map(str::to_owned)
                })
                .expect("a snapshot");
                if d.local_entity >= 0.0
                    && let Some(e) = d.frame.states.get(&(d.local_entity as u64))
                {
                    let field = |name: &str| {
                        e.schema.fields.iter().position(|f| f.name == name).map_or(0.0, |i| match &e.values[i] {
                            NetValue::Num(n) => *n,
                            _ => 0.0,
                        })
                    };
                    self.me = (field("ox"), field("oy"));
                }
                self.ack = d.tick;
                self.frames.insert(d.tick as u64, Arc::new(d.frame));
                while self.frames.len() > 80 {
                    self.frames.pop_first();
                }
            }
            tag => panic!("tag {tag}"),
        }
    }

    /// A command walking at the middle of the map, or standing.
    fn input(&mut self, walk: bool) {
        self.command += 1;
        let (x, y) = self.me;
        let cmd = UserCmd {
            command_number: self.command,
            tick_count: self.ack as i32,
            view_angles: Vec3::new(0.0, (-y).atan2(-x).to_degrees(), 0.0),
            forward_move: if walk && x.hypot(y) > 40.0 { 450.0 } else { 0.0 },
            ..UserCmd::default()
        };
        let packet = encode_input_packet(&InputPacket { ack_tick: self.ack, interp_ticks: 2.0, cmds: vec![cmd] });
        let mut data = vec![TAG_INPUT];
        data.extend(packet.unwrap());
        let _ = self.ws.send(Message::Binary(data.into()));
    }

    fn event(&self, kind: &str, what: &str) -> bool {
        use source_sim::net::event_codec::Value;
        self.events
            .iter()
            .any(|(k, f)| k == kind && f.iter().any(|(key, v)| key == "kind" && *v == Value::Str(what.into())))
    }
}

/// Runs the server on this thread while `play` runs on another.
fn serve(players: usize, play: impl FnOnce(u16) + Send + 'static) -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let options = MatchOptions {
        map: "cp_test".into(),
        mode: "cp".into(),
        max_players: players,
        name: "Test".into(),
        ..MatchOptions::default()
    };
    let host = Tf2MatchHost::new(options, level());
    let door =
        Door::new(DoorOptions { secret: secret(), code: ROOM.into(), name: "Test".into(), max_players: players });
    let (_lines, operator) = std::sync::mpsc::channel();
    let mut server = Server::new(listener, door, host, operator, None).unwrap();
    let done = Arc::new(AtomicBool::new(false));
    let flag = done.clone();
    let client = std::thread::spawn(move || {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| play(port)));
        flag.store(true, Ordering::Release);
        result.map_err(std::panic::resume_unwind)
    });
    let start = Instant::now();
    while !done.load(Ordering::Acquire) {
        assert!(start.elapsed() < Duration::from_secs(90), "the clients did not finish");
        server.turn();
        std::thread::sleep(Duration::from_millis(1));
    }
    let _ = client.join().unwrap();
    server
}

#[test]
fn a_control_point_is_taken_and_the_round_won() {
    let server = serve(8, |port| {
        let mut red = Client::connect(port);
        let mut blue = Client::connect(port);
        for (client, user, team) in [(&mut red, "ana", "red"), (&mut blue, "bo", "blue")] {
            client.control(json!({ "t": "join", "ticket": ticket(user, ROOM) }));
            client.control(json!({ "t": "cmd", "cmd": { "kind": "team", "team": team } }));
            client.control(json!({ "t": "cmd", "cmd": { "kind": "class", "cls": "scout" } }));
        }
        // What nobody may do: change the match.
        blue.control(json!({ "t": "cmd", "cmd": { "kind": "extra", "command": "sv_cheats", "args": [1] } }));
        blue.control(json!({ "t": "cmd", "cmd": { "kind": "loadout", "cls": "scout", "slots": {} } }));
        blue.control(json!({ "t": "cmd", "cmd": { "kind": "chat", "text": "on the point\u{7}" } }));
        let start = Instant::now();
        while !(blue.event("round", "win") && red.event("round", "win")) {
            assert!(start.elapsed() < Duration::from_secs(60), "no round was won: {:?}", blue.me);
            red.read();
            blue.read();
            red.input(false);
            // The point is walked at once the round runs.
            blue.input(true);
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(blue.event("capture", "start"), "{:?}", blue.events);
        let chat = red.controls.iter().find(|c| c["t"] == "chat").expect("the chat line");
        assert_eq!(chat["message"]["text"], "on the point");
        assert_eq!(chat["message"]["name"], "bo name");
        assert_eq!(red.controls[0]["t"], "joined");
    });
    let summary = server.host.summary();
    assert_eq!(summary.team_scores, [0.0, 1.0], "{summary:?}");
    assert_eq!(summary.players.len(), 2);
    assert_eq!(server.door.stats.rejected, 1, "the loadout");
}

/// What a connection that asks to join is told.
fn answer(port: u16, join: Value) -> (Client, Value) {
    let mut client = Client::connect(port);
    client.control(join);
    let start = Instant::now();
    while client.controls.is_empty() && !client.closed {
        assert!(start.elapsed() < Duration::from_secs(10));
        client.read();
    }
    let first = client.controls.first().cloned().unwrap_or(Value::Null);
    (client, first)
}

#[test]
fn only_ticket_holders_get_in_and_the_room_has_a_size() {
    let server = serve(2, |port| {
        let refused = |join: Value, reason: &str| {
            let (_, told) = answer(port, join);
            assert_eq!(told, json!({ "t": "refused", "reason": reason }));
        };
        refused(json!({ "t": "join" }), "refused");
        refused(json!({ "t": "join", "ticket": "v1.00.00", "name": "me" }), "refused");
        refused(json!({ "t": "join", "ticket": ticket("ana", "GHJKLM") }), "refused");
        // Anything else first ends the connection with no word.
        let (client, told) = answer(port, json!({ "t": "cmd", "cmd": { "kind": "team", "team": "red" } }));
        assert!(client.closed && told == Value::Null);
        let (first, told) = answer(port, json!({ "t": "join", "ticket": ticket("ana", ROOM) }));
        assert_eq!(told["t"], "joined");
        let (_second, told) = answer(port, json!({ "t": "join", "ticket": ticket("bo", ROOM) }));
        assert_eq!(told["t"], "joined");
        refused(json!({ "t": "join", "ticket": ticket("cy", ROOM) }), "full");
        // The same account again takes its own seat over.
        let (_again, told) = answer(port, json!({ "t": "join", "ticket": ticket("ana", ROOM) }));
        assert_eq!(told["info"]["playerId"], 1);
        drop(first);
    });
    assert_eq!(server.door.human_count(), 2);
}

#[test]
fn the_operators_lock_password_and_kick_and_the_rates() {
    let options = MatchOptions { max_players: 8, ..MatchOptions::default() };
    let mut host = Tf2MatchHost::new(options, level());
    let mut door = Door::new(DoorOptions { secret: secret(), code: ROOM.into(), name: "Test".into(), max_players: 8 });
    let mut next = 0;
    let mut join = |door: &mut Door, host: &mut Tf2MatchHost, user: &str, password: &str| {
        next += 1;
        let mut data = vec![TAG_CONTROL];
        data.extend(
            json!({ "t": "join", "ticket": ticket(user, ROOM), "password": password }).to_string().into_bytes(),
        );
        door.message(next, &data, host, 0.0, 0);
        let told = door.take().into_iter().find_map(|o| match o {
            Out::Send { data, .. } => serde_json::from_slice::<Value>(&data[1..]).ok(),
            Out::Close(_) => None,
        });
        (next, told.map(|t| t["reason"].as_str().unwrap_or("joined").to_owned()).unwrap_or_default())
    };
    let (ana, told) = join(&mut door, &mut host, "ana", "");
    assert_eq!(told, "joined");
    door.set_password("open sesame");
    assert_eq!(join(&mut door, &mut host, "bo", "").1, "password");
    assert_eq!(join(&mut door, &mut host, "bo", "open sesame").1, "joined");
    door.set_locked(true);
    assert_eq!(join(&mut door, &mut host, "cy", "open sesame").1, "locked");
    // Who has played here comes back through both.
    assert_eq!(join(&mut door, &mut host, "bo", "").1, "joined");
    assert!(door.kick("bo name", &mut host));
    assert_eq!(join(&mut door, &mut host, "bo", "open sesame").1, "kicked");

    let mut team = vec![TAG_CONTROL];
    team.extend(json!({ "t": "cmd", "cmd": { "kind": "team", "team": "red" } }).to_string().into_bytes());
    for _ in 0..40 {
        door.message(ana, &team, &mut host, 1.0, 0);
    }
    assert_eq!(door.stats.rate_limited, 10);
    let rejected = door.stats.rejected;
    for bad in [&[TAG_INPUT][..], &[0x7f, 1], &[TAG_SNAPSHOT, 1], &[TAG_CONTROL, b'{', b'{']] {
        door.message(ana, bad, &mut host, 1.0, 0);
    }
    door.message(ana, &[TAG_INPUT; 600], &mut host, 1.0, 0);
    door.message(ana, &vec![TAG_CONTROL; MESSAGE_MAX_BYTES + 1], &mut host, 1.0, 0);
    assert_eq!(door.stats.rejected, rejected + 6);

    // A dropped seat is held for its grace, then released.
    door.disconnected(ana, 1000.0);
    door.update(&mut host, 1000.0 + SEAT_GRACE_MS);
    assert_eq!(door.human_count(), 1);
    door.update(&mut host, 1001.0 + SEAT_GRACE_MS);
    assert_eq!(door.human_count(), 0);
    assert!(host.is_empty());
}

#[test]
fn a_checkpoint_restores_the_match_and_its_seats() {
    use source_server::host::{MatchCommand, PlayerInfo, StandStillBrain};
    let options = MatchOptions { max_players: 8, bot_count: 3, mode: "cp".into(), ..MatchOptions::default() };
    let mut host = Tf2MatchHost::new(options, level());
    host.add_player(1, PlayerInfo { name: "Ana".into(), spectate: false });
    host.on_command(1, MatchCommand::Team("red".into()));
    host.on_command(1, MatchCommand::Class("soldier".into()));
    for _ in 0..700 {
        host.tick();
    }
    host.drain_outgoing();
    let mut restored =
        Tf2MatchHost::restore(&host.checkpoint().unwrap(), level(), |_| Box::new(StandStillBrain)).unwrap();
    assert_eq!(restored.summary(), host.summary());
    for _ in 0..1000 {
        host.tick();
        restored.tick();
    }
    assert_eq!(restored.summary(), host.summary());
    let place = |h: &Tf2MatchHost| {
        h.world
            .ids()
            .into_iter()
            .filter_map(|i| h.world.entity(i))
            .map(|e| (e.id, e.origin, e.health))
            .collect::<Vec<_>>()
    };
    assert_eq!(place(&restored), place(&host));
    // The restored client is told everything again.
    restored.drain_outgoing();
    restored.tick();
    restored.tick();
    assert!(!restored.drain_outgoing().is_empty());

    let mut door = Door::new(DoorOptions { secret: secret(), code: ROOM.into(), name: "Test".into(), max_players: 8 });
    door.restore_seats(&[("ana".into(), 1, "Ana".into())], 0.0);
    let mut before =
        Door::new(DoorOptions { secret: secret(), code: ROOM.into(), name: "Test".into(), max_players: 8 });
    before.restore_bars(Bars { kicked: vec!["bo".into()], locked: true, password: "word".into() });
    door.restore_bars(before.bars());
    let mut data = vec![TAG_CONTROL];
    data.extend(json!({ "t": "join", "ticket": ticket("ana", ROOM) }).to_string().into_bytes());
    door.message(1, &data, &mut restored, 1.0, 0);
    assert_eq!(door.player_of("ana"), Some(1));
    assert!(door.joined(1));
    // The kicked stay out, and the lock holds.
    for (conn, user) in [(2, "bo"), (3, "cy")] {
        let mut data = vec![TAG_CONTROL];
        data.extend(json!({ "t": "join", "ticket": ticket(user, ROOM), "password": "word" }).to_string().into_bytes());
        door.message(conn, &data, &mut restored, 1.0, 0);
        assert!(!door.joined(conn));
    }
    assert!(Tf2MatchHost::restore(&[1, 2, 3], level(), |_| Box::new(StandStillBrain)).is_err());
}
