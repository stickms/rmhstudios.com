//! Group voice calls (`server/socket-server/handlers/group-call.ts`, whose head says why each rule is so): a mesh of
//! at most eight. A ring goes to all of a person's tabs, sound's signalling to the one socket that joined, and the
//! roster to the room and to those still ringing. An ad-hoc room ends at fewer than two with nobody ringing, an open
//! one (a community's, a party's, a profile's) only when empty.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use serde_json::{Map, Value, json};
use site_api::id;
use site_api::js::At;
use socketioxide::socket::Sid;
use tokio::sync::mpsc;
use tokio::task::AbortHandle;

use crate::hub::{Busy, Hub, Who, World, now, user_room};
use crate::log;
use crate::rules::{self, Between, MAX_ICE, MAX_INVITES, MAX_PARTICIPANTS, MAX_SDP, RING_MS};
use crate::store::{RoomRow, SeatRow, Store};

/// How many of the roster ride along on `gcall:active`.
const FACES: usize = 4;
/// How long a seat is held for a socket that dropped (`PEER_GRACE_MS`).
const SEAT_GRACE: Duration = Duration::from_millis(15_000);
/// How soon one person may ring or ping the same person again.
const RING_COOLDOWN: u64 = 30_000;
const COMMUNITY_SWEEP: Duration = Duration::from_secs(60);
const PARTY_SWEEP: Duration = Duration::from_secs(5);
const PRESENCE: &str = "gcall:origin:";

/// Which refusal wins when a whole ring is refused with one reason: the most final.
const PRECEDENCE: [&str; 7] = ["blocked", "privacy", "busy", "not-member", "full", "gone", "failed"];

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Origin {
    Adhoc,
    Community,
    Party,
    Profile,
}

impl Origin {
    fn of(text: &str) -> Option<Origin> {
        match text {
            "adhoc" => Some(Origin::Adhoc),
            "community" => Some(Origin::Community),
            "party" => Some(Origin::Party),
            "profile" => Some(Origin::Profile),
            _ => None,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Origin::Adhoc => "adhoc",
            Origin::Community => "community",
            Origin::Party => "party",
            Origin::Profile => "profile",
        }
    }

    fn stored(self) -> &'static str {
        match self {
            Origin::Adhoc => "ADHOC",
            Origin::Community => "COMMUNITY",
            Origin::Party => "PARTY",
            Origin::Profile => "PROFILE",
        }
    }
}

#[derive(Clone)]
struct Peer {
    id: String,
    name: String,
    image: Option<String>,
    handle: Option<String>,
}

impl Peer {
    fn view(&self) -> Value {
        json!({ "id": self.id, "name": self.name, "image": self.image, "handle": self.handle })
    }
}

struct Seat {
    /// Tells this stay from another of the same person.
    serial: u64,
    who: Peer,
    /// The socket that joined: this person's one leg of sound. None while ringing, and while the seat is held.
    socket: Option<Sid>,
    muted: bool,
    /// None means rung and not answered.
    joined_at: Option<u64>,
}

struct Room {
    /// Tells this room from a later one on the same row.
    serial: u64,
    id: String,
    host: Peer,
    origin: Origin,
    origin_id: Option<String>,
    conversation_id: Option<String>,
    seats: Vec<Seat>,
    /// The guest list: everyone ever admitted. The roster is who is here.
    invited: HashSet<String>,
    declined_by: HashSet<String>,
    /// For those who left and came back: when they first got in, and the seconds they had been here.
    earlier: HashMap<String, (u64, u64)>,
    rings: HashMap<String, AbortHandle>,
    graces: HashMap<String, AbortHandle>,
    created_at: u64,
    started_at: u64,
    peak: usize,
    others_joined: bool,
    rung: u32,
    declined: u32,
    /// The room's writes, one after another: its own row before the rows of who was in it.
    writes: mpsc::UnboundedSender<Write>,
    /// Admissions, one at a time: two that overlapped could each see a roster without the other.
    admission: Arc<tokio::sync::Mutex<()>>,
    /// Runs on a titled room's own row, whose status it never moves.
    adopted: bool,
}

impl Room {
    fn seat(&self, user_id: &str) -> Option<&Seat> {
        self.seats.iter().find(|s| s.who.id == user_id)
    }

    fn seat_mut(&mut self, user_id: &str) -> Option<&mut Seat> {
        self.seats.iter_mut().find(|s| s.who.id == user_id)
    }

    fn joined(&self) -> usize {
        self.seats.iter().filter(|s| s.joined_at.is_some()).count()
    }

    fn view(&self, seat: &Seat) -> Value {
        json!({
            "userId": seat.who.id, "name": seat.who.name, "image": seat.who.image, "handle": seat.who.handle,
            "muted": seat.muted, "host": seat.who.id == self.host.id, "joinedAt": seat.joined_at,
        })
    }

    fn roster(&self) -> Vec<Value> {
        self.seats.iter().map(|s| self.view(s)).collect()
    }

    fn others(&self, user_id: &str) -> Vec<String> {
        self.seats.iter().map(|s| s.who.id.clone()).filter(|id| id != user_id).collect()
    }

    fn channel(&self) -> String {
        format!("gcall:{}", self.id)
    }
}

enum Write {
    Create(RoomRow),
    Peak(String, i32),
    Progress(String, i32),
    Ended(String, &'static str, At, i32),
    Seat(SeatRow),
}

async fn write(store: &Store, what: Write) -> Result<(), site_api::fail::Fail> {
    match what {
        Write::Create(room) => store.create_room(&room).await,
        Write::Peak(id, peak) => store.room_peak(&id, peak).await,
        Write::Progress(id, peak) => store.room_progress(&id, peak).await,
        Write::Ended(id, status, at, peak) => store.room_ended(&id, status, at, peak).await,
        Write::Seat(seat) => store.seat(&seat).await,
    }
}

#[derive(Default)]
pub struct Groups {
    rooms: HashMap<String, Room>,
    by_user: HashMap<String, String>,
    /// One room for one origin.
    by_origin: HashMap<(Origin, String), String>,
    last_rung: HashMap<(String, String), u64>,
    /// When the Node hub last said that somebody left a party, by a number of this hub's.
    removed: HashMap<(String, String), u64>,
}

impl Groups {
    fn recently_rang(&self, from: &str, to: &str) -> bool {
        let at = self.last_rung.get(&(from.to_owned(), to.to_owned()));
        at.is_some_and(|at| now().saturating_sub(*at) < RING_COOLDOWN)
    }

    fn note_rang(&mut self, from: &str, to: &str) {
        let at = now();
        if self.last_rung.len() > 10_000 {
            self.last_rung.retain(|_, then| at.saturating_sub(*then) < RING_COOLDOWN);
        }
        self.last_rung.insert((from.to_owned(), to.to_owned()), at);
    }

    /// The live room of that row, if it is still the same one.
    fn same(&self, id: &str, serial: u64) -> Option<&Room> {
        self.rooms.get(id).filter(|r| r.serial == serial)
    }

