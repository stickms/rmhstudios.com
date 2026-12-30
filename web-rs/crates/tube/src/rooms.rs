//! `server/rmhtube/room-manager.ts`, `reconnection.ts` and `types.ts`: rooms in memory, who is in them and who may do
//! what to them.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

use indexmap::{IndexMap, IndexSet};
use serde::Serialize;
use serde_json::{Value, json};

use crate::config::{self, CHAT_HISTORY_LENGTH};
use crate::hub::{App, Hub};
use crate::pure::sync::{self, Mode, VideoState};
use crate::pure::{limit, party, text};
use crate::schema::{Presence, Settings as SettingsPatch};
use crate::sio::{Io, User};
use crate::store::{self, Write};
use crate::{js, log};

pub const ERROR: &str = "rmhtube:error";
const ROOM_ACTION: &str = "rmhtube:room:action";
const SNAPSHOT: &str = "rmhtube:room:state_snapshot";
pub const DELETED_MEMBER_NAME: &str = "Deleted user";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Host,
    Member,
}

#[derive(Clone, Debug)]
pub struct Member {
    pub user_id: String,
    pub user_name: String,
    pub avatar_url: Option<String>,
    pub socket_id: Option<String>,
    pub connected: bool,
    pub joined_at: i64,
    pub role: Role,
    pub status: Presence,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoomSettings {
    pub is_public: bool,
    pub max_members: i32,
    pub allow_member_queue: bool,
    pub allow_member_skip: bool,
    pub auto_play: bool,
    pub password: Option<String>,
    pub queue_voting: bool,
    pub auto_sort_by_votes: bool,
    pub loop_queue: bool,
    pub custom_reactions: Option<Vec<String>>,
    pub wait_for_slow_peers: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Subtitle {
    pub id: String,
    pub label: String,
    pub lang: Option<String>,
    pub cue_count: i32,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: String,
    pub url: String,
    pub media_type: String,
    pub title: String,
    pub duration: Option<f64>,
    pub thumbnail_url: Option<String>,
    pub added_by: String,
    pub added_by_name: String,
    pub added_at: i64,
    pub position: i32,
    pub live: bool,
    pub subtitles: Vec<Subtitle>,
}

/// A queue item as every broadcast has it.
#[derive(Serialize)]
pub struct BroadcastItem<'a> {
    #[serde(flatten)]
    item: &'a Item,
    votes: usize,
    voters: Vec<&'a str>,
}

/// And as a snapshot has it: whether this reader voted, and not who did.
#[derive(Serialize)]
pub struct SnapshotItem<'a> {
    #[serde(flatten)]
    item: &'a Item,
    votes: usize,
    #[serde(rename = "votedByMe")]
    voted_by_me: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatMessage {
    pub id: String,
    pub user_id: String,
    pub user_name: String,
    pub content: String,
    pub created_at: i64,
    pub reply_to_id: Option<String>,
    pub reply_to_content: Option<String>,
    pub reply_to_user_name: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub reply_to_removed: bool,
    pub mentions: Vec<String>,
    pub timestamp: Option<f64>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Banned {
    pub user_id: String,
    pub user_name: String,
    pub banned_at: i64,
    pub banned_by: String,
    pub reason: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Invite {
    pub code: String,
    pub room_id: String,
    pub created_by: String,
    pub expires_at: i64,
    pub max_uses: i64,
    pub use_count: i64,
}

#[derive(Default)]
pub struct PeerWait {
    pub stalled: IndexMap<String, i64>,
    pub started_at: Option<i64>,
    pub resume_after: bool,
    pub cooldown_until: i64,
    pub signature: String,
}

/// Messages' reactions: message, emoji, who.
pub type Reactions = HashMap<String, IndexMap<String, IndexSet<String>>>;

pub struct Room {
    /// Tells a room from another that later had its code.
    pub serial: u64,
    pub id: String,
    pub name: Option<String>,
    pub host: String,
    pub leader: String,
    /// Who was chosen to lead; control goes back to them when they return.
    pub designated: String,
    pub settings: RoomSettings,
    pub members: IndexMap<String, Member>,
    pub queue: Vec<Item>,
    /// The playing item, which may no longer be in the queue.
    pub current: Option<Item>,
    pub current_index: i64,
    pub video: VideoState,
    pub chat: Vec<ChatMessage>,
    pub skip_votes: IndexSet<String>,
    pub scheduled_for: Option<i64>,
    pub last_activity: i64,
    pub seq: u64,
    pub pinned: Option<ChatMessage>,
    /// Who is typing, and until when.
    pub typing: HashMap<String, i64>,
    pub reactions: Reactions,
    pub queue_votes: HashMap<String, IndexSet<String>>,
    pub played: Vec<Item>,
    pub banned: Vec<Banned>,
    pub invites: Vec<Invite>,
    pub peer_wait: PeerWait,
    pub party: party::State,
    /// The playing item, and who has been counted where in it.
    pub heat_taps: Option<(String, HashSet<String>)>,
}

#[derive(Serialize)]
struct MemberInfo<'a> {
    #[serde(rename = "userId")]
    user_id: &'a str,
    #[serde(rename = "userName")]
    user_name: &'a str,
    #[serde(rename = "avatarUrl")]
    avatar_url: Option<&'a str>,
    #[serde(rename = "isConnected")]
    connected: bool,
    #[serde(rename = "isHost")]
    host: bool,
    #[serde(rename = "isLeader")]
    leader: bool,
    role: Role,
    status: Presence,
}

#[derive(Serialize)]
struct WithReactions<'a> {
    #[serde(flatten)]
    message: &'a ChatMessage,
    reactions: IndexMap<&'a str, &'a IndexSet<String>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClientState<'a> {
    room_id: &'a str,
    name: Option<&'a str>,
    host_user_id: &'a str,
    leader_user_id: &'a str,
    settings: &'a RoomSettings,
    members: Vec<MemberInfo<'a>>,
    queue: Vec<SnapshotItem<'a>>,
    current_item: Option<SnapshotItem<'a>>,
    current_index: i64,
    video_state: VideoState,
    chat: Vec<WithReactions<'a>>,
    skip_votes: &'a IndexSet<String>,
    my_user_id: &'a str,
    seq: u64,
    typing_users: [&'a str; 0],
    pinned_message: Option<WithReactions<'a>>,
    played_items: Vec<SnapshotItem<'a>>,
    banned_users: &'a [Banned],
}

impl Room {
    pub fn new(id: String, serial: u64, name: Option<String>, host: String, settings: RoomSettings, now: i64) -> Room {
        Room {
            serial,
            id,
            name,
            leader: host.clone(),
            designated: host.clone(),
            host,
            settings,
            members: IndexMap::new(),
            queue: Vec::new(),
            current: None,
            current_index: -1,
            video: sync::initial(now, Mode::Vod),
            chat: Vec::new(),
            skip_votes: IndexSet::new(),
            scheduled_for: None,
            last_activity: now,
            seq: 0,
            pinned: None,
            typing: HashMap::new(),
            reactions: HashMap::new(),
            queue_votes: HashMap::new(),
            played: Vec::new(),
            banned: Vec::new(),
            invites: Vec::new(),
            peer_wait: PeerWait::default(),
            party: party::State::default(),
            heat_taps: None,
        }
    }

    pub fn connected(&self) -> usize {
        self.members.values().filter(|m| m.connected).count()
    }

    /// The longest in the room of those connected, or anybody.
    fn longest_connected(&self) -> Option<&Member> {
        let mut oldest: Option<&Member> = None;
        for member in self.members.values().filter(|m| m.connected) {
            if oldest.is_none_or(|oldest| member.joined_at < oldest.joined_at) {
                oldest = Some(member);
            }
        }
        oldest.or_else(|| self.members.values().next())
    }

    fn votes(&self, id: &str) -> Vec<&str> {
        self.queue_votes.get(id).map(|voters| voters.iter().map(String::as_str).collect()).unwrap_or_default()
    }

    pub fn item<'a>(&'a self, item: &'a Item) -> BroadcastItem<'a> {
        let voters = self.votes(&item.id);
        BroadcastItem { item, votes: voters.len(), voters }
    }

    pub fn items(&self) -> Vec<BroadcastItem<'_>> {
        self.queue.iter().map(|item| self.item(item)).collect()
    }

    fn snapshot_item<'a>(&'a self, item: &'a Item, reader: &str) -> SnapshotItem<'a> {
        let voters = self.votes(&item.id);
        SnapshotItem { item, votes: voters.len(), voted_by_me: voters.contains(&reader) }
    }

    fn with_reactions<'a>(&'a self, message: &'a ChatMessage) -> WithReactions<'a> {
        let reactions = self
            .reactions
            .get(&message.id)
            .map(|by| by.iter().map(|(emoji, users)| (emoji.as_str(), users)).collect())
            .unwrap_or_default();
        WithReactions { message, reactions }
    }

    pub fn state<'a>(&'a self, reader: &'a str, now: i64) -> ClientState<'a> {
        let members = self
            .members
            .values()
            .map(|m| MemberInfo {
                user_id: &m.user_id,
                user_name: &m.user_name,
                avatar_url: m.avatar_url.as_deref(),
                connected: m.connected,
                host: m.user_id == self.host,
                leader: m.user_id == self.leader,
                role: m.role,
                status: m.status,
            })
            .collect();
        ClientState {
            room_id: &self.id,
            name: self.name.as_deref(),
            host_user_id: &self.host,
            leader_user_id: &self.leader,
            settings: &self.settings,
            members,
            queue: self.queue.iter().map(|item| self.snapshot_item(item, reader)).collect(),
            current_item: self.current.as_ref().map(|item| self.snapshot_item(item, reader)),
            current_index: self.current_index,
            video_state: sync::reanchor(&self.video, now),
            chat: self.chat[self.chat.len().saturating_sub(CHAT_HISTORY_LENGTH)..]
                .iter()
                .map(|message| self.with_reactions(message))
                .collect(),
            skip_votes: &self.skip_votes,
            my_user_id: reader,
            seq: self.seq,
            typing_users: [],
            pinned_message: self.pinned.as_ref().map(|message| self.with_reactions(message)),
            played_items: self.played[self.played.len().saturating_sub(50)..]
                .iter()
                .map(|item| self.snapshot_item(item, reader))
                .collect(),
            // Only the host sees who is banned.
            banned_users: if self.host == reader { &self.banned } else { &[] },
        }
    }

    /// The playing item and its place in the queue change together (in Node they are one object).
    pub fn sync_current(&mut self) {
        if let Some(current) = &mut self.current
            && let Some(queued) = self.queue.iter().find(|item| item.id == current.id)
        {
            *current = queued.clone();
        }
    }

    /// Changes an item wherever it is: in the queue, or only playing.
    pub fn change_item(&mut self, id: &str, change: impl FnOnce(&mut Item)) {
        if let Some(item) = self.queue.iter_mut().find(|item| item.id == id) {
            change(item);
            self.sync_current();
        } else if let Some(current) = self.current.as_mut().filter(|current| current.id == id) {
            change(current);
        }
    }

    pub fn find_item(&self, id: &str) -> Option<&Item> {
        self.queue.iter().find(|item| item.id == id).or_else(|| self.current.as_ref().filter(|item| item.id == id))
    }

    /// The pinned message is the one in the chat, while it is there.
    pub fn sync_pinned(&mut self) {
        if let Some(pinned) = &mut self.pinned
            && let Some(message) = self.chat.iter().find(|message| message.id == pinned.id)
        {
            *pinned = message.clone();
        }
    }
}

#[derive(Serialize)]
struct Action<'a, T: Serialize + ?Sized> {
    #[serde(rename = "type")]
    kind: &'a str,
    payload: &'a T,
    seq: u64,
    timestamp: i64,
}

