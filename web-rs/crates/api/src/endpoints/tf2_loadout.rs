//! The TF2 loadout builder's saved loadouts: the reads, deleting and liking (`lib/tf2-loadout/loadout.server.ts`). Saving,
//! changing and copying one checks it against the item catalog, which is Node's to hold and refresh, and so is a search.

use std::collections::HashSet;

use http::{Method, StatusCode};
use serde::Serialize;
use tokio_postgres::Row;

use crate::db::{Arg, Sql};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::js::{At, Json as Any};
use crate::limit::{Limit, READ, WRITE};
use crate::reply::{Json, Reply};
use crate::visible;

const CLASSES: &[&str] =
    &["scout", "soldier", "pyro", "demoman", "heavy", "engineer", "medic", "sniper", "spy"];

pub fn endpoints() -> Vec<Endpoint> {
    let writes = |name| Limit { name, ..WRITE }.by_member();
    vec![
        endpoint(Method::GET, "/api/tf2-loadout/loadouts", list).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::GET, "/api/tf2-loadout/loadouts/$id", get).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::DELETE, "/api/tf2-loadout/loadouts/$id", delete).limit(writes("tf2loadout-delete")),
        endpoint(Method::POST, "/api/tf2-loadout/loadouts/$id/like", like).limit(writes("tf2loadout-like")),
    ]
}

fn refused(status: u16, error: &str) -> Fail {
    Reply::error(status, error).into()
}

fn not_found() -> Fail {
    refused(404, "Loadout not found")
}

struct ListQuery {
    q: Option<String>,
    sort: &'static str,
    class: Option<&'static str>,
    cursor: Option<String>,
    mine: bool,
    limit: i64,
}

impl Input for ListQuery {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let query = given.query;
        Ok(ListQuery {
            q: query.trimmed("q", 0..=80)?.map(str::to_owned),
            sort: query.one_of("sort", &["new", "top"])?.unwrap_or("top"),
            class: query.one_of("tfClass", CLASSES)?,
            cursor: query.text("cursor", 0..=40)?.map(str::to_owned),
            mine: query.one_of("mine", &["true", "false"])? == Some("true"),
            limit: query.integer("limit", 1..=48)?.unwrap_or(24),
        })
    }
}

const LOADOUT: &str = r#"select l.id, l.slug, l.title, l.description, l."tfClass", l.visibility::text,
        l."moderatedAt", l.slots, l."likeCount", l."forkCount", l."createdAt", l."updatedAt", l."ownerId", l."forkOfId",
        u.name, u.image, u.handle, p."displayName", p."customImage", f.id, f.slug, f.title, f.visibility::text
    from tf2_loadout l join "user" u on u.id = l."ownerId"
    left join user_profile p on p."userId" = u.id
    left join tf2_loadout f on f.id = l."forkOfId""#;

#[derive(Serialize)]
struct Author {
    id: String,
    name: String,
    handle: Option<String>,
    image: Option<String>,
}

#[derive(Serialize)]
struct Origin {
    id: String,
    slug: String,
    title: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
    id: String,
    slug: String,
    title: String,
    description: String,
    tf_class: String,
    visibility: String,
    removed: bool,
    slots: Any,
    author: Author,
    like_count: i32,
    fork_count: i32,
    created_at: At,
    updated_at: At,
    fork_of: Option<Origin>,
    liked: bool,
}

struct Loadout {
    summary: Summary,
    owner: String,
    fork_of_id: Option<String>,
    moderated: bool,
}

impl Loadout {
    fn of(row: &Row) -> Result<Loadout, Fail> {
        let owner: String = row.try_get(12)?;
        let moderated = row.try_get::<_, Option<At>>(6)?.is_some();
        let (name, image): (Option<String>, Option<String>) = (row.try_get(14)?, row.try_get(15)?);
        let (display, custom): (Option<String>, Option<String>) = (row.try_get(17)?, row.try_get(18)?);
        let origin = match (row.try_get::<_, Option<String>>(19)?, row.try_get::<_, Option<String>>(22)?) {
            (Some(id), Some(visibility)) if visibility != "PRIVATE" => {
                Some(Origin { id, slug: row.try_get(20)?, title: row.try_get(21)? })
            }
            _ => None,
        };
        let slots: Any = row.try_get(7)?;
        let summary = Summary {
            id: row.try_get(0)?,
            slug: row.try_get(1)?,
            title: row.try_get(2)?,
            description: row.try_get(3)?,
            tf_class: row.try_get(4)?,
            visibility: row.try_get(5)?,
            removed: moderated,
            slots: if slots.is_null() { Any::Object(Vec::new()) } else { slots },
            author: Author {
                id: owner.clone(),
                name: display.or(name).unwrap_or_else(|| "Unknown".to_owned()),
                handle: row.try_get(16)?,
                image: custom.or(image),
            },
            like_count: row.try_get(8)?,
            fork_count: row.try_get(9)?,
            created_at: row.try_get(10)?,
            updated_at: row.try_get(11)?,
            fork_of: origin,
            liked: false,
        };
        Ok(Loadout { summary, owner, fork_of_id: row.try_get(13)?, moderated })
    }

