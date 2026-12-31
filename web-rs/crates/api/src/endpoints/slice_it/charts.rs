//! Charts, their reviews, misses and revisions (`slice-it.charts*.server.ts`). Seeding, saving, publishing and ranking
//! run the linter and the rating and stay Node's.

use http::Method;
use serde::Serialize;
use tokio_postgres::Row;

use super::whole;
use crate::db::Sql;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::js::{At, Json};
use crate::limit::{Limit, READ, WRITE};
use crate::people::{self, Person};
use crate::reply::Reply;
use crate::valid::{integer, object, trimmed};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/slice-it/charts", list).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::GET, "/api/slice-it/charts/$id", chart).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::DELETE, "/api/slice-it/charts/$id", delete)
            .limit(Limit::new("slice-chart-del", 20.0, 60_000).by_member()),
        endpoint(Method::GET, "/api/slice-it/charts/$id/reviews", reviews).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::PUT, "/api/slice-it/charts/$id/reviews", review).limit(WRITE),
        endpoint(Method::DELETE, "/api/slice-it/charts/$id/reviews", unreview).limit(WRITE),
        endpoint(Method::GET, "/api/slice-it/charts/$id/misses", misses).limit(READ),
        endpoint(Method::GET, "/api/slice-it/charts/$id/revisions", revisions).limit(READ),
        endpoint(Method::GET, "/api/slice-it/charts/$id/revisions/$revisionId", revision).limit(READ),
    ]
}

fn not_found() -> Reply {
    Reply::error(404, "Not found")
}

/// `ChartDto`; the last three only on the read of one chart.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Chart {
    id: String,
    song_id: String,
    author_id: String,
    difficulty: String,
    keys: i32,
    name: String,
    status: String,
    rating: Option<f64>,
    is_generated: bool,
    generator_version: Option<i32>,
    chart_hash: String,
    updated_at: At,
    #[serde(skip_serializing_if = "Option::is_none")]
    notes: Option<Json>,
    #[serde(skip_serializing_if = "Option::is_none")]
    timing_points: Option<Json>,
    #[serde(skip_serializing_if = "Option::is_none")]
    sv_points: Option<Json>,
}

const CHART: &str = r#"id::text, "songId", "authorId", difficulty, keys, name, status, rating, "isGenerated",
    "generatorVersion", "chartHash"::text, "updatedAt""#;

fn read_chart(row: &Row) -> Result<Chart, Fail> {
    Ok(Chart {
        id: row.try_get(0)?,
        song_id: row.try_get(1)?,
        author_id: row.try_get(2)?,
        difficulty: row.try_get(3)?,
        keys: row.try_get(4)?,
        name: row.try_get(5)?,
        status: row.try_get(6)?,
        rating: row.try_get(7)?,
        is_generated: row.try_get(8)?,
        generator_version: row.try_get(9)?,
        chart_hash: row.try_get(10)?,
        updated_at: row.try_get(11)?,
        notes: None,
        timing_points: None,
        sv_points: None,
    })
}

struct OfSong(String);

impl Input for OfSong {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(OfSong(given.query.text("songId", 1..=64)?.ok_or(Invalid::Query)?.to_owned()))
    }
}

#[derive(Serialize)]
struct Charts {
    charts: Vec<Chart>,
}

