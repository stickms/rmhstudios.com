//! The match host against the TypeScript's `Tf2MatchHost` (`traces/host.ts`): every packet of every tick, byte for
//! byte. `DEBUG=seed,tick` prints a tick's packets.

#[path = "../../source-sim/tests/support/mod.rs"]
mod support;

use serde_json::Value as Json;
use source_formats::keyvalues::BspEntity;
use source_server::host::*;
use source_sim::Vec3;
use source_sim::game::rules::RulesOptions;
use source_sim::game::testworld::{BrushWorld, box_brush};
use source_sim::game::world::{Map, World, WorldOptions};
use source_sim::net::event_codec::{Value, WireEvent};
use source_sim::net::lobby::{Arg, ExtraCommand};
use source_sim::net::protocol::{ReliableMessage, decode_reliable};
use source_sim::net::snapshot::{NetValue, SnapshotFrame, decode_snapshot};
use source_sim::net::string_table::ClientStringTable;
use support::*;

fn h(n: &[f64]) -> f64 {
    f64::from(hash(n))
}

/// A value by what it says, whatever order an object's keys are in (`valueHash` of the recorder).
fn value_hash(v: &Value) -> f64 {
    match v {
        Value::Null => h(&[0.0]),
        Value::Bool(b) => h(&[1.0, f64::from(u8::from(*b))]),
        Value::Num(n) => h(&[2.0, *n]),
        Value::Str(s) => h(&[3.0, hash_string(s)]),
        Value::Vec(v) => h(&[4.0, v.x, v.y, v.z]),
        Value::Array(a) => {
            let mut n = vec![5.0, a.len() as f64];
            n.extend(a.iter().map(value_hash));
            h(&n)
        }
        Value::Object(o) => object_hash(o.iter().map(|(k, v)| (k.as_str(), v.clone()))),
    }
}

fn object_hash<'a>(fields: impl Iterator<Item = (&'a str, Value)>) -> f64 {
    let mut o: Vec<_> = fields.collect();
    o.sort_by(|a, b| a.0.cmp(b.0));
    let mut n = vec![6.0];
    for (k, v) in &o {
        n.extend([hash_string(k), value_hash(v)]);
    }
    h(&n)
}

fn event(e: &WireEvent) -> Value {
    let mut fields = e.fields.clone();
    fields.push(("type".into(), Value::Str(e.kind.clone())));
    Value::Object(fields)
}

fn numbers(list: impl IntoIterator<Item = f64>) -> Value {
    Value::Array(list.into_iter().map(Value::Num).collect())
}

fn object(fields: &[(&str, Value)]) -> Value {
    Value::Object(fields.iter().map(|(k, v)| ((*k).to_owned(), v.clone())).collect())
}

fn message(m: &ReliableMessage) -> Value {
    let kind = |k: &str| Value::Str(k.into());
    let text = |s: &str| Value::Str(s.into());
    match m {
        ReliableMessage::String { .. } => Value::Null,
        ReliableMessage::Event(e) => object(&[("kind", kind("event")), ("event", event(e))]),
        ReliableMessage::Hello(x) => object(&[
            ("kind", kind("hello")),
            ("localEntity", Value::Num(x.local_entity)),
            ("map", text(&x.map)),
            ("mode", text(&x.mode)),
            ("maxPlayers", Value::Num(x.max_players)),
            ("seed", Value::Num(x.seed)),
            ("name", text(&x.name)),
            ("snapshotInterval", Value::Num(x.snapshot_interval)),
        ]),
        ReliableMessage::Player(x) => object(&[
            ("kind", kind("player")),
            ("entity", Value::Num(x.entity)),
            ("present", Value::Bool(x.present)),
            ("name", text(&x.name)),
            ("bot", Value::Bool(x.bot)),
        ]),
        ReliableMessage::Scores { rows, map_ends_at } => {
            let rows = rows.iter().map(|r| {
                let mut o = vec![
                    ("entity", Value::Num(r.entity)),
                    ("score", Value::Num(r.score)),
                    ("kills", Value::Num(r.kills)),
                    ("deaths", Value::Num(r.deaths)),
                    ("assists", Value::Num(r.assists)),
                    ("pingMs", Value::Num(r.ping_ms)),
                    ("dominating", Value::Num(r.dominating)),
                ];
                if let Some(stats) = &r.stats {
                    o.push(("stats", numbers(stats.iter().copied())));
                }
                object(&o)
            });
            object(&[
                ("kind", kind("scores")),
                ("rows", Value::Array(rows.collect())),
                ("mapEndsAt", Value::Num(*map_ends_at)),
            ])
        }
    }
}

