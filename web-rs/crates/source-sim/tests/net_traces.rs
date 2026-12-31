//! The wire against the TypeScript's (`traces/net.ts`): the same bytes written, the same values read.

mod support;

use serde_json::Value as Json;
use source_sim::Vec3;
use source_sim::net::bitbuf::BitWriter;
use source_sim::net::event_codec::{Value, WireEvent, write_event};
use source_sim::net::protocol::*;
use source_sim::net::schema;
use source_sim::net::snapshot::*;
use source_sim::net::string_table::{ClientStringTable, ServerStringTable};
use source_sim::net::usercmd_codec::*;
use source_sim::types::UserCmd;
use std::sync::Arc;
use support::*;

fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

fn text(v: &Json) -> &str {
    v.as_str().expect("a string")
}

#[test]
fn bit_writes() {
    let data = fixture("net");
    let bits = &data["bits"];
    let mut w = BitWriter::new();
    for op in list(&bits["ops"]) {
        let op = list(op);
        let n = |i: usize| num(&op[i]);
        match num(&op[0]) as u32 {
            0 => w.write_bits(n(1) as u32, n(2) as u32),
            1 => w.write_var_uint(n(1)),
            2 => w.write_var_int(n(1)),
            3 => w.write_float32(n(1)),
            4 => w.write_float64(n(1)),
            5 => w.write_angle(n(1), n(2) as u32),
            6 => w.write_coord(n(1), n(2) as u32),
            7 => w.write_normal(n(1), n(2), n(3)),
            8 => w.write_string(text(&op[1]), 256),
            _ => w.write_quantized(n(1), n(2), n(3), n(4) as u32),
        }
    }
    assert_eq!(w.bit_length(), num(&bits["bits"]) as usize);
    assert_eq!(hex(w.view()), text(&bits["bytes"]));
}

fn cmd_numbers(c: &UserCmd) -> Vec<f64> {
    let f = f64::from;
    vec![
        f(c.command_number),
        f(c.tick_count),
        c.view_angles.x,
        c.view_angles.y,
        c.view_angles.z,
        c.forward_move,
        c.side_move,
        c.up_move,
        f64::from(c.buttons),
        f(c.weapon_select),
        f(c.random_seed),
    ]
}

fn packet_hash(p: &InputPacket) -> f64 {
    let mut n = vec![p.ack_tick, p.interp_ticks];
    n.extend(p.cmds.iter().flat_map(cmd_numbers));
    f64::from(hash(&n))
}

#[test]
fn input_packets() {
    let data = fixture("net");
    for (at, case) in list(&data["inputs"]).iter().enumerate() {
        let cmds = list(&case["raw"])
            .iter()
            .map(|c| {
                let c = nums(c);
                let mut cmd = UserCmd {
                    command_number: c[0] as i32,
                    tick_count: c[1] as i32,
                    view_angles: Vec3::new(c[2], c[3], c[4]),
                    forward_move: c[5],
                    side_move: c[6],
                    up_move: c[7],
                    buttons: c[8] as u32,
                    weapon_select: c[9] as i32,
                    random_seed: 0,
                };
                canonicalize_user_cmd(&mut cmd);
                cmd
            })
            .collect();
        let packet = InputPacket { ack_tick: num(&case["ack"]), interp_ticks: num(&case["interp"]), cmds };
        let bytes = encode_input_packet(&packet).unwrap();
        assert_eq!(hex(&bytes), text(&case["bytes"]), "packet {at}");
        assert_eq!(packet_hash(&decode_input_packet(&bytes).unwrap()), num(&case["decoded"]), "packet {at}");
        let bad = decode_input_packet(&unhex(text(&case["bad"])));
        assert_eq!(bad.as_ref().map(packet_hash), case["badDecoded"].as_f64(), "damaged packet {at}");
    }
}

fn value(v: &Json) -> Value {
    match v {
        Json::Null => Value::Null,
        Json::Bool(b) => Value::Bool(*b),
        Json::Number(n) => Value::Num(n.as_f64().unwrap()),
        Json::String(s) => Value::Str(s.clone()),
        Json::Object(o) => {
            if let Some(a) = o.get("a") {
                Value::Array(list(a).iter().map(value).collect())
            } else if let Some(v) = o.get("v") {
                let v = nums(v);
                Value::Vec(Vec3::new(v[0], v[1], v[2]))
            } else {
                Value::Object(pairs(&o["o"]))
            }
        }
        Json::Array(_) => unreachable!("arrays are tagged"),
    }
}

fn pairs(v: &Json) -> Vec<(String, Value)> {
    list(v).iter().map(|p| (text(&p[0]).to_owned(), value(&p[1]))).collect()
}

fn event(v: &Json) -> WireEvent {
    let mut fields = pairs(&v["o"]);
    let at = fields.iter().position(|f| f.0 == "type").unwrap();
    let Value::Str(kind) = fields.remove(at).1 else { panic!("type") };
    WireEvent { kind, fields }
}

