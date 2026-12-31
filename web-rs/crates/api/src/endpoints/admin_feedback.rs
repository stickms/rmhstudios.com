//! What members sent the desk (`lib/feedback/inbox.server.ts`), read, and one audited edit of it. A new reply is told
//! to its writer once.

use http::Method;
use serde::Serialize;

use super::admin::record_action;
use crate::db::Sql;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::fuzzy::escape_like;
use crate::js::{self, At, Cut, Json};
use crate::limit::{READ, WRITE};
use crate::notify::{self, Notice, Preview, Type};
use crate::reply::Reply;
use crate::valid::{object, one_of, text, trimmed};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/admin/feedback", list).for_whom(Who::Admin).limit(READ),
        endpoint(Method::GET, "/api/admin/feedback/$id", one).for_whom(Who::Admin).limit(READ),
        endpoint(Method::PATCH, "/api/admin/feedback/$id", update).for_whom(Who::Admin).limit(WRITE),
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

/// A run of an address: what is no space and none of `<>"'`.
fn in_address(c: char) -> bool {
    !js::is_space(c) && !matches!(c, '<' | '>' | '"' | '\'')
}

/// `[^\s@<>"']+@[^\s@<>"']+\.[^\s@<>"']+`, each match by `[email]`.
fn scrub_addresses(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while !rest.is_empty() {
        let end = rest.find(|c| !in_address(c)).unwrap_or(rest.len());
        let (run, after) = rest.split_at(end);
        let parts: Vec<&str> = run.split('@').collect();
        let mut at = 0;
        while at < parts.len() {
            if at > 0 {
                out.push('@');
            }
            let domain = parts.get(at + 1).copied().unwrap_or("");
            let dotted = domain.bytes().enumerate().any(|(i, b)| b == b'.' && i > 0 && i + 1 < domain.len());
            if !parts[at].is_empty() && dotted {
                out.push_str("[email]");
                at += 2;
            } else {
                out.push_str(parts[at]);
                at += 1;
            }
        }
        let mut after = after.chars();
        out.extend(after.next());
        rest = after.as_str();
    }
    out
}

/// The query and fragment of every `scheme://` address go.
fn scrub_queries(text: &str) -> String {
    let stops = |c: char| js::is_space(c) || matches!(c, '"' | '\'');
    let mut out = String::new();
    let mut rest = text;
    while let Some(found) = rest.find("://") {
        let scheme = rest[..found]
            .bytes()
            .rev()
            .take_while(|b| b.is_ascii_alphanumeric() || b"+.-".contains(b))
            .any(|b| b.is_ascii_alphabetic());
        let mut end = found + 3;
        if scheme {
            end += rest[end..].find(|c| stops(c) || c == '?' || c == '#').unwrap_or(rest.len() - end);
        }
        out.push_str(&rest[..end]);
        rest = &rest[end..];
        if scheme && rest.starts_with(['?', '#']) {
            rest = &rest[rest.find(stops).unwrap_or(rest.len())..];
        }
    }
    out.push_str(rest);
    out
}

/// `scrubErrorMessage`: addresses, the queries of URLs and long token-like runs.
fn scrub(message: &str) -> String {
    let text = scrub_queries(&scrub_addresses(message));
    let token = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
    let mut out = String::new();
    let mut rest = text.as_str();
    while !rest.is_empty() {
        let run = rest.find(|c| !token(c)).unwrap_or(rest.len());
        out.push_str(if run >= 24 { "[token]" } else { &rest[..run] });
        let mut after = rest[run..].chars();
        out.extend(after.next());
        rest = after.as_str();
    }
    out
}

/// None for what the schema refuses. Error messages are scrubbed again as they are read.
fn context(stored: &Json) -> Option<Context> {
    let fields = stored.as_object()?;
    let mut context = Context::default();
    for (name, value) in fields {
        let text = |least: usize, most: usize| {
            value.as_str().filter(|text| (least..=most).contains(&js::points(text))).map(str::to_owned)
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
                    list.len() <= 3 && list.iter().all(|one| one.as_str().is_some_and(|one| js::points(one) <= 200))
                });
                context.errors = list.map(|list| list.iter().filter_map(Json::as_str).map(scrub).collect());
                list.is_some()
            }
            _ => true,
        };
        if !fine {
            return None;
        }
    }
    Some(context)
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

fn gone() -> Result<Reply, Fail> {
    Ok(Reply::error(404, "Feedback not found."))
}

fn is_id(id: &str) -> bool {
    (1..=40).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
}

async fn one(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let id = ctx.param("id");
    if !is_id(id) {
        return gone();
    }
    match detail(&ctx, id).await? {
        Some(feedback) => Reply::json(&One { feedback }),
        None => gone(),
    }
}

