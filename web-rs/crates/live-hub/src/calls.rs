//! 1:1 voice calls (`server/socket-server/handlers/call.ts`): the hub passes what two browsers need to reach each
//! other, and alone says who may ring, who is busy and when a ring gives up. It never sees sound.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{Map, Value, json};
use site_api::js::At;
use tokio::task::AbortHandle;

use crate::hub::{Busy, Hub, Who, World, now};
use crate::log;
use crate::rules::{self, MAX_ICE, MAX_SDP, RING_MS};

struct Call {
    id: String,
    caller: String,
    callee: String,
    connected_at: Option<u64>,
    ring: Option<AbortHandle>,
}

impl Call {
    fn has(&self, user_id: &str) -> bool {
        self.caller == user_id || self.callee == user_id
    }

    fn other(&self, user_id: &str) -> &str {
        if self.caller == user_id { &self.callee } else { &self.caller }
    }
}

#[derive(Default)]
pub struct Calls {
    live: HashMap<String, Call>,
    by_user: HashMap<String, String>,
}

/// `Math.round((end - from) / 1000)`, never less than nothing.
fn seconds(from: u64, to: u64) -> u64 {
    (to.saturating_sub(from) + 500) / 1000
}

impl Hub {
    /// Writes a call's outcome down. Nothing waits for it.
    fn call_over(self: &Arc<Self>, id: &str, connected_at: Option<u64>, reason: &'static str) {
        let (store, id) = (self.store.clone(), id.to_owned());
        let ended = At::now();
        let duration = connected_at.map_or(0, |at| seconds(at, ended.0 as u64));
        self.write("call", async move {
            let status = rules::call_status(reason, connected_at.is_some());
            let connected = connected_at.map(|at| At(at as i64));
            store.call_ended(&id, status, ended, i32::try_from(duration).unwrap_or(i32::MAX), connected).await
        });
    }

    /// Ends a call and tells both sides once.
    fn end_call(self: &Arc<Self>, world: &mut World, id: &str, reason: &'static str) {
        let Some(call) = world.calls.live.remove(id) else { return };
        for user in [&call.caller, &call.callee] {
            if world.calls.by_user.get(user).is_some_and(|c| c == id) {
                world.calls.by_user.remove(user);
            }
            world.release(user, id);
        }
        let mut told = Map::from_iter([("callId".to_owned(), id.into()), ("reason".to_owned(), reason.into())]);
        if let Some(at) = call.connected_at {
            told.insert("durationSec".to_owned(), seconds(at, now()).into());
        }
        let told = Value::Object(told);
        self.call_over(id, call.connected_at, reason);
        for user in [&call.caller, &call.callee] {
            self.to_user(user, "call:ended", &told);
        }
        // Last: this may be the very task that asks.
        if let Some(ring) = call.ring {
            ring.abort();
        }
    }

    pub async fn call_event(self: &Arc<Self>, who: Who, event: &str, data: Value) {
        let user = who.user_id().to_owned();
        if user.is_empty() {
            return;
        }
        match event {
            "call:invite" => self.invite(who, data).await,
            "call:accept" => self.accept_call(&who, &data),
            "call:decline" => self.terminate(&who, event, &data, "declined", true),
            "call:cancel" => self.terminate(&who, event, &data, "cancelled", false),
            "call:hangup" => self.terminate(&who, event, &data, "hangup", false),
            "call:signal" => self.relay(&who, event, &data, MAX_SDP, "description"),
            "call:ice" => self.relay(&who, event, &data, MAX_ICE, "candidate"),
            "call:mute" => {
                if !self.allowed(&who, event) {
                    return;
                }
                let world = self.world();
                let Some(call) = world.calls.live.get(rules::text(&data, "callId")).filter(|c| c.has(&user)) else {
                    return;
                };
                let told = json!({ "callId": call.id, "muted": rules::truthy(&data, "muted") });
                self.to_user(call.other(&user), "call:mute", &told);
            }
            _ => {}
        }
    }

