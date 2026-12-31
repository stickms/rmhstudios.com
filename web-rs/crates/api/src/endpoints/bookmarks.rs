//! What a member saved, in their folders, with their notes (`lib/saves/saves.server.ts`). Everything is one member's own
//! rows; what a save points at is shown only if they may see it now.

use std::collections::HashMap;

use http::Method;
use serde::Serialize;

use crate::db::{Arg, Sql};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At, Cut};
use crate::limit::Limit;
use crate::reply::{Json, Reply};
use crate::valid::{Fields, No, integer, object, one_of, text, trimmed};
use crate::visible;

pub fn endpoints() -> Vec<Endpoint> {
    const SAVE: Limit = Limit::new("saves", 60.0, 60_000);
    const FOLDER_WRITE: Limit = Limit::new("saves-folder", 30.0, 60_000);
    vec![
        endpoint(Method::GET, "/api/saves", saves),
        endpoint(Method::POST, "/api/saves", save).limit(SAVE),
        endpoint(Method::DELETE, "/api/saves", unsave).limit(SAVE),
        endpoint(Method::GET, "/api/saves/folders", folders),
        endpoint(Method::POST, "/api/saves/folders", create_folder).limit(FOLDER_WRITE),
        endpoint(Method::PATCH, "/api/saves/folders/$id", update_folder).limit(FOLDER_WRITE),
        endpoint(Method::DELETE, "/api/saves/folders/$id", delete_folder)
            .limit(Limit::new("mutation:saves/folders.:id", 30.0, 60_000).by_member()),
        endpoint(Method::PUT, "/api/saves/note", note).limit(Limit::new("saves-note", 60.0, 60_000)),
    ]
}

/// `SAVE_ENTITY_TYPES`.
const KINDS: &[&str] = &["rmhark", "build", "song", "tube_video", "library_doc", "news", "replay", "listing"];

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Folder {
    id: String,
    name: String,
    sort_order: i32,
    count: i64,
}

async fn folder_list(ctx: &Ctx) -> Result<Vec<Folder>, Fail> {
    let sql = r#"select f.id, f.name, f."sortOrder",
            (select count(*) from saved_item i where i."folderId" = f.id)
        from save_folder f where f."userId" = $1 order by f."sortOrder", f.id"#;
    let rows = ctx.db.all("saveFolder.own", sql, &[&ctx.me()?.id]).await?;
    rows.iter()
        .map(|row| {
            Ok(Folder {
                id: row.try_get(0)?,
                name: row.try_get(1)?,
                sort_order: row.try_get(2)?,
                count: row.try_get(3)?,
            })
        })
        .collect()
}

#[derive(Serialize)]
struct Folders {
    folders: Vec<Folder>,
}

async fn folders(ctx: Ctx, (): ()) -> Result<Json<Folders>, Fail> {
    Ok(Json(Folders { folders: folder_list(&ctx).await? }))
}

struct SavesQuery {
    folder: Option<String>,
    kind: Option<&'static str>,
    cursor: Option<String>,
    search: Option<String>,
}

