//! Birthdays, kudos and the advent calendar (`lib/gifting/`).

use http::{Method, header};
use serde::Serialize;

use crate::coins::{self, Kind, Move};
use crate::db::{Arg, Sql};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At, DAY};
use crate::limit::{Limit, READ, WRITE};
use crate::notify::{self, Notice, Preview, Type};
use crate::reply::{Json, Reply};
use crate::valid::{self, No, object};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/birthday", birthday).limit(READ),
        endpoint(Method::PUT, "/api/birthday", set_birthday).limit(WRITE),
        endpoint(Method::DELETE, "/api/birthday", clear_birthday).limit(WRITE),
        endpoint(Method::GET, "/api/birthday/next", next_birthday).limit(READ),
        endpoint(Method::DELETE, "/api/kudos/$id", delete_kudos).limit(WRITE),
        endpoint(Method::GET, "/api/profile/$id/kudos", kudos).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::GET, "/api/advent", advent).limit(READ),
        endpoint(Method::POST, "/api/advent", open_door).limit(Limit::new("advent-claim", 10.0, 60_000)),
        endpoint(Method::POST, "/api/profile/$id/kudos", give_kudos).limit(Limit::new("kudos-give", 10.0, 3_600_000)),
    ]
}

const ADVENT_DOORS: i64 = 24;
const ADVENT_COINS: i64 = 25;
const KUDOS_PAGE: usize = 20;
const DAYS_IN_MONTH: [i64; 12] = [31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];

fn private<T: Serialize>(value: &T) -> Result<Reply, Fail> {
    Ok(Reply::json(value)?.header(header::CACHE_CONTROL, "private, no-store"))
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

#[derive(Serialize)]
struct Birthday {
    month: i64,
    day: i64,
}

#[derive(Serialize)]
struct Own {
    birthday: Option<Birthday>,
}

async fn birthday(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = r#"select month, day from user_birthday where "userId" = $1"#;
    let birthday = match ctx.db.one("userBirthday.own", sql, &[&ctx.me()?.id]).await? {
        Some(row) => Some(Birthday { month: row.try_get::<_, i32>(0)?.into(), day: row.try_get::<_, i32>(1)?.into() }),
        None => None,
    };
    private(&Own { birthday })
}

impl Input for Birthday {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let month = fields.must("month", valid::integer(1..=12))?;
        let day = fields.must("day", valid::integer(1..=31))?;
        // `isValidMonthDay`.
        if day > DAYS_IN_MONTH[(month - 1) as usize] {
            return Err(No.into());
        }
        Ok(Birthday { month, day })
    }
}

/// `observedDay`: February 29 is kept on the 28th in other years.
fn observed(month: i64, day: i64, year: i64) -> i64 {
    let is_leap = year % 4 == 0 && year % 100 != 0 || year % 400 == 0;
    if (month, day) == (2, 29) && !is_leap { 28 } else { day }
}

async fn set_birthday(ctx: Ctx, new: Birthday) -> Result<Json<Own>, Fail> {
    let now = At::now();
    let (year, month, day) = now.date();
    // A date that has come round this year is not told of again this year.
    let passed = (new.month, observed(new.month, new.day, year)) <= (month, day);
    let notified = passed.then_some(year as i32);
    let sql = r#"insert into user_birthday ("userId", month, day, "lastNotifiedYear", "updatedAt")
        values ($1, $2, $3, $4, $5)
        on conflict ("userId") do update set month = excluded.month, day = excluded.day,
            "lastNotifiedYear" = excluded."lastNotifiedYear", "updatedAt" = excluded."updatedAt""#;
    let (month, day) = (new.month as i32, new.day as i32);
    let args: [&dyn Arg; 5] = [&ctx.me()?.id, &month, &day, &notified, &now];
    ctx.db.all("userBirthday.set", sql, &args).await?;
    Ok(Json(Own { birthday: Some(new) }))
}

async fn clear_birthday(ctx: Ctx, (): ()) -> Result<Json<Done>, Fail> {
    let sql = r#"delete from user_birthday where "userId" = $1"#;
    ctx.db.all("userBirthday.clear", sql, &[&ctx.me()?.id]).await?;
    Ok(Json(Done { ok: true }))
}

