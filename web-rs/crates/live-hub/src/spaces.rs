//! Live rooms (`server/socket-server/handlers/spaces.ts`): who is listening, what they write and pin. A room is a
//! titled row of `group_call`; its voice is the group call's open room on the same row.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use site_api::js::{self, At};
use socketioxide::socket::Sid;

use crate::hub::{Hub, Who, now};
use crate::log;
use crate::slow::{Rooms, Verdict};

const PIN_REF_MOST: usize = 500;
const RESTRICTION_KEPT: u64 = 30_000;
const RESTRICTION_PATIENCE: Duration = Duration::from_millis(1_500);
const FAIL_OPEN: u64 = 5_000;
const MOST_KEPT: usize = 5_000;

struct Listener {
    user_id: String,
    name: String,
    image: Option<String>,
    sid: Sid,
}

struct Space {
    host_id: String,
    status: &'static str,
    record_chat: bool,
    pinned: Value,
    /// Set for a room of a private community: only its members may join.
    private_community: Option<String>,
    members: Vec<Listener>,
}

#[derive(Default)]
pub struct Spaces {
    live: HashMap<String, Space>,
    by_socket: HashMap<Sid, String>,
    slow: Rooms,
    born: HashMap<String, i64>,
    /// When read, and when each timeout in force ends.
    timeouts: HashMap<String, (u64, Vec<Option<At>>)>,
    fail_open_until: u64,
}

fn room(space: &str) -> String {
    format!("space:{space}")
}

/// `parseSpacePinned`.
fn pinned_of(value: &Value) -> Option<Value> {
    let reference = value.get("ref")?.as_str().filter(|r| !r.is_empty() && js::len(r) <= PIN_REF_MOST)?;
    let kind = value.get("kind")?.as_str().filter(|k| ["post", "url", "tube_room"].contains(k))?;
    Some(json!({ "kind": kind, "ref": reference }))
}

/// `sanitizeString`.
fn clean(raw: &str, most: usize) -> String {
    let text: String = js::trim(raw).chars().filter(|c| !matches!(c, '<' | '>' | '&' | '"' | '\'')).collect();
    js::head(&text, most).to_owned()
}

fn base36(mut value: u64) -> String {
    let mut digits = Vec::new();
    loop {
        digits.push(char::from_digit((value % 36) as u32, 36).unwrap_or('0'));
        value /= 36;
        if value == 0 {
            return digits.into_iter().rev().collect();
        }
    }
}

fn message_id() -> String {
    let mut bytes = [0; 4];
    // Only ever a key on a page.
    let _ = getrandom::fill(&mut bytes);
    format!("sm_{}_{:0>6}", base36(now()), base36(u64::from(u32::from_le_bytes(bytes))))
}

impl Hub {
    fn space_state(&self, space: &Space, id: &str) {
        let audience: Vec<Value> =
            space.members.iter().map(|m| json!({ "userId": m.user_id, "name": m.name, "image": m.image })).collect();
        let count = audience.len();
        let told = json!({
            "spaceId": id, "hostId": space.host_id, "status": space.status, "pinned": space.pinned,
            "audience": audience, "audienceCount": count,
        });
        self.to_room(&room(id), "space:state", &told);
    }

    /// Takes the room into memory on first touch. None for one that is not there or has ended. A room kept as
    /// scheduled is read again: its host goes live over HTTP, which the hub does not hear.
    async fn ensure_space(&self, id: &str) -> Option<()> {
        if let Some(space) = self.world().spaces.live.get(id)
            && space.status != "SCHEDULED"
        {
            return (space.status != "ENDED").then_some(());
        }
        let row = match self.store.space(id).await {
            Ok(row) => row?,
            Err(error) => {
                log::warn("space_load_failed", json!({ "spaceId": id, "error": format!("{error:?}") }));
                return None;
            }
        };
        let status = match row.status.as_str() {
            "SCHEDULED" => "SCHEDULED",
            "ACTIVE" | "RINGING" => "LIVE",
            _ => return None,
        };
        let pinned = row.pinned.and_then(|p| serde_json::to_value(p).ok()).and_then(|p| pinned_of(&p));
        // A room read again, or one that another's first touch has put there, keeps its people.
        self.world().spaces.live.entry(row.id).and_modify(|held| held.status = status).or_insert(Space {
            host_id: row.host_id,
            status,
            record_chat: row.record_chat,
            pinned: pinned.unwrap_or(Value::Null),
            private_community: row.private_community,
            members: Vec::new(),
        });
        Some(())
    }

    /// Anyone for a public room, members only for a private community's. Shut when it cannot be told.
    async fn may_join(&self, id: &str, user_id: &str) -> bool {
        let community = match self.world().spaces.live.get(id) {
            Some(space) => space.private_community.clone(),
            None => return false,
        };
        let Some(community) = community else { return true };
        if user_id.is_empty() {
            return false;
        }
        match self.store.is_community_member(&community, user_id).await {
            Ok(member) => member,
            Err(error) => {
                log::warn("space_member_check_failed", json!({ "spaceId": id, "error": format!("{error:?}") }));
                false
            }
        }
    }

