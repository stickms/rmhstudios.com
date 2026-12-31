//! The public request board (`lib/requests/board.server.ts`). Filing and the admin's answer stay with Node: the first
//! asks about restrictions under an idempotency key, the second notifies the author and writes the audit log.

use std::collections::{HashMap, HashSet};

use http::Method;
use serde::{Serialize, Serializer, ser::SerializeMap};
use tokio_postgres::Row;

use crate::db::{Arg, Sql};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At};
use crate::limit::{Limit, READ};
use crate::reply::{Json, Reply};

const STATUSES: &[&str] = &["OPEN", "PLANNED", "IN_PROGRESS", "SHIPPED", "DECLINED"];
const MOST_HOPS: usize = 10;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/requests", list).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::GET, "/api/requests/$id", one).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::POST, "/api/requests/$id/vote", vote)
            .limit(Limit::new("request-vote", 60.0, 60_000).by_member()),
    ]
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

#[derive(Serialize)]
struct Author {
    id: String,
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
}

const SELECT: &str = r#"select r.id, r.title, r.body, r.status::text, r."officialNote", r."mergedIntoId",
    m.title, r."voteCount", r."createdAt", u.id, coalesce(up."displayName", u.name), u.handle,
    coalesce(up."customImage", u.image)
    from feature_request r left join feature_request m on m.id = r."mergedIntoId"
    left join "user" u on u.id = r."authorId" left join user_profile up on up."userId" = u.id"#;

fn read(row: &Row) -> Result<Request, Fail> {
    let author: Option<String> = row.try_get(9)?;
    Ok(Request {
        id: row.try_get(0)?,
        title: row.try_get(1)?,
        body: row.try_get(2)?,
        status: row.try_get(3)?,
        official_note: row.try_get(4)?,
        merged_into_id: row.try_get(5)?,
        merged_into_title: row.try_get(6)?,
        vote_count: row.try_get(7)?,
        created_at: row.try_get(8)?,
        has_voted: false,
        author: match author {
            Some(id) => Some(Author { id, name: row.try_get(10)?, handle: row.try_get(11)?, image: row.try_get(12)? }),
            None => None,
        },
    })
}

async fn voted(ctx: &Ctx, mut requests: Vec<Request>) -> Result<Vec<Request>, Fail> {
    let Some(user) = ctx.member().filter(|_| !requests.is_empty()) else { return Ok(requests) };
    let ids: Vec<String> = requests.iter().map(|r| r.id.clone()).collect();
    let sql = r#"select "requestId" from feature_request_vote where "userId" = $1 and "requestId" = any($2)"#;
    let args: [&dyn Arg; 2] = [&user.id, &ids];
    let rows = ctx.db.all("featureRequestVote.mine", sql, &args).await?;
    let mine = rows.iter().map(|row| row.try_get(0)).collect::<Result<HashSet<String>, _>>()?;
    for request in &mut requests {
        request.has_voted = mine.contains(&request.id);
    }
    Ok(requests)
}

struct Ask {
    status: Option<&'static str>,
    sort: &'static str,
    q: Option<String>,
    skip: i64,
    limit: i64,
}

impl Input for Ask {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let query = given.query;
        let cursor = query.text("cursor", 0..=80)?;
        Ok(Ask {
            status: query.one_of("status", STATUSES)?,
            sort: query.one_of("sort", &["top", "new", "status"])?.unwrap_or("top"),
            q: query.trimmed("q", 0..=80)?.filter(|q| !q.is_empty()).map(str::to_owned),
            skip: js::parse_int(cursor.unwrap_or("0")).map_or(0, |n| n as i64),
            limit: query.integer("limit", 1..=50)?.unwrap_or(20),
        })
    }
}

/// How many there are in each status, in the board's order.
struct Counts(HashMap<String, i64>);

impl Serialize for Counts {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(STATUSES.len()))?;
        for status in STATUSES {
            map.serialize_entry(status, &self.0.get(*status).copied().unwrap_or(0))?;
        }
        map.end()
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Board {
    requests: Vec<Request>,
    next_cursor: Option<String>,
    counts: Counts,
}

