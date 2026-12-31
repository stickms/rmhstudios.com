//! The follow manager: whom a member follows and who follows them (`lib/social/follow-manager.server.ts`). Following and
//! unfollowing queue jobs, so they are Node's. Removing a follower queues none.

use http::Method;
use serde::Serialize;

use crate::db::{Arg, Sql};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::fuzzy::escape_like;
use crate::js::{self, At, DAY, Json as Any};
use crate::limit::{READ, WRITE};
use crate::people;
use crate::reply::Json;
use crate::valid::{self, object};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/follows", follows).limit(READ),
        endpoint(Method::POST, "/api/follows/remove", remove_followers).limit(WRITE),
    ]
}

const PAGE_SIZE: usize = 30;
/// Somebody is inactive after this long without a public post or comment.
const INACTIVE: i64 = 90 * DAY;

struct Asked {
    tab: &'static str,
    filter: &'static str,
    q: String,
    sort: &'static str,
    cursor: Option<Cursor>,
}

/// The sort key of the last row, and its edge's id, which breaks ties.
#[derive(Serialize)]
struct Cursor {
    k: String,
    id: String,
}

impl Input for Asked {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let query = given.query;
        let q = query.text("q", 0..=80)?.unwrap_or_default();
        let q: String = q.chars().map(|c| if matches!(c, '\0'..='\u{1f}' | '\u{7f}') { ' ' } else { c }).collect();
        // One that is no cursor asks for the first page.
        let cursor = query.text("cursor", 0..=400)?.and_then(|text| {
            let cursor = Any::parse(text.as_bytes())?;
            let part = |name| cursor.get(name)?.as_str().map(str::to_owned);
            Some(Cursor { k: part("k")?, id: part("id")? })
        });
        Ok(Asked {
            tab: query.one_of("tab", &["following", "followers"])?.unwrap_or("following"),
            filter: query.one_of("filter", &["all", "not-mutual", "inactive"])?.unwrap_or("all"),
            q: js::trim(&q).to_owned(),
            sort: query.one_of("sort", &["recent", "name", "active"])?.unwrap_or("recent"),
            cursor,
        })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    rows: Vec<Row>,
    next_cursor: Option<String>,
    counts: Counts,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    id: String,
    name: Option<String>,
    image: Option<String>,
    handle: Option<String>,
    username: Option<String>,
    is_verified: bool,
    follows_you: bool,
    you_follow: bool,
    followed_at: At,
    last_active: Option<At>,
}

#[derive(Default, Serialize)]
struct Counts {
    following: i32,
    followers: i32,
}

/// Posts and comments everybody can read, and nothing else: the rest would show in "last active" that somebody wrote.
const POSTS: &str = r#"rmheet p2 where p2."userId" = u.id and p2."deletedAt" is null and p2.audience = 'PUBLIC' and p2."communityId" is null"#;
const COMMENTS: &str = r#"rmheet_comment c2 join rmheet cp on cp.id = c2."rmheetId" where c2."userId" = u.id
    and c2."deletedAt" is null and cp."deletedAt" is null and cp.audience = 'PUBLIC' and cp."communityId" is null"#;

