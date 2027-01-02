//! Slice It! (`features/slice-it/api`). Here the shape of a song and what the files beside this one share; files, audio,
//! the chart generator, the linter, what takes a score and what sends a notification stay Node's.

mod boards;
mod charts;
mod lists;
mod songs;

use serde::Serialize;
use tokio_postgres::Row;

use crate::App;
use crate::db::Sql;
use crate::endpoint::{Endpoint, Invalid, Query};
use crate::fail::Fail;
use crate::js::{self, At, Json};
use crate::people::{self, Person};

pub fn endpoints() -> Vec<Endpoint> {
    [songs::endpoints(), lists::endpoints(), charts::endpoints(), boards::endpoints()].into_iter().flatten().collect()
}

/// `DIFFICULTIES`, easiest first.
const DIFFICULTIES: &[&str] = &["easy", "normal", "hard", "expert"];

/// `z.string().uuid()`.
fn is_uuid(text: &str) -> bool {
    let bytes = text.as_bytes();
    let shaped = bytes.len() == 36
        && bytes.iter().enumerate().all(|(at, byte)| match at {
            8 | 13 | 18 | 23 => *byte == b'-',
            _ => byte.is_ascii_hexdigit(),
        });
    shaped
        && (matches!(bytes[14], b'1'..=b'8') && matches!(bytes[19], b'8' | b'9' | b'a' | b'b' | b'A' | b'B')
            || text == "00000000-0000-0000-0000-000000000000"
            || text == "ffffffff-ffff-ffff-ffff-ffffffffffff")
}

/// `z.coerce.number().int().min(low).max(high).default(…)`, but for the default.
fn whole(query: &Query, name: &str, low: i64, high: i64) -> Result<Option<i64>, Invalid> {
    query.integer(name, low..=high)
}

/// `z.coerce.number().min(low).max(high).optional()`.
fn number(query: &Query, name: &str, low: f64, high: f64) -> Result<Option<f64>, Invalid> {
    query
        .last(name)
        .map(|text| Some(js::number(text)).filter(|n| (low..=high).contains(n)).ok_or(Invalid::Query))
        .transpose()
}

/// `Number(cursor) || 0` as an `OFFSET`. What the database would refuse or round is Node's to answer.
fn offset(cursor: Option<&str>) -> Result<i64, Fail> {
    let n = cursor.map_or(0.0, js::number);
    if n.is_nan() || n == 0.0 {
        return Ok(0);
    }
    if n < 0.0 || n.fract() != 0.0 || n > js::MAX_SAFE_INTEGER as f64 {
        return Err(Fail::Node);
    }
    Ok(n as i64)
}

/// `new Date(cursor)` of a cursor that is there. One this cannot read is Node's.
fn cursor_date(cursor: Option<&str>) -> Result<Option<At>, Fail> {
    cursor.filter(|cursor| !cursor.is_empty()).map(|cursor| At::parse(cursor).ok_or(Fail::Node)).transpose()
}

/// `text || other`: an empty text is no text.
fn or<'a>(text: Option<&'a str>, other: Option<&'a str>) -> Option<&'a str> {
    text.filter(|text| !text.is_empty()).or(other.filter(|other| !other.is_empty()))
}

/// How a song's uploader or a pack's curator is shown.
#[derive(Clone, Serialize)]
struct Owner {
    id: String,
    name: String,
    image: Option<String>,
}

impl Owner {
    fn of(person: Person) -> Owner {
        let name = or(person.name.as_deref(), person.username.as_deref()).unwrap_or("Unknown").to_owned();
        Owner { id: person.id, name, image: person.image }
    }
}

/// `SliceSong`, in the order `toSliceSong` writes it.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Song {
    id: String,
    title: String,
    artist: String,
    album: Option<String>,
    description: Option<String>,
    duration: f64,
    bpm: f64,
    cover_url: Option<String>,
    audio_url: String,
    uploader: Owner,
    is_owner: bool,
    plays: i32,
    like_count: i64,
    score_count: i64,
    comment_count: i64,
    is_liked: bool,
    user_plays: i32,
    lamp: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    lamp_by_difficulty: Option<Json>,
    created_at: At,
    analysis_state: &'static str,
    preview_start: f64,
}

