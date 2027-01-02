//! What the Deadlock tracker does with nothing but the database (`features/deadlock/engine/builds.server.ts`,
//! `admin.server.ts`): reading members' builds, saving and deleting one, and the admin's care of the stack. Whatever asks
//! the community API for heroes, items or players stays Node's, so does every write of a build's content, which is
//! checked against the item list, and a search by words, which also finds items by their names.

use http::{Method, header};
use serde::Serialize;

use crate::db::{Arg, Sql};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, Json as Any};
use crate::limit::{READ, WRITE};
use crate::people::{self, Person};
use crate::reply::{Json, Reply};
use crate::valid::{No, array, integer, object, trimmed};
use crate::visible;

const TAG: &str = "deadlock";
const MOST_ACCOUNT: i64 = 4_294_967_295;
const MOST_STACK: usize = 40;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/deadlock/my-builds", my_builds).limit(READ).not_micro(),
        endpoint(Method::GET, "/api/deadlock/member-builds/$slug", member_build)
            .for_whom(Who::Anybody)
            .limit(READ)
            .not_micro(),
        endpoint(Method::GET, "/api/deadlock/community-builds", community).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::POST, "/api/deadlock/member-builds/$slug/save", toggle_save).limit(WRITE),
        endpoint(Method::DELETE, "/api/deadlock/member-builds/$slug", delete_build).limit(WRITE),
        endpoint(Method::PUT, "/api/deadlock/stack/order", order).for_whom(Who::Admin).limit(WRITE),
        endpoint(Method::PATCH, "/api/deadlock/members/$accountId", change_member).for_whom(Who::Admin).limit(WRITE),
        endpoint(Method::DELETE, "/api/deadlock/members/$accountId", remove_member).for_whom(Who::Admin).limit(WRITE),
        endpoint(Method::PUT, "/api/deadlock/settings", settings).for_whom(Who::Admin).limit(WRITE),
    ]
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

const DONE: Json<Done> = Json(Done { ok: true });

// ── Members' builds ──

struct Build {
    id: String,
    owner: String,
    fork_of: Option<String>,
    removed: bool,
}

/// `readableRow`: a private build of somebody else reads as a missing one, and so does a removed one.
async fn readable(ctx: &Ctx, me: &str) -> Result<Build, Fail> {
    let missing = || Fail::from(Reply::code(404, "DEADLOCK_BUILD_NOT_FOUND", NOT_FOUND));
    let slug = ctx.param("slug");
    let shaped = (6..=16).contains(&slug.len()) && slug.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit());
    if !shaped {
        return Err(missing());
    }
    let sql = r#"select id, "ownerId", "forkOfId", "moderatedAt" is not null, visibility::text
        from deadlock_build where slug = $1"#;
    let row = ctx.db.one("deadlockBuild.bySlug", sql, &[&slug.to_owned()]).await?.ok_or_else(missing)?;
    let build =
        Build { id: row.try_get(0)?, owner: row.try_get(1)?, fork_of: row.try_get(2)?, removed: row.try_get(3)? };
    let visibility: &str = row.try_get(4)?;
    if build.owner != me && (visibility == "PRIVATE" || build.removed) {
        return Err(missing());
    }
    Ok(build)
}

const NOT_FOUND: &str = "No build matches that. An in-game build may be private or deleted.";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Saved {
    saved: bool,
    save_count: i32,
}

