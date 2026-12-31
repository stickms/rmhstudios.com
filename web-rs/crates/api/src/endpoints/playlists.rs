//! Video playlists (`lib/playlists.server.ts`). The owner does everything; a collaborator reads one and adds and
//! removes its items.

use std::collections::HashSet;

use http::{Method, StatusCode};
use serde::Serialize;

use crate::db::{Arg, Tx};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At};
use crate::limit::Limit;
use crate::reply::{Json, Reply};
use crate::valid::{Fields, No, array, integer, object, text, trimmed};

pub fn endpoints() -> Vec<Endpoint> {
    /// `{ policy: 'write', scope: 'user', prefix }`.
    const fn own(name: &'static str) -> Limit {
        Limit::new(name, 30.0, 60_000).by_member()
    }
    vec![
        endpoint(Method::GET, "/api/playlists", list),
        endpoint(Method::POST, "/api/playlists", create)
            .limit(Limit::new("playlist-create", 20.0, 60_000))
            .empty_body(),
        endpoint(Method::GET, "/api/playlists/$id", one),
        endpoint(Method::PATCH, "/api/playlists/$id", rename)
            .limit(Limit::new("playlist-rename", 30.0, 60_000))
            .empty_body(),
        endpoint(Method::DELETE, "/api/playlists/$id", delete).limit(own("mutation:playlists/:id/index")),
        endpoint(Method::POST, "/api/playlists/$id/items", add)
            .limit(Limit::new("playlist-add", 60.0, 60_000))
            .empty_body(),
        endpoint(Method::POST, "/api/playlists/$id/items/bulk", add_many).limit(Limit::new(
            "playlist-add-bulk",
            10.0,
            60_000,
        )),
        endpoint(Method::DELETE, "/api/playlists/$id/items/$itemId", remove)
            .limit(own("mutation:playlists/:id/items/:itemId")),
        endpoint(Method::GET, "/api/playlists/$id/collaborators", collaborators),
        endpoint(Method::POST, "/api/playlists/$id/collaborators", invite).limit(Limit::new(
            "playlist-collab-add",
            20.0,
            60_000,
        )),
        endpoint(Method::DELETE, "/api/playlists/$id/collaborators/$userId", uninvite)
            .limit(own("mutation:playlists/:id/collaborators/:userId")),
    ]
}

/// A row of `playlist p` that the member `$2` may open: their own, or one they collaborate on. Legacy music rows are
/// nobody's.
const OPEN: &str = r#"p.id = $1 and p.kind = 'video' and (p."userId" = $2 or exists
    (select 1 from playlist_collaborator c where c."playlistId" = p.id and c."userId" = $2))"#;

#[derive(Serialize)]
struct Success {
    success: bool,
}

const SUCCESS: Json<Success> = Json(Success { success: true });

fn not_found() -> Reply {
    Reply::error(404, "Not found")
}

fn no_playlist() -> Reply {
    Reply::error(404, "Playlist not found")
}

#[derive(Serialize)]
struct Playlists {
    playlists: Vec<Summary>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
    id: String,
    name: String,
    kind: String,
    item_count: i32,
    updated_at: At,
    role: &'static str,
}

fn role(owner: bool) -> &'static str {
    if owner { "owner" } else { "collaborator" }
}

async fn list(ctx: Ctx, (): ()) -> Result<Json<Playlists>, Fail> {
    let sql = r#"select p.id, p.name, p.kind, p."itemCount", p."updatedAt", p."userId" = $1 from playlist p
        where p.kind = 'video' and (p."userId" = $1 or exists
            (select 1 from playlist_collaborator c where c."playlistId" = p.id and c."userId" = $1))
        order by p."updatedAt" desc, p.id"#;
    let rows = ctx.db.all("playlist.open", sql, &[&ctx.me()?.id]).await?;
    let playlists = rows.iter().map(|row| {
        Ok(Summary {
            id: row.try_get(0)?,
            name: row.try_get(1)?,
            kind: row.try_get(2)?,
            item_count: row.try_get(3)?,
            updated_at: row.try_get(4)?,
            role: role(row.try_get(5)?),
        })
    });
    Ok(Json(Playlists { playlists: playlists.collect::<Result<_, Fail>>()? }))
}