struct Handle(String);

impl Input for Handle {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Handle(given.query.trimmed("handle", 1..=40)?.ok_or(Invalid::Query)?.to_owned()))
    }
}

#[derive(Serialize)]
struct Next {
    month: i64,
    day: i64,
    next: At,
}

/// `nextBirthdayAt`: the next occurrence, today included, at noon in UTC.
fn next_at(month: i64, day: i64, now: At) -> Result<At, Fail> {
    let (year, ..) = now.date();
    let at = |year: i64, day: i64| {
        // A day past its month is in the next one, as `Date.UTC` has it.
        At::parse(&format!("{year:04}-{month:02}-01T12:00:00Z"))
            .map(|first| first.plus((day - 1) * DAY))
            .ok_or_else(|| Fail::broke("a birthday that is no date"))
    };
    for year in [year, year + 1] {
        let next = at(year, observed(month, day, year))?;
        if next.0 >= now.0 - 12 * 3_600_000 {
            return Ok(next);
        }
    }
    at(year + 1, day)
}

async fn next_birthday(ctx: Ctx, Handle(handle): Handle) -> Result<Reply, Fail> {
    // `equals` without regard to case is `ilike` in Node's query, its signs and all.
    let handle = handle.strip_prefix('@').unwrap_or(&handle).to_owned();
    let sql = r#"select b.month, b.day from user_birthday b join "user" u on u.id = b."userId"
        where u.handle ilike $1 limit 1"#;
    let Some(row) = ctx.db.one("userBirthday.byHandle", sql, &[&handle]).await? else {
        return Err(Reply::error(404, "No birthday shared").into());
    };
    let (month, day) = (row.try_get::<_, i32>(0)?.into(), row.try_get::<_, i32>(1)?.into());
    private(&Next { month, day, next: next_at(month, day, At::now())? })
}

async fn delete_kudos(ctx: Ctx, (): ()) -> Result<Json<Done>, Fail> {
    let sql = r#"delete from kudos where id = $1 and ("toId" = $2 or "fromId" = $2) returning id"#;
    let args: [&dyn Arg; 2] = [&ctx.param("id"), &ctx.me()?.id];
    if ctx.db.all("kudos.delete", sql, &args).await?.is_empty() {
        return Err(Reply::error(404, "Not found").into());
    }
    Ok(Json(Done { ok: true }))
}

struct Page(Option<String>);

impl Input for Page {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Page(given.query.text("cursor", 0..=64)?.filter(|cursor| !cursor.is_empty()).map(str::to_owned)))
    }
}

