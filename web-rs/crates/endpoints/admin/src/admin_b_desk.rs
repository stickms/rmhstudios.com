//! More of the desk: the draft of a release note, a studio challenge, what can be published, a member's site as they
//! see it, and new pictures for the made pages.

use http::{Method, StatusCode, header};
use serde::Serialize;

use super::admin_b_mail::as_data;
use crate::ai::{self, Call, Provider};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::entitle;
use crate::fail::Fail;
use crate::fuzzy::escape_like;
use crate::id;
use crate::js::{self, At, Json};
use crate::limit::{AI, READ, WRITE};
use crate::reply::Reply;
use crate::valid::{No, object, text, trimmed};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::POST, "/api/admin/release-notes/draft", draft).limit(AI),
        endpoint(Method::POST, "/api/admin/studio-challenges", challenge).limit(WRITE),
        endpoint(Method::GET, "/api/admin/publishing", publishing).limit(READ),
        endpoint(Method::GET, "/api/admin/view-as", view_as).limit(READ),
        endpoint(Method::POST, "/api/admin/vibe/backfill-thumbs", backfill),
    ]
    .into_iter()
    .map(|endpoint| endpoint.for_whom(Who::Admin))
    .collect()
}

/// `draftReleaseNote`'s instructions.
const RELEASE: [&str; 3] = [
    "You write release notes for a website changelog from a list of merged pull requests.",
    "Reply with the first line as a short title (max 80 chars, no markdown), then a blank line, then the body.",
    "The body is a markdown bullet list of user-visible changes, grouped by plain-language impact, written for players and members, not engineers. Skip internal refactors, tests and CI. Do not invent changes that are not in the input.",
];

struct Pulls(String);

impl Input for Pulls {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Pulls(object(given.body)?.must("prs", trimmed(10..=12_000))?.to_owned()))
    }
}

#[derive(Serialize)]
struct Note {
    title: String,
    body: String,
}

#[derive(Serialize)]
struct Draft {
    draft: Note,
}

async fn draft(ctx: Ctx, Pulls(prs): Pulls) -> Result<Reply, Fail> {
    if Provider::from_env().is_none() {
        return Ok(Reply::error(503, "AI is not configured"));
    }
    let system = format!("{}\n\n{}", RELEASE.join("\n"), ctx.app.build.mail.safety);
    let clean = prs.replace('\0', "");
    let asked = as_data(js::head(js::trim(&clean), 12_000));
    let out = ai::complete(&ctx.app, Call::new(system, asked, 700, 0.4)).await.unwrap_or_default();
    if out.is_empty() {
        return Ok(Reply::error(502, "The draft failed — try again"));
    }
    let (first, rest) = out.split_once('\n').unwrap_or((&out, ""));
    let title =
        if first.starts_with('#') { first.trim_start_matches('#').trim_start_matches(js::is_space) } else { first };
    Reply::json(&Draft { draft: Note { title: js::head(title, 160).to_owned(), body: js::trim(rest).to_owned() } })
}

/// `z.string().datetime()`: a day that is, a time with seconds, and `Z`.
fn instant(value: &Json) -> Result<At, No> {
    let text = value.as_str().ok_or(No)?;
    let (day, time) = text.strip_suffix('Z').and_then(|t| t.split_once('T')).ok_or(No)?;
    let (clock, fraction) = time.split_once('.').map_or((time, None), |(c, f)| (c, Some(f)));
    let shaped = |text: &str, shape: &str| {
        text.len() == shape.len()
            && text.bytes().zip(shape.bytes()).all(|(b, s)| if s == b'0' { b.is_ascii_digit() } else { b == s })
    };
    let whole = fraction.is_none_or(|f| !f.is_empty() && f.bytes().all(|b| b.is_ascii_digit()));
    if !shaped(day, "0000-00-00") || !shaped(clock, "00:00:00") || !whole || clock >= "24" {
        return Err(No);
    }
    let (y, m, d) = At::parse(day).ok_or(No)?.date();
    if format!("{y:04}-{m:02}-{d:02}") != day {
        return Err(No);
    }
    At::parse(text).ok_or(No)
}

/// `createChallengeSchema`.
struct Challenge {
    title: String,
    brief: String,
    sample_key: String,
    sample_name: String,
    starts: At,
    ends: At,
    voting_ends: At,
}

