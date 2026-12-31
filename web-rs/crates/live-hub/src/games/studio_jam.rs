//! `server/socket-server/handlers/studio-jam.ts`: two to four members edit one project. The hub holds the copy a late
//! joiner is given, a track is changed only by whoever holds its lock, and the schemas are `lib/studio/jam/shared.ts`.

use std::collections::HashMap;
use std::sync::Arc;

use serde_json::{Map, Value, json};
use site_api::js;
use socketioxide::socket::Sid;

use crate::hub::{Hub, Who};
use crate::limit::Rule;
use crate::rules::json_len;

/// The handler's rows of `SOCKET_RATE_LIMITS`: event, most, window in ms.
pub const RULES: &[Rule] = &[
    ("studio:jam:create", 5, 60_000),
    ("studio:jam:join", 20, 60_000),
    ("studio:jam:lock", 120, 60_000),
    ("studio:jam:unlock", 120, 60_000),
    ("studio:jam:track_set", 600, 60_000),
    ("studio:jam:track_remove", 60, 60_000),
    ("studio:jam:pattern_set", 300, 60_000),
    ("studio:jam:meta", 60, 60_000),
];

/// The first part of the names of its events (`family:…`).
pub const FAMILIES: &[&str] = &["studio"];

const MOST_MEMBERS: usize = 4;
const MOST_TRACKS: usize = 24;
const MOST_CLIPS: usize = 200;
const MOST_PATTERNS: usize = 40;
const PROJECT_CHARS: usize = 600_000;
const TRACK_CHARS: usize = 120_000;

struct Jam {
    host: String,
    project: Value,
    /// Each member's id, name and socket, in the order they came.
    members: Vec<(String, String, Sid)>,
    /// Each locked track and who holds it.
    locks: Vec<(String, String)>,
}

/// What it keeps in memory.
#[derive(Default)]
pub struct State {
    jams: HashMap<String, Jam>,
    of: HashMap<Sid, String>,
}

fn room(code: &str) -> String {
    format!("studio-jam:{code}")
}

fn peers(jam: &Jam) -> Value {
    jam.members.iter().map(|(id, name, _)| json!({ "userId": id, "name": name, "isHost": *id == jam.host })).collect()
}

fn locks(jam: &Jam) -> Value {
    Value::Object(jam.locks.iter().map(|(track, holder)| (track.clone(), json!(holder))).collect())
}

fn holder<'a>(jam: &'a Jam, track: &str) -> Option<&'a str> {
    jam.locks.iter().find(|lock| lock.0 == track).map(|lock| lock.1.as_str())
}

fn lock(jam: &mut Jam, track: &str, user: &str) {
    match jam.locks.iter_mut().find(|lock| lock.0 == track) {
        Some(lock) => user.clone_into(&mut lock.1),
        None => jam.locks.push((track.to_owned(), user.to_owned())),
    }
}

fn leave(hub: &Hub, who: &Who) {
    let mut world = hub.world();
    let state = &mut world.games.studio_jam;
    let Some(code) = state.of.remove(&who.sid()) else { return };
    who.socket.leave(room(&code));
    let user = who.user_id();
    let Some(jam) = state.jams.get_mut(&code) else { return };
    // A reconnecting member may already be on a newer socket.
    let Some(at) = jam.members.iter().position(|m| m.0 == user && m.2 == who.sid()) else { return };
    jam.members.remove(at);
    jam.locks.retain(|lock| lock.1 != user);
    if jam.members.is_empty() {
        state.jams.remove(&code);
        return;
    }
    if jam.host == user {
        // The jam ends rather than handing over the save role.
        hub.to_room(&room(&code), "studio:jam:closed", &json!({ "reason": "host-left" }));
        for member in &jam.members {
            if let Some(socket) = hub.socket(member.2) {
                socket.leave(room(&code));
            }
            state.of.remove(&member.2);
        }
        state.jams.remove(&code);
        return;
    }
    hub.to_room(&room(&code), "studio:jam:peers", &peers(jam));
    hub.to_room(&room(&code), "studio:jam:locks", &locks(jam));
}

// The schemas. Each gives back what zod would: the known keys only, but for the objects that pass the rest through.

fn id(value: Option<&Value>) -> Option<&str> {
    value?.as_str().filter(|id| (1..=64).contains(&js::len(id)))
}

/// `z.object({ id }).passthrough()`.
fn with_id(value: &Value) -> Option<&Value> {
    id(value.get("id"))?;
    Some(value)
}

fn list(value: Option<&Value>, most: usize, each: impl Fn(&Value) -> Option<Value>) -> Option<Value> {
    value?.as_array().filter(|all| all.len() <= most)?.iter().map(each).collect()
}

fn track(value: &Value) -> Option<Value> {
    let track = with_id(value.get("track")?)?;
    let clips = list(value.get("clips"), MOST_CLIPS, |clip| {
        id(clip.get("trackId"))?;
        with_id(clip).cloned()
    })?;
    Some(json!({ "track": track, "clips": clips }))
}

