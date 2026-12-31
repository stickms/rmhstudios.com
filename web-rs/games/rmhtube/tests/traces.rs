//! The sync maths and the link rules are the TypeScript ones: `pnpm games:traces rmhtube 4000`.

use std::path::Path;

use kit::json::Raw;
use rmhtube::engine::{
    media, party, room, sync,
    types::{Room, VideoState},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Deserialize, Serialize)]
struct State {
    out: String,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", rename_all_fields = "camelCase")]
enum Act {
    Extrapolate { state: Value, server_now: f64 },
    Newer { a: Value, b: Value },
    Accept { a: Value, b: Value, pending: Option<Value>, now: f64 },
    Plan { input: Value },
    Observe { previous: f64, current: f64, elapsed_ms: f64, rate: f64, playing: bool },
    Lead { current: f64, lead_used: f64, drift_after: f64, rate: f64 },
    Media { raw: String },
    Stamp { raw: String },
    Begin { room: Value },
    Room { action: String, payload: Value, now: f64 },
    Card { pool: Vec<String>, seed: String, user: String, called: Vec<String> },
    Pool { text: String },
    Key { url: String },
    Clock { seconds: f64 },
    Start { start: f64, now: f64 },
}

fn read<T: serde::de::DeserializeOwned>(value: &Value) -> T {
    serde_json::from_value(value.clone()).expect("the shape")
}

/// As script writes a number: a whole one without a point.
fn tidy(value: Value) -> Value {
    match value {
        Value::Number(n) => match n.as_f64() {
            Some(f) if f.fract() == 0.0 && f.abs() < 9e15 => json!(f as i64),
            _ => Value::Number(n),
        },
        Value::Array(a) => Value::Array(a.into_iter().map(tidy).collect()),
        Value::Object(o) => Value::Object(o.into_iter().map(|(k, v)| (k, tidy(v))).collect()),
        other => other,
    }
}

fn run(before: &str, act: &Act) -> Value {
    match act {
        Act::Extrapolate { state, server_now } => json!(sync::extrapolate(&read::<VideoState>(state), *server_now)),
        Act::Newer { a, b } => json!(sync::is_newer(&read(a), &read(b))),
        Act::Accept { a, b, pending, now } => {
            json!(sync::accept(&read(a), &read(b), pending.as_ref().map(read), *now))
        }
        Act::Plan { input } => json!(sync::plan(&read(input))),
        Act::Observe { previous, current, elapsed_ms, rate, playing } => {
            json!(sync::observe(*previous, *current, *elapsed_ms, *rate, *playing, 0.75))
        }
        Act::Lead { current, lead_used, drift_after, rate } => {
            json!(sync::refine_lead(*current, *lead_used, *drift_after, *rate))
        }
        Act::Media { raw } => {
            let found = media::parse(raw);
            json!({
                "native": found.as_ref().is_some_and(|m| media::native(&m.media_type, &m.url)),
                "media": found,
                "playable": media::playable(raw),
                "start": media::start_offset(raw),
                "maybeRaw": media::maybe_raw(raw),
            })
        }
        Act::Stamp { raw } => json!(media::timestamp(raw)),
        Act::Begin { room } => json!({ "room": read::<Room>(room), "said": null }),
        Act::Room { action, payload, now } => {
            // The room is the one the step before left.
            let before: Value = serde_json::from_str(before).expect("a room");
            let mut after: Room = read(&before["room"]);
            let said = if action == "REMOVE" {
                room::remove_message(&mut after, payload["messageId"].as_str().unwrap_or_default());
                None
            } else {
                let action = room::Action { kind: action.clone(), payload: Raw(payload.to_string()), seq: 1.0 };
                room::apply(&mut after, &action, *now)
            };
            let said = said.map(|s| json!({ "event": s.event, "content": s.content, "queued": s.queued }));
            json!({ "room": after, "said": said })
        }
        Act::Card { pool, seed, user, called } => match party::make_card(pool, seed, user) {
            Some(card) => json!({ "cells": card, "lines": party::completed_lines(&card, called) }),
            None => Value::Null,
        },
        Act::Pool { text } => json!(party::parse_pool(text)),
        Act::Key { url } => json!(party::media_key(url)),
        Act::Clock { seconds } => json!(party::duration(*seconds)),
        Act::Start { start, now } => {
            let (value, unit) = rmhtube::ui::relative_start(*start, *now);
            json!({ "open": party::can_join(*start, *now), "value": value, "unit": unit })
        }
    }
}

#[test]
fn every_answer_is_the_typescript_one() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/traces.jsonl");
    kit::trace::repeat(&file, |state: &State, act: &Act| Some(State { out: tidy(run(&state.out, act)).to_string() }));
}
