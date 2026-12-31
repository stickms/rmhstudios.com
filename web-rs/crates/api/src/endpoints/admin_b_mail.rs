//! The desk's mail composer (`lib/email/campaign.server.ts`, `ai.server.ts`): who an audience is, a draft as it will
//! look, a test to oneself, and a rewrite. **Sending a campaign, resuming one, designing and painting stay Node's**: the
//! runner and its queue, the Kimi and reasoning clients and the image model are not here.

mod render;

use std::collections::BTreeMap;
use std::time::Duration;

use hmac::{Hmac, KeyInit, Mac};
use http::Method;
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::ai::{self, Call, Provider};
use crate::db::Sql;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, Json};
use crate::limit::{AI, Limit};
use crate::mail;
use crate::reply::Reply;
use crate::storage::keys::feed_image_filename;
use crate::valid::{Fields, No, array, boolean, integer, object, one_of, text, trimmed};
use render::{Brand, Design, Rendered, design};

const MOST_SUBJECT: usize = 200;
const MOST_BODY: usize = 20_000;
const CATEGORIES: [&str; 3] = ["announcements", "product", "service"];
/// `reasonFor`, in the order of `CATEGORIES`.
const REASONS: [&str; 3] = [
    "You are receiving this because site announcement emails are on for your RMH Studios account.",
    "You are receiving this because you turned on product news emails for your RMH Studios account.",
    "This is a required notice about your RMH Studios account or the service, sent to every affected account.",
];
const ACTIONS: [&str; 6] = ["improve", "fix", "shorten", "expand", "casual", "formal"];
/// `REWRITE_INSTRUCTIONS`, in the order of `ACTIONS`.
const REWRITES: [&str; 6] = [
    "Make it clearer and easier to read, at about the same length.",
    "Fix spelling, grammar and punctuation only. Change nothing else.",
    "Make it shorter. Keep every fact and the main point.",
    "Add a little more explanation where it helps the reader, in the same voice. Do not invent facts.",
    "Make the tone warmer and more relaxed, still clear and respectful.",
    "Make the tone more formal and precise.",
];

/// What the build knows of the site's mail (`mail` in `scripts/web-rs/bridge.ts`).
#[derive(Clone, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Said {
    pub site: String,
    pub brand: Brand,
    /// `systemFor(EMAIL_REWRITE)`, its id, version and ceiling.
    pub rewrite: String,
    pub rewrite_id: String,
    pub rewrite_version: i32,
    pub rewrite_most: usize,
    /// `SAFETY_FRAME`.
    pub safety: String,
}

pub fn endpoints() -> Vec<Endpoint> {
    let per_member = |prefix, limit| Limit::new(prefix, limit, 60_000).by_member();
    vec![
        endpoint(Method::POST, "/api/admin/email/preview", preview).limit(Limit::new(
            "admin-email-preview",
            60.0,
            60_000,
        )),
        endpoint(Method::POST, "/api/admin/email/render", show).limit(per_member("admin-email-render", 120.0)),
        endpoint(Method::POST, "/api/admin/email/test", test).limit(Limit::new("admin-email-test", 10.0, 60_000)),
        endpoint(Method::POST, "/api/admin/email/ai/rewrite", rewrite)
            .limit(Limit { name: "admin-email-ai", ..AI }.by_member()),
    ]
    .into_iter()
    .map(|endpoint| endpoint.for_whom(Who::Admin))
    .collect()
}

/// One message to one reader (`RenderInput`).
pub(super) struct Mailing<'a> {
    pub subject: &'a str,
    pub body: &'a str,
    pub name: Option<&'a str>,
    pub reason: &'a str,
    pub unsubscribe: Option<&'a str>,
    pub settings: &'a str,
    pub images: &'a [String],
}

struct Draft {
    subject: String,
    body: String,
    category: &'static str,
    images: Vec<String>,
    design: Option<Design>,
}

fn designed(fields: Fields<'_>) -> Result<Option<Design>, No> {
    Ok(fields.nullable("design", design)?.flatten())
}

/// The pictures, whether each is one of the site's asked when the store's address is known.
fn pictures(fields: Fields<'_>) -> Result<Vec<String>, No> {
    let one = |value: &Json| text(0..=500)(value).map(str::to_owned);
    Ok(fields.maybe("imageUrls", array(0..=4, one))?.unwrap_or_default())
}

/// `renderBodySchema`.
struct Shown(Draft);

