//! What strangers send, against the TypeScript's own checks (`compare/wire.ts`): the same is taken, and the same is not.

mod common;

use common::{b64, bytes, compare};
use serde_json::{Value, json};
use tf2_net::control::{Command, FromHost, FromMember, clean_chat};
use tf2_net::meter::Meter;
use tf2_net::signal::{
    Admitted, Hosted, IceServer, JoinRequest, Promoted, RelayReady, Signal, SignalIn, closed, migrating, peer_left,
    servers_to_use,
};
use tf2_net::wire::{Assembler, Sequence, read_ping, read_relayed, read_sequenced};

fn parsed(json: &str) -> Value {
    serde_json::from_str(json).unwrap()
}

fn servers(all: &[IceServer]) -> Value {
    all.iter()
        .map(|s| {
            let mut one = json!({ "urls": s.urls });
            for (name, value) in [("username", &s.username), ("credential", &s.credential)] {
                if let Some(value) = value {
                    one[name] = json!(value);
                }
            }
            one
        })
        .collect()
}

fn hosted(h: &Hosted) -> Value {
    json!({
        "code": h.code,
        "token": h.token,
        "hostName": h.host_name,
        "hostUserId": h.host_user_id,
        "resumed": h.resumed,
        "ice": h.ice.as_deref().map(servers),
    })
}

fn signal(s: &SignalIn) -> Value {
    let mut out = parsed(&s.signal.emit(None).data);
    out["code"] = json!(s.code);
    out["from"] = json!(s.from);
    if let Signal::Candidate(None) = s.signal {
        assert!(out["candidate"].is_null());
    }
    out
}

fn payload(name: &str, of: &Value) -> Value {
    let mut ice = Value::Null;
    let got = match name {
        "admitted" => Admitted::read(of).map(|a| {
            ice = servers(&servers_to_use(a.ice.as_ref(), None));
            let mut out = json!({
                "code": a.code,
                "peerId": a.peer_id,
                "host": a.host,
                "map": a.map,
                "mode": a.mode,
                "name": a.name,
                "maxPlayers": a.max_players,
                "ice": a.ice.as_deref().map(servers),
            });
            if let Some(game) = a.game {
                out["game"] = json!(game);
            }
            out
        }),
        "closed" => closed(of).map(|(code, why)| json!({ "code": code, "reason": why.word() })),
        "hosted" => Hosted::read(of).as_ref().map(hosted),
        "promoted" => {
            Promoted::read(of).map(|p| json!({ "hosted": hosted(&p.hosted), "previousHost": p.previous_host }))
        }
        "request" => JoinRequest::read(of).map(|r| {
            json!({
                "code": r.code,
                "peerId": r.peer_id,
                "userId": r.user_id,
                "name": r.name,
                "spectate": r.spectate,
                "canHost": r.can_host,
            })
        }),
        "migrating" => migrating(of).map(|(code, host)| json!({ "code": code, "host": host })),
        "left" => peer_left(of).map(|id| json!({ "peerId": id })),
        "ready" => RelayReady::read(of).map(|r| json!({ "code": r.code, "peerId": r.peer_id, "slot": r.slot })),
        "signal" => SignalIn::read(of).as_ref().map(signal),
        other => panic!("{other}"),
    };
    json!([got, ice])
}

fn answer(ask: &Value) -> Value {
    let kind = ask[0].as_str().unwrap();
    match kind {
        "said" => FromHost::read(&bytes(&ask[1])).map(|m| parsed(std::str::from_utf8(&m.write()[1..]).unwrap())).into(),
        "asked" => {
            FromMember::read(&bytes(&ask[1])).map(|m| parsed(std::str::from_utf8(&m.write()[1..]).unwrap())).into()
        }
        "frames" => {
            let mut assembler = Assembler::default();
            let mut out = Vec::new();
            for frame in ask[1].as_array().unwrap() {
                let mut data = bytes(&frame[0]);
                data.extend((data.len()..frame[1].as_u64().unwrap() as usize).map(|i| i as u8));
                match assembler.push(&data) {
                    Err(_) => {
                        out.push(json!(false));
                        break;
                    }
                    Ok(None) => out.push(Value::Null),
                    Ok(Some(m)) => {
                        let sum = m.iter().fold(0x811c_9dc5u32, |h, b| (h ^ u32::from(*b)).wrapping_mul(0x0100_0193));
                        out.push(json!([m.len(), sum]));
                    }
                }
            }
            out.into()
        }
        "bytes" => {
            let data = bytes(&ask[1]);
            json!([
                read_relayed(&data).map(|r| json!([r.slot, r.reliable, b64(r.payload)])),
                read_sequenced(&data).map(|(s, _)| json!([s.number, s.sent_ms, s.choke])),
                read_ping(&data).map(|p| json!([p.number, p.sent_at, p.tick])),
                clean_chat(ask[2].as_str().unwrap()),
            ])
        }
        "meter" => {
            let mut meter = Meter::default();
            let row = |row: &Value| {
                let whole = |at: usize| row[at].as_u64().unwrap() as u16;
                let message = Sequence { number: whole(0), sent_ms: whole(1), choke: whole(2) as u8 };
                meter.record(message, row[3].as_f64().unwrap());
                json!([meter.loss(), meter.choke(), meter.jitter_ms, meter.received])
            };
            ask[1].as_array().unwrap().iter().map(row).collect()
        }
        name => payload(name, &ask[1]),
    }
}

#[test]
fn wire() {
    compare("wire", answer);
}

/// Nothing that arrives may stop the page, whatever it is.
#[test]
fn garbage() {
    let mut state = 1u32;
    let mut next = || {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (state >> 24) as u8
    };
    for round in 0..20_000 {
        let length = usize::from(next()) % 40;
        let mut data: Vec<u8> = (0..length).map(|_| next()).collect();
        if let Some(first) = data.first_mut() {
            *first = [0x01, 0x02, 0x03, 0x04, 0x10, 0x11, 0x20, 0x21, 0x22][round % 9];
        }
        read_ping(&data);
        read_relayed(&data);
        read_sequenced(&data);
        FromHost::read(&data);
        FromMember::read(&data);
        let mut assembler = Assembler::default();
        let _ = assembler.push(&data).and_then(|_| assembler.push(&data));
    }
    let deep = [&[0x21][..], &b"[".repeat(1 << 20)].concat();
    assert!(FromMember::read(&deep).is_none());
    assert!(Command::read(&json!({ "kind": "loadout", "cls": "scout", "slots": [] })).is_none());
}
