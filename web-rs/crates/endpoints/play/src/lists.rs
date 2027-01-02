//! Lists (`lib/lists/lists.server.ts`, `lists-on.server.ts`): a member's own groups of accounts, each read as a
//! timeline. A private list is its owner's alone; only the others can be seen, or left, by anybody else.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use http::{Method, header};
use serde::Serialize;

use crate::App;
use crate::db::{Arg, Sql};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Query, Who, endpoint};
use crate::fail::Fail;
use crate::id::cuid;
use crate::js::{self, At};
use crate::limit::{Limit, READ, WRITE};
use crate::people::{self, Person};
use crate::reply::{Json, Reply};
use crate::valid::{self, object};
use crate::visible;

pub fn endpoints() -> Vec<Endpoint> {
    let lists = || Limit::new("lists", 30.0, 60_000);
    vec![
        endpoint(Method::GET, "/api/lists", mine),
        endpoint(Method::POST, "/api/lists", create).limit(lists()),
        endpoint(Method::GET, "/api/lists/on", on).limit(READ),
        endpoint(Method::GET, "/api/lists/$id", detail).for_whom(Who::Anybody),
        endpoint(Method::PATCH, "/api/lists/$id", update).limit(lists()),
        endpoint(Method::DELETE, "/api/lists/$id", delete)
            .limit(Limit::new("mutation:lists/:id", 30.0, 60_000).by_member()),
        endpoint(Method::GET, "/api/lists/$id/feed", feed).for_whom(Who::Anybody),
        endpoint(Method::POST, "/api/lists/$id/leave", leave).limit(WRITE),
        endpoint(Method::PUT, "/api/lists/$id/members", add).limit(Limit::new("lists-member", 60.0, 60_000)),
        endpoint(Method::DELETE, "/api/lists/$id/members", remove)
            .limit(Limit::new("mutation:lists/:id.members", 30.0, 60_000).by_member()),
    ]
}

const MOST_LISTS: i64 = 20;
const MOST_MEMBERS: i64 = 500;
const MOST_PINNED: i64 = 5;
const SHOWN_MEMBERS: i64 = 200;
const ON_PAGE: usize = 50;
const TIMELINE_PAGE: usize = 30;
const VISIBILITIES: [&str; 2] = ["PRIVATE", "UNLISTED"];
/// `SEEN_BY_OTHERS`, of `custom_feed f`.
const SEEN_BY_OTHERS: &str = r#"(f."isPublic" or f.visibility::text in ('PUBLIC', 'UNLISTED'))"#;

/// `ListError`, which Node answers with its own text.
fn refused(status: u16, error: &str) -> Fail {
    Reply::error(status, error).into()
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

#[derive(Serialize)]
struct Mine {
    lists: Vec<View>,
}

async fn mine(ctx: Ctx, query: Query) -> Result<Json<Mine>, Fail> {
    let me = &ctx.me()?.id;
    let target = query.first("member").filter(|target| !target.is_empty()).map(str::to_owned);
    let sql = r#"select f.id, f.name, f.description, f.visibility::text, f.pinned,
            (select count(*) from custom_feed_member m where m."feedId" = f.id),
            exists (select 1 from custom_feed_member m where m."feedId" = f.id and m."userId" = $2)
        from custom_feed f where f."ownerId" = $1 and f.kind = 'list' order by f.pinned desc, f."createdAt" desc"#;
    let args: [&dyn Arg; 2] = [me, &target];
    let rows = ctx.db.all("customFeed.lists", sql, &args).await?;
    let lists = rows
        .iter()
        .map(|row| {
            Ok(View {
                id: row.try_get(0)?,
                name: row.try_get(1)?,
                bio: row.try_get(2)?,
                visibility: row.try_get(3)?,
                pinned: row.try_get(4)?,
                member_count: row.try_get(5)?,
                is_owner: true,
                contains_target: target.is_some().then(|| row.try_get(6)).transpose()?,
            })
        })
        .collect::<Result<_, Fail>>()?;
    Ok(Json(Mine { lists }))
}

struct New {
    name: String,
    bio: Option<String>,
    visibility: Option<&'static str>,
}

impl Input for New {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        Ok(New {
            name: fields.must("name", valid::trimmed(1..=50))?.to_owned(),
            bio: fields.maybe("bio", valid::trimmed(0..=200))?.map(str::to_owned),
            visibility: fields.maybe("visibility", valid::one_of(&VISIBILITIES))?,
        })
    }
}

