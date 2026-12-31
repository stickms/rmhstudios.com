//! What a community's moderators see and do (`lib/communities/bans.server.ts`, `modlog.server.ts`,
//! `automod.server.ts`, `member-notes.server.ts`, `invites.server.ts`, `join-requests.server.ts`,
//! `recurring.server.ts`, `lib/safety/macros.server.ts`). Every one asks first who the reader is in the community.

use std::collections::HashMap;

use http::{Method, StatusCode, header};
use serde::Serialize;
use tokio_postgres::Row;

use super::community_guard::{self as guard, not_found};
use crate::db::{Arg, Sql, Tx};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At, DAY, Json as Any};
use crate::limit::{Limit, READ, WRITE};
use crate::people::{self, Person};
use crate::reply::{Json, Reply};
use crate::valid;

pub fn endpoints() -> Vec<Endpoint> {
    let export = Limit::new("community-modlog-export", 10.0, 60_000);
    vec![
        endpoint(Method::GET, "/api/communities/$slug/bans", bans).limit(READ),
        endpoint(Method::GET, "/api/communities/$slug/my-standing", my_standing).limit(READ),
        endpoint(Method::GET, "/api/communities/$slug/macros", macros).limit(READ),
        endpoint(Method::POST, "/api/communities/$slug/macros", add_macro).limit(WRITE),
        endpoint(Method::DELETE, "/api/communities/$slug/macros", delete_macro).limit(WRITE),
        endpoint(Method::GET, "/api/communities/$slug/modqueue", modqueue).limit(READ),
        endpoint(Method::GET, "/api/communities/$slug/modlog", modlog).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::GET, "/api/communities/$slug/modlog/export", modlog_export).limit(export),
        endpoint(Method::GET, "/api/communities/$slug/notes/$userId", notes).limit(READ),
        endpoint(Method::POST, "/api/communities/$slug/notes/$userId", add_note).limit(WRITE),
        endpoint(Method::PATCH, "/api/communities/$slug/notes/$userId/$noteId", edit_note).limit(WRITE),
        endpoint(Method::DELETE, "/api/communities/$slug/notes/$userId/$noteId", delete_note).limit(WRITE),
        endpoint(Method::GET, "/api/communities/$slug/notes/counts", note_counts).limit(READ),
        endpoint(Method::GET, "/api/communities/$slug/invites", invites).limit(READ),
        endpoint(Method::GET, "/api/communities/$slug/join-requests", join_requests).limit(READ),
        endpoint(Method::GET, "/api/communities/$slug/recurring", recurring).limit(READ),
        endpoint(Method::GET, "/api/communities/$slug/onboarding", onboarding).limit(READ),
    ]
}

/// `userChipSelect`, as it is passed through.
#[derive(Clone, Serialize)]
pub struct Chip {
    pub id: String,
    pub handle: Option<String>,
    pub name: Option<String>,
    pub image: Option<String>,
}

/// Somebody by id, name and handle.
#[derive(Clone, Serialize)]
pub struct Named {
    id: String,
    name: Option<String>,
    handle: Option<String>,
}

/// The members of these ids, by id.
async fn named(ctx: &Ctx, ids: &[String]) -> Result<HashMap<String, Named>, Fail> {
    if ids.is_empty() {
        return Ok(HashMap::new());
    }
    let sql = r#"select id, name, handle from "user" where id = any($1)"#;
    let rows = ctx.db.all("user.chips", sql, &[&ids]).await?;
    rows.iter()
        .map(|row| {
            let user = Named { id: row.try_get(0)?, name: row.try_get(1)?, handle: row.try_get(2)? };
            Ok((user.id.clone(), user))
        })
        .collect()
}

/// `logModAction`, in the transaction that does what it records.
struct Action<'a> {
    community: &'a str,
    actor: &'a str,
    action: &'static str,
    target_user: Option<&'a str>,
    target_type: &'static str,
    target: &'a str,
}

async fn log(tx: &Tx, action: Action<'_>) -> Result<(), Fail> {
    let sql = r#"insert into community_mod_action ("communityId", "actorId", action, "targetUserId", "targetType",
            "targetId") values ($1, $2, $3, $4, $5, $6)"#;
    let target = js::head(action.target, 64);
    let args: [&dyn Arg; 6] =
        [&action.community, &action.actor, &action.action, &action.target_user, &action.target_type, &target];
    tx.all("communityModAction.log", sql, &args).await?;
    Ok(())
}

// --- bans -------------------------------------------------------------------

struct Past(bool);

impl Input for Past {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Past(given.query.one_of("status", &["active", "past"])? == Some("past")))
    }
}

#[derive(Serialize)]
struct Sanctions {
    sanctions: Vec<Sanction>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Sanction {
    id: String,
    kind: &'static str,
    ends_at: Option<At>,
    created_at: At,
    lifted_at: Option<At>,
    reason: Option<String>,
    rule_title: Option<String>,
    member: Option<Named>,
    moderator: Option<Named>,
}

fn kind(kind: &str) -> &'static str {
    if kind == "ban" { "ban" } else { "timeout" }
}

