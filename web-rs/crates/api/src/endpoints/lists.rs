//! Lists: a custom feed of kind `list` and the people in it (`lib/lists/lists.server.ts`, `lists-on.server.ts`, and the
//! list's timeline in `lib/feeds/feeds.server.ts`).

use std::collections::HashMap;
use std::sync::Arc;

use http::{Method, StatusCode, header};
use serde::Serialize;
use tokio_postgres::Row;

use super::feeds;
use crate::db::{Arg, Sql};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At};
use crate::limit::{Limit, READ, WRITE};
use crate::people::{self, Person};
use crate::reply::{Json, Reply};
use crate::valid::{boolean, object, one_of, text, trimmed};
use crate::visible;

const MOST_LISTS: i64 = 20;
const MOST_MEMBERS: i64 = 500;
const MOST_PINNED: i64 = 5;

/// The budget of creating and changing a list.
const LISTS: Limit = Limit::new("lists", 30.0, 60_000);

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/lists", mine),
        endpoint(Method::POST, "/api/lists", create).limit(LISTS),
        endpoint(Method::GET, "/api/lists/$id", detail).for_whom(Who::Anybody),
        endpoint(Method::PATCH, "/api/lists/$id", update).limit(LISTS),
        endpoint(Method::DELETE, "/api/lists/$id", delete)
            .limit(Limit::new("mutation:lists/:id", WRITE.most, 60_000).by_member()),
        endpoint(Method::GET, "/api/lists/$id/feed", timeline).for_whom(Who::Anybody),
        endpoint(Method::POST, "/api/lists/$id/leave", leave).limit(WRITE),
        endpoint(Method::PUT, "/api/lists/$id/members", add).limit(Limit::new("lists-member", 60.0, 60_000)),
        endpoint(Method::DELETE, "/api/lists/$id/members", remove)
            .limit(Limit::new("mutation:lists/:id.members", WRITE.most, 60_000).by_member()),
        endpoint(Method::GET, "/api/lists/on", on).limit(READ),
    ]
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct View {
    id: String,
    name: String,
    bio: Option<String>,
    visibility: String,
    pinned: bool,
    member_count: i64,
    is_owner: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    contains_target: Option<bool>,
}

/// The columns `view` reads, of `custom_feed f`.
const VIEW: &str = r#"f.id, f.name, f.description, f.visibility::text, f.pinned,
    (select count(*) from custom_feed_member m where m."feedId" = f.id)"#;

fn view(row: &Row, is_owner: bool) -> Result<View, Fail> {
    Ok(View {
        id: row.try_get(0)?,
        name: row.try_get(1)?,
        bio: row.try_get(2)?,
        visibility: row.try_get(3)?,
        pinned: row.try_get(4)?,
        member_count: row.try_get(5)?,
        is_owner,
        contains_target: None,
    })
}

#[derive(Serialize)]
struct Mine {
    lists: Vec<View>,
}

async fn mine(ctx: Ctx, query: crate::endpoint::Query) -> Result<Json<Mine>, Fail> {
    let target = query.first("member").filter(|member| !member.is_empty()).map(str::to_owned);
    let mut sql = Sql::new("select ");
    sql.push(VIEW);
    match target {
        Some(target) => {
            let target = sql.arg(target);
            sql.push(&format!(
                r#", exists (select 1 from custom_feed_member t where t."feedId" = f.id and t."userId" = {target})"#
            ));
        }
        None => drop(sql.push(", null::bool")),
    }
    let me = sql.arg(ctx.me()?.id.clone());
    sql.push(&format!(
        r#" from custom_feed f where f."ownerId" = {me} and f.kind = 'list' order by f.pinned desc, f."createdAt" desc"#
    ));
    let rows = sql.all(&ctx.db, "customFeed.lists").await?;
    let lists = rows.iter().map(|row| Ok(View { contains_target: row.try_get(6)?, ..view(row, true)? }));
    Ok(Json(Mine { lists: lists.collect::<Result<_, Fail>>()? }))
}

struct New {
    name: String,
    bio: Option<String>,
    visibility: Option<&'static str>,
}

const VISIBILITIES: &[&str] = &["PRIVATE", "UNLISTED"];

impl Input for New {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        Ok(New {
            name: fields.must("name", trimmed(1..=50))?.to_owned(),
            bio: fields.maybe("bio", trimmed(0..=200))?.map(str::to_owned),
            visibility: fields.maybe("visibility", one_of(VISIBILITIES))?,
        })
    }
}

