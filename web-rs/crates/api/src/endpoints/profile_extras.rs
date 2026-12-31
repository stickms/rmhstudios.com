//! What stands around a profile: who follows whom, the showcase, the status, the guestbook and the first checklist
//! (`lib/profile/api/`, `lib/social/follow-list-privacy.server.ts`, `lib/guestbook/`, `lib/onboarding.server.ts`).

use std::collections::{HashMap, HashSet};

use http::{Method, StatusCode, header};
use serde::Serialize;

use super::profile::{Module, Status, module, modules, status};
use crate::db::{Arg, Sql};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Query, Who, endpoint};
use crate::fail::Fail;
use crate::id::cuid;
use crate::js::{self, At, DAY, Json as Any};
use crate::limit::{Limit, READ, WRITE};
use crate::people::{self, Person};
use crate::posts::{self, Card};
use crate::reply::{Json, Reply};
use crate::valid::{self, object};
use crate::visible;

pub fn endpoints() -> Vec<Endpoint> {
    let status_limit = || Limit::new("profile-status", 20.0, 60_000);
    vec![
        endpoint(Method::GET, "/api/profile/$id/followers", followers).for_whom(Who::Anybody),
        endpoint(Method::GET, "/api/profile/$id/following", following).for_whom(Who::Anybody),
        endpoint(Method::GET, "/api/profile/$id/likes", likes).for_whom(Who::Anybody),
        endpoint(Method::GET, "/api/profile/me", me),
        endpoint(Method::GET, "/api/profile/layout", layout),
        endpoint(Method::PUT, "/api/profile/layout", set_layout).limit(Limit::new("profile-layout", 20.0, 60_000)),
        endpoint(Method::PUT, "/api/profile/status", set_status).limit(status_limit()),
        endpoint(Method::DELETE, "/api/profile/status", clear_status).limit(status_limit()),
        endpoint(Method::GET, "/api/profile/$id/guestbook", guestbook).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::PATCH, "/api/profile/$id/guestbook", set_guestbook).limit(WRITE),
        endpoint(Method::PATCH, "/api/profile/$id/guestbook/$entryId", hide_entry).limit(WRITE),
        endpoint(Method::DELETE, "/api/profile/$id/guestbook/$entryId", delete_entry).limit(WRITE),
        endpoint(Method::DELETE, "/api/profile/$id/membership", leave_membership),
        endpoint(Method::GET, "/api/onboarding", onboarding),
    ]
}

const GUESTBOOK_PAGE: usize = 20;
const GUESTBOOK_MODES: [&str; 3] = ["off", "following", "everyone"];
const MOST_MODULES: usize = 12;
const ONBOARDING_REWARD: i64 = 100;
const FOLLOW_TARGET: i64 = 3;

#[derive(Serialize)]
struct Done {
    ok: bool,
}

