//! Webrings (`lib/profile/webrings.server.ts`): rings of members, and the hop from one profile to the next.

use std::collections::{HashMap, HashSet};

use http::{HeaderMap, Method, StatusCode, header};
use serde::Serialize;
use unicode_normalization::UnicodeNormalization;

use crate::App;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At};
use crate::limit::{Limit, READ, WRITE};
use crate::people::{self, Person};
use crate::profile_modules;
use crate::reply::Reply;
use crate::valid;

const CREATE: Limit = Limit::new("webring-create", 5.0, 3_600_000);
const MEMBERSHIP: Limit = Limit::new("webring-membership", 20.0, 60_000);

const MOST_OWNED: i64 = 3;
const MOST_JOINED: i64 = 6;
const MOST_MEMBERS: i64 = 500;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/webrings", list).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::POST, "/api/webrings", create).limit(CREATE),
        endpoint(Method::GET, "/api/webrings/$slug", detail).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::DELETE, "/api/webrings/$slug", close).limit(WRITE),
        endpoint(Method::GET, "/api/webrings/$slug/hop", hop).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::DELETE, "/api/webrings/$slug/membership", leave).limit(MEMBERSHIP),
    ]
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
    slug: String,
    name: String,
    description: Option<String>,
    member_count: i32,
}

impl Summary {
    /// Of `slug, name, description, "memberCount"`, from the column `from` on.
    fn read(row: &tokio_postgres::Row, from: usize) -> Result<Summary, Fail> {
        Ok(Summary {
            slug: row.try_get(from)?,
            name: row.try_get(from + 1)?,
            description: row.try_get(from + 2)?,
            member_count: row.try_get(from + 3)?,
        })
    }
}

fn private<T: Serialize>(value: &T) -> Result<Reply, Fail> {
    Ok(Reply::json(value)?.header(header::CACHE_CONTROL, "private, no-store"))
}

#[derive(Serialize)]
struct Success {
    success: bool,
}

fn success() -> Result<Reply, Fail> {
    Reply::json(&Success { success: true })
}

async fn list(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let popular = r#"select slug, name, description, "memberCount" from webring
        where "removedAt" is null and "memberCount" > 0 order by "memberCount" desc, "createdAt" desc, id limit 30"#;
    let mine = r#"select r.slug, r.name, r.description, r."memberCount" from webring_member m
        join webring r on r.id = m."ringId" where m."userId" = $1 and r."removedAt" is null
        order by m."joinedAt", m."ringId" limit 6"#;
    let viewer = ctx.member().map(|member| member.id.as_str());
    let (popular, mine) = tokio::try_join!(ctx.db.all("webring.popular", popular, &[]), async {
        match viewer {
            Some(viewer) => ctx.db.all("webringMember.mine", mine, &[&viewer]).await,
            None => Ok(Vec::new()),
        }
    })?;

    #[derive(Serialize)]
    struct Rings {
        popular: Vec<Summary>,
        mine: Vec<Summary>,
    }
    let read =
        |rows: Vec<tokio_postgres::Row>| rows.iter().map(|row| Summary::read(row, 0)).collect::<Result<Vec<_>, _>>();
    private(&Rings { popular: read(popular)?, mine: read(mine)? })
}

