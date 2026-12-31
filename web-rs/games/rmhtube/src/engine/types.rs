//! What the hub and the client say to each other (`lib/rmhtube/types.ts`). The hub's messages are today's, unchanged.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub is_public: bool,
    pub max_members: u32,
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

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    Vod,
    Live,
}

/// The anchor: a position that was true at an instant on the server's clock.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct VideoState {
    pub mode: Mode,
    pub playing: bool,
    pub current_time: f64,
    pub playback_rate: f64,
    pub updated_at: f64,
    pub stalled: bool,
    pub rev: f64,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Message {
    pub id: String,
    pub user_id: String,
    pub user_name: String,
    pub content: String,
    pub created_at: f64,
    pub reply_to_id: Option<String>,
    pub reply_to_content: Option<String>,
    pub reply_to_user_name: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub reply_to_removed: bool,
    pub mentions: Vec<String>,
    /// By emoji, who reacted.
    pub reactions: std::collections::BTreeMap<String, Vec<String>>,
    pub timestamp: Option<f64>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Queued {
    pub user_name: String,
    pub playlist_name: String,
    pub count: u32,
}

/// A line this page words itself. `content` is the English.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct System {
    pub id: String,
    pub event: String,
    pub content: String,
    pub created_at: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub playlist_queued: Option<Queued>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Member {
    pub user_id: String,
    pub user_name: String,
    pub avatar_url: Option<String>,
    pub is_connected: bool,
    pub is_host: bool,
    pub is_leader: bool,
    pub role: String,
    /// `watching`, `afk` or `brb`.
    pub status: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Label {
    pub id: String,
    pub label: String,
    pub lang: Option<String>,
    pub cue_count: f64,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Item {
    pub id: String,
    pub url: String,
    pub media_type: String,
    pub title: String,
    pub duration: Option<f64>,
    pub thumbnail_url: Option<String>,
    pub added_by: String,
    pub added_by_name: String,
    pub added_at: f64,
    pub position: f64,
    pub votes: f64,
    pub voted_by_me: bool,
    pub live: bool,
    pub subtitles: Option<Vec<Label>>,
    /// A broadcast item carries who voted; `adopt` turns it into `voted_by_me`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub voters: Option<Vec<String>>,
}

impl Item {
    pub fn adopt(mut self, me: &str) -> Self {
        if let Some(voters) = self.voters.take() {
            self.voted_by_me = voters.iter().any(|v| v == me);
        }
        self
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Banned {
    pub user_id: String,
    pub user_name: String,
    pub banned_at: f64,
    pub banned_by: String,
    pub reason: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Room {
    pub room_id: String,
    pub name: Option<String>,
    pub host_user_id: String,
    pub leader_user_id: String,
    pub settings: Settings,
    pub members: Vec<Member>,
    pub queue: Vec<Item>,
    pub current_item: Option<Item>,
    pub current_index: f64,
    pub video_state: VideoState,
    pub chat: Vec<Message>,
    pub skip_votes: Vec<String>,
    pub my_user_id: String,
    pub seq: f64,
    pub typing_users: Vec<String>,
    pub pinned_message: Option<Message>,
    pub played_items: Vec<Item>,
    pub banned_users: Vec<Banned>,
    pub control_requests: Vec<String>,
}

impl Room {
    pub fn is_host(&self) -> bool {
        self.my_user_id == self.host_user_id
    }
    pub fn is_leader(&self) -> bool {
        self.my_user_id == self.leader_user_id
    }
    pub fn me(&self) -> Option<&Member> {
        self.members.iter().find(|m| m.user_id == self.my_user_id)
    }
}

/// A room the hub lists to anybody (`PublicRoomInfo`).
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct PublicRoom {
    pub room_id: String,
    pub name: Option<String>,
    pub host_name: String,
    pub member_count: u32,
    pub max_members: u32,
    pub current_video: Option<String>,
    pub has_password: bool,
    pub scheduled_for: Option<f64>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Visit {
    pub room_id: String,
    pub room_name: Option<String>,
    pub host_name: String,
    pub last_visited: f64,
    pub video_count: u32,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct VisitStatus {
    pub room_id: String,
    pub is_open: bool,
    pub member_count: u32,
    pub max_members: u32,
    pub host_name: Option<String>,
    pub current_video: Option<String>,
}
