//! `CsMatchHost` against the TypeScript's (`traces/host.ts`): what every packet says and how long it is, on a map with brush doors,
//! zones, triggers and props. `DEBUG=seed,tick` prints a tick; `FIXTURES=<dir>` reads another recording.

mod support;

use serde_json::Value as Json;
use source_cs::host::CsMatchHost;
use source_cs::player::cs_player;
use source_cs::rules::CsSettings;
use source_cs::server_console::Policy;
use source_formats::keyvalues::BspEntity;
use source_server::host::{MatchCommand, MatchHost, MatchOptions, PlayerInfo};
use source_server::level::Level;
use source_sim::Vec3;
use source_sim::game::testworld::{BrushWorld, box_brush};
use source_sim::game::v::js;
use source_sim::game::world::Map;
use source_sim::net::lobby::{Arg, ExtraCommand};
use source_sim::net::event_codec::{Value, WireEvent};
use source_sim::net::protocol::{ReliableMessage, ScoreRow, decode_reliable};
use source_sim::net::snapshot::{NetValue, SnapshotFrame, decode_snapshot};
use source_sim::net::string_table::ClientStringTable;
use source_sim::net::usercmd_codec::{InputPacket, encode_input_packet};
use source_sim::types::UserCmd;
use std::collections::BTreeMap;
use std::sync::Arc;
use support::*;

fn boxes(v: &Json) -> Vec<(Vec3, Vec3)> {
    let corner = |n: &[f64]| Vec3::new(n[0], n[1], n[2]);
    list(v).iter().map(nums).map(|n| (corner(&n), corner(&n[3..]))).collect()
}

fn level(run: &Json) -> Level {
    let brushes = boxes(&run["boxes"]).into_iter().map(|(a, b)| box_brush(a, b)).collect();
    let entities: Vec<BspEntity> = entities(&run["entities"]);
    Level { map: Map::Brushes(Box::new(BrushWorld::new(brushes, &boxes(&run["models"])))), entities, pvs: None }
}

/// How often what went out.
type Seen = BTreeMap<String, usize>;

struct Lists {
    items: Vec<String>,
    names: Vec<String>,
    /// A command, and the arguments it may get.
    lines: Vec<(String, Vec<Vec<Arg>>)>,
}

fn lists(doc: &Json) -> Lists {
    let arg = |v: &Json| match v {
        Json::String(s) => Arg::Str(s.clone()),
        Json::Bool(b) => Arg::Bool(*b),
        v => Arg::Num(num(v)),
    };
    let args = |v: &Json| list(v).iter().map(|a| list(a).iter().map(arg).collect()).collect();
    let line = |l: &Json| (l[0].as_str().unwrap().to_owned(), args(&l[1]));
    Lists {
        items: strings(&doc["items"]),
        names: strings(&doc["names"]),
        lines: list(&doc["lines"]).iter().map(line).collect(),
    }
}

/// What one client has decoded so far.
#[derive(Default)]
struct Mirror {
    strings: ClientStringTable,
    frames: BTreeMap<u64, Arc<SnapshotFrame>>,
}

fn numbers(list: impl IntoIterator<Item = f64>) -> Value {
    Value::Array(list.into_iter().map(Value::Num).collect())
}

fn object(fields: &[(&str, Value)]) -> Value {
    Value::Object(fields.iter().map(|(k, v)| ((*k).to_owned(), v.clone())).collect())
}

fn event(e: &WireEvent) -> Value {
    let mut fields = e.fields.clone();
    fields.push(("type".into(), Value::Str(e.kind.clone())));
    Value::Object(fields)
}

fn message(m: &ReliableMessage) -> Value {
    let text = |s: &str| Value::Str(s.into());
    let n = Value::Num;
    match m {
        ReliableMessage::String { .. } => Value::Null,
        ReliableMessage::Event(e) => object(&[("kind", text("event")), ("event", event(e))]),
        ReliableMessage::Hello(x) => object(&[
            ("kind", text("hello")),
            ("localEntity", n(x.local_entity)),
            ("map", text(&x.map)),
            ("mode", text(&x.mode)),
            ("maxPlayers", n(x.max_players)),
            ("seed", n(x.seed)),
            ("name", text(&x.name)),
            ("snapshotInterval", n(x.snapshot_interval)),
        ]),
        ReliableMessage::Player(x) => object(&[
            ("kind", text("player")),
            ("entity", n(x.entity)),
            ("present", Value::Bool(x.present)),
            ("name", text(&x.name)),
            ("bot", Value::Bool(x.bot)),
        ]),
        ReliableMessage::Scores { rows, map_ends_at } => {
            let row = |r: &ScoreRow| {
                let mut o = vec![
                    ("entity", n(r.entity)),
                    ("score", n(r.score)),
                    ("kills", n(r.kills)),
                    ("deaths", n(r.deaths)),
                    ("assists", n(r.assists)),
                    ("pingMs", n(r.ping_ms)),
                    ("dominating", n(r.dominating)),
                ];
                if let Some(stats) = &r.stats {
                    o.push(("stats", numbers(stats.iter().copied())));
                }
                object(&o)
            };
            let rows = Value::Array(rows.iter().map(row).collect());
            object(&[("kind", text("scores")), ("rows", rows), ("mapEndsAt", n(*map_ends_at))])
        }
    }
}