impl Input for Challenge {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let f = object(given.body)?;
        let read = Challenge {
            title: f.must("title", trimmed(1..=120))?.to_owned(),
            brief: f.maybe("brief", trimmed(0..=1000))?.unwrap_or("").to_owned(),
            sample_key: f.must("sampleKey", text(1..=200))?.to_owned(),
            sample_name: f.must("sampleName", trimmed(1..=120))?.to_owned(),
            starts: f.must("startsAt", instant)?,
            ends: f.must("endsAt", instant)?,
            voting_ends: f.must("votingEndsAt", instant)?,
        };
        if read.ends > read.starts && read.voting_ends > read.ends { Ok(read) } else { Err(Invalid::Body) }
    }
}

#[derive(Serialize)]
struct Made {
    id: String,
}

async fn challenge(ctx: Ctx, new: Challenge) -> Result<Reply, Fail> {
    let uploaded = new.sample_key.starts_with("studio-challenge/") && ctx.storage.size(&new.sample_key).await.is_some();
    if !uploaded {
        return Ok(Reply::error(400, "Upload the sample first"));
    }
    let id = id::cuid();
    let sql = r#"insert into studio_challenge
        (id, title, brief, "sampleKey", "sampleName", "startsAt", "endsAt", "votingEndsAt", "createdById")
        values ($1, $2, $3, $4, $5, $6, $7, $8, $9)"#;
    let me = &ctx.me()?.id;
    let args: [&dyn crate::db::Arg; 9] =
        [&id, &new.title, &new.brief, &new.sample_key, &new.sample_name, &new.starts, &new.ends, &new.voting_ends, me];
    ctx.db.all("studioChallenge.create", sql, &args).await?;
    Ok(Reply::json(&Made { id })?.status(StatusCode::CREATED))
}

async fn publishing(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    Reply::json(&ctx.app.build.publishing)
}

struct Wanted(String);

impl Input for Wanted {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        given.query.text("user", 1..=80)?.map(|user| Wanted(user.to_owned())).ok_or(Invalid::Query)
    }
}

