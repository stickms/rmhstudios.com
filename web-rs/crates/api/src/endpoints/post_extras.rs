//! What hangs on a post: its quotes, its code snippet, its vibe, its trade card and the descriptions of its pictures
//! (`lib/feed/quotes.server.ts`, `lib/code-embed/embed.server.ts`, `lib/rmhvibe/vibe-embed.server.ts`,
//! `lib/exchange/trade-share.server.ts`, `lib/feed/alt-text-edit.server.ts`).

use std::collections::HashMap;

use http::{Method, header};
use serde::Serialize;

use crate::cursor::Cursor;
use crate::db::Sql;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, Json as Any};
use crate::limit::{READ, WRITE};
use crate::posts::{self, Card};
use crate::reply::{Json, Reply};
use crate::valid::{No, array, object, text};
use crate::visible;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/rmharks/$id/quotes", quotes).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::GET, "/api/rmharks/$id/embed", embed).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::GET, "/api/rmharks/$id/vibe", vibe).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::GET, "/api/rmharks/$id/trade", trade).for_whom(Who::Anybody),
        endpoint(Method::PUT, "/api/rmharks/$id/alt-text", alt_text).limit(WRITE),
    ]
}

/// An answer that nobody may keep.
fn unkept<T: Serialize>(value: &T) -> Result<Reply, Fail> {
    Ok(Reply::json(value)?.header(header::CACHE_CONTROL, "private, no-store"))
}

fn not_found() -> Fail {
    Reply::error(404, "Not found").into()
}

/* ── Quotes ─────────────────────────────────────────────────────────────── */

const PAGE: usize = 20;
/// Quotes of a quote shown below it.
const NESTED: usize = 3;

struct Asked {
    cursor: Option<String>,
}

impl Input for Asked {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Asked { cursor: given.query.text("cursor", 0..=200)?.map(str::to_owned) })
    }
}

