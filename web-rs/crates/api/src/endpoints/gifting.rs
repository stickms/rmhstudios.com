//! Gifts of attention: birthdays, kudos, awards and the close-friends circle (`lib/gifting/birthday.server.ts`,
//! `kudos.server.ts`, `lib/awards/awards.server.ts`, `lib/circle.server.ts`). What moves coins stays with Node, and so
//! does what sends a notification.

use std::collections::HashSet;

use http::{Method, header};
use serde::Serialize;

use crate::db::{Arg, Sql};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Query, Who, endpoint};
use crate::fail::Fail;
use crate::js::{At, DAY};
use crate::limit::{Limit, READ, WRITE};
use crate::people::{self, Person};
use crate::reply::{Json, Reply};
use crate::valid::{array, integer, object, text};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/birthday", birthday).limit(READ),
        endpoint(Method::PUT, "/api/birthday", set_birthday).limit(WRITE),
        endpoint(Method::DELETE, "/api/birthday", clear_birthday).limit(WRITE),
        endpoint(Method::GET, "/api/birthday/next", next_birthday).limit(READ),
        endpoint(Method::DELETE, "/api/kudos/$id", delete_kudos).limit(WRITE),
        endpoint(Method::GET, "/api/profile/$id/kudos", kudos).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::GET, "/api/circle", circle),
        endpoint(Method::PUT, "/api/circle", set_circle).limit(Limit::new("circle", 20.0, 60_000)),
        endpoint(Method::GET, "/api/awards", awards).for_whom(Who::Unasked),
        endpoint(Method::POST, "/api/awards/$id/hide", hide_award)
            .limit(Limit::new("mutation:awards/:id.hide", WRITE.most, 60_000).by_member()),
    ]
}

/// An answer for this reader alone.
fn private<T: Serialize>(value: &T) -> Result<Reply, Fail> {
    Ok(Reply::json(value)?.header(header::CACHE_CONTROL, "private, no-store"))
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

#[derive(Serialize)]
struct Day {
    month: i32,
    day: i32,
}

#[derive(Serialize)]
struct Birthday {
    birthday: Option<Day>,
}

async fn birthday(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = r#"select month, day from user_birthday where "userId" = $1"#;
    let row = ctx.db.one("userBirthday.own", sql, &[&ctx.me()?.id]).await?;
    let birthday = row.map(|row| Ok::<_, Fail>(Day { month: row.try_get(0)?, day: row.try_get(1)? })).transpose()?;
    private(&Birthday { birthday })
}

fn is_leap(year: i64) -> bool {
    year % 4 == 0 && year % 100 != 0 || year % 400 == 0
}

/// Feb 29 is observed on Feb 28 in years that have none.
fn observed(month: i64, day: i64, year: i64) -> i64 {
    if month == 2 && day == 29 && !is_leap(year) { 28 } else { day }
}

struct Set {
    month: i64,
    day: i64,
}

impl Input for Set {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        const DAYS: [i64; 12] = [31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
        let fields = object(given.body)?;
        let month = fields.must("month", integer(1..=12))?;
        let day = fields.must("day", integer(1..=31))?;
        if day > DAYS[month as usize - 1] {
            return Err(Invalid::Body);
        }
        Ok(Set { month, day })
    }
}

async fn set_birthday(ctx: Ctx, set: Set) -> Result<Json<Birthday>, Fail> {
    let now = At::now();
    let (year, month, day) = now.date();
    // A date that has come round this year is not celebrated again this year.
    let passed = (set.month, observed(set.month, set.day, year)) <= (month, day);
    let notified = passed.then_some(year as i32);
    let (month, day) = (set.month as i32, set.day as i32);
    let sql = r#"insert into user_birthday ("userId", month, day, "lastNotifiedYear", "updatedAt")
        values ($1, $2, $3, $4, $5)
        on conflict ("userId") do update set month = $2, day = $3, "lastNotifiedYear" = $4, "updatedAt" = $5"#;
    let args: [&dyn Arg; 5] = [&ctx.me()?.id, &month, &day, &notified, &now];
    ctx.db.all("userBirthday.set", sql, &args).await?;
    Ok(Json(Birthday { birthday: Some(Day { month, day }) }))
}

async fn clear_birthday(ctx: Ctx, (): ()) -> Result<Json<Done>, Fail> {
    let sql = r#"delete from user_birthday where "userId" = $1"#;
    ctx.db.all("userBirthday.clear", sql, &[&ctx.me()?.id]).await?;
    Ok(Json(Done { ok: true }))
}

struct Handle(String);

impl Input for Handle {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let handle = given.query.trimmed("handle", 1..=40)?.ok_or(Invalid::Query)?;
        Ok(Handle(handle.to_owned()))
    }
}

