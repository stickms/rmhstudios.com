//! The pure parts of `learn/social/` and `lib/rmhmusic/social/` the screens need: the board's answer and dates, the two
//! switches, friends, and what a shared result holds. What the server decides stays on the server.

use serde::{Deserialize, Serialize};

use super::generate::utc_date;
use super::scoring::PromptResult;
use crate::engine::history::days_of;
use crate::engine::scoring::stars::stars_for;

const DAY_MS: f64 = 86_400_000.0;

/// `boardDate`: the UTC date of today's or yesterday's board at `now`.
pub fn board_date(yesterday: bool, now: f64) -> String {
    utc_date(if yesterday { now - DAY_MS } else { now })
}

/// `nextBoardAt`: the next UTC midnight.
pub fn next_board_at(now: f64) -> f64 {
    days_of(&utc_date(now)) as f64 * DAY_MS + DAY_MS
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Social {
    pub board: bool,
    pub friends: bool,
}

/// Body of `PUT /api/rmhmusic/social`.
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct SocialBody {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub board: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub friends: Option<bool>,
}

/// The viewer's own line (`BoardMe`). Read through a flat record: the kit's JSON reads no tagged enum.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(tag = "state", rename_all = "kebab-case", try_from = "RawMe")]
pub enum BoardMe {
    NotPlayed,
    Started,
    Ranked { rank: u32, total: u32, score: f64 },
    Private { rank: u32, total: u32, score: f64 },
    Unranked { reason: Option<String>, score: f64 },
    Hidden { score: f64 },
}

#[derive(Deserialize)]
struct RawMe {
    state: String,
    #[serde(default)]
    rank: u32,
    #[serde(default)]
    total: u32,
    #[serde(default)]
    score: f64,
    #[serde(default)]
    reason: Option<String>,
}

impl TryFrom<RawMe> for BoardMe {
    type Error = &'static str;

    fn try_from(me: RawMe) -> Result<Self, Self::Error> {
        let RawMe { state, rank, total, score, reason } = me;
        Ok(match state.as_str() {
            "not-played" => BoardMe::NotPlayed,
            "started" => BoardMe::Started,
            "ranked" => BoardMe::Ranked { rank, total, score },
            "private" => BoardMe::Private { rank, total, score },
            "unranked" => BoardMe::Unranked { reason, score },
            "hidden" => BoardMe::Hidden { score },
            _ => return Err("an unknown state"),
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
pub struct Person {
    pub name: Option<String>,
    pub image: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardRow {
    pub rank: u32,
    pub row_id: String,
    pub user: Person,
    pub score: f64,
    pub avg_ms: Option<f64>,
    pub without_chords: bool,
    pub you: bool,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Board {
    pub date: String,
    #[serde(rename = "final")]
    pub is_final: bool,
    pub total: u32,
    pub rows: Vec<BoardRow>,
    pub around: Option<Vec<BoardRow>>,
    pub me: BoardMe,
    #[serde(default)]
    pub friends_off: Option<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SongMode {
    Wait,
    Play,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, Serialize)]
pub struct FriendDaily {
    pub streak: u32,
    pub today: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
pub struct UnitsDone {
    pub finished: u32,
    pub total: u32,
    pub last: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FriendSong {
    pub song_id: String,
    pub title: String,
    pub composer: String,
    pub mode: SongMode,
    pub best_score: f64,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Friend {
    pub user: Person,
    pub daily: FriendDaily,
    pub units: UnitsDone,
    pub songs: Vec<FriendSong>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Friends {
    pub opted_in: bool,
    pub total: u32,
    pub friends: Vec<Friend>,
}

/// The snapshot a link shows (`SharePayload`), version 1.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase", try_from = "RawPayload")]
pub enum Payload {
    #[serde(rename_all = "camelCase")]
    Daily {
        v: u32,
        date: String,
        score: f64,
        stars: u8,
        right: Option<u32>,
        played: u32,
        skipped: u32,
        avg_ms: Option<f64>,
    },
    #[serde(rename_all = "camelCase")]
    Song {
        v: u32,
        song_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        composer: Option<String>,
        mode: SongMode,
        version: String,
        score: f64,
        stars: u8,
    },
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawPayload {
    v: u32,
    kind: String,
    score: f64,
    stars: u8,
    #[serde(default)]
    date: Option<String>,
    #[serde(default)]
    right: Option<u32>,
    #[serde(default)]
    played: Option<u32>,
    #[serde(default)]
    skipped: Option<u32>,
    #[serde(default)]
    avg_ms: Option<f64>,
    #[serde(default)]
    song_id: Option<String>,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    composer: Option<String>,
    #[serde(default)]
    mode: Option<SongMode>,
    #[serde(default)]
    version: Option<String>,
}

impl TryFrom<RawPayload> for Payload {
    type Error = &'static str;

    fn try_from(p: RawPayload) -> Result<Self, Self::Error> {
        let RawPayload { v, score, stars, .. } = p;
        let missing = "a field is missing";
        match p.kind.as_str() {
            "daily" => Ok(Payload::Daily {
                v,
                score,
                stars,
                date: p.date.ok_or(missing)?,
                right: p.right,
                played: p.played.ok_or(missing)?,
                skipped: p.skipped.ok_or(missing)?,
                avg_ms: p.avg_ms,
            }),
            "song" => Ok(Payload::Song {
                v,
                score,
                stars,
                song_id: p.song_id.ok_or(missing)?,
                title: p.title,
                composer: p.composer,
                mode: p.mode.ok_or(missing)?,
                version: p.version.ok_or(missing)?,
            }),
            _ => Err("an unknown kind"),
        }
    }
}

/// `dailyPayload` of a run just saved: what the Share dialog previews.
pub fn daily_payload(
    date: &str,
    score: f64,
    avg_ms: Option<f64>,
    played: u32,
    skipped: u32,
    results: &[PromptResult],
) -> Payload {
    Payload::Daily {
        v: 1,
        date: date.to_owned(),
        score,
        stars: stars_for(score),
        right: Some(results.iter().filter(|r| r.correct && !r.skipped).count() as u32),
        played,
        skipped,
        avg_ms,
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Share {
    pub id: String,
    pub path: String,
    pub payload: Payload,
    pub show_name: bool,
    pub created_at: String,
    pub expires_at: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Shares {
    pub shares: Vec<Share>,
}

/// Body of `POST /api/rmhmusic/share` for a Daily date.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DailyShareBody<'a> {
    pub kind: &'static str,
    pub date: &'a str,
    pub show_name: bool,
}

/// Body of `POST /api/rmhmusic/share` for a song's best.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SongShareBody<'a> {
    pub kind: &'static str,
    pub song_id: &'a str,
    pub mode: SongMode,
    pub show_name: bool,
}