/// `broadcastAction`: numbered, to everybody in the room.
pub fn broadcast<T: Serialize + ?Sized>(io: &mut Io, room: &mut Room, kind: &str, payload: &T) {
    room.seq += 1;
    let action = Action { kind, payload, seq: room.seq, timestamp: js::now() };
    let args = crate::sio::args(ROOM_ACTION, &action);
    io.to_room(&room.id, args, None, action.timestamp);
}

/// The same for a payload that borrows the room.
pub fn broadcast_from(io: &mut Io, room: &mut Room, kind: &str, payload: impl FnOnce(&Room) -> Value) {
    let payload = payload(room);
    broadcast(io, room, kind, &payload);
}

pub fn refuse(io: &mut Io, sid: &str, code: &str, message: &str) {
    io.emit(sid, ERROR, &json!({ "code": code, "message": message }));
}

pub fn send_state(io: &mut Io, sid: &str, room: &Room, reader: &str) {
    io.emit(sid, SNAPSHOT, &room.state(reader, js::now()));
}

impl Hub {
    pub fn user(&self, sid: &str) -> Option<User> {
        self.io.sockets.get(sid).map(|socket| socket.user.clone())
    }

    /// The room a member is in, by its code.
    pub fn room_id_of(&self, user: &str) -> Option<String> {
        self.user_room.get(user).filter(|id| self.rooms.contains_key(*id)).cloned()
    }

