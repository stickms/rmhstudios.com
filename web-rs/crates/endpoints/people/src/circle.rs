//! A member's close friends (`lib/circle.server.ts`). Only its owner reads it, and nobody is told of a change.

use std::collections::HashSet;

use http::Method;
use serde::Serialize;

use crate::db::Arg;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::limit::Limit;
use crate::people::{self, Person};
use crate::reply::{Json, Reply};
use crate::valid::{self, object};
use crate::visible;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/circle", circle),
        endpoint(Method::PUT, "/api/circle", set).limit(Limit::new("circle", 20.0, 60_000)),
    ]
}

const MAX_CIRCLE: usize = 150;

#[derive(Serialize)]
struct Circle {
    members: Vec<Person>,
    candidates: Vec<Person>,
}

async fn members_of(ctx: &Ctx, owner: &str) -> Result<Vec<String>, Fail> {
    let sql = r#"select "memberId" from close_friend where "ownerId" = $1"#;
    visible::ids(ctx, "closeFriend.members", sql, owner).await
}

async fn circle(ctx: Ctx, (): ()) -> Result<Json<Circle>, Fail> {
    let me = &ctx.me()?.id;
    let (members, following) = tokio::try_join!(members_of(&ctx, me), super::timeline::follows(&ctx, me))?;
    let mut seen = HashSet::new();
    let pool: Vec<&String> = following.iter().chain(&members).filter(|id| seen.insert(id.as_str())).collect();
    let sql = format!("select {} from {} where u.id = any($1)", people::COLUMNS, people::FROM);
    let candidates = if pool.is_empty() {
        Vec::new()
    } else {
        let pool: Vec<&str> = pool.iter().map(|id| id.as_str()).collect();
        let rows = ctx.db.all("user.circlePool", &sql, &[&pool]).await?;
        rows.iter().map(|row| Person::read(&ctx, row, 0)).collect::<Result<Vec<_>, _>>()?
    };
    let members: HashSet<&str> = members.iter().map(String::as_str).collect();
    let members = candidates.iter().filter(|person| members.contains(person.id.as_str())).cloned().collect();
    Ok(Json(Circle { members, candidates }))
}

struct Chosen(Vec<String>);

impl Input for Chosen {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let ids = object(given.body)?.must("userIds", valid::array(0..=MAX_CIRCLE, valid::text(1..=64)))?;
        Ok(Chosen(ids.into_iter().map(str::to_owned).collect()))
    }
}

#[derive(Serialize)]
struct Set {
    ok: bool,
    count: usize,
}

async fn set(ctx: Ctx, Chosen(chosen): Chosen) -> Result<Json<Set>, Fail> {
    let me = &ctx.me()?.id;
    let mut seen = HashSet::new();
    let unique: Vec<String> = chosen.iter().filter(|id| *id != me && seen.insert(id.as_str())).cloned().collect();
    if !unique.is_empty() {
        // Each must follow the owner or be followed by them.
        let sql = r#"select "followerId", "followingId" from follow
            where ("followerId" = $1 and "followingId" = any($2)) or ("followerId" = any($2) and "followingId" = $1)"#;
        let args: [&dyn Arg; 2] = [me, &unique];
        let mut linked = HashSet::new();
        for row in ctx.db.all("follow.circleLinks", sql, &args).await? {
            let (follower, following): (String, String) = (row.try_get(0)?, row.try_get(1)?);
            linked.insert(if follower == *me { following } else { follower });
        }
        if unique.iter().any(|id| !linked.contains(id)) {
            return Err(Reply::error(400, "NOT_IN_GRAPH").into());
        }
    }
    let before = members_of(&ctx, me).await?;
    let tx = ctx.db.begin().await?;
    tx.all("closeFriend.clear", r#"delete from close_friend where "ownerId" = $1"#, &[me]).await?;
    if !unique.is_empty() {
        let sql = r#"insert into close_friend ("ownerId", "memberId") select $1, unnest($2::text[])
            on conflict do nothing"#;
        let args: [&dyn Arg; 2] = [me, &unique];
        tx.all("closeFriend.set", sql, &args).await?;
    }
    tx.commit().await?;
    // `invalidateViewerFeedPages`: who was added sees the circle's posts on their next first page.
    for member in before.iter().chain(&unique).collect::<HashSet<_>>() {
        for surface in ["foryou", "following"] {
            for limit in [15, 20] {
                ctx.cache.drop_key(&format!("feed:v3:{surface}:all:{member}:{limit}")).await;
            }
        }
    }
    Ok(Json(Set { ok: true, count: chosen.len() }))
}