    fn can_read(&self, viewer: Option<&str>) -> bool {
        viewer == Some(&self.owner) || (self.summary.visibility != "PRIVATE" && !self.moderated)
    }
}

async fn find(ctx: &Ctx, key: &str) -> Result<Option<Loadout>, Fail> {
    let sql = format!("{LOADOUT} where l.id = $1 or l.slug = $1 limit 1");
    ctx.db.one("tf2Loadout.find", &sql, &[&key]).await?.as_ref().map(Loadout::of).transpose()
}

/// A private loadout is indistinguishable from a missing one.
async fn readable(ctx: &Ctx, key: &str, viewer: Option<&str>) -> Result<Loadout, Fail> {
    find(ctx, key).await?.filter(|loadout| loadout.can_read(viewer)).ok_or_else(not_found)
}

async fn liked_set(ctx: &Ctx, viewer: Option<&str>, ids: &[String]) -> Result<HashSet<String>, Fail> {
    let Some(viewer) = viewer.filter(|_| !ids.is_empty()) else { return Ok(HashSet::new()) };
    let sql = r#"select "loadoutId" from tf2_loadout_like where "userId" = $1 and "loadoutId" = any($2)"#;
    let args: [&dyn Arg; 2] = [&viewer, &ids];
    let rows = ctx.db.all("tf2LoadoutLike.mine", sql, &args).await?;
    rows.iter().map(|row| Ok(row.try_get(0)?)).collect()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    items: Vec<Summary>,
    next_cursor: Option<String>,
}

