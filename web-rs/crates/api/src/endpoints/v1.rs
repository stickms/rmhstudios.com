//! `/api/v1`: the developer API's routes, each behind `developer::v1` (`app/routes/api/v1`). One whose queries or
//! writes Rust does not have stays Node's.

use http::{Method, header};
use serde::Serialize;

use crate::db::Arg;
use crate::developer::{self, Dev, UNSCOPED, scope, v1};
use crate::endpoint::Endpoint;
use crate::fail::Fail;
use crate::js::{At, Big, Json};
use crate::reply::Reply;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        v1(Method::GET, "/api/v1/games", UNSCOPED, games),
        v1(Method::GET, "/api/v1/me", scope("read:profile"), me),
        v1(Method::GET, "/api/v1/me/notifications/unread-count", scope("read:notifications"), unread_count),
        developer::openapi(),
    ]
}

#[derive(Serialize)]
struct Data<T> {
    data: T,
}

async fn games(dev: Dev) -> Result<Reply, Fail> {
    let reply = dev.json(&Data { data: &dev.build.developer.games })?;
    Ok(reply.header(header::CACHE_CONTROL, "public, max-age=300"))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Me {
    id: String,
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
    created_at: At,
    tier: crate::entitle::Tier,
    stats: Stats,
}

#[derive(Serialize)]
struct Stats {
    coins: Big,
    xp: i32,
    level: f64,
    followers: i64,
    following: i64,
    posts: i64,
}

async fn me(dev: Dev) -> Result<Reply, Fail> {
    let own: [&dyn Arg; 1] = [&dev.user_id];
    let user =
        dev.db.one("v1.me.user", r#"select id, name, handle, image, "createdAt" from "user" where id = $1"#, &own);
    let profile = dev.db.one("v1.me.profile", r#"select coins, xp from user_profile where "userId" = $1"#, &own);
    let count = async |name: &'static str, sql: &str| -> Result<i64, Fail> {
        Ok(match dev.db.one(name, sql, &[&dev.user_id]).await? {
            Some(row) => row.try_get(0)?,
            None => 0,
        })
    };
    let (user, profile, followers, following, posts) = tokio::try_join!(
        user,
        profile,
        count("v1.me.followers", r#"select count(*) from follow where "followingId" = $1"#),
        count("v1.me.following", r#"select count(*) from follow where "followerId" = $1"#),
        count("v1.me.posts", r#"select count(*) from rmheet where "userId" = $1 and "deletedAt" is null"#),
    )?;
    let Some(user) = user else { return Ok(dev.error_as("not_found", "User not found", 404)) };
    let (coins, xp): (Big, i32) = match profile {
        Some(row) => (row.try_get(0)?, row.try_get(1)?),
        None => (Big(0), 0),
    };
    let level = if xp <= 0 { 0.0 } else { (f64::from(xp) / 100.0).sqrt().floor() };
    dev.json(&Me {
        id: user.try_get(0)?,
        name: user.try_get(1)?,
        handle: user.try_get(2)?,
        image: user.try_get(3)?,
        created_at: user.try_get(4)?,
        tier: dev.tier,
        stats: Stats { coins, xp, level, followers, following, posts },
    })
}

#[derive(Serialize)]
struct Count {
    count: i64,
}

/// `getUnreadNotificationCount`: the number on the site's badge, kept in Redis under the site's key.
async fn unread_count(dev: Dev) -> Result<Reply, Fail> {
    let key = format!("notif:unread:{}", dev.user_id);
    let kept = match &dev.redis {
        Some(redis) => redis.get(&key).await,
        None => None,
    };
    let kept = kept.and_then(|raw| Json::parse(&raw)).and_then(|value| value.as_f64()).filter(|n| *n >= 0.0);
    let count = match kept {
        Some(count) => count,
        None => {
            let sql = r#"select count(*) from notification where "userId" = $1 and not read"#;
            let row = dev.db.one("v1.me.unread", sql, &[&dev.user_id]).await?;
            let count: i64 = row.map(|row| row.try_get(0)).transpose()?.unwrap_or(0);
            if let Some(redis) = &dev.redis {
                redis.set(&key, count.to_string().as_bytes(), std::time::Duration::from_secs(60)).await;
            }
            count as f64
        }
    };
    let reply = dev.json(&Count { count: count as i64 })?;
    Ok(reply.header(header::CACHE_CONTROL, "private, no-store"))
}
