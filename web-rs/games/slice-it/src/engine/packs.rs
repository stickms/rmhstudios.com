//! L16: packs, what the screens need of `packs.ts`. Positions and request schemas are the server's.

use serde::{Deserialize, Serialize};

use super::artist::encode_uri_component;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PackKind {
    #[default]
    Pack,
    Course,
    /// Made by a multi-track upload, never by hand.
    Album,
}

impl PackKind {
    pub fn word(self) -> &'static str {
        match self {
            Self::Pack => "pack",
            Self::Course => "course",
            Self::Album => "album",
        }
    }
}

pub static PACK_KINDS: [PackKind; 3] = [PackKind::Pack, PackKind::Course, PackKind::Album];
/// The kinds the builder offers.
pub static AUTHORABLE_PACK_KINDS: [PackKind; 2] = [PackKind::Pack, PackKind::Course];

pub const PACK_TITLE_MAX: usize = 120;
pub const PACK_DESCRIPTION_MAX: usize = 2000;
pub const PACK_ITEM_MAX: usize = 200;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PackCurator {
    pub id: String,
    pub name: String,
    pub image: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PackSummary {
    pub id: String,
    pub title: String,
    pub description: Option<String>,
    pub cover_url: Option<String>,
    pub kind: PackKind,
    pub is_public: bool,
    pub artist_key: Option<String>,
    pub song_count: u32,
    pub created_at: String,
    pub curator: PackCurator,
    pub is_owner: bool,
}

/// The library filtered to one pack.
pub fn pack_library_path(pack_id: &str) -> String {
    ["/slice-it?packId=", &encode_uri_component(pack_id)].concat()
}
