//! Webrings (`lib/profile/webrings.server.ts`, the ring order of `webring.ts`). Starting, joining and leaving one stay
//! with Node, which rewrites the member's profile layout by its schema.

use std::collections::{HashMap, HashSet};

use http::{Method, header};
use serde::Serialize;

use crate::db::Arg;
use crate::endpoint::{Ctx, Endpoint, Who, endpoint};
use crate::fail::Fail;
use crate::js::At;
use crate::limit::{READ, WRITE};
use crate::people::{self, Person};
use crate::reply::{Json, Reply};

const MOST_JOINED: i64 = 6;
const MOST_MEMBERS: i64 = 500;
const MOST_STRIPS: i64 = 3;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/webrings", list).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::GET, "/api/webrings/$slug", detail).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::DELETE, "/api/webrings/$slug", close).limit(WRITE),
        endpoint(Method::GET, "/api/profile/$id/webrings", strips).for_whom(Who::Anybody).limit(READ),
    ]
}

fn private<T: Serialize>(value: &T) -> Result<Reply, Fail> {
    Ok(Reply::json(value)?.header(header::CACHE_CONTROL, "private, no-store"))
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
    slug: String,
    name: String,
    description: Option<String>,
    member_count: i32,
}

/// The columns `summary` reads, of `webring r`.
const SUMMARY: &str = r#"r.slug, r.name, r.description, r."memberCount""#;

fn summary(row: &tokio_postgres::Row, skip: usize) -> Result<Summary, Fail> {
    Ok(Summary {
        slug: row.try_get(skip)?,
        name: row.try_get(skip + 1)?,
        description: row.try_get(skip + 2)?,
        member_count: row.try_get(skip + 3)?,
    })
}

#[derive(Serialize)]
struct Rings {
    popular: Vec<Summary>,
    mine: Vec<Summary>,
}

async fn list(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = format!(
        r#"select {SUMMARY} from webring r where r."removedAt" is null and r."memberCount" > 0
            order by r."memberCount" desc, r."createdAt" desc, r.id limit 30"#
    );
    let popular = ctx.db.all("webring.popular", &sql, &[]).await?;
    let popular = popular.iter().map(|row| summary(row, 0)).collect::<Result<_, _>>()?;
    let mut mine = Vec::new();
    if let Some(user) = ctx.member() {
        let sql = format!(
            r#"select {SUMMARY} from webring_member m join webring r on r.id = m."ringId"
                where m."userId" = $1 and r."removedAt" is null order by m."joinedAt", m."ringId" limit $2"#
        );
        let rows = ctx.db.all("webringMember.mine", &sql, &[&user.id, &MOST_JOINED]).await?;
        mine = rows.iter().map(|row| summary(row, 0)).collect::<Result<_, _>>()?;
    }
    private(&Rings { popular, mine })
}

/// Whom the viewer has blocked or been blocked by.
async fn blocked(ctx: &Ctx) -> Result<HashSet<String>, Fail> {
    let Some(user) = ctx.member() else { return Ok(HashSet::new()) };
    let sql =
        r#"select "blockerId", "blockedId" from user_block where "blockerId" = $1 or "blockedId" = $1 limit 2000"#;
    let rows = ctx.db.all("userBlock.either", sql, &[&user.id]).await?;
    rows.iter()
        .map(|row| {
            let (by, of): (String, String) = (row.try_get(0)?, row.try_get(1)?);
            Ok(if by == user.id { of } else { by })
        })
        .collect()
}

/// An account that may appear in a ring at all, of `"user" u`. `$2` is now.
const LIVE: &str = r#"u."deletionScheduledAt" is null and (u."banReason" is null or u."banReason" <> 'account_deleted')
    and (u."bannedUntil" is null or u."bannedUntil" < $2)"#;

struct Joined {
    ring: String,
    user: String,
    at: At,
}

/// The members of these rings in join order, then by id.
async fn members(ctx: &Ctx, rings: &[String], most: i64) -> Result<Vec<Joined>, Fail> {
    let sql = r#"select "ringId", "userId", "joinedAt" from webring_member where "ringId" = any($1)
        order by "joinedAt", "userId", "ringId" limit $2"#;
    let rows = ctx.db.all("webringMember.list", sql, &[&rings, &most]).await?;
    let mut members = rows
        .iter()
        .map(|row| Ok(Joined { ring: row.try_get(0)?, user: row.try_get(1)?, at: row.try_get(2)? }))
        .collect::<Result<Vec<_>, Fail>>()?;
    members.sort_by(|a, b| (a.at.0, &a.user).cmp(&(b.at.0, &b.user)));
    Ok(members)
}