    fn of_origin(&self, origin: Origin, origin_id: &str) -> Option<&Room> {
        self.rooms.get(self.by_origin.get(&(origin, origin_id.to_owned()))?)
    }
}

/// Where a refused ring or join points: an open room's refusal never names it.
fn room_ref(id: &str, origin: Origin, origin_id: Option<&str>) -> Value {
    match origin {
        Origin::Adhoc => json!({ "callId": id }),
        _ => json!({ "origin": origin.name(), "originId": origin_id }),
    }
}

fn reject(who: &Who, reason: &str, operation: &str, extra: Value) {
    let mut told = Map::from_iter([("reason".to_owned(), reason.into()), ("operation".to_owned(), operation.into())]);
    if let Value::Object(extra) = extra {
        told.extend(extra);
    }
    who.emit("gcall:rejected", &Value::Object(told));
}

fn fail(who: &Who, code: &str, message: &str, call_id: &str) {
    let mut told = json!({ "code": code, "message": message });
    if !call_id.is_empty() {
        told["callId"] = call_id.into();
    }
    who.emit("gcall:error", &told);
}

/// `reportedRefusal`: `blocked` reads as `privacy`, so that the caller does not learn which it was.
fn reported(reasons: &[&'static str]) -> &'static str {
    match PRECEDENCE.iter().find(|r| reasons.contains(r)) {
        Some(&"blocked") => "privacy",
        Some(&reason) => reason,
        None => "failed",
    }
}

fn duration_since(started: u64) -> u64 {
    (now().saturating_sub(started) + 500) / 1000
}

impl Hub {
    fn persist(&self, room: &Room, what: Write) {
        self.writing.fetch_add(1, Ordering::Relaxed);
        // The writer lives as long as the room's sender.
        let _ = room.writes.send(what);
    }

    fn writer(self: &Arc<Self>) -> mpsc::UnboundedSender<Write> {
        let (send, mut receive) = mpsc::unbounded_channel();
        let hub = self.clone();
        tokio::spawn(async move {
            while let Some(what) = receive.recv().await {
                if let Err(error) = write(&hub.store, what).await {
                    log::warn("group_call_persist_failed", json!({ "error": format!("{error:?}") }));
                }
                hub.writing.fetch_sub(1, Ordering::Relaxed);
            }
        });
        send
    }

    /// Everyone on the roster: the joined through the room, the ringing through their own.
    fn tell_room(&self, room: &Room, event: &str, data: &Value) {
        self.to_room(&room.channel(), event, data);
        for seat in room.seats.iter().filter(|s| s.joined_at.is_none()) {
            self.to_user(&seat.who.id, event, data);
        }
    }

    fn tell_roster(&self, room: &Room) {
        self.tell_room(room, "gcall:roster", &json!({ "callId": room.id, "participants": room.roster() }));
    }

    fn tell_joined(&self, who: &Who, room: &Room) {
        who.emit(
            "gcall:joined",
            &json!({
                "callId": room.id, "origin": room.origin.name(), "originId": room.origin_id,
                "conversationId": room.conversation_id, "selfId": who.user_id(), "hostId": room.host.id,
                "participants": room.roster(), "startedAt": room.started_at,
            }),
        );
    }

    fn active(&self, origin: Origin, origin_id: &str, room: Option<&Room>) -> Value {
        json!({
            "origin": origin.name(), "originId": origin_id, "callId": room.map(|r| &r.id),
            "participantCount": room.map_or(0, Room::joined),
            "participants": room.map_or_else(Vec::new, |r| r.roster().into_iter().take(FACES).collect()),
        })
    }

    /// `gcall:active` to those who asked about the room's origin. Nothing for an ad-hoc one.
    fn push_active(&self, room: &Room, live: bool) {
        let (origin, Some(origin_id)) = (room.origin, &room.origin_id) else { return };
        if origin == Origin::Adhoc {
            return;
        }
        let told = self.active(origin, origin_id, live.then_some(room));
        self.to_room(&format!("{PRESENCE}{}:{origin_id}", origin.name()), "gcall:active", &told);
    }

    fn incoming(&self, room: &Room, user_id: &str) {
        let told = json!({
            "callId": room.id, "origin": room.origin.name(), "originId": room.origin_id,
            "conversationId": room.conversation_id, "from": room.host.view(), "participants": room.roster(),
            "expiresAt": now() + RING_MS,
        });
        self.to_user(user_id, "gcall:incoming", &told);
    }

    /// One person's row of the room's history. Its seconds are their own time in it.
    fn persist_seat(&self, room: &mut Room, at_seat: usize, left: bool, reason: Option<&'static str>, at: u64) {
        let seat = &room.seats[at_seat];
        let (user, joined_at) = (seat.who.id.clone(), seat.joined_at);
        let earlier = room.earlier.get(&user).copied();
        let status = rules::participant_status(
            joined_at.is_some() || earlier.is_some(),
            left || (joined_at.is_none() && earlier.is_some()),
            reason,
        );
        let stint = match joined_at {
            Some(joined) if left => (at.saturating_sub(joined) + 500) / 1000,
            _ => 0,
        };
        let seconds = earlier.map_or(0, |e| e.1) + stint;
        let first = earlier.map(|e| e.0).or(joined_at);
        if let Some(joined) = joined_at
            && left
        {
            room.earlier.insert(user.clone(), (first.unwrap_or(joined), seconds));
        }
        let row = SeatRow {
            call_id: room.id.clone(),
            user_id: user,
            status,
            joined_at: first.map(|t| At(t as i64)),
            left_at: left.then_some(At(at as i64)),
            seconds: i32::try_from(seconds).unwrap_or(i32::MAX),
        };
        self.persist(room, Write::Seat(row));
    }

    /// Takes one person off the roster. Whether the room survives is `settle`'s to say.
    fn drop_seat(&self, world: &mut World, id: &str, user_id: &str, reason: &'static str) {
        let Some(room) = world.groups.rooms.get_mut(id) else { return };
        let Some(at) = room.seats.iter().position(|s| s.who.id == user_id) else { return };
        let end = match reason {
            "declined" | "unanswered" | "failed" => reason,
            _ => "left",
        };
        self.persist_seat(room, at, true, Some(end), now());
        let seat = room.seats.remove(at);
        if let Some(grace) = room.graces.remove(user_id) {
            grace.abort();
        }
        if let Some(socket) = seat.socket.and_then(|sid| self.socket(sid)) {
            socket.leave(room.channel());
        }
        self.tell_room(room, "gcall:peer-left", &json!({ "callId": id, "userId": user_id, "reason": reason }));
        self.tell_roster(room);
        self.push_active(room, true);
        let ring = room.rings.remove(user_id);
        if world.groups.by_user.get(user_id).is_some_and(|c| c == id) {
            world.groups.by_user.remove(user_id);
        }
        world.release(user_id, id);
        // Last: this may be the very task that asks.
        if let Some(ring) = ring {
            ring.abort();
        }
    }

    /// Decides whether the room survives its roster. Only after somebody went.
    fn settle(&self, world: &mut World, id: &str) {
        let Some(room) = world.groups.rooms.get(id) else { return };
        let joined = room.joined();
        let reason = if room.origin != Origin::Adhoc {
            (joined == 0).then_some("empty")
        } else if joined >= 2 {
            None
        } else if joined == 0 {
            Some(if room.others_joined { "empty" } else { "unanswered" })
        } else if room.seats.len() > joined {
            None
        } else if room.others_joined {
            Some("empty")
        } else if room.declined > 0 && room.declined >= room.rung {
            Some("declined")
        } else {
            Some("unanswered")
        };
        if let Some(reason) = reason {
            self.end_room(world, id, reason);
        }
    }

    fn end_room(&self, world: &mut World, id: &str, reason: &'static str) {
        let Some(mut room) = world.groups.rooms.remove(id) else { return };
        let timers: Vec<AbortHandle> = room.rings.drain().chain(room.graces.drain()).map(|t| t.1).collect();
        if room.origin != Origin::Adhoc
            && let Some(origin_id) = &room.origin_id
        {
            let key = (room.origin, origin_id.clone());
            if world.groups.by_origin.get(&key).is_some_and(|c| c == id) {
                world.groups.by_origin.remove(&key);
            }
        }
        let ended = now();
        let seconds = (ended.saturating_sub(room.started_at) + 500) / 1000;
        for at in 0..room.seats.len() {
            let user = room.seats[at].who.id.clone();
            if world.groups.by_user.get(&user).is_some_and(|c| c == id) {
                world.groups.by_user.remove(&user);
            }
            world.release(&user, id);
            self.persist_seat(&mut room, at, true, Some(reason), ended);
            self.to_user(&user, "gcall:ended", &json!({ "callId": id, "reason": reason, "durationSec": seconds }));
        }
        let peak = i32::try_from(room.peak).unwrap_or(i32::MAX);
        if room.adopted {
            // A Space goes on with its text when its voice ends. Only its host ends it.
            self.persist(&room, Write::Peak(room.id.clone(), peak));
        } else {
            let status = rules::room_status(reason, room.others_joined || room.origin != Origin::Adhoc);
            self.persist(&room, Write::Ended(room.id.clone(), status, At(ended as i64), peak));
        }
        for socket in self.sockets_in(&room.channel()) {
            socket.leave(room.channel());
        }
        room.seats.clear();
        self.push_active(&room, false);
        log::info(
            "group_call_ended",
            json!({ "callId": id, "origin": room.origin.name(), "reason": reason, "durationSec": seconds }),
        );
        // Last: this may be one of them that asks.
        for timer in timers {
            timer.abort();
        }
    }

    pub fn close_adopted_room(&self, world: &mut World, id: &str) {
        if world.groups.rooms.get(id).is_some_and(|r| r.adopted) {
            self.end_room(world, id, "host-ended");
        }
    }

    /// Puts a ringing invitee on the roster. False if they are in another call by now.
    fn add_ringing(self: &Arc<Self>, world: &mut World, id: &str, peer: &Peer) -> bool {
        if !world.groups.rooms.contains_key(id) || !world.claim(&peer.id, Busy::Room, id) {
            return false;
        }
        let serial = world.serial();
        let Some(room) = world.groups.rooms.get_mut(id) else { return false };
        let seat = Seat { serial, who: peer.clone(), socket: None, muted: false, joined_at: None };
        match room.seats.iter().position(|s| s.who.id == peer.id) {
            Some(at) => room.seats[at] = seat,
            None => room.seats.push(seat),
        }
        room.invited.insert(peer.id.clone());
        room.rung += 1;
        let (hub, call, user, room_serial) = (self.clone(), id.to_owned(), peer.id.clone(), room.serial);
        let ring = tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(RING_MS)).await;
            let mut world = hub.world();
            let Some(room) = world.groups.rooms.get_mut(&call).filter(|r| r.serial == room_serial) else { return };
            if room.seat(&user).is_none_or(|s| s.joined_at.is_some()) {
                return;
            }
            // It is this task: nothing to stop.
            room.rings.remove(&user);
            hub.drop_seat(&mut world, &call, &user, "unanswered");
            hub.to_user(&user, "gcall:ended", &json!({ "callId": call, "reason": "unanswered" }));
            hub.settle(&mut world, &call);
        });
        if let Some(old) = room.rings.insert(peer.id.clone(), ring.abort_handle()) {
            old.abort();
        }
        world.groups.by_user.insert(peer.id.clone(), id.to_owned());
        if let Some(room) = world.groups.rooms.get_mut(id) {
            let at = room.seats.iter().position(|s| s.who.id == peer.id).unwrap_or_default();
            self.persist_seat(room, at, false, None, now());
        }
        true
    }