#[derive(Serialize)]
struct Made {
    list: View,
}

async fn create(ctx: Ctx, new: New) -> Result<Json<Made>, Fail> {
    let me = &ctx.me()?.id;
    let count = r#"select count(*) from custom_feed where "ownerId" = $1 and kind = 'list'"#;
    let row = ctx.db.one("customFeed.countLists", count, &[me]).await?;
    if row.map(|row| row.try_get::<_, i64>(0)).transpose()?.unwrap_or(0) >= MOST_LISTS {
        return Err(Reply::error(400, "LIST_LIMIT").into());
    }
    let (id, now) = (id::cuid(), At::now());
    let visibility = new.visibility.unwrap_or("PRIVATE");
    let insert = r#"insert into custom_feed (id, "ownerId", kind, name, description, visibility, tags, keywords, "updatedAt")
        values ($1, $2, 'list', $3, $4, $5::text::"ListVisibility", '{}', '{}', $6)"#;
    let args: [&dyn Arg; 6] = [&id, me, &new.name, &new.bio, &visibility, &now];
    ctx.db.all("customFeed.createList", insert, &args).await?;
    Ok(Json(Made {
        list: View {
            id,
            name: new.name,
            bio: new.bio,
            visibility: visibility.to_owned(),
            pinned: false,
            member_count: 0,
            is_owner: true,
            contains_target: None,
        },
    }))
}

struct Change {
    name: Option<String>,
    bio: Option<Option<String>>,
    visibility: Option<&'static str>,
    pinned: Option<bool>,
}

impl Input for Change {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        Ok(Change {
            name: fields.maybe("name", trimmed(1..=50))?.map(str::to_owned),
            bio: fields.nullable("bio", trimmed(0..=200))?.map(|bio| bio.map(str::to_owned)),
            visibility: fields.maybe("visibility", one_of(VISIBILITIES))?,
            pinned: fields.maybe("pinned", boolean)?,
        })
    }
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

const DONE: Json<Done> = Json(Done { ok: true });