fn within(value: &Value, least: f64, most: f64) -> Option<Value> {
    value.as_f64().filter(|n| (least..=most).contains(n))?;
    Some(value.clone())
}

fn signature(value: &Value) -> Option<Value> {
    let parts = value.as_array().filter(|parts| parts.len() == 2)?;
    let whole = |v: &Value| v.as_f64().is_some_and(|n| n.fract() == 0.0 && (1.0..=32.0).contains(&n));
    parts.iter().all(whole).then(|| value.clone())
}

fn name(value: &Value) -> Option<Value> {
    value.as_str().filter(|n| js::len(n) <= 120)?;
    Some(value.clone())
}

type Check = fn(&Value) -> Option<Value>;

/// The four settings of a project: `jamMetaSchema` when none must be there, part of `jamProjectSchema` when all must.
fn settings(value: &Value, all: bool) -> Option<Map<String, Value>> {
    let value = value.as_object()?;
    let checks: [(&str, Check); 4] = [
        ("name", name),
        ("bpm", |v| within(v, 20.0, 400.0)),
        ("timeSignature", signature),
        ("masterVolume", |v| within(v, 0.0, 2.0)),
    ];
    let mut kept = Map::new();
    for (key, check) in checks {
        match value.get(key) {
            Some(given) => drop(kept.insert(key.to_owned(), check(given)?)),
            None if all => return None,
            None => {}
        }
    }
    Some(kept)
}

fn project(value: &Value) -> Option<Value> {
    let mut kept = settings(value, true)?;
    kept.insert("tracks".to_owned(), list(value.get("tracks"), MOST_TRACKS, track)?);
    kept.insert("patterns".to_owned(), list(value.get("patterns"), MOST_PATTERNS, |p| with_id(p).cloned())?);
    Some(Value::Object(kept))
}

fn parse(event: &str, raw: &Value) -> Option<Value> {
    match event {
        "studio:jam:create" => project(raw.get("project")?),
        "studio:jam:join" => {
            let code = raw.get("code")?.as_str()?;
            let fits = (4..=10).contains(&code.len()) && code.bytes().all(|b| b.is_ascii_alphanumeric());
            fits.then(|| json!(code))
        }
        "studio:jam:lock" | "studio:jam:unlock" | "studio:jam:track_remove" => id(raw.get("trackId")).map(|t| json!(t)),
        "studio:jam:track_set" => track(raw),
        "studio:jam:pattern_set" => with_id(raw.get("pattern")?).cloned(),
        _ => settings(raw, false).map(Value::Object),
    }
}

fn too_big(value: &Value, most: usize) -> bool {
    json_len(value).is_none_or(|size| size > most)
}

fn tracks<'a>(jam: &'a mut Jam, key: &str) -> Option<&'a mut Vec<Value>> {
    jam.project.get_mut(key)?.as_array_mut()
}

