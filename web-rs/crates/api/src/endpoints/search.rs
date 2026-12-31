//! Finding people (`lib/search/people.server.ts`), and searches a member has kept (`lib/search/saved.server.ts`).

use http::Method;
use serde::{Deserialize, Serialize};

use crate::App;
use crate::cache::Keep;
use crate::client_ip::limited;
use crate::db::{Arg, Sql};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Query, Who, endpoint};
use crate::fail::Fail;
use crate::fuzzy::{self, Terms};
use crate::id::cuid;
use crate::js::{self, At};
use crate::limit::Limit;
use crate::people::{self, Person};
use crate::reply::{Json, Reply};
use crate::valid::{array, boolean, object, text, trimmed};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/search/saved", saved),
        endpoint(Method::POST, "/api/search/saved", save),
        endpoint(Method::PATCH, "/api/search/saved/$id", alter).limit(OF_ONE),
        endpoint(Method::DELETE, "/api/search/saved/$id", forget).limit(OF_ONE),
        endpoint(Method::GET, "/api/users/search", users).for_whom(Who::Anybody),
    ]
}

const MOST_SAVED: i64 = 25;
const OF_ONE: Limit = Limit::new("mutation:search/saved.:id", 30.0, 60_000).by_member();
/// Counted inside the handler, by the address.
const SAVING: Limit = Limit::new("saved-search", 30.0, 60_000);

struct NewSearch {
    query: String,
    types: Vec<String>,
    alerts: bool,
}

impl Input for NewSearch {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let types = fields.maybe("types", array(0..=12, text(0..=24)))?;
        Ok(NewSearch {
            query: fields.must("query", trimmed(1..=200))?.to_owned(),
            types: types.unwrap_or_default().into_iter().map(str::to_owned).collect(),
            alerts: fields.maybe("alerts", boolean)?.unwrap_or(false),
        })
    }
}

#[derive(Serialize)]
struct Kept {
    saved: Search,
}

async fn save(ctx: Ctx, new: NewSearch) -> Result<Reply, Fail> {
    if let Some(refused) = ctx.limiter.check_here(&SAVING, &limited(&ctx.ip())) {
        return Ok(refused);
    }
    let me = &ctx.me()?.id;
    let sql = r#"select count(*) from custom_feed where "ownerId" = $1 and kind = 'search'"#;
    let count: i64 = ctx.db.one("customFeed.countSearches", sql, &[me]).await?.map_or(Ok(0), |row| row.try_get(0))?;
    if count >= MOST_SAVED {
        return Ok(Reply::error(400, "LIMIT"));
    }
    let (id, now) = (cuid(), At::now());
    let name = js::stored(&new.query, 60);
    let none: Vec<String> = Vec::new();
    let sql = r#"insert into custom_feed (id, "ownerId", kind, name, query, types, notify, tags, keywords, "updatedAt")
        values ($1, $2, 'search', $3, $4, $5, $6, $7, $7, $8) returning "createdAt""#;
    let args: [&dyn Arg; 8] = [&id, me, &name, &new.query, &new.types, &new.alerts, &none, &now];
    let row = ctx.db.one("customFeed.saveSearch", sql, &args).await?;
    let created_at = row.ok_or_else(|| Fail::broke("nothing was written"))?.try_get(0)?;
    ctx.cache.drop_key(&format!("saved-search:list:{me}")).await;
    Reply::json(&Kept { saved: Search { id, query: new.query, types: new.types, alerts: new.alerts, created_at } })
}

struct Alerts(Option<bool>);

impl Input for Alerts {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Alerts(object(given.body)?.maybe("alerts", boolean)?))
    }
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

