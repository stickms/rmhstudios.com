//! `server/socket-server/handlers/vibe-room.ts`: everyone in one Activity instance in one room, the earliest of them
//! choosing the vibe, small messages relayed between them.

use std::collections::HashMap;
use std::sync::Arc;

use serde_json::{Value, json};
use site_api::js;
use socketioxide::socket::Sid;

use crate::discord::Check;
use crate::hub::{Hub, Who, now};
use crate::limit::Rule;

/// The handler's rows of `SOCKET_RATE_LIMITS`: event, most, window in ms.
pub const RULES: &[Rule] = &[
    ("vibe:room:join", 20, 60_000),
    ("vibe:room:leave", 30, 60_000),
    ("vibe:room:select", 30, 60_000),
    ("vibe:room:away", 60, 60_000),
    ("vibe:room:active", 60, 60_000),
    ("vibe:room:send", 120, 10_000),
];

/// The first part of the names of its events (`family:…`).
pub const FAMILIES: &[&str] = &["vibe"];

const MAX_MEMBERS: usize = 25;
const MAX_MESSAGE_CHARS: usize = 2048;

struct Member {
    sid: Sid,
    name: String,
    avatar: Option<String>,
    linked: bool,
    away: bool,
    joined: u64,
}

struct Room {
    serial: u64,
    slug: Option<String>,
    /// In the order they came.
    members: Vec<Member>,
}

impl Room {
    fn host(&self) -> Option<Sid> {
        self.members.iter().min_by_key(|m| m.joined).map(|m| m.sid)
    }
}

/// What it keeps in memory.
#[derive(Default)]
pub struct State {
    rooms: HashMap<String, Room>,
    /// A socket is in at most one room.
    room_of: HashMap<Sid, String>,
}

fn channel(instance: &str) -> String {
    format!("vibe:room:{instance}")
}

fn fail(who: &Who, code: &str) {
    who.emit("vibe:room:error", &json!({ "code": code }));
}

