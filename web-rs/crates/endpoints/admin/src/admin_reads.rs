//! Three of the desk's reads: the reports (`admin.reports.server.ts`), the question of the day's queue
//! (`lib/posts-plus/qotd.server.ts`) and the markets (`admin.predictions.server.ts`). Deciding on them stays Node's.

use std::collections::HashMap;
use std::sync::Arc;

use http::{Method, header};
use serde::ser::SerializeMap;
use serde::{Serialize, Serializer};

use crate::db::Sql;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Query, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At};
use crate::limit::READ;
use crate::people::{self, Person};
use crate::reply::Reply;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/admin/reports", reports).for_whom(Who::Admin),
        endpoint(Method::GET, "/api/admin/qotd", questions).for_whom(Who::Admin).limit(READ),
        endpoint(Method::GET, "/api/admin/predictions", markets).for_whom(Who::Admin),
    ]
}

/// `z.string().optional()`, three times: any text passes, and several of one name are the last one's to check.
struct Asked(Query);

impl Input for Asked {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Asked(given.query.clone()))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Report {
    id: String,
    reason: String,
    details: Option<String>,
    entity_type: String,
    entity_id: String,
    status: String,
    withdrawn: bool,
    created_at: At,
    reporter: Arc<Person>,
    target_user: Option<Arc<Person>>,
    target_note_count: i64,
}

/// A `Record` in the order its rows came.
struct Counts(Vec<(String, i64)>);

