//! `server/socket-server/handlers/party.ts`: parties of up to eight, held in memory, and the queue a leader picks a
//! game from. A room for a game served here is made here; the Node hub is asked for the others, and says which is
//! which (`/internal/party-room`).

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use hmac::{Hmac, KeyInit, Mac};
use serde_json::{Value, json};
use socketioxide::socket::Sid;

use crate::hub::{Hub, Who, now, user_room};
use crate::limit::Rule;
use crate::log;
use crate::outside::Room;

/// The handler's rows of `SOCKET_RATE_LIMITS`: event, most, window in ms.
pub const RULES: &[Rule] = &[
    ("party:create", 10, 60_000),
    ("party:invite", 20, 60_000),
    ("party:accept", 20, 60_000),
    ("party:leave", 30, 60_000),
    ("party:kick", 20, 60_000),
    ("party:transfer", 20, 60_000),
    ("party:queue", 20, 60_000),
];

/// The first part of the names of its events (`family:…`).
pub const FAMILIES: &[&str] = &["party"];

const MOST_MEMBERS: usize = 8;
const INVITE_LIFETIME: u64 = 15 * 60_000;
const INVITES_PER_HOUR: usize = 30;
const NOTIFY_COOLDOWN: u64 = 10 * 60_000;
const HOUR: u64 = 60 * 60_000;
const TICKET_TTL: u64 = 60_000;
/// `PARTY_ROOM_GRACE_MS`.
const ROOM_GRACE: Duration = Duration::from_secs(5 * 60);

/// `partyGames`: each game that takes a party, and the most it seats.
pub(crate) const GAMES: &[(&str, usize)] = &[
    ("synapse-storm", 8),
    ("holdem", 6),
    ("laundry-sort", 8),
    ("gabriels-horn", 6),
    ("kowloon-knockout", 4),
    ("globeset", 8),
];

pub(crate) fn most_for(game: &str) -> Option<usize> {
    GAMES.iter().find(|(id, _)| *id == game).map(|(_, most)| *most)
}

/// Who a room is for: each one's id and name.
pub(crate) type Members = Vec<(String, Option<String>)>;

struct Seat {
    id: String,
    name: String,
    image: Option<String>,
    sid: Sid,
}

struct Party {
    leader: String,
    /// In the order they joined: the first left leads next.
    members: Vec<Seat>,
    /// Who may join, and until when. A party's id is no capability.
    invites: HashMap<String, u64>,
    kicked: HashSet<String>,
}

impl Party {
    fn has(&self, user: &str) -> bool {
        self.members.iter().any(|m| m.id == user)
    }
}

/// What it keeps in memory.
#[derive(Default)]
pub struct State {
    parties: HashMap<String, Party>,
    of: HashMap<String, String>,
    /// Kept by account: a new socket has a fresh count by event.
    sent: HashMap<String, Vec<u64>>,
    told: HashMap<(String, String), u64>,
}

impl State {
    fn take_budget(&mut self, inviter: &str, at: u64) -> bool {
        let times = self.sent.entry(inviter.to_owned()).or_default();
        times.retain(|t| at - t < HOUR);
        if times.len() >= INVITES_PER_HOUR {
            return false;
        }
        times.push(at);
        if self.sent.len() > 4_096 {
            self.sent.retain(|_, times| times.iter().any(|t| at - t < HOUR));
        }
        true
    }

    fn take_notice(&mut self, inviter: &str, target: &str, at: u64) -> bool {
        let key = (inviter.to_owned(), target.to_owned());
        if self.told.get(&key).is_some_and(|last| at - last < NOTIFY_COOLDOWN) {
            return false;
        }
        self.told.insert(key, at);
        if self.told.len() > 4_096 {
            self.told.retain(|_, t| at - *t < NOTIFY_COOLDOWN);
        }
        true
    }
}

/// The party that `user` leads, and everybody in it: what a queue takes as one entry.
pub(crate) fn led_by(hub: &Hub, user: &str) -> Option<(String, Members)> {
    let world = hub.world();
    let state = &world.games.party;
    let id = state.of.get(user)?;
    let party = state.parties.get(id).filter(|p| p.leader == user)?;
    Some((id.clone(), party.members.iter().map(|m| (m.id.clone(), Some(m.name.clone()))).collect()))
}

