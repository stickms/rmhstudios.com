//! What this device keeps (`rmhtube-settings`), in zustand's own shape, read as `sanitizeSettings` reads it: a key of
//! the wrong kind is its default, and a key nobody reads any more is dropped.

use kit::json::{self, Raw};
use serde::{Deserialize, Serialize};

use super::types::Visit;

pub const KEY: &str = "rmhtube-settings";

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Own {
    pub master_volume: f64,
    pub muted: bool,
    pub captions_enabled: bool,
    pub theme: String,
    pub layout_density: String,
    pub theater_mode: bool,
    pub show_timestamps: bool,
    pub show_system_messages: bool,
    pub room_history: Vec<Visit>,
    pub favorite_rooms: Vec<String>,
    pub has_seen_tour: bool,
}

impl Default for Own {
    fn default() -> Self {
        Self {
            master_volume: 0.7,
            muted: false,
            captions_enabled: false,
            theme: "light".into(),
            layout_density: "comfortable".into(),
            theater_mode: false,
            show_timestamps: true,
            show_system_messages: true,
            room_history: Vec::new(),
            favorite_rooms: Vec::new(),
            has_seen_tour: false,
        }
    }
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Kept {
    master_volume: Option<Raw>,
    muted: Option<Raw>,
    captions_enabled: Option<Raw>,
    theme: Option<Raw>,
    layout_density: Option<Raw>,
    theater_mode: Option<Raw>,
    show_timestamps: Option<Raw>,
    show_system_messages: Option<Raw>,
    room_history: Option<Raw>,
    favorite_rooms: Option<Raw>,
    has_seen_tour: Option<Raw>,
}

#[derive(Deserialize)]
struct Read {
    state: ReadState,
}

#[derive(Deserialize)]
struct ReadState {
    #[serde(default)]
    settings: Option<Kept>,
}

#[derive(Serialize)]
struct Write<'a> {
    state: WriteState<'a>,
    version: u32,
}

#[derive(Serialize)]
struct WriteState<'a> {
    settings: &'a Own,
}

impl Own {
    pub fn read(stored: Option<&str>) -> Self {
        let kept = stored.and_then(json::read::<Read>).and_then(|r| r.state.settings).unwrap_or_default();
        let mut own = Self::default();
        macro_rules! take {
            ($($field:ident),*) => {
                $( if let Some(value) = kept.$field.and_then(|raw| json::read(&raw.0)) { own.$field = value; } )*
            };
        }
        take!(master_volume, muted, captions_enabled, theme, layout_density, theater_mode);
        take!(show_timestamps, show_system_messages, room_history, favorite_rooms, has_seen_tour);
        own
    }

    pub fn write(&self) -> String {
        json::write(&Write { state: WriteState { settings: self }, version: 0 }).unwrap_or_default()
    }

    /// `toggleFavoriteRoom`: at most ten.
    pub fn toggle_favorite(&mut self, room: &str) {
        if let Some(at) = self.favorite_rooms.iter().position(|id| id == room) {
            self.favorite_rooms.remove(at);
        } else {
            self.favorite_rooms.truncate(9);
            self.favorite_rooms.push(room.into());
        }
    }

    pub fn forget_room(&mut self, room: &str) {
        self.room_history.retain(|r| r.room_id != room);
        self.favorite_rooms.retain(|id| id != room);
    }
}