    /// Opens a room with its host already in it. None if the host is in another call by now.
    fn open_room(
        self: &Arc<Self>,
        world: &mut World,
        who: &Who,
        host: Peer,
        origin: Origin,
        origin_id: Option<String>,
        conversation_id: Option<String>,
        adopt: Option<String>,
    ) -> Option<String> {
        let adopted = adopt.is_some();
        let id = adopt.unwrap_or_else(id::uuid_v7);
        if !world.claim(&host.id, Busy::Room, &id) {
            return None;
        }
        let at = now();
        let serial = world.serial();
        let seat = Seat {
            serial: world.serial(),
            who: host.clone(),
            socket: Some(who.sid()),
            muted: false,
            joined_at: Some(at),
        };
        let mut room = Room {
            serial,
            id: id.clone(),
            host: host.clone(),
            origin,
            origin_id: origin_id.clone(),
            conversation_id: conversation_id.clone(),
            seats: vec![seat],
            invited: HashSet::from([host.id.clone()]),
            declined_by: HashSet::new(),
            earlier: HashMap::new(),
            rings: HashMap::new(),
            graces: HashMap::new(),
            created_at: at,
            started_at: at,
            peak: 1,
            others_joined: false,
            rung: 0,
            declined: 0,
            writes: self.writer(),
            admission: Arc::default(),
            adopted,
        };
        world.groups.by_user.insert(host.id.clone(), id.clone());
        if origin != Origin::Adhoc
            && let Some(origin_id) = &origin_id
        {
            world.groups.by_origin.insert((origin, origin_id.clone()), id.clone());
        }
        who.socket.join(room.channel());
        if adopted {
            self.persist(&room, Write::Peak(id.clone(), 1));
        } else {
            let of = |wanted: Origin| (origin == wanted).then(|| origin_id.clone()).flatten();
            let row = RoomRow {
                id: id.clone(),
                host_id: host.id,
                origin: origin.stored(),
                community_id: of(Origin::Community),
                party_id: of(Origin::Party),
                conversation_id,
                status: if origin == Origin::Adhoc { "RINGING" } else { "ACTIVE" },
                at: At(room.created_at as i64),
                peak: 1,
            };
            self.persist(&room, Write::Create(row));
        }
        self.persist_seat(&mut room, 0, false, None, at);
        world.groups.rooms.insert(id.clone(), room);
        Some(id)
    }

