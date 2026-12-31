//! `ops.db-census` (`ensureMonthlyCensusSnapshot`, lib/admin/census.server.ts): this month's table and product census,
//! stored unless the month has one. The catalogue of products is `catalogue.json` beside this file, which
//! `rust-jobs-upkeep.test.ts` holds equal to `lib/catalog`.

use std::cmp::Reverse;
use std::collections::HashMap;

use serde_json::{Map, Value, json};
use site_api::fail::Fail;
use site_api::js::{self, At, DAY};

use crate::Ctx;

const CATALOGUE: &str = include_str!("catalogue.json");
const ACTIVE_DAYS: i64 = 30;
const QUIET_DAYS: i64 = 90;
/// `CENSUS_SCAN_MAX_BYTES`, `NEWEST_BATCH`.
const SCAN_MAX_BYTES: f64 = 1_048_576.0;
const NEWEST_BATCH: usize = 40;
/// A moment as ISO-8601 UTC text.
const ISO: &str = r#"'YYYY-MM-DD"T"HH24:MI:SS.MS"Z"'"#;
/// `CASE` of a history row's catalogue id (`HISTORY_GAME_TYPE`, `HISTORY_PRODUCT_OF`), and the types that have one.
const PRODUCT: &str = r#"CASE "entityType" WHEN 'tube_video' THEN 'rmhtube' WHEN 'game' THEN "entityId" END"#;
const TYPES: &str = "('game', 'tube_video')";

pub async fn run(ctx: &Ctx) -> Result<(), Fail> {
    let iso = ctx.now.to_string();
    let month = iso.get(..7).ok_or_else(|| Fail::broke("no month"))?.to_owned();
    let has = ctx.db.one("jobs.census.has", "select 1 from db_census_snapshot where month = $1", &[&month]).await?;
    if has.is_some() {
        return Ok(());
    }
    let census = take(ctx).await?;
    // As JavaScript writes numbers: `jsonb` would keep a count's ".0".
    let data = String::from_utf8(js::stringify(&census).map_err(Fail::broke)?).map_err(Fail::broke)?;
    ctx.db
        .all(
            "jobs.census.write",
            r#"insert into db_census_snapshot (month, "takenAt", source, data)
               values ($1, $2, 'cron', $3::text::jsonb) on conflict do nothing"#,
            &[&month, &ctx.now, &data],
        )
        .await?;
    Ok(())
}

/// `takeCensus`. Statistics first: the reads that follow are themselves scans.
async fn take(ctx: &Ctx) -> Result<Value, Fail> {
    let database = ctx
        .db
        .one(
            "jobs.census.database",
            &format!(
                r#"select to_char(d.stats_reset at time zone 'UTC', {ISO}), current_setting('server_version')
                   from pg_stat_database d where d.datname = current_database()"#
            ),
            &[],
        )
        .await?
        .ok_or_else(|| Fail::broke("pg_stat_database has no row for the current database"))?;
    let reset: Option<String> = database.try_get(0)?;
    let version: String = database.try_get(1)?;
    let tables = tables(ctx).await?;
    let products = products(ctx).await?;
    Ok(json!({
        "version": 1,
        "takenAt": ctx.now.to_string(),
        "activeDays": ACTIVE_DAYS,
        "quietDays": QUIET_DAYS,
        "statsReset": reset,
        "serverVersion": version.split(' ').next(),
        "tables": tables,
        "products": products,
    }))
}

/// A timestamp column of a table (`readTimestampColumns`).
struct Column {
    name: String,
    quoted_table: String,
    quoted: String,
    with_zone: bool,
    indexed: bool,
}

/// What a batch of reads answers, by table. The rows are `(number in the batch, newest)`.
macro_rules! keep {
    ($out:ident, $reads:ident, $rows:ident) => {
        for row in &$rows {
            let at: i32 = row.try_get(0)?;
            if let Some(read) = $reads.get(at as usize) {
                $out.insert(read.table.clone(), row.try_get(1)?);
            }
        }
    };
}

/// The read of one table's newest row (`planReads`).
struct Read {
    table: String,
    column: String,
    method: &'static str,
    max: String,
    from: String,
}

/// `planNewestRow`: a small heap is read whole, a large one only through an index that leads with the column.
fn plan(columns: &[Column], heap: f64) -> Option<(&Column, &'static str)> {
    let ordered =
        || ["updatedAt", "createdAt"].into_iter().flat_map(|name| columns.iter().filter(move |c| c.name == name));
    if heap <= SCAN_MAX_BYTES {
        return ordered().next().map(|c| (c, if c.indexed { "index" } else { "scan" }));
    }
    ordered().find(|c| c.indexed).map(|c| (c, "index"))
}