    pub fn spaces_left(&self, who: &Who) {
        let mut world = self.world();
        let spaces = &mut world.spaces;
        let Some(id) = spaces.by_socket.remove(&who.sid()) else { return };
        let Some(space) = spaces.live.get_mut(&id) else { return };
        // Only the socket that is seated takes its member with it.
        if let Some(at) = space.members.iter().position(|m| m.sid == who.sid()) {
            space.members.remove(at);
        }
        if space.members.is_empty() && space.status != "LIVE" {
            spaces.live.remove(&id);
            return;
        }
        self.space_state(space, &id);
    }

    /// Whether a moderator has timed them out of messages. A read that fails or is slow lets the line through, as in
    /// Node, and for a moment afterwards none is made: the web tier's writers hold the timeout all the same.
    async fn restricted(&self, user_id: &str) -> bool {
        let at = now();
        let in_force = |ends: &[Option<At>]| ends.iter().any(|end| end.is_none_or(|end| end.0 > At::now().0));
        {
            let world = self.world();
            if at < world.spaces.fail_open_until {
                return false;
            }
            if let Some((read, ends)) = world.spaces.timeouts.get(user_id)
                && at.saturating_sub(*read) < RESTRICTION_KEPT
            {
                return in_force(ends);
            }
        }
        let (store, user) = (self.store.clone(), user_id.to_owned());
        let asked = async move { store.message_timeouts(&user, At::now()).await };
        match site_api::in_time(RESTRICTION_PATIENCE, asked).await {
            Some(Ok(ends)) => {
                let restricted = in_force(&ends);
                let mut world = self.world();
                if world.spaces.timeouts.len() >= MOST_KEPT {
                    world.spaces.timeouts.clear();
                }
                world.spaces.timeouts.insert(user_id.to_owned(), (at, ends));
                restricted
            }
            _ => {
                self.world().spaces.fail_open_until = now() + FAIL_OPEN;
                log::error("restriction_check_failed", json!({ "userId": user_id }));
                false
            }
        }
    }

    pub async fn space_event(self: &Arc<Self>, who: Who, event: &str, data: Value) {
        let user = who.user_id().to_owned();
        let space_id = data.get("spaceId").and_then(Value::as_str).unwrap_or_default().to_owned();
        let error = |message: &str| who.emit("space:error", &json!({ "message": message }));
        match event {
            "space:join" => {
                if !self.allowed(&who, event) {
                    return error("Slow down");
                }
                if space_id.is_empty() {
                    return;
                }
                if self.ensure_space(&space_id).await.is_none() || !self.may_join(&space_id, &user).await {
                    // A private community's room answers a stranger as a missing one does.
                    return error("Space is not live");
                }
                if !who.socket.connected() {
                    return;
                }
                let previous = self.world().spaces.by_socket.get(&who.sid()).cloned();
                if let Some(previous) = previous.filter(|p| *p != space_id) {
                    who.socket.leave(room(&previous));
                    self.spaces_left(&who);
                }
                let mut world = self.world();
                let spaces = &mut world.spaces;
                let Some(space) = spaces.live.get_mut(&space_id) else { return };
                who.socket.join(room(&space_id));
                spaces.by_socket.insert(who.sid(), space_id.clone());
                // Guests hear, and are not listed.
                if !user.is_empty() {
                    let listener = Listener {
                        user_id: user.clone(),
                        name: who.name().to_owned(),
                        image: who.image(),
                        sid: who.sid(),
                    };
                    match space.members.iter_mut().find(|m| m.user_id == user) {
                        Some(seated) => *seated = listener,
                        None => space.members.push(listener),
                    }
                }
                self.space_state(space, &space_id);
            }
            "space:leave" => {
                let id = match data.get("spaceId").and_then(Value::as_str) {
                    Some(id) => Some(id.to_owned()),
                    None => self.world().spaces.by_socket.get(&who.sid()).cloned(),
                };
                if let Some(id) = id.filter(|id| !id.is_empty()) {
                    who.socket.leave(room(&id));
                }
                self.spaces_left(&who);
            }
            "space:chat" => self.space_chat(&who, &space_id, &data).await,
            "safety:slowmode:space:set" => {
                if !self.allowed(&who, event) {
                    return;
                }
                let mut world = self.world();
                let spaces = &mut world.spaces;
                if user.is_empty() || spaces.live.get(&space_id).is_none_or(|s| s.host_id != user) {
                    return;
                }
                let Some(seconds) = data.get("seconds").and_then(Value::as_f64) else { return };
                if spaces.slow.set_cooldown(&space_id, seconds) {
                    let state = spaces.slow.state(&space_id, now());
                    self.to_room(&room(&space_id), "safety:slowmode:space:state", &state);
                }
            }
            "space:react" => {
                if !self.allowed(&who, event) || user.is_empty() {
                    return;
                }
                let emoji = js::head(data.get("emoji").and_then(Value::as_str).unwrap_or_default(), 8);
                let world = self.world();
                if space_id.is_empty()
                    || emoji.is_empty()
                    || world.spaces.live.get(&space_id).is_none_or(|s| s.status != "LIVE")
                {
                    return;
                }
                self.to_room(&room(&space_id), "space:reaction", &json!({ "userId": user, "emoji": emoji }));
            }
            "space:pin" => {
                if !self.allowed(&who, event) || user.is_empty() || space_id.is_empty() {
                    return;
                }
                let mut world = self.world();
                let Some(space) = world.spaces.live.get_mut(&space_id).filter(|s| s.host_id == user) else {
                    return error("Only the host can pin content");
                };
                let pinned = match data.get("pinned") {
                    None | Some(Value::Null) => Value::Null,
                    Some(given) => match pinned_of(given) {
                        Some(pinned) => pinned,
                        None => return,
                    },
                };
                space.pinned = pinned.clone();
                self.to_room(&room(&space_id), "space:pinned", &json!({ "pinned": pinned }));
                let store = self.store.clone();
                // Unpinned is JSON's null, as the Node hub writes it.
                let kept = site_api::js::Json::parse(pinned.to_string().as_bytes());
                self.write("space_pin", async move { store.space_pin(&space_id, kept).await });
            }
            "space:end" => {
                if !self.allowed(&who, event) || user.is_empty() || space_id.is_empty() {
                    return;
                }
                let found = self.ensure_space(&space_id).await.is_some();
                let mut world = self.world();
                if !found || world.spaces.live.get(&space_id).is_none_or(|s| s.host_id != user) {
                    return error("Only the host can end this Space");
                }
                self.to_room(&room(&space_id), "space:ended", &json!({ "spaceId": space_id }));
                world.spaces.live.remove(&space_id);
                // One room, one end: its voice goes with it.
                self.close_adopted_room(&mut world, &space_id);
                let (store, id) = (self.store.clone(), space_id.clone());
                self.write("space_end", async move { store.space_end(&id).await });
                log::info("space_ended", json!({ "spaceId": space_id, "hostId": user }));
            }
            _ => {}
        }
    }

