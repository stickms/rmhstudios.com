//! What the landing's endpoints answer (the contracts in `lib/rmhtube/`).

use serde::Deserialize;

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Person {
    pub id: String,
    pub name: Option<String>,
    pub handle: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Party {
    pub room_id: String,
    pub name: String,
    pub scheduled_for: String,
    pub host: Person,
    pub going_count: f64,
    pub viewer_going: bool,
    pub viewer_is_host: bool,
}

#[derive(Deserialize)]
pub struct Parties {
    pub parties: Vec<Party>,
}

#[derive(Deserialize)]
pub struct Saved {
    pub party: Party,
}

#[derive(Deserialize)]
pub struct Hosts {
    pub hosts: Vec<Person>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Counters {
    pub total_watch_time_minutes: f64,
    pub videos_watched: f64,
    pub rooms_created: f64,
    pub rooms_joined: f64,
    pub messages_sent: f64,
    pub reactions_used: f64,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Day {
    pub day: String,
    pub minutes: f64,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Watching {
    pub counters: Counters,
    pub paused: bool,
    pub days: Vec<Day>,
}

impl Watching {
    /// `isEmptyStats`.
    pub fn empty(&self) -> bool {
        let c = &self.counters;
        [
            c.total_watch_time_minutes,
            c.videos_watched,
            c.rooms_created,
            c.rooms_joined,
            c.messages_sent,
            c.reactions_used,
        ]
        .iter()
        .all(|v| *v == 0.0)
            && self.days.iter().all(|d| d.minutes == 0.0)
    }
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Refusal {
    pub error: Option<String>,
    pub code: Option<String>,
    pub reason: Option<String>,
}
