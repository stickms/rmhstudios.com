//! Communities as admins oversee them (`lib/admin/communities.server.ts`): out of discovery and back, and a new owner
//! for one whose owner is gone (`lib/communities/handover.server.ts`).

use std::collections::{HashMap, HashSet};

use http::Method;
use serde::Serialize;
use tokio_postgres::Row;

use super::admin::record_action;
use crate::db::Sql;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, DAY};
use crate::limit::{READ, WRITE};
use crate::notify::{self, Notice, Preview, Type};
use crate::reply::Reply;
use crate::valid::{object, text, trimmed};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/admin/communities", list).for_whom(Who::Admin).limit(READ),
        endpoint(Method::GET, "/api/admin/communities/$slug", one).for_whom(Who::Admin).limit(READ),
        endpoint(Method::POST, "/api/admin/communities/$slug/relist", relist).for_whom(Who::Admin).limit(WRITE),
        endpoint(Method::POST, "/api/admin/communities/$slug/delist", delist).for_whom(Who::Admin).limit(WRITE),
        endpoint(Method::PUT, "/api/admin/communities/$slug/owner", assign).for_whom(Who::Admin).limit(WRITE),
    ]
}

const PAGE: usize = 50;

/// `COMMUNITY_SELECT`.
const COLUMNS: &str = r#"c.id, c.slug, c.name, c."isPrivate", c."memberCount", c."delistedAt", c."delistedReason""#;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Community {
    id: String,
    slug: String,
    name: String,
    is_private: bool,
    member_count: i32,
    posts_this_week: i64,
    open_reports: i64,
    open_mod_items: i64,
    last_mod_action_at: Option<At>,
    joins_this_week: i64,
    joins_previous_week: i64,
    growing_fast: bool,
    quiet: bool,
    delisted_at: Option<At>,
    delisted_reason: Option<String>,
}

/// `toRow` of `figuresFor`: the figures of a set of communities, one query for each.
async fn rows(ctx: &Ctx, found: &[Row], now: At) -> Result<Vec<Community>, Fail> {
    let ids: Vec<String> = found.iter().map(|row| row.try_get(0)).collect::<Result<_, tokio_postgres::Error>>()?;
    let week = now.plus(-7 * DAY);
    let two = now.plus(-14 * DAY);
    let count = |rows: Vec<Row>| -> Result<HashMap<String, i64>, Fail> {
        rows.iter().map(|row| Ok((row.try_get(0)?, row.try_get(1)?))).collect()
    };
    let sql = r#"select "communityId", count(*) from rmheet where "communityId" = any($1) and "deletedAt" is null
        and "createdAt" >= $2 group by 1"#;
    let posts = count(ctx.db.all("rMHark.weekly", sql, &[&ids, &week]).await?)?;
    let sql = r#"select r."communityId", count(*) from content_report cr join rmheet r on r.id = cr."entityId"
        where cr."entityType" = 'rmhark' and cr.status::text in ('PENDING', 'REVIEWING')
        and r."communityId" = any($1) group by 1"#;
    let reports = count(ctx.db.all("contentReport.open", sql, &[&ids]).await?)?;
    let sql = r#"select "communityId", count(*) from community_mod_item where "communityId" = any($1)
        and status::text = 'PENDING' group by 1"#;
    let queue = count(ctx.db.all("communityModItem.waiting", sql, &[&ids]).await?)?;
    let sql = r#"select "communityId", max("createdAt") from community_mod_action where "communityId" = any($1)
        and "actorId" is not null group by 1"#;
    let mut last: HashMap<String, At> = HashMap::new();
    for row in ctx.db.all("communityModAction.last", sql, &[&ids]).await? {
        last.insert(row.try_get(0)?, row.try_get(1)?);
    }
    let sql = r#"select "communityId", count(*) from community_member_event where "communityId" = any($1)
        and kind = 'join' and "createdAt" >= $2 group by 1"#;
    let joins = count(ctx.db.all("communityMemberEvent.week", sql, &[&ids, &week]).await?)?;
    let sql = r#"select "communityId", count(*) from community_member_event where "communityId" = any($1)
        and kind = 'join' and "createdAt" >= $2 and "createdAt" < $3 group by 1"#;
    let before = count(ctx.db.all("communityMemberEvent.before", sql, &[&ids, &two, &week]).await?)?;
    found
        .iter()
        .map(|row| {
            let id: String = row.try_get(0)?;
            let of = |counts: &HashMap<String, i64>| counts.get(&id).copied().unwrap_or(0);
            let acted = last.get(&id).copied();
            let (now_joined, joined) = (of(&joins), of(&before));
            Ok(Community {
                slug: row.try_get(1)?,
                name: row.try_get(2)?,
                is_private: row.try_get(3)?,
                member_count: row.try_get(4)?,
                posts_this_week: of(&posts),
                open_reports: of(&reports),
                open_mod_items: of(&queue),
                last_mod_action_at: acted,
                joins_this_week: now_joined,
                joins_previous_week: joined,
                growing_fast: now_joined >= 50 && now_joined >= 2 * joined,
                quiet: acted.is_none_or(|at| now.0 - at.0 > 30 * DAY),
                delisted_at: row.try_get(5)?,
                delisted_reason: row.try_get(6)?,
                id,
            })
        })
        .collect()
}

