//! RMHStudy beside its decks: exam plans (`lib/tools/tools.server.ts`), the body-doubling queue
//! (`lib/calendar/study-buddy.server.ts`), focus runs and the weekly goal (`lib/rmhstudy/history.server.ts`).
//! Asking for a partner tells both of them and stays Node's, as does the history, which needs JavaScript's time zones.

use http::{Method, StatusCode, header};
use serde::Serialize;

use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At, Json as Value};
use crate::limit::{READ, WRITE};
use crate::people;
use crate::reply::{Json, Reply};
use crate::valid::{No, array, integer, object, text, trimmed};

const MOST_PLANS: i64 = 20;
const SESSIONS_PAGE: usize = 20;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/study-plans", plans).limit(READ),
        endpoint(Method::POST, "/api/study-plans", create_plan).limit(WRITE),
        endpoint(Method::PUT, "/api/study-plans/$id", update_plan).limit(WRITE),
        endpoint(Method::DELETE, "/api/study-plans/$id", delete_plan).limit(WRITE),
        endpoint(Method::GET, "/api/study-buddy", buddy).limit(READ),
        endpoint(Method::DELETE, "/api/study-buddy", cancel).limit(WRITE),
        endpoint(Method::GET, "/api/rmhstudy/history/sessions", sessions).limit(READ),
        endpoint(Method::PUT, "/api/rmhstudy/goal", goal).limit(WRITE),
    ]
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

#[derive(Serialize)]
struct Made {
    id: String,
}

fn done(rows: Vec<tokio_postgres::Row>) -> Result<Json<Done>, Fail> {
    if rows.is_empty() { Err(Reply::error(404, "Not found").into()) } else { Ok(Json(Done { ok: true })) }
}

fn private<T: Serialize>(value: &T) -> Result<Reply, Fail> {
    Ok(Reply::json(value)?.header(header::CACHE_CONTROL, "private, no-store"))
}

// ── Exam plans ──

#[derive(Serialize)]
struct Plans {
    plans: Vec<Plan>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Plan {
    id: String,
    user_id: String,
    title: String,
    exam_date: String,
    topics: Value,
    hours_by_weekday: Value,
    created_at: At,
    updated_at: At,
}

async fn plans(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = r#"select id, "userId", title, "examDate", topics, "hoursByWeekday", "createdAt", "updatedAt"
        from study_plan where "userId" = $1 order by "updatedAt" desc, id limit 20"#;
    let rows = ctx.db.all("studyPlan.own", sql, &[&ctx.me()?.id]).await?;
    let plans = rows.iter().map(|row| {
        Ok(Plan {
            id: row.try_get(0)?,
            user_id: row.try_get(1)?,
            title: row.try_get(2)?,
            exam_date: row.try_get(3)?,
            topics: row.try_get(4)?,
            hours_by_weekday: row.try_get(5)?,
            created_at: row.try_get(6)?,
            updated_at: row.try_get(7)?,
        })
    });
    private(&Plans { plans: plans.collect::<Result<_, Fail>>()? })
}

/// `isoDay`.
pub fn iso_day(value: &Value) -> Result<String, No> {
    let day = value.as_str().ok_or(No)?;
    let shaped = day.len() == 10
        && day.bytes().enumerate().all(|(at, b)| if at == 4 || at == 7 { b == b'-' } else { b.is_ascii_digit() });
    if shaped { Ok(day.to_owned()) } else { Err(No) }
}

fn number(least: f64, most: f64) -> impl Fn(&Value) -> Result<f64, No> {
    move |value| value.as_f64().filter(|n| (least..=most).contains(n)).ok_or(No)
}

#[derive(Serialize)]
struct Topic {
    id: String,
    name: String,
    hours: f64,
    confidence: f64,
}

fn topic(value: &Value) -> Result<Topic, No> {
    let fields = object(value)?;
    Ok(Topic {
        id: fields.must("id", text(1..=40))?.to_owned(),
        name: fields.must("name", trimmed(1..=80))?.to_owned(),
        hours: fields.must("hours", number(0.5, 200.0))?,
        confidence: fields.must("confidence", number(0.0, 1.0))?,
    })
}

/// `studyPlanSchema`.
struct Planned {
    title: String,
    exam_date: String,
    topics: Value,
    hours: Value,
}

fn stored<T: Serialize>(value: &T) -> Result<Value, Invalid> {
    js::stringify(value).ok().and_then(|bytes| Value::parse(&bytes)).ok_or(Invalid::Body)
}

impl Input for Planned {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let title = fields.must("title", trimmed(1..=120))?.to_owned();
        let exam_date = fields.must("examDate", iso_day)?;
        let topics = fields.must("topics", array(1..=30, topic))?;
        let hours = fields.must("hoursByWeekday", array(7..=7, number(0.0, 16.0)))?;
        Ok(Planned { title, exam_date, topics: stored(&topics)?, hours: stored(&hours)? })
    }
}