/// A packet by what the client reads out of it, and its length (the recorder says why not by its bytes).
fn digest(data: &[u8], reliable: bool, m: &mut Mirror, show: bool, seen: &mut Seen) -> f64 {
    if reliable {
        let d = decode_reliable(data, &mut m.strings).expect("a reliable packet");
        if show {
            println!("{d:?}");
        }
        let mut defs = Vec::new();
        let mut rest = Vec::new();
        for x in &d.messages {
            match x {
                ReliableMessage::String { value, .. } => defs.push(value.as_str()),
                x => rest.push(message(x)),
            }
            if let ReliableMessage::Event(e) = x {
                *seen.entry(e.kind.clone()).or_default() += 1;
            }
        }
        defs.sort_unstable();
        let defs = Value::Array(defs.into_iter().map(|s| Value::Str(s.into())).collect());
        return hash(&[data.len() as f64, d.tick, value_hash(&defs), value_hash(&Value::Array(rest))]);
    }
    let strings = &m.strings;
    let lookup = |id| strings.get(id).map(str::to_owned);
    let d = decode_snapshot(data, &|t| m.frames.get(&(t as u64)).cloned(), &lookup).expect("a snapshot");
    if show {
        println!("[{}, {}, {}, {}, {:?}]", d.tick, d.base_tick, d.local_entity, d.ack_cmd, d.events);
    }
    let events = d.events.iter().map(|(t, e)| object(&[("tick", Value::Num(*t)), ("event", event(e))])).collect();
    let keys = |k: &[u64]| value_hash(&numbers(k.iter().map(|&k| k as f64)));
    let mut n = vec![data.len() as f64, d.tick, d.base_tick, d.local_entity, d.ack_cmd];
    n.extend([value_hash(&Value::Array(events)), keys(&d.created), keys(&d.updated), keys(&d.removed)]);
    for (key, e) in &d.frame.states {
        let values = e.values.iter().map(|v| match v {
            NetValue::Num(n) => Value::Num(*n),
            NetValue::Str(s) => Value::Str(s.to_string()),
            NetValue::Bool(b) => Value::Bool(*b),
        });
        let values = value_hash(&Value::Array(values.collect()));
        n.extend([*key as f64, e.serial, f64::from(e.schema.id), f64::from(u8::from(e.owner)), values]);
        *seen.entry(format!("record {}", e.schema.id)).or_default() += 1;
        if show {
            let text = |v: &NetValue| match v {
                NetValue::Num(n) => n.to_string(),
                NetValue::Str(s) => s.to_string(),
                NetValue::Bool(b) => b.to_string(),
            };
            let fields = e.schema.fields.iter().zip(e.values.iter());
            let fields: Vec<String> = fields.map(|(f, v)| format!("{}={}", f.name, text(v))).collect();
            println!("{key} {} {} {}", e.schema.id, e.serial, fields.join(" "));
        }
    }
    m.frames.insert(d.tick as u64, Arc::new(d.frame));
    while m.frames.len() > 80 {
        m.frames.pop_first();
    }
    hash(&n)
}

#[derive(Default)]
struct Seat {
    next: i32,
    sent: Vec<UserCmd>,
    fwd: f64,
    side: f64,
    yaw: f64,
    pitch: f64,
    buttons: u32,
    mirror: Mirror,
}

const TEAMS: [&str; 4] = ["red", "blue", "auto", "spectator"];

fn extra(host: &mut CsMatchHost, id: i32, command: &str, args: Vec<Arg>) {
    host.on_command(id, MatchCommand::Extra(ExtraCommand { command: command.into(), args }));
}