impl Input for Shown {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let f = object(given.body)?;
        Ok(Shown(Draft {
            subject: f.must("subject", text(0..=MOST_SUBJECT))?.to_owned(),
            body: f.must("body", text(0..=MOST_BODY))?.to_owned(),
            category: f.must("category", one_of(&CATEGORIES))?,
            images: pictures(f)?,
            design: designed(f)?,
        }))
    }
}

/// `testSendBodySchema`.
struct Tested(Draft);

impl Input for Tested {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let f = object(given.body)?;
        Ok(Tested(Draft {
            subject: f.must("subject", trimmed(1..=MOST_SUBJECT))?.to_owned(),
            body: f.must("body", trimmed(1..=MOST_BODY))?.to_owned(),
            category: f.must("category", one_of(&CATEGORIES))?,
            images: pictures(f)?,
            design: designed(f)?,
        }))
    }
}

/// `emailImagesSchema`'s other half, which needs the store's address: refused as the schema refuses.
fn site_pictures(ctx: &Ctx, images: &[String]) -> bool {
    images.iter().all(|url| feed_image_filename(&ctx.app.build.cdn, url).is_some())
}

fn not_ours() -> Reply {
    Reply::error(400, "Invalid input")
}

struct Reader {
    name: Option<String>,
    email: Option<String>,
}

/// `displayName`: the first that says something, else the handle as it is.
fn shown_name(chosen: Option<String>, name: Option<String>, handle: Option<String>) -> Option<String> {
    let said = |value: &Option<String>| value.as_ref().is_some_and(|v| !v.is_empty());
    if said(&chosen) {
        chosen
    } else if said(&name) {
        name
    } else {
        handle
    }
}

async fn reader(ctx: &Ctx, id: &str) -> Result<Option<Reader>, Fail> {
    let sql = r#"select up."displayName", u.name, u.handle, u.email
        from "user" u left join user_profile up on up."userId" = u.id where u.id = $1"#;
    let Some(row) = ctx.db.one("user.recipient", sql, &[&id]).await? else { return Ok(None) };
    Ok(Some(Reader { name: shown_name(row.try_get(0)?, row.try_get(1)?, row.try_get(2)?), email: row.try_get(3)? }))
}

/// `renderFor`.
fn render_for(
    ctx: &Ctx,
    draft: &Draft,
    subject: &str,
    design: Option<&Design>,
    name: Option<&str>,
    unsubscribe: Option<&str>,
) -> Rendered {
    let said = &ctx.app.build.mail;
    let images: Vec<String> = draft
        .images
        .iter()
        .map(|url| if url.starts_with('/') { format!("{}{url}", said.site) } else { url.clone() })
        .collect();
    let at = CATEGORIES.iter().position(|c| *c == draft.category).unwrap_or(0);
    let mailing = Mailing {
        subject,
        body: &draft.body,
        name,
        reason: REASONS[at],
        unsubscribe,
        settings: &format!("{}/settings/notifications", said.site),
        images: &images,
    };
    match design {
        Some(design) => render::designed(&mailing, design, &said.brand, &said.site),
        None => render::plain(&mailing),
    }
}

/// `checkedDesign`.
fn checked(ctx: &Ctx, design: &Option<Design>, body: &str, images: usize) -> Option<Design> {
    design.clone().map(|design| render::sanitize(design, &ctx.app.build.mail.site, body, images))
}

#[derive(Serialize)]
struct Seen {
    subject: String,
    html: String,
    design: Option<Design>,
}

async fn show(ctx: Ctx, Shown(draft): Shown) -> Result<Reply, Fail> {
    if !site_pictures(&ctx, &draft.images) {
        return Ok(not_ours());
    }
    let admin = reader(&ctx, &ctx.me()?.id).await?;
    let design = checked(&ctx, &draft.design, &draft.body, draft.images.len());
    let unsubscribe = (draft.category != "service").then_some("#");
    let name = admin.as_ref().and_then(|a| a.name.as_deref());
    let rendered = render_for(&ctx, &draft, &draft.subject, design.as_ref(), name, unsubscribe);
    Reply::json(&Seen { subject: rendered.subject, html: rendered.html, design })
}

