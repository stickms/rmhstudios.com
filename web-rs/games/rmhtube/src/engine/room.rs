//! What the hub's messages do to the room (`lib/rmhtube/store.ts`, `applyRoomAction`).

use kit::json::{self, Raw};
use serde::{Deserialize, Serialize};

use super::sync::initial;
use super::types::{Banned, Item, Member, Message, Queued, Room, VideoState};

pub const CHAT_SCROLLBACK: usize = 200;

#[derive(Clone, Debug, Deserialize)]
pub struct Action {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default = "nothing")]
    pub payload: Raw,
    pub seq: f64,
}

fn nothing() -> Raw {
    Raw("{}".into())
}

/// What a change also says: a line in the chat, and a word to who can act on it.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Said {
    pub event: String,
    pub content: String,
    pub queued: Option<Queued>,
    /// Who asked for control, when the reader is one who can give it.
    pub asked: Option<String>,
}

fn said(event: &str, content: String) -> Option<Said> {
    Some(Said { event: event.into(), content, ..Said::default() })
}

/// The fields any payload may have.
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Payload {
    user_id: Option<String>,
    user_name: Option<String>,
    avatar_url: Option<String>,
    new_host_user_id: Option<String>,
    new_host_user_name: Option<String>,
    new_leader_user_id: Option<String>,
    new_leader_user_name: Option<String>,
    reason: Option<String>,
    count: Option<u32>,
    playlist_name: Option<String>,
    items: Option<Vec<Item>>,
    item: Option<Item>,
    item_id: Option<String>,
    current_index: Option<f64>,
    index: Option<f64>,
    queue: Option<Vec<Item>>,
    subtitles: Option<Vec<super::types::Label>>,
    duration: Option<Raw>,
    live: Option<bool>,
    title: Option<String>,
    video_state: Option<VideoState>,
    voters: Option<Vec<String>>,
    message_id: Option<String>,
    reactions: Option<std::collections::BTreeMap<String, Vec<String>>>,
    message: Option<Message>,
    votes: Option<f64>,
    played_items: Option<Vec<Item>>,
    banned_at: Option<f64>,
    banned_by: Option<String>,
    status: Option<String>,
}

fn named(room: &Room, id: &str) -> String {
    room.members.iter().find(|m| m.user_id == id).map_or_else(|| "Someone".into(), |m| m.user_name.clone())
}

fn adopt(items: Vec<Item>, me: &str) -> impl Iterator<Item = Item> + '_ {
    items.into_iter().map(move |i| i.adopt(me))
}

