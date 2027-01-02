//! The admin lookup (`lib/admin/lookup.ts`, `lookup.server.ts`): what a pasted string is, one question on a unique key
//! for each kind it can be, and an audit row. No private message is ever asked about, no address or session read.

use http::{Method, StatusCode, header};
use serde::Serialize;
use tokio_postgres::Row;

use super::admin_desk_ops::audit;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At};
use crate::limit::Limit;
use crate::reply::Reply;
use crate::valid::{No, array, object, text};

const LOOKUP: Limit = Limit::new("admin-lookup", 60.0, 60_000);
const BATCH: Limit = Limit::new("admin-lookup-batch", 60.0, 60_000);
/// One unit for each item of a batch.
const ITEMS: Limit = Limit::new("admin-lookup-items", 60.0, 60_000);

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/admin/lookup", one).for_whom(Who::Admin).limit(LOOKUP),
        endpoint(Method::POST, "/api/admin/lookup", batch).for_whom(Who::Admin).limit(BATCH),
    ]
}

// ── What a pasted string is ──────────────────────────────────────────────────

#[derive(Debug, PartialEq)]
enum Pasted {
    Email(String),
    Handle(String),
    Id(String),
    BigInt(String),
    Link(&'static str, String),
    Foreign,
    UnknownPath,
    Junk,
}

impl Pasted {
    fn kind(&self) -> &'static str {
        match self {
            Pasted::Email(_) => "email",
            Pasted::Handle(_) => "handle",
            Pasted::Id(_) | Pasted::BigInt(_) => "id",
            Pasted::Link(..) => "site-link",
            Pasted::Foreign => "foreign-link",
            Pasted::UnknownPath => "unknown-path",
            Pasted::Junk => "junk",
        }
    }
}

fn is_cuid(text: &str) -> bool {
    let b = text.as_bytes();
    (21..=32).contains(&b.len()) && b[0] == b'c' && b[1..].iter().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
}

fn is_uuid(text: &str) -> bool {
    text.len() == 36
        && text.bytes().enumerate().all(|(at, b)| match at {
            8 | 13 | 18 | 23 => b == b'-',
            _ => b.is_ascii_hexdigit(),
        })
}

/// At most 18 digits, so that it fits.
fn is_bigint(text: &str) -> bool {
    (1..=18).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_digit()) && !text.starts_with('0')
}

fn is_email(text: &str) -> bool {
    let Some((local, domain)) = text.split_once('@') else { return false };
    let Some((before, last)) = domain.rsplit_once('.') else { return false };
    (1..=64).contains(&local.len())
        && local.bytes().all(|b| b.is_ascii_alphanumeric() || b"._%+'-".contains(&b))
        && before
            .split('.')
            .all(|label| !label.is_empty() && label.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'))
        && (2..=24).contains(&last.len())
        && last.bytes().all(|b| b.is_ascii_alphabetic())
}

fn is_handle(text: &str) -> bool {
    let b = text.as_bytes();
    (3..=20).contains(&b.len())
        && b[0].is_ascii_lowercase()
        && b.iter().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'_')
}

/// A part of a path that can be an id, a slug or an `@handle`.
fn is_segment(text: &str) -> bool {
    let text = text.strip_prefix('@').unwrap_or(text);
    (1..=120).contains(&text.len())
        && text.as_bytes()[0].is_ascii_alphanumeric()
        && text.bytes().all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
}

/// `parseSitePath`.
fn site_path(path: &str) -> Option<Pasted> {
    let parts: Vec<String> =
        path.split('/').filter(|part| !part.is_empty()).map(js::decode_component).collect::<Option<_>>()?;
    if parts.is_empty() || !parts.iter().all(|part| is_segment(part)) {
        return None;
    }
    let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
    let (kind, key) = match parts.as_slice() {
        ["u", key] => ("user", key.strip_prefix('@').unwrap_or(key)),
        ["u", _, "post", key] | ["thread", key] => ("post", *key),
        ["c", key] => ("community", *key),
        ["tournaments", key] => ("tournament", *key),
        ["jams", key] => ("jam", *key),
        ["create", "builds", key] | ["builds" | "user-builds", key] => ("build", *key),
        ["replays", key] => ("replay", *key),
        ["library", key] => ("library", *key),
        ["news", key] => ("news", *key),
        ["blog", key] => ("blog", *key),
        _ => return None,
    };
    Some(Pasted::Link(kind, key.to_owned()))
}

