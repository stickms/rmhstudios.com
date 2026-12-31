//! What members sent the desk (`lib/feedback/inbox.server.ts`), read. Answering it notifies its writer, and stays
//! Node's.

use http::Method;
use serde::Serialize;

use crate::db::Sql;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::fuzzy::escape_like;
use crate::js::{self, At, Cut, Json};
use crate::limit::READ;
use crate::reply::Reply;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/admin/feedback", list).for_whom(Who::Admin).limit(READ),
        endpoint(Method::GET, "/api/admin/feedback/$id", one).for_whom(Who::Admin).limit(READ),
    ]
}

const STATUSES: &[&str] = &["new", "in_progress", "closed"];
const CATEGORIES: &[&str] = &["bug", "accessibility", "feature", "general", "other"];

/// `decodeCursor`: when the last row was written, in milliseconds, and its id.
fn cursor(text: &str) -> Option<(i64, &str)> {
    let (at, id) = text.split_once('_')?;
    let digits = (1..=15).contains(&at.len()) && at.bytes().all(|b| b.is_ascii_digit());
    let named = (1..=40).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b));
    (digits && named).then(|| at.parse().ok()).flatten().map(|at| (at, id))
}

struct Asked {
    status: Option<&'static str>,
    category: Option<&'static str>,
    q: Option<String>,
    after: Option<(i64, String)>,
    limit: usize,
}

impl Input for Asked {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let query = given.query;
        let after = match query.text("after", 0..=80)? {
            Some(text) => Some(cursor(text).map(|(at, id)| (at, id.to_owned())).ok_or(Invalid::Query)?),
            None => None,
        };
        Ok(Asked {
            status: query.one_of("status", STATUSES)?,
            category: query.one_of("category", CATEGORIES)?,
            q: query.trimmed("q", 1..=100)?.map(str::to_owned),
            after,
            limit: query.integer("limit", 1..=50)?.unwrap_or(25) as usize,
        })
    }
}

#[derive(Serialize)]
struct Writer {
    id: String,
    name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    handle: Option<Option<String>>,
}

/// `user.name || user.handle || 'Unknown'`.
fn name_of(name: Option<String>, handle: Option<&String>) -> String {
    name.filter(|name| !name.is_empty())
        .or_else(|| handle.filter(|handle| !handle.is_empty()).cloned())
        .unwrap_or_else(|| "Unknown".to_owned())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    id: String,
    category: String,
    first_line: Cut,
    status: String,
    outcome: Option<String>,
    created_at: At,
    user: Writer,
}

#[derive(Serialize)]
struct Counts {
    new: i64,
    in_progress: i64,
    closed: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    rows: Vec<Row>,
    next_cursor: Option<String>,
    counts: Option<Counts>,
}

/// `firstLine`: the first line that says anything, at most 120 units.
fn first_line(message: &str) -> Result<Cut, Fail> {
    let line = message.split('\n').map(|line| line.strip_suffix('\r').unwrap_or(line));
    let line = line.map(js::trim).find(|line| !line.is_empty()).unwrap_or("");
    Cut::dotted(line, 120, 119).map_err(Fail::broke)
}

/// The last moment that both servers write the same way: the end of the year 9999.
const LAST_MOMENT: i64 = 253_402_300_799_999;

