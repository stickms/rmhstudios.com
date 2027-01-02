//! Whom to suggest as a member types `@` (`lib/feed/api/feed.mention-search.server.ts`).

use std::collections::HashSet;

use http::Method;
use serde::Serialize;

use crate::App;
use crate::cache::Keep;
use crate::db::{Arg, Sql};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::fuzzy::{escape_like, norm, normalize_query};
use crate::js;
use crate::limit::Limit;
use crate::people::{self, Person};
use crate::reply::Reply;

const MENTIONS: Limit = Limit::new("mention-search", 40.0, 60_000).saying("Rate limited");

pub fn endpoints() -> Vec<Endpoint> {
    vec![endpoint(Method::GET, "/api/feed/mention-search", mentions).for_whom(Who::Anybody).limit(MENTIONS)]
}

struct Typed(String);

impl Input for Typed {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Typed(js::trim(given.query.last("q").unwrap_or_default()).to_owned()))
    }
}

#[derive(Serialize)]
struct Users {
    users: Vec<Person>,
}

/// Newest follows read in each direction for the suggestions before anything is typed.
const EDGES: i64 = 50;

/// Whom to suggest for `@q`: an exact handle, then whom both follow, whom the viewer follows, who follows the viewer.
async fn suggest(app: &App, q: &str, viewer: Option<&str>) -> Result<Vec<Person>, Fail> {
    let exact = q.to_lowercase();
    let ids: Vec<String> = if !q.is_empty() {
        let needle = format!("%{}%", escape_like(&normalize_query(q, &app.build.diacritics)));
        let mut sql = Sql::new(r#"select id from "user" where handle is not null"#);
        let viewer = viewer.map(|viewer| sql.arg(viewer.to_owned()));
        if let Some(viewer) = &viewer {
            sql.push(&format!(" and id <> {viewer}"));
        }
        let needle = sql.arg(needle);
        let says = ["handle", "username", "name"].map(|column| format!("{} like {needle}", norm(column)));
        let typed = sql.arg(exact.clone());
        sql.push(&format!(" and ({}) order by (lower(handle) = {typed}) desc, ", says.join(" or ")));
        if let Some(viewer) = &viewer {
            sql.push(&format!(
                r#"((case when exists (select 1 from follow f where f."followerId" = {viewer}
                        and f."followingId" = "user".id) then 2 else 0 end)
                    + (case when exists (select 1 from follow f where f."followingId" = {viewer}
                        and f."followerId" = "user".id) then 1 else 0 end)) desc, "#
            ));
        }
        sql.push("handle asc, id asc limit 50");
        let rows = sql.all(&app.db, "user.mentionSearch").await?;
        rows.iter().map(|row| Ok(row.try_get(0)?)).collect::<Result<_, Fail>>()?
    } else if let Some(viewer) = viewer {
        let out = r#"select "followingId" from follow where "followerId" = $1 order by "createdAt" desc, id limit $2"#;
        let back = r#"select "followerId" from follow where "followingId" = $1 order by "createdAt" desc, id limit $2"#;
        let args: [&dyn Arg; 2] = [&viewer, &EDGES];
        let (out, back) =
            tokio::try_join!(app.db.all("follow.newestOut", out, &args), app.db.all("follow.newestIn", back, &args))?;
        let column = |rows: &[tokio_postgres::Row]| {
            rows.iter().map(|row| Ok(row.try_get(0)?)).collect::<Result<Vec<String>, Fail>>()
        };
        let (out, back) = (column(&out)?, column(&back)?);
        // Mutuals, then whom they follow, then their followers.
        let mutual = out.iter().filter(|id| back.contains(id));
        let followed = out.iter().filter(|id| !back.contains(id));
        let followers = back.iter().filter(|id| !out.contains(id));
        let mut seen = HashSet::new();
        let all = mutual.chain(followed).chain(followers).filter(|id| seen.insert(id.as_str()));
        all.filter(|id| id.as_str() != viewer).take(50).cloned().collect()
    } else {
        let sql = r#"select id from "user" where handle is not null and "deletionScheduledAt" is null
            order by "followerCount" desc, id limit 50"#;
        let rows = app.db.all("user.mostFollowed", sql, &[]).await?;
        rows.iter().map(|row| Ok(row.try_get(0)?)).collect::<Result<_, Fail>>()?
    };
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    // By handle as `localeCompare` sorts, which the scores below keep among themselves. An account about to be deleted
    // is never suggested.
    let sql = format!(
        r#"select {} from {} where u.id = any($1) and u.handle is not null and u."deletionScheduledAt" is null
            order by u.handle collate "en-x-icu""#,
        people::COLUMNS,
        people::FROM
    );
    let rows = app.db.all("user.suggested", &sql, &[&ids]).await?;
    let mut found = rows.iter().map(|row| Person::read(app, row, 0)).collect::<Result<Vec<_>, _>>()?;
    let (mut following, mut followers) = (HashSet::new(), HashSet::new());
    if let Some(viewer) = viewer
        && !found.is_empty()
    {
        let ids: Vec<String> = found.iter().map(|person| person.id.clone()).collect();
        let sql = r#"select "followerId", "followingId" from follow
            where ("followerId" = $1 and "followingId" = any($2)) or ("followingId" = $1 and "followerId" = any($2))"#;
        let args: [&dyn Arg; 2] = [&viewer, &ids];
        for row in app.db.all("follow.between", sql, &args).await? {
            let (from, to): (String, String) = (row.try_get(0)?, row.try_get(1)?);
            if from == viewer {
                following.insert(to);
            } else {
                followers.insert(from);
            }
        }
    }
    found.sort_by_key(|person| {
        let is_exact = person.handle.as_ref().is_some_and(|handle| handle.to_lowercase() == exact);
        let score = 2 * u8::from(following.contains(&person.id)) + u8::from(followers.contains(&person.id));
        std::cmp::Reverse((is_exact, score))
    });
    found.truncate(15);
    Ok(found)
}

async fn mentions(ctx: Ctx, Typed(q): Typed) -> Result<Reply, Fail> {
    let viewer = ctx.member().map(|user| user.id.as_str());
    // Kept half a minute for each viewer and word, by both servers.
    let key = format!("mention-search:{}:{}", viewer.unwrap_or("anon"), q.to_lowercase());
    let users = ctx.cache.get(&key, Keep::ms(30_000), async || suggest(&ctx, &q, viewer).await).await?;
    Reply::json(&Users { users: (*users).clone() })
}
