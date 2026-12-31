//! What a member works toward, and their achievements beside another's (`lib/achievements/**`).

use std::collections::HashMap;

use http::{Method, header};
use serde::Serialize;

use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, Json as Any};
use crate::limit::{READ, WRITE};
use crate::reply::{Json, Reply};

/// `MAX_TRACKED`.
const MOST_TRACKED: i64 = 5;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/achievements/tracked", tracked).limit(READ),
        endpoint(Method::PUT, "/api/achievements/tracked/$achievementId", track).limit(WRITE),
        endpoint(Method::DELETE, "/api/achievements/tracked/$achievementId", untrack).limit(WRITE),
        endpoint(Method::GET, "/api/achievements/compare", compare).limit(READ),
    ]
}

#[derive(Serialize)]
struct Tracked {
    max: i64,
    tracked: Vec<String>,
    rarity: Any,
}

async fn rarity(ctx: &Ctx) -> Result<Vec<(String, f64)>, Fail> {
    let sql = r#"select "achievementId"::text, pct from achievement_rarity"#;
    let rows = ctx.db.all("achievementRarity.all", sql, &[]).await?;
    rows.iter().map(|row| Ok((row.try_get(0)?, row.try_get(1)?))).collect()
}

async fn list(ctx: &Ctx) -> Result<Tracked, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"select "achievementId"::text from achievement_track where "userId" = $1
        order by "createdAt", "achievementId""#;
    let args: [&dyn crate::db::Arg; 1] = [me];
    let (rows, rarity) = tokio::try_join!(ctx.db.all("achievementTrack.own", sql, &args), rarity(ctx))?;
    Ok(Tracked {
        max: MOST_TRACKED,
        tracked: rows.iter().map(|row| row.try_get(0)).collect::<Result<_, _>>()?,
        // A number that JSON has no word for is written `null`, as Node writes it.
        rarity: Any::Object(rarity.into_iter().map(|(id, pct)| (id, Any::Number(pct))).collect()),
    })
}

async fn tracked(ctx: Ctx, (): ()) -> Result<Json<Tracked>, Fail> {
    Ok(Json(list(&ctx).await?))
}

async fn track(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let id = ctx.param("achievementId").to_owned();
    // A secret is "unknown": tracking one would say that it is there.
    if !ctx.build.achievements.iter().any(|def| def.id == id && !def.secret) {
        return Ok(Reply::error(404, "Achievement not found"));
    }
    #[derive(Serialize)]
    struct Coded<'a> {
        error: &'a str,
        code: &'a str,
    }
    let refused = |error: &str, code: &str| Ok(Reply::json(&Coded { error, code })?.status(http::StatusCode::CONFLICT));

    let tx = ctx.db.begin().await?;
    // Two at four must not both get in.
    let lock = "select pg_advisory_xact_lock(hashtextextended($1, 0))";
    tx.all("achievementTrack.lock", lock, &[&format!("achievement-track:{me}")]).await?;
    let sql = r#"select "unlockedAt" from user_achievement where "userId" = $1 and "achievementId" = $2"#;
    let row = tx.one("userAchievement.one", sql, &[&me, &id]).await?;
    if row.map_or(Ok(None), |row| row.try_get::<_, Option<At>>(0))?.is_some() {
        return refused("That achievement is already unlocked", "unlocked");
    }
    let sql = r#"select 1 from achievement_track where "userId" = $1 and "achievementId" = $2"#;
    if tx.one("achievementTrack.one", sql, &[&me, &id]).await?.is_none() {
        let sql = r#"select count(*) from achievement_track where "userId" = $1"#;
        let row = tx.one("achievementTrack.count", sql, &[&me]).await?;
        if row.map_or(Ok(0), |row| row.try_get::<_, i64>(0))? >= MOST_TRACKED {
            return refused(&format!("You can track at most {MOST_TRACKED} achievements"), "limit");
        }
        let sql = r#"insert into achievement_track ("userId", "achievementId") values ($1, $2)"#;
        tx.all("achievementTrack.create", sql, &[&me, &id]).await?;
    }
    tx.commit().await?;
    Reply::json(&list(&ctx).await?)
}

async fn untrack(ctx: Ctx, (): ()) -> Result<Json<Tracked>, Fail> {
    let sql = r#"delete from achievement_track where "userId" = $1 and "achievementId" = $2"#;
    ctx.db.all("achievementTrack.delete", sql, &[&ctx.me()?.id, &ctx.param("achievementId")]).await?;
    Ok(Json(list(&ctx).await?))
}

/// `HANDLE_OR_ID`, after a trim.
struct With(String);

impl Input for With {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let text = js::trim(given.query.last("with").ok_or(Invalid::Query)?);
        let shape = (1..=64).contains(&text.len())
            && text.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-'));
        if shape { Ok(With(text.to_owned())) } else { Err(Invalid::Query) }
    }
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

