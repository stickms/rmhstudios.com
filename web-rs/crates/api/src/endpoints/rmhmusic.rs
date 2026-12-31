//! RMH Music beside what it teaches: the songbook's reads and its folders, the best scores, the practice log, the
//! social switches and stopping a shared link (`lib/rmhmusic/api`). What checks a score document or plays a run again
//! (songs, sprints, lessons, cards, shares, boards) stays Node's.

use std::collections::HashMap;

use http::{Method, StatusCode};
use serde::Serialize;
use tokio_postgres::Row;

use super::admin_actions::drop_boards;
use crate::db::{Arg, Sql};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{At, Json};
use crate::limit::{READ, WRITE};
use crate::reply::Reply;
use crate::valid::{boolean, object, trimmed};

const INSTRUMENTS: &[&str] = &["guitar", "bass", "piano", "voice", "ukulele", "other"];
const PAGE: usize = 24;
const MOST_FOLDERS: i64 = 200;

pub fn endpoints() -> Vec<Endpoint> {
    const FOLDER_SONG: &str = "/api/rmhmusic/folders/$id/songs/$songId";
    vec![
        endpoint(Method::GET, "/api/rmhmusic/folders", folders).limit(READ),
        endpoint(Method::POST, "/api/rmhmusic/folders", create_folder).limit(WRITE),
        endpoint(Method::PATCH, "/api/rmhmusic/folders/$id", rename_folder).limit(WRITE),
        endpoint(Method::DELETE, "/api/rmhmusic/folders/$id", delete_folder).limit(WRITE),
        endpoint(Method::PUT, FOLDER_SONG, add_to_folder).limit(WRITE),
        endpoint(Method::DELETE, FOLDER_SONG, remove_from_folder).limit(WRITE),
        endpoint(Method::GET, "/api/rmhmusic/songbook", mine).limit(READ),
        endpoint(Method::GET, "/api/rmhmusic/songbook/search", search).limit(READ),
        endpoint(Method::GET, "/api/rmhmusic/songbook/$id", song).limit(READ),
        endpoint(Method::DELETE, "/api/rmhmusic/songbook/$id", delete_song).limit(WRITE),
        endpoint(Method::GET, "/api/rmhmusic/songs", bests).limit(READ),
        endpoint(Method::GET, "/api/rmhmusic/history/entries", entries).limit(READ),
        endpoint(Method::GET, "/api/rmhmusic/history/songs/$songId", progress).limit(READ),
        endpoint(Method::GET, "/api/rmhmusic/social", social).limit(READ),
        endpoint(Method::PUT, "/api/rmhmusic/social", set_social).limit(WRITE),
        endpoint(Method::DELETE, "/api/rmhmusic/share", stop_all).limit(WRITE),
        endpoint(Method::DELETE, "/api/rmhmusic/share/$id", stop).limit(WRITE),
    ]
}

fn not_found() -> Fail {
    Fail::thrown(404, "NOT_FOUND", "That doesn't exist (or was removed)")
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

fn done() -> Result<Reply, Fail> {
    Reply::json(&Done { ok: true })
}

/* ── Folders ─────────────────────────────────────────────────────────────── */

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Folder {
    id: String,
    name: String,
    parent_id: Option<String>,
    song_count: i64,
}

const FOLDER: &str =
    r#"f.id, f.name, f."parentId", (select count(*) from music_folder_song s where s."folderId" = f.id)"#;

fn folder(row: &Row) -> Result<Folder, Fail> {
    Ok(Folder { id: row.try_get(0)?, name: row.try_get(1)?, parent_id: row.try_get(2)?, song_count: row.try_get(3)? })
}

async fn folders(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    #[derive(Serialize)]
    struct Folders {
        folders: Vec<Folder>,
    }
    let me = &ctx.me()?.id;
    let sql = format!(r#"select {FOLDER} from music_folder f where f."ownerId" = $1 order by f.name, f.id limit $2"#);
    let rows = ctx.db.all("musicFolder.list", &sql, &[me, &MOST_FOLDERS]).await?;
    Reply::json(&Folders { folders: rows.iter().map(folder).collect::<Result<_, _>>()? })
}

/// `renameFolderBody`, and with a `parentId` `folderBody`.
struct Named {
    name: String,
    parent: Option<String>,
}

struct NewFolder(Named);

impl Input for NewFolder {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let name = fields.must("name", trimmed(1..=80))?.to_owned();
        let parent = fields.nullable("parentId", crate::valid::text(0..=40))?.flatten().map(str::to_owned);
        Ok(NewFolder(Named { name, parent }))
    }
}

struct Renamed(String);

impl Input for Renamed {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Renamed(object(given.body)?.must("name", trimmed(1..=80))?.to_owned()))
    }
}

