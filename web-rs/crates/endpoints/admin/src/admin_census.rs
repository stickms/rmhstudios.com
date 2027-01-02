//! The census of tables and products (`lib/admin/census.server.ts`): as of now, or a month's stored one, and storing
//! this month's. The document is kept and stored as Node does, so either server reads the other's.

use http::{Method, header};
use tokio_postgres::Row;

use super::admin::log_action;
use crate::db::Sql;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, DAY, Json};
use crate::limit::{Limit, READ};
use crate::reply::Reply;
use crate::valid::object;

pub fn endpoints() -> Vec<Endpoint> {
    let store = Limit::new("admin-census-snapshot", 3.0, 10 * 60_000).by_member();
    vec![
        endpoint(Method::GET, "/api/admin/census", census).limit(READ),
        endpoint(Method::POST, "/api/admin/census", snapshot).limit(store),
    ]
    .into_iter()
    .map(|endpoint| endpoint.for_whom(Who::Admin))
    .collect()
}

const LIVE: &str = "admin:census:live";
const ISO: &str = r#"'YYYY-MM-DD"T"HH24:MI:SS.MS"Z"'"#;
const SCAN_MOST: f64 = 1024.0 * 1024.0;
const ACTIVE_DAYS: i64 = 30;
const QUIET_DAYS: i64 = 90;

fn obj<const N: usize>(fields: [(&str, Json); N]) -> Json {
    Json::Object(fields.into_iter().map(|(name, value)| (name.to_owned(), value)).collect())
}

fn text(value: impl Into<String>) -> Json {
    Json::String(value.into())
}

fn or_null(value: Option<String>) -> Json {
    value.map_or(Json::Null, Json::String)
}

fn number(n: i64) -> Json {
    Json::Number(n as f64)
}

struct Column {
    table: String,
    updated: bool,
    quoted_table: String,
    quoted: String,
    zoned: bool,
    indexed: bool,
}

struct Read {
    table: String,
    column: &'static str,
    by_index: bool,
    newest: String,
    from: String,
}

/// `planNewestRow`: which column dates a table's newest row, where reading it is cheap.
fn plan(table: &str, columns: &[Column], heap: f64) -> Option<Read> {
    let mut ordered: Vec<&Column> = columns.iter().filter(|c| c.table == table).collect();
    ordered.sort_by_key(|c| !c.updated);
    let column = if heap <= SCAN_MOST { ordered.first() } else { ordered.iter().find(|c| c.indexed) }?;
    let max = format!("max({})", column.quoted);
    Some(Read {
        table: table.to_owned(),
        column: if column.updated { "updatedAt" } else { "createdAt" },
        by_index: column.indexed,
        newest: if column.zoned { format!("{max} AT TIME ZONE 'UTC'") } else { max },
        from: column.quoted_table.clone(),
    })
}

/// `runReads`, forty to a statement. The identifiers were quoted by Postgres itself.
fn statements(reads: &[&Read]) -> Vec<String> {
    reads
        .chunks(40)
        .map(|batch| {
            let one = |(i, r): (usize, &&Read)| {
                format!("SELECT {i} AS i, to_char({}, {ISO}) AS newest FROM {}", r.newest, r.from)
            };
            batch.iter().enumerate().map(one).collect::<Vec<_>>().join("\nUNION ALL\n")
        })
        .collect()
}

fn keep(found: &mut std::collections::HashMap<String, String>, batch: &[&Read], rows: &[Row]) -> Result<(), Fail> {
    for row in rows {
        let at: i32 = row.try_get(0)?;
        if let Some(newest) = row.try_get::<_, Option<String>>(1)? {
            found.insert(batch[at as usize].table.clone(), newest);
        }
    }
    Ok(())
}