#[test]
fn events() {
    let data = fixture("net");
    let mut table = ServerStringTable::default();
    for (at, case) in list(&data["events"]).iter().enumerate() {
        let e = event(&case["event"]);
        let mut w = BitWriter::new();
        let mut used = Vec::new();
        write_event(&mut w, &e, &mut table, &mut used);
        assert_eq!(hex(w.view()), text(&case["bytes"]), "event {at} {e:?}");
        assert_eq!(w.bit_length(), num(&case["bits"]) as usize);
        assert_eq!(used, nums(&case["used"]).iter().map(|&n| n as usize).collect::<Vec<_>>());
    }
}

#[test]
fn reliable_packets() {
    let data = fixture("net");
    let mut client = ClientStringTable::default();
    let mut w = ReliableWriter::default();
    for (at, case) in list(&data["reliable"]).iter().enumerate() {
        w.begin(num(&case["tick"]));
        for m in list(&case["messages"]) {
            match text(&m[0]) {
                "s" => w.string(num(&m[1]), text(&m[2])),
                "e" => w.event(&unhex(text(&m[1])), num(&m[2]) as usize),
                "h" => {
                    let h = &m[1];
                    w.hello(&Hello {
                        local_entity: num(&h["localEntity"]),
                        map: text(&h["map"]).into(),
                        mode: text(&h["mode"]).into(),
                        max_players: num(&h["maxPlayers"]),
                        seed: num(&h["seed"]),
                        name: text(&h["name"]).into(),
                        snapshot_interval: num(&h["snapshotInterval"]),
                    });
                }
                "p" => {
                    let p = &m[1];
                    w.player(&PlayerInfo {
                        entity: num(&p["entity"]),
                        present: p["present"].as_bool().unwrap(),
                        name: text(&p["name"]).into(),
                        bot: p["bot"].as_bool().unwrap(),
                    });
                }
                _ => {
                    let rows: Vec<ScoreRow> = list(&m[1])
                        .iter()
                        .map(|r| ScoreRow {
                            entity: num(&r["entity"]),
                            score: num(&r["score"]),
                            kills: num(&r["kills"]),
                            deaths: num(&r["deaths"]),
                            assists: num(&r["assists"]),
                            ping_ms: num(&r["pingMs"]),
                            dominating: num(&r["dominating"]),
                            stats: r.get("stats").map(nums),
                        })
                        .collect();
                    w.scores(&rows, num(&m[2]));
                }
            }
        }
        let bytes = w.finish();
        assert_eq!(bytes.as_deref().map(hex).as_deref(), case["bytes"].as_str(), "packet {at}");
        if let Some(bytes) = bytes {
            let decoded = decode_reliable(&bytes, &mut client).expect("decodes");
            assert_eq!(decoded.messages.len(), num(&case["decoded"]) as usize);
        }
    }
}

fn net_value(v: &Json) -> NetValue {
    match v {
        Json::Bool(b) => NetValue::Bool(*b),
        Json::String(s) => NetValue::Str(s.as_str().into()),
        n => NetValue::Num(num(n)),
    }
}

fn value_hash(v: &Value) -> f64 {
    let h = |n: &[f64]| f64::from(hash(n));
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
        Value::Object(o) => object_hash(o),
    }
}

fn object_hash(o: &[(String, Value)]) -> f64 {
    let mut n = vec![6.0];
    for (k, v) in o {
        n.extend([hash_string(k), value_hash(v)]);
    }
    f64::from(hash(&n))
}

fn frame_hash(f: &SnapshotFrame) -> f64 {
    let mut h = 0x811c_9dc5;
    for (&k, s) in &f.states {
        let mut n = vec![k as f64, s.serial, f64::from(s.schema.id), f64::from(u8::from(s.owner))];
        n.extend(s.values.iter().map(|v| match v {
            NetValue::Str(s) => hash_string(s),
            other => other.num(),
        }));
        h = hash_from(&n, h);
    }
    f64::from(h)
}

struct Masks(Vec<u32>);
impl Pvs for Masks {
    fn cluster_at(&self, p: Vec3) -> i32 {
        if p.x < -3000.0 { -1 } else { ((p.x.abs() / 1000.0).floor() as i32) % 8 }
    }
    fn visible(&self, from: i32, cluster: i32) -> bool {
        self.0[from as usize] & (1 << cluster) != 0
    }
}

struct Viewer {
    id: i32,
    state: ClientSnapshotState,
    mirror: std::collections::BTreeMap<u64, Arc<SnapshotFrame>>,
    lookup: ClientStringTable,
}

