//! Kaikai's tab, as it is read (`lib/kaikai-debt/ledger.server.ts`, `stats.server.ts`). Writing the history further
//! back, which a reader near its end sets off, is Node's (`Fail::Node`), and so is adding a line, which asks a model.

use http::Method;
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use tokio_postgres::Row;

use crate::cache::Keep;
use crate::db::Sql;
use crate::endpoint::{Cached, Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At};
use crate::limit::{Limit, READ};
use crate::reply::{Json, Reply};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/kaikai-debt", snapshot)
            .for_whom(Who::Unasked)
            .limit(READ)
            .cached(Cached::public(5).shared(5).stale(30))
            .etag(false)
            .not_micro(),
        endpoint(Method::GET, "/api/kaikai-debt/ledger", ledger)
            .for_whom(Who::Anybody)
            .limit(Limit::new("kaikai-debt-ledger", 120.0, 60_000).by_member()),
        endpoint(Method::GET, "/api/kaikai-debt/stats", stats)
            .for_whom(Who::Unasked)
            .limit(READ)
            .cached(Cached::public(30).shared(30).stale(120))
            .etag(false)
            .not_micro(),
    ]
}

/// `DEBT_EPOCH_MS` and `ANNUAL_INTEREST_RATE` (`lib/kaikai-debt/debt.ts`).
const EPOCH: At = At(1_767_225_600_000);
const RATE: f64 = 1.25;
const PAGE: usize = 20;
/// `GENERATE_AHEAD_ROWS`: with fewer rows left behind a page, the history is written further back.
const AHEAD: i64 = 120;
const CATEGORIES: [&str; 8] = ["food", "transit", "rent", "gear", "gambling", "emotional", "temporal", "other"];

fn category(name: String) -> String {
    if CATEGORIES.contains(&name.as_str()) { name } else { "other".to_owned() }
}

#[derive(Serialize)]
struct Person {
    id: String,
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    id: String,
    source: &'static str,
    item: String,
    note: String,
    category: String,
    amount_cents: i32,
    claim: Option<String>,
    created_at_ms: i64,
    added_by: Option<Person>,
    creditor: Option<Person>,
}

const ENTRIES: &str = r#"select e.id, e.source, e.item, e.note, e.category, e."amountCents", e.claim, e."createdAt",
    a.id, a.name, a.handle, a.image, c.id, c.name, c.handle, c.image
    from kaikai_debt_entry e left join "user" a on a.id = e."addedById" left join "user" c on c.id = e."creditorId""#;

fn person(row: &Row, at: usize) -> Result<Option<Person>, Fail> {
    let Some(id) = row.try_get::<_, Option<String>>(at)? else { return Ok(None) };
    let (name, handle, image) = (row.try_get(at + 1)?, row.try_get(at + 2)?, row.try_get(at + 3)?);
    Ok(Some(Person { id, name, handle, image }))
}

/// `toDto`. A line that a member added is owed to them.
fn entry(row: &Row) -> Result<Entry, Fail> {
    Ok(Entry {
        id: row.try_get(0)?,
        source: if row.try_get::<_, &str>(1)? == "ledger" { "ledger" } else { "member" },
        item: row.try_get(2)?,
        note: row.try_get(3)?,
        category: category(row.try_get(4)?),
        amount_cents: row.try_get(5)?,
        claim: row.try_get(6)?,
        created_at_ms: row.try_get::<_, At>(7)?.0,
        added_by: person(row, 8)?,
        creditor: match person(row, 12)? {
            Some(creditor) => Some(creditor),
            None => person(row, 8)?,
        },
    })
}

/// `DebtTotals`, reused for five seconds as Node's are.
#[derive(Serialize, Deserialize, Clone, Copy)]
struct Totals {
    basis: f64,
    principal: i64,
    member_principal: i64,
    entries: i64,
    member_entries: i64,
    contributors: i64,
    oldest: Option<f64>,
    categories: i64,
}