async fn create_plan(ctx: Ctx, plan: Planned) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let count = r#"select count(*) from study_plan where "userId" = $1"#;
    let held: i64 = match ctx.db.one("studyPlan.count", count, &[me]).await? {
        Some(row) => row.try_get(0)?,
        None => 0,
    };
    if held >= MOST_PLANS {
        return Err(Reply::error(409, "Limit reached").into());
    }
    let id = id::cuid();
    let sql = r#"insert into study_plan (id, "userId", title, "examDate", topics, "hoursByWeekday", "updatedAt")
        values ($1, $2, $3, $4, $5, $6, $7)"#;
    let args: [&dyn crate::db::Arg; 7] = [&id, me, &plan.title, &plan.exam_date, &plan.topics, &plan.hours, &At::now()];
    ctx.db.all("studyPlan.create", sql, &args).await?;
    Ok(Reply::json(&Made { id })?.status(StatusCode::CREATED))
}

async fn update_plan(ctx: Ctx, plan: Planned) -> Result<Json<Done>, Fail> {
    let sql = r#"update study_plan set title = $1, "examDate" = $2, topics = $3, "hoursByWeekday" = $4,
        "updatedAt" = $5 where id = $6 and "userId" = $7 returning id"#;
    let args: [&dyn crate::db::Arg; 7] = [
        &plan.title,
        &plan.exam_date,
        &plan.topics,
        &plan.hours,
        &At::now(),
        &ctx.param("id").to_owned(),
        &ctx.me()?.id,
    ];
    done(ctx.db.all("studyPlan.update", sql, &args).await?)
}

async fn delete_plan(ctx: Ctx, (): ()) -> Result<Json<Done>, Fail> {
    let sql = r#"delete from study_plan where id = $1 and "userId" = $2 returning id"#;
    done(ctx.db.all("studyPlan.delete", sql, &[&ctx.param("id").to_owned(), &ctx.me()?.id]).await?)
}

// ── The body-doubling queue ──

#[derive(Serialize)]
struct Status {
    waiting: Vec<Waiting>,
    matches: Vec<Match>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Waiting {
    request_id: String,
    subject: String,
    length_min: i32,
    starts_at: At,
    expires_at: At,
    mode: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Match {
    id: String,
    room_code: String,
    subject: String,
    length_min: i32,
    starts_at: At,
    ends_at: At,
    partner: Partner,
}

/// `toCalPerson`.
#[derive(Serialize)]
struct Partner {
    id: String,
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
}

async fn buddy(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let now = At::now();
    // A request that has lapsed is never seen.
    let lapsed = r#"update study_buddy_request set status = 'expired'
        where "userId" = $1 and status = 'waiting' and "expiresAt" <= $2"#;
    ctx.db.all("studyBuddyRequest.expire", lapsed, &[&me, &now]).await?;
    let waiting = r#"select id, subject, "lengthMin", "startsAt", "expiresAt", mode from study_buddy_request
        where "userId" = $1 and status = 'waiting' order by "startsAt", id limit 5"#;
    let matches = r#"select id, "roomCode", subject, "lengthMin", "startsAt", "endsAt",
        case when "userAId" = $1 then "userBId" else "userAId" end
        from study_buddy_match where ("userAId" = $1 or "userBId" = $1) and "endsAt" > $2
        order by "startsAt", id limit 10"#;
    let (mine, both): ([&dyn crate::db::Arg; 1], [&dyn crate::db::Arg; 2]) = ([&me], [&me, &now]);
    let (waiting, matches) = tokio::try_join!(
        ctx.db.all("studyBuddyRequest.waiting", waiting, &mine),
        ctx.db.all("studyBuddyMatch.own", matches, &both),
    )?;
    let others: Vec<String> = matches.iter().map(|row| row.try_get(6)).collect::<Result<_, _>>()?;
    let people = people::fresh(&ctx, &others).await?;
    let waiting = waiting.iter().map(|row| {
        let mode: String = row.try_get(5)?;
        Ok(Waiting {
            request_id: row.try_get(0)?,
            subject: row.try_get(1)?,
            length_min: row.try_get(2)?,
            starts_at: row.try_get(3)?,
            expires_at: row.try_get(4)?,
            mode: if mode == "slot" { "slot" } else { "now" },
        })
    });
    let mut views = Vec::new();
    for (row, other) in matches.iter().zip(&others) {
        let Some(person) = people.get(other) else { continue };
        views.push(Match {
            id: row.try_get(0)?,
            room_code: row.try_get(1)?,
            subject: row.try_get(2)?,
            length_min: row.try_get(3)?,
            starts_at: row.try_get(4)?,
            ends_at: row.try_get(5)?,
            partner: Partner {
                id: person.id.clone(),
                name: person.name.clone(),
                handle: person.handle.clone(),
                image: person.image.clone(),
            },
        });
    }
    private(&Status { waiting: waiting.collect::<Result<_, Fail>>()?, matches: views })
}

struct Withdraw(String);

impl Input for Withdraw {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Withdraw(given.query.text("requestId", 1..=40)?.ok_or(Invalid::Query)?.to_owned()))
    }
}

