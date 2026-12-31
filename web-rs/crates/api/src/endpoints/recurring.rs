//! A community's recurring threads (`lib/communities/recurring.server.ts`): the moderators' list and removing one. What
//! sets a time by a time zone, or posts, stays Node's.

use http::Method;
use serde::Serialize;

use crate::endpoint::{Ctx, Endpoint, endpoint};
use crate::fail::Fail;
use crate::guard;
use crate::js::{self, At, Json};
use crate::limit::{READ, WRITE};
use crate::reply::Reply;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/communities/$slug/recurring", list).limit(READ),
        endpoint(Method::DELETE, "/api/communities/$slug/recurring/$id", delete).limit(WRITE),
    ]
}

const PAUSED: &[&str] = &[
    "manual",
    "author_not_moderator",
    "author_sanctioned",
    "community_gone",
    "gate_refused",
    "held_by_automod",
    "publish_failed",
];

#[derive(Serialize)]
struct Author {
    id: String,
    handle: Option<String>,
    name: Option<String>,
    image: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Thread {
    id: String,
    title: String,
    body: String,
    flair_id: Option<String>,
    cadence: &'static str,
    weekday: Option<i32>,
    day_of_month: Option<i32>,
    time: String,
    time_zone: String,
    next_at: At,
    active: bool,
    paused_reason: Option<String>,
    last_post_id: Option<String>,
    last_posted_at: Option<At>,
    failures: i32,
    author: Option<Author>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Threads {
    threads: Vec<Thread>,
    max_active: u32,
}

async fn list(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let community = guard::moderator(&ctx, ctx.param("slug"), &me).await?;
    let sql = r#"select t.id, t.title, t.body, t."flairId", t.cadence, t.weekday, t."dayOfMonth", t."minuteOfDay",
            t."timeZone", t."nextAt", t.active, t."pausedReason", t."lastPostId", t."lastPostedAt", t.failures,
            u.id, u.handle, u.name, u.image
        from community_recurring_thread t left join "user" u on u.id = t."createdById"
        where t."communityId" = $1 order by t.active desc, t."nextAt", t.id limit 100"#;
    let rows = ctx.db.all("communityRecurringThread.of", sql, &[&community.id]).await?;
    let thread = |row: &tokio_postgres::Row| {
        let minute: i32 = row.try_get(7)?;
        let author: Option<String> = row.try_get(15)?;
        let author = match author {
            None => None,
            Some(id) => Some(Author { id, handle: row.try_get(16)?, name: row.try_get(17)?, image: row.try_get(18)? }),
        };
        Ok(Thread {
            id: row.try_get(0)?,
            title: row.try_get(1)?,
            body: row.try_get(2)?,
            flair_id: row.try_get(3)?,
            cadence: if row.try_get::<_, String>(4)? == "monthly" { "monthly" } else { "weekly" },
            weekday: row.try_get(5)?,
            day_of_month: row.try_get(6)?,
            time: format!("{:02}:{:02}", minute / 60, minute % 60),
            time_zone: row.try_get(8)?,
            next_at: row.try_get(9)?,
            active: row.try_get(10)?,
            paused_reason: row.try_get::<_, Option<String>>(11)?.filter(|why| PAUSED.contains(&why.as_str())),
            last_post_id: row.try_get(12)?,
            last_posted_at: row.try_get(13)?,
            failures: row.try_get(14)?,
            author,
        })
    };
    Reply::json(&Threads { threads: rows.iter().map(thread).collect::<Result<_, Fail>>()?, max_active: 5 })
}

#[derive(Serialize)]
struct Named<'a> {
    name: &'a str,
}

#[derive(Serialize)]
struct Done {
    success: bool,
}

async fn delete(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let community = guard::moderator(&ctx, ctx.param("slug"), &me).await?;
    let id = ctx.param("id").to_owned();
    let tx = ctx.db.begin().await?;
    let sql = r#"delete from community_recurring_thread where id = $1 and "communityId" = $2 returning title"#;
    let Some(row) = tx.one("communityRecurringThread.delete", sql, &[&id, &community.id]).await? else {
        // The threads' own code, not one of the site's.
        let body = Missing { error: "Not found", code: "not_found" };
        return Err(Reply::json(&body)?.status(http::StatusCode::NOT_FOUND).into());
    };
    let title: String = row.try_get(0)?;
    let detail: Json = serde_json::from_slice(&js::stringify(&Named { name: js::head(&title, 60) })?)?;
    guard::log(&tx, &community.id, &me, "recurring_deleted", "recurring", &id, Some(detail)).await?;
    tx.commit().await?;
    Reply::json(&Done { success: true })
}

#[derive(serde::Serialize)]
struct Missing {
    error: &'static str,
    code: &'static str,
}
