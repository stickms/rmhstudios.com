//! Moderator notes (`lib/moderation/notes.server.ts`): what admins write about a member. No member-facing endpoint
//! reads this table. A note is never rewritten silently and never removed for good.

use std::sync::Arc;

use http::{Method, StatusCode};
use serde::Serialize;
use tokio_postgres::Row;

use super::admin::log_action;
use crate::db::Sql;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::At;
use crate::limit::WRITE;
use crate::people::{self, Person};
use crate::reply::Reply;
use crate::valid::{boolean, object, text, trimmed};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/admin/users/$id/notes", list).for_whom(Who::Admin).not_micro(),
        endpoint(Method::POST, "/api/admin/users/$id/notes", create).for_whom(Who::Admin).limit(WRITE.by_member()),
        endpoint(Method::PATCH, "/api/admin/users/$id/notes/$noteId", update)
            .for_whom(Who::Admin)
            .limit(WRITE.by_member()),
        endpoint(Method::DELETE, "/api/admin/users/$id/notes/$noteId", delete)
            .for_whom(Who::Admin)
            .limit(WRITE.by_member()),
    ]
}

const PAGE: usize = 50;
/// How long its author may edit a note.
const WINDOW: i64 = 24 * 60 * 60 * 1000;

/// A note as the table has it.
struct Stored {
    id: String,
    author: Option<String>,
    body: String,
    edited_from: Vec<String>,
    report: Option<String>,
    strike: Option<String>,
    pinned: bool,
    deleted_at: Option<At>,
    deleted_by: Option<String>,
    created_at: At,
    updated_at: At,
}

const COLUMNS: &str = r#"n.id, n."authorId", n.body, coalesce(n."editedFrom", '{}'), n."reportId", n."strikeId",
    n.pinned, n."deletedAt", n."deletedById", n."createdAt", n."updatedAt""#;

fn stored(row: &Row) -> Result<Stored, Fail> {
    Ok(Stored {
        id: row.try_get(0)?,
        author: row.try_get(1)?,
        body: row.try_get(2)?,
        edited_from: row.try_get(3)?,
        report: row.try_get(4)?,
        strike: row.try_get(5)?,
        pinned: row.try_get(6)?,
        deleted_at: row.try_get(7)?,
        deleted_by: row.try_get(8)?,
        created_at: row.try_get(9)?,
        updated_at: row.try_get(10)?,
    })
}

#[derive(Clone, Serialize)]
struct Report {
    id: String,
    reason: String,
    status: String,
}

#[derive(Clone, Serialize)]
struct Strike {
    id: String,
    reason: String,
}

