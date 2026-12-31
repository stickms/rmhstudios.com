//! The handles an account had, and the two accounts of an impersonation report
//! (`lib/api/routes/handles.*.server.ts`, `lib/handles`).

use http::Method;
use serde::Serialize;

use crate::db::Arg;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, Json};
use crate::limit::{Limit, READ};
use crate::notify::{self, Notice, Preview, Type};
use crate::reply::{Json as Said, Reply};
use crate::{cache, id};

/// How long a former handle is shown.
const THIRTY_DAYS: i64 = 30 * 86_400_000;
const CHANGE: Limit = Limit::new("handle-change", 5.0, 3_600_000).by_member();
const REPORT: Limit =
    Limit::new("impersonation-report", 5.0, 3_600_000).by_member().saying("Too many reports. Please slow down.");
/// `RESERVED_HANDLES`.
const RESERVED: &[&str] = &[
    "admin",
    "api",
    "auth",
    "login",
    "signup",
    "register",
    "settings",
    "profile",
    "post",
    "messages",
    "notifications",
    "search",
    "explore",
    "help",
    "about",
    "terms",
    "privacy",
    "support",
    "feedback",
    "rmh",
    "rmhstudios",
    "mod",
    "moderator",
    "system",
    "null",
    "undefined",
    "home",
    "feed",
    "builds",
    "games",
    "blog",
    "research",
    "news",
];

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/handles/change", history).limit(READ),
        endpoint(Method::POST, "/api/handles/change", change).limit(CHANGE),
        endpoint(Method::POST, "/api/handles/impersonation", report).limit(REPORT),
        endpoint(Method::GET, "/api/handles/history", known_as).for_whom(Who::Unasked).limit(READ),
        endpoint(Method::GET, "/api/handles/impersonation", comparison).for_whom(Who::Admin).limit(READ),
    ]
}

/// What `JSON.parse` made of a value, as Zod names it.
fn kind(value: Option<&Json>) -> &'static str {
    match value {
        None => "undefined",
        Some(value) if value.is_null() => "null",
        Some(value) if value.as_bool().is_some() => "boolean",
        Some(value) if value.as_f64().is_some() => "number",
        Some(value) if value.as_str().is_some() => "string",
        Some(value) if value.as_array().is_some() => "array",
        Some(_) => "object",
    }
}

pub(super) fn expected(what: &str, value: Option<&Json>) -> String {
    format!("Invalid input: expected {what}, received {}", kind(value))
}

/// `z.string().min(least).max(most)`, saying what Zod says.
pub(super) fn string_of(value: Option<&Json>, trim: bool, least: usize, most: usize) -> Result<&str, String> {
    let text = value.and_then(Json::as_str).ok_or_else(|| expected("string", value))?;
    let text = if trim { js::trim(text) } else { text };
    crate::developer_input::text(Some(text), least, most)?;
    Ok(text)
}

