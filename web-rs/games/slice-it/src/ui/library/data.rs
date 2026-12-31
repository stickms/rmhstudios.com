//! What the endpoints send and take that only the library reads (`slice-it.contract.ts`, `packs.contract.ts`).

use serde::{Deserialize, Serialize};

use crate::engine::library_filters::LibrarySong;
use crate::engine::packs::PackSummary;
use crate::engine::types::SliceSong;

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Artist {
    pub key: String,
    pub display: String,
    pub song_count: u32,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Artists {
    pub artists: Vec<Artist>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Random {
    pub song: Option<SliceSong>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Liked {
    pub liked: bool,
    pub like_count: f64,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Author {
    pub name: Option<String>,
    pub username: Option<String>,
}

/// A chart of a song (`ChartSummary`). No id is the generated one.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Chart {
    pub id: Option<String>,
    pub difficulty: String,
    pub name: String,
    pub rating: Option<f64>,
    pub status: String,
    pub rank_status: String,
    pub is_generated: bool,
    pub author: Option<Author>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Charts {
    pub charts: Vec<Chart>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Commenter {
    pub name: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Comment {
    pub id: String,
    pub content: String,
    pub created_at: String,
    pub is_own: bool,
    pub user: Commenter,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Comments {
    pub comments: Vec<Comment>,
}

#[derive(Serialize)]
pub struct NewComment<'a> {
    pub content: &'a str,
}

/// The song an edit answers with: only its cover is read.
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Saved {
    pub cover_url: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct SavedSong {
    pub song: Saved,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Failure {
    pub error: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Notes {
    pub expert: Option<f64>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Uploaded {
    pub error: Option<String>,
    pub notes: Option<Notes>,
    pub charting: bool,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Packs {
    pub packs: Vec<PackSummary>,
}

#[derive(Deserialize)]
pub struct PackDetail {
    pub pack: PackSummary,
    #[serde(default)]
    pub songs: Vec<LibrarySong>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NewPack<'a> {
    pub title: &'a str,
    pub kind: &'static str,
    pub is_public: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub song_ids: Option<[&'a str; 1]>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Publish {
    pub is_public: bool,
}

#[derive(Default, Serialize)]
pub struct Items<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub add: Option<[&'a str; 1]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remove: Option<[&'a str; 1]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub order: Option<Vec<&'a str>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report<'a> {
    pub entity_type: &'a str,
    pub entity_id: &'a str,
    pub reason: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<&'a str>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Reported {
    pub already_reported: bool,
}