async fn tables(ctx: &Ctx) -> Result<Vec<Json>, Fail> {
    // Statistics first: the reads below are themselves scans, and must not be in the numbers.
    let sql = format!(
        r#"SELECT s.relname::text, s.n_live_tup::float8, s.n_tup_ins::float8, s.n_tup_upd::float8, s.n_tup_del::float8,
        coalesce(s.idx_scan, 0)::float8, pg_total_relation_size(s.relid)::float8, pg_relation_size(s.relid)::float8,
        to_char(s.last_autoanalyze AT TIME ZONE 'UTC', {ISO}), to_char(s.last_analyze AT TIME ZONE 'UTC', {ISO})
        FROM pg_stat_user_tables s WHERE s.schemaname = 'public' ORDER BY s.relname"#
    );
    let stats = ctx.db.all("census.stats", &sql, &[]).await?;
    let sql = r#"SELECT c.relname::text, a.attname = 'updatedAt', quote_ident(c.relname), quote_ident(a.attname),
        a.atttypid = 'timestamptz'::regtype, EXISTS (SELECT 1 FROM pg_index i
            JOIN pg_class ic ON ic.oid = i.indexrelid JOIN pg_am am ON am.oid = ic.relam
            WHERE i.indrelid = c.oid AND i.indisvalid AND i.indpred IS NULL AND am.amname = 'btree'
            AND i.indkey[0] = a.attnum)
        FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace JOIN pg_attribute a ON a.attrelid = c.oid
        WHERE n.nspname = 'public' AND c.relkind = 'r' AND a.attnum > 0 AND NOT a.attisdropped
        AND a.attname IN ('updatedAt', 'createdAt')
        AND a.atttypid IN ('timestamp'::regtype, 'timestamptz'::regtype)"#;
    let mut columns = Vec::new();
    for row in ctx.db.all("census.columns", sql, &[]).await? {
        columns.push(Column {
            table: row.try_get(0)?,
            updated: row.try_get(1)?,
            quoted_table: row.try_get(2)?,
            quoted: row.try_get(3)?,
            zoned: row.try_get(4)?,
            indexed: row.try_get(5)?,
        });
    }
    let mut reads = Vec::new();
    for row in &stats {
        let table: &str = row.try_get(0)?;
        reads.extend(plan(table, &columns, row.try_get(7)?));
    }
    let (indexed, scanned): (Vec<&Read>, Vec<&Read>) = reads.iter().partition(|r| r.by_index);
    let mut found = std::collections::HashMap::new();
    for (batch, sql) in indexed.chunks(40).zip(statements(&indexed)) {
        keep(&mut found, batch, &ctx.db.all("census.newest", &sql, &[]).await?)?;
    }
    // These must stay sequential scans: another index on the column would count as an index read of the table.
    let tx = ctx.db.begin().await?;
    for off in ["enable_indexscan", "enable_indexonlyscan", "enable_bitmapscan"] {
        tx.all("census.plan", &format!("SET LOCAL {off} = off"), &[]).await?;
    }
    for (batch, sql) in scanned.chunks(40).zip(statements(&scanned)) {
        keep(&mut found, batch, &tx.all("census.newestSmall", &sql, &[]).await?)?;
    }
    tx.commit().await?;
    let mut out = Vec::with_capacity(stats.len());
    for row in &stats {
        let table: String = row.try_get(0)?;
        let read = reads.iter().find(|r| r.table == table);
        let n = |at: usize| row.try_get::<_, f64>(at).map(Json::Number);
        out.push(obj([
            ("table", text(table.as_str())),
            ("liveRows", n(1)?),
            ("inserts", n(2)?),
            ("updates", n(3)?),
            ("deletes", n(4)?),
            ("indexScans", n(5)?),
            ("bytes", n(6)?),
            ("lastAutoanalyze", or_null(row.try_get(8)?)),
            ("lastAnalyze", or_null(row.try_get(9)?)),
            ("newestRow", or_null(found.remove(&table))),
            ("newestRowColumn", read.map_or(Json::Null, |r| text(r.column))),
            ("newestRowMethod", read.map_or(Json::Null, |r| text(if r.by_index { "index" } else { "scan" }))),
        ]));
    }
    Ok(out)
}

#[derive(Default, Clone)]
struct Usage {
    actives: i64,
    playtime: i64,
    history: i64,
    players: i64,
    last: Option<String>,
}

impl Usage {
    fn seen(&mut self, at: Option<String>) {
        // ISO texts sort as their moments do.
        self.last = self.last.take().max(at);
    }
}