/// `verboseValidationErrors`: the first thing wrong is said.
pub(super) fn saying(why: String) -> Invalid {
    Invalid::Saying(Box::new(Reply::error(400, &why)))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Moved {
    old_handle: String,
    new_handle: String,
    created_at: At,
}

#[derive(Serialize)]
struct History {
    history: Vec<Moved>,
}

async fn history(ctx: Ctx, (): ()) -> Result<Said<History>, Fail> {
    let sql = r#"select "oldHandle", "newHandle", "createdAt" from handle_change where "userId" = $1
        order by "createdAt" desc, id asc limit 20"#;
    let rows = ctx.db.all("handle.history", sql, &[&ctx.me()?.id]).await?;
    let moved = rows.iter().map(|row| {
        Ok::<_, Fail>(Moved { old_handle: row.try_get(0)?, new_handle: row.try_get(1)?, created_at: row.try_get(2)? })
    });
    Ok(Said(History { history: moved.collect::<Result<_, _>>()? }))
}

struct Whose {
    handle: Option<String>,
    member: Option<String>,
}

impl Input for Whose {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Whose {
            handle: given.query.trimmed("handle", 1..=30)?.map(str::to_owned),
            member: given.query.trimmed("userId", 1..=64)?.map(str::to_owned),
        })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Former {
    handle: String,
    changed_at: At,
}

/// `getPreviouslyKnownAs` and `previousHandles`: at most three, none of a deleted account.
async fn previously(ctx: &Ctx, member: &str, current: Option<&str>) -> Result<Vec<Former>, Fail> {
    let member = member.to_owned();
    let account =
        ctx.db.one("handle.account", r#"select id, "banReason" from "user" where id = $1"#, &[&member]).await?;
    if let Some(row) = account {
        let (id, why): (String, Option<String>) = (row.try_get(0)?, row.try_get(1)?);
        if why.as_deref() == Some("account_deleted") || id == "deleted-user" {
            return Ok(Vec::new());
        }
    }
    let cutoff = At::now().plus(-THIRTY_DAYS);
    let sql = r#"select "oldHandle", "createdAt" from handle_change where "userId" = $1 and "createdAt" >= $2
        order by "createdAt" desc, id asc limit 10"#;
    let args: [&dyn Arg; 2] = [&member, &cutoff];
    let current = current.map(str::to_lowercase).filter(|current| !current.is_empty());
    let mut seen: Vec<String> = Vec::new();
    let mut former = Vec::new();
    for row in ctx.db.all("handle.previous", sql, &args).await? {
        let old: String = row.try_get(0)?;
        let handle = old.to_lowercase();
        if handle.is_empty() || current.as_deref() == Some(&handle) || seen.contains(&handle) {
            continue;
        }
        seen.push(handle);
        former.push(Former { handle: old, changed_at: row.try_get(1)? });
        if former.len() >= 3 {
            break;
        }
    }
    Ok(former)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct KnownAs {
    handle: Option<String>,
    previously_known_as: Vec<Former>,
}

async fn known_as(ctx: Ctx, asked: Whose) -> Result<Reply, Fail> {
    let row = match (&asked.member, &asked.handle) {
        (Some(member), _) => {
            ctx.db.one("handle.byId", r#"select id, handle from "user" where id = $1 limit 1"#, &[member]).await?
        }
        (None, Some(handle)) => {
            let sql = r#"select id, handle from "user" where handle = $1 limit 1"#;
            ctx.db.one("handle.byHandle", sql, &[&handle.to_lowercase()]).await?
        }
        (None, None) => return Ok(Reply::error(400, "handle or userId required")),
    };
    let Some(row) = row else { return Ok(Reply::error(404, "Account not found")) };
    let (id, handle): (String, Option<String>) = (row.try_get(0)?, row.try_get(1)?);
    let previously_known_as = previously(&ctx, &id, handle.as_deref()).await?;
    Reply::json(&KnownAs { handle, previously_known_as })
}

struct Report(String);

impl Input for Report {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        given.query.text("reportId", 1..=64)?.map(|id| Report(id.to_owned())).ok_or(Invalid::Query)
    }
}

/// `parseImpersonationDetails`: the account the header names, and the reporter's words.
fn parsed(details: &str) -> Option<(String, String)> {
    let (header, rest) = details.split_once('\n').unwrap_or((details, ""));
    if !header.starts_with("[impersonating]") {
        return None;
    }
    // `/\(id:\s*([^)]+)\)/`: the first `(id:` with something and then a bracket after it.
    let named = header.match_indices("(id:").find_map(|(at, _)| {
        let (inside, _) = header[at + 4..].split_once(')')?;
        Some(inside).filter(|inside| !inside.is_empty())
    })?;
    let id = js::trim(named);
    (!id.is_empty()).then(|| (id.to_owned(), js::trim(rest).to_owned()))
}

/// `nameSimilarity`: an edit distance over UTF-16 units.
fn similarity(left: Option<&str>, right: Option<&str>) -> f64 {
    let clean = |name: Option<&str>| js::one_line(&js::trim(name.unwrap_or("")).to_lowercase());
    let (left, right) = (clean(left), clean(right));
    if left.is_empty() && right.is_empty() {
        return 0.0;
    }
    if left == right {
        return 1.0;
    }
    if left.is_empty() || right.is_empty() {
        return 0.0;
    }
    let (left, right): (Vec<u16>, Vec<u16>) = (left.encode_utf16().collect(), right.encode_utf16().collect());
    let mut previous: Vec<usize> = (0..=right.len()).collect();
    for (i, a) in (1..).zip(&left) {
        let mut current = vec![i];
        for (j, b) in (1..).zip(&right) {
            current.push((current[j - 1] + 1).min(previous[j] + 1).min(previous[j - 1] + usize::from(a != b)));
        }
        previous = current;
    }
    1.0 - previous[right.len()] as f64 / left.len().max(right.len()) as f64
}

#[derive(Serialize)]
struct Host {
    host: String,
    verified: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Side {
    user_id: String,
    handle: Option<String>,
    name: Option<String>,
    image: Option<String>,
    created_at: At,
    previous_handles: Vec<Former>,
    claimed_hosts: Vec<Host>,
}

/// `comparisonSide`. Node's when the account's links are still to be copied out of its profile, which that read does.
async fn side(ctx: &Ctx, member: &str) -> Result<Option<Side>, Fail> {
    let member = member.to_owned();
    let sql = r#"select id, handle, name, image, "createdAt" from "user" where id = $1"#;
    let Some(row) = ctx.db.one("handle.side", sql, &[&member]).await? else { return Ok(None) };
    let handle: Option<String> = row.try_get(1)?;
    let previous_handles = previously(ctx, &member, handle.as_deref()).await?;
    let sql = r#"select host, "verifiedAt" is not null from profile_link where "userId" = $1
        order by position asc, "createdAt" asc"#;
    let links = ctx.db.all("handle.links", sql, &[&member]).await?;
    if links.is_empty() {
        let sql = r#"select links::text from user_profile where "userId" = $1"#;
        let blob = ctx.db.one("handle.legacyLinks", sql, &[&member]).await?;
        let blob: Option<String> = blob.map(|row| row.try_get(0)).transpose()?.flatten();
        let blob = blob.and_then(|text| Json::parse(text.as_bytes()));
        let web = |entry: &Json| {
            let url = entry.get("url").and_then(Json::as_str).unwrap_or_default().to_ascii_lowercase();
            url.starts_with("http://") || url.starts_with("https://")
        };
        if blob.as_ref().and_then(Json::as_array).is_some_and(|entries| entries.iter().any(web)) {
            return Err(Fail::Node);
        }
    }
    let mut claimed_hosts = Vec::new();
    for link in links {
        if let Some(host) = link.try_get::<_, Option<String>>(0)?.filter(|host| !host.is_empty()) {
            claimed_hosts.push(Host { host, verified: link.try_get(1)? });
        }
    }
    Ok(Some(Side {
        user_id: row.try_get(0)?,
        handle,
        name: row.try_get(2)?,
        image: row.try_get(3)?,
        created_at: row.try_get(4)?,
        previous_handles,
        claimed_hosts,
    }))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Contested {
    host: String,
    accused_verified: bool,
    impersonated_verified: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Comparison {
    report_id: String,
    note: String,
    accused: Option<Side>,
    impersonated: Option<Side>,
    name_similarity: f64,
    contested_hosts: Vec<Contested>,
}

async fn comparison(ctx: Ctx, Report(report): Report) -> Result<Reply, Fail> {
    let missing = || Reply::error(404, "Impersonation report not found");
    let sql = r#"select id, "entityType", "entityId", details from content_report where id = $1"#;
    let Some(row) = ctx.db.one("handle.report", sql, &[&report]).await? else { return Ok(missing()) };
    if row.try_get::<_, String>(1)? != "impersonation" {
        return Ok(missing());
    }
    let (report_id, accused): (String, String) = (row.try_get(0)?, row.try_get(2)?);
    let details: Option<String> = row.try_get(3)?;
    let header = details.as_deref().and_then(parsed);
    let accused = side(&ctx, &accused).await?;
    let impersonated = match &header {
        Some((member, _)) => side(&ctx, member).await?,
        None => None,
    };
    let theirs = impersonated.as_ref().map(|side| side.claimed_hosts.as_slice()).unwrap_or_default();
    let ours = accused.as_ref().map(|side| side.claimed_hosts.as_slice()).unwrap_or_default();
    let contested_hosts = ours
        .iter()
        .filter_map(|entry| {
            let other = theirs.iter().rev().find(|other| other.host == entry.host)?;
            Some(Contested {
                host: entry.host.clone(),
                accused_verified: entry.verified,
                impersonated_verified: other.verified,
            })
        })
        .collect();
    let name_of = |side: &Option<Side>| side.as_ref().and_then(|side| side.name.clone());
    let name_similarity = similarity(name_of(&accused).as_deref(), name_of(&impersonated).as_deref());
    let note = header.map(|(_, note)| note).or(details).unwrap_or_default();
    Reply::json(&Comparison { report_id, note, accused, impersonated, name_similarity, contested_hosts })
}

struct Wanted(String);

impl Input for Wanted {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        if given.body.as_object().is_none() {
            return Err(saying(expected("object", Some(given.body))));
        }
        let value = given.body.get("handle");
        let handle = js::trim(value.and_then(Json::as_str).ok_or_else(|| saying(expected("string", value)))?);
        // Zod counts characters here, not UTF-16 units.
        match js::points(handle) {
            0..3 => Err(saying("Too small: expected string to have >=3 characters".to_owned())),
            3..=20 => Ok(Wanted(handle.to_owned())),
            _ => Err(saying("Too big: expected string to have <=20 characters".to_owned())),
        }
    }
}

/// `handleSchema`'s first complaint.
fn refused(handle: &str) -> Option<&'static str> {
    let letters = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_';
    if js::points(handle) < 3 {
        Some("Handle must be at least 3 characters")
    } else if js::points(handle) > 20 {
        Some("Handle must be at most 20 characters")
    } else if !handle.starts_with(|c: char| c.is_ascii_lowercase()) || !handle.chars().all(letters) {
        Some("Handle must start with a letter and contain only lowercase letters, numbers, and underscores")
    } else if RESERVED.contains(&handle) {
        Some("This handle is reserved")
    } else {
        None
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Refusal {
    error: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    code: Option<&'static str>,
    reason: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    retry_after_ms: Option<i64>,
}

fn refusal(status: u16, error: &'static str, code: &'static str, reason: &'static str) -> Result<Reply, Fail> {
    wait(status, error, code, reason, 0)
}

fn wait(status: u16, error: &'static str, code: &'static str, reason: &'static str, ms: i64) -> Result<Reply, Fail> {
    let retry_after_ms = (ms > 0).then_some(ms);
    let code = (!code.is_empty()).then_some(code);
    let mut reply = Reply::json(&Refusal { error, code, reason, retry_after_ms })?;
    reply.status = http::StatusCode::from_u16(status).map_err(Fail::broke)?;
    if reason == "cooldown" && ms > 0 {
        reply = reply.header(http::header::RETRY_AFTER, &((ms + 999) / 1000).to_string());
    }
    Ok(reply)
}

fn taken() -> Result<Reply, Fail> {
    refusal(409, "This handle is already taken", "HANDLE_TAKEN", "taken")
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Changed {
    handle: String,
    previous_handle: Option<String>,
}

/// `changeHandle`.
async fn change(ctx: Ctx, Wanted(asked): Wanted) -> Result<Reply, Fail> {
    let next = js::trim(&asked).to_lowercase();
    if let Some(why) = refused(&next) {
        return refusal(400, why, "", "invalid");
    }
    let me = ctx.me()?;
    let (member, now) = (me.id.clone(), At::now());
    let sql = r#"select handle, "handleChangedAt" from "user" where id = $1"#;
    let Some(row) = ctx.db.one("handle.mine", sql, &[&member]).await? else {
        return refusal(404, "Account not found", "ACCOUNT_NOT_FOUND", "no-account");
    };
    let previous: Option<String> = row.try_get(0)?;
    let changed: Option<At> = row.try_get(1)?;
    if previous.as_deref() == Some(next.as_str()) {
        return refusal(400, "That is already your handle", "HANDLE_UNCHANGED", "unchanged");
    }
    let left = changed.map_or(0, |at| (THIRTY_DAYS - (now.0 - at.0)).max(0));
    if !ctx.is_admin() && left != 0 {
        let why = "You can only change your handle once every 30 days";
        return wait(429, why, "HANDLE_COOLDOWN", "cooldown", left);
    }
    let sql = r#"select "userId", "createdAt" from handle_change where "oldHandle" = $1
        order by "createdAt" desc, id asc limit 1"#;
    if let Some(row) = ctx.db.one("handle.releases", sql, &[&next]).await? {
        let (whose, at): (String, At) = (row.try_get(0)?, row.try_get(1)?);
        if whose != member && now.0 - at.0 < THIRTY_DAYS {
            let why = "That handle was released recently and is not available yet";
            let left = (THIRTY_DAYS - (now.0 - at.0)).max(0);
            return wait(409, why, "HANDLE_RECLAIM_BLOCKED", "reclaim-blocked", left);
        }
    }
    let previous = previous.filter(|handle| !handle.is_empty());
    let written = async {
        let tx = ctx.db.begin().await?;
        let sql = r#"select id from "user" where handle = $1"#;
        if let Some(row) = tx.one("handle.holder", sql, &[&next]).await?
            && row.try_get::<_, String>(0)? != member
        {
            return Ok::<_, Fail>(false);
        }
        let sql = r#"update "user" set handle = $2, "handleChangedAt" = $3, "updatedAt" = $3 where id = $1
            returning id"#;
        let args: [&dyn Arg; 3] = [&member, &next, &now];
        tx.must("handle.set", sql, &args).await?;
        if let Some(previous) = &previous {
            let sql = r#"insert into handle_change (id, "userId", "oldHandle", "newHandle") values ($1, $2, $3, $4)"#;
            let row = id::cuid();
            let args: [&dyn Arg; 4] = [&row, &member, previous, &next];
            tx.all("handle.record", sql, &args).await?;
        }
        tx.commit().await?;
        Ok(true)
    };
    match written.await {
        Ok(true) => {}
        Ok(false) => return taken(),
        Err(fail) if fail.is_unique_violation() => return taken(),
        Err(fail) => return Err(fail),
    }
    if let Some(previous) = &previous {
        // `recordSecurityEvent`: without a request there is no device and no address. Never fails the change.
        let detail = serde_json::json!({ "oldHandle": previous, "newHandle": next }).to_string();
        let sql =
            r#"insert into security_event ("userId", kind, detail) values ($1, 'handle_changed', $2::text::jsonb)"#;
        if let Err(error) = ctx.db.all("handle.security", sql, &[&member, &detail]).await {
            eprintln!("[api] security log: {error:?}");
        }
    }
    ctx.cache.drop_key(&cache::display_key(&member)).await;
    ctx.cache.drop_key(&format!("{{profile-miss}}:{next}")).await;
    Reply::json(&Changed { handle: next, previous_handle: previous })
}

struct Accusation {
    accused: String,
    /// The handle, or else the id.
    handle: Option<String>,
    member: Option<String>,
    note: String,
}

impl Input for Accusation {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let body = given.body;
        if body.as_object().is_none() {
            return Err(saying(expected("object", Some(body))));
        }
        // Zod counts characters, not UTF-16 units.
        let counted = |value: Option<&Json>, trim: bool, least: usize, most: usize| {
            let text = value.and_then(Json::as_str).ok_or_else(|| saying(expected("string", value)))?;
            let text = if trim { js::trim(text) } else { text };
            match js::points(text) {
                length if length < least => {
                    Err(saying(format!("Too small: expected string to have >={least} characters")))
                }
                length if length > most => Err(saying(format!("Too big: expected string to have <={most} characters"))),
                _ => Ok(text.to_owned()),
            }
        };
        let optional = |name: &str, trim: bool, least: usize, most: usize| match body.get(name) {
            None => Ok(None),
            value => counted(value, trim, least, most).map(Some),
        };
        let accused = counted(body.get("accusedUserId"), false, 1, 64)?;
        let member = optional("impersonatedUserId", false, 1, 64)?;
        let handle = optional("impersonatedHandle", true, 1, 21)?
            .map(|handle| handle.strip_prefix('@').unwrap_or(&handle).to_lowercase());
        let note = optional("note", true, 0, 700)?.unwrap_or_default();
        if member.is_none() == handle.is_none() {
            return Err(saying("Send either impersonatedUserId or impersonatedHandle".to_owned()));
        }
        Ok(Accusation { accused, handle, member, note })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Filed {
    success: bool,
    report_id: String,
    already_reported: bool,
}

/// `fileImpersonationReport`, and `notifyAdminsOfReview` for a new one.
async fn report(ctx: Ctx, asked: Accusation) -> Result<Reply, Fail> {
    let reporter = ctx.me()?.id.clone();
    let accused = ctx.db.one("handle.accused", r#"select id from "user" where id = $1"#, &[&asked.accused]).await?;
    let impersonated = match (&asked.handle, &asked.member) {
        (Some(handle), _) => {
            ctx.db.one("handle.impersonated", r#"select id, handle from "user" where handle = $1"#, &[handle]).await?
        }
        (None, Some(member)) => {
            ctx.db.one("handle.impersonated", r#"select id, handle from "user" where id = $1"#, &[member]).await?
        }
        (None, None) => None,
    };
    let (Some(accused), Some(impersonated)) = (accused, impersonated) else {
        return Ok(Reply::code(404, "IMPERSONATION_UNKNOWN", "We could not find that account"));
    };
    let accused: String = accused.try_get(0)?;
    let (impersonated, handle): (String, Option<String>) = (impersonated.try_get(0)?, impersonated.try_get(1)?);
    if accused == impersonated || accused == reporter {
        let why = "Choose a different account: an account cannot be reported for being itself, and you cannot report \
            your own";
        return Ok(Reply::code(400, "IMPERSONATION_SELF", why));
    }
    let tx = ctx.db.begin().await?;
    let lock = format!("impersonation-report:{reporter}:{accused}");
    tx.all("handle.reportLock", "select pg_advisory_xact_lock(hashtext($1))::text", &[&lock]).await?;
    let sql = r#"select id from content_report where "reporterId" = $1 and "entityType" = 'impersonation'
        and "entityId" = $2 and status::text in ('PENDING', 'REVIEWING') limit 1"#;
    if let Some(row) = tx.one("handle.openReport", sql, &[&reporter, &accused]).await? {
        let report_id = row.try_get(0)?;
        tx.commit().await?;
        return Reply::json(&Filed { success: true, report_id, already_reported: true });
    }
    let named = handle.filter(|handle| !handle.is_empty()).map(|handle| format!("@{handle} ")).unwrap_or_default();
    let header = format!("[impersonating] {named}(id: {impersonated})");
    let note = js::trim(&asked.note);
    let details = if note.is_empty() { header } else { format!("{header}\n\n{note}") };
    let details = js::head(&details, 1000).to_owned();
    let report_id = id::cuid();
    let sql = r#"insert into content_report (id, "reporterId", "entityType", "entityId", reason, details, "targetUserId")
        values ($1, $2, 'impersonation', $3, 'OTHER', $4, $3)"#;
    let args: [&dyn Arg; 4] = [&report_id, &reporter, &accused, &details];
    tx.all("handle.fileReport", sql, &args).await?;
    tx.commit().await?;
    match ctx.db.all("handle.admins", r#"select id from "user" where "isAdmin""#, &[]).await {
        Ok(admins) => {
            for row in admins {
                let admin: String = row.try_get(0)?;
                let notice = Notice {
                    entity: Some(("admin-review", "reports")),
                    preview: Preview::key("admin-review-impersonation", vec![]),
                    link: Some("/admin/reports"),
                    dedupe_unread: true,
                    ..Notice::new(&admin, Type::System)
                };
                notify::create(&ctx.app, &notice).await;
            }
        }
        Err(error) => eprintln!("[api] admin review: {error:?}"),
    }
    Reply::json(&Filed { success: true, report_id, already_reported: false })
}