/// What a row holds beside the song itself.
#[derive(Clone)]
struct Extra {
    artist_key: Option<String>,
    chart_rating: Option<f64>,
    density_strip: Option<Json>,
    created_at: At,
    /// The viewer's own score on the first of their boards, in whatever order the database gives them.
    best_score: Option<i32>,
}

/// `LibrarySong`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LibrarySong {
    #[serde(flatten)]
    song: Song,
    artist_key: Option<String>,
    chart_rating: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    density_strip: Option<Json>,
    best_score: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    last_played_at: Option<At>,
    #[serde(skip_serializing_if = "Option::is_none")]
    relevance: Option<f64>,
}

impl LibrarySong {
    fn new(song: Song, extra: Extra, best: bool) -> LibrarySong {
        LibrarySong {
            song,
            artist_key: extra.artist_key,
            chart_rating: extra.chart_rating,
            density_strip: extra.density_strip,
            best_score: extra.best_score.filter(|_| best),
            last_played_at: None,
            relevance: None,
        }
    }
}

/// How many columns `song_columns` selects, before any of the caller's.
const SONG_WIDTH: usize = 23 + people::WIDTH;
const SONG_FROM: &str =
    r#""Song" s join "user" u on u.id = s."uploadedBy" left join user_profile up on up."userId" = u.id"#;

/// `songSelect` with `viewerSongJoins`, of `SONG_FROM`. Without a viewer the joins are empty.
fn song_columns(sql: &mut Sql, viewer: Option<&str>) {
    sql.push(
        r#"s.id, s.title, s.artist, s."artistKey", s.album, s."chartRating", s."densityStrip", s."analysisState",
        s."previewStart", s.description, s.duration, s.bpm, s."coverUrl", s.plays, s."isPublic", s."uploadedBy",
        s."createdAt",
        (select count(*) from "SongLike" cl where cl."songId" = s.id),
        (select count(*) from "SongLeaderboard" cs where cs."songId" = s.id),
        (select count(*) from "SongComment" cc where cc."songId" = s.id), "#,
    );
    match viewer {
        Some(viewer) => {
            let v = sql.arg(viewer.to_owned());
            sql.push(&format!(
                r#"exists (select 1 from "SongLike" vl where vl."songId" = s.id and vl."userId" = {v}),
                coalesce((select vp.count from "SongPlay" vp where vp."songId" = s.id and vp."userId" = {v}), 0),
                (select jsonb_agg(jsonb_build_array(vs.difficulty, vs.cleared, vs."isFullCombo", vs."isPerfect", vs.score))
                    from "SongLeaderboard" vs where vs."songId" = s.id and vs."userId" = {v}), "#
            ));
        }
        None => {
            sql.push("false, 0, null::jsonb, ");
        }
    }
    sql.push(people::COLUMNS);
}

const LAMPS: [&str; 5] = ["none", "failed", "cleared", "fc", "perfect"];

/// `lampsFor`: the best over every board, and the best of each tier in the order the rows name them.
fn lamps(rows: &Json) -> (&'static str, Option<Json>) {
    let Some(rows) = rows.as_array().filter(|rows| !rows.is_empty()) else { return ("none", None) };
    let mut overall = 0;
    let mut by: Vec<(String, usize)> = Vec::new();
    for row in rows {
        let at = |i: usize| row.as_array().and_then(|row| row.get(i));
        let is = |i: usize| at(i).and_then(Json::as_bool).unwrap_or(false);
        let lamp = if is(3) {
            4
        } else if is(2) {
            3
        } else if is(1) {
            2
        } else {
            1
        };
        overall = overall.max(lamp);
        let tier = at(0).and_then(Json::as_str).unwrap_or_default();
        match by.iter_mut().find(|(known, _)| known == tier) {
            Some((_, best)) => *best = (*best).max(lamp),
            None => by.push((tier.to_owned(), lamp)),
        }
    }
    let by = by.into_iter().map(|(tier, lamp)| (tier, Json::String(LAMPS[lamp].to_owned()))).collect();
    (LAMPS[overall], Some(Json::Object(by)))
}

