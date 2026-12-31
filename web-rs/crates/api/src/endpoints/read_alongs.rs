//! Read-alongs (`lib/communities/read-along.server.ts`): a community's list and one's page, joining, leaving and
//! marking a part. Starting, editing and the books of the library stay Node's.

use http::{Method, StatusCode};
use serde::Serialize;
use tokio_postgres::Row;

use super::communities::{Pages, access};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::guard;
use crate::js::At;
use crate::limit::{READ, WRITE};
use crate::reply::Reply;
use crate::valid;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/communities/$slug/read-alongs", list).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::GET, "/api/communities/$slug/read-alongs/$id", page).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::POST, "/api/communities/$slug/read-alongs/$id/join", join).limit(WRITE).empty_body(),
        endpoint(Method::DELETE, "/api/communities/$slug/read-alongs/$id/join", leave).limit(WRITE),
        endpoint(Method::PUT, "/api/communities/$slug/read-alongs/$id/progress", progress).limit(WRITE),
    ]
}

const MOST_READERS: i64 = 2000;
const MOST_PARTS: i64 = 20;
const PAUSED: &[&str] = &[
    "manual",
    "author_not_moderator",
    "author_sanctioned",
    "community_gone",
    "gate_refused",
    "held_by_automod",
    "publish_failed",
];

/// A status nobody knows is as if it were cancelled.
fn status_of(stored: &str) -> &'static str {
    ["active", "paused", "cancelled", "done"].into_iter().find(|known| *known == stored).unwrap_or("cancelled")
}

