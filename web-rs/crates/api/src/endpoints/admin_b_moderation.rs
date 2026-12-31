//! The moderation queue grouped by what was reported (`lib/moderation/triage.server.ts`), the bug bounty's triage
//! (`lib/security-reports.server.ts`) and the preview of a spam sweep (`lib/admin/sweeps.server.ts`).
//!
//! **Left with Node:** deciding reports (each of some thirty kinds has its own takedown, and a write cannot be handed on
//! once read), confirming and undoing a sweep (a job for the queue), and trying an erasure again (the erasure itself).

use std::collections::{HashMap, HashSet};

use http::Method;
use serde::Serialize;

use super::admin::log_action;
use crate::db::Sql;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Query, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At, Json as Any};
use crate::limit::{READ, WRITE};
use crate::people::{self, Person};
use crate::reply::Reply;
use crate::valid;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/admin/reports/groups", groups).for_whom(Who::Admin).limit(READ),
        endpoint(Method::GET, "/api/admin/security-reports", security_queue).for_whom(Who::Admin).limit(READ),
        endpoint(Method::POST, "/api/admin/security-reports", change_security_report).for_whom(Who::Admin).limit(WRITE),
        endpoint(Method::POST, "/api/admin/sweeps", preview_sweep).for_whom(Who::Admin).limit(WRITE),
    ]
}

/// `text.replace(/\s+/g, ' ').trim()`, cut with an ellipsis (`snippet`, `excerpt`).
fn snippet(text: &str, most: usize) -> String {
    let flat: Vec<&str> = text.split(js::is_space).filter(|word| !word.is_empty()).collect();
    let flat = flat.join(" ");
    if js::len(&flat) > most { format!("{}…", js::head(&flat, most - 1)) } else { flat }
}

// The grouped queue.

/// `REPORT_ENTITY_TYPES`.
const ENTITY_TYPES: [&str; 40] = [
    "rmhark",
    "comment",
    "user",
    "build",
    "dm",
    "song",
    "stamp",
    "webring",
    "ladder-interview",
    "music-score",
    "music-share",
    "music-song",
    "jam-feedback",
    "build-comment",
    "build-issue",
    "lights-out-board",
    "studio-share",
    "connections-grid",
    "study-deck",
    "persona",
    "home-listing",
    "tube-chat",
    "ride",
    "rmhbox-pack",
    "song-comment",
    "game-review",
    "game-guide",
    "game-thread",
    "game-thread-post",
    "achievement-tip",
    "impersonation",
    "tube-room",
    "tf2-hud",
    "tf2-loadout",
    "versecraft-seed",
    "deadlock-build",
    "prediction-comment",
    "guestbook-entry",
    "blog-comment",
    "bingo-set",
];

/// The kinds whose words Node gathers through a module of their own (`previewsFor`). A page that holds one is Node's.
const NODES_PREVIEWS: [&str; 26] = [
    "lights-out-board",
    "bingo-set",
    "connections-grid",
    "study-deck",
    "persona",
    "home-listing",
    "tube-chat",
    "ride",
    "rmhbox-pack",
    "dm",
    "song",
    "song-comment",
    "game-review",
    "game-guide",
    "game-thread",
    "game-thread-post",
    "achievement-tip",
    "impersonation",
    "tube-room",
    "tf2-hud",
    "tf2-loadout",
    "versecraft-seed",
    "deadlock-build",
    "prediction-comment",
    "guestbook-entry",
    "blog-comment",
];

const STATUSES: [&str; 4] = ["PENDING", "REVIEWING", "RESOLVED", "DISMISSED"];
const SORTS: [&str; 3] = ["most", "oldest", "newest"];
const REASONS: [&str; 9] =
    ["SPAM", "HARASSMENT", "HATE", "VIOLENCE", "SEXUAL", "SELF_HARM", "MISINFORMATION", "ILLEGAL", "OTHER"];