    fn clear_grace(&mut self, user: &str) {
        if let Some(timer) = self.grace.remove(user) {
            timer.abort();
        }
    }

    fn clear_failover(&mut self, room: &str) {
        if let Some(timer) = self.failover.remove(room) {
            timer.abort();
        }
    }

    fn clear_empty(&mut self, room: &str) {
        if let Some(timer) = self.empty.remove(room) {
            timer.abort();
        }
    }

    pub fn restore_leader(&mut self, id: &str, user: &str) {
        let Some(room) = self.rooms.get(id) else { return };
        if room.leader == user {
            self.clear_failover(id);
            return;
        }
        let Hub { rooms, io, .. } = self;
        let Some(room) = rooms.get_mut(id) else { return };
        if room.designated != user {
            return;
        }
        let Some(member) = room.members.get(user).filter(|m| m.connected) else { return };
        let name = member.user_name.clone();
        room.leader = user.to_owned();
        let payload = json!({ "newLeaderUserId": user, "newLeaderUserName": name, "reason": "restored" });
        broadcast(io, room, "LEADER_CHANGED", &payload);
        log::info("leader_restored", json!({ "roomId": id, "userId": user }));
    }

    /// `ReconnectionHandler.attemptReconnect`: a member of a room who connects is put back in it.
    pub fn attempt_reconnect(&mut self, app: &Arc<App>, sid: &str) {
        let Some(user) = self.user(sid) else { return };
        let Some(id) = self.room_id_of(&user.id) else { return };
        if !self.rooms[&id].members.contains_key(&user.id) {
            return;
        }
        self.clear_grace(&user.id);
        // The member is pointed at the new socket before the old one is sent away.
        let Some(member) = self.rooms.get_mut(&id).and_then(|room| room.members.get_mut(&user.id)) else { return };
        let previous = member.connected.then(|| member.socket_id.clone()).flatten();
        member.socket_id = Some(sid.to_owned());
        member.connected = true;
        member.user_name = user.name.clone();
        if let Some(previous) = previous.filter(|previous| previous != sid)
            && self.io.sockets.contains_key(&previous)
        {
            refuse(&mut self.io, &previous, "DUPLICATE_SESSION", "Connected from another tab or device.");
            self.disconnect(app, &previous);
        }
        self.io.join(sid, &id);
        let Hub { rooms, io, .. } = self;
        let Some(room) = rooms.get_mut(&id) else { return };
        broadcast(io, room, "MEMBER_CONNECTED", &json!({ "userId": user.id }));
        send_state(io, sid, room, &user.id);
        self.restore_leader(&id, &user.id);
        log::info("member_reconnected", json!({ "roomId": id, "userId": user.id, "userName": user.name }));
    }

    /// The room's side of a disconnect: the member is kept for a while.
    pub fn member_dropped(&mut self, app: &Arc<App>, sid: &str, user_id: &str) {
        let Some(id) = self.room_id_of(user_id) else { return };
        let shutting_down = self.shutting_down;
        let Hub { rooms, io, .. } = self;
        let Some(room) = rooms.get_mut(&id) else { return };
        let Some(member) = room.members.get_mut(user_id) else { return };
        // A late disconnect of an old tab must not take the live one with it.
        if member.socket_id.as_deref() != Some(sid) || shutting_down {
            return;
        }
        member.connected = false;
        member.socket_id = None;
        room.last_activity = js::now();
        broadcast(io, room, "MEMBER_DISCONNECTED", &json!({ "userId": user_id }));
        let leads = room.leader == user_id;

        self.clear_grace(user_id);
        let (room_id, user) = (id.clone(), user_id.to_owned());
        let timer = app.after(Duration::from_millis(app.cfg.grace_ms), move |app, hub| {
            hub.grace.remove(&user);
            if hub.rooms.get(&room_id).and_then(|r| r.members.get(&user)).is_some_and(|m| m.connected) {
                return;
            }
            hub.remove_member(app, &room_id, &user, "grace_expired");
        });
        self.grace.insert(user_id.to_owned(), timer);

        if leads {
            self.schedule_failover(app, &id);
        }
        log::info("member_disconnected", json!({ "roomId": id, "userId": user_id, "grace": app.cfg.grace_ms }));
    }