struct Asked {
    filter: &'static str,
    q: Option<String>,
    cursor: Option<String>,
}

impl Input for Asked {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let filters = &["all", "reports", "quiet", "growing", "delisted"];
        Ok(Asked {
            filter: given.query.one_of("filter", filters)?.unwrap_or("all"),
            q: given.query.trimmed("q", 0..=60)?.filter(|q| !q.is_empty()).map(str::to_owned),
            cursor: given.query.text("cursor", 0..=100)?.filter(|c| !c.is_empty()).map(str::to_owned),
        })
    }
}

/// `decodeCommunityCursor`: a count of members and an id.
fn place(cursor: &str) -> Option<(f64, &str)> {
    let (count, id) = cursor.split_once(':').filter(|(count, _)| !count.is_empty())?;
    let count = js::number(count);
    (count.is_finite() && count.fract() == 0.0 && count >= 0.0 && !id.is_empty()).then_some((count, id))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Listed {
    communities: Vec<Community>,
    next_cursor: Option<String>,
}

async fn list(ctx: Ctx, asked: Asked) -> Result<Reply, Fail> {
    let now = At::now();
    let mut sql = Sql::new(&format!("select {COLUMNS} from community c where true"));
    match asked.filter {
        "delisted" => {
            sql.push(r#" and c."delistedAt" is not null"#);
        }
        "quiet" => {
            let since = sql.arg(now.plus(-30 * DAY));
            sql.push(&format!(
                r#" and not exists (select 1 from community_mod_action a where a."communityId" = c.id
                    and a."actorId" is not null and a."createdAt" >= {since})"#
            ));
        }
        "reports" => {
            sql.push(
                r#" and c.id in (select r."communityId" from content_report cr join rmheet r on r.id = cr."entityId"
                    where cr."entityType" = 'rmhark' and cr.status::text in ('PENDING', 'REVIEWING')
                    and r."communityId" is not null)"#,
            );
        }
        "growing" => {
            let week = sql.arg(now.plus(-7 * DAY));
            let two = sql.arg(now.plus(-14 * DAY));
            sql.push(&format!(
                r#" and c.id in (select "communityId" from community_member_event
                    where kind = 'join' and "createdAt" >= {two} group by "communityId"
                    having count(*) filter (where "createdAt" >= {week}) >= 50
                    and count(*) filter (where "createdAt" >= {week})
                        >= 2 * count(*) filter (where "createdAt" < {week}))"#
            ));
        }
        _ => {}
    }
    if let Some(q) = &asked.q {
        let q = sql.arg(format!("%{q}%"));
        sql.push(&format!(r#" and (c.name ilike {q} or c.slug ilike {q})"#));
    }
    if let Some((count, id)) = asked.cursor.as_deref().and_then(place) {
        // A count no column holds is Node's to refuse.
        if count > f64::from(i32::MAX) {
            return Err(Fail::Node);
        }
        let count = sql.arg(count as i32);
        let id = sql.arg(id.to_owned());
        sql.push(&format!(r#" and (c."memberCount" < {count} or c."memberCount" = {count} and c.id < {id})"#));
    }
    sql.push(&format!(r#" order by c."memberCount" desc, c.id desc limit {}"#, PAGE + 1));
    let found = sql.all(&ctx.db, "community.oversight").await?;
    let communities = rows(&ctx, found.get(..found.len().min(PAGE)).unwrap_or_default(), now).await?;
    let next_cursor =
        communities.last().filter(|_| found.len() > PAGE).map(|last| format!("{}:{}", last.member_count, last.id));
    Reply::json(&Listed { communities, next_cursor })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Moderator {
    user_id: String,
    name: String,
    handle: Option<String>,
    role: &'static str,
    last_action_at: Option<At>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Logged {
    id: String,
    action: String,
    actor_name: Option<String>,
    target_type: Option<String>,
    reason: Option<String>,
    created_at: At,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Open {
    id: String,
    reason: String,
    entity_id: String,
    created_at: At,
}

#[derive(Serialize)]
struct Detail {
    community: Community,
    moderators: Vec<Moderator>,
    log: Vec<Logged>,
    reports: Vec<Open>,
}

async fn by_slug(ctx: &Ctx, slug: &str) -> Result<Vec<Row>, Fail> {
    let sql = format!("select {COLUMNS} from community c where c.slug = $1");
    ctx.db.all("community.bySlug", &sql, &[&slug]).await
}

/// A name that is there and says something.
fn said(name: Option<String>) -> Option<String> {
    name.filter(|name| !name.is_empty())
}

async fn detail(ctx: &Ctx, found: &[Row], now: At) -> Result<Detail, Fail> {
    let community = rows(ctx, found, now).await?.pop().ok_or_else(|| Fail::broke("no community"))?;
    let id = &community.id;
    let sql = r#"select m."userId", m.role::text, u.name, u.handle from community_member m
        join "user" u on u.id = m."userId" where m."communityId" = $1 and m.role in ('MOD', 'ADMIN')
        order by m.role desc, m."joinedAt", m.id limit 100"#;
    let moderating = ctx.db.all("communityMember.moderators", sql, &[id]).await?;
    let sql = r#"select id::text, action, "actorId", "targetType", reason, "createdAt" from community_mod_action
        where "communityId" = $1 order by "createdAt" desc, community_mod_action.id limit 20"#;
    let logged = ctx.db.all("communityModAction.of", sql, &[id]).await?;
    let sql = r#"select cr.id, cr.reason::text, cr."entityId", cr."createdAt" from content_report cr
        join rmheet r on r.id = cr."entityId" where cr."entityType" = 'rmhark'
        and cr.status::text in ('PENDING', 'REVIEWING') and r."communityId" = $1
        order by cr."createdAt" desc, cr.id limit 20"#;
    let open = ctx.db.all("contentReport.ofCommunity", sql, &[id]).await?;

    let mods: Vec<String> =
        moderating.iter().map(|row| row.try_get(0)).collect::<Result<_, tokio_postgres::Error>>()?;
    let sql = r#"select "actorId", max("createdAt") from community_mod_action where "communityId" = $1
        and "actorId" = any($2) group by 1"#;
    let mut last: HashMap<String, At> = HashMap::new();
    for row in ctx.db.all("communityModAction.byActor", sql, &[id, &mods]).await? {
        last.insert(row.try_get(0)?, row.try_get(1)?);
    }
    let mut actors = HashSet::new();
    for row in &logged {
        actors.extend(row.try_get::<_, Option<String>>(2)?);
    }
    let actors: Vec<String> = actors.into_iter().collect();
    let sql = r#"select id, name, handle from "user" where id = any($1)"#;
    let mut names: HashMap<String, Option<String>> = HashMap::new();
    for row in ctx.db.all("user.chips", sql, &[&actors]).await? {
        names.insert(row.try_get(0)?, said(row.try_get(1)?).or(said(row.try_get(2)?)));
    }
    let moderators = moderating
        .iter()
        .map(|row| {
            let user_id: String = row.try_get(0)?;
            let handle: Option<String> = row.try_get(3)?;
            Ok(Moderator {
                name: said(row.try_get(2)?).or(said(handle.clone())).unwrap_or_default(),
                role: if row.try_get::<_, &str>(1)? == "ADMIN" { "ADMIN" } else { "MOD" },
                last_action_at: last.get(&user_id).copied(),
                handle,
                user_id,
            })
        })
        .collect::<Result<_, Fail>>()?;
    let log = logged
        .iter()
        .map(|row| {
            let actor: Option<String> = row.try_get(2)?;
            Ok(Logged {
                id: row.try_get(0)?,
                action: row.try_get(1)?,
                actor_name: actor.and_then(|actor| names.get(&actor).cloned().flatten()),
                target_type: row.try_get(3)?,
                reason: row.try_get(4)?,
                created_at: row.try_get(5)?,
            })
        })
        .collect::<Result<_, Fail>>()?;
    let reports = open
        .iter()
        .map(|row| {
            Ok(Open {
                id: row.try_get(0)?,
                reason: row.try_get(1)?,
                entity_id: row.try_get(2)?,
                created_at: row.try_get(3)?,
            })
        })
        .collect::<Result<_, Fail>>()?;
    Ok(Detail { community, moderators, log, reports })
}

#[derive(Serialize)]
struct Refused {
    error: &'static str,
    reason: &'static str,
}

fn refused(status: u16, error: &'static str, reason: &'static str) -> Result<Reply, Fail> {
    let status = http::StatusCode::from_u16(status).map_err(|_| Fail::broke("no status"))?;
    Ok(Reply::json(&Refused { error, reason })?.status(status))
}

async fn one(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let found = by_slug(&ctx, ctx.param("slug")).await?;
    if found.is_empty() {
        return refused(404, "Community not found", "not-found");
    }
    Reply::json(&detail(&ctx, &found, At::now()).await?)
}

#[derive(Serialize)]
struct Returned {
    community: Community,
}

async fn relist(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let now = At::now();
    let gone = "This community is not out of discovery";
    let found = by_slug(&ctx, ctx.param("slug")).await?;
    let Some(row) = found.first() else { return refused(404, gone, "not-found") };
    let (id, slug): (String, String) = (row.try_get(0)?, row.try_get(1)?);

    let tx = ctx.db.begin().await?;
    let key = format!("admin-communities:{id}");
    tx.all("advisory.lock", "select pg_advisory_xact_lock(hashtext($1))", &[&key]).await?;
    let sql = r#"update community set "delistedAt" = null, "delistedReason" = null, "delistedById" = null
        where id = $1 and "delistedAt" is not null returning id"#;
    if tx.all("community.relist", sql, &[&id]).await?.is_empty() {
        return refused(409, gone, "not-out");
    }
    record_action(&tx, me, "community.relist", "community", &id, Some(&slug)).await?;
    tx.commit().await?;

    drop_discovery(&ctx, &id).await?;
    let found = by_slug(&ctx, &slug).await?;
    let community = detail(&ctx, &found, now).await?.community;
    Reply::json(&Returned { community })
}

/// `dropDiscoveryCaches`.
async fn drop_discovery(ctx: &Ctx, id: &str) -> Result<(), Fail> {
    let sql = r#"select "communityId" from community_sister where "relatedCommunityId" = $1"#;
    for row in ctx.db.all("communitySister.to", sql, &[&id.to_owned()]).await? {
        let related: String = row.try_get(0)?;
        ctx.cache.drop_key(&format!("community:sisters:{related}")).await;
    }
    for key in ["explore:list", "explore:hot-candidates"] {
        ctx.cache.drop_key(key).await;
    }
    Ok(())
}

struct Delist(String);

impl Input for Delist {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Delist(object(given.body)?.must("reason", trimmed(3..=300))?.to_owned()))
    }
}

async fn delist(ctx: Ctx, Delist(reason): Delist) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let now = At::now();
    let kept = "This community cannot be taken out of discovery";
    let found = by_slug(&ctx, ctx.param("slug")).await?;
    let Some(row) = found.first() else { return refused(404, kept, "not-found") };
    let (id, slug, name): (String, String, String) = (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?);

    let tx = ctx.db.begin().await?;
    let key = format!("admin-communities:{id}");
    tx.all("advisory.lock", "select pg_advisory_xact_lock(hashtext($1))", &[&key]).await?;
    let sql = r#"update community set "delistedAt" = $2, "delistedReason" = $3, "delistedById" = $4
        where id = $1 and "delistedAt" is null returning id"#;
    if tx.all("community.delist", sql, &[&id, &now, &reason, me]).await?.is_empty() {
        return refused(409, kept, "already-out");
    }
    record_action(&tx, me, "community.delist", "community", &id, Some(&format!("{slug}: {reason}"))).await?;
    tx.commit().await?;

    drop_discovery(&ctx, &id).await?;
    let sql = r#"select "userId" from community_member where "communityId" = $1 and role in ('MOD', 'ADMIN')
        order by id limit 200"#;
    let link = format!("/c/{slug}");
    for row in ctx.db.all("communityMember.toTell", sql, &[&id]).await? {
        let user: String = row.try_get(0)?;
        let params = vec![("community", name.as_str().into()), ("reason", reason.as_str().into())];
        let notice = Notice {
            entity: Some(("community-delisted", &id)),
            link: Some(&link),
            preview: Preview::key("community-delisted", params),
            ..Notice::new(&user, Type::System)
        };
        notify::create(&ctx.app, &notice).await;
    }
    let found = by_slug(&ctx, &slug).await?;
    let community = detail(&ctx, &found, now).await?.community;
    Reply::json(&Returned { community })
}

struct Heir(String);

impl Input for Heir {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Heir(object(given.body)?.must("userId", text(1..=64))?.to_owned()))
    }
}

#[derive(Serialize)]
struct Assigned {
    success: bool,
}

fn not_given(status: u16, code: &str, message: &str) -> Result<Reply, Fail> {
    Ok(Reply::code(status, code, message))
}

/// `assignOwnerAsAdmin`: only while the owner is deleted or banned, and only to a moderator who is not.
async fn assign(ctx: Ctx, Heir(to): Heir) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let now = At::now();
    let slug = ctx.param("slug").to_owned();
    let sql = "select id, name from community where slug = $1";
    let Some(row) = ctx.db.one("community.bySlugName", sql, &[&slug]).await? else {
        return Ok(Reply::error(404, "Not found"));
    };
    let (id, name): (String, String) = (row.try_get(0)?, row.try_get(1)?);

    let tx = ctx.db.begin().await?;
    let key = format!("community-handover:{id}");
    tx.all("advisory.lock", "select pg_advisory_xact_lock(hashtext($1))", &[&key]).await?;
    let sql = r#"select c."createdById", u.id, u."bannedUntil", u."banReason" from community c
        join "user" u on u.id = c."createdById" where c.id = $1"#;
    let Some(current) = tx.one("community.owner", sql, &[&id]).await? else {
        return not_given(404, "no-offer", "There is no pending offer");
    };
    let owner: String = current.try_get(0)?;
    let banned = |until: Option<At>| until.is_some_and(|until| until.0 > now.0);
    let reason: Option<String> = current.try_get(3)?;
    let gone = reason.as_deref() == Some("account_deleted") || owner == "deleted-user" || banned(current.try_get(2)?);
    let sql = r#"select role::text from community_member where "communityId" = $1 and "userId" = $2"#;
    let role: Option<String> =
        tx.one("communityMember.role", sql, &[&id, &to]).await?.map(|row| row.try_get(0)).transpose()?;
    let sql = r#"select "bannedUntil" from "user" where id = $1"#;
    let heir = tx.one("user.ban", sql, &[&to]).await?;
    let heir_banned = match &heir {
        Some(row) => banned(row.try_get(0)?),
        None => true,
    };
    if !gone {
        return not_given(409, "owner-active", "The owner's account is active");
    }
    if to == owner {
        return not_given(400, "already-owner", "That member already owns the community");
    }
    if role.as_deref() != Some("MOD") {
        return not_given(400, "not-moderator", "Ownership can only go to a moderator");
    }
    if heir_banned {
        return not_given(400, "recipient-banned", "That member can't receive ownership");
    }
    let sql = r#"update community set "createdById" = $3 where id = $1 and "createdById" = $2 returning id"#;
    if tx.all("community.newOwner", sql, &[&id, &owner, &to]).await?.is_empty() {
        return not_given(409, "owner-changed", "The community changed owner");
    }
    let sql = r#"update community_member set role = 'ADMIN' where "communityId" = $1 and "userId" = $2
        and role = 'MOD'"#;
    tx.all("communityMember.promote", sql, &[&id, &to]).await?;
    let sql = r#"update community_member set role = 'MOD' where "communityId" = $1 and "userId" = $2
        and role = 'ADMIN'"#;
    tx.all("communityMember.demote", sql, &[&id, &owner]).await?;
    let sql = r#"update community_handover set status = 'cancelled', "decidedAt" = $2 where "communityId" = $1
        and status = 'pending'"#;
    tx.all("communityHandover.cancel", sql, &[&id, &now]).await?;
    let sql = r#"insert into community_mod_action ("communityId", "actorId", action, "targetUserId", "targetType",
        detail) values ($1, $2, 'ownership_transferred', $3, 'member', '{"via":"admin"}'::jsonb)"#;
    tx.all("communityModAction.create", sql, &[&id, me, &to]).await?;
    record_action(&tx, me, "community.assign-owner", "community", &id, Some(&format!("to {to}"))).await?;
    tx.commit().await?;

    let link = format!("/c/{slug}");
    let notice = Notice {
        entity: Some(("community_handover", &id)),
        link: Some(&link),
        preview: Preview::key("handover-owner", vec![("community", name.into())]),
        ..Notice::new(&to, Type::System)
    };
    notify::create(&ctx.app, &notice).await;
    Reply::json(&Assigned { success: true })
}