fn paused_reason(status: &str, stored: Option<String>, shown: bool) -> Option<String> {
    stored.filter(|why| shown && status == "paused" && PAUSED.contains(&why.as_str()))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
    id: String,
    book_title: String,
    status: &'static str,
    paused_reason: Option<String>,
    part_count: i64,
    opened_count: i64,
    next_opens_at: Option<At>,
    reader_count: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Summaries {
    read_alongs: Vec<Summary>,
    max_active: u32,
}

async fn list(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let viewer = ctx.member().map(|user| user.id.as_str());
    let community = guard::readable(&ctx, ctx.param("slug"), viewer).await?;
    let sql = r#"select r.id, r."bookTitle", r.status, r."pausedReason", p.parts, p.opened, p.next,
            (select count(*) from read_along_reader x where x."readAlongId" = r.id)
        from read_along r cross join lateral (select count(*) as parts, count("postedAt") as opened,
            min("opensAt") filter (where "postedAt" is null) as next
            from read_along_part where "readAlongId" = r.id) p
        where r."communityId" = $1 and r.status in ('active', 'paused', 'done')
        order by r."createdAt" desc, r.id limit 20"#;
    let rows = ctx.db.all("readAlong.list", sql, &[&community.id]).await?;
    let summary = |row: &Row| {
        let status = status_of(row.try_get(2)?);
        Ok(Summary {
            id: row.try_get(0)?,
            book_title: row.try_get(1)?,
            status,
            paused_reason: paused_reason(status, row.try_get(3)?, community.moderates()),
            part_count: row.try_get(4)?,
            opened_count: row.try_get(5)?,
            next_opens_at: if status == "active" { row.try_get(6)? } else { None },
            reader_count: row.try_get(7)?,
        })
    };
    let read_alongs = rows.iter().map(summary).collect::<Result<_, Fail>>()?;
    Reply::json(&Summaries { read_alongs, max_active: 2 })
}

#[derive(Serialize)]
struct Chip {
    id: String,
    name: Option<String>,
    handle: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Part {
    id: String,
    position: i32,
    label: String,
    start_page: i32,
    end_page: i32,
    opens_at: At,
    post_id: Option<String>,
    opened: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Reader {
    id: String,
    name: Option<String>,
    handle: Option<String>,
    last_part_done: i32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Me {
    notify: bool,
    last_part_done: i32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ReadAlong {
    id: String,
    community_slug: String,
    community_name: String,
    doc_slug: String,
    book_title: String,
    status: &'static str,
    paused_reason: Option<String>,
    weekday: i32,
    time: String,
    time_zone: String,
    started_by: Option<Chip>,
    parts: Vec<Part>,
    reader_count: i64,
    readers: Option<Vec<Reader>>,
    me: Option<Me>,
    can_manage: bool,
    can_join: bool,
    editable: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Shown {
    read_along: ReadAlong,
}

fn not_found() -> Fail {
    Reply::code(404, "NOT_FOUND", "That doesn't exist (or was removed)").into()
}

async fn page(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let viewer = ctx.member().map(|user| user.id.clone());
    let asked = Pages { community_id: None, community_slug: Some(ctx.param("slug").to_owned()), slug: None };
    let Some(access) = access(&ctx, &asked, viewer.as_deref(), ctx.is_admin()).await? else {
        return Err(not_found());
    };
    let id = ctx.param("id").to_owned();
    let sql = r#"select c.slug, c.name, r."docSlug", r."bookTitle", r.status, r."pausedReason", r.weekday,
            r."minuteOfDay", r."timeZone", u.id, u.name, u.handle,
            (select count(*) from read_along_reader x where x."readAlongId" = r.id)
        from read_along r join community c on c.id = r."communityId" left join "user" u on u.id = r."createdById"
        where r.id = $1 and r."communityId" = $2"#;
    let Some(row) = ctx.db.one("readAlong.page", sql, &[&id, &access.community]).await? else {
        return Err(not_found());
    };
    let refusal = access.refusal.map(|(why, _)| why);
    let banned = refusal == Some("COMMUNITY_BANNED");
    let member = access.role.is_some() && !banned;
    let moderates = matches!(access.role.as_deref(), Some("MOD" | "ADMIN")) && !banned;
    let manages = ctx.is_admin() || moderates;

    let sql = r#"select id, position, label, "startPage", "endPage", "opensAt", "postId", "postedAt" is not null
        from read_along_part where "readAlongId" = $1 order by position, id"#;
    let parts = ctx.db.all("readAlongPart.of", sql, &[&id]).await?;
    let part = |row: &Row| {
        Ok(Part {
            id: row.try_get(0)?,
            position: row.try_get(1)?,
            label: row.try_get(2)?,
            start_page: row.try_get(3)?,
            end_page: row.try_get(4)?,
            opens_at: row.try_get(5)?,
            post_id: row.try_get(6)?,
            opened: row.try_get(7)?,
        })
    };
    let parts: Vec<Part> = parts.iter().map(part).collect::<Result<_, Fail>>()?;

    let mut me = None;
    let readers = match viewer.as_deref().filter(|_| member) {
        None => None,
        Some(viewer) => {
            // Nobody sees who has blocked them, or whom they have blocked.
            let sql = r#"select u.id, u.name, u.handle, r."lastPartDone", r.notify, r."userId"
                from read_along_reader r join "user" u on u.id = r."userId"
                where r."readAlongId" = $1 and not exists (select 1 from user_block b
                    where (b."blockerId" = u.id and b."blockedId" = $2) or (b."blockedId" = u.id and b."blockerId" = $2))
                order by r."joinedAt", r."userId" limit 2000"#;
            let rows = ctx.db.all("readAlongReader.of", sql, &[&id, &viewer]).await?;
            let mut readers = Vec::with_capacity(rows.len());
            for row in &rows {
                let done: i32 = row.try_get(3)?;
                if row.try_get::<_, String>(5)? == viewer {
                    me = Some(Me { notify: row.try_get(4)?, last_part_done: done });
                }
                readers.push(Reader {
                    id: row.try_get(0)?,
                    name: row.try_get(1)?,
                    handle: row.try_get(2)?,
                    last_part_done: done,
                });
            }
            Some(readers)
        }
    };

    let status = status_of(row.try_get(4)?);
    let open = matches!(status, "active" | "paused");
    let starter: Option<String> = row.try_get(9)?;
    let started_by = match starter {
        None => None,
        Some(id) => Some(Chip { id, name: row.try_get(10)?, handle: row.try_get(11)? }),
    };
    let minute: i32 = row.try_get(7)?;
    Reply::json(&Shown {
        read_along: ReadAlong {
            community_slug: row.try_get(0)?,
            community_name: row.try_get(1)?,
            doc_slug: row.try_get(2)?,
            book_title: row.try_get(3)?,
            status,
            paused_reason: paused_reason(status, row.try_get(5)?, manages),
            weekday: row.try_get(6)?,
            time: format!("{:02}:{:02}", minute / 60, minute % 60),
            time_zone: row.try_get(8)?,
            started_by,
            reader_count: row.try_get(12)?,
            can_manage: manages,
            can_join: member && me.is_none() && open && refusal.is_none(),
            editable: manages && open && parts.iter().all(|part| !part.opened),
            readers,
            me,
            parts,
            id,
        },
    })
}

/// The community of a member's write: a private one is a 404 to who is not in it.
async fn community(ctx: &Ctx, user: &str) -> Result<guard::Community, Fail> {
    match guard::with_role(ctx, ctx.param("slug"), Some(user)).await? {
        Some(community) if !community.private || community.role.is_some() => Ok(community),
        _ => Err(not_found()),
    }
}

/// The read-along's status, when it is that community's.
async fn status(ctx: &Ctx, community: &str, id: &str) -> Result<&'static str, Fail> {
    let sql = r#"select status from read_along where id = $1 and "communityId" = $2"#;
    let Some(row) = ctx.db.one("readAlong.forReader", sql, &[&id, &community]).await? else {
        return Err(not_found());
    };
    Ok(status_of(row.try_get(0)?))
}

fn forbidden() -> Fail {
    Reply::code(403, "FORBIDDEN", "You don't have access to this").into()
}

/// `joinReadAlongBody`.
struct Join(Option<bool>);

impl Input for Join {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Join(valid::object(given.body)?.only(&["notify"])?.maybe("notify", valid::boolean)?))
    }
}

#[derive(Serialize)]
struct Sanctioned {
    error: String,
    code: &'static str,
    #[serde(rename = "endsAt")]
    ends_at: Option<At>,
}

#[derive(Serialize)]
struct Joined {
    success: bool,
    notify: bool,
}

#[derive(Serialize)]
struct Full {
    error: &'static str,
    code: &'static str,
    max: i64,
}

async fn join(ctx: Ctx, Join(asked): Join) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let community = community(&ctx, &me).await?;
    let id = ctx.param("id").to_owned();
    if matches!(status(&ctx, &community.id, &id).await?, "cancelled" | "done") {
        return Err(Reply::code(409, "READ_ALONG_ENDED", "This read-along has ended").into());
    }
    let now = At::now();
    let sql = r#"select kind, "endsAt" from community_ban where "communityId" = $1 and "userId" = $2
        and "liftedAt" is null and ("endsAt" is null or "endsAt" > $3) order by "createdAt" desc limit 1"#;
    if let Some(row) = ctx.db.one("communityBan.active", sql, &[&community.id, &me, &now]).await? {
        let kind: String = row.try_get(0)?;
        let ends: Option<At> = row.try_get(1)?;
        let (error, code) = guard::sanctioned(kind == "ban", ends);
        let body = Sanctioned { error, code, ends_at: ends };
        return Err(Reply::json(&body)?.status(StatusCode::FORBIDDEN).into());
    }
    if community.role.is_none() {
        return Err(forbidden());
    }
    let sql = r#"select 1 from "user" where id = $1 and "bannedUntil" > $2"#;
    if ctx.db.one("user.banned", sql, &[&me, &now]).await?.is_some() {
        return Err(forbidden());
    }

    let tx = ctx.db.begin().await?;
    let lock = format!("read-along-readers:{id}");
    tx.all("readAlong.lock", "select pg_advisory_xact_lock(hashtext($1))", &[&lock]).await?;
    let sql = r#"select notify from read_along_reader where "readAlongId" = $1 and "userId" = $2"#;
    let notify = match tx.one("readAlongReader.mine", sql, &[&id, &me]).await? {
        Some(row) => {
            let before: bool = row.try_get(0)?;
            let notify = asked.unwrap_or(before);
            if notify != before {
                let sql = r#"update read_along_reader set notify = $3 where "readAlongId" = $1 and "userId" = $2"#;
                tx.all("readAlongReader.notify", sql, &[&id, &me, &notify]).await?;
            }
            notify
        }
        None => {
            let sql = r#"select count(*) from read_along_reader where "readAlongId" = $1"#;
            let count = tx.one("readAlongReader.count", sql, &[&id]).await?;
            if count.ok_or_else(|| Fail::broke("no count"))?.try_get::<_, i64>(0)? >= MOST_READERS {
                let body = Full {
                    error: "This read-along has 2000 readers and is full",
                    code: "READ_ALONG_FULL",
                    max: MOST_READERS,
                };
                return Err(Reply::json(&body)?.status(StatusCode::CONFLICT).into());
            }
            let notify = asked.unwrap_or(true);
            let sql = r#"insert into read_along_reader ("readAlongId", "userId", notify) values ($1, $2, $3)"#;
            tx.all("readAlongReader.create", sql, &[&id, &me, &notify]).await?;
            notify
        }
    };
    tx.commit().await?;
    Reply::json(&Joined { success: true, notify })
}

#[derive(Serialize)]
struct Done {
    success: bool,
}

async fn leave(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let community = community(&ctx, &me).await?;
    let id = ctx.param("id").to_owned();
    status(&ctx, &community.id, &id).await?;
    let sql = r#"delete from read_along_reader where "readAlongId" = $1 and "userId" = $2"#;
    ctx.db.all("readAlongReader.leave", sql, &[&id, &me]).await?;
    Reply::json(&Done { success: true })
}

/// `progressBody`.
struct Finished(i32);

impl Input for Finished {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let part = valid::object(given.body)?.only(&["part"])?.must("part", valid::integer(0..=MOST_PARTS))?;
        Ok(Finished(i32::try_from(part).map_err(|_| Invalid::Body)?))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Marked {
    success: bool,
    last_part_done: i32,
}

async fn progress(ctx: Ctx, Finished(part): Finished) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let community = community(&ctx, &me).await?;
    let id = ctx.param("id").to_owned();
    status(&ctx, &community.id, &id).await?;
    let sql = r#"select count(*) from read_along_part where "readAlongId" = $1 and "postedAt" is not null"#;
    let opened = ctx.db.one("readAlongPart.opened", sql, &[&id]).await?;
    if i64::from(part) > opened.ok_or_else(|| Fail::broke("no count"))?.try_get::<_, i64>(0)? {
        return Err(Reply::code(400, "INVALID_INPUT", "Check the form and try again").into());
    }
    let sql = r#"update read_along_reader set "lastPartDone" = $3 where "readAlongId" = $1 and "userId" = $2
        returning 1"#;
    if ctx.db.one("readAlongReader.progress", sql, &[&id, &me, &part]).await?.is_none() {
        return Err(forbidden());
    }
    Reply::json(&Marked { success: true, last_part_done: part })
}