/// `ringSlugSchema`.
fn is_slug(slug: &str) -> bool {
    (1..=64).contains(&slug.len()) && slug.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

struct Ring {
    id: String,
    summary: Summary,
    owner: String,
    removed: bool,
}

async fn ring(app: &App, slug: &str) -> Result<Option<Ring>, Fail> {
    let sql = r#"select slug, name, description, "memberCount", id, "ownerId", "removedAt" is not null
        from webring where slug = $1"#;
    let Some(row) = app.db.one("webring.bySlug", sql, &[&slug]).await? else { return Ok(None) };
    Ok(Some(Ring {
        summary: Summary::read(&row, 0)?,
        id: row.try_get(4)?,
        owner: row.try_get(5)?,
        removed: row.try_get(6)?,
    }))
}

/// The members in the order of the ring: by when they joined, then by id.
async fn members(app: &App, ring: &str) -> Result<Vec<(String, At)>, Fail> {
    let sql = r#"select "userId", "joinedAt" from webring_member where "ringId" = $1
        order by "joinedAt", "userId" limit $2"#;
    let rows = app.db.all("webringMember.of", sql, &[&ring, &MOST_MEMBERS]).await?;
    let mut members =
        rows.iter().map(|row| Ok((row.try_get(0)?, row.try_get(1)?))).collect::<Result<Vec<(String, At)>, Fail>>()?;
    // As `ringOrder` sorts them, by the ids' own letters and not the database's order of them.
    members.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
    Ok(members)
}

/// Whom the viewer has blocked or been blocked by.
async fn blocked_either_way(app: &App, viewer: Option<&str>) -> Result<HashSet<String>, Fail> {
    let Some(viewer) = viewer else { return Ok(HashSet::new()) };
    let sql = r#"select case when "blockerId" = $1 then "blockedId" else "blockerId" end from user_block
        where "blockerId" = $1 or "blockedId" = $1 order by id limit 2000"#;
    let rows = app.db.all("userBlock.either", sql, &[&viewer]).await?;
    rows.iter().map(|row| Ok(row.try_get(0)?)).collect()
}

/// Of these accounts those that may be in a ring at all (`liveAccount`): not deleted, not on its way there, not banned.
async fn live(app: &App, ids: &[String]) -> Result<Vec<String>, Fail> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let sql = r#"select id from "user" where id = any($1) and "deletionScheduledAt" is null
        and ("banReason" is null or "banReason" <> 'account_deleted')
        and ("bannedUntil" is null or "bannedUntil" < $2)"#;
    let rows = app.db.all("user.live", sql, &[&ids, &At::now()]).await?;
    rows.iter().map(|row| Ok(row.try_get(0)?)).collect()
}

async fn detail(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let slug = ctx.param("slug");
    let viewer = ctx.member().map(|member| member.id.as_str());
    let found = if is_slug(slug) { ring(&ctx, slug).await?.filter(|ring| !ring.removed) } else { None };
    let Some(ring) = found else { return Ok(Reply::error(404, "Not found")) };
    let (rows, blocked) = tokio::try_join!(members(&ctx, &ring.id), blocked_either_way(&ctx, viewer))?;
    let candidates: Vec<String> = rows.iter().map(|(id, _)| id).filter(|id| !blocked.contains(*id)).cloned().collect();
    let shown = live(&ctx, &candidates).await?;
    let people = people::fresh(&ctx, &shown).await?;

    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Member<'a> {
        #[serde(flatten)]
        person: &'a Person,
        joined_at: At,
    }
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Detail<'a> {
        #[serde(flatten)]
        summary: &'a Summary,
        id: &'a str,
        is_owner: bool,
        is_member: bool,
        members: Vec<Member<'a>>,
    }
    let members = rows
        .iter()
        .filter_map(|(id, joined)| Some(Member { person: people.get(id)?.as_ref(), joined_at: *joined }))
        .collect();
    private(&Detail {
        summary: &ring.summary,
        id: &ring.id,
        is_owner: viewer == Some(ring.owner.as_str()),
        is_member: viewer.is_some_and(|viewer| rows.iter().any(|(id, _)| id == viewer)),
        members,
    })
}

/// `createRingSchema`.
struct NewRing {
    name: String,
    description: Option<String>,
}

impl Input for NewRing {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let body = valid::object(given.body)?;
        Ok(NewRing {
            name: body.must("name", valid::trimmed(3..=60))?.to_owned(),
            description: body.maybe("description", valid::trimmed(0..=280))?.map(str::to_owned),
        })
    }
}

