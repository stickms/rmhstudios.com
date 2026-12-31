//! `server/rmhtube/chat-handler.ts`, with the restriction read of `server/shared/member-restrictions.ts` and the slow
//! mode of `room-slow-mode.ts`.

use std::sync::Arc;
use std::time::Duration;

use indexmap::{IndexMap, IndexSet};
use serde_json::json;
use tokio::sync::{mpsc, oneshot};

use crate::config::{CHAT_HISTORY_LENGTH, CHAT_MAX_LENGTH};
use crate::hub::{App, Hub};
use crate::pure::{slow, text};
use crate::rooms::{ChatMessage, broadcast, refuse};
use crate::sio::User;
use crate::store::{self, ChatRow, Restriction};
use crate::{js, log};

const RESTRICTION_TTL_MS: i64 = 30_000;
const READ_TIMEOUT: Duration = Duration::from_millis(1_500);
const FAIL_OPEN_MS: i64 = 5_000;
const RESTRICTED_TEXT: &str = "This is restricted on your account. See Settings, Account status";

/// What has been read about members' timeouts, and until when a failed read lets lines through.
#[derive(Default)]
pub struct Restrictions {
    read: IndexMap<String, (i64, Vec<Restriction>)>,
    open_until: i64,
}

impl Restrictions {
    /// `None` when nothing fresh is known.
    fn known(&self, user: &str, now: i64) -> Option<bool> {
        if now < self.open_until {
            return Some(false);
        }
        let (at, rows) = self.read.get(user)?;
        (now >= *at && now - at < RESTRICTION_TTL_MS).then(|| restricted(rows, now))
    }

    fn keep(&mut self, user: &str, rows: Vec<Restriction>, at: i64) {
        if self.read.len() >= 5_000 {
            self.read.shift_remove_index(0);
        }
        self.read.insert(user.to_owned(), (at, rows));
    }

    pub fn sweep(&mut self, now: i64) {
        self.read.retain(|_, (at, _)| now - *at < RESTRICTION_TTL_MS);
    }
}

fn restricted(rows: &[Restriction], now: i64) -> bool {
    rows.iter().any(|row| row.feature == "message" && row.expires_at.is_none_or(|until| until > now))
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct Reacted<'a> {
    message_id: &'a str,
    reactions: IndexMap<String, IndexSet<String>>,
}

/// A message on its way, as far as it has come.
pub struct Line {
    pub sid: String,
    pub user: User,
    pub room: String,
    pub serial: u64,
    pub content: String,
    pub reply_to: Option<String>,
    pub mentions: Vec<String>,
    pub timestamp: Option<f64>,
}

impl Hub {
    pub fn chat(
        &mut self,
        app: &Arc<App>,
        sid: &str,
        content: String,
        reply_to: Option<String>,
        mentions: Vec<String>,
        timestamp: Option<f64>,
    ) {
        let Some(user) = self.user(sid) else { return };
        let Some(id) = self.room_id_of(&user.id) else { return };
        let content = text::sanitize(&content, CHAT_MAX_LENGTH);
        if content.is_empty() {
            return;
        }
        let serial = self.rooms[&id].serial;
        let line = Line { sid: sid.to_owned(), user, room: id, serial, content, reply_to, mentions, timestamp };
        match self.restrictions.known(&line.user.id, js::now()) {
            Some(restricted) => self.chat_allowed(app, line, restricted),
            None => {
                let app = app.clone();
                tokio::spawn(async move {
                    let at = js::now();
                    let (db, user) = (app.db.clone(), line.user.id.clone());
                    // The limit is on the task, never on the query: a query given up half-way spoils its connection.
                    let read = tokio::spawn(async move { store::restrictions(&db, &user, at).await });
                    let found = match tokio::time::timeout(READ_TIMEOUT, read).await {
                        Ok(Ok(Ok(rows))) => Ok(rows),
                        Ok(Ok(Err(error))) => Err(error.to_string()),
                        Ok(Err(error)) => Err(error.to_string()),
                        Err(_) => Err("restriction read timed out after 1500 ms".to_owned()),
                    };
                    let mut hub = app.lock();
                    let restricted = match found {
                        Ok(rows) => {
                            let now = js::now();
                            let held = restricted(&rows, now);
                            hub.restrictions.keep(&line.user.id, rows, at);
                            held
                        }
                        // Chat is realtime: a database outage must not take every room's chat with it. The web tier's
                        // writers still enforce the timeout.
                        Err(error) => {
                            hub.restrictions.open_until = js::now() + FAIL_OPEN_MS;
                            log::error("restriction_check_failed", json!({ "userId": line.user.id, "error": error }));
                            false
                        }
                    };
                    hub.chat_allowed(&app, line, restricted);
                });
            }
        }
    }