    fn schedule_failover(&mut self, app: &Arc<App>, id: &str) {
        self.clear_failover(id);
        let Some(departed) = self.rooms.get(id).map(|room| room.leader.clone()) else { return };
        let room_id = id.to_owned();
        let timer = app.after(Duration::from_millis(app.cfg.leader_failover_ms), move |_, hub| {
            hub.failover.remove(&room_id);
            let Hub { rooms, io, .. } = hub;
            let Some(room) = rooms.get_mut(&room_id) else { return };
            if room.leader != departed || room.members.get(&departed).is_some_and(|m| m.connected) {
                return;
            }
            let host = room.members.get(&room.host).filter(|m| m.connected && m.user_id != departed);
            let Some(next) = host.or_else(|| room.longest_connected()) else { return };
            if !next.connected || next.user_id == departed {
                return;
            }
            let (user, name) = (next.user_id.clone(), next.user_name.clone());
            room.leader = user.clone();
            let payload = json!({ "newLeaderUserId": user, "newLeaderUserName": name, "reason": "failover" });
            broadcast(io, room, "LEADER_CHANGED", &payload);
            log::info("leader_failover", json!({ "roomId": room_id, "from": departed, "to": user }));
        });
        self.failover.insert(id.to_owned(), timer);
    }

    pub fn create_room(&mut self, app: &Arc<App>, sid: &str, patch: SettingsPatch, name: Option<String>) {
        let Some(user) = self.user(sid) else { return };
        // A name a moderator removed from this host's rooms in the last 30 days cannot be used again.
        let name = name.filter(|name| !name.is_empty()).map(|name| text::sanitize(&name, 64));
        match name.clone().filter(|name| !name.is_empty()) {
            None => self.finish_create(app, sid, user, patch, name),
            Some(wanted) => {
                let (app, sid) = (app.clone(), sid.to_owned());
                tokio::spawn(async move {
                    let since = js::now() - text::ROOM_NAME_REMOVED_MS;
                    let removed = store::removed_names(&app.db, &user.id, since).await;
                    let mut hub = app.lock();
                    match removed {
                        Err(error) => {
                            log::warn("removed_name_check_failed", json!({ "err": error.to_string() }));
                            refuse(&mut hub.io, &sid, "ROOM_CREATE_FAILED", "Could not create the room. Try again.");
                        }
                        Ok(removed) if text::is_removed_room_name(&wanted, &removed) => {
                            let message = "A moderator removed a room with this name. Choose another.";
                            refuse(&mut hub.io, &sid, "ROOM_NAME_REMOVED", message);
                        }
                        Ok(_) => hub.finish_create(&app, &sid, user, patch, name),
                    }
                });
            }
        }
    }

    fn finish_create(&mut self, app: &Arc<App>, sid: &str, user: User, patch: SettingsPatch, name: Option<String>) {
        if let Some(existing) = self.user_room.get(&user.id).cloned() {
            self.remove_member(app, &existing, &user.id, "left");
        }
        let mut id = js::room_code();
        for _ in 0..10 {
            if !self.rooms.contains_key(&id) {
                break;
            }
            id = js::room_code();
        }
        let settings = RoomSettings {
            is_public: patch.is_public.unwrap_or(true),
            max_members: patch.max_members.unwrap_or(config::DEFAULT_MAX_MEMBERS).min(config::ABSOLUTE_MAX_MEMBERS)
                as i32,
            allow_member_queue: patch.allow_member_queue.unwrap_or(true),
            allow_member_skip: patch.allow_member_skip.unwrap_or(true),
            auto_play: patch.auto_play.unwrap_or(true),
            password: patch.password.flatten(),
            queue_voting: patch.queue_voting.unwrap_or(false),
            auto_sort_by_votes: patch.auto_sort_by_votes.unwrap_or(false),
            loop_queue: patch.loop_queue.unwrap_or(false),
            custom_reactions: patch.custom_reactions.flatten(),
            wait_for_slow_peers: patch.wait_for_slow_peers.unwrap_or(true),
        };
        let now = js::now();
        self.serial += 1;
        let mut room = Room::new(id.clone(), self.serial, name, user.id.clone(), settings, now);
        room.members.insert(
            user.id.clone(),
            Member {
                user_id: user.id.clone(),
                user_name: user.name.clone(),
                avatar_url: user.avatar.clone(),
                socket_id: Some(sid.to_owned()),
                connected: true,
                joined_at: now,
                role: Role::Host,
                status: Presence::Watching,
            },
        );
        app.write(Write::RoomCreate {
            id: id.clone(),
            name: room.name.clone(),
            host: user.id.clone(),
            settings: room.settings.clone(),
        });
        self.rooms.insert(id.clone(), room);
        self.user_room.insert(user.id.clone(), id.clone());
        self.io.join(sid, &id);
        self.stats_room_created(app, &user.id);
        self.io.emit(sid, "rmhtube:room:created", &json!({ "roomId": id }));
        send_state(&mut self.io, sid, &self.rooms[&id], &user.id);
        log::info("room_created", json!({ "roomId": id, "userId": user.id, "userName": user.name }));
    }

