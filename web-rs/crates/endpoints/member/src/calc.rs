//! RMHCalculator: a member's notebooks and saved graphs (`lib/tools/tools.server.ts`,
//! `lib/rmhcalculator/graphs.server.ts`). What computes is a stream and stays Node's.

use http::{Method, StatusCode, header};
use serde::Serialize;

use crate::endpoint::{Cached, Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At, Json as Value};
use crate::limit::{READ, WRITE};
use crate::reply::{Json, Reply};
use crate::valid::{No, array, object, text, trimmed};

const MOST_NOTEBOOKS: i64 = 30;
const MOST_GRAPHS: i64 = 50;
const MOST_BODY: usize = 64 * 1024;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/calc-notebooks", notebooks).limit(READ),
        endpoint(Method::POST, "/api/calc-notebooks", create_notebook).limit(WRITE),
        endpoint(Method::PUT, "/api/calc-notebooks/$id", update_notebook).limit(WRITE),
        endpoint(Method::DELETE, "/api/calc-notebooks/$id", delete_notebook).limit(WRITE),
        endpoint(Method::GET, "/api/rmhcalculator/graphs", graphs).limit(READ).cached(Cached::private(0)),
        endpoint(Method::POST, "/api/rmhcalculator/graphs", create_graph).limit(WRITE).most_body(MOST_BODY),
        endpoint(Method::GET, "/api/rmhcalculator/graphs/$id", graph).limit(READ).cached(Cached::private(0)),
        endpoint(Method::PUT, "/api/rmhcalculator/graphs/$id", update_graph).limit(WRITE).most_body(MOST_BODY),
        endpoint(Method::DELETE, "/api/rmhcalculator/graphs/$id", delete_graph).limit(WRITE),
    ]
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

fn not_found() -> Fail {
    Reply::error(404, "Not found").into()
}

// ── Notebooks ──

#[derive(Serialize)]
struct Notebooks {
    notebooks: Vec<Notebook>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Notebook {
    id: String,
    title: String,
    body: String,
    updated_at: At,
}

async fn notebooks(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = r#"select id, title, body, "updatedAt" from calc_notebook where "userId" = $1
        order by "updatedAt" desc, id limit 30"#;
    let rows = ctx.db.all("calcNotebook.own", sql, &[&ctx.me()?.id]).await?;
    let notebooks = rows.iter().map(|row| {
        Ok(Notebook { id: row.try_get(0)?, title: row.try_get(1)?, body: row.try_get(2)?, updated_at: row.try_get(3)? })
    });
    let out = Notebooks { notebooks: notebooks.collect::<Result<_, Fail>>()? };
    Ok(Reply::json(&out)?.header(header::CACHE_CONTROL, "private, no-store"))
}

/// `calcNotebookSchema`.
struct Text {
    title: String,
    body: String,
}

impl Input for Text {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        Ok(Text {
            title: fields.must("title", trimmed(1..=120))?.to_owned(),
            body: fields.must("body", text(0..=10_000))?.to_owned(),
        })
    }
}

#[derive(Serialize)]
struct Made {
    id: String,
}

fn created(id: String) -> Result<Reply, Fail> {
    Ok(Reply::json(&Made { id })?.status(StatusCode::CREATED))
}

async fn create_notebook(ctx: Ctx, input: Text) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let count = r#"select count(*) from calc_notebook where "userId" = $1"#;
    let held: i64 = match ctx.db.one("calcNotebook.count", count, &[me]).await? {
        Some(row) => row.try_get(0)?,
        None => 0,
    };
    if held >= MOST_NOTEBOOKS {
        return Err(Reply::error(409, "Limit reached").into());
    }
    let id = id::cuid();
    let sql = r#"insert into calc_notebook (id, "userId", title, body, "updatedAt") values ($1, $2, $3, $4, $5)"#;
    ctx.db.all("calcNotebook.create", sql, &[&id, me, &input.title, &input.body, &At::now()]).await?;
    created(id)
}

async fn update_notebook(ctx: Ctx, input: Text) -> Result<Json<Done>, Fail> {
    let sql = r#"update calc_notebook set title = $1, body = $2, "updatedAt" = $3 where id = $4 and "userId" = $5
        returning id"#;
    let args: [&dyn crate::db::Arg; 5] =
        [&input.title, &input.body, &At::now(), &ctx.param("id").to_owned(), &ctx.me()?.id];
    let done = ctx.db.all("calcNotebook.update", sql, &args).await?;
    if done.is_empty() { Err(not_found()) } else { Ok(Json(Done { ok: true })) }
}

async fn delete_notebook(ctx: Ctx, (): ()) -> Result<Json<Done>, Fail> {
    let sql = r#"delete from calc_notebook where id = $1 and "userId" = $2 returning id"#;
    let done = ctx.db.all("calcNotebook.delete", sql, &[&ctx.param("id").to_owned(), &ctx.me()?.id]).await?;
    if done.is_empty() { Err(not_found()) } else { Ok(Json(Done { ok: true })) }
}

// ── Saved graphs ──