    /// A person's public face, or what the handshake said of them.
    async fn load_peer(&self, user_id: &str, name: &str, image: Option<String>) -> Peer {
        let row = self.store.person(user_id).await.unwrap_or_else(|error| {
            log::warn("group_call_peer_load_failed", json!({ "userId": user_id, "error": format!("{error:?}") }));
            None
        });
        let row = row.unwrap_or_default();
        Peer {
            id: user_id.to_owned(),
            name: row.name.unwrap_or_else(|| name.to_owned()),
            image: row.image.or(image),
            handle: row.handle,
        }
    }

    /// Whether a member of this hub's knowing has left the party since `since`.
    fn removed_since(world: &World, party: &str, user_id: &str, since: u64) -> bool {
        world.groups.removed.get(&(party.to_owned(), user_id.to_owned())).is_some_and(|at| *at > since)
    }

    /// Whether they belong to what an open room is for. A read that fails says no.
    async fn is_origin_member(&self, origin: Origin, origin_id: &str, user_id: &str) -> bool {
        match origin {
            Origin::Adhoc => false,
            Origin::Party => {
                let since = self.world().serial();
                let member = crate::games::party::is_member(self, origin_id, user_id).await == Some(true);
                member && !Self::removed_since(&self.world(), origin_id, user_id, since)
            }
            Origin::Profile => {
                let Ok(Some(host)) = self.store.profile_room_host(origin_id).await else { return false };
                host == user_id || matches!(self.store.blocked_with_any(user_id, &[host]).await, Ok(false))
            }
            Origin::Community => self.store.is_community_member(origin_id, user_id).await.unwrap_or_else(|error| {
                log::warn(
                    "group_call_membership_failed",
                    json!({ "communityId": origin_id, "error": format!("{error:?}") }),
                );
                false
            }),
        }
    }

    /// The titled live room that an open voice room should run on, if there is one.
    async fn adoptable(&self, origin: Origin, origin_id: &str) -> Option<String> {
        match origin {
            Origin::Profile => Some(origin_id.to_owned()),
            Origin::Community => {
                let id = self.store.live_space_of(origin_id).await.ok().flatten()?;
                (!self.world().groups.rooms.contains_key(&id)).then_some(id)
            }
            _ => None,
        }
    }

    /// Who of these may be rung into a room with `room_ids` in it, and why the others may not.
    async fn screen(&self, inviter: &str, invitees: &[String], room_ids: &[String]) -> (Vec<Peer>, Vec<&'static str>) {
        if invitees.is_empty() {
            return (Vec::new(), Vec::new());
        }
        // In a mesh every pair is joined, so a block with anybody in the room bars the ring as one with the inviter.
        let mut others: Vec<String> = Vec::new();
        for id in room_ids.iter().chain(invitees) {
            if id != inviter && !others.contains(id) {
                others.push(id.clone());
            }
        }
        let screen = match self.store.screen(inviter, invitees, &others, At::now()).await {
            Ok(screen) => screen,
            Err(error) => {
                log::warn("group_call_permission_failed", json!({ "error": format!("{error:?}") }));
                return (Vec::new(), invitees.iter().map(|_| "failed").collect());
            }
        };
        let mut conflicts: HashMap<&str, HashSet<&str>> = HashMap::new();
        for (a, b) in &screen.pair_blocks {
            conflicts.entry(a).or_default().insert(b);
            conflicts.entry(b).or_default().insert(a);
        }
        let mut present: HashSet<&str> = room_ids.iter().map(String::as_str).collect();
        let (mut admitted, mut refusals) = (Vec::new(), Vec::new());
        let world = self.world();
        for id in invitees {
            let Some(person) = screen.people.iter().find(|p| p.id == *id) else {
                refusals.push("failed");
                continue;
            };
            let prefs = screen.prefs.iter().find(|p| p.0 == *id);
            let verdict = rules::may_call(
                prefs.map(|p| p.1.as_str()),
                Between {
                    blocked: screen.blocked.contains(id),
                    muted: screen.muted_inviter.contains(id),
                    callee_follows: screen.follows_inviter.contains(id),
                    caller_follows: screen.followed_by_inviter.contains(id),
                },
            );
            if let Some(reason) = verdict.filter(|_| !screen.inviter_is_admin) {
                refusals.push(reason);
            } else if !rules::rings(prefs.map(|p| p.2.as_str())) {
                refusals.push("busy");
            } else if conflicts.get(id.as_str()).is_some_and(|theirs| present.iter().any(|p| theirs.contains(p))) {
                // `privacy`, never `blocked`: the block is between two others.
                refusals.push("privacy");
            } else if world.busy_with(id).is_some() {
                refusals.push("busy");
            } else if self.sockets_in(&user_room(id)).is_empty() {
                refusals.push("failed");
            } else {
                present.insert(id);
                admitted.push(Peer {
                    id: id.clone(),
                    name: person.name.clone().unwrap_or_else(|| "Someone".to_owned()),
                    image: person.image.clone(),
                    handle: person.handle.clone(),
                });
            }
        }
        (admitted, refusals)
    }

    /// Puts this socket's member into a room that is there, in turn with the room's other admissions.
    async fn enter(self: &Arc<Self>, who: &Who, id: &str, operation: &str) {
        // Where a refusal will point, read before the wait: the room may be over by the time its turn comes.
        let found = self
            .world()
            .groups
            .rooms
            .get(id)
            .map(|r| (r.admission.clone(), r.serial, room_ref(id, r.origin, r.origin_id.as_deref())));
        let Some((admission, serial, extra)) = found else { return };
        let _turn = admission.lock().await;
        self.enter_in_turn(who, id, serial, operation, extra).await;
    }