#[derive(Serialize, Clone, Copy, Default)]
#[serde(rename_all = "camelCase")]
struct Side {
    unlocked: bool,
    unlocked_at: Option<At>,
    progress: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Line {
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

#[derive(Serialize)]
struct Compared {
    you: Member,
    them: Member,
    rows: Vec<Line>,
}

async fn states(ctx: &Ctx, member: &str) -> Result<HashMap<String, (i32, Option<At>)>, Fail> {
    let sql = r#"select "achievementId"::text, progress, "unlockedAt" from user_achievement where "userId" = $1"#;
    let rows = ctx.db.all("userAchievement.ofMember", sql, &[&member]).await?;
    rows.iter().map(|row| Ok((row.try_get(0)?, (row.try_get(1)?, row.try_get(2)?)))).collect()
}

async fn compare(ctx: Ctx, With(with): With) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let none = || Reply::error(404, "No one to compare with");
    let select = r#"select u.id, coalesce(up."displayName", u.name), u.handle,
        coalesce(up."customImage", u.image), u."bannedUntil", u."deletionScheduledAt"
        from "user" u left join user_profile up on up."userId" = u.id"#;
    let (by_id, by_name) = (format!("{select} where u.id = $1"), format!("{select} where u.id = $1 or u.handle = $1"));
    let (mine_args, their_args): ([&dyn crate::db::Arg; 1], [&dyn crate::db::Arg; 1]) = ([&me], [&with]);
    let (viewer, other) = tokio::try_join!(
        ctx.db.one("user.compareSelf", &by_id, &mine_args),
        ctx.db.all("user.compareWith", &by_name, &their_args),
    )?;
    let (Some(viewer), Some(other)) = (viewer, other.into_iter().next()) else { return Ok(none()) };
    let them: String = other.try_get(0)?;
    // Unknown, blocked, banned, leaving and oneself all answer the same.
    if them == me
        || other.try_get::<_, Option<At>>(5)?.is_some()
        || other.try_get::<_, Option<At>>(4)?.is_some_and(|until| until > At::now())
    {
        return Ok(none());
    }
    let sql = r#"select 1 from user_block where ("blockerId" = $1 and "blockedId" = $2)
        or ("blockerId" = $2 and "blockedId" = $1) limit 1"#;
    if ctx.db.one("userBlock.pair", sql, &[&me, &them]).await?.is_some() {
        return Ok(none());
    }
    let (mine, theirs, rarity) = tokio::try_join!(states(&ctx, &me), states(&ctx, &them), rarity(&ctx))?;
    let rarity: HashMap<String, f64> = rarity.into_iter().collect();

    let side = |states: &HashMap<String, (i32, Option<At>)>, id: &str, target: f64| {
        let (progress, unlocked_at) = states.get(id).copied().unwrap_or_default();
        Side { unlocked: unlocked_at.is_some(), unlocked_at, progress: f64::from(progress).min(target) }
    };
    let mut rows = Vec::new();
    let (mut mine_unlocked, mut their_unlocked) = (0, 0);
    for def in &ctx.build.achievements {
        let (you, their) = (side(&mine, &def.id, def.target), side(&theirs, &def.id, def.target));
        mine_unlocked += usize::from(you.unlocked);
        their_unlocked += usize::from(their.unlocked);
        // A secret nobody has is not a row at all.
        if def.secret && !you.unlocked && !their.unlocked {
            continue;
        }
        let masked = def.secret && !you.unlocked;
        let bucket = match (you.unlocked, their.unlocked) {
            (true, true) => "both",
            (true, false) => "you",
            (false, true) => "them",
            (false, false) => "neither",
        };
        let shown = |text: &String| if masked { String::new() } else { text.clone() };
        rows.push(Line {
            id: def.id.clone(),
            masked,
            name: shown(&def.name),
            description: shown(&def.description),
            icon: shown(&def.icon),
            tier: (!masked).then(|| def.tier.clone()),
            category: def.category.clone(),
            target: def.target,
            rarity: rarity.get(&def.id).copied().filter(|pct| !masked && pct.is_finite()),
            you,
            them: their,
            bucket,
            trackable: bucket == "them" && !def.secret,
        });
    }
    let total = ctx.build.achievements.len();
    let member = |row: &tokio_postgres::Row, unlocked: usize| -> Result<Member, Fail> {
        Ok(Member {
            id: row.try_get(0)?,
            name: row.try_get(1)?,
            handle: row.try_get(2)?,
            image: row.try_get(3)?,
            unlocked,
            total,
        })
    };
    let compared = Compared { you: member(&viewer, mine_unlocked)?, them: member(&other, their_unlocked)?, rows };
    Ok(Reply::json(&compared)?.header(header::CACHE_CONTROL, "private, no-store"))
}