/// What one client has decoded so far.
#[derive(Default)]
struct Mirror {
    strings: ClientStringTable,
    frames: std::collections::BTreeMap<u64, std::sync::Arc<SnapshotFrame>>,
}

/// A packet by what the client reads out of it, and its length.
fn digest(data: &[u8], reliable: bool, m: &mut Mirror, show: bool) -> f64 {
    if reliable {
        let d = decode_reliable(data, &mut m.strings).expect("a reliable packet");
        if show {
            println!("{d:?}");
        }
        let mut defs: Vec<&str> = d
            .messages
            .iter()
            .filter_map(|x| match x {
                ReliableMessage::String { value, .. } => Some(value.as_str()),
                _ => None,
            })
            .collect();
        defs.sort_unstable();
        let defs = Value::Array(defs.into_iter().map(|s| Value::Str(s.into())).collect());
        let rest = d.messages.iter().filter(|x| !matches!(x, ReliableMessage::String { .. })).map(message);
        return h(&[data.len() as f64, d.tick, value_hash(&defs), value_hash(&Value::Array(rest.collect()))]);
    }
    let strings = &m.strings;
    let lookup = |id| strings.get(id).map(str::to_owned);
    let d = decode_snapshot(data, &|t| m.frames.get(&(t as u64)).cloned(), &lookup).expect("a snapshot");
    let events =
        Value::Array(d.events.iter().map(|(t, e)| object(&[("tick", Value::Num(*t)), ("event", event(e))])).collect());
    let keys = |k: &[u64]| value_hash(&numbers(k.iter().map(|&k| k as f64)));
    let mut n = vec![
        data.len() as f64,
        d.tick,
        d.base_tick,
        d.local_entity,
        d.ack_cmd,
        value_hash(&events),
        keys(&d.created),
        keys(&d.updated),
        keys(&d.removed),
    ];
    if show {
        println!("events {events:?}");
    }
    for (key, e) in &d.frame.states {
        let values = e.values.iter().map(|v| match v {
            NetValue::Num(n) => Value::Num(*n),
            NetValue::Str(s) => Value::Str(s.to_string()),
            NetValue::Bool(b) => Value::Bool(*b),
        });
        n.extend([
            *key as f64,
            e.serial,
            f64::from(e.schema.id),
            f64::from(u8::from(e.owner)),
            value_hash(&Value::Array(values.collect())),
        ]);
        if show {
            let fields: Vec<_> = e.schema.fields.iter().map(|f| f.name).zip(e.values.iter()).collect();
            println!("{key} {} {fields:?}", e.schema.id);
        }
    }
    m.frames.insert(d.tick as u64, std::sync::Arc::new(d.frame));
    while m.frames.len() > 80 {
        m.frames.pop_first();
    }
    h(&n)
}

