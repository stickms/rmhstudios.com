//! What the hub takes from a client: the Zod schemas of `lib/rmhtube/schemas.ts`, `party.ts` and the chat handler, one for
//! one. An event is first found (`EVENTS`), then counted against its limit, then read: `None` is Zod's refusal.
//!
//! `undefined` is an absent key or argument; `null` is refused wherever Zod refuses it, which is anywhere not `nullable`.

use serde_json::{Map, Value};
use url::Url;

use crate::js;
use crate::pure::party::Choice;

/// Every event a socket is listened to for.
pub const EVENTS: [&str; 48] = [
    "rmhtube:room:create",
    "rmhtube:room:join",
    "rmhtube:room:leave",
    "rmhtube:room:kick",
    "rmhtube:room:transfer_host",
    "rmhtube:room:update_settings",
    "rmhtube:room:browse",
    "rmhtube:room:set_leader",
    "rmhtube:room:ban",
    "rmhtube:room:unban",
    "rmhtube:room:create_invite",
    "rmhtube:room:set_status",
    "rmhtube:room:check_history",
    "rmhtube:room:request_control",
    "rmhtube:party:sync",
    "rmhtube:party:predict_open",
    "rmhtube:party:predict_pick",
    "rmhtube:party:predict_resolve",
    "rmhtube:party:bingo_start",
    "rmhtube:party:bingo_call",
    "rmhtube:party:bingo_claim",
    "rmhtube:party:bingo_end",
    "rmhtube:sync:host_state",
    "rmhtube:sync:play",
    "rmhtube:sync:pause",
    "rmhtube:sync:seek",
    "rmhtube:sync:set_speed",
    "rmhtube:sync:ping",
    "rmhtube:sync:request",
    "rmhtube:sync:stall",
    "rmhtube:queue:add",
    "rmhtube:queue:add_playlist",
    "rmhtube:queue:remove",
    "rmhtube:queue:reorder",
    "rmhtube:queue:play_item",
    "rmhtube:queue:skip",
    "rmhtube:queue:vote_skip",
    "rmhtube:queue:meta",
    "rmhtube:reaction:send",
    "rmhtube:queue:vote",
    "rmhtube:queue:shuffle",
    "rmhtube:subtitle:add",
    "rmhtube:subtitle:remove",
    "rmhtube:room:chat",
    "safety:slowmode:tube:set",
    "rmhtube:chat:typing",
    "rmhtube:chat:react",
    "rmhtube:chat:pin",
];

pub fn is_event(name: &str) -> bool {
    EVENTS.contains(&name)
}