/// Plays a seat's part of a tick; false when it left.
fn play(host: &mut CsMatchHost, r: &mut Rng, id: i32, s: &mut Seat, l: &Lists) -> bool {
    if r.chance(0.0015) && id > 1 {
        host.remove_player(id);
        return false;
    }
    if r.chance(0.001) {
        host.resync_player(id);
        s.next = 1;
        s.sent.clear();
        s.mirror = Mirror::default();
    }
    while r.chance(0.03) {
        let (command, args) = r.pick(&l.lines);
        let args = r.pick(&args);
        extra(host, id, &command, args);
    }
    if r.chance(0.02) {
        let item = r.pick(&l.items);
        extra(host, id, "buy", vec![Arg::Str(item)]);
    }
    if r.chance(0.002) {
        host.on_command(id, MatchCommand::Team(r.pick(&TEAMS).into()));
    }
    if r.chance(0.002) {
        host.on_command(id, MatchCommand::Class("scout".into()));
    }
    if r.chance(0.002) {
        host.on_command(id, MatchCommand::Voice { menu: 0, item: 1 });
    }
    if r.chance(0.002) {
        host.on_command(id, MatchCommand::Chat { text: "hello".into(), team_only: false });
    }
    if r.chance(0.05) {
        s.fwd = r.pick(&[450.0, 450.0, 450.0, -450.0, 0.0]);
        s.side = r.pick(&[0.0, 0.0, 450.0, -450.0]);
        s.buttons = 0;
        for (p, bit) in [(0.2, 2), (0.05, 4), (0.4, 1), (0.05, 2048), (0.05, 8192), (0.2, 32)] {
            if r.chance(p) {
                s.buttons |= bit;
            }
        }
    }
    if r.chance(0.05) {
        s.yaw = r.num(-180, 180);
        s.pitch = r.num(-100, 100);
    }
    if r.chance(0.3) {
        let w = &host.host.world;
        let me = host.host.entity_of(id).unwrap();
        let other = r.int(1, 8);
        if other != me && w.is_player(other) {
            let (a, b) = (w.entity(me).unwrap().origin, w.entity(other).unwrap().origin);
            s.yaw = js::round((js::atan2(b.y - a.y, b.x - a.x) * 180.0) / std::f64::consts::PI);
            s.pitch = 0.0;
        }
    }
    let weapon_select = if r.chance(0.01) { r.int(1, 6) } else { 0 };
    if r.chance(0.06) {
        return true;
    }
    let made = if r.chance(0.01) {
        r.int(3, 8)
    } else if r.chance(0.02) {
        0
    } else {
        1
    };
    let tick = host.tick_count() as i32;
    for _ in 0..made {
        let n = s.next;
        s.next += 1;
        s.sent.push(UserCmd {
            command_number: n,
            tick_count: (tick + 1 - r.int(0, 6)).max(0),
            view_angles: Vec3::new(s.pitch, s.yaw, 0.0),
            forward_move: s.fwd,
            side_move: s.side,
            buttons: s.buttons,
            weapon_select,
            random_seed: (((i64::from(n) * 2_654_435_761) as u32) >> 1) as i32,
            ..Default::default()
        });
    }
    if s.sent.is_empty() {
        return true;
    }
    let cmds = if r.chance(0.02) {
        s.sent[..s.sent.len().min(2)].to_vec()
    } else {
        s.sent[s.sent.len().saturating_sub(r.int(1, 4) as usize)..].to_vec()
    };
    let most = if r.chance(0.02) { 200 } else { 6 };
    let ack_tick = f64::from((tick - r.int(0, most)).max(0));
    let bytes = encode_input_packet(&InputPacket { ack_tick, interp_ticks: r.num(0, 7), cmds }).unwrap();
    host.on_input(id, if r.chance(0.003) { &bytes[..3] } else { &bytes });
    if s.sent.len() > 16 {
        s.sent.drain(..s.sent.len() - 8);
    }
    true
}