async fn totals(ctx: &Ctx) -> Result<Totals, Fail> {
    let load = async || {
        let sql = r#"select sum("amountCents"::double precision * exp(-$1::double precision
                * greatest(0, extract(epoch from ("createdAt" - $2::timestamp))) / (365.2425 * 24 * 60 * 60)))::float8,
            coalesce(sum("amountCents"), 0)::bigint,
            coalesce(sum("amountCents") filter (where source = 'member'), 0)::bigint,
            count(*), count(*) filter (where source = 'member'), count(distinct "addedById"),
            (extract(epoch from (min("createdAt"))) * 1000)::double precision, count(distinct category)
            from kaikai_debt_entry"#;
        let row = ctx.db.one("kaikaiDebtEntry.totals", sql, &[&RATE, &EPOCH]).await?;
        let row = row.ok_or_else(|| Fail::broke("no totals"))?;
        Ok(Totals {
            basis: row.try_get::<_, Option<f64>>(0)?.unwrap_or(0.0),
            principal: row.try_get(1)?,
            member_principal: row.try_get(2)?,
            entries: row.try_get(3)?,
            member_entries: row.try_get(4)?,
            contributors: row.try_get(5)?,
            oldest: row.try_get(6)?,
            categories: row.try_get(7)?,
        })
    };
    Ok(*ctx.cache.get("kaikai-debt:totals", Keep::ms(5_000).here(), load).await?)
}

