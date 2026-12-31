//! The handles an account had, and the two accounts of an impersonation report
//! (`lib/api/routes/handles.*.server.ts`, `lib/handles`). Filing a report tells the admins, which Rust cannot yet, so
//! `POST /api/handles/impersonation` is Node's.
//! So is changing a handle, which has not been compared in full.

use http::Method;
use serde::Serialize;

use crate::db::Arg;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, Json};
use crate::limit::READ;
use crate::reply::{Json as Said, Reply};

/// How long a former handle is shown.
const THIRTY_DAYS: i64 = 30 * 86_400_000;
pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/handles/change", history).limit(READ),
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