fn run(recorded: &Json, ticks: usize, l: &Lists, seen: &mut Seen) -> usize {
    let seed = num(&recorded["seed"]) as i32;
    let debug: Vec<i32> =
        std::env::var("DEBUG").unwrap_or_default().split(',').filter_map(|n| n.parse().ok()).collect();
    let mut r = Rng::new((seed * 9973 + 5) as u32);
    let mode = if seed % 3 == 0 { "dm" } else { "de" };
    let listen = seed % 4 != 0;
    let auto_team = seed % 2 == 0;
    let options = MatchOptions {
        map: "de_made".into(),
        mode: mode.into(),
        max_players: r.pick(&[6, 12]),
        bot_count: r.pick(&[0, 3, 5]),
        name: "A room".into(),
        seed: (seed * 131) as u32,
        auto_team,
        ..Default::default()
    };
    let freeze_time = r.pick(&[0.0, 1.0, 2.0]);
    let buy_time = r.pick(&[5.0, 60.0]);
    let round_time = r.pick(&[0.3, 1.0]);
    let start_money = r.pick(&[800.0, 16000.0]);
    let round_restart_delay = r.pick(&[0.5, 1.0]);
    let c4_timer = r.pick(&[3.0, 8.0]);
    let settings = |s: &mut CsSettings| {
        let teammates_are_enemies = s.teammates_are_enemies;
        *s = CsSettings {
            freeze_time,
            buy_time,
            round_time,
            start_money,
            round_restart_delay,
            c4_timer,
            teammates_are_enemies,
            ..*s
        };
    };
    let policy = Policy { listen, owner: listen.then_some(1) };
    let mut host = CsMatchHost::new(options, level(recorded), &weapon_table(), &settings, policy);
    let mut seats: BTreeMap<i32, Seat> = BTreeMap::new();
    let mut next_id = 1;
    let mut join = |host: &mut CsMatchHost, seats: &mut BTreeMap<i32, Seat>, r: &mut Rng| {
        let id = next_id;
        next_id += 1;
        let name = r.pick(&l.names);
        let spectate = r.chance(0.1) && id > 1;
        host.add_player(id, PlayerInfo { name, spectate });
        seats.insert(id, Seat { next: 1, fwd: 450.0, ..Default::default() });
        if !spectate && !auto_team {
            host.on_command(id, MatchCommand::Team(r.pick(&TEAMS[..3]).into()));
        }
    };
    let hashes = nums(&recorded["hashes"]);
    let mut block = SEED;
    let mut packets = 0;
    for t in 0..ticks {
        if t == 0 {
            for _ in 0..4 {
                join(&mut host, &mut seats, &mut r);
            }
        }
        if r.chance(0.004) && seats.len() < 8 {
            join(&mut host, &mut seats, &mut r);
        }
        if r.chance(0.0004) {
            host.change_level(&format!("de_made{t}"), level(recorded));
            *seen.entry("level change".into()).or_default() += 1;
        }
        for id in seats.keys().copied().collect::<Vec<_>>() {
            if !play(&mut host, &mut r, id, seats.get_mut(&id).unwrap(), l) {
                seats.remove(&id);
            }
        }
        host.tick();
        for p in host.drain_outgoing() {
            packets += 1;
            let debugging = debug.first() == Some(&seed) && t <= debug[1] as usize;
            let show = debugging && debug[1] as usize == t;
            if show {
                println!("packet {} {}", p.to, p.reliable);
            }
            let what = digest(&p.data, p.reliable, &mut seats.get_mut(&p.to).unwrap().mirror, show, seen);
            if debugging {
                println!("tick {t} {} {} {what}", p.to, p.reliable);
            }
            block = hash_from(&[f64::from(p.to), f64::from(u8::from(p.reliable)), what], block);
        }
        let s = host.summary();
        let mut n = vec![s.tick as f64, s.team_scores[0], s.team_scores[1], s.time_left.unwrap_or(-1.0)];
        for p in &s.players {
            n.extend([p.id, p.entity, p.team, p.cls].map(f64::from));
            n.extend([p.score, f64::from(u8::from(p.bot))]);
        }
        block = hash_from(&n, block);
        if t % 10 == 9 {
            assert_eq!(f64::from(block), hashes[t / 10], "seed {seed}, ticks {} to {t}", t - 9);
        }
    }
    for id in 1..=32 {
        if let Some(p) = cs_player(&host.host.world, id) {
            *seen.entry("kills".into()).or_default() += p.stats.kills as usize;
        }
    }
    packets
}

#[test]
fn every_packet_is_the_typescripts() {
    let doc = fixture("host");
    let ticks = num(&doc["ticks"]) as usize;
    let l = lists(&doc);
    let mut seen = Seen::new();
    let runs = list(&doc["runs"]);
    let packets: usize = runs.iter().map(|recorded| run(recorded, ticks, &l, &mut seen)).sum();
    println!("{} ticks, {packets} packets, {seen:?}", ticks * runs.len());
    assert!(packets > ticks * runs.len(), "{packets}");
}