async fn bans(ctx: Ctx, Past(past): Past) -> Result<Json<Sanctions>, Fail> {
    let community = guard::moderator(&ctx).await?;
    let (which, most) = if past {
        (r#"(b."liftedAt" is not null or b."endsAt" <= $2)"#, 100)
    } else {
        (r#"b."liftedAt" is null and (b."endsAt" is null or b."endsAt" > $2)"#, 200)
    };
    let sql = format!(
        r#"select b.id, b.kind, b."endsAt", b."createdAt", b."liftedAt", b.reason,
            (select r.title from community_rule r where r.id = b."ruleId" and r."communityId" = b."communityId"),
            u.id, u.name, u.handle, m.id, m.name, m.handle
        from community_ban b
        left join "user" u on u.id = b."userId"
        left join "user" m on m.id = b."createdById"
        where b."communityId" = $1 and {which}
        order by b."createdAt" desc, b.id limit {most}"#
    );
    let rows = ctx.db.all("communityBan.list", &sql, &[&community.id, &At::now()]).await?;
    let person = |row: &Row, at: usize| -> Result<Option<Named>, Fail> {
        let id: Option<String> = row.try_get(at)?;
        id.map(|id| Ok(Named { id, name: row.try_get(at + 1)?, handle: row.try_get(at + 2)? })).transpose()
    };
    let sanction = |row: &Row| {
        Ok(Sanction {
            id: row.try_get(0)?,
            kind: kind(row.try_get(1)?),
            ends_at: row.try_get(2)?,
            created_at: row.try_get(3)?,
            lifted_at: row.try_get(4)?,
            reason: row.try_get(5)?,
            rule_title: row.try_get(6)?,
            member: person(row, 7)?,
            moderator: person(row, 10)?,
        })
    };
    Ok(Json(Sanctions { sanctions: rows.iter().map(sanction).collect::<Result<_, Fail>>()? }))
}

#[derive(Serialize)]
struct Standing {
    standing: Option<Mine>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Mine {
    kind: &'static str,
    ends_at: Option<At>,
}

async fn my_standing(ctx: Ctx, (): ()) -> Result<Json<Standing>, Fail> {
    let community = guard::community(&ctx).await?;
    let sql = r#"select kind, "endsAt" from community_ban where "communityId" = $1 and "userId" = $2
        and "liftedAt" is null and ("endsAt" is null or "endsAt" > $3) order by "createdAt" desc limit 1"#;
    let row = ctx.db.one("communityBan.active", sql, &[&community.id, &ctx.me()?.id, &At::now()]).await?;
    let standing =
        row.map(|row| Ok::<_, Fail>(Mine { kind: kind(row.try_get(0)?), ends_at: row.try_get(1)? })).transpose()?;
    Ok(Json(Standing { standing }))
}

// --- macros -----------------------------------------------------------------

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
    let community = guard::moderator(&ctx).await?;
    let sql =
        r#"select id, title, body from mod_macro where "communityId" = $1 order by "createdAt" desc, id limit 50"#;
    let rows = ctx.db.all("modMacro.list", sql, &[&community.id]).await?;
    let item = |row: &Row| Ok(Macro { id: row.try_get(0)?, title: row.try_get(1)?, body: row.try_get(2)? });
    Ok(Json(Macros { items: rows.iter().map(item).collect::<Result<_, Fail>>()? }))
}

struct NewMacro {
    title: String,
    body: String,
}

impl Input for NewMacro {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = valid::object(given.body)?;
        Ok(NewMacro {
            title: fields.must("title", valid::trimmed(1..=80))?.to_owned(),
            body: fields.must("body", valid::trimmed(1..=1000))?.to_owned(),
        })
    }
}

async fn add_macro(ctx: Ctx, asked: NewMacro) -> Result<Reply, Fail> {
    let community = guard::moderator(&ctx).await?;
    let sql = r#"select count(*) from mod_macro where "communityId" = $1"#;
    let held = ctx.db.one("modMacro.count", sql, &[&community.id]).await?;
    if held.map(|row| row.try_get::<_, i64>(0)).transpose()?.unwrap_or(0) >= 50 {
        return Err(Reply::code(409, "COMMUNITY_MACRO_LIMIT", "Macro limit reached").into());
    }
    let item = Macro { id: id::cuid(), title: asked.title, body: asked.body };
    let sql = r#"insert into mod_macro (id, "communityId", "createdById", title, body) values ($1, $2, $3, $4, $5)"#;
    ctx.db.all("modMacro.create", sql, &[&item.id, &community.id, &ctx.me()?.id, &item.title, &item.body]).await?;
    Ok(Reply::json(&item)?.status(StatusCode::CREATED))
}

struct MacroId(String);

impl Input for MacroId {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let id = given.query.text("id", 1..=40)?.ok_or(Invalid::Query)?;
        Ok(MacroId(id.to_owned()))
    }
}

#[derive(Serialize)]
struct Success {
    success: bool,
}

async fn delete_macro(ctx: Ctx, MacroId(macro_id): MacroId) -> Result<Reply, Fail> {
    let community = guard::moderator(&ctx).await?;
    let sql = r#"delete from mod_macro where id = $1 and "communityId" = $2 returning id"#;
    let gone = !ctx.db.all("modMacro.delete", sql, &[&macro_id, &community.id]).await?.is_empty();
    let status = if gone { StatusCode::OK } else { StatusCode::NOT_FOUND };
    Ok(Reply::json(&Success { success: gone })?.status(status))
}