async fn update(ctx: Ctx, change: Change) -> Result<Json<Done>, Fail> {
    let me = ctx.me()?.id.clone();
    let id = ctx.param("id").to_owned();
    if change.pinned == Some(true) {
        let count = r#"select count(*) from custom_feed
            where "ownerId" = $1 and kind = 'list' and pinned and id <> $2"#;
        let row = ctx.db.one("customFeed.countPinned", count, &[&me, &id]).await?;
        if row.map(|row| row.try_get::<_, i64>(0)).transpose()?.unwrap_or(0) >= MOST_PINNED {
            return Err(Reply::error(400, "PIN_LIMIT").into());
        }
    }
    let mut sql = Sql::new(r#"update custom_feed set "updatedAt" = "#);
    let now = sql.arg(At::now());
    sql.push(&now);
    if let Some(name) = change.name {
        let name = sql.arg(name);
        sql.push(&format!(", name = {name}"));
    }
    if let Some(visibility) = change.visibility {
        let visibility = sql.arg(visibility.to_owned());
        sql.push(&format!(r#", visibility = {visibility}::text::"ListVisibility""#));
    }
    if let Some(pinned) = change.pinned {
        let pinned = sql.arg(pinned);
        sql.push(&format!(", pinned = {pinned}"));
    }
    if let Some(bio) = change.bio {
        let bio = sql.arg(bio);
        sql.push(&format!(", description = {bio}"));
    }
    let (id, me) = (sql.arg(id), sql.arg(me));
    sql.push(&format!(r#" where id = {id} and "ownerId" = {me} and kind = 'list' returning id"#));
    if sql.all(&ctx.db, "customFeed.updateList").await?.is_empty() {
        return Err(Reply::error(404, "NOT_FOUND").into());
    }
    Ok(DONE)
}

async fn delete(ctx: Ctx, (): ()) -> Result<Json<Done>, Fail> {
    let sql = r#"delete from custom_feed where id = $1 and "ownerId" = $2 and kind = 'list' returning id"#;
    let args: [&dyn Arg; 2] = [&ctx.param("id"), &ctx.me()?.id];
    if ctx.db.all("customFeed.deleteList", sql, &args).await?.is_empty() {
        return Err(Reply::error(404, "NOT_FOUND").into());
    }
    Ok(DONE)
}

struct Member {
    user_id: String,
}

impl Input for Member {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Member { user_id: object(given.body)?.must("userId", text(1..=64))?.to_owned() })
    }
}

/// The lock a list's membership writes take, so that the leave, block and cap checks hold when the row is written.
async fn lock(tx: &crate::db::Tx, list: &str) -> Result<(), Fail> {
    let key = format!("list-members:{list}");
    tx.all("advisory.lock", "select pg_advisory_xact_lock(hashtext($1))::text", &[&key]).await?;
    Ok(())
}

async fn add(ctx: Ctx, member: Member) -> Result<Json<Done>, Fail> {
    let me = ctx.me()?.id.clone();
    let id = ctx.param("id").to_owned();
    let owned = r#"select 1 from custom_feed where id = $1 and "ownerId" = $2 and kind = 'list'"#;
    if ctx.db.one("customFeed.owned", owned, &[&id, &me]).await?.is_none() {
        return Err(Reply::error(404, "NOT_FOUND").into());
    }
    let tx = ctx.db.begin().await?;
    lock(&tx, &id).await?;
    let user = &member.user_id;
    let left = r#"select 1 from custom_feed_leave where "feedId" = $1 and "userId" = $2"#;
    let left = tx.one("listLeave.one", left, &[&id, user]).await?.is_some();
    let block = r#"select 1 from user_block where ("blockerId" = $1 and "blockedId" = $2)
        or ("blockerId" = $2 and "blockedId" = $1) limit 1"#;
    let block = tx.one("userBlock.between", block, &[&me, user]).await?.is_some();
    let account = r#"select "banReason", "bannedUntil", "deletionScheduledAt" from "user" where id = $1"#;
    let account = tx.one("user.addable", account, &[user]).await?;
    let addable = match &account {
        Some(row) => {
            let reason: Option<String> = row.try_get(0)?;
            let (banned, deletion): (Option<At>, Option<At>) = (row.try_get(1)?, row.try_get(2)?);
            reason.as_deref() != Some("account_deleted")
                && user != "deleted-user"
                && deletion.is_none()
                && banned.is_none_or(|until| until.0 <= At::now().0)
        }
        None => false,
    };
    if left || block || !addable {
        return Err(Reply::code(409, "LIST_MEMBER_REFUSED", "That person can't be added to this list").into());
    }
    let count = r#"select count(*) from custom_feed_member where "feedId" = $1"#;
    let row = tx.one("customFeedMember.count", count, &[&id]).await?;
    if row.map(|row| row.try_get::<_, i64>(0)).transpose()?.unwrap_or(0) >= MOST_MEMBERS {
        return Err(Reply::error(400, "MEMBER_LIMIT").into());
    }
    let insert = r#"insert into custom_feed_member ("feedId", "userId") values ($1, $2)
        on conflict ("feedId", "userId") do nothing"#;
    tx.all("customFeedMember.add", insert, &[&id, user]).await?;
    tx.commit().await?;
    Ok(DONE)
}

async fn remove(ctx: Ctx, member: Member) -> Result<Json<Done>, Fail> {
    let me = &ctx.me()?.id;
    let id = ctx.param("id");
    let list = r#"select kind::text, "ownerId" from custom_feed where id = $1"#;
    let row = ctx.db.one("customFeed.owner", list, &[&id]).await?;
    let owner = match row {
        Some(row) if row.try_get::<_, String>(0)? == "list" => row.try_get::<_, String>(1)?,
        _ => return Err(Reply::error(404, "NOT_FOUND").into()),
    };
    if &owner != me && &member.user_id != me {
        return Err(Reply::error(403, "FORBIDDEN").into());
    }
    let sql = r#"delete from custom_feed_member where "feedId" = $1 and "userId" = $2"#;
    ctx.db.all("customFeedMember.remove", sql, &[&id, &member.user_id]).await?;
    Ok(DONE)
}

/// What anyone but the owner may see of a list.
const SEEN_BY_OTHERS: &str = r#"(f."isPublic" or f.visibility::text in ('PUBLIC', 'UNLISTED'))"#;

async fn leave(ctx: Ctx, (): ()) -> Result<Json<Done>, Fail> {
    let me = &ctx.me()?.id;
    let id = ctx.param("id");
    let not_found = || Fail::from(Reply::code(404, "NOT_FOUND", "That doesn't exist (or was removed)"));
    let sql = format!("select 1 from custom_feed f where f.id = $1 and f.kind = 'list' and {SEEN_BY_OTHERS}");
    if ctx.db.one("customFeed.leavable", &sql, &[&id]).await?.is_none() {
        return Err(not_found());
    }
    let tx = ctx.db.begin().await?;
    lock(&tx, id).await?;
    let delete = r#"delete from custom_feed_member where "feedId" = $1 and "userId" = $2 returning "userId""#;
    if tx.all("customFeedMember.leave", delete, &[&id, me]).await?.is_empty() {
        let earlier = r#"select 1 from custom_feed_leave where "feedId" = $1 and "userId" = $2"#;
        if tx.one("listLeave.one", earlier, &[&id, me]).await?.is_none() {
            return Err(not_found());
        }
    } else {
        let insert = r#"insert into custom_feed_leave ("feedId", "userId") values ($1, $2)
            on conflict ("feedId", "userId") do nothing"#;
        tx.all("listLeave.add", insert, &[&id, me]).await?;
    }
    tx.commit().await?;
    Ok(DONE)
}

/// The list, when this viewer may see it: its owner, or anybody for one that is published or shared by link.
async fn visible_list(ctx: &Ctx, id: &str) -> Result<Option<View>, Fail> {
    let sql =
        format!(r#"select {VIEW}, f."ownerId", f."isPublic" from custom_feed f where f.id = $1 and f.kind = 'list'"#);
    let Some(row) = ctx.db.one("customFeed.list", &sql, &[&id]).await? else { return Ok(None) };
    let owner: String = row.try_get(6)?;
    let is_owner = ctx.member().is_some_and(|user| user.id == owner);
    let list = view(&row, is_owner)?;
    let readable = row.try_get::<_, bool>(7)? || list.visibility != "PRIVATE";
    Ok((is_owner || readable).then_some(list))
}

#[derive(Serialize)]
struct Detail {
    list: View,
    members: Vec<Person>,
}

async fn detail(ctx: Ctx, (): ()) -> Result<Json<Detail>, Fail> {
    let Some(list) = visible_list(&ctx, ctx.param("id")).await? else {
        return Err(Reply::error(404, "Not found").into());
    };
    let sql = format!(
        r#"select {} from {} join custom_feed_member m on m."userId" = u.id where m."feedId" = $1
            order by m."addedAt" desc, m."userId" limit 200"#,
        people::COLUMNS,
        people::FROM,
    );
    let rows = ctx.db.all("customFeedMember.list", &sql, &[&list.id]).await?;
    let members = rows.iter().map(|row| Person::read(&ctx.app, row, 0)).collect::<Result<_, _>>()?;
    Ok(Json(Detail { list, members }))
}

const TIMELINE: usize = 30;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Timeline {
    items: Vec<Entry>,
    next_cursor: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    id: String,
    created_at: At,
    author: Arc<Person>,
    content: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    locked: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    unlock_price: Option<i32>,
}

/// The posts of the list's members, newest first, for a viewer who may see the list.
async fn timeline(ctx: Ctx, query: crate::endpoint::Query) -> Result<Json<Timeline>, Fail> {
    let viewer = ctx.member().map(|user| user.id.clone());
    let viewer = viewer.as_deref();
    let id = ctx.param("id").to_owned();
    let empty = || Ok(Json(Timeline { items: Vec::new(), next_cursor: None }));
    if visible_list(&ctx, &id).await?.is_none() {
        return Err(Reply::error(404, "Not found").into());
    }

    let sql = r#"select coalesce(tags, '{}'), coalesce(keywords, '{}') from custom_feed where id = $1"#;
    let Some(row) = ctx.db.one("customFeed.source", sql, &[&id]).await? else { return empty() };
    let source = feeds::Source { id: id.clone(), tags: row.try_get(0)?, keywords: row.try_get(1)? };
    let (ids, next_cursor) = feeds::page(&ctx, &source, viewer, query.first("cursor"), TIMELINE).await?;
    if ids.is_empty() {
        return empty();
    }

    let mut sql =
        Sql::new(r#"select p.id, p."userId", p.content, p."contentWarning", p."createdAt", p."unlockPrice", "#);
    match viewer {
        Some(viewer) => {
            let viewer = sql.arg(viewer.to_owned());
            sql.push(&format!(
                r#"exists (select 1 from post_unlock x where x."rmheetId" = p.id and x."userId" = {viewer})"#
            ));
        }
        None => drop(sql.push("false")),
    }
    let wanted = sql.arg(ids.clone());
    sql.push(&format!(" from rmheet p where p.id = any({wanted})"));
    let mut rows = sql.all(&ctx.db, "rmheet.list").await?;
    // In the page's order.
    rows.sort_by_key(|row| row.try_get::<_, String>(0).ok().and_then(|id| ids.iter().position(|one| one == &id)));
    let authors: Vec<String> = rows.iter().map(|row| row.try_get(1)).collect::<Result<_, _>>()?;
    let people: HashMap<String, Arc<Person>> = people::fresh(&ctx.app, &authors).await?;
    let mut items = Vec::with_capacity(rows.len());
    for (row, author_id) in rows.iter().zip(&authors) {
        let price: Option<i32> = row.try_get(5)?;
        let is_locked =
            price.is_some_and(|price| price > 0) && viewer != Some(author_id.as_str()) && !row.try_get::<_, bool>(6)?;
        let content = if is_locked {
            String::new()
        } else {
            // A list row cannot be revealed: a content warning's reason stands in for the text.
            let warning: Option<String> = row.try_get(3)?;
            match warning.as_deref().map(js::trim).filter(|reason| !reason.is_empty()) {
                Some(reason) => format!("Content warning: {reason}"),
                None => row.try_get::<_, Option<String>>(2)?.unwrap_or_default(),
            }
        };
        let author = people.get(author_id).cloned();
        items.push(Entry {
            id: row.try_get(0)?,
            created_at: row.try_get(4)?,
            author: author.ok_or_else(|| Fail::broke("a post's author is not there"))?,
            content,
            locked: is_locked.then_some(true),
            unlock_price: is_locked.then_some(price.unwrap_or(0)),
        });
    }
    Ok(Json(Timeline { items, next_cursor }))
}

const ON_PAGE: usize = 50;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct On {
    lists: Vec<OnRow>,
    next_cursor: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OnRow {
    id: String,
    name: String,
    owner: Owner,
    added_at: At,
}

#[derive(Serialize)]
struct Owner {
    name: Option<String>,
    handle: Option<String>,
}

struct Page(Option<String>);

impl Input for Page {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Page(given.query.text("cursor", 0..=100)?.map(str::to_owned)))
    }
}

/// The public and unlisted lists that include the reader, newest addition first.
async fn on(ctx: Ctx, Page(cursor): Page) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    // `<time>|<feed>`; what is no such thing is no cursor, a time Rust cannot read is Node's.
    let cursor = match cursor.as_deref().and_then(|c| c.split_once('|')) {
        Some((at, id)) if !at.is_empty() && !id.is_empty() => Some((At::parse(at).ok_or(Fail::Node)?, id.to_owned())),
        _ => None,
    };
    let blocked = visible::blocked(&ctx.app, Some(me)).await?;
    let mut sql = Sql::new(
        r#"select f.id, f.name, m."addedAt", u.id, coalesce(up."displayName", u.name), u.handle
        from custom_feed_member m join custom_feed f on f.id = m."feedId"
        left join "user" u on u.id = f."ownerId" left join user_profile up on up."userId" = u.id
        where m."userId" = "#,
    );
    let me = sql.arg(me.clone());
    sql.push(&format!("{me} and f.kind = 'list' and {SEEN_BY_OTHERS}"));
    if !blocked.is_empty() {
        let blocked = sql.arg(blocked);
        sql.push(&format!(r#" and not f."ownerId" = any({blocked})"#));
    }
    if let Some((at, id)) = cursor {
        let (at, id) = (sql.arg(at), sql.arg(id));
        sql.push(&format!(r#" and (m."addedAt" < {at} or (m."addedAt" = {at} and m."feedId" < {id}))"#));
    }
    sql.push(&format!(r#" order by m."addedAt" desc, m."feedId" desc limit {}"#, ON_PAGE + 1));
    let mut rows = sql.all(&ctx.db, "customFeedMember.on").await?;
    let more = rows.len() > ON_PAGE;
    rows.truncate(ON_PAGE);
    let lists = rows.iter().map(|row| {
        Ok(OnRow {
            id: row.try_get(0)?,
            name: row.try_get(1)?,
            added_at: row.try_get(2)?,
            owner: Owner { name: row.try_get(4)?, handle: row.try_get(5)? },
        })
    });
    let lists = lists.collect::<Result<Vec<_>, Fail>>()?;
    let next_cursor = lists.last().filter(|_| more).map(|last| format!("{}|{}", last.added_at, last.id));
    let reply = Reply::json(&On { lists, next_cursor })?;
    Ok(reply.header(header::CACHE_CONTROL, "private, no-store").status(StatusCode::OK))
}