impl Input for SavesQuery {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let some = |name| given.query.last(name).filter(|value| !value.is_empty());
        let search = some("q").map(|q| js::head(js::trim(q), 100)).filter(|q| !q.is_empty());
        Ok(SavesQuery {
            folder: some("folder").map(str::to_owned),
            kind: some("type").and_then(|kind| KINDS.iter().find(|known| **known == kind).copied()),
            cursor: some("cursor").map(str::to_owned),
            search: search.map(str::to_owned),
        })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Saves {
    items: Vec<Item>,
    next_cursor: Option<String>,
    folders: Vec<Folder>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Item {
    id: String,
    entity_type: String,
    entity_id: String,
    folder_id: Option<String>,
    created_at: At,
    note: Option<String>,
    title: Cut,
    subtitle: Option<String>,
    href: Option<String>,
    thumbnail: Option<String>,
    tombstone: bool,
}

/// What a thing shows beside its save.
struct Shown {
    title: Cut,
    subtitle: Option<String>,
    href: String,
    thumbnail: Option<String>,
}

/// The posts among `ids` that the member may read now, as their saves show them.
async fn posts(ctx: &Ctx, ids: Vec<String>) -> Result<HashMap<String, Shown>, Fail> {
    if ids.is_empty() {
        return Ok(HashMap::new());
    }
    let me = ctx.me()?.id.clone();
    let mut sql = Sql::new("");
    let viewer = sql.arg(me.clone());
    let ids = sql.arg(ids);
    sql.push(&format!(
        r#"select p.id, p.content, p."contentWarning", p."userId", coalesce(p."unlockPrice", 0) > 0,
            exists (select 1 from post_unlock k where k."rmheetId" = p.id and k."userId" = {viewer}), u.handle
        from rmheet p join "user" u on u.id = p."userId" where p.id = any({ids})"#
    ));
    visible::posts(ctx, &mut sql, "p", Some(&me), false).await?;
    let mut shown = HashMap::new();
    for row in sql.all(&ctx.db, "rmheet.saved").await? {
        let id: String = row.try_get(0)?;
        let author: &str = row.try_get(3)?;
        let locked = row.try_get::<_, bool>(4)? && author != me && !row.try_get::<_, bool>(5)?;
        let title = if locked {
            Cut::whole("(locked post)")?
        } else {
            let warning = row.try_get::<_, Option<&str>>(2)?.map(js::trim).filter(|warning| !warning.is_empty());
            let content = match warning {
                Some(warning) => format!("Content warning: {warning}"),
                None => row.try_get(1)?,
            };
            let line = js::one_line(&content);
            if line.is_empty() { Cut::whole("(post)")? } else { Cut::dotted(&line, 100, 100)? }
        };
        let handle: Option<&str> = row.try_get(6)?;
        let subtitle = handle.filter(|handle| !handle.is_empty()).map(|handle| format!("@{handle}"));
        shown.insert(id.clone(), Shown { title, subtitle, href: format!("/thread/{id}"), thumbnail: None });
    }
    Ok(shown)
}

/// The builds among `ids` that are public or the member's own.
async fn builds(ctx: &Ctx, ids: Vec<String>) -> Result<HashMap<String, Shown>, Fail> {
    if ids.is_empty() {
        return Ok(HashMap::new());
    }
    let sql = r#"select id, slug, title, "thumbnailUrl" from user_build
        where id = any($1) and (visibility::text = 'PUBLIC' or "userId" = $2)"#;
    let mut shown = HashMap::new();
    for row in ctx.db.all("userBuild.saved", sql, &[&ids, &ctx.me()?.id]).await? {
        let slug: &str = row.try_get(1)?;
        let title: &str = row.try_get(2)?;
        let build = Shown {
            title: Cut::whole(title)?,
            subtitle: None,
            href: format!("/builds/{slug}"),
            thumbnail: row.try_get(3)?,
        };
        shown.insert(row.try_get(0)?, build);
    }
    Ok(shown)
}

async fn items(ctx: &Ctx, query: SavesQuery) -> Result<(Vec<Item>, Option<String>), Fail> {
    let mut sql =
        Sql::new(r#"select s.id, s."entityType", s."entityId", s."folderId", s."createdAt", s.note from saved_item s"#);
    let me = sql.arg(ctx.me()?.id.clone());
    sql.push(&format!(r#" where s."userId" = {me}"#));
    match query.folder {
        Some(folder) if folder == "default" => drop(sql.push(r#" and s."folderId" is null"#)),
        Some(folder) => {
            let folder = sql.arg(folder);
            sql.push(&format!(r#" and s."folderId" = {folder}"#));
        }
        None => {}
    }
    if let Some(kind) = query.kind {
        let kind = sql.arg(kind);
        sql.push(&format!(r#" and s."entityType" = {kind}"#));
    }
    if let Some(search) = query.search {
        // As Node's query layer has it: `%` and `_` in what they look for are not escaped.
        let like = sql.arg(format!("%{search}%"));
        sql.push(&format!(" and s.note ilike {like}"));
    }
    let skip = i64::from(query.cursor.is_some());
    if let Some(cursor) = query.cursor {
        // The place of its row, whoever's it is and whether it is in this list.
        let cursor = sql.arg(cursor);
        sql.push(&format!(
            r#" and exists (select 1 from saved_item c where c.id = {cursor} and (s."createdAt" < c."createdAt"
                or (s."createdAt" = c."createdAt" and s.id >= c.id)))"#
        ));
    }
    let skip = sql.arg(skip);
    sql.push(&format!(r#" order by s."createdAt" desc, s.id limit 31 offset {skip}"#));
    let mut rows = sql.all(&ctx.db, "savedItem.own").await?;
    let more = rows.len() > 30;
    rows.truncate(30);
    let of = |kind: &str| -> Result<Vec<String>, Fail> {
        let mut ids = Vec::new();
        for row in &rows {
            if row.try_get::<_, &str>(1)? == kind {
                ids.push(row.try_get(2)?);
            }
        }
        Ok(ids)
    };
    let (posts, builds) = tokio::try_join!(posts(ctx, of("rmhark")?), builds(ctx, of("build")?))?;
    let mut items = Vec::new();
    for row in &rows {
        let entity_type: String = row.try_get(1)?;
        let entity_id: String = row.try_get(2)?;
        let shown = match entity_type.as_str() {
            "rmhark" => posts.get(&entity_id),
            "build" => builds.get(&entity_id),
            _ => None,
        };
        items.push(Item {
            id: row.try_get(0)?,
            folder_id: row.try_get(3)?,
            created_at: row.try_get(4)?,
            note: row.try_get(5)?,
            title: match shown {
                Some(shown) => shown.title.clone(),
                None => Cut::whole("")?,
            },
            subtitle: shown.and_then(|shown| shown.subtitle.clone()),
            href: shown.map(|shown| shown.href.clone()),
            thumbnail: shown.and_then(|shown| shown.thumbnail.clone()),
            tombstone: shown.is_none(),
            entity_type,
            entity_id,
        });
    }
    let next = items.last().filter(|_| more).map(|item| item.id.clone());
    Ok((items, next))
}

async fn saves(ctx: Ctx, query: SavesQuery) -> Result<Json<Saves>, Fail> {
    let ((items, next_cursor), folders) = tokio::try_join!(items(&ctx, query), folder_list(&ctx))?;
    Ok(Json(Saves { items, next_cursor, folders }))
}

struct Entity {
    kind: &'static str,
    id: String,
    /// Not said, or `null` for none.
    folder: Option<Option<String>>,
}

impl Input for Entity {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let folder = fields.nullable("folderId", text(1..=64))?;
        Ok(Entity {
            kind: fields.must("entityType", one_of(KINDS))?,
            id: fields.must("entityId", text(1..=64))?.to_owned(),
            folder: folder.map(|folder| folder.map(str::to_owned)),
        })
    }
}

#[derive(Serialize)]
struct Saved {
    saved: bool,
}

async fn owns_folder(ctx: &Ctx, folder: &str) -> Result<bool, Fail> {
    let sql = r#"select 1 from save_folder where id = $1 and "userId" = $2"#;
    Ok(ctx.db.one("saveFolder.owned", sql, &[&folder, &ctx.me()?.id]).await?.is_some())
}

/// Saving a post needs a readable post.
async fn may_read(ctx: &Ctx, post: &str) -> Result<bool, Fail> {
    let me = ctx.me()?.id.clone();
    let mut sql = Sql::new("select 1 from rmheet p where p.id = ");
    let post = sql.arg(post.to_owned());
    sql.push(&post);
    visible::posts(ctx, &mut sql, "p", Some(&me), false).await?;
    Ok(sql.one(&ctx.db, "rmheet.readable").await?.is_some())
}

async fn save(ctx: Ctx, entity: Entity) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    if entity.kind == "rmhark" && !may_read(&ctx, &entity.id).await? {
        return Ok(Reply::error(404, "Not found"));
    }
    if let Some(Some(folder)) = &entity.folder
        && !owns_folder(&ctx, folder).await?
    {
        return Ok(Reply::error(404, "Folder not found"));
    }
    // Saving again moves it, when a folder is said.
    let moved = match entity.folder {
        Some(_) => r#"do update set "folderId" = excluded."folderId""#,
        None => "do nothing",
    };
    let sql = format!(
        r#"insert into saved_item (id, "userId", "entityType", "entityId", "folderId") values ($1, $2, $3, $4, $5)
        on conflict ("userId", "entityType", "entityId") {moved}"#
    );
    let folder = entity.folder.flatten();
    ctx.db.all("savedItem.upsert", &sql, &[&id::cuid(), me, &entity.kind, &entity.id, &folder]).await?;
    Reply::json(&Saved { saved: true })
}

async fn unsave(ctx: Ctx, entity: Entity) -> Result<Json<Saved>, Fail> {
    let me = &ctx.me()?.id;
    let tx = ctx.db.begin().await?;
    let sql = r#"delete from saved_item where "userId" = $1 and "entityType" = $2 and "entityId" = $3 returning id"#;
    let gone = tx.all("savedItem.delete", sql, &[me, &entity.kind, &entity.id]).await?;
    // Only post bookmarks are synced to apps.
    if !gone.is_empty() && entity.kind == "rmhark" {
        let sql = r#"insert into sync_tombstone ("userId", kind, "entityId", "deletedAt")
            values ($1, 'bookmark', $2, $3)"#;
        tx.all("syncTombstone.create", sql, &[me, &entity.id, &At::now()]).await?;
    }
    tx.commit().await?;
    Ok(Json(Saved { saved: false }))
}

fn folder_name(fields: Fields<'_>) -> Result<Option<String>, No> {
    Ok(fields.maybe("name", trimmed(1..=40))?.map(str::to_owned))
}

struct NewFolder(String);

impl Input for NewFolder {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(NewFolder(folder_name(object(given.body)?)?.ok_or(Invalid::Body)?))
    }
}

#[derive(Serialize)]
struct Made {
    folder: Folder,
}

async fn create_folder(ctx: Ctx, NewFolder(name): NewFolder) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let row = ctx.db.one("saveFolder.count", r#"select count(*) from save_folder where "userId" = $1"#, &[me]).await?;
    let count: i64 = row.map(|row| row.try_get(0)).transpose()?.unwrap_or(0);
    if count >= 20 {
        return Ok(Reply::error(400, "Folder limit reached"));
    }
    let (id, sort_order) = (id::cuid(), count as i32);
    let sql = r#"insert into save_folder (id, "userId", name, "sortOrder") values ($1, $2, $3, $4)"#;
    ctx.db.all("saveFolder.create", sql, &[&id, me, &name, &sort_order]).await?;
    Reply::json(&Made { folder: Folder { id, name, sort_order, count: 0 } })
}

struct Changes {
    name: Option<String>,
    sort_order: Option<i32>,
}

impl Input for Changes {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let sort_order = fields.maybe("sortOrder", integer(0..=1000))?;
        Ok(Changes { name: folder_name(fields)?, sort_order: sort_order.map(|order| order as i32) })
    }
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

async fn update_folder(ctx: Ctx, changes: Changes) -> Result<Reply, Fail> {
    // Nothing to change is done, if the folder is theirs.
    let sql = r#"update save_folder set name = coalesce($3, name), "sortOrder" = coalesce($4, "sortOrder")
        where id = $1 and "userId" = $2 returning id"#;
    let args: [&dyn Arg; 4] = [&ctx.param("id"), &ctx.me()?.id, &changes.name, &changes.sort_order];
    match ctx.db.all("saveFolder.update", sql, &args).await?.is_empty() {
        true => Ok(Reply::error(404, "Folder not found")),
        false => Reply::json(&Done { ok: true }),
    }
}

/// Its items go back to no folder.
async fn delete_folder(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let folder = ctx.param("id");
    if !owns_folder(&ctx, folder).await? {
        return Ok(Reply::error(404, "Folder not found"));
    }
    let sql = r#"update saved_item set "folderId" = null where "userId" = $1 and "folderId" = $2"#;
    ctx.db.all("savedItem.unfile", sql, &[&ctx.me()?.id, &folder]).await?;
    ctx.db.all("saveFolder.delete", "delete from save_folder where id = $1", &[&folder]).await?;
    Reply::json(&Done { ok: true })
}

struct NewNote {
    kind: String,
    id: String,
    note: Option<String>,
}

impl Input for NewNote {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let note = fields.nullable("note", trimmed(0..=500))?.ok_or(Invalid::Body)?;
        Ok(NewNote {
            kind: fields.must("entityType", text(1..=24))?.to_owned(),
            id: fields.must("entityId", text(1..=64))?.to_owned(),
            note: note.filter(|note| !note.is_empty()).map(str::to_owned),
        })
    }
}

#[derive(Serialize)]
struct Noted {
    note: Option<String>,
}

async fn note(ctx: Ctx, new: NewNote) -> Result<Reply, Fail> {
    if !KINDS.contains(&new.kind.as_str()) {
        return Ok(Reply::error(400, "Unknown item type"));
    }
    let sql = r#"update saved_item set note = $4 where "userId" = $1 and "entityType" = $2 and "entityId" = $3
        returning id"#;
    let kept = new.note.as_deref().map(|note| js::stored(note, 500));
    let args: [&dyn Arg; 4] = [&ctx.me()?.id, &new.kind, &new.id, &kept];
    match ctx.db.all("savedItem.setNote", sql, &args).await?.is_empty() {
        true => Ok(Reply::error(404, "Not saved")),
        false => Reply::json(&Noted { note: new.note }),
    }
}