async fn list(ctx: Ctx, ask: Ask) -> Result<Json<Board>, Fail> {
    // A negative start is an error of the database's in Node.
    if ask.skip < 0 {
        return Err(Fail::Node);
    }
    let mut sql = Sql::new(SELECT);
    sql.push(r#" where r."mergedIntoId" is null"#);
    if let Some(status) = ask.status {
        let status = sql.arg(status.to_owned());
        sql.push(&format!(r#" and r.status = {status}::text::"RequestStatus""#));
    }
    if let Some(q) = ask.q {
        // `contains`, as the query builder writes it: the words' own `%` and `_` are wildcards.
        let q = sql.arg(format!("%{q}%"));
        sql.push(&format!(" and (r.title ilike {q} or r.body ilike {q})"));
    }
    sql.push(match ask.sort {
        "new" => r#" order by r."createdAt" desc, r.id desc"#,
        "status" => r#" order by r.status asc, r."voteCount" desc, r.id desc"#,
        _ => r#" order by r."voteCount" desc, r."createdAt" desc, r.id desc"#,
    });
    sql.push(&format!(" limit {} offset {}", ask.limit + 1, ask.skip));
    let counted = r#"select status::text, count(*) from feature_request where "mergedIntoId" is null group by status"#;
    let (rows, counts) =
        tokio::try_join!(sql.all(&ctx.db, "featureRequest.list"), ctx.db.all("featureRequest.counts", counted, &[]))?;
    let has_more = rows.len() as i64 > ask.limit;
    let requests = rows.iter().take(ask.limit as usize).map(read).collect::<Result<Vec<_>, _>>()?;
    let counts = counts
        .iter()
        .map(|row| Ok((row.try_get(0)?, row.try_get(1)?)))
        .collect::<Result<HashMap<String, i64>, Fail>>()?;
    Ok(Json(Board {
        requests: voted(&ctx, requests).await?,
        next_cursor: has_more.then(|| (ask.skip + ask.limit).to_string()),
        counts: Counts(counts),
    }))
}

async fn one(ctx: Ctx, (): ()) -> Result<Json<Request>, Fail> {
    let sql = format!("{SELECT} where r.id = $1");
    let row = ctx.db.one("featureRequest.one", &sql, &[&ctx.param("id")]).await?;
    let Some(row) = row else { return Err(Reply::error(404, "Not found").into()) };
    let mut found = voted(&ctx, vec![read(&row)?]).await?;
    Ok(Json(found.remove(0)))
}

struct Target {
    id: String,
    status: String,
    merged_into: Option<String>,
}

async fn node(ctx: &Ctx, id: &str) -> Result<Option<Target>, Fail> {
    let sql = r#"select id, status::text, "mergedIntoId" from feature_request where id = $1"#;
    let row = ctx.db.one("featureRequest.node", sql, &[&id]).await?;
    row.map(|row| Ok(Target { id: row.try_get(0)?, status: row.try_get(1)?, merged_into: row.try_get(2)? })).transpose()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Voted {
    request_id: String,
    vote_count: i32,
    has_voted: bool,
}

/// One vote a member, on the request that a duplicate was merged into.
async fn vote(ctx: Ctx, (): ()) -> Result<Json<Voted>, Fail> {
    let me = ctx.me()?.id.clone();
    let Some(mut current) = node(&ctx, ctx.param("id")).await? else {
        return Err(Reply::error(404, "Request not found").into());
    };
    let mut seen = HashSet::from([current.id.clone()]);
    for _ in 0..MOST_HOPS {
        let Some(next) = current.merged_into.clone().filter(|next| !seen.contains(next)) else { break };
        let Some(found) = node(&ctx, &next).await? else { break };
        seen.insert(found.id.clone());
        current = found;
    }
    if current.merged_into.is_some() || matches!(current.status.as_str(), "SHIPPED" | "DECLINED") {
        return Err(Reply::error(409, "This request is closed to new votes").into());
    }
    let id = current.id;
    let tx = ctx.db.begin().await?;
    let sql = r#"select 1 from feature_request_vote where "requestId" = $1 and "userId" = $2"#;
    let has_voted = tx.one("featureRequestVote.one", sql, &[&id, &me]).await?.is_none();
    let (change, step) = if has_voted {
        (r#"insert into feature_request_vote ("requestId", "userId") values ($1, $2)"#, 1)
    } else {
        (r#"delete from feature_request_vote where "requestId" = $1 and "userId" = $2"#, -1)
    };
    tx.all("featureRequestVote.toggle", change, &[&id, &me]).await?;
    let sql = r#"update feature_request set "voteCount" = "voteCount" + $2, "updatedAt" = $3 where id = $1
        returning "voteCount""#;
    let args: [&dyn Arg; 3] = [&id, &step, &At::now()];
    let row = tx.one("featureRequest.count", sql, &args).await?;
    let mut vote_count: i32 = row.ok_or_else(|| Fail::broke("the request is gone"))?.try_get(0)?;
    tx.commit().await?;
    if !has_voted {
        vote_count = vote_count.max(0);
    }
    Ok(Json(Voted { request_id: id, vote_count, has_voted }))
}