/// `findUnique({ where: { handle } })`, and the text itself when nobody has it as their handle.
async fn by_handle_or_id(ctx: &Ctx) -> Result<String, Fail> {
    let asked = ctx.param("id");
    let found = ctx.db.one("user.byHandle", r#"select id from "user" where handle = $1"#, &[&asked]).await?;
    Ok(match found {
        Some(row) => row.try_get(0)?,
        None => asked.to_owned(),
    })
}

async fn follows(ctx: &Ctx, follower: &str, following: &str) -> Result<bool, Fail> {
    let sql = r#"select 1 from follow where "followerId" = $1 and "followingId" = $2"#;
    let args: [&dyn Arg; 2] = [&follower, &following];
    Ok(ctx.db.one("follow.one", sql, &args).await?.is_some())
}

async fn blocked_either_way(ctx: &Ctx, a: &str, b: &str) -> Result<bool, Fail> {
    let sql = r#"select 1 from user_block
        where ("blockerId" = $1 and "blockedId" = $2) or ("blockerId" = $2 and "blockedId" = $1) limit 1"#;
    let args: [&dyn Arg; 2] = [&a, &b];
    Ok(ctx.db.one("userBlock.either", sql, &args).await?.is_some())
}

/// `canSeeFollowLists`. A setting that is none of the three shows the lists to nobody else.
async fn may_see_lists(ctx: &Ctx, viewer: Option<&str>, owner: &str) -> Result<bool, Fail> {
    if viewer == Some(owner) {
        return Ok(true);
    }
    let sql = r#"select "followListVisibility" from user_profile where "userId" = $1"#;
    let visibility: Option<String> = match ctx.db.one("userProfile.followLists", sql, &[&owner]).await? {
        Some(row) => row.try_get(0)?,
        None => None,
    };
    let visibility = visibility.as_deref().unwrap_or("everyone");
    if visibility == "everyone" {
        return Ok(true);
    }
    let Some(viewer) = viewer else { return Ok(false) };
    let row = ctx.db.one("user.isAdmin", r#"select "isAdmin" from "user" where id = $1"#, &[&viewer]).await?;
    if row.map(|row| row.try_get::<_, bool>(0)).transpose()? == Some(true) {
        return Ok(true);
    }
    Ok(visibility == "mutuals" && follows(ctx, viewer, owner).await? && follows(ctx, owner, viewer).await?)
}

#[derive(Serialize)]
struct Private {
    error: &'static str,
    code: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Listed {
    #[serde(flatten)]
    person: Person,
    is_following: bool,
    is_own_profile: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Users {
    users: Vec<Listed>,
    next_cursor: Option<String>,
    has_more: bool,
}

async fn followers(ctx: Ctx, query: Query) -> Result<Reply, Fail> {
    follow_list(ctx, query, "followingId", "followerId").await
}

async fn following(ctx: Ctx, query: Query) -> Result<Reply, Fail> {
    follow_list(ctx, query, "followerId", "followingId").await
}

/// The edges where `own` is the profile's member, shown by who is at `other`.
async fn follow_list(ctx: Ctx, query: Query, own: &str, other: &str) -> Result<Reply, Fail> {
    // `parseFollowCursor`: a time, and after a `_` the id that breaks ties. A date that Rust cannot read may be one
    // that JavaScript can.
    let cursor = match query.first("cursor").filter(|cursor| !cursor.is_empty()) {
        Some(cursor) => {
            let (at, id) = cursor.split_once('_').unwrap_or((cursor, ""));
            let at = if at.is_empty() { None } else { Some(At::parse(at).ok_or(Fail::Node)?) };
            at.map(|at| (at, Some(id.to_owned()).filter(|id| !id.is_empty())))
        }
        None => None,
    };
    let limit = js::page_size(query.first("limit"), 20, 50);
    let id = by_handle_or_id(&ctx).await?;
    let viewer = ctx.member().map(|user| user.id.clone());
    if !may_see_lists(&ctx, viewer.as_deref(), &id).await? {
        // Its code is the list's own (`LIST_PRIVATE`) and none of `lib/errors/codes.ts`.
        let refusal = Private { error: "This list is private", code: "LIST_PRIVATE" };
        return Ok(Reply::json(&refusal)?.status(StatusCode::FORBIDDEN));
    }
    let mut sql = Sql::new("select f.\"createdAt\", f.id, ");
    sql.push(people::COLUMNS);
    sql.push(&format!(
        r#" from follow f join "user" u on u.id = f."{other}" left join user_profile up on up."userId" = u.id"#
    ));
    let member = sql.arg(id);
    sql.push(&format!(r#" where f."{own}" = {member}"#));
    if let Some((at, tie)) = cursor {
        let at = sql.arg(at);
        match tie {
            Some(tie) => {
                let tie = sql.arg(tie);
                sql.push(&format!(r#" and (f."createdAt" < {at} or (f."createdAt" = {at} and f.id < {tie}))"#));
            }
            None => drop(sql.push(&format!(r#" and f."createdAt" < {at}"#))),
        }
    }
    let most = sql.arg(limit);
    sql.push(&format!(r#" order by f."createdAt" desc, f.id desc limit {most}"#));
    let rows = sql.all(&ctx.db, "follow.list").await?;
    let people = rows.iter().map(|row| Person::read(&ctx, row, 2)).collect::<Result<Vec<_>, _>>()?;
    let ids: Vec<&str> = people.iter().map(|person| person.id.as_str()).collect();
    // `filterBlocked`, and whom of the rest the viewer follows. The cursor comes from the whole page.
    let (mut hidden, mut followed) = (HashSet::new(), HashSet::new());
    if let Some(viewer) = viewer.as_ref().filter(|_| !ids.is_empty()) {
        let sql = r#"select case when "blockerId" = $1 then "blockedId" else "blockerId" end from user_block
            where ("blockerId" = $1 and "blockedId" = any($2)) or ("blockerId" = any($2) and "blockedId" = $1)"#;
        let args: [&dyn Arg; 2] = [viewer, &ids];
        for row in ctx.db.all("userBlock.among", sql, &args).await? {
            hidden.insert(row.try_get::<_, String>(0)?);
        }
        let sql = r#"select "followingId" from follow where "followerId" = $1 and "followingId" = any($2)"#;
        for row in ctx.db.all("follow.viewerAmong", sql, &args).await? {
            followed.insert(row.try_get::<_, String>(0)?);
        }
    }
    let has_more = rows.len() as i64 == limit;
    let next_cursor = match rows.last().filter(|_| has_more) {
        Some(last) => Some(format!("{}_{}", last.try_get::<_, At>(0)?, last.try_get::<_, &str>(1)?)),
        None => None,
    };
    let users = people
        .into_iter()
        .filter(|person| !hidden.contains(&person.id))
        .map(|person| Listed {
            is_following: followed.contains(&person.id),
            is_own_profile: viewer.as_ref() == Some(&person.id),
            person,
        })
        .collect();
    Reply::json(&Users { users, next_cursor, has_more })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Likes {
    items: Vec<Card>,
    next_cursor: Option<At>,
    has_more: bool,
}

/// What somebody liked, newest like first, if they show it: each post as the viewer may see it now.
async fn likes(ctx: Ctx, query: Query) -> Result<Json<Likes>, Fail> {
    // `new Date(cursor)`: one that Rust cannot read may be one that JavaScript can.
    let cursor = match query.first("cursor").filter(|cursor| !cursor.is_empty()) {
        Some(cursor) => Some(At::parse(cursor).ok_or(Fail::Node)?),
        None => None,
    };
    let limit = js::page_size(query.first("limit"), 20, 50);
    let member = by_handle_or_id(&ctx).await?;
    let viewer = ctx.member().map(|user| user.id.as_str());
    let nothing = || Ok(Json(Likes { items: Vec::new(), next_cursor: None, has_more: false }));
    // Blocks apply to the whole profile.
    if viewer.is_some_and(|viewer| viewer != member) && visible::blocked(&ctx, viewer).await?.contains(&member) {
        return nothing();
    }
    if viewer != Some(member.as_str()) {
        let sql = r#"select "showLikes" from user_profile where "userId" = $1"#;
        let shows = ctx.db.one("userProfile.showLikes", sql, &[&member]).await?;
        if shows.map(|row| row.try_get::<_, bool>(0)).transpose()? != Some(true) {
            return nothing();
        }
    }
    // The whole of what makes a post visible is in the query, so that no page is short of rows that are there.
    let mut sql =
        Sql::new(r#"select l."rmheetId", l."createdAt" from rmheet_like l join rmheet p on p.id = l."rmheetId""#);
    let of = sql.arg(member);
    sql.push(&format!(r#" where l."userId" = {of}"#));
    visible::posts(&ctx, &mut sql, "p", viewer, false).await?;
    if let Some(cursor) = cursor {
        let cursor = sql.arg(cursor);
        sql.push(&format!(r#" and l."createdAt" < {cursor}"#));
    }
    let most = sql.arg(limit);
    sql.push(&format!(r#" order by l."createdAt" desc, l.id limit {most}"#));
    let liked = sql
        .all(&ctx.db, "rmheetLike.ofMember")
        .await?
        .iter()
        .map(|row| Ok((row.try_get(0)?, row.try_get(1)?)))
        .collect::<Result<Vec<(String, At)>, Fail>>()?;
    let ids: Vec<String> = liked.iter().map(|(id, _)| id.clone()).collect();
    let found = posts::rows(&ctx, "rmheet.liked", viewer, async |sql| {
        let ids = sql.arg(ids);
        sql.push(&format!(" and p.id = any({ids})"));
        Ok(())
    })
    .await?;
    let mut found: HashMap<String, _> = found.into_iter().map(|post| (post.id.clone(), post)).collect();
    // Posts past their time are hidden as they are read (`isExpired`).
    let now = At::now();
    let (live, times): (Vec<_>, Vec<At>) = liked
        .iter()
        .filter_map(|(id, at)| Some((found.remove(id)?, *at)))
        .filter(|(post, _)| post.expires_at.is_none_or(|end| end > now))
        .unzip();
    let mut items = posts::cards(&ctx, &live, viewer).await?;
    for (item, at) in items.iter_mut().zip(times) {
        item.created_at = at;
    }
    let has_more = liked.len() as i64 == limit;
    let next_cursor = liked.last().filter(|_| has_more).map(|(_, at)| *at);
    Ok(Json(Likes { items, next_cursor, has_more }))
}

#[derive(Serialize)]
struct Me {
    name: Option<String>,
    image: String,
    handle: Option<String>,
}

async fn me(ctx: Ctx, (): ()) -> Result<Json<Me>, Fail> {
    let sql = r#"select coalesce(up."displayName", u.name), coalesce(up."customImage", u.image), u.handle
        from "user" u left join user_profile up on up."userId" = u.id where u.id = $1"#;
    let Some(row) = ctx.db.one("user.myDisplay", sql, &[&ctx.me()?.id]).await? else {
        return Err(Reply::code(404, "MESSAGE_USER_NOT_FOUND", "User not found").into());
    };
    let image: Option<String> = row.try_get(1)?;
    Ok(Json(Me {
        name: row.try_get(0)?,
        image: image
            .filter(|image| !image.is_empty())
            .unwrap_or_else(|| "/images/social/default_avatar.png".to_owned()),
        handle: row.try_get(2)?,
    }))
}

#[derive(Serialize)]
struct Layout {
    modules: Vec<Module>,
}

async fn layout(ctx: Ctx, (): ()) -> Result<Json<Layout>, Fail> {
    let sql = r#"select modules from profile_layout where "userId" = $1"#;
    let stored: Option<Any> = match ctx.db.one("profileLayout.own", sql, &[&ctx.me()?.id]).await? {
        Some(row) => Some(row.try_get(0)?),
        None => None,
    };
    Ok(Json(Layout { modules: modules(stored.as_ref()) }))
}

/// `layoutSchema`: every entry has to be what its kind should be.
struct NewLayout(Vec<Module>);

impl Input for NewLayout {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let modules = object(given.body)?.must("modules", valid::array(0..=MOST_MODULES, module))?;
        Ok(NewLayout(modules))
    }
}

async fn set_layout(ctx: Ctx, NewLayout(new): NewLayout) -> Result<Json<Layout>, Fail> {
    let entry = |module: &Module| {
        let kind = ("kind".to_owned(), Any::String(module.kind.clone()));
        Any::Object(vec![kind, ("config".to_owned(), module.config.clone())])
    };
    let stored = Any::Array(new.iter().map(entry).collect());
    let sql = r#"insert into profile_layout ("userId", modules, "updatedAt") values ($1, $2, $3)
        on conflict ("userId") do update set modules = excluded.modules, "updatedAt" = excluded."updatedAt""#;
    let now = At::now();
    let args: [&dyn Arg; 3] = [&ctx.me()?.id, &stored, &now];
    ctx.db.all("profileLayout.set", sql, &args).await?;
    Ok(Json(Layout { modules: new }))
}

struct NewStatus {
    emoji: Option<String>,
    text: Option<String>,
    /// How long, in the site's words.
    expires_in: Option<&'static str>,
    auto: bool,
}

impl Input for NewStatus {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        // `?.trim() || null`, after the length has been checked.
        let kept = |text: &str| Some(js::trim(text).to_owned()).filter(|text| !text.is_empty());
        Ok(NewStatus {
            emoji: fields.nullable("emoji", valid::text(0..=16))?.flatten().and_then(kept),
            text: fields.nullable("text", valid::text(0..=80))?.flatten().and_then(kept),
            expires_in: fields.nullable("expiresIn", valid::one_of(&["30m", "1h", "today"]))?.flatten(),
            auto: fields.maybe("auto", valid::boolean)?.unwrap_or(false),
        })
    }
}

#[derive(Serialize)]
struct Now {
    status: Option<Status>,
    #[serde(skip_serializing_if = "Option::is_none")]
    auto: Option<bool>,
}

async fn set_status(ctx: Ctx, new: NewStatus) -> Result<Json<Now>, Fail> {
    let now = At::now();
    // `statusExpiresAt`. Nothing to say needs no time.
    let cleared = new.emoji.is_none() && new.text.is_none();
    let expires = new.expires_in.filter(|_| !cleared).map(|time| match time {
        "30m" => now.plus(30 * 60_000),
        "1h" => now.plus(60 * 60_000),
        _ => At(now.0.div_euclid(DAY) * DAY + DAY - 1),
    });
    let sql = r#"insert into user_profile (id, "userId", "statusEmoji", "statusText", "statusExpires", "statusAuto",
            "updatedAt")
        values ($1, $2, $3, $4, $5, $6, $7)
        on conflict ("userId") do update set "statusEmoji" = excluded."statusEmoji",
            "statusText" = excluded."statusText", "statusExpires" = excluded."statusExpires",
            "statusAuto" = excluded."statusAuto", "updatedAt" = excluded."updatedAt""#;
    let id = cuid();
    let args: [&dyn Arg; 7] = [&id, &ctx.me()?.id, &new.emoji, &new.text, &expires, &new.auto, &now];
    ctx.db.all("userProfile.setStatus", sql, &args).await?;
    Ok(Json(Now { status: status(new.emoji, new.text, expires, now), auto: Some(new.auto) }))
}

async fn clear_status(ctx: Ctx, (): ()) -> Result<Json<Now>, Fail> {
    let sql = r#"update user_profile set "statusEmoji" = null, "statusText" = null, "statusExpires" = null,
        "statusAuto" = false, "updatedAt" = $2 where "userId" = $1"#;
    let now = At::now();
    let args: [&dyn Arg; 2] = [&ctx.me()?.id, &now];
    ctx.db.all("userProfile.clearStatus", sql, &args).await?;
    Ok(Json(Now { status: None, auto: None }))
}

struct Page(Option<String>);

impl Input for Page {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Page(given.query.text("cursor", 0..=64)?.filter(|cursor| !cursor.is_empty()).map(str::to_owned)))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    id: String,
    body: String,
    created_at: At,
    author: Person,
    hidden: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Guestbook {
    mode: String,
    is_owner: bool,
    can_sign: bool,
    entries: Vec<Entry>,
    next_cursor: Option<String>,
}

async fn guestbook(ctx: Ctx, Page(cursor): Page) -> Result<Reply, Fail> {
    let owner = ctx.param("id").to_owned();
    let viewer = ctx.member().map(|user| user.id.clone());
    if ctx.db.one("user.exists", r#"select 1 from "user" where id = $1"#, &[&owner]).await?.is_none() {
        return Err(Reply::error(404, "Not found").into());
    }
    let is_owner = viewer.as_ref() == Some(&owner);
    let sql = r#"select "guestbookMode" from user_profile where "userId" = $1"#;
    let stored: Option<String> = match ctx.db.one("userProfile.guestbookMode", sql, &[&owner]).await? {
        Some(row) => row.try_get(0)?,
        None => None,
    };
    let mode = stored.filter(|mode| GUESTBOOK_MODES.contains(&mode.as_str())).unwrap_or_else(|| "off".to_owned());
    let answer = |book: &Guestbook| Ok(Reply::json(book)?.header(header::CACHE_CONTROL, "private, no-store"));
    let blocked = match viewer.as_ref().filter(|_| !is_owner) {
        // A closed guestbook shows nothing to visitors.
        _ if mode == "off" && !is_owner => true,
        Some(viewer) => blocked_either_way(&ctx, &owner, viewer).await?,
        None => false,
    };
    if blocked {
        return answer(&Guestbook { mode, is_owner, can_sign: false, entries: Vec::new(), next_cursor: None });
    }
    let muted = visible::hidden(&ctx, viewer.as_deref()).await;
    let mut sql = Sql::new("select g.id, g.body, g.\"createdAt\", g.\"hiddenAt\" is not null, ");
    sql.push(people::COLUMNS);
    sql.push(
        r#" from guestbook_entry g join "user" u on u.id = g."authorId"
            left join user_profile up on up."userId" = u.id"#,
    );
    let of = sql.arg(owner.clone());
    sql.push(&format!(r#" where g."ownerId" = {of}"#));
    if !is_owner {
        sql.push(r#" and g."hiddenAt" is null"#);
    }
    if !muted.is_empty() {
        let muted = sql.arg(muted);
        sql.push(&format!(r#" and not g."authorId" = any({muted})"#));
    }
    if let Some(cursor) = &cursor {
        let cursor = sql.arg(cursor.clone());
        sql.push(&format!(
            r#" and (g."createdAt", g.id) <= (select c."createdAt", c.id from guestbook_entry c where c.id = {cursor})"#
        ));
    }
    sql.push(&format!(r#" order by g."createdAt" desc, g.id desc limit {}"#, GUESTBOOK_PAGE + 1));
    if cursor.is_some() {
        sql.push(" offset 1");
    }
    let rows = sql.all(&ctx.db, "guestbookEntry.page").await?;
    // `maySign`. The block has been asked above.
    let can_sign = match viewer.as_ref().filter(|_| !is_owner && mode != "off") {
        Some(viewer) => mode == "everyone" || follows(&ctx, &owner, viewer).await?,
        None => false,
    };
    let entries = rows
        .iter()
        .take(GUESTBOOK_PAGE)
        .map(|row| {
            Ok(Entry {
                id: row.try_get(0)?,
                body: row.try_get(1)?,
                created_at: row.try_get(2)?,
                hidden: row.try_get(3)?,
                author: Person::read(&ctx, row, 4)?,
            })
        })
        .collect::<Result<Vec<_>, Fail>>()?;
    let next_cursor = entries.last().filter(|_| rows.len() > GUESTBOOK_PAGE).map(|entry| entry.id.clone());
    answer(&Guestbook { mode, is_owner, can_sign, entries, next_cursor })
}

struct Mode(&'static str);

impl Input for Mode {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let mode = object(given.body)?.must("mode", valid::one_of(&["off", "following", "everyone"]))?;
        Ok(Mode(mode))
    }
}

#[derive(Serialize)]
struct SetMode {
    mode: &'static str,
}

/// Only the owner's own.
fn own(ctx: &Ctx) -> Result<&str, Fail> {
    let me = &ctx.me()?.id;
    if ctx.param("id") != me {
        return Err(Reply::error(403, "Forbidden").into());
    }
    Ok(me)
}

async fn set_guestbook(ctx: Ctx, Mode(mode): Mode) -> Result<Json<SetMode>, Fail> {
    let me = own(&ctx)?;
    let sql = r#"insert into user_profile (id, "userId", "guestbookMode", "updatedAt") values ($1, $2, $3, $4)
        on conflict ("userId") do update set "guestbookMode" = excluded."guestbookMode",
            "updatedAt" = excluded."updatedAt""#;
    let (id, now) = (cuid(), At::now());
    let args: [&dyn Arg; 4] = [&id, &me, &mode, &now];
    ctx.db.all("userProfile.setGuestbookMode", sql, &args).await?;
    Ok(Json(SetMode { mode }))
}

struct Hidden(bool);

impl Input for Hidden {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Hidden(object(given.body)?.must("hidden", valid::boolean)?))
    }
}

async fn hide_entry(ctx: Ctx, Hidden(hidden): Hidden) -> Result<Json<Done>, Fail> {
    let me = own(&ctx)?;
    let sql = r#"update guestbook_entry set "hiddenAt" = $3 where id = $1 and "ownerId" = $2 returning id"#;
    let at = hidden.then(At::now);
    let args: [&dyn Arg; 3] = [&ctx.param("entryId"), &me, &at];
    if ctx.db.all("guestbookEntry.hide", sql, &args).await?.is_empty() {
        return Err(Reply::error(404, "Not found").into());
    }
    Ok(Json(Done { ok: true }))
}

async fn delete_entry(ctx: Ctx, (): ()) -> Result<Json<Done>, Fail> {
    let sql = r#"delete from guestbook_entry where id = $1 and "authorId" = $2 returning id"#;
    let args: [&dyn Arg; 2] = [&ctx.param("entryId"), &ctx.me()?.id];
    if ctx.db.all("guestbookEntry.delete", sql, &args).await?.is_empty() {
        return Err(Reply::error(404, "Not found").into());
    }
    Ok(Json(Done { ok: true }))
}

#[derive(Serialize)]
struct Left {
    success: bool,
}

/// No refund: the row that gave access goes.
async fn leave_membership(ctx: Ctx, (): ()) -> Result<Json<Left>, Fail> {
    let asked = ctx.param("id");
    let sql = r#"select id from "user" where handle = $1"#;
    let mut creator = ctx.db.one("user.byHandle", sql, &[&asked]).await?;
    if creator.is_none() {
        creator = ctx.db.one("user.byId", r#"select id from "user" where id = $1"#, &[&asked]).await?;
    }
    let Some(creator) = creator else { return Err(Reply::error(404, "Creator not found").into()) };
    let creator: String = creator.try_get(0)?;
    let sql = r#"delete from creator_membership where "creatorId" = $1 and "supporterId" = $2"#;
    let args: [&dyn Arg; 2] = [&creator, &ctx.me()?.id];
    ctx.db.all("creatorMembership.leave", sql, &args).await?;
    Ok(Json(Left { success: true }))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Steps {
    posted: bool,
    follows: i64,
    follow_target: i64,
    checked_in: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Checklist {
    claimed: bool,
    account_created_at: At,
    steps: Steps,
    reward: i64,
}

/// `getOnboardingStatus`. Claiming the reward pays and notifies, so it is Node's.
async fn onboarding(ctx: Ctx, (): ()) -> Result<Json<Checklist>, Fail> {
    let sql = r#"select u."createdAt",
            (select p."onboardingRewardedAt" is not null from user_profile p where p."userId" = u.id),
            exists (select 1 from rmheet r where r."userId" = u.id and r."deletedAt" is null),
            (select count(*) from follow f where f."followerId" = u.id),
            (select s."totalDays" from streak s where s."userId" = u.id and s.kind = 'daily')
        from "user" u where u.id = $1"#;
    let Some(row) = ctx.db.one("user.onboarding", sql, &[&ctx.me()?.id]).await? else {
        return Err(Reply::error(404, "Not found").into());
    };
    Ok(Json(Checklist {
        claimed: row.try_get::<_, Option<bool>>(1)? == Some(true),
        account_created_at: row.try_get(0)?,
        steps: Steps {
            posted: row.try_get(2)?,
            follows: row.try_get::<_, i64>(3)?.min(FOLLOW_TARGET),
            follow_target: FOLLOW_TARGET,
            checked_in: row.try_get::<_, Option<i32>>(4)?.unwrap_or(0) > 0,
        },
        reward: ONBOARDING_REWARD,
    }))
}