    async fn enter_in_turn(self: &Arc<Self>, who: &Who, id: &str, serial: u64, operation: &str, extra: Value) {
        let user = who.user_id().to_owned();
        // A party that they leave from here on is one they were not in.
        let since = self.world().serial();
        let (origin, origin_id, was_ringing, existing);
        {
            let world = self.world();
            // Ended while it waited its turn: nothing of it is left to read but that it is gone.
            let Some(room) = world.groups.same(id, serial) else {
                return reject(who, "gone", operation, extra);
            };
            (origin, origin_id) = (room.origin, room.origin_id.clone());
            if world.busy_with(&user).is_some_and(|held| held != id) {
                return reject(who, "busy", operation, extra);
            }
            let seat = room.seat(&user);
            was_ringing = seat.is_some_and(|s| s.joined_at.is_none());
            existing = seat.filter(|s| s.joined_at.is_some()).map(|s| (s.serial, s.socket));
        }
        let origin_key = origin_id.clone().unwrap_or_default();

        if let Some((seat_serial, socket)) = existing {
            if socket == Some(who.sid()) {
                if let Some(room) = self.world().groups.same(id, serial) {
                    self.tell_joined(who, room);
                }
                return;
            }
            // Already in from another tab, or a dropped socket's seat that was held: the leg moves. Membership is all
            // of an open room's rule, so it is asked again.
            if origin != Origin::Adhoc {
                let member = self.is_origin_member(origin, &origin_key, &user).await;
                let world = self.world();
                let same =
                    world.groups.same(id, serial).and_then(|r| r.seat(&user)).is_some_and(|s| s.serial == seat_serial);
                if !same {
                    return reject(who, "gone", operation, extra);
                }
                if !member {
                    return reject(who, "not-member", operation, extra);
                }
                if !who.socket.connected() {
                    return;
                }
            }
            let mut world = self.world();
            let Some(room) = world.groups.rooms.get_mut(id).filter(|r| r.serial == serial) else { return };
            if let Some(grace) = room.graces.remove(&user) {
                grace.abort();
            }
            let started = room.started_at;
            let channel = room.channel();
            let Some(seat) = room.seat_mut(&user) else { return };
            let previous = seat.socket.and_then(|sid| self.socket(sid));
            seat.socket = Some(who.sid());
            // The new leg's microphone starts open. Its page says again what it carries.
            seat.muted = false;
            if let Some(previous) = previous {
                previous.leave(channel.clone());
                // The old tab is told it is out, or it keeps a microphone open for a room that is gone to it.
                let told = json!({ "callId": id, "reason": "left", "durationSec": duration_since(started) });
                let _ = previous.emit("gcall:ended", &told);
            }
            self.tell_room(room, "gcall:peer-left", &json!({ "callId": id, "userId": user, "reason": "left" }));
            who.socket.join(channel);
            self.tell_joined(who, room);
            let view = room.seat(&user).map(|s| room.view(s));
            self.tell_room(room, "gcall:peer-joined", &json!({ "callId": id, "participant": view }));
            self.tell_roster(room);
            return;
        }

        if origin == Origin::Adhoc {
            // By invitation: the guest list, not the roster, so that a dropped connection can come back.
            let others = {
                let world = self.world();
                let Some(room) = world.groups.same(id, serial) else { return reject(who, "gone", operation, extra) };
                if room.seat(&user).is_none() && !room.invited.contains(&user) {
                    return reject(who, "gone", operation, extra);
                }
                room.others(&user)
            };
            // Asked again at the door: a block may be newer than the ring.
            let blocked = !others.is_empty()
                && self.store.blocked_with_any(&user, &others).await.unwrap_or_else(|error| {
                    log::warn(
                        "group_call_block_check_failed",
                        json!({ "userId": user, "error": format!("{error:?}") }),
                    );
                    true
                });
            let full = self.world().groups.same(id, serial).is_some_and(|r| r.joined() >= MAX_PARTICIPANTS);
            if blocked || full {
                return self.refuse(who, id, serial, if blocked { "privacy" } else { "full" }, operation, extra);
            }
        } else {
            let member = self.is_origin_member(origin, &origin_key, &user).await;
            let (joined, others) = {
                let world = self.world();
                let room = world.groups.same(id, serial);
                room.map_or((0, Vec::new()), |r| (r.joined(), r.others(&user)))
            };
            if !member {
                return reject(who, "not-member", operation, extra);
            }
            if joined >= MAX_PARTICIPANTS {
                return reject(who, "full", operation, extra);
            }
            // A shared community is no consent to a direct connection.
            if !others.is_empty() && !matches!(self.store.blocked_with_any(&user, &others).await, Ok(false)) {
                return reject(who, "privacy", operation, extra);
            }
        }

        let listed = self.world().groups.same(id, serial).is_some_and(|r| r.seat(&user).is_some());
        let peer = match listed {
            true => None,
            false => Some(self.load_peer(&user, who.name(), who.image()).await),
        };

        // Nothing waits from here to the roster's write.
        let mut world = self.world();
        let Some(room) = world.groups.same(id, serial) else { return reject(who, "gone", operation, extra) };
        let on_roster = room.seat(&user);
        // Rung when this began and dropped since: that invitation is over.
        if was_ringing && on_roster.is_none() {
            return reject(who, "gone", operation, extra);
        }
        if on_roster.is_some_and(|s| s.joined_at.is_some()) {
            return reject(who, "busy", operation, extra);
        }
        let Some(identity) = on_roster.map(|s| s.who.clone()).or(peer) else {
            return reject(who, "gone", operation, extra);
        };
        if room.joined() >= MAX_PARTICIPANTS {
            drop(world);
            return self.refuse(who, id, serial, "full", operation, extra);
        }
        if !who.socket.connected() {
            return;
        }
        if origin == Origin::Party && Self::removed_since(&world, &origin_key, &user, since) {
            return reject(who, "not-member", operation, extra);
        }
        if !world.claim(&user, Busy::Room, id) {
            return reject(who, "busy", operation, extra);
        }

        let at = now();
        let seat_serial = world.serial();
        let groups = &mut world.groups;
        let Some(room) = groups.rooms.get_mut(id) else { return };
        let seat =
            Seat { serial: seat_serial, who: identity, socket: Some(who.sid()), muted: false, joined_at: Some(at) };
        let place = match room.seats.iter().position(|s| s.who.id == user) {
            Some(place) => {
                room.seats[place].socket = seat.socket;
                room.seats[place].joined_at = seat.joined_at;
                place
            }
            None => {
                room.seats.push(seat);
                room.seats.len() - 1
            }
        };
        if let Some(ring) = room.rings.remove(&user) {
            ring.abort();
        }
        // An answered ring is not one to hold back: whoever rang may call straight back.
        for other in &room.seats {
            groups.last_rung.remove(&(other.who.id.clone(), user.clone()));
        }
        groups.by_user.insert(user.clone(), id.to_owned());
        room.others_joined |= user != room.host.id;
        room.peak = room.peak.max(room.joined());
        who.socket.join(room.channel());
        self.persist_seat(room, place, false, None, at);
        let peak = i32::try_from(room.peak).unwrap_or(i32::MAX);
        match room.adopted {
            true => self.persist(room, Write::Peak(id.to_owned(), peak)),
            false => self.persist(room, Write::Progress(id.to_owned(), peak)),
        }
        self.tell_joined(who, room);
        let view = room.view(&room.seats[place]);
        self.tell_room(room, "gcall:peer-joined", &json!({ "callId": id, "participant": view }));
        self.tell_roster(room);
        self.push_active(room, true);
    }

    /// A ring that the hub will not let them answer is over for the room too, or they would stay busy and ringing.
    fn refuse(&self, who: &Who, id: &str, serial: u64, reason: &str, operation: &str, extra: Value) {
        let user = who.user_id();
        let mut world = self.world();
        if let Some(room) = world.groups.rooms.get_mut(id).filter(|r| r.serial == serial)
            && room.origin == Origin::Adhoc
            && room.seat(user).is_some_and(|s| s.joined_at.is_none())
        {
            room.declined += 1;
            room.declined_by.insert(user.to_owned());
            self.drop_seat(&mut world, id, user, "declined");
            self.to_user(user, "gcall:ended", &json!({ "callId": id, "reason": "declined" }));
            self.settle(&mut world, id);
        }
        reject(who, reason, operation, extra);
    }

