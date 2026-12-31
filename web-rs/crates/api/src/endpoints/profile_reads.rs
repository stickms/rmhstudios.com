//! Parts of a profile: who is signed in, their status, their likes, the heatmap, and leaving a membership
//! (`lib/profile/api/*.server.ts`, `status.ts`, `activity.server.ts`).

use std::collections::HashMap;

use http::{Method, header};
use serde::ser::{Serialize, SerializeMap, Serializer};

use crate::db::{Arg, Sql};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Query, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At, DAY};
use crate::limit::{Limit, READ};
use crate::posts::{self, Card, Post};
use crate::reply::{Json, Reply};
use crate::valid::{boolean, object, one_of, text};
use crate::visible;

const STATUS: Limit = Limit::new("profile-status", 20.0, 60_000);
const WEEKS: i64 = 26;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/profile/me", me),
        endpoint(Method::PUT, "/api/profile/status", set_status).limit(STATUS),
        endpoint(Method::DELETE, "/api/profile/status", clear_status).limit(STATUS),
        endpoint(Method::GET, "/api/profile/$id/likes", likes).for_whom(Who::Anybody),
        endpoint(Method::GET, "/api/profile/$id/activity", activity).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::DELETE, "/api/profile/$id/membership", leave_membership),
    ]
}

/// The member whose handle this is, else whose id.
async fn id_of(ctx: &Ctx) -> Result<String, Fail> {
    let asked = ctx.param("id");
    let row = ctx.db.one("user.byHandle", r#"select id from "user" where handle = $1"#, &[&asked]).await?;
    Ok(row.map(|row| row.try_get(0)).transpose()?.unwrap_or_else(|| asked.to_owned()))
}

#[derive(serde::Serialize)]
struct Me {
    name: Option<String>,
    image: String,
    handle: Option<String>,
}

async fn me(ctx: Ctx, (): ()) -> Result<Json<Me>, Fail> {
    let sql = r#"select coalesce(up."displayName", u.name), coalesce(up."customImage", u.image), u.handle
        from "user" u left join user_profile up on up."userId" = u.id where u.id = $1"#;
    let Some(row) = ctx.db.one("user.me", sql, &[&ctx.me()?.id]).await? else {
        // `MESSAGE_USER_NOT_FOUND`, which only a member deleted a moment ago could meet: Node says it.
        return Err(Fail::Node);
    };
    let image: Option<String> = row.try_get(1)?;
    let image = image.filter(|image| !image.is_empty());
    Ok(Json(Me {
        name: row.try_get(0)?,
        image: image.unwrap_or_else(|| "/images/social/default_avatar.png".to_owned()),
        handle: row.try_get(2)?,
    }))
}

struct New {
    emoji: Option<String>,
    text: Option<String>,
    lasts: Option<&'static str>,
    auto: bool,
}

impl Input for New {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let line = |value: Option<Option<&str>>| {
            value.flatten().map(js::trim).filter(|line| !line.is_empty()).map(str::to_owned)
        };
        Ok(New {
            emoji: line(fields.nullable("emoji", text(0..=16))?),
            text: line(fields.nullable("text", text(0..=80))?),
            lasts: fields.nullable("expiresIn", one_of(&["30m", "1h", "today"]))?.flatten(),
            auto: fields.maybe("auto", boolean)?.unwrap_or(false),
        })
    }
}

#[derive(serde::Serialize)]
struct Shown {
    emoji: Option<String>,
    text: String,
}

#[derive(serde::Serialize)]
struct Set {
    status: Option<Shown>,
    auto: bool,
}

async fn set_status(ctx: Ctx, new: New) -> Result<Json<Set>, Fail> {
    let now = At::now();
    let cleared = new.emoji.is_none() && new.text.is_none();
    let expires = new.lasts.filter(|_| !cleared).map(|lasts| match lasts {
        "30m" => now.plus(30 * 60_000),
        "1h" => now.plus(60 * 60_000),
        // The end of the day, in UTC.
        _ => At(now.0.div_euclid(DAY) * DAY + DAY - 1),
    });
    let sql = r#"insert into user_profile
        (id, "userId", "statusEmoji", "statusText", "statusExpires", "statusAuto", "updatedAt")
        values ($1, $2, $3, $4, $5, $6, $7)
        on conflict ("userId") do update set "statusEmoji" = $3, "statusText" = $4, "statusExpires" = $5,
            "statusAuto" = $6, "updatedAt" = $7"#;
    let args: [&dyn Arg; 7] = [&id::cuid(), &ctx.me()?.id, &new.emoji, &new.text, &expires, &new.auto, &now];
    ctx.db.all("userProfile.status", sql, &args).await?;
    let status = (!cleared).then(|| Shown { emoji: new.emoji, text: new.text.unwrap_or_default() });
    Ok(Json(Set { status, auto: new.auto }))
}