/// `[A-Za-z0-9_-]{1,most}`.
fn plain(text: &str, most: usize) -> bool {
    (1..=most).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn clean(raw: &str) -> String {
    let text: String = js::trim(raw).chars().filter(|c| !matches!(c, '<' | '>' | '&' | '"' | '\'')).collect();
    js::head(&text, 32).to_owned()
}

/// Name, picture and whether it is a site account: from the handshake only.
fn identity(who: &Who) -> Option<(String, Option<String>, bool)> {
    let or = |name: String, other: &str| if name.is_empty() { other.to_owned() } else { name };
    if let Some(member) = &who.member {
        return Some((or(clean(&member.name), "Player"), member.image.clone(), true));
    }
    let guest = who.discord.as_ref()?;
    Some((or(clean(&guest.name), "Guest"), Some(guest.avatar.clone()), false))
}

fn broadcast(hub: &Arc<Hub>, instance: &str) {
    let told = {
        let world = hub.world();
        let Some(room) = world.games.vibe_room.rooms.get(instance) else { return };
        let members: Vec<Value> = room
            .members
            .iter()
            .map(|m| {
                json!({ "sid": m.sid.to_string(), "name": m.name, "avatarUrl": m.avatar, "linked": m.linked, "away": m.away })
            })
            .collect();
        json!({
            "instanceId": instance, "slug": room.slug, "hostSid": room.host().map(|s| s.to_string()),
            "members": members,
        })
    };
    hub.to_room(&channel(instance), "vibe:room:state", &told);
}

fn leave(hub: &Arc<Hub>, who: &Who) {
    let (instance, left) = {
        let mut world = hub.world();
        let state = &mut world.games.vibe_room;
        let Some(instance) = state.room_of.remove(&who.sid()) else { return };
        who.socket.leave(channel(&instance));
        let Some(room) = state.rooms.get_mut(&instance) else { return };
        room.members.retain(|m| m.sid != who.sid());
        let left = room.members.len();
        if left == 0 {
            state.rooms.remove(&instance);
        }
        (instance, left)
    };
    if left > 0 {
        broadcast(hub, &instance);
    }
}

async fn join(hub: &Arc<Hub>, who: &Who, data: &Value) {
    let Some((name, avatar, linked)) = identity(who) else { return fail(who, "AUTH") };
    let Some(instance) = data["instanceId"].as_str().filter(|i| plain(i, 64)) else {
        return fail(who, "BAD_INSTANCE");
    };
    // A Discord socket may only join an instance that Discord says it is in.
    if let Some(discord) = &who.discord
        && hub.world().games.vibe_room.room_of.get(&who.sid()).map(String::as_str) != Some(instance)
    {
        let verdict = hub.discord.instance(&discord.discord_id, instance).await;
        if !who.socket.connected() {
            return;
        }
        if verdict == Check::Refused {
            return fail(who, "BAD_INSTANCE");
        }
    }
    let current = hub.world().games.vibe_room.room_of.get(&who.sid()).cloned();
    if current.as_deref() == Some(instance) {
        return broadcast(hub, instance);
    }
    // A full room is refused before the current one is left.
    if hub.world().games.vibe_room.rooms.get(instance).is_some_and(|r| r.members.len() >= MAX_MEMBERS) {
        return fail(who, "FULL");
    }
    if current.is_some() {
        leave(hub, who);
    }
    {
        let mut world = hub.world();
        let serial = world.serial();
        let state = &mut world.games.vibe_room;
        let room =
            state.rooms.entry(instance.to_owned()).or_insert_with(|| Room { serial, slug: None, members: Vec::new() });
        room.members.push(Member { sid: who.sid(), name, avatar, linked, away: false, joined: now() });
        state.room_of.insert(who.sid(), instance.to_owned());
    }
    who.socket.join(channel(instance));
    broadcast(hub, instance);
}

async fn select(hub: &Arc<Hub>, who: &Who, data: &Value) {
    let (instance, serial, host) = {
        let world = hub.world();
        let state = &world.games.vibe_room;
        let Some(instance) = state.room_of.get(&who.sid()) else { return };
        let Some(room) = state.rooms.get(instance) else { return };
        (instance.clone(), room.serial, room.host())
    };
    if host != Some(who.sid()) {
        return fail(who, "NOT_HOST");
    }
    let slug = match data.get("slug") {
        Some(Value::Null) => None,
        Some(Value::String(slug)) if plain(slug, 100) => Some(slug.clone()),
        _ => return fail(who, "BAD_SLUG"),
    };
    if let Some(slug) = &slug
        && !hub.store.vibe_ready(slug).await.unwrap_or(false)
    {
        return fail(who, "BAD_SLUG");
    }
    // The room or its host may have changed meanwhile.
    match hub.world().games.vibe_room.rooms.get_mut(&instance) {
        Some(room) if room.serial == serial && room.host() == Some(who.sid()) => room.slug = slug,
        _ => return,
    }
    broadcast(hub, &instance);
}

fn set_away(hub: &Arc<Hub>, who: &Who, away: bool) {
    let instance = {
        let mut world = hub.world();
        let state = &mut world.games.vibe_room;
        let Some(instance) = state.room_of.get(&who.sid()) else { return };
        let Some(room) = state.rooms.get_mut(instance) else { return };
        let Some(member) = room.members.iter_mut().find(|m| m.sid == who.sid()) else { return };
        if member.away == away {
            return;
        }
        member.away = away;
        instance.clone()
    };
    broadcast(hub, &instance);
}

fn send(hub: &Arc<Hub>, who: &Who, data: &Value) {
    let Some(instance) = hub.world().games.vibe_room.room_of.get(&who.sid()).cloned() else { return };
    let mut told = json!({ "fromSid": who.sid().to_string() });
    if let Some(data) = data.get("data") {
        let Ok(text) = js::stringify(data) else { return fail(who, "BAD_PAYLOAD") };
        if js::len(&String::from_utf8_lossy(&text)) > MAX_MESSAGE_CHARS {
            return fail(who, "TOO_LARGE");
        }
        told["data"] = data.clone();
    }
    for socket in hub.sockets_in(&channel(&instance)) {
        if socket.id != who.sid() {
            let _ = socket.emit("vibe:room:message", &told);
        }
    }
}

pub async fn event(hub: &Arc<Hub>, who: Who, event: &str, data: Value) {
    if !RULES.iter().any(|rule| rule.0 == event) {
        return;
    }
    if !hub.allowed(&who, event) {
        return fail(&who, "RATE");
    }
    match event {
        "vibe:room:join" => join(hub, &who, &data).await,
        "vibe:room:leave" => leave(hub, &who),
        "vibe:room:select" => select(hub, &who, &data).await,
        "vibe:room:away" => set_away(hub, &who, true),
        "vibe:room:active" => set_away(hub, &who, false),
        "vibe:room:send" => send(hub, &who, &data),
        _ => {}
    }
}

pub fn disconnect(hub: &Arc<Hub>, who: &Who) {
    leave(hub, who);
}