/// Their own, and the published ones.
async fn list(ctx: Ctx, OfSong(song): OfSong) -> Result<Reply, Fail> {
    let mut sql = Sql::new(&format!(r#"select {CHART} from "Chart" where "songId" = "#));
    let song = sql.arg(song);
    sql.push(&format!("{song} and (status in ('public', 'ranked')"));
    if let Some(viewer) = ctx.member() {
        let viewer = sql.arg(viewer.id.clone());
        sql.push(&format!(r#" or "authorId" = {viewer}"#));
    }
    sql.push(r#") order by "authorId", "createdAt""#);
    let rows = sql.all(&ctx.db, "chart.list").await?;
    Reply::json(&Charts { charts: rows.iter().map(read_chart).collect::<Result<_, _>>()? })
}

/// A draft is its author's alone.
async fn chart(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = format!(r#"select {CHART}, notes, "timingPoints", "svPoints" from "Chart" where id = $1::text::uuid"#);
    let Some(row) = ctx.db.one("chart.byId", &sql, &[&ctx.param("id")]).await? else { return Ok(not_found()) };
    let mut chart = read_chart(&row)?;
    if chart.status == "draft" && ctx.member().is_none_or(|viewer| viewer.id != chart.author_id) {
        return Ok(not_found());
    }
    let json = |at| Ok::<_, Fail>(row.try_get::<_, Option<Json>>(at)?.unwrap_or_default());
    let notes = json(12)?;
    chart.notes = Some(if notes.is_null() { Json::Array(Vec::new()) } else { notes });
    chart.timing_points = Some(json(13)?);
    chart.sv_points = Some(json(14)?);
    Reply::json(&chart)
}

/// The author of a chart and its status. None for a chart that is not there.
async fn owner(ctx: &Ctx) -> Result<Option<(String, String)>, Fail> {
    let sql = r#"select "authorId", status from "Chart" where id = $1::text::uuid"#;
    let row = ctx.db.one("chart.owner", sql, &[&ctx.param("id")]).await?;
    row.map(|row| Ok((row.try_get(0)?, row.try_get(1)?))).transpose()
}

#[derive(Serialize)]
struct Gone {
    ok: bool,
}

async fn delete(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let Some((author, status)) = owner(&ctx).await? else { return Ok(not_found()) };
    if author != *me {
        return Ok(Reply::error(403, "Not yours"));
    }
    if status != "draft" {
        return Ok(Reply::error(409, "Published charts cannot be deleted"));
    }
    let sql = r#"delete from "Chart" where id = $1::text::uuid returning id"#;
    if ctx.db.all("chart.delete", sql, &[&ctx.param("id")]).await?.is_empty() {
        return Err(Fail::broke("the chart was gone before it was deleted"));
    }
    Reply::json(&Gone { ok: true })
}

/* ─── Reviews ───────────────────────────────────────────────────────────── */

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Review {
    fit: i32,
    fun: i32,
    body: Option<String>,
    created_at: At,
    user: Person,
    is_mine: bool,
}

#[derive(Serialize)]
struct Average {
    count: i64,
    fit: Option<f64>,
    fun: Option<f64>,
}

#[derive(Serialize)]
struct Reviews {
    reviews: Vec<Review>,
    agg: Average,
}

/// `chartReviews`: the newest fifty, and the averages once there are three.
async fn review_list(ctx: &Ctx) -> Result<Reply, Fail> {
    let chart = ctx.param("id");
    let viewer = ctx.member().map(|user| user.id.as_str());
    let sql = format!(
        r#"select r.fit, r.fun, r.body, r."createdAt", {} from chart_review r join "user" u on u.id = r."userId"
        left join user_profile up on up."userId" = u.id
        where r."chartId" = $1::text::uuid order by r."createdAt" desc, r."chartId", r."userId" limit 50"#,
        people::COLUMNS
    );
    let sums =
        r#"select count(*), avg(fit)::float8, avg(fun)::float8 from chart_review where "chartId" = $1::text::uuid"#;
    let args: [&dyn crate::db::Arg; 1] = [&chart];
    let (rows, sums) =
        tokio::try_join!(ctx.db.all("chartReview.ofChart", &sql, &args), ctx.db.one("chartReview.sums", sums, &args),)?;
    let sums = sums.ok_or_else(|| Fail::broke("sums of nothing"))?;
    let count: i64 = sums.try_get(0)?;
    let shown = |at| Ok::<_, Fail>(sums.try_get::<_, Option<f64>>(at)?.filter(|_| count >= 3));
    let mut reviews = Vec::new();
    for row in &rows {
        let user = Person::read(ctx, row, 4)?;
        reviews.push(Review {
            fit: row.try_get(0)?,
            fun: row.try_get(1)?,
            body: row.try_get(2)?,
            created_at: row.try_get(3)?,
            is_mine: viewer == Some(user.id.as_str()),
            user,
        });
    }
    Reply::json(&Reviews { reviews, agg: Average { count, fit: shown(1)?, fun: shown(2)? } })
}

async fn reviews(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    review_list(&ctx).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Restricted {
    error: String,
    code: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    ends_at: Option<At>,
    feature: &'static str,
    until: Option<At>,
}

/// `restrictionResponse`: what a moderator took from this member, for a time or for good. Read afresh each time.
async fn restricted(ctx: &Ctx, me: &str, feature: &'static str) -> Result<Option<Reply>, Fail> {
    let sql = r#"select "expiresAt" from feature_restriction where "userId" = $1 and feature = $2
        and "liftedAt" is null and ("expiresAt" is null or "expiresAt" > $3)
        order by "expiresAt" desc nulls first limit 1"#;
    let args: [&dyn crate::db::Arg; 3] = [&me, &feature, &At::now()];
    let Some(row) = ctx.db.one("featureRestriction.active", sql, &args).await? else { return Ok(None) };
    let until: Option<At> = row.try_get(0)?;
    let body = match until {
        None => Restricted {
            error: "This is restricted on your account. See Settings, Account status".to_owned(),
            code: "FEATURE_RESTRICTED",
            ends_at: None,
            feature,
            until,
        },
        Some(end) => Restricted {
            error: format!("This is restricted on your account until {end}. See Settings, Account status"),
            code: "FEATURE_RESTRICTED_UNTIL",
            ends_at: until,
            feature,
            until,
        },
    };
    Ok(Some(Reply::json(&body)?.status(http::StatusCode::FORBIDDEN)))
}

struct Verdict {
    fit: i32,
    fun: i32,
    body: Option<String>,
}

impl Input for Verdict {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let body = object(given.body)?;
        Ok(Verdict {
            fit: body.must("fit", integer(1..=5))? as i32,
            fun: body.must("fun", integer(1..=5))? as i32,
            body: body.maybe("body", trimmed(0..=2000))?.map(str::to_owned),
        })
    }
}

async fn review(ctx: Ctx, verdict: Verdict) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    if let Some(refused) = restricted(&ctx, me, "comment").await? {
        return Ok(refused);
    }
    let chart = ctx.param("id");
    let Some((author, status)) = owner(&ctx).await? else { return Ok(Reply::error(404, "Chart not found")) };
    if status == "draft" {
        return Ok(Reply::error(403, "That chart is not published."));
    }
    if author == *me {
        return Ok(Reply::error(403, "You cannot review your own chart."));
    }
    let cleared = r#"select 1 from slice_run where "chartId" = $1::text::uuid and "userId" = $2 and cleared limit 1"#;
    if ctx.db.all("sliceRun.cleared", cleared, &[&chart, me]).await?.is_empty() {
        return Ok(Reply::error(403, "Clear the chart before reviewing it."));
    }
    let sql = r#"insert into chart_review ("chartId", "userId", fit, fun, body, "updatedAt")
        values ($1::text::uuid, $2, $3, $4, $5, $6)
        on conflict ("chartId", "userId") do update set fit = $3, fun = $4, body = $5, "updatedAt" = $6"#;
    let body = verdict.body.filter(|body| !body.is_empty());
    let args: [&dyn crate::db::Arg; 6] = [&chart, me, &verdict.fit, &verdict.fun, &body, &At::now()];
    ctx.db.all("chartReview.upsert", sql, &args).await?;
    review_list(&ctx).await
}

async fn unreview(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"delete from chart_review where "chartId" = $1::text::uuid and "userId" = $2"#;
    // Node swallows whatever goes wrong here.
    let _ = ctx.db.all("chartReview.delete", sql, &[&ctx.param("id"), me]).await;
    review_list(&ctx).await
}

/* ─── Misses and revisions ──────────────────────────────────────────────── */

#[derive(Serialize)]
struct Bucket {
    from: f64,
    to: f64,
    attempts: i64,
    misses: i64,
    rate: Option<f64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct NoteRate {
    note_ms: i32,
    rate: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Misses {
    chart_hash: String,
    sampled_runs: i32,
    buckets: Vec<Bucket>,
    notes: Vec<NoteRate>,
}

/// `missHeatmap` over 64 stretches of the song.
fn heat(stats: &[(i32, i32, i32)], duration: f64) -> Vec<Bucket> {
    let width = if duration > 0.0 { duration / 64.0 } else { 0.0 };
    let mut buckets: Vec<Bucket> = (0..64)
        .map(|i| Bucket {
            from: f64::from(i) * width,
            to: f64::from(i + 1) * width,
            attempts: 0,
            misses: 0,
            rate: None,
        })
        .collect();
    if width <= 0.0 {
        return buckets;
    }
    for &(note_ms, attempts, misses) in stats {
        let index = (f64::from(note_ms) / 1000.0 / width).floor().clamp(0.0, 63.0) as usize;
        buckets[index].attempts += i64::from(attempts);
        buckets[index].misses += i64::from(misses);
    }
    for bucket in &mut buckets {
        bucket.rate = (bucket.attempts > 0).then_some(bucket.misses as f64 / bucket.attempts as f64);
    }
    buckets
}

/// The author only; to anybody else the chart is not there.
async fn misses(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"select c."authorId", c."chartHash"::text, s.duration, c.id::text from "Chart" c
        join "Song" s on s.id = c."songId" where c.id = $1::text::uuid"#;
    let Some(row) = ctx.db.one("chart.forMisses", sql, &[&ctx.param("id")]).await? else { return Ok(not_found()) };
    let author: String = row.try_get(0)?;
    if author != *me {
        return Ok(not_found());
    }
    let (chart_hash, duration, chart): (String, f64, String) = (row.try_get(1)?, row.try_get(2)?, row.try_get(3)?);
    let sql = r#"select "noteMs", attempts, misses from slice_note_stat
        where "chartId" = $1::text::uuid and "chartHash" = $2 order by "noteMs""#;
    let rows = ctx.db.all("sliceNoteStat.ofChart", sql, &[&chart, &chart_hash]).await?;
    let stats = rows.iter().map(|row| Ok((row.try_get(0)?, row.try_get(1)?, row.try_get(2)?)));
    let stats = stats.collect::<Result<Vec<(i32, i32, i32)>, Fail>>()?;
    let sampled_runs = stats.iter().map(|stat| stat.1).fold(0, i32::max);
    if sampled_runs < 5 {
        return Reply::json(&Misses { chart_hash, sampled_runs, buckets: Vec::new(), notes: Vec::new() });
    }
    let notes = stats
        .iter()
        .filter(|stat| stat.1 > 0)
        .map(|&(note_ms, attempts, misses)| NoteRate { note_ms, rate: f64::from(misses) / f64::from(attempts) })
        .collect();
    Reply::json(&Misses { chart_hash, sampled_runs, buckets: heat(&stats, duration), notes })
}

struct Most(i64);

impl Input for Most {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Most(whole(given.query, "limit", 1, 50)?.unwrap_or(20)))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    id: String,
    kind: String,
    label: Option<String>,
    note_count: i32,
    created_at: At,
}

#[derive(Serialize)]
struct History {
    revisions: Vec<Entry>,
}

async fn revisions(ctx: Ctx, Most(most): Most) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let Some((author, _)) = owner(&ctx).await? else { return Ok(not_found()) };
    if author != *me {
        return Ok(Reply::error(403, "Not yours"));
    }
    let sql = r#"select id::text, kind, label, "createdAt", jsonb_array_length(notes) from "ChartRevision"
        where "chartId" = $1::text::uuid order by "createdAt" desc limit $2"#;
    let rows = ctx.db.all("chartRevision.list", sql, &[&ctx.param("id"), &most]).await?;
    let revisions = rows.iter().map(|row| {
        Ok(Entry {
            id: row.try_get(0)?,
            kind: row.try_get(1)?,
            label: row.try_get(2)?,
            created_at: row.try_get(3)?,
            note_count: row.try_get::<_, Option<i32>>(4)?.unwrap_or(0),
        })
    });
    Reply::json(&History { revisions: revisions.collect::<Result<_, Fail>>()? })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Revision {
    id: String,
    kind: String,
    label: Option<String>,
    created_at: At,
    notes: Json,
}

async fn revision(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let Some((author, _)) = owner(&ctx).await? else { return Ok(not_found()) };
    if author != *me {
        return Ok(Reply::error(403, "Not yours"));
    }
    let gone = || Reply::code(404, "CHART_REVISION_GONE", "That version is no longer kept");
    let id = ctx.param("revisionId");
    if id.is_empty() || id.len() > 18 || !id.bytes().all(|b| b.is_ascii_digit()) {
        return Ok(gone());
    }
    let number: i64 = id.parse().map_err(Fail::broke)?;
    let sql = r#"select id::text, kind, label, "createdAt", notes from "ChartRevision"
        where id = $1 and "chartId" = $2::text::uuid limit 1"#;
    let chart = ctx.param("id");
    let Some(row) = ctx.db.one("chartRevision.byId", sql, &[&number, &chart]).await? else { return Ok(gone()) };
    let notes: Json = row.try_get(4)?;
    Reply::json(&Revision {
        id: row.try_get(0)?,
        kind: row.try_get(1)?,
        label: row.try_get(2)?,
        created_at: row.try_get(3)?,
        notes: if notes.as_array().is_some() { notes } else { Json::Array(Vec::new()) },
    })
}
