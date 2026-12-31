//! Running a community: its rules and announcements, and what only its moderators see: sanctions, the queue, macros,
//! notes about members and the log (`lib/communities/api/communities.$slug.{rules,announcements,bans,modqueue,macros,
//! notes,modlog}*.server.ts`).

use std::collections::HashMap;

use http::{Method, StatusCode};
use serde::Serialize;
use tokio_postgres::Row;

use crate::db::Sql;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id::cuid;
use crate::js::{self, At, Json as Value};
use crate::limit::{Limit, READ, WRITE};
use crate::people::{self, Person};
use crate::reply::{Json, Reply};
use crate::valid::{object, text, trimmed};
use crate::zod::{self, Issue};

use super::community_guard as guard;

pub fn endpoints() -> Vec<Endpoint> {
    let announce_limit =
        Limit::new("community-announce", 20.0, 60 * 60 * 1000).saying("Too many announcements. Try later.");
    let export_limit = Limit::new("community-modlog-export", 10.0, 60_000);
    vec![
        endpoint(Method::GET, "/api/communities/$slug/rules", rules).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::GET, "/api/communities/$slug/announcements", announcements).for_whom(Who::Anybody),
        endpoint(Method::GET, "/api/communities/$slug/bans", bans).limit(READ),
        endpoint(Method::GET, "/api/communities/$slug/modqueue", modqueue).limit(READ),
        endpoint(Method::GET, "/api/communities/$slug/macros", macros).limit(READ),
        endpoint(Method::GET, "/api/communities/$slug/notes/$userId", notes).limit(READ),
        endpoint(Method::GET, "/api/communities/$slug/notes/counts", note_counts).limit(READ),
        endpoint(Method::GET, "/api/communities/$slug/modlog", modlog).for_whom(Who::Anybody).limit(READ),
        // Node gives this one no limit.
        endpoint(Method::DELETE, "/api/communities/$slug/announcements/$id", remove_announcement),
        endpoint(Method::POST, "/api/communities/$slug/macros", add_macro).limit(WRITE),
        endpoint(Method::POST, "/api/communities/$slug/announcements", announce).limit(announce_limit).empty_body(),
        endpoint(Method::PUT, "/api/communities/$slug/rules", save_rules).limit(WRITE),
        endpoint(Method::GET, "/api/communities/$slug/modlog/export", export_log).limit(export_limit),
        endpoint(Method::DELETE, "/api/communities/$slug/macros", remove_macro).limit(WRITE),
        endpoint(Method::POST, "/api/communities/$slug/notes/$userId", add_note).limit(WRITE),
        endpoint(Method::PATCH, "/api/communities/$slug/notes/$userId/$noteId", edit_note).limit(WRITE),
        endpoint(Method::DELETE, "/api/communities/$slug/notes/$userId/$noteId", remove_note).limit(WRITE),
    ]
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Rules {
    community: Named,
    rules: Vec<Rule>,
    require_agreement: bool,
}

#[derive(Serialize)]
struct Named {
    slug: String,
    name: String,
}

#[derive(Serialize)]
struct Rule {
    id: String,
    position: i32,
    title: String,
    description: Option<String>,
}

/// `RULES_MAX`.
const MOST_RULES: i64 = 15;

async fn rules(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let viewer = ctx.member().map(|user| user.id.as_str());
    let community = guard::readable(&ctx, ctx.param("slug"), viewer).await?;
    let list = r#"select id, position + 1, title, description from community_rule where "communityId" = $1
        order by position, "createdAt", id limit $2"#;
    let agreement = r#"select "rulesRequireAgreement" from community where id = $1"#;
    let (of_list, of_switch): ([&dyn crate::db::Arg; 2], [&dyn crate::db::Arg; 1]) =
        ([&community.id, &MOST_RULES], [&community.id]);
    let (rows, required) = tokio::try_join!(
        ctx.db.all("communityRule.list", list, &of_list),
        ctx.db.one("community.rulesRequireAgreement", agreement, &of_switch),
    )?;
    let rule = |row: &Row| {
        Ok(Rule {
            id: row.try_get(0)?,
            position: row.try_get(1)?,
            title: row.try_get(2)?,
            description: row.try_get(3)?,
        })
    };
    Reply::json(&Rules {
        rules: rows.iter().map(rule).collect::<Result<_, Fail>>()?,
        require_agreement: required.map_or(Ok(false), |row| row.try_get(0))?,
        community: Named { slug: community.slug, name: community.name },
    })
}

#[derive(Serialize)]
struct Announcements {
    announcements: Vec<Announcement>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Announcement {
    id: String,
    body: String,
    created_at: At,
    author: Author,
}

#[derive(Serialize)]
struct Author {
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
}

fn announcement(row: &Row) -> Result<Announcement, Fail> {
    Ok(Announcement {
        id: row.try_get(0)?,
        body: row.try_get(1)?,
        created_at: row.try_get(2)?,
        author: Author { name: row.try_get(3)?, handle: row.try_get(4)?, image: row.try_get(5)? },
    })
}

async fn announcements(ctx: Ctx, (): ()) -> Result<Json<Announcements>, Fail> {
    let viewer = ctx.member().map(|user| user.id.as_str());
    let community = guard::readable(&ctx, ctx.param("slug"), viewer).await?;
    let sql = r#"select a.id, a.body, a."createdAt", u.name, u.handle, u.image
        from community_announcement a join "user" u on u.id = a."authorId"
        where a."communityId" = $1 order by a."createdAt" desc, a.id limit 20"#;
    let rows = ctx.db.all("communityAnnouncement.list", sql, &[&community.id]).await?;
    Ok(Json(Announcements { announcements: rows.iter().map(announcement).collect::<Result<_, Fail>>()? }))
}

/// A member as a moderator's list names them (`userChipSelect`, without the picture).
#[derive(Clone, Serialize)]
struct Chip {
    id: String,
    name: Option<String>,
    handle: Option<String>,
}

/// The chip at `at`, or nobody where the join found none.
fn chip(row: &Row, at: usize) -> Result<Option<Chip>, Fail> {
    let id: Option<String> = row.try_get(at)?;
    Ok(match id {
        Some(id) => Some(Chip { id, name: row.try_get(at + 1)?, handle: row.try_get(at + 2)? }),
        None => None,
    })
}

/// `?status=active|past`.
struct Which(bool);

impl Input for Which {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Which(given.query.one_of("status", &["active", "past"])? == Some("past")))
    }
}