impl Serialize for Counts {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for (name, count) in &self.0 {
            map.serialize_entry(name, count)?;
        }
        map.end()
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Reports {
    items: Vec<Report>,
    next_cursor: Option<String>,
    counts: Counts,
}

async fn reports(ctx: Ctx, Asked(query): Asked) -> Result<Reply, Fail> {
    let status = query
        .first("status")
        .filter(|status| ["PENDING", "REVIEWING", "RESOLVED", "DISMISSED"].contains(status))
        .unwrap_or("PENDING");
    let cursor = query.first("cursor").filter(|cursor| !cursor.is_empty());
    let limit = js::page_size(query.first("limit"), 25, 50);
    let mut sql = Sql::new(
        r#"select r.id, r.reason::text, r.details, r."entityType", r."entityId", r.status::text,
            r."withdrawnAt" is not null, r."createdAt", r."reporterId", r."targetUserId"
            from content_report r where "#,
    );
    let wanted = sql.arg(status.to_owned());
    sql.push(&format!("r.status::text = {wanted}"));
    if let Some(cursor) = cursor {
        let cursor = sql.arg(cursor.to_owned());
        let at = format!(r#"(select c."createdAt" from content_report c where c.id = {cursor})"#);
        sql.push(&format!(r#" and (r."createdAt" < {at} or r."createdAt" = {at} and r.id >= {cursor})"#));
    }
    let skip = i32::from(cursor.is_some());
    sql.push(&format!(r#" order by r."createdAt" desc, r.id limit {} offset {skip}"#, limit + 1));
    let mut rows = sql.all(&ctx.db, "contentReport.page").await?;
    let has_more = rows.len() as i64 > limit;
    rows.truncate(usize::try_from(limit).unwrap_or(0));
    let mut targets = Vec::new();
    let mut people = Vec::new();
    for row in &rows {
        // What a moderator may read of a private message is Node's to say.
        if row.try_get::<_, String>(3)? == "dm" {
            return Err(Fail::Node);
        }
        people.push(row.try_get::<_, String>(8)?);
        if let Some(target) = row.try_get::<_, Option<String>>(9)? {
            targets.push(target);
        }
    }
    people.extend(targets.iter().cloned());
    people.sort_unstable();
    people.dedup();
    let people = people::fresh(&ctx, &people).await?;
    let mut notes: HashMap<String, i64> = HashMap::new();
    if !targets.is_empty() {
        let sql = r#"select "subjectId", count(*) from moderator_note where "subjectId" = any($1)
            and "deletedAt" is null group by "subjectId""#;
        for row in ctx.db.all("moderatorNote.counts", sql, &[&targets]).await? {
            notes.insert(row.try_get(0)?, row.try_get(1)?);
        }
    }
    let mut items = Vec::new();
    for row in &rows {
        let reporter: String = row.try_get(8)?;
        let target: Option<String> = row.try_get(9)?;
        items.push(Report {
            id: row.try_get(0)?,
            reason: row.try_get(1)?,
            details: row.try_get(2)?,
            entity_type: row.try_get(3)?,
            entity_id: row.try_get(4)?,
            status: row.try_get(5)?,
            withdrawn: row.try_get(6)?,
            created_at: row.try_get(7)?,
            reporter: people.get(&reporter).cloned().ok_or_else(|| Fail::broke("a reporter is not there"))?,
            target_user: target.as_ref().and_then(|target| people.get(target).cloned()),
            target_note_count: target.as_ref().and_then(|target| notes.get(target)).copied().unwrap_or(0),
        });
    }
    let sql = "select status::text, count(*) from content_report group by status";
    let mut counts = Vec::new();
    for row in ctx.db.all("contentReport.counts", sql, &[]).await? {
        counts.push((row.try_get(0)?, row.try_get(1)?));
    }
    let next_cursor = items.last().filter(|_| has_more).map(|last| last.id.clone());
    Reply::json(&Reports { items, next_cursor, counts: Counts(counts) })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Question {
    id: String,
    text: String,
    day_key: Option<String>,
    created_at: At,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Today {
    day_key: String,
    text: String,
    source: &'static str,
}

#[derive(Serialize)]
struct Questions {
    queue: Vec<Question>,
    recent: Vec<Question>,
    today: Today,
}

async fn prompts(ctx: &Ctx, rest: &str, day: Option<&str>) -> Result<Vec<Question>, Fail> {
    let sql = format!(r#"select id, text, "dayKey", "createdAt" from qotd_prompt where {rest}"#);
    let rows = match day {
        Some(day) => ctx.db.all("qotdPrompt.list", &sql, &[&day]).await?,
        None => ctx.db.all("qotdPrompt.list", &sql, &[]).await?,
    };
    rows.iter()
        .map(|row| {
            Ok(Question {
                id: row.try_get(0)?,
                text: row.try_get(1)?,
                day_key: row.try_get(2)?,
                created_at: row.try_get(3)?,
            })
        })
        .collect()
}

/// `getPromptForDay(today)`: today's, or else the oldest queued one claimed for today. The prompts that come with the
/// site are Node's, so a day without either goes there.
async fn today_of(ctx: &Ctx, day: &str) -> Result<Today, Fail> {
    let curated = |text| Today { day_key: day.to_owned(), text, source: "curated" };
    let by_day = r#"select text from qotd_prompt where "dayKey" = $1"#;
    if let Some(row) = ctx.db.one("qotdPrompt.byDay", by_day, &[&day]).await? {
        return Ok(curated(row.try_get(0)?));
    }
    for _ in 0..3 {
        let next = r#"select id, text from qotd_prompt where "dayKey" is null order by "createdAt", id limit 1"#;
        let Some(next) = ctx.db.one("qotdPrompt.next", next, &[]).await? else { break };
        let id: String = next.try_get(0)?;
        let claim = r#"update qotd_prompt set "dayKey" = $2 where id = $1 and "dayKey" is null returning id"#;
        match ctx.db.all("qotdPrompt.claim", claim, &[&id, &day]).await {
            Ok(rows) if rows.len() == 1 => return Ok(curated(next.try_get(1)?)),
            Ok(_) => {}
            // Somebody else stamped another prompt for this day first.
            Err(fail) if fail.is_unique_violation() => {
                if let Some(row) = ctx.db.one("qotdPrompt.byDay", by_day, &[&day]).await? {
                    return Ok(curated(row.try_get(0)?));
                }
            }
            Err(fail) => return Err(fail),
        }
    }
    Err(Fail::Node)
}

async fn questions(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let day: String = At::now().to_string().chars().take(10).collect();
    let today = today_of(&ctx, &day).await?;
    let queued = prompts(&ctx, r#""dayKey" is null order by "createdAt", id limit 100"#, None).await?;
    let mut queue = prompts(&ctx, r#""dayKey" > $1 order by "dayKey", id limit 100"#, Some(&day)).await?;
    let recent = prompts(&ctx, r#""dayKey" <= $1 order by "dayKey" desc, id limit 14"#, Some(&day)).await?;
    queue.extend(queued);
    let reply = Reply::json(&Questions { queue, recent, today })?;
    Ok(reply.header(header::CACHE_CONTROL, "private, no-store"))
}

#[derive(Serialize)]
struct Creator {
    id: String,
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Market {
    id: String,
    title: String,
    description: Option<String>,
    status: String,
    is_ai_generated: bool,
    is_auto: bool,
    subject_url: Option<String>,
    yes_percent: f64,
    q_yes: f64,
    q_no: f64,
    b: f64,
    volume: i32,
    closes_at: Option<At>,
    resolved_at: Option<At>,
    created_at: At,
    creator: Option<Creator>,
    position: Option<()>,
}

#[derive(Serialize)]
struct Markets {
    pending: Vec<Market>,
    open: Vec<Market>,
}

/// `priceYes`, as a whole percent from 1 to 99.
fn percent(yes: f64, no: f64, b: f64) -> f64 {
    let most = (yes / b).max(no / b);
    let (for_yes, for_no) = ((yes / b - most).exp(), (no / b - most).exp());
    (for_yes / (for_yes + for_no) * 100.0 + 0.5).floor().clamp(1.0, 99.0)
}

async fn markets(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    // By the enum's own order, as `status asc` sorts it.
    let sql = r#"select p.id, p.title, p.description, p.status::text, p."isAiGenerated", p."resolverKey" is not null,
        p."subjectUrl", p."qYes", p."qNo", p.b, p.volume, p."closesAt", p."resolvedAt", p."createdAt",
        u.id, u.name, u.handle, u.image
        from prediction p left join "user" u on u.id = p."creatorId" where p.status in ('PENDING', 'OPEN')
        order by p.status, p."createdAt" desc, p.id limit 200"#;
    let (mut pending, mut open) = (Vec::new(), Vec::new());
    for row in ctx.db.all("prediction.queue", sql, &[]).await? {
        let status: String = row.try_get(3)?;
        let (yes, no, b): (f64, f64, f64) = (row.try_get(7)?, row.try_get(8)?, row.try_get(9)?);
        let creator: Option<String> = row.try_get(14)?;
        let market = Market {
            id: row.try_get(0)?,
            title: row.try_get(1)?,
            description: row.try_get(2)?,
            is_ai_generated: row.try_get(4)?,
            is_auto: row.try_get(5)?,
            subject_url: row.try_get(6)?,
            yes_percent: percent(yes, no, b),
            q_yes: yes,
            q_no: no,
            b,
            volume: row.try_get(10)?,
            closes_at: row.try_get(11)?,
            resolved_at: row.try_get(12)?,
            created_at: row.try_get(13)?,
            creator: match creator {
                Some(id) => {
                    Some(Creator { id, name: row.try_get(15)?, handle: row.try_get(16)?, image: row.try_get(17)? })
                }
                None => None,
            },
            position: None,
            status,
        };
        if market.status == "PENDING" { &mut pending } else { &mut open }.push(market);
    }
    Reply::json(&Markets { pending, open })
}