/// Applies `action` to the room. `now` stamps the anchor of a queue that ran out.
pub fn apply(room: &mut Room, action: &Action, now: f64) -> Option<Said> {
    // The payload of most actions is an object; the settings are the settings' own fields.
    if action.kind == "SETTINGS_UPDATED" {
        merge_settings(room, &action.payload.0);
        return said("settings_change", "Room settings were updated".into());
    }
    if action.kind == "CHAT_MESSAGE" {
        if let Some(message) = json::read::<Message>(&action.payload.0) {
            if room.chat.len() >= CHAT_SCROLLBACK {
                room.chat.drain(..room.chat.len() + 1 - CHAT_SCROLLBACK);
            }
            room.chat.push(message);
        }
        return None;
    }
    let data: Payload = json::read(&action.payload.0).unwrap_or_default();
    let user = data.user_id.clone().unwrap_or_default();
    let name = data.user_name.clone().unwrap_or_default();
    let me = room.my_user_id.clone();
    match action.kind.as_str() {
        "MEMBER_JOINED" => {
            let line = said("join", format!("{name} joined the room"));
            let existing = room.members.iter().position(|m| m.user_id == user);
            let member = Member {
                is_host: user == room.host_user_id,
                is_leader: user == room.leader_user_id,
                role: existing.map_or_else(|| "member".into(), |i| room.members[i].role.clone()),
                user_id: user,
                user_name: name,
                avatar_url: data.avatar_url,
                is_connected: true,
                status: "watching".into(),
            };
            match existing {
                Some(i) => room.members[i] = member,
                None => room.members.push(member),
            }
            return line;
        }
        "MEMBER_LEFT" | "MEMBER_KICKED" => {
            let who = named(room, &user);
            room.control_requests.retain(|id| *id != user);
            room.members.retain(|m| m.user_id != user);
            return if action.kind == "MEMBER_LEFT" {
                said("leave", format!("{who} left the room"))
            } else {
                said("kick", format!("{who} was kicked"))
            };
        }
        "MEMBER_ERASED" => erase(room, &user, data.user_name.as_deref().unwrap_or("Deleted user")),
        "HOST_TRANSFERRED" => {
            let host = data.new_host_user_id.unwrap_or_default();
            let leader = data.new_leader_user_id.unwrap_or_else(|| host.clone());
            for m in &mut room.members {
                m.is_host = m.user_id == host;
                m.is_leader = m.user_id == leader;
                if m.is_host {
                    m.role = "host".into();
                } else if m.role == "host" {
                    m.role = "member".into();
                }
            }
            room.host_user_id = host;
            room.leader_user_id = leader;
            let who = data.new_host_user_name.unwrap_or_default();
            return said("host_transfer", format!("{who} is now the host"));
        }
        "MEMBER_CONNECTED" | "MEMBER_DISCONNECTED" => {
            let connected = action.kind == "MEMBER_CONNECTED";
            for m in room.members.iter_mut().filter(|m| m.user_id == user) {
                m.is_connected = connected;
            }
        }
        "QUEUE_PLAYLIST_ADDED" => {
            let queued = Queued {
                count: data.count.unwrap_or(0),
                playlist_name: data.playlist_name.unwrap_or_default(),
                user_name: name,
            };
            room.queue.extend(adopt(data.items.unwrap_or_default(), &me));
            let content = format!("{} queued {} videos from {}", queued.user_name, queued.count, queued.playlist_name);
            return Some(Said { event: "playlist_queued".into(), content, queued: Some(queued), asked: None });
        }
        "QUEUE_ITEM_ADDED" => room.queue.extend(data.item.map(|i| i.adopt(&me))),
        "QUEUE_ITEM_REMOVED" => {
            let id = data.item_id.unwrap_or_default();
            room.queue.retain(|q| q.id != id);
            room.current_index = data.current_index.unwrap_or(room.current_index);
        }
        "QUEUE_REORDERED" => {
            room.queue = adopt(data.queue.unwrap_or_default(), &me).collect();
            room.current_index = data.current_index.unwrap_or(room.current_index);
        }
        "QUEUE_ITEM_SUBTITLES" => {
            let id = data.item_id.unwrap_or_default();
            let tracks = data.subtitles.unwrap_or_default();
            for q in room.queue.iter_mut().chain(room.current_item.as_mut()).filter(|q| q.id == id) {
                q.subtitles = Some(tracks.clone());
            }
        }
        "QUEUE_ITEM_META" => {
            let id = data.item_id.unwrap_or_default();
            for q in room.queue.iter_mut().chain(room.current_item.as_mut()).filter(|q| q.id == id) {
                // `null` is a duration nobody knows; a field left out changes nothing.
                if action.payload.0.contains("\"duration\":") {
                    q.duration = data.duration.as_ref().and_then(|d| json::read(&d.0));
                }
                if let Some(live) = data.live {
                    q.live = live;
                }
                if let Some(title) = &data.title {
                    q.title.clone_from(title);
                }
            }
        }
        "NOW_PLAYING" => {
            let item = data.item.map(|i| i.adopt(&me));
            let title = item.as_ref().map_or("Unknown", |i| &i.title);
            let line = said("now_playing", format!("Now playing: {title}"));
            if let Some(previous) = std::mem::replace(&mut room.current_item, item) {
                if room.played_items.len() >= 50 {
                    room.played_items.drain(..room.played_items.len() - 49);
                }
                room.played_items.push(previous);
            }
            room.current_index = data.index.unwrap_or(-1.0);
            if let Some(state) = data.video_state {
                room.video_state = state;
            }
            room.skip_votes.clear();
            return line;
        }
        "PLAYBACK_ENDED" => {
            room.current_item = None;
            room.current_index = -1.0;
            room.video_state = data.video_state.unwrap_or_else(|| initial(now));
            room.skip_votes.clear();
        }
        "VOTE_SKIP_UPDATED" => room.skip_votes = data.voters.unwrap_or_default(),
        "VOTE_SKIP_PASSED" => room.skip_votes.clear(),
        "CHAT_REACTION" => {
            let id = data.message_id.unwrap_or_default();
            let reactions = data.reactions.unwrap_or_default();
            for m in room.chat.iter_mut().filter(|m| m.id == id) {
                m.reactions.clone_from(&reactions);
            }
        }
        "MESSAGE_PINNED" => room.pinned_message = data.message,
        "MESSAGE_UNPINNED" => room.pinned_message = None,
        "QUEUE_VOTE_UPDATED" => {
            let id = data.item_id.unwrap_or_default();
            let voters = data.voters.unwrap_or_default();
            for q in room.queue.iter_mut().filter(|q| q.id == id) {
                q.votes = data.votes.unwrap_or(0.0);
                q.voted_by_me = voters.contains(&me);
            }
        }
        "QUEUE_HISTORY_UPDATED" => {
            room.played_items = adopt(data.played_items.unwrap_or_default(), &me).collect();
        }
        "CONTROL_REQUESTED" => {
            if room.control_requests.contains(&user) {
                return None;
            }
            room.control_requests.push(user);
            let mut line = said("leader_change", format!("{name} asked for playback control"));
            if let Some(line) = &mut line
                && (room.is_host() || room.is_leader())
            {
                line.asked = Some(name);
            }
            return line;
        }
        "LEADER_CHANGED" => {
            let leader = data.new_leader_user_id.unwrap_or_default();
            let why = match data.reason.as_deref() {
                Some("failover") => " (the previous leader disconnected)",
                Some("restored") => " again",
                _ => "",
            };
            room.control_requests.retain(|id| *id != leader);
            for m in &mut room.members {
                m.is_leader = m.user_id == leader;
            }
            room.leader_user_id = leader;
            let who = data.new_leader_user_name.unwrap_or_default();
            return said("leader_change", format!("{who} is now the leader{why}"));
        }
        "MEMBER_BANNED" => {
            room.members.retain(|m| m.user_id != user);
            room.banned_users.push(Banned {
                user_id: user,
                user_name: name,
                banned_at: data.banned_at.unwrap_or(0.0),
                banned_by: data.banned_by.unwrap_or_default(),
                reason: data.reason,
            });
        }
        "MEMBER_UNBANNED" => room.banned_users.retain(|b| b.user_id != user),
        "MEMBER_STATUS_CHANGED" => {
            let status = data.status.unwrap_or_default();
            for m in room.members.iter_mut().filter(|m| m.user_id == user) {
                m.status.clone_from(&status);
            }
        }
        _ => {}
    }
    None
}

