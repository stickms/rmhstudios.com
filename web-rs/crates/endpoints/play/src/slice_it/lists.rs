//! Packs and setlists (`slice-it.packs*.server.ts`, `slice-it.setlists*.server.ts`, `engine/packs.server.ts`,
//! `engine/setlist.server.ts`).

use std::collections::{HashMap, HashSet};

use http::{Method, StatusCode};
use serde::Serialize;
use tokio_postgres::Row;

use super::{LibrarySong, Owner, is_uuid, offset, or, songs_by_id, whole};
use crate::db::{Sql, Tx};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At};
use crate::limit::{READ, WRITE};
use crate::people::{self, Person};
use crate::reply::Reply;
use crate::valid::{No, array, boolean, object, one_of, text, trimmed};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/slice-it/packs", packs).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::POST, "/api/slice-it/packs", create_pack).limit(WRITE),
        endpoint(Method::GET, "/api/slice-it/packs/$id", pack).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::PATCH, "/api/slice-it/packs/$id", update_pack).limit(WRITE),
        endpoint(Method::DELETE, "/api/slice-it/packs/$id", delete_pack).limit(WRITE),
        endpoint(Method::PATCH, "/api/slice-it/packs/$id/items", patch_items).limit(WRITE),
        endpoint(Method::GET, "/api/slice-it/setlists", setlists).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::POST, "/api/slice-it/setlists", create_setlist).limit(WRITE),
        endpoint(Method::GET, "/api/slice-it/setlists/$id", setlist).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::PATCH, "/api/slice-it/setlists/$id", update_setlist).limit(WRITE),
        endpoint(Method::DELETE, "/api/slice-it/setlists/$id", delete_setlist).limit(WRITE),
    ]
}

/// `PACK_ITEM_MAX`.
const PACK_ITEMS: usize = 200;

/* ─── Packs ─────────────────────────────────────────────────────────────── */

/// `PackSummary`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pack {
    id: String,
    title: String,
    description: Option<String>,
    cover_url: Option<String>,
    kind: String,
    is_public: bool,
    artist_key: Option<String>,
    song_count: i64,
    created_at: At,
    curator: Owner,
    is_owner: bool,
}

/// `packSelect`, of a query that goes on with `where`, `order by` and the rest.
fn pack_query() -> Sql {
    Sql::new(&format!(
        r#"select p.id::text, p.title, p.description, p."coverUrl", p.kind, p."isPublic", p."artistKey", p."createdAt",
        p."curatorId", (select count(*) from "ChartPackItem" i where i."packId" = p.id), {}
        from "ChartPack" p join "user" u on u.id = p."curatorId" left join user_profile up on up."userId" = u.id"#,
        people::COLUMNS
    ))
}

fn read_pack(ctx: &Ctx, row: &Row, viewer: Option<&str>) -> Result<Pack, Fail> {
    let curator: String = row.try_get(8)?;
    Ok(Pack {
        id: row.try_get(0)?,
        title: row.try_get(1)?,
        description: row.try_get(2)?,
        cover_url: row.try_get(3)?,
        kind: row.try_get(4)?,
        is_public: row.try_get(5)?,
        artist_key: row.try_get(6)?,
        created_at: row.try_get(7)?,
        song_count: row.try_get(9)?,
        curator: Owner::of(Person::read(ctx, row, 10)?),
        is_owner: viewer == Some(curator.as_str()),
    })
}

