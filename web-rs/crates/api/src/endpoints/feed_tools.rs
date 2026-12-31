//! Beside the feed: whose reposts a member turned off (`lib/feed/repost-mutes.server.ts`), and the tags that begin as
//! what is typed (`lib/feed/api/feed.hashtag-search.server.ts`).

use http::{Method, header};
use serde::Serialize;

use crate::cursor::Cursor;
use crate::db::Sql;
use crate::endpoint::{Cached, Ctx, Endpoint, Given, Input, Invalid, Query, Who, endpoint};
use crate::fail::Fail;
use crate::id::cuid;
use crate::js::{self, At};
use crate::limit::{Limit, READ, WRITE};
use crate::reply::{Json, Reply};
use crate::valid::{boolean, object, text};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/feed/repost-mutes", repost_mutes).limit(READ),
        endpoint(Method::POST, "/api/feed/repost-mutes", set_repost_mute).limit(WRITE),
        endpoint(Method::GET, "/api/feed/hashtag-search", tags)
            .for_whom(Who::Unasked)
            .limit(Limit::new("hashtag-search", 40.0, 60_000).saying("Rate limited"))
            .cached(Cached::public(30).shared(60).stale(300)),
    ]
}

struct Listed {
    cursor: Option<String>,
    filter: String,
    target: Option<String>,
}