/// The folder is the member's, else it is not there.
async fn own_folder(ctx: &Ctx, me: &str, id: &str) -> Result<(), Fail> {
    let sql = r#"select 1 from music_folder where id = $1 and "ownerId" = $2"#;
    ctx.db.one("musicFolder.own", sql, &[&id, &me]).await?.map(drop).ok_or_else(not_found)
}

async fn create_folder(ctx: Ctx, NewFolder(new): NewFolder) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    if let Some(parent) = new.parent.as_deref().filter(|parent| !parent.is_empty()) {
        own_folder(&ctx, me, parent).await?;
    }
    let sql = r#"select count(*) from music_folder where "ownerId" = $1"#;
    let count = ctx.db.one("musicFolder.count", sql, &[me]).await?;
    if count.map(|row| row.try_get(0)).transpose()?.unwrap_or(0_i64) >= MOST_FOLDERS {
        #[derive(Serialize)]
        struct Detail {
            scope: &'static str,
            limit: i64,
        }
        #[derive(Serialize)]
        struct Full {
            error: &'static str,
            code: &'static str,
            detail: Detail,
        }
        let detail = Detail { scope: "music-folders", limit: MOST_FOLDERS };
        let full = Full { error: "You're out of storage", code: "QUOTA_EXCEEDED", detail };
        return Err(Fail::Thrown(Box::new(Reply::json(&full)?.status(StatusCode::PAYLOAD_TOO_LARGE))));
    }
    let sql = r#"insert into music_folder (id, "ownerId", name, "parentId") values ($1, $2, $3, $4)
        returning id, name, "parentId", 0::int8"#;
    let new_id = id::cuid();
    let args: [&dyn Arg; 4] = [&new_id, me, &new.name, &new.parent];
    let row = ctx.db.one("musicFolder.create", sql, &args).await?;
    Reply::json(&folder(&row.ok_or_else(|| Fail::broke("no folder was made"))?)?)
}

async fn rename_folder(ctx: Ctx, Renamed(name): Renamed) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let id = ctx.param("id");
    own_folder(&ctx, me, id).await?;
    let sql = format!(r#"update music_folder f set name = $1 where f.id = $2 returning {FOLDER}"#);
    let row = ctx.db.one("musicFolder.rename", &sql, &[&name, &id]).await?;
    Reply::json(&folder(&row.ok_or_else(|| Fail::broke("no folder to rename"))?)?)
}

async fn delete_folder(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let id = ctx.param("id");
    own_folder(&ctx, me, id).await?;
    let sql = r#"delete from music_folder where id = $1 returning id"#;
    if ctx.db.all("musicFolder.delete", sql, &[&id]).await?.is_empty() {
        return Err(Fail::broke("no folder to delete"));
    }
    done()
}

async fn add_to_folder(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let (id, song) = (ctx.param("id"), ctx.param("songId"));
    own_folder(&ctx, me, id).await?;
    let sql = r#"select 1 from music_song where id = $1 and "ownerId" = $2"#;
    if ctx.db.one("musicSong.own", sql, &[&song, me]).await?.is_none() {
        return Err(not_found());
    }
    let sql = r#"insert into music_folder_song ("folderId", "songId") values ($1, $2) on conflict do nothing"#;
    ctx.db.all("musicFolderSong.add", sql, &[&id, &song]).await?;
    done()
}

async fn remove_from_folder(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let (id, song) = (ctx.param("id"), ctx.param("songId"));
    own_folder(&ctx, me, id).await?;
    let sql = r#"delete from music_folder_song where "folderId" = $1 and "songId" = $2"#;
    ctx.db.all("musicFolderSong.remove", sql, &[&id, &song]).await?;
    done()
}

/* ── Songs ───────────────────────────────────────────────────────────────── */

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
    id: String,
    title: String,
    composer: String,
    instrument: String,
    tags: Vec<String>,
    visibility: String,
    hidden: bool,
    source: String,
    bytes: i32,
    mine: bool,
    updated_at: At,
    #[serde(skip_serializing_if = "Option::is_none")]
    score: Option<Json>,
}

const SONG: &str = r#"id, "ownerId", title, composer, instrument, coalesce(tags, '{}'), visibility, hidden, source,
    bytes, "updatedAt""#;