// --- the queue --------------------------------------------------------------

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
struct Cited {
    position: f64,
    title: String,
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
    reporters: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cited_rule: Option<Cited>,
    status: String,
    created_at: At,
    author: Person,
}

/// `reporterCount`: of a payload that is a report's.
fn reporters(payload: Option<&Any>) -> Option<f64> {
    let payload = payload?;
    payload.get("ruleId")?.as_str()?;
    let keys = payload.get("keys")?.as_array()?;
    Some(payload.get("reporters").and_then(Any::as_f64).unwrap_or(keys.len() as f64))
}

/// `citedRule`.
fn cited(payload: Option<&Any>) -> Option<Cited> {
    let cited = payload?.get("cited")?;
    Some(Cited { position: cited.get("position")?.as_f64()?, title: cited.get("title")?.as_str()?.to_owned() })
}

async fn modqueue(ctx: Ctx, View(log): View) -> Result<Json<Queue>, Fail> {
    let community = guard::moderator(&ctx).await?;
    let which = if log { "<>" } else { "=" };
    let sql = format!(
        r#"select id, "entityType", "entityId", "postId", action, "ruleName", snapshot, payload, status, "createdAt",
            "authorId"
        from community_mod_item where "communityId" = $1 and status {which} 'PENDING'
        order by "createdAt" desc, id limit 50"#
    );
    let rows = ctx.db.all("communityModItem.list", &sql, &[&community.id]).await?;
    let authors =
        people::fresh(&ctx, &rows.iter().map(|row| row.try_get(10)).collect::<Result<Vec<String>, _>>()?).await?;
    let item = |row: &Row| {
        let action: String = row.try_get(4)?;
        let payload: Option<Any> = row.try_get(7)?;
        let author: String = row.try_get(10)?;
        Ok(Item {
            id: row.try_get(0)?,
            entity_type: row.try_get(1)?,
            entity_id: row.try_get(2)?,
            post_id: row.try_get(3)?,
            reporters: reporters(payload.as_ref()).filter(|_| action == "report"),
            action,
            rule_name: row.try_get(5)?,
            snapshot: row.try_get(6)?,
            cited_rule: cited(payload.as_ref()),
            status: row.try_get(8)?,
            created_at: row.try_get(9)?,
            author: authors.get(&author).map_or_else(|| Person::nameless(&author), |person| (**person).clone()),
        })
    };
    Ok(Json(Queue { items: rows.iter().map(item).collect::<Result<_, Fail>>()? }))
}

// --- the log ----------------------------------------------------------------