async fn alter(ctx: Ctx, Alerts(alerts): Alerts) -> Result<Reply, Fail> {
    let Some(alerts) = alerts else { return Ok(Reply::error(400, "Invalid input")) };
    let me = &ctx.me()?.id;
    let sql = r#"update custom_feed set notify = $3, "updatedAt" = $4
        where id = $1 and "ownerId" = $2 and kind = 'search' returning id"#;
    let args: [&dyn Arg; 4] = [&ctx.param("id"), me, &alerts, &At::now()];
    if ctx.db.one("customFeed.alerts", sql, &args).await?.is_none() {
        return Ok(Reply::error(404, "NOT_FOUND"));
    }
    ctx.cache.drop_key(&format!("saved-search:list:{me}")).await;
    Reply::json(&Done { ok: true })
}

async fn forget(ctx: Ctx, (): ()) -> Result<Json<Done>, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"delete from custom_feed where id = $1 and "ownerId" = $2 and kind = 'search' returning id"#;
    ctx.db.all("customFeed.forgetSearch", sql, &[&ctx.param("id"), me]).await?;
    ctx.cache.drop_key(&format!("saved-search:list:{me}")).await;
    Ok(Json(Done { ok: true }))
}

#[derive(Serialize)]
struct Saved {
    saved: std::sync::Arc<Vec<Search>>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Search {
    id: String,
    query: String,
    types: Vec<String>,
    alerts: bool,
    created_at: At,
}

async fn saved(ctx: Ctx, (): ()) -> Result<Json<Saved>, Fail> {
    let me = &ctx.me()?.id;
    let load = async || {
        let sql = r#"select id, coalesce(query, ''), coalesce(types, '{}'), notify, "createdAt" from custom_feed
            where "ownerId" = $1 and kind = 'search' order by "createdAt" desc, id limit $2"#;
        let rows = ctx.db.all("customFeed.searches", sql, &[me, &MOST_SAVED]).await?;
        let search = |row: &tokio_postgres::Row| {
            Ok(Search {
                id: row.try_get(0)?,
                query: row.try_get(1)?,
                types: row.try_get(2)?,
                alerts: row.try_get(3)?,
                created_at: row.try_get(4)?,
            })
        };
        rows.iter().map(search).collect::<Result<_, Fail>>()
    };
    // Whoever saves or drops one drops the key.
    Ok(Json(Saved { saved: ctx.cache.get(&format!("saved-search:list:{me}"), Keep::ms(30_000).here(), load).await? }))
}

/// Asked at every key, so it is generous, and whoever is past it finds nobody and is told no more.
const TYPED: Limit = Limit::new("users-search", 60.0, 60_000);
const MOST_FOUND: usize = 5;
/// Rows Postgres brings to be scored.
const CANDIDATES: i64 = 80;
/// A query that so many match is a common one, and no index helps it.
const COMMON: i32 = 300;

#[derive(Default, Serialize)]
struct Found {
    users: Vec<Person>,
}

async fn users(ctx: Ctx, query: Query) -> Result<Json<Found>, Fail> {
    if ctx.limiter.check(&TYPED, &ctx.ip()).await.is_some() {
        return Ok(Json(Found::default()));
    }
    let q = js::trim(query.first("q").unwrap_or_default());
    if q.is_empty() {
        return Ok(Json(Found::default()));
    }
    let me = ctx.member().map(|user| user.id.as_str());
    match find_people(&ctx, js::head(q, 100), me, MOST_FOUND).await {
        Ok(users) => Ok(Json(Found { users })),
        Err(error) => {
            eprintln!("[api] user search: {error:?}");
            Ok(Json(Found::default()))
        }
    }
}

/// `searchPeople`: by the name the site shows for them, their own, their handle, their user name, and their bio last.
pub(super) async fn find_people(app: &App, raw: &str, except: Option<&str>, most: usize) -> Result<Vec<Person>, Fail> {
    let marks = &app.build.diacritics;
    let terms = Terms::new(raw, marks);
    if terms.q.is_empty() {
        return Ok(Vec::new());
    }
    let is_common = {
        let mut sql = Sql::new(r#"select count(*)::int from (select 1 from "user" x where "#);
        let mut any = Vec::new();
        for pattern in terms.probes() {
            let pattern = sql.arg(pattern);
            any.extend(
                ["username", "handle", "name"].map(|c| format!("{} like {pattern}", fuzzy::norm(&format!("x.{c}")))),
            );
        }
        sql.push(&format!("{} limit {COMMON}) t", any.join(" or ")));
        let row = sql.one(&app.read, "user.searchProbe").await?;
        row.map_or(Ok(0), |row| row.try_get::<_, i32>(0))? >= COMMON
    };
    let mut sql = Sql::default();
    let except = except.map(|id| format!("and u.id <> {}", sql.arg(id.to_owned()))).unwrap_or_default();
    let bound = terms.bind(&mut sql);
    if is_common {
        // Each column is folded once for a row. `offset 0` keeps the planner from doing it again in every condition.
        let folded = |names: &[&str]| names.iter().map(|name| format!("s.n_{name}")).collect::<Vec<_>>();
        let columns = [("name", "u.name"), ("username", "u.username"), ("handle", "u.handle")];
        let columns = columns.into_iter().chain([("display", r#"p."displayName""#), ("bio", "p.bio")]);
        let columns = columns.map(|(name, column)| format!("{} as n_{name}", fuzzy::norm(column))).collect::<Vec<_>>();
        sql.push(&format!(
            r#"select s.id, s.name, s.username, s.handle, s.display_name, s.bio, s.follower_count from (
                select u.id, u.name, u.username, u.handle, p."displayName" as display_name, p.bio,
                    u."followerCount" as follower_count, {}
                from "user" u left join user_profile p on p."userId" = u.id where true {except} offset 0) s
            where {} order by {} desc, s.follower_count desc"#,
            columns.join(", "),
            bound.recall(&folded(&["name", "username", "handle", "display", "bio"])),
            bound.rank(&folded(&["name", "username", "handle", "display"])),
        ));
    } else {
        let folded = |names: &[&str]| names.iter().map(|name| fuzzy::norm(name)).collect::<Vec<_>>();
        sql.push(&format!(
            r#"select u.id, u.name, u.username, u.handle, p."displayName", p.bio, u."followerCount"
            from "user" u left join user_profile p on p."userId" = u.id
            where u.id in (select x.id from "user" x where {}
                union select q."userId" from user_profile q where {}) {except}
            order by {} desc, u."followerCount" desc"#,
            bound.recall(&folded(&["x.name", "x.username", "x.handle"])),
            bound.recall(&folded(&[r#"q."displayName""#, "q.bio"])),
            bound.rank(&folded(&["u.name", "u.username", "u.handle", r#"p."displayName""#])),
        ));
    }
    sql.push(&format!(" limit {CANDIDATES}"));
    let mut scored = Vec::new();
    for row in &sql.all(&app.read, "user.search").await? {
        let text = |at: usize| row.try_get::<_, Option<&str>>(at);
        let fields = [(text(4)?, 1.0), (text(1)?, 0.97), (text(3)?, 0.95), (text(2)?, 0.9), (text(5)?, 0.45)];
        let score = fuzzy::with_popularity(fuzzy::score(&terms.q, &fields, marks), row.try_get(6)?);
        if score >= fuzzy::FLOOR {
            scored.push((score, row.try_get::<_, String>(0)?));
        }
    }
    scored.sort_by(|(a, _), (b, _)| b.total_cmp(a));
    let ids: Vec<String> = scored.into_iter().take(most).map(|(_, id)| id).collect();
    // The replica may be a moment behind, so the database itself says who is still there. An account that is about to
    // be deleted is hidden at once.
    let sql = format!(
        r#"select {} from {} where u.id = any($1) and u."deletionScheduledAt" is null"#,
        people::COLUMNS,
        people::FROM
    );
    let found = app.db.all("user.searchDisplay", &sql, &[&ids]).await?;
    let found = found.iter().map(|row| Person::read(app, row, 0)).collect::<Result<Vec<_>, Fail>>()?;
    Ok(ids.iter().filter_map(|id| found.iter().find(|person| person.id == *id).cloned()).collect())
}