#[derive(Serialize)]
struct Bans {
    sanctions: Vec<Ban>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Ban {
    id: String,
    kind: &'static str,
    ends_at: Option<At>,
    created_at: At,
    lifted_at: Option<At>,
    reason: Option<String>,
    rule_title: Option<String>,
    member: Option<Chip>,
    moderator: Option<Chip>,
}

async fn bans(ctx: Ctx, Which(past): Which) -> Result<Json<Bans>, Fail> {
    let community = guard::moderator(&ctx, ctx.param("slug"), &ctx.me()?.id).await?;
    let (which, most) = if past {
        (r#"(b."liftedAt" is not null or b."endsAt" <= $2)"#, 100)
    } else {
        (r#"b."liftedAt" is null and (b."endsAt" is null or b."endsAt" > $2)"#, 200)
    };
    let sql = format!(
        r#"select b.id, b.kind, b."endsAt", b."createdAt", b."liftedAt", b.reason, r.title,
            u.id, u.name, u.handle, m.id, m.name, m.handle
        from community_ban b
        left join community_rule r on r.id = b."ruleId" and r."communityId" = b."communityId"
        left join "user" u on u.id = b."userId"
        left join "user" m on m.id = b."createdById"
        where b."communityId" = $1 and {which}
        order by b."createdAt" desc, b.id limit {most}"#
    );
    let rows = ctx.db.all("communityBan.list", &sql, &[&community.id, &At::now()]).await?;
    let ban = |row: &Row| {
        let kind: String = row.try_get(1)?;
        Ok(Ban {
            id: row.try_get(0)?,
            kind: if kind == "ban" { "ban" } else { "timeout" },
            ends_at: row.try_get(2)?,
            created_at: row.try_get(3)?,
            lifted_at: row.try_get(4)?,
            reason: row.try_get(5)?,
            rule_title: row.try_get(6)?,
            member: chip(row, 7)?,
            moderator: chip(row, 10)?,
        })
    };
    Ok(Json(Bans { sanctions: rows.iter().map(ban).collect::<Result<_, Fail>>()? }))
}

/// `?view=pending|log`.
struct View(bool);

impl Input for View {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(View(given.query.one_of("view", &["pending", "log"])? == Some("log")))
    }
}

#[derive(Serialize)]
struct Queue {
    items: Vec<Item>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Item {
    id: String,
    entity_type: String,
    entity_id: Option<String>,
    post_id: Option<String>,
    action: String,
    rule_name: String,
    snapshot: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    reporters: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cited_rule: Option<Cited>,
    status: String,
    created_at: At,
    author: Person,
}

#[derive(Serialize)]
struct Cited {
    position: Value,
    title: String,
}

/// `reporterCount`: how many reported it, and nothing of who.
fn reporter_count(payload: &Value) -> Option<Value> {
    payload.get("ruleId")?.as_str()?;
    let keys = payload.get("keys")?.as_array()?;
    match payload.get("reporters") {
        Some(count @ Value::Number(_)) => Some(count.clone()),
        _ => Some(Value::Number(keys.len() as f64)),
    }
}

/// `citedRule`.
fn cited_rule(payload: &Value) -> Option<Cited> {
    let cited = payload.get("cited")?;
    let title = cited.get("title")?.as_str()?.to_owned();
    let position = cited.get("position")?;
    matches!(position, Value::Number(_)).then(|| Cited { position: position.clone(), title })
}

async fn modqueue(ctx: Ctx, View(log): View) -> Result<Json<Queue>, Fail> {
    let community = guard::moderator(&ctx, ctx.param("slug"), &ctx.me()?.id).await?;
    let which = if log { "status <> 'PENDING'" } else { "status = 'PENDING'" };
    let sql = format!(
        r#"select id, "entityType", "entityId", "postId", action, "ruleName", snapshot, payload, status, "createdAt",
            "authorId"
        from community_mod_item where "communityId" = $1 and {which}
        order by "createdAt" desc, id limit 50"#
    );
    let rows = ctx.db.all("communityModItem.queue", &sql, &[&community.id]).await?;
    let ids = rows.iter().map(|row| row.try_get(10)).collect::<Result<Vec<String>, _>>()?;
    let known = people::fresh(&ctx, &ids).await?;
    let item = |(row, author): (&Row, &String)| {
        let action: String = row.try_get(4)?;
        let payload: Option<Value> = row.try_get(7)?;
        let payload = payload.unwrap_or_default();
        Ok(Item {
            id: row.try_get(0)?,
            entity_type: row.try_get(1)?,
            entity_id: row.try_get(2)?,
            post_id: row.try_get(3)?,
            reporters: (action == "report").then(|| reporter_count(&payload)).flatten(),
            action,
            rule_name: row.try_get(5)?,
            snapshot: row.try_get(6)?,
            cited_rule: cited_rule(&payload),
            status: row.try_get(8)?,
            created_at: row.try_get(9)?,
            author: known.get(author).map_or_else(|| Person::nameless(author), |person| (**person).clone()),
        })
    };
    Ok(Json(Queue { items: rows.iter().zip(&ids).map(item).collect::<Result<_, Fail>>()? }))
}

#[derive(Serialize)]
struct Macros {
    items: Vec<Macro>,
}

#[derive(Serialize)]
struct Macro {
    id: String,
    title: String,
    body: String,
}

async fn macros(ctx: Ctx, (): ()) -> Result<Json<Macros>, Fail> {
    let community = guard::moderator(&ctx, ctx.param("slug"), &ctx.me()?.id).await?;
    let sql = r#"select id, title, body from mod_macro where "communityId" = $1
        order by "createdAt" desc, id limit 50"#;
    let rows = ctx.db.all("modMacro.list", sql, &[&community.id]).await?;
    let one = |row: &Row| Ok(Macro { id: row.try_get(0)?, title: row.try_get(1)?, body: row.try_get(2)? });
    Ok(Json(Macros { items: rows.iter().map(one).collect::<Result<_, Fail>>()? }))
}

#[derive(Serialize)]
struct Notes {
    notes: Vec<Note>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Note {
    id: String,
    subject_id: String,
    author: Option<Chip>,
    body: String,
    ban_id: Option<String>,
    mod_item_id: Option<String>,
    created_at: At,
    edited_at: Option<At>,
    can_edit: bool,
}

/// `NOTE_EDIT_WINDOW_MS`.
const EDIT_WINDOW: i64 = 15 * 60 * 1000;
/// `NOTES_PER_MEMBER_MAX`.
const MOST_NOTES: i64 = 50;

const NOTE_COLUMNS: &str = r#"n.id, n."subjectId", n.body, n."banId", n."modItemId", n."createdAt", n."editedAt",
    n."authorId", u.id, u.name, u.handle"#;

fn note(row: &Row, viewer: &str, now: At) -> Result<Note, Fail> {
    let created_at: At = row.try_get(5)?;
    let author: Option<String> = row.try_get(7)?;
    Ok(Note {
        id: row.try_get(0)?,
        subject_id: row.try_get(1)?,
        body: row.try_get(2)?,
        ban_id: row.try_get(3)?,
        mod_item_id: row.try_get(4)?,
        created_at,
        edited_at: row.try_get(6)?,
        can_edit: author.as_deref() == Some(viewer) && now.0 - created_at.0 <= EDIT_WINDOW,
        author: chip(row, 8)?,
    })
}

async fn notes(ctx: Ctx, (): ()) -> Result<Json<Notes>, Fail> {
    let me = &ctx.me()?.id;
    let community = guard::moderator(&ctx, ctx.param("slug"), me).await?;
    let sql = format!(
        r#"select {NOTE_COLUMNS} from community_member_note n left join "user" u on u.id = n."authorId"
        where n."communityId" = $1 and n."subjectId" = $2 and n."deletedAt" is null
        order by n."createdAt" desc, n.id limit $3"#
    );
    let subject = ctx.param("userId");
    let rows = ctx.db.all("communityMemberNote.list", &sql, &[&community.id, &subject, &MOST_NOTES]).await?;
    let now = At::now();
    Ok(Json(Notes { notes: rows.iter().map(|row| note(row, me, now)).collect::<Result<_, Fail>>()? }))
}

/// `parseIdList`: each once, in the order they were first named.
fn id_list(raw: &str) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    for id in raw.split(',').map(js::trim).filter(|id| !id.is_empty()) {
        if !ids.iter().any(|known| known == id) {
            ids.push(id.to_owned());
        }
    }
    ids
}

/// `?userIds=a,b,c`, one to fifty.
struct Ids(Vec<String>);

impl Input for Ids {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let raw = given.query.text("userIds", 1..=50 * 70)?.ok_or(Invalid::Query)?;
        let ids = id_list(raw);
        if ids.is_empty() || ids.len() > 50 || ids.iter().any(|id| js::len(id) > 64) {
            return Err(Invalid::Query);
        }
        Ok(Ids(ids))
    }
}

#[derive(Serialize)]
struct Counts {
    counts: Value,
}

async fn note_counts(ctx: Ctx, Ids(ids): Ids) -> Result<Json<Counts>, Fail> {
    let community = guard::moderator(&ctx, ctx.param("slug"), &ctx.me()?.id).await?;
    let sql = r#"select "subjectId", count(*) from community_member_note
        where "communityId" = $1 and "subjectId" = any($2) and "deletedAt" is null group by "subjectId""#;
    let rows = ctx.db.all("communityMemberNote.counts", sql, &[&community.id, &ids]).await?;
    let found = rows
        .iter()
        .map(|row| Ok((row.try_get(0)?, row.try_get(1)?)))
        .collect::<Result<HashMap<String, i64>, Fail>>()?;
    let counts: Vec<(String, Value)> = ids
        .into_iter()
        .map(|id| {
            let count = found.get(&id).copied().unwrap_or(0);
            (id, Value::Number(count as f64))
        })
        .collect();
    // Read back as JavaScript keeps an object: a key that is a number goes first.
    let counts = Value::parse(&js::stringify(&Value::Object(counts))?).ok_or_else(|| Fail::broke("not JSON"))?;
    Ok(Json(Counts { counts }))
}

/// `MOD_ACTIONS_BY_GROUP`, and `PUBLIC_MOD_ACTIONS`: what members may see of the log.
const CONTENT_ACTIONS: [&str; 14] = [
    "content_removed",
    "content_approved",
    "announcement_posted",
    "announcement_removed",
    "wiki_page_created",
    "wiki_page_deleted",
    "wiki_page_rolled_back",
    "post_pinned",
    "post_unpinned",
    "pins_reordered",
    "event_hosted",
    "event_cancelled",
    "read_along_started",
    "read_along_cancelled",
];
const MEMBER_ACTIONS: [&str; 11] = [
    "member_removed",
    "member_role_changed",
    "join_request_approved",
    "join_request_denied",
    "invite_created",
    "invite_revoked",
    "ownership_transferred",
    "member_banned",
    "member_timed_out",
    "ban_lifted",
    "note_deleted",
];
const SETTING_ACTIONS: [&str; 17] = [
    "settings_changed",
    "flair_created",
    "flair_updated",
    "flair_deleted",
    "automod_created",
    "automod_updated",
    "automod_deleted",
    "onboarding_changed",
    "sisters_changed",
    "rules_changed",
    "census_closed",
    "challenge_cancelled",
    "recurring_created",
    "recurring_updated",
    "recurring_paused",
    "recurring_deleted",
    "wiki_policy_changed",
];
const PUBLIC_ACTIONS: [&str; 9] = [
    "content_removed",
    "content_approved",
    "post_pinned",
    "post_unpinned",
    "pins_reordered",
    "event_hosted",
    "event_cancelled",
    "read_along_started",
    "read_along_cancelled",
];
/// `MOD_LOG_PAGE_SIZE`.
const LOG_PAGE: usize = 50;
/// The end of the year 9999, past which nothing is logged and the database's clock is another matter.
const LAST_MOMENT: i64 = 253_402_300_799_999;

/// `decodeModLogCursor`: `<ms>.<id>`, else the list starts from the top.
fn log_cursor(text: &str) -> Option<(At, String)> {
    let digits = |part: &str, most: usize| (1..=most).contains(&part.len()) && part.bytes().all(|b| b.is_ascii_digit());
    let (at, id) = text.split_once('.')?;
    if !digits(at, 16) || !digits(id, 19) {
        return None;
    }
    let at: i64 = at.parse().ok()?;
    // More than a `Date` holds is no date.
    (at <= 8_640_000_000_000_000).then(|| (At(at.min(LAST_MOMENT)), id.to_owned()))
}

struct LogQuery {
    public: bool,
    group: Option<&'static str>,
    actor: Option<String>,
    cursor: Option<(At, String)>,
}

impl Input for LogQuery {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let query = given.query;
        let public = query.one_of("scope", &["public", "full"])? == Some("public");
        let group = query.one_of("group", &["content", "members", "settings"])?;
        let actor = query.text("actor", 1..=64)?.map(str::to_owned);
        let cursor = match query.last("cursor") {
            // `^\d{1,18}(\.\d{1,19})?$`; a bare number is an old cursor, read as the top.
            Some(text) => {
                let digits = |part: &str, most: usize| {
                    (1..=most).contains(&part.len()) && part.bytes().all(|b| b.is_ascii_digit())
                };
                let right = match text.split_once('.') {
                    Some((head, tail)) => digits(head, 18) && digits(tail, 19),
                    None => digits(text, 18),
                };
                if !right {
                    return Err(Invalid::Query);
                }
                log_cursor(text)
            }
            None => None,
        };
        Ok(LogQuery { public, group, actor, cursor })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FullLog {
    scope: &'static str,
    entries: Vec<Entry>,
    next_cursor: Option<String>,
    moderators: Vec<Chip>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    id: String,
    action: String,
    actor: Option<Chip>,
    target_user: Option<Chip>,
    target_type: Option<String>,
    target_id: Option<String>,
    rule_title: Option<String>,
    reason: Option<String>,
    detail: Option<Value>,
    created_at: At,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PublicLog {
    scope: &'static str,
    entries: Vec<PublicEntry>,
    next_cursor: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PublicEntry {
    id: String,
    action: String,
    target_type: &'static str,
    rule_title: Option<String>,
    reason: Option<String>,
    created_at: At,
}

/// Where the next page starts, when there is one.
fn next_cursor(rows: &[Row], at: usize) -> Result<Option<String>, Fail> {
    let Some(last) = rows.get(LOG_PAGE - 1).filter(|_| rows.len() > LOG_PAGE) else { return Ok(None) };
    let (id, created): (String, At) = (last.try_get(0)?, last.try_get(at)?);
    Ok(Some(format!("{}.{id}", created.0)))
}

/// The rows of one page and one more, newest first.
fn log_after(sql: &mut Sql, cursor: Option<(At, String)>) {
    if let Some((at, id)) = cursor {
        let (at, id) = (sql.arg(at), sql.arg(id));
        sql.push(&format!(r#" and (m."createdAt", m.id) < ({at}, {id}::text::bigint)"#));
    }
    sql.push(&format!(r#" order by m."createdAt" desc, m.id desc limit {}"#, LOG_PAGE + 1));
}

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|name| (*name).to_owned()).collect()
}

async fn modlog(ctx: Ctx, query: LogQuery) -> Result<Reply, Fail> {
    let viewer = ctx.member().map(|user| user.id.as_str());
    let slug = ctx.param("slug");
    if query.public {
        let community = guard::readable(&ctx, slug, viewer).await?;
        let sql = r#"select "publicModLog" from community where id = $1"#;
        let row = ctx.db.one("community.publicModLog", sql, &[&community.id]).await?;
        if !row.map_or(Ok(false), |row| row.try_get(0))? {
            return Err(guard::not_found());
        }
        // Neither who did it nor to whom ever leaves the database. An event's row is public only while its event is.
        let mut sql = Sql::new(
            r#"select m.id::text, m.action, m."targetType", m."ruleTitle", m.reason, m."createdAt"
            from community_mod_action m where m."communityId" = "#,
        );
        let community = sql.arg(community.id);
        let public = sql.arg(names(&PUBLIC_ACTIONS));
        sql.push(&format!(
            r#"{community} and m.action = any({public})
            and (m.action not in ('event_hosted', 'event_cancelled')
                or exists (select 1 from event e where e.id = m."targetId" and e.visibility = 'PUBLIC'))"#
        ));
        log_after(&mut sql, query.cursor);
        let rows = sql.all(&ctx.db, "communityModAction.public").await?;
        let entry = |row: &Row| {
            let target: Option<String> = row.try_get(2)?;
            Ok(PublicEntry {
                id: row.try_get(0)?,
                action: row.try_get(1)?,
                target_type: if target.as_deref() == Some("comment") { "comment" } else { "post" },
                rule_title: row.try_get(3)?,
                reason: row.try_get(4)?,
                created_at: row.try_get(5)?,
            })
        };
        return Reply::json(&PublicLog {
            scope: "public",
            entries: rows.iter().take(LOG_PAGE).map(entry).collect::<Result<_, Fail>>()?,
            next_cursor: next_cursor(&rows, 5)?,
        });
    }
    let Some(viewer) = viewer else { return Ok(Reply::error(401, "Sign in required")) };
    let community = guard::moderator(&ctx, slug, viewer).await?;
    let first_page = query.cursor.is_none();
    let mut sql = Sql::new(
        r#"select m.id::text, m.action, a.id, a.name, a.handle, t.id, t.name, t.handle, m."targetType", m."targetId",
            m."ruleTitle", m.reason, m.detail, m."createdAt"
        from community_mod_action m
        left join "user" a on a.id = m."actorId"
        left join "user" t on t.id = m."targetUserId"
        where m."communityId" = "#,
    );
    let id = sql.arg(community.id.clone());
    sql.push(&id);
    if let Some(group) = query.group {
        let list: &[&str] = match group {
            "content" => &CONTENT_ACTIONS,
            "members" => &MEMBER_ACTIONS,
            _ => &SETTING_ACTIONS,
        };
        let list = sql.arg(names(list));
        sql.push(&format!(" and m.action = any({list})"));
    }
    if let Some(actor) = query.actor {
        let actor = sql.arg(actor);
        sql.push(&format!(r#" and m."actorId" = {actor}"#));
    }
    log_after(&mut sql, query.cursor);
    let rows = sql.all(&ctx.db, "communityModAction.full").await?;
    let known = |action: &str| {
        [&CONTENT_ACTIONS[..], &MEMBER_ACTIONS, &SETTING_ACTIONS].iter().any(|list| list.contains(&action))
    };
    let mut entries = Vec::new();
    for row in rows.iter().take(LOG_PAGE) {
        let action: String = row.try_get(1)?;
        if !known(&action) {
            continue;
        }
        let detail: Option<Value> = row.try_get(12)?;
        entries.push(Entry {
            id: row.try_get(0)?,
            action,
            actor: chip(row, 2)?,
            target_user: chip(row, 5)?,
            target_type: row.try_get(8)?,
            target_id: row.try_get(9)?,
            rule_title: row.try_get(10)?,
            reason: row.try_get(11)?,
            detail: detail.filter(|detail| detail.as_object().is_some()),
            created_at: row.try_get(13)?,
        });
    }
    let moderators = if first_page {
        let sql = r#"select u.id, u.name, u.handle from community_member m join "user" u on u.id = m."userId"
            where m."communityId" = $1 and m.role in ('MOD', 'ADMIN') order by m.id limit 100"#;
        let rows = ctx.db.all("communityMember.moderators", sql, &[&community.id]).await?;
        let one = |row: &Row| Ok(Chip { id: row.try_get(0)?, name: row.try_get(1)?, handle: row.try_get(2)? });
        rows.iter().map(one).collect::<Result<_, Fail>>()?
    } else {
        Vec::new()
    };
    Reply::json(&FullLog { scope: "full", entries, next_cursor: next_cursor(&rows, 13)?, moderators })
}

#[derive(Serialize)]
struct Done {
    success: bool,
}

async fn remove_announcement(ctx: Ctx, (): ()) -> Result<Json<Done>, Fail> {
    let me = &ctx.me()?.id;
    let community = guard::find(&ctx, ctx.param("slug"), Some(me)).await?.ok_or_else(guard::not_found)?;
    let sql = r#"select id, "authorId" from community_announcement where id = $1 and "communityId" = $2"#;
    let row = ctx.db.one("communityAnnouncement.byId", sql, &[&ctx.param("id"), &community.id]).await?;
    let Some(row) = row else { return Err(guard::not_found()) };
    let (id, author): (String, String) = (row.try_get(0)?, row.try_get(1)?);
    let moderates = community.may_moderate();
    if &author != me && !moderates {
        return Err(Reply::code(403, "COMMUNITY_NOT_ALLOWED", "Not allowed").into());
    }
    let tx = ctx.db.begin().await?;
    let sql = "delete from community_announcement where id = $1 returning id";
    if tx.all("communityAnnouncement.delete", sql, &[&id]).await?.is_empty() {
        return Err(Fail::broke("the announcement is gone"));
    }
    // A moderator's taking it down is a moderation action; an author's who is none is not.
    if moderates {
        let row = guard::Logged {
            community: &community.id,
            actor: me,
            action: "announcement_removed",
            target_user: Some(&author),
            target_type: Some("announcement"),
            target_id: Some(&id),
            ..Default::default()
        };
        guard::log(&tx, row).await?;
    }
    tx.commit().await?;
    Ok(Json(Done { success: true }))
}

struct NewMacro {
    title: String,
    body: String,
}

impl Input for NewMacro {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        Ok(NewMacro {
            title: fields.must("title", trimmed(1..=80))?.to_owned(),
            body: fields.must("body", trimmed(1..=1000))?.to_owned(),
        })
    }
}

async fn add_macro(ctx: Ctx, new: NewMacro) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let community = guard::moderator(&ctx, ctx.param("slug"), me).await?;
    let sql = r#"select count(*) from mod_macro where "communityId" = $1"#;
    let row = ctx.db.one("modMacro.count", sql, &[&community.id]).await?;
    if row.map_or(Ok(0), |row| row.try_get::<_, i64>(0))? >= 50 {
        return Err(Reply::code(409, "COMMUNITY_MACRO_LIMIT", "Macro limit reached").into());
    }
    let sql = r#"insert into mod_macro (id, "communityId", "createdById", title, body) values ($1, $2, $3, $4, $5)"#;
    let id = cuid();
    ctx.db.all("modMacro.create", sql, &[&id, &community.id, me, &new.title, &new.body]).await?;
    let made = Macro { id, title: new.title, body: new.body };
    Ok(Reply::json(&made)?.status(StatusCode::CREATED))
}

/// `?id=`.
struct MacroId(String);

impl Input for MacroId {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(MacroId(given.query.text("id", 1..=40)?.ok_or(Invalid::Query)?.to_owned()))
    }
}

async fn remove_macro(ctx: Ctx, MacroId(id): MacroId) -> Result<Reply, Fail> {
    let community = guard::moderator(&ctx, ctx.param("slug"), &ctx.me()?.id).await?;
    let sql = r#"delete from mod_macro where id = $1 and "communityId" = $2 returning id"#;
    let found = !ctx.db.all("modMacro.delete", sql, &[&id, &community.id]).await?.is_empty();
    let status = if found { StatusCode::OK } else { StatusCode::NOT_FOUND };
    Ok(Reply::json(&Done { success: found })?.status(status))
}

struct NewNote {
    body: String,
    ban_id: Option<String>,
    mod_item_id: Option<String>,
}

impl Input for NewNote {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        Ok(NewNote {
            body: fields.must("body", trimmed(1..=500))?.to_owned(),
            ban_id: fields.maybe("banId", text(1..=64))?.map(str::to_owned),
            mod_item_id: fields.maybe("modItemId", text(1..=64))?.map(str::to_owned),
        })
    }
}

#[derive(Serialize)]
struct Written {
    note: Note,
}

/// The row as it now is, with who wrote it.
async fn read_note(ctx: &Ctx, id: &str, viewer: &str) -> Result<Note, Fail> {
    let sql = format!(
        r#"select {NOTE_COLUMNS} from community_member_note n left join "user" u on u.id = n."authorId"
        where n.id = $1"#
    );
    let row = ctx.db.one("communityMemberNote.byId", &sql, &[&id]).await?;
    note(&row.ok_or_else(|| Fail::broke("the note is gone"))?, viewer, At::now())
}

async fn there(ctx: &Ctx, name: &'static str, sql: &str, args: &[&dyn crate::db::Arg]) -> Result<bool, Fail> {
    Ok(!ctx.db.all(name, sql, args).await?.is_empty())
}

async fn add_note(ctx: Ctx, new: NewNote) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let community = guard::moderator(&ctx, ctx.param("slug"), me).await?;
    let subject = ctx.param("userId");
    let refused = |status, why| Err::<Reply, Fail>(Reply::error(status, why).into());
    let sql = r#"select id from "user" where id = $1"#;
    if !there(&ctx, "user.exists", sql, &[&subject]).await? {
        return refused(404, "Member not found");
    }
    if let Some(ban) = &new.ban_id {
        let sql = r#"select id from community_ban where id = $1 and "communityId" = $2 and "userId" = $3"#;
        if !there(&ctx, "communityBan.ofMember", sql, &[ban, &community.id, &subject]).await? {
            return refused(400, "Sanction not found");
        }
    }
    if let Some(item) = &new.mod_item_id {
        let sql = r#"select id from community_mod_item where id = $1 and "communityId" = $2 and "authorId" = $3"#;
        if !there(&ctx, "communityModItem.ofMember", sql, &[item, &community.id, &subject]).await? {
            return refused(400, "Queue item not found");
        }
    }
    let tx = ctx.db.begin().await?;
    let key = format!("community-note:{}:{subject}", community.id);
    tx.all("advisory.lock", "select pg_advisory_xact_lock(hashtext($1))", &[&key]).await?;
    let sql = r#"select count(*) from community_member_note
        where "communityId" = $1 and "subjectId" = $2 and "deletedAt" is null"#;
    let row = tx.one("communityMemberNote.count", sql, &[&community.id, &subject]).await?;
    if row.map_or(Ok(0), |row| row.try_get::<_, i64>(0))? >= MOST_NOTES {
        return refused(409, "A member can have at most 50 notes");
    }
    let sql = r#"insert into community_member_note
        (id, "communityId", "subjectId", "authorId", body, "banId", "modItemId") values ($1, $2, $3, $4, $5, $6, $7)"#;
    let id = cuid();
    let args: [&dyn crate::db::Arg; 7] = [&id, &community.id, &subject, me, &new.body, &new.ban_id, &new.mod_item_id];
    tx.all("communityMemberNote.create", sql, &args).await?;
    tx.commit().await?;
    let note = read_note(&ctx, &id, me).await?;
    Ok(Reply::json(&Written { note })?.status(StatusCode::CREATED))
}

struct Edited(String);

impl Input for Edited {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Edited(object(given.body)?.must("body", trimmed(1..=500))?.to_owned()))
    }
}

fn no_note() -> Fail {
    Reply::error(404, "Note not found").into()
}

async fn edit_note(ctx: Ctx, Edited(body): Edited) -> Result<Json<Written>, Fail> {
    let me = &ctx.me()?.id;
    let community = guard::moderator(&ctx, ctx.param("slug"), me).await?;
    let (subject, id) = (ctx.param("userId"), ctx.param("noteId"));
    let sql = r#"select "authorId" from community_member_note
        where id = $1 and "communityId" = $2 and "subjectId" = $3 and "deletedAt" is null"#;
    let row = ctx.db.one("communityMemberNote.own", sql, &[&id, &community.id, &subject]).await?;
    let author: Option<String> = row.ok_or_else(no_note)?.try_get(0)?;
    if author.as_deref() != Some(me) {
        return Err(Reply::error(403, "Only the author can edit a note").into());
    }
    // The window is judged by the database's clock, in the statement that writes.
    let sql = r#"update community_member_note set body = $1, "editedAt" = now()
        where id = $2 and "communityId" = $3 and "authorId" = $4 and "deletedAt" is null
            and "createdAt" > now() - make_interval(secs => 900) returning id"#;
    if !there(&ctx, "communityMemberNote.edit", sql, &[&body, &id, &community.id, me]).await? {
        return Err(Reply::error(409, "Notes can only be edited for 15 minutes after they are written").into());
    }
    Ok(Json(Written { note: read_note(&ctx, id, me).await? }))
}

async fn remove_note(ctx: Ctx, (): ()) -> Result<Json<Done>, Fail> {
    let me = &ctx.me()?.id;
    let community = guard::moderator(&ctx, ctx.param("slug"), me).await?;
    let (subject, id) = (ctx.param("userId"), ctx.param("noteId"));
    let tx = ctx.db.begin().await?;
    let sql = r#"update community_member_note set "deletedAt" = $4, "deletedById" = $5
        where id = $1 and "communityId" = $2 and "subjectId" = $3 and "deletedAt" is null returning id"#;
    let args: [&dyn crate::db::Arg; 5] = [&id, &community.id, &subject, &At::now(), me];
    if tx.all("communityMemberNote.remove", sql, &args).await?.is_empty() {
        return Err(no_note());
    }
    let row = guard::Logged {
        community: &community.id,
        actor: me,
        action: "note_deleted",
        target_user: Some(subject),
        target_type: Some("member"),
        target_id: Some(subject),
        ..Default::default()
    };
    guard::log(&tx, row).await?;
    tx.commit().await?;
    Ok(Json(Done { success: true }))
}

struct Announced(String);

impl Input for Announced {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let body = zod::object(Some(given.body))?;
        Ok(Announced(zod::trimmed(body.get("body"), 1, 2000)?.to_owned()))
    }
}

#[derive(Serialize)]
struct Posted {
    announcement: Announcement,
}

async fn announce(ctx: Ctx, Announced(body): Announced) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let community = guard::find(&ctx, ctx.param("slug"), Some(me)).await?.ok_or_else(guard::not_found)?;
    if !community.may_moderate() {
        let why = "Only mods can post announcements";
        return Ok(Reply::code(403, "COMMUNITY_ANNOUNCE_MODS_ONLY", why));
    }
    let id = cuid();
    let now = At::now();
    let tx = ctx.db.begin().await?;
    let sql = r#"insert into community_announcement (id, "communityId", "authorId", body, "createdAt", "updatedAt")
        values ($1, $2, $3, $4, $5, $5)"#;
    let args: [&dyn crate::db::Arg; 5] = [&id, &community.id, me, &body, &now];
    tx.all("communityAnnouncement.create", sql, &args).await?;
    let logged = guard::Logged {
        community: &community.id,
        actor: me,
        action: "announcement_posted",
        target_type: Some("announcement"),
        target_id: Some(&id),
        ..Default::default()
    };
    guard::log(&tx, logged).await?;
    let sql = r#"select a.id, a.body, a."createdAt", u.name, u.handle, u.image
        from community_announcement a join "user" u on u.id = a."authorId" where a.id = $1"#;
    let row = tx.one("communityAnnouncement.byId", sql, &[&id]).await?;
    let made = announcement(&row.ok_or_else(|| Fail::broke("no announcement"))?)?;
    tx.commit().await?;
    Ok(Reply::json(&Posted { announcement: made })?.status(StatusCode::CREATED))
}