/// `packVisibilityWhere`.
fn visible_packs(sql: &mut Sql, viewer: Option<&str>) {
    match viewer {
        Some(viewer) => {
            let viewer = sql.arg(viewer.to_owned());
            sql.push(&format!(r#" (p."isPublic" = true or p."curatorId" = {viewer})"#));
        }
        None => {
            sql.push(r#" p."isPublic" = true"#);
        }
    }
}

struct Listing {
    mine: bool,
    kind: Option<&'static str>,
    artist: Option<String>,
    limit: i64,
    cursor: Option<String>,
}

impl Input for Listing {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let query = given.query;
        Ok(Listing {
            mine: query.one_of("scope", &["public", "mine"])? == Some("mine"),
            kind: query.one_of("kind", &["pack", "course", "album"])?,
            artist: query.trimmed("artist", 0..=200)?.map(str::to_owned),
            limit: whole(query, "limit", 1, 50)?.unwrap_or(24),
            cursor: query.text("cursor", 0..=64)?.map(str::to_owned),
        })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Packs {
    packs: Vec<Pack>,
    next_cursor: Option<String>,
}

/// `listPacks`.
async fn list_packs(ctx: &Ctx, listing: &Listing, viewer: Option<&str>) -> Result<Packs, Fail> {
    let skip = offset(listing.cursor.as_deref().filter(|cursor| !cursor.is_empty()))?;
    let mut sql = pack_query();
    sql.push(" where");
    if listing.mine {
        let curator = sql.arg(viewer.unwrap_or("__nobody__").to_owned());
        sql.push(&format!(r#" p."curatorId" = {curator}"#));
    } else {
        visible_packs(&mut sql, viewer);
    }
    if let Some(kind) = listing.kind {
        let kind = sql.arg(kind);
        sql.push(&format!(" and p.kind = {kind}"));
    }
    if let Some(artist) = listing.artist.as_ref().filter(|artist| !artist.is_empty()) {
        let artist = sql.arg(artist.clone());
        sql.push(&format!(r#" and p."artistKey" = {artist}"#));
    }
    let by = if listing.mine { r#"p."updatedAt""# } else { r#"p."createdAt""# };
    let (most, at) = (sql.arg(listing.limit + 1), sql.arg(skip));
    sql.push(&format!(" order by {by} desc, p.id desc limit {most} offset {at}"));
    let mut rows = sql.all(&ctx.db, "chartPack.list").await?;
    let more = rows.len() as i64 > listing.limit;
    rows.truncate(listing.limit as usize);
    let packs = rows.iter().map(|row| read_pack(ctx, row, viewer)).collect::<Result<_, _>>()?;
    Ok(Packs { packs, next_cursor: more.then(|| (skip + listing.limit).to_string()) })
}

/// The albums of an artist's page.
pub async fn albums(ctx: &Ctx, artist: &str, viewer: Option<&str>) -> Result<Vec<Pack>, Fail> {
    let listing =
        Listing { mine: false, kind: Some("album"), artist: Some(artist.to_owned()), limit: 24, cursor: None };
    Ok(list_packs(ctx, &listing, viewer).await?.packs)
}

/// `packSongIds`: the members in the order of the pack.
pub async fn pack_song_ids(ctx: &Ctx, pack: &str) -> Result<Vec<String>, Fail> {
    let sql = r#"select "songId" from "ChartPackItem" where "packId" = $1::text::uuid
        order by position, "songId", "packId" limit 200"#;
    let rows = ctx.db.all("chartPackItem.ofPack", sql, &[&pack]).await?;
    rows.iter().map(|row| Ok(row.try_get(0)?)).collect()
}

async fn packs(ctx: Ctx, listing: Listing) -> Result<Reply, Fail> {
    let viewer = ctx.member().map(|user| user.id.as_str());
    if listing.mine && viewer.is_none() {
        return Reply::json(&Packs { packs: Vec::new(), next_cursor: None });
    }
    Reply::json(&list_packs(&ctx, &listing, viewer).await?)
}

fn not_found() -> Reply {
    Reply::error(404, "Not found.")
}

#[derive(Serialize)]
struct Detail {
    pack: Pack,
    songs: Vec<LibrarySong>,
}

async fn pack(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let id = ctx.param("id");
    if !is_uuid(id) {
        return Ok(not_found());
    }
    let viewer = ctx.member().map(|user| user.id.as_str());
    let mut sql = pack_query();
    let which = sql.arg(id.to_owned());
    sql.push(&format!(" where p.id = {which}::text::uuid and"));
    visible_packs(&mut sql, viewer);
    let Some(row) = sql.one(&ctx.db, "chartPack.read").await? else { return Ok(not_found()) };
    let pack = read_pack(&ctx, &row, viewer)?;
    let ids = pack_song_ids(&ctx, &pack.id).await?;
    // A song that became private drops out.
    let rows = songs_by_id(&ctx, ids.clone(), viewer, |sql| {
        let by = sql.arg(viewer.unwrap_or_default().to_owned());
        sql.push(&format!(r#" and (s."isPublic" = true or s."uploadedBy" = {by})"#));
    })
    .await?;
    let mut by: HashMap<String, _> = rows.into_iter().map(|row| (row.0.id.clone(), row)).collect();
    let songs = ids.iter().filter_map(|id| by.remove(id)).map(|(song, extra)| LibrarySong::new(song, extra, false));
    Reply::json(&Detail { pack, songs: songs.collect() })
}

/// `z.array(z.string().min(1).max(64)).max(…)`.
fn song_ids(most: usize) -> impl for<'a> Fn(&'a js::Json) -> Result<Vec<String>, No> {
    move |value| array(0..=most, |item| text(1..=64)(item).map(str::to_owned))(value)
}

/// `PackCreateZ`.
struct NewPack {
    title: String,
    description: Option<String>,
    kind: &'static str,
    public: bool,
    songs: Vec<String>,
}

impl Input for NewPack {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let body = object(given.body)?;
        Ok(NewPack {
            title: body.must("title", trimmed(1..=120))?.to_owned(),
            description: body.maybe("description", trimmed(0..=2000))?.map(str::to_owned),
            kind: body.maybe("kind", one_of(&["pack", "course"]))?.unwrap_or("pack"),
            public: body.maybe("isPublic", boolean)?.unwrap_or(false),
            songs: body.maybe("songIds", song_ids(PACK_ITEMS))?.unwrap_or_default(),
        })
    }
}

/// Which of these songs exist and are public or theirs.
async fn allowed_songs(ctx: &Ctx, ids: &[String], me: &str) -> Result<HashSet<String>, Fail> {
    if ids.is_empty() {
        return Ok(HashSet::new());
    }
    let sql = r#"select id from "Song" where id = any($1) and ("isPublic" = true or "uploadedBy" = $2)"#;
    let rows = ctx.db.all("song.addable", sql, &[&ids, &me]).await?;
    rows.iter().map(|row| Ok(row.try_get(0)?)).collect()
}

/// `addSongsToPack`: at the end, without those that are in it, and never past the most.
async fn add_songs(tx: &Tx, pack: &str, songs: &[String]) -> Result<usize, Fail> {
    if songs.is_empty() {
        return Ok(0);
    }
    let sql = r#"select "songId" from "ChartPackItem" where "packId" = $1::text::uuid and "songId" = any($2)"#;
    let existing = tx.all("chartPackItem.existing", sql, &[&pack, &songs]).await?;
    let mut seen = existing.iter().map(|row| Ok(row.try_get(0)?)).collect::<Result<HashSet<String>, Fail>>()?;
    let sql = r#"select max(position), count(*) from "ChartPackItem" where "packId" = $1::text::uuid"#;
    let row = tx.one("chartPackItem.tail", sql, &[&pack]).await?.ok_or_else(|| Fail::broke("no tail"))?;
    let (tail, total): (Option<i32>, i64) = (row.try_get(0)?, row.try_get(1)?);
    let room = PACK_ITEMS.saturating_sub(usize::try_from(total).unwrap_or(PACK_ITEMS));
    let fresh: Vec<String> = songs.iter().filter(|id| seen.insert((*id).clone())).take(room).cloned().collect();
    if fresh.is_empty() {
        return Ok(0);
    }
    let mut position = tail.map_or(10, |tail| tail.div_euclid(10) * 10 + 10);
    let mut positions = Vec::new();
    for _ in &fresh {
        positions.push(position);
        position += 10;
    }
    let sql = r#"insert into "ChartPackItem" ("packId", "songId", position)
        select $1::text::uuid, unnest($2::text[]), unnest($3::int4[]) on conflict do nothing"#;
    tx.all("chartPackItem.add", sql, &[&pack, &fresh, &positions]).await?;
    Ok(fresh.len())
}

#[derive(Serialize)]
struct Saved {
    pack: Pack,
}

/// A pack as the one who just wrote it sees it.
async fn saved(ctx: &Ctx, pack: &str, me: &str) -> Result<Reply, Fail> {
    let mut sql = pack_query();
    let which = sql.arg(pack.to_owned());
    sql.push(&format!(" where p.id = {which}::text::uuid"));
    let row = sql.one(&ctx.db, "chartPack.saved").await?.ok_or_else(|| Fail::broke("the pack is gone"))?;
    Reply::json(&Saved { pack: read_pack(ctx, &row, Some(me))? })
}

async fn create_pack(ctx: Ctx, new: NewPack) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let allowed = allowed_songs(&ctx, &new.songs, me).await?;
    let seed: Vec<String> = new.songs.iter().filter(|id| allowed.contains(*id)).cloned().collect();
    let tx = ctx.db.begin().await?;
    let sql = r#"insert into "ChartPack" ("curatorId", title, description, kind, "isPublic", "updatedAt")
        values ($1, $2, $3, $4, $5, $6) returning id::text"#;
    let description = new.description.filter(|description| !description.is_empty());
    let now = At::now();
    let row = tx.one("chartPack.create", sql, &[me, &new.title, &description, &new.kind, &new.public, &now]).await?;
    let pack: String = row.ok_or_else(|| Fail::broke("no pack was made"))?.try_get(0)?;
    add_songs(&tx, &pack, &seed).await?;
    tx.commit().await?;
    saved(&ctx, &pack, me).await
}

/// `ownedPack`: its kind, if it is there and theirs.
async fn owned(ctx: &Ctx, pack: &str, me: &str) -> Result<Option<String>, Fail> {
    if !is_uuid(pack) {
        return Ok(None);
    }
    let sql = r#"select kind from "ChartPack" where id = $1::text::uuid and "curatorId" = $2"#;
    ctx.db.one("chartPack.owned", sql, &[&pack, &me]).await?.map(|row| Ok(row.try_get(0)?)).transpose()
}

/// `PackUpdateZ`.
struct PackPatch {
    title: Option<String>,
    description: Option<Option<String>>,
    public: Option<bool>,
}

impl Input for PackPatch {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let body = object(given.body)?;
        let patch = PackPatch {
            title: body.maybe("title", trimmed(1..=120))?.map(str::to_owned),
            description: body.nullable("description", trimmed(0..=2000))?.map(|text| text.map(str::to_owned)),
            public: body.maybe("isPublic", boolean)?,
        };
        if patch.title.is_none() && patch.description.is_none() && patch.public.is_none() {
            return Err(Invalid::Body);
        }
        Ok(patch)
    }
}

async fn update_pack(ctx: Ctx, patch: PackPatch) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let pack = ctx.param("id");
    if owned(&ctx, pack, me).await?.is_none() {
        return Ok(not_found());
    }
    let mut sql = Sql::new(r#"update "ChartPack" set "updatedAt" = "#);
    let now = sql.arg(At::now());
    sql.push(&now);
    if let Some(title) = patch.title {
        let title = sql.arg(title);
        sql.push(&format!(", title = {title}"));
    }
    if let Some(description) = patch.description {
        let description = sql.arg(description);
        sql.push(&format!(", description = {description}"));
    }
    if let Some(public) = patch.public {
        let public = sql.arg(public);
        sql.push(&format!(r#", "isPublic" = {public}"#));
    }
    let which = sql.arg(pack.to_owned());
    sql.push(&format!(" where id = {which}::text::uuid returning id"));
    sql.all(&ctx.db, "chartPack.update").await?;
    saved(&ctx, pack, me).await
}

#[derive(Serialize)]
struct Done {
    success: bool,
}

async fn delete_pack(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let pack = ctx.param("id");
    if owned(&ctx, pack, me).await?.is_none() {
        return Ok(not_found());
    }
    let sql = r#"delete from "ChartPack" where id = $1::text::uuid returning id"#;
    if ctx.db.all("chartPack.delete", sql, &[&pack]).await?.is_empty() {
        return Err(Fail::broke("the pack was gone before it was deleted"));
    }
    Reply::json(&Done { success: true })
}

/// `PackItemsZ`.
struct Items {
    add: Vec<String>,
    remove: Vec<String>,
    order: Vec<String>,
}

impl Input for Items {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let body = object(given.body)?;
        let list = |name| Ok::<_, No>(body.maybe(name, song_ids(PACK_ITEMS))?.unwrap_or_default());
        let items = Items { add: list("add")?, remove: list("remove")?, order: list("order")? };
        if items.add.is_empty() && items.remove.is_empty() && items.order.is_empty() {
            return Err(Invalid::Body);
        }
        Ok(items)
    }
}

/// `reorderPack`: those named come first in that order, the rest keep theirs behind them.
async fn reorder(tx: &Tx, pack: &str, order: &[String]) -> Result<(), Fail> {
    let sql = r#"select "songId" from "ChartPackItem" where "packId" = $1::text::uuid order by position, "songId""#;
    let rows = tx.all("chartPackItem.order", sql, &[&pack]).await?;
    let items = rows.iter().map(|row| Ok(row.try_get(0)?)).collect::<Result<Vec<String>, Fail>>()?;
    let mut left: HashSet<&String> = items.iter().collect();
    let mut ordered: Vec<String> = order.iter().filter(|id| left.remove(id)).cloned().collect();
    ordered.extend(items.iter().filter(|id| left.contains(id)).cloned());
    if ordered.is_empty() {
        return Ok(());
    }
    let sql = r#"update "ChartPackItem" set position = (array_position($2::text[], "songId") * 10)::int4
        where "packId" = $1::text::uuid and "songId" = any($2::text[])"#;
    tx.all("chartPackItem.reorder", sql, &[&pack, &ordered]).await?;
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Patched {
    success: bool,
    added: usize,
    song_ids: Vec<String>,
    skipped: usize,
}

async fn patch_items(ctx: Ctx, items: Items) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let pack = ctx.param("id");
    let Some(kind) = owned(&ctx, pack, me).await? else { return Ok(not_found()) };
    if kind == "album" && (!items.add.is_empty() || !items.remove.is_empty()) {
        return Ok(Reply::error(409, concat!("An album pack’s tracks come from", " its upload and cannot be edited.")));
    }
    let allowed = allowed_songs(&ctx, &items.add, me).await?;
    let to_add: Vec<String> = items.add.iter().filter(|id| allowed.contains(*id)).cloned().collect();
    let tx = ctx.db.begin().await?;
    let added = add_songs(&tx, pack, &to_add).await?;
    if !items.remove.is_empty() {
        let sql = r#"delete from "ChartPackItem" where "packId" = $1::text::uuid and "songId" = any($2)"#;
        tx.all("chartPackItem.remove", sql, &[&pack, &items.remove]).await?;
    }
    if !items.order.is_empty() {
        reorder(&tx, pack, &items.order).await?;
    }
    let sql = r#"update "ChartPack" set "updatedAt" = $2 where id = $1::text::uuid returning id"#;
    if tx.all("chartPack.touch", sql, &[&pack, &At::now()]).await?.is_empty() {
        return Err(Fail::broke("the pack is gone"));
    }
    tx.commit().await?;
    let song_ids = pack_song_ids(&ctx, pack).await?;
    Reply::json(&Patched { success: true, added, song_ids, skipped: items.add.len() - to_add.len() })
}

/* ─── Setlists ──────────────────────────────────────────────────────────── */

const SETLIST_SONGS: usize = 50;
const MOST_SETLISTS: i64 = 50;
const LIKED: &str = "liked";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
    id: String,
    name: String,
    description: Option<String>,
    is_public: bool,
    owner_id: String,
    owner_name: String,
    is_owner: bool,
    song_count: usize,
    updated_at: At,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SetSong {
    id: String,
    title: String,
    artist: String,
    cover_url: Option<String>,
    duration: f64,
    chart_rating: Option<f64>,
}

impl SetSong {
    fn read(row: &Row) -> Result<SetSong, Fail> {
        Ok(SetSong {
            id: row.try_get(0)?,
            title: row.try_get(1)?,
            artist: row.try_get(2)?,
            cover_url: row.try_get(3)?,
            duration: row.try_get(4)?,
            chart_rating: row.try_get(5)?,
        })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Resolved {
    id: String,
    name: String,
    description: Option<String>,
    is_public: bool,
    owner_id: String,
    owner_name: String,
    is_owner: bool,
    songs: Vec<SetSong>,
    missing_count: usize,
    created_at: At,
    updated_at: At,
}

const SETLIST: &str = r#"select l.id::text, l.name, l.description, l."isPublic", l."ownerId",
    coalesce(l."songIds", '{}'), l."createdAt", l."updatedAt", o.username, o.name
    from slice_setlist l join "user" o on o.id = l."ownerId""#;

fn owner_name(row: &Row) -> Result<String, Fail> {
    let (username, name): (Option<String>, Option<String>) = (row.try_get(8)?, row.try_get(9)?);
    Ok(or(username.as_deref(), name.as_deref()).unwrap_or("Player").to_owned())
}

fn summary(row: &Row, viewer: Option<&str>) -> Result<Summary, Fail> {
    let owner: String = row.try_get(4)?;
    Ok(Summary {
        id: row.try_get(0)?,
        name: row.try_get(1)?,
        description: row.try_get(2)?,
        is_public: row.try_get(3)?,
        owner_name: owner_name(row)?,
        is_owner: viewer == Some(owner.as_str()),
        owner_id: owner,
        song_count: row.try_get::<_, Vec<String>>(5)?.len(),
        updated_at: row.try_get(7)?,
    })
}

/// `resolveSetlist`: none for one that is not there, or private and not theirs.
async fn resolve(ctx: &Ctx, id: &str, viewer: Option<&str>) -> Result<Option<Resolved>, Fail> {
    let sql = format!("{SETLIST} where l.id = $1::text::uuid");
    let Some(row) = ctx.db.one("sliceSetlist.byId", &sql, &[&id]).await? else { return Ok(None) };
    let owner: String = row.try_get(4)?;
    let public: bool = row.try_get(3)?;
    if !public && viewer != Some(owner.as_str()) {
        return Ok(None);
    }
    let ids: Vec<String> = row.try_get(5)?;
    let mut songs = Vec::new();
    if !ids.is_empty() {
        let sql = r#"select id, title, artist, "coverUrl", duration, "chartRating" from "Song" where id = any($1)"#;
        let rows = ctx.db.all("song.ofSetlist", sql, &[&ids]).await?;
        let by = rows.iter().map(|row| Ok((row.try_get(0)?, row))).collect::<Result<HashMap<String, &Row>, Fail>>()?;
        // A song named twice is played twice.
        for row in ids.iter().filter_map(|id| by.get(id)) {
            songs.push(SetSong::read(row)?);
        }
    }
    Ok(Some(Resolved {
        id: row.try_get(0)?,
        name: row.try_get(1)?,
        description: row.try_get(2)?,
        is_public: public,
        owner_name: owner_name(&row)?,
        is_owner: viewer == Some(owner.as_str()),
        owner_id: owner,
        missing_count: ids.len() - songs.len(),
        songs,
        created_at: row.try_get(6)?,
        updated_at: row.try_get(7)?,
    }))
}

/// `likedSongsSetlist`: their likes of public songs, newest first. There is no row for it.
async fn liked_songs(ctx: &Ctx, me: &str) -> Result<Resolved, Fail> {
    let sql = r#"select s.id, s.title, s.artist, s."coverUrl", s.duration, s."chartRating" from "SongLike" k
        join "Song" s on s.id = k."songId" where k."userId" = $1 and s."isPublic" = true
        order by k."createdAt" desc, k.id limit 50"#;
    let rows = ctx.db.all("songLike.playlist", sql, &[&me]).await?;
    let now = At::now();
    Ok(Resolved {
        id: LIKED.to_owned(),
        name: "Liked Songs".to_owned(),
        description: None,
        is_public: false,
        owner_id: me.to_owned(),
        owner_name: "You".to_owned(),
        is_owner: false,
        songs: rows.iter().map(SetSong::read).collect::<Result<_, _>>()?,
        missing_count: 0,
        created_at: now,
        updated_at: now,
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LikedCount {
    id: String,
    song_count: usize,
}

#[derive(Serialize)]
struct Index {
    mine: Vec<Summary>,
    public: Vec<Summary>,
    liked: Option<LikedCount>,
}

async fn setlists(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let viewer = ctx.member().map(|user| user.id.as_str());
    let mine = async {
        let Some(viewer) = viewer else { return Ok(Vec::new()) };
        let sql = format!(r#"{SETLIST} where l."ownerId" = $1 order by l."createdAt" desc, l.id limit 50"#);
        let rows = ctx.db.all("sliceSetlist.own", &sql, &[&viewer]).await?;
        rows.iter().map(|row| summary(row, Some(viewer))).collect::<Result<Vec<_>, _>>()
    };
    let public = async {
        let sql = format!(r#"{SETLIST} where l."isPublic" = true order by l."createdAt" desc, l.id limit 30"#);
        let rows = ctx.db.all("sliceSetlist.public", &sql, &[]).await?;
        rows.iter().map(|row| summary(row, viewer)).collect::<Result<Vec<_>, _>>()
    };
    let liked = async {
        let Some(viewer) = viewer else { return Ok(None) };
        let list = liked_songs(&ctx, viewer).await?;
        Ok::<_, Fail>(Some(LikedCount { song_count: list.songs.len(), id: list.id }))
    };
    let (mine, public, liked) = tokio::try_join!(mine, public, liked)?;
    Reply::json(&Index { mine, public, liked })
}

fn missing() -> Reply {
    Reply::error(404, "Not found")
}

async fn setlist(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let id = ctx.param("id");
    let viewer = ctx.member().map(|user| user.id.as_str());
    if id == LIKED {
        let Some(viewer) = viewer else { return Ok(Reply::error(401, "Unauthorized")) };
        return Reply::json(&liked_songs(&ctx, viewer).await?);
    }
    match resolve(&ctx, id, viewer).await? {
        Some(setlist) => Reply::json(&setlist),
        None => Ok(missing()),
    }
}

/// `validSongIds`: of the first fifty different ones, those that are public or theirs, as often as they were named.
async fn valid_songs(ctx: &Ctx, songs: &[String], me: &str) -> Result<Vec<String>, Fail> {
    let mut seen = HashSet::new();
    let unique: Vec<String> = songs.iter().filter(|id| seen.insert(*id)).take(SETLIST_SONGS).cloned().collect();
    let allowed = allowed_songs(ctx, &unique, me).await?;
    Ok(songs.iter().filter(|id| allowed.contains(*id)).take(SETLIST_SONGS).cloned().collect())
}

/// `SetlistBodyZ`.
struct NewSetlist {
    name: String,
    description: Option<String>,
    public: bool,
    songs: Vec<String>,
}

impl Input for NewSetlist {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let body = object(given.body)?;
        Ok(NewSetlist {
            name: body.must("name", trimmed(1..=80))?.to_owned(),
            description: body.nullable("description", trimmed(0..=300))?.flatten().map(str::to_owned),
            public: body.maybe("isPublic", boolean)?.unwrap_or(false),
            songs: body.maybe("songIds", song_ids(SETLIST_SONGS))?.unwrap_or_default(),
        })
    }
}

async fn create_setlist(ctx: Ctx, new: NewSetlist) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"select count(*) from slice_setlist where "ownerId" = $1"#;
    let row = ctx.db.one("sliceSetlist.count", sql, &[me]).await?;
    let count: i64 = row.ok_or_else(|| Fail::broke("a count of nothing"))?.try_get(0)?;
    if count >= MOST_SETLISTS {
        return Ok(Reply::error(400, "limit-reached"));
    }
    let songs = valid_songs(&ctx, &new.songs, me).await?;
    let row = id::uuid_v7();
    let sql = r#"insert into slice_setlist (id, "ownerId", name, description, "isPublic", "songIds", "updatedAt")
        values ($1::text::uuid, $2, $3, $4, $5, $6, $7) returning id"#;
    let args: [&dyn crate::db::Arg; 7] = [&row, me, &new.name, &new.description, &new.public, &songs, &At::now()];
    ctx.db.all("sliceSetlist.create", sql, &args).await?;
    match resolve(&ctx, &row, Some(me)).await? {
        Some(setlist) => Ok(Reply::json(&setlist)?.status(StatusCode::CREATED)),
        None => Ok(Reply::error(400, "not-found")),
    }
}

/// `SetlistPatchZ`.
struct SetlistPatch {
    name: Option<String>,
    description: Option<Option<String>>,
    public: Option<bool>,
    songs: Option<Vec<String>>,
}

impl Input for SetlistPatch {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let body = object(given.body)?;
        Ok(SetlistPatch {
            name: body.maybe("name", trimmed(1..=80))?.map(str::to_owned),
            description: body.nullable("description", trimmed(0..=300))?.map(|text| text.map(str::to_owned)),
            public: body.maybe("isPublic", boolean)?,
            songs: body.maybe("songIds", song_ids(SETLIST_SONGS))?,
        })
    }
}

/// Whose it is stands in the `where` of the write itself.
async fn update_setlist(ctx: Ctx, patch: SetlistPatch) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let id = ctx.param("id");
    let songs = match &patch.songs {
        Some(songs) => Some(valid_songs(&ctx, songs, me).await?),
        None => None,
    };
    let nothing = patch.name.is_none() && patch.description.is_none() && patch.public.is_none() && songs.is_none();
    let mut sql = Sql::new("");
    if nothing {
        // Nothing to write, so nothing is touched.
        sql.push("select id from slice_setlist");
    } else {
        sql.push(r#"update slice_setlist set "updatedAt" = "#);
        let now = sql.arg(At::now());
        sql.push(&now);
        if let Some(name) = patch.name {
            let name = sql.arg(name);
            sql.push(&format!(", name = {name}"));
        }
        if let Some(description) = patch.description {
            let description = sql.arg(description);
            sql.push(&format!(", description = {description}"));
        }
        if let Some(public) = patch.public {
            let public = sql.arg(public);
            sql.push(&format!(r#", "isPublic" = {public}"#));
        }
        if let Some(songs) = songs {
            let songs = sql.arg(songs);
            sql.push(&format!(r#", "songIds" = {songs}"#));
        }
    }
    let (which, owner) = (sql.arg(id.to_owned()), sql.arg(me.clone()));
    sql.push(&format!(r#" where id = {which}::text::uuid and "ownerId" = {owner}"#));
    if !nothing {
        sql.push(" returning id");
    }
    if sql.all(&ctx.db, "sliceSetlist.update").await?.is_empty() {
        return Ok(missing());
    }
    match resolve(&ctx, id, Some(me)).await? {
        Some(setlist) => Reply::json(&setlist),
        None => Ok(missing()),
    }
}

#[derive(Serialize)]
struct Gone {
    ok: bool,
}

async fn delete_setlist(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"delete from slice_setlist where id = $1::text::uuid and "ownerId" = $2 returning id"#;
    if ctx.db.all("sliceSetlist.delete", sql, &[&ctx.param("id"), me]).await?.is_empty() {
        return Ok(missing());
    }
    Reply::json(&Gone { ok: true })
}