const CONTENT: &[&str] = &[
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
const MEMBERS: &[&str] = &[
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
const SETTINGS: &[&str] = &[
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
/// What members see of the log when it is public.
const PUBLIC: &[&str] = &[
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
const PAGE: usize = 50;

fn is_action(action: &str) -> bool {
    [CONTENT, MEMBERS, SETTINGS].iter().any(|group| group.contains(&action))
}

struct LogQuery {
    public: bool,
    group: Option<&'static str>,
    actor: Option<String>,
    cursor: Option<String>,
}

impl Input for LogQuery {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let query = given.query;
        let digits = |text: &str, most| (1..=most).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_digit());
        let cursor = query.last("cursor");
        if cursor.is_some_and(|cursor| {
            let (time, id) = cursor.split_once('.').map_or((cursor, None), |(time, id)| (time, Some(id)));
            !digits(time, 18) || id.is_some_and(|id| !digits(id, 19))
        }) {
            return Err(Invalid::Query);
        }
        Ok(LogQuery {
            public: query.one_of("scope", &["public", "full"])? == Some("public"),
            group: query.one_of("group", &["content", "members", "settings"])?,
            actor: query.text("actor", 1..=64)?.map(str::to_owned),
            cursor: cursor.map(str::to_owned),
        })
    }
}

/// `decodeModLogCursor`: `<ms>.<id>`. Anything else starts from the top.
fn decode(cursor: Option<&str>) -> Result<Option<(At, i64)>, Fail> {
    let Some((time, id)) = cursor.and_then(|cursor| cursor.split_once('.')) else { return Ok(None) };
    if time.len() > 16 {
        return Ok(None);
    }
    let (Ok(time), Ok(id)) = (time.parse::<i64>(), id.parse::<i64>()) else {
        return Err(Fail::broke("a cursor's id is no bigint"));
    };
    // No `Date`: from the top. Past the year 9999 it is nothing anybody was given.
    if time > 8_640_000_000_000_000 {
        return Ok(None);
    }
    if time > 253_402_300_799_999 {
        return Err(Fail::Node);
    }
    Ok(Some((At(time), id)))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    id: String,
    action: String,
    actor: Option<Named>,
    target_user: Option<Named>,
    target_type: Option<String>,
    target_id: Option<String>,
    rule_title: Option<String>,
    reason: Option<String>,
    detail: Option<Any>,
    created_at: At,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Full {
    scope: &'static str,
    entries: Vec<Entry>,
    next_cursor: Option<String>,
    moderators: Vec<Named>,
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

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Public {
    scope: &'static str,
    entries: Vec<PublicEntry>,
    next_cursor: Option<String>,
}

/// A row of the log with the ids of who did it and to whom.
struct Logged {
    actor: Option<String>,
    target_user: Option<String>,
    at: At,
    id: i64,
    entry: Entry,
}

fn logged(row: &Row) -> Result<Logged, Fail> {
    let (id, at): (i64, At) = (row.try_get(0)?, row.try_get(9)?);
    Ok(Logged {
        actor: row.try_get(2)?,
        target_user: row.try_get(3)?,
        at,
        id,
        entry: Entry {
            id: id.to_string(),
            action: row.try_get(1)?,
            actor: None,
            target_user: None,
            target_type: row.try_get(4)?,
            target_id: row.try_get(5)?,
            rule_title: row.try_get(6)?,
            reason: row.try_get(7)?,
            detail: row.try_get::<_, Option<Any>>(8)?.filter(|detail| detail.as_object().is_some()),
            created_at: at,
        },
    })
}

const ENTRY: &str = r#"select id, action, "actorId", "targetUserId", "targetType", "targetId", "ruleTitle", reason,
    detail, "createdAt" from community_mod_action where "#;

/// The entries with their people.
async fn with_people(ctx: &Ctx, rows: Vec<Logged>) -> Result<Vec<Logged>, Fail> {
    let mut ids: Vec<String> =
        rows.iter().flat_map(|row| [row.actor.clone(), row.target_user.clone()]).flatten().collect();
    ids.sort();
    ids.dedup();
    let users = named(ctx, &ids).await?;
    let user = |id: &Option<String>| id.as_ref().and_then(|id| users.get(id).cloned());
    Ok(rows
        .into_iter()
        .map(|mut row| {
            row.entry.actor = user(&row.actor);
            row.entry.target_user = user(&row.target_user);
            row
        })
        .collect())
}

async fn modlog(ctx: Ctx, asked: LogQuery) -> Result<Reply, Fail> {
    let at = decode(asked.cursor.as_deref())?;
    if asked.public {
        let community = guard::readable(&ctx).await?;
        let sql = r#"select "publicModLog" from community where id = $1"#;
        let row = ctx.db.one("community.publicModLog", sql, &[&community.id]).await?;
        if !row.map(|row| row.try_get::<_, bool>(0)).transpose()?.unwrap_or(false) {
            return Err(not_found());
        }
        let mut sql = Sql::new(ENTRY);
        let (id, public) = (sql.arg(community.id), sql.arg(PUBLIC.to_vec()));
        sql.push(&format!(r#""communityId" = {id} and action = any({public})"#));
        if let Some((at, id)) = at {
            let (at, id) = (sql.arg(at), sql.arg(id));
            sql.push(&format!(r#" and ("createdAt", id) < ({at}, {id})"#));
        }
        // An event's row is public only while the event is.
        sql.push(&format!(
            r#" and (action <> all(array['event_hosted', 'event_cancelled'])
                or exists (select 1 from event e where e.id = "targetId" and e.visibility = 'PUBLIC'))
            order by "createdAt" desc, id desc limit {}"#,
            PAGE + 1
        ));
        let rows = sql.all(&ctx.db, "communityModAction.public").await?;
        let rows = rows.iter().map(logged).collect::<Result<Vec<_>, _>>()?;
        let next = (rows.len() > PAGE).then(|| format!("{}.{}", rows[PAGE - 1].at.0, rows[PAGE - 1].id));
        let public = |row: Logged| {
            let entry = row.entry;
            PublicEntry {
                id: entry.id,
                action: entry.action,
                target_type: if entry.target_type.as_deref() == Some("comment") { "comment" } else { "post" },
                rule_title: entry.rule_title,
                reason: entry.reason,
                created_at: entry.created_at,
            }
        };
        let entries = rows.into_iter().take(PAGE).map(public).collect();
        return Reply::json(&Public { scope: "public", entries, next_cursor: next });
    }
    if ctx.member().is_none() {
        return Err(Reply::error(401, "Sign in required").into());
    }
    let community = guard::moderator(&ctx).await?;
    let mut sql = Sql::new(ENTRY);
    let id = sql.arg(community.id.clone());
    sql.push(&format!(r#""communityId" = {id}"#));
    if let Some(group) = asked.group {
        let actions = sql.arg(match group {
            "content" => CONTENT.to_vec(),
            "members" => MEMBERS.to_vec(),
            _ => SETTINGS.to_vec(),
        });
        sql.push(&format!(" and action = any({actions})"));
    }
    if let Some(actor) = asked.actor {
        let actor = sql.arg(actor);
        sql.push(&format!(r#" and "actorId" = {actor}"#));
    }
    if let Some((at, id)) = at {
        let (at, id) = (sql.arg(at), sql.arg(id));
        sql.push(&format!(r#" and ("createdAt" < {at} or "createdAt" = {at} and id < {id})"#));
    }
    sql.push(&format!(r#" order by "createdAt" desc, id desc limit {}"#, PAGE + 1));
    let rows = sql.all(&ctx.db, "communityModAction.full").await?;
    let mut rows = rows.iter().map(logged).collect::<Result<Vec<_>, _>>()?;
    let next = (rows.len() > PAGE).then(|| format!("{}.{}", rows[PAGE - 1].at.0, rows[PAGE - 1].id));
    rows.truncate(PAGE);
    let rows = with_people(&ctx, rows).await?;
    // Who can be filtered by, on the first page.
    let moderators = if at.is_some() {
        Vec::new()
    } else {
        let sql = r#"select u.id, u.name, u.handle from community_member m join "user" u on u.id = m."userId"
            where m."communityId" = $1 and m.role::text in ('MOD', 'ADMIN') order by m.id limit 100"#;
        let rows = ctx.db.all("communityMember.moderators", sql, &[&community.id]).await?;
        rows.iter()
            .map(|row| Ok(Named { id: row.try_get(0)?, name: row.try_get(1)?, handle: row.try_get(2)? }))
            .collect::<Result<Vec<_>, Fail>>()?
    };
    let entries = rows.into_iter().map(|row| row.entry).filter(|entry| is_action(&entry.action)).collect();
    Reply::json(&Full { scope: "full", entries, next_cursor: next, moderators })
}

/// `csvCell`: quoted where it must be, and no formula to a spreadsheet.
fn cell(value: &str) -> String {
    let value =
        if value.starts_with(['=', '+', '-', '@', '\t', '\r']) { format!("'{value}") } else { value.to_owned() };
    if value.contains(['"', ',', '\n', '\r']) { format!("\"{}\"", value.replace('"', "\"\"")) } else { value }
}

async fn modlog_export(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let community = guard::moderator(&ctx).await?;
    let sql =
        format!(r#"{ENTRY} "communityId" = $1 and "createdAt" >= $2 order by "createdAt" desc, id desc limit 20000"#);
    let since = At::now().plus(-365 * DAY);
    let rows = ctx.db.all("communityModAction.export", &sql, &[&community.id, &since]).await?;
    let rows = with_people(&ctx, rows.iter().map(logged).collect::<Result<_, _>>()?).await?;
    let handle = |user: &Option<Named>| {
        user.as_ref().and_then(|user| user.handle.clone().or_else(|| user.name.clone())).unwrap_or_default()
    };
    let mut csv = "time,moderator,action,target_member,target_type,target_id,rule,reason\r\n".to_owned();
    for Logged { entry, .. } in rows {
        let action = if is_action(&entry.action) { entry.action.as_str() } else { "settings_changed" };
        let cells = [
            entry.created_at.to_string(),
            handle(&entry.actor),
            action.to_owned(),
            handle(&entry.target_user),
            entry.target_type.unwrap_or_default(),
            entry.target_id.unwrap_or_default(),
            entry.rule_title.unwrap_or_default(),
            entry.reason.unwrap_or_default(),
        ];
        csv.push_str(&cells.map(|value| cell(&value)).join(","));
        csv.push_str("\r\n");
    }
    let mut reply = Reply::error(200, "");
    reply.body = csv.into();
    Ok(reply
        .header(header::CONTENT_TYPE, "text/csv; charset=utf-8")
        .header(header::CONTENT_DISPOSITION, &format!("attachment; filename=\"{}-moderation-log.csv\"", community.slug))
        .header(header::CACHE_CONTROL, "private, no-store"))
}

// --- notes ------------------------------------------------------------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Note {
    id: String,
    subject_id: String,
    author: Option<Named>,
    body: String,
    ban_id: Option<String>,
    mod_item_id: Option<String>,
    created_at: At,
    edited_at: Option<At>,
    can_edit: bool,
}

/// How long its author may change a note.
const EDIT_WINDOW: i64 = 15 * 60 * 1000;

const NOTE: &str = r#"id, "subjectId", "authorId", body, "banId", "modItemId", "createdAt", "editedAt""#;

async fn dtos(ctx: &Ctx, rows: Vec<Row>, viewer: &str) -> Result<Vec<Note>, Fail> {
    let mut ids: Vec<String> = Vec::new();
    for row in &rows {
        ids.extend(row.try_get::<_, Option<String>>(2)?);
    }
    ids.sort();
    ids.dedup();
    let authors = named(ctx, &ids).await?;
    let now = At::now();
    rows.iter()
        .map(|row| {
            let author: Option<String> = row.try_get(2)?;
            let created: At = row.try_get(6)?;
            Ok(Note {
                id: row.try_get(0)?,
                subject_id: row.try_get(1)?,
                author: author.as_ref().and_then(|id| authors.get(id).cloned()),
                body: row.try_get(3)?,
                ban_id: row.try_get(4)?,
                mod_item_id: row.try_get(5)?,
                created_at: created,
                edited_at: row.try_get(7)?,
                can_edit: author.as_deref() == Some(viewer) && now.0 - created.0 <= EDIT_WINDOW,
            })
        })
        .collect()
}

#[derive(Serialize)]
struct Notes {
    notes: Vec<Note>,
}

#[derive(Serialize)]
struct OneNote {
    note: Note,
}

async fn notes(ctx: Ctx, (): ()) -> Result<Json<Notes>, Fail> {
    let community = guard::moderator(&ctx).await?;
    let sql = format!(
        r#"select {NOTE} from community_member_note where "communityId" = $1 and "subjectId" = $2
        and "deletedAt" is null order by "createdAt" desc, id limit 50"#
    );
    let rows = ctx.db.all("communityMemberNote.list", &sql, &[&community.id, &ctx.param("userId")]).await?;
    Ok(Json(Notes { notes: dtos(&ctx, rows, &ctx.me()?.id).await? }))
}

struct NewNote {
    body: String,
    ban: Option<String>,
    item: Option<String>,
}

impl Input for NewNote {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = valid::object(given.body)?;
        let id = |name| fields.maybe(name, valid::text(1..=64)).map(|id| id.map(str::to_owned));
        Ok(NewNote {
            body: fields.must("body", valid::trimmed(1..=500))?.to_owned(),
            ban: id("banId")?,
            item: id("modItemId")?,
        })
    }
}

async fn add_note(ctx: Ctx, asked: NewNote) -> Result<Reply, Fail> {
    let community = guard::moderator(&ctx).await?;
    let (subject, me) = (ctx.param("userId").to_owned(), ctx.me()?.id.clone());
    let found = ctx.db.one("user.exists", r#"select 1 from "user" where id = $1"#, &[&subject]).await?;
    if found.is_none() {
        return Err(Reply::error(404, "Member not found").into());
    }
    if let Some(ban) = &asked.ban {
        let sql = r#"select 1 from community_ban where id = $1 and "communityId" = $2 and "userId" = $3"#;
        if ctx.db.one("communityBan.ofMember", sql, &[ban, &community.id, &subject]).await?.is_none() {
            return Err(Reply::error(400, "Sanction not found").into());
        }
    }
    if let Some(item) = &asked.item {
        let sql = r#"select 1 from community_mod_item where id = $1 and "communityId" = $2 and "authorId" = $3"#;
        if ctx.db.one("communityModItem.ofMember", sql, &[item, &community.id, &subject]).await?.is_none() {
            return Err(Reply::error(400, "Queue item not found").into());
        }
    }
    let tx = ctx.db.begin().await?;
    let key = format!("community-note:{}:{subject}", community.id);
    tx.all("lockKey", "select pg_advisory_xact_lock(hashtext($1))::text", &[&key]).await?;
    let sql = r#"select count(*) from community_member_note
        where "communityId" = $1 and "subjectId" = $2 and "deletedAt" is null"#;
    let live = tx.one("communityMemberNote.count", sql, &[&community.id, &subject]).await?;
    if live.map(|row| row.try_get::<_, i64>(0)).transpose()?.unwrap_or(0) >= 50 {
        return Err(Reply::error(409, "A member can have at most 50 notes").into());
    }
    let sql = format!(
        r#"insert into community_member_note (id, "communityId", "subjectId", "authorId", body, "banId", "modItemId")
        values ($1, $2, $3, $4, $5, $6, $7) returning {NOTE}"#
    );
    let args: [&dyn Arg; 7] = [&id::cuid(), &community.id, &subject, &me, &asked.body, &asked.ban, &asked.item];
    let rows = tx.all("communityMemberNote.create", &sql, &args).await?;
    tx.commit().await?;
    let note = dtos(&ctx, rows, &me).await?.pop().ok_or_else(|| Fail::broke("no note was made"))?;
    Ok(Reply::json(&OneNote { note })?.status(StatusCode::CREATED))
}

struct NoteBody(String);

impl Input for NoteBody {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(NoteBody(valid::object(given.body)?.must("body", valid::trimmed(1..=500))?.to_owned()))
    }
}

async fn edit_note(ctx: Ctx, NoteBody(body): NoteBody) -> Result<Json<OneNote>, Fail> {
    let community = guard::moderator(&ctx).await?;
    let (note, subject, me) = (ctx.param("noteId").to_owned(), ctx.param("userId").to_owned(), ctx.me()?.id.clone());
    let sql = r#"select "authorId" from community_member_note
        where id = $1 and "communityId" = $2 and "subjectId" = $3 and "deletedAt" is null"#;
    let Some(row) = ctx.db.one("communityMemberNote.find", sql, &[&note, &community.id, &subject]).await? else {
        return Err(Reply::error(404, "Note not found").into());
    };
    if row.try_get::<_, Option<String>>(0)?.as_deref() != Some(&me) {
        return Err(Reply::error(403, "Only the author can edit a note").into());
    }
    // Judged by the database's clock in the statement that writes.
    let sql = format!(
        r#"update community_member_note set body = $1, "editedAt" = now()
        where id = $2 and "communityId" = $3 and "authorId" = $4 and "deletedAt" is null
            and "createdAt" > now() - make_interval(secs => 900) returning {NOTE}"#
    );
    let rows = ctx.db.all("communityMemberNote.edit", &sql, &[&body, &note, &community.id, &me]).await?;
    let Some(note) = dtos(&ctx, rows, &me).await?.pop() else {
        return Err(Reply::error(409, "Notes can only be edited for 15 minutes after they are written").into());
    };
    Ok(Json(OneNote { note }))
}

async fn delete_note(ctx: Ctx, (): ()) -> Result<Json<Success>, Fail> {
    let community = guard::moderator(&ctx).await?;
    let (note, subject, me) = (ctx.param("noteId"), ctx.param("userId"), ctx.me()?.id.as_str());
    let tx = ctx.db.begin().await?;
    let sql = r#"update community_member_note set "deletedAt" = $1, "deletedById" = $2
        where id = $3 and "communityId" = $4 and "subjectId" = $5 and "deletedAt" is null returning id"#;
    let claimed = tx.all("communityMemberNote.delete", sql, &[&At::now(), &me, &note, &community.id, &subject]).await?;
    if claimed.is_empty() {
        return Err(Reply::error(404, "Note not found").into());
    }
    let action = Action {
        community: &community.id,
        actor: me,
        action: "note_deleted",
        target_user: Some(subject),
        target_type: "member",
        target: subject,
    };
    log(&tx, action).await?;
    tx.commit().await?;
    Ok(Json(Success { success: true }))
}

/// `parseIdList`.
fn id_list(raw: &str) -> Vec<&str> {
    let mut ids: Vec<&str> = Vec::new();
    for id in raw.split(',').map(js::trim).filter(|id| !id.is_empty()) {
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    ids
}

struct Counted(Vec<String>);

impl Input for Counted {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let raw = given.query.text("userIds", 1..=3500)?.ok_or(Invalid::Query)?;
        let ids = id_list(raw);
        if ids.is_empty() || ids.len() > 50 || ids.iter().any(|id| js::len(id) > 64) {
            return Err(Invalid::Query);
        }
        Ok(Counted(ids.into_iter().map(str::to_owned).collect()))
    }
}

#[derive(Serialize)]
struct Counts {
    counts: Any,
}

async fn note_counts(ctx: Ctx, Counted(mut ids): Counted) -> Result<Json<Counts>, Fail> {
    let community = guard::moderator(&ctx).await?;
    let sql = r#"select "subjectId", count(*) from community_member_note
        where "communityId" = $1 and "subjectId" = any($2) and "deletedAt" is null group by "subjectId""#;
    let rows = ctx.db.all("communityMemberNote.counts", sql, &[&community.id, &ids]).await?;
    let mut held: HashMap<String, i64> = HashMap::new();
    for row in &rows {
        held.insert(row.try_get(0)?, row.try_get(1)?);
    }
    // An object's keys that are numbers come first, smallest first.
    let index = |id: &String| id.parse::<u32>().ok().filter(|n| *n != u32::MAX && n.to_string() == *id);
    ids.sort_by_key(|id| index(id).map_or((1, 0), |n| (0, n)));
    let counts = ids.into_iter().map(|id| {
        let count = held.get(&id).copied().unwrap_or(0) as f64;
        (id, Any::Number(count))
    });
    Ok(Json(Counts { counts: Any::Object(counts.collect()) }))
}

// --- invites and requests ---------------------------------------------------

#[derive(Serialize)]
struct Invites {
    invites: Vec<Invite>,
}

#[derive(Serialize)]
struct Maker {
    id: String,
    name: Option<String>,
    handle: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Invite {
    id: String,
    code: String,
    max_uses: Option<i32>,
    uses: i32,
    expires_at: Option<At>,
    created_at: At,
    created_by: Maker,
    state: &'static str,
}

async fn invites(ctx: Ctx, (): ()) -> Result<Json<Invites>, Fail> {
    let community = guard::moderator(&ctx).await?;
    let sql = r#"select i.id, i.code, i."maxUses", i.uses, i."expiresAt", i."createdAt", u.id, u.name, u.handle
        from community_invite i join "user" u on u.id = i."createdById"
        where i."communityId" = $1 and i."revokedAt" is null order by i.id desc limit 100"#;
    let rows = ctx.db.all("communityInvite.list", sql, &[&community.id]).await?;
    let now = At::now();
    let invite = |row: &Row| {
        let (max_uses, uses, expires): (Option<i32>, i32, Option<At>) =
            (row.try_get(2)?, row.try_get(3)?, row.try_get(4)?);
        let state = if expires.is_some_and(|at| at <= now) {
            "expired"
        } else if max_uses.is_some_and(|most| uses >= most) {
            "exhausted"
        } else {
            "active"
        };
        Ok(Invite {
            id: row.try_get::<_, i64>(0)?.to_string(),
            code: row.try_get(1)?,
            max_uses,
            uses,
            expires_at: expires,
            created_at: row.try_get(5)?,
            created_by: Maker { id: row.try_get(6)?, name: row.try_get(7)?, handle: row.try_get(8)? },
            state,
        })
    };
    Ok(Json(Invites { invites: rows.iter().map(invite).collect::<Result<_, Fail>>()? }))
}

#[derive(Serialize)]
struct Requests {
    requests: Vec<Request>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Request {
    id: String,
    message: Option<String>,
    created_at: At,
    user: Person,
}

async fn join_requests(ctx: Ctx, (): ()) -> Result<Json<Requests>, Fail> {
    let community = guard::moderator(&ctx).await?;
    let sql = r#"select id, message, "createdAt", "userId" from community_join_request
        where "communityId" = $1 and status::text = 'PENDING' order by id limit 100"#;
    let rows = ctx.db.all("communityJoinRequest.pending", sql, &[&community.id]).await?;
    let users =
        people::fresh(&ctx, &rows.iter().map(|row| row.try_get(3)).collect::<Result<Vec<String>, _>>()?).await?;
    let request = |row: &Row| {
        let user: String = row.try_get(3)?;
        Ok(Request {
            id: row.try_get::<_, i64>(0)?.to_string(),
            message: row.try_get(1)?,
            created_at: row.try_get(2)?,
            user: users.get(&user).map_or_else(|| Person::nameless(&user), |person| (**person).clone()),
        })
    };
    Ok(Json(Requests { requests: rows.iter().map(request).collect::<Result<_, Fail>>()? }))
}

// --- recurring threads ------------------------------------------------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Threads {
    threads: Vec<Thread>,
    max_active: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Thread {
    id: String,
    title: String,
    body: String,
    flair_id: Option<String>,
    cadence: &'static str,
    weekday: Option<i32>,
    day_of_month: Option<i32>,
    time: String,
    time_zone: String,
    next_at: At,
    active: bool,
    paused_reason: Option<String>,
    last_post_id: Option<String>,
    last_posted_at: Option<At>,
    failures: i32,
    author: Chip,
}

const PAUSES: [&str; 7] = [
    "manual",
    "author_not_moderator",
    "author_sanctioned",
    "community_gone",
    "gate_refused",
    "held_by_automod",
    "publish_failed",
];

async fn recurring(ctx: Ctx, (): ()) -> Result<Json<Threads>, Fail> {
    let community = guard::moderator(&ctx).await?;
    let sql = r#"select t.id, t.title, t.body, t."flairId", t.cadence, t.weekday, t."dayOfMonth", t."minuteOfDay",
            t."timeZone", t."nextAt", t.active, t."pausedReason", t."lastPostId", t."lastPostedAt", t.failures,
            u.id, u.handle, u.name, u.image
        from community_recurring_thread t join "user" u on u.id = t."createdById"
        where t."communityId" = $1 order by t.active desc, t."nextAt", t.id limit 100"#;
    let rows = ctx.db.all("communityRecurringThread.list", sql, &[&community.id]).await?;
    let thread = |row: &Row| {
        let minute: i32 = row.try_get(7)?;
        Ok(Thread {
            id: row.try_get(0)?,
            title: row.try_get(1)?,
            body: row.try_get(2)?,
            flair_id: row.try_get(3)?,
            cadence: if row.try_get::<_, &str>(4)? == "monthly" { "monthly" } else { "weekly" },
            weekday: row.try_get(5)?,
            day_of_month: row.try_get(6)?,
            time: format!("{:02}:{:02}", minute / 60, minute % 60),
            time_zone: row.try_get(8)?,
            next_at: row.try_get(9)?,
            active: row.try_get(10)?,
            paused_reason: row.try_get::<_, Option<String>>(11)?.filter(|why| PAUSES.contains(&why.as_str())),
            last_post_id: row.try_get(12)?,
            last_posted_at: row.try_get(13)?,
            failures: row.try_get(14)?,
            author: Chip {
                id: row.try_get(15)?,
                handle: row.try_get(16)?,
                name: row.try_get(17)?,
                image: row.try_get(18)?,
            },
        })
    };
    Ok(Json(Threads { threads: rows.iter().map(thread).collect::<Result<_, Fail>>()?, max_active: 5 }))
}

// --- onboarding -------------------------------------------------------------

#[derive(Serialize)]
struct Questions {
    questions: Vec<Question>,
}

#[derive(Serialize)]
struct Question {
    id: String,
    prompt: String,
    options: Vec<Choice>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Choice {
    id: String,
    label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    role_tag: Option<String>,
    flair_ids: Vec<String>,
}

/// `parseOptions`: what is not an option is left out.
fn choices(raw: &Any) -> Vec<Choice> {
    let text = |value: Option<&Any>| value.and_then(Any::as_str).map(str::to_owned);
    let choice = |option: &Any| {
        let flairs = option.get("flairIds").and_then(Any::as_array).unwrap_or_default();
        Some(Choice {
            id: text(option.get("id"))?,
            label: text(option.get("label"))?,
            role_tag: text(option.get("roleTag")),
            flair_ids: flairs.iter().filter_map(|flair| flair.as_str().map(str::to_owned)).collect(),
        })
    };
    raw.as_array().unwrap_or_default().iter().filter_map(choice).collect()
}

async fn onboarding(ctx: Ctx, (): ()) -> Result<Json<Questions>, Fail> {
    let community = guard::moderator(&ctx).await?;
    let sql = r#"select id, prompt, options from community_onboarding_question where "communityId" = $1
        order by position, id limit 5"#;
    let rows = ctx.db.all("communityOnboardingQuestion.list", sql, &[&community.id]).await?;
    let question = |row: &Row| {
        let options: Any = row.try_get(2)?;
        Ok(Question { id: row.try_get(0)?, prompt: row.try_get(1)?, options: choices(&options) })
    };
    Ok(Json(Questions { questions: rows.iter().map(question).collect::<Result<_, Fail>>()? }))
}