fn union(reads: &[&Read]) -> String {
    let each = reads
        .iter()
        .enumerate()
        .map(|(i, read)| format!("select {i}::int4, to_char({}, {ISO}) from {}", read.max, read.from));
    each.collect::<Vec<_>>().join("\nunion all\n")
}

async fn tables(ctx: &Ctx) -> Result<Vec<Value>, Fail> {
    let stats = ctx
        .db
        .all(
            "jobs.census.stats",
            &format!(
                r#"select s.relname::text,
                     s.n_live_tup::float8, s.n_tup_ins::float8, s.n_tup_upd::float8, s.n_tup_del::float8,
                     coalesce(s.idx_scan, 0)::float8,
                     pg_total_relation_size(s.relid)::float8, pg_relation_size(s.relid)::float8,
                     to_char(s.last_autoanalyze at time zone 'UTC', {ISO}),
                     to_char(s.last_analyze at time zone 'UTC', {ISO})
                   from pg_stat_user_tables s where s.schemaname = 'public' order by s.relname"#
            ),
            &[],
        )
        .await?;
    let rows = ctx
        .db
        .all(
            "jobs.census.columns",
            r#"select c.relname::text, a.attname::text, quote_ident(c.relname), quote_ident(a.attname),
                 a.atttypid = 'timestamptz'::regtype,
                 exists (
                   select 1 from pg_index i
                   join pg_class ic on ic.oid = i.indexrelid
                   join pg_am am on am.oid = ic.relam
                   where i.indrelid = c.oid and i.indisvalid and i.indpred is null
                     and am.amname = 'btree' and i.indkey[0] = a.attnum)
               from pg_class c
               join pg_namespace n on n.oid = c.relnamespace
               join pg_attribute a on a.attrelid = c.oid
               where n.nspname = 'public' and c.relkind = 'r' and a.attnum > 0 and not a.attisdropped
                 and a.attname in ('updatedAt', 'createdAt')
                 and a.atttypid in ('timestamp'::regtype, 'timestamptz'::regtype)"#,
            &[],
        )
        .await?;
    let mut columns: HashMap<String, Vec<Column>> = HashMap::new();
    for row in &rows {
        columns.entry(row.try_get(0)?).or_default().push(Column {
            name: row.try_get(1)?,
            quoted_table: row.try_get(2)?,
            quoted: row.try_get(3)?,
            with_zone: row.try_get(4)?,
            indexed: row.try_get(5)?,
        });
    }

    let mut reads: Vec<Read> = Vec::new();
    for row in &stats {
        let table: String = row.try_get(0)?;
        let Some((column, method)) = columns.get(&table).and_then(|of| plan(of, row.try_get(7).ok()?)) else {
            continue;
        };
        let zone = if column.with_zone { " at time zone 'UTC'" } else { "" };
        reads.push(Read {
            column: column.name.clone(),
            method,
            max: format!("max({}){zone}", column.quoted),
            from: column.quoted_table.clone(),
            table,
        });
    }

    let mut newest: HashMap<String, Option<String>> = HashMap::new();
    let of = |method: &str| reads.iter().filter(|read| read.method == method).collect::<Vec<_>>();
    for batch in of("index").chunks(NEWEST_BATCH) {
        let found = ctx.db.all("jobs.census.newest", &union(batch), &[]).await?;
        keep!(newest, batch, found);
    }
    // The small tables must stay sequential scans, or the census would count an index read of what it measures.
    let tx = ctx.db.begin().await?;
    for set in
        ["statement_timeout = 60000", "enable_indexscan = off", "enable_indexonlyscan = off", "enable_bitmapscan = off"]
    {
        tx.all("jobs.census.set", &format!("set local {set}"), &[]).await?;
    }
    for batch in of("scan").chunks(NEWEST_BATCH) {
        let found = tx.all("jobs.census.scan", &union(batch), &[]).await?;
        keep!(newest, batch, found);
    }
    tx.commit().await?;

    let planned: HashMap<&str, &Read> = reads.iter().map(|read| (read.table.as_str(), read)).collect();
    stats
        .iter()
        .map(|row| {
            let table: String = row.try_get(0)?;
            let number = |at: usize| row.try_get::<_, f64>(at);
            let read = planned.get(table.as_str());
            Ok(json!({
                "table": table,
                "liveRows": number(1)?,
                "inserts": number(2)?,
                "updates": number(3)?,
                "deletes": number(4)?,
                "indexScans": number(5)?,
                "bytes": number(6)?,
                "lastAutoanalyze": row.try_get::<_, Option<String>>(8)?,
                "lastAnalyze": row.try_get::<_, Option<String>>(9)?,
                "newestRow": newest.get(&table).cloned().flatten(),
                "newestRowColumn": read.map(|read| read.column.as_str()),
                "newestRowMethod": read.map(|read| read.method),
            }))
        })
        .collect()
}

