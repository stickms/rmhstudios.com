//! The library and a song: the list, one song, its charts and comments, artists, likes and plays
//! (`slice-it.songs*.server.ts`, `library-query.server.ts`).

use std::collections::HashMap;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use hmac::{Hmac, KeyInit, Mac};
use http::{Method, header};
use serde::Serialize;
use sha2::Sha256;
use unicode_normalization::UnicodeNormalization;

use super::{
    DIFFICULTIES, LibrarySong, Song, cursor_date, is_uuid, lists, number, offset, or, read_song, song_columns,
    songs_by_id, songs_where, whole,
};
use crate::db::Sql;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At, Json};
use crate::limit::{Limit, READ, WRITE};
use crate::notify::{self, Category, Notice, Preview, Type};
use crate::people::{self, Person};
use crate::reply::{self, Reply};
use crate::{restrictions, valid};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/slice-it/songs", list).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::GET, "/api/slice-it/songs/$id", song).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::GET, "/api/slice-it/songs/$id/charts", song_charts).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::GET, "/api/slice-it/songs/$id/comments", comments).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::GET, "/api/slice-it/songs/artist/$key", artist).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::GET, "/api/slice-it/songs/artists", artists).for_whom(Who::Unasked).limit(READ),
        endpoint(Method::DELETE, "/api/slice-it/songs/$id/comments", delete_comment).limit(WRITE),
        endpoint(Method::POST, "/api/slice-it/songs/$id/comments", post_comment)
            .limit(Limit::new("slice-comments", 15.0, 60_000).by_member()),
        endpoint(Method::POST, "/api/slice-it/songs/$id/like", like)
            .limit(Limit::new("slice-like", 60.0, 60_000).by_member()),
        endpoint(Method::POST, "/api/slice-it/songs/$id/play", play)
            .for_whom(Who::Anybody)
            .limit(Limit::new("slice-play", 60.0, 60_000).by_member()),
    ]
}

const SORTS: &[&str] = &[
    "recent",
    "popular",
    "liked",
    "title",
    "duration",
    "difficulty",
    "artist",
    "bpm",
    "plays",
    "yourScore",
    "relevance",
];
const GENRES: &[&str] = &[
    "electronic",
    "dnb",
    "dubstep",
    "house",
    "trance",
    "hardcore",
    "rock",
    "metal",
    "pop",
    "hiphop",
    "jazz",
    "classical",
    "folk",
    "jpop",
    "kpop",
    "vocaloid",
    "touhou",
    "anime",
    "game",
    "chiptune",
    "ambient",
    "other",
];

/// `normaliseTags`: at most eight, each of small letters, digits and hyphens.
fn tags(value: &str) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    for raw in value.split(',') {
        let folded: String =
            raw.nfkd().filter(|c| !('\u{300}'..='\u{36f}').contains(c)).collect::<String>().to_lowercase();
        let parts = folded.split(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit()));
        let joined = parts.filter(|part| !part.is_empty()).collect::<Vec<_>>().join("-");
        let tag = js::head(&joined, 24).trim_end_matches('-');
        if !tag.is_empty() && !all.iter().any(|known| known == tag) {
            all.push(tag.to_owned());
        }
        if all.len() >= 8 {
            break;
        }
    }
    all
}

/// `LibrarySongsQueryZ`.
#[derive(Default)]
struct Browse {
    q: Option<String>,
    sort: &'static str,
    dir: Option<&'static str>,
    cursor: Option<String>,
    limit: i64,
    mine: bool,
    artist: Option<String>,
    pack: Option<String>,
    random: bool,
    duration: [Option<i64>; 2],
    unplayed: bool,
    liked: bool,
    recent: bool,
    genre: Option<&'static str>,
    tags: Vec<String>,
    bpm: [Option<f64>; 2],
    rating: [Option<f64>; 2],
}

impl Input for Browse {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let query = given.query;
        let flag = |name| Ok::<_, Invalid>(query.one_of(name, &["true", "false"])? == Some("true"));
        let pack = query.text("packId", 0..=100)?;
        if query.last("packId").is_some() && !pack.is_some_and(is_uuid) {
            return Err(Invalid::Query);
        }
        let browse = Browse {
            q: query.trimmed("q", 0..=120)?.map(str::to_owned),
            sort: query.one_of("sort", SORTS)?.unwrap_or("recent"),
            dir: query.one_of("dir", &["asc", "desc"])?,
            cursor: query.text("cursor", 0..=128)?.map(str::to_owned),
            limit: whole(query, "limit", 1, 60)?.unwrap_or(30),
            mine: flag("mine")?,
            artist: query.trimmed("artist", 0..=200)?.map(str::to_owned),
            pack: pack.map(str::to_owned),
            random: query.one_of("random", &["1"])?.is_some(),
            duration: [whole(query, "durationMin", 0, 900)?, whole(query, "durationMax", 0, 900)?],
            unplayed: flag("unplayedOnly")?,
            liked: flag("likedOnly")?,
            recent: query.one_of("shelf", &["recent"])?.is_some(),
            genre: query.one_of("genre", GENRES)?,
            tags: query.text("tags", 0..=200)?.map(tags).unwrap_or_default(),
            bpm: [number(query, "bpmMin", 20.0, 400.0)?, number(query, "bpmMax", 20.0, 400.0)?],
            rating: [number(query, "ratingMin", 0.0, 20.0)?, number(query, "ratingMax", 0.0, 20.0)?],
        };
        let backwards = |[low, high]: [Option<f64>; 2]| low.zip(high).is_some_and(|(low, high)| low > high);
        let [low, high] = browse.duration;
        if backwards(browse.bpm) || backwards(browse.rating) || low.zip(high).is_some_and(|(low, high)| low > high) {
            return Err(Invalid::Query);
        }
        Ok(browse)
    }
}

