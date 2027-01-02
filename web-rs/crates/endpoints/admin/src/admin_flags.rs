//! The feature flags (`lib/flags/*.server.ts`): the list, a flag's switch and share, the members it names, why it is on
//! or off for one of them, and its history.
//!
//! Each server keeps the flags it has read for 15 seconds, Node in the process that changed them for no time at all.

use std::sync::Arc;

use http::Method;
use serde::Serialize;
use sha2::{Digest, Sha256};

use super::admin::log_action;
use crate::db::Sql;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At};
use crate::limit::{READ, WRITE};
use crate::people::{self, Person};
use crate::reply::Reply;
use crate::valid::{No, array, boolean, integer, object, one_of, text};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/admin/flags", list),
        endpoint(Method::PUT, "/api/admin/flags", upsert).limit(WRITE),
        endpoint(Method::DELETE, "/api/admin/flags", delete).limit(WRITE),
        endpoint(Method::GET, "/api/admin/flags/$key/check", check).limit(READ),
        endpoint(Method::GET, "/api/admin/flags/$key/history", history).limit(READ),
        endpoint(Method::GET, "/api/admin/flags/$key/targeting", targeting).limit(READ),
        endpoint(Method::PUT, "/api/admin/flags/$key/targeting", edit).limit(WRITE),
    ]
    .into_iter()
    .map(|endpoint| endpoint.for_whom(Who::Admin))
    .collect()
}

/// `FLAG_KEY_PATTERN`: `^[a-z][a-z0-9_.-]{1,63}$`.
fn is_key(key: &str) -> bool {
    (2..=64).contains(&key.len())
        && key.starts_with(|c: char| c.is_ascii_lowercase())
        && key.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_.-".contains(&b))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Flag {
    key: String,
    enabled: bool,
    rollout_percent: i32,
    description: String,
}

#[derive(Serialize)]
struct Flags {
    flags: Vec<Flag>,
}

#[derive(Serialize)]
struct One {
    flag: Flag,
}

async fn list(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = r#"select key, enabled, "rolloutPercent", description from feature_flag order by key"#;
    let mut flags = Vec::new();
    for row in ctx.db.all("featureFlag.list", sql, &[]).await? {
        flags.push(Flag {
            key: row.try_get(0)?,
            enabled: row.try_get(1)?,
            rollout_percent: row.try_get(2)?,
            description: row.try_get(3)?,
        });
    }
    Reply::json(&Flags { flags })
}

struct Upsert(Flag);

impl Input for Upsert {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let key = fields.must("key", text(2..=64))?;
        if !is_key(key) {
            return Err(Invalid::Body);
        }
        Ok(Upsert(Flag {
            key: key.to_owned(),
            enabled: fields.must("enabled", boolean)?,
            rollout_percent: fields.maybe("rolloutPercent", integer(0..=100))?.unwrap_or(100) as i32,
            description: fields.maybe("description", text(0..=280))?.unwrap_or("").to_owned(),
        }))
    }
}

async fn upsert(ctx: Ctx, Upsert(flag): Upsert) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"insert into feature_flag (key, enabled, "rolloutPercent", description, "updatedBy", "updatedAt")
        values ($1, $2, $3, $4, $5, $6) on conflict (key) do update set enabled = excluded.enabled,
        "rolloutPercent" = excluded."rolloutPercent", description = excluded.description,
        "updatedBy" = excluded."updatedBy", "updatedAt" = excluded."updatedAt""#;
    let args = [
        &flag.key as _,
        &flag.enabled as _,
        &flag.rollout_percent as _,
        &flag.description as _,
        me as _,
        &At::now() as _,
    ];
    ctx.db.all("featureFlag.upsert", sql, &args).await?;
    let detail = format!("{} · {}%", if flag.enabled { "on" } else { "off" }, flag.rollout_percent);
    log_action(&ctx, me, "flag.upsert", "feature_flag", &flag.key, Some(&detail)).await;
    Reply::json(&One { flag })
}

struct Named(String);

impl Input for Named {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let key = object(given.body)?.must("key", text(2..=64))?;
        if !is_key(key) {
            return Err(Invalid::Body);
        }
        Ok(Named(key.to_owned()))
    }
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