fn finite(value: &Value) -> Result<f64, No> {
    value.as_f64().filter(|n| n.is_finite()).ok_or(No)
}

/// `z.number().finite().nullable()`.
fn end(value: &Value) -> Result<Option<f64>, No> {
    if value.is_null() { Ok(None) } else { finite(value).map(Some) }
}

#[derive(Serialize, Clone)]
struct Plot {
    view: View,
    #[serde(rename = "xTicks")]
    x_ticks: Vec<f64>,
    #[serde(rename = "yTicks")]
    y_ticks: Vec<f64>,
    series: Vec<Series>,
    #[serde(skip_serializing_if = "Option::is_none")]
    notes: Option<String>,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct View {
    x_min: f64,
    x_max: f64,
    y_min: f64,
    y_max: f64,
}

#[derive(Serialize, Clone)]
struct Series {
    expression: String,
    points: Vec<(f64, Option<f64>)>,
}

/// `z.tuple([z.number(), z.number().nullable()])`.
fn point(value: &Value) -> Result<(f64, Option<f64>), No> {
    match value.as_array() {
        Some([x, y]) => Ok((finite(x)?, end(y)?)),
        _ => Err(No),
    }
}

fn series(value: &Value) -> Result<Series, No> {
    let fields = object(value)?;
    Ok(Series {
        expression: fields.must("expression", text(0..=200))?.to_owned(),
        points: fields.must("points", array(0..=400, point))?,
    })
}

/// `graphResultSchema`: what it does not name is dropped.
fn plot(value: &Value) -> Result<Plot, No> {
    let fields = object(value)?;
    let view = object(fields.get("view").ok_or(No)?)?;
    let view = View {
        x_min: view.must("xMin", finite)?,
        x_max: view.must("xMax", finite)?,
        y_min: view.must("yMin", finite)?,
        y_max: view.must("yMax", finite)?,
    };
    Ok(Plot {
        view,
        x_ticks: fields.maybe("xTicks", array(0..=40, finite))?.unwrap_or_default(),
        y_ticks: fields.maybe("yTicks", array(0..=40, finite))?.unwrap_or_default(),
        series: fields.must("series", array(1..=4, series))?,
        notes: fields.maybe("notes", text(0..=500))?.map(str::to_owned),
    })
}

fn functions(value: &Value) -> Result<Vec<String>, No> {
    let function = |value| trimmed(1..=200)(value).map(str::to_owned);
    array(1..=4, function)(value)
}

fn title(value: &Value) -> Result<String, No> {
    trimmed(1..=80)(value).map(str::to_owned)
}

/// Both ends or neither, and a maximum above the minimum.
fn domain_ok(min: Option<f64>, max: Option<f64>) -> bool {
    match (min, max) {
        (Some(min), Some(max)) => max > min,
        (None, None) => true,
        _ => false,
    }
}

struct NewGraph {
    title: String,
    functions: Vec<String>,
    min: Option<f64>,
    max: Option<f64>,
    result: Plot,
}

impl Input for NewGraph {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let graph = NewGraph {
            title: fields.must("title", title)?,
            functions: fields.must("functions", functions)?,
            min: fields.must("domainMin", end)?,
            max: fields.must("domainMax", end)?,
            result: fields.must("result", plot)?,
        };
        if !domain_ok(graph.min, graph.max) {
            return Err(Invalid::Body);
        }
        Ok(graph)
    }
}

struct Change {
    title: Option<String>,
    functions: Option<Vec<String>>,
    min: Option<Option<f64>>,
    max: Option<Option<f64>>,
    result: Option<Plot>,
}

impl Input for Change {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let change = Change {
            title: fields.maybe("title", title)?,
            functions: fields.maybe("functions", functions)?,
            min: fields.maybe("domainMin", end)?,
            max: fields.maybe("domainMax", end)?,
            result: fields.maybe("result", plot)?,
        };
        let nothing = change.title.is_none()
            && change.functions.is_none()
            && change.min.is_none()
            && change.max.is_none()
            && change.result.is_none();
        if nothing || change.min.is_some() != change.max.is_some() {
            return Err(Invalid::Body);
        }
        if let (Some(min), Some(max)) = (change.min, change.max)
            && !domain_ok(min, max)
        {
            return Err(Invalid::Body);
        }
        Ok(change)
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
    id: String,
    title: String,
    functions: Vec<String>,
    domain_min: Option<f64>,
    domain_max: Option<f64>,
    updated_at: At,
}

#[derive(Serialize)]
struct Graphs {
    graphs: Vec<Summary>,
}

const SUMMARY: &str = r#"id, title, coalesce(functions, '{}'), "domainMin", "domainMax", "updatedAt""#;

fn summary(row: &tokio_postgres::Row) -> Result<Summary, Fail> {
    Ok(Summary {
        id: row.try_get(0)?,
        title: row.try_get(1)?,
        functions: row.try_get(2)?,
        domain_min: row.try_get(3)?,
        domain_max: row.try_get(4)?,
        updated_at: row.try_get(5)?,
    })
}