/// Whether they are in that party, here or at the Node hub. None when neither can say.
pub(crate) async fn is_member(hub: &Hub, party: &str, user: &str) -> Option<bool> {
    if hub.world().games.party.parties.get(party).is_some_and(|p| p.has(user)) {
        return Some(true);
    }
    hub.outside.party_member(party, user).await
}

fn room(id: &str) -> String {
    format!("party:{id}")
}

fn fail(who: &Who, message: &str) {
    who.emit("party:error", &json!({ "message": message }));
}

fn emit_state(hub: &Hub, id: &str) {
    let view = {
        let world = hub.world();
        let Some(party) = world.games.party.parties.get(id) else { return };
        let members: Vec<Value> = party
            .members
            .iter()
            .map(|m| json!({ "userId": m.id, "name": m.name, "image": m.image, "isLeader": m.id == party.leader }))
            .collect();
        json!({ "id": id, "leaderId": party.leader, "maxSize": MOST_MEMBERS, "members": members })
    };
    hub.to_room(&room(id), "party:state", &view);
}

/// `leaveParty`. `from` is the socket that asked, when it is theirs.
fn leave(hub: &Hub, user: &str, from: Option<&Who>) {
    let (id, sid, gone) = {
        let mut world = hub.world();
        let state = &mut world.games.party;
        let Some(id) = state.of.remove(user) else { return };
        let Some(party) = state.parties.get_mut(&id) else { return };
        let sid = party.members.iter().position(|m| m.id == user).map(|at| party.members.remove(at).sid);
        if party.leader == user
            && let Some(next) = party.members.first()
        {
            party.leader = next.id.clone();
        }
        let gone = party.members.is_empty();
        if gone {
            state.parties.remove(&id);
        }
        (id, sid, gone)
    };
    if let Some(sid) = sid
        && let Some(socket) = from.map(|w| w.socket.clone()).or_else(|| hub.socket(sid))
    {
        socket.leave(room(&id));
    }
    // A party's voice room must not outlive the membership that admitted them.
    hub.party_left(&id, user);
    if !gone {
        emit_state(hub, &id);
    }
}

fn new_id() -> String {
    let mut bytes = [0; 9];
    getrandom::fill(&mut bytes).unwrap_or_else(|error| panic!("no randomness: {error}"));
    let (mut at, mut time) = (now(), Vec::new());
    while at > 0 {
        time.push(char::from_digit((at % 36) as u32, 36).unwrap_or('0'));
        at /= 36;
    }
    let time: String = time.into_iter().rev().collect();
    format!("pty_{time}_{}", URL_SAFE_NO_PAD.encode(bytes))
}

/// `mintPartyTicket`, with the secret both hubs read it by. None when there is none.
pub(crate) fn ticket(party: &str, user: &str, game: &str, room: &str) -> Option<String> {
    let secret = ["PARTY_TICKET_SECRET", "INTERNAL_API_SECRET", "BETTER_AUTH_SECRET"]
        .iter()
        .find_map(|name| std::env::var(name).ok().filter(|s| !s.is_empty()))?;
    let body = json!({ "partyId": party, "userId": user, "game": game, "roomId": room, "exp": now() + TICKET_TTL });
    let payload = URL_SAFE_NO_PAD.encode(body.to_string());
    let mut mac = Hmac::<sha2::Sha256>::new_from_slice(secret.as_bytes()).ok()?;
    mac.update(payload.as_bytes());
    Some(format!("{payload}.{}", URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes())))
}

/// A room of a game served here, dropped again if nobody comes. None for any other game, or when it is full up.
pub(crate) fn local_room(hub: &Arc<Hub>, game: &str, size: usize, leader: Option<String>) -> Option<String> {
    match game {
        // It sets its own end.
        "kowloon-knockout" => super::kowloon::party_room(hub, size as u64),
        "globeset" => {
            let code = super::globeset::create_room_for_party(hub, leader)?;
            let (hub, made) = (hub.clone(), code.clone());
            tokio::spawn(async move {
                tokio::time::sleep(ROOM_GRACE).await;
                super::globeset::reap_if_empty(&hub, &made);
            });
            Some(code)
        }
        _ => None,
    }
}

