//! The public request board (`lib/requests/board.server.ts`). Answering a request, which an admin does and the author is
//! told of, is Node's.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use http::{Method, StatusCode};
use serde::Serialize;

use crate::App;
use crate::db::Sql;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At, MAX_SAFE_INTEGER};
use crate::limit::{Limit, READ};
use crate::people::{self, Person};
use crate::reply::{Json, Reply};
use crate::restrictions;
use crate::valid;

const FILE: Limit = Limit::new("requests", 5.0, 3_600_000).by_member();
const VOTE: Limit = Limit::new("request-vote", 60.0, 60_000).by_member();
const STATUSES: [&str; 5] = ["OPEN", "PLANNED", "IN_PROGRESS", "SHIPPED", "DECLINED"];

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/requests", list).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::POST, "/api/requests", create).limit(FILE).idempotent(),
        endpoint(Method::GET, "/api/requests/$id", one).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::POST, "/api/requests/$id/vote", vote).limit(VOTE),
    ]
}

#[derive(Serialize)]
struct Author {
    id: String,
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Request {
    id: String,
    title: String,
    body: String,
    status: String,
    official_note: Option<String>,
    merged_into_id: Option<String>,
    merged_into_title: Option<String>,
    vote_count: i32,
    created_at: At,
    has_voted: bool,
    author: Option<Author>,
}

const SELECT: &str = r#"select f.id, f.title, f.body, f.status::text, f."officialNote", f."mergedIntoId", m.title,
    f."voteCount", f."createdAt", f."authorId"
    from feature_request f left join feature_request m on m.id = f."mergedIntoId""#;

/// The rows with their authors, and which of them the viewer voted on.
async fn shown(app: &App, rows: &[tokio_postgres::Row], viewer: Option<&str>) -> Result<Vec<Request>, Fail> {
    let ids = rows.iter().map(|row| row.try_get(0)).collect::<Result<Vec<String>, _>>()?;
    let authors = rows.iter().map(|row| row.try_get(9)).collect::<Result<Vec<String>, _>>()?;
    let voted = async {
        let Some(viewer) = viewer.filter(|_| !ids.is_empty()) else { return Ok(HashSet::new()) };
        let sql = r#"select "requestId" from feature_request_vote where "userId" = $1 and "requestId" = any($2)"#;
        let rows = app.db.all("featureRequestVote.mine", sql, &[&viewer, &ids]).await?;
        Ok(rows.iter().map(|row| row.try_get(0)).collect::<Result<HashSet<String>, _>>()?)
    };
    let (people, voted): (HashMap<String, Arc<Person>>, _) = tokio::try_join!(people::fresh(app, &authors), voted)?;
    rows.iter()
        .zip(ids)
        .zip(authors)
        .map(|((row, id), author)| {
            Ok(Request {
                title: row.try_get(1)?,
                body: row.try_get(2)?,
                status: row.try_get(3)?,
                official_note: row.try_get(4)?,
                merged_into_id: row.try_get(5)?,
                merged_into_title: row.try_get(6)?,
                vote_count: row.try_get(7)?,
                created_at: row.try_get(8)?,
                has_voted: voted.contains(&id),
                author: people.get(&author).map(|person| Author {
                    id: person.id.clone(),
                    name: person.name.clone(),
                    handle: person.handle.clone(),
                    image: person.image.clone(),
                }),
                id,
            })
        })
        .collect()
}

/// `requestListQuerySchema`.
struct Board {
    status: Option<&'static str>,
    sort: &'static str,
    q: String,
    cursor: Option<String>,
    limit: i64,
}

impl Input for Board {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let query = given.query;
        Ok(Board {
            status: query.one_of("status", &STATUSES)?,
            sort: query.one_of("sort", &["top", "new", "status"])?.unwrap_or("top"),
            q: query.trimmed("q", 0..=80)?.unwrap_or_default().to_owned(),
            cursor: query.text("cursor", 0..=80)?.map(str::to_owned),
            limit: query.integer("limit", 1..=50)?.unwrap_or(20),
        })
    }
}

/// The counts of each status, in the board's order.
#[derive(Default, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
struct Counts {
    open: i64,
    planned: i64,
    in_progress: i64,
    shipped: i64,
    declined: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    requests: Vec<Request>,
    next_cursor: Option<String>,
    counts: Counts,
}