    pub async fn group_event(self: &Arc<Self>, who: Who, event: &str, data: Value) {
        let signed_out = match event {
            "gcall:start" => "Sign in to start a call",
            "gcall:join" => "Sign in to join a call",
            "gcall:invite" => "Sign in to invite",
            "gcall:decline" | "gcall:leave" | "gcall:end" | "gcall:lookup" => "Sign in first",
            "gcall:signal" | "gcall:ice" | "gcall:state" => "",
            _ => return,
        };
        if who.user_id().is_empty() {
            if !signed_out.is_empty() {
                fail(&who, "unauthenticated", signed_out, "");
            }
            return;
        }
        if !self.allowed(&who, event) {
            let slow = match event {
                "gcall:start" => "Too many calls — slow down",
                "gcall:join" => "Too many joins — slow down",
                "gcall:invite" => "Too many invites — slow down",
                _ => "Slow down",
            };
            // Silent for the relays and the state: answering a flood doubles it.
            if !signed_out.is_empty() {
                fail(&who, "rate-limited", slow, "");
            }
            return;
        }
        match event {
            "gcall:start" => self.start(who, data).await,
            "gcall:join" => {
                let id = rules::id(&data, "callId");
                if id.is_empty() {
                    return fail(&who, "malformed", "Missing callId", "");
                }
                if !self.world().groups.rooms.contains_key(id) {
                    return reject(&who, "gone", "join", json!({ "callId": id }));
                }
                self.enter(&who, id, "join").await;
            }
            "gcall:invite" => self.invite_more(who, data).await,
            "gcall:decline" | "gcall:leave" | "gcall:end" => self.go(&who, event, &data),
            "gcall:signal" => self.pass(&who, event, &data, MAX_SDP, "description"),
            "gcall:ice" => self.pass(&who, event, &data, MAX_ICE, "candidate"),
            "gcall:state" => self.publish(&who, &data),
            "gcall:lookup" => self.lookup(who, data).await,
            _ => {}
        }
    }

    async fn start(self: &Arc<Self>, who: Who, data: Value) {
        let user = who.user_id().to_owned();
        let Some(origin) = Origin::of(rules::text(&data, "origin")) else {
            return fail(&who, "malformed", "Unknown call origin", "");
        };
        let origin_id = rules::id(&data, "originId").to_owned();
        let conversation = rules::id(&data, "conversationId");

        if origin == Origin::Adhoc {
            let refused = |reason: &str| reject(&who, reason, "start", json!({ "origin": "adhoc", "originId": null }));
            let mut requested = rules::ids(&data, "inviteeIds", MAX_INVITES);
            requested.retain(|id| *id != user);
            if requested.is_empty() {
                return fail(&who, "malformed", "An ad-hoc call needs somebody to ring", "");
            }
            let invitees: Vec<String> = {
                let world = self.world();
                requested.into_iter().filter(|id| !world.groups.recently_rang(&user, id)).collect()
            };
            // `failed`, not `busy`: the caller is not on a call.
            if invitees.is_empty() {
                return refused("failed");
            }
            if self.world().busy_with(&user).is_some() {
                return refused("busy");
            }
            let (admitted, refusals) = self.screen(&user, &invitees, &[]).await;
            if admitted.is_empty() {
                return refused(reported(&refusals));
            }
            if self.world().busy_with(&user).is_some() {
                return refused("busy");
            }
            // The thread is echoed on every card, so it has to be one the host is in.
            let thread = match conversation {
                "" => None,
                chat => self.store.own_thread(chat, &user).await.unwrap_or(false).then(|| chat.to_owned()),
            };
            let host = self.load_peer(&user, who.name(), who.image()).await;
            if !who.socket.connected() {
                return;
            }
            let mut world = self.world();
            let Some(id) = self.open_room(&mut world, &who, host, origin, None, thread, None) else {
                return refused("busy");
            };
            // All onto the roster first, so that every card shows the whole room.
            let rung: Vec<Peer> = admitted.into_iter().filter(|p| self.add_ringing(&mut world, &id, p)).collect();
            if rung.is_empty() {
                self.end_room(&mut world, &id, "unanswered");
                return refused("busy");
            }
            if let Some(room) = world.groups.rooms.get(&id) {
                self.tell_joined(&who, room);
            }
            for peer in &rung {
                world.groups.note_rang(&user, &peer.id);
                if let Some(room) = world.groups.rooms.get(&id) {
                    self.incoming(room, &peer.id);
                }
            }
            log::info(
                "group_call_started",
                json!({ "callId": id, "origin": "adhoc", "hostId": user, "rung": rung.len() }),
            );
            return;
        }

        if origin_id.is_empty() {
            return fail(&who, "malformed", "An open room needs an origin id", "");
        }
        let refused = |reason: &str| {
            reject(&who, reason, "start", json!({ "origin": origin.name(), "originId": origin_id }));
        };
        // Starting a room that is there is joining it.
        let existing = self.world().groups.of_origin(origin, &origin_id).map(|r| r.id.clone());
        if let Some(id) = existing {
            return self.enter(&who, &id, "start").await;
        }
        if self.world().busy_with(&user).is_some() {
            return refused("busy");
        }
        let since = self.world().serial();
        if !self.is_origin_member(origin, &origin_id, &user).await {
            return refused("not-member");
        }
        let host = self.load_peer(&user, who.name(), who.image()).await;
        let adopt = self.adoptable(origin, &origin_id).await;
        // Somebody may have opened it meanwhile. Looked at after the last wait.
        let raced = self.world().groups.of_origin(origin, &origin_id).map(|r| r.id.clone());
        if let Some(id) = raced {
            return self.enter(&who, &id, "start").await;
        }
        if !who.socket.connected() {
            return;
        }
        let mut world = self.world();
        if origin == Origin::Party && Self::removed_since(&world, &origin_id, &user, since) {
            return refused("not-member");
        }
        // Another's room on the same row, between the read and here.
        let adopt = adopt.filter(|id| !world.groups.rooms.contains_key(id));
        let Some(id) = self.open_room(&mut world, &who, host, origin, Some(origin_id.clone()), None, adopt) else {
            return refused("busy");
        };
        if let Some(room) = world.groups.rooms.get(&id) {
            self.tell_joined(&who, room);
            self.push_active(room, true);
        }
        log::info(
            "group_call_started",
            json!({ "callId": id, "origin": origin.name(), "originId": origin_id, "hostId": user }),
        );
    }

