//! The lobby's validation against zod's (`traces/lobby.ts`): the same payloads taken and refused.

mod support;

use serde_json::{Value, json};
use source_sim::net::lobby::*;
use support::*;

fn parsed(name: &str, v: &Value) -> Value {
    match name {
        "listRooms" => {
            let p = list_rooms(v);
            let mut o = serde_json::Map::new();
            if let Some(n) = p.offset {
                o.insert("offset".into(), n.into());
            }
            if let Some(g) = p.game {
                o.insert("game".into(), g.into());
            }
            o.into()
        }
        "roomDetails" => room_details(v).map_or(Value::Null, |c| json!({ "code": c })),
        "roomAdmin" => match room_admin(v) {
            Some(RoomAdmin::Lock { locked }) => json!({ "action": "lock", "locked": locked }),
            Some(RoomAdmin::Password { password }) => json!({ "action": "password", "password": password }),
            None => Value::Null,
        },
        "chat" => chat(v).map_or(Value::Null, |c| match c.team_only {
            Some(t) => json!({ "text": c.text, "teamOnly": t }),
            None => json!({ "text": c.text }),
        }),
        "team" => team(v).map_or(Value::Null, |t| json!({ "team": t })),
        "class" => class(v).map_or(Value::Null, |c| json!({ "cls": c })),
        "voice" => voice(v).map_or(Value::Null, |(menu, item)| json!({ "menu": menu, "item": item })),
        "ping" => ping(v).map_or(Value::Null, |t| json!({ "t": t })),
        _ => extra_command(v).map_or(Value::Null, |c| {
            let args: Vec<Value> = c
                .args
                .into_iter()
                .map(|a| match a {
                    Arg::Num(n) => n.into(),
                    Arg::Str(s) => s.into(),
                    Arg::Bool(b) => b.into(),
                })
                .collect();
            json!({ "command": c.command, "args": args })
        }),
    }
}

/// Numbers compare by value: 5 and 5.0 are one number in JavaScript.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => a.as_f64() == b.as_f64(),
        (Value::Array(a), Value::Array(b)) => a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b)),
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len() && a.iter().all(|(k, v)| b.get(k).is_some_and(|w| same(v, w)))
        }
        _ => a == b,
    }
}

#[test]
fn takes_and_refuses_what_zod_does() {
    let mut wrong = Vec::new();
    for case in list(&fixture("lobby")) {
        let (name, input, want) = (case[0].as_str().unwrap(), &case[1], &case[2]);
        let got = parsed(name, input);
        if !same(&got, want) {
            wrong.push(format!("{name} {input}: zod {want}, here {got}"));
        }
    }
    assert!(wrong.is_empty(), "{} differ:\n{}", wrong.len(), wrong[..wrong.len().min(10)].join("\n"));
}