async fn products(ctx: &Ctx, now: At) -> Result<Vec<Json>, Fail> {
    let (y, m, d) = now.plus(-(ACTIVE_DAYS - 1) * DAY).date();
    let since_day = format!("{y:04}-{m:02}-{d:02}");
    let since = now.plus(-ACTIVE_DAYS * DAY);
    let product = r#"CASE "entityType" WHEN 'game' THEN "entityId" WHEN 'tube_video' THEN 'rmhtube' END"#;
    let kinds = r#""entityType" IN ('game', 'tube_video')"#;
    let both = format!(
        r#"SELECT u.id, count(DISTINCT u."userId") FROM (
            SELECT "gameId" AS id, "userId" FROM game_playtime_day WHERE day >= $1::text::date
            UNION ALL SELECT {product} AS id, "userId" FROM history_entry WHERE {kinds} AND "updatedAt" >= $2
        ) u GROUP BY u.id"#
    );
    let playtime = r#"SELECT "gameId", count(DISTINCT "userId") FROM game_playtime_day WHERE day >= $1::text::date
        GROUP BY "gameId""#;
    let history = format!(
        r#"SELECT h.id, count(DISTINCT h."userId") FILTER (WHERE h."updatedAt" >= $1),
            to_char(max(h."updatedAt"), {ISO}) FROM (
            SELECT {product} AS id, "userId", "updatedAt" FROM history_entry WHERE {kinds}
        ) h GROUP BY h.id"#
    );
    let players = format!(
        r#"SELECT "gameId", count(*), to_char(max("lastPlayedAt"), {ISO}) FROM game_playtime GROUP BY "gameId""#
    );
    let both_of: [&dyn crate::db::Arg; 2] = [&since_day, &since];
    let day_of: [&dyn crate::db::Arg; 1] = [&since_day];
    let since_of: [&dyn crate::db::Arg; 1] = [&since];
    let (both, playtime, history, players) = tokio::try_join!(
        ctx.db.all("census.actives", &both, &both_of),
        ctx.db.all("census.playtime", playtime, &day_of),
        ctx.db.all("census.history", &history, &since_of),
        ctx.db.all("census.players", &players, &[]),
    )?;
    let mut usage: Vec<(String, Usage)> = Vec::new();
    let mut places = std::collections::HashMap::<String, usize>::new();
    let mut at = |usage: &mut Vec<(String, Usage)>, row: &Row| -> Result<usize, Fail> {
        let id: String = row.try_get(0)?;
        Ok(*places.entry(id.clone()).or_insert_with(|| {
            usage.push((id, Usage::default()));
            usage.len() - 1
        }))
    };
    for row in &both {
        let i = at(&mut usage, row)?;
        usage[i].1.actives = row.try_get(1)?;
    }
    for row in &playtime {
        let i = at(&mut usage, row)?;
        usage[i].1.playtime = row.try_get(1)?;
    }
    for row in &history {
        let i = at(&mut usage, row)?;
        usage[i].1.history = row.try_get(1)?;
        usage[i].1.seen(row.try_get(2)?);
    }
    for row in &players {
        let i = at(&mut usage, row)?;
        usage[i].1.players = row.try_get(1)?;
        usage[i].1.seen(row.try_get(2)?);
    }
    let counted = |u: &Usage| {
        [
            ("actives", number(u.actives)),
            ("playtimeActives", number(u.playtime)),
            ("historyActives", number(u.history)),
            ("players", number(u.players)),
            ("lastActiveAt", or_null(u.last.clone())),
        ]
    };
    // `buildProducts`: the catalogue's, zeroes included, then the ids it no longer names.
    let mut rows: Vec<(i64, i64, String, Json)> = Vec::new();
    for entry in &ctx.build.census_catalogue {
        let id = entry.get("id").and_then(Json::as_str).unwrap_or_default();
        let found = places.get(id).map(|&i| usage[i].1.clone());
        places.remove(id);
        let u = found.unwrap_or_default();
        let mut fields = entry.as_object().unwrap_or_default().to_vec();
        fields.extend(counted(&u).map(|(name, value)| (name.to_owned(), value)));
        rows.push((u.actives, u.players, id.to_owned(), Json::Object(fields)));
    }
    for (id, u) in &usage {
        if !places.contains_key(id) {
            continue;
        }
        let mut fields = vec![("id".to_owned(), text(id.as_str()))];
        fields.extend(counted(u).map(|(name, value)| (name.to_owned(), value)));
        fields.extend([
            ("title".to_owned(), text(id.as_str())),
            ("kind".to_owned(), text("uncatalogued")),
            ("href".to_owned(), Json::Null),
            ("tracked".to_owned(), Json::Bool(true)),
        ]);
        rows.push((u.actives, u.players, id.clone(), Json::Object(fields)));
    }
    rows.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)).then_with(|| js::compare_ids(&a.2, &b.2)));
    Ok(rows.into_iter().map(|row| row.3).collect())
}