struct GivenRule {
    id: Option<String>,
    title: String,
    description: Option<String>,
}

struct SavedRules {
    rules: Vec<GivenRule>,
    require_agreement: bool,
}

fn given_rule(value: &Value) -> Result<GivenRule, Issue> {
    let value = zod::object(Some(value))?;
    let id = value.get("id").map(|id| zod::text(Some(id), 1, 64).map(str::to_owned)).transpose()?;
    let title = zod::trimmed(value.get("title"), 1, 60)?.to_owned();
    let description = value
        .get("description")
        .filter(|description| !description.is_null())
        .map(|description| zod::trimmed(Some(description), 0, 500))
        .transpose()?;
    let description = description.filter(|text| !text.is_empty()).map(str::to_owned);
    Ok(GivenRule { id, title, description })
}

impl Input for SavedRules {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let body = zod::object(Some(given.body))?;
        let rules = zod::array(body.get("rules"), 0, 15, given_rule)?;
        let agreed = body.get("requireAgreement");
        // `z.boolean()`, in Zod's words for what is none.
        let require_agreement = agreed.and_then(Value::as_bool).ok_or_else(|| {
            let found = match agreed {
                None => "undefined",
                Some(value) if value.is_null() => "null",
                Some(value) if value.as_array().is_some() => "array",
                Some(value) if value.as_object().is_some() => "object",
                Some(value) if value.as_str().is_some() => "string",
                Some(_) => "number",
            };
            Issue(format!("Invalid input: expected boolean, received {found}"))
        })?;
        Ok(SavedRules { rules, require_agreement })
    }
}

