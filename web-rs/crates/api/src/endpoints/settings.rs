//! What a member has set for themselves: a switch or a few in one row (`lib/feed/api/settings.*.server.ts`),
//! and lists of what that takes in: posts without a description, conversations they do not hear of.

use http::{Method, header};
use serde::{Deserialize, Serialize};

use super::preferences::profile_row;
use crate::cache::{Keep, display_key};
use crate::cursor::Cursor;
use crate::db::Sql;
use crate::db::Tx;
use crate::endpoint::{Cached, Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id::cuid;
use crate::js::{self, At, Cut};
use crate::limit::{Limit, READ, WRITE};
use crate::reply::{Json, Reply};
use crate::valid::{No, boolean, integer, object, one_of, trimmed};
use crate::{people, posts, visible};
use tokio_postgres::Row;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/settings/content-warnings", content_warnings).limit(READ),
        endpoint(Method::POST, "/api/settings/content-warnings", set_content_warnings).limit(WRITE),
        endpoint(Method::GET, "/api/settings/quiet-counts", quiet_counts).limit(READ),
        endpoint(Method::PUT, "/api/settings/quiet-counts", set_quiet_counts).limit(WRITE),
        endpoint(Method::GET, "/api/settings/alt-text", alt_text).limit(READ),
        endpoint(Method::POST, "/api/settings/alt-text", set_alt_text).limit(WRITE),
        endpoint(Method::GET, "/api/settings/auto-delete", auto_delete).limit(READ),
        endpoint(Method::GET, "/api/settings/missing-alt-text", missing_alt_text).limit(READ),
        endpoint(Method::GET, "/api/settings/muted-conversations", muted_conversations).limit(READ),
        endpoint(Method::GET, "/api/feed/signal", signals),
        endpoint(Method::POST, "/api/feed/signal", record_signal).limit(Limit::new("feed-signal", 60.0, 60_000)),
        endpoint(Method::DELETE, "/api/feed/signal", remove_signal),
        endpoint(Method::PUT, "/api/settings/auto-delete", set_auto_delete).limit(WRITE),
        endpoint(Method::GET, "/api/settings/blocked", blocked).limit(READ),
        endpoint(Method::GET, "/api/settings/leaderboard-privacy", leaderboard_privacy).limit(READ),
        endpoint(Method::PUT, "/api/settings/leaderboard-privacy", set_leaderboard_privacy).limit(WRITE),
        endpoint(Method::GET, "/api/settings/playtime-privacy", playtime).limit(READ),
        endpoint(Method::PUT, "/api/settings/playtime-privacy", set_playtime).limit(WRITE),
        endpoint(Method::POST, "/api/settings/playtime-privacy", dismiss_playtime_notice).limit(WRITE),
        endpoint(Method::GET, "/api/settings/read-receipts", read_receipts).limit(READ),
        endpoint(Method::PUT, "/api/settings/read-receipts", set_read_receipts).limit(WRITE),
        endpoint(Method::GET, "/api/settings/play-limits/surfaces", risk_surfaces)
            .for_whom(Who::Anybody)
            .limit(READ)
            .cached(Cached::private(60)),
        endpoint(Method::GET, "/api/settings/security/activity", security_activity).limit(READ),
        endpoint(Method::GET, "/api/settings/security/activity/export", security_export).limit(Limit::new(
            "security-activity-export",
            10.0,
            60_000,
        )),
        endpoint(Method::GET, "/api/settings/play-limits", play_limits).limit(READ),
        endpoint(Method::POST, "/api/settings/play-limits", set_play_limits).limit(WRITE),
    ]
}

/// A member's own answer that not even their browser keeps.
fn own<T: Serialize>(value: &T) -> Result<Reply, Fail> {
    Ok(Reply::json(value)?.header(header::CACHE_CONTROL, "private, no-store"))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ContentWarnings {
    show_content_warnings: bool,
}

impl Input for ContentWarnings {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let show_content_warnings = object(given.body)?.must("showContentWarnings", boolean)?;
        Ok(ContentWarnings { show_content_warnings })
    }
}

async fn content_warnings(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = r#"select "showContentWarnings" from user_profile where "userId" = $1"#;
    let row = ctx.db.one("userProfile.contentWarnings", sql, &[&ctx.me()?.id]).await?;
    own(&ContentWarnings { show_content_warnings: row.map_or(Ok(false), |row| row.try_get(0))? })
}

async fn set_content_warnings(ctx: Ctx, new: ContentWarnings) -> Result<Json<ContentWarnings>, Fail> {
    let sql = r#"insert into user_profile (id, "userId", "showContentWarnings", "updatedAt") values ($1, $2, $3, $4)
        on conflict ("userId") do update set "showContentWarnings" = $3, "updatedAt" = $4"#;
    let args = (cuid(), At::now());
    ctx.db
        .all("userProfile.setContentWarnings", sql, &[&args.0, &ctx.me()?.id, &new.show_content_warnings, &args.1])
        .await?;
    Ok(Json(new))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct QuietCounts {
    hide_counts_on_mine: bool,
    hide_counts_in_feed: bool,
}

/// Only the switches that are sent change.
struct NewQuietCounts {
    on_mine: Option<bool>,
    in_feed: Option<bool>,
}

impl Input for NewQuietCounts {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?.only(&["hideCountsOnMine", "hideCountsInFeed"])?;
        let new = NewQuietCounts {
            on_mine: fields.maybe("hideCountsOnMine", boolean)?,
            in_feed: fields.maybe("hideCountsInFeed", boolean)?,
        };
        if new.on_mine.is_none() && new.in_feed.is_none() { Err(Invalid::Body) } else { Ok(new) }
    }
}

async fn quiet_counts(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = r#"select "hideCountsOnMine", "hideCountsInFeed" from user_profile where "userId" = $1"#;
    let row = ctx.db.one("userProfile.quietCounts", sql, &[&ctx.me()?.id]).await?;
    own(&match row {
        Some(row) => QuietCounts { hide_counts_on_mine: row.try_get(0)?, hide_counts_in_feed: row.try_get(1)? },
        None => QuietCounts { hide_counts_on_mine: false, hide_counts_in_feed: false },
    })
}

async fn set_quiet_counts(ctx: Ctx, new: NewQuietCounts) -> Result<Json<QuietCounts>, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"insert into user_profile (id, "userId", "hideCountsOnMine", "hideCountsInFeed", "updatedAt")
        values ($1, $2, coalesce($3, false), coalesce($4, false), $5)
        on conflict ("userId") do update set "hideCountsOnMine" = coalesce($3, user_profile."hideCountsOnMine"),
            "hideCountsInFeed" = coalesce($4, user_profile."hideCountsInFeed"), "updatedAt" = $5
        returning "hideCountsOnMine", "hideCountsInFeed""#;
    let (id, now) = (cuid(), At::now());
    let row = ctx.db.one("userProfile.setQuietCounts", sql, &[&id, me, &new.on_mine, &new.in_feed, &now]).await?;
    let row = row.ok_or_else(|| Fail::broke("nothing was written"))?;
    if new.on_mine.is_some() {
        // It is shown beside their name on every post.
        ctx.cache.drop_key(&display_key(me)).await;
    }
    Ok(Json(QuietCounts { hide_counts_on_mine: row.try_get(0)?, hide_counts_in_feed: row.try_get(1)? }))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AltText {
    require_alt_text: bool,
}