#[derive(Serialize)]
struct Detail {
    id: String,
    name: String,
    kind: String,
    items: Vec<Item>,
    role: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Item {
    id: String,
    external_id: String,
    title: String,
    subtitle: Option<String>,
    thumbnail: Option<String>,
    url: Option<String>,
    duration_ms: Option<i32>,
}

async fn one(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let id = ctx.param("id");
    let sql = format!(r#"select p.id, p.name, p.kind, p."userId" = $2 from playlist p where {OPEN}"#);
    let Some(row) = ctx.db.one("playlist.byId", &sql, &[&id, me]).await? else { return Ok(not_found()) };
    let sql = r#"select id, "externalId", title, subtitle, thumbnail, url, "durationMs" from playlist_item
        where "playlistId" = $1 order by position, "createdAt", id"#;
    let items = ctx.db.all("playlistItem.of", sql, &[&id]).await?;
    let items = items.iter().map(|item| {
        Ok(Item {
            id: item.try_get(0)?,
            external_id: item.try_get(1)?,
            title: item.try_get(2)?,
            subtitle: item.try_get(3)?,
            thumbnail: item.try_get(4)?,
            url: item.try_get(5)?,
            duration_ms: item.try_get(6)?,
        })
    });
    Reply::json(&Detail {
        id: row.try_get(0)?,
        name: row.try_get(1)?,
        kind: row.try_get(2)?,
        items: items.collect::<Result<_, Fail>>()?,
        role: role(row.try_get(3)?),
    })
}

/// `name.trim().slice(0, 100) || 'Untitled'`.
fn kept_name(name: &str) -> String {
    let name = js::stored(js::trim(name), 100);
    if name.is_empty() { "Untitled".to_owned() } else { name }
}

struct NewName(String);

impl Input for NewName {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        fields.maybe("kind", |kind| kind.as_str().filter(|kind| *kind == "video").ok_or(No))?;
        Ok(NewName(fields.must("name", text(1..=100))?.to_owned()))
    }
}

struct Name(String);

impl Input for Name {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Name(object(given.body)?.must("name", text(1..=100))?.to_owned()))
    }
}

#[derive(Serialize)]
struct Created {
    success: bool,
    id: String,
}

async fn create(ctx: Ctx, NewName(name): NewName) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"select count(*) from playlist where "userId" = $1 and kind = 'video'"#;
    let row = ctx.db.one("playlist.count", sql, &[me]).await?;
    if row.map(|row| row.try_get::<_, i64>(0)).transpose()?.unwrap_or(0) >= 100 {
        return Ok(Reply::error(400, "Too many playlists"));
    }
    let id = id::cuid();
    let sql = r#"insert into playlist (id, "userId", name, kind, "updatedAt") values ($1, $2, $3, 'video', $4)"#;
    ctx.db.all("playlist.create", sql, &[&id, me, &kept_name(&name), &At::now()]).await?;
    Ok(Reply::json(&Created { success: true, id })?.status(StatusCode::CREATED))
}

async fn rename(ctx: Ctx, Name(name): Name) -> Result<Reply, Fail> {
    let sql = r#"update playlist set name = $3, "updatedAt" = $4
        where id = $1 and "userId" = $2 and kind = 'video' returning id"#;
    let args: [&dyn Arg; 4] = [&ctx.param("id"), &ctx.me()?.id, &kept_name(&name), &At::now()];
    match ctx.db.all("playlist.rename", sql, &args).await?.is_empty() {
        true => Ok(not_found()),
        false => Reply::json(&SUCCESS.0),
    }
}

async fn delete(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = r#"delete from playlist where id = $1 and "userId" = $2 and kind = 'video' returning id"#;
    match ctx.db.all("playlist.delete", sql, &[&ctx.param("id"), &ctx.me()?.id]).await?.is_empty() {
        true => Ok(not_found()),
        false => Reply::json(&SUCCESS.0),
    }
}

/// `canEditPlaylist`.
async fn may_edit(ctx: &Ctx) -> Result<bool, Fail> {
    let sql = format!("select 1 from playlist p where {OPEN}");
    Ok(ctx.db.one("playlist.mayEdit", &sql, &[&ctx.param("id"), &ctx.me()?.id]).await?.is_some())
}

struct NewItem {
    external_id: String,
    title: String,
    subtitle: Option<String>,
    thumbnail: Option<String>,
    url: Option<String>,
    duration_ms: Option<i64>,
}

fn new_item(fields: Fields<'_>) -> Result<NewItem, No> {
    let optional = |name: &str, most: usize| {
        Ok::<_, No>(fields.nullable(name, text(0..=most))?.flatten().map(|value| js::stored(value, most)))
    };
    Ok(NewItem {
        external_id: fields.must("externalId", text(1..=255))?.to_owned(),
        title: fields.must("title", text(1..=300))?.to_owned(),
        subtitle: optional("subtitle", 300)?,
        thumbnail: optional("thumbnail", 500)?,
        url: optional("url", 1000)?,
        duration_ms: fields.nullable("durationMs", integer(0..=js::MAX_SAFE_INTEGER))?.flatten(),
    })
}