async fn list(ctx: Ctx, asked: Asked) -> Result<Reply, Fail> {
    if asked.after.as_ref().is_some_and(|(at, _)| *at > LAST_MOMENT) {
        return Err(Fail::Node);
    }
    // A search looks through the newest 5000 only.
    let from = if asked.q.is_some() {
        r#"(select * from feedback order by "createdAt" desc, id desc limit 5000) f"#
    } else {
        "feedback f"
    };
    let mut sql = Sql::new(&format!(
        r#"select f.id, f.category, f.message, f.status, f.outcome, f."createdAt", u.id, u.name, u.handle
        from {from} join "user" u on u.id = f."userId" where true"#
    ));
    if let Some(q) = &asked.q {
        let q = sql.arg(format!("%{}%", escape_like(q)));
        sql.push(&format!(r#" and f.message ilike {q} escape '\'"#));
    }
    if let Some(status) = asked.status {
        let status = sql.arg(status);
        sql.push(&format!(" and f.status = {status}"));
    }
    if let Some(category) = asked.category {
        let category = sql.arg(category);
        sql.push(&format!(" and f.category = {category}"));
    }
    if let Some((at, id)) = &asked.after {
        let at = sql.arg(At(*at));
        let id = sql.arg(id.clone());
        sql.push(&format!(r#" and (f."createdAt", f.id) < ({at}, {id})"#));
    }
    sql.push(&format!(r#" order by f."createdAt" desc, f.id desc limit {}"#, asked.limit + 1));
    let found = sql.all(&ctx.db, "feedback.page").await?;
    let mut rows = Vec::new();
    for row in found.iter().take(asked.limit) {
        let handle: Option<String> = row.try_get(8)?;
        let message: String = row.try_get(2)?;
        rows.push(Row {
            id: row.try_get(0)?,
            category: row.try_get(1)?,
            first_line: first_line(&message)?,
            status: row.try_get(3)?,
            outcome: row.try_get(4)?,
            created_at: row.try_get(5)?,
            user: Writer { id: row.try_get(6)?, name: name_of(row.try_get(7)?, handle.as_ref()), handle: None },
        });
    }
    let last = rows.last().filter(|_| found.len() > asked.limit);
    let next_cursor = last.map(|row| format!("{}_{}", row.created_at.0, row.id));
    let mut counts = None;
    if asked.after.is_none() {
        let sql = "select count(*) filter (where status = 'new'), count(*) filter (where status = 'in_progress'),
            count(*) filter (where status = 'closed') from feedback";
        let row = ctx.db.one("feedback.counts", sql, &[]).await?.ok_or_else(|| Fail::broke("no counts"))?;
        counts = Some(Counts { new: row.try_get(0)?, in_progress: row.try_get(1)?, closed: row.try_get(2)? });
    }
    Reply::json(&Page { rows, next_cursor, counts })
}

/// `feedbackContextSchema` as it reads a stored context.
#[derive(Serialize, Default)]
struct Context {
    #[serde(skip_serializing_if = "Option::is_none")]
    path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    viewport: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    edition: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    locale: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    build: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    errors: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    r#where: Option<String>,
}

/// None for what the schema refuses. A context with error messages is Node's: it scrubs them again as it reads them.
fn context(stored: &Json) -> Result<Option<Context>, Fail> {
    let Some(fields) = stored.as_object() else { return Ok(None) };
    let mut context = Context::default();
    let mut errors = false;
    for (name, value) in fields {
        let text = |least: usize, most: usize| {
            value.as_str().filter(|text| (least..=most).contains(&js::len(text))).map(str::to_owned)
        };
        let fine = match name.as_str() {
            "path" => {
                context.path = text(1, 200)
                    .filter(|path| path.starts_with('/'))
                    .map(|path| path.split(['?', '#']).next().unwrap_or("").to_owned());
                context.path.is_some()
            }
            "viewport" => {
                let side = |side: &str| (2..=5).contains(&side.len()) && side.bytes().all(|b| b.is_ascii_digit());
                context.viewport = text(0, 16)
                    .filter(|text| text.split_once('x').is_some_and(|(wide, high)| side(wide) && side(high)));
                context.viewport.is_some()
            }
            "edition" => {
                context.edition = text(1, 40);
                context.edition.is_some()
            }
            "locale" => {
                context.locale = text(1, 16);
                context.locale.is_some()
            }
            "build" => {
                context.build = text(1, 40);
                context.build.is_some()
            }
            "where" => {
                context.r#where = text(0, 200);
                context.r#where.is_some()
            }
            "errors" => {
                let list = value.as_array().filter(|list| {
                    list.len() <= 3 && list.iter().all(|one| one.as_str().is_some_and(|one| js::len(one) <= 200))
                });
                errors = list.is_some_and(|list| !list.is_empty());
                context.errors = list.map(|_| Vec::new());
                list.is_some()
            }
            _ => true,
        };
        if !fine {
            return Ok(None);
        }
    }
    if errors { Err(Fail::Node) } else { Ok(Some(context)) }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Detail {
    id: String,
    category: String,
    message: String,
    assistive_tech: Option<String>,
    context: Option<Context>,
    status: String,
    outcome: Option<String>,
    admin_note: Option<String>,
    reply: Option<String>,
    replied_at: Option<At>,
    reply_notified_at: Option<At>,
    created_at: At,
    user: Writer,
}

#[derive(Serialize)]
struct One {
    feedback: Detail,
}

async fn one(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let gone = || Ok(Reply::error(404, "Feedback not found."));
    let id = ctx.param("id");
    if !(1..=40).contains(&id.len()) || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b)) {
        return gone();
    }
    let sql = r#"select f.category, f.message, f."assistiveTech", f.context::text, f.status, f.outcome, f."adminNote",
        f.reply, f."repliedAt", f."replyNotifiedAt", f."createdAt", u.id, u.name, u.handle
        from feedback f join "user" u on u.id = f."userId" where f.id = $1"#;
    let Some(row) = ctx.db.one("feedback.byId", sql, &[&id]).await? else { return gone() };
    let stored: Option<String> = row.try_get(3)?;
    let stored = stored.and_then(|stored| Json::parse(stored.as_bytes()));
    let handle: Option<String> = row.try_get(13)?;
    let feedback = Detail {
        id: id.to_owned(),
        category: row.try_get(0)?,
        message: row.try_get(1)?,
        assistive_tech: row.try_get(2)?,
        context: stored.as_ref().map(context).transpose()?.flatten(),
        status: row.try_get(4)?,
        outcome: row.try_get(5)?,
        admin_note: row.try_get(6)?,
        reply: row.try_get(7)?,
        replied_at: row.try_get(8)?,
        reply_notified_at: row.try_get(9)?,
        created_at: row.try_get(10)?,
        user: Writer { id: row.try_get(11)?, name: name_of(row.try_get(12)?, handle.as_ref()), handle: Some(handle) },
    };
    Reply::json(&One { feedback })
}