async fn delete(ctx: Ctx, Named(key): Named) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"delete from feature_flag where key = $1 returning
        coalesce(cardinality("allowUserIds"), 0) + coalesce(cardinality("denyUserIds"), 0)"#;
    let rows = ctx.db.all("featureFlag.delete", sql, &[&key]).await?;
    let named: i32 = rows.first().map(|row| row.try_get(0)).transpose()?.unwrap_or(0);
    let detail = (named > 0).then(|| format!("{named} targeted members removed with it"));
    log_action(&ctx, me, "flag.delete", "feature_flag", &key, detail.as_deref()).await;
    Reply::json(&Done { ok: true })
}

#[derive(Serialize, Clone)]
struct Member {
    id: String,
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
}

impl Member {
    fn of(person: &Person) -> Member {
        Member {
            id: person.id.clone(),
            name: person.name.clone(),
            handle: person.handle.clone(),
            image: person.image.clone(),
        }
    }
}

/// `membersOf`: in the order of the ids, and nameless for who is not there.
async fn members(ctx: &Ctx, ids: &[String]) -> Result<Vec<Member>, Fail> {
    let people = people::fresh(ctx, ids).await?;
    let nobody = |id: &String| Member { id: id.clone(), name: None, handle: None, image: None };
    Ok(ids.iter().map(|id| people.get(id).map_or_else(|| nobody(id), |person| Member::of(person))).collect())
}

/// `typedHandle`: trimmed, without one `@` in front, in small letters, 1 to 20.
fn handle(typed: &str) -> Option<String> {
    let typed = js::trim(typed);
    let handle = typed.strip_prefix('@').unwrap_or(typed).to_lowercase();
    (1..=20).contains(&js::len(&handle)).then_some(handle)
}

struct Checked(String);

impl Input for Checked {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        given.query.last("handle").and_then(handle).map(Checked).ok_or(Invalid::Query)
    }
}

#[derive(Serialize)]
struct Reason {
    code: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    bucket: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    percent: Option<i32>,
}

#[derive(Serialize)]
struct Explained {
    member: Arc<Member>,
    on: bool,
    reason: Reason,
}

/// `explainFlag` for a member who is there.
fn explain(key: &str, enabled: bool, percent: i32, denied: bool, allowed: bool, member: &str) -> (bool, Reason) {
    let said = |on, code| (on, Reason { code, bucket: None, percent: None });
    if !enabled {
        return said(false, "disabled");
    }
    if denied {
        return said(false, "denied");
    }
    if allowed {
        return said(true, "allowed");
    }
    let percent = percent.clamp(0, 100);
    if percent >= 100 {
        return said(true, "full");
    }
    let digest = Sha256::digest(format!("{key}:{member}"));
    let bucket = u32::from_be_bytes([digest[0], digest[1], digest[2], digest[3]]) % 100;
    let on = bucket < percent as u32;
    (on, Reason { code: "bucket", bucket: Some(bucket), percent: Some(percent) })
}

fn not_found() -> Reply {
    Reply::error(404, "Not found")
}

async fn check(ctx: Ctx, Checked(typed): Checked) -> Result<Reply, Fail> {
    let key = ctx.param("key");
    if !is_key(key) {
        return Ok(not_found());
    }
    let sql = r#"select id from "user" where handle = $1"#;
    let Some(user) = ctx.db.one("user.byHandle", sql, &[&typed]).await? else { return Ok(not_found()) };
    let id: String = user.try_get(0)?;
    let sql = r#"select enabled, "rolloutPercent", coalesce($2 = any("denyUserIds"), false),
        coalesce($2 = any("allowUserIds"), false) from feature_flag where key = $1"#;
    let Some(flag) = ctx.db.one("featureFlag.byKey", sql, &[&key, &id]).await? else { return Ok(not_found()) };
    let (on, reason) = explain(key, flag.try_get(0)?, flag.try_get(1)?, flag.try_get(2)?, flag.try_get(3)?, &id);
    let member = members(&ctx, std::slice::from_ref(&id)).await?.pop().ok_or_else(|| Fail::broke("no member"))?;
    Reply::json(&Explained { member: Arc::new(member), on, reason })
}