#[derive(Serialize)]
struct Created {
    list: View,
}

async fn create(ctx: Ctx, new: New) -> Result<Json<Created>, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"select count(*) from custom_feed where "ownerId" = $1 and kind = 'list'"#;
    let count: i64 = match ctx.db.one("customFeed.countLists", sql, &[me]).await? {
        Some(row) => row.try_get(0)?,
        None => 0,
    };
    if count >= MOST_LISTS {
        return Err(refused(400, "LIST_LIMIT"));
    }
    let sql = r#"insert into custom_feed (id, "ownerId", kind, name, description, visibility, tags, keywords, "updatedAt")
        values ($1, $2, 'list', $3, $4, $5::text::"ListVisibility", '{}', '{}', $6)
        returning id, name, description, visibility::text, pinned"#;
    let visibility = new.visibility.unwrap_or("PRIVATE");
    let (id, now) = (cuid(), At::now());
    let args: [&dyn Arg; 6] = [&id, me, &new.name, &new.bio, &visibility, &now];
    let Some(row) = ctx.db.one("customFeed.createList", sql, &args).await? else {
        return Err(Fail::broke("the list was not made"));
    };
    Ok(Json(Created {
        list: View {
            id: row.try_get(0)?,
            name: row.try_get(1)?,
            bio: row.try_get(2)?,
            visibility: row.try_get(3)?,
            pinned: row.try_get(4)?,
            member_count: 0,
            is_owner: true,
            contains_target: None,
        },
    }))
}

/// A list, if the viewer may see it: its view and nothing of its members.
async fn visible_list(app: &App, id: &str, viewer: Option<&str>) -> Result<Option<View>, Fail> {
    let sql = r#"select f.id, f.name, f.description, f.visibility::text, f.pinned,
            (select count(*) from custom_feed_member m where m."feedId" = f.id), f."ownerId", f.kind, f."isPublic"
        from custom_feed f where f.id = $1"#;
    let Some(row) = app.db.one("customFeed.detail", sql, &[&id]).await? else { return Ok(None) };
    let (owner, kind, is_public): (String, String, bool) = (row.try_get(6)?, row.try_get(7)?, row.try_get(8)?);
    let visibility: String = row.try_get(3)?;
    let is_owner = viewer == Some(owner.as_str());
    if kind != "list" || !is_owner && !(is_public || visibility != "PRIVATE") {
        return Ok(None);
    }
    Ok(Some(View {
        id: row.try_get(0)?,
        name: row.try_get(1)?,
        bio: row.try_get(2)?,
        visibility,
        pinned: row.try_get(4)?,
        member_count: row.try_get(5)?,
        is_owner,
        contains_target: None,
    }))
}

#[derive(Serialize)]
struct Detail {
    list: View,
    members: Vec<Person>,
}

async fn detail(ctx: Ctx, (): ()) -> Result<Json<Detail>, Fail> {
    let viewer = ctx.member().map(|user| user.id.as_str());
    let Some(list) = visible_list(&ctx, ctx.param("id"), viewer).await? else { return Err(refused(404, "Not found")) };
    let sql = format!(
        r#"select {} from custom_feed_member fm join "user" u on u.id = fm."userId"
            left join user_profile up on up."userId" = u.id
            where fm."feedId" = $1 order by fm."addedAt" desc, fm."feedId", fm."userId" limit $2"#,
        people::COLUMNS
    );
    let args: [&dyn Arg; 2] = [&list.id, &SHOWN_MEMBERS];
    let rows = ctx.db.all("customFeedMember.shown", &sql, &args).await?;
    let members = rows.iter().map(|row| Person::read(&ctx, row, 0)).collect::<Result<_, _>>()?;
    Ok(Json(Detail { list, members }))
}