/// `takeCensus`.
async fn take(ctx: &Ctx, now: At) -> Result<Json, Fail> {
    let sql = format!(
        r#"SELECT to_char(d.stats_reset AT TIME ZONE 'UTC', {ISO}), current_setting('server_version')
        FROM pg_stat_database d WHERE d.datname = current_database()"#
    );
    let row = ctx.db.one("census.database", &sql, &[]).await?.ok_or_else(|| Fail::broke("no statistics"))?;
    let version: String = row.try_get(1)?;
    let tables = tables(ctx).await?;
    let products = products(ctx, now).await?;
    let taken = String::from_utf8(js::stringify(&now).map_err(Fail::broke)?).map_err(Fail::broke)?;
    Ok(obj([
        ("version", number(1)),
        ("takenAt", text(taken.trim_matches('"'))),
        ("activeDays", number(ACTIVE_DAYS)),
        ("quietDays", number(QUIET_DAYS)),
        ("statsReset", or_null(row.try_get(0)?)),
        ("serverVersion", text(version.split(' ').next().unwrap_or_default())),
        ("tables", Json::Array(tables)),
        ("products", Json::Array(products)),
    ]))
}

struct Summary {
    month: String,
    taken: At,
    source: String,
}

impl Summary {
    fn json(&self) -> Result<Json, Fail> {
        let taken = String::from_utf8(js::stringify(&self.taken).map_err(Fail::broke)?).map_err(Fail::broke)?;
        Ok(obj([
            ("month", text(self.month.as_str())),
            ("takenAt", text(taken.trim_matches('"'))),
            ("source", text(self.source.as_str())),
        ]))
    }
}

async fn months(ctx: &Ctx) -> Result<Vec<Summary>, Fail> {
    let sql = r#"select month::text, "takenAt", source::text from db_census_snapshot order by month desc"#;
    let mut out = Vec::new();
    for row in ctx.db.all("dbCensusSnapshot.list", sql, &[]).await? {
        out.push(Summary { month: row.try_get(0)?, taken: row.try_get(1)?, source: row.try_get(2)? });
    }
    Ok(out)
}

/// `getCensusSnapshot`.
async fn stored(ctx: &Ctx, month: &str) -> Result<Option<(Json, String)>, Fail> {
    let sql = "select data, source::text from db_census_snapshot where month = $1";
    let Some(row) = ctx.db.one("dbCensusSnapshot.byMonth", sql, &[&month.to_owned()]).await? else { return Ok(None) };
    let data: Json = row.try_get(0)?;
    if data.get("version").and_then(Json::as_f64) != Some(1.0) {
        return Err(Fail::broke(format!("census snapshot {month} has an unknown version")));
    }
    Ok(Some((data, row.try_get(1)?)))
}