fn edges(me: &str, asked: &Asked) -> Sql {
    let mut sql = Sql::default();
    let me = sql.arg(me.to_owned());
    let is_following = asked.tab == "following";
    let (own, other) = if is_following { ("followerId", "followingId") } else { ("followingId", "followerId") };
    let reverse = format!(r#"exists (select 1 from follow r where r."{own}" = u.id and r."{other}" = {me})"#);
    let last_active =
        format!(r#"greatest((select max(p2."createdAt") from {POSTS}), (select max(c2."createdAt") from {COMMENTS}))"#);
    let (key, kind) = match asked.sort {
        "name" => (r#"lower(coalesce(p."displayName", u.name, u.handle, ''))"#.to_owned(), "text"),
        "active" => (format!("coalesce({last_active}, 'epoch'::timestamp)"), "timestamp"),
        _ => (r#"f."createdAt""#.to_owned(), "timestamp"),
    };
    // A name or a time, each read as what it is.
    let (text, time) =
        if kind == "text" { (r#""sortKey""#, "null::timestamp") } else { ("null::text", r#""sortKey""#) };
    sql.push(&format!(
        r#"select "edgeId", "followedAt", "userId", {text}, {time}, "lastActive", reverse from (
            select f.id as "edgeId", f."createdAt" as "followedAt", u.id as "userId", {key} as "sortKey",
                {last_active} as "lastActive", {reverse} as reverse
            from follow f join "user" u on u.id = f."{other}" left join user_profile p on p."userId" = u.id
            where f."{own}" = {me}"#
    ));
    if !asked.q.is_empty() {
        let q = sql.arg(format!("%{}%", escape_like(&asked.q)));
        let says = ["u.name", "u.handle", "u.username", r#"p."displayName""#]
            .map(|column| format!(r"{column} ilike {q} escape '\'"));
        sql.push(&format!(" and ({})", says.join(" or ")));
    }
    match asked.filter {
        "not-mutual" => drop(sql.push(&format!(" and not {reverse}"))),
        "inactive" => {
            let cutoff = sql.arg(At::now().plus(-INACTIVE));
            sql.push(&format!(
                r#" and not exists (select 1 from {POSTS} and p2."createdAt" >= {cutoff})
                and not exists (select 1 from {COMMENTS} and c2."createdAt" >= {cutoff})"#
            ));
        }
        _ => {}
    }
    sql.push(") page");
    // Names go up the alphabet, times back in time.
    let (after, order) = if asked.sort == "name" { (">", "asc") } else { ("<", "desc") };
    if let Some(cursor) = &asked.cursor {
        let (k, id) = (sql.arg(cursor.k.clone()), sql.arg(cursor.id.clone()));
        sql.push(&format!(r#" where ("sortKey", "edgeId") {after} ({k}::text::{kind}, {id})"#));
    }
    sql.push(&format!(r#" order by "sortKey" {order}, "edgeId" {order} limit {}"#, PAGE_SIZE + 1));
    sql
}

async fn follows(ctx: Ctx, asked: Asked) -> Result<Json<Page>, Fail> {
    let me = &ctx.me()?.id;
    let mut edges = edges(me, &asked).all(&ctx.db, "follow.page").await?;
    let has_more = edges.len() > PAGE_SIZE;
    edges.truncate(PAGE_SIZE);
    let ids = edges.iter().map(|edge| Ok(edge.try_get(2)?)).collect::<Result<Vec<String>, Fail>>()?;
    let sql = r#"select "followingCount", "followerCount" from "user" where id = $1"#;
    let args: [&dyn Arg; 1] = [me];
    let counts = ctx.db.one("user.followCounts", sql, &args);
    let (people, counts) = tokio::try_join!(people::fresh(&ctx, &ids), counts)?;
    let mut rows = Vec::with_capacity(edges.len());
    for edge in &edges {
        let Some(person) = people.get(edge.try_get::<_, &str>(2)?) else { continue };
        let reverse: bool = edge.try_get(6)?;
        rows.push(Row {
            id: person.id.clone(),
            name: person.name.clone(),
            image: person.image.clone(),
            handle: person.handle.clone(),
            username: person.username.clone(),
            is_verified: person.is_verified,
            follows_you: asked.tab == "followers" || reverse,
            you_follow: asked.tab == "following" || reverse,
            followed_at: edge.try_get(1)?,
            last_active: edge.try_get(5)?,
        });
    }
    let next = match edges.last().filter(|_| has_more) {
        Some(last) => {
            let k = match last.try_get::<_, Option<At>>(4)? {
                Some(time) => time.to_string(),
                None => last.try_get(3)?,
            };
            Some(js::stringify(&Cursor { k, id: last.try_get(0)? })?)
        }
        None => None,
    };
    Ok(Json(Page {
        rows,
        next_cursor: next.map(String::from_utf8).transpose().map_err(Fail::broke)?,
        counts: match counts {
            Some(row) => Counts { following: row.try_get(0)?, followers: row.try_get(1)? },
            None => Counts::default(),
        },
    }))
}

const MOST_AT_ONCE: usize = 200;

struct Followers(Vec<String>);

impl Input for Followers {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let read = valid::array(1..=MOST_AT_ONCE, valid::text(1..=64));
        let ids = object(given.body)?.must("followerIds", read)?;
        Ok(Followers(ids.into_iter().map(str::to_owned).collect()))
    }
}

#[derive(Serialize)]
struct Removed {
    done: usize,
    skipped: usize,
}

/// `bulkRemoveFollowers`. Ids that do not follow the member are skipped and counted.
async fn remove_followers(ctx: Ctx, Followers(ids): Followers) -> Result<Json<Removed>, Fail> {
    let me = &ctx.me()?.id;
    // `cleanIds`.
    let mut seen = std::collections::HashSet::new();
    let wanted: Vec<String> =
        ids.iter().map(|id| js::trim(id).to_owned()).filter(|id| !id.is_empty() && seen.insert(id.clone())).collect();
    let sql = r#"select "followerId" from follow where "followingId" = $1 and "followerId" = any($2)"#;
    let args: [&dyn Arg; 2] = [me, &wanted];
    let current = ctx.db.all("follow.followersAmong", sql, &args).await?;
    let current = current.iter().map(|row| Ok(row.try_get(0)?)).collect::<Result<Vec<String>, Fail>>()?;
    let mut done = 0;
    for follower in wanted.iter().filter(|follower| current.contains(follower)) {
        if follower != me && remove_follower(&ctx, me, follower).await? {
            done += 1;
        }
    }
    Ok(Json(Removed { done, skipped: wanted.len() - done }))
}

/// `removeFollower`: their follow of the member goes, and nothing else. They are not blocked and not told.
async fn remove_follower(ctx: &Ctx, me: &str, follower: &str) -> Result<bool, Fail> {
    let tx = ctx.db.begin().await?;
    let pair: [&dyn Arg; 2] = [&follower, &me];
    let sql = r#"delete from follow where "followerId" = $1 and "followingId" = $2 returning id"#;
    if tx.all("follow.remove", sql, &pair).await?.is_empty() {
        return Ok(false);
    }
    let now = At::now();
    let sql = r#"update "user" set "followerCount" = "followerCount" - 1, "updatedAt" = $2
        where id = $1 and "followerCount" > 0"#;
    tx.all("user.lostFollower", sql, &[&me, &now]).await?;
    let sql = r#"update "user" set "followingCount" = "followingCount" - 1, "updatedAt" = $2
        where id = $1 and "followingCount" > 0"#;
    tx.all("user.lostFollowing", sql, &[&follower, &now]).await?;
    let sql = r#"insert into follow_event ("followerId", "followingId", kind) values ($1, $2, 'removed')"#;
    tx.all("followEvent.removed", sql, &pair).await?;
    tx.commit().await?;
    ctx.cache.drop_key(&format!("following-ids:{follower}")).await;
    ctx.cache.drop_key(&format!("leaderboard:friends:{follower}")).await;
    ctx.cache.drop_tag(&format!("audience:{me}")).await;
    forget_notice(ctx, me, follower).await;
    Ok(true)
}

/// `removeNotification` of the "followed you" one. As in Node, a failure is logged and undoes nothing. The unread
/// counter is dropped and not counted down: it is then counted again from the rows.
async fn forget_notice(ctx: &Ctx, me: &str, follower: &str) {
    let sql = r#"delete from notification where "userId" = $1 and "actorId" = $2 and type = 'FOLLOW'
        and "entityType" = 'user' and "entityId" = $2 and not read returning id"#;
    match ctx.db.all("notification.unfollowed", sql, &[&me, &follower]).await {
        Ok(gone) if !gone.is_empty() => {
            if let Some(redis) = &ctx.redis {
                redis.delete(&format!("notif:unread:{me}")).await;
            }
        }
        Ok(_) => {}
        Err(error) => eprintln!("[api] the notice that {follower} followed {me}: {error:?}"),
    }
}