const SITE: &str = "https://rmhstudios.com";
const HOSTS: [&str; 2] = ["rmhstudios.com", "www.rmhstudios.com"];

fn link(raw: &str) -> Pasted {
    let whole = if raw.starts_with('/') { format!("{SITE}{raw}") } else { raw.to_owned() };
    let Ok(url) = url::Url::parse(&whole) else { return Pasted::Junk };
    if !matches!(url.scheme(), "https" | "http") {
        return Pasted::Junk;
    }
    // A port that is not the scheme's own is part of the host.
    let ours = url.port().is_none() && url.host_str().is_some_and(|host| HOSTS.contains(&host));
    if !ours {
        return Pasted::Foreign;
    }
    site_path(url.path()).unwrap_or(Pasted::UnknownPath)
}

/// `classifyLookup`. Nothing is fetched: a link is only read.
fn classify(raw: &str) -> Pasted {
    let q = js::trim(raw);
    if q.is_empty() || js::len(q) > 500 {
        return Pasted::Junk;
    }
    let lower = q.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") || q.starts_with('/') {
        return if q.starts_with("//") { Pasted::Foreign } else { link(q) };
    }
    let lower = q.to_lowercase();
    if HOSTS.iter().any(|host| lower.strip_prefix(host).is_some_and(|rest| rest.starts_with('/'))) {
        return link(&format!("https://{q}"));
    }
    if is_email(q) {
        return Pasted::Email(q.to_lowercase());
    }
    if is_cuid(q) || is_uuid(q) {
        return Pasted::Id(q.to_owned());
    }
    if is_bigint(q) {
        return Pasted::BigInt(q.to_owned());
    }
    let handle = q.strip_prefix('@').unwrap_or(q).to_lowercase();
    if is_handle(&handle) { Pasted::Handle(handle) } else { Pasted::Junk }
}

// ── The questions ────────────────────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq)]
enum By {
    Id,
    Handle,
    Email,
    Slug,
    UserKey,
}

/// The kinds an id of the cuid or uuid shape is tried against, in the order results are listed.
const BY_ID: [&str; 10] =
    ["user", "post", "comment", "community", "event", "tournament", "build", "replay", "report", "note"];

/// `planLookup`.
fn plan(input: &Pasted) -> Vec<(&'static str, By, &str)> {
    match input {
        Pasted::Email(email) => vec![("user", By::Email, email)],
        Pasted::Handle(handle) => vec![("user", By::Handle, handle)],
        Pasted::Id(id) => BY_ID.iter().map(|kind| (*kind, By::Id, id.as_str())).collect(),
        Pasted::BigInt(id) => vec![("outbox", By::Id, id)],
        Pasted::Link(kind, key) => {
            let by = match *kind {
                "user" => By::UserKey,
                "community" | "jam" | "build" | "library" | "news" | "blog" => By::Slug,
                _ => By::Id,
            };
            vec![(kind, by, key)]
        }
        _ => Vec::new(),
    }
}

#[derive(Serialize)]
struct State {
    state: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    until: Option<At>,
}

#[derive(Serialize)]
struct Tool {
    tool: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    status: Option<String>,
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    kind: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    q: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    open: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    topic: Option<String>,
}