async fn list(ctx: Ctx, asked: Board) -> Result<Json<Page>, Fail> {
    // `parseInt(cursor, 10) || 0`. The database refuses a skip below nothing or past its numbers, as it refuses Node's.
    let skip = asked.cursor.as_deref().and_then(js::parse_int).filter(|n| !n.is_nan()).unwrap_or(0.0);
    if skip.abs() > MAX_SAFE_INTEGER as f64 {
        return Err(Fail::broke("a cursor past every row"));
    }
    let skip = skip as i64;
    let mut sql = Sql::new(SELECT);
    sql.push(r#" where f."mergedIntoId" is null"#);
    if let Some(status) = asked.status {
        let status = sql.arg(status);
        sql.push(&format!(r#" and f.status = {status}::text::"RequestStatus""#));
    }
    if !asked.q.is_empty() {
        let q = sql.arg(format!("%{}%", asked.q));
        sql.push(&format!(" and (f.title ilike {q} or f.body ilike {q})"));
    }
    sql.push(match asked.sort {
        "new" => r#" order by f."createdAt" desc, f.id desc"#,
        "status" => r#" order by f.status, f."voteCount" desc, f.id desc"#,
        _ => r#" order by f."voteCount" desc, f."createdAt" desc, f.id desc"#,
    });
    let (most, skipped) = (sql.arg(asked.limit + 1), sql.arg(skip));
    sql.push(&format!(" limit {most} offset {skipped}"));
    let grouped = r#"select status::text, count(*) from feature_request where "mergedIntoId" is null group by status"#;
    let (mut rows, grouped) =
        tokio::try_join!(sql.all(&ctx.db, "featureRequest.board"), ctx.db.all("featureRequest.counts", grouped, &[]))?;
    let has_more = rows.len() as i64 > asked.limit;
    rows.truncate(asked.limit as usize);
    let mut counts = Counts::default();
    for row in &grouped {
        let count: i64 = row.try_get(1)?;
        match row.try_get::<_, &str>(0)? {
            "OPEN" => counts.open = count,
            "PLANNED" => counts.planned = count,
            "IN_PROGRESS" => counts.in_progress = count,
            "SHIPPED" => counts.shipped = count,
            _ => counts.declined = count,
        }
    }
    let viewer = ctx.member().map(|member| member.id.as_str());
    Ok(Json(Page {
        requests: shown(&ctx, &rows, viewer).await?,
        next_cursor: has_more.then(|| (skip + asked.limit).to_string()),
        counts,
    }))
}

async fn find(app: &App, id: &str, viewer: Option<&str>) -> Result<Option<Request>, Fail> {
    let sql = format!("{SELECT} where f.id = $1");
    let rows = app.db.all("featureRequest.one", &sql, &[&id]).await?;
    Ok(shown(app, &rows, viewer).await?.pop())
}

async fn one(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let viewer = ctx.member().map(|member| member.id.as_str());
    match find(&ctx, ctx.param("id"), viewer).await? {
        Some(request) => Reply::json(&request),
        None => Ok(Reply::error(404, "Not found")),
    }
}

/// `requestCreateSchema`.
struct New {
    title: String,
    body: String,
}

impl Input for New {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let body = valid::object(given.body)?;
        Ok(New {
            title: body.must("title", valid::trimmed(6..=120))?.to_owned(),
            body: body.must("body", valid::trimmed(10..=4000))?.to_owned(),
        })
    }
}

async fn create(ctx: Ctx, new: New) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    // The board is public text that others read, so a timeout on replying holds for a new request.
    if let Some(refused) = restrictions::refusal(&ctx, me, "comment").await? {
        return Ok(refused);
    }
    let request = id::cuid();
    let tx = ctx.db.begin().await?;
    let sql = r#"insert into feature_request (id, "authorId", title, body, "voteCount", "updatedAt")
        values ($1, $2, $3, $4, 1, $5)"#;
    tx.all("featureRequest.create", sql, &[&request, me, &new.title, &new.body, &At::now()]).await?;
    let sql = r#"insert into feature_request_vote ("requestId", "userId") values ($1, $2)"#;
    tx.all("featureRequestVote.create", sql, &[&request, me]).await?;
    tx.commit().await?;
    let mut made = find(&ctx, &request, Some(me)).await?.ok_or_else(|| Fail::broke("the request is gone"))?;
    made.has_voted = true;
    Ok(Reply::json(&made)?.status(StatusCode::CREATED))
}

async fn vote(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"select id, status::text, "mergedIntoId" from feature_request where id = $1"#;
    let node = async |id: &str| {
        let row = ctx.db.one("featureRequest.merge", sql, &[&id]).await?;
        row.map(|row| {
            Ok::<_, Fail>((
                row.try_get::<_, String>(0)?,
                row.try_get::<_, String>(1)?,
                row.try_get::<_, Option<String>>(2)?,
            ))
        })
        .transpose()
    };
    let Some(mut target) = node(ctx.param("id")).await? else {
        return Ok(Reply::error(404, "Request not found"));
    };
    // A vote follows a merge, at most ten times, and never round a circle.
    let mut seen = HashSet::from([target.0.clone()]);
    for _ in 0..10 {
        let Some(into): Option<&String> = target.2.as_ref() else { break };
        if seen.contains(into) {
            break;
        }
        let Some(next): Option<(String, String, Option<String>)> = node(into).await? else { break };
        seen.insert(next.0.clone());
        target = next;
    }
    let (request, status, merged) = target;
    if merged.is_some_and(|into| !into.is_empty()) || status == "SHIPPED" || status == "DECLINED" {
        return Ok(Reply::error(409, "This request is closed to new votes"));
    }

    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Voted<'a> {
        request_id: &'a str,
        vote_count: i32,
        has_voted: bool,
    }
    let tx = ctx.db.begin().await?;
    let sql = r#"select 1 from feature_request_vote where "requestId" = $1 and "userId" = $2"#;
    let had = tx.one("featureRequestVote.one", sql, &[&request, me]).await?.is_some();
    let change = if had {
        r#"delete from feature_request_vote where "requestId" = $1 and "userId" = $2 returning 1"#
    } else {
        r#"insert into feature_request_vote ("requestId", "userId") values ($1, $2) returning 1"#
    };
    // Of two at once, the second finds nothing to take away, or the vote there already: it fails, and counts nothing.
    if tx.all("featureRequestVote.toggle", change, &[&request, me]).await?.is_empty() {
        return Err(Fail::broke("the vote was taken back twice"));
    }
    let count = r#"update feature_request set "voteCount" = "voteCount" + $2, "updatedAt" = $3 where id = $1
        returning "voteCount""#;
    let step: i32 = if had { -1 } else { 1 };
    let row = tx.one("featureRequest.count", count, &[&request, &step, &At::now()]).await?;
    let count: i32 = row.ok_or_else(|| Fail::broke("the request is gone"))?.try_get(0)?;
    tx.commit().await?;
    let vote_count = if had { count.max(0) } else { count };
    Reply::json(&Voted { request_id: &request, vote_count, has_voted: !had })
}