#[derive(Serialize)]
struct Next {
    month: i32,
    day: i32,
    next: At,
}

/// Noon of the next such day, today included.
fn next_day(month: i64, day: i64, now: At) -> Result<At, Fail> {
    let year = now.date().0;
    let noon = |year: i64, day: i64| {
        At::parse(&format!("{year:04}-{month:02}-{day:02}T12:00:00.000Z")).ok_or_else(|| Fail::broke("no such day"))
    };
    for year in [year, year + 1] {
        let at = noon(year, observed(month, day, year))?;
        if at.0 >= now.0 - DAY / 2 {
            return Ok(at);
        }
    }
    noon(year + 1, day)
}

async fn next_birthday(ctx: Ctx, Handle(handle): Handle) -> Result<Reply, Fail> {
    // `equals` with `mode: 'insensitive'` is an `ilike` of the handle as it was given, as Node asks it.
    let handle = handle.strip_prefix('@').unwrap_or(&handle);
    let sql = r#"select b.month, b.day from user_birthday b
        where exists (select 1 from "user" u where u.id = b."userId" and u.handle ilike $1) limit 1"#;
    let Some(row) = ctx.db.one("userBirthday.byHandle", sql, &[&handle]).await? else {
        return Err(Reply::error(404, "No birthday shared").into());
    };
    let (month, day): (i32, i32) = (row.try_get(0)?, row.try_get(1)?);
    let next = next_day(month.into(), day.into(), At::now())?;
    private(&Next { month, day, next })
}

async fn delete_kudos(ctx: Ctx, (): ()) -> Result<Json<Done>, Fail> {
    let sql = r#"delete from kudos where id = $1 and ("toId" = $2 or "fromId" = $2) returning id"#;
    let args: [&dyn Arg; 2] = [&ctx.param("id"), &ctx.me()?.id];
    if ctx.db.all("kudos.delete", sql, &args).await?.is_empty() {
        return Err(Reply::error(404, "Not found").into());
    }
    Ok(Json(Done { ok: true }))
}

const KUDOS_PAGE: usize = 20;

struct Cursor(Option<String>);