#[derive(Serialize)]
struct Songs {
    songs: Vec<LibrarySong>,
}

#[derive(Serialize)]
struct Pick {
    song: Option<LibrarySong>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    songs: Vec<LibrarySong>,
    next_cursor: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    total: Option<i64>,
}

async fn count(ctx: &Ctx, name: &'static str, sql: &Sql) -> Result<i64, Fail> {
    let row = sql.one(&ctx.db, name).await?;
    Ok(row.ok_or_else(|| Fail::broke("a count of nothing"))?.try_get(0)?)
}

async fn list(ctx: Ctx, browse: Browse) -> Result<Reply, Fail> {
    let me = ctx.member().map(|user| user.id.clone());
    let viewer = me.as_deref();
    if browse.recent {
        return recent(&ctx, viewer).await;
    }
    if browse.random {
        return random(&ctx, &browse, viewer).await;
    }
    let q = browse.q.as_deref().unwrap_or_default();
    // `yourScore` for nobody falls back, then `effectiveLibrarySort`.
    let asked = if browse.sort == "yourScore" && viewer.is_none() { "recent" } else { browse.sort };
    let sort = match (q.is_empty(), asked) {
        (true, "relevance") => "recent",
        (false, "recent") => "relevance",
        _ => asked,
    };
    let dir = browse.dir.unwrap_or(match sort {
        "title" | "duration" | "artist" | "bpm" => "asc",
        _ => "desc",
    });
    let pack = match &browse.pack {
        Some(pack) => Some(lists::pack_song_ids(&ctx, pack).await?),
        None => None,
    };
    if pack.as_ref().is_some_and(Vec::is_empty) {
        return Reply::json(&Page { songs: Vec::new(), next_cursor: None, total: Some(0) });
    }
    if sort == "relevance" && !q.is_empty() {
        return ranked(&ctx, &browse, viewer, q, pack).await;
    }
    if sort == "yourScore" {
        return own_scores(&ctx, &browse, viewer, q, dir, pack).await;
    }

    let keyset = sort == "recent" && dir == "desc";
    let cursor = browse.cursor.as_deref().filter(|cursor| !cursor.is_empty());
    let skip = if keyset { 0 } else { offset(cursor)? };
    let since = if keyset { cursor_date(cursor)? } else { None };
    let filters = Filters { browse: &browse, viewer, q, pack: &pack, since };
    let order = match sort {
        "popular" | "plays" => format!(r#"s.plays {dir}, s.id desc"#),
        "liked" => format!(r#"(select count(*) from "SongLike" o where o."songId" = s.id) {dir}, s.id desc"#),
        "title" => format!(r#"s.title {dir}, s.id asc"#),
        "duration" => format!(r#"s.duration {dir}, s.id asc"#),
        "difficulty" => format!(r#"s."chartRating" {dir} nulls last, s.id asc"#),
        "artist" => format!(r#"s.artist {dir}, s.id asc"#),
        "bpm" => format!(r#"s.bpm {dir}, s.id asc"#),
        _ => format!(r#"s."createdAt" {dir}, s.id desc"#),
    };
    let limit = browse.limit;
    let rows = songs_where(&ctx, "song.browse", Sql::new("select "), viewer, |sql| {
        filters.write(sql);
        let (most, skip) = (sql.arg(limit + 1), sql.arg(skip));
        sql.push(&format!(" order by {order} limit {most} offset {skip}"));
    });
    let total = async {
        if cursor.is_some() {
            return Ok(None);
        }
        let mut sql = Sql::new(r#"select count(*) from "Song" s"#);
        filters.write(&mut sql);
        count(&ctx, "song.count", &sql).await.map(Some)
    };
    let (mut rows, total) = tokio::try_join!(rows, total)?;
    let more = rows.len() as i64 > limit;
    rows.truncate(limit as usize);
    let next_cursor = more.then(|| {
        if keyset {
            rows.last().map_or_else(String::new, |(_, extra)| extra.created_at.to_string())
        } else {
            (skip + limit).to_string()
        }
    });
    let songs = rows.into_iter().map(|(song, extra)| LibrarySong::new(song, extra, true)).collect();
    Reply::json(&Page { songs, next_cursor, total })
}

/// The `where` of the plain sorts, which the count shares.
struct Filters<'a> {
    browse: &'a Browse,
    viewer: Option<&'a str>,
    q: &'a str,
    pack: &'a Option<Vec<String>>,
    since: Option<At>,
}

impl Filters<'_> {
    fn write(&self, sql: &mut Sql) {
        let browse = self.browse;
        match self.viewer.filter(|_| browse.mine) {
            Some(viewer) => {
                let viewer = sql.arg(viewer.to_owned());
                sql.push(&format!(r#" where s."uploadedBy" = {viewer}"#));
            }
            None => {
                sql.push(r#" where s."isPublic" = true"#);
            }
        }
        if let Some(artist) = browse.artist.as_ref().filter(|artist| !artist.is_empty()) {
            let artist = sql.arg(artist.clone());
            sql.push(&format!(r#" and s."artistKey" = {artist}"#));
        }
        if let Some(genre) = browse.genre {
            let genre = sql.arg(genre);
            sql.push(&format!(" and s.genre = {genre}"));
        }
        if !browse.tags.is_empty() {
            let tags = sql.arg(browse.tags.clone());
            sql.push(&format!(" and s.tags @> {tags}"));
        }
        for (column, [low, high]) in [("s.bpm", browse.bpm), (r#"s."chartRating""#, browse.rating)] {
            for (than, value) in [(">=", low), ("<=", high)] {
                if let Some(value) = value {
                    let value = sql.arg(value);
                    sql.push(&format!(" and {column} {than} {value}"));
                }
            }
        }
        if let Some(pack) = self.pack {
            let pack = sql.arg(pack.clone());
            sql.push(&format!(" and s.id = any({pack})"));
        }
        if !self.q.is_empty() {
            let like = sql.arg(format!("%{}%", self.q));
            sql.push(&format!(" and (s.title ilike {like} or s.artist ilike {like} or s.album ilike {like})"));
        }
        if let Some(since) = self.since {
            let since = sql.arg(since);
            sql.push(&format!(r#" and s."createdAt" < {since}"#));
        }
    }
}

async fn recent(ctx: &Ctx, viewer: Option<&str>) -> Result<Reply, Fail> {
    let Some(viewer) = viewer else { return Reply::json(&Songs { songs: Vec::new() }) };
    let mut sql = Sql::new("select ");
    song_columns(&mut sql, Some(viewer));
    let me = sql.arg(viewer.to_owned());
    sql.push(&format!(
        r#", p."lastPlayedAt" from "SongPlay" p join "Song" s on s.id = p."songId" join "user" u on u.id = s."uploadedBy"
        left join user_profile up on up."userId" = u.id
        where p."userId" = {me} order by p."lastPlayedAt" desc, p.id limit 12"#
    ));
    let rows = sql.all(&ctx.db, "songPlay.recent").await?;
    let songs = rows.iter().map(|row| {
        let (song, extra) = read_song(ctx, row, Some(viewer))?;
        let played: At = row.try_get(super::SONG_WIDTH)?;
        Ok(LibrarySong { last_played_at: Some(played), ..LibrarySong::new(song, extra, true) })
    });
    Reply::json(&Songs { songs: songs.collect::<Result<_, Fail>>()? })
}

async fn random(ctx: &Ctx, browse: &Browse, viewer: Option<&str>) -> Result<Reply, Fail> {
    if browse.liked && viewer.is_none() {
        return Reply::json(&Pick { song: None });
    }
    let filters = |sql: &mut Sql| {
        sql.push(r#" where s."isPublic" = true"#);
        for (than, value) in [(">=", browse.duration[0]), ("<=", browse.duration[1])] {
            if let Some(value) = value {
                let value = sql.arg(value as f64);
                sql.push(&format!(" and s.duration {than} {value}"));
            }
        }
        let Some(viewer) = viewer else { return };
        for (wanted, not, table) in [(browse.unplayed, "not ", "SongPlay"), (browse.liked, "", "SongLike")] {
            if wanted {
                let viewer = sql.arg(viewer.to_owned());
                sql.push(&format!(
                    r#" and {not}exists (select 1 from "{table}" x where x."songId" = s.id and x."userId" = {viewer})"#
                ));
            }
        }
    };
    let mut sql = Sql::new(r#"select count(*) from "Song" s"#);
    filters(&mut sql);
    let total = count(ctx, "song.countRandom", &sql).await?;
    if total == 0 {
        return Reply::json(&Pick { song: None });
    }
    let mut bytes = [0; 8];
    getrandom::fill(&mut bytes).map_err(Fail::broke)?;
    let at = (u64::from_le_bytes(bytes) % total as u64) as i64;
    let rows = songs_where(ctx, "song.random", Sql::new("select "), viewer, |sql| {
        filters(sql);
        let at = sql.arg(at);
        sql.push(&format!(r#" order by s."createdAt" desc, s.id desc limit 1 offset {at}"#));
    })
    .await?;
    let song = rows.into_iter().next().map(|(song, extra)| LibrarySong::new(song, extra, true));
    Reply::json(&Pick { song })
}

/// Ranked by the words asked (`searchSongIds`), which heeds only whose songs and which artist.
async fn ranked(
    ctx: &Ctx,
    browse: &Browse,
    viewer: Option<&str>,
    q: &str,
    pack: Option<Vec<String>>,
) -> Result<Reply, Fail> {
    let cursor = browse.cursor.as_deref().filter(|cursor| !cursor.is_empty());
    let skip = offset(cursor)?;
    let limit = browse.limit;
    let matches = |sql: &mut Sql| {
        match viewer.filter(|_| browse.mine) {
            Some(viewer) => {
                let viewer = sql.arg(viewer.to_owned());
                sql.push(&format!(r#" where s."uploadedBy" = {viewer}"#));
            }
            None => {
                sql.push(r#" where s."isPublic" = true"#);
            }
        }
        if let Some(artist) = browse.artist.as_ref().filter(|artist| !artist.is_empty()) {
            let artist = sql.arg(artist.clone());
            sql.push(&format!(r#" and s."artistKey" = {artist}"#));
        }
        let (words, like) = (sql.arg(q.to_owned()), sql.arg(format!("%{q}%")));
        sql.push(&format!(
            r#" and (s."searchVector" @@ websearch_to_tsquery('simple', {words}) or s.title % {words}
            or s.artist % {words} or s.title ilike {like} or s.artist ilike {like} or s.album ilike {like})"#
        ));
    };
    let mut sql = Sql::new("select s.id, ");
    let words = sql.arg(q.to_owned());
    sql.push(&format!(
        r#"(ts_rank(s."searchVector", websearch_to_tsquery('simple', {words})) * 3::real
        + greatest(similarity(s.title, {words}), similarity(s.artist, {words}),
            similarity(s.title || ' ' || s.artist, {words})) * 1::real
        + ln(1 + greatest(s.plays, 0)) * 0.15::float8)::float8 as relevance from "Song" s"#
    ));
    matches(&mut sql);
    let (most, at) = (sql.arg(limit + 1), sql.arg(skip));
    sql.push(&format!(" order by relevance desc, s.id desc limit {most} offset {at}"));
    let total = async {
        if cursor.is_some() {
            return Ok(None);
        }
        let mut sql = Sql::new(r#"select count(*) from "Song" s"#);
        matches(&mut sql);
        count(ctx, "song.countSearch", &sql).await.map(Some)
    };
    let (mut found, total) = tokio::try_join!(sql.all(&ctx.db, "song.search"), total)?;
    let more = found.len() as i64 > limit;
    found.truncate(limit as usize);
    let mut picked: Vec<(String, f64)> = Vec::new();
    for row in &found {
        let id: String = row.try_get(0)?;
        if pack.as_ref().is_none_or(|pack| pack.contains(&id)) {
            picked.push((id, row.try_get(1)?));
        }
    }
    let ids = picked.iter().map(|(id, _)| id.clone()).collect();
    let rows = songs_by_id(ctx, ids, viewer, |_| {}).await?;
    let mut by: HashMap<String, _> = rows.into_iter().map(|row| (row.0.id.clone(), row)).collect();
    let songs = picked.into_iter().filter_map(|(id, relevance)| {
        let (song, extra) = by.remove(&id)?;
        Some(LibrarySong { relevance: Some(relevance), ..LibrarySong::new(song, extra, true) })
    });
    Reply::json(&Page { songs: songs.collect(), next_cursor: more.then(|| (skip + limit).to_string()), total })
}

/// By the viewer's own score, a row for each of their boards on a song, as Node's join gives them.
async fn own_scores(
    ctx: &Ctx,
    browse: &Browse,
    viewer: Option<&str>,
    q: &str,
    dir: &str,
    pack: Option<Vec<String>>,
) -> Result<Reply, Fail> {
    let me = viewer.ok_or_else(|| Fail::broke("no viewer to sort by"))?;
    let cursor = browse.cursor.as_deref().filter(|cursor| !cursor.is_empty());
    let skip = offset(cursor)?;
    let limit = browse.limit;
    let mut sql = Sql::new(r#"select s.id from "Song" s left join "SongLeaderboard" sl on sl."songId" = s.id and "#);
    let by = sql.arg(me.to_owned());
    sql.push(&format!(r#"sl."userId" = {by}"#));
    match viewer.filter(|_| browse.mine) {
        Some(viewer) => {
            let viewer = sql.arg(viewer.to_owned());
            sql.push(&format!(r#" where s."uploadedBy" = {viewer}"#));
        }
        None => {
            sql.push(r#" where s."isPublic" = true"#);
        }
    }
    if !q.is_empty() {
        let like = sql.arg(format!("%{q}%"));
        sql.push(&format!(" and (s.title ilike {like} or s.artist ilike {like} or s.album ilike {like})"));
    }
    if let Some(artist) = browse.artist.as_ref().filter(|artist| !artist.is_empty()) {
        let artist = sql.arg(artist.clone());
        sql.push(&format!(r#" and s."artistKey" = {artist}"#));
    }
    if let Some(pack) = &pack {
        let pack = sql.arg(pack.clone());
        sql.push(&format!(" and s.id = any({pack})"));
    }
    let order = if dir == "asc" { "asc nulls first" } else { "desc nulls last" };
    let (most, at) = (sql.arg(limit + 1), sql.arg(skip));
    sql.push(&format!(" order by sl.score {order}, s.id desc limit {most} offset {at}"));
    let found = sql.all(&ctx.db, "song.byOwnScore").await?;
    let more = found.len() as i64 > limit;
    let ids = found.iter().take(limit as usize).map(|row| Ok(row.try_get(0)?));
    let ids = ids.collect::<Result<Vec<String>, Fail>>()?;
    let rows = songs_by_id(ctx, ids.clone(), viewer, |_| {}).await?;
    let by: HashMap<String, usize> = rows.iter().enumerate().map(|(at, row)| (row.0.id.clone(), at)).collect();
    let total = match cursor {
        Some(_) => None,
        None => {
            let filters = Filters { browse, viewer, q, pack: &pack, since: None };
            let mut sql = Sql::new(r#"select count(*) from "Song" s"#);
            filters.write(&mut sql);
            Some(count(ctx, "song.count", &sql).await?)
        }
    };
    // A song with several boards of theirs is there once for each, as in Node.
    let songs: Vec<LibrarySong> = ids
        .iter()
        .filter_map(|id| by.get(id).and_then(|&at| rows.get(at)))
        .map(|(song, extra)| LibrarySong::new(song.clone(), extra.clone(), true))
        .collect();
    Reply::json(&Page { songs, next_cursor: more.then(|| (skip + limit).to_string()), total })
}

/// `?difficulty=` of one song.
struct Tier(Option<&'static str>);

impl Input for Tier {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Tier(given.query.one_of("difficulty", DIFFICULTIES)?))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Played {
    #[serde(flatten)]
    song: Song,
    analysis_data: Json,
    #[serde(skip_serializing_if = "Option::is_none")]
    run_token: Option<String>,
}

/// `trimToDifficulty`: of the four lists of notes, the one asked for.
fn trim(map: Json, difficulty: &str) -> Result<Json, Fail> {
    // What is falsy in JavaScript is not looked into.
    let falsy = matches!(&map, Json::Null | Json::Bool(false)) || map.as_f64() == Some(0.0) || map.as_str() == Some("");
    if falsy {
        return Ok(map);
    }
    let slices = match map.get("slices") {
        Some(Json::Array(_)) => return Ok(map),
        None | Some(Json::Null) => return Err(Fail::broke("a chart without slices")),
        Some(slices) => slices,
    };
    let picked = slices.get(difficulty).filter(|list| !list.is_null()).or_else(|| slices.get("normal"));
    let Some(picked @ Json::Array(_)) = picked else { return Ok(map) };
    let picked = Json::Object(vec![(difficulty.to_owned(), picked.clone())]);
    let Json::Object(mut fields) = map else { return Ok(map) };
    if let Some(field) = fields.iter_mut().find(|(name, _)| name == "slices") {
        field.1 = picked;
    }
    Ok(Json::Object(fields))
}

/// `issueRunToken`: the receipt that this member began this song now, signed with the site's secret.
fn run_token(user: &str, song: &str) -> Result<String, Fail> {
    let secret = std::env::var("BETTER_AUTH_SECRET").ok().filter(|secret| !secret.is_empty());
    let secret = secret.ok_or_else(|| Fail::broke("BETTER_AUTH_SECRET is required to sign run tokens"))?;
    let payload = format!("v1.{user}.{song}.{}", At::now().0);
    let mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).map_err(Fail::broke)?;
    let signature = mac.chain_update(payload.as_bytes()).finalize().into_bytes();
    Ok(format!("{payload}.{}", URL_SAFE_NO_PAD.encode(signature)))
}

async fn song(ctx: Ctx, Tier(difficulty): Tier) -> Result<Reply, Fail> {
    let viewer = ctx.member().map(|user| user.id.as_str());
    let mut sql = Sql::new("select ");
    song_columns(&mut sql, viewer);
    let id = sql.arg(ctx.param("id").to_owned());
    sql.push(&format!(r#", s."analysisData" from {} where s.id = {id}"#, super::SONG_FROM));
    let Some(row) = sql.one(&ctx.db, "song.byId").await? else { return Ok(Reply::error(404, "Song not found")) };
    let public: bool = row.try_get(14)?;
    let owner: String = row.try_get(15)?;
    if !public && viewer != Some(owner.as_str()) {
        return Ok(Reply::error(404, "Song not found"));
    }
    let (mut song, _) = read_song(&ctx, &row, viewer)?;
    // This read selects no board of the viewer's, so there is no lamp on it.
    song.lamp = "none";
    song.lamp_by_difficulty = None;
    let analysis: Option<Json> = row.try_get(super::SONG_WIDTH)?;
    let mut analysis_data = analysis.unwrap_or_default();
    if let Some(difficulty) = difficulty {
        analysis_data = trim(analysis_data, difficulty)?;
    }
    let run_token = viewer.map(|viewer| run_token(viewer, &song.id)).transpose()?;
    Reply::json(&Played { song, analysis_data, run_token })
}

/// Who uploaded a song the viewer may see, and how long it is. None for one that is not there for them.
async fn visible(ctx: &Ctx) -> Result<Option<(String, f64)>, Fail> {
    let sql = r#"select "isPublic", "uploadedBy", duration from "Song" where id = $1"#;
    let Some(row) = ctx.db.one("song.visible", sql, &[&ctx.param("id")]).await? else { return Ok(None) };
    let (public, owner): (bool, String) = (row.try_get(0)?, row.try_get(1)?);
    let seen = public || ctx.member().is_some_and(|user| user.id == owner);
    Ok(if seen { Some((owner, row.try_get(2)?)) } else { None })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ChartSummary {
    id: Option<String>,
    difficulty: &'static str,
    keys: i32,
    name: String,
    rating: Option<f64>,
    status: String,
    rank_status: String,
    chart_hash: Option<String>,
    is_generated: bool,
    author: Option<Person>,
}

#[derive(Serialize)]
struct Charts {
    charts: Vec<ChartSummary>,
}

async fn song_charts(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    if visible(&ctx).await?.is_none() {
        return Ok(Reply::error(404, "Song not found"));
    }
    let viewer = ctx.member().map(|user| user.id.as_str()).unwrap_or_default();
    let sql = format!(
        r#"select c.id::text, c.difficulty, c.keys, c.name, c.rating, c.status, c."rankStatus", c."chartHash"::text,
            c."isGenerated", {} from "Chart" c join "user" u on u.id = c."authorId"
            left join user_profile up on up."userId" = u.id
        where c."songId" = $1 and (c.status in ('public', 'ranked') or c."authorId" = $2)"#,
        people::COLUMNS
    );
    let rows = ctx.db.all("chart.ofSong", &sql, &[&ctx.param("id"), &viewer]).await?;
    let mut charts = Vec::new();
    for row in &rows {
        let difficulty: String = row.try_get(1)?;
        charts.push(ChartSummary {
            id: Some(row.try_get(0)?),
            difficulty: DIFFICULTIES.iter().find(|known| **known == difficulty).copied().unwrap_or("normal"),
            keys: row.try_get(2)?,
            name: row.try_get(3)?,
            rating: row.try_get(4)?,
            status: row.try_get(5)?,
            rank_status: row.try_get(6)?,
            chart_hash: row.try_get(7)?,
            is_generated: row.try_get(8)?,
            author: Some(Person::read(&ctx, row, 9)?),
        });
    }
    if charts.is_empty() {
        charts.push(ChartSummary {
            id: None,
            difficulty: "expert",
            keys: 2,
            name: "Generated".to_owned(),
            rating: None,
            status: "public".to_owned(),
            rank_status: "unranked".to_owned(),
            chart_hash: None,
            is_generated: true,
            author: None,
        });
    }
    let rank = |chart: &ChartSummary| {
        if chart.rank_status == "ranked" {
            0
        } else if chart.status == "public" {
            1
        } else {
            2
        }
    };
    let tier = |chart: &ChartSummary| DIFFICULTIES.iter().position(|known| *known == chart.difficulty);
    charts.sort_by(|a, b| {
        rank(a)
            .cmp(&rank(b))
            .then_with(|| b.rating.unwrap_or(-1.0).total_cmp(&a.rating.unwrap_or(-1.0)))
            .then_with(|| tier(b).cmp(&tier(a)))
    });
    Reply::json(&Charts { charts })
}

struct Thread {
    cursor: Option<String>,
    limit: i64,
}

impl Input for Thread {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Thread {
            cursor: given.query.text("cursor", 0..=64)?.map(str::to_owned),
            limit: whole(given.query, "limit", 1, 50)?.unwrap_or(25),
        })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Comment {
    id: String,
    content: String,
    at_seconds: Option<f64>,
    created_at: At,
    is_own: bool,
    user: Commenter,
}

#[derive(Serialize)]
struct Commenter {
    name: String,
    image: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Comments {
    comments: Vec<Comment>,
    next_cursor: Option<String>,
}

async fn comments(ctx: Ctx, thread: Thread) -> Result<Reply, Fail> {
    if visible(&ctx).await?.is_none() {
        return Ok(Reply::error(404, "Song not found"));
    }
    let before = cursor_date(thread.cursor.as_deref())?;
    let viewer = ctx.member().map(|user| user.id.as_str());
    let mut sql = Sql::new(&format!(
        r#"select c.id, c.content, c."atSeconds", c."createdAt", {} from "SongComment" c
        join "user" u on u.id = c."userId" left join user_profile up on up."userId" = u.id where c."songId" = "#,
        people::COLUMNS
    ));
    let song = sql.arg(ctx.param("id").to_owned());
    sql.push(&song);
    if let Some(before) = before {
        let before = sql.arg(before);
        sql.push(&format!(r#" and c."createdAt" < {before}"#));
    }
    let most = sql.arg(thread.limit + 1);
    sql.push(&format!(r#" order by c."createdAt" desc, c.id desc limit {most}"#));
    let mut rows = sql.all(&ctx.db, "songComment.ofSong").await?;
    let more = rows.len() as i64 > thread.limit;
    rows.truncate(thread.limit as usize);
    let mut comments = Vec::new();
    for row in &rows {
        let writer = Person::read(&ctx, row, 4)?;
        comments.push(Comment {
            id: row.try_get(0)?,
            content: row.try_get(1)?,
            at_seconds: row.try_get(2)?,
            created_at: row.try_get(3)?,
            is_own: viewer == Some(writer.id.as_str()),
            user: Commenter {
                name: or(writer.name.as_deref(), None).unwrap_or("Unknown").to_owned(),
                image: writer.image,
            },
        });
    }
    let next_cursor = if more { comments.last().map(|last| last.created_at.to_string()) } else { None };
    Reply::json(&Comments { comments, next_cursor })
}

struct Words(String);

impl Input for Words {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let body = valid::object(given.body).map_err(|_| Invalid::Body)?;
        let content = body.must("content", valid::trimmed(1..=2000)).map_err(|_| Invalid::Body)?;
        Ok(Words(content.to_owned()))
    }
}

/// `extractTimestamp`: the first `m:ss` or `m:ss.fff` that stands by itself, if the track lasts that long.
fn timestamp(body: &str, duration: f64) -> Option<f64> {
    let letters: Vec<char> = body.chars().collect();
    let digit = |at: usize| letters.get(at).and_then(|c| c.to_digit(10));
    let ends = |at: usize| letters.get(at).is_none_or(|c| js::is_space(*c) || ",.;!?)".contains(*c));
    let found = (0..letters.len()).find_map(|at| {
        if at > 0 && !js::is_space(letters[at - 1]) {
            return None;
        }
        let mut next = at;
        let mut minutes = digit(next)?;
        next += 1;
        if let Some(second) = digit(next) {
            minutes = minutes * 10 + second;
            next += 1;
        }
        if letters.get(next) != Some(&':') {
            return None;
        }
        let tens = digit(next + 1).filter(|tens| *tens <= 5)?;
        let seconds = f64::from(minutes * 60 + tens * 10 + digit(next + 2)?);
        next += 3;
        if letters.get(next) == Some(&'.') {
            let (mut part, mut places) = (0, 0);
            while places < 3
                && let Some(more) = digit(next + 1 + places)
            {
                part = part * 10 + more;
                places += 1;
            }
            if places > 0 && ends(next + 1 + places) {
                return Some(seconds + f64::from(part) / f64::from(10u32.pow(places as u32)));
            }
        }
        ends(next).then_some(seconds)
    })?;
    (found <= duration).then_some(found)
}

/// `notifySongComment`: the uploader is told, unless it is their own, they cannot be reached or the song is not public.
async fn tell_uploader(ctx: &Ctx, commenter: &str, name: &str) -> Result<(), Fail> {
    let sql = r#"select title, "uploadedBy", "isPublic", "takenDownAt" is not null from "Song" where id = $1"#;
    let Some(row) = ctx.db.one("song.notice", sql, &[&ctx.param("id")]).await? else { return Ok(()) };
    let (title, uploader): (String, String) = (row.try_get(0)?, row.try_get(1)?);
    let (public, taken): (bool, bool) = (row.try_get(2)?, row.try_get(3)?);
    if !public || taken || uploader == commenter {
        return Ok(());
    }
    let sql = r#"select 1 where exists (select 1 from user_block where ("blockerId" = $1 and "blockedId" = $2)
            or ("blockedId" = $1 and "blockerId" = $2))
        or exists (select 1 from user_mute where "mutedId" = $1 and "muterId" = $2
            and ("expiresAt" is null or "expiresAt" > $3))
        or exists (select 1 from "user" where id = $2 and ("bannedUntil" > $3 or "deletionScheduledAt" is not null))"#;
    if ctx.db.one("user.reachable", sql, &[&commenter, &uploader, &At::now()]).await?.is_some() {
        return Ok(());
    }
    let link = format!("/slice-it?q={}", js::encode_component(js::head(&title, 120)));
    notify::create(
        &ctx.app,
        &Notice {
            actor: Some(commenter),
            category: Some(Category::Replies),
            entity: Some(("song", ctx.param("id"))),
            preview: Preview::key("song-comment", vec![("name", name.into()), ("title", js::head(&title, 80).into())]),
            link: Some(&link),
            dedupe_unread: true,
            ..Notice::new(&uploader, Type::System)
        },
    )
    .await;
    Ok(())
}

async fn post_comment(ctx: Ctx, words: Words) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    restrictions::check(&ctx, me, "comment").await?;
    let Some((_, duration)) = visible(&ctx).await? else { return Ok(Reply::error(404, "Song not found")) };
    let (comment, at_seconds) = (id::cuid(), timestamp(&words.0, duration));
    let now = At::now();
    let row = ctx
        .db
        .one(
            "songComment.create",
            r#"insert into "SongComment" (id, "songId", "userId", content, "atSeconds", "updatedAt")
               values ($1, $2, $3, $4, $5, $6) returning "createdAt""#,
            &[&comment, &ctx.param("id"), me, &words.0, &at_seconds, &now],
        )
        .await?;
    let created_at: At = row.ok_or_else(|| Fail::broke("no comment"))?.try_get(0)?;
    let mut sql = Sql::new(&format!(
        r#"select {} from "user" u left join user_profile up on up."userId" = u.id where u.id = "#,
        people::COLUMNS
    ));
    let writer = sql.arg(me.clone());
    sql.push(&writer);
    let rows = sql.all(&ctx.db, "user.commenter").await?;
    let writer = Person::read(&ctx, rows.first().ok_or_else(|| Fail::broke("no writer"))?, 0)?;

    let shown = or(writer.name.as_deref(), None);
    let noticed = shown
        .map(js::trim)
        .filter(|name| !name.is_empty())
        .or(writer.handle.as_deref().filter(|handle| !handle.is_empty()))
        .unwrap_or("Someone");
    if let Err(error) = tell_uploader(&ctx, me, noticed).await {
        eprintln!("[api] [slice-it] notifySongComment failed: {error:?}");
    }
    Reply::json(&Comment {
        id: comment,
        content: words.0,
        at_seconds,
        created_at,
        is_own: true,
        user: Commenter { name: shown.unwrap_or("Unknown").to_owned(), image: writer.image },
    })
}

struct CommentId(String);

impl Input for CommentId {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let id = given.query.text("commentId", 1..=64)?.ok_or(Invalid::Query)?;
        Ok(CommentId(id.to_owned()))
    }
}

#[derive(Serialize)]
struct Done {
    success: bool,
}

/// The author, the uploader of the song or an admin.
async fn delete_comment(ctx: Ctx, CommentId(comment): CommentId) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"select c."userId", s."uploadedBy" from "SongComment" c join "Song" s on s.id = c."songId"
        where c.id = $1"#;
    let Some(row) = ctx.db.one("songComment.owners", sql, &[&comment]).await? else {
        return Ok(Reply::error(404, "Comment not found"));
    };
    let (author, uploader): (String, String) = (row.try_get(0)?, row.try_get(1)?);
    if author != *me && uploader != *me && !ctx.is_admin() {
        return Ok(Reply::error(403, "Forbidden"));
    }
    let sql = r#"delete from "SongComment" where id = $1 returning id"#;
    if ctx.db.one("songComment.delete", sql, &[&comment]).await?.is_none() {
        return Err(Fail::broke("the comment was gone before it was deleted"));
    }
    Reply::json(&Done { success: true })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Liked {
    success: bool,
    liked: bool,
    like_count: i64,
}

/// The constraint decides, so two clicks cannot both like.
async fn like(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    if visible(&ctx).await?.is_none() {
        return Ok(Reply::error(404, "Song not found"));
    }
    let song = ctx.param("id");
    let insert = r#"insert into "SongLike" (id, "songId", "userId") values ($1, $2, $3)"#;
    let row = id::cuid();
    let liked = match ctx.db.all("songLike.create", insert, &[&row, &song, me]).await {
        Ok(_) => true,
        Err(_) => {
            let delete = r#"delete from "SongLike" where "songId" = $1 and "userId" = $2 returning id"#;
            ctx.db.all("songLike.delete", delete, &[&song, me]).await?.is_empty()
        }
    };
    let count = r#"select count(*) from "SongLike" where "songId" = $1"#;
    let row = ctx.db.one("songLike.count", count, &[&song]).await?;
    let like_count = row.ok_or_else(|| Fail::broke("a count of nothing"))?.try_get(0)?;
    Reply::json(&Liked { success: true, liked, like_count })
}

#[derive(Serialize)]
struct Plays {
    success: bool,
    plays: i32,
}

async fn play(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    if visible(&ctx).await?.is_none() {
        return Ok(Reply::error(404, "Song not found"));
    }
    let (song, now) = (ctx.param("id"), At::now());
    let add = r#"update "Song" set plays = plays + 1, "updatedAt" = $2 where id = $1 returning plays"#;
    let args: [&dyn crate::db::Arg; 2] = [&song, &now];
    let plays = ctx.db.one("song.addPlay", add, &args);
    let mine = async {
        let Some(member) = ctx.member() else { return Ok(Vec::new()) };
        let sql = r#"insert into "SongPlay" (id, "songId", "userId", count, "lastPlayedAt") values ($1, $2, $3, 1, $4)
            on conflict ("songId", "userId") do update set count = "SongPlay".count + 1, "lastPlayedAt" = $4"#;
        let row = id::cuid();
        ctx.db.all("songPlay.upsert", sql, &[&row, &song, &member.id, &now]).await
    };
    let (plays, _) = tokio::try_join!(plays, mine)?;
    let plays = plays.ok_or_else(|| Fail::broke("the song is gone"))?.try_get(0)?;
    Reply::json(&Plays { success: true, plays })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Artist {
    key: String,
    display: String,
    song_count: i64,
    total_plays: i64,
    avg_bpm: Option<f64>,
    top_rating: Option<f64>,
}

/// `artistDisplayName`: the spelling most of them use, and of equals the longest.
fn display_name(names: &[String]) -> String {
    let mut counts: Vec<(&str, usize)> = Vec::new();
    for raw in names {
        let name = js::trim(raw);
        if name.is_empty() {
            continue;
        }
        match counts.iter_mut().find(|(known, _)| *known == name) {
            Some((_, count)) => *count += 1,
            None => counts.push((name, 1)),
        }
    }
    let (mut best, mut most) = ("", 0);
    for (name, count) in counts {
        if count > most || (count == most && js::len(name) > js::len(best)) {
            (best, most) = (name, count);
        }
    }
    best.to_owned()
}

/// `?limit=` of the artists.
struct Chips(i64);

impl Input for Chips {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Chips(whole(given.query, "limit", 1, 40)?.unwrap_or(12)))
    }
}

#[derive(Serialize)]
struct Artists {
    artists: Vec<Artist>,
}

const ARTIST_SUMS: &str = r#"count(*), coalesce(sum(plays), 0)::bigint, avg(bpm)::float8, max("chartRating")"#;

async fn artists(ctx: Ctx, Chips(limit): Chips) -> Result<Reply, Fail> {
    let sql = format!(
        r#"select "artistKey", {ARTIST_SUMS} from "Song" where "isPublic" = true and "artistKey" is not null
        group by "artistKey" order by count("artistKey") desc limit $1"#
    );
    let groups = ctx.db.all("song.topArtists", &sql, &[&limit]).await?;
    let keys = groups.iter().map(|row| Ok(row.try_get(0)?)).collect::<Result<Vec<String>, Fail>>()?;
    let mut names: HashMap<String, Vec<String>> = HashMap::new();
    if !keys.is_empty() {
        let most = keys.len() as i64 * 25;
        let sql = r#"select "artistKey", artist from "Song" where "artistKey" = any($1) and "isPublic" = true
            order by id limit $2"#;
        for row in ctx.db.all("song.artistNames", sql, &[&keys, &most]).await? {
            names.entry(row.try_get(0)?).or_default().push(row.try_get(1)?);
        }
    }
    let mut artists = Vec::new();
    for row in &groups {
        let key: String = row.try_get(0)?;
        let display = display_name(names.get(&key).map_or(&[][..], Vec::as_slice));
        artists.push(Artist {
            display: if display.is_empty() { key.clone() } else { display },
            key,
            song_count: row.try_get(1)?,
            total_plays: row.try_get(2)?,
            avg_bpm: row.try_get(3)?,
            top_rating: row.try_get(4)?,
        });
    }
    Ok(reply::Reply::json(&Artists { artists })?.header(header::CACHE_CONTROL, "public, max-age=60, s-maxage=300"))
}

async fn aggregate(ctx: &Ctx, key: &str) -> Result<Option<Artist>, Fail> {
    let sql = format!(r#"select {ARTIST_SUMS} from "Song" where "artistKey" = $1 and "isPublic" = true"#);
    let names = r#"select artist from "Song" where "artistKey" = $1 and "isPublic" = true order by id limit 200"#;
    let args: [&dyn crate::db::Arg; 1] = [&key];
    let (sums, names) = tokio::try_join!(
        ctx.db.one("song.artistSums", &sql, &args),
        ctx.db.all("song.artistSpellings", names, &args),
    )?;
    let sums = sums.ok_or_else(|| Fail::broke("sums of nothing"))?;
    let song_count: i64 = sums.try_get(0)?;
    if song_count == 0 {
        return Ok(None);
    }
    let names = names.iter().map(|row| Ok(row.try_get(0)?)).collect::<Result<Vec<String>, Fail>>()?;
    let display = display_name(&names);
    Ok(Some(Artist {
        key: key.to_owned(),
        display: if display.is_empty() { key.to_owned() } else { display },
        song_count,
        total_plays: sums.try_get(1)?,
        avg_bpm: sums.try_get(2)?,
        top_rating: sums.try_get(3)?,
    }))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ArtistPage {
    artist: Artist,
    songs: Vec<LibrarySong>,
    albums: Vec<lists::Pack>,
    has_more: bool,
}

async fn artist(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let key = ctx.param("key");
    if key.is_empty() || js::len(key) > 200 {
        return Ok(Reply::error(404, "Unknown artist."));
    }
    let viewer = ctx.member().map(|user| user.id.as_str());
    let rows = songs_where(&ctx, "song.ofArtist", Sql::new("select "), viewer, |sql| {
        let key = sql.arg(key.to_owned());
        sql.push(&format!(
            r#" where s."artistKey" = {key} and s."isPublic" = true order by s.plays desc, s.id desc limit 61"#
        ));
    });
    let albums = lists::albums(&ctx, key, viewer);
    let (artist, mut rows, albums) = tokio::try_join!(aggregate(&ctx, key), rows, albums)?;
    let Some(artist) = artist else { return Ok(Reply::error(404, "Unknown artist.")) };
    let has_more = rows.len() > 60;
    rows.truncate(60);
    let songs = rows.into_iter().map(|(song, extra)| LibrarySong::new(song, extra, false)).collect();
    Reply::json(&ArtistPage { artist, songs, albums, has_more })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chart_is_trimmed_to_one_tier() {
        let map = |text: &str| Json::parse(text.as_bytes()).unwrap();
        let both = map(r#"{"id":"a","slices":{"normal":[1],"hard":[2]},"bpm":1}"#);
        assert_eq!(trim(both.clone(), "hard").unwrap(), map(r#"{"id":"a","slices":{"hard":[2]},"bpm":1}"#));
        assert_eq!(trim(both, "easy").unwrap(), map(r#"{"id":"a","slices":{"easy":[1]},"bpm":1}"#));
        assert!(trim(map("{}"), "easy").is_err());
        assert_eq!(tags("Drum & Bass, café,cafe,,--x--"), ["drum-bass", "cafe", "x"]);
    }
}