impl Input for NewItem {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(new_item(object(given.body)?)?)
    }
}

struct NewItems(Vec<NewItem>);

impl Input for NewItems {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(NewItems(object(given.body)?.must("items", array(1..=200, |item| new_item(object(item)?)))?))
    }
}

async fn insert(tx: &Tx, playlist: &str, position: i32, item: &NewItem) -> Result<(), Fail> {
    // A length that no column holds is Node's error too.
    let duration = item.duration_ms.map(i32::try_from).transpose().map_err(Fail::broke)?;
    let sql = r#"insert into playlist_item
        (id, "playlistId", position, "externalId", title, subtitle, thumbnail, url, "durationMs")
        values ($1, $2, $3, $4, $5, $6, $7, $8, $9)"#;
    let args: [&dyn Arg; 9] = [
        &id::cuid(),
        &playlist,
        &position,
        &js::stored(&item.external_id, 255),
        &js::stored(&item.title, 300),
        &item.subtitle,
        &item.thumbnail,
        &item.url,
        &duration,
    ];
    tx.all("playlistItem.create", sql, &args).await?;
    Ok(())
}

async fn count_items(tx: &Tx, playlist: &str, more: i32) -> Result<(), Fail> {
    let sql = r#"update playlist set "itemCount" = "itemCount" + $2, "updatedAt" = $3 where id = $1"#;
    tx.all("playlist.countItems", sql, &[&playlist, &more, &At::now()]).await?;
    Ok(())
}

#[derive(Serialize)]
struct Added {
    success: bool,
    duplicate: bool,
}