const PAGE: usize = 25;
const MOST_COUNTED: i64 = 5000;
const MOST_SHOWN: i64 = 50;
const RECORD_WINDOW: i64 = 180 * js::DAY;
const MIN_DECIDED: i64 = 5;

/// `triageQuery` and `parseTriageFilters`.
struct Filters {
    status: &'static str,
    reasons: Vec<String>,
    kind: Option<String>,
    min: i64,
    sort: &'static str,
    offset: i64,
}

impl Input for Filters {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let query: &Query = given.query;
        let status = query.one_of("status", &STATUSES)?.unwrap_or("PENDING");
        let reasons = query.text("reasons", 0..=200)?.unwrap_or_default();
        let asked: HashSet<&str> = reasons.split(',').map(js::trim).collect();
        let reasons = REASONS.iter().filter(|reason| asked.contains(*reason)).map(|r| (*r).to_owned()).collect();
        let kind = query.last("entityType");
        if kind.is_some_and(|kind| !ENTITY_TYPES.contains(&kind)) {
            return Err(Invalid::Query);
        }
        let digits = |name: &str, most: usize| match query.last(name) {
            None => Ok(None),
            Some(text) if (1..=most).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_digit()) => {
                text.parse::<i64>().map(Some).map_err(|_| Invalid::Query)
            }
            Some(_) => Err(Invalid::Query),
        };
        Ok(Filters {
            status,
            reasons,
            kind: kind.map(str::to_owned),
            min: digits("min", 4)?.unwrap_or(1).max(1),
            sort: query.one_of("sort", &SORTS)?.unwrap_or("most"),
            offset: digits("cursor", 6)?.unwrap_or(0),
        })
    }
}