/// `createRoomForParty`, wherever the game is. The members' first is the leader.
pub(crate) async fn make_room(hub: &Arc<Hub>, game: &str, members: &[(String, Option<String>)]) -> Option<String> {
    let listed: Vec<Value> = members
        .iter()
        .map(|(id, name)| match name {
            Some(name) => json!({ "userId": id, "name": name }),
            None => json!({ "userId": id }),
        })
        .collect();
    let here = || local_room(hub, game, members.len(), members.first().map(|m| m.0.clone()));
    match hub.outside.party_room(game, &listed).await {
        Room::Made(code) => Some(code),
        Room::Yours => here(),
        Room::Failed => None,
    }
}

pub async fn event(hub: &Arc<Hub>, who: Who, event: &str, data: Value) {
    if !RULES.iter().any(|rule| rule.0 == event) || !hub.allowed(&who, event) {
        return;
    }
    let user = who.user_id().to_owned();
    let name = if who.name().is_empty() { "Player".to_owned() } else { who.name().to_owned() };
    let target = data["userId"].as_str().unwrap_or_default().to_owned();
    match event {
        "party:create" => {
            if user.is_empty() {
                return fail(&who, "Sign in to start a party");
            }
            leave(hub, &user, Some(&who));
            let id = new_id();
            {
                let seat = Seat { id: user.clone(), name, image: who.image(), sid: who.sid() };
                let party = Party {
                    leader: user.clone(),
                    members: vec![seat],
                    invites: HashMap::new(),
                    kicked: HashSet::new(),
                };
                let state = &mut hub.world().games.party;
                state.parties.insert(id.clone(), party);
                state.of.insert(user.clone(), id.clone());
            }
            who.socket.join(room(&id));
            emit_state(hub, &id);
            log::info("party_created", json!({ "partyId": id, "leaderId": user }));
        }
        "party:invite" => invite(hub, &who, &user, &name, &target).await,
        "party:accept" => {
            let id = data["partyId"].as_str().unwrap_or_default().to_owned();
            if user.is_empty() || id.is_empty() {
                return;
            }
            let other = {
                let state = &mut hub.world().games.party;
                let current = state.of.get(&user).filter(|current| **current != id).is_some();
                let Some(party) = state.parties.get_mut(&id) else {
                    return fail(&who, "That party no longer exists");
                };
                if !party.has(&user) {
                    // Only a live invite gets in, and a kicked member never does.
                    let expires = party.invites.get(&user).copied();
                    if expires.is_none_or(|at| at <= now()) || party.kicked.contains(&user) {
                        if expires.is_some_and(|at| at <= now()) {
                            party.invites.remove(&user);
                        }
                        return fail(&who, "That invite has expired");
                    }
                    if party.members.len() >= MOST_MEMBERS {
                        return fail(&who, "Party is full");
                    }
                }
                party.invites.remove(&user);
                current
            };
            if other {
                leave(hub, &user, Some(&who));
            }
            {
                let state = &mut hub.world().games.party;
                let Some(party) = state.parties.get_mut(&id) else { return };
                let seat = Seat { id: user.clone(), name, image: who.image(), sid: who.sid() };
                match party.members.iter_mut().find(|m| m.id == user) {
                    Some(held) => *held = seat,
                    None => party.members.push(seat),
                }
                state.of.insert(user.clone(), id.clone());
            }
            who.socket.join(room(&id));
            emit_state(hub, &id);
        }
        "party:leave" => {
            if user.is_empty() {
                return;
            }
            leave(hub, &user, Some(&who));
            // Out of the room, so told directly.
            who.emit("party:disbanded", &json!({ "reason": "left" }));
        }
        "party:kick" => {
            let id = {
                let state = &mut hub.world().games.party;
                let Some(id) = state.of.get(&user).cloned() else { return };
                let Some(party) = state.parties.get_mut(&id) else { return };
                if party.leader != user || target == user || !party.has(&target) {
                    return;
                }
                party.kicked.insert(target.clone());
                party.invites.remove(&target);
                id
            };
            for socket in hub.sockets_in(&user_room(&target)) {
                socket.leave(room(&id));
                let _ = socket.emit("party:disbanded", &json!({ "reason": "kicked" }));
            }
            leave(hub, &target, None);
        }
        "party:transfer" => {
            let id = {
                let state = &mut hub.world().games.party;
                let Some(id) = state.of.get(&user).cloned() else { return };
                let Some(party) = state.parties.get_mut(&id) else { return };
                if party.leader != user || !party.has(&target) {
                    return;
                }
                party.leader = target;
                id
            };
            emit_state(hub, &id);
        }
        "party:queue" => queue(hub, &who, &user, data["game"].as_str().unwrap_or_default()).await,
        _ => {}
    }
}