async fn list(ctx: Ctx, ask: ListQuery) -> Result<Json<Page>, Fail> {
    let viewer = ctx.member().map(|user| user.id.clone());
    if ask.mine && viewer.is_none() {
        return Err(refused(403, "Sign in to see your loadouts"));
    }
    // A search also finds items by their names, out of the catalog, which this read may refresh.
    if ask.q.as_ref().is_some_and(|q| !q.is_empty()) {
        return Err(Fail::Node);
    }
    let mut sql = Sql::new(LOADOUT);
    if ask.mine {
        let me = sql.arg(viewer.clone().unwrap_or_default());
        sql.push(&format!(r#" where l."ownerId" = {me}"#));
    } else {
        let hidden = visible::hidden(&ctx, viewer.as_deref()).await;
        let (hidden, now) = (sql.arg(hidden), sql.arg(At::now()));
        sql.push(&format!(
            r#" where l.visibility = 'PUBLIC' and l."ownerId" <> all({hidden})
                and (u."bannedUntil" is null or u."bannedUntil" <= {now}) and l."moderatedAt" is null"#
        ));
    }
    if let Some(class) = ask.class {
        let class = sql.arg(class);
        sql.push(&format!(r#" and l."tfClass" = {class}"#));
    }
    let keys: &[&str] = match ask.sort {
        "new" => &[r#""updatedAt""#, "id"],
        _ => &[r#""likeCount""#, r#""updatedAt""#, "id"],
    };
    let cursor = ask.cursor.filter(|cursor| !cursor.is_empty());
    let after = cursor.is_some();
    if let Some(cursor) = cursor {
        let cursor = sql.arg(cursor);
        let of = |table: &str| keys.iter().map(|key| format!("{table}.{key}")).collect::<Vec<_>>().join(", ");
        sql.push(&format!(" and ({}) <= (select {} from tf2_loadout c where c.id = {cursor})", of("l"), of("c")));
    }
    let order: Vec<String> = keys.iter().map(|key| format!("l.{key} desc")).collect();
    let limit = sql.arg(ask.limit + 1);
    sql.push(&format!(" order by {} limit {limit}", order.join(", ")));
    if after {
        sql.push(" offset 1");
    }
    let rows = sql.all(&ctx.db, "tf2Loadout.list").await?;
    let more = rows.len() as i64 > ask.limit;
    let mut items = rows
        .iter()
        .take(ask.limit as usize)
        .map(|row| Ok(Loadout::of(row)?.summary))
        .collect::<Result<Vec<_>, Fail>>()?;
    let ids: Vec<String> = items.iter().map(|item| item.id.clone()).collect();
    let liked = liked_set(&ctx, viewer.as_deref(), &ids).await?;
    for item in &mut items {
        item.liked = liked.contains(&item.id);
    }
    let next_cursor = if more { ids.last().cloned() } else { None };
    Ok(Json(Page { items, next_cursor }))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Detail {
    #[serde(flatten)]
    summary: Summary,
    is_owner: bool,
}

async fn get(ctx: Ctx, (): ()) -> Result<Json<Detail>, Fail> {
    let viewer = ctx.member().map(|user| user.id.clone());
    let mut loadout = readable(&ctx, ctx.param("id"), viewer.as_deref()).await?;
    let id = loadout.summary.id.clone();
    let liked = liked_set(&ctx, viewer.as_deref(), std::slice::from_ref(&id)).await?;
    loadout.summary.liked = liked.contains(&id);
    let is_owner = viewer.as_deref() == Some(&loadout.owner);
    Ok(Json(Detail { summary: loadout.summary, is_owner }))
}

async fn delete(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let user = &ctx.me()?.id;
    let loadout = find(&ctx, ctx.param("id")).await?.ok_or_else(not_found)?;
    if loadout.owner != *user {
        return Err(refused(403, "Only the owner can change this loadout"));
    }
    let tx = ctx.db.begin().await?;
    if let Some(source) = &loadout.fork_of_id {
        let sql = r#"update tf2_loadout set "forkCount" = "forkCount" - 1, "updatedAt" = $2
            where id = $1 and "forkCount" > 0"#;
        let args: [&dyn Arg; 2] = [source, &At::now()];
        tx.all("tf2Loadout.unforked", sql, &args).await?;
    }
    let sql = "delete from tf2_loadout where id = $1 returning id";
    if tx.one("tf2Loadout.delete", sql, &[&loadout.summary.id]).await?.is_none() {
        return Err(Fail::broke("no loadout to delete"));
    }
    tx.commit().await?;
    Ok(Reply { status: StatusCode::NO_CONTENT, headers: Default::default(), body: Default::default() })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Liked {
    liked: bool,
    like_count: i32,
}

async fn like(ctx: Ctx, (): ()) -> Result<Json<Liked>, Fail> {
    let user = &ctx.me()?.id;
    let loadout = readable(&ctx, ctx.param("id"), Some(user)).await?;
    if loadout.moderated {
        return Err(Reply::code(
            409,
            "GAME_CONTENT_REMOVED_BY_MODERATOR",
            "A moderator removed this, so it cannot be changed or deleted",
        )
        .into());
    }
    let loadout = &loadout.summary.id;
    let args: [&dyn Arg; 2] = [user, loadout];
    let tx = ctx.db.begin().await?;
    let sql = r#"select "userId" from tf2_loadout_like where "userId" = $1 and "loadoutId" = $2"#;
    let had = tx.one("tf2LoadoutLike.one", sql, &args).await?.is_some();
    let step = if had {
        let sql = r#"delete from tf2_loadout_like where "userId" = $1 and "loadoutId" = $2 returning "userId""#;
        if tx.one("tf2LoadoutLike.delete", sql, &args).await?.is_none() {
            return Err(Fail::broke("the like was already gone"));
        }
        -1
    } else {
        let sql = r#"insert into tf2_loadout_like ("userId", "loadoutId") values ($1, $2)"#;
        tx.all("tf2LoadoutLike.create", sql, &args).await?;
        1
    };
    let sql = r#"update tf2_loadout set "likeCount" = "likeCount" + $2, "updatedAt" = $3 where id = $1
        returning "likeCount""#;
    let args: [&dyn Arg; 3] = [loadout, &step, &At::now()];
    let row = tx.one("tf2Loadout.liked", sql, &args).await?.ok_or_else(|| Fail::broke("no loadout to like"))?;
    let count: i32 = row.try_get(0)?;
    tx.commit().await?;
    Ok(Json(Liked { liked: !had, like_count: if had { count.max(0) } else { count } }))
}