    async fn invite_more(self: &Arc<Self>, who: Who, data: Value) {
        let user = who.user_id().to_owned();
        let id = rules::id(&data, "callId").to_owned();
        if id.is_empty() {
            return fail(&who, "malformed", "Missing callId", "");
        }
        let refused = |reason: &str| reject(&who, reason, "invite", json!({ "callId": id }));
        let (serial, seat_serial, origin, origin_id, admission, targets, others) = {
            let world = self.world();
            let Some(room) = world.groups.rooms.get(&id) else { return refused("gone") };
            let Some(inviter) = room.seat(&user).filter(|s| s.joined_at.is_some()) else {
                return fail(&who, "not-participant", "You are not in this call", &id);
            };
            let targets: Vec<String> = rules::ids(&data, "userIds", MAX_INVITES)
                .into_iter()
                .filter(|t| *t != user && room.seat(t).is_none() && !room.declined_by.contains(t))
                .filter(|t| !world.groups.recently_rang(&user, t))
                .collect();
            (
                room.serial,
                inviter.serial,
                room.origin,
                room.origin_id.clone().unwrap_or_default(),
                room.admission.clone(),
                targets,
                room.others(&user),
            )
        };
        // Asked again after every wait: who left while it waited must not ring people for the room.
        let still_in = |world: &World| {
            world.groups.same(&id, serial).and_then(|r| r.seat(&user)).is_some_and(|s| s.serial == seat_serial)
        };

        if origin == Origin::Adhoc {
            if targets.is_empty() {
                return refused("busy");
            }
            let _turn = admission.lock().await;
            let (space, others) = {
                let world = self.world();
                let Some(room) = world.groups.same(&id, serial) else { return refused("gone") };
                (MAX_PARTICIPANTS.saturating_sub(room.seats.len()), room.others(&user))
            };
            // Ringing people hold a place before they answer.
            if space == 0 {
                return refused("full");
            }
            let (admitted, refusals) = self.screen(&user, &targets[..targets.len().min(space)], &others).await;
            let mut world = self.world();
            if !still_in(&world) {
                return refused("gone");
            }
            if admitted.is_empty() {
                return refused(reported(&refusals));
            }
            let room = world.groups.rooms.get(&id);
            let fresh: Vec<Peer> = match room {
                Some(room) => admitted
                    .into_iter()
                    .filter(|p| room.seat(&p.id).is_none())
                    .take(MAX_PARTICIPANTS.saturating_sub(room.seats.len()))
                    .collect(),
                None => Vec::new(),
            };
            let rung: Vec<Peer> = fresh.into_iter().filter(|p| self.add_ringing(&mut world, &id, p)).collect();
            if rung.is_empty() {
                return refused("busy");
            }
            // The news of them before the cards, so that all have the same list.
            for peer in &rung {
                if let Some(room) = world.groups.rooms.get(&id) {
                    let view = room.seat(&peer.id).map(|s| room.view(s));
                    self.tell_room(room, "gcall:peer-joined", &json!({ "callId": id, "participant": view }));
                }
            }
            for peer in &rung {
                world.groups.note_rang(&user, &peer.id);
                if let Some(room) = world.groups.rooms.get(&id) {
                    self.incoming(room, &peer.id);
                }
            }
            if let Some(room) = world.groups.rooms.get(&id) {
                self.tell_roster(room);
            }
            return;
        }

        // In an open room an invite is a ping, and grants nothing. Every try starts the wait, pinged or not, or
        // asking again would show which had landed.
        {
            let mut world = self.world();
            for target in &targets {
                world.groups.note_rang(&user, target);
            }
        }
        if targets.is_empty() {
            return;
        }
        let (admitted, _) = self.screen(&user, &targets, &others).await;
        if !still_in(&self.world()) {
            return refused("gone");
        }
        let mut eligible = Vec::new();
        for peer in admitted {
            if self.is_origin_member(origin, &origin_id, &peer.id).await {
                eligible.push(peer);
            }
        }
        let world = self.world();
        if !still_in(&world) {
            return refused("gone");
        }
        // Silent whether or not anyone was pinged, so that a private place gives nothing away.
        for peer in eligible {
            if let Some(room) = world.groups.same(&id, serial) {
                self.incoming(room, &peer.id);
            }
        }
    }

    /// Decline, leave, end.
    fn go(&self, who: &Who, event: &str, data: &Value) {
        let user = who.user_id();
        let id = rules::id(data, "callId");
        let mut world = self.world();
        let Some(room) = world.groups.rooms.get_mut(id) else {
            return fail(who, "unknown-call", "That call is over", id);
        };
        let seat = room.seat(user).map(|s| s.joined_at.is_none());
        match event {
            // Only one who is ringing can decline. One who is in leaves.
            "gcall:decline" => {
                if seat != Some(true) {
                    return fail(who, "not-participant", "You are not being called", id);
                }
                room.declined += 1;
                room.declined_by.insert(user.to_owned());
                self.drop_seat(&mut world, id, user, "declined");
                self.to_user(user, "gcall:ended", &json!({ "callId": id, "reason": "declined" }));
                self.settle(&mut world, id);
            }
            "gcall:leave" => {
                let Some(ringing) = seat else { return fail(who, "not-participant", "You are not in this call", id) };
                let duration = duration_since(room.started_at);
                // Leaving a room that was only ringing you is declining it.
                if ringing {
                    room.declined += 1;
                    room.declined_by.insert(user.to_owned());
                }
                let reason = if ringing { "declined" } else { "left" };
                self.drop_seat(&mut world, id, user, reason);
                self.to_user(user, "gcall:ended", &json!({ "callId": id, "reason": reason, "durationSec": duration }));
                self.settle(&mut world, id);
            }
            _ => {
                if seat.is_none() {
                    return fail(who, "not-participant", "You are not in this call", id);
                }
                if room.host.id != user {
                    return fail(who, "not-host", "Only the host can end this call", id);
                }
                self.end_room(&mut world, id, "host-ended");
            }
        }
    }

    /// SDP and ICE, unread and size capped, to one named peer's socket, only from a joined member's own.
    fn pass(&self, who: &Who, event: &str, data: &Value, most: usize, key: &str) {
        let user = who.user_id();
        let id = rules::id(data, "callId");
        let world = self.world();
        let Some(room) = world.groups.rooms.get(id) else { return fail(who, "unknown-call", "That call is over", id) };
        if room.seat(user).is_none_or(|s| s.joined_at.is_none() || s.socket != Some(who.sid())) {
            return fail(who, "not-participant", "You are not in this call", id);
        }
        let to = rules::id(data, "to");
        let target = room.seat(to).filter(|t| t.who.id != user && t.joined_at.is_some()).and_then(|t| t.socket);
        let Some(target) = target else { return fail(who, "unknown-peer", "No such peer in this call", id) };
        let Some(body) = data.get(key).filter(|b| b.is_object() || b.is_array()) else {
            return fail(who, "malformed", &format!("Missing {key}"), id);
        };
        if key == "description" {
            let kind = rules::text(body, "type");
            if !matches!(kind, "offer" | "answer") || rules::text(body, "sdp").is_empty() {
                return fail(who, "malformed", "Malformed description", id);
            }
            // Of each pair exactly one offers.
            if (kind == "offer") != rules::should_offer(user, to) {
                return fail(who, "malformed", "Wrong side of the offer/answer rule", id);
            }
        } else if !body.get("candidate").is_some_and(Value::is_string) {
            return fail(who, "malformed", "Malformed candidate", id);
        }
        let Some(size) = rules::json_len(body) else {
            return fail(who, "malformed", &format!("Unserialisable {key}"), id);
        };
        if size > most {
            return fail(who, "too-large", &format!("{key} over {most} bytes"), id);
        }
        if let Some(target) = self.socket(target) {
            let _ = target.emit(event, &json!({ "callId": id, "from": user, key: body }));
        }
    }