async fn detail(ctx: &Ctx, id: &str) -> Result<Option<Detail>, Fail> {
    let sql = r#"select f.category, f.message, f."assistiveTech", f.context::text, f.status, f.outcome, f."adminNote",
        f.reply, f."repliedAt", f."replyNotifiedAt", f."createdAt", u.id, u.name, u.handle
        from feedback f join "user" u on u.id = f."userId" where f.id = $1"#;
    let Some(row) = ctx.db.one("feedback.byId", sql, &[&id]).await? else { return Ok(None) };
    let stored: Option<String> = row.try_get(3)?;
    let stored = stored.and_then(|stored| Json::parse(stored.as_bytes()));
    let handle: Option<String> = row.try_get(13)?;
    let feedback = Detail {
        id: id.to_owned(),
        category: row.try_get(0)?,
        message: row.try_get(1)?,
        assistive_tech: row.try_get(2)?,
        context: stored.as_ref().and_then(context),
        status: row.try_get(4)?,
        outcome: row.try_get(5)?,
        admin_note: row.try_get(6)?,
        reply: row.try_get(7)?,
        replied_at: row.try_get(8)?,
        reply_notified_at: row.try_get(9)?,
        created_at: row.try_get(10)?,
        user: Writer { id: row.try_get(11)?, name: name_of(row.try_get(12)?, handle.as_ref()), handle: Some(handle) },
    };
    Ok(Some(feedback))
}

const OUTCOMES: &[&str] = &["fixed", "wont_fix", "duplicate", "not_reproducible", "answered"];

struct Edit {
    status: Option<&'static str>,
    outcome: Option<&'static str>,
    admin_note: Option<String>,
    reply: Option<String>,
}

impl Input for Edit {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let edit = Edit {
            status: fields.maybe("status", one_of(STATUSES))?,
            outcome: fields.maybe("outcome", one_of(OUTCOMES))?,
            admin_note: fields.maybe("adminNote", text(0..=1000))?.map(str::to_owned),
            reply: fields.maybe("reply", trimmed(1..=1000))?.map(str::to_owned),
        };
        let nothing = edit.status.is_none() && edit.admin_note.is_none() && edit.reply.is_none();
        // A closed status carries an outcome and nothing else does.
        let mismatched = (edit.status == Some("closed")) != edit.outcome.is_some();
        if (nothing && edit.outcome.is_none()) || mismatched {
            return Err(Invalid::Body);
        }
        Ok(edit)
    }
}

#[derive(Serialize)]
struct Updated {
    feedback: Detail,
    notified: bool,
}

/// `updateFeedback`, and `notifyReply` behind it.
async fn update(ctx: Ctx, edit: Edit) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let id = ctx.param("id").to_owned();
    if !is_id(&id) {
        return gone();
    }
    let Some(before) = ctx.db.one("feedback.reply", "select reply from feedback where id = $1", &[&id]).await? else {
        return gone();
    };
    let replied: Option<String> = before.try_get(0)?;
    let changed = edit.reply.is_some() && edit.reply != replied;
    let now = At::now();
    let sql = r#"update feedback set "updatedAt" = $2, "handledById" = $3, status = coalesce($4, status),
        outcome = case when $4::text is null then outcome else $5 end,
        "adminNote" = case when $6 then $7 else "adminNote" end,
        reply = case when $8 then $9 else reply end, "repliedAt" = case when $8 then $2 else "repliedAt" end,
        "replyNotifiedAt" = case when $8 then null else "replyNotifiedAt" end where id = $1 returning id"#;
    let note = edit.admin_note.as_ref().filter(|note| !note.is_empty()).cloned();
    let args: [&dyn crate::db::Arg; 9] =
        [&id, &now, &me, &edit.status, &edit.outcome, &edit.admin_note.is_some(), &note, &changed, &edit.reply];
    let tx = ctx.db.begin().await?;
    if tx.all("feedback.update", sql, &args).await?.is_empty() {
        return Err(Fail::broke("the feedback is gone"));
    }
    if let Some(status) = edit.status {
        let detail = match edit.outcome {
            Some(outcome) => format!("closed: {outcome}"),
            None => status.to_owned(),
        };
        record_action(&tx, &me, "feedback.status", "feedback", &id, Some(&detail)).await?;
    }
    // The note's text stays out of the audit log: it is internal and the row already holds it.
    if edit.admin_note.is_some() {
        record_action(&tx, &me, "feedback.note", "feedback", &id, None).await?;
    }
    if changed {
        record_action(&tx, &me, "feedback.reply", "feedback", &id, None).await?;
    }
    tx.commit().await?;

    let mut notified = false;
    if edit.reply.is_some() {
        let claim = r#"update feedback set "replyNotifiedAt" = $2 where id = $1 and "replyNotifiedAt" is null
            and reply is not null returning "userId""#;
        if let Some(row) = ctx.db.one("feedback.claimReply", claim, &[&id, &At::now()]).await? {
            let writer: String = row.try_get(0)?;
            let notice = Notice {
                entity: Some(("feedback_reply", &id)),
                preview: Preview::key("feedback-replied", Vec::new()),
                link: Some("/settings/feedback"),
                ..Notice::new(&writer, Type::System)
            };
            notify::create(&ctx.app, &notice).await;
            notified = true;
        }
    }
    match detail(&ctx, &id).await? {
        Some(feedback) => Reply::json(&Updated { feedback, notified }),
        None => gone(),
    }
}

#[cfg(test)]
mod tests {
    use super::scrub;

    #[test]
    fn a_message_loses_addresses_queries_and_tokens() {
        assert_eq!(scrub("from a.b@c.de, at x@y"), "from [email] at x@y");
        assert_eq!(scrub("GET https://h.io/p?q=1#f 'failed'"), "GET https://h.io/p 'failed'");
        assert_eq!(scrub("key abcdefghijklmnopqrstuvwx end"), "key [token] end");
    }
}