async fn toggle_save(ctx: Ctx, (): ()) -> Result<Json<Saved>, Fail> {
    let me = ctx.me()?.id.clone();
    let build = readable(&ctx, &me).await?;
    if build.removed {
        let text = "A moderator removed this, so it cannot be changed or deleted";
        return Err(Reply::code(403, "GAME_CONTENT_REMOVED_BY_MODERATOR", text).into());
    }
    let tx = ctx.db.begin().await?;
    let held = r#"select 1 from deadlock_build_save where "userId" = $1 and "buildId" = $2"#;
    let saved = tx.one("deadlockBuildSave.one", held, &[&me, &build.id]).await?.is_none();
    let (change, step) = if saved {
        (r#"insert into deadlock_build_save ("userId", "buildId") values ($1, $2) returning 1"#, 1)
    } else {
        (r#"delete from deadlock_build_save where "userId" = $1 and "buildId" = $2 returning 1"#, -1)
    };
    // Two presses at once: the second finds nothing left to delete, and must not count it twice.
    if tx.one("deadlockBuildSave.toggle", change, &[&me, &build.id]).await?.is_none() {
        return Err(Fail::broke("the save was gone before it could be taken back"));
    }
    let count = r#"update deadlock_build set "saveCount" = "saveCount" + $1, "updatedAt" = $2 where id = $3
        returning "saveCount""#;
    let args: [&dyn Arg; 3] = [&step, &At::now(), &build.id];
    let row = tx.one("deadlockBuild.saves", count, &args).await?;
    let save_count: i32 = row.ok_or_else(|| Fail::broke("the build went"))?.try_get(0)?;
    tx.commit().await?;
    Ok(Json(Saved { saved, save_count: if saved { save_count } else { save_count.max(0) } }))
}

async fn delete_build(ctx: Ctx, (): ()) -> Result<Json<Done>, Fail> {
    let me = ctx.me()?.id.clone();
    let build = readable(&ctx, &me).await?;
    if build.owner != me {
        return Err(Reply::code(403, "FORBIDDEN", "You don't have access to this").into());
    }
    let tx = ctx.db.begin().await?;
    if let Some(original) = &build.fork_of {
        let sql = r#"update deadlock_build set "forkCount" = "forkCount" - 1, "updatedAt" = $1
            where id = $2 and "forkCount" > 0"#;
        tx.all("deadlockBuild.unfork", sql, &[&At::now(), original]).await?;
    }
    let delete = "delete from deadlock_build where id = $1 returning id";
    if tx.all("deadlockBuild.delete", delete, &[&build.id]).await?.is_empty() {
        return Err(Fail::broke("the build went"));
    }
    tx.commit().await?;
    Ok(DONE)
}

// ── The stack ──

struct Order(Vec<i64>);

impl Input for Order {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let ids = object(given.body)?.must("accountIds", array(0..=MOST_STACK, integer(1..=MOST_ACCOUNT)))?;
        Ok(Order(ids))
    }
}

/// The named members first, in this order; the rest follow in their old order.
async fn order(ctx: Ctx, Order(named): Order) -> Result<Json<Done>, Fail> {
    let sql = r#"select "accountId"::int8 from deadlock_stack_member order by "sortOrder", "createdAt", "accountId""#;
    let rows = ctx.db.all("deadlockStackMember.order", sql, &[]).await?;
    let known: Vec<i64> = rows.iter().map(|row| row.try_get(0)).collect::<Result<_, _>>()?;
    let mut order: Vec<i64> = Vec::new();
    for id in named.into_iter().chain(known.iter().copied()) {
        if known.contains(&id) && !order.contains(&id) {
            order.push(id);
        }
    }
    let now = At::now();
    let tx = ctx.db.begin().await?;
    for (place, account) in order.iter().enumerate() {
        let sql = r#"update deadlock_stack_member set "sortOrder" = $1, "updatedAt" = $2 where "accountId" = $3
            returning 1"#;
        let args: [&dyn Arg; 3] = [&(place as i32), &now, account];
        if tx.all("deadlockStackMember.place", sql, &args).await?.is_empty() {
            return Err(Fail::broke("a member of the stack went"));
        }
    }
    tx.commit().await?;
    ctx.cache.drop_tag(TAG).await;
    Ok(DONE)
}

/// `accountParam`: one to ten digits that are an account id.
fn account(ctx: &Ctx) -> Result<i64, Fail> {
    let raw = ctx.param("accountId");
    Some(raw)
        .filter(|raw| (1..=10).contains(&raw.len()) && raw.bytes().all(|b| b.is_ascii_digit()))
        .and_then(|raw| raw.parse().ok())
        .filter(|id| (1..=MOST_ACCOUNT).contains(id))
        .ok_or_else(|| {
            let text = "Enter a Steam profile link, a SteamID64 or an account id.";
            Reply::code(400, "DEADLOCK_ACCOUNT_UNREADABLE", text).into()
        })
}

fn not_tracked() -> Fail {
    Reply::code(404, "NOT_FOUND", "That doesn't exist (or was removed)").into()
}

/// What the stack shows of a member. `Some(None)` clears a field.
struct Profile {
    display_name: Option<Option<String>>,
    nickname: Option<Option<String>>,
    bio: Option<Option<String>>,
}

impl Input for Profile {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let field = |name: &str, most: usize| {
            fields.nullable(name, |value| -> Result<String, No> { trimmed(0..=most)(value).map(str::to_owned) })
        };
        let profile = Profile {
            display_name: field("displayName", 48)?,
            nickname: field("nickname", 32)?,
            bio: field("bio", 240)?,
        };
        if profile.display_name.is_none() && profile.nickname.is_none() && profile.bio.is_none() {
            return Err(Invalid::Body);
        }
        Ok(profile)
    }
}