    pub fn join_room(&mut self, app: &Arc<App>, sid: &str, room_id: String, password: Option<String>) {
        let Some(user) = self.user(sid) else { return };
        // `toUpperCase` of letters and digits.
        let id = room_id.to_ascii_uppercase();

        if let Some(existing) = self.user_room.get(&user.id).cloned() {
            if existing == id {
                // The same room: a refresh, a navigation, a reconnect.
                if self.rooms.get(&id).is_some_and(|room| room.members.contains_key(&user.id)) {
                    self.clear_grace(&user.id);
                    let now = js::now();
                    let Some(room) = self.rooms.get_mut(&id) else { return };
                    room.last_activity = now;
                    if let Some(member) = room.members.get_mut(&user.id) {
                        member.socket_id = Some(sid.to_owned());
                        member.connected = true;
                    }
                    self.io.join(sid, &id);
                    let Hub { rooms, io, .. } = self;
                    let Some(room) = rooms.get_mut(&id) else { return };
                    send_state(io, sid, room, &user.id);
                    broadcast(io, room, "MEMBER_CONNECTED", &json!({ "userId": user.id }));
                    self.restore_leader(&id, &user.id);
                    log::info("member_rejoined", json!({ "roomId": id, "userId": user.id, "userName": user.name }));
                    return;
                }
                self.user_room.remove(&user.id);
            } else {
                self.remove_member(app, &existing, &user.id, "left");
            }
        }

        match self.rooms.get(&id).map(|room| room.scheduled_for.is_some()) {
            // A host may have changed a watch party's name or time on the web since it was loaded.
            Some(true) => {
                let (app, sid) = (app.clone(), sid.to_owned());
                tokio::spawn(async move {
                    app.refresh_scheduled(vec![id.clone()]).await;
                    app.lock().finish_join(&app, &sid, &id, password, user);
                });
            }
            Some(false) => self.finish_join(app, sid, &id, password, user),
            None => {
                let (app, sid) = (app.clone(), sid.to_owned());
                tokio::spawn(async move {
                    match app.load_room(&id).await {
                        Ok(()) => app.lock().finish_join(&app, &sid, &id, password, user),
                        Err(error) => {
                            log::error("room_load_failed", json!({ "roomId": id, "error": error.to_string() }))
                        }
                    }
                });
            }
        }
    }

    fn finish_join(&mut self, app: &Arc<App>, sid: &str, id: &str, password: Option<String>, user: User) {
        // Gone while the room was being read: nobody to let in.
        if !self.io.sockets.contains_key(sid) {
            return;
        }
        let Some(room) = self.rooms.get(id) else {
            let body = json!({ "code": "ROOM_NOT_FOUND", "message": "Room not found.", "roomId": id });
            self.io.emit(sid, ERROR, &body);
            return;
        };
        if room.banned.iter().any(|b| b.user_id == user.id) {
            refuse(&mut self.io, sid, "BANNED", "You are banned from this room.");
            return;
        }
        if let Some(wanted) = room.settings.password.as_deref().filter(|p| !p.is_empty()) {
            let guess = password.as_deref().unwrap_or("");
            match self.guard.attempt(wanted, guess, &room.id, &user.id, sid, js::now()) {
                limit::Verdict::RateLimited => {
                    let message = "Too many password attempts. Try again in a few minutes.";
                    refuse(&mut self.io, sid, "RATE_LIMITED", message);
                    return;
                }
                limit::Verdict::Wrong => {
                    refuse(&mut self.io, sid, "WRONG_PASSWORD", "Incorrect room password.");
                    return;
                }
                limit::Verdict::Ok => {}
            }
        }
        if room.connected() as i64 >= i64::from(room.settings.max_members) {
            refuse(&mut self.io, sid, "ROOM_FULL", "Room is full.");
            return;
        }

        let now = js::now();
        self.clear_empty(id);
        let Some(room) = self.rooms.get_mut(id) else { return };
        let returning_host = room.host == user.id;
        // With the leader away, the newcomer takes playback. Ownership does not move.
        let takes_control = !room.members.get(&room.leader).is_some_and(|m| m.connected);
        room.members.insert(
            user.id.clone(),
            Member {
                user_id: user.id.clone(),
                user_name: user.name.clone(),
                avatar_url: user.avatar.clone(),
                socket_id: Some(sid.to_owned()),
                connected: true,
                joined_at: now,
                role: if returning_host { Role::Host } else { Role::Member },
                status: Presence::Watching,
            },
        );
        if takes_control {
            room.leader = user.id.clone();
        }
        room.last_activity = now;
        self.user_room.insert(user.id.clone(), id.to_owned());
        self.io.join(sid, id);
        self.stats_member_joined(app, id, &user.id);
        app.write(Write::MemberJoin { room: id.to_owned(), user: user.id.clone() });

        let Hub { rooms, io, .. } = self;
        let Some(room) = rooms.get_mut(id) else { return };
        let joined = json!({ "userId": user.id, "userName": user.name, "avatarUrl": user.avatar });
        broadcast(io, room, "MEMBER_JOINED", &joined);
        if takes_control {
            let payload = json!({ "newLeaderUserId": user.id, "newLeaderUserName": user.name, "reason": "failover" });
            broadcast(io, room, "LEADER_CHANGED", &payload);
        } else {
            self.restore_leader(id, &user.id);
        }
        if let Some(room) = self.rooms.get(id) {
            send_state(&mut self.io, sid, room, &user.id);
        }
        log::info("member_joined", json!({ "roomId": id, "userId": user.id, "userName": user.name }));
    }

    pub fn leave_room(&mut self, app: &Arc<App>, sid: &str) {
        let Some(user) = self.user(sid) else { return };
        let Some(id) = self.user_room.get(&user.id).cloned() else { return };
        self.remove_member(app, &id, &user.id, "left");
        self.io.leave(sid, &id);
    }