#[derive(Serialize)]
struct Brief {
    id: String,
    name: Option<String>,
    handle: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Member {
    #[serde(flatten)]
    brief: Brief,
    created_at: At,
    is_admin: bool,
    banned_until: Option<At>,
    ban_reason: Option<String>,
}

#[derive(Serialize)]
struct Entitlements {
    tier: entitle::Tier,
}

#[derive(Serialize)]
struct Shown {
    id: Json,
    #[serde(rename = "type")]
    kind: Json,
    #[serde(rename = "createdAt")]
    created_at: Json,
    author: Option<String>,
    text: js::Cut,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ViewedAs {
    member: Member,
    entitlements: Entitlements,
    mutes: Vec<Brief>,
    blocks: Vec<Brief>,
    blocked_by: Vec<Brief>,
    muted_words: Json,
    feed: Vec<Shown>,
}

/// The first fifty of whom a member mutes, blocks or is blocked by.
async fn people(ctx: &Ctx, name: &'static str, of: &str, sql: &str) -> Result<Vec<Brief>, Fail> {
    let full = format!(
        r#"select u.id, coalesce(up."displayName", u.name), u.handle from ({sql}) as held
            join "user" u on u.id = held.other left join user_profile up on up."userId" = u.id order by held.id"#
    );
    let mut found = Vec::new();
    for row in ctx.db.all(name, &full, &[&of]).await? {
        found.push(Brief { id: row.try_get(0)?, name: row.try_get(1)?, handle: row.try_get(2)? });
    }
    Ok(found)
}

async fn view_as(ctx: Ctx, Wanted(asked): Wanted) -> Result<Reply, Fail> {
    // The feed of an election season has a card that only Node draws.
    if !super::timeline::for_you_is_ours() {
        return Err(Fail::Node);
    }
    let query = js::trim(&asked);
    let query = query.strip_prefix('@').unwrap_or(query);
    let none = || Reply::error(404, "No such member");
    if query.is_empty() {
        return Ok(none());
    }
    let sql = r#"select id from "user" where id = $1 or handle ilike $2 limit 1"#;
    let Some(row) = ctx.db.one("user.viewAs", sql, &[&query, &escape_like(query)]).await? else { return Ok(none()) };
    let target: String = row.try_get(0)?;

    // No audit row, no data.
    let tx = ctx.db.begin().await?;
    super::admin::record_action(&tx, &ctx.me()?.id, "user.view_as", "user", &target, None).await?;
    tx.commit().await?;

    let user = async {
        let sql = r#"select u.id, coalesce(up."displayName", u.name), u.handle, u."createdAt",
            coalesce(u."isAdmin", false), u."bannedUntil", u."banReason"
            from "user" u left join user_profile up on up."userId" = u.id where u.id = $1"#;
        ctx.db.one("user.viewed", sql, &[&target]).await
    };
    let mutes = people(
        &ctx,
        "userMute.viewed",
        &target,
        r#"select id, "mutedId" as other from user_mute where "muterId" = $1
            and ("expiresAt" is null or "expiresAt" > now() at time zone 'utc') order by id limit 50"#,
    );
    let blocks = people(
        &ctx,
        "userBlock.viewed",
        &target,
        r#"select id, "blockedId" as other from user_block where "blockerId" = $1 order by id limit 50"#,
    );
    let blocked_by = people(
        &ctx,
        "userBlock.viewedBy",
        &target,
        r#"select id, "blockerId" as other from user_block where "blockedId" = $1 order by id limit 50"#,
    );
    let (user, tier, mutes, blocks, blocked_by, feed) = tokio::try_join!(
        user,
        entitle::tier(&ctx.app, &target),
        mutes,
        blocks,
        blocked_by,
        super::timeline::for_you(&ctx.app, &target, 10)
    )?;
    let Some(user) = user else { return Ok(none()) };
    let member = Member {
        brief: Brief { id: user.try_get(0)?, name: user.try_get(1)?, handle: user.try_get(2)? },
        created_at: user.try_get(3)?,
        is_admin: user.try_get(4)?,
        banned_until: user.try_get(5)?,
        ban_reason: user.try_get(6)?,
    };
    let muted_words = feed.get("mutedWords").cloned().unwrap_or_else(|| Json::parse(b"[]").unwrap_or(Json::Null));
    let mut shown = Vec::new();
    for item in feed.get("items").and_then(Json::as_array).unwrap_or_default() {
        let field = |name: &str| item.get(name).cloned().unwrap_or(Json::Null);
        let by =
            |name: &str| item.get("user").and_then(|u| u.get(name)).and_then(Json::as_str).filter(|v| !v.is_empty());
        let content = item.get("content").and_then(Json::as_str).unwrap_or("");
        shown.push(Shown {
            id: field("id"),
            kind: field("type"),
            created_at: field("createdAt"),
            author: by("handle").or_else(|| by("name")).map(str::to_owned),
            text: js::Cut::at(content, 160)?,
        });
    }
    let data =
        ViewedAs { member, entitlements: Entitlements { tier }, mutes, blocks, blocked_by, muted_words, feed: shown };
    Ok(Reply::json(&data)?.header(header::CACHE_CONTROL, "private, no-store"))
}

#[derive(Serialize)]
struct Flagged {
    ok: bool,
    count: i64,
}

async fn backfill(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = r#"with flagged as (update vibe_page set "thumbnailStale" = true, "updatedAt" = $1
        where status = 'ready' returning 1) select count(*) from flagged"#;
    let row = ctx.db.one("vibePage.staleThumbs", sql, &[&At::now()]).await?;
    let count: i64 = row.map(|row| row.try_get(0)).transpose()?.unwrap_or(0);
    // Best effort, as `logAdminAction` is.
    let audit = r#"insert into admin_audit_log (id, "adminId", action, "targetType", "targetId", detail)
        values ($1, $2, 'vibe.backfill-thumbs', 'VibePage', null, $3)"#;
    let detail = format!("flagged {count} page(s) for thumbnail re-render");
    if let Err(error) = ctx.db.all("adminAuditLog.create", audit, &[&id::cuid(), &ctx.me()?.id, &detail]).await {
        eprintln!("[audit] failed to log action: {error:?}");
    }
    Reply::json(&Flagged { ok: true, count })
}