async fn save_rules(ctx: Ctx, saved: SavedRules) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let community = guard::moderator(&ctx, ctx.param("slug"), me).await?;
    let ids: Vec<String> = saved.rules.iter().filter_map(|rule| rule.id.clone()).collect();
    if ids.iter().enumerate().any(|(at, id)| ids[..at].contains(id)) {
        return Ok(Reply::error(400, "A rule appears twice"));
    }
    let tx = ctx.db.begin().await?;
    let sql = r#"select id from community_rule where "communityId" = $1"#;
    let known = tx.all("communityRule.ids", sql, &[&community.id]).await?;
    let known = known.iter().map(|row| Ok(row.try_get(0)?)).collect::<Result<Vec<String>, Fail>>()?;
    if ids.iter().any(|id| !known.contains(id)) {
        return Ok(Reply::error(400, "Rule not found"));
    }
    let sql = r#"delete from community_rule where "communityId" = $1 and not id = any($2)"#;
    tx.all("communityRule.deleteMany", sql, &[&community.id, &ids]).await?;
    let now = At::now();
    for (position, rule) in saved.rules.iter().enumerate() {
        let position = position as i32;
        match &rule.id {
            Some(id) => {
                let sql = r#"update community_rule set position = $2, title = $3, description = $4, "updatedAt" = $5
                    where id = $1 returning id"#;
                let args: [&dyn crate::db::Arg; 5] = [id, &position, &rule.title, &rule.description, &now];
                if tx.all("communityRule.update", sql, &args).await?.is_empty() {
                    return Err(Fail::broke("the rule is gone"));
                }
            }
            None => {
                let sql = r#"insert into community_rule (id, "communityId", position, title, description, "updatedAt")
                    values ($1, $2, $3, $4, $5, $6)"#;
                let args: [&dyn crate::db::Arg; 6] =
                    [&cuid(), &community.id, &position, &rule.title, &rule.description, &now];
                tx.all("communityRule.create", sql, &args).await?;
            }
        }
    }
    let sql = r#"update community set "rulesRequireAgreement" = $2 where id = $1 returning id"#;
    tx.all("community.setAgreement", sql, &[&community.id, &saved.require_agreement]).await?;
    let detail = Value::Object(vec![
        ("rules".to_owned(), Value::Number(saved.rules.len() as f64)),
        ("requireAgreement".to_owned(), Value::Bool(saved.require_agreement)),
    ]);
    let logged = guard::Logged {
        community: &community.id,
        actor: me,
        action: "rules_changed",
        detail: Some(detail),
        ..Default::default()
    };
    guard::log(&tx, logged).await?;
    tx.commit().await?;
    rules(ctx, ()).await
}