/// `ringSlugBase`: lowercase ascii words joined by `-`.
fn slug_base(name: &str) -> String {
    let mut slug = String::new();
    let plain: String = name.nfkd().filter(|c| !('\u{300}'..='\u{36f}').contains(c)).collect();
    for c in plain.to_lowercase().chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            slug.push(c);
        } else if !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug = js::head(slug.trim_matches('-'), 48);
    if slug.is_empty() { "ring".to_owned() } else { slug.to_owned() }
}

async fn free_slug(app: &App, name: &str) -> Result<String, Fail> {
    let base = slug_base(name);
    for attempt in 0..5 {
        let slug = if attempt == 0 { base.clone() } else { format!("{base}-{}", id::hex::<2>()) };
        if app.db.one("webring.taken", "select 1 from webring where slug = $1", &[&slug]).await?.is_none() {
            return Ok(slug);
        }
    }
    Ok(format!("{base}-{}", id::hex::<4>()))
}

async fn create(ctx: Ctx, new: NewRing) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"select (select count(*) from webring where "ownerId" = $1 and "removedAt" is null),
        (select count(*) from webring_member where "userId" = $1)"#;
    let row = ctx.db.one("webring.counts", sql, &[me]).await?.ok_or_else(|| Fail::broke("nothing was counted"))?;
    let (owned, joined): (i64, i64) = (row.try_get(0)?, row.try_get(1)?);
    if owned >= MOST_OWNED {
        return Ok(Reply::error(409, "You can run up to 3 webrings."));
    }
    if joined >= MOST_JOINED {
        return Ok(Reply::error(409, "You can be in up to 6 webrings."));
    }
    let slug = free_slug(&ctx, &new.name).await?;
    let description = new.description.filter(|said| !said.is_empty());
    let ring = id::cuid();
    let tx = ctx.db.begin().await?;
    let sql =
        r#"insert into webring (id, slug, name, description, "ownerId", "memberCount") values ($1,$2,$3,$4,$5,1)"#;
    tx.all("webring.create", sql, &[&ring, &slug, &new.name, &description, me]).await?;
    let sql = r#"insert into webring_member ("ringId", "userId") values ($1, $2)"#;
    tx.all("webringMember.create", sql, &[&ring, me]).await?;
    tx.commit().await?;
    profile_modules::set(&ctx, me, "webrings", true).await?;

    #[derive(Serialize)]
    struct Made {
        ring: Summary,
    }
    let made = Made { ring: Summary { slug, name: new.name, description, member_count: 1 } };
    Ok(Reply::json(&made)?.status(StatusCode::CREATED))
}

#[allow(dead_code)] // Node answers this one for now (docs/port-left).
async fn join(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let found = ring(&ctx, ctx.param("slug")).await?.filter(|ring| !ring.removed);
    let Some(ring) = found else { return Ok(Reply::error(404, "Ring not found.")) };
    let tx = ctx.db.begin().await?;
    let sql = r#"select 1 from webring_member where "ringId" = $1 and "userId" = $2"#;
    if tx.one("webringMember.one", sql, &[&ring.id, me]).await?.is_some() {
        tx.commit().await?;
        return success();
    }
    let sql = r#"select (select count(*) from webring_member where "userId" = $2),
        (select count(*) from webring_member where "ringId" = $1)"#;
    let counts = tx.one("webringMember.counts", sql, &[&ring.id, me]).await?;
    let counts = counts.ok_or_else(|| Fail::broke("nothing was counted"))?;
    let (mine, size): (i64, i64) = (counts.try_get(0)?, counts.try_get(1)?);
    if mine >= MOST_JOINED {
        return Ok(Reply::error(409, "You can be in up to 6 webrings."));
    }
    if size >= MOST_MEMBERS {
        return Ok(Reply::error(409, "This ring is full."));
    }
    let sql = r#"insert into webring_member ("ringId", "userId") values ($1, $2)"#;
    tx.all("webringMember.create", sql, &[&ring.id, me]).await?;
    let sql = r#"update webring set "memberCount" = "memberCount" + 1 where id = $1"#;
    tx.all("webring.joined", sql, &[&ring.id]).await?;
    tx.commit().await?;
    profile_modules::set(&ctx, me, "webrings", true).await?;
    success()
}