impl Filters {
    fn narrow(&self, sql: &mut Sql) {
        let status = sql.arg(self.status.to_owned());
        sql.push(&format!(r#" where status = {status}::text::"ReportStatus""#));
        if let Some(kind) = &self.kind {
            let kind = sql.arg(kind.clone());
            sql.push(&format!(r#" and "entityType" = {kind}"#));
        }
        if !self.reasons.is_empty() {
            let reasons = sql.arg(self.reasons.clone());
            sql.push(&format!(" and reason::text = any({reasons})"));
        }
    }

    fn group(&self, sql: &mut Sql) {
        self.narrow(sql);
        sql.push(r#" group by "entityType", "entityId""#);
        if self.min > 1 {
            let min = sql.arg(self.min);
            sql.push(&format!(" having count(id) >= {min}"));
        }
    }
}

#[derive(Serialize)]
struct Reason {
    reason: String,
    count: i64,
}

#[derive(Serialize)]
struct Tally {
    upheld: i64,
    decided: i64,
}

#[derive(Serialize)]
struct Reliability {
    reliable: i64,
    known: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Filed {
    id: String,
    reason: String,
    details: Option<String>,
    status: String,
    withdrawn: bool,
    created_at: At,
    reporter: Person,
    reporter_record: Option<Tally>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Group {
    entity_type: String,
    entity_id: String,
    count: i64,
    reasons: Vec<Reason>,
    first_at: At,
    last_at: At,
    preview: Option<String>,
    target_user: Option<Person>,
    target_note_count: i64,
    reliability: Reliability,
    reports: Vec<Filed>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Queue {
    total_groups: i64,
    next_cursor: Option<String>,
    counts: Any,
    groups: Vec<Group>,
}

type Target = (String, String);

/// The words of each reported thing that has any to show.
async fn previews(ctx: &Ctx, targets: &[Target]) -> Result<HashMap<Target, String>, Fail> {
    let of = |kind: &str| -> Vec<String> {
        targets.iter().filter(|(known, _)| known == kind).map(|(_, id)| id.clone()).collect()
    };
    let mut found = HashMap::new();
    // Each with what stands before the words: nothing, or the build's title.
    for (kind, name, sql) in [
        ("rmhark", "rmhark.reported", r#"select id, content from rmheet where id = any($1)"#),
        ("comment", "comment.reported", r#"select id, content from rmheet_comment where id = any($1)"#),
        ("jam-feedback", "jamFeedback.reported", r#"select id, body from game_jam_feedback where id = any($1)"#),
        (
            "build-comment",
            "buildComment.reported",
            r#"select c.id, b.title || ': ' || c.content from build_comment c
                join user_build b on b.id = c."buildId" where c.id = any($1)"#,
        ),
        (
            "build-issue",
            "buildIssue.reported",
            r#"select i.id, b.title || ': ' || i.title || '. ' || i.body from build_issue i
                join user_build b on b.id = i."buildId" where i.id = any($1)"#,
        ),
        (
            "studio-share",
            "studioShare.reported",
            r#"select token, name from studio_project_share where token = any($1)"#,
        ),
    ] {
        let ids = of(kind);
        if ids.is_empty() {
            continue;
        }
        for row in ctx.db.all(name, sql, &[&ids]).await? {
            let words: Option<String> = row.try_get(1)?;
            found.insert((kind.to_owned(), row.try_get(0)?), snippet(words.as_deref().unwrap_or_default(), 160));
        }
    }
    Ok(found)
}

async fn groups(ctx: Ctx, filters: Filters) -> Result<Reply, Fail> {
    let mut sql = Sql::new(r#"select count(*) from (select 1 from content_report"#);
    filters.group(&mut sql);
    let most = sql.arg(MOST_COUNTED);
    sql.push(&format!(" limit {most}) counted"));
    let total = sql.one(&ctx.db, "contentReport.countGroups").await?;
    let total_groups: i64 = total.ok_or_else(|| Fail::broke("no count"))?.try_get(0)?;

    let mut sql = Sql::new(
        r#"select "entityType", "entityId", count(id), min("createdAt"), max("createdAt") from content_report"#,
    );
    filters.group(&mut sql);
    let order = match filters.sort {
        "oldest" => r#"min("createdAt") asc"#,
        "newest" => r#"max("createdAt") desc"#,
        _ => r#"count(id) desc, max("createdAt") desc"#,
    };
    let (limit, offset) = (sql.arg(PAGE as i64 + 1), sql.arg(filters.offset));
    sql.push(&format!(r#" order by {order}, "entityType", "entityId" limit {limit} offset {offset}"#));
    let mut page = sql.all(&ctx.db, "contentReport.groups").await?;
    let more = page.len() > PAGE;
    page.truncate(PAGE);

    let sql = r#"select status::text, count(*) from content_report group by status"#;
    let mut counts = Vec::new();
    for row in ctx.db.all("contentReport.statuses", sql, &[]).await? {
        counts.push((row.try_get(0)?, Any::Number(row.try_get::<_, i64>(1)? as f64)));
    }
    let mut queue = Queue {
        total_groups,
        next_cursor: more.then(|| (filters.offset + PAGE as i64).to_string()),
        counts: Any::Object(counts),
        groups: Vec::new(),
    };
    if page.is_empty() {
        return Reply::json(&queue);
    }

    let mut targets: Vec<Target> = Vec::new();
    for row in &page {
        targets.push((row.try_get(0)?, row.try_get(1)?));
    }
    if targets.iter().any(|(kind, _)| NODES_PREVIEWS.contains(&kind.as_str())) {
        return Err(Fail::Node);
    }
    let kinds: Vec<String> = targets.iter().map(|(kind, _)| kind.clone()).collect();
    let ids: Vec<String> = targets.iter().map(|(_, id)| id.clone()).collect();
    let on_page = |sql: &mut Sql| {
        let (kinds, ids) = (sql.arg(kinds.clone()), sql.arg(ids.clone()));
        sql.push(&format!(r#" and ("entityType", "entityId") in (select * from unnest({kinds}, {ids}))"#));
    };

    let mut sql = Sql::new(r#"select "entityType", "entityId", reason::text, count(id) from content_report"#);
    filters.narrow(&mut sql);
    on_page(&mut sql);
    sql.push(r#" group by "entityType", "entityId", reason"#);
    let mut reasons: HashMap<Target, Vec<Reason>> = HashMap::new();
    for row in sql.all(&ctx.db, "contentReport.reasons").await? {
        let of = (row.try_get(0)?, row.try_get(1)?);
        reasons.entry(of).or_default().push(Reason { reason: row.try_get(2)?, count: row.try_get(3)? });
    }
    let place = |reason: &str| REASONS.iter().position(|known| *known == reason);
    for list in reasons.values_mut() {
        list.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| place(&a.reason).cmp(&place(&b.reason))));
    }

    // The newest of each group, in one question.
    let mut sql = Sql::new(
        r#"select "entityType", "entityId", id, reason::text, details, status::text, "withdrawnAt" is not null,
            "createdAt", "reporterId", "targetUserId" from (select *, row_number() over
            (partition by "entityType", "entityId" order by "createdAt" desc, id) as place from content_report"#,
    );
    filters.narrow(&mut sql);
    on_page(&mut sql);
    let shown = sql.arg(MOST_SHOWN);
    sql.push(&format!(r#") newest where place <= {shown} order by "createdAt" desc, id"#));
    let rows = sql.all(&ctx.db, "contentReport.ofGroups").await?;
    let words = previews(&ctx, &targets).await?;

    let mut reporters: Vec<String> = Vec::new();
    let mut accused: Vec<String> = Vec::new();
    for row in &rows {
        reporters.push(row.try_get(8)?);
        if let Some(target) = row.try_get::<_, Option<String>>(9)?.filter(|target| !target.is_empty()) {
            accused.push(target);
        }
    }
    for list in [&mut reporters, &mut accused] {
        list.sort_unstable();
        list.dedup();
    }
    let people = people::fresh(&ctx.app, &[reporters.as_slice(), accused.as_slice()].concat()).await?;
    let person = |id: &str| people.get(id).map(|person| Person::clone(person));

    // Each reporter's record; a withdrawn report is nobody's decision about them.
    let since = At::now().plus(-RECORD_WINDOW);
    let sql = r#"select "reporterId", count(*) filter (where status = 'RESOLVED'), count(*) from content_report
        where "reporterId" = any($1) and status in ('RESOLVED', 'DISMISSED') and "withdrawnAt" is null
        and "createdAt" >= $2 group by "reporterId""#;
    let mut records: HashMap<String, (i64, i64)> = HashMap::new();
    for row in ctx.db.all("contentReport.records", sql, &[&reporters, &since]).await? {
        records.insert(row.try_get(0)?, (row.try_get(1)?, row.try_get(2)?));
    }
    let record = |reporter: &str| records.get(reporter).copied().filter(|(_, decided)| *decided >= MIN_DECIDED);
    let sql = r#"select "subjectId", count(*) from moderator_note where "subjectId" = any($1) and "deletedAt" is null
        group by "subjectId""#;
    let mut notes: HashMap<String, i64> = HashMap::new();
    for row in ctx.db.all("moderatorNote.counts", sql, &[&accused]).await? {
        notes.insert(row.try_get(0)?, row.try_get(1)?);
    }

    for (row, target) in page.iter().zip(targets) {
        let mut reports = Vec::new();
        let mut owner: Option<String> = None;
        let mut reliability = Reliability { reliable: 0, known: 0 };
        let mut counted: HashSet<String> = HashSet::new();
        for report in &rows {
            if report.try_get::<_, String>(0)? != target.0 || report.try_get::<_, String>(1)? != target.1 {
                continue;
            }
            let reporter: String = report.try_get(8)?;
            if owner.is_none() {
                owner = report.try_get::<_, Option<String>>(9)?.filter(|owner| !owner.is_empty());
            }
            let known = record(&reporter);
            if let Some((upheld, decided)) = known
                && counted.insert(reporter.clone())
            {
                reliability.known += 1;
                // `upheld / decided >= 0.7`.
                reliability.reliable += i64::from(upheld as f64 / decided as f64 >= 0.7);
            }
            reports.push(Filed {
                id: report.try_get(2)?,
                reason: report.try_get(3)?,
                details: report.try_get(4)?,
                status: report.try_get(5)?,
                withdrawn: report.try_get(6)?,
                created_at: report.try_get(7)?,
                reporter: person(&reporter).unwrap_or_else(|| Person::nameless(&reporter)),
                reporter_record: known.map(|(upheld, decided)| Tally { upheld, decided }),
            });
        }
        queue.groups.push(Group {
            count: row.try_get(2)?,
            reasons: reasons.remove(&target).unwrap_or_default(),
            first_at: row.try_get(3)?,
            last_at: row.try_get(4)?,
            preview: words.get(&target).cloned(),
            target_user: owner.as_deref().and_then(person),
            target_note_count: owner.as_ref().and_then(|owner| notes.get(owner)).copied().unwrap_or(0),
            reliability,
            reports,
            entity_type: target.0,
            entity_id: target.1,
        });
    }
    Reply::json(&queue)
}

// The bug bounty.

/// `SECURITY_REPORT_STATUSES`.
const SECURITY_STATUSES: [&str; 6] = ["NEW", "TRIAGING", "ACCEPTED", "RESOLVED", "DUPLICATE", "NOT_APPLICABLE"];

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SecurityReport {
    id: String,
    title: String,
    category: String,
    severity: String,
    affected_area: Option<String>,
    description: String,
    reporter_name: Option<String>,
    reporter_email: Option<String>,
    status: String,
    admin_notes: Option<String>,
    user_id: Option<String>,
    created_at: At,
    updated_at: At,
}

#[derive(Serialize)]
struct SecurityQueue {
    items: Vec<SecurityReport>,
    counts: Any,
}

struct OfStatus(String);

impl Input for OfStatus {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(OfStatus(given.query.text("status", 0..=40)?.unwrap_or("NEW").to_owned()))
    }
}

/// `listSecurityQueue`: a status nobody knows shows all.
async fn security_queue(ctx: Ctx, OfStatus(status): OfStatus) -> Result<Reply, Fail> {
    let mut sql = Sql::new(
        r#"select id, title, category, severity, "affectedArea", description, "reporterName", "reporterEmail",
            status::text, "adminNotes", "userId", "createdAt", "updatedAt" from security_report"#,
    );
    if SECURITY_STATUSES.contains(&status.as_str()) {
        let status = sql.arg(status);
        sql.push(&format!(r#" where status = {status}::text::"SecurityReportStatus""#));
    }
    sql.push(r#" order by "createdAt" desc, id limit 300"#);
    let mut items = Vec::new();
    for row in sql.all(&ctx.db, "securityReport.queue").await? {
        items.push(SecurityReport {
            id: row.try_get(0)?,
            title: row.try_get(1)?,
            category: row.try_get(2)?,
            severity: row.try_get(3)?,
            affected_area: row.try_get(4)?,
            description: row.try_get(5)?,
            reporter_name: row.try_get(6)?,
            reporter_email: row.try_get(7)?,
            status: row.try_get(8)?,
            admin_notes: row.try_get(9)?,
            user_id: row.try_get(10)?,
            created_at: row.try_get(11)?,
            updated_at: row.try_get(12)?,
        });
    }
    let sql = r#"select status::text, count(*) from security_report group by status order by status"#;
    let mut counts = Vec::new();
    for row in ctx.db.all("securityReport.statuses", sql, &[]).await? {
        counts.push((row.try_get(0)?, Any::Number(row.try_get::<_, i64>(1)? as f64)));
    }
    Reply::json(&SecurityQueue { items, counts: Any::Object(counts) })
}

struct SecurityChange {
    id: String,
    status: Option<String>,
    notes: Option<String>,
    delete: bool,
}

impl Input for SecurityChange {
    const BODY: bool = true;

    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = valid::object(given.body)?;
        Ok(SecurityChange {
            id: fields.must("id", valid::text(1..=64))?.to_owned(),
            status: fields.maybe("status", valid::text(0..=40))?.map(str::to_owned),
            notes: fields.maybe("adminNotes", valid::text(0..=4000))?.map(str::to_owned),
            delete: fields.maybe("delete", valid::boolean)?.unwrap_or(false),
        })
    }
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

/// `changeSecurityReport`.
async fn change_security_report(ctx: Ctx, change: SecurityChange) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let report = change.id.as_str();
    if change.delete {
        // As Node: a report that is gone, or cannot go, is not said.
        let sql = "delete from security_report where id = $1";
        if let Err(fail) = ctx.db.all("securityReport.delete", sql, &[&report]).await {
            eprintln!("[api] security report not deleted: {fail:?}");
        }
        log_action(&ctx, &me, "security_report.delete", "security_report", report, None).await;
        return Reply::json(&Done { ok: true });
    }
    let status = change.status.filter(|status| SECURITY_STATUSES.contains(&status.as_str()));
    if status.is_none() && change.notes.is_none() {
        return Ok(Reply::error(400, "Nothing to update."));
    }
    let mut sql = Sql::new(r#"update security_report set "updatedAt" = "#);
    let now = sql.arg(At::now());
    sql.push(&now);
    if let Some(status) = &status {
        let status = sql.arg(status.clone());
        sql.push(&format!(r#", status = {status}::text::"SecurityReportStatus""#));
    }
    if let Some(notes) = &change.notes {
        let notes = sql.arg(Some(js::stored(notes, 4000)).filter(|notes| !notes.is_empty()));
        sql.push(&format!(r#", "adminNotes" = {notes}"#));
    }
    let id = sql.arg(report.to_owned());
    sql.push(&format!(" where id = {id} returning id"));
    if sql.one(&ctx.db, "securityReport.update").await?.is_none() {
        return Ok(Reply::error(400, "Report not found."));
    }
    let detail = status.map_or_else(|| "notes".to_owned(), |status| format!("status={status}"));
    log_action(&ctx, &me, "security_report.update", "security_report", report, Some(&detail)).await;
    Reply::json(&Done { ok: true })
}

// The preview of a sweep.

const WINDOW: i64 = js::DAY;
const MOST_WINDOW: i64 = 30 * js::DAY;
const MOST_ITEMS: i64 = 5000;
const SAMPLE: usize = 10;

/// `createSweepBody`.
struct Asked {
    subject: String,
    from: Option<At>,
    to: Option<At>,
    posts: bool,
    replies: bool,
    reason: String,
    strike: bool,
}

impl Input for Asked {
    const BODY: bool = true;

    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = valid::object(given.body)?;
        let date = |name: &str| {
            fields.maybe(name, |value| {
                value.as_str().filter(|text| js::points(text) <= 40).and_then(At::parse).ok_or(valid::No)
            })
        };
        let asked = Asked {
            subject: fields.must("subjectId", valid::trimmed(1..=40))?.to_owned(),
            from: date("from")?,
            to: date("to")?,
            posts: fields.maybe("includePosts", valid::boolean)?.unwrap_or(true),
            replies: fields.maybe("includeReplies", valid::boolean)?.unwrap_or(true),
            reason: fields.must("reason", valid::trimmed(10..=500))?.to_owned(),
            strike: fields.maybe("strike", valid::boolean)?.unwrap_or(false),
        };
        if !asked.posts && !asked.replies {
            return Err(Invalid::Body);
        }
        Ok(asked)
    }
}

#[derive(Serialize)]
struct Refused {
    error: &'static str,
    reason: &'static str,
}

fn refused(status: u16, reason: &'static str) -> Result<Reply, Fail> {
    let said = Refused { error: "This sweep cannot be previewed", reason };
    let mut reply = Reply::json(&said)?;
    reply.status = http::StatusCode::from_u16(status).map_err(Fail::broke)?;
    Ok(reply)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SweepView {
    id: String,
    subject_id: String,
    subject_name: String,
    admin_id: String,
    admin_name: String,
    from: At,
    to: At,
    include_posts: bool,
    include_replies: bool,
    reason: String,
    with_strike: bool,
    status: &'static str,
    phase: &'static str,
    post_count: i64,
    reply_count: i64,
    removed_count: i64,
    restored_count: i64,
    error: Option<String>,
    created_at: At,
    finished_at: Option<At>,
    undone_at: Option<At>,
    can_undo: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Sample {
    entity_type: &'static str,
    id: String,
    excerpt: String,
    created_at: At,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct About {
    age_days: i64,
    old: bool,
    strikes: i64,
    active_strikes: i64,
    handle: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Preview {
    posts: i64,
    replies: i64,
    total: i64,
    over_limit: bool,
    sample: Vec<Sample>,
    account: About,
    engaged: i64,
}

#[derive(Serialize)]
struct Previewed {
    sweep: SweepView,
    preview: Preview,
}

/// `createSweepPreview`: nothing changes but the PREVIEW row.
async fn preview_sweep(ctx: Ctx, asked: Asked) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let sql = r#"select "isAdmin", "createdAt", "banReason", handle, coalesce(name, handle, username, '')
        from "user" where id = $1"#;
    let Some(subject) = ctx.db.one("sweep.subject", sql, &[&asked.subject]).await? else {
        return refused(404, "subject-not-found");
    };
    // Nobody sweeps an admin, so nobody sweeps themselves.
    if subject.try_get::<_, bool>(0)? {
        return refused(403, "subject-admin");
    }
    let banned_for: Option<String> = subject.try_get(2)?;
    if banned_for.as_deref() == Some("account_deleted") || asked.subject == "deleted-user" {
        return refused(409, "subject-deleted");
    }
    let now = At::now();
    let to = asked.to.unwrap_or(now);
    let from = asked.from.unwrap_or(to.plus(-WINDOW));
    if to.0 > now.0 + 60_000 {
        return refused(400, "window-future");
    }
    if from.0 >= to.0 {
        return refused(400, "window-order");
    }
    if to.0 - from.0 > MOST_WINDOW {
        return refused(400, "window-too-long");
    }

    let (mut posts, mut replies, mut engaged) = (0, 0, 0);
    let mut sample = Vec::new();
    for (wanted, kind, count_sql, sample_sql) in [
        (
            asked.posts,
            "rmhark",
            r#"select count(*), count(*) filter (where p."likeCount" > 0 or exists (select 1 from rmheet_comment c
                where c."rmheetId" = p.id and c."userId" <> $1 and c."deletedAt" is null))
                from rmheet p where p."userId" = $1 and p."createdAt" >= $2 and p."createdAt" <= $3
                and p."deletedAt" is null"#,
            r#"select id, content, "createdAt" from rmheet where "userId" = $1 and "createdAt" >= $2
                and "createdAt" <= $3 and "deletedAt" is null order by "createdAt" desc, id desc limit 10"#,
        ),
        (
            asked.replies,
            "comment",
            r#"select count(*), count(*) filter (where p."likeCount" > 0 or exists (select 1 from rmheet_comment c
                where c."parentId" = p.id and c."userId" <> $1 and c."deletedAt" is null))
                from rmheet_comment p where p."userId" = $1 and p."createdAt" >= $2 and p."createdAt" <= $3
                and p."deletedAt" is null"#,
            r#"select id, content, "createdAt" from rmheet_comment where "userId" = $1 and "createdAt" >= $2
                and "createdAt" <= $3 and "deletedAt" is null order by "createdAt" desc, id desc limit 10"#,
        ),
    ] {
        if !wanted {
            continue;
        }
        let window: [&dyn crate::db::Arg; 3] = [&asked.subject, &from, &to];
        let counted = ctx.db.one("sweep.count", count_sql, &window).await?;
        let counted = counted.ok_or_else(|| Fail::broke("no count"))?;
        let count: i64 = counted.try_get(0)?;
        if kind == "rmhark" {
            posts = count;
        } else {
            replies = count;
        }
        engaged += counted.try_get::<_, i64>(1)?;
        for row in ctx.db.all("sweep.sample", sample_sql, &window).await? {
            let content: Option<String> = row.try_get(1)?;
            sample.push(Sample {
                entity_type: kind,
                id: row.try_get(0)?,
                excerpt: snippet(content.as_deref().unwrap_or_default(), 120),
                created_at: row.try_get(2)?,
            });
        }
    }
    // Posts before replies of the same moment, as the stable sort leaves them.
    sample.sort_by_key(|row| std::cmp::Reverse(row.created_at));
    sample.truncate(SAMPLE);

    let sql = r#"select count(*), count(*) filter (where "appealStatus"::text <> 'OVERTURNED'
        and ("expiresAt" is null or "expiresAt" > $2)) from user_strike where "userId" = $1"#;
    let strikes = ctx.db.one("sweep.strikes", sql, &[&asked.subject, &now]).await?;
    let strikes = strikes.ok_or_else(|| Fail::broke("no count"))?;

    let sweep = id::cuid();
    let sql = r#"insert into moderation_sweep (id, "subjectId", "adminId", "windowFrom", "windowTo", "includePosts",
            "includeReplies", reason, "withStrike", status, "postCount", "replyCount")
        values ($1, $2, $3, $4, $5, $6, $7, $8, $9, 'PREVIEW', $10, $11)
        returning "createdAt", (select coalesce(u.name, u.handle, u.username, '') from "user" u where u.id = $3)"#;
    let counted = [posts, replies].map(|count| i32::try_from(count).unwrap_or(i32::MAX));
    let values: [&dyn crate::db::Arg; 11] = [
        &sweep,
        &asked.subject,
        &me,
        &from,
        &to,
        &asked.posts,
        &asked.replies,
        &asked.reason,
        &asked.strike,
        &counted[0],
        &counted[1],
    ];
    let row = ctx.db.one("moderationSweep.create", sql, &values).await?;
    let row = row.ok_or_else(|| Fail::broke("no sweep"))?;

    let age_days = (now.0 - subject.try_get::<_, At>(1)?.0).div_euclid(js::DAY).max(0);
    Reply::json(&Previewed {
        sweep: SweepView {
            id: sweep,
            subject_name: subject.try_get(4)?,
            admin_name: row.try_get(1)?,
            subject_id: asked.subject,
            admin_id: me,
            from,
            to,
            include_posts: asked.posts,
            include_replies: asked.replies,
            reason: asked.reason,
            with_strike: asked.strike,
            status: "PREVIEW",
            phase: "remove",
            post_count: posts,
            reply_count: replies,
            removed_count: 0,
            restored_count: 0,
            error: None,
            created_at: row.try_get(0)?,
            finished_at: None,
            undone_at: None,
            can_undo: false,
        },
        preview: Preview {
            posts,
            replies,
            total: posts + replies,
            over_limit: posts + replies > MOST_ITEMS,
            sample,
            account: About {
                age_days,
                old: age_days > 90,
                strikes: strikes.try_get(0)?,
                active_strikes: strikes.try_get(1)?,
                handle: subject.try_get(3)?,
            },
            engaged,
        },
    })
}