async fn graphs(ctx: Ctx, (): ()) -> Result<Json<Graphs>, Fail> {
    let sql = format!(r#"select {SUMMARY} from calc_graph where "userId" = $1 order by "updatedAt" desc, id limit 50"#);
    let rows = ctx.db.all("calcGraph.own", &sql, &[&ctx.me()?.id]).await?;
    Ok(Json(Graphs { graphs: rows.iter().map(summary).collect::<Result<_, _>>()? }))
}

#[derive(Serialize)]
struct Full {
    #[serde(flatten)]
    summary: Summary,
    result: Option<Plot>,
}

#[derive(Serialize)]
struct One {
    graph: Full,
}

fn graph_not_found() -> Fail {
    Reply::code(404, "NOT_FOUND", "That doesn't exist (or was removed)").into()
}

async fn graph(ctx: Ctx, (): ()) -> Result<Json<One>, Fail> {
    let sql = format!(r#"select {SUMMARY}, result from calc_graph where id = $1 and "userId" = $2 limit 1"#);
    let row = ctx.db.one("calcGraph.one", &sql, &[&ctx.param("id").to_owned(), &ctx.me()?.id]).await?;
    let Some(row) = row else { return Err(graph_not_found()) };
    let stored: Value = row.try_get(6)?;
    Ok(Json(One { graph: Full { summary: summary(&row)?, result: plot(&stored).ok() } }))
}

/// The result as it is stored: what the schema made of what was sent.
fn stored(plot: &Plot) -> Result<Value, Fail> {
    Value::parse(&js::stringify(plot).map_err(Fail::broke)?).ok_or_else(|| Fail::broke("a plot is JSON"))
}

#[derive(Serialize)]
struct Refused {
    error: String,
    code: &'static str,
    max: i64,
}

async fn create_graph(ctx: Ctx, input: NewGraph) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let tx = ctx.db.begin().await?;
    let lock = "select pg_advisory_xact_lock(hashtext($1))::text";
    tx.all("calcGraph.lock", lock, &[&format!("calc-graphs:{me}")]).await?;
    let count = r#"select count(*) from calc_graph where "userId" = $1"#;
    let held: i64 = match tx.one("calcGraph.count", count, &[me]).await? {
        Some(row) => row.try_get(0)?,
        None => 0,
    };
    if held >= MOST_GRAPHS {
        let error = format!("You can keep up to {MOST_GRAPHS} saved graphs. Delete one to save another");
        let refused = Refused { error, code: "CALC_GRAPH_LIMIT", max: MOST_GRAPHS };
        return Ok(Reply::json(&refused)?.status(StatusCode::CONFLICT));
    }
    let id = id::cuid();
    let sql = r#"insert into calc_graph (id, "userId", title, functions, "domainMin", "domainMax", result, "updatedAt")
        values ($1, $2, $3, $4, $5, $6, $7, $8)"#;
    let result = stored(&input.result)?;
    let args: [&dyn crate::db::Arg; 8] =
        [&id, me, &input.title, &input.functions, &input.min, &input.max, &result, &At::now()];
    tx.all("calcGraph.create", sql, &args).await?;
    tx.commit().await?;
    Reply::json(&Made { id })
}

async fn update_graph(ctx: Ctx, change: Change) -> Result<Json<Done>, Fail> {
    let me = ctx.me()?.id.clone();
    let mut sql = crate::db::Sql::new(r#"update calc_graph set "updatedAt" = "#);
    let now = sql.arg(At::now());
    sql.push(&now);
    if let Some(title) = change.title {
        let at = sql.arg(title);
        sql.push(&format!(", title = {at}"));
    }
    if let Some(functions) = change.functions {
        let at = sql.arg(functions);
        sql.push(&format!(", functions = {at}"));
    }
    if let Some(min) = change.min {
        let at = sql.arg(min);
        sql.push(&format!(r#", "domainMin" = {at}"#));
    }
    if let Some(max) = change.max {
        let at = sql.arg(max);
        sql.push(&format!(r#", "domainMax" = {at}"#));
    }
    if let Some(result) = &change.result {
        let at = sql.arg(stored(result)?);
        sql.push(&format!(", result = {at}"));
    }
    let id = sql.arg(ctx.param("id").to_owned());
    let user = sql.arg(me);
    sql.push(&format!(r#" where id = {id} and "userId" = {user} returning id"#));
    let done = sql.all(&ctx.db, "calcGraph.update").await?;
    if done.is_empty() { Err(graph_not_found()) } else { Ok(Json(Done { ok: true })) }
}

async fn delete_graph(ctx: Ctx, (): ()) -> Result<Json<Done>, Fail> {
    let sql = r#"delete from calc_graph where id = $1 and "userId" = $2 returning id"#;
    let done = ctx.db.all("calcGraph.delete", sql, &[&ctx.param("id").to_owned(), &ctx.me()?.id]).await?;
    if done.is_empty() { Err(graph_not_found()) } else { Ok(Json(Done { ok: true })) }
}