async fn cancel(ctx: Ctx, Withdraw(request): Withdraw) -> Result<Json<Done>, Fail> {
    let sql = r#"update study_buddy_request set status = 'canceled'
        where id = $1 and "userId" = $2 and status = 'waiting' returning id"#;
    done(ctx.db.all("studyBuddyRequest.cancel", sql, &[&request, &ctx.me()?.id]).await?)
}

// ── Focus runs ──

/// `msToMinutes`.
fn minutes(ms: i32) -> i64 {
    ((f64::from(ms) / 60_000.0 + 0.5).floor() as i64).max(0)
}

struct After(Option<(u64, String)>);

impl Input for After {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let Some(cursor) = given.query.last("cursor") else { return Ok(After(None)) };
        let (ms, id) = cursor.split_once('.').ok_or(Invalid::Query)?;
        let shaped = (1..=15).contains(&ms.len())
            && ms.bytes().all(|b| b.is_ascii_digit())
            && (1..=40).contains(&id.len())
            && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
        if !shaped {
            return Err(Invalid::Query);
        }
        Ok(After(Some((ms.parse().map_err(|_| Invalid::Query)?, id.to_owned()))))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Runs {
    sessions: Vec<Run>,
    next_cursor: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Run {
    id: String,
    started_at: At,
    focus_minutes: i64,
    break_minutes: i64,
    pomodoros: i32,
    room_code: Option<String>,
}

/// The last moment of the year 9999. What a cursor says past it, Node's database refuses in its own words.
const LAST_DATE: u64 = 253_402_300_799_999;

async fn sessions(ctx: Ctx, After(after): After) -> Result<Json<Runs>, Fail> {
    let me = ctx.me()?.id.clone();
    let mut sql = crate::db::Sql::new(
        r#"select id, "startedAt", "focusTimeMs", "breakTimeMs", "sessionsInRun", "roomId" from rmhstudy_session
        where "userId" = "#,
    );
    let user = sql.arg(me);
    sql.push(&user);
    if let Some((ms, id)) = after {
        if ms > LAST_DATE {
            return Err(Fail::Node);
        }
        let at = sql.arg(At(ms as i64));
        let id = sql.arg(id);
        sql.push(&format!(r#" and ("startedAt" < {at} or ("startedAt" = {at} and id < {id}))"#));
    }
    sql.push(r#" order by "startedAt" desc, id desc limit 21"#);
    let rows = sql.all(&ctx.db, "rmhStudySession.page").await?;
    let runs = rows.iter().take(SESSIONS_PAGE).map(|row| {
        Ok(Run {
            id: row.try_get(0)?,
            started_at: row.try_get(1)?,
            focus_minutes: minutes(row.try_get(2)?),
            break_minutes: minutes(row.try_get(3)?),
            pomodoros: row.try_get(4)?,
            room_code: row.try_get(5)?,
        })
    });
    let sessions = runs.collect::<Result<Vec<_>, Fail>>()?;
    let next_cursor =
        sessions.last().filter(|_| rows.len() > SESSIONS_PAGE).map(|last| format!("{}.{}", last.started_at.0, last.id));
    Ok(Json(Runs { sessions, next_cursor }))
}

/// `goalBody`: minutes, or `null` to clear.
struct Goal(Option<i32>);

impl Input for Goal {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let minutes = fields.must("minutes", |value| {
            if value.is_null() { Ok(None) } else { integer(30..=3000)(value).map(|n| Some(n as i32)) }
        })?;
        Ok(Goal(minutes))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Weekly {
    goal_minutes: Option<i32>,
}

async fn goal(ctx: Ctx, Goal(minutes): Goal) -> Result<Json<Weekly>, Fail> {
    let sql = r#"insert into rmhstudy_profile (id, "userId", "weeklyGoalMinutes", "updatedAt") values ($1, $2, $3, $4)
        on conflict ("userId") do update set "weeklyGoalMinutes" = excluded."weeklyGoalMinutes",
            "updatedAt" = excluded."updatedAt"
        returning "weeklyGoalMinutes""#;
    let args: [&dyn crate::db::Arg; 4] = [&id::cuid(), &ctx.me()?.id, &minutes, &At::now()];
    let row = ctx.db.one("rmhStudyProfile.goal", sql, &args).await?;
    let goal_minutes = match row {
        Some(row) => row.try_get(0)?,
        None => None,
    };
    Ok(Json(Weekly { goal_minutes }))
}
