//! What a member has asked to hear of, and why a tag is everywhere (`lib/discovery`).

use http::{Method, header};
use serde::{Deserialize, Serialize};

use crate::App;
use crate::cache::Keep;
use crate::db::Arg;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, Cut, DAY};
use crate::limit::{READ, WRITE};
use crate::people;
use crate::reply::Reply;
use crate::valid::{boolean, object};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/discovery/trending/$tag", trending).for_whom(Who::Unasked).limit(READ),
        endpoint(Method::GET, "/api/discovery/memories", memories).limit(READ),
        endpoint(Method::PUT, "/api/discovery/memories", set_memories).limit(WRITE),
        endpoint(Method::GET, "/api/discovery/today", today).for_whom(Who::Unasked).limit(READ),
        endpoint(Method::GET, "/api/discovery/alerts", alerts).limit(READ),
        endpoint(Method::GET, "/api/discovery/watch", watch).limit(READ),
    ]
}

/// A member's own answer that not even their browser keeps.
fn own<T: Serialize>(value: &T) -> Result<Reply, Fail> {
    Ok(Reply::json(value)?.header(header::CACHE_CONTROL, "private, no-store"))
}

/// Why a tag is trending, as Node keeps it.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Trending {
    tag: String,
    first_seen: At,
    last24h: i64,
    baseline_per_day: f64,
    /// None while there was nothing to grow from.
    growth_pct: Option<f64>,
    starters: Vec<Starter>,
}

/// One of the first posts of the surge.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Starter {
    id: String,
    snippet: Cut,
    author: String,
    href: String,
    created_at: At,
}

async fn trending(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let tag = js::trim(ctx.param("tag")).to_lowercase();
    let tag = js::head(tag.strip_prefix('#').unwrap_or(&tag), 50);
    let not_found = || Reply::error(404, "Not found").into();
    if tag.is_empty() {
        return Err(not_found());
    }
    let key = format!("discovery:why:{tag}");
    let why = ctx.cache.get(&key, Keep::ms(600_000), async || why_trending(&ctx, tag).await).await?;
    let why: &Trending = Option::as_ref(&why).ok_or_else(not_found)?;
    Ok(Reply::json(why)?.header(header::CACHE_CONTROL, "public, max-age=300"))
}

async fn why_trending(app: &App, tag: &str) -> Result<Option<Trending>, Fail> {
    let sql = r#"select id, "createdAt" from hashtag where tag = $1"#;
    let Some(row) = app.db.one("hashtag.byTag", sql, &[&tag]).await? else { return Ok(None) };
    let (id, first_seen): (String, At) = (row.try_get(0)?, row.try_get(1)?);
    let now = At::now();
    let counts = r#"select count(*) filter (where "createdAt" >= $2), count(*) filter (where "createdAt" < $2)
        from post_hashtag where "hashtagId" = $1 and "createdAt" >= $3"#;
    // The first of the surge, and of those the posts that a stranger may read: the snippet is text for anybody.
    let first = r#"select p.id, p.content, p."contentWarning", p."createdAt", p."userId" from rmheet p
        where p.id = any(array(select "rmheetId" from post_hashtag where "hashtagId" = $1 and "createdAt" >= $2
                order by "createdAt", id limit 12))
            and p.audience = 'PUBLIC' and p."deletedAt" is null and p."communityId" is null
            and (p."unlockPrice" is null or p."unlockPrice" = 0)
        order by p."createdAt", p.id limit 3"#;
    let (day, week, surge) = (now.plus(-DAY), now.plus(-8 * DAY), first_seen.max(now.plus(-7 * DAY)));
    let counts_args: [&dyn Arg; 3] = [&id, &day, &week];
    let first_args: [&dyn Arg; 2] = [&id, &surge];
    let (counts, first) = tokio::try_join!(
        app.db.one("postHashtag.lately", counts, &counts_args),
        app.db.all("rmheet.firstOfTag", first, &first_args),
    )?;
    let counts = counts.ok_or_else(|| Fail::broke("nothing was counted"))?;
    let (last24h, week): (i64, i64) = (counts.try_get(0)?, counts.try_get(1)?);
    let round = |x: f64| (x + 0.5).floor();
    let baseline_per_day = round(week as f64 / 7.0 * 10.0) / 10.0;
    let grown = (last24h as f64 - baseline_per_day) / baseline_per_day * 100.0;
    let authors = first.iter().map(|row| Ok(row.try_get(4)?)).collect::<Result<Vec<String>, Fail>>()?;
    let people = people::fresh(app, &authors).await?;
    let starter = |(row, author): (&tokio_postgres::Row, &String)| {
        let author = people.get(author).ok_or_else(|| Fail::broke("a post without its author"))?;
        let (id, text, warning): (String, String, Option<String>) = (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?);
        // What is behind a warning is not shown here, where nobody can agree to see it.
        let warning = warning.as_deref().map(js::trim).filter(|warning| !warning.is_empty());
        let text = warning.map_or(text, |warning| format!("Content warning: {warning}"));
        let handle = author.handle.as_ref();
        Ok(Starter {
            snippet: Cut::at(&js::one_line(&text), 140)?,
            author: author.name.as_ref().or(handle).map_or("Someone", |name| name).to_owned(),
            href: format!("/u/{}/post/{id}", handle.unwrap_or(&author.id)),
            created_at: row.try_get(3)?,
            id,
        })
    };
    Ok(Some(Trending {
        tag: tag.to_owned(),
        first_seen,
        last24h,
        baseline_per_day,
        growth_pct: (baseline_per_day > 0.0).then(|| round(grown)),
        starters: first.iter().zip(&authors).map(starter).collect::<Result<_, Fail>>()?,
    }))
}