#[derive(Serialize)]
struct Deleted {
    at: At,
    by: Option<Arc<Person>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Note {
    id: String,
    body: Option<String>,
    edited_from: Vec<String>,
    pinned: bool,
    created_at: At,
    updated_at: At,
    author: Option<Arc<Person>>,
    editable_until: Option<At>,
    report: Option<Report>,
    strike: Option<Strike>,
    deleted: Option<Deleted>,
}

/// `rowsFor`: the notes with who wrote and deleted them, and what they link to.
async fn shown(ctx: &Ctx, notes: Vec<Stored>) -> Result<Vec<Note>, Fail> {
    let mut members = Vec::new();
    let (mut reports, mut strikes) = (Vec::new(), Vec::new());
    for note in &notes {
        members.extend(note.author.clone());
        members.extend(note.deleted_by.clone());
        reports.extend(note.report.clone());
        strikes.extend(note.strike.clone());
    }
    let people = people::fresh(ctx, &members).await?;
    let sql = "select id, reason::text, status::text from content_report where id = any($1)";
    let mut known_reports = Vec::new();
    for row in ctx.db.all("contentReport.named", sql, &[&reports]).await? {
        known_reports.push(Report { id: row.try_get(0)?, reason: row.try_get(1)?, status: row.try_get(2)? });
    }
    let sql = "select id, reason::text from user_strike where id = any($1)";
    let mut known_strikes = Vec::new();
    for row in ctx.db.all("userStrike.named", sql, &[&strikes]).await? {
        known_strikes.push(Strike { id: row.try_get(0)?, reason: row.try_get(1)? });
    }
    let now = At::now();
    Ok(notes
        .into_iter()
        .map(|note| {
            let deleted = note
                .deleted_at
                .map(|at| Deleted { at, by: note.deleted_by.as_ref().and_then(|id| people.get(id).cloned()) });
            let live = deleted.is_none();
            let until = note.created_at.plus(WINDOW);
            Note {
                body: live.then_some(note.body),
                edited_from: if live { note.edited_from } else { Vec::new() },
                pinned: note.pinned,
                created_at: note.created_at,
                updated_at: note.updated_at,
                author: note.author.as_ref().and_then(|id| people.get(id).cloned()),
                editable_until: Some(until).filter(|until| live && *until > now),
                report: note.report.and_then(|id| known_reports.iter().find(|known| known.id == id).cloned()),
                strike: note.strike.and_then(|id| known_strikes.iter().find(|known| known.id == id).cloned()),
                deleted,
                id: note.id,
            }
        })
        .collect())
}

/// Whether there is such a member whose account was not erased (`liveSubject`).
async fn live_subject(ctx: &Ctx, subject: &str) -> Result<bool, Fail> {
    let sql = r#"select "banReason" from "user" where id = $1"#;
    let Some(row) = ctx.db.one("user.subject", sql, &[&subject]).await? else { return Ok(false) };
    let reason: Option<String> = row.try_get(0)?;
    Ok(reason.as_deref() != Some("account_deleted") && subject != "deleted-user")
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Choice {
    id: String,
    reason: String,
    status: String,
    created_at: At,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct StrikeChoice {
    id: String,
    reason: String,
    created_at: At,
}

#[derive(Serialize)]
struct Choices {
    reports: Vec<Choice>,
    strikes: Vec<StrikeChoice>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    notes: Vec<Note>,
    next_cursor: Option<String>,
    total: i64,
    pinned: i64,
    choices: Choices,
}

struct Asked {
    q: Option<String>,
    cursor: Option<String>,
}

impl Input for Asked {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Asked {
            q: given.query.trimmed("q", 0..=100)?.filter(|q| !q.is_empty()).map(str::to_owned),
            cursor: given.query.text("cursor", 1..=64)?.map(str::to_owned),
        })
    }
}

async fn choices(ctx: &Ctx, subject: &str) -> Result<Choices, Fail> {
    let sql = r#"select id, reason::text, status::text, "createdAt" from content_report where "targetUserId" = $1
        order by "createdAt" desc, id limit 25"#;
    let mut reports = Vec::new();
    for row in ctx.db.all("contentReport.of", sql, &[&subject]).await? {
        reports.push(Choice {
            id: row.try_get(0)?,
            reason: row.try_get(1)?,
            status: row.try_get(2)?,
            created_at: row.try_get(3)?,
        });
    }
    let sql = r#"select id, reason::text, "createdAt" from user_strike where "userId" = $1
        order by "createdAt" desc, id limit 25"#;
    let mut strikes = Vec::new();
    for row in ctx.db.all("userStrike.of", sql, &[&subject]).await? {
        strikes.push(StrikeChoice { id: row.try_get(0)?, reason: row.try_get(1)?, created_at: row.try_get(2)? });
    }
    Ok(Choices { reports, strikes })
}

async fn list(ctx: Ctx, asked: Asked) -> Result<Reply, Fail> {
    let subject = ctx.param("id");
    if !live_subject(&ctx, subject).await? {
        return Ok(Reply::error(404, "User not found"));
    }
    let mut sql = Sql::new(&format!(r#"select {COLUMNS} from moderator_note n where n."subjectId" = "#));
    let of = sql.arg(subject.to_owned());
    sql.push(&of);
    if let Some(q) = &asked.q {
        let q = sql.arg(format!("%{q}%"));
        sql.push(&format!(r#" and n."deletedAt" is null and n.body ilike {q}"#));
    }
    if let Some(cursor) = &asked.cursor {
        // The place of the cursor's row, whoever it is about.
        let cursor = sql.arg(cursor.clone());
        sql.push(&format!(
            r#" and (n.pinned, n."createdAt", n.id) <=
                (select c.pinned, c."createdAt", c.id from moderator_note c where c.id = {cursor})"#
        ));
    }
    let skip = i32::from(asked.cursor.is_some());
    sql.push(&format!(r#" order by n.pinned desc, n."createdAt" desc, n.id desc limit {} offset {skip}"#, PAGE + 1));
    let rows = sql.all(&ctx.db, "moderatorNote.page").await?;
    let more = rows.len() > PAGE;
    let notes = rows.iter().take(PAGE).map(stored).collect::<Result<Vec<_>, _>>()?;
    let next_cursor = notes.last().filter(|_| more).map(|note| note.id.clone());
    let sql = r#"select count(*), count(*) filter (where pinned) from moderator_note
        where "subjectId" = $1 and "deletedAt" is null"#;
    let counts = ctx.db.one("moderatorNote.counts", sql, &[&subject]).await?;
    let counts = counts.ok_or_else(|| Fail::broke("no counts"))?;
    let choices = choices(&ctx, subject).await?;
    Reply::json(&Page {
        notes: shown(&ctx, notes).await?,
        next_cursor,
        total: counts.try_get(0)?,
        pinned: counts.try_get(1)?,
        choices,
    })
}

/// `noteText`: trimmed, 1 to 2000.
struct NewNote {
    body: String,
    report: Option<String>,
    strike: Option<String>,
}

impl Input for NewNote {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        Ok(NewNote {
            body: fields.must("body", trimmed(1..=2000))?.to_owned(),
            report: fields.maybe("reportId", text(1..=64))?.map(str::to_owned),
            strike: fields.maybe("strikeId", text(1..=64))?.map(str::to_owned),
        })
    }
}

#[derive(Serialize)]
struct One {
    note: Note,
}

async fn found(ctx: &Ctx, subject: &str, note: &str) -> Result<Option<Stored>, Fail> {
    let sql = format!(r#"select {COLUMNS} from moderator_note n where n.id = $1 and n."subjectId" = $2"#);
    let row = ctx.db.one("moderatorNote.owned", &sql, &[&note, &subject]).await?;
    row.as_ref().map(stored).transpose()
}

async fn one(ctx: &Ctx, note: Stored) -> Result<One, Fail> {
    let note = shown(ctx, vec![note]).await?.pop().ok_or_else(|| Fail::broke("no note"))?;
    Ok(One { note })
}

async fn create(ctx: Ctx, new: NewNote) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let subject = ctx.param("id");
    if !live_subject(&ctx, subject).await? {
        return Ok(Reply::error(404, "User not found"));
    }
    if let Some(report) = &new.report {
        let sql = r#"select id from content_report where id = $1 and "targetUserId" = $2"#;
        if ctx.db.one("contentReport.about", sql, &[report, &subject]).await?.is_none() {
            return Ok(Reply::error(400, "That report is not about this member"));
        }
    }
    if let Some(strike) = &new.strike {
        let sql = r#"select id from user_strike where id = $1 and "userId" = $2"#;
        if ctx.db.one("userStrike.about", sql, &[strike, &subject]).await?.is_none() {
            return Ok(Reply::error(400, "That strike is not this member’s"));
        }
    }
    let id = id::cuid();
    let now = At::now();
    let sql = r#"insert into moderator_note (id, "subjectId", "authorId", body, "reportId", "strikeId", "updatedAt")
        values ($1, $2, $3, $4, $5, $6, $7)"#;
    ctx.db.all("moderatorNote.create", sql, &[&id, &subject, me, &new.body, &new.report, &new.strike, &now]).await?;
    log_action(&ctx, me, "user.note.create", "user", subject, Some(&format!("note {id}"))).await;
    let made = found(&ctx, subject, &id).await?.ok_or_else(|| Fail::broke("the new note is not there"))?;
    Ok(Reply::json(&one(&ctx, made).await?)?.status(StatusCode::CREATED))
}

struct Change {
    body: Option<String>,
    pinned: Option<bool>,
}

impl Input for Change {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let body = fields.maybe("body", trimmed(1..=2000))?.map(str::to_owned);
        let pinned = fields.maybe("pinned", boolean)?;
        if body.is_none() && pinned.is_none() {
            return Err(Invalid::Body);
        }
        Ok(Change { body, pinned })
    }
}

fn gone() -> Reply {
    Reply::error(404, "Note not found")
}

fn was_deleted() -> Reply {
    Reply::error(409, "This note was deleted")
}

async fn update(ctx: Ctx, change: Change) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let subject = ctx.param("id");
    let Some(note) = found(&ctx, subject, ctx.param("noteId")).await? else { return Ok(gone()) };
    if note.deleted_at.is_some() {
        return Ok(was_deleted());
    }
    let mut actions = Vec::new();
    let new_body = change.body.as_ref().filter(|body| **body != note.body);
    if new_body.is_some() {
        // `editRefusal`: only the author, for a day, twenty times.
        if note.author.as_deref() != Some(me) {
            return Ok(Reply::error(403, "Only the author can edit a note"));
        }
        if At::now().0 - note.created_at.0 > WINDOW {
            return Ok(Reply::error(409, "A note can be edited for 24 hours after it was written"));
        }
        if note.edited_from.len() >= 20 {
            return Ok(Reply::error(409, "This note has been edited too many times; write a new one"));
        }
        actions.push("user.note.edit");
    }
    let new_pin = change.pinned.filter(|pinned| *pinned != note.pinned);
    if let Some(pinned) = new_pin {
        if pinned {
            let sql = r#"select count(*) from moderator_note
                where "subjectId" = $1 and "deletedAt" is null and pinned"#;
            let row = ctx.db.one("moderatorNote.pinned", sql, &[&subject]).await?;
            if row.map(|row| row.try_get::<_, i64>(0)).transpose()?.unwrap_or(0) >= 3 {
                return Ok(Reply::error(409, "Three notes are already pinned; unpin one first"));
            }
        }
        actions.push(if pinned { "user.note.pin" } else { "user.note.unpin" });
    }
    if actions.is_empty() {
        return Reply::json(&one(&ctx, note).await?);
    }
    let sql = r#"update moderator_note set body = coalesce($2, body),
        "editedFrom" = case when $2::varchar is null then "editedFrom" else array_append("editedFrom", body::text) end,
        pinned = coalesce($3, pinned), "updatedAt" = $4 where id = $1"#;
    ctx.db.all("moderatorNote.update", sql, &[&note.id, &new_body.cloned(), &new_pin, &At::now()]).await?;
    for action in actions {
        log_action(&ctx, me, action, "user", subject, Some(&format!("note {}", note.id))).await;
    }
    let now = found(&ctx, subject, &note.id).await?.ok_or_else(|| Fail::broke("the note is not there"))?;
    Reply::json(&one(&ctx, now).await?)
}

#[derive(Serialize)]
struct Success {
    success: bool,
}

async fn delete(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let subject = ctx.param("id");
    let Some(note) = found(&ctx, subject, ctx.param("noteId")).await? else { return Ok(gone()) };
    if note.deleted_at.is_some() {
        return Ok(was_deleted());
    }
    let sql = r#"update moderator_note set "deletedAt" = $3, "deletedById" = $2, pinned = false, "updatedAt" = $3
        where id = $1"#;
    ctx.db.all("moderatorNote.delete", sql, &[&note.id, me, &At::now()]).await?;
    log_action(&ctx, me, "user.note.delete", "user", subject, Some(&format!("note {}", note.id))).await;
    Reply::json(&Success { success: true })
}