fn tool(tool: &'static str) -> Option<Tool> {
    Some(Tool { tool, status: None, kind: None, q: None, open: None, topic: None })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Found {
    kind: &'static str,
    id: String,
    label: String,
    created_at: Option<At>,
    states: Vec<State>,
    public_path: Option<String>,
    admin_tool: Option<Tool>,
    related_query: Option<String>,
}

/// The states that hold, in order.
fn states(list: &[(bool, &'static str)]) -> Vec<State> {
    list.iter().filter(|(on, _)| *on).map(|(_, state)| State { state, until: None }).collect()
}

/// `excerpt`: the first 80 characters, white space collapsed.
fn excerpt(text: &str) -> String {
    let flat = js::one_line(text);
    if js::len(&flat) <= 80 {
        return flat;
    }
    format!("{}…", js::head(&flat, 79).trim_end_matches(js::is_space))
}

/// Text that JavaScript takes for true.
fn said(text: Option<String>) -> Option<String> {
    text.filter(|text| !text.is_empty())
}

async fn ask(ctx: &Ctx, sql: &str, key: &str) -> Result<Option<Row>, Fail> {
    Ok(ctx.db.all("admin.lookup", sql, &[&key]).await?.into_iter().next())
}

const POST_PARENT: &str =
    r#"rmheet p join "user" u on u.id = p."userId" left join community c on c.id = p."communityId""#;

/// One kind's one question.
async fn resolve(ctx: &Ctx, kind: &'static str, by: By, key: &str, now: At) -> Result<Option<Found>, Fail> {
    let column = if by == By::Slug { "slug" } else { "id" };
    let sql = match kind {
        "user" => {
            let condition = match by {
                By::Email => "u.email = $1",
                By::Handle => "u.handle = $1",
                // `$1` is the key as it is, or as a handle.
                By::UserKey => "u.id = $1 or u.handle = lower($1)",
                _ => "u.id = $1",
            };
            format!(
                r#"select u.id, u.handle, u.name, u.username, u."isBot", u."isAdmin", u."createdAt", u."bannedUntil",
                    u."banReason" from "user" u where {condition} limit 1"#
            )
        }
        "post" => format!(
            r#"select p.id, p.content, p."createdAt", p."deletedAt" is not null, p.audience::text, p."expiresAt",
                u.handle, coalesce(c."isPrivate", false) from {POST_PARENT} where p.id = $1"#
        ),
        "comment" => r#"select m.id, m.content, m."createdAt", m."deletedAt" is not null, m."hiddenAt" is not null,
            m."rmheetId", p."deletedAt" is null and p.audience::text = 'PUBLIC' and coalesce(c."isPrivate", false) = false,
            u.handle from rmheet_comment m join rmheet p on p.id = m."rmheetId" join "user" u on u.id = p."userId"
            left join community c on c.id = p."communityId" where m.id = $1"#
            .to_owned(),
        "community" => format!(r#"select id, slug, name, "isPrivate", "createdAt" from community where {column} = $1"#),
        "event" => r#"select id, title, "createdAt", "canceledAt" is not null, visibility::text from event where id = $1"#
            .to_owned(),
        "tournament" => {
            r#"select id, name, "createdAt", status::text, visibility::text from tournament where id = $1"#.to_owned()
        }
        "build" => format!(
            r#"select id, slug, title, "createdAt", visibility::text, "publishedAt" is not null from user_build
                where {column} = $1"#
        ),
        "replay" => r#"select id, game::text, "createdAt", visibility::text from game_replay where id = $1"#.to_owned(),
        "report" => r#"select id, "entityType"::text, "entityId", status::text, "withdrawnAt" is not null, "createdAt"
            from content_report where id = $1"#
            .to_owned(),
        "note" => r#"select n.id, n."createdAt", n."deletedAt" is not null, n."subjectId", u.handle,
            coalesce(up."displayName", u.name) from moderator_note n join "user" u on u.id = n."subjectId"
            left join user_profile up on up."userId" = u.id where n.id = $1"#
            .to_owned(),
        "outbox" => r#"select id::text, topic, "createdAt", "deliveredAt" is not null, "deadAt" is not null
            from outbox_event where id = $1::text::bigint"#
            .to_owned(),
        "jam" => r#"select id, slug, title, "createdAt" from game_jam where slug = $1"#.to_owned(),
        "library" => {
            r#"select id, slug, title, "createdAt", hidden, reported from library_document where slug = $1"#.to_owned()
        }
        "news" => r#"select id, slug, title, "createdAt", status::text from news_article where slug = $1"#.to_owned(),
        _ => r#"select id, slug, title, "createdAt", status::text from blog_post where slug = $1"#.to_owned(),
    };
    let Some(row) = ask(ctx, &sql, key).await? else { return Ok(None) };
    let id: String = row.try_get(0)?;
    let mut found = Found {
        kind,
        id: id.clone(),
        label: String::new(),
        created_at: None,
        states: Vec::new(),
        public_path: None,
        admin_tool: None,
        related_query: None,
    };
    match kind {
        "user" => {
            let handle: Option<String> = row.try_get(1)?;
            let name: Option<String> = row.try_get(2)?;
            let username: Option<String> = row.try_get(3)?;
            let until: Option<At> = row.try_get(7)?;
            let reason: Option<String> = row.try_get(8)?;
            let deleted = reason.as_deref() == Some("account_deleted") || id == "deleted-user";
            found.label = match said(handle.clone()) {
                Some(handle) => format!("@{handle}"),
                None => name.or_else(|| username.clone()).unwrap_or_else(|| id.clone()),
            };
            found.created_at = row.try_get(6)?;
            found.states = states(&[(deleted, "deleted")]);
            if let Some(until) = until.filter(|until| !deleted && *until > now) {
                found.states.push(State { state: "banned", until: Some(until) });
            }
            found.states.extend(states(&[(row.try_get(4)?, "bot"), (row.try_get(5)?, "admin")]));
            found.public_path = (!deleted).then(|| format!("/u/{}", handle.as_ref().unwrap_or(&id)));
            found.admin_tool = tool("users").map(|tool| Tool { q: said(handle.or(username)), open: Some(id), ..tool });
        }
        "post" => {
            found.label = excerpt(row.try_get(1)?);
            found.created_at = row.try_get(2)?;
            let deleted: bool = row.try_get(3)?;
            let audience: &str = row.try_get(4)?;
            let expires: Option<At> = row.try_get(5)?;
            let handle: Option<String> = row.try_get(6)?;
            let private = audience == "PRIVATE" || row.try_get(7)?;
            found.states =
                states(&[(deleted, "deleted"), (private, "private"), (expires.is_some_and(|at| at <= now), "expired")]);
            found.public_path = said(handle)
                .filter(|_| !deleted && audience == "PUBLIC" && !private)
                .map(|handle| format!("/u/{handle}/post/{id}"));
            found.admin_tool = tool("reports").map(|tool| Tool {
                status: Some("PENDING".into()),
                kind: Some("rmhark".into()),
                ..tool
            });
        }
        "comment" => {
            found.label = excerpt(row.try_get(1)?);
            found.created_at = row.try_get(2)?;
            let (deleted, hidden): (bool, bool) = (row.try_get(3)?, row.try_get(4)?);
            let post: String = row.try_get(5)?;
            let open: bool = row.try_get(6)?;
            let handle: Option<String> = row.try_get(7)?;
            found.states = states(&[(deleted, "deleted"), (hidden, "hidden")]);
            found.public_path =
                said(handle).filter(|_| !deleted && !hidden && open).map(|handle| format!("/u/{handle}/post/{post}"));
            found.admin_tool = tool("reports").map(|tool| Tool {
                status: Some("PENDING".into()),
                kind: Some("comment".into()),
                ..tool
            });
            found.related_query = Some(post);
        }
        "community" => {
            let private: bool = row.try_get(3)?;
            found.label = row.try_get(2)?;
            found.created_at = row.try_get(4)?;
            found.states = states(&[(private, "private")]);
            found.public_path =
                (!private).then(|| row.try_get(1).map(|slug: &str| format!("/c/{slug}"))).transpose()?;
        }
        "event" => {
            found.label = row.try_get(1)?;
            found.created_at = row.try_get(2)?;
            let visibility: &str = row.try_get(4)?;
            found.states = states(&[
                (row.try_get(3)?, "cancelled"),
                (visibility == "PRIVATE", "private"),
                (visibility == "DRAFT", "draft"),
            ]);
        }
        "tournament" => {
            found.label = row.try_get(1)?;
            found.created_at = row.try_get(2)?;
            let (status, visibility): (&str, &str) = (row.try_get(3)?, row.try_get(4)?);
            found.states = states(&[(status == "CANCELLED", "cancelled"), (visibility != "public", "unlisted")]);
            found.public_path = Some(format!("/tournaments/{id}"));
        }
        "build" => {
            found.label = row.try_get(2)?;
            found.created_at = row.try_get(3)?;
            let visibility: &str = row.try_get(4)?;
            let published: bool = row.try_get(5)?;
            found.states = states(&[
                (visibility == "PRIVATE", "private"),
                (visibility == "UNLISTED", "unlisted"),
                (!published, "draft"),
            ]);
            let slug: &str = row.try_get(1)?;
            found.public_path = (visibility == "PUBLIC" && published).then(|| format!("/builds/{slug}"));
            found.admin_tool = tool("builds");
        }
        "replay" => {
            found.label = row.try_get(1)?;
            found.created_at = row.try_get(2)?;
            found.states = states(&[(row.try_get::<_, &str>(3)? != "public", "unlisted")]);
            found.public_path = Some(format!("/replays/{id}"));
        }
        "report" => {
            let entity: String = row.try_get(1)?;
            let subject: String = row.try_get(2)?;
            let status: String = row.try_get(3)?;
            let open = status == "PENDING" || status == "REVIEWING";
            found.label = format!("{entity} {subject}");
            found.created_at = row.try_get(5)?;
            found.states = states(&[(row.try_get(4)?, "withdrawn")]);
            found.states.push(State { state: if open { "pending" } else { "resolved" }, until: None });
            let known = ctx.build.report_kinds.contains(&entity);
            found.admin_tool =
                tool("reports").map(|tool| Tool { status: Some(status), kind: known.then(|| entity.clone()), ..tool });
            // A reported direct message is never one of these.
            found.related_query = matches!(entity.as_str(), "rmhark" | "comment" | "user" | "build").then_some(subject);
        }
        "note" => {
            found.created_at = row.try_get(1)?;
            let subject: String = row.try_get(3)?;
            let handle = said(row.try_get(4)?);
            let name: Option<String> = row.try_get(5)?;
            found.label = match &handle {
                Some(handle) => format!("@{handle}"),
                None => name.unwrap_or_else(|| subject.clone()),
            };
            found.states = states(&[(row.try_get(2)?, "deleted")]);
            found.admin_tool = tool("users").map(|tool| Tool { q: handle, open: Some(subject.clone()), ..tool });
            found.related_query = Some(subject);
        }
        "outbox" => {
            let topic: String = row.try_get(1)?;
            found.label = topic.clone();
            found.created_at = row.try_get(2)?;
            found.states = states(&[(row.try_get(4)?, "dead"), (row.try_get(3)?, "delivered")]);
            found.admin_tool = tool("outbox").map(|tool| Tool { topic: Some(topic), ..tool });
        }
        _ => {
            found.label = row.try_get(2)?;
            found.created_at = row.try_get(3)?;
            let slug: &str = row.try_get(1)?;
            match kind {
                "jam" => found.public_path = Some(format!("/jams/{slug}")),
                "library" => {
                    let hidden: bool = row.try_get(4)?;
                    found.states = states(&[(hidden, "hidden"), (row.try_get(5)?, "reported")]);
                    found.public_path = (!hidden).then(|| format!("/library/{slug}"));
                    found.admin_tool = tool("library");
                }
                "news" => {
                    let live = row.try_get::<_, &str>(4)? == "PUBLISHED";
                    found.states = states(&[(!live, "draft")]);
                    found.public_path = live.then(|| format!("/news/{slug}"));
                }
                _ => {
                    let status: &str = row.try_get(4)?;
                    found.states = states(&[(status == "draft", "draft"), (status == "scheduled", "pending")]);
                    found.public_path = (status == "published").then(|| format!("/blog/{slug}"));
                    found.admin_tool = tool("blog");
                }
            }
        }
    }
    Ok(Some(found))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    outcome: &'static str,
    input_kind: &'static str,
    results: Vec<Found>,
    tried: Vec<&'static str>,
}

/// `resolveLookup`. No audit row.
async fn look(ctx: &Ctx, raw: &str) -> Result<Answer, Fail> {
    let input = classify(raw);
    let candidates = plan(&input);
    let now = At::now();
    let mut results = Vec::new();
    for &(kind, by, key) in &candidates {
        // A key that cannot be this kind's id makes no query.
        let fits = by != By::Id || (if kind == "outbox" { is_bigint(key) } else { is_cuid(key) || is_uuid(key) });
        if fits && let Some(found) = resolve(ctx, kind, by, key, now).await? {
            results.push(found);
        }
    }
    let outcome = match input {
        _ if !results.is_empty() => "found",
        Pasted::Foreign => "foreign-link",
        Pasted::UnknownPath => "unknown-path",
        Pasted::Junk => "unrecognised",
        _ => "not-found",
    };
    Ok(Answer { outcome, input_kind: input.kind(), results, tried: candidates.iter().map(|c| c.0).collect() })
}

struct Asked(String);

impl Input for Asked {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Asked(given.query.trimmed("q", 1..=500)?.ok_or(Invalid::Query)?.to_owned()))
    }
}

async fn one(ctx: Ctx, Asked(q): Asked) -> Result<Reply, Fail> {
    // An address in a query string lands in logs and in the browser's history.
    if matches!(classify(&q), Pasted::Email(_)) {
        return Ok(Reply::error(400, "USE_POST").header(header::CACHE_CONTROL, "no-store"));
    }
    let answer = look(&ctx, &q).await?;
    let me = ctx.me()?.id.clone();
    let ids: Vec<String> = answer.results.iter().take(10).map(|found| format!("{}:{}", found.kind, found.id)).collect();
    let listed = if ids.is_empty() { "none".to_owned() } else { ids.join(",") };
    let more = match answer.results.len() - ids.len() {
        0 => String::new(),
        more => format!(" +{more}"),
    };
    let detail = format!("input={} found={listed}{more}", answer.input_kind);
    match answer.results.as_slice() {
        [only] => audit(&ctx, &me, "admin.lookup", only.kind, Some(&only.id), Some(&detail)).await,
        _ => {
            if record(&ctx, &me, "admin.lookup", &detail).await.is_err() {
                crate::metrics::error("audit", "admin.lookup was not recorded", None);
            }
        }
    }
    Reply::json(&answer)
}

/// An audit row about nothing in particular.
async fn record(ctx: &Ctx, admin: &str, action: &str, detail: &str) -> Result<(), Fail> {
    let sql = r#"insert into admin_audit_log (id, "adminId", action, detail) values ($1, $2, $3, $4)"#;
    let row = id::cuid();
    ctx.db.all("adminAuditLog.create", sql, &[&row, &admin, &action, &js::head(detail, 500)]).await?;
    Ok(())
}

struct Items(Vec<String>);

impl Input for Items {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let item = |value: &js::Json| text(0..=500)(value).map(str::to_owned);
        let items = object(given.body)?.must("items", |value| array(0..=50, item)(value))?;
        let mut kept: Vec<String> = Vec::new();
        for item in &items {
            let item = js::trim(item);
            if !item.is_empty() && !kept.iter().any(|known| known == item) {
                kept.push(item.to_owned());
            }
        }
        if kept.is_empty() {
            return Err(No.into());
        }
        Ok(Items(kept))
    }
}

#[derive(Serialize)]
struct Group {
    input: String,
    #[serde(flatten)]
    answer: Answer,
}

#[derive(Serialize)]
struct Groups {
    groups: Vec<Group>,
}

async fn batch(ctx: Ctx, Items(items): Items) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    // The budget of sixty a minute is charged one item at a time; what it cannot cover is refused whole.
    for _ in &items {
        if let Some(refused) = ctx.limiter.check(&ITEMS, &me).await {
            let wait = refused.headers.get(header::RETRY_AFTER).and_then(|v| v.to_str().ok()).unwrap_or("60");
            let mut reply = Reply::error(429, "Too many requests").header(header::CACHE_CONTROL, "no-store");
            reply = reply.header(header::RETRY_AFTER, wait);
            reply.status = StatusCode::TOO_MANY_REQUESTS;
            return Ok(reply);
        }
    }
    let mut groups = Vec::new();
    for input in items {
        // One item that fails does not fail the batch. The error may quote the query, so it is not logged.
        let answer = match look(&ctx, &input).await {
            Ok(answer) => answer,
            Err(_) => {
                Answer { outcome: "error", input_kind: classify(&input).kind(), results: Vec::new(), tried: Vec::new() }
            }
        };
        groups.push(Group { input, answer });
    }
    // Counts only, so that no input reaches the log.
    let mut kinds: Vec<(&str, usize)> = Vec::new();
    for group in &groups {
        match kinds.iter_mut().find(|(kind, _)| *kind == group.answer.input_kind) {
            Some((_, count)) => *count += 1,
            None => kinds.push((group.answer.input_kind, 1)),
        }
    }
    let kinds: Vec<String> = kinds.iter().map(|(kind, count)| format!("{kind}:{count}")).collect();
    let matched = groups.iter().filter(|group| !group.answer.results.is_empty()).count();
    let detail = format!("items={} kinds={} matched={matched}", groups.len(), kinds.join(","));
    record(&ctx, &me, "admin.lookup.batch", &detail).await?;
    Ok(Reply::json(&Groups { groups })?.header(header::CACHE_CONTROL, "no-store"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pasted_string_is_one_thing() {
        let link = |kind, key: &str| Pasted::Link(kind, key.to_owned());
        assert_eq!(classify(" @Some_one "), Pasted::Handle("some_one".into()));
        assert_eq!(classify("A.b@Ex.co"), Pasted::Email("a.b@ex.co".into()));
        assert_eq!(classify("123"), Pasted::BigInt("123".into()));
        assert_eq!(classify("/u/%40me1/post/abc?x=1"), link("post", "abc"));
        assert_eq!(classify("www.RMHstudios.com/c/x"), link("community", "x"));
        assert_eq!(classify("https://rmhstudios.com:444/c/x"), Pasted::Foreign);
        assert_eq!(classify("//rmhstudios.com/c/x"), Pasted::Foreign);
        assert_eq!(classify("https://rmhstudios.com/nowhere/x"), Pasted::UnknownPath);
        assert_eq!(classify("?"), Pasted::Junk);
    }
}