    pub fn remove_member(&mut self, app: &Arc<App>, id: &str, user: &str, reason: &str) {
        let Some(socket_id) = self.rooms.get(id).and_then(|room| room.members.get(user)).map(|m| m.socket_id.clone())
        else {
            return;
        };
        self.clear_grace(user);
        if let Some(sid) = socket_id {
            self.io.leave(&sid, id);
        }
        let Some(room) = self.rooms.get_mut(id) else { return };
        room.members.shift_remove(user);
        room.last_activity = js::now();
        let empty = room.members.is_empty();
        self.user_room.remove(user);
        app.write(Write::MemberLeave { room: id.to_owned(), user: user.to_owned() });

        if empty {
            self.clear_empty(id);
            let room_id = id.to_owned();
            let timer = app.after(Duration::from_millis(app.cfg.empty_timeout_ms as u64), move |app, hub| {
                hub.empty.remove(&room_id);
                if hub.rooms.get(&room_id).is_some_and(|room| room.members.is_empty()) {
                    hub.disband(app, &room_id, "empty");
                }
            });
            self.empty.insert(id.to_owned(), timer);
            return;
        }

        let Hub { rooms, io, .. } = self;
        let Some(room) = rooms.get_mut(id) else { return };
        let kind = if reason == "kicked" { "MEMBER_KICKED" } else { "MEMBER_LEFT" };
        broadcast(io, room, kind, &json!({ "userId": user }));

        if user == room.host {
            let next = room.longest_connected().map(|m| (m.user_id.clone(), m.user_name.clone()));
            if let Some((next, name)) = next {
                room.host = next.clone();
                if let Some(member) = room.members.get_mut(&next) {
                    member.role = Role::Host;
                }
                room.leader = next.clone();
                room.designated = next.clone();
                let payload = json!({ "newHostUserId": next, "newHostUserName": name, "newLeaderUserId": next });
                broadcast(io, room, "HOST_TRANSFERRED", &payload);
                app.write(Write::HostTransfer { room: id.to_owned(), host: next });
            }
        } else if user == room.leader {
            let host = room.members.get(&room.host).filter(|m| m.connected);
            let next = host.or_else(|| room.longest_connected()).map(|m| (m.user_id.clone(), m.user_name.clone()));
            if let Some((next, name)) = next {
                room.leader = next.clone();
                room.designated = next.clone();
                let payload = json!({ "newLeaderUserId": next, "newLeaderUserName": name });
                broadcast(io, room, "LEADER_CHANGED", &payload);
            }
        }
        log::info("member_removed", json!({ "roomId": id, "userId": user, "reason": reason }));
    }

    /// The room of this socket's member, if they are its host. Says `refusal` when they are not.
    fn hosted(&mut self, sid: &str, refusal: &str) -> Option<(User, String)> {
        let user = self.user(sid)?;
        let id = self.room_id_of(&user.id)?;
        if self.rooms[&id].host != user.id {
            refuse(&mut self.io, sid, "NOT_HOST", refusal);
            return None;
        }
        Some((user, id))
    }

    pub fn kick(&mut self, app: &Arc<App>, sid: &str, target: &str) {
        let Some((user, id)) = self.hosted(sid, "Only the host can kick members.") else { return };
        let Some(member) = self.rooms[&id].members.get(target) else { return };
        if target == user.id {
            return;
        }
        if let Some(socket) = &member.socket_id {
            self.io.emit_bare(socket, "rmhtube:room:kicked");
        }
        self.remove_member(app, &id, target, "kicked");
    }

    pub fn transfer_host(&mut self, app: &Arc<App>, sid: &str, target: &str) {
        let Some(user) = self.user(sid) else { return };
        // Said also of a room that is gone, as in Node; not to one who is in none.
        let Some(id) = self.user_room.get(&user.id).cloned() else { return };
        if self.rooms.get(&id).is_none_or(|room| room.host != user.id) {
            refuse(&mut self.io, sid, "NOT_HOST", "Only the host can transfer host.");
            return;
        }
        let Hub { rooms, io, .. } = self;
        let Some(room) = rooms.get_mut(&id) else { return };
        let Some(name) = room.members.get(target).map(|m| m.user_name.clone()) else { return };
        if let Some(old) = room.members.get_mut(&user.id) {
            old.role = Role::Member;
        }
        if let Some(new) = room.members.get_mut(target) {
            new.role = Role::Host;
        }
        room.host = target.to_owned();
        room.leader = target.to_owned();
        room.designated = target.to_owned();
        let payload = json!({ "newHostUserId": target, "newHostUserName": name, "newLeaderUserId": target });
        broadcast(io, room, "HOST_TRANSFERRED", &payload);
        app.write(Write::HostTransfer { room: id, host: target.to_owned() });
    }

    pub fn update_settings(&mut self, app: &Arc<App>, sid: &str, patch: SettingsPatch) {
        let Some(user) = self.user(sid) else { return };
        let Some(id) = self.user_room.get(&user.id).cloned() else { return };
        if self.rooms.get(&id).is_none_or(|room| room.host != user.id) {
            refuse(&mut self.io, sid, "NOT_HOST", "Only the host can update settings.");
            return;
        }
        let Hub { rooms, io, .. } = self;
        let Some(room) = rooms.get_mut(&id) else { return };
        let s = &mut room.settings;
        s.is_public = patch.is_public.unwrap_or(s.is_public);
        if let Some(most) = patch.max_members {
            s.max_members = most.min(config::ABSOLUTE_MAX_MEMBERS) as i32;
        }
        s.allow_member_queue = patch.allow_member_queue.unwrap_or(s.allow_member_queue);
        s.allow_member_skip = patch.allow_member_skip.unwrap_or(s.allow_member_skip);
        s.auto_play = patch.auto_play.unwrap_or(s.auto_play);
        if let Some(password) = patch.password {
            s.password = password;
        }
        s.queue_voting = patch.queue_voting.unwrap_or(s.queue_voting);
        s.auto_sort_by_votes = patch.auto_sort_by_votes.unwrap_or(s.auto_sort_by_votes);
        s.loop_queue = patch.loop_queue.unwrap_or(s.loop_queue);
        if let Some(custom) = patch.custom_reactions {
            s.custom_reactions = custom;
        }
        s.wait_for_slow_peers = patch.wait_for_slow_peers.unwrap_or(s.wait_for_slow_peers);
        room.last_activity = js::now();
        let settings = room.settings.clone();
        broadcast(io, room, "SETTINGS_UPDATED", &settings);
        app.write(Write::Settings { room: id, settings });
    }