pub async fn event(hub: &Arc<Hub>, who: Who, event: &str, data: Value) {
    let user = who.user_id().to_owned();
    // Members only.
    if user.is_empty() {
        return;
    }
    if event == "studio:jam:leave" {
        return leave(hub, &who);
    }
    if !RULES.iter().any(|rule| rule.0 == event) {
        return;
    }
    let fail = |error: &str| who.ack(&json!({ "ok": false, "error": error }));
    let done = || who.ack(&json!({ "ok": true }));
    if !hub.allowed(&who, event) {
        return fail("Slow down");
    }
    let raw = if data.is_null() { json!({}) } else { data };
    let Some(parsed) = parse(event, &raw) else { return fail("Invalid payload") };
    let name = who.member.as_ref().map(|m| m.name.clone()).filter(|n| !n.is_empty());
    let name = name.unwrap_or_else(|| "Member".to_owned());

    let mut world = hub.world();
    let state = &mut world.games.studio_jam;
    let current = state.of.get(&who.sid()).cloned();

    if event == "studio:jam:create" {
        if current.is_some() {
            return fail("Already in a jam");
        }
        if too_big(&parsed, PROJECT_CHARS) {
            return fail("Project is too large to share");
        }
        let code = loop {
            let code = super::room_code();
            if !state.jams.contains_key(&code) {
                break code;
            }
        };
        let jam = Jam {
            host: user.clone(),
            project: parsed,
            members: vec![(user.clone(), name, who.sid())],
            locks: Vec::new(),
        };
        let reply = json!({
            "ok": true, "code": code, "hostUserId": user, "project": jam.project, "peers": peers(&jam), "locks": {},
        });
        state.jams.insert(code.clone(), jam);
        state.of.insert(who.sid(), code.clone());
        who.socket.join(room(&code));
        return who.ack(&reply);
    }
    if event == "studio:jam:join" {
        if current.is_some() {
            return fail("Already in a jam");
        }
        let code = parsed.as_str().unwrap_or_default().to_ascii_uppercase();
        let Some(jam) = state.jams.get_mut(&code) else { return fail("No jam with that code") };
        let full = jam.members.len() >= MOST_MEMBERS;
        match jam.members.iter_mut().find(|m| m.0 == user) {
            Some(seated) => (seated.1, seated.2) = (name, who.sid()),
            None if full => return fail("This jam is full"),
            None => jam.members.push((user.clone(), name, who.sid())),
        }
        state.of.insert(who.sid(), code.clone());
        who.socket.join(room(&code));
        hub.to_room(&room(&code), "studio:jam:peers", &peers(jam));
        return who.ack(&json!({
            "ok": true, "code": code, "hostUserId": jam.host, "project": jam.project, "peers": peers(jam),
            "locks": locks(jam),
        }));
    }

    let Some(code) = current else { return fail("Not in a jam") };
    let Some(jam) = state.jams.get_mut(&code) else { return fail("Not in a jam") };
    let told = |event: &str, data: &Value| hub.to_room(&room(&code), event, data);
    // To all but the one who did it.
    let op = |op: Value| {
        for socket in hub.sockets_in(&room(&code)) {
            if socket.id != who.sid() {
                let _ = socket.emit("studio:jam:op", &op);
            }
        }
    };
    let holds = |jam: &Jam, track: &str| holder(jam, track) == Some(user.as_str());
    match event {
        "studio:jam:lock" => {
            let track = parsed.as_str().unwrap_or_default();
            if let Some(held) = holder(jam, track).filter(|held| *held != user) {
                let other = jam.members.iter().find(|m| m.0 == held).map_or("Someone", |m| &m.1);
                return who.ack(&json!({ "ok": false, "error": "Locked", "holder": other }));
            }
            if !tracks(jam, "tracks").is_some_and(|all| all.iter().any(|t| t["track"]["id"] == parsed)) {
                return fail("No such track");
            }
            lock(jam, track, &user);
            told("studio:jam:locks", &locks(jam));
            done();
        }
        "studio:jam:unlock" => {
            let track = parsed.as_str().unwrap_or_default();
            if holds(jam, track) {
                jam.locks.retain(|lock| lock.0 != track);
                told("studio:jam:locks", &locks(jam));
            }
            done();
        }
        "studio:jam:track_set" => {
            if too_big(&parsed, TRACK_CHARS) {
                return fail("Track is too large");
            }
            let track = &parsed["track"];
            let track_id = track["id"].as_str().unwrap_or_default();
            if parsed["clips"].as_array().is_some_and(|all| all.iter().any(|c| c["trackId"] != track["id"])) {
                return fail("Invalid clips");
            }
            let held = holds(jam, track_id);
            let Some(all) = tracks(jam, "tracks") else { return fail("Internal error") };
            match all.iter().position(|t| t["track"]["id"] == track["id"]) {
                None => {
                    // A new track: its creator takes its lock.
                    if all.len() >= MOST_TRACKS {
                        return fail("Track limit reached");
                    }
                    all.push(parsed.clone());
                    lock(jam, track_id, &user);
                    told("studio:jam:locks", &locks(jam));
                }
                Some(_) if !held => return fail("Locked"),
                // The last writer wins within a track.
                Some(at) => all[at] = parsed.clone(),
            }
            op(json!({ "type": "track_set", "by": user, "track": track, "clips": parsed["clips"] }));
            done();
        }
        "studio:jam:track_remove" => {
            let track = parsed.as_str().unwrap_or_default();
            if !holds(jam, track) {
                return fail("Locked");
            }
            if let Some(all) = tracks(jam, "tracks") {
                all.retain(|t| t["track"]["id"] != parsed);
            }
            jam.locks.retain(|lock| lock.0 != track);
            told("studio:jam:locks", &locks(jam));
            op(json!({ "type": "track_remove", "by": user, "trackId": track }));
            done();
        }
        "studio:jam:pattern_set" => {
            if too_big(&parsed, TRACK_CHARS) {
                return fail("Pattern is too large");
            }
            let Some(all) = tracks(jam, "patterns") else { return fail("Internal error") };
            match all.iter().position(|p| p["id"] == parsed["id"]) {
                Some(at) => all[at] = parsed.clone(),
                None if all.len() >= MOST_PATTERNS => return fail("Pattern limit reached"),
                None => all.push(parsed.clone()),
            }
            op(json!({ "type": "pattern_set", "by": user, "pattern": parsed }));
            done();
        }
        "studio:jam:meta" => {
            if jam.host != user {
                return fail("Only the host sets tempo and name");
            }
            if let (Some(project), Some(meta)) = (jam.project.as_object_mut(), parsed.as_object()) {
                project.extend(meta.clone());
            }
            op(json!({ "type": "meta", "by": user, "meta": parsed }));
            done();
        }
        _ => {}
    }
}

pub fn disconnect(hub: &Arc<Hub>, who: &Who) {
    if !who.user_id().is_empty() {
        leave(hub, who);
    }
}