#[derive(serde::Serialize)]
struct Cleared {
    status: Option<Shown>,
}

async fn clear_status(ctx: Ctx, (): ()) -> Result<Json<Cleared>, Fail> {
    let sql = r#"update user_profile set "statusEmoji" = null, "statusText" = null, "statusExpires" = null,
        "statusAuto" = false, "updatedAt" = $2 where "userId" = $1"#;
    let args: [&dyn Arg; 2] = [&ctx.me()?.id, &At::now()];
    ctx.db.all("userProfile.clearStatus", sql, &args).await?;
    Ok(Json(Cleared { status: None }))
}

#[derive(serde::Serialize)]
struct Success {
    success: bool,
}

/// No refund: the access that was paid for goes with the row, as in Node.
async fn leave_membership(ctx: Ctx, (): ()) -> Result<Json<Success>, Fail> {
    let asked = ctx.param("id");
    let by_handle = ctx.db.one("user.byHandle", r#"select id from "user" where handle = $1"#, &[&asked]).await?;
    let creator = match by_handle {
        Some(row) => Some(row),
        None => ctx.db.one("user.byId", r#"select id from "user" where id = $1"#, &[&asked]).await?,
    };
    let Some(creator) = creator else { return Err(Reply::error(404, "Creator not found").into()) };
    let creator: String = creator.try_get(0)?;
    let sql = r#"delete from creator_membership where "creatorId" = $1 and "supporterId" = $2"#;
    let args: [&dyn Arg; 2] = [&creator, &ctx.me()?.id];
    ctx.db.all("creatorMembership.leave", sql, &args).await?;
    Ok(Json(Success { success: true }))
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct Likes {
    items: Vec<Card>,
    next_cursor: Option<At>,
    has_more: bool,
}

const NONE: Json<Likes> = Json(Likes { items: Vec::new(), next_cursor: None, has_more: false });

fn page_size(text: Option<&str>) -> i64 {
    let digits = |text: &str| {
        let bare = text.strip_prefix(['+', '-']).unwrap_or(text);
        !bare.is_empty() && bare.bytes().all(|b| b.is_ascii_digit())
    };
    let number = text.map(js::trim).filter(|text| digits(text)).map(js::number);
    let number = number.filter(|n| n.abs() <= js::MAX_SAFE_INTEGER as f64).map_or(20, |n| n as i64);
    number.clamp(1, 50)
}

/// The posts they liked that the viewer may read, by when they liked them.
async fn likes(ctx: Ctx, query: Query) -> Result<Json<Likes>, Fail> {
    let viewer = ctx.member().map(|user| user.id.clone());
    let viewer = viewer.as_deref();
    let owner = id_of(&ctx).await?;
    let limit = page_size(query.first("limit"));
    let cursor = match query.first("cursor").filter(|cursor| !cursor.is_empty()) {
        Some(cursor) => Some(At::parse(cursor).ok_or(Fail::Node)?),
        None => None,
    };
    let own = viewer == Some(owner.as_str());
    if !own && viewer.is_some() && visible::blocked(&ctx.app, viewer).await?.contains(&owner) {
        return Ok(NONE);
    }
    if !own {
        let sql = r#"select "showLikes" from user_profile where "userId" = $1"#;
        let row = ctx.db.one("userProfile.showLikes", sql, &[&owner]).await?;
        if !row.map(|row| row.try_get::<_, bool>(0)).transpose()?.unwrap_or(false) {
            return Ok(NONE);
        }
    }
    let mut sql = Sql::new(
        r#"select l."rmheetId", l."createdAt" from rmheet_like l join rmheet p on p.id = l."rmheetId" where l."userId" = "#,
    );
    let of = sql.arg(owner);
    sql.push(&of);
    visible::posts(&ctx.app, &mut sql, "p", viewer, false).await?;
    if let Some(cursor) = cursor {
        let cursor = sql.arg(cursor);
        sql.push(&format!(r#" and l."createdAt" < {cursor}"#));
    }
    sql.push(&format!(r#" order by l."createdAt" desc, l.id limit {limit}"#));
    let rows = sql.all(&ctx.db, "rmheetLike.page").await?;
    let liked =
        rows.iter().map(|row| Ok((row.try_get(0)?, row.try_get(1)?))).collect::<Result<Vec<(String, At)>, Fail>>()?;
    let has_more = liked.len() as i64 == limit;
    let next_cursor = liked.last().filter(|_| has_more).map(|(_, at)| *at);
    let mut items = Vec::new();
    if !liked.is_empty() {
        let ids: Vec<String> = liked.iter().map(|(id, _)| id.clone()).collect();
        // These ids were already chosen among what the viewer may read.
        let found = posts::rows(&ctx.app, "rmheet.byIds", viewer, async |sql| {
            let ids = sql.arg(ids);
            sql.push(&format!(" and p.id = any({ids})"));
            Ok(())
        })
        .await?;
        let mut by_id: HashMap<String, Post> = found.into_iter().map(|post| (post.id.clone(), post)).collect();
        let now = At::now();
        let mut when = Vec::new();
        let mut live = Vec::new();
        for (id, at) in &liked {
            if let Some(post) = by_id.remove(id).filter(|post| post.expires_at.is_none_or(|end| end.0 > now.0)) {
                live.push(post);
                when.push(*at);
            }
        }
        items = posts::cards(&ctx.app, &live, viewer).await?;
        for (card, at) in items.iter_mut().zip(when) {
            card.created_at = at;
        }
    }
    Ok(Json(Likes { items, next_cursor, has_more }))
}

/// Posts for each UTC day, newest day first, as the object's keys were put in.
struct Days(Vec<(String, u32)>);

impl Serialize for Days {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for (day, count) in &self.0 {
            map.serialize_entry(day, count)?;
        }
        map.end()
    }
}

#[derive(serde::Serialize)]
struct Heatmap {
    days: Days,
    total: u32,
    weeks: i64,
}

async fn activity(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let viewer = ctx.member().map(|user| user.id.clone());
    let viewer = viewer.as_deref();
    let owner = id_of(&ctx).await?;
    let blocked = visible::blocked(&ctx.app, viewer).await?;
    let mut days: Vec<(String, u32)> = Vec::new();
    if !(viewer.is_some() && viewer != Some(owner.as_str()) && blocked.contains(&owner)) {
        let now = At::now();
        let start = At(now.0.div_euclid(DAY) * DAY - (WEEKS * 7 - 1) * DAY);
        let end = start.0 + WEEKS * 7 * DAY;
        let mut sql = Sql::new(r#"select p."createdAt", p."expiresAt" from rmheet p where p."userId" = "#);
        let of = sql.arg(owner);
        let since = sql.arg(start);
        sql.push(&format!(r#"{of} and p."deletedAt" is null and p."createdAt" >= {since}"#));
        visible::audience(&mut sql, "p", viewer);
        visible::community(&mut sql, "p", viewer);
        sql.push(r#" order by p."createdAt" desc, p.id limit 5000"#);
        for row in sql.all(&ctx.db, "rmheet.activity").await? {
            let (at, expires): (At, Option<At>) = (row.try_get(0)?, row.try_get(1)?);
            if expires.is_some_and(|expires| expires.0 <= now.0) || at.0 < start.0 || at.0 >= end {
                continue;
            }
            let day = at.to_string()[..10].to_owned();
            match days.last_mut().filter(|(last, _)| *last == day) {
                Some((_, count)) => *count += 1,
                None => days.push((day, 1)),
            }
        }
    }
    let total = days.iter().map(|(_, count)| count).sum();
    let reply = Reply::json(&Heatmap { days: Days(days), total, weeks: WEEKS })?;
    Ok(reply.header(header::CACHE_CONTROL, "private, max-age=60"))
}