/// A page of the log older than `before`, and whether it is Rust's: near the end of what was written, Node writes more.
async fn page(ctx: &Ctx, before: Option<At>) -> Result<Option<Vec<Entry>>, Fail> {
    let mut sql = Sql::new(ENTRIES);
    if let Some(before) = before {
        let before = sql.arg(before);
        sql.push(&format!(r#" where e."createdAt" < {before}"#));
    }
    sql.push(&format!(r#" order by e."createdAt" desc, e.id desc limit {PAGE}"#));
    let rows = sql.all(&ctx.db, "kaikaiDebtEntry.page").await?;
    let Some(last) = rows.last() else { return Ok(None) };
    let sql = r#"select count(*) from (select 1 from kaikai_debt_entry where "createdAt" < $1 limit 120) left_over"#;
    let last: At = last.try_get(7)?;
    let count = ctx.db.one("kaikaiDebtEntry.behind", sql, &[&last]).await?;
    if count.map(|row| row.try_get::<_, i64>(0)).transpose()?.unwrap_or(0) < AHEAD {
        return Err(Fail::Node);
    }
    rows.iter().map(entry).collect::<Result<Vec<_>, _>>().map(Some)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    basis_cents: f64,
    principal_cents: i64,
    member_principal_cents: i64,
    entry_count: i64,
    member_entry_count: i64,
    contributor_count: i64,
    oldest_ms: f64,
    category_count: i64,
    as_of_ms: i64,
    entries: Vec<Entry>,
    next_cursor: Option<String>,
    ai_enabled: bool,
}

async fn snapshot(ctx: Ctx, (): ()) -> Result<Json<Snapshot>, Fail> {
    // An empty log is the reader at its end.
    let Some(entries) = page(&ctx, None).await? else { return Err(Fail::Node) };
    let totals = totals(&ctx).await?;
    Ok(Json(Snapshot {
        basis_cents: totals.basis,
        principal_cents: totals.principal,
        member_principal_cents: totals.member_principal,
        entry_count: totals.entries,
        member_entry_count: totals.member_entries,
        contributor_count: totals.contributors,
        oldest_ms: totals.oldest.unwrap_or_else(|| At::now().0 as f64),
        category_count: totals.categories,
        as_of_ms: At::now().0,
        next_cursor: entries.last().map(|last| last.created_at_ms.to_string()),
        entries,
        ai_enabled: std::env::var("DEEPSEEK_API_KEY").is_ok_and(|key| !key.is_empty()),
    }))
}

/// `cursor: z.string().regex(/^\d{1,15}$/)`: the moment of the last row of the page before.
struct Cursor(Option<String>);

impl Input for Cursor {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        match given.query.last("cursor") {
            None => Ok(Cursor(None)),
            Some(text) if (1..=15).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_digit()) => {
                Ok(Cursor(Some(text.to_owned())))
            }
            Some(_) => Err(Invalid::Query),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Ledger {
    entries: Vec<Entry>,
    next_cursor: Option<String>,
    generated: bool,
    basis_cents: f64,
    principal_cents: i64,
    entry_count: i64,
}

async fn ledger(ctx: Ctx, Cursor(cursor): Cursor) -> Result<Reply, Fail> {
    let before = cursor.as_deref().map(|text| text.parse::<i64>().map(At)).transpose();
    let before = before.map_err(|_| Fail::broke("a cursor that is no number"))?;
    // Node writes a year of five digits in a way that its database does not read.
    if before.is_some_and(|at| at.date().0 > 9999) {
        return Err(Fail::broke("a cursor of a year past 9999"));
    }
    let (entries, next_cursor) = match page(&ctx, before).await? {
        Some(entries) => {
            let next = entries.last().map(|last| last.created_at_ms.to_string());
            (entries, next)
        }
        None => {
            // Nothing there. A cursor from beyond the oldest row, which no page gave out, is sent back to it. The
            // reader who is at it is waiting for more, which is Node's to write.
            let sql = r#"select "createdAt" from kaikai_debt_entry order by "createdAt", id limit 1"#;
            let oldest = ctx.db.one("kaikaiDebtEntry.oldest", sql, &[]).await?;
            let oldest: Option<At> = oldest.map(|row| row.try_get(0)).transpose()?;
            match (before, oldest) {
                (Some(before), Some(oldest)) if before < oldest => (Vec::new(), Some(oldest.0.to_string())),
                _ => return Err(Fail::Node),
            }
        }
    };
    let totals = totals(&ctx).await?;
    Reply::json(&Ledger {
        entries,
        next_cursor,
        generated: false,
        basis_cents: totals.basis,
        principal_cents: totals.principal,
        entry_count: totals.entries,
    })
}

/// What a group of lines comes to.
#[derive(Serialize, Deserialize, Clone, Copy, Default)]
#[serde(rename_all = "camelCase")]
struct Sum {
    count: i64,
    principal_cents: i64,
    basis_cents: f64,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Category {
    category: String,
    #[serde(flatten)]
    sum: Sum,
    min_cents: i32,
    max_cents: i32,
    member_count: i64,
    member_principal_cents: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Totalled {
    count: i64,
    principal_cents: i64,
    basis_cents: f64,
    member_principal_cents: i64,
    member_entry_count: i64,
    contributor_count: i64,
    creditor_count: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Month {
    start_ms: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    category: Option<String>,
    #[serde(flatten)]
    sum: Sum,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Bucket {
    index: usize,
    lo_cents: f64,
    /// The top bucket is open, which JSON writes as null.
    hi_cents: Option<f64>,
    #[serde(flatten)]
    sum: Sum,
}

#[derive(Serialize)]
struct Cell {
    weekday: i32,
    hour: i32,
    #[serde(flatten)]
    sum: Sum,
}

#[derive(Serialize)]
struct Ranked {
    person: Person,
    #[serde(flatten)]
    sum: Sum,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Moments {
    p10_cents: f64,
    p25_cents: f64,
    p50_cents: f64,
    p75_cents: f64,
    p90_cents: f64,
    p99_cents: f64,
    mean_cents: f64,
    stdev_cents: f64,
    gini: f64,
    hhi: f64,
}

#[derive(Serialize)]
struct Source {
    source: &'static str,
    #[serde(flatten)]
    sum: Sum,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Span {
    oldest_ms: f64,
    newest_ms: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Stats {
    as_of_ms: i64,
    totals: Totalled,
    categories: Vec<Category>,
    timeline: Vec<Month>,
    grid: Vec<Month>,
    distribution: Vec<Bucket>,
    rhythm: Vec<Cell>,
    creditors: Vec<Ranked>,
    contributors: Vec<Ranked>,
    largest: Vec<Entry>,
    moments: Moments,
    sources: Vec<Source>,
    span: Span,
}

/// `DISTRIBUTION_EDGES`.
const EDGES: [f64; 14] = [1.0, 100.0, 250.0, 500.0, 1e3, 2500.0, 5e3, 1e4, 25e3, 5e4, 1e5, 5e5, 1e6, 1e7];

/// The count, the sum and the basis of a group, for a select that begins `$1` rate, `$2` epoch.
const SUMS: &str = r#"count(*), coalesce(sum(e."amountCents"), 0)::bigint,
    coalesce(sum(e."amountCents"::double precision * exp(-$1::double precision
        * greatest(0, extract(epoch from (e."createdAt" - $2::timestamp))) / (365.2425 * 24 * 60 * 60))), 0)::float8"#;

fn sum(row: &Row, at: usize) -> Result<Sum, Fail> {
    Ok(Sum { count: row.try_get(at)?, principal_cents: row.try_get(at + 1)?, basis_cents: row.try_get(at + 2)? })
}

/// Statements that each take the rate and the epoch.
async fn grouped(ctx: &Ctx, name: &'static str, sql: String) -> Result<Vec<Row>, Fail> {
    ctx.db.all(name, &sql, &[&RATE, &EPOCH]).await
}

async fn months(ctx: &Ctx, grid: bool) -> Result<Vec<Month>, Fail> {
    let month = r#"(extract(epoch from (date_trunc('month', e."createdAt"))) * 1000)::double precision"#;
    let sql = if grid {
        // The last 48 months that have anything.
        format!(
            r#"with bounds as (select date_trunc('month', max("createdAt")) - make_interval(months => 47) as floor_month
                from kaikai_debt_entry)
            select {month}, e.category, {SUMS} from kaikai_debt_entry e, bounds
            where e."createdAt" >= bounds.floor_month group by 1, 2 order by 1, 2"#
        )
    } else {
        format!("select {month}, null::text, {SUMS} from kaikai_debt_entry e group by 1 order by 1")
    };
    grouped(ctx, "kaikaiDebtEntry.months", sql)
        .await?
        .iter()
        .map(|row| {
            let name: Option<String> = row.try_get(1)?;
            Ok(Month { start_ms: row.try_get(0)?, category: name.map(category), sum: sum(row, 2)? })
        })
        .collect()
}

async fn people(ctx: &Ctx, column: &str) -> Result<Vec<Ranked>, Fail> {
    let sql = format!(
        r#"select u.id, u.name, u.handle, u.image, {SUMS} from kaikai_debt_entry e
        join "user" u on u.id = e."{column}" group by u.id, u.name, u.handle, u.image
        order by 7 desc nulls last limit 12"#
    );
    grouped(ctx, "kaikaiDebtEntry.people", sql)
        .await?
        .iter()
        .map(|row| {
            let person = person(row, 0)?.ok_or_else(|| Fail::broke("a person with no id"))?;
            Ok(Ranked { person, sum: sum(row, 4)? })
        })
        .collect()
}

/// `getDebtStats`, without its cache.
async fn read_stats(ctx: &Ctx) -> Result<Stats, Fail> {
    let categories = format!(
        r#"select e.category, {SUMS}, min(e."amountCents"), max(e."amountCents"),
            count(*) filter (where e.source = 'member'),
            coalesce(sum(e."amountCents") filter (where e.source = 'member'), 0)::bigint
        from kaikai_debt_entry e group by e.category"#
    );
    let edges = EDGES.map(|edge| format!("{edge}::double precision")).join(", ");
    let distribution = format!(
        r#"select width_bucket(e."amountCents"::double precision, array[{edges}]), {SUMS}
        from kaikai_debt_entry e group by 1"#
    );
    let rhythm = format!(
        r#"select extract(dow from e."createdAt")::int, extract(hour from e."createdAt")::int, {SUMS}
        from kaikai_debt_entry e group by 1, 2"#
    );
    let sources = format!("select e.source, {SUMS} from kaikai_debt_entry e group by 1");
    let moments = r#"with ranked as (
            select "amountCents"::double precision as amount,
                row_number() over (order by "amountCents")::double precision as rnk,
                (count(*) over ())::double precision as n,
                sum("amountCents"::double precision) over () as total
            from kaikai_debt_entry)
        select percentile_cont(0.10) within group (order by amount), percentile_cont(0.25) within group (order by amount),
            percentile_cont(0.50) within group (order by amount), percentile_cont(0.75) within group (order by amount),
            percentile_cont(0.90) within group (order by amount), percentile_cont(0.99) within group (order by amount),
            avg(amount), coalesce(stddev_pop(amount), 0),
            case when max(total) > 0 and max(n) > 0
                then (2 * sum(rnk * amount)) / (max(n) * max(total)) - (max(n) + 1) / max(n) else 0 end::float8,
            case when max(total) > 0 then sum(power(amount, 2)) / power(max(total), 2) else 0 end::float8
        from ranked"#;
    let meta = r#"select (extract(epoch from (min("createdAt"))) * 1000)::double precision,
            (extract(epoch from (max("createdAt"))) * 1000)::double precision,
            count(distinct "addedById"), count(distinct "creditorId") from kaikai_debt_entry"#;
    let largest = format!(r#"{ENTRIES} order by e."amountCents" desc, e.id desc limit 8"#);
    let (categories, timeline, grid, distribution, rhythm, creditors, contributors, moments, sources, meta, largest) =
        tokio::try_join!(
            grouped(ctx, "kaikaiDebtEntry.categories", categories),
            months(ctx, false),
            months(ctx, true),
            grouped(ctx, "kaikaiDebtEntry.distribution", distribution),
            grouped(ctx, "kaikaiDebtEntry.rhythm", rhythm),
            people(ctx, "creditorId"),
            people(ctx, "addedById"),
            ctx.db.one("kaikaiDebtEntry.moments", moments, &[]),
            grouped(ctx, "kaikaiDebtEntry.sources", sources),
            ctx.db.one("kaikaiDebtEntry.span", meta, &[]),
            ctx.db.all("kaikaiDebtEntry.largest", &largest, &[]),
        )?;

    let mut found = Vec::new();
    for row in &categories {
        found.push(Category {
            category: row.try_get(0)?,
            sum: sum(row, 1)?,
            min_cents: row.try_get(4)?,
            max_cents: row.try_get(5)?,
            member_count: row.try_get(6)?,
            member_principal_cents: row.try_get(7)?,
        });
    }
    // All eight, in their order, so that a chart's colour is its category's.
    let categories: Vec<Category> = CATEGORIES
        .iter()
        .map(|name| {
            found.iter().find(|row| row.category == *name).cloned().unwrap_or_else(|| Category {
                category: (*name).to_owned(),
                sum: Sum::default(),
                min_cents: 0,
                max_cents: 0,
                member_count: 0,
                member_principal_cents: 0,
            })
        })
        .collect();
    let mut totals = Totalled {
        count: 0,
        principal_cents: 0,
        basis_cents: 0.0,
        member_principal_cents: 0,
        member_entry_count: 0,
        contributor_count: 0,
        creditor_count: 0,
    };
    for c in &categories {
        totals.count += c.sum.count;
        totals.principal_cents += c.sum.principal_cents;
        totals.basis_cents += c.sum.basis_cents;
        totals.member_principal_cents += c.member_principal_cents;
        totals.member_entry_count += c.member_count;
    }

    let mut buckets: Vec<Bucket> = EDGES
        .iter()
        .enumerate()
        .map(|(index, &lo_cents)| Bucket {
            index,
            lo_cents,
            hi_cents: EDGES.get(index + 1).copied(),
            sum: Sum::default(),
        })
        .collect();
    for row in &distribution {
        let at = usize::try_from(row.try_get::<_, i32>(0)? - 1).unwrap_or(0).min(EDGES.len() - 1);
        let add = sum(row, 1)?;
        let bucket = &mut buckets[at].sum;
        bucket.count += add.count;
        bucket.principal_cents += add.principal_cents;
        bucket.basis_cents += add.basis_cents;
    }
    let rhythm = rhythm
        .iter()
        .map(|row| Ok(Cell { weekday: row.try_get(0)?, hour: row.try_get(1)?, sum: sum(row, 2)? }))
        .collect::<Result<Vec<_>, Fail>>()?;

    let moments = moments.ok_or_else(|| Fail::broke("no moments"))?;
    let moment = |at: usize| -> Result<f64, Fail> {
        Ok(moments.try_get::<_, Option<f64>>(at)?.filter(|n| n.is_finite()).unwrap_or(0.0))
    };
    let mut by_source = Vec::new();
    for source in ["member", "ledger"] {
        let mut found = Sum::default();
        for row in &sources {
            if row.try_get::<_, &str>(0)? == source {
                found = sum(row, 1)?;
            }
        }
        by_source.push(Source { source, sum: found });
    }
    let meta = meta.ok_or_else(|| Fail::broke("no span"))?;
    let now = At::now().0 as f64;
    totals.contributor_count = meta.try_get(2)?;
    totals.creditor_count = meta.try_get(3)?;
    Ok(Stats {
        as_of_ms: At::now().0,
        totals,
        categories,
        timeline,
        grid,
        distribution: buckets,
        rhythm,
        creditors,
        contributors,
        largest: largest.iter().map(entry).collect::<Result<Vec<_>, _>>()?,
        moments: Moments {
            p10_cents: moment(0)?,
            p25_cents: moment(1)?,
            p50_cents: moment(2)?,
            p75_cents: moment(3)?,
            p90_cents: moment(4)?,
            p99_cents: moment(5)?,
            mean_cents: moment(6)?,
            stdev_cents: moment(7)?,
            gini: moment(8)?.clamp(0.0, 1.0),
            hhi: moment(9)?.clamp(0.0, 1.0),
        },
        sources: by_source,
        span: Span {
            oldest_ms: meta.try_get::<_, Option<f64>>(0)?.unwrap_or(now),
            newest_ms: meta.try_get::<_, Option<f64>>(1)?.unwrap_or(now),
        },
    })
}

/// `emptyStats`: a broken histogram must not take the page with it.
fn empty() -> Stats {
    let now = At::now().0;
    let category = |name: &&str| Category {
        category: (*name).to_owned(),
        sum: Sum::default(),
        min_cents: 0,
        max_cents: 0,
        member_count: 0,
        member_principal_cents: 0,
    };
    let bucket = |(index, &lo_cents): (usize, &f64)| Bucket {
        index,
        lo_cents,
        hi_cents: EDGES.get(index + 1).copied(),
        sum: Sum::default(),
    };
    Stats {
        as_of_ms: now,
        totals: Totalled {
            count: 0,
            principal_cents: 0,
            basis_cents: 0.0,
            member_principal_cents: 0,
            member_entry_count: 0,
            contributor_count: 0,
            creditor_count: 0,
        },
        categories: CATEGORIES.iter().map(category).collect(),
        timeline: Vec::new(),
        grid: Vec::new(),
        distribution: EDGES.iter().enumerate().map(bucket).collect(),
        rhythm: Vec::new(),
        creditors: Vec::new(),
        contributors: Vec::new(),
        largest: Vec::new(),
        moments: Moments {
            p10_cents: 0.0,
            p25_cents: 0.0,
            p50_cents: 0.0,
            p75_cents: 0.0,
            p90_cents: 0.0,
            p99_cents: 0.0,
            mean_cents: 0.0,
            stdev_cents: 0.0,
            gini: 0.0,
            hhi: 0.0,
        },
        sources: Vec::new(),
        span: Span { oldest_ms: now as f64, newest_ms: now as f64 },
    }
}

async fn stats(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    // Kept for thirty seconds, so that a public page does not sum the table for each reader.
    let load = async || {
        let written = String::from_utf8(js::stringify(&read_stats(&ctx).await?)?);
        Ok(RawValue::from_string(written.map_err(Fail::broke)?)?)
    };
    match ctx.cache.get("kaikai-debt:stats", Keep::ms(30_000).here(), load).await {
        Ok(stats) => Reply::json(&*stats),
        Err(_) => Reply::json(&empty()),
    }
}
