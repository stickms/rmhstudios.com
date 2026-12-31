//! Smaller things of the desk: its headline counts, a Log's saved versions, who an email could go to and what was sent,
//! and a new season of forecasts. Sending an email goes through the queue, and stays Node's.

use http::{Method, StatusCode, header};
use serde::Serialize;

use super::saves::is_datetime;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At, DAY};
use crate::limit::{READ, WRITE};
use crate::reply::Reply;
use crate::valid::{No, array, object, text, trimmed};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/admin/analytics", analytics),
        endpoint(Method::GET, "/api/admin/blog/$slug/revisions", revisions).limit(READ),
        endpoint(Method::GET, "/api/admin/blog/$slug/revisions/$id", revision).limit(READ),
        endpoint(Method::GET, "/api/admin/email/users", recipients),
        endpoint(Method::GET, "/api/admin/email/campaigns", campaigns),
        endpoint(Method::POST, "/api/admin/forecasting/seasons", create_season).limit(WRITE),
    ]
    .into_iter()
    .map(|endpoint| endpoint.for_whom(Who::Admin))
    .collect()
}

#[derive(Serialize)]
struct Users {
    total: i64,
    new7: i64,
    new30: i64,
    active7: i64,
}

#[derive(Serialize)]
struct Content {
    posts: i64,
    posts7: i64,
    comments: i64,
    builds: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Moderation {
    pending_reports: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Economy {
    coins_in_circulation: f64,
}

#[derive(Serialize)]
struct Posted {
    day: String,
    count: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Analytics {
    users: Users,
    content: Content,
    moderation: Moderation,
    economy: Economy,
    posts_per_day: Vec<Posted>,
}

async fn analytics(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let now = At::now();
    let (week, month, fortnight) = (now.plus(-7 * DAY), now.plus(-30 * DAY), now.plus(-14 * DAY));
    let sql = r#"select (select count(*) from "user"),
        (select count(*) from "user" where "createdAt" >= $1),
        (select count(*) from "user" where "createdAt" >= $2),
        (select count(*) from rmheet where "deletedAt" is null),
        (select count(*) from rmheet where "deletedAt" is null and "createdAt" >= $1),
        (select count(*) from rmheet_comment where "deletedAt" is null),
        (select count(*) from user_build),
        (select count(distinct "userId") from rmheet where "createdAt" >= $1),
        (select count(*) from content_report where status::text in ('PENDING', 'REVIEWING')),
        (select coalesce(sum(coins), 0)::float8 from user_profile)"#;
    let counts = ctx.db.one("analytics.counts", sql, &[&week, &month]).await?;
    let counts = counts.ok_or_else(|| Fail::broke("no counts"))?;
    let sql = r#"select to_char(date_trunc('day', "createdAt"), 'YYYY-MM-DD') as day, count(*) from rmheet
        where "createdAt" >= $1 and "deletedAt" is null group by 1 order by 1"#;
    let mut posts_per_day = Vec::new();
    for row in ctx.db.all("analytics.posts", sql, &[&fortnight]).await? {
        posts_per_day.push(Posted { day: row.try_get(0)?, count: row.try_get(1)? });
    }
    Reply::json(&Analytics {
        users: Users {
            total: counts.try_get(0)?,
            new7: counts.try_get(1)?,
            new30: counts.try_get(2)?,
            active7: counts.try_get(7)?,
        },
        content: Content {
            posts: counts.try_get(3)?,
            posts7: counts.try_get(4)?,
            comments: counts.try_get(5)?,
            builds: counts.try_get(6)?,
        },
        moderation: Moderation { pending_reports: counts.try_get(8)? },
        economy: Economy { coins_in_circulation: counts.try_get(9)? },
        posts_per_day,
    })
}

// --- a Log's versions ----------------------------------------------------------------------------------------------

async fn post_of(ctx: &Ctx) -> Result<Option<String>, Fail> {
    let sql = "select id from blog_post where slug = $1";
    let row = ctx.db.one("blogPost.bySlug", sql, &[&ctx.param("slug")]).await?;
    Ok(row.map(|row| row.try_get(0)).transpose()?)
}

/// `wordCount`: the runs of what is no space.
fn words(text: &str) -> i64 {
    text.split(js::is_space).filter(|word| !word.is_empty()).count() as i64
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Version {
    id: String,
    created_at: At,
    author_name: Option<String>,
    title: String,
    word_delta: i64,
}

#[derive(Serialize)]
struct Versions {
    revisions: Vec<Version>,
}

async fn revisions(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let Some(post) = post_of(&ctx).await? else { return Ok(Reply::error(404, "Post not found")) };
    let sql = r#"select r.id, r."createdAt", case when u.id is not null then coalesce(u.name, '') end, r.title,
        r.content from blog_post_revision r left join "user" u on u.id = r."authorId" where r."postId" = $1
        order by r.id desc limit 50"#;
    let rows = ctx.db.all("blogPostRevision.of", sql, &[&post]).await?;
    let counts = rows.iter().map(|row| Ok(words(row.try_get(4)?))).collect::<Result<Vec<_>, Fail>>()?;
    let mut revisions = Vec::new();
    for (at, row) in rows.iter().enumerate() {
        revisions.push(Version {
            id: row.try_get::<_, i64>(0)?.to_string(),
            created_at: row.try_get(1)?,
            author_name: row.try_get(2)?,
            title: row.try_get(3)?,
            word_delta: counts[at] - counts.get(at + 1).copied().unwrap_or(0),
        });
    }
    Ok(Reply::json(&Versions { revisions })?.header(header::CACHE_CONTROL, "private, no-store"))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Saved {
    id: String,
    created_at: At,
    author_name: Option<String>,
    title: String,
    description: String,
    tags: Vec<String>,
    content: String,
}

#[derive(Serialize)]
struct One {
    revision: Saved,
}

async fn revision(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let gone = || Ok(Reply::error(404, "Not found"));
    let typed = ctx.param("id");
    let digits = (1..=18).contains(&typed.len()) && typed.bytes().all(|b| b.is_ascii_digit());
    let Some(id) = digits.then(|| typed.parse::<i64>().ok()).flatten() else { return gone() };
    let Some(post) = post_of(&ctx).await? else { return gone() };
    let sql = r#"select r."createdAt", case when u.id is not null then coalesce(u.name, '') end, r.title,
        r.description, coalesce(r.tags, '{}'), r.content from blog_post_revision r
        left join "user" u on u.id = r."authorId" where r.id = $1 and r."postId" = $2"#;
    let Some(row) = ctx.db.one("blogPostRevision.byId", sql, &[&id, &post]).await? else { return gone() };
    let revision = Saved {
        id: id.to_string(),
        created_at: row.try_get(0)?,
        author_name: row.try_get(1)?,
        title: row.try_get(2)?,
        description: row.try_get(3)?,
        tags: row.try_get(4)?,
        content: row.try_get(5)?,
    };
    Ok(Reply::json(&One { revision })?.header(header::CACHE_CONTROL, "private, no-store"))
}

// --- email ---------------------------------------------------------------------------------------------------------

#[derive(Serialize)]
struct Recipient {
    id: String,
    name: Option<String>,
    handle: Option<String>,
    email: String,
    image: Option<String>,
}

#[derive(Serialize)]
struct Recipients {
    users: Vec<Recipient>,
}

struct Sought(String);

impl Input for Sought {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        given.query.trimmed("q", 1..=100)?.map(|q| Sought(q.to_owned())).ok_or(Invalid::Query)
    }
}

async fn recipients(ctx: Ctx, Sought(q): Sought) -> Result<Reply, Fail> {
    let sql = r#"select u.id, coalesce(nullif(p."displayName", ''), nullif(u.name, ''), u.handle), u.handle, u.email,
        coalesce(p."customImage", u.image) from "user" u left join user_profile p on p."userId" = u.id
        where u."isBot" = false and (u.name ilike $1 or u.username ilike $1 or u.handle ilike $1 or u.email ilike $1)
        order by u."createdAt" desc, u.id desc limit 20"#;
    let mut users = Vec::new();
    for row in ctx.db.all("user.recipients", sql, &[&format!("%{q}%")]).await? {
        users.push(Recipient {
            id: row.try_get(0)?,
            name: row.try_get(1)?,
            handle: row.try_get(2)?,
            email: row.try_get(3)?,
            image: row.try_get(4)?,
        });
    }
    Reply::json(&Recipients { users })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Campaign {
    id: String,
    subject: String,
    category: String,
    audience_mode: String,
    status: String,
    total: i32,
    sent: i32,
    failed: i32,
    skipped: i32,
    duplicates: i32,
    throttled: i32,
    ignore_frequency_cap: bool,
    created_at: At,
    finished_at: Option<At>,
    author: Option<String>,
    can_resume: bool,
}

#[derive(Serialize)]
struct Campaigns {
    campaigns: Vec<Campaign>,
}

async fn campaigns(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = r#"select c.id, c.subject, c.category, coalesce(c.audience ->> 'mode', 'all'), c.status, c.total, c.sent,
        c.failed, c.skipped, c.duplicates, c.throttled, c."ignoreFrequencyCap", c."createdAt", c."finishedAt",
        coalesce(nullif(p."displayName", ''), nullif(u.name, ''), nullif(u.handle, '')),
        coalesce(c."lastBatchAt", c."createdAt")
        from email_campaign c join "user" u on u.id = c."authorId" left join user_profile p on p."userId" = u.id
        order by c."createdAt" desc, c.id limit 30"#;
    let now = At::now();
    let mut campaigns = Vec::new();
    for row in ctx.db.all("emailCampaign.latest", sql, &[]).await? {
        let status: String = row.try_get(4)?;
        let last: At = row.try_get(15)?;
        campaigns.push(Campaign {
            id: row.try_get(0)?,
            subject: row.try_get(1)?,
            category: row.try_get(2)?,
            audience_mode: row.try_get(3)?,
            total: row.try_get(5)?,
            sent: row.try_get(6)?,
            failed: row.try_get(7)?,
            skipped: row.try_get(8)?,
            duplicates: row.try_get(9)?,
            throttled: row.try_get(10)?,
            ignore_frequency_cap: row.try_get(11)?,
            created_at: row.try_get(12)?,
            finished_at: row.try_get(13)?,
            author: row.try_get(14)?,
            can_resume: status == "sending" && now.0 - last.0 >= 5 * 60_000,
            status,
        });
    }
    Reply::json(&Campaigns { campaigns })
}

// --- forecasting seasons -------------------------------------------------------------------------------------------

struct Season {
    title: String,
    dates: Option<(At, At)>,
    markets: Vec<String>,
}

impl Input for Season {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let moment = |name| {
            fields.maybe(name, |value| value.as_str().filter(|text| is_datetime(text)).and_then(At::parse).ok_or(No))
        };
        let (starts, ends) = (moment("startsAt")?, moment("endsAt")?);
        let dates = match (starts, ends) {
            (Some(starts), Some(ends)) if ends > starts => Some((starts, ends)),
            (None, None) => None,
            _ => return Err(Invalid::Body),
        };
        let market = |value| text(1..=40)(value).map(str::to_owned);
        Ok(Season {
            title: fields.must("title", trimmed(3..=80))?.to_owned(),
            dates,
            markets: fields.must("marketIds", array(1..=30, market))?,
        })
    }
}

/// `seasonWindowAt`: the site's season clock, 56 days a season since 7 July 2026.
fn current_season(now: At) -> (At, At) {
    let epoch = At::parse("2026-07-07T00:00:00Z").map_or(0, |at| at.0);
    let length = 56 * DAY;
    let number = ((now.0 - epoch).div_euclid(length) + 1).max(1);
    let start = epoch + (number - 1) * length;
    (At(start), At(start + length))
}

#[derive(Serialize)]
struct Made {
    id: String,
}

async fn create_season(ctx: Ctx, season: Season) -> Result<Reply, Fail> {
    let mut markets: Vec<String> = Vec::new();
    for market in season.markets {
        if !markets.contains(&market) {
            markets.push(market);
        }
    }
    let sql = r#"select count(*) from prediction where id = any($1)
        and status::text in ('OPEN', 'RESOLVED_YES', 'RESOLVED_NO')"#;
    let found = ctx.db.one("prediction.forSeason", sql, &[&markets]).await?;
    let found: i64 = found.map(|row| row.try_get(0)).transpose()?.unwrap_or(0);
    if usize::try_from(found).ok() != Some(markets.len()) {
        return Ok(Reply::error(400, "Every market must exist and be open or resolved"));
    }
    let (starts, ends) = season.dates.unwrap_or_else(|| current_season(At::now()));
    let id = id::cuid();
    let tx = ctx.db.begin().await?;
    let sql = r#"insert into prediction_season (id, title, "startsAt", "endsAt") values ($1, $2, $3, $4)"#;
    tx.all("predictionSeason.create", sql, &[&id, &season.title, &starts, &ends]).await?;
    let sql = r#"insert into prediction_season_market ("seasonId", "predictionId") select $1, unnest($2::text[])"#;
    tx.all("predictionSeasonMarket.create", sql, &[&id, &markets]).await?;
    tx.commit().await?;
    Ok(Reply::json(&Made { id })?.status(StatusCode::CREATED))
}