async fn leave(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let Some(ring) = ring(&ctx, ctx.param("slug")).await? else { return success() };
    let tx = ctx.db.begin().await?;
    let sql = r#"delete from webring_member where "ringId" = $1 and "userId" = $2 returning 1"#;
    if !tx.all("webringMember.delete", sql, &[&ring.id, me]).await?.is_empty() {
        let sql = r#"update webring set "memberCount" = "memberCount" - 1 where id = $1"#;
        tx.all("webring.left", sql, &[&ring.id]).await?;
    }
    tx.commit().await?;
    let sql = r#"select 1 from webring_member m join webring r on r.id = m."ringId"
        where m."userId" = $1 and r."removedAt" is null limit 1"#;
    if ctx.db.one("webringMember.left", sql, &[me]).await?.is_none() {
        profile_modules::set(&ctx, me, "webrings", false).await?;
    }
    success()
}

async fn close(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let found = ring(&ctx, ctx.param("slug")).await?.filter(|ring| ring.owner == *me);
    let Some(ring) = found else { return Ok(Reply::error(404, "Not found")) };
    ctx.db.all("webring.delete", "delete from webring where id = $1", &[&ring.id]).await?;
    success()
}

/// `hopQuery`.
struct Leaving(String);

impl Input for Leaving {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Leaving(given.query.text("from", 1..=64)?.ok_or(Invalid::Query)?.to_owned()))
    }
}

/// Where a random hop from `from` lands: the handle or id of another member the viewer may be sent to.
async fn random_member(app: &App, slug: &str, from: &str, viewer: Option<&str>) -> Result<Option<String>, Fail> {
    let Some(ring) = ring(app, slug).await?.filter(|ring| !ring.removed) else { return Ok(None) };
    let (rows, blocked) = tokio::try_join!(members(app, &ring.id), blocked_either_way(app, viewer))?;
    let others: Vec<String> =
        rows.iter().map(|(id, _)| id).filter(|id| !blocked.contains(*id) && *id != from).cloned().collect();
    let shown: HashSet<String> = live(app, &others).await?.into_iter().collect();
    let pool: Vec<&String> = others.iter().filter(|id| shown.contains(*id)).collect();
    if pool.is_empty() {
        return Ok(None);
    }
    let dice = u32::from_str_radix(&id::hex::<4>(), 16).map_err(Fail::broke)?;
    let target = pool[dice as usize % pool.len()];
    let sql = r#"select id, handle from "user" where id = $1"#;
    let handles: HashMap<String, Option<String>> = app
        .db
        .all("user.handle", sql, &[target])
        .await?
        .iter()
        .map(|row| Ok((row.try_get(0)?, row.try_get(1)?)))
        .collect::<Result<_, Fail>>()?;
    Ok(handles.into_iter().next().map(|(id, handle)| handle.unwrap_or(id)))
}

async fn hop(ctx: Ctx, Leaving(from): Leaving) -> Result<Reply, Fail> {
    let slug = ctx.param("slug");
    if !is_slug(slug) {
        let reply =
            Reply { status: StatusCode::NOT_FOUND, headers: HeaderMap::new(), body: "Not found".into(), stream: None };
        return Ok(reply.header(header::CONTENT_TYPE, "text/plain;charset=UTF-8"));
    }
    let viewer = ctx.member().map(|member| member.id.as_str());
    let location = match random_member(&ctx, slug, &from, viewer).await? {
        Some(target) => format!("/u/{}", js::encode_component(&target)),
        None => format!("/rings/{slug}"),
    };
    let reply = Reply { status: StatusCode::FOUND, headers: HeaderMap::new(), body: "".into(), stream: None };
    Ok(reply.header(header::LOCATION, &location).header(header::CACHE_CONTROL, "private, no-store"))
}