struct Paged(Option<String>);

impl Input for Paged {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Paged(given.query.text("cursor", 1..=64)?.map(str::to_owned)))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    id: String,
    action: String,
    detail: Option<String>,
    created_at: At,
    admin: Member,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct History {
    items: Vec<Entry>,
    next_cursor: Option<String>,
}

const PAGE: usize = 20;

async fn history(ctx: Ctx, Paged(cursor): Paged) -> Result<Reply, Fail> {
    let key = ctx.param("key");
    if !is_key(key) {
        return Ok(not_found());
    }
    let mut sql = Sql::new(
        r#"select id, action, detail, "createdAt", "adminId" from admin_audit_log l
        where "targetType" = 'feature_flag' and "targetId" = "#,
    );
    let of = sql.arg(key.to_owned());
    sql.push(&of);
    let mut skip = 0;
    if let Some(cursor) = cursor {
        let cursor = sql.arg(cursor);
        sql.push(&format!(
            r#" and (l."createdAt", l.id) <= (select c."createdAt", c.id from admin_audit_log c where c.id = {cursor})"#
        ));
        skip = 1;
    }
    sql.push(&format!(r#" order by l."createdAt" desc, l.id desc limit {} offset {skip}"#, PAGE + 1));
    let rows = sql.all(&ctx.db, "adminAuditLog.ofFlag").await?;
    let admins = rows.iter().map(|row| row.try_get(4)).collect::<Result<Vec<String>, _>>()?;
    let admins = members(&ctx, &admins).await?;
    let mut items = Vec::new();
    for (row, admin) in rows.iter().take(PAGE).zip(admins) {
        items.push(Entry {
            id: row.try_get(0)?,
            action: row.try_get(1)?,
            detail: row.try_get(2)?,
            created_at: row.try_get(3)?,
            admin,
        });
    }
    let next_cursor = items.last().filter(|_| rows.len() > PAGE).map(|entry| entry.id.clone());
    Reply::json(&History { items, next_cursor })
}

/// `MAX_TARGET_IDS`.
const MOST_NAMED: usize = 200;

#[derive(Serialize)]
struct Targeting {
    allow: Vec<Member>,
    deny: Vec<Member>,
    max: usize,
}

async fn lists(ctx: &Ctx, allow: &[String], deny: &[String]) -> Result<Targeting, Fail> {
    let (allow, deny) = tokio::try_join!(members(ctx, allow), members(ctx, deny))?;
    Ok(Targeting { allow, deny, max: MOST_NAMED })
}

const LISTS: &str = r#"select coalesce("allowUserIds", '{}'), coalesce("denyUserIds", '{}') from feature_flag
    where key = $1"#;

async fn targeting(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let key = ctx.param("key");
    if !is_key(key) {
        return Ok(not_found());
    }
    let Some(row) = ctx.db.one("featureFlag.lists", LISTS, &[&key]).await? else { return Ok(not_found()) };
    let (allow, deny): (Vec<String>, Vec<String>) = (row.try_get(0)?, row.try_get(1)?);
    Reply::json(&lists(&ctx, &allow, &deny).await?)
}

struct Edit {
    list: &'static str,
    add: Vec<String>,
    remove: Vec<String>,
}

impl Input for Edit {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let typed = |value: &js::Json| value.as_str().and_then(handle).ok_or(No);
        let id = |value| text(1..=64)(value).map(str::to_owned);
        let edit = Edit {
            list: fields.must("list", one_of(&["allow", "deny"]))?,
            add: fields.maybe("add", array(0..=10, typed))?.unwrap_or_default(),
            remove: fields.maybe("remove", array(0..=10, id))?.unwrap_or_default(),
        };
        if edit.add.is_empty() && edit.remove.is_empty() {
            return Err(Invalid::Body);
        }
        Ok(edit)
    }
}

#[derive(Serialize)]
struct Full {
    error: &'static str,
    code: &'static str,
}

#[derive(Serialize)]
struct Unknown {
    error: &'static str,
    code: &'static str,
    handles: Vec<String>,
}

/// `labelsOf`: `@handle`, or the id of who has none.
async fn labels(ctx: &Ctx, ids: &[String]) -> Result<Vec<String>, Fail> {
    let members = members(ctx, ids).await?;
    Ok(members
        .into_iter()
        .map(|member| match member.handle.filter(|handle| !handle.is_empty()) {
            Some(handle) => format!("@{handle}"),
            None => member.id,
        })
        .collect())
}

fn once(ids: impl Iterator<Item = String>) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    for id in ids {
        if !all.contains(&id) {
            all.push(id);
        }
    }
    all
}