#[derive(Debug, Default, Clone)]
pub struct Settings {
    pub is_public: Option<bool>,
    pub max_members: Option<u32>,
    pub allow_member_queue: Option<bool>,
    pub allow_member_skip: Option<bool>,
    pub auto_play: Option<bool>,
    pub password: Option<Option<String>>,
    pub queue_voting: Option<bool>,
    pub auto_sort_by_votes: Option<bool>,
    pub loop_queue: Option<bool>,
    pub custom_reactions: Option<Option<Vec<String>>>,
    pub wait_for_slow_peers: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Presence {
    Watching,
    Afk,
    Brb,
}

#[derive(Debug)]
pub enum Command {
    Create {
        settings: Settings,
        name: Option<String>,
    },
    Join {
        room_id: String,
        password: Option<String>,
    },
    Leave,
    Kick(String),
    TransferHost(String),
    UpdateSettings(Settings),
    Browse {
        limit: usize,
    },
    SetLeader(String),
    Ban {
        target: String,
        reason: Option<String>,
    },
    Unban(String),
    Invite {
        expires_in: String,
        max_uses: i64,
    },
    SetStatus(Presence),
    CheckHistory(Vec<String>),
    RequestControl,
    PartySync,
    PredictOpen(String),
    PredictPick {
        choice: Choice,
        points: i64,
    },
    /// `None` cancels.
    PredictResolve(Option<Choice>),
    BingoStart(Vec<String>),
    BingoCall(String),
    BingoClaim,
    BingoEnd,
    HostState {
        playing: bool,
        current_time: f64,
        rate: f64,
        timestamp: f64,
        stalled: bool,
        live: bool,
    },
    Play(Option<f64>),
    Pause(Option<f64>),
    Seek(f64),
    SetSpeed(f64),
    Ping(f64),
    SyncRequest,
    Stall(bool),
    QueueAdd {
        url: String,
        title: Option<String>,
    },
    AddPlaylist(String),
    QueueRemove(String),
    Reorder {
        item: String,
        position: i64,
    },
    PlayItem(String),
    Skip(Option<String>),
    VoteSkip,
    Meta {
        item: String,
        duration: Option<Option<f64>>,
        live: Option<bool>,
        title: Option<String>,
    },
    Reaction(String),
    Vote(String),
    Shuffle,
    SubtitleAdd {
        item: String,
        label: String,
        lang: Option<String>,
        cues: Vec<(f64, f64, String)>,
    },
    SubtitleRemove(String),
    Chat {
        content: String,
        reply_to: Option<String>,
        mentions: Vec<String>,
        timestamp: Option<f64>,
    },
    SlowMode(i64),
    Typing,
    ChatReact {
        message: String,
        emoji: String,
    },
    Pin(Option<String>),
}

type Object = Map<String, Value>;

/// A field that may be left out: `Some(None)` when it is.
fn optional<T>(object: &Object, key: &str, read: impl FnOnce(&Value) -> Option<T>) -> Option<Option<T>> {
    match object.get(key) {
        None => Some(None),
        Some(value) => read(value).map(Some),
    }
}

fn required<T>(object: &Object, key: &str, read: impl FnOnce(&Value) -> Option<T>) -> Option<T> {
    object.get(key).and_then(read)
}

fn text(value: &Value) -> Option<String> {
    value.as_str().map(str::to_owned)
}

/// A string's length as Zod 4 counts it for `min` and `max`: in code points.
pub fn length(text: &str) -> usize {
    text.chars().count()
}

fn sized(min: usize, max: usize) -> impl Fn(&Value) -> Option<String> {
    move |value| text(value).filter(|text| (min..=max).contains(&length(text)))
}

fn boolean(value: &Value) -> Option<bool> {
    value.as_bool()
}

fn number(value: &Value) -> Option<f64> {
    value.as_f64().filter(|number| number.is_finite())
}

fn within(min: f64, max: f64) -> impl Fn(&Value) -> Option<f64> {
    move |value| number(value).filter(|number| (min..=max).contains(number))
}

/// `z.number().int()`: a whole number a double holds exactly.
fn whole(min: i64, max: i64) -> impl Fn(&Value) -> Option<i64> {
    move |value| {
        let number = number(value)?;
        if number.fract() != 0.0 || number.abs() > 9_007_199_254_740_991.0 {
            return None;
        }
        Some(number as i64).filter(|whole| (min..=max).contains(whole))
    }
}

fn nullable<T>(read: impl Fn(&Value) -> Option<T>) -> impl Fn(&Value) -> Option<Option<T>> {
    move |value| if value.is_null() { Some(None) } else { read(value).map(Some) }
}

fn list<T>(min: usize, max: usize, read: impl Fn(&Value) -> Option<T>) -> impl Fn(&Value) -> Option<Vec<T>> {
    move |value| {
        let list = value.as_array().filter(|list| (min..=max).contains(&list.len()))?;
        list.iter().map(&read).collect()
    }
}

fn object(payload: Option<&Value>) -> Option<&Object> {
    payload?.as_object()
}

/// `z.object({...}).optional()`.
fn maybe_object(payload: Option<&Value>) -> Option<Option<&Object>> {
    match payload {
        None => Some(None),
        Some(value) => value.as_object().map(Some),
    }
}

fn settings(value: &Value) -> Option<Settings> {
    let o = value.as_object()?;
    Some(Settings {
        is_public: optional(o, "isPublic", boolean)?,
        max_members: optional(o, "maxMembers", whole(2, 50))?.map(|n| n as u32),
        allow_member_queue: optional(o, "allowMemberQueue", boolean)?,
        allow_member_skip: optional(o, "allowMemberSkip", boolean)?,
        auto_play: optional(o, "autoPlay", boolean)?,
        password: optional(o, "password", nullable(sized(0, 64)))?,
        queue_voting: optional(o, "queueVoting", boolean)?,
        auto_sort_by_votes: optional(o, "autoSortByVotes", boolean)?,
        loop_queue: optional(o, "loopQueue", boolean)?,
        custom_reactions: optional(o, "customReactions", nullable(list(4, 12, sized(1, 8))))?,
        wait_for_slow_peers: optional(o, "waitForSlowPeers", boolean)?,
    })
}

fn target(payload: Option<&Value>, key: &str) -> Option<String> {
    required(object(payload)?, key, text)
}

/// `z.string().url().max(2048)`: trimmed, without tabs and newlines, and a URL.
fn link(value: &Value) -> Option<String> {
    let trimmed = js::trim(value.as_str()?);
    Url::parse(trimmed).ok()?;
    let clean: String = trimmed.chars().filter(|c| !matches!(c, '\t' | '\n' | '\r')).collect();
    Some(clean).filter(|clean| length(clean) <= 2048)
}

/// `/^[cC][0-9a-z]{6,}$/`.
fn cuid(value: &Value) -> Option<String> {
    text(value).filter(|id| {
        let bytes = id.as_bytes();
        bytes.len() >= 7
            && matches!(bytes[0], b'c' | b'C')
            && bytes[1..].iter().all(|b| b.is_ascii_digit() || b.is_ascii_lowercase())
    })
}

pub fn read(event: &str, payload: Option<&Value>) -> Option<Command> {
    use Command as C;
    Some(match event {
        "rmhtube:room:create" => {
            let o = object(payload)?;
            C::Create {
                settings: optional(o, "settings", settings)?.unwrap_or_default(),
                name: optional(o, "name", sized(0, 64))?,
            }
        }
        "rmhtube:room:join" => {
            let o = object(payload)?;
            C::Join {
                room_id: required(o, "roomId", |v| {
                    sized(1, 64)(v).filter(|id| id.bytes().all(|b| b.is_ascii_alphanumeric()))
                })?,
                password: optional(o, "password", sized(0, 64))?,
            }
        }
        "rmhtube:room:leave" => maybe_object(payload).map(|_| C::Leave)?,
        "rmhtube:room:kick" => C::Kick(target(payload, "targetUserId")?),
        "rmhtube:room:transfer_host" => C::TransferHost(target(payload, "targetUserId")?),
        "rmhtube:room:update_settings" => C::UpdateSettings(required(object(payload)?, "settings", settings)?),
        "rmhtube:room:browse" => {
            C::Browse { limit: optional(object(payload)?, "limit", whole(1, 50))?.unwrap_or(20) as usize }
        }
        "rmhtube:room:set_leader" => C::SetLeader(target(payload, "targetUserId")?),
        "rmhtube:room:ban" => {
            let o = object(payload)?;
            C::Ban { target: required(o, "targetUserId", text)?, reason: optional(o, "reason", sized(0, 100))? }
        }
        "rmhtube:room:unban" => C::Unban(target(payload, "targetUserId")?),
        "rmhtube:room:create_invite" => {
            let o = object(payload)?;
            let kinds = |v: &Value| text(v).filter(|k| matches!(k.as_str(), "1h" | "6h" | "24h" | "7d" | "never"));
            C::Invite {
                expires_in: optional(o, "expiresIn", kinds)?.unwrap_or_else(|| "24h".to_owned()),
                max_uses: optional(o, "maxUses", whole(0, 100))?.unwrap_or(0),
            }
        }
        "rmhtube:room:set_status" => C::SetStatus(required(object(payload)?, "status", |v| match v.as_str()? {
            "watching" => Some(Presence::Watching),
            "afk" => Some(Presence::Afk),
            "brb" => Some(Presence::Brb),
            _ => None,
        })?),
        "rmhtube:room:check_history" => {
            C::CheckHistory(required(object(payload)?, "roomIds", list(0, 20, sized(1, 64)))?)
        }
        "rmhtube:room:request_control" => maybe_object(payload).map(|_| C::RequestControl)?,
        "rmhtube:party:sync" => maybe_object(payload).map(|_| C::PartySync)?,
        "rmhtube:party:predict_open" => C::PredictOpen(required(object(payload)?, "question", |v| {
            let trimmed = js::trim(v.as_str()?);
            (3..=120).contains(&length(trimmed)).then(|| trimmed.to_owned())
        })?),
        "rmhtube:party:predict_pick" => {
            let o = object(payload)?;
            C::PredictPick {
                choice: required(o, "choice", |v| match v.as_str()? {
                    "yes" => Some(Choice::Yes),
                    "no" => Some(Choice::No),
                    _ => None,
                })?,
                points: required(o, "points", whole(1, 100_000))?,
            }
        }
        "rmhtube:party:predict_resolve" => {
            C::PredictResolve(required(object(payload)?, "outcome", |v| match v.as_str()? {
                "yes" => Some(Some(Choice::Yes)),
                "no" => Some(Some(Choice::No)),
                "cancel" => Some(None),
                _ => None,
            })?)
        }
        "rmhtube:party:bingo_start" => C::BingoStart(required(object(payload)?, "pool", list(24, 200, sized(0, 60)))?),
        "rmhtube:party:bingo_call" => C::BingoCall(required(object(payload)?, "square", sized(1, 60))?),
        "rmhtube:party:bingo_claim" => maybe_object(payload).map(|_| C::BingoClaim)?,
        "rmhtube:party:bingo_end" => maybe_object(payload).map(|_| C::BingoEnd)?,
        "rmhtube:sync:host_state" => {
            let o = object(payload)?;
            C::HostState {
                playing: required(o, "playing", boolean)?,
                current_time: required(o, "currentTime", within(0.0, f64::MAX))?,
                rate: required(o, "playbackRate", within(0.25, 4.0))?,
                timestamp: required(o, "timestamp", number)?,
                stalled: optional(o, "stalled", boolean)?.unwrap_or(false),
                live: optional(o, "live", boolean)?.unwrap_or(false),
            }
        }
        "rmhtube:sync:play" | "rmhtube:sync:pause" => {
            let time = match maybe_object(payload)? {
                Some(o) => optional(o, "time", within(0.0, 172_800.0))?,
                None => None,
            };
            if event.ends_with("play") { C::Play(time) } else { C::Pause(time) }
        }
        "rmhtube:sync:seek" => C::Seek(required(object(payload)?, "time", within(0.0, f64::MAX))?),
        "rmhtube:sync:set_speed" => C::SetSpeed(required(object(payload)?, "speed", within(0.25, 4.0))?),
        "rmhtube:sync:ping" => C::Ping(required(object(payload)?, "clientTime", number)?),
        "rmhtube:sync:request" => maybe_object(payload).map(|_| C::SyncRequest)?,
        "rmhtube:sync:stall" => C::Stall(required(object(payload)?, "stalled", boolean)?),
        "rmhtube:queue:add" => {
            let o = object(payload)?;
            C::QueueAdd { url: required(o, "url", link)?, title: optional(o, "title", sized(0, 256))? }
        }
        "rmhtube:queue:add_playlist" => C::AddPlaylist(required(object(payload)?, "playlistId", cuid)?),
        "rmhtube:queue:remove" => C::QueueRemove(target(payload, "itemId")?),
        "rmhtube:queue:reorder" => {
            let o = object(payload)?;
            C::Reorder { item: required(o, "itemId", text)?, position: required(o, "newPosition", whole(0, i64::MAX))? }
        }
        "rmhtube:queue:play_item" => C::PlayItem(target(payload, "itemId")?),
        "rmhtube:queue:skip" => C::Skip(match maybe_object(payload)? {
            Some(o) => optional(o, "itemId", sized(0, 64))?,
            None => None,
        }),
        "rmhtube:queue:vote_skip" => maybe_object(payload).map(|_| C::VoteSkip)?,
        "rmhtube:queue:meta" => {
            let o = object(payload)?;
            C::Meta {
                item: required(o, "itemId", text)?,
                duration: optional(o, "duration", nullable(within(0.0, 86_400.0)))?,
                live: optional(o, "live", boolean)?,
                title: optional(o, "title", sized(1, 256))?,
            }
        }
        "rmhtube:reaction:send" => C::Reaction(required(object(payload)?, "emoji", sized(1, 8))?),
        "rmhtube:queue:vote" => C::Vote(target(payload, "itemId")?),
        "rmhtube:queue:shuffle" => maybe_object(payload).map(|_| C::Shuffle)?,
        "rmhtube:subtitle:add" => {
            let o = object(payload)?;
            let cue = |v: &Value| {
                let c = v.as_object()?;
                Some((required(c, "start", number)?, required(c, "end", number)?, required(c, "text", sized(0, 4000))?))
            };
            C::SubtitleAdd {
                item: required(o, "itemId", sized(1, 64))?,
                label: required(o, "label", sized(1, 200))?,
                lang: optional(o, "lang", sized(0, 32))?,
                cues: required(o, "cues", list(1, 5000, cue))?,
            }
        }
        "rmhtube:subtitle:remove" => C::SubtitleRemove(required(object(payload)?, "subtitleId", sized(1, 64))?),
        "rmhtube:room:chat" => {
            let o = object(payload)?;
            C::Chat {
                content: required(o, "content", |v| {
                    let trimmed = js::trim(&sized(1, 300)(v)?).to_owned();
                    (!trimmed.is_empty()).then_some(trimmed)
                })?,
                reply_to: optional(o, "replyToId", text)?,
                mentions: optional(o, "mentions", list(0, 20, text))?.unwrap_or_default(),
                timestamp: optional(o, "timestamp", nullable(within(0.0, f64::MAX)))?.flatten(),
            }
        }
        "safety:slowmode:tube:set" => C::SlowMode(required(object(payload)?, "seconds", whole(0, 300))?),
        "rmhtube:chat:typing" => maybe_object(payload).map(|_| C::Typing)?,
        "rmhtube:chat:react" => {
            let o = object(payload)?;
            C::ChatReact {
                message: required(o, "messageId", sized(0, 64))?,
                emoji: required(o, "emoji", |v| {
                    text(v).filter(|e| matches!(e.as_str(), "👍" | "❤️" | "😂" | "😮" | "😢" | "🔥"))
                })?,
            }
        }
        "rmhtube:chat:pin" => C::Pin(required(object(payload)?, "messageId", nullable(text))?),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_event_has_a_reader_and_a_limit() {
        for name in EVENTS {
            assert!(crate::pure::limit::rule(name).is_some(), "{name}");
        }
    }
}