    async fn invite(self: &Arc<Self>, who: Who, data: Value) {
        let caller = who.user_id().to_owned();
        if !self.allowed(&who, "call:invite") {
            return;
        }
        let callee = rules::text(&data, "calleeId").to_owned();
        if callee.is_empty() || callee == caller {
            return;
        }
        let conversation = data.get("conversationId").and_then(Value::as_str).map(str::to_owned);
        let reject = |reason: &str| who.emit("call:rejected", &json!({ "reason": reason }));

        // One's own being busy is one's own to know: before the database is asked.
        if self.world().busy_with(&caller).is_some() {
            return reject("busy");
        }
        let facts = match self.store.call_facts(&caller, &callee, At::now()).await {
            Ok(facts) => facts,
            Err(error) => {
                log::warn("call_permission_failed", json!({ "error": format!("{error:?}") }));
                return reject("offline");
            }
        };
        // Admins may call anybody.
        if !facts.caller_is_admin
            && let Some(reason) = rules::may_call(facts.privacy.as_deref(), facts.between)
        {
            return reject(reason);
        }
        // Whether the callee is in a call is told only to a caller who may ring them.
        if self.world().busy_with(&callee).is_some() {
            self.outside.auto_reply(&caller, &callee, "busy");
            return reject("busy");
        }
        if !rules::rings(facts.answer_mode.as_deref()) {
            self.outside.auto_reply(&caller, &callee, "unavailable");
            return reject("offline");
        }
        if self.sockets_in(&crate::hub::user_room(&callee)).is_empty() {
            return reject("offline");
        }
        let id = match self.store.create_call(&caller, &callee, conversation.as_deref()).await {
            Ok(id) => id,
            Err(error) => {
                log::warn("call_create_failed", json!({ "error": format!("{error:?}") }));
                return reject("offline");
            }
        };
        // Gone while we waited: nobody would be on the other end of the ring.
        if !who.socket.connected() {
            return self.call_over(&id, None, "cancelled");
        }
        {
            let mut world = self.world();
            if !world.claim(&caller, Busy::Call, &id) {
                self.call_over(&id, None, "cancelled");
                return reject("busy");
            }
            if !world.claim(&callee, Busy::Call, &id) {
                world.release(&caller, &id);
                self.call_over(&id, None, "cancelled");
                return reject("busy");
            }
            let (hub, ringing) = (self.clone(), id.clone());
            let ring = tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(RING_MS)).await;
                let pair = hub.world().calls.live.get(&ringing).map(|c| (c.caller.clone(), c.callee.clone()));
                let Some((caller, callee)) = pair else { return };
                hub.outside.auto_reply(&caller, &callee, "missed");
                let mut world = hub.world();
                // It is this task: nothing to stop.
                if let Some(call) = world.calls.live.get_mut(&ringing) {
                    call.ring = None;
                }
                hub.end_call(&mut world, &ringing, "missed");
            });
            let call = Call {
                id: id.clone(),
                caller: caller.clone(),
                callee: callee.clone(),
                connected_at: None,
                ring: Some(ring.abort_handle()),
            };
            world.calls.live.insert(id.clone(), call);
            world.calls.by_user.insert(caller.clone(), id.clone());
            world.calls.by_user.insert(callee.clone(), id.clone());
        }

        let person = self.store.person(&caller).await.ok().flatten().unwrap_or_default();
        // Ended while the caller's profile loaded: no ring for a dead call.
        let world = self.world();
        if !world.calls.live.contains_key(&id) {
            return;
        }
        let from = json!({
            "id": caller, "name": person.name.unwrap_or_else(|| "Someone".to_owned()),
            "image": person.image, "handle": person.handle,
        });
        self.to_user(&callee, "call:incoming", &json!({ "callId": id, "from": from, "conversationId": conversation }));
        who.emit("call:ringing", &json!({ "callId": id, "calleeId": callee }));
    }

    /// Only the callee accepts, and only while it rings.
    fn accept_call(self: &Arc<Self>, who: &Who, data: &Value) {
        let user = who.user_id();
        if !self.allowed(who, "call:accept") {
            return;
        }
        let mut world = self.world();
        let Some(call) = world.calls.live.get_mut(rules::text(data, "callId")) else { return };
        if call.callee != user || call.connected_at.is_some() {
            return;
        }
        if let Some(ring) = call.ring.take() {
            ring.abort();
        }
        let at = now();
        call.connected_at = Some(at);
        let (store, id) = (self.store.clone(), call.id.clone());
        self.write("call_connect", async move { store.call_connected(&id, At(at as i64)).await });
        let told = json!({ "callId": call.id });
        // The caller begins the offer, and the callee's other tabs stop ringing.
        self.to_user(&call.caller, "call:accepted", &told);
        self.to_user(&call.callee, "call:accepted", &told);
    }

    fn terminate(self: &Arc<Self>, who: &Who, event: &str, data: &Value, reason: &'static str, callee_only: bool) {
        let user = who.user_id();
        if !self.allowed(who, event) {
            return;
        }
        let mut world = self.world();
        let id = rules::text(data, "callId");
        let Some(call) = world.calls.live.get(id) else { return };
        if !call.has(user) || (callee_only && call.callee != user) {
            return;
        }
        self.end_call(&mut world, id, reason);
    }

    /// Passed through unread, size capped, to the other side of a call this member is in and nowhere else.
    fn relay(&self, who: &Who, event: &str, data: &Value, most: usize, key: &str) {
        let user = who.user_id();
        if !self.allowed(who, event) {
            return;
        }
        let world = self.world();
        let Some(call) = world.calls.live.get(rules::text(data, "callId")).filter(|c| c.has(user)) else { return };
        let Some(body) = data.get(key).filter(|b| b.is_object() || b.is_array()) else { return };
        if rules::json_len(body).is_none_or(|size| size > most) {
            return;
        }
        self.to_user(call.other(user), event, &json!({ "callId": call.id, key: body }));
    }

    /// A dropped socket ends its member's call only once their last one has gone.
    pub fn call_disconnect(self: &Arc<Self>, who: &Who) {
        let user = who.user_id();
        if user.is_empty() {
            return;
        }
        let mut world = self.world();
        let Some(id) = world.calls.by_user.get(user).cloned() else { return };
        let Some(call) = world.calls.live.get(&id) else { return };
        if !self.sockets_in(&crate::hub::user_room(user)).is_empty() {
            return;
        }
        let reason = if call.connected_at.is_some() { "hangup" } else { "cancelled" };
        self.end_call(&mut world, &id, reason);
    }
}
