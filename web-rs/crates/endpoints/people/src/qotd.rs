//! The question of the day (`lib/posts-plus/qotd.server.ts`). The first reading of a day writes its post, and may take
//! a question from the queue: that one request is Node's. Everything after is read here.

use http::{Method, header};
use serde::{Deserialize, Serialize};

use crate::cache::Keep;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::js::{At, DAY};
use crate::limit::READ;
use crate::reply::Reply;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/qotd/today", today).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::GET, "/api/qotd/archive", archive).for_whom(Who::Unasked).limit(READ),
        endpoint(Method::GET, "/api/qotd/thread", thread).for_whom(Who::Unasked).limit(READ),
    ]
}

/// How many days the archive lists.
const ARCHIVE_DAYS: i64 = 30;

fn day_key(at: At) -> String {
    at.to_string()[..10].to_owned()
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Thread {
    day_key: String,
    text: String,
    source: String,
    post_id: String,
    href: String,
    answer_count: i32,
}

/// The built-in question of a day, by how many days it is since 1970.
fn builtin(ctx: &Ctx, day: &str) -> Result<String, Fail> {
    let days = At::parse(day).filter(|at| day_key(*at) == day).map_or(0, |at| at.0.div_euclid(DAY));
    let prompts = &ctx.build.qotd_prompts;
    let at = days.rem_euclid(prompts.len().max(1) as i64) as usize;
    prompts.get(at).cloned().ok_or_else(|| Fail::broke("no built-in questions"))
}

/// The question written for a day, and whether it is the built-in one.
async fn prompt(ctx: &Ctx, day: &str) -> Result<(String, &'static str), Fail> {
    let sql = r#"select text from qotd_prompt where "dayKey" = $1"#;
    if let Some(row) = ctx.db.one("qotdPrompt.ofDay", sql, &[&day]).await? {
        return Ok((row.try_get(0)?, "curated"));
    }
    // Today takes the oldest of the queue, which is a write.
    if day == day_key(At::now()) {
        let sql = r#"select id from qotd_prompt where "dayKey" is null limit 1"#;
        if ctx.db.one("qotdPrompt.queued", sql, &[]).await?.is_some() {
            return Err(Fail::Node);
        }
    }
    Ok((builtin(ctx, day)?, "builtin"))
}

/// A day's post. One that is not made yet is Node's to make.
async fn made(ctx: &Ctx, day: &str) -> Result<Thread, Fail> {
    let (text, source) = prompt(ctx, day).await?;
    let sql = r#"select t."postId", p."commentCount", u.handle from qotd_thread t
        join rmheet p on p.id = t."postId" join "user" u on u.id = p."userId" where t."dayKey" = $1"#;
    let Some(row) = ctx.db.one("qotdThread.ofDay", sql, &[&day]).await? else { return Err(Fail::Node) };
    let post_id: String = row.try_get(0)?;
    let handle: Option<String> = row.try_get(2)?;
    let author = handle.filter(|handle| !handle.is_empty()).unwrap_or_else(|| "rmh-qotd".to_owned());
    Ok(Thread {
        day_key: day.to_owned(),
        href: format!("/u/{author}/post/{post_id}"),
        post_id,
        answer_count: row.try_get(1)?,
        text,
        source: source.to_owned(),
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Today<'a> {
    #[serde(flatten)]
    thread: &'a Thread,
    my_answers: i64,
}

async fn today(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let day = day_key(At::now());
    // A key of its own: what Node keeps is in its own process.
    let load = async || made(&ctx, &day).await;
    let thread = ctx.cache.get(&format!("qotd:today:rs:{day}"), Keep::ms(60_000).here(), load).await?;
    let my_answers = match ctx.member() {
        Some(member) => {
            let sql = r#"select count(*) from rmheet_comment
                where "rmheetId" = $1 and "userId" = $2 and "deletedAt" is null"#;
            let row = ctx.db.one("rmheetComment.myAnswers", sql, &[&thread.post_id, &member.id]).await?;
            row.map_or(Ok(0), |row| row.try_get(0))?
        }
        None => 0,
    };
    let today = Today { thread: &thread, my_answers };
    Ok(Reply::json(&today)?.header(header::CACHE_CONTROL, "private, no-store"))
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    day_key: String,
    text: String,
    source: String,
    answer_count: i64,
}

#[derive(Serialize)]
struct Days<'a> {
    days: &'a [Row],
}

async fn list(ctx: &Ctx) -> Result<Vec<Row>, Fail> {
    let now = At::now();
    let today = day_key(now);
    // Today's post is there before the window is read.
    made(ctx, &today).await?;
    let keys: Vec<String> = (0..ARCHIVE_DAYS).map(|ago| day_key(now.plus(-ago * DAY))).collect();
    let sql = r#"select k.day, q.text, p."commentCount",
            (select count(*) from qotd_answer a where a."dayKey" = k.day)
        from lateral unnest($1::text[]) with ordinality as k(day, place)
        left join qotd_prompt q on q."dayKey" = k.day
        left join qotd_thread t on t."dayKey" = k.day
        left join rmheet p on p.id = t."postId"
        order by k.place"#;
    let mut days = Vec::new();
    for row in &ctx.db.all("qotdPrompt.archive", sql, &[&keys]).await? {
        let day_key: String = row.try_get(0)?;
        let curated = row.try_get::<_, Option<String>>(1)?.filter(|text| !text.is_empty());
        let (text, source) = match curated {
            Some(text) => (text, "curated"),
            None => (builtin(ctx, &day_key)?, "builtin"),
        };
        let answers = row.try_get::<_, Option<i32>>(2)?.map(i64::from);
        let answer_count = match answers {
            Some(count) => count,
            None => row.try_get(3)?,
        };
        days.push(Row { day_key, text, source: source.to_owned(), answer_count });
    }
    Ok(days)
}

async fn archive(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let load = async || list(&ctx).await;
    let key = format!("qotd:archive:rs:{}", day_key(At::now()));
    let days = ctx.cache.get(&key, Keep::ms(60_000).here(), load).await?;
    let reply = Reply::json(&Days { days: days.as_slice() })?;
    Ok(reply.header(header::CACHE_CONTROL, "public, max-age=60, stale-while-revalidate=60"))
}

/// `?day=YYYY-MM-DD`, by its shape.
struct Day(Option<String>);

impl Input for Day {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let Some(day) = given.query.last("day") else { return Ok(Day(None)) };
        let shaped = day.len() == 10
            && day.bytes().enumerate().all(|(at, b)| if at == 4 || at == 7 { b == b'-' } else { b.is_ascii_digit() });
        if shaped { Ok(Day(Some(day.to_owned()))) } else { Err(Invalid::Query) }
    }
}

async fn thread(ctx: Ctx, Day(day): Day) -> Result<Reply, Fail> {
    let now = At::now();
    let today = day_key(now);
    let day = day.unwrap_or_else(|| today.clone());
    // Today, or a real day of the archive.
    let age = At::parse(&day)
        .filter(|at| day_key(*at) == day)
        .zip(At::parse(&today))
        .map(|(at, today)| (today.0 - at.0).div_euclid(DAY));
    if !age.is_some_and(|age| (0..ARCHIVE_DAYS).contains(&age)) {
        return Ok(Reply::error(404, "Not found"));
    }
    let reply = Reply::json(&made(&ctx, &day).await?)?;
    Ok(reply.header(header::CACHE_CONTROL, "public, max-age=30, stale-while-revalidate=30"))
}