    fn publish(&self, who: &Who, data: &Value) {
        let user = who.user_id();
        let id = rules::id(data, "callId");
        let mut world = self.world();
        let Some(room) = world.groups.rooms.get_mut(id) else {
            return fail(who, "unknown-call", "That call is over", id);
        };
        // Only the tab with the microphone can say whether it is muted.
        let muted = rules::truthy(data, "muted");
        match room.seat_mut(user) {
            Some(seat) if seat.joined_at.is_some() && seat.socket == Some(who.sid()) => {
                if seat.muted == muted {
                    return;
                }
                seat.muted = muted;
            }
            _ => return fail(who, "not-participant", "You are not in this call", id),
        }
        self.tell_room(room, "gcall:state", &json!({ "callId": id, "userId": user, "muted": muted }));
    }

    async fn lookup(self: &Arc<Self>, who: Who, data: Value) {
        let user = who.user_id().to_owned();
        let Some(origin) = Origin::of(rules::text(&data, "origin")).filter(|o| *o != Origin::Adhoc) else {
            return fail(&who, "malformed", "Lookup needs a community or party origin", "");
        };
        let origin_id = rules::id(&data, "originId").to_owned();
        if origin_id.is_empty() {
            return fail(&who, "malformed", "Missing originId", "");
        }
        // Answered only for members: a stranger is told what an empty room says.
        if !self.is_origin_member(origin, &origin_id, &user).await {
            return who.emit("gcall:active", &self.active(origin, &origin_id, None));
        }
        if !who.socket.connected() {
            return;
        }
        // Asking is subscribing.
        let world = self.world();
        who.socket.join(format!("{PRESENCE}{}:{origin_id}", origin.name()));
        who.emit("gcall:active", &self.active(origin, &origin_id, world.groups.of_origin(origin, &origin_id)));
    }

    /// A dropped socket. In the mesh only the joined socket counts, and its seat is held for a moment. A ring goes
    /// on while any of the person's sockets is there.
    pub fn group_disconnect(self: &Arc<Self>, who: &Who) {
        let user = who.user_id().to_owned();
        if user.is_empty() {
            return;
        }
        let mut world = self.world();
        let Some(id) = world.groups.by_user.get(&user).cloned() else { return };
        let Some(room) = world.groups.rooms.get_mut(&id) else { return };
        let room_serial = room.serial;
        let Some(seat) = room.seat_mut(&user) else { return };
        if seat.joined_at.is_none() {
            if self.sockets_in(&user_room(&user)).is_empty() {
                self.drop_seat(&mut world, &id, &user, "left");
                self.settle(&mut world, &id);
            }
            return;
        }
        if seat.socket != Some(who.sid()) {
            return;
        }
        seat.socket = None;
        let seat_serial = seat.serial;
        let (hub, call, gone) = (self.clone(), id.clone(), user.clone());
        let grace = tokio::spawn(async move {
            tokio::time::sleep(SEAT_GRACE).await;
            let mut world = hub.world();
            let Some(room) = world.groups.rooms.get_mut(&call).filter(|r| r.serial == room_serial) else { return };
            if room.seat(&gone).is_none_or(|s| s.serial != seat_serial || s.socket.is_some()) {
                return;
            }
            // It is this task: nothing to stop.
            room.graces.remove(&gone);
            let duration = duration_since(room.started_at);
            hub.drop_seat(&mut world, &call, &gone, "left");
            hub.to_user(&gone, "gcall:ended", &json!({ "callId": call, "reason": "left", "durationSec": duration }));
            hub.settle(&mut world, &call);
        });
        if let Some(old) = room.graces.insert(user, grace.abort_handle()) {
            old.abort();
        }
    }

    /// Somebody stopped being a member of an open room's origin: out of its voice room and its feed.
    fn evict(&self, world: &mut World, origin: Origin, origin_id: &str, user_id: &str) {
        let presence = format!("{PRESENCE}{}:{origin_id}", origin.name());
        for socket in self.sockets_in(&user_room(user_id)) {
            socket.leave(presence.clone());
        }
        let Some(room) = world.groups.of_origin(origin, origin_id).filter(|r| r.seat(user_id).is_some()) else {
            return;
        };
        let (id, duration) = (room.id.clone(), duration_since(room.started_at));
        self.drop_seat(world, &id, user_id, "left");
        self.to_user(user_id, "gcall:ended", &json!({ "callId": id, "reason": "left", "durationSec": duration }));
        self.settle(world, &id);
    }

    pub fn party_left(&self, party: &str, user_id: &str) {
        let mut world = self.world();
        let at = world.serial();
        if world.groups.removed.len() > 10_000 {
            world.groups.removed.clear();
        }
        world.groups.removed.insert((party.to_owned(), user_id.to_owned()), at);
        self.evict(&mut world, Origin::Party, party, user_id);
    }

    /// Those in an open room of this kind or listening to it, by its origin.
    async fn audiences(&self, origin: Origin) -> HashMap<String, Vec<String>> {
        let prefix = format!("{PRESENCE}{}:", origin.name());
        let listening: Vec<String> =
            self.io.rooms().await.unwrap_or_default().into_iter().map(|r| r.to_string()).collect();
        let mut audiences: HashMap<String, Vec<String>> = HashMap::new();
        for room in self.world().groups.rooms.values() {
            if room.origin == origin
                && let Some(id) = &room.origin_id
            {
                audiences.entry(id.clone()).or_default().extend(room.seats.iter().map(|s| s.who.id.clone()));
            }
        }
        for name in listening {
            let Some(id) = name.strip_prefix(&prefix) else { continue };
            let users = self
                .sockets_in(&name)
                .into_iter()
                .filter_map(|s| s.extensions.get::<crate::hub::Session>().and_then(|s| s.member.map(|m| m.id)));
            audiences.entry(id.to_owned()).or_default().extend(users);
        }
        for users in audiences.values_mut() {
            users.sort_unstable();
            users.dedup();
        }
        audiences
    }

    /// Takes those who are no longer members out of a community's voice room and feed. The web tier removes them and
    /// does not say. A read that fails evicts nobody.
    pub async fn sweep_communities(self: Arc<Self>) {
        loop {
            tokio::time::sleep(COMMUNITY_SWEEP).await;
            for (community, users) in self.audiences(Origin::Community).await {
                match self.store.members_among(&community, &users).await {
                    Ok(members) => {
                        let mut world = self.world();
                        for user in users.iter().filter(|u| !members.contains(*u)) {
                            self.evict(&mut world, Origin::Community, &community, user);
                        }
                    }
                    Err(error) => {
                        log::warn(
                            "group_call_membership_sweep_failed",
                            json!({ "communityId": community, "error": format!("{error:?}") }),
                        );
                    }
                }
            }
        }
    }

    /// The Node hub says when somebody leaves a party; this is for a word that never came.
    pub async fn sweep_parties(self: Arc<Self>) {
        loop {
            tokio::time::sleep(PARTY_SWEEP).await;
            for (party, users) in self.audiences(Origin::Party).await {
                for user in users {
                    if crate::games::party::is_member(&self, &party, &user).await == Some(false) {
                        self.evict(&mut self.world(), Origin::Party, &party, &user);
                    }
                }
            }
        }
    }
}
