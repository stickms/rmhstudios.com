//! What the hub and the site's API say and are told, by the names TypeScript has (`lib/rmhstudy/types.ts`).

use std::fmt;

use serde::de::{MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    #[default]
    Idle,
    Working,
    ShortBreak,
    LongBreak,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub work_duration_ms: f64,
    pub short_break_ms: f64,
    pub long_break_ms: f64,
    pub sessions_before_long_break: f64,
    pub auto_start_breaks: bool,
    pub auto_start_work: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Timer {
    pub phase: Phase,
    pub remaining_ms: f64,
    pub total_ms: f64,
    pub session_number: f64,
    pub total_sessions: f64,
    pub is_paused: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Member {
    pub user_id: String,
    pub user_name: String,
    pub is_host: bool,
    pub status: String,
    pub tasks_completed: u32,
    pub tasks_total: u32,
}

/// Each emoji with who chose it, in the order the hub has them.
pub type Reactions = Vec<(String, Vec<String>)>;

fn ordered<'de, D: Deserializer<'de>>(from: D) -> Result<Reactions, D::Error> {
    struct Pairs;
    impl<'de> Visitor<'de> for Pairs {
        type Value = Reactions;
        fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
            f.write_str("reactions")
        }
        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Reactions, A::Error> {
            let mut all = Vec::new();
            while let Some(entry) = map.next_entry()? {
                all.push(entry);
            }
            Ok(all)
        }
    }
    from.deserialize_map(Pairs)
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ChatLine {
    pub id: String,
    pub user_id: String,
    pub user_name: String,
    pub message: String,
    #[serde(deserialize_with = "ordered")]
    pub reactions: Reactions,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Reaction {
    pub message_id: String,
    #[serde(deserialize_with = "ordered")]
    pub reactions: Reactions,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Task {
    pub id: String,
    pub text: String,
    pub completed: bool,
}

#[derive(Deserialize)]
pub struct Tasks {
    pub tasks: Vec<Task>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Banned {
    pub user_id: String,
    pub user_name: String,
    pub banned_at: f64,
    pub reason: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Room {
    #[serde(rename = "roomCode")]
    pub code: String,
    pub host_user_id: String,
    pub is_public: bool,
    pub settings: Settings,
    pub members: Vec<Member>,
    #[serde(default)]
    pub banned_users: Vec<Banned>,
    #[serde(default)]
    pub chat: Vec<ChatLine>,
    pub timer: Timer,
    pub my_user_id: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PublicRoom {
    pub room_code: String,
    pub host_user_name: String,
    pub member_count: u32,
    pub max_members: u32,
    pub timer_phase: Phase,
    pub work_duration_ms: f64,
}

#[derive(Deserialize)]
pub struct Browse {
    pub rooms: Option<Vec<PublicRoom>>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Peer {
    pub user_name: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PeerWait {
    pub peers: Vec<Peer>,
    pub kick_at: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PhaseDone {
    pub completed_phase: Phase,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Paused {
    pub phase: Phase,
    pub remaining_ms: f64,
}

#[derive(Deserialize)]
pub struct Problem {
    pub message: Option<String>,
}

// What goes out.

#[derive(Serialize)]
pub struct Nothing {}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Join<'a> {
    pub room_code: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub match_id: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub time_zone: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InRoom<'a> {
    pub room_code: &'a str,
}

/// An answer of the site's API, as a message carries it.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Reply {
    pub status: u16,
    pub text: String,
}

impl Reply {
    pub fn found<T: serde::de::DeserializeOwned>(&self) -> Option<T> {
        kit::Answer { status: self.status, text: self.text.clone() }.found()
    }

    pub fn ok(&self) -> bool {
        (200..300).contains(&self.status)
    }

    /// The sentence the site refused with.
    pub fn error(&self) -> Option<String> {
        kit::json::read::<Problemed>(&self.text).and_then(|p| p.error)
    }
}

impl From<kit::Answer> for Reply {
    fn from(answer: kit::Answer) -> Self {
        Self { status: answer.status, text: answer.text }
    }
}

#[derive(Deserialize)]
struct Problemed {
    error: Option<String>,
}