    fn still_there(&self, line: &Line) -> bool {
        self.room_id_of(&line.user.id).as_ref() == Some(&line.room) && self.rooms[&line.room].serial == line.serial
    }

    fn chat_allowed(&mut self, app: &Arc<App>, line: Line, restricted: bool) {
        if restricted {
            refuse(&mut self.io, &line.sid, "FEATURE_RESTRICTED", RESTRICTED_TEXT);
            return;
        }
        // Stricter than Node, which posts it: somebody kicked or gone while the database was asked says nothing.
        if !self.still_there(&line) {
            return;
        }
        let now = js::now();
        let host = self.rooms[&line.room].host == line.user.id;
        let needs_age = !host && self.slow.gate(&line.room).auto_engaged(now);
        match self.ages.get(&line.user.id) {
            Some(created) if needs_age => self.chat_paced(app, line, *created),
            None if needs_age => {
                let app = app.clone();
                tokio::spawn(async move {
                    let read = store::created_at(&app.db, &line.user.id).await.ok().flatten();
                    let mut hub = app.lock();
                    if let Some(created) = read {
                        if hub.ages.len() >= 20_000 {
                            hub.ages.clear();
                        }
                        hub.ages.insert(line.user.id.clone(), created);
                    }
                    if hub.still_there(&line) {
                        // An age that cannot be read is an account made now.
                        hub.chat_paced(&app, line, read.unwrap_or(now));
                    }
                });
            }
            _ => self.chat_paced(app, line, 0),
        }
    }

    pub fn slow_state(&mut self, id: &str) -> serde_json::Value {
        let auto = self.slow.gate(id).auto_engaged(js::now());
        json!({ "roomId": id, "cooldownMs": self.slow.cooldown_ms(id), "autoEngaged": auto })
    }

    fn chat_paced(&mut self, app: &Arc<App>, line: Line, account_created: i64) {
        let host = self.rooms[&line.room].host == line.user.id;
        let verdict = self.slow.gate(&line.room).attempt(&line.user.id, host, account_created, js::now());
        let rejected = match verdict {
            slow::Verdict::Ok => None,
            slow::Verdict::Cooldown { retry_in_ms } => Some(("cooldown", retry_in_ms)),
            slow::Verdict::NewAccount => Some(("new-account", 0)),
        };
        if let Some((reason, retry)) = rejected {
            let body = json!({ "roomId": line.room, "reason": reason, "retryInMs": retry });
            self.io.emit(&line.sid, "safety:slowmode:tube:rejected", &body);
            let state = self.slow_state(&line.room);
            self.io.emit(&line.sid, "safety:slowmode:tube:state", &state);
            return;
        }

        let Hub { rooms, io, .. } = self;
        let Some(room) = rooms.get_mut(&line.room) else { return };
        let quoted = line.reply_to.and_then(|id| room.chat.iter().find(|m| m.id == id));
        let (reply_to_id, reply_to_content, reply_to_user_name) = match quoted {
            Some(m) => (Some(m.id.clone()), Some(js::head(&m.content, 80)), Some(m.user_name.clone())),
            None => (None, None, None),
        };
        let now = js::now();
        let message = ChatMessage {
            id: js::nanoid(12),
            user_id: line.user.id.clone(),
            user_name: line.user.name.clone(),
            content: line.content,
            created_at: now,
            reply_to_id,
            reply_to_content,
            reply_to_user_name,
            reply_to_removed: false,
            mentions: line.mentions.into_iter().filter(|id| room.members.contains_key(id)).collect(),
            timestamp: line.timestamp,
        };
        room.chat.push(message.clone());
        if room.chat.len() > CHAT_HISTORY_LENGTH {
            for gone in room.chat.drain(..room.chat.len() - CHAT_HISTORY_LENGTH) {
                room.reactions.remove(&gone.id);
            }
        }
        room.last_activity = now;
        broadcast(io, room, "CHAT_MESSAGE", &message);
        self.stats_message_sent(app, &message.user_id);
        app.chat_write(ChatRow {
            id: message.id,
            room_id: line.room,
            user_id: message.user_id,
            user_name: message.user_name,
            content: message.content,
            created_at: message.created_at,
        });
    }

    pub fn slow_mode_set(&mut self, sid: &str, seconds: i64) {
        let Some(user) = self.user(sid) else { return };
        let Some(id) = self.room_id_of(&user.id) else { return };
        if self.rooms[&id].host != user.id || !self.slow.set_cooldown(&id, seconds) {
            return;
        }
        let state = self.slow_state(&id);
        self.io.emit_room(&id, "safety:slowmode:tube:state", &state);
    }