fn is_slug(slug: &str) -> bool {
    (1..=64).contains(&slug.len()) && slug.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

#[derive(Serialize)]
struct MemberView {
    #[serde(flatten)]
    person: Person,
    #[serde(rename = "joinedAt")]
    joined_at: At,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Detail {
    #[serde(flatten)]
    summary: Summary,
    id: String,
    is_owner: bool,
    is_member: bool,
    members: Vec<MemberView>,
}

async fn detail(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let slug = ctx.param("slug");
    let not_found = || Fail::from(Reply::error(404, "Not found"));
    if !is_slug(slug) {
        return Err(not_found());
    }
    let sql = format!(r#"select {SUMMARY}, r.id, r."ownerId", r."removedAt" is null from webring r where r.slug = $1"#);
    let row = ctx.db.one("webring.bySlug", &sql, &[&slug]).await?.ok_or_else(not_found)?;
    if !row.try_get::<_, bool>(6)? {
        return Err(not_found());
    }
    let (id, owner): (String, String) = (row.try_get(4)?, row.try_get(5)?);
    let rings = [id.clone()];
    let (members, blocked) = tokio::try_join!(members(&ctx, &rings[..], MOST_MEMBERS), blocked(&ctx))?;
    let candidates: Vec<String> = members.iter().map(|m| m.user.clone()).filter(|id| !blocked.contains(id)).collect();
    let mut live: HashMap<String, Person> = HashMap::new();
    if !candidates.is_empty() {
        let sql = format!("select {} from {} where u.id = any($1) and {LIVE}", people::COLUMNS, people::FROM);
        let args: [&dyn Arg; 2] = [&candidates, &At::now()];
        for row in ctx.db.all("user.ringLive", &sql, &args).await? {
            let person = Person::read(&ctx.app, &row, 0)?;
            live.insert(person.id.clone(), person);
        }
    }
    let me = ctx.member().map(|user| user.id.as_str());
    let detail = Detail {
        summary: summary(&row, 0)?,
        id,
        is_owner: me == Some(owner.as_str()),
        is_member: me.is_some_and(|me| members.iter().any(|m| m.user == me)),
        members: members
            .iter()
            .filter_map(|m| Some(MemberView { person: live.remove(&m.user)?, joined_at: m.at }))
            .collect(),
    };
    private(&detail)
}

#[derive(Serialize)]
struct Success {
    success: bool,
}

/// The owner closes their ring.
async fn close(ctx: Ctx, (): ()) -> Result<Json<Success>, Fail> {
    let sql = r#"delete from webring where slug = $1 and "ownerId" = $2 returning id"#;
    let args: [&dyn Arg; 2] = [&ctx.param("slug"), &ctx.me()?.id];
    if ctx.db.all("webring.close", sql, &args).await?.is_empty() {
        return Err(Reply::error(404, "Not found").into());
    }
    Ok(Json(Success { success: true }))
}

#[derive(Clone, Serialize)]
struct Neighbour {
    id: String,
    handle: Option<String>,
    name: Option<String>,
}

#[derive(Serialize)]
struct Strip {
    id: String,
    #[serde(flatten)]
    summary: Summary,
    position: usize,
    size: usize,
    prev: Option<Neighbour>,
    next: Option<Neighbour>,
}

#[derive(Serialize)]
struct Strips {
    rings: Vec<Strip>,
}

async fn strips(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let profile = ctx.param("id");
    let sql = r#"select m."ringId" from webring_member m join webring r on r.id = m."ringId"
        where m."userId" = $1 and r."removedAt" is null order by m."joinedAt", m."ringId" limit $2"#;
    let rows = ctx.db.all("webringMember.strips", sql, &[&profile, &MOST_STRIPS]).await?;
    let ids = rows.iter().map(|row| row.try_get(0)).collect::<Result<Vec<String>, _>>()?;
    if ids.is_empty() {
        return private(&Strips { rings: Vec::new() });
    }
    let sql = format!(r#"select {SUMMARY}, r.id from webring r where r.id = any($1) and r."removedAt" is null"#);
    let rings = async { ctx.db.all("webring.byIds", &sql, &[&ids]).await };
    let (rings, members, blocked) =
        tokio::try_join!(rings, members(&ctx, &ids, MOST_MEMBERS * ids.len() as i64), blocked(&ctx))?;
    let wanted: Vec<String> = members.iter().map(|m| m.user.clone()).filter(|id| !blocked.contains(id)).collect();
    let mut live: HashMap<String, Neighbour> = HashMap::new();
    if !wanted.is_empty() {
        let sql = format!(r#"select u.id, u.handle, u.name from "user" u where u.id = any($1) and {LIVE}"#);
        let args: [&dyn Arg; 2] = [&wanted, &At::now()];
        for row in ctx.db.all("user.ringChips", &sql, &args).await? {
            let neighbour = Neighbour { id: row.try_get(0)?, handle: row.try_get(1)?, name: row.try_get(2)? };
            live.insert(neighbour.id.clone(), neighbour);
        }
    }
    let mut strips = Vec::new();
    for id in &ids {
        let mut found = None;
        for row in &rings {
            if &row.try_get::<_, String>(4)? == id {
                found = Some(summary(row, 0)?);
            }
        }
        let Some(summary) = found else { continue };
        let order: Vec<&str> = members
            .iter()
            .filter(|m| &m.ring == id && (live.contains_key(&m.user) || m.user == profile))
            .map(|m| m.user.as_str())
            .collect();
        let Some(here) = order.iter().position(|user| *user == profile) else { continue };
        let size = order.len();
        let step = |forward: bool| {
            (1..size)
                .map(|k| order[if forward { here + k } else { here + size - k } % size])
                .find_map(|user| live.get(user).cloned())
        };
        let (prev, next) = (step(false), step(true));
        if prev.is_none() && next.is_none() {
            continue;
        }
        strips.push(Strip { id: id.clone(), summary, position: here + 1, size, prev, next });
    }
    private(&Strips { rings: strips })
}
