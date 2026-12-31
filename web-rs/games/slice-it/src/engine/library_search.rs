//! The library's address: sorts, directions, views and the checking of `/slice-it` search params (`library-search.ts`).

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LibrarySort {
    #[default]
    #[serde(rename = "recent")]
    Recent,
    #[serde(rename = "popular")]
    Popular,
    #[serde(rename = "liked")]
    Liked,
    #[serde(rename = "title")]
    Title,
    #[serde(rename = "duration")]
    Duration,
    #[serde(rename = "difficulty")]
    Difficulty,
    #[serde(rename = "artist")]
    Artist,
    #[serde(rename = "bpm")]
    Bpm,
    #[serde(rename = "plays")]
    Plays,
    #[serde(rename = "yourScore")]
    YourScore,
    /// Only with a query.
    #[serde(rename = "relevance")]
    Relevance,
}

/// `LIBRARY_SORTS`, in order.
pub static LIBRARY_SORTS: [LibrarySort; 11] = {
    use LibrarySort::*;
    [Recent, Popular, Liked, Title, Duration, Difficulty, Artist, Bpm, Plays, YourScore, Relevance]
};

impl LibrarySort {
    pub fn word(self) -> &'static str {
        match self {
            Self::Recent => "recent",
            Self::Popular => "popular",
            Self::Liked => "liked",
            Self::Title => "title",
            Self::Duration => "duration",
            Self::Difficulty => "difficulty",
            Self::Artist => "artist",
            Self::Bpm => "bpm",
            Self::Plays => "plays",
            Self::YourScore => "yourScore",
            Self::Relevance => "relevance",
        }
    }

    pub fn from_word(word: &str) -> Option<Self> {
        LIBRARY_SORTS.into_iter().find(|sort| sort.word() == word)
    }

    /// `DEFAULT_SORT_DIRECTION`.
    pub fn default_direction(self) -> SortDirection {
        match self {
            Self::Title | Self::Duration | Self::Artist | Self::Bpm => SortDirection::Asc,
            _ => SortDirection::Desc,
        }
    }

    /// `AUTH_ONLY_SORTS`: needs a signed-in viewer to mean anything.
    pub fn needs_auth(self) -> bool {
        self == Self::YourScore
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SortDirection {
    Asc,
    Desc,
}

impl SortDirection {
    pub fn word(self) -> &'static str {
        match self {
            Self::Asc => "asc",
            Self::Desc => "desc",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LibraryView {
    #[default]
    Grid,
    Table,
}

impl LibraryView {
    pub fn word(self) -> &'static str {
        match self {
            Self::Grid => "grid",
            Self::Table => "table",
        }
    }
}

/// The search params, checked, with the defaults filled in. Other params (`?lobby=`) are the reader's own to keep.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LibrarySearch {
    pub q: String,
    pub sort: LibrarySort,
    pub artist: Option<String>,
    pub pack_id: Option<String>,
    pub dir: Option<SortDirection>,
    pub view: LibraryView,
}

/// Trimmed, or None when longer than `max` (counted as script counts).
fn bounded(value: &str, max: usize) -> Option<String> {
    let trimmed = value.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
    (trimmed.encode_utf16().count() <= max).then(|| trimmed.to_owned())
}

/// The UUIDs zod takes: versions 1 to 8, and the all-zero and all-f ones.
fn uuid(text: &str) -> bool {
    let bytes = text.as_bytes();
    if text == "00000000-0000-0000-0000-000000000000" || text == "ffffffff-ffff-ffff-ffff-ffffffffffff" {
        return true;
    }
    bytes.len() == 36
        && bytes.iter().enumerate().all(|(i, b)| match i {
            8 | 13 | 18 | 23 => *b == b'-',
            14 => (b'1'..=b'8').contains(b),
            19 => b"89abAB".contains(b),
            _ => b.is_ascii_hexdigit(),
        })
}

/// `normalizeLibrarySearch`: from the decoded pairs of a query string. Never fails.
pub fn normalize_library_search<'a>(params: impl IntoIterator<Item = (&'a str, &'a str)>) -> LibrarySearch {
    let mut out = LibrarySearch::default();
    for (key, value) in params {
        match key {
            "q" => out.q = bounded(value, 120).unwrap_or_default(),
            "sort" => out.sort = LibrarySort::from_word(value).unwrap_or_default(),
            "artist" => out.artist = bounded(value, 200),
            "packId" => out.pack_id = uuid(value).then(|| value.to_owned()),
            "dir" => out.dir = [SortDirection::Asc, SortDirection::Desc].into_iter().find(|dir| dir.word() == value),
            "view" => out.view = if value == "table" { LibraryView::Table } else { LibraryView::Grid },
            _ => {}
        }
    }
    out
}

/// The sort a browse runs under: words with the default sort ask for relevance; relevance without words is recent.
pub fn effective_library_sort(sort: LibrarySort, query: &str) -> LibrarySort {
    let has_query = !query.trim().is_empty();
    match sort {
        LibrarySort::Relevance if !has_query => LibrarySort::Recent,
        LibrarySort::Recent if has_query => LibrarySort::Relevance,
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bad_values_fall_back() {
        let search =
            normalize_library_search([("q", "  drum  "), ("sort", "nope"), ("view", "table"), ("packId", "x")]);
        assert_eq!(search, LibrarySearch { q: "drum".into(), view: LibraryView::Table, ..Default::default() });
        assert_eq!(effective_library_sort(search.sort, &search.q), LibrarySort::Relevance);
        assert_eq!(effective_library_sort(LibrarySort::Relevance, " "), LibrarySort::Recent);
    }
}