    async fn space_chat(self: &Arc<Self>, who: &Who, space_id: &str, data: &Value) {
        let user = who.user_id();
        let error = |message: &str| who.emit("space:error", &json!({ "message": message }));
        if !self.allowed(who, "space:chat") {
            return error("You are sending messages too fast");
        }
        if user.is_empty() {
            return error("Sign in to chat");
        }
        let body = clean(data.get("body").and_then(Value::as_str).unwrap_or_default(), 500);
        if space_id.is_empty() || body.is_empty() {
            return;
        }
        // Must have joined a room that is live.
        let host = match self.world().spaces.live.get(space_id) {
            Some(s) if s.status == "LIVE" && s.members.iter().any(|m| m.user_id == user) => s.host_id.clone(),
            _ => return,
        };
        // Before slow mode, so that a refused line costs no wait.
        if self.restricted(user).await {
            let message = "This is restricted on your account. See Settings, Account status";
            return who.emit("space:error", &json!({ "code": "FEATURE_RESTRICTED", "message": message }));
        }
        let exempt = host == user;
        let born = {
            let (engaged, known) = {
                let mut world = self.world();
                let spaces = &mut world.spaces;
                (!exempt && spaces.slow.gate(space_id).auto_engaged(now()), spaces.born.get(user).copied())
            };
            match (engaged, known) {
                (false, _) => 0,
                (true, Some(born)) => born,
                (true, None) => match self.store.created_at(user).await.ok().flatten() {
                    Some(born) => {
                        let mut world = self.world();
                        if world.spaces.born.len() >= 20_000 {
                            world.spaces.born.clear();
                        }
                        world.spaces.born.insert(user.to_owned(), born.0);
                        born.0
                    }
                    None => now() as i64,
                },
            }
        };
        let mut world = self.world();
        match world.spaces.slow.gate(space_id).attempt(user, exempt, born, now()) {
            Verdict::Fine => {}
            verdict => {
                let (reason, wait) = match verdict {
                    Verdict::Cooldown { retry_in } => ("cooldown", retry_in),
                    _ => ("new-account", 0),
                };
                who.emit(
                    "safety:slowmode:space:rejected",
                    &json!({ "roomId": space_id, "reason": reason, "retryInMs": wait }),
                );
                return who.emit("safety:slowmode:space:state", &world.spaces.slow.state(space_id, now()));
            }
        }
        let message = json!({
            "id": message_id(), "spaceId": space_id, "userId": user, "name": who.name(), "image": who.image(),
            "body": body, "createdAt": now(),
        });
        self.to_room(&room(space_id), "space:message", &message);
        // Kept only when the host asked for it.
        if world.spaces.live.get(space_id).is_some_and(|s| s.record_chat) {
            let (store, id, user) = (self.store.clone(), space_id.to_owned(), user.to_owned());
            self.write("space_chat", async move { store.space_message(&id, &user, &body).await });
        }
    }
}