/// `resolvePreviewStart`.
fn preview_start(stored: Option<f64>, duration: f64) -> f64 {
    match stored {
        Some(stored) if stored.is_finite() && stored >= 0.0 && duration > 20.0 => stored.min(duration - 20.0),
        _ => 0.0,
    }
}

/// A row of `song_columns`, as `toSliceSong` shows it.
fn read_song(app: &App, row: &Row, viewer: Option<&str>) -> Result<(Song, Extra), Fail> {
    let id: String = row.try_get(0)?;
    let duration: f64 = row.try_get(10)?;
    let cover: Option<String> = row.try_get(12)?;
    let uploaded_by: String = row.try_get(15)?;
    let state: Option<String> = row.try_get(7)?;
    let scores: Option<Json> = row.try_get(22)?;
    let scores = scores.unwrap_or_default();
    let (lamp, lamp_by_difficulty) = lamps(&scores);
    let best = scores.as_array().and_then(|rows| rows.first()).and_then(Json::as_array);
    let strip: Option<Json> = row.try_get(6)?;
    let extra = Extra {
        artist_key: row.try_get(3)?,
        chart_rating: row.try_get(5)?,
        // `readDensityStrip`: a list of numbers, or nothing.
        density_strip: strip
            .filter(|strip| strip.as_array().is_some_and(|all| all.iter().all(|n| n.as_f64().is_some()))),
        created_at: row.try_get(16)?,
        best_score: best.and_then(|row| row.get(4)).and_then(Json::as_f64).map(|score| score as i32),
    };
    let song = Song {
        audio_url: format!("/api/slice-it/songs/stream/{id}"),
        cover_url: cover.filter(|cover| !cover.is_empty()).map(|_| format!("/api/slice-it/songs/{id}/cover")),
        id,
        title: row.try_get(1)?,
        artist: row.try_get(2)?,
        album: row.try_get(4)?,
        description: row.try_get(9)?,
        duration,
        bpm: row.try_get::<_, Option<f64>>(11)?.unwrap_or(0.0),
        uploader: Owner::of(Person::read(app, row, 23)?),
        is_owner: viewer == Some(uploaded_by.as_str()),
        plays: row.try_get(13)?,
        like_count: row.try_get(17)?,
        score_count: row.try_get(18)?,
        comment_count: row.try_get(19)?,
        is_liked: row.try_get(20)?,
        user_plays: row.try_get(21)?,
        lamp,
        lamp_by_difficulty,
        created_at: extra.created_at,
        analysis_state: match state.as_deref() {
            Some("pending") => "pending",
            Some("failed") => "failed",
            _ => "ready",
        },
        preview_start: preview_start(row.try_get(8)?, duration),
    };
    Ok((song, extra))
}

/// The songs a condition and an order name, with their extras. `tail` is all after `from`.
async fn songs_where(
    app: &App,
    name: &'static str,
    mut sql: Sql,
    viewer: Option<&str>,
    tail: impl FnOnce(&mut Sql),
) -> Result<Vec<(Song, Extra)>, Fail> {
    song_columns(&mut sql, viewer);
    sql.push(&format!(" from {SONG_FROM}"));
    tail(&mut sql);
    sql.all(&app.db, name).await?.iter().map(|row| read_song(app, row, viewer)).collect()
}

/// The songs of these ids, in no order.
async fn songs_by_id(
    app: &App,
    ids: Vec<String>,
    viewer: Option<&str>,
    and: impl FnOnce(&mut Sql),
) -> Result<Vec<(Song, Extra)>, Fail> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    songs_where(app, "song.byIds", Sql::new("select "), viewer, |sql| {
        let ids = sql.arg(ids);
        sql.push(&format!(" where s.id = any({ids})"));
        and(sql);
    })
    .await
}