impl Input for Cursor {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Cursor(given.query.text("cursor", 0..=64)?.map(str::to_owned)))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct KudosList {
    kudos: Vec<Kudos>,
    next_cursor: Option<String>,
    total: i64,
    can_give: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Kudos {
    id: String,
    reason: String,
    created_at: At,
    from: Chip,
}

#[derive(Serialize)]
struct Chip {
    id: String,
    handle: Option<String>,
    name: Option<String>,
    image: Option<String>,
}

async fn kudos(ctx: Ctx, Cursor(cursor): Cursor) -> Result<Reply, Fail> {
    let owner = ctx.param("id").to_owned();
    let viewer = ctx.member().map(|user| user.id.clone());
    if ctx.db.one("user.exists", r#"select id from "user" where id = $1"#, &[&owner]).await?.is_none() {
        return Err(Reply::error(404, "Not found").into());
    }
    let cursor = cursor.filter(|cursor| !cursor.is_empty());

    let mut sql = Sql::new(
        r#"select k.id, k.reason, k."createdAt", u.id, u.handle, u.name, u.image
        from kudos k join "user" u on u.id = k."fromId" where k."toId" = "#,
    );
    let to = sql.arg(owner.clone());
    sql.push(&to);
    let mut skip = "";
    if let Some(cursor) = &cursor {
        let cursor = sql.arg(cursor.clone());
        sql.push(&format!(
            r#" and (k."createdAt", k.id) <= (select c."createdAt", c.id from kudos c where c.id = {cursor})"#
        ));
        skip = " offset 1";
    }
    sql.push(&format!(r#" order by k."createdAt" desc, k.id desc limit {}{skip}"#, KUDOS_PAGE + 1));
    let mut rows = sql.all(&ctx.db, "kudos.page").await?;
    let more = rows.len() > KUDOS_PAGE;
    rows.truncate(KUDOS_PAGE);

    let total = if cursor.is_some() {
        0
    } else {
        let sql = r#"select count(*) from kudos where "toId" = $1"#;
        let row = ctx.db.one("kudos.count", sql, &[&owner]).await?;
        row.map(|row| row.try_get(0)).transpose()?.unwrap_or(0)
    };
    let other = viewer.filter(|viewer| viewer != &owner);
    let can_give = match other {
        Some(viewer) => {
            let today = At(At::now().0.div_euclid(DAY) * DAY);
            let sql = r#"select exists (select 1 from kudos where "fromId" = $1 and "toId" = $2 and "createdAt" >= $3)
                or exists (select 1 from user_block where ("blockerId" = $1 and "blockedId" = $2)
                    or ("blockerId" = $2 and "blockedId" = $1))"#;
            let args: [&dyn Arg; 3] = [&viewer, &owner, &today];
            let row = ctx.db.one("kudos.mayGive", sql, &args).await?;
            !row.map(|row| row.try_get(0)).transpose()?.unwrap_or(true)
        }
        None => false,
    };

    let kudos = rows.iter().map(|row| {
        Ok(Kudos {
            id: row.try_get(0)?,
            reason: row.try_get(1)?,
            created_at: row.try_get(2)?,
            from: Chip { id: row.try_get(3)?, handle: row.try_get(4)?, name: row.try_get(5)?, image: row.try_get(6)? },
        })
    });
    let kudos = kudos.collect::<Result<Vec<_>, Fail>>()?;
    let next_cursor = kudos.last().filter(|_| more).map(|last| last.id.clone());
    private(&KudosList { kudos, next_cursor, total, can_give })
}

const MOST_CIRCLE: usize = 150;
/// The newest follows that count, as the feed's (`FOLLOWING_ID_CAP`).
const MOST_FOLLOWED: i64 = 5000;

#[derive(Serialize)]
struct Circle {
    members: Vec<Person>,
    candidates: Vec<Person>,
}

async fn members_of_circle(ctx: &Ctx, owner: &str) -> Result<Vec<String>, Fail> {
    let sql = r#"select "memberId" from close_friend where "ownerId" = $1"#;
    crate::visible::ids(&ctx.app, "closeFriend.ids", sql, owner).await
}

async fn circle(ctx: Ctx, (): ()) -> Result<Json<Circle>, Fail> {
    let me = ctx.me()?.id.clone();
    let following = async || {
        let sql = r#"select "followingId" from follow where "followerId" = $1 order by "createdAt" desc limit $2"#;
        let rows = ctx.db.all("follow.followingIds", sql, &[&me, &MOST_FOLLOWED]).await?;
        rows.iter().map(|row| Ok(row.try_get::<_, String>(0)?)).collect::<Result<Vec<_>, Fail>>()
    };
    let key = format!("following-ids:{me}");
    let (members, following) = tokio::try_join!(
        members_of_circle(&ctx, &me),
        ctx.cache.get(&key, crate::cache::Keep::ms(30_000), following),
    )?;
    let mut seen = HashSet::new();
    let pool: Vec<&String> = following.iter().chain(&members).filter(|id| seen.insert(*id)).collect();
    let mut candidates = Vec::new();
    if !pool.is_empty() {
        let pool: Vec<String> = pool.into_iter().cloned().collect();
        let sql = format!("select {} from {} where u.id = any($1)", people::COLUMNS, people::FROM);
        let rows = ctx.db.all("user.circle", &sql, &[&pool]).await?;
        candidates = rows.iter().map(|row| Person::read(&ctx.app, row, 0)).collect::<Result<_, _>>()?;
    }
    let members: HashSet<String> = members.into_iter().collect();
    let kept = candidates.iter().filter(|person| members.contains(&person.id)).cloned().collect();
    Ok(Json(Circle { members: kept, candidates }))
}

struct Replace(Vec<String>);

impl Input for Replace {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let ids = object(given.body)?.must("userIds", array(0..=MOST_CIRCLE, text(1..=64)))?;
        Ok(Replace(ids.into_iter().map(str::to_owned).collect()))
    }
}

#[derive(Serialize)]
struct Replaced {
    ok: bool,
    count: usize,
}

async fn set_circle(ctx: Ctx, Replace(ids): Replace) -> Result<Json<Replaced>, Fail> {
    let me = ctx.me()?.id.clone();
    let count = ids.len();
    let mut seen = HashSet::new();
    let unique: Vec<String> =
        ids.into_iter().filter(|id| !id.is_empty() && id != &me && seen.insert(id.clone())).collect();

    if !unique.is_empty() {
        // Every one must follow the owner or be followed by them.
        let sql = r#"select "followingId" from follow where "followerId" = $1 and "followingId" = any($2)
            union select "followerId" from follow where "followingId" = $1 and "followerId" = any($2)"#;
        let rows = ctx.db.all("follow.either", sql, &[&me, &unique]).await?;
        let linked = rows.iter().map(|row| row.try_get(0)).collect::<Result<HashSet<String>, _>>()?;
        if unique.iter().any(|id| !linked.contains(id)) {
            return Err(Reply::error(400, "NOT_IN_GRAPH").into());
        }
    }

    let before = members_of_circle(&ctx, &me).await?;
    let tx = ctx.db.begin().await?;
    tx.all("closeFriend.clear", r#"delete from close_friend where "ownerId" = $1"#, &[&me]).await?;
    if !unique.is_empty() {
        let sql = r#"insert into close_friend ("ownerId", "memberId") select $1, unnest($2::text[])
            on conflict do nothing"#;
        tx.all("closeFriend.set", sql, &[&me, &unique]).await?;
    }
    tx.commit().await?;

    // Whoever was put in or taken out reads their first page anew.
    for id in before.iter().chain(&unique) {
        for surface in ["foryou", "following"] {
            for limit in [15, 20] {
                ctx.cache.drop_key(&format!("feed:v3:{surface}:all:{id}:{limit}")).await;
            }
        }
    }
    Ok(Json(Replaced { ok: true, count }))
}

const AWARDABLE: [&str; 5] = ["rmhark", "comment", "build", "guide", "review"];

#[derive(Serialize)]
struct Awards {
    groups: Vec<Group>,
    total: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Group {
    award_id: String,
    count: i64,
}

async fn awards(ctx: Ctx, query: Query) -> Result<Json<Awards>, Fail> {
    let kind = query.first("entityType").filter(|kind| AWARDABLE.contains(kind));
    let entity = query.first("entityId").filter(|id| !id.is_empty());
    let (Some(kind), Some(entity)) = (kind, entity) else {
        return Err(Reply::error(400, "Invalid input").into());
    };
    let sql = r#"select "awardId", count("awardId") from content_award
        where "entityType" = $1 and "entityId" = $2 and not hidden group by "awardId""#;
    let rows = ctx.db.all("contentAward.groupBy", sql, &[&kind, &entity]).await?;
    let groups = rows.iter().map(|row| Ok(Group { award_id: row.try_get(0)?, count: row.try_get(1)? }));
    let mut groups = groups.collect::<Result<Vec<_>, Fail>>()?;
    groups.sort_by_key(|group| std::cmp::Reverse(group.count));
    let total = groups.iter().map(|group| group.count).sum();
    Ok(Json(Awards { groups, total }))
}

/// Only the owner of what was given it may hide an award.
async fn hide_award(ctx: Ctx, (): ()) -> Result<Json<Done>, Fail> {
    let me = &ctx.me()?.id;
    let id = ctx.param("id");
    let sql = r#"select "entityType"::text, "entityId" from content_award where id = $1"#;
    let Some(row) = ctx.db.one("contentAward.one", sql, &[&id]).await? else {
        return Err(Reply::error(404, "NOT_FOUND").into());
    };
    let (kind, entity): (String, String) = (row.try_get(0)?, row.try_get(1)?);
    let owner = match kind.as_str() {
        "rmhark" => Some(r#"select "userId" from rmheet where id = $1"#),
        "comment" => Some(r#"select "userId" from rmheet_comment where id = $1"#),
        "build" => Some(r#"select "userId" from user_build where id = $1"#),
        // A review that a moderator removed is gone to everyone else.
        "review" => Some(r#"select "userId" from game_review where id = $1 and "moderatedAt" is null"#),
        _ => None,
    };
    let owner: Option<String> = match owner {
        Some(sql) => ctx.db.one("award.recipient", sql, &[&entity]).await?.map(|row| row.try_get(0)).transpose()?,
        None => None,
    };
    if owner.as_ref() != Some(me) {
        return Err(Reply::error(403, "FORBIDDEN").into());
    }
    ctx.db.all("contentAward.hide", "update content_award set hidden = true where id = $1", &[&id]).await?;
    Ok(Json(Done { ok: true }))
}