    pub fn typing(&mut self, sid: &str) {
        let Some(user) = self.user(sid) else { return };
        let Some(id) = self.room_id_of(&user.id) else { return };
        let now = js::now();
        if let Some(room) = self.rooms.get_mut(&id) {
            room.typing.retain(|_, until| *until > now);
            room.typing.insert(user.id.clone(), now + 3_000);
        }
        let args =
            crate::sio::args("rmhtube:chat:typing_indicator", &json!({ "userId": user.id, "userName": user.name }));
        self.io.to_room(&id, args, Some(sid), now);
    }

    pub fn chat_react(&mut self, app: &Arc<App>, sid: &str, message: &str, emoji: &str) {
        let Some(user) = self.user(sid) else { return };
        let Some(id) = self.room_id_of(&user.id) else { return };
        let Hub { rooms, io, .. } = self;
        let Some(room) = rooms.get_mut(&id) else { return };
        if !room.chat.iter().any(|m| m.id == message) {
            return;
        }
        let by_emoji = room.reactions.entry(message.to_owned()).or_default();
        let users: &mut IndexSet<String> = by_emoji.entry(emoji.to_owned()).or_default();
        let added = !users.shift_remove(&user.id);
        if added {
            users.insert(user.id.clone());
        } else if users.is_empty() {
            by_emoji.shift_remove(emoji);
        }
        let reactions = room.reactions.get(message).filter(|by| !by.is_empty()).cloned();
        if reactions.is_none() {
            room.reactions.remove(message);
        }
        let body = Reacted { message_id: message, reactions: reactions.unwrap_or_default() };
        broadcast(io, room, "CHAT_REACTION", &body);
        if added {
            self.stats_reaction_used(app, &user.id);
        }
    }

    pub fn chat_pin(&mut self, sid: &str, message: Option<String>) {
        let Some(user) = self.user(sid) else { return };
        let Some(id) = self.room_id_of(&user.id) else { return };
        if self.rooms[&id].host != user.id {
            refuse(&mut self.io, sid, "NOT_HOST", "Only the host can pin messages.");
            return;
        }
        let Hub { rooms, io, .. } = self;
        let Some(room) = rooms.get_mut(&id) else { return };
        match message {
            None => {
                room.pinned = None;
                broadcast(io, room, "MESSAGE_UNPINNED", &json!({}));
            }
            Some(wanted) => {
                let Some(found) = room.chat.iter().find(|m| m.id == wanted).cloned() else {
                    refuse(io, sid, "MESSAGE_NOT_FOUND", "Message not found.");
                    return;
                };
                room.pinned = Some(found.clone());
                broadcast(io, room, "MESSAGE_PINNED", &json!({ "message": found }));
            }
        }
    }

    /// A moderator removed a message: its line, reactions, pin and quotes go.
    pub fn remove_message(&mut self, id: &str, message: &str) {
        let Hub { rooms, io, .. } = self;
        let Some(room) = rooms.get_mut(id) else { return };
        room.chat.retain(|m| m.id != message);
        room.reactions.remove(message);
        for reply in room.chat.iter_mut().filter(|m| m.reply_to_id.as_deref() == Some(message)) {
            reply.reply_to_content = None;
            reply.reply_to_user_name = None;
            reply.reply_to_removed = true;
        }
        room.sync_pinned();
        if room.pinned.as_ref().is_some_and(|p| p.id == message) {
            room.pinned = None;
            broadcast(io, room, "MESSAGE_UNPINNED", &json!({}));
        }
        io.emit_room(&room.id, "rmhtube:chat:removed", &json!({ "messageId": message }));
    }
}

pub enum ChatJob {
    Row(ChatRow),
    Flush(oneshot::Sender<()>),
}

/// `createBatchWriter`: rows are written together each second, or sooner when 200 wait, one batch at a time.
pub async fn writer(app: Arc<App>, mut jobs: mpsc::UnboundedReceiver<ChatJob>) {
    let mut rows: Vec<ChatRow> = Vec::new();
    let mut due = tokio::time::Instant::now();
    loop {
        let job = if rows.is_empty() {
            jobs.recv().await
        } else {
            tokio::select! {
                job = jobs.recv() => job,
                () = tokio::time::sleep_until(due) => {
                    store::write_chat(&app.db, std::mem::take(&mut rows)).await;
                    continue;
                }
            }
        };
        match job {
            Some(ChatJob::Row(row)) => {
                if rows.is_empty() {
                    due = tokio::time::Instant::now() + Duration::from_secs(1);
                }
                rows.push(row);
                if rows.len() >= 200 {
                    store::write_chat(&app.db, std::mem::take(&mut rows)).await;
                }
            }
            Some(ChatJob::Flush(done)) => {
                if !rows.is_empty() {
                    store::write_chat(&app.db, std::mem::take(&mut rows)).await;
                }
                let _ = done.send(());
            }
            None => return,
        }
    }
}
