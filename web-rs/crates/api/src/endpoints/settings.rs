//! What a member has set for themselves: a switch or a few in one row (`lib/feed/api/settings.*.server.ts`),
//! and lists of what that takes in: posts without a description, conversations they do not hear of.

use http::{Method, header};
use serde::{Deserialize, Serialize};

use crate::cache::{Keep, display_key};
use crate::db::Sql;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::id::cuid;
use crate::js::{self, At, Cut};
use crate::limit::{READ, WRITE};
use crate::reply::{Json, Reply};
use crate::valid::{boolean, object};
use crate::{people, posts, visible};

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