async fn add(ctx: Ctx, item: NewItem) -> Result<Reply, Fail> {
    if !may_edit(&ctx).await? {
        return Ok(no_playlist());
    }
    let id = ctx.param("id");
    let row = ctx.db.one("playlist.itemCount", r#"select "itemCount" from playlist where id = $1"#, &[&id]).await?;
    let Some(row) = row else { return Ok(no_playlist()) };
    let count: i32 = row.try_get(0)?;
    if count >= 500 {
        return Ok(Reply::error(400, "Playlist is full"));
    }
    let sql = r#"select 1 from playlist_item where "playlistId" = $1 and "externalId" = $2 limit 1"#;
    if ctx.db.one("playlistItem.byExternalId", sql, &[&id, &item.external_id]).await?.is_some() {
        return Reply::json(&Added { success: true, duplicate: true });
    }
    let tx = ctx.db.begin().await?;
    insert(&tx, id, count, &item).await?;
    count_items(&tx, id, 1).await?;
    tx.commit().await?;
    Reply::json(&Added { success: true, duplicate: false })
}

#[derive(Serialize)]
struct AddedMany {
    success: bool,
    added: usize,
    duplicates: usize,
    skipped: usize,
}

/// The room's queue saved: each thing once, and no more than the list holds, under a lock.
async fn add_many(ctx: Ctx, NewItems(items): NewItems) -> Result<Reply, Fail> {
    if !may_edit(&ctx).await? {
        return Ok(no_playlist());
    }
    let id = ctx.param("id");
    let tx = ctx.db.begin().await?;
    let key = format!("playlist-items:{id}");
    tx.all("advisory.lock", "select pg_advisory_xact_lock(hashtext($1))", &[&key]).await?;
    let row = tx.one("playlist.itemCount", r#"select "itemCount" from playlist where id = $1"#, &[&id]).await?;
    let Some(row) = row else { return Ok(no_playlist()) };
    let count: i32 = row.try_get(0)?;
    let sql = r#"select "externalId" from playlist_item where "playlistId" = $1"#;
    let rows = tx.all("playlistItem.externalIds", sql, &[&id]).await?;
    let mut have = rows.iter().map(|row| row.try_get(0)).collect::<Result<HashSet<String>, _>>()?;
    let all = items.len();
    let fresh: Vec<NewItem> =
        items.into_iter().filter(|item| have.insert(js::stored(&item.external_id, 255))).collect();
    let duplicates = all - fresh.len();
    let added = fresh.len().min(usize::try_from(500 - count).unwrap_or(0));
    for (position, item) in (count..).zip(&fresh[..added]) {
        insert(&tx, id, position, item).await?;
    }
    if added > 0 {
        count_items(&tx, id, added as i32).await?;
    }
    tx.commit().await?;
    Reply::json(&AddedMany { success: true, added, duplicates, skipped: fresh.len() - added })
}

async fn remove(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    if !may_edit(&ctx).await? {
        return Ok(not_found());
    }
    let id = ctx.param("id");
    let sql = r#"delete from playlist_item where id = $1 and "playlistId" = $2 returning id"#;
    if ctx.db.all("playlistItem.delete", sql, &[&ctx.param("itemId"), &id]).await?.is_empty() {
        return Ok(not_found());
    }
    let sql = r#"update playlist set "itemCount" = "itemCount" - 1, "updatedAt" = $2 where id = $1"#;
    ctx.db.all("playlist.uncountItem", sql, &[&id, &At::now()]).await?;
    Reply::json(&SUCCESS.0)
}

/// `isPlaylistOwner`.
async fn is_owner(ctx: &Ctx) -> Result<bool, Fail> {
    let sql = r#"select 1 from playlist where id = $1 and "userId" = $2 and kind = 'video'"#;
    Ok(ctx.db.one("playlist.isOwner", sql, &[&ctx.param("id"), &ctx.me()?.id]).await?.is_some())
}

#[derive(Serialize)]
struct Collaborators {
    collaborators: Vec<Collaborator>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Collaborator {
    user_id: String,
    handle: Option<String>,
    name: Option<String>,
    image: Option<String>,
}

async fn collaborators(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    if !is_owner(&ctx).await? {
        return Ok(not_found());
    }
    let sql = r#"select u.id, u.handle, u.name, u.image from playlist_collaborator c
        join "user" u on u.id = c."userId" where c."playlistId" = $1 order by c."createdAt", c.id"#;
    let rows = ctx.db.all("playlistCollaborator.of", sql, &[&ctx.param("id")]).await?;
    let collaborators = rows.iter().map(|row| {
        Ok(Collaborator {
            user_id: row.try_get(0)?,
            handle: row.try_get(1)?,
            name: row.try_get(2)?,
            image: row.try_get(3)?,
        })
    });
    Reply::json(&Collaborators { collaborators: collaborators.collect::<Result<_, Fail>>()? })
}

struct Handle(String);

impl Input for Handle {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let handle = object(given.body)?.must("handle", trimmed(0..=21))?;
        let handle = handle.strip_prefix('@').unwrap_or(handle).to_lowercase();
        // `HANDLE_REGEX`.
        let is = (3..=20).contains(&handle.len())
            && handle.starts_with(|c: char| c.is_ascii_lowercase())
            && handle.bytes().all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_'));
        if is { Ok(Handle(handle)) } else { Err(Invalid::Body) }
    }
}

async fn invite(ctx: Ctx, Handle(handle): Handle) -> Result<Reply, Fail> {
    if !is_owner(&ctx).await? {
        return Ok(no_playlist());
    }
    let (me, id) = (&ctx.me()?.id, ctx.param("id"));
    let target = ctx.db.one("user.byHandle", r#"select id from "user" where handle = $1"#, &[&handle]).await?;
    let Some(target) = target else { return Ok(Reply::error(404, "No user with that handle")) };
    let target: String = target.try_get(0)?;
    if target == *me {
        return Ok(Reply::error(400, "You already own this playlist"));
    }
    let sql = r#"select count(*) from playlist_collaborator where "playlistId" = $1"#;
    let row = ctx.db.one("playlistCollaborator.count", sql, &[&id]).await?;
    if row.map(|row| row.try_get::<_, i64>(0)).transpose()?.unwrap_or(0) >= 10 {
        return Ok(Reply::error(400, "Too many collaborators"));
    }
    let sql = r#"insert into playlist_collaborator (id, "playlistId", "userId") values ($1, $2, $3)
        on conflict ("playlistId", "userId") do nothing"#;
    ctx.db.all("playlistCollaborator.upsert", sql, &[&id::cuid(), &id, &target]).await?;
    Ok(Reply::json(&SUCCESS.0)?.status(StatusCode::CREATED))
}

async fn uninvite(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    if !is_owner(&ctx).await? {
        return Ok(not_found());
    }
    let sql = r#"delete from playlist_collaborator where "playlistId" = $1 and "userId" = $2 returning id"#;
    match ctx.db.all("playlistCollaborator.delete", sql, &[&ctx.param("id"), &ctx.param("userId")]).await?.is_empty() {
        true => Ok(not_found()),
        false => Reply::json(&SUCCESS.0),
    }
}