impl Input for AltText {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(AltText { require_alt_text: object(given.body)?.must("requireAltText", boolean)? })
    }
}

async fn alt_text(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = r#"select "requireAltText" from "user" where id = $1"#;
    let row = ctx.db.one("user.requireAltText", sql, &[&ctx.me()?.id]).await?;
    own(&AltText { require_alt_text: row.map_or(Ok(false), |row| row.try_get(0))? })
}

async fn set_alt_text(ctx: Ctx, new: AltText) -> Result<Json<AltText>, Fail> {
    let sql = r#"update "user" set "requireAltText" = $2, "updatedAt" = $3 where id = $1 returning id"#;
    let args = (At::now(), new.require_alt_text);
    let row = ctx.db.one("user.setRequireAltText", sql, &[&ctx.me()?.id, &args.1, &args.0]).await?;
    row.ok_or_else(|| Fail::broke("the member is gone"))?;
    Ok(Json(new))
}

/// How many months a post stays, to count what that would take.
struct Preview(Option<i64>);

impl Input for Preview {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let months = given.query.integer("preview", 0..=24)?;
        if months.is_some_and(|months| !matches!(months, 3 | 6 | 12 | 24)) {
            return Err(Invalid::Query);
        }
        Ok(Preview(months))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AutoDelete {
    months: Option<i32>,
    last_run_at: Option<At>,
    #[serde(skip_serializing_if = "Option::is_none")]
    eligible: Option<i64>,
}

async fn auto_delete(ctx: Ctx, Preview(preview): Preview) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"select months, "lastRunAt" from post_auto_delete where "userId" = $1"#;
    let row = ctx.db.one("postAutoDelete.own", sql, &[me]).await?;
    let (months, last_run_at) = match &row {
        Some(row) => (Some(row.try_get(0)?), row.try_get(1)?),
        None => (None, None),
    };
    let eligible = match preview {
        Some(months) => {
            // A pinned post, a saved one and one that was brought back stay.
            let sql = r#"select count(*) from (select 1 from rmheet p
                where p."userId" = $1 and p."deletedAt" is null and p."pinnedAt" is null and p."createdAt" < $2
                    and not exists (select 1 from saved_item s
                        where s."userId" = $1 and s."entityType" = 'rmhark' and s."entityId" = p.id)
                    and not exists (select 1 from post_lifecycle l where l."postId" = p.id and l."keepForever")
                limit 1000) as old"#;
            let row = ctx.db.one("rmheet.countOld", sql, &[me, &At::now().plus_months(-months)]).await?;
            Some(row.map_or(Ok(0), |row| row.try_get(0))?)
        }
        None => None,
    };
    own(&AutoDelete { months, last_run_at, eligible })
}

/// The last post of a page: when it was written, and its id.
struct Before(Option<(At, String)>);