struct Changes {
    name: Option<String>,
    /// The inner None clears it.
    bio: Option<Option<String>>,
    visibility: Option<&'static str>,
    pinned: Option<bool>,
}

impl Input for Changes {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        Ok(Changes {
            name: fields.maybe("name", valid::trimmed(1..=50))?.map(str::to_owned),
            bio: fields.nullable("bio", valid::trimmed(0..=200))?.map(|bio| bio.map(str::to_owned)),
            visibility: fields.maybe("visibility", valid::one_of(&VISIBILITIES))?,
            pinned: fields.maybe("pinned", valid::boolean)?,
        })
    }
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

const DONE: Json<Done> = Json(Done { ok: true });

async fn update(ctx: Ctx, changes: Changes) -> Result<Json<Done>, Fail> {
    let (me, id) = (&ctx.me()?.id, ctx.param("id"));
    if changes.pinned == Some(true) {
        let sql = r#"select count(*) from custom_feed
            where "ownerId" = $1 and kind = 'list' and pinned and id <> $2"#;
        let args: [&dyn Arg; 2] = [me, &id];
        let count: i64 = match ctx.db.one("customFeed.countPinned", sql, &args).await? {
            Some(row) => row.try_get(0)?,
            None => 0,
        };
        if count >= MOST_PINNED {
            return Err(refused(400, "PIN_LIMIT"));
        }
    }
    let mut sql = Sql::default();
    let mut set = Vec::new();
    if let Some(name) = changes.name {
        set.push(format!("name = {}", sql.arg(name)));
    }
    if let Some(visibility) = changes.visibility {
        set.push(format!(r#"visibility = {}::text::"ListVisibility""#, sql.arg(visibility.to_owned())));
    }
    if let Some(pinned) = changes.pinned {
        set.push(format!("pinned = {}", sql.arg(pinned)));
    }
    if let Some(bio) = changes.bio {
        set.push(format!("description = {}", sql.arg(bio)));
    }
    // With nothing to change, Node only counts the rows.
    let is_empty = set.is_empty();
    if !is_empty {
        set.push(format!(r#""updatedAt" = {}"#, sql.arg(At::now())));
        sql.push(&format!("update custom_feed set {}", set.join(", ")));
    } else {
        sql.push("select 1 from custom_feed");
    }
    let (id, me) = (sql.arg(id.to_owned()), sql.arg(me.clone()));
    sql.push(&format!(r#" where id = {id} and "ownerId" = {me} and kind = 'list'"#));
    if !is_empty {
        sql.push(" returning 1");
    }
    if sql.all(&ctx.db, "customFeed.updateList").await?.is_empty() {
        return Err(refused(404, "NOT_FOUND"));
    }
    Ok(DONE)
}

async fn delete(ctx: Ctx, (): ()) -> Result<Json<Done>, Fail> {
    let sql = r#"delete from custom_feed where id = $1 and "ownerId" = $2 and kind = 'list' returning id"#;
    let args: [&dyn Arg; 2] = [&ctx.param("id"), &ctx.me()?.id];
    if ctx.db.all("customFeed.deleteList", sql, &args).await?.is_empty() {
        return Err(refused(404, "NOT_FOUND"));
    }
    Ok(DONE)
}

struct OnAsked {
    cursor: Option<String>,
}

impl Input for OnAsked {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(OnAsked { cursor: given.query.text("cursor", 0..=100)?.map(str::to_owned) })
    }
}

#[derive(Serialize)]
struct Owner {
    name: Option<String>,
    handle: Option<String>,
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
#[serde(rename_all = "camelCase")]
struct OnPage {
    lists: Vec<OnRow>,
    next_cursor: Option<String>,
}

async fn on(ctx: Ctx, asked: OnAsked) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    // `parseCursor`. A date that Rust cannot read may be one that JavaScript can.
    let cursor = match asked.cursor.as_deref().and_then(|cursor| cursor.split_once('|')) {
        Some((at, feed)) if !at.is_empty() && !feed.is_empty() => {
            Some((At::parse(at).ok_or(Fail::Node)?, feed.to_owned()))
        }
        _ => None,
    };
    let blocked = visible::blocked(&ctx, Some(me)).await?;
    let mut sql = Sql::new(
        r#"select f.id, f.name, m."addedAt", coalesce(up."displayName", u.name), u.handle
            from custom_feed_member m join custom_feed f on f.id = m."feedId"
            left join "user" u on u.id = f."ownerId" left join user_profile up on up."userId" = u.id"#,
    );
    let me = sql.arg(me.clone());
    sql.push(&format!(r#" where m."userId" = {me} and f.kind = 'list' and {SEEN_BY_OTHERS}"#));
    if !blocked.is_empty() {
        let blocked = sql.arg(blocked);
        sql.push(&format!(r#" and not f."ownerId" = any({blocked})"#));
    }
    if let Some((at, feed)) = cursor {
        let (at, feed) = (sql.arg(at), sql.arg(feed));
        sql.push(&format!(r#" and (m."addedAt" < {at} or (m."addedAt" = {at} and m."feedId" < {feed}))"#));
    }
    sql.push(&format!(r#" order by m."addedAt" desc, m."feedId" desc limit {}"#, ON_PAGE + 1));
    let rows = sql.all(&ctx.db, "customFeedMember.on").await?;
    let lists = rows
        .iter()
        .take(ON_PAGE)
        .map(|row| {
            Ok(OnRow {
                id: row.try_get(0)?,
                name: row.try_get(1)?,
                owner: Owner { name: row.try_get(3)?, handle: row.try_get(4)? },
                added_at: row.try_get(2)?,
            })
        })
        .collect::<Result<Vec<_>, Fail>>()?;
    let next_cursor =
        lists.last().filter(|_| rows.len() > ON_PAGE).map(|last| format!("{}|{}", last.added_at, last.id));
    Ok(Reply::json(&OnPage { lists, next_cursor })?.header(header::CACHE_CONTROL, "private, no-store"))
}

/// `listMembersLockKey`, taken as `lockKey` takes it: every write of a list's members holds it.
async fn lock_members(tx: &crate::db::Tx, list: &str) -> Result<(), Fail> {
    let key = format!("list-members:{list}");
    tx.all("list.lockMembers", "select pg_advisory_xact_lock(hashtext($1))", &[&key]).await?;
    Ok(())
}

async fn leave(ctx: Ctx, (): ()) -> Result<Json<Done>, Fail> {
    let (me, id) = (&ctx.me()?.id, ctx.param("id"));
    let not_found = || Fail::from(Reply::code(404, "NOT_FOUND", "That doesn't exist (or was removed)"));
    let sql = format!(r#"select f.id from custom_feed f where f.id = $1 and f.kind = 'list' and {SEEN_BY_OTHERS}"#);
    if ctx.db.one("customFeed.leavable", &sql, &[&id]).await?.is_none() {
        return Err(not_found());
    }
    let tx = ctx.db.begin().await?;
    lock_members(&tx, id).await?;
    let args: [&dyn Arg; 2] = [&id, me];
    let sql = r#"delete from custom_feed_member where "feedId" = $1 and "userId" = $2 returning "userId""#;
    if tx.all("customFeedMember.leave", sql, &args).await?.is_empty() {
        let sql = r#"select 1 from custom_feed_leave where "feedId" = $1 and "userId" = $2"#;
        if tx.one("listLeave.earlier", sql, &args).await?.is_none() {
            return Err(not_found());
        }
    } else {
        let sql = r#"insert into custom_feed_leave ("feedId", "userId") values ($1, $2)
            on conflict ("feedId", "userId") do nothing"#;
        tx.all("listLeave.keep", sql, &args).await?;
    }
    tx.commit().await?;
    Ok(DONE)
}

struct Member {
    user_id: String,
}

impl Input for Member {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Member { user_id: object(given.body)?.must("userId", valid::text(1..=64))?.to_owned() })
    }
}

async fn add(ctx: Ctx, member: Member) -> Result<Json<Done>, Fail> {
    let (me, id, user) = (&ctx.me()?.id, ctx.param("id"), &member.user_id);
    let sql = r#"select id from custom_feed where id = $1 and "ownerId" = $2 and kind = 'list'"#;
    let args: [&dyn Arg; 2] = [&id, me];
    if ctx.db.one("customFeed.own", sql, &args).await?.is_none() {
        return Err(refused(404, "NOT_FOUND"));
    }
    let tx = ctx.db.begin().await?;
    lock_members(&tx, id).await?;
    let pair: [&dyn Arg; 2] = [&id, user];
    let sql = r#"select 1 from custom_feed_leave where "feedId" = $1 and "userId" = $2"#;
    let left = tx.one("listLeave.earlier", sql, &pair).await?.is_some();
    let sql = r#"select id from user_block
        where ("blockerId" = $1 and "blockedId" = $2) or ("blockerId" = $2 and "blockedId" = $1) limit 1"#;
    let both: [&dyn Arg; 2] = [me, user];
    let blocked = tx.one("userBlock.between", sql, &both).await?.is_some();
    // `unaddableAccount`: erased, with a deletion scheduled, or banned now.
    let sql = r#"select "banReason" = 'account_deleted' or id = 'deleted-user' or "deletionScheduledAt" is not null
            or "bannedUntil" > $2
        from "user" where id = $1"#;
    let now = At::now();
    let at: [&dyn Arg; 2] = [user, &now];
    let unaddable = match tx.one("user.addable", sql, &at).await? {
        Some(row) => row.try_get::<_, Option<bool>>(0)? == Some(true),
        None => true,
    };
    if left || blocked || unaddable {
        return Err(Reply::code(409, "LIST_MEMBER_REFUSED", "That person can't be added to this list").into());
    }
    let sql = r#"select count(*) from custom_feed_member where "feedId" = $1"#;
    let count: i64 = match tx.one("customFeedMember.count", sql, &[&id]).await? {
        Some(row) => row.try_get(0)?,
        None => 0,
    };
    if count >= MOST_MEMBERS {
        return Err(refused(400, "MEMBER_LIMIT"));
    }
    let sql = r#"insert into custom_feed_member ("feedId", "userId") values ($1, $2)
        on conflict ("feedId", "userId") do nothing"#;
    tx.all("customFeedMember.add", sql, &pair).await?;
    tx.commit().await?;
    Ok(DONE)
}

async fn remove(ctx: Ctx, member: Member) -> Result<Json<Done>, Fail> {
    let (me, id, user) = (&ctx.me()?.id, ctx.param("id"), &member.user_id);
    let sql = r#"select kind, "ownerId" from custom_feed where id = $1"#;
    let Some(list) = ctx.db.one("customFeed.owner", sql, &[&id]).await? else {
        return Err(refused(404, "NOT_FOUND"));
    };
    if list.try_get::<_, &str>(0)? != "list" {
        return Err(refused(404, "NOT_FOUND"));
    }
    if list.try_get::<_, &str>(1)? != me && user != me {
        return Err(refused(403, "FORBIDDEN"));
    }
    let sql = r#"delete from custom_feed_member where "feedId" = $1 and "userId" = $2"#;
    let args: [&dyn Arg; 2] = [&id, user];
    ctx.db.all("customFeedMember.remove", sql, &args).await?;
    Ok(DONE)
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

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Timeline {
    items: Vec<Entry>,
    next_cursor: Option<String>,
}

/// `listTimeline` over `readFeedPage`, of which a list uses only the people.
async fn feed(ctx: Ctx, query: Query) -> Result<Json<Timeline>, Fail> {
    let viewer = ctx.member().map(|user| user.id.as_str());
    let Some(list) = visible_list(&ctx, ctx.param("id"), viewer).await? else { return Err(refused(404, "Not found")) };
    let nothing = || Ok(Json(Timeline { items: Vec::new(), next_cursor: None }));
    // Tags and words are a custom feed's. Nothing gives a list any, and Rust does not read them.
    let sql = r#"select coalesce(cardinality(tags), 0) + coalesce(cardinality(keywords), 0) from custom_feed
        where id = $1"#;
    match ctx.db.one("customFeed.source", sql, &[&list.id]).await? {
        Some(row) if row.try_get::<_, i32>(0)? == 0 => {}
        Some(_) => return Err(Fail::Node),
        None => return nothing(),
    }
    // `(cursor ?? '').split('|')`, of which the first two parts count.
    let mut parts = query.first("cursor").unwrap_or_default().split('|');
    let cursor = match (parts.next(), parts.next()) {
        (Some(at), Some(id)) if !at.is_empty() && !id.is_empty() => {
            Some((At::parse(at).ok_or(Fail::Node)?, id.to_owned()))
        }
        _ => None,
    };
    let sql = r#"select "userId" from custom_feed_member where "feedId" = $1"#;
    let mut members = visible::ids(&ctx, "customFeedMember.ids", sql, &list.id).await?;
    let hidden: HashSet<String> = visible::hidden(&ctx, viewer).await.into_iter().collect();
    members.retain(|member| !hidden.contains(member));
    if members.is_empty() {
        return nothing();
    }
    let mut sql = Sql::new(
        r#"select p.id, p."createdAt" from rmheet p where p."threadRootId" is null and p."communityId" is null"#,
    );
    let members = sql.arg(members);
    sql.push(&format!(r#" and p."userId" = any({members})"#));
    visible::posts(&ctx, &mut sql, "p", viewer, true).await?;
    if let Some((at, id)) = cursor {
        let (at, id) = (sql.arg(at), sql.arg(id));
        sql.push(&format!(r#" and (p."createdAt" < {at} or (p."createdAt" = {at} and p.id < {id}))"#));
    }
    sql.push(&format!(r#" order by p."createdAt" desc, p.id desc limit {}"#, TIMELINE_PAGE + 1));
    let mut hits = sql
        .all(&ctx.db, "rmheet.listTimeline")
        .await?
        .iter()
        .map(|row| Ok((row.try_get(0)?, row.try_get(1)?)))
        .collect::<Result<Vec<(String, At)>, Fail>>()?;
    hits.sort_by(|(a, at), (b, bt)| bt.cmp(at).then_with(|| b.cmp(a)));
    let has_more = hits.len() > TIMELINE_PAGE;
    hits.truncate(TIMELINE_PAGE);
    let Some((last_id, last_at)) = hits.last() else { return nothing() };
    let next_cursor = has_more.then(|| format!("{last_at}|{last_id}"));

    let ids: Vec<String> = hits.iter().map(|(id, _)| id.clone()).collect();
    let sql = r#"select p.id, p."userId", p.content, p."contentWarning", p."createdAt", p."unlockPrice",
            exists (select 1 from post_unlock n where n."rmheetId" = p.id and n."userId" = $2)
        from rmheet p where p.id = any($1)"#;
    let reader = viewer.map(str::to_owned);
    let args: [&dyn Arg; 2] = [&ids, &reader];
    let rows = ctx.db.all("rmheet.listEntries", sql, &args).await?;
    let mut posts = HashMap::new();
    let mut authors = Vec::new();
    for row in &rows {
        authors.push(row.try_get::<_, String>(1)?);
        posts.insert(row.try_get::<_, String>(0)?, row);
    }
    let people = people::fresh(&ctx, &authors).await?;
    let mut items = Vec::with_capacity(ids.len());
    for id in &ids {
        let Some(row) = posts.get(id) else { continue };
        let author_id: &str = row.try_get(1)?;
        let Some(author) = people.get(author_id) else { return Err(Fail::broke("a post's author is not there")) };
        let price: Option<i32> = row.try_get(5)?;
        // `isLocked`.
        let locked = price.is_some_and(|price| price > 0) && viewer != Some(author_id) && !row.try_get::<_, bool>(6)?;
        let content = if locked {
            String::new()
        } else {
            // `previewTextFor`: a reason stands in for the text.
            let warning: Option<&str> = row.try_get(3)?;
            match warning.map(js::trim).filter(|warning| !warning.is_empty()) {
                Some(warning) => format!("Content warning: {warning}"),
                None => row.try_get(2)?,
            }
        };
        items.push(Entry {
            id: id.clone(),
            created_at: row.try_get(4)?,
            author: author.clone(),
            content,
            locked: locked.then_some(true),
            unlock_price: locked.then(|| price.unwrap_or(0)),
        });
    }
    Ok(Json(Timeline { items, next_cursor }))
}