#[derive(Serialize)]
struct Enabled {
    enabled: bool,
}

/// Whether they want to hear of what they wrote on this day in other years.
async fn memories(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = r#"select 1 from memories_opt_in where "userId" = $1"#;
    own(&Enabled { enabled: ctx.db.one("memoriesOptIn.own", sql, &[&ctx.me()?.id]).await?.is_some() })
}

#[derive(Serialize)]
struct Alerts {
    alerts: Vec<Alert>,
}

#[derive(Serialize)]
struct Alert {
    id: String,
    query: String,
}

/// The words they want to be told of.
async fn alerts(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = r#"select id, coalesce(query, '') from custom_feed where "ownerId" = $1 and kind = 'alert'
        order by "createdAt", id limit 10"#;
    let rows = ctx.db.all("customFeed.alerts", sql, &[&ctx.me()?.id]).await?;
    let alerts = rows.iter().map(|row| Ok(Alert { id: row.try_get(0)?, query: row.try_get(1)? }));
    own(&Alerts { alerts: alerts.collect::<Result<_, Fail>>()? })
}

struct Watched {
    kind: &'static str,
    target: String,
}

impl Input for Watched {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let kind = given.query.one_of("kind", &["community", "build", "market"])?.ok_or(Invalid::Query)?;
        let target = given.query.trimmed("targetId", 1..=200)?.ok_or(Invalid::Query)?.to_owned();
        Ok(Watched { kind, target })
    }
}

#[derive(Serialize)]
struct Level {
    level: String,
}

async fn watch(ctx: Ctx, watched: Watched) -> Result<Reply, Fail> {
    let sql = r#"select level from watch where "userId" = $1 and kind = $2 and "targetId" = $3"#;
    let row = ctx.db.one("watch.level", sql, &[&ctx.me()?.id, &watched.kind, &watched.target]).await?;
    let level = row.map(|row| row.try_get::<_, String>(0)).transpose()?;
    let level = level.filter(|level| matches!(level.as_str(), "all" | "important"));
    own(&Level { level: level.unwrap_or_else(|| "nothing".to_owned()) })
}

struct NewMemories(bool);

impl Input for NewMemories {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(NewMemories(object(given.body)?.must("enabled", boolean)?))
    }
}

async fn set_memories(ctx: Ctx, NewMemories(enabled): NewMemories) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let sql = match enabled {
        true => {
            r#"insert into memories_opt_in ("userId") values ($1) on conflict ("userId") do nothing returning "userId""#
        }
        false => r#"delete from memories_opt_in where "userId" = $1 returning "userId""#,
    };
    ctx.db.all("memoriesOptIn.set", sql, &[me]).await?;
    Reply::json(&Enabled { enabled })
}

/// The day's digest, as a job made it. Where there is none yet, Node makes it as it answers.
async fn today(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let load = async || {
        let sql = "select payload from daily_digest_snapshot order by day desc limit 1";
        let row = ctx.db.one("dailyDigestSnapshot.latest", sql, &[]).await?.ok_or(Fail::Node)?;
        Ok(row.try_get::<_, js::Json>(0)?)
    };
    let digest = ctx.cache.get("discovery:today", Keep::ms(5 * 60_000), load).await?;
    Ok(Reply::json(&*digest)?.header(header::CACHE_CONTROL, "public, max-age=300, s-maxage=600"))
}
