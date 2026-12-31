//! `lib/rmhmusic/songbook/`: what the songbook's endpoints say (`songbook-schema.ts`, `songs-schema.ts`) and the
//! library's pure rules (`library.ts`).

use serde::{Deserialize, Serialize};

use super::scoring::Mode;
use crate::engine::score::schema::ScoreDoc;

/// What a song is for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Instrument {
    #[default]
    Guitar,
    Bass,
    Piano,
    Voice,
    Ukulele,
    Other,
}

impl Instrument {
    pub const ALL: [Instrument; 6] = [Self::Guitar, Self::Bass, Self::Piano, Self::Voice, Self::Ukulele, Self::Other];

    pub fn name(self) -> &'static str {
        ["guitar", "bass", "piano", "voice", "ukulele", "other"][self as usize]
    }

    pub fn parse(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|i| i.name() == word)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Visibility {
    #[default]
    Private,
    Public,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct SongSummary {
    pub id: String,
    pub title: String,
    pub composer: String,
    pub instrument: Instrument,
    pub tags: Vec<String>,
    pub visibility: Visibility,
    /// The viewer owns it.
    pub mine: bool,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct SongFull {
    pub id: String,
    pub title: String,
    pub composer: String,
    pub instrument: Instrument,
    pub tags: Vec<String>,
    pub visibility: Visibility,
    pub mine: bool,
    pub score: ScoreDoc,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SongPage {
    pub songs: Vec<SongSummary>,
    pub next_cursor: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderRow {
    pub id: String,
    pub name: String,
    pub parent_id: Option<String>,
    pub song_count: u32,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Folders {
    pub folders: Vec<FolderRow>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SongBest {
    pub song_id: String,
    pub mode: Mode,
    pub best_score: u32,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Bests {
    pub bests: Vec<SongBest>,
}

/// `localeCompare(_, 'en')`.
#[cfg(target_arch = "wasm32")]
fn compare(a: &str, b: &str) -> std::cmp::Ordering {
    let en = js_sys::Array::of1(&"en".into());
    js_sys::JsString::from(a).locale_compare(b, &en, &js_sys::Object::new()).cmp(&0)
}

/// Near enough for a test: by letters before case.
#[cfg(not(target_arch = "wasm32"))]
fn compare(a: &str, b: &str) -> std::cmp::Ordering {
    a.to_lowercase().cmp(&b.to_lowercase()).then_with(|| b.cmp(a))
}

/// The folders as an indented outline, each with its depth: each followed by those inside it, siblings by name.
pub fn folder_lines(folders: &[FolderRow]) -> Vec<(&FolderRow, usize)> {
    let parent_of =
        |f: &FolderRow| -> Option<String> { f.parent_id.clone().filter(|p| folders.iter().any(|x| x.id == *p)) };
    fn walk<'a>(
        folders: &'a [FolderRow],
        parent_of: &dyn Fn(&FolderRow) -> Option<String>,
        parent: Option<&str>,
        depth: usize,
        out: &mut Vec<(&'a FolderRow, usize)>,
    ) {
        let mut list: Vec<&FolderRow> = folders.iter().filter(|f| parent_of(f).as_deref() == parent).collect();
        list.sort_by(|a, b| compare(&a.name, &b.name));
        for f in list {
            if out.iter().any(|(seen, _)| seen.id == f.id) {
                continue;
            }
            out.push((f, depth));
            walk(folders, parent_of, Some(&f.id), depth + 1, out);
        }
    }
    let mut out = Vec::new();
    walk(folders, &parent_of, None, 0, &mut out);
    out
}

/// The text sent to the search endpoint: trimmed, None when empty.
pub fn search_text(raw: &str) -> Option<String> {
    let mut units = 0;
    let q: String = raw
        .trim()
        .chars()
        .take_while(|c| {
            units += c.len_utf16();
            units <= 80
        })
        .collect();
    (!q.is_empty()).then_some(q)
}