async fn edit(ctx: Ctx, edit: Edit) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let key = ctx.param("key");
    if !is_key(key) {
        return Ok(not_found());
    }
    let mut found: Vec<(String, Option<String>)> = Vec::new();
    if !edit.add.is_empty() {
        let sql = r#"select id, handle from "user" where handle = any($1)"#;
        for row in ctx.db.all("user.byHandles", sql, &[&edit.add]).await? {
            found.push((row.try_get(0)?, row.try_get(1)?));
        }
    }
    let unknown: Vec<String> = edit
        .add
        .iter()
        .filter(|typed| !found.iter().any(|(_, handle)| handle.as_ref() == Some(typed)))
        .cloned()
        .collect();
    if !unknown.is_empty() {
        let body = Unknown { error: "No member has that handle", code: "unknown-handle", handles: unknown };
        return Ok(Reply::json(&body)?.status(http::StatusCode::NOT_FOUND));
    }

    let tx = ctx.db.begin().await?;
    let lock = format!("flag-targeting:{key}");
    tx.all("advisory.lock", "select pg_advisory_xact_lock(hashtext($1))", &[&lock]).await?;
    let Some(row) = tx.one("featureFlag.lists", LISTS, &[&key]).await? else { return Ok(not_found()) };
    let (allow, deny): (Vec<String>, Vec<String>) = (row.try_get(0)?, row.try_get(1)?);
    let (current, other) = if edit.list == "allow" { (allow, deny) } else { (deny, allow) };
    // `applyListEdit`.
    let removed = once(edit.remove.iter().filter(|id| current.contains(id)).cloned());
    let kept: Vec<String> = current.iter().filter(|id| !edit.remove.contains(id)).cloned().collect();
    let added = once(found.iter().map(|(id, _)| id.clone()).filter(|id| !kept.contains(id)));
    let next: Vec<String> = kept.into_iter().chain(added.iter().cloned()).collect();
    if next.len() > MOST_NAMED {
        let body = Full { error: "A list holds at most 200 members", code: "full" };
        return Ok(Reply::json(&body)?.status(http::StatusCode::CONFLICT));
    }
    let moved: Vec<String> = other.iter().filter(|id| added.contains(id)).cloned().collect();
    let left: Vec<String> = other.iter().filter(|id| !added.contains(id)).cloned().collect();
    let (allow, deny) = if edit.list == "allow" { (next, left) } else { (left, next) };
    let sql = r#"update feature_flag set "allowUserIds" = $2, "denyUserIds" = $3, "updatedBy" = $4,
        "updatedAt" = $5 where key = $1"#;
    let args = [&key as _, &allow as _, &deny as _, me as _, &At::now() as _];
    tx.all("featureFlag.name", sql, &args).await?;
    tx.commit().await?;

    let (added, removed, moved) = tokio::try_join!(labels(&ctx, &added), labels(&ctx, &removed), labels(&ctx, &moved))?;
    // `describeListEdit`.
    let own: Vec<String> =
        added.iter().map(|label| format!("+{label}")).chain(removed.iter().map(|label| format!("-{label}"))).collect();
    let mut parts = Vec::new();
    if !own.is_empty() {
        parts.push(format!("{} {}", edit.list, own.join(" ")));
    }
    if !moved.is_empty() {
        let other = if edit.list == "allow" { "deny" } else { "allow" };
        let moved: Vec<String> = moved.iter().map(|label| format!("-{label}")).collect();
        parts.push(format!("{other} {}", moved.join(" ")));
    }
    if !parts.is_empty() {
        log_action(&ctx, me, "flag.targeting", "feature_flag", key, Some(&parts.join("; "))).await;
    }
    Reply::json(&lists(&ctx, &allow, &deny).await?)
}