/// `userChipSelect`.
#[derive(Serialize)]
struct Chip {
    id: String,
    handle: Option<String>,
    name: Option<String>,
    image: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Note {
    id: String,
    reason: String,
    created_at: At,
    from: Chip,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Kudos {
    kudos: Vec<Note>,
    next_cursor: Option<String>,
    total: i64,
    can_give: bool,
}

async fn count(ctx: &Ctx, name: &'static str, sql: &str, args: &[&dyn Arg]) -> Result<i64, Fail> {
    Ok(match ctx.db.one(name, sql, args).await? {
        Some(row) => row.try_get(0)?,
        None => 0,
    })
}

async fn kudos(ctx: Ctx, Page(cursor): Page) -> Result<Reply, Fail> {
    let owner = ctx.param("id").to_owned();
    if ctx.db.one("user.exists", r#"select 1 from "user" where id = $1"#, &[&owner]).await?.is_none() {
        return Err(Reply::error(404, "Not found").into());
    }
    let viewer = ctx.member().map(|user| user.id.clone());
    let mut sql = Sql::new(
        r#"select k.id, k.reason, k."createdAt", u.id, u.handle, u.name, u.image
            from kudos k join "user" u on u.id = k."fromId""#,
    );
    let to = sql.arg(owner.clone());
    sql.push(&format!(r#" where k."toId" = {to}"#));
    if let Some(cursor) = &cursor {
        let cursor = sql.arg(cursor.clone());
        sql.push(&format!(
            r#" and (k."createdAt", k.id) <= (select c."createdAt", c.id from kudos c where c.id = {cursor})"#
        ));
    }
    sql.push(&format!(r#" order by k."createdAt" desc, k.id desc limit {}"#, KUDOS_PAGE + 1));
    if cursor.is_some() {
        sql.push(" offset 1");
    }
    let rows = sql.all(&ctx.db, "kudos.page").await?;
    let total = match cursor {
        None => count(&ctx, "kudos.count", r#"select count(*) from kudos where "toId" = $1"#, &[&owner]).await?,
        Some(_) => 0,
    };
    let mut can_give = false;
    if let Some(viewer) = viewer.filter(|viewer| *viewer != owner) {
        let today = At(At::now().0.div_euclid(DAY) * DAY);
        let given = r#"select count(*) from kudos where "fromId" = $1 and "toId" = $2 and "createdAt" >= $3"#;
        let blocked = r#"select count(*) from user_block
            where ("blockerId" = $1 and "blockedId" = $2) or ("blockerId" = $2 and "blockedId" = $1)"#;
        can_give = count(&ctx, "kudos.today", given, &[&viewer, &owner, &today]).await? == 0
            && count(&ctx, "userBlock.either", blocked, &[&viewer, &owner]).await? == 0;
    }
    let notes = rows
        .iter()
        .take(KUDOS_PAGE)
        .map(|row| {
            Ok(Note {
                id: row.try_get(0)?,
                reason: row.try_get(1)?,
                created_at: row.try_get(2)?,
                from: Chip {
                    id: row.try_get(3)?,
                    handle: row.try_get(4)?,
                    name: row.try_get(5)?,
                    image: row.try_get(6)?,
                },
            })
        })
        .collect::<Result<Vec<_>, Fail>>()?;
    let next_cursor = notes.last().filter(|_| rows.len() > KUDOS_PAGE).map(|note| note.id.clone());
    private(&Kudos { kudos: notes, next_cursor, total, can_give })
}

#[derive(Serialize)]
struct Advent {
    year: i64,
    today: Option<i64>,
    opened: Vec<i32>,
    coins: i64,
}

/// `adventDoorFor`: the doors open on the first 24 days of December.
fn door(now: At) -> Option<i64> {
    let (_, month, day) = now.date();
    (month == 12 && (1..=ADVENT_DOORS).contains(&day)).then_some(day)
}

async fn advent(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let now = At::now();
    let (year, ..) = now.date();
    let sql = r#"select door from advent_claim where "userId" = $1 and year = $2 order by door"#;
    let args: [&dyn Arg; 2] = [&ctx.me()?.id, &(year as i32)];
    let rows = ctx.db.all("adventClaim.opened", sql, &args).await?;
    let opened = rows.iter().map(|row| Ok(row.try_get(0)?)).collect::<Result<_, Fail>>()?;
    private(&Advent { year, today: door(now), opened, coins: ADVENT_COINS })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_birthday_comes_round_as_the_site_has_it() {
        let next = |month, day, now: &str| next_at(month, day, At::parse(now).unwrap()).unwrap().to_string();
        assert_eq!(next(2, 29, "2026-01-01"), "2026-02-28T12:00:00.000Z");
        assert_eq!(next(2, 29, "2027-12-31"), "2028-02-29T12:00:00.000Z");
        assert_eq!(next(12, 31, "2026-12-31T23:59:00Z"), "2026-12-31T12:00:00.000Z");
        assert_eq!(next(1, 1, "2026-12-31"), "2027-01-01T12:00:00.000Z");
        assert_eq!(door(At::parse("2026-12-24").unwrap()), Some(24));
        assert_eq!(door(At::parse("2026-12-25").unwrap()), None);
    }
}

#[derive(Serialize)]
struct Opened {
    ok: bool,
    door: i64,
    coins: i64,
}

/// `claimAdventDoor`. The ledger's key pays a door once, and the row's unique key says so to the second of two.
async fn open_door(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let (year, month, door) = At::now().date();
    if month != 12 || !(1..=ADVENT_DOORS).contains(&door) {
        return Ok(Reply::error(409, "closed"));
    }
    let (year, door) = (year as i32, door as i32);
    let sql = r#"select id from advent_claim where "userId" = $1 and year = $2 and door = $3"#;
    let claim: [&dyn Arg; 3] = [&me, &year, &door];
    if ctx.db.one("adventClaim.byDoor", sql, &claim).await?.is_some() {
        return Ok(Reply::error(409, "already-opened"));
    }
    let (note, entity) = (format!("Advent calendar, door {door}"), format!("{year}-{door}"));
    let key = format!("advent:{me}:{year}:{door}");
    let pay = Move::new(Kind::Reward).note(&note).about("advent", &entity).key(&key);
    if !coins::award(&ctx.app, &me, ADVENT_COINS, pay).await {
        return Ok(Reply::error(500, "failed"));
    }
    let sql = r#"insert into advent_claim (id, "userId", year, door, coins) values ($1, $2, $3, $4, $5)"#;
    let (row, paid) = (id::cuid(), ADVENT_COINS as i32);
    let args: [&dyn Arg; 5] = [&row, &me, &year, &door, &paid];
    match ctx.db.all("adventClaim.create", sql, &args).await {
        Ok(_) => Reply::json(&Opened { ok: true, door: door.into(), coins: ADVENT_COINS }),
        Err(error) if error.is_unique_violation() => Ok(Reply::error(409, "already-opened")),
        Err(error) => Err(error),
    }
}

/// `giveKudosSchema`.
struct Reason(String);

impl Input for Reason {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Reason(object(given.body)?.must("reason", valid::trimmed(3..=200))?.to_owned()))
    }
}

#[derive(Serialize)]
struct Sent {
    id: String,
}

/// `giveKudos`.
async fn give_kudos(ctx: Ctx, Reason(reason): Reason) -> Result<Reply, Fail> {
    let (me, to) = (ctx.me()?.id.clone(), ctx.param("id").to_owned());
    if me == to {
        return Ok(Reply::error(400, "You cannot give yourself kudos"));
    }
    if ctx.db.one("user.exists", r#"select id from "user" where id = $1"#, &[&to]).await?.is_none() {
        return Ok(Reply::error(404, "Not found"));
    }
    let sql = r#"select id from user_block where ("blockerId" = $1 and "blockedId" = $2)
        or ("blockerId" = $2 and "blockedId" = $1) limit 1"#;
    let pair: [&dyn Arg; 2] = [&me, &to];
    if ctx.db.one("userBlock.either", sql, &pair).await?.is_some() {
        return Ok(Reply::error(403, "Not allowed"));
    }
    let now = At::now();
    let (year, month, day) = now.date();
    let today = At::parse(&format!("{year:04}-{month:02}-{day:02}T00:00:00Z"))
        .ok_or_else(|| Fail::broke("today is no date"))?;
    let sql = r#"select count(*) from kudos where "fromId" = $1 and "toId" = $2 and "createdAt" >= $3"#;
    if count(&ctx, "kudos.today", sql, &[&me, &to, &today]).await? > 0 {
        return Ok(Reply::error(429, "You already gave them kudos today"));
    }
    let row = id::cuid();
    let sql = r#"insert into kudos (id, "fromId", "toId", reason) values ($1, $2, $3, $4)"#;
    let args: [&dyn Arg; 4] = [&row, &me, &to, &reason];
    ctx.db.all("kudos.create", sql, &args).await?;
    let link = format!("/u/{to}");
    notify::create(
        &ctx.app,
        &Notice {
            actor: Some(&me),
            entity: Some(("kudos", &row)),
            preview: Preview::key("kudos-received", vec![("reason", js::head(&reason, 100).into())]),
            link: Some(&link),
            ..Notice::new(&to, Type::System)
        },
    )
    .await;
    Ok(Reply::json(&Sent { id: row })?.status(http::StatusCode::CREATED))
}