#[test]
fn a_snapshot_session() {
    let data = fixture("net");
    let s = &data["snapshots"];
    let pvs = Masks(nums(&s["masks"]).iter().map(|&m| m as u32).collect());
    let mut table = ServerStringTable::default();
    let mut viewers: Vec<Viewer> = [1, 2]
        .map(|id| Viewer {
            id,
            state: ClientSnapshotState::default(),
            mirror: Default::default(),
            lookup: ClientStringTable::default(),
        })
        .into();
    for (t, step) in list(&s["ticks"]).iter().enumerate() {
        let tick = num(&step["tick"]);
        let captured = CapturedFrame {
            tick,
            list: list(&step["ents"])
                .iter()
                .map(|e| {
                    let schema = schema::by_id(num(&e["schema"]) as u32).unwrap();
                    let rec: Vec<NetValue> = list(&e["rec"]).iter().map(net_value).collect();
                    let pos = nums(&e["pos"]);
                    let hide = num(&e["hideFrom"]) as i32;
                    let always = e["always"].as_bool().unwrap();
                    let transmit: Transmit =
                        (hide != 0).then(|| Arc::new(move |id| id != hide) as Arc<dyn Fn(i32) -> bool + Send + Sync>);
                    let pos = Vec3::new(pos[0], pos[1], pos[2]);
                    capture_record(
                        num(&e["key"]) as u64,
                        num(&e["serial"]),
                        &schema,
                        &rec,
                        CaptureOptions {
                            owner_id: num(&e["ownerId"]) as i32,
                            owner_only: e["ownerOnly"].as_bool().unwrap(),
                            transmit,
                            pos,
                            always,
                            cluster: if always { -1 } else { pvs.cluster_at(Vec3::new(pos.x, 0.0, 0.0)) },
                        },
                        None,
                    )
                })
                .collect(),
        };
        for (v, c) in viewers.iter_mut().zip(list(&step["clients"])) {
            let at = format!("tick {t} client {}", v.id);
            v.state.pending_events = list(&c["pending"])
                .iter()
                .map(|p| {
                    let mut w = BitWriter::new();
                    let mut used = Vec::new();
                    write_event(&mut w, &event(&p[0]), &mut table, &mut used);
                    EncodedEvent {
                        tick: tick - num(&p[1]),
                        bytes: w.to_bytes(),
                        bit_length: w.bit_length(),
                        strings: used,
                    }
                })
                .collect();
            v.state.acknowledge(num(&c["ack"]));
            let eye = c["eye"].as_array().map(|_| {
                let e = nums(&c["eye"]);
                Vec3::new(e[0], e[1], e[2])
            });
            let out = encode_snapshot(
                &mut table,
                &mut v.state,
                &captured,
                Some(&pvs),
                &EncodeParams {
                    tick,
                    ack_cmd: num(&c["ackCmd"]),
                    viewer: SnapshotViewer { entity_id: v.id, eye },
                    max_bytes: num(&c["maxBytes"]) as usize,
                },
            );
            assert_eq!(hex(&out.bytes), text(&c["bytes"]), "{at}");
            assert_eq!(out.deferred, num(&c["deferred"]) as usize, "{at}");
            let new: Vec<usize> = nums(&c["newStrings"]).iter().map(|&n| n as usize).collect();
            assert_eq!(out.new_strings, new, "{at}");
            for id in out.new_strings {
                v.lookup.define(id as f64, &table.strings[id]);
            }
            let lookup = |id| v.lookup.get(id).map(str::to_owned);
            let decoded = decode_snapshot(&out.bytes, &|bt| v.mirror.get(&(bt as u64)).cloned(), &lookup);
            match decoded {
                Ok(d) => {
                    let mut n = vec![d.tick, d.base_tick, d.local_entity, d.ack_cmd, frame_hash(&d.frame)];
                    for (tick, e) in &d.events {
                        n.extend([*tick, f64::from(hash(&[hash_string(&e.kind), object_hash(&e.fields)]))]);
                    }
                    n.extend(d.created.iter().map(|&k| k as f64));
                    n.push(-1.0);
                    n.extend(d.updated.iter().map(|&k| k as f64));
                    n.push(-2.0);
                    n.extend(d.removed.iter().map(|&k| k as f64));
                    assert_eq!(f64::from(hash(&n)), num(&c["decoded"]), "{at}");
                    v.mirror.insert(d.tick as u64, Arc::new(d.frame));
                }
                Err(e) => panic!("{at}: {e:?}, the TypeScript says {}", c["decoded"]),
            }
        }
    }
}

/// Any bytes at all must be refused or read, never crash the reader.
#[test]
fn hostile_bytes_do_not_crash() {
    let mut x = 0x2545_f491_u32;
    let mut next = move || {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        x
    };
    for round in 0..4000 {
        let mut bytes: Vec<u8> = (0..next() % 300).map(|_| next() as u8).collect();
        if let Some(first) = bytes.first_mut() {
            *first = [0x49, 0x52, 0x53][round % 3];
        }
        let _ = decode_input_packet(&bytes);
        let _ = decode_reliable(&bytes, &mut ClientStringTable::default());
        let _ = decode_snapshot(&bytes, &|_| Some(Arc::default()), &|_| None);
    }
}