/// A fixture of this crate's.
fn recorded() -> Json {
    let path = format!("{}/tests/fixtures/host.json", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn still(_: i32) -> Box<dyn BotBrain> {
    Box::new(StandStillBrain)
}

fn world_of(sc: &Json) -> World {
    let v = |n: &[f64], at: usize| Vec3::new(n[at], n[at + 1], n[at + 2]);
    let brushes = list(&sc["boxes"])
        .iter()
        .map(|b| {
            let n = nums(b);
            box_brush(v(&n, 0), v(&n, 3))
        })
        .collect();
    let models: Vec<_> = list(&sc["models"])
        .iter()
        .map(|b| {
            let n = nums(b);
            (v(&n, 0), v(&n, 3))
        })
        .collect();
    let entities = list(&sc["entities"])
        .iter()
        .map(|e| BspEntity {
            props: list(e).iter().map(|p| (p[0].as_str().unwrap().into(), p[1].as_str().unwrap().into())).collect(),
        })
        .collect();
    let mut world = World::new(
        Map::Brushes(Box::new(BrushWorld::new(brushes, &models))),
        entities,
        WorldOptions { seed: num(&sc["seed"]) as i32, lag_compensation: true, ..WorldOptions::default() },
        RulesOptions {
            preround_time: 1.0,
            respawn_wave_time: 2.0,
            bonus_round_time: 3.0,
            waiting_for_players_time: 1.0,
            ..RulesOptions::default()
        },
        &[],
    );
    world.set_game_mode_for_map(None);
    world
}

fn text(v: &Json) -> &str {
    v.as_str().unwrap()
}

#[test]
fn every_packet_is_the_typescripts() {
    let debug: Vec<usize> =
        std::env::var("DEBUG").unwrap_or_default().split(',').filter_map(|s| s.parse().ok()).collect();
    let mut packets = 0;
    for (run, sc) in list(&recorded()["runs"]).iter().enumerate() {
        let o = &sc["options"];
        let options = MatchOptions {
            map: text(&o["map"]).into(),
            mode: text(&o["mode"]).into(),
            max_players: num(&o["maxPlayers"]) as usize,
            bot_count: num(&o["botCount"]) as usize,
            name: "A room".into(),
            seed: num(&sc["seed"]) as u32,
            auto_team: o["autoTeam"].as_bool().unwrap(),
            auto_class: o["autoClass"].as_bool().unwrap(),
            instant_respawn: false,
        };
        let mut host = Tf2MatchHost::with_world(options, world_of(sc), None, still);
        let mut tables = std::collections::HashMap::<i32, Mirror>::new();
        for (t, ops) in list(&sc["ticks"]).iter().enumerate() {
            for op in list(ops) {
                let id = num(&op[1]) as i32;
                match text(&op[0]) {
                    "add" => {
                        let info = PlayerInfo { name: text(&op[2]).into(), spectate: op[3].as_bool().unwrap() };
                        tables.insert(id, Mirror::default());
                        host.add_player(id, info);
                    }
                    "remove" => host.remove_player(id),
                    "resync" => {
                        tables.insert(id, Mirror::default());
                        host.resync_player(id);
                    }
                    "team" => host.on_command(id, MatchCommand::Team(text(&op[2]).into())),
                    "class" => host.on_command(id, MatchCommand::Class(text(&op[2]).into())),
                    "voice" => {
                        host.on_command(id, MatchCommand::Voice { menu: num(&op[2]) as i64, item: num(&op[3]) as i64 })
                    }
                    "extra" => host.on_command(
                        id,
                        MatchCommand::Extra(ExtraCommand {
                            command: text(&op[2]).into(),
                            args: nums(&op[3]).into_iter().map(Arg::Num).collect(),
                        }),
                    ),
                    "chat" => host.on_command(id, MatchCommand::Chat { text: "hello".into(), team_only: false }),
                    "input" => {
                        let bytes: Vec<u8> = nums(&op[2]).into_iter().map(|b| b as u8).collect();
                        host.on_input(id, &bytes);
                    }
                    other => panic!("{other}"),
                }
            }
            host.tick();
            let out = host.drain_outgoing();
            let show = debug == [run + 1, t];
            let got: Vec<f64> = out
                .iter()
                .map(|p| {
                    if show {
                        println!("packet {} {}", p.to, p.reliable);
                    }
                    let d = digest(&p.data, p.reliable, tables.entry(p.to).or_default(), show);
                    h(&[f64::from(p.to), f64::from(u8::from(p.reliable)), d])
                })
                .collect();
            packets += got.len();
            assert_eq!(got, nums(&sc["hashes"][t]), "run {} tick {t}", run + 1);
        }
        let s = host.summary();
        let want = &sc["summary"];
        assert_eq!(s.tick as f64, num(&want["tick"]));
        assert_eq!(s.team_scores.to_vec(), nums(&want["teamScores"]));
        assert_eq!(s.state, text(&want["state"]));
        assert_eq!(s.time_left, want["timeLeft"].as_f64());
        assert_eq!(s.players.len(), list(&want["players"]).len());
        for (p, q) in s.players.iter().zip(list(&want["players"])) {
            assert_eq!((f64::from(p.id), p.name.as_str(), p.bot), (num(&q["id"]), text(&q["name"]), q["bot"] == true));
        }
    }
    assert!(packets > 20_000, "{packets}");
}