async fn change_member(ctx: Ctx, profile: Profile) -> Result<Json<Done>, Fail> {
    let account = account(&ctx)?;
    let mut sql = crate::db::Sql::new(r#"update deadlock_stack_member set "updatedAt" = "#);
    let now = sql.arg(At::now());
    sql.push(&now);
    let fields = [("displayName", profile.display_name), ("nickname", profile.nickname), ("bio", profile.bio)];
    for (column, value) in fields {
        if let Some(value) = value {
            // Blank clears a field.
            let value = value.map(|text| js::trim(&text).to_owned()).filter(|text| !text.is_empty());
            let at = sql.arg(value);
            sql.push(&format!(r#", "{column}" = {at}"#));
        }
    }
    let id = sql.arg(account);
    sql.push(&format!(r#" where "accountId" = {id} returning 1"#));
    let done = sql.all(&ctx.db, "deadlockStackMember.update").await?;
    ctx.cache.drop_tag(TAG).await;
    if done.is_empty() { Err(not_tracked()) } else { Ok(DONE) }
}

async fn remove_member(ctx: Ctx, (): ()) -> Result<Json<Done>, Fail> {
    let account = account(&ctx)?;
    let sql = r#"delete from deadlock_stack_member where "accountId" = $1 returning 1"#;
    let done = ctx.db.all("deadlockStackMember.delete", sql, &[&account]).await?;
    ctx.cache.drop_tag(TAG).await;
    if done.is_empty() { Err(not_tracked()) } else { Ok(DONE) }
}

// ── The impact weights ──

#[derive(Serialize, Clone, Copy)]
struct Weights {
    ranked: f64,
    unranked: f64,
    brawl: f64,
}

impl Input for Weights {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let weights = object(object(given.body)?.get("weights").ok_or(No)?)?;
        // `cleanWeights`: to a hundredth, a half up.
        let weight = |name: &str| {
            let value = weights.get(name).and_then(|v| v.as_f64()).filter(|n| (0.0..=2.0).contains(n)).ok_or(No)?;
            Ok::<f64, No>((value * 100.0 + 0.5).floor() / 100.0)
        };
        Ok(Weights { ranked: weight("ranked")?, unranked: weight("unranked")?, brawl: weight("brawl")? })
    }
}

#[derive(Serialize)]
struct Set {
    ok: bool,
    weights: Weights,
}

async fn settings(ctx: Ctx, weights: Weights) -> Result<Json<Set>, Fail> {
    let sql = r#"insert into deadlock_settings (id, "rankedWeight", "unrankedWeight", "brawlWeight", "updatedById",
            "updatedAt") values (1, $1, $2, $3, $4, $5)
        on conflict (id) do update set "rankedWeight" = $1, "unrankedWeight" = $2, "brawlWeight" = $3,
            "updatedById" = $4, "updatedAt" = $5"#;
    let args: [&dyn Arg; 5] = [&weights.ranked, &weights.unranked, &weights.brawl, &ctx.me()?.id, &At::now()];
    ctx.db.all("deadlockSettings.save", sql, &args).await?;
    ctx.cache.drop_tag(TAG).await;
    Ok(Json(Set { ok: true, weights }))
}

// ── Reading members' builds ──

/// A build `b` and its owner.
fn builds_from() -> String {
    format!(
        r#"select b.slug, b."heroId", b.name, b.visibility::text, b.source,
            coalesce(b."itemIds", '{{}}'), b."saveCount", b."moderatedAt" is not null, b."updatedAt", {}
            from deadlock_build b join {} on u.id = b."ownerId""#,
        people::COLUMNS,
        people::FROM
    )
}
const OWNER: usize = 9;

/// Seconds since 1970.
fn seconds(at: At) -> i64 {
    at.0.div_euclid(1000)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
    slug: String,
    hero_id: i32,
    name: String,
    visibility: String,
    source: String,
    items: Vec<i64>,
    save_count: i32,
    owner_name: String,
    owner_handle: Option<String>,
    removed: bool,
    updated_at: i64,
}

fn summary(ctx: &Ctx, row: &tokio_postgres::Row) -> Result<Summary, Fail> {
    let owner = Person::read(&ctx.app, row, OWNER)?;
    let mut items: Vec<i64> = row.try_get(5)?;
    items.truncate(8);
    Ok(Summary {
        slug: row.try_get(0)?,
        hero_id: row.try_get(1)?,
        name: row.try_get(2)?,
        visibility: row.try_get(3)?,
        source: row.try_get(4)?,
        items,
        save_count: row.try_get(6)?,
        removed: row.try_get(7)?,
        updated_at: seconds(row.try_get(8)?),
        owner_name: owner.name.unwrap_or_else(|| "Member".to_owned()),
        owner_handle: owner.handle,
    })
}

fn summaries(ctx: &Ctx, rows: &[tokio_postgres::Row]) -> Result<Vec<Summary>, Fail> {
    rows.iter().map(|row| summary(ctx, row)).collect()
}

/// `notBannedWhere` of the owner.
fn not_banned(now: &str) -> String {
    format!(r#"(u."bannedUntil" is null or u."bannedUntil" <= {now})"#)
}

/// `linkedAccountId`: the account of the member's Steam sign-in.
async fn linked(ctx: &Ctx, me: &str) -> Result<Option<i64>, Fail> {
    const BASE: i64 = 76_561_197_960_265_728;
    let sql = r#"select "accountId" from account where "userId" = $1 and "providerId" = 'steam' order by id limit 1"#;
    let Some(row) = ctx.db.one("account.steam", sql, &[&me.to_owned()]).await? else { return Ok(None) };
    let id: String = row.try_get(0)?;
    let id = Some(id).filter(|id| id.len() == 17 && id.bytes().all(|b| b.is_ascii_digit()));
    Ok(id.and_then(|id| id.parse::<i64>().ok()).map(|id| id - BASE).filter(|n| *n > 0 && *n <= MOST_ACCOUNT))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Mine {
    mine: Vec<Summary>,
    saved: Vec<Summary>,
    account_id: Option<i64>,
}

async fn my_builds(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let own = format!(r#"{} where b."ownerId" = $1 order by b."updatedAt" desc, b.id desc limit 200"#, builds_from());
    let hidden = visible::hidden(&ctx.app, Some(&me)).await;
    let mut saved = Sql::new(&builds_from());
    let (who, now) = (saved.arg(me.clone()), saved.arg(At::now()));
    saved.push(&format!(
        r#" join deadlock_build_save s on s."buildId" = b.id and s."userId" = {who}
            where b."moderatedAt" is null and b.visibility::text <> 'PRIVATE' and {}"#,
        not_banned(&now)
    ));
    visible::not_by_column(&mut saved, r#"b."ownerId""#, hidden);
    saved.push(r#" order by s."createdAt" desc limit 200"#);
    let args: [&dyn Arg; 1] = [&me];
    let (own, saved, account_id) = tokio::try_join!(
        ctx.db.all("deadlockBuild.mine", &own, &args),
        saved.all(&ctx.db, "deadlockBuild.saved"),
        linked(&ctx, &me),
    )?;
    let body = Mine { mine: summaries(&ctx, &own)?, saved: summaries(&ctx, &saved)?, account_id };
    Ok(Reply::json(&body)?.header(header::CACHE_CONTROL, "private, no-store"))
}

#[derive(Serialize)]
struct Origin {
    slug: String,
    name: String,
}

#[derive(Serialize)]
struct Owner {
    id: String,
    name: String,
    handle: Option<String>,
    image: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MemberBuild {
    id: String,
    slug: String,
    hero_id: i32,
    name: String,
    description: String,
    phases: Any,
    ability_order: Vec<i64>,
    visibility: String,
    source: String,
    game_build_id: Option<i32>,
    game_version: Option<i32>,
    save_count: i32,
    fork_count: i32,
    fork_of: Option<Origin>,
    owner: Owner,
    mine: bool,
    saved: bool,
    removed: bool,
    created_at: i64,
    updated_at: i64,
}

async fn member_build(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = ctx.member().map(|user| user.id.clone());
    let viewer = me.clone().unwrap_or_default();
    let found = readable(&ctx, &viewer).await?;
    let sql = format!(
        r#"select b.id, b.slug, b."heroId", b.name, b.description, b.phases, coalesce(b."abilityOrder", '{{}}'),
            b.visibility::text, b.source, b."gameBuildId", b."gameVersion", b."saveCount", b."forkCount",
            b."createdAt", b."updatedAt",
            exists (select 1 from deadlock_build_save s where s."buildId" = b.id and s."userId" = $2), {}
            from deadlock_build b join {} on u.id = b."ownerId" where b.id = $1"#,
        people::COLUMNS,
        people::FROM
    );
    let row = ctx.db.one("deadlockBuild.byId", &sql, &[&found.id, &viewer]).await?;
    let row = row.ok_or_else(|| Fail::broke("the build went"))?;
    let fork_of = match &found.fork_of {
        Some(origin) => {
            let sql = r#"select slug, name from deadlock_build where id = $1
                and ("ownerId" = $2 or (visibility::text <> 'PRIVATE' and "moderatedAt" is null))"#;
            match ctx.db.one("deadlockBuild.origin", sql, &[origin, &viewer]).await? {
                Some(row) => Some(Origin { slug: row.try_get(0)?, name: row.try_get(1)? }),
                None => None,
            }
        }
        None => None,
    };
    let owner = Person::read(&ctx.app, &row, 16)?;
    let phases: Any = row.try_get(5)?;
    let build = MemberBuild {
        id: row.try_get(0)?,
        slug: row.try_get(1)?,
        hero_id: row.try_get(2)?,
        name: row.try_get(3)?,
        description: row.try_get(4)?,
        phases: if phases.as_array().is_some() { phases } else { Any::Array(Vec::new()) },
        ability_order: row.try_get(6)?,
        visibility: row.try_get(7)?,
        source: row.try_get(8)?,
        game_build_id: row.try_get(9)?,
        game_version: row.try_get(10)?,
        save_count: row.try_get(11)?,
        fork_count: row.try_get(12)?,
        fork_of,
        owner: Owner {
            id: owner.id,
            name: owner.name.unwrap_or_else(|| "Member".to_owned()),
            handle: owner.handle,
            image: owner.image,
        },
        mine: me.as_deref() == Some(found.owner.as_str()),
        saved: me.is_some() && row.try_get(15)?,
        removed: found.removed,
        created_at: seconds(row.try_get(13)?),
        updated_at: seconds(row.try_get(14)?),
    };
    Ok(Reply::json(&build)?.header(header::CACHE_CONTROL, "private, no-store"))
}

struct Listing {
    hero: Option<i64>,
    newest: bool,
    words: bool,
    author: Option<String>,
    start: i64,
}

impl Input for Listing {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let query = given.query;
        Ok(Listing {
            hero: query.integer("hero", 1..=100_000)?,
            newest: query.one_of("sort", &["top", "new"])? == Some("new"),
            words: query.trimmed("q", 0..=60)?.is_some_and(|q| !q.is_empty()),
            author: query.trimmed("author", 1..=40)?.map(str::to_owned),
            start: query.integer("start", 0..=2_400)?.unwrap_or(0),
        })
    }
}

#[derive(Serialize)]
struct Listed {
    builds: Vec<Summary>,
    next: Option<i64>,
}

async fn community(ctx: Ctx, asked: Listing) -> Result<Reply, Fail> {
    if asked.words {
        return Err(Fail::Node);
    }
    let me = ctx.member().map(|user| user.id.clone());
    let hidden = visible::hidden(&ctx.app, me.as_deref()).await;
    let mut sql = Sql::new(&builds_from());
    let now = sql.arg(At::now());
    sql.push(&format!(r#" where b.visibility::text = 'PUBLIC' and b."moderatedAt" is null and {}"#, not_banned(&now)));
    if let Some(author) = asked.author {
        let author = sql.arg(author);
        sql.push(&format!(r#" and b."ownerId" = {author}"#));
    }
    visible::not_by_column(&mut sql, r#"b."ownerId""#, hidden);
    if let Some(hero) = asked.hero {
        let hero = sql.arg(hero as i32);
        sql.push(&format!(r#" and b."heroId" = {hero}"#));
    }
    let order = if asked.newest { "" } else { r#"b."saveCount" desc, "# };
    sql.push(&format!(r#" order by {order}b."updatedAt" desc, b.id desc limit 25 offset {}"#, asked.start));
    let rows = sql.all(&ctx.db, "deadlockBuild.community").await?;
    let builds = summaries(&ctx, &rows[..rows.len().min(24)])?;
    let next = (rows.len() > 24).then_some(asked.start + 24);
    Ok(Reply::json(&Listed { builds, next })?.header(header::CACHE_CONTROL, "private, max-age=30"))
}
