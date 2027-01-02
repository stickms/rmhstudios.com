//! A member's achievements beside another's, and the few they are working toward (`lib/achievements/compare.server.ts`,
//! `tracking.server.ts`). Anybody's own page is in `profile.rs`.

use std::collections::HashMap;

use http::{Method, header};
use serde::Serialize;

use crate::db::Arg;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, Json as Any};
use crate::limit::{READ, WRITE};
use crate::reply::{Json, Reply};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/achievements/compare", compare).limit(READ),
        endpoint(Method::GET, "/api/achievements/tracked", tracked).limit(READ),
        endpoint(Method::PUT, "/api/achievements/tracked/$achievementId", track).limit(WRITE),
        endpoint(Method::DELETE, "/api/achievements/tracked/$achievementId", untrack).limit(WRITE),
    ]
}

/// `MAX_TRACKED`.
const MOST_TRACKED: i64 = 5;

/// `compareQuery`: a handle or an id.
struct With(String);

impl Input for With {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let with = given.query.last("with").map(js::trim).ok_or(Invalid::Query)?;
        let fits = |c: u8| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.' | b'-');
        if !(1..=64).contains(&with.len()) || !with.bytes().all(fits) {
            return Err(Invalid::Query);
        }
        Ok(With(with.to_owned()))
    }
}

#[derive(Serialize)]
struct Comparison {
    you: Member,
    them: Member,
    rows: Vec<Compared>,
}

#[derive(Serialize)]
struct Member {
    id: String,
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
    unlocked: usize,
    total: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Side {
    unlocked: bool,
    unlocked_at: Option<At>,
    progress: f64,
}

#[derive(Serialize)]
struct Compared {
    id: String,
    masked: bool,
    name: String,
    description: String,
    icon: String,
    tier: Option<String>,
    category: String,
    target: f64,
    rarity: Option<f64>,
    you: Side,
    them: Side,
    bucket: &'static str,
    trackable: bool,
}

/// What `listAchievements` reads of a member: progress and the unlock, by achievement.
type States = HashMap<String, (i32, Option<At>)>;

async fn states(ctx: &Ctx, of: &str) -> Result<Option<States>, Fail> {
    let sql = r#"select id from "user" where id = $1 or handle = $1 limit 1"#;
    let Some(member) = ctx.db.one("user.byIdOrHandle", sql, &[&of]).await? else { return Ok(None) };
    let sql = r#"select "achievementId", progress, "unlockedAt" from user_achievement where "userId" = $1"#;
    let rows = ctx.db.all("userAchievement.ofMember", sql, &[&member.try_get::<_, String>(0)?]).await?;
    let states = rows.iter().map(|row| Ok((row.try_get(0)?, (row.try_get(1)?, row.try_get(2)?))));
    states.collect::<Result<_, Fail>>().map(Some)
}

/// The holder share of each achievement, in the order the table gives them.
async fn rarity(ctx: &Ctx) -> Result<Vec<(String, f64)>, Fail> {
    let sql = r#"select "achievementId", pct from achievement_rarity"#;
    let rows = ctx.db.all("achievementRarity.all", sql, &[]).await?;
    rows.iter().map(|row| Ok((row.try_get(0)?, row.try_get(1)?))).collect()
}

fn unlocked_of(ctx: &Ctx, states: &States) -> usize {
    ctx.build.achievements.iter().filter(|def| states.get(&def.id).is_some_and(|state| state.1.is_some())).count()
}

/// `compareAchievements`. Whoever is not there, blocked, banned, leaving or the reader is the same 404.
async fn compare(ctx: Ctx, With(with): With) -> Result<Reply, Fail> {
    let nobody = || Ok(Reply::error(404, "No one to compare with"));
    let me = &ctx.me()?.id;
    let columns = r#"u.id, coalesce(up."displayName", u.name), u.handle, coalesce(up."customImage", u.image),
        u."bannedUntil", u."deletionScheduledAt""#;
    let from = r#""user" u left join user_profile up on up."userId" = u.id"#;
    let mine = format!("select {columns} from {from} where u.id = $1");
    let theirs = format!("select {columns} from {from} where u.id = $1 or u.handle = $1 limit 1");
    let (mine_args, their_args): ([&dyn Arg; 1], [&dyn Arg; 1]) = ([me], [&with]);
    let (viewer, other) = tokio::try_join!(
        ctx.db.one("user.compareSelf", &mine, &mine_args),
        ctx.db.one("user.compareOther", &theirs, &their_args),
    )?;
    let (Some(viewer), Some(other)) = (viewer, other) else { return nobody() };
    let (viewer_id, other_id): (String, String) = (viewer.try_get(0)?, other.try_get(0)?);
    let (banned, leaving): (Option<At>, Option<At>) = (other.try_get(4)?, other.try_get(5)?);
    if other_id == viewer_id || leaving.is_some() || banned.is_some_and(|until| until > At::now()) {
        return nobody();
    }
    let blocked = r#"select 1 from user_block where ("blockerId" = $1 and "blockedId" = $2)
        or ("blockerId" = $2 and "blockedId" = $1) limit 1"#;
    if ctx.db.one("userBlock.pair", blocked, &[&viewer_id, &other_id]).await?.is_some() {
        return nobody();
    }
    let (mine, theirs, rarity) = tokio::try_join!(states(&ctx, &viewer_id), states(&ctx, &other_id), rarity(&ctx))?;
    let (Some(mine), Some(theirs)) = (mine, theirs) else { return nobody() };
    let rarity: HashMap<String, f64> = rarity.into_iter().collect();
    let member = |row: &tokio_postgres::Row, states: &States| -> Result<Member, Fail> {
        Ok(Member {
            id: row.try_get(0)?,
            name: row.try_get(1)?,
            handle: row.try_get(2)?,
            image: row.try_get(3)?,
            unlocked: unlocked_of(&ctx, states),
            total: ctx.build.achievements.len(),
        })
    };
    // `buildCompareRows`.
    let rows = ctx.build.achievements.iter().filter_map(|def| {
        let side = |states: &States| {
            let (progress, unlocked_at) = states.get(&def.id).copied().unwrap_or_default();
            let progress = if states.contains_key(&def.id) { f64::from(progress).min(def.target) } else { 0.0 };
            Side { unlocked: unlocked_at.is_some(), unlocked_at, progress }
        };
        let (you, them) = (side(&mine), side(&theirs));
        // A secret that neither has is not a row at all.
        if def.secret && !you.unlocked && !them.unlocked {
            return None;
        }
        let masked = def.secret && !you.unlocked;
        let bucket = match (you.unlocked, them.unlocked) {
            (true, true) => "both",
            (true, false) => "you",
            (false, true) => "them",
            (false, false) => "neither",
        };
        let shown = |text: &String| if masked { String::new() } else { text.clone() };
        Some(Compared {
            id: def.id.clone(),
            masked,
            name: shown(&def.name),
            description: shown(&def.description),
            icon: shown(&def.icon),
            tier: (!masked).then(|| def.tier.clone()),
            category: def.category.clone(),
            target: def.target,
            rarity: rarity.get(&def.id).copied().filter(|pct| !masked && pct.is_finite()),
            trackable: bucket == "them" && !def.secret,
            you,
            them,
            bucket,
        })
    });
    let found = Comparison { you: member(&viewer, &mine)?, them: member(&other, &theirs)?, rows: rows.collect() };
    Ok(Reply::json(&found)?.header(header::CACHE_CONTROL, "private, no-store"))
}

#[derive(Serialize)]
struct Tracked {
    max: i64,
    tracked: Vec<String>,
    rarity: Any,
}

/// `listTracked`.
async fn list(ctx: &Ctx) -> Result<Json<Tracked>, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"select "achievementId" from achievement_track where "userId" = $1 order by "createdAt" asc"#;
    let args: [&dyn Arg; 1] = [me];
    let (tracked, rarity) = tokio::try_join!(ctx.db.all("achievementTrack.own", sql, &args), rarity(ctx))?;
    Ok(Json(Tracked {
        max: MOST_TRACKED,
        tracked: tracked.iter().map(|row| Ok(row.try_get(0)?)).collect::<Result<_, Fail>>()?,
        rarity: Any::Object(rarity.into_iter().map(|(id, pct)| (id, Any::Number(pct))).collect()),
    }))
}

