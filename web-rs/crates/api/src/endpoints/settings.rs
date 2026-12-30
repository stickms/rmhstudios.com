//! What a member has set for themselves: a switch or a few in one row (`lib/feed/api/settings.*.server.ts`).

use http::{Method, header};
use serde::Serialize;

use crate::cache::display_key;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::id::cuid;
use crate::js::At;
use crate::limit::{READ, WRITE};
use crate::reply::{Json, Reply};
use crate::valid::{boolean, object};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/settings/content-warnings", content_warnings).limit(READ),
        endpoint(Method::POST, "/api/settings/content-warnings", set_content_warnings).limit(WRITE),
        endpoint(Method::GET, "/api/settings/quiet-counts", quiet_counts).limit(READ),
        endpoint(Method::PUT, "/api/settings/quiet-counts", set_quiet_counts).limit(WRITE),
        endpoint(Method::GET, "/api/settings/alt-text", alt_text).limit(READ),
        endpoint(Method::POST, "/api/settings/alt-text", set_alt_text).limit(WRITE),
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
