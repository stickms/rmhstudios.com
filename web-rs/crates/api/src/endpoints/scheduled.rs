//! Drafts, scheduled posts and time capsules (`lib/scheduled`, `lib/posts-plus/capsules.server.ts`), all of them the
//! member's own. Writing one and publishing are Node's, which holds the composer's rules: so is a list that is asked for
//! while one is due, since Node publishes it first.

use std::collections::HashMap;

use http::{Method, header};
use serde::Serialize;
use tokio_postgres::Row;

use crate::db::Arg;
use crate::endpoint::{Ctx, Endpoint, endpoint};
use crate::fail::Fail;
use crate::js::{At, DAY, Json as Any};
use crate::limit::{Limit, READ};
use crate::reply::{Json, Reply};

const CHANGED: Limit = Limit::new("mutation:scheduled/:id", 30.0, 60_000).by_member();

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/scheduled", list),
        endpoint(Method::GET, "/api/scheduled/capsules", capsules).limit(READ),
        endpoint(Method::DELETE, "/api/scheduled/$id", discard).limit(CHANGED),
    ]
}

/// Leaves the request to Node when a post of theirs has come due.
async fn none_due(ctx: &Ctx, member: &str) -> Result<(), Fail> {
    let sql = r#"select 1 from scheduled_post where "userId" = $1 and "publishedId" is null and "scheduledAt" <= $2
        limit 1"#;
    match ctx.db.one("scheduledPost.due", sql, &[&member, &At::now()]).await? {
        Some(_) => Err(Fail::Node),
        None => Ok(()),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Draft {
    id: String,
    content: String,
    gif_url: Option<String>,
    gif_alt: Option<String>,
    content_warning: Option<String>,
    image_urls: Vec<String>,
    image_alts: Vec<String>,
    audience: String,
    unlock_price: Option<i32>,
    poll: Option<Any>,
    scheduled_at: Option<At>,
    created_at: At,
    blocked_reason: Option<String>,
}

#[derive(Serialize)]
struct Lists {
    drafts: Vec<Draft>,
    scheduled: Vec<Draft>,
}

async fn list(ctx: Ctx, (): ()) -> Result<Json<Lists>, Fail> {
    let me = &ctx.me()?.id;
    none_due(&ctx, me).await?;
    let sql = r#"select id, content, "gifUrl", "gifAlt", "contentWarning", coalesce("imageUrls", '{}'), "imageAlts",
            audience::text, "unlockPrice", poll, "scheduledAt", "createdAt", "updatedAt"
        from scheduled_post where "userId" = $1 and "publishedId" is null and not "isCapsule"
        order by "scheduledAt" asc, "updatedAt" desc"#;
    let rows = ctx.db.all("scheduledPost.pending", sql, &[me]).await?;
    let ids = rows.iter().map(|row| Ok(row.try_get(0)?)).collect::<Result<Vec<String>, Fail>>()?;
    // The newest notice of a refusal is the draft's reason, until the draft is changed.
    let mut notices: HashMap<String, (String, At)> = HashMap::new();
    if !ids.is_empty() {
        let sql = r#"select "entityId", preview, "createdAt" from notification
            where "userId" = $1 and type::text = 'SYSTEM'
                and "entityType" in ('scheduled-refused', 'scheduled-alt-required') and "entityId" = any($2)
            order by "createdAt" desc"#;
        let args: [&dyn Arg; 2] = [me, &ids];
        for row in &ctx.db.all("notification.scheduledRefusals", sql, &args).await? {
            let entity: String = row.try_get(0)?;
            let preview: Option<String> = row.try_get(1)?;
            if let Some(preview) = preview.filter(|preview| !preview.is_empty()) {
                notices.entry(entity).or_insert((preview, row.try_get(2)?));
            }
        }
    }
    let mut lists = Lists { drafts: Vec::new(), scheduled: Vec::new() };
    for row in &rows {
        let id: String = row.try_get(0)?;
        let changed: At = row.try_get(12)?;
        let draft = Draft {
            blocked_reason: notices.get(&id).filter(|(_, at)| *at > changed).map(|(preview, _)| preview.clone()),
            id,
            content: row.try_get(1)?,
            gif_url: row.try_get(2)?,
            gif_alt: row.try_get(3)?,
            content_warning: row.try_get(4)?,
            image_urls: row.try_get(5)?,
            image_alts: row.try_get(6)?,
            audience: row.try_get(7)?,
            unlock_price: row.try_get(8)?,
            poll: row.try_get(9)?,
            scheduled_at: row.try_get(10)?,
            created_at: row.try_get(11)?,
        };
        if draft.scheduled_at.is_none() { &mut lists.drafts } else { &mut lists.scheduled }.push(draft);
    }
    Ok(Json(lists))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Capsule {
    id: String,
    content: String,
    image_count: i32,
    has_gif: bool,
    has_poll: bool,
    audience: String,
    open_at: At,
    sealed_at: At,
    post_id: Option<String>,
    post_handle: String,
}

#[derive(Serialize)]
struct Capsules {
    sealed: Vec<Capsule>,
    opened: Vec<Capsule>,
}

const CAPSULE: &str = r#"select id, content, coalesce(cardinality("imageUrls"), 0), coalesce("gifUrl", '') <> '',
    coalesce(poll not in ('null', 'false', '0', '""'), false), audience::text, "scheduledAt", "createdAt", "publishedId"
    from scheduled_post where "userId" = $1 and "isCapsule""#;

fn capsule(row: &Row, handle: &str) -> Result<Capsule, Fail> {
    let sealed_at: At = row.try_get(7)?;
    Ok(Capsule {
        id: row.try_get(0)?,
        content: row.try_get(1)?,
        image_count: row.try_get(2)?,
        has_gif: row.try_get(3)?,
        has_poll: row.try_get(4)?,
        audience: row.try_get(5)?,
        open_at: row.try_get::<_, Option<At>>(6)?.unwrap_or(sealed_at),
        sealed_at,
        post_id: row.try_get(8)?,
        post_handle: handle.to_owned(),
    })
}

async fn capsules(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    none_due(&ctx, me).await?;
    let sealed = format!(r#"{CAPSULE} and "publishedId" is null order by "scheduledAt" asc, id limit 50"#);
    let opened = format!(
        r#"{CAPSULE} and "publishedId" is not null and "scheduledAt" > $2 order by "scheduledAt" desc, id limit 20"#
    );
    let since = At::now().plus(-60 * DAY);
    let sealed_args: [&dyn Arg; 1] = [me];
    let opened_args: [&dyn Arg; 2] = [me, &since];
    let handle_args: [&dyn Arg; 1] = [me];
    let (sealed, opened, member) = tokio::try_join!(
        ctx.db.all("scheduledPost.sealed", &sealed, &sealed_args),
        ctx.db.all("scheduledPost.opened", &opened, &opened_args),
        ctx.db.one("user.handle", r#"select handle from "user" where id = $1"#, &handle_args),
    )?;
    let handle = member.map(|row| row.try_get::<_, Option<String>>(0)).transpose()?.flatten();
    let handle = handle.as_deref().unwrap_or(me);
    let lists = Capsules {
        sealed: sealed.iter().map(|row| capsule(row, handle)).collect::<Result<_, _>>()?,
        opened: opened.iter().map(|row| capsule(row, handle)).collect::<Result<_, _>>()?,
    };
    Ok(Reply::json(&lists)?.header(header::CACHE_CONTROL, "private, no-store"))
}

#[derive(Serialize)]
struct Done {
    success: bool,
}

async fn discard(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = r#"delete from scheduled_post where id = $1 and "userId" = $2 returning id"#;
    if ctx.db.all("scheduledPost.delete", sql, &[&ctx.param("id"), &ctx.me()?.id]).await?.is_empty() {
        return Ok(Reply::error(404, "Not found"));
    }
    Reply::json(&Done { success: true })
}