    pub fn set_leader(&mut self, sid: &str, target: &str) {
        let Some(user) = self.user(sid) else { return };
        let Some(id) = self.room_id_of(&user.id) else { return };
        let room = &self.rooms[&id];
        if room.leader != user.id && room.host != user.id {
            refuse(&mut self.io, sid, "NOT_LEADER", "Only the current leader or host can transfer leadership.");
            return;
        }
        let Some(member) = room.members.get(target) else { return };
        let name = member.user_name.clone();
        if !member.connected {
            refuse(&mut self.io, sid, "NOT_CONNECTED", &format!("{name} is not connected right now."));
            return;
        }
        if room.leader == target {
            return;
        }
        self.clear_failover(&id);
        let Hub { rooms, io, .. } = self;
        let Some(room) = rooms.get_mut(&id) else { return };
        room.leader = target.to_owned();
        room.designated = target.to_owned();
        room.last_activity = js::now();
        broadcast(io, room, "LEADER_CHANGED", &json!({ "newLeaderUserId": target, "newLeaderUserName": name }));
        log::info("leader_changed", json!({ "roomId": id, "newLeaderUserId": target, "byUserId": user.id }));
    }

    pub fn request_control(&mut self, sid: &str) {
        let Some(user) = self.user(sid) else { return };
        let Some(id) = self.room_id_of(&user.id) else { return };
        let Hub { rooms, io, .. } = self;
        let Some(room) = rooms.get_mut(&id) else { return };
        if room.leader == user.id {
            return;
        }
        let Some(name) = room.members.get(&user.id).filter(|m| m.connected).map(|m| m.user_name.clone()) else {
            return;
        };
        broadcast(io, room, "CONTROL_REQUESTED", &json!({ "userId": user.id, "userName": name }));
    }

    pub fn ban(&mut self, app: &Arc<App>, sid: &str, target: &str, reason: Option<String>) {
        let Some((user, id)) = self.hosted(sid, "Only the host can ban members.") else { return };
        if target == user.id {
            return;
        }
        let Some(room) = self.rooms.get_mut(&id) else { return };
        if room.banned.iter().any(|b| b.user_id == target) {
            refuse(&mut self.io, sid, "INVALID_PAYLOAD", "User is already banned.");
            return;
        }
        let member = room.members.get(target);
        let name = member.map_or_else(|| "Unknown".to_owned(), |m| m.user_name.clone());
        let socket = member.and_then(|m| m.socket_id.clone());
        let is_member = member.is_some();
        room.banned.push(Banned {
            user_id: target.to_owned(),
            user_name: name.clone(),
            banned_at: js::now(),
            banned_by: user.id.clone(),
            reason: reason.clone(),
        });
        if let Some(socket) = socket {
            self.io.emit(&socket, "rmhtube:room:kicked", &json!({ "reason": "banned" }));
        }
        if is_member {
            self.remove_member(app, &id, target, "kicked");
        }
        let Hub { rooms, io, .. } = self;
        let Some(room) = rooms.get_mut(&id) else { return };
        broadcast(io, room, "MEMBER_BANNED", &json!({ "userId": target, "userName": name, "reason": reason }));
        room.last_activity = js::now();
        log::info("member_banned", json!({ "roomId": id, "targetUserId": target, "byUserId": user.id }));
    }

    pub fn unban(&mut self, sid: &str, target: &str) {
        let Some((user, id)) = self.hosted(sid, "Only the host can unban members.") else { return };
        let Hub { rooms, io, .. } = self;
        let Some(room) = rooms.get_mut(&id) else { return };
        let Some(at) = room.banned.iter().position(|b| b.user_id == target) else {
            refuse(io, sid, "INVALID_PAYLOAD", "User is not banned.");
            return;
        };
        let banned = room.banned.remove(at);
        broadcast(io, room, "MEMBER_UNBANNED", &json!({ "userId": target, "userName": banned.user_name }));
        room.last_activity = js::now();
        log::info("member_unbanned", json!({ "roomId": id, "targetUserId": target, "byUserId": user.id }));
    }

    pub fn create_invite(&mut self, sid: &str, expires_in: &str, max_uses: i64) {
        let Some((user, id)) = self.hosted(sid, "Only the host can create invites.") else { return };
        let Some(room) = self.rooms.get_mut(&id) else { return };
        if room.invites.len() >= 10 {
            refuse(&mut self.io, sid, "INVALID_PAYLOAD", "Maximum of 10 active invites reached.");
            return;
        }
        const HOUR: i64 = 60 * 60 * 1000;
        let ttl = match expires_in {
            "1h" => HOUR,
            "6h" => 6 * HOUR,
            "7d" => 7 * 24 * HOUR,
            "never" => 0,
            _ => 24 * HOUR,
        };
        let now = js::now();
        let invite = Invite {
            code: js::nanoid(8),
            room_id: id.clone(),
            created_by: user.id.clone(),
            expires_at: if ttl == 0 { 0 } else { now + ttl },
            max_uses,
            use_count: 0,
        };
        self.io.emit(sid, "rmhtube:room:invite_created", &invite);
        log::info("invite_created", json!({ "roomId": id, "code": invite.code, "byUserId": user.id }));
        room.invites.push(invite);
        room.last_activity = now;
    }

    pub fn set_status(&mut self, sid: &str, status: Presence) {
        let Some(user) = self.user(sid) else { return };
        let Some(id) = self.room_id_of(&user.id) else { return };
        let Hub { rooms, io, .. } = self;
        let Some(room) = rooms.get_mut(&id) else { return };
        let Some(member) = room.members.get_mut(&user.id) else { return };
        member.status = status;
        room.last_activity = js::now();
        broadcast(io, room, "MEMBER_STATUS_CHANGED", &json!({ "userId": user.id, "status": status }));
    }

    pub fn browse(&mut self, app: &Arc<App>, sid: &str, most: usize) {
        let scheduled: Vec<String> =
            self.rooms.values().filter(|r| r.scheduled_for.is_some()).map(|r| r.id.clone()).collect();
        if scheduled.is_empty() {
            self.send_browse(sid, most);
            return;
        }
        let (app, sid) = (app.clone(), sid.to_owned());
        tokio::spawn(async move {
            app.refresh_scheduled(scheduled).await;
            app.lock().send_browse(&sid, most);
        });
    }