fn summary(row: &Row, viewer: &str) -> Result<Summary, Fail> {
    Ok(Summary {
        id: row.try_get(0)?,
        mine: row.try_get::<_, &str>(1)? == viewer,
        title: row.try_get(2)?,
        composer: row.try_get(3)?,
        instrument: row.try_get(4)?,
        tags: row.try_get(5)?,
        visibility: row.try_get(6)?,
        hidden: row.try_get(7)?,
        source: row.try_get(8)?,
        bytes: row.try_get(9)?,
        updated_at: row.try_get(10)?,
        score: None,
    })
}

struct Mine {
    folder: Option<String>,
    cursor: Option<String>,
}

impl Input for Mine {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let text = |name: &str| {
            let text = given.query.text(name, 0..=40)?;
            Ok::<_, Invalid>(text.filter(|text| !text.is_empty()).map(str::to_owned))
        };
        Ok(Mine { folder: text("folderId")?, cursor: text("cursor")? })
    }
}

struct Search {
    q: Option<String>,
    instrument: Option<&'static str>,
    cursor: Option<String>,
}

impl Input for Search {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let query = given.query;
        let q = query.trimmed("q", 0..=80)?.filter(|q| !q.is_empty()).map(str::to_owned);
        let instrument = query.one_of("instrument", INSTRUMENTS)?;
        let cursor = query.text("cursor", 0..=40)?.filter(|cursor| !cursor.is_empty()).map(str::to_owned);
        Ok(Search { q, instrument, cursor })
    }
}