impl Input for Listed {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let query = given.query;
        Ok(Listed {
            cursor: query.text("cursor", 0..=200)?.map(str::to_owned),
            filter: query.trimmed("q", 0..=80)?.unwrap_or_default().to_owned(),
            target: query.text("target", 1..=64)?.map(str::to_owned),
        })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MutePage {
    rows: Vec<Muted>,
    next_cursor: Option<String>,
    total: i64,
    target_off: Option<bool>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Muted {
    user_id: String,
    name: Option<String>,
    image: Option<String>,
    handle: Option<String>,
    unavailable: bool,
    since: At,
}

const PAGE: usize = 50;
/// How many people's reposts can be off.
const MOST: i64 = 1000;

async fn repost_mutes(ctx: Ctx, asked: Listed) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let cursor = match asked.target {
        Some(_) => None,
        None => Cursor::of(asked.cursor.as_deref())?,
    };
    let sql = r#"select count(*) from repost_mute where "userId" = $1"#;
    let total: i64 = ctx.db.one("repostMute.count", sql, &[me]).await?.map_or(Ok(0), |row| row.try_get(0))?;
    let answer = |page: &MutePage| Ok::<_, Fail>(Reply::json(page)?.header(header::CACHE_CONTROL, "private, no-store"));
    if let Some(target) = asked.target {
        let sql = r#"select 1 from repost_mute where "userId" = $1 and "targetId" = $2"#;
        let off = ctx.db.one("repostMute.one", sql, &[me, &target]).await?.is_some();
        return answer(&MutePage { rows: Vec::new(), next_cursor: None, total, target_off: Some(off) });
    }
    let mut sql = Sql::new(
        r#"select m.id, m."createdAt", m."targetId", coalesce(up."displayName", u.name),
            coalesce(up."customImage", u.image), u.handle,
            exists (select 1 from user_block b where b."blockedId" = m."userId" and b."blockerId" = m."targetId")
        from repost_mute m join "user" u on u.id = m."targetId" left join user_profile up on up."userId" = u.id
        where m."userId" = "#,
    );
    let user = sql.arg(me.clone());
    sql.push(&user);
    if !asked.filter.is_empty() {
        // `contains`, without case. Node gives `like` the text as it came.
        let like = sql.arg(format!("%{}%", asked.filter));
        sql.push(&format!(
            r#" and (u.name ilike {like} or u.handle ilike {like} or u.username ilike {like}
                or up."displayName" ilike {like})"#
        ));
    }
    if let Some(cursor) = &cursor {
        cursor.before(&mut sql, "m");
    }
    let most = sql.arg(PAGE as i64 + 1);
    sql.push(&format!(r#" order by m."createdAt" desc, m.id desc limit {most}"#));
    let found = sql.all(&ctx.db, "repostMute.page").await?;
    let page = &found[..found.len().min(PAGE)];
    let next_cursor = match page.last().filter(|_| found.len() > PAGE) {
        Some(last) => Some(Cursor::write(last.try_get(1)?, last.try_get(0)?)),
        None => None,
    };
    let row = |row: &tokio_postgres::Row| {
        // Somebody who has blocked the member since shows nothing of themselves.
        let unavailable: bool = row.try_get(6)?;
        let shown =
            |at: usize| -> Result<Option<String>, Fail> { Ok(if unavailable { None } else { row.try_get(at)? }) };
        Ok::<_, Fail>(Muted {
            user_id: row.try_get(2)?,
            name: shown(3)?,
            image: shown(4)?,
            handle: shown(5)?,
            unavailable,
            since: row.try_get(1)?,
        })
    };
    let rows = page.iter().map(row).collect::<Result<_, _>>()?;
    answer(&MutePage { rows, next_cursor, total, target_off: None })
}

struct Toggle {
    target: String,
    off: bool,
}

impl Input for Toggle {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        Ok(Toggle { target: fields.must("targetUserId", text(1..=64))?.to_owned(), off: fields.must("off", boolean)? })
    }
}

#[derive(Serialize)]
struct Off {
    off: bool,
}

async fn set_repost_mute(ctx: Ctx, Toggle { target, off }: Toggle) -> Result<Json<Off>, Fail> {
    let me = &ctx.me()?.id;
    if *me == target {
        return Err(Reply::error(400, "You cannot turn off your own reposts").into());
    }
    let missing = || Fail::from(Reply::code(404, "COMMUNITY_MEMBER_NOT_FOUND", "Member not found"));
    if off {
        // "Deleted user" is not a person whose reposts can be turned off.
        if target == "deleted-user" {
            return Err(missing());
        }
        let sql = r#"select exists (select 1 from "user" where id = $2), exists (select 1 from user_block
            where "blockerId" = $1 and "blockedId" = $2 or "blockerId" = $2 and "blockedId" = $1)"#;
        let row = ctx.db.one("user.mayMuteReposts", sql, &[me, &target]).await?;
        let row = row.ok_or_else(|| Fail::broke("no answer"))?;
        if !row.try_get::<_, bool>(0)? || row.try_get::<_, bool>(1)? {
            return Err(missing());
        }
        let tx = ctx.db.begin().await?;
        let lock = "select pg_advisory_xact_lock(hashtext($1))::text";
        tx.all("repostMute.lock", lock, &[&format!("repost-mutes:{me}")]).await?;
        let sql = r#"select 1 from repost_mute where "userId" = $1 and "targetId" = $2"#;
        if tx.one("repostMute.one", sql, &[me, &target]).await?.is_none() {
            let sql = r#"select count(*) from repost_mute where "userId" = $1"#;
            let count = tx.one("repostMute.count", sql, &[me]).await?;
            if count.map_or(Ok(0), |row| row.try_get::<_, i64>(0))? >= MOST {
                // In two parts, or the check of table names takes its words for a statement's.
                let text = concat!("You can turn off reposts from", " at most 1,000 people");
                return Err(Reply::error(409, text).into());
            }
            let sql = r#"insert into repost_mute (id, "userId", "targetId") values ($1, $2, $3) returning id"#;
            tx.must("repostMute.create", sql, &[&cuid(), me, &target]).await?;
        }
        tx.commit().await?;
    } else {
        let sql = r#"delete from repost_mute where "userId" = $1 and "targetId" = $2 returning id"#;
        ctx.db.all("repostMute.delete", sql, &[me, &target]).await?;
    }
    ctx.cache.drop_key(&format!("repost-mutes:{me}")).await;
    if !off {
        // Their reposts are back: the first pages are made anew.
        for surface in ["foryou", "following"] {
            for limit in [15, 20] {
                ctx.cache.drop_key(&format!("feed:v3:{surface}:all:{me}:{limit}")).await;
            }
        }
    }
    Ok(Json(Off { off }))
}

#[derive(Serialize)]
struct Tags {
    tags: Vec<Tag>,
}

#[derive(Serialize)]
struct Tag {
    tag: String,
    count: i32,
}

async fn tags(ctx: Ctx, query: Query) -> Result<Json<Tags>, Fail> {
    let typed = js::trim(query.first("q").unwrap_or_default()).to_lowercase();
    let mut sql = Sql::new(r#"select tag, "postCount" from hashtag"#);
    if !typed.is_empty() {
        // `startsWith`: Node gives `like` the text as it came.
        let starts = sql.arg(format!("{typed}%"));
        sql.push(&format!(" where tag like {starts}"));
    }
    sql.push(r#" order by "postCount" desc, id limit 15"#);
    let rows = sql.all(&ctx.db, "hashtag.search").await?;
    let tag = |row: &tokio_postgres::Row| Ok::<_, Fail>(Tag { tag: row.try_get(0)?, count: row.try_get(1)? });
    Ok(Json(Tags { tags: rows.iter().map(tag).collect::<Result<_, _>>()? }))
}