    fn send_browse(&mut self, sid: &str, most: usize) {
        let rooms: Vec<Value> = self
            .rooms
            .values()
            .filter(|room| room.settings.is_public)
            .take(most)
            .map(|room| {
                json!({
                    "roomId": room.id,
                    "name": room.name,
                    "hostName": room.members.get(&room.host).map_or("Unknown", |m| &m.user_name),
                    "memberCount": room.connected(),
                    "maxMembers": room.settings.max_members,
                    "currentVideo": room.current.as_ref().map(|item| &item.title),
                    "hasPassword": room.settings.password.as_deref().is_some_and(|p| !p.is_empty()),
                    "scheduledFor": room.scheduled_for,
                })
            })
            .collect();
        self.io.emit(sid, "rmhtube:room:browse_result", &json!({ "rooms": rooms }));
    }

    pub fn check_history(&mut self, sid: &str, ids: &[String]) {
        let rooms: Vec<Value> = ids
            .iter()
            .map(|id| match self.rooms.get(id) {
                None => json!({
                    "roomId": id, "isOpen": false, "memberCount": 0, "maxMembers": 0,
                    "hostName": null, "currentVideo": null,
                }),
                Some(room) => json!({
                    "roomId": id,
                    "isOpen": true,
                    "memberCount": room.connected(),
                    "maxMembers": room.settings.max_members,
                    "hostName": room.members.get(&room.host).map_or("Unknown", |m| &m.user_name),
                    "currentVideo": room.current.as_ref().map(|item| &item.title),
                }),
            })
            .collect();
        self.io.emit(sid, "rmhtube:room:history_status", &json!({ "rooms": rooms }));
    }

    /// Takes a room out of memory with all that hangs on it.
    fn forget_room(&mut self, app: &Arc<App>, id: &str) -> Option<Room> {
        self.clear_failover(id);
        self.clear_empty(id);
        let room = self.rooms.shift_remove(id)?;
        for user in room.members.keys() {
            self.user_room.remove(user);
            self.clear_grace(user);
        }
        self.guard.forget(id);
        self.stats_room_closed(app, id);
        Some(room)
    }

    pub fn disband(&mut self, app: &Arc<App>, id: &str, reason: &str) {
        if !self.rooms.contains_key(id) {
            self.clear_failover(id);
            self.clear_empty(id);
            return;
        }
        self.io.to_room(id, crate::sio::bare("rmhtube:room:disbanded"), None, js::now());
        self.forget_room(app, id);
        app.write(Write::RoomClose { room: id.to_owned() });
        log::info("room_disbanded", json!({ "roomId": id, "reason": reason }));
    }

    /// The web tier has removed the room and stamped its row: nothing is written here.
    pub fn close_by_moderator(&mut self, app: &Arc<App>, id: &str) {
        if !self.rooms.contains_key(id) {
            return;
        }
        self.io.emit_room(id, "rmhtube:room:closed", &json!({ "reason": "moderator" }));
        self.io.sockets_leave(id);
        self.forget_room(app, id);
        log::info("room_closed_by_moderator", json!({ "roomId": id }));
    }

    /// An erased account is "Deleted user" in every running room.
    pub fn erase_member_name(&mut self, user: &str) {
        let Hub { rooms, io, .. } = self;
        let now = js::now();
        let mut changed = 0;
        for room in rooms.values_mut() {
            let mut touched = false;
            let rename = |name: &mut String, touched: &mut bool| {
                if name != DELETED_MEMBER_NAME {
                    DELETED_MEMBER_NAME.clone_into(name);
                    *touched = true;
                }
            };
            for message in room.chat.iter_mut().filter(|m| m.user_id == user) {
                rename(&mut message.user_name, &mut touched);
            }
            // A reply quotes its target's name, and the quote carries no member.
            let theirs: HashSet<String> =
                room.chat.iter().filter(|m| m.user_id == user).map(|m| m.id.clone()).collect();
            for message in &mut room.chat {
                if message.reply_to_id.as_ref().is_some_and(|id| theirs.contains(id))
                    && let Some(quoted) = message.reply_to_user_name.as_mut().filter(|name| !name.is_empty())
                {
                    rename(quoted, &mut touched);
                }
            }
            if let Some(pinned) = room.pinned.as_mut().filter(|m| m.user_id == user) {
                rename(&mut pinned.user_name, &mut touched);
            }
            room.sync_pinned();
            if let Some(member) = room.members.get_mut(user)
                && (member.user_name != DELETED_MEMBER_NAME || member.avatar_url.is_some())
            {
                DELETED_MEMBER_NAME.clone_into(&mut member.user_name);
                member.avatar_url = None;
                touched = true;
            }
            for item in room.queue.iter_mut().chain(room.played.iter_mut()).chain(room.current.iter_mut()) {
                if item.added_by == user {
                    rename(&mut item.added_by_name, &mut touched);
                }
            }
            for banned in room.banned.iter_mut().filter(|b| b.user_id == user) {
                rename(&mut banned.user_name, &mut touched);
            }
            if room.typing.remove(user).is_some_and(|until| until > now) {
                touched = true;
            }
            if touched {
                changed += 1;
                let payload = json!({ "userId": user, "userName": DELETED_MEMBER_NAME });
                broadcast(io, room, "MEMBER_ERASED", &payload);
            }
        }
        if changed > 0 {
            log::info("member_erased_renamed", json!({ "rooms": changed }));
        }
    }

    /// The garbage collector's round.
    pub fn collect(&mut self, app: &Arc<App>) {
        if self.shutting_down {
            return;
        }
        let now = js::now();
        let gone: Vec<(String, &str)> = self
            .rooms
            .values()
            .filter_map(|room| {
                if room.connected() == 0 && now - room.last_activity > app.cfg.empty_timeout_ms {
                    Some((room.id.clone(), "gc_empty"))
                } else {
                    (now - room.last_activity > app.cfg.idle_timeout_ms).then(|| (room.id.clone(), "gc_idle"))
                }
            })
            .collect();
        for (id, reason) in gone {
            self.disband(app, &id, reason);
        }
    }
}