/// One page of the songs `held` says, the last changed first.
async fn page(ctx: &Ctx, me: &str, mut held: Sql, cursor: Option<String>) -> Result<Reply, Fail> {
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct SongPage {
        songs: Vec<Summary>,
        next_cursor: Option<String>,
    }
    let skip = usize::from(cursor.is_some());
    if let Some(cursor) = cursor {
        let cursor = held.arg(cursor);
        held.push(&format!(
            r#" and ("updatedAt", id) <= (select "updatedAt", id from music_song where id = {cursor})"#
        ));
    }
    held.push(&format!(r#" order by "updatedAt" desc, id desc limit {} offset {skip}"#, PAGE + 1));
    let rows = held.all(&ctx.db, "musicSong.page").await?;
    let songs = rows.iter().take(PAGE).map(|row| summary(row, me)).collect::<Result<Vec<_>, _>>()?;
    let next_cursor = (rows.len() > PAGE).then(|| songs.last().map(|song| song.id.clone())).flatten();
    Reply::json(&SongPage { songs, next_cursor })
}

async fn mine(ctx: Ctx, asked: Mine) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let mut sql = Sql::new(&format!(r#"select {SONG} from music_song where "ownerId" = "#));
    let member = sql.arg(me.clone());
    sql.push(&member);
    if let Some(folder) = asked.folder {
        let folder = sql.arg(folder);
        sql.push(&format!(
            r#" and exists (select 1 from music_folder_song f where f."songId" = music_song.id
                and f."folderId" = {folder})"#
        ));
    }
    page(&ctx, &me, sql, asked.cursor).await
}

async fn search(ctx: Ctx, asked: Search) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let mut sql = Sql::new(&format!(r#"select {SONG} from music_song where visibility = 'public' and not hidden"#));
    if let Some(instrument) = asked.instrument {
        let instrument = sql.arg(instrument.to_owned());
        sql.push(&format!(" and instrument = {instrument}"));
    }
    if let Some(q) = asked.q {
        let like = format!("%{}%", q.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_"));
        let like = sql.arg(like);
        let tag = sql.arg(q.to_lowercase());
        sql.push(&format!(" and (title ilike {like} or composer ilike {like} or {tag} = any(tags))"));
    }
    page(&ctx, &me, sql, asked.cursor).await
}

/// Their own, or a public one that moderation has not hidden.
async fn song(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let sql = format!(
        r#"select {SONG}, score from music_song where id = $1
        and ("ownerId" = $2 or (visibility = 'public' and not hidden))"#
    );
    let row = ctx.db.one("musicSong.visible", &sql, &[&ctx.param("id"), me]).await?.ok_or_else(not_found)?;
    let mut song = summary(&row, me)?;
    song.score = Some(row.try_get(11)?);
    Reply::json(&song)
}

async fn delete_song(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let id = ctx.param("id");
    let sql = r#"select 1 from music_song where id = $1 and "ownerId" = $2"#;
    if ctx.db.one("musicSong.own", sql, &[&id, me]).await?.is_none() {
        return Err(not_found());
    }
    let tx = ctx.db.begin().await?;
    tx.all("musicSongBest.delete", r#"delete from music_song_best where "songId" = $1"#, &[&id]).await?;
    tx.must("musicSong.delete", "delete from music_song where id = $1 returning id", &[&id]).await?;
    tx.commit().await?;
    done()
}

/// `songTitles`: of the first 200 of these, the titles of those the viewer may see.
async fn titles(ctx: &Ctx, viewer: &str, ids: impl Iterator<Item = &str>) -> Result<HashMap<String, String>, Fail> {
    let mut unique: Vec<&str> = Vec::new();
    for id in ids {
        if unique.len() < 200 && !unique.contains(&id) {
            unique.push(id);
        }
    }
    if unique.is_empty() {
        return Ok(HashMap::new());
    }
    let sql = r#"select id, title from music_song where id = any($1)
        and ("ownerId" = $2 or (visibility = 'public' and not hidden)) limit 200"#;
    let rows = ctx.db.all("musicSong.titles", sql, &[&unique, &viewer]).await?;
    rows.iter().map(|row| Ok((row.try_get(0)?, row.try_get(1)?))).collect()
}

fn is_mode(mode: &str) -> bool {
    matches!(mode, "wait" | "play")
}

async fn bests(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Best {
        song_id: String,
        mode: String,
        best_score: i32,
    }
    #[derive(Serialize)]
    struct Bests {
        bests: Vec<Best>,
    }
    let me = &ctx.me()?.id;
    let sql = r#"select "songId", mode, "bestScore" from music_song_best where "userId" = $1"#;
    let rows = ctx.db.all("musicSongBest.own", sql, &[me]).await?;
    let ids = rows.iter().map(|row| row.try_get(0)).collect::<Result<Vec<&str>, _>>()?;
    let visible = titles(&ctx, me, ids.into_iter()).await?;
    let mut bests = Vec::new();
    for row in &rows {
        let best = Best { song_id: row.try_get(0)?, mode: row.try_get(1)?, best_score: row.try_get(2)? };
        if visible.contains_key(&best.song_id) && is_mode(&best.mode) {
            bests.push(best);
        }
    }
    Reply::json(&Bests { bests })
}

/* ── The practice log ────────────────────────────────────────────────────── */

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    id: String,
    kind: String,
    ref_id: String,
    mode: Option<String>,
    score: Option<i32>,
    duration_ms: Option<i32>,
    created_at: At,
    title: Option<String>,
}

const ENTRY: &str = r#"select id, kind, "refId", mode, score, "durationMs", "createdAt" from music_practice_entry
    where "userId" = "#;

/// The entries, a song's with its title. A kind this build does not know is left out.
async fn entries_of(ctx: &Ctx, me: &str, rows: &[Row]) -> Result<Vec<Entry>, Fail> {
    let mut entries = Vec::new();
    for row in rows {
        let entry = Entry {
            id: row.try_get::<_, i64>(0)?.to_string(),
            kind: row.try_get(1)?,
            ref_id: row.try_get(2)?,
            mode: row.try_get(3)?,
            score: row.try_get(4)?,
            duration_ms: row.try_get(5)?,
            created_at: row.try_get(6)?,
            title: None,
        };
        entries.push(entry);
    }
    let songs = entries.iter().filter(|entry| entry.kind == "song").map(|entry| entry.ref_id.as_str());
    let titles = titles(ctx, me, songs).await?;
    entries.retain(|entry| matches!(entry.kind.as_str(), "lesson" | "song" | "sprint" | "cards"));
    for entry in &mut entries {
        if entry.kind == "song" {
            entry.title = titles.get(&entry.ref_id).cloned();
        }
    }
    Ok(entries)
}

struct Entries {
    kind: Option<&'static str>,
    cursor: Option<i64>,
}

impl Input for Entries {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let kind = given.query.one_of("kind", &["lesson", "song", "sprint", "cards"])?;
        let cursor = match given.query.last("cursor") {
            Some(text) => {
                let digits = (1..=18).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_digit());
                Some(text.parse().ok().filter(|_| digits).ok_or(Invalid::Query)?)
            }
            None => None,
        };
        Ok(Entries { kind, cursor })
    }
}

async fn entries(ctx: Ctx, asked: Entries) -> Result<Reply, Fail> {
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Page {
        entries: Vec<Entry>,
        next_cursor: Option<String>,
    }
    const SIZE: usize = 30;
    let me = ctx.me()?.id.clone();
    let mut sql = Sql::new(ENTRY);
    let member = sql.arg(me.clone());
    sql.push(&member);
    if let Some(kind) = asked.kind {
        let kind = sql.arg(kind.to_owned());
        sql.push(&format!(" and kind = {kind}"));
    }
    if let Some(cursor) = asked.cursor {
        let cursor = sql.arg(cursor);
        sql.push(&format!(" and id < {cursor}"));
    }
    sql.push(&format!(" order by id desc limit {}", SIZE + 1));
    let rows = sql.all(&ctx.db, "musicPracticeEntry.page").await?;
    let shown = &rows[..rows.len().min(SIZE)];
    let last = match shown.last() {
        Some(row) if rows.len() > SIZE => Some(row.try_get::<_, i64>(0)?.to_string()),
        _ => None,
    };
    Reply::json(&Page { entries: entries_of(&ctx, &me, shown).await?, next_cursor: last })
}

struct Mode(Option<&'static str>);

impl Input for Mode {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Mode(given.query.one_of("mode", &["wait", "play"])?))
    }
}

/// Their own attempts at a song they can see, oldest first.
async fn progress(ctx: Ctx, Mode(mode): Mode) -> Result<Reply, Fail> {
    #[derive(Serialize)]
    struct Progress {
        title: String,
        attempts: Vec<Entry>,
    }
    let me = ctx.me()?.id.clone();
    let song = ctx.param("songId");
    let title = titles(&ctx, &me, std::iter::once(song)).await?.remove(song);
    let title = title.filter(|title| !title.is_empty()).ok_or_else(not_found)?;
    let mut sql = Sql::new(ENTRY);
    let member = sql.arg(me.clone());
    sql.push(&member);
    let named = sql.arg(song.to_owned());
    sql.push(&format!(r#" and kind = 'song' and "refId" = {named}"#));
    if let Some(mode) = mode {
        let mode = sql.arg(mode.to_owned());
        sql.push(&format!(" and mode = {mode}"));
    }
    sql.push(" order by id desc limit 200");
    let mut rows = sql.all(&ctx.db, "musicPracticeEntry.song").await?;
    rows.reverse();
    Reply::json(&Progress { title, attempts: entries_of(&ctx, &me, &rows).await? })
}

/* ── The social switches and shared links ────────────────────────────────── */

#[derive(Serialize)]
struct Social {
    board: bool,
    friends: bool,
}

async fn social(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"select board, friends from music_social where "userId" = $1"#;
    let social = match ctx.db.one("musicSocial.one", sql, &[me]).await? {
        Some(row) => Social { board: row.try_get(0)?, friends: row.try_get(1)? },
        None => Social { board: false, friends: false },
    };
    Reply::json(&social)
}

/// `musicSocialBody`: either switch, at least one.
struct Switches {
    board: Option<bool>,
    friends: Option<bool>,
}

impl Input for Switches {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let board = fields.maybe("board", boolean)?;
        let friends = fields.maybe("friends", boolean)?;
        if board.is_none() && friends.is_none() {
            return Err(Invalid::Body);
        }
        Ok(Switches { board, friends })
    }
}

async fn set_social(ctx: Ctx, Switches { board, friends }: Switches) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    // What is not said is the column's default in a new row and stays in an old one.
    let sql = r#"insert into music_social ("userId", board, friends, "updatedAt")
        values ($1, coalesce($2, false), coalesce($3, false), $4)
        on conflict ("userId") do update set board = coalesce($2, music_social.board),
            friends = coalesce($3, music_social.friends), "updatedAt" = $4
        returning board, friends"#;
    let now = At::now();
    let args: [&dyn Arg; 4] = [me, &board, &friends, &now];
    let row = ctx.db.one("musicSocial.upsert", sql, &args).await?.ok_or_else(|| Fail::broke("no switches"))?;
    drop_boards(&ctx, me).await;
    Reply::json(&Social { board: row.try_get(0)?, friends: row.try_get(1)? })
}

#[derive(Serialize)]
struct Stopped {
    ok: bool,
    stopped: usize,
}

async fn stop(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"update music_share set "stoppedAt" = $3 where id = $1 and "userId" = $2 and "stoppedAt" is null
        returning id"#;
    let now = At::now();
    let args: [&dyn Arg; 3] = [&ctx.param("id"), me, &now];
    let stopped = ctx.db.all("musicShare.stop", sql, &args).await?.len();
    Reply::json(&Stopped { ok: true, stopped })
}

async fn stop_all(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"update music_share set "stoppedAt" = $2 where "userId" = $1 and "stoppedAt" is null returning id"#;
    let now = At::now();
    let stopped = ctx.db.all("musicShare.stopAll", sql, &[me, &now]).await?.len();
    Reply::json(&Stopped { ok: true, stopped })
}