/// `unsubscribeUrl`: a token of `signUnsubToken` for the two lists a mailing can be left.
fn unsubscribe_url(site: &str, member: &str, category: &str) -> Result<Option<String>, Fail> {
    if category == "service" {
        return Ok(None);
    }
    let secret = std::env::var("BETTER_AUTH_SECRET").ok().filter(|secret| !secret.is_empty());
    let secret = secret.ok_or_else(|| Fail::broke("BETTER_AUTH_SECRET is required to sign unsubscribe tokens"))?;
    let issued = At::now().0 / 1000;
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).map_err(Fail::broke)?;
    mac.update(format!("email-unsub:{category}\n{member}\n{issued}").as_bytes());
    let signed: String = mac.finalize().into_bytes().iter().map(|b| format!("{b:02x}")).collect();
    let token = js::encode_component(&format!("{member}.{issued}.{signed}"));
    Ok(Some(format!("{site}/api/email/unsubscribe?token={token}&list={category}")))
}

#[derive(Serialize)]
struct Tried {
    ok: bool,
    to: Option<String>,
}

/// One mail, to the admin who asked: nothing here tries a second time.
async fn test(ctx: Ctx, Tested(draft): Tested) -> Result<Reply, Fail> {
    if !site_pictures(&ctx, &draft.images) {
        return Ok(not_ours());
    }
    let me = ctx.me()?.id.clone();
    let admin = reader(&ctx, &me).await?;
    let Some((name, email)) = admin.and_then(|a| Some((a.name, a.email.filter(|e| !e.is_empty())?))) else {
        return Reply::json(&Tried { ok: false, to: None });
    };
    let design = checked(&ctx, &draft.design, &draft.body, draft.images.len());
    let unsubscribe = unsubscribe_url(&ctx.app.build.mail.site, &me, draft.category)?;
    let subject = format!("[Test] {}", draft.subject);
    let rendered = render_for(&ctx, &draft, &subject, design.as_ref(), name.as_deref(), unsubscribe.as_deref());
    let headers = unsubscribe.map(|url| {
        BTreeMap::from([
            ("List-Unsubscribe".to_owned(), format!("<{url}>")),
            ("List-Unsubscribe-Post".to_owned(), "List-Unsubscribe=One-Click".to_owned()),
        ])
    });
    let ok = mail::send(&mail::Mail {
        to: &email,
        subject: &rendered.subject,
        html: &rendered.html,
        text: Some(&rendered.text),
        headers: headers.as_ref(),
    })
    .await;
    Reply::json(&Tried { ok, to: Some(email) })
}

/// `audienceFiltersSchema`.
#[derive(Default)]
struct Filters {
    search: Option<String>,
    domain: Option<String>,
    joined_after: Option<At>,
    joined_before: Option<At>,
    active_within: Option<i64>,
    inactive_for: Option<i64>,
    verified: Option<bool>,
    role: Option<&'static str>,
    badge: Option<&'static str>,
    membership: Option<&'static str>,
    followers: Option<i64>,
    posts: Option<i64>,
    banned: Option<bool>,
}

enum Audience {
    All,
    Filter(Box<Filters>),
    Manual(Vec<String>),
}

/// `z.iso.date()`: the start of that day.
fn day(value: &Json) -> Result<At, No> {
    let text = value.as_str().ok_or(No)?;
    let shape = text.len() == 10
        && text.bytes().enumerate().all(|(i, b)| if i == 4 || i == 7 { b == b'-' } else { b.is_ascii_digit() });
    let at = At::parse(text).filter(|_| shape).ok_or(No)?;
    let (y, m, d) = at.date();
    if format!("{y:04}-{m:02}-{d:02}") == text { Ok(at) } else { Err(No) }
}

/// `^[a-z0-9.-]+\.[a-z]{2,}$` of the trimmed and lowered text.
fn domain(value: &Json) -> Result<String, No> {
    let text = js::trim(value.as_str().ok_or(No)?).to_lowercase();
    let plain = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'-';
    let ends = text
        .rsplit_once('.')
        .is_some_and(|(name, end)| !name.is_empty() && end.len() >= 2 && end.bytes().all(|b| b.is_ascii_lowercase()));
    if ends && text.bytes().all(plain) && text.len() <= 100 { Ok(text) } else { Err(No) }
}

const FILTERS: [&str; 13] = [
    "search",
    "emailDomain",
    "joinedAfter",
    "joinedBefore",
    "activeWithinDays",
    "inactiveForDays",
    "emailVerified",
    "role",
    "verifiedBadge",
    "membership",
    "minFollowers",
    "minPosts",
    "includeBanned",
];