/// `{ ...settings, ...payload }`, field by field.
fn merge_settings(room: &mut Room, payload: &str) {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Patch {
        is_public: Option<bool>,
        max_members: Option<u32>,
        allow_member_queue: Option<bool>,
        allow_member_skip: Option<bool>,
        auto_play: Option<bool>,
        password: Option<Raw>,
        queue_voting: Option<bool>,
        auto_sort_by_votes: Option<bool>,
        loop_queue: Option<bool>,
        custom_reactions: Option<Raw>,
        wait_for_slow_peers: Option<bool>,
    }
    let Some(patch) = json::read::<Patch>(payload) else { return };
    let s = &mut room.settings;
    macro_rules! take {
        ($($field:ident),*) => { $( if let Some(v) = patch.$field { s.$field = v; } )* };
    }
    take!(is_public, max_members, allow_member_queue, allow_member_skip, auto_play);
    take!(queue_voting, auto_sort_by_votes, loop_queue, wait_for_slow_peers);
    // `null` clears these; an `Option` alone cannot tell it from a field left out.
    if payload.contains("\"password\":") {
        s.password = patch.password.and_then(|v| json::read(&v.0));
    }
    if payload.contains("\"customReactions\":") {
        s.custom_reactions = patch.custom_reactions.and_then(|v| json::read(&v.0));
    }
}

/// An erased member's name leaves everything it is on.
fn erase(room: &mut Room, user: &str, name: &str) {
    for m in room.members.iter_mut().filter(|m| m.user_id == user) {
        m.user_name = name.into();
        m.avatar_url = None;
    }
    // Who wrote what is quoted, as the chat stood before the names changed: the first message of that id.
    let mut authors = std::collections::BTreeMap::new();
    for m in &room.chat {
        authors.entry(m.id.clone()).or_insert_with(|| m.user_id.clone());
    }
    for m in &mut room.chat {
        if m.user_id == user {
            m.user_name = name.into();
        }
        if m.reply_to_user_name.is_some()
            && m.reply_to_id.as_ref().and_then(|id| authors.get(id)).is_some_and(|who| who == user)
        {
            m.reply_to_user_name = Some(name.into());
        }
    }
    if let Some(pinned) = room.pinned_message.as_mut().filter(|m| m.user_id == user) {
        pinned.user_name = name.into();
    }
    for q in room.queue.iter_mut().chain(room.current_item.as_mut()).chain(&mut room.played_items) {
        if q.added_by == user {
            q.added_by_name = name.into();
        }
    }
    for b in room.banned_users.iter_mut().filter(|b| b.user_id == user) {
        b.user_name = name.into();
    }
    room.typing_users.retain(|id| id != user);
}

/// A moderator removed a message (`withoutChatMessage`).
pub fn remove_message(room: &mut Room, id: &str) {
    room.chat.retain(|m| m.id != id);
    for m in &mut room.chat {
        if m.reply_to_id.as_deref() == Some(id) {
            m.reply_to_content = None;
            m.reply_to_user_name = None;
            m.reply_to_removed = true;
        }
    }
    if room.pinned_message.as_ref().is_some_and(|m| m.id == id) {
        room.pinned_message = None;
    }
}