async fn tracked(ctx: Ctx, (): ()) -> Result<Json<Tracked>, Fail> {
    list(&ctx).await
}

/// `track`: the cap is counted under a lock of the member's own, so that two at four do not make six.
async fn track(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let id = ctx.param("achievementId");
    // A secret one is unknown: tracking it would say that it exists.
    if !ctx.build.achievements.iter().any(|def| def.id == id && !def.secret) {
        return Ok(Reply::error(404, "Achievement not found"));
    }
    let tx = ctx.db.begin().await?;
    let lock = format!("achievement-track:{me}");
    tx.all("achievementTrack.lock", "select pg_advisory_xact_lock(hashtextextended($1, 0))::text", &[&lock]).await?;
    let sql = r#"select "unlockedAt" from user_achievement where "userId" = $1 and "achievementId" = $2"#;
    let row = tx.one("userAchievement.unlockedAt", sql, &[me, &id]).await?;
    if row.map(|row| row.try_get::<_, Option<At>>(0)).transpose()?.flatten().is_some() {
        tx.commit().await?;
        return Ok(refusal("That achievement is already unlocked", "unlocked"));
    }
    let sql = r#"select 1 from achievement_track where "userId" = $1 and "achievementId" = $2"#;
    if tx.one("achievementTrack.one", sql, &[me, &id]).await?.is_none() {
        let sql = r#"select count(*) from achievement_track where "userId" = $1"#;
        let count = tx.one("achievementTrack.count", sql, &[me]).await?;
        let count: i64 = count.map(|row| row.try_get(0)).transpose()?.unwrap_or(0);
        if count >= MOST_TRACKED {
            tx.commit().await?;
            return Ok(refusal("You can track at most 5 achievements", "limit"));
        }
        let sql = r#"insert into achievement_track ("userId", "achievementId") values ($1, $2)"#;
        tx.all("achievementTrack.create", sql, &[me, &id]).await?;
    }
    tx.commit().await?;
    Reply::json(&list(&ctx).await?.0)
}

fn refusal(error: &str, code: &str) -> Reply {
    Reply::code(409, code, error)
}

async fn untrack(ctx: Ctx, (): ()) -> Result<Json<Tracked>, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"delete from achievement_track where "userId" = $1 and "achievementId" = $2"#;
    ctx.db.all("achievementTrack.delete", sql, &[me, &ctx.param("achievementId")]).await?;
    list(&ctx).await
}