fn audience(value: &Json) -> Result<Audience, No> {
    let f = object(value)?;
    Ok(match f.must("mode", one_of(&["all", "filter", "manual"]))? {
        "all" => Audience::All,
        "manual" => {
            let one = |value: &Json| text(1..=64)(value).map(str::to_owned);
            Audience::Manual(f.must("userIds", array(1..=500, one))?)
        }
        _ => {
            let f = f.must("filters", object)?.only(&FILTERS)?;
            Audience::Filter(Box::new(Filters {
                search: f.maybe("search", trimmed(1..=100))?.map(str::to_owned),
                domain: f.maybe("emailDomain", domain)?,
                joined_after: f.maybe("joinedAfter", day)?,
                joined_before: f.maybe("joinedBefore", day)?,
                active_within: f.maybe("activeWithinDays", integer(1..=3650))?,
                inactive_for: f.maybe("inactiveForDays", integer(1..=3650))?,
                verified: f.maybe("emailVerified", boolean)?,
                role: f.maybe("role", one_of(&["admins", "non-admins"]))?,
                badge: f.maybe("verifiedBadge", one_of(&["yes", "no"]))?,
                membership: f.maybe("membership", one_of(&["members", "non-members"]))?,
                followers: f.maybe("minFollowers", integer(0..=100_000_000))?,
                posts: f.maybe("minPosts", integer(0..=100_000_000))?,
                banned: f.maybe("includeBanned", boolean)?,
            }))
        }
    })
}

/// `previewBodySchema`.
struct Previewed {
    audience: Audience,
    category: &'static str,
    subject: Option<String>,
    body: Option<String>,
    images: Vec<String>,
    design: Option<Design>,
    ignore_cap: bool,
}

impl Input for Previewed {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let f = object(given.body)?;
        Ok(Previewed {
            audience: f.must("audience", audience)?,
            category: f.must("category", one_of(&CATEGORIES))?,
            subject: f.maybe("subject", text(0..=MOST_SUBJECT))?.map(str::to_owned),
            body: f.maybe("body", text(0..=MOST_BODY))?.map(str::to_owned),
            images: pictures(f)?,
            design: designed(f)?,
            ignore_cap: f.maybe("ignoreFrequencyCap", boolean)?.unwrap_or(false),
        })
    }
}

const DAY_MS: i64 = 86_400_000;

async fn member_ids(ctx: &Ctx) -> Result<Vec<String>, Fail> {
    let sql = r#"select "referenceId" from "Subscription" where status in ('active', 'trialing')
        union select "userId" from gift_membership where "expiresAt" > $1"#;
    let rows = ctx.db.all("emailAudience.members", sql, &[&At::now()]).await?;
    Ok(rows.iter().map(|row| row.try_get(0)).collect::<Result<_, tokio_postgres::Error>>()?)
}