/// `csvCell`: what a spreadsheet would read as a formula is text, and what would break the line is quoted.
fn csv_cell(value: &str) -> String {
    let formula = value.starts_with(['=', '+', '-', '@', '\t', '\r']);
    let value = if formula { format!("'{value}") } else { value.to_owned() };
    if value.contains(['"', ',', '\n', '\r']) { format!("\"{}\"", value.replace('"', "\"\"")) } else { value }
}

async fn export_log(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let community = guard::moderator(&ctx, ctx.param("slug"), me).await?;
    // The deleted member's cells are empty; a handle first, else the name.
    let sql = r#"select m."createdAt", coalesce(a.handle, a.name, ''), m.action, coalesce(t.handle, t.name, ''),
            coalesce(m."targetType", ''), coalesce(m."targetId", ''), coalesce(m."ruleTitle", ''),
            coalesce(m.reason, '')
        from community_mod_action m
        left join "user" a on a.id = m."actorId"
        left join "user" t on t.id = m."targetUserId"
        where m."communityId" = $1 and m."createdAt" >= $2
        order by m."createdAt" desc, m.id desc limit 20000"#;
    let since = At::now().plus(-365 * js::DAY);
    let rows = ctx.db.all("communityModAction.export", sql, &[&community.id, &since]).await?;
    let mut csv = String::from("time,moderator,action,target_member,target_type,target_id,rule,reason");
    for row in &rows {
        let at: At = row.try_get(0)?;
        let action: String = row.try_get(2)?;
        let known = [&CONTENT_ACTIONS[..], &MEMBER_ACTIONS, &SETTING_ACTIONS];
        let known = known.iter().any(|list| list.contains(&action.as_str()));
        let action = if known { action } else { "settings_changed".to_owned() };
        let stamp = js::stringify(&at)?;
        let stamp = String::from_utf8_lossy(&stamp).trim_matches('"').to_owned();
        let mut cells = vec![stamp, row.try_get(1)?, action];
        for column in 3..8 {
            cells.push(row.try_get(column)?);
        }
        csv.push_str("\r\n");
        csv.push_str(&cells.iter().map(|cell| csv_cell(cell)).collect::<Vec<_>>().join(","));
    }
    csv.push_str("\r\n");
    let disposition = format!("attachment; filename=\"{}-moderation-log.csv\"", community.slug);
    let mut reply = Reply::empty(200)
        .header(http::header::CONTENT_TYPE, "text/csv; charset=utf-8")
        .header(http::header::CONTENT_DISPOSITION, &disposition)
        .header(http::header::CACHE_CONTROL, "private, no-store");
    reply.body = csv.into();
    Ok(reply)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_log_cursor_is_read_or_is_the_top() {
        assert_eq!(log_cursor("1000.7"), Some((At(1000), "7".to_owned())));
        for top in ["", "7", "1.2.3", "a.1", "9999999999999999.1", "12345678901234567.1"] {
            assert_eq!(log_cursor(top), None, "{top}");
        }
    }

    #[test]
    fn a_queue_item_names_no_reporter() {
        let payload = |json: &str| Value::parse(json.as_bytes()).unwrap();
        let report = payload(r#"{"ruleId":"r","keys":["a","b"]}"#);
        assert_eq!(reporter_count(&report), Some(Value::Number(2.0)));
        assert_eq!(reporter_count(&payload(r#"{"keys":[]}"#)), None);
        assert!(cited_rule(&payload(r#"{"cited":{"title":"t"}}"#)).is_none());
    }

    #[test]
    fn a_cell_is_no_formula() {
        assert_eq!(csv_cell("=1+1"), "'=1+1");
        assert_eq!(csv_cell("a \"b\""), "\"a \"\"b\"\"\"");
    }

    #[test]
    fn each_id_is_asked_once() {
        assert_eq!(id_list(" a,b,,a , c"), ["a", "b", "c"]);
    }
}