/// `findCensusBaseline`: the newest stored month at least ninety days older, reduced to its write counters.
async fn baseline(ctx: &Ctx, months: &[Summary], taken: &Json) -> Result<Json, Fail> {
    let Some(taken) = taken.get("takenAt").and_then(Json::as_str).and_then(At::parse) else { return Ok(Json::Null) };
    let cutoff = taken.0 - QUIET_DAYS * DAY;
    let mut best: Option<&Summary> = None;
    for month in months {
        if month.taken.0 <= cutoff && best.is_none_or(|b| month.taken.0 > b.taken.0) {
            best = Some(month);
        }
    }
    let Some(best) = best else { return Ok(Json::Null) };
    let Some((census, _)) = stored(ctx, &best.month).await? else { return Ok(Json::Null) };
    let field = |name: &str| census.get(name).cloned().unwrap_or_default();
    let writes = census.get("tables").and_then(Json::as_array).unwrap_or_default().iter().map(|table| {
        let n = |name: &str| table.get(name).and_then(Json::as_f64).unwrap_or(0.0);
        let name = table.get("table").and_then(Json::as_str).unwrap_or_default();
        (name.to_owned(), Json::Number(n("inserts") + n("updates") + n("deletes")))
    });
    Ok(obj([
        ("takenAt", field("takenAt")),
        ("statsReset", field("statsReset")),
        ("writes", Json::Object(writes.collect())),
    ]))
}

struct Month(Option<String>);

impl Input for Month {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let Some(month) = given.query.last("month") else { return Ok(Month(None)) };
        let ok = month.len() == 7
            && month.bytes().enumerate().all(|(i, b)| if i == 4 { b == b'-' } else { b.is_ascii_digit() })
            && month.get(5..).and_then(|m| m.parse::<u8>().ok()).is_some_and(|m| (1..=12).contains(&m));
        ok.then(|| Month(Some(month.to_owned()))).ok_or(Invalid::Query)
    }
}

fn unkept(value: &Json) -> Result<Reply, Fail> {
    Ok(Reply::json(value)?.header(header::CACHE_CONTROL, "no-store"))
}

async fn census(ctx: Ctx, Month(month): Month) -> Result<Reply, Fail> {
    let months = months(&ctx).await?;
    let snapshots = Json::Array(months.iter().map(Summary::json).collect::<Result<_, _>>()?);
    let Some(month) = month else {
        let load = || take(&ctx, At::now());
        let census = ctx.cache.get(LIVE, crate::cache::Keep::ms(60_000), load).await?;
        let baseline = baseline(&ctx, &months, &census).await?;
        return unkept(&obj([
            ("source", text("live")),
            ("census", (*census).clone()),
            ("baseline", baseline),
            ("snapshots", snapshots),
        ]));
    };
    let Some((census, source)) = stored(&ctx, &month).await? else {
        return Ok(Reply::error(404, "No snapshot for that month"));
    };
    let baseline = baseline(&ctx, &months, &census).await?;
    unkept(&obj([("census", census), ("source", text(source)), ("baseline", baseline), ("snapshots", snapshots)]))
}

/// The action takes no input: `z.strictObject({})`.
struct Nothing;

impl Input for Nothing {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        object(given.body)?.only(&[])?;
        Ok(Nothing)
    }
}

async fn snapshot(ctx: Ctx, _: Nothing) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let now = At::now();
    let census = take(&ctx, now).await?;
    let (y, m, _) = now.date();
    let data = String::from_utf8(js::stringify(&census).map_err(Fail::broke)?).map_err(Fail::broke)?;
    let mut sql = Sql::new(r#"insert into db_census_snapshot (month, "takenAt", source, data) values ("#);
    let month = sql.arg(format!("{y:04}-{m:02}"));
    let taken = sql.arg(now);
    let data = sql.arg(data);
    sql.push(&format!(
        r#"{month}, {taken}, 'manual', {data}::text::jsonb) on conflict (month) do update set
        "takenAt" = excluded."takenAt", source = excluded.source, data = excluded.data
        returning month::text, "takenAt", source::text"#
    ));
    let row = sql.one(&ctx.db, "dbCensusSnapshot.upsert").await?.ok_or_else(|| Fail::broke("no snapshot"))?;
    let summary = Summary { month: row.try_get(0)?, taken: row.try_get(1)?, source: row.try_get(2)? };
    ctx.cache.drop_key(LIVE).await;
    log_action(&ctx, &me, "census.snapshot", "db_census_snapshot", &summary.month, None).await;
    unkept(&obj([("snapshot", summary.json()?)]))
}