/// `audienceWhere`, over `"user" u`. A search's `%` and `_` are wildcards, as in Node.
async fn base(ctx: &Ctx, sql: &mut Sql, audience: &Audience, now: At) -> Result<String, Fail> {
    let mut and = vec![r#"u."isBot" = false and u.email is not null"#.to_owned()];
    let placeholder = sql.arg("%.placeholder.invalid".to_owned());
    and.push(format!("not (u.email ilike {placeholder})"));
    if !matches!(audience, Audience::Filter(f) if f.banned == Some(true)) {
        let now = sql.arg(now);
        and.push(format!(r#"(u."bannedUntil" is null or u."bannedUntil" <= {now})"#));
    }
    match audience {
        Audience::All => {}
        Audience::Manual(ids) => {
            let ids = sql.arg(ids.clone());
            and.push(format!("u.id = any({ids})"));
        }
        Audience::Filter(f) => {
            if let Some(search) = &f.search {
                let p = sql.arg(format!("%{search}%"));
                and.push(format!(
                    "(u.name ilike {p} or u.username ilike {p} or u.handle ilike {p} or u.email ilike {p})"
                ));
            }
            if let Some(domain) = &f.domain {
                let p = sql.arg(format!("%@{domain}"));
                and.push(format!("u.email ilike {p}"));
            }
            if let Some(after) = f.joined_after {
                let p = sql.arg(after);
                and.push(format!(r#"u."createdAt" >= {p}"#));
            }
            if let Some(before) = f.joined_before {
                let p = sql.arg(before.plus(DAY_MS));
                and.push(format!(r#"u."createdAt" < {p}"#));
            }
            if let Some(days) = f.active_within {
                let p = sql.arg(now.plus(-days * DAY_MS));
                and.push(format!(r#"u."lastSeenAt" >= {p}"#));
            }
            if let Some(days) = f.inactive_for {
                let p = sql.arg(now.plus(-days * DAY_MS));
                and.push(format!(r#"(u."lastSeenAt" is null or u."lastSeenAt" < {p})"#));
            }
            match f.verified {
                Some(true) => and.push(r#"u."emailVerified" = true"#.to_owned()),
                Some(false) => and.push(r#"not (u."emailVerified" = true)"#.to_owned()),
                None => {}
            }
            if let Some(role) = f.role {
                and.push(format!(r#"u."isAdmin" = {}"#, role == "admins"));
            }
            if let Some(badge) = f.badge {
                and.push(format!(r#"u."isVerified" = {}"#, badge == "yes"));
            }
            if let Some(membership) = f.membership {
                let ids = sql.arg(member_ids(ctx).await?);
                let how = if membership == "members" { "= any" } else { "<> all" };
                and.push(format!("u.id {how}({ids})"));
            }
            // Zero narrows nothing.
            for (column, least) in [("followerCount", f.followers), ("postCount", f.posts)] {
                if let Some(least) = least.filter(|least| *least > 0) {
                    let p = sql.arg(i32::try_from(least).unwrap_or(i32::MAX));
                    and.push(format!(r#"u."{column}" >= {p}"#));
                }
            }
        }
    }
    Ok(and.join(" and "))
}

/// `campaignContentHash`.
fn content_hash(
    category: &str,
    subject: &str,
    body: &str,
    images: &[String],
    design: Option<&Design>,
) -> Result<String, Fail> {
    let norm = |v: &str| js::trim(&v.replace("\r\n", "\n").replace('\r', "\n")).to_owned();
    let mut said = format!("{category}\n{}\n{}", norm(subject), norm(body));
    if !images.is_empty() {
        said.push_str(&format!("\n{}", images.join("\n")));
    }
    if let Some(design) = design {
        said.push('\n');
        said.push_str(&String::from_utf8_lossy(&js::stringify(design)?));
    }
    Ok(Sha256::digest(said.as_bytes()).iter().map(|b| format!("{b:02x}")).collect())
}

#[derive(Serialize)]
struct Person {
    id: String,
    name: Option<String>,
    handle: Option<String>,
    email: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Counted {
    matched: i64,
    eligible: i64,
    opted_out: i64,
    duplicates: i64,
    throttled: i64,
    sample: Vec<Person>,
}

/// `previewAudience`, its counts narrowed step by step.
async fn preview(ctx: Ctx, asked: Previewed) -> Result<Reply, Fail> {
    let written = |value: &Option<String>| value.clone().filter(|v| !js::trim(v).is_empty());
    let hash = match (written(&asked.subject), written(&asked.body)) {
        (Some(subject), Some(body)) => {
            let design = checked(&ctx, &asked.design, &body, asked.images.len());
            Some(content_hash(asked.category, &subject, &body, &asked.images, design.as_ref())?)
        }
        _ => None,
    };
    let now = At::now();
    let mut sql = Sql::new("");
    let base = base(&ctx, &mut sql, &asked.audience, now).await?;
    let said = |column: &str, value: bool| {
        format!(
            r#"exists (select 1 from notification_preference p where p."userId" = u.id and p."{column}" = {value})"#
        )
    };
    let pref = match asked.category {
        "announcements" => format!("not {}", said("emailAnnouncements", false)),
        "product" => said("emailProduct", true),
        _ => "true".to_owned(),
    };
    let dup = match hash {
        Some(hash) => {
            let key = sql.arg(format!("campaign:{hash}"));
            format!(r#"not exists (select 1 from email_delivery d where d."userId" = u.id and d."dedupeKey" = {key})"#)
        }
        None => "true".to_owned(),
    };
    let throttle = if asked.category == "service" || asked.ignore_cap {
        "true".to_owned()
    } else {
        let since = sql.arg(now.plus(-48 * 3_600_000));
        format!(
            r#"not exists (select 1 from email_delivery d where d."userId" = u.id and d.kind = 'campaign'
                and d."createdAt" > {since})"#
        )
    };
    let eligible = format!("{pref} and {dup} and {throttle}");
    sql.push(&format!(
        r#"select count(*), count(*) filter (where {pref}), count(*) filter (where {pref} and {dup}),
            count(*) filter (where {eligible}) from "user" u where {base}"#
    ));
    let counted = sql.one(&ctx.db, "user.count").await?.ok_or_else(|| Fail::broke("no count"))?;
    let (matched, after_pref, after_dup, eligible_count): (i64, i64, i64, i64) =
        (counted.try_get(0)?, counted.try_get(1)?, counted.try_get(2)?, counted.try_get(3)?);
    // The same values in the same places.
    sql.text = format!(
        r#"select u.id, up."displayName", u.name, u.handle, u.email
            from "user" u left join user_profile up on up."userId" = u.id
            where {base} and {eligible} order by u."createdAt" desc, u.id desc limit 8"#
    );
    let mut sample = Vec::new();
    for row in sql.all(&ctx.db, "user.sample").await? {
        let handle: Option<String> = row.try_get(3)?;
        let name = shown_name(row.try_get(1)?, row.try_get(2)?, handle.clone());
        sample.push(Person { id: row.try_get(0)?, name, handle, email: row.try_get(4)? });
    }
    Reply::json(&Counted {
        matched,
        eligible: eligible_count,
        opted_out: matched - after_pref,
        duplicates: after_pref - after_dup,
        throttled: after_dup - eligible_count,
        sample,
    })
}

/// `aiRewriteBodySchema`.
struct Passage {
    text: String,
    action: &'static str,
    subject: Option<String>,
}

impl Input for Passage {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let f = object(given.body)?;
        Ok(Passage {
            text: f.must("text", text(1..=MOST_BODY))?.to_owned(),
            action: f.must("action", one_of(&ACTIONS))?,
            subject: f.maybe("subject", text(0..=MOST_SUBJECT))?.map(str::to_owned),
        })
    }
}

/// `asData`.
pub(super) fn as_data(text: &str) -> String {
    format!("<user-content>\n{}\n</user-content>", text.replace("</user-content>", ""))
}

/// `clean`: what models wrap their output in.
fn clean(raw: &str, most: usize) -> String {
    let mut text = raw;
    let start = raw.trim_start_matches(js::is_space);
    for label in ["subject", "body", "email"] {
        if start.get(..label.len()).is_some_and(|head| head.eq_ignore_ascii_case(label))
            && let Some(rest) = start[label.len()..].trim_start_matches(js::is_space).strip_prefix(':')
        {
            text = rest.trim_start_matches(js::is_space);
            break;
        }
    }
    let text = text.trim_matches(|c| matches!(c, '"' | '\'' | '\u{201c}' | '\u{201d}'));
    let mut spaced = text.to_owned();
    while spaced.contains("\n\n\n") {
        spaced = spaced.replace("\n\n\n", "\n\n");
    }
    js::head(js::trim(&spaced), most).to_owned()
}

#[derive(Serialize)]
struct Rewritten {
    text: String,
}

async fn rewrite(ctx: Ctx, asked: Passage) -> Result<Reply, Fail> {
    if Provider::from_env().is_none() {
        return Ok(Reply::error(503, "AI writing is not available right now."));
    }
    let said = &ctx.app.build.mail;
    let at = ACTIONS.iter().position(|a| *a == asked.action).unwrap_or(0);
    let mut lines = vec![format!("Edit to make: {}", REWRITES[at])];
    if let Some(subject) = asked.subject.as_deref().map(js::trim).filter(|s| !s.is_empty()) {
        lines.push(format!("The email's subject, for context only:\n{}", as_data(subject)));
    }
    lines.push("The passage to edit:".to_owned());
    lines.push(as_data(&asked.text));
    let most = (js::len(&asked.text).div_ceil(2) + 300).min(4_000) as u32;
    let call = Call {
        task: "compose-assist",
        prompt: Some((&said.rewrite_id, said.rewrite_version)),
        timeout: Duration::from_secs(45),
        ..Call::new(said.rewrite.clone(), lines.join("\n"), most, 0.6)
    };
    let raw = ai::complete(&ctx.app, call).await?;
    let lead = &asked.text[..asked.text.len() - asked.text.trim_start_matches(js::is_space).len()];
    let trail = &asked.text[asked.text.trim_end_matches(js::is_space).len()..];
    let text = format!("{lead}{}{trail}", clean(&raw, said.rewrite_most));
    if js::trim(&text).is_empty() {
        return Ok(Reply::error(502, "Could not rewrite that. Try again."));
    }
    Reply::json(&Rewritten { text })
}