/// Only somebody who follows the inviter can be invited, and a block either way bars it.
async fn invite(hub: &Arc<Hub>, who: &Who, user: &str, name: &str, target: &str) {
    if user.is_empty() || target.is_empty() || target == user {
        return;
    }
    let id = {
        let state = &hub.world().games.party;
        let Some((id, party)) = state.of.get(user).and_then(|id| Some((id, state.parties.get(id)?))) else {
            return fail(who, "Start a party first");
        };
        if party.members.len() >= MOST_MEMBERS {
            return fail(who, "Party is full");
        }
        // Already told: no second toast or inbox row.
        if party.invites.get(target).is_some_and(|at| *at > now()) {
            return;
        }
        id.clone()
    };
    let others = [target.to_owned()];
    let (follows, blocked) = tokio::join!(hub.store.follows(target, user), hub.store.blocked_with_any(user, &others));
    // A failed read refuses.
    if !matches!(follows, Ok(true)) || !matches!(blocked, Ok(false)) {
        return fail(who, "You can only invite people who follow you");
    }
    let at = now();
    {
        let state = &mut hub.world().games.party;
        let Some(party) = state.parties.get_mut(&id).filter(|p| p.has(user)) else { return };
        if party.kicked.contains(target) && party.leader != user {
            return fail(who, "Only the party leader can invite them back");
        }
        party.kicked.remove(target);
        if !state.take_budget(user, at) {
            return fail(who, "You have sent a lot of invites. Try again later");
        }
        if let Some(party) = state.parties.get_mut(&id) {
            party.invites.insert(target.to_owned(), at + INVITE_LIFETIME);
        }
        if !state.take_notice(user, target, at) {
            return;
        }
    }
    let told = json!({ "partyId": id, "from": { "userId": user, "name": name, "image": who.image() } });
    hub.to_user(target, "party:invited", &told);
    let (kept, target, user, name) = (hub.clone(), target.to_owned(), user.to_owned(), name.to_owned());
    hub.write("party.invite", async move { kept.store.party_invited(&target, &user, &id, &name).await });
}

async fn queue(hub: &Arc<Hub>, who: &Who, user: &str, game: &str) {
    let (id, members) = {
        let state = &hub.world().games.party;
        let Some((id, party)) = state.of.get(user).and_then(|id| Some((id, state.parties.get(id)?))) else { return };
        if party.leader != user {
            return fail(who, "Only the party leader can pick a game");
        }
        let Some(most) = most_for(game) else { return fail(who, "That game does not support parties yet") };
        if party.members.len() > most {
            return fail(who, &format!("Your party is too big for this game (max {most})"));
        }
        // The leader first: the room's host is the members' first.
        let mut members: Vec<_> = party.members.iter().map(|m| (m.id.clone(), Some(m.name.clone()))).collect();
        members.sort_by_key(|m| m.0 != user);
        (id.clone(), members)
    };
    let Some(code) = make_room(hub, game, &members).await else {
        return fail(who, "Could not create the game room");
    };
    let present: Vec<String> = {
        let state = &hub.world().games.party;
        state.parties.get(&id).map(|p| p.members.iter().map(|m| m.id.clone()).collect()).unwrap_or_default()
    };
    for member in present {
        if let Some(token) = ticket(&id, &member, game, &code) {
            hub.to_user(&member, "party:ticket", &json!({ "game": game, "roomId": code, "token": token }));
        }
    }
    log::info("party_queued", json!({ "partyId": id, "game": game, "roomId": code }));
}

pub fn disconnect(hub: &Arc<Hub>, who: &Who) {
    let user = who.user_id();
    let seated = {
        let state = &hub.world().games.party;
        let party = state.of.get(user).and_then(|id| state.parties.get(id));
        party.is_some_and(|p| p.members.iter().any(|m| m.id == user && m.sid == who.sid()))
    };
    if seated {
        leave(hub, user, Some(who));
    }
}