#[derive(Serialize)]
struct Branch {
    item: Card,
    quotes: Vec<Card>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Quotes {
    items: Vec<Branch>,
    next_cursor: Option<String>,
}

async fn quotes(ctx: Ctx, asked: Asked) -> Result<Reply, Fail> {
    let viewer = ctx.member().map(|user| user.id.as_str());
    let id = ctx.param("id").to_owned();
    // `canViewPost`, which asks of no block, as in Node.
    let mut sql = Sql::new(r#"select 1 from rmheet p where p.id = "#);
    let arg = sql.arg(id.clone());
    sql.push(&format!(r#"{arg} and p."deletedAt" is null"#));
    visible::audience(&mut sql, "p", viewer);
    visible::community(&mut sql, "p", viewer);
    if sql.one(&ctx.db, "rmheet.quotable").await?.is_none() {
        return Err(Reply::code(404, "POST_NOT_FOUND", "Post not found").into());
    }
    let cursor = Cursor::of(asked.cursor.as_deref())?;
    let hidden = visible::hidden(&ctx, viewer).await;
    let shown = |sql: &mut Sql| {
        sql.push(r#" and p."deletedAt" is null"#);
        visible::audience(sql, "p", viewer);
        visible::community(sql, "p", viewer);
        visible::not_by(sql, "p", hidden.clone());
    };
    let mut page = posts::rows(&ctx, "rmheet.quotes", viewer, async |sql| {
        let id = sql.arg(id.clone());
        sql.push(&format!(r#" and p."originalId" = {id}"#));
        shown(sql);
        if let Some(cursor) = &cursor {
            cursor.before(sql, "p");
        }
        sql.push(&format!(r#" order by p."createdAt" desc, p.id desc limit {}"#, PAGE + 1));
        Ok(())
    })
    .await?;
    let has_more = page.len() > PAGE;
    page.truncate(PAGE);
    let next_cursor = page.last().filter(|_| has_more).map(|last| Cursor::write(last.created_at, &last.id));
    let mut below = Vec::new();
    if !page.is_empty() {
        let ids: Vec<String> = page.iter().map(|post| post.id.clone()).collect();
        below = posts::rows(&ctx, "rmheet.quotesOfQuotes", viewer, async |sql| {
            let ids = sql.arg(ids);
            sql.push(&format!(r#" and p."originalId" = any({ids})"#));
            shown(sql);
            sql.push(&format!(r#" order by p."createdAt" desc, p.id desc limit {}"#, PAGE * NESTED));
            Ok(())
        })
        .await?;
    }
    let parents: Vec<Option<String>> = below.iter().map(|post| post.original_id.clone()).collect();
    let count = page.len();
    page.append(&mut below);
    let mut cards = posts::cards(&ctx, &page, viewer).await?;
    let nested = cards.split_off(count);
    let mut by_parent: HashMap<String, Vec<Card>> = HashMap::new();
    for (parent, mut card) in parents.into_iter().zip(nested) {
        let Some(parent) = parent else { continue };
        let list = by_parent.entry(parent).or_default();
        if list.len() < NESTED {
            card.original = None;
            list.push(card);
        }
    }
    let items = cards
        .into_iter()
        .map(|mut item| {
            item.original = None;
            let quotes = by_parent.remove(&item.id).unwrap_or_default();
            Branch { item, quotes }
        })
        .collect();
    unkept(&Quotes { items, next_cursor })
}

/* ── What runs on a post ────────────────────────────────────────────────── */

/// A paid post opens to its author and to who unlocked it.
fn unlocked(sql: &mut Sql, p: &str, viewer: Option<&str>) {
    let open = viewer.map(|viewer| {
        let viewer = sql.arg(viewer.to_owned());
        format!(
            r#" or {p}."userId" = {viewer}
            or exists (select 1 from post_unlock pu where pu."rmheetId" = {p}.id and pu."userId" = {viewer})"#
        )
    });
    sql.push(&format!(r#" and (coalesce({p}."unlockPrice", 0) <= 0{})"#, open.unwrap_or_default()));
}

#[derive(Serialize)]
struct Snippet {
    html: String,
    css: String,
    js: String,
}

async fn embed(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let viewer = ctx.member().map(|user| user.id.as_str());
    let mut sql = Sql::new(
        r#"select e.html, e.css, e.js from rmheet p join post_code_embed e on e."postId" = p.id where p.id = "#,
    );
    let id = sql.arg(ctx.param("id").to_owned());
    let now = sql.arg(At::now());
    sql.push(&format!(r#"{id} and (p."expiresAt" is null or p."expiresAt" > {now})"#));
    unlocked(&mut sql, "p", viewer);
    visible::posts(&ctx, &mut sql, "p", viewer, false).await?;
    let Some(row) = sql.one(&ctx.db, "postCodeEmbed.ofPost").await? else { return Err(not_found()) };
    unkept(&Snippet { html: row.try_get(0)?, css: row.try_get(1)?, js: row.try_get(2)? })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Vibe {
    slug: String,
    version_id: String,
    title: Option<String>,
    description: Option<String>,
    thumbnail_url: Option<String>,
    kind: &'static str,
}

async fn vibe(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let viewer = ctx.member().map(|user| user.id.as_str());
    let mut sql = Sql::new(
        r#"select g.slug, v."versionId", x.title, x.description, g."thumbnailUrl", g.kind::text from rmheet p
        join post_vibe_embed v on v."postId" = p.id join vibe_page g on g.id = v."pageId"
        join vibe_page_version x on x.id = v."versionId" and x."pageId" = g.id where p.id = "#,
    );
    let id = sql.arg(ctx.param("id").to_owned());
    sql.push(&format!(r#"{id} and p."deletedAt" is null"#));
    unlocked(&mut sql, "p", viewer);
    // `canViewPost`: neither blocks nor expiry are asked here, as in Node.
    visible::audience(&mut sql, "p", viewer);
    visible::community(&mut sql, "p", viewer);
    let Some(row) = sql.one(&ctx.db, "postVibeEmbed.ofPost").await? else { return Err(not_found()) };
    unkept(&Vibe {
        slug: row.try_get(0)?,
        version_id: row.try_get(1)?,
        title: row.try_get(2)?,
        description: row.try_get(3)?,
        thumbnail_url: row.try_get(4)?,
        kind: if row.try_get::<_, &str>(5)? == "widget" { "widget" } else { "page" },
    })
}

/* ── A trade card ───────────────────────────────────────────────────────── */

/// The names of the exchange's instruments (`features/rmexchange/engine/instruments.ts`).
const INSTRUMENTS: [(&str, &str); 23] = [
    ("PEAR", "Pear Computer"),
    ("MHRD", "Macrohard"),
    ("ABIT", "Alphabit"),
    ("AMZM", "Amazoom"),
    ("NVY", "Envydia"),
    ("BETA", "Beta Platforms"),
    ("GSAX", "Goldman Sax"),
    ("WCGO", "Wells Cargo"),
    ("MSBY", "Morgan Standby"),
    ("BOAM", "Bank of Amerigo"),
    ("PFZL", "Pfizzle"),
    ("MDRN", "Moderno"),
    ("JNJS", "Johnson & Johnston"),
    ("XMB", "ExxonMoBillion"),
    ("SHLF", "Shellfish Oil"),
    ("KOKA", "Koka-Kola"),
    ("WALL", "Wallmart"),
    ("MCDG", "McDougal's"),
    ("TSLO", "Teslo"),
    ("CHIL", "Netchill"),
    ("RMHC", "RMHCoin"),
    ("RMEME", "RMEMEcoin"),
    ("HODL", "RMHODL"),
];

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Trade {
    id: String,
    post_id: String,
    symbol: String,
    name: String,
    side: &'static str,
    status: &'static str,
    qty: Option<String>,
    entry_px: String,
    exit_px: String,
    entry_at: i64,
    exit_at: i64,
    pnl_bp: i32,
    pnl: Option<String>,
    season: String,
    chart: Chart,
    author: Author,
    created_at: At,
}

#[derive(Serialize)]
struct Chart {
    interval: String,
    points: Any,
}

#[derive(Serialize)]
struct Author {
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
}

/// Units of 10^-`decimals` as a decimal text (`unitsToDec`, and `centsToDec` with two).
fn decimal(units: i64, decimals: usize) -> String {
    if decimals == 0 {
        return units.to_string();
    }
    let sign = if units < 0 { "-" } else { "" };
    let digits = format!("{:0>width$}", units.unsigned_abs(), width = decimals + 1);
    let (whole, part) = digits.split_at(digits.len() - decimals);
    format!("{sign}{whole}.{part}")
}

/// The post's own rules decide: removed, expired, blocked, of another audience, private or unpaid has no card.
async fn trade(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let viewer = ctx.member().map(|user| user.id.as_str());
    let mut sql = Sql::new(
        r#"select s.id, s.post_id, s.symbol, s.status, s.qty, s.qty_decimals, s.entry_px, s.exit_px, s.entry_at,
            s.exit_at, s.pnl, s.pnl_bp, s.show_amount, s.season_id, s.chart_interval, s.chart, s.created_at,
            coalesce(up."displayName", u.name), u.handle, coalesce(up."customImage", u.image)
        from exchange_trade_share s join rmheet p on p.id = s.post_id join "user" u on u.id = p."userId"
            left join user_profile up on up."userId" = u.id where s.post_id = "#,
    );
    let id = sql.arg(ctx.param("id").to_owned());
    let now = sql.arg(At::now());
    sql.push(&format!(r#"{id} and (p."expiresAt" is null or p."expiresAt" > {now})"#));
    unlocked(&mut sql, "p", viewer);
    visible::posts(&ctx, &mut sql, "p", viewer, false).await?;
    let Some(row) = sql.one(&ctx.db, "exchangeTradeShare.ofPost").await? else { return Err(not_found()) };
    let symbol: String = row.try_get(2)?;
    let name = INSTRUMENTS.iter().find(|(known, _)| *known == symbol).map_or(symbol.as_str(), |(_, name)| name);
    let name = name.to_owned();
    let decimals = usize::try_from(row.try_get::<_, i32>(5)?).unwrap_or(0);
    let show: bool = row.try_get(12)?;
    let (entry_at, exit_at): (At, At) = (row.try_get(8)?, row.try_get(9)?);
    unkept(&Trade {
        id: row.try_get(0)?,
        post_id: row.try_get(1)?,
        name,
        side: "long",
        status: if row.try_get::<_, &str>(3)? == "open" { "open" } else { "closed" },
        // The quantity gives the amount away, so it hides with it.
        qty: show.then_some(decimal(row.try_get(4)?, decimals)),
        entry_px: decimal(row.try_get(6)?, 2),
        exit_px: decimal(row.try_get(7)?, 2),
        entry_at: entry_at.0,
        exit_at: exit_at.0,
        pnl_bp: row.try_get(11)?,
        pnl: show.then_some(decimal(row.try_get(10)?, 2)),
        season: row.try_get::<_, i64>(13)?.to_string(),
        chart: Chart { interval: row.try_get(14)?, points: row.try_get(15)? },
        author: Author { name: row.try_get(17)?, handle: row.try_get(18)?, image: row.try_get(19)? },
        created_at: row.try_get(16)?,
        symbol,
    })
}

/* ── Describing pictures after posting ──────────────────────────────────── */

/// Of a description and of a GIF's, and how many pictures a post may have.
const MOST_ALT: usize = 1000;
const MOST_IMAGES: usize = 4;

struct Alts {
    alts: Vec<String>,
    /// Not there leaves the GIF's description, `null` clears it.
    gif_alt: Option<Option<String>>,
}

impl Input for Alts {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let alts = fields.maybe("alts", array(0..=MOST_IMAGES, text(0..=MOST_ALT)))?;
        let gif_alt = fields.nullable("gifAlt", |value| Ok::<_, No>(text(0..=MOST_ALT)(value)?.to_owned()))?;
        Ok(Alts { alts: alts.unwrap_or_default().into_iter().map(str::to_owned).collect(), gif_alt })
    }
}

/// Control characters and line breaks, each run of them one space.
fn without_controls(raw: &str) -> String {
    let mut clean = String::new();
    let mut run = false;
    for c in raw.chars() {
        let control = c.is_control() || matches!(c, '\u{2028}' | '\u{2029}');
        match (control, run) {
            (false, _) => clean.push(c),
            (true, false) => clean.push(' '),
            (true, true) => {}
        }
        run = control;
    }
    clean
}

/// `sanitizeAlt`.
fn image_alt(raw: &str) -> String {
    js::trim(js::head(js::trim(&without_controls(raw)), MOST_ALT)).to_owned()
}

/// `normalizeGifAlt`: nothing for a blank one.
fn gif_description(raw: Option<&str>) -> Option<String> {
    let clean = without_controls(raw?);
    let one_line = clean.split(js::is_space).filter(|part| !part.is_empty()).collect::<Vec<_>>();
    Some(js::trim(js::head(&one_line.join(" "), MOST_ALT)).to_owned()).filter(|clean| !clean.is_empty())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Described {
    success: bool,
    image_alts: Vec<String>,
    /// Only there when the request named it.
    #[serde(skip_serializing_if = "Option::is_none")]
    gif_alt: Option<Option<String>>,
}

const ALT_REQUIRED: &str = "This community needs a description on every image. Add one to each image and try again.";

fn refused(status: u16, error: &str) -> Fail {
    Reply::error(status, error).into()
}

async fn alt_text(ctx: Ctx, asked: Alts) -> Result<Json<Described>, Fail> {
    let me = &ctx.me()?.id;
    let id = ctx.param("id");
    let sql = r#"select p."userId", p."deletedAt", p."expiresAt", coalesce(p."imageUrls", '{}'),
            coalesce(p."imageAlts", '{}'), p."gifUrl", coalesce(c."requireImageAlt", false)
        from rmheet p left join community c on c.id = p."communityId" where p.id = $1"#;
    let Some(row) = ctx.db.one("rmheet.alts", sql, &[&id]).await? else { return Err(not_found()) };
    let (author, deleted, expires): (String, Option<At>, Option<At>) =
        (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?);
    if deleted.is_some() || expires.is_some_and(|expires| expires <= At::now()) {
        return Err(not_found());
    }
    if author != *me {
        return Err(refused(403, "Forbidden"));
    }
    let (images, stored): (Vec<String>, Vec<String>) = (row.try_get(3)?, row.try_get(4)?);
    let gif: Option<String> = row.try_get(5)?;
    let required: bool = row.try_get(6)?;
    let (has_images, has_gif) = (!images.is_empty(), gif.as_ref().is_some_and(|url| !url.is_empty()));
    let gif_given = asked.gif_alt.is_some();
    if !has_images && !has_gif {
        return Err(refused(400, "This post has no images"));
    }
    if gif_given && !has_gif {
        return Err(refused(400, "This post has no GIF"));
    }
    // Images need exactly one description each; a post with only a GIF sends none.
    let fits = if has_images {
        asked.alts.len() == images.len() || (has_gif && gif_given && asked.alts.is_empty())
    } else {
        asked.alts.is_empty()
    };
    let writes_images = has_images && !asked.alts.is_empty();
    if !fits || (!writes_images && !gif_given) {
        return Err(refused(400, "Provide exactly one description per image"));
    }
    let image_alts: Vec<String> = if writes_images {
        asked.alts.iter().map(|alt| image_alt(alt)).collect()
    } else {
        (0..images.len()).map(|at| stored.get(at).cloned().unwrap_or_default()).collect()
    };
    // Where descriptions are required, one is never taken away.
    let is_blank = |alt: Option<&String>| alt.is_none_or(|alt| js::trim(alt).is_empty());
    let clears = stored.iter().enumerate().any(|(at, alt)| !is_blank(Some(alt)) && is_blank(image_alts.get(at)));
    if writes_images && required && clears {
        return Err(refused(400, ALT_REQUIRED));
    }
    let gif_alt = asked.gif_alt.map(|given| gif_description(given.as_deref()).filter(|_| has_gif));
    if required && has_gif && gif_alt.as_ref().is_some_and(Option::is_none) {
        return Err(refused(400, ALT_REQUIRED));
    }
    // A delete, or another picture, that came between the read and this write is not undone by it.
    let mut update = Sql::new(r#"update rmheet set "updatedAt" = "#);
    let now = update.arg(At::now());
    update.push(&now);
    if writes_images {
        let alts = update.arg(image_alts.clone());
        update.push(&format!(r#", "imageAlts" = {alts}"#));
    }
    if let Some(gif_alt) = &gif_alt {
        let gif_alt = update.arg(gif_alt.clone());
        update.push(&format!(r#", "gifAlt" = {gif_alt}"#));
    }
    let (post, owner) = (update.arg(id.to_owned()), update.arg(me.clone()));
    let (images, gif) = (update.arg(images), update.arg(gif));
    update.push(&format!(
        r#" where id = {post} and "userId" = {owner} and "deletedAt" is null
            and coalesce("imageUrls", '{{}}') = {images} and "gifUrl" is not distinct from {gif} returning id"#
    ));
    if update.all(&ctx.db, "rmheet.describe").await?.is_empty() {
        return Err(not_found());
    }
    Ok(Json(Described { success: true, image_alts, gif_alt }))
}
