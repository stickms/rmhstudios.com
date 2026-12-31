//! What the library's table and shelves share (`library-filters.ts`). The API's query schema is the server's; the
//! address contract is `library_search`.

use kit::json::Raw;
use serde::{Deserialize, Deserializer};

pub use super::library_search::*;
use super::types::SliceSong;

/// What `?random=1` may be held to.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RandomConstraints {
    pub duration_min: Option<u32>,
    pub duration_max: Option<u32>,
    pub unplayed_only: bool,
    pub liked_only: bool,
}

pub const DEFAULT_RANDOM_CONSTRAINTS: RandomConstraints =
    RandomConstraints { duration_min: None, duration_max: None, unplayed_only: false, liked_only: false };

/// How many rows the recently-played shelf shows.
pub const RECENTLY_PLAYED_LIMIT: usize = 12;

/// A song with what the library adds. It reads as the song it is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LibrarySong {
    pub song: SliceSong,
    pub best_score: Option<f64>,
    pub last_played_at: Option<String>,
    pub artist_key: Option<String>,
    /// 0 to 20, of the hardest public chart.
    pub chart_rating: Option<f64>,
    /// 64 values of note density.
    pub density_strip: Option<Vec<f64>>,
}

impl std::ops::Deref for LibrarySong {
    type Target = SliceSong;
    fn deref(&self) -> &SliceSong {
        &self.song
    }
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Extra {
    best_score: Option<f64>,
    last_played_at: Option<String>,
    artist_key: Option<String>,
    chart_rating: Option<f64>,
    density_strip: Option<Vec<f64>>,
}

/// Read twice, once as the song and once for the rest: a flattened struct would cost the reader more.
impl<'de> Deserialize<'de> for LibrarySong {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        use serde::de::Error;
        let raw = Raw::deserialize(from)?;
        let (Some(song), Some(extra)) = (kit::json::read::<SliceSong>(&raw.0), kit::json::read::<Extra>(&raw.0)) else {
            return Err(D::Error::custom("song"));
        };
        let Extra { best_score, last_played_at, artist_key, chart_rating, density_strip } = extra;
        Ok(Self { song, best_score, last_played_at, artist_key, chart_rating, density_strip })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LibrarySongPage {
    pub songs: Vec<LibrarySong>,
    pub next_cursor: Option<String>,
    pub total: Option<f64>,
}

#[derive(Debug)]
pub struct LibraryTableColumn {
    pub key: LibrarySort,
    pub label_key: &'static str,
    pub default_label: &'static str,
    pub default_dir: SortDirection,
    pub numeric: bool,
    pub requires_auth: bool,
}

const fn column(
    key: LibrarySort,
    label_key: &'static str,
    default_label: &'static str,
    default_dir: SortDirection,
    numeric: bool,
    requires_auth: bool,
) -> LibraryTableColumn {
    LibraryTableColumn { key, label_key, default_label, default_dir, numeric, requires_auth }
}

pub static LIBRARY_TABLE_COLUMNS: [LibraryTableColumn; 6] = {
    use LibrarySort as S;
    use SortDirection::{Asc, Desc};
    [
        column(S::Title, "table-col-title", "Title", Asc, false, false),
        column(S::Artist, "table-col-artist", "Artist", Asc, false, false),
        column(S::Bpm, "table-col-bpm", "BPM", Asc, true, false),
        column(S::Duration, "table-col-duration", "Duration", Asc, true, false),
        column(S::YourScore, "table-col-your-score", "Your Best", Desc, true, true),
        column(S::Plays, "table-col-plays", "Plays", Desc, true, false),
    ]
};

/// `125` is `2:05`.
pub fn format_song_duration(seconds: f64) -> String {
    let total = (seconds + 0.5).floor().max(0.0) as u64;
    let rest = (total % 60).to_string();
    [(total / 60).to_string().as_str(), ":", if rest.len() < 2 { "0" } else { "" }, &rest].concat()
}