/// What the tables say of one catalogue id (`ProductUsage`).
#[derive(Default)]
struct Usage {
    actives: i32,
    playtime: i32,
    history: i32,
    players: i32,
    last: Option<String>,
}

fn product(entry: &Map<String, Value>, usage: Usage) -> Value {
    let mut out = entry.clone();
    out.insert("actives".into(), usage.actives.into());
    out.insert("playtimeActives".into(), usage.playtime.into());
    out.insert("historyActives".into(), usage.history.into());
    out.insert("players".into(), usage.players.into());
    out.insert("lastActiveAt".into(), usage.last.into());
    Value::Object(out)
}

/// `readProductUsage` and `buildProducts`.
async fn products(ctx: &Ctx) -> Result<Vec<Value>, Fail> {
    let since_day = At((ctx.now.0.div_euclid(DAY) - (ACTIVE_DAYS - 1)) * DAY);
    let since = ctx.now.plus(-ACTIVE_DAYS * DAY);
    let mut usage: HashMap<String, Usage> = HashMap::new();

    let both = ctx
        .db
        .all(
            "jobs.census.actives",
            &format!(
                r#"select u.id, count(distinct u."userId")::int from (
                     select "gameId" as id, "userId" from game_playtime_day where day >= $1::timestamp::date
                     union all
                     select {PRODUCT} as id, "userId" from history_entry
                     where "entityType" in {TYPES} and "updatedAt" >= $2
                   ) u group by u.id"#
            ),
            &[&since_day, &since],
        )
        .await?;
    for row in &both {
        usage.entry(row.try_get(0)?).or_default().actives = row.try_get(1)?;
    }
    let playtime = ctx
        .db
        .all(
            "jobs.census.playtime",
            r#"select "gameId", count(distinct "userId")::int from game_playtime_day
               where day >= $1::timestamp::date group by "gameId""#,
            &[&since_day],
        )
        .await?;
    for row in &playtime {
        usage.entry(row.try_get(0)?).or_default().playtime = row.try_get(1)?;
    }
    let history = ctx
        .db
        .all(
            "jobs.census.history",
            &format!(
                r#"select h.id, (count(distinct h."userId") filter (where h."updatedAt" >= $1))::int,
                     to_char(max(h."updatedAt"), {ISO})
                   from (select {PRODUCT} as id, "userId", "updatedAt" from history_entry
                         where "entityType" in {TYPES}) h
                   group by h.id"#
            ),
            &[&since],
        )
        .await?;
    for row in &history {
        let of = usage.entry(row.try_get(0)?).or_default();
        of.history = row.try_get(1)?;
        of.last = of.last.take().max(row.try_get(2)?);
    }
    let players = ctx
        .db
        .all(
            "jobs.census.players",
            &format!(
                r#"select "gameId", count(*)::int, to_char(max("lastPlayedAt"), {ISO})
                   from game_playtime group by "gameId""#
            ),
            &[],
        )
        .await?;
    for row in &players {
        let of = usage.entry(row.try_get(0)?).or_default();
        of.players = row.try_get(1)?;
        of.last = of.last.take().max(row.try_get(2)?);
    }

    // Every catalogue entry, zeroes included, then what the tables hold that the catalogue no longer names.
    let catalogue: Vec<Map<String, Value>> = serde_json::from_str(CATALOGUE).map_err(Fail::broke)?;
    let mut rows: Vec<Value> = Vec::with_capacity(catalogue.len() + usage.len());
    for entry in &catalogue {
        let id = entry.get("id").and_then(Value::as_str).unwrap_or_default();
        rows.push(product(entry, usage.remove(id).unwrap_or_default()));
    }
    for (id, of) in usage {
        let entry = json!({ "id": id, "title": id, "kind": "uncatalogued", "href": null, "tracked": true });
        rows.extend(entry.as_object().map(|entry| product(entry, of)));
    }
    let count = |row: &Value, key: &str| row[key].as_i64().unwrap_or(0);
    let id = |row: &Value| row["id"].as_str().unwrap_or_default().to_owned();
    rows.sort_by(|a, b| {
        (Reverse(count(a, "actives")), Reverse(count(a, "players")))
            .cmp(&(Reverse(count(b, "actives")), Reverse(count(b, "players"))))
            .then_with(|| js::compare_ids(&id(a), &id(b)))
    });
    Ok(rows)
}