impl Input for Before {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let Some(cursor) = given.query.text("after", 0..=200)? else { return Ok(Before(None)) };
        let (at, id) = cursor.split_once('|').ok_or(Invalid::Query)?;
        let at = At::parse(at).ok_or(Invalid::Query)?;
        if !(1..=64).contains(&js::len(id)) {
            return Err(Invalid::Query);
        }
        Ok(Before(Some((at, id.to_owned()))))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MissingAlts {
    rows: Vec<MissingAlt>,
    total: Option<i32>,
    capped: bool,
    next_cursor: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MissingAlt {
    id: String,
    first_line: Cut,
    created_at: At,
    image_urls: Vec<String>,
    image_alts: Vec<String>,
    missing: usize,
}

/// The first line of a text that says something.
fn first_line(text: &str) -> &str {
    text.split('\n').map(js::trim).find(|line| !line.is_empty()).unwrap_or_default()
}

/// A page of the member's own posts with a picture that nobody has described. Few posts have one, so it reads up to
/// five hundred to find twenty, and says where it stopped.
async fn missing_alt_text(ctx: Ctx, Before(before): Before) -> Result<Reply, Fail> {
    const PAGE: usize = 20;
    const BATCH: usize = 100;
    let me = &ctx.me()?.id;
    let (is_first, now) = (before.is_none(), At::now());
    let (mut rows, mut cursor, mut more): (Vec<MissingAlt>, _, _) = (Vec::new(), before, false);
    'pages: for _ in 0..5 {
        let mut sql = Sql::new(r#"select id, content, "createdAt", "imageUrls", "imageAlts" from rmheet"#);
        let (user, now) = (sql.arg(me.clone()), sql.arg(now));
        sql.push(&format!(
            r#" where "userId" = {user} and "deletedAt" is null and "imageUrls" <> '{{}}'
                and ("expiresAt" is null or "expiresAt" > {now})"#
        ));
        if let Some((at, id)) = &cursor {
            let (at, id) = (sql.arg(*at), sql.arg(id.clone()));
            sql.push(&format!(r#" and ("createdAt", id) < ({at}, {id})"#));
        }
        let most = sql.arg(BATCH as i64);
        sql.push(&format!(r#" order by "createdAt" desc, id desc limit {most}"#));
        let found = sql.all(&ctx.db, "rmheet.withImages").await?;
        more = found.len() == BATCH;
        for (at, row) in found.iter().enumerate() {
            let (id, content, created_at): (String, String, At) = (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?);
            cursor = Some((created_at, id.clone()));
            let image_urls: Vec<String> = row.try_get(3)?;
            let mut image_alts = row.try_get::<_, Option<Vec<String>>>(4)?.unwrap_or_default();
            image_alts.resize(image_urls.len(), String::new());
            let missing = image_alts.iter().filter(|alt| js::trim(alt).is_empty()).count();
            if missing == 0 {
                continue;
            }
            let first_line = Cut::shortened(first_line(&content), 80)?;
            rows.push(MissingAlt { id, first_line, created_at, image_urls, image_alts, missing });
            if rows.len() == PAGE {
                more = more || at + 1 < found.len();
                break 'pages;
            }
        }
        if !more {
            break;
        }
    }
    let total = if is_first { Some(count_missing(&ctx, me).await?) } else { None };
    own(&MissingAlts {
        rows,
        total: total.map(|total| total.min(99)),
        capped: total.is_some_and(|total| total > 99),
        next_cursor: cursor.filter(|_| more).map(|(at, id)| format!("{at}|{id}")),
    })
}

/// How many there are, up to a hundred.
async fn count_missing(ctx: &Ctx, me: &str) -> Result<i32, Fail> {
    let sql = r#"select count(*)::int from (select 1 from rmheet
        where "userId" = $1 and "deletedAt" is null and ("expiresAt" is null or "expiresAt" > now())
            and cardinality("imageUrls") > 0
            and exists (select 1 from lateral generate_series(1, cardinality("imageUrls")) as i
                where coalesce("imageAlts"[i], '')
                    ~ '^[\s\u00a0\u1680\u2000-\u200a\u2028\u2029\u202f\u205f\u3000\ufeff]*$')
        limit 100) as missing"#;
    let row = ctx.db.one("rmheet.countMissingAlts", sql, &[&me]).await?;
    Ok(row.map_or(Ok(0), |row| row.try_get(0))?)
}

/// The key of the conversation a page ended with.
struct Conversation(Option<String>);

impl Input for Conversation {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Conversation(given.query.text("cursor", 0..=80)?.map(str::to_owned)))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MutedConversations {
    items: Vec<MutedConversation>,
    next_cursor: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MutedConversation {
    root_id: String,
    mode: &'static str,
    mute_until: Option<At>,
    indefinite: bool,
    /// None when the member may not read it any more. They can still hear of it again.
    post: Option<MutedPost>,
}

#[derive(Serialize)]
struct MutedPost {
    text: Cut,
    /// It costs, and they have not paid.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    locked: bool,
    author: String,
    link: String,
}

const POST: &str = "post:";
/// The year 3000. A mute until then or later has no end.
const NO_END: At = At(32_503_680_000_000);

async fn muted_conversations(ctx: Ctx, Conversation(cursor): Conversation) -> Result<Reply, Fail> {
    const PAGE: usize = 50;
    let (me, now) = (ctx.me()?.id.as_str(), At::now());
    let mut sql = Sql::new(r#"select p."scopeKey", p."muteUntil" from conversation_pref p"#);
    let (user, at) = (sql.arg(me.to_owned()), sql.arg(now));
    sql.push(&format!(
        r#" where p."userId" = {user} and p."scopeKey" like 'post:%' and (p."muteUntil" > {at} or p."mentionsOnly")"#
    ));
    let cursor = cursor.filter(|cursor| cursor.starts_with(POST));
    // From the cursor's own place on, and one less: the row itself, unless that is over by now, as Node has it.
    let skip = i64::from(cursor.is_some());
    if let Some(cursor) = cursor {
        let cursor = sql.arg(cursor);
        sql.push(&format!(
            r#" and exists (select 1 from conversation_pref c where c."userId" = {user} and c."scopeKey" = {cursor}
                and (p."updatedAt" < c."updatedAt" or (p."updatedAt" = c."updatedAt" and p."scopeKey" >= c."scopeKey")))"#
        ));
    }
    let (most, skip) = (sql.arg(PAGE as i64 + 1), sql.arg(skip));
    sql.push(&format!(r#" order by p."updatedAt" desc, p."scopeKey" limit {most} offset {skip}"#));
    let rows = sql.all(&ctx.db, "conversationPref.muted").await?;
    let rows = rows.iter().map(|row| Ok((row.try_get(0)?, row.try_get(1)?)));
    let mut rows = rows.collect::<Result<Vec<(String, Option<At>)>, Fail>>()?;
    let has_more = rows.len() > PAGE;
    rows.truncate(PAGE);

    let ids: Vec<String> = rows.iter().map(|(key, _)| key[POST.len()..].to_owned()).collect();
    let found = if ids.is_empty() {
        Vec::new()
    } else {
        posts::rows(&ctx, "rmheet.ofMuted", Some(me), async |sql| {
            let ids = sql.arg(ids);
            sql.push(&format!(" and p.id = any({ids})"));
            visible::posts(&ctx, sql, "p", Some(me), false).await
        })
        .await?
    };
    let authors: Vec<String> = found.iter().map(|post| post.user_id.clone()).collect();
    let people = people::fresh(&ctx, &authors).await?;
    let shown = |post: &posts::Post| -> Result<MutedPost, Fail> {
        let author = people.get(&post.user_id).ok_or_else(|| Fail::broke("a post without its author"))?;
        let locked = post.is_locked(Some(me));
        Ok(MutedPost {
            text: if locked { Cut::whole("")? } else { Cut::shortened(first_line(&post.content), 120)? },
            locked,
            author: author.name.as_ref().or(author.handle.as_ref()).cloned().unwrap_or_default(),
            link: format!("/u/{}/post/{}", author.handle.as_ref().unwrap_or(&author.id), post.id),
        })
    };
    let next_cursor = rows.last().filter(|_| has_more).map(|(key, _)| key.clone());
    let items = rows.into_iter().map(|(key, until)| {
        // Muted for a time, or only for what does not name them.
        let until = until.filter(|until| *until > now);
        let root_id = key[POST.len()..].to_owned();
        Ok(MutedConversation {
            mode: if until.is_some() { "none" } else { "mentions" },
            mute_until: until.filter(|until| *until < NO_END),
            indefinite: until.is_some_and(|until| until >= NO_END),
            post: found.iter().find(|post| post.id == root_id).map(shown).transpose()?,
            root_id,
        })
    });
    own(&MutedConversations { items: items.collect::<Result<_, Fail>>()?, next_cursor })
}

/// Whom and what they want less of in their feed, or more, as Node keeps it.
#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Signals {
    less_authors: Vec<String>,
    muted_tags: Vec<String>,
    followed_tags: Vec<String>,
}

async fn signals(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let load = async || {
        let mut signals = Signals::default();
        for row in &ctx
            .db
            .all("feedSignal.own", r#"select kind, "targetId" from feed_signal where "userId" = $1"#, &[me])
            .await?
        {
            match row.try_get(0)? {
                "less_author" => signals.less_authors.push(row.try_get(1)?),
                "mute_tag" => signals.muted_tags.push(row.try_get(1)?),
                "follow_tag" => signals.followed_tags.push(row.try_get(1)?),
                _ => {}
            }
        }
        Ok(signals)
    };
    Reply::json(&*ctx.cache.get(&format!("feed-signals:{me}"), Keep::ms(60_000).here(), load).await?)
}

/// `3`, `6`, `12` or `24` months, or `null` to switch it off.
struct NewAutoDelete(Option<i32>);

impl Input for NewAutoDelete {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let months = object(given.body)?.must("months", |value| {
            if value.is_null() {
                return Ok(None);
            }
            let months = value.as_f64().filter(|months| [3.0, 6.0, 12.0, 24.0].contains(months)).ok_or(No)?;
            Ok(Some(months as i32))
        })?;
        Ok(NewAutoDelete(months))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AutoDeleteSetting {
    months: Option<i32>,
    last_run_at: Option<At>,
}

async fn set_auto_delete(ctx: Ctx, NewAutoDelete(months): NewAutoDelete) -> Result<Json<AutoDeleteSetting>, Fail> {
    let me = &ctx.me()?.id;
    match months {
        None => {
            let sql = r#"delete from post_auto_delete where "userId" = $1 returning "userId""#;
            ctx.db.all("postAutoDelete.off", sql, &[me]).await?;
        }
        // A changed window is applied at the next run, not twenty hours after it.
        Some(months) => {
            let sql = r#"insert into post_auto_delete ("userId", months, "updatedAt") values ($1, $2, $3)
                on conflict ("userId") do update set months = $2, "lastRunAt" = null, "updatedAt" = $3
                returning "userId""#;
            ctx.db.one("postAutoDelete.set", sql, &[me, &months, &At::now()]).await?;
        }
    }
    let sql = r#"select months, "lastRunAt" from post_auto_delete where "userId" = $1"#;
    Ok(Json(match ctx.db.one("postAutoDelete.own", sql, &[me]).await? {
        Some(row) => AutoDeleteSetting { months: Some(row.try_get(0)?), last_run_at: row.try_get(1)? },
        None => AutoDeleteSetting { months: None, last_run_at: None },
    }))
}

/// A page of whom the member blocked or muted.
struct Listed {
    muted: bool,
    filter: String,
    after: Option<String>,
}

impl Input for Listed {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let query = given.query;
        let tab = query.one_of("tab", &["blocked", "muted"])?;
        let filter = query.trimmed("q", 0..=64)?.unwrap_or_default();
        // A leading `@` is a handle's.
        let filter = filter.strip_prefix('@').unwrap_or(filter).to_owned();
        let after = query.text("after", 1..=200)?.map(str::to_owned);
        Ok(Listed { muted: tab == Some("muted"), filter, after })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ListedPage {
    tab: &'static str,
    items: Vec<ListedPerson>,
    next_cursor: Option<String>,
    counts: Counted,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ListedPerson {
    user_id: String,
    deleted: bool,
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
    since: At,
    expires_at: Option<At>,
}

#[derive(Serialize)]
struct Counted {
    blocked: i64,
    muted: i64,
}

const PEOPLE_PAGE: usize = 50;

async fn blocked(ctx: Ctx, asked: Listed) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let after = Cursor::of(asked.after.as_deref())?;
    let (table, owner, other, ends) = if asked.muted {
        ("user_mute", r#""muterId""#, r#""mutedId""#, r#"t."expiresAt""#)
    } else {
        ("user_block", r#""blockerId""#, r#""blockedId""#, r#"null::timestamp"#)
    };
    let mut sql = Sql::new(&format!(
        r#"select t.id, t."createdAt", {ends}, u.id, u.name, u.handle, coalesce(up."displayName", u.name),
            coalesce(up."customImage", u.image)
        from {table} t join "user" u on u.id = t.{other} left join user_profile up on up."userId" = u.id
        where t.{owner} = "#
    ));
    let user = sql.arg(me.clone());
    sql.push(&user);
    if let Some(after) = &after {
        after.before(&mut sql, "t");
    }
    let now = At::now();
    if asked.muted {
        let now = sql.arg(now);
        sql.push(&format!(r#" and (t."expiresAt" is null or t."expiresAt" > {now})"#));
    }
    if !asked.filter.is_empty() {
        // `startsWith`, without case. Node gives `like` the text as it came, so `%` and `_` stand for others here too.
        let starts = sql.arg(format!("{}%", asked.filter));
        sql.push(&format!(
            r#" and (u.name ilike {starts} or u.handle ilike {starts} or up."displayName" ilike {starts})"#
        ));
    }
    let most = sql.arg(PEOPLE_PAGE as i64 + 1);
    sql.push(&format!(r#" order by t."createdAt" desc, t.id desc limit {most}"#));
    let rows = sql.all(&ctx.db, "userBlock.listed").await?;
    let shown = &rows[..rows.len().min(PEOPLE_PAGE)];
    let next_cursor = match shown.last().filter(|_| rows.len() > PEOPLE_PAGE) {
        Some(last) => Some(Cursor::write(last.try_get(1)?, last.try_get(0)?)),
        None => None,
    };
    let person = |row: &tokio_postgres::Row| {
        let user_id: String = row.try_get(3)?;
        let (raw, handle): (Option<String>, Option<String>) = (row.try_get(4)?, row.try_get(5)?);
        // A deleted account shows nothing of itself. The id stays, which undoing needs.
        let deleted = user_id == "deleted-user" || (raw.as_deref() == Some("Deleted user") && handle.is_none());
        let (since, expires_at) = (row.try_get(1)?, row.try_get(2)?);
        Ok::<_, Fail>(if deleted {
            ListedPerson { user_id, deleted, name: None, handle: None, image: None, since, expires_at }
        } else {
            let (name, image) = (row.try_get(6)?, row.try_get(7)?);
            ListedPerson { user_id, deleted, name, handle, image, since, expires_at }
        })
    };
    let items = shown.iter().map(person).collect::<Result<Vec<_>, _>>()?;
    let sql = r#"select (select count(*) from user_block where "blockerId" = $1),
        (select count(*) from user_mute where "muterId" = $1 and ("expiresAt" is null or "expiresAt" > $2))"#;
    let row = ctx.db.one("userBlock.counts", sql, &[me, &now]).await?;
    let row = row.ok_or_else(|| Fail::broke("no counts"))?;
    let counts = Counted { blocked: row.try_get(0)?, muted: row.try_get(1)? };
    let tab = if asked.muted { "muted" } else { "blocked" };
    own(&ListedPage { tab, items, next_cursor, counts })
}

#[derive(Serialize)]
struct Hidden {
    hidden: bool,
}

async fn leaderboard_privacy(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = r#"select "hideFromLeaderboards" from user_profile where "userId" = $1"#;
    let row = ctx.db.one("userProfile.leaderboardPrivacy", sql, &[&ctx.me()?.id]).await?;
    own(&Hidden { hidden: row.map_or(Ok(false), |row| row.try_get(0))? })
}

/// `{ hidden }` and nothing else.
struct NewHidden(bool);

impl Input for NewHidden {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(NewHidden(object(given.body)?.only(&["hidden"])?.must("hidden", boolean)?))
    }
}

async fn set_leaderboard_privacy(ctx: Ctx, NewHidden(hidden): NewHidden) -> Result<Json<Hidden>, Fail> {
    let mut row = profile_row(&ctx.me()?.id);
    row.set("hideFromLeaderboards", hidden);
    let returning = r#""hideFromLeaderboards""#;
    let row = row.run(&ctx.db, "userProfile.setLeaderboardPrivacy", "user_profile", r#""userId""#, returning).await?;
    ctx.cache.drop_key("leaderboard:hidden-users").await;
    Ok(Json(Hidden { hidden: row.try_get(0)? }))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Playtime {
    playtime_privacy: &'static str,
    notice_dismissed: bool,
}

const PLAYTIME: [&str; 3] = ["public", "followers", "private"];

async fn playtime_of(ctx: &Ctx) -> Result<Playtime, Fail> {
    let sql = r#"select "playtimePrivacy"::text, "playtimeNoticeDismissedAt" from "user" where id = $1"#;
    let row = ctx.db.one("user.playtimePrivacy", sql, &[&ctx.me()?.id]).await?;
    let (privacy, dismissed): (Option<String>, Option<At>) = match &row {
        Some(row) => (row.try_get(0)?, row.try_get(1)?),
        None => (None, None),
    };
    let playtime_privacy = PLAYTIME.into_iter().find(|known| privacy.as_deref() == Some(*known)).unwrap_or("public");
    Ok(Playtime { playtime_privacy, notice_dismissed: dismissed.is_some() })
}

async fn playtime(ctx: Ctx, (): ()) -> Result<Json<Playtime>, Fail> {
    Ok(Json(playtime_of(&ctx).await?))
}

struct NewPlaytime(&'static str);

impl Input for NewPlaytime {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(NewPlaytime(object(given.body)?.must("playtimePrivacy", one_of(&PLAYTIME))?))
    }
}

async fn set_playtime(ctx: Ctx, NewPlaytime(privacy): NewPlaytime) -> Result<Json<Playtime>, Fail> {
    let sql = r#"update "user" set "playtimePrivacy" = $2, "updatedAt" = $3 where id = $1 returning id"#;
    let row = ctx.db.one("user.setPlaytimePrivacy", sql, &[&ctx.me()?.id, &privacy, &At::now()]).await?;
    row.ok_or_else(|| Fail::broke("the member is gone"))?;
    Ok(Json(playtime_of(&ctx).await?))
}

struct Dismiss;

impl Input for Dismiss {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        object(given.body)?.must("dismissNotice", |value| value.as_bool().filter(|yes| *yes).ok_or(No))?;
        Ok(Dismiss)
    }
}

async fn dismiss_playtime_notice(ctx: Ctx, Dismiss: Dismiss) -> Result<Json<Playtime>, Fail> {
    let sql = r#"update "user" set "playtimeNoticeDismissedAt" = $2, "updatedAt" = $2 where id = $1 returning id"#;
    let row = ctx.db.one("user.dismissPlaytimeNotice", sql, &[&ctx.me()?.id, &At::now()]).await?;
    row.ok_or_else(|| Fail::broke("the member is gone"))?;
    Ok(Json(playtime_of(&ctx).await?))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Receipts {
    read_receipts: bool,
    typing_indicators: bool,
}

async fn read_receipts(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = r#"select "readReceipts", "typingIndicators" from user_profile where "userId" = $1"#;
    let row = ctx.db.one("userProfile.receipts", sql, &[&ctx.me()?.id]).await?;
    own(&match row {
        Some(row) => Receipts { read_receipts: row.try_get(0)?, typing_indicators: row.try_get(1)? },
        None => Receipts { read_receipts: true, typing_indicators: true },
    })
}

struct NewReceipts(Option<bool>, Option<bool>);

impl Input for NewReceipts {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let new = NewReceipts(fields.maybe("readReceipts", boolean)?, fields.maybe("typingIndicators", boolean)?);
        if new.0.is_none() && new.1.is_none() { Err(Invalid::Body) } else { Ok(new) }
    }
}

async fn set_read_receipts(ctx: Ctx, NewReceipts(read, typing): NewReceipts) -> Result<Json<Receipts>, Fail> {
    let mut row = profile_row(&ctx.me()?.id);
    if let Some(read) = read {
        row.set("readReceipts", read);
    }
    if let Some(typing) = typing {
        row.set("typingIndicators", typing);
    }
    let returning = r#""readReceipts", "typingIndicators""#;
    let row = row.run(&ctx.db, "userProfile.setReceipts", "user_profile", r#""userId""#, returning).await?;
    Ok(Json(Receipts { read_receipts: row.try_get(0)?, typing_indicators: row.try_get(1)? }))
}

/// Whether the member shut themselves out of everything with stakes. A cool-off hides nothing.
async fn risk_surfaces(ctx: Ctx, (): ()) -> Result<Json<Hidden>, Fail> {
    let Some(me) = ctx.member() else { return Ok(Json(Hidden { hidden: false })) };
    let sql = r#"select "selfExcludedUntil" from user_play_limits where "userId" = $1"#;
    let until: Option<At> = match ctx.db.one("userPlayLimits.excluded", sql, &[&me.id]).await? {
        Some(row) => row.try_get(0)?,
        None => None,
    };
    Ok(Json(Hidden { hidden: until.is_some_and(|until| until > At::now()) }))
}

/// What a member can have happen to their account (`SECURITY_EVENT_KINDS`), by what they filter for.
const SIGN_INS: [&str; 6] = [
    "sign_in",
    "sign_in_new_device",
    "sign_out",
    "session_revoked",
    "other_sessions_revoked",
    "account_secured_by_admin",
];
const METHODS: [&str; 11] = [
    "method_connected",
    "method_removed",
    "account_merged",
    "passkey_added",
    "passkey_removed",
    "password_changed",
    "password_reset_requested",
    "password_reset_completed",
    "two_factor_enabled",
    "two_factor_disabled",
    "backup_codes_regenerated",
];
const ACCOUNT: [&str; 4] = ["email_changed", "handle_changed", "deletion_scheduled", "deletion_cancelled"];

fn event_kinds(filter: Option<&str>) -> Vec<&'static str> {
    match filter {
        Some("sign-ins") => SIGN_INS.to_vec(),
        Some("methods") => METHODS.to_vec(),
        Some("account") => ACCOUNT.to_vec(),
        _ => SIGN_INS.iter().chain(&METHODS).chain(&ACCOUNT).copied().collect(),
    }
}

struct Events {
    before: Option<i64>,
    filter: Option<&'static str>,
}

impl Input for Events {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let digits = |text: &str| (1..=18).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_digit());
        let before = match given.query.last("cursor") {
            Some(cursor) => Some(cursor.parse().ok().filter(|_| digits(cursor)).ok_or(Invalid::Query)?),
            None => None,
        };
        let filter = given.query.one_of("filter", &["all", "sign-ins", "methods", "account"])?;
        Ok(Events { before, filter })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct EventPage {
    items: Vec<SecurityEvent>,
    next_cursor: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SecurityEvent {
    id: String,
    kind: String,
    device: Option<String>,
    created_at: At,
    this_device: bool,
    same_network: Option<bool>,
    detail: Option<Detail>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Detail {
    #[serde(skip_serializing_if = "Option::is_none")]
    provider_id: Option<Cut>,
    #[serde(skip_serializing_if = "Option::is_none")]
    provider_ids: Option<Vec<Cut>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    old_handle: Option<Cut>,
    #[serde(skip_serializing_if = "Option::is_none")]
    new_handle: Option<Cut>,
}

const MOST_DETAIL: usize = 80;

fn said(value: Option<&js::Json>) -> Option<&str> {
    value.and_then(js::Json::as_str).filter(|text| !text.is_empty())
}

/// `sanitizeDetail`: the four things a detail may say, each cut short.
fn detail(stored: &js::Json) -> Result<Option<Detail>, Fail> {
    let cut = |text: Option<&str>| text.map(|text| Cut::at(text, MOST_DETAIL)).transpose();
    let ids = stored.get("providerIds").and_then(js::Json::as_array).unwrap_or_default();
    let ids = ids.iter().filter_map(|id| said(Some(id))).take(10).map(|id| Cut::at(id, MOST_DETAIL));
    let ids = ids.collect::<Result<Vec<_>, _>>()?;
    let detail = Detail {
        provider_id: cut(said(stored.get("providerId")))?,
        provider_ids: Some(ids).filter(|ids| !ids.is_empty()),
        old_handle: cut(said(stored.get("oldHandle")))?,
        new_handle: cut(said(stored.get("newHandle")))?,
    };
    let empty = detail.provider_id.is_none()
        && detail.provider_ids.is_none()
        && detail.old_handle.is_none()
        && detail.new_handle.is_none();
    Ok((!empty).then_some(detail))
}

const EVENTS_PAGE: usize = 30;

async fn security_activity(ctx: Ctx, asked: Events) -> Result<Json<EventPage>, Fail> {
    let me = &ctx.me()?.id;
    let session = ctx.known.as_ref().map(|known| known.session.id.clone()).filter(|id| !id.is_empty());
    let mut sql = Sql::new(
        r#"select id, kind, device, "createdAt", "sessionId", "ipHash", detail from security_event where "userId" = "#,
    );
    let (user, kinds) = (sql.arg(me.clone()), sql.arg(event_kinds(asked.filter)));
    sql.push(&format!("{user} and kind = any({kinds})"));
    if let Some(before) = asked.before {
        let before = sql.arg(before);
        sql.push(&format!(" and id < {before}"));
    }
    let most = sql.arg(EVENTS_PAGE as i64 + 1);
    sql.push(&format!(" order by id desc limit {most}"));
    let rows = sql.all(&ctx.db, "securityEvent.page").await?;
    let network: Option<String> = match &session {
        Some(session) => {
            let sql = r#"select "ipHash" from "session" where id = $1 and "userId" = $2"#;
            let row = ctx.db.one("session.ipHash", sql, &[session, me]).await?;
            row.map_or(Ok::<_, Fail>(None), |row| Ok(row.try_get(0)?))?
        }
        None => None,
    };
    let page = &rows[..rows.len().min(EVENTS_PAGE)];
    let next_cursor = match page.last().filter(|_| rows.len() > EVENTS_PAGE) {
        Some(last) => Some(last.try_get::<_, i64>(0)?.to_string()),
        None => None,
    };
    let event = |row: &tokio_postgres::Row| {
        let of: Option<String> = row.try_get(4)?;
        let ip: Option<String> = row.try_get(5)?;
        let same_network = match (&network, &ip) {
            (Some(now), Some(then)) if !now.is_empty() && !then.is_empty() => Some(now == then),
            _ => None,
        };
        Ok::<_, Fail>(SecurityEvent {
            id: row.try_get::<_, i64>(0)?.to_string(),
            kind: row.try_get(1)?,
            device: row.try_get(2)?,
            created_at: row.try_get(3)?,
            this_device: session.is_some() && of == session,
            same_network,
            detail: detail(&row.try_get::<_, Option<js::Json>>(6)?.unwrap_or_default())?,
        })
    };
    Ok(Json(EventPage { items: page.iter().map(event).collect::<Result<_, _>>()?, next_cursor }))
}

/// `csvCell`: a spreadsheet runs a cell that begins like a formula, and this keeps it text.
fn csv_cell(value: &str) -> String {
    let mut cell = value.to_owned();
    if cell.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        cell.insert(0, '\'');
    }
    if cell.contains(['"', ',', '\r', '\n']) { format!("\"{}\"", cell.replace('"', "\"\"")) } else { cell }
}

/// `describeDetail`.
fn described(stored: &js::Json) -> String {
    let cut = |text: &str| js::head(text, MOST_DETAIL).to_owned();
    let ids = stored.get("providerIds").and_then(js::Json::as_array).unwrap_or_default();
    let ids: Vec<String> = ids.iter().filter_map(|id| said(Some(id))).take(10).map(cut).collect();
    let one = |key: &str, label: &str| said(stored.get(key)).map(|text| format!("{label}={}", cut(text)));
    let parts = [
        one("providerId", "provider"),
        (!ids.is_empty()).then(|| format!("providers={}", ids.join("|"))),
        one("oldHandle", "old_handle"),
        one("newHandle", "new_handle"),
    ];
    parts.into_iter().flatten().collect::<Vec<_>>().join("; ")
}

async fn security_export(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = r#"select "createdAt", kind, device, detail from security_event where "userId" = $1
        order by id desc limit 20000"#;
    let rows = ctx.db.all("securityEvent.export", sql, &[&ctx.me()?.id]).await?;
    let mut csv = "time,event,device,detail\r\n".to_owned();
    for row in &rows {
        let at: At = row.try_get(0)?;
        let (kind, device): (String, Option<String>) = (row.try_get(1)?, row.try_get(2)?);
        let detail = row.try_get::<_, Option<js::Json>>(3)?.unwrap_or_default();
        let cells = [at.to_string(), kind, device.unwrap_or_default(), described(&detail)];
        csv.push_str(&cells.map(|cell| csv_cell(&cell)).join(","));
        csv.push_str("\r\n");
    }
    let mut reply =
        Reply { stream: None, status: http::StatusCode::OK, headers: http::HeaderMap::new(), body: csv.into() };
    reply = reply
        .header(header::CONTENT_TYPE, "text/csv; charset=utf-8")
        .header(header::CONTENT_DISPOSITION, "attachment; filename=\"security-activity.csv\"")
        .header(header::CACHE_CONTROL, "private, no-store");
    Ok(reply)
}

/// Whom or which tag a signal is about.
struct Signal {
    kind: &'static str,
    target: String,
}

impl Input for Signal {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let kind = fields.must("kind", one_of(&["less_author", "mute_tag", "follow_tag"]))?;
        let target = fields.must("targetId", trimmed(1..=64))?;
        // A tag is kept as `normalizeTag` writes it.
        let target = match kind {
            "less_author" => target.to_owned(),
            _ => {
                let tag = js::trim(target);
                js::head(&tag.strip_prefix('#').unwrap_or(tag).to_lowercase(), 64).to_owned()
            }
        };
        Ok(Signal { kind, target })
    }
}

#[derive(Serialize)]
struct Recorded {
    ok: bool,
}

async fn record_signal(ctx: Ctx, signal: Signal) -> Result<Json<Recorded>, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"insert into feed_signal ("userId", kind, "targetId") values ($1, $2, $3)
        on conflict ("userId", kind, "targetId") do nothing returning kind"#;
    ctx.db.all("feedSignal.record", sql, &[me, &signal.kind, &signal.target]).await?;
    ctx.cache.drop_key(&format!("feed-signals:{me}")).await;
    Ok(Json(Recorded { ok: true }))
}

async fn remove_signal(ctx: Ctx, signal: Signal) -> Result<Json<Recorded>, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"delete from feed_signal where "userId" = $1 and kind = $2 and "targetId" = $3 returning kind"#;
    ctx.db.all("feedSignal.remove", sql, &[me, &signal.kind, &signal.target]).await?;
    ctx.cache.drop_key(&format!("feed-signals:{me}")).await;
    Ok(Json(Recorded { ok: true }))
}

/* ── Play limits (`lib/economy/play-limits.ts`, `spend-budget.ts`) ───────── */

/// How long a loosening waits.
const LOOSENING_DELAY: i64 = 86_400_000;

/// A cap, and a change of it that is waiting. Both caps go by the same rule.
#[derive(Clone, Copy, Default)]
struct Cap {
    now: Option<i32>,
    pending: Option<i32>,
    pending_at: Option<At>,
}

impl Cap {
    fn matured(&self, at: At) -> bool {
        self.pending_at.is_some_and(|pending| pending <= at)
    }

    /// A matured change folded in.
    fn settled(&self, at: At) -> Cap {
        if self.matured(at) { Cap { now: self.pending, pending: None, pending_at: None } } else { *self }
    }

    /// What it is after asking for `asked`: less at once, more a day later.
    fn change(&self, asked: Option<i32>, at: At) -> Cap {
        let base = self.settled(at);
        let loosens = match (base.now, asked) {
            (current, None) => current.is_some(),
            (None, Some(_)) => false,
            (Some(current), Some(next)) => next > current,
        };
        if loosens {
            Cap { now: base.now, pending: asked, pending_at: Some(at.plus(LOOSENING_DELAY)) }
        } else {
            Cap { now: asked, pending: None, pending_at: None }
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Limits {
    daily: Cap,
    excluded_until: Option<At>,
    cool_off_until: Option<At>,
}

const LIMITS: &str = r#"select "dailyCoinCap", "pendingCap", "pendingCapAt", "selfExcludedUntil", "coolOffUntil"
    from user_play_limits where "userId" = $1"#;

const BUDGET: &str = r#"select "monthlySpendCap", "pendingSpendCap", "pendingSpendCapAt"
    from user_play_limits where "userId" = $1"#;

fn cap_of(row: &Row) -> Result<Cap, Fail> {
    Ok(Cap { now: row.try_get(0)?, pending: row.try_get(1)?, pending_at: row.try_get(2)? })
}

fn limits_of(row: Option<&Row>) -> Result<Limits, Fail> {
    let Some(row) = row else { return Ok(Limits::default()) };
    Ok(Limits { daily: cap_of(row)?, excluded_until: row.try_get(3)?, cool_off_until: row.try_get(4)? })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PlayLimits {
    daily_coin_cap: Option<i32>,
    self_excluded_until: Option<At>,
    cool_off_until: Option<At>,
    pending_cap: Option<i32>,
    pending_cap_at: Option<At>,
    staked_today: i64,
    surfaces_hidden: bool,
    spend_budget: SpendBudget,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SpendBudget {
    monthly_spend_cap: Option<i32>,
    pending_spend_cap: Option<i32>,
    pending_spend_cap_at: Option<At>,
    /// `Number(sum)`: past 2^53 it is the nearest number JavaScript has.
    spent_this_month: f64,
    month: String,
}

fn play_view(limits: &Limits, staked: i64, spend_budget: SpendBudget, now: At) -> PlayLimits {
    let daily = limits.daily.settled(now);
    PlayLimits {
        daily_coin_cap: daily.now,
        self_excluded_until: limits.excluded_until,
        cool_off_until: limits.cool_off_until,
        pending_cap: daily.pending,
        pending_cap_at: daily.pending_at,
        staked_today: staked,
        surfaces_hidden: limits.excluded_until.is_some_and(|until| until > now),
        spend_budget,
    }
}

/// Coins staked since midnight UTC.
async fn staked_today(ctx: &Ctx, me: &str, now: At) -> Result<i64, Fail> {
    let sql = r#"select coalesce(sum(amount), 0)::bigint from coin_transaction
        where "senderId" = $1 and type = 'WAGER' and "createdAt" >= $2"#;
    let midnight = At(now.0 - now.0.rem_euclid(js::DAY));
    let row = ctx.db.one("coinTransaction.stakedToday", sql, &[&me, &midnight]).await?;
    Ok(row.map_or(Ok(0), |row| row.try_get(0))?)
}

/// What the panel shows of the monthly budget, settling a matured change on the way (`getSpendBudget`).
async fn spend_budget(ctx: &Ctx, me: &str, now: At) -> Result<SpendBudget, Fail> {
    let row = ctx.db.one("userPlayLimits.budget", BUDGET, &[&me]).await?;
    let mut cap = row.as_ref().map(cap_of).transpose()?.unwrap_or_default();
    if cap.matured(now) {
        cap = cap.settled(now);
        let sql = r#"update user_play_limits set "monthlySpendCap" = $2, "pendingSpendCap" = null,
            "pendingSpendCapAt" = null, "updatedAt" = $3 where "userId" = $1 returning "userId""#;
        let row = ctx.db.one("userPlayLimits.settleBudget", sql, &[&me, &cap.now, &At::now()]).await?;
        row.ok_or_else(|| Fail::broke("the limits are gone"))?;
    }
    let (year, month, _) = now.date();
    let spent = if cap.now.is_none() {
        0.0
    } else {
        let sql = r#"select coalesce(sum(amount), 0)::bigint from coin_transaction
            where "senderId" = $1 and type in ('PURCHASE', 'TIP', 'GIFT', 'MEMBERSHIP', 'MARKET')
                and "createdAt" >= $2 and "createdAt" < $3"#;
        let day = |text: String| At::parse(&text).ok_or_else(|| Fail::broke("no such day"));
        let start = day(format!("{year:04}-{month:02}-01"))?;
        let end = day(match month {
            12 => format!("{:04}-01-01", year + 1),
            _ => format!("{year:04}-{:02}-01", month + 1),
        })?;
        let row = ctx.db.one("coinTransaction.spentThisMonth", sql, &[&me, &start, &end]).await?;
        row.map_or(Ok(0), |row| row.try_get::<_, i64>(0))? as f64
    };
    Ok(SpendBudget {
        monthly_spend_cap: cap.now,
        pending_spend_cap: cap.pending,
        pending_spend_cap_at: cap.pending_at,
        spent_this_month: spent,
        month: format!("{year:04}-{month:02}"),
    })
}

async fn play_limits(ctx: Ctx, (): ()) -> Result<Json<PlayLimits>, Fail> {
    let me = &ctx.me()?.id;
    let now = At::now();
    let mut limits = limits_of(ctx.db.one("userPlayLimits.own", LIMITS, &[me]).await?.as_ref())?;
    // The row is rewritten once a waiting change has come due.
    if limits.daily.matured(now) {
        limits.daily = limits.daily.settled(now);
        let sql = r#"update user_play_limits set "dailyCoinCap" = $2, "pendingCap" = null, "pendingCapAt" = null,
            "updatedAt" = $3 where "userId" = $1 returning "userId""#;
        let row = ctx.db.one("userPlayLimits.settle", sql, &[me, &limits.daily.now, &At::now()]).await?;
        row.ok_or_else(|| Fail::broke("the limits are gone"))?;
    }
    let staked = staked_today(&ctx, me, now).await?;
    Ok(Json(play_view(&limits, staked, spend_budget(&ctx, me, now).await?, now)))
}

/// `playLimitsChangeSchema`.
struct LimitChange {
    daily_cap: Option<Option<i32>>,
    spend_cap: Option<Option<i32>>,
    cancel_spend_cap: bool,
    exclude_days: Option<i64>,
    cool_off_days: Option<i64>,
}

impl Input for LimitChange {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let cap = |name: &str, range: std::ops::RangeInclusive<i64>| {
            fields.nullable(name, integer(range)).map(|cap| cap.map(|cap| cap.map(|cap| cap as i32)))
        };
        let change = LimitChange {
            daily_cap: cap("dailyCoinCap", 1..=10_000_000)?,
            spend_cap: cap("monthlySpendCap", 100..=10_000_000)?,
            cancel_spend_cap: fields
                .maybe("cancelPendingSpendCap", |value| value.as_bool().filter(|yes| *yes).ok_or(No))?
                .is_some(),
            exclude_days: fields.maybe("excludeForDays", integer(1..=365))?,
            cool_off_days: fields.maybe("coolOffForDays", integer(1..=30))?,
        };
        let nothing = change.daily_cap.is_none()
            && change.exclude_days.is_none()
            && change.cool_off_days.is_none()
            && change.spend_cap.is_none()
            && !change.cancel_spend_cap;
        if nothing || (change.spend_cap.is_some() && change.cancel_spend_cap) {
            return Err(Invalid::Body);
        }
        Ok(change)
    }
}

/// An exclusion and a cool-off are only ever made longer.
fn extended(current: Option<At>, days: Option<i64>, now: At) -> Option<At> {
    match days {
        Some(days) => {
            let until = now.plus(days * js::DAY);
            Some(current.filter(|current| *current > until).unwrap_or(until))
        }
        None => current,
    }
}

async fn write_budget(tx: &Tx, me: &str, change: &LimitChange, now: At) -> Result<(), Fail> {
    let key = format!("spend-budget-settings:{me}");
    tx.all("userPlayLimits.lock", "select pg_advisory_xact_lock(hashtext($1))", &[&key]).await?;
    let row = tx.one("userPlayLimits.budget", BUDGET, &[&me]).await?;
    let current = row.as_ref().map(cap_of).transpose()?.unwrap_or_default();
    let next = if change.cancel_spend_cap {
        Cap { pending: None, pending_at: None, ..current.settled(now) }
    } else {
        match change.spend_cap {
            Some(asked) => current.change(asked, now),
            None => current.settled(now),
        }
    };
    let sql = r#"insert into user_play_limits ("userId", "monthlySpendCap", "pendingSpendCap", "pendingSpendCapAt",
            "updatedAt") values ($1, $2, $3, $4, $5)
        on conflict ("userId") do update set "monthlySpendCap" = $2, "pendingSpendCap" = $3,
            "pendingSpendCapAt" = $4, "updatedAt" = $5"#;
    tx.all("userPlayLimits.setBudget", sql, &[&me, &next.now, &next.pending, &next.pending_at, &At::now()]).await?;
    Ok(())
}

async fn set_play_limits(ctx: Ctx, change: LimitChange) -> Result<Json<PlayLimits>, Fail> {
    let me = &ctx.me()?.id;
    let now = At::now();
    let tx = ctx.db.begin().await?;
    let current = limits_of(tx.one("userPlayLimits.own", LIMITS, &[me]).await?.as_ref())?;
    let next = Limits {
        daily: match change.daily_cap {
            Some(asked) => current.daily.change(asked, now),
            None => current.daily.settled(now),
        },
        excluded_until: extended(current.excluded_until, change.exclude_days, now),
        cool_off_until: extended(current.cool_off_until, change.cool_off_days, now),
    };
    let sql = r#"insert into user_play_limits ("userId", "dailyCoinCap", "selfExcludedUntil", "coolOffUntil",
            "pendingCap", "pendingCapAt", "updatedAt") values ($1, $2, $3, $4, $5, $6, $7)
        on conflict ("userId") do update set "dailyCoinCap" = $2, "selfExcludedUntil" = $3, "coolOffUntil" = $4,
            "pendingCap" = $5, "pendingCapAt" = $6, "updatedAt" = $7"#;
    let daily = next.daily;
    tx.all(
        "userPlayLimits.set",
        sql,
        &[me, &daily.now, &next.excluded_until, &next.cool_off_until, &daily.pending, &daily.pending_at, &At::now()],
    )
    .await?;
    if change.spend_cap.is_some() || change.cancel_spend_cap {
        write_budget(&tx, me, &change, now).await?;
    }
    tx.commit().await?;
    let staked = staked_today(&ctx, me, now).await?;
    Ok(Json(play_view(&next, staked, spend_budget(&ctx, me, now).await?, now)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_limit_tightens_at_once_and_loosens_a_day_later() {
        let at = At(1_000);
        let day = Some(At(1_000 + LOOSENING_DELAY));
        let is = |cap: Cap| (cap.now, cap.pending, cap.pending_at);
        let capped = Cap::default().change(Some(100), at);
        assert_eq!(is(capped), (Some(100), None, None));
        for looser in [Some(200), None] {
            assert_eq!(is(capped.change(looser, at)), (Some(100), looser, day));
        }
        // Tightening takes a waiting loosening with it, and one that came due is the cap.
        let waiting = capped.change(None, at);
        assert_eq!(is(waiting.change(Some(50), at)), (Some(50), None, None));
        assert_eq!(is(waiting.settled(At(1_000 + LOOSENING_DELAY))), (None, None, None));
        assert_eq!(extended(day, Some(1), At(0)), day);
        assert_eq!(extended(None, Some(1), at), Some(At(1_000 + js::DAY)));
    }
}
