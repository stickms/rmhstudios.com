//! The developer API's writes to a key owner's own things that tell nobody: highlights, shelves, saved homes, the watch
//! later list, what was read of the notifications, a list's members and the job applications
//! (`lib/api/v1/{reading,homes,rmhtube,notifications,feeds,ladder}.server.ts` and the site functions they call).
//! Every statement names the owner of the key, or follows one that did.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use http::{Method, header};
use serde::Serialize;
use tokio_postgres::Row;

use super::v1_body::{self as body, Fields, Said, invalid, said};
use crate::db::{Arg, Tx};
use crate::developer::{Dev, scope, v1};
use crate::developer_input::{is_day, no_option};
use crate::endpoint::{Endpoint, decode};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At, Json};
use crate::limit::Limit;
use crate::reply::Reply;
use crate::visible;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        v1(Method::PATCH, "/api/v1/me/highlights/$id", scope("write:reading").idempotent(), edit_highlight),
        v1(Method::DELETE, "/api/v1/me/highlights/$id", scope("write:reading").idempotent(), delete_highlight),
        v1(Method::DELETE, "/api/v1/me/shelves/$slug", scope("write:reading").idempotent(), unshelve),
        v1(Method::PUT, "/api/v1/me/homes/saved/$listingId", scope("write:homes").idempotent(), save_home),
        v1(Method::DELETE, "/api/v1/me/homes/saved/$listingId", scope("write:homes").idempotent(), unsave_home),
        v1(Method::POST, "/api/v1/me/rmhtube/watch-later", scope("write:rmhtube").idempotent(), watch_later),
        v1(Method::POST, "/api/v1/me/notifications/read", scope("write:notifications").idempotent(), mark_read),
        v1(Method::PUT, "/api/v1/me/feeds/$id/members", scope("write:feeds").idempotent(), members),
        v1(Method::PATCH, "/api/v1/me/ladder/applications/$id", scope("write:ladder").idempotent(), edit_application),
        v1(Method::POST, "/api/v1/me/ladder/own-jobs", scope("write:ladder").idempotent(), own_job),
    ]
}

/// The member's own `write` budget, counted in the process as Node counts it.
pub(super) fn too_many(dev: &Dev, name: &'static str) -> bool {
    dev.limiter.check_here(&Limit::new(name, 30.0, 60_000), &dev.user_id).is_some()
}

pub(super) fn slow_down(dev: &Dev) -> Result<Reply, Fail> {
    Ok(dev.error_as("rate_limited", "Too many writes. Slow down.", 429))
}

fn not_found(dev: &Dev, what: &str) -> Result<Reply, Fail> {
    Ok(dev.error_as("not_found", what, 404))
}

/// `NO_STORE`.
fn kept_by_nobody(reply: Reply) -> Reply {
    reply.header(header::CACHE_CONTROL, "private, no-store")
}

const TOMBSTONE: &str = r#"insert into sync_tombstone ("userId", kind, "entityId", "deletedAt")
    values ($1, $2, $3, $4) returning 1"#;

// ─── Highlights and shelves ──────────────────────────────────────────────

#[derive(Serialize)]
struct Document {
    title: String,
    url: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Highlight {
    id: String,
    kind: String,
    key: String,
    document: Option<Document>,
    quote: String,
    note: Option<String>,
    is_public: bool,
    created_at: At,
    updated_at: At,
}

struct Mine {
    kind: String,
    key: String,
    public: bool,
}

async fn own_highlight(dev: &Dev, id: &str) -> Result<Option<Mine>, Fail> {
    let sql = r#"select "docKind"::text, "docKey", "isPublic" from reading_highlight where id = $1 and "userId" = $2"#;
    let Some(row) = dev.db.one("v1.highlight.own", sql, &[&id, &dev.user_id]).await? else { return Ok(None) };
    Ok(Some(Mine { kind: row.try_get(0)?, key: row.try_get(1)?, public: row.try_get(2)? }))
}

/// `removePassages`: what the highlight counted for, unless another of the member's counts there too.
async fn remove_passages(tx: &Tx, highlight: &str, me: &str) -> Result<(), Fail> {
    let sql = r#"delete from reading_highlight_passage where "highlightId" = $1 returning "statId""#;
    for row in &tx.all("v1.highlight.passages.remove", sql, &[&highlight]).await? {
        let stat: String = row.try_get(0)?;
        let sql = r#"select 1 from reading_highlight_passage where "statId" = $1 and "userId" = $2 limit 1"#;
        if tx.all("v1.highlight.passages.counted", sql, &[&stat, &me]).await?.is_empty() {
            let sql = r#"update reading_passage_stat set readers = readers - 1, "updatedAt" = $2
                where id = $1 and readers > 0"#;
            tx.all("v1.highlight.passages.take", sql, &[&stat, &At::now()]).await?;
        }
    }
    Ok(())
}

async fn forget_document(dev: &Dev, of: &Mine) {
    dev.cache.drop_key(&format!("reading:popular:{}:{}", of.kind, of.key)).await;
    dev.cache.drop_key(&format!("reading:pubnotes:{}:{}", of.kind, of.key)).await;
}

/// `liveDocumentTitles` of one document.
async fn document(dev: &Dev, kind: &str, key: &str) -> Result<Option<Document>, Fail> {
    let now = At::now();
    let args: [&dyn Arg; 2] = [&key, &now];
    let (sql, args, path) = match kind {
        "blog" => (
            r#"select title from blog_post where slug = $1 and status = 'published' and "newsroomOnly" = false
                and "publishedAt" <= $2"#,
            &args[..],
            "/blog/",
        ),
        "news" => {
            (r#"select title from news_article where slug = $1 and status::text = 'PUBLISHED'"#, &args[..1], "/news/")
        }
        _ => (r#"select title from library_document where slug = $1 and not hidden"#, &args[..1], "/library/"),
    };
    let Some(row) = dev.db.one("v1.highlight.document", sql, args).await? else { return Ok(None) };
    Ok(Some(Document { title: row.try_get(0)?, url: format!("https://rmhstudios.com{path}{key}") }))
}

struct Edit {
    note: Option<Option<String>>,
    public: Option<bool>,
}

fn highlight_edit(value: &Json) -> Result<Edit, Said> {
    let fields = body::object(value)?;
    let note = match fields.get("note") {
        None => None,
        Some(Json::Null) => Some(None),
        value => Some(Some(body::at_most(body::string(value)?, 2000)?.to_owned())),
    };
    let public = fields.get("isPublic").map(|value| body::boolean(Some(value))).transpose()?;
    fields.only(&["note", "isPublic"])?;
    if note.is_none() && public.is_none() {
        return Err("Send note, isPublic or both.".to_owned());
    }
    Ok(Edit { note, public })
}

async fn edit_highlight(dev: Dev) -> Result<Reply, Fail> {
    let id = said!(dev, body::path(&dev, "id", 64)).to_owned();
    let edit = said!(dev, highlight_edit(&dev.read_json()));
    if too_many(&dev, "v1-reading-write") {
        return slow_down(&dev);
    }
    let Some(mine) = own_highlight(&dev, &id).await? else { return not_found(&dev, "Highlight not found.") };
    let sets_note = edit.note.is_some();
    let note = edit.note.flatten().filter(|note| !note.is_empty());
    let tx = dev.db.begin().await?;
    let sql = r#"update reading_highlight set note = case when $3 then $4 else note end,
            "isPublic" = coalesce($5, "isPublic"), "updatedAt" = $6
        where id = $1 and "userId" = $2
        returning id, "docKind"::text, "docKey", exact, note, "isPublic", "createdAt", "updatedAt""#;
    let now = At::now();
    let args: [&dyn Arg; 6] = [&id, &dev.user_id, &sets_note, &note, &edit.public, &now];
    let Some(row) = tx.one("v1.highlight.update", sql, &args).await? else {
        return Err(Fail::broke("the highlight went away"));
    };
    // A highlight made public through the API brings no passages with it; one made private loses those it had.
    if edit.public == Some(false) && mine.public {
        remove_passages(&tx, &id, &dev.user_id).await?;
    }
    tx.commit().await?;
    forget_document(&dev, &mine).await;
    let (kind, key): (String, String) = (row.try_get(1)?, row.try_get(2)?);
    let document = document(&dev, &kind, &key).await?;
    dev.json(&Highlight {
        id: row.try_get(0)?,
        kind,
        key,
        document,
        quote: row.try_get(3)?,
        note: row.try_get(4)?,
        is_public: row.try_get(5)?,
        created_at: row.try_get(6)?,
        updated_at: row.try_get(7)?,
    })
}

async fn delete_highlight(dev: Dev) -> Result<Reply, Fail> {
    let id = said!(dev, body::path(&dev, "id", 64)).to_owned();
    if too_many(&dev, "v1-reading-write") {
        return slow_down(&dev);
    }
    let Some(mine) = own_highlight(&dev, &id).await? else { return not_found(&dev, "Highlight not found.") };
    let tx = dev.db.begin().await?;
    if mine.public {
        remove_passages(&tx, &id, &dev.user_id).await?;
    }
    let sql = r#"delete from reading_highlight where id = $1 and "userId" = $2 returning 1"#;
    // A second delete at the same moment finds nothing and writes no tombstone.
    let gone = !tx.all("v1.highlight.delete", sql, &[&id, &dev.user_id]).await?.is_empty();
    if gone {
        tx.all("v1.highlight.tombstone", TOMBSTONE, &[&dev.user_id, &"highlight", &id, &At::now()]).await?;
    }
    tx.commit().await?;
    if !gone {
        return not_found(&dev, "Highlight not found.");
    }
    forget_document(&dev, &mine).await;
    Ok(dev.no_content())
}

async fn unshelve(dev: Dev) -> Result<Reply, Fail> {
    let slug = said!(dev, body::path(&dev, "slug", 200)).to_owned();
    if slug.chars().any(|c| js::is_space(c) || c == '/') {
        return invalid(&dev, "Not a library slug.");
    }
    if too_many(&dev, "v1-reading-write") {
        return slow_down(&dev);
    }
    let sql = r#"delete from reading_shelf_entry where "userId" = $1 and "docSlug" = $2 returning 1"#;
    if dev.db.all("v1.shelf.delete", sql, &[&dev.user_id, &slug]).await?.is_empty() {
        return not_found(&dev, "Shelf entry not found.");
    }
    dev.db.all("v1.shelf.tombstone", TOMBSTONE, &[&dev.user_id, &"shelf_entry", &slug, &At::now()]).await?;
    Ok(dev.no_content())
}

// ─── Saved homes ─────────────────────────────────────────────────────────

struct Home {
    note: Option<Option<String>>,
    alerts: Option<bool>,
}

fn home_body(value: &Json) -> Result<Home, Said> {
    let fields = body::object(value)?;
    let note = match fields.get("note") {
        None => None,
        Some(Json::Null) => Some(None),
        value => {
            let note = js::trim(body::string(value)?);
            if js::points(note) > 1000 {
                return Err("A note is at most 1000 characters.".to_owned());
            }
            Some(Some(note.to_owned()).filter(|note| !note.is_empty()))
        }
    };
    let alerts = fields.get("priceAlerts").map(|value| body::boolean(Some(value))).transpose()?;
    fields.only(&["note", "priceAlerts"])?;
    Ok(Home { note, alerts })
}

/// `normalizeNote`: without control characters but the newline.
fn tidy_note(raw: &str) -> Option<String> {
    let lines = raw.replace("\r\n", "\n").replace('\r', "\n");
    let cleaned: String = lines.chars().filter(|c| *c == '\n' || (*c >= ' ' && *c != '\u{7f}')).collect();
    Some(js::trim(&cleaned).to_owned()).filter(|note| !note.is_empty())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SavedHome {
    listing_id: String,
    saved_at: At,
    note: Option<String>,
    price_alerts: bool,
    listing: Listing,
    price_changes: Vec<PriceChange>,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Listing {
    title: Option<String>,
    listing_type: Option<String>,
    property_type: Option<String>,
    price_cents: Option<i32>,
    beds: Option<i32>,
    baths: Option<f64>,
    sqft: Option<i32>,
    city: Option<String>,
    state: Option<String>,
    status: Option<String>,
    url: String,
    available: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PriceChange {
    old_cents: i32,
    new_cents: i32,
    changed_at: At,
}

/// `getSavedForKey`.
async fn saved_home(dev: &Dev, listing: &str, blocked: &[String]) -> Result<Option<SavedHome>, Fail> {
    let sql = r#"select f."listingId", f."createdAt", f.note, f."priceAlerts", l.title, l."listingType"::text,
            l."propertyType"::text, l."priceCents", l.beds, l.baths::float8, l.sqft, l.city, l.state,
            l.status::text, l."authorId", l."moderatedAt"
        from home_favorite f join home_listing l on l.id = f."listingId"
        where f."userId" = $1 and f."listingId" = $2"#;
    let Some(row) = dev.db.one("v1.homes.saved", sql, &[&dev.user_id, &listing]).await? else { return Ok(None) };
    let author: Option<String> = row.try_get(14)?;
    let available =
        row.try_get::<_, Option<At>>(15)?.is_none() && !author.is_some_and(|author| blocked.contains(&author));
    let url = format!("https://rmhstudios.com/homes/listing/{listing}");
    let shown = if available {
        Listing {
            title: row.try_get(4)?,
            listing_type: row.try_get(5)?,
            property_type: row.try_get(6)?,
            price_cents: row.try_get(7)?,
            beds: row.try_get(8)?,
            baths: row.try_get(9)?,
            sqft: row.try_get(10)?,
            city: row.try_get(11)?,
            state: row.try_get(12)?,
            status: row.try_get(13)?,
            url,
            available,
        }
    } else {
        Listing { url, ..Listing::default() }
    };
    let mut price_changes = Vec::new();
    if available {
        let sql = r#"select "oldCents", "newCents", "changedAt" from home_listing_price_change
            where "listingId" = $1 order by "changedAt" desc limit 10"#;
        for row in dev.db.all("v1.homes.changes", sql, &[&listing]).await? {
            price_changes.push(PriceChange {
                old_cents: row.try_get(0)?,
                new_cents: row.try_get(1)?,
                changed_at: row.try_get(2)?,
            });
        }
    }
    Ok(Some(SavedHome {
        listing_id: row.try_get(0)?,
        saved_at: row.try_get(1)?,
        note: row.try_get(2)?,
        price_alerts: row.try_get(3)?,
        listing: shown,
        price_changes,
    }))
}

#[derive(Serialize)]
struct One<T> {
    data: T,
}

async fn save_home(dev: Dev) -> Result<Reply, Fail> {
    let listing = said!(dev, body::path(&dev, "listingId", 64), kept_by_nobody).to_owned();
    // `readOptionalBody`: no body at all saves the home and nothing more.
    let text = decode(&dev.body);
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    let value = if js::trim(text).is_empty() {
        Json::Object(Vec::new())
    } else {
        Json::parse(text.as_bytes()).unwrap_or(Json::Null)
    };
    let home = said!(dev, home_body(&value), kept_by_nobody);
    if too_many(&dev, "v1-homes-write") {
        return Ok(kept_by_nobody(slow_down(&dev)?));
    }
    let missing = |dev: &Dev| Ok(kept_by_nobody(not_found(dev, "Listing not found.")?));
    let blocked = visible::blocked(&dev, Some(&dev.user_id)).await?;
    let sql = r#"select 1 from home_listing where id = $1 and "moderatedAt" is null
        and ("authorId" is null or "authorId" <> all($2))"#;
    if dev.db.one("v1.homes.visible", sql, &[&listing, &blocked]).await?.is_none() {
        return missing(&dev);
    }
    let sql = r#"insert into home_favorite (id, "userId", "listingId") values ($1, $2, $3)
        on conflict ("userId", "listingId") do nothing"#;
    dev.db.all("v1.homes.save", sql, &[&id::cuid(), &dev.user_id, &listing]).await?;
    if let Some(note) = &home.note {
        let note = note.as_deref().and_then(tidy_note);
        let sql = r#"update home_favorite set note = $3 where "userId" = $1 and "listingId" = $2"#;
        dev.db.all("v1.homes.note", sql, &[&dev.user_id, &listing, &note]).await?;
    }
    if let Some(alerts) = home.alerts {
        let sql = r#"update home_favorite set "priceAlerts" = $3 where "userId" = $1 and "listingId" = $2"#;
        dev.db.all("v1.homes.alerts", sql, &[&dev.user_id, &listing, &alerts]).await?;
    }
    match saved_home(&dev, &listing, &blocked).await? {
        Some(data) => Ok(kept_by_nobody(dev.json(&One { data })?)),
        None => missing(&dev),
    }
}

async fn unsave_home(dev: Dev) -> Result<Reply, Fail> {
    let listing = said!(dev, body::path(&dev, "listingId", 64), kept_by_nobody).to_owned();
    if too_many(&dev, "v1-homes-write") {
        return Ok(kept_by_nobody(slow_down(&dev)?));
    }
    let sql = r#"delete from home_favorite where "userId" = $1 and "listingId" = $2"#;
    dev.db.all("v1.homes.unsave", sql, &[&dev.user_id, &listing]).await?;
    Ok(kept_by_nobody(dev.no_content()))
}

// ─── Watch later ─────────────────────────────────────────────────────────

/// `z.string().url().max(2048).transform(mediaKey)` and the title.
fn video(value: &Json) -> Result<(String, Option<String>), Said> {
    let fields = body::object(value)?;
    let given = body::string(fields.get("url"))?;
    let trimmed = js::trim(given);
    if url::Url::parse(trimmed).is_err() {
        return Err("Invalid URL".to_owned());
    }
    let plain: String = trimmed.chars().filter(|c| !matches!(c, '\t' | '\n' | '\r')).collect();
    body::at_most(&plain, 2048)?;
    let key = js::trim(&plain).split('#').next().unwrap_or_default();
    let key = js::head(key, 1024).to_owned();
    let title = match fields.get("title") {
        None => None,
        value => Some(body::at_most(js::trim(body::string(value)?), 256)?.to_owned()),
    };
    Ok((key, title))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Saved {
    id: String,
    url: String,
    title: String,
    created_at: At,
}

impl Saved {
    fn read(row: &Row) -> Result<Saved, Fail> {
        Ok(Saved { id: row.try_get(0)?, url: row.try_get(1)?, title: row.try_get(2)?, created_at: row.try_get(3)? })
    }
}

async fn watch_later(dev: Dev) -> Result<Reply, Fail> {
    let (url, title) = said!(dev, video(&dev.read_json()));
    let find = r#"select id, url, title, "createdAt" from rmhtube_watch_later where "userId" = $1 and url = $2"#;
    if let Some(row) = dev.db.one("v1.watchLater.find", find, &[&dev.user_id, &url]).await? {
        return dev.json(&Saved::read(&row)?);
    }
    let title = match title.filter(|title| !title.is_empty()) {
        Some(title) => title,
        None => {
            let parsed = url::Url::parse(&url).map_err(|_| Fail::broke("Invalid URL"))?;
            parsed.host_str().unwrap_or_default().to_owned()
        }
    };
    let sql = r#"insert into rmhtube_watch_later (id, "userId", url, title, "createdAt") values ($1, $2, $3, $4, $5)
        on conflict ("userId", url) do update set url = excluded.url
        returning id, url, title, "createdAt""#;
    let args: [&dyn Arg; 5] = [&id::cuid(), &dev.user_id, &url, &title, &At::now()];
    let Some(row) = dev.db.one("v1.watchLater.add", sql, &args).await? else {
        return Err(Fail::broke("nothing was saved"));
    };
    let saved = Saved::read(&row)?;
    // The list holds 200; the oldest go.
    let sql = r#"delete from rmhtube_watch_later where id in (
        select id from rmhtube_watch_later where "userId" = $1 order by "createdAt" desc offset 200)"#;
    dev.db.all("v1.watchLater.trim", sql, &[&dev.user_id]).await?;
    dev.json_as(201, &saved)
}

// ─── Notifications ───────────────────────────────────────────────────────

enum Read {
    Ids(Vec<String>),
    Before(At),
}

/// The branch of `markReadBody` that takes `{ ids }`: its first issue, and whether it gave up on the value.
fn by_ids(fields: Fields<'_>) -> (Result<Vec<String>, Said>, bool) {
    let items = match body::array(fields.get("ids")) {
        Ok(items) => items,
        Err(why) => return (Err(why), true),
    };
    // Zod refuses a list that is too long before it reads any of it, and that ends the branch.
    if items.len() > 100 {
        return (Err("Too big: expected array to have <=100 items".to_owned()), true);
    }
    let (mut first, mut gave_up, mut ids) = (None, false, Vec::new());
    for item in items {
        match body::string(Some(item)) {
            Err(why) => {
                gave_up = true;
                first.get_or_insert(why);
            }
            Ok(text) => match body::at_least(text, 1).and_then(|text| body::at_most(text, 64)) {
                Ok(text) => ids.push(text.to_owned()),
                Err(why) => {
                    first.get_or_insert(why);
                }
            },
        }
    }
    let none = items.is_empty().then(|| "Too small: expected array to have >=1 items".to_owned());
    let first = first.or(none).or_else(|| fields.only(&["ids"]).err());
    (first.map_or(Ok(ids), Err), gave_up)
}

/// And the one that takes `{ before }`.
fn by_time(fields: Fields<'_>) -> (Result<At, Said>, bool) {
    let text = match body::string(fields.get("before")) {
        Ok(text) => text,
        Err(why) => return (Err(why), true),
    };
    let at = At::parse(text);
    let first = body::at_most(text, 40)
        .err()
        .or_else(|| at.is_none().then(|| "Not a valid time.".to_owned()))
        .or_else(|| fields.only(&["before"]).err());
    match (first, at) {
        (None, Some(at)) => (Ok(at), false),
        (first, _) => (Err(first.unwrap_or_default()), false),
    }
}

/// `z.union`: the branch that passes, else the only one that did not give up, else "Invalid input".
fn read_body(value: &Json) -> Result<Read, Said> {
    let Ok(fields) = body::object(value) else { return Err("Invalid input".to_owned()) };
    match (by_ids(fields), by_time(fields)) {
        ((Ok(ids), _), _) => Ok(Read::Ids(ids)),
        (_, (Ok(at), _)) => Ok(Read::Before(at)),
        ((Err(why), false), (_, true)) | ((_, true), (Err(why), false)) => Err(why),
        _ => Err("Invalid input".to_owned()),
    }
}

/// `adjustNotifUnread`: only a count that is kept is moved, and never below nothing.
async fn count_read(dev: &Dev, read: i64) -> Result<(), Fail> {
    let Some(redis) = &dev.redis else { return Ok(()) };
    if read == 0 {
        return Ok(());
    }
    let key = format!("notif:unread:{}", dev.user_id);
    let kept = redis.get(&key).await.and_then(|raw| Json::parse(&raw));
    if !matches!(kept, Some(Json::Number(_))) {
        return Ok(());
    }
    let ttl = Duration::from_secs(60);
    if let Some(next) = redis.add(&key, -read, ttl).await
        && next < 0
    {
        redis.add(&key, -next, ttl).await;
    }
    Ok(())
}

#[derive(Serialize)]
struct Updated {
    updated: usize,
}

async fn mark_read(dev: Dev) -> Result<Reply, Fail> {
    let asked = said!(dev, read_body(&dev.read_json()), kept_by_nobody);
    let changed = match asked {
        Read::Ids(mut ids) => {
            let mut seen = HashSet::new();
            ids.retain(|id| seen.insert(id.clone()));
            let sql = r#"update notification set read = true
                where "userId" = $1 and id = any($2) and not read returning 1"#;
            dev.db.all("v1.notifications.read", sql, &[&dev.user_id, &ids]).await?.len()
        }
        Read::Before(at) => {
            let sql = r#"update notification set read = true
                where "userId" = $1 and not read and "createdAt" <= $2 returning 1"#;
            dev.db.all("v1.notifications.readBefore", sql, &[&dev.user_id, &at]).await?.len()
        }
    };
    count_read(&dev, changed as i64).await?;
    Ok(kept_by_nobody(dev.json(&Updated { updated: changed })?))
}

// ─── A list's members ────────────────────────────────────────────────────

fn handles(value: &Json) -> Result<Vec<String>, Said> {
    let fields = body::object(value)?;
    let items = body::array(fields.get("handles"))?;
    // The length first, as Zod does.
    if items.len() > 500 {
        return Err("A list holds at most 500 members.".to_owned());
    }
    let handles = items
        .iter()
        .map(|item| {
            let handle = js::trim(body::string(Some(item))?);
            if handle.is_empty() {
                return Err("A handle cannot be empty.".to_owned());
            }
            body::at_most(handle, 50).map(str::to_owned)
        })
        .collect::<Result<Vec<_>, Said>>()?;
    fields.only(&["handles"])?;
    Ok(handles)
}

#[derive(Serialize)]
struct Skipped {
    handle: String,
    reason: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Members {
    id: String,
    member_count: usize,
    members: Vec<String>,
    skipped: Vec<Skipped>,
}

async fn members(dev: Dev) -> Result<Reply, Fail> {
    let list = said!(dev, body::path(&dev, "id", 64)).to_owned();
    let asked = said!(dev, handles(&dev.read_json()));
    let sql = r#"select 1 from custom_feed where id = $1 and "ownerId" = $2 and kind::text = 'list'"#;
    if dev.db.one("v1.list.own", sql, &[&list, &dev.user_id]).await?.is_none() {
        return not_found(&dev, "List not found.");
    }
    let mut seen = HashSet::new();
    let mut handles = Vec::new();
    for raw in &asked {
        let handle = js::trim(raw);
        let handle = handle.strip_prefix('@').unwrap_or(handle);
        if !handle.is_empty() && seen.insert(handle.to_lowercase()) {
            handles.push(handle.to_owned());
        }
    }
    let lowered: Vec<String> = handles.iter().map(|handle| handle.to_lowercase()).collect();
    let sql = r#"select id, handle, "banReason", "bannedUntil", "deletionScheduledAt" from "user"
        where lower(handle) = any($1)"#;
    let rows = dev.db.all("v1.list.users", sql, &[&lowered]).await?;
    let blocked = visible::blocked(&dev, Some(&dev.user_id)).await?;
    let now = At::now();
    // By handle: the id, how it is written, and whether the account is hidden.
    let mut users = HashMap::new();
    for row in &rows {
        let (id, handle): (String, String) = (row.try_get(0)?, row.try_get(1)?);
        let hidden = row.try_get::<_, Option<&str>>(2)? == Some("account_deleted")
            || id == "deleted-user"
            || row.try_get::<_, Option<At>>(4)?.is_some()
            || row.try_get::<_, Option<At>>(3)?.is_some_and(|until| until > now);
        users.insert(handle.to_lowercase(), (id, handle, hidden));
    }
    let mut skipped_at: HashMap<&str, &'static str> = HashMap::new();
    let mut candidates = Vec::new();
    for handle in &handles {
        match users.get(&handle.to_lowercase()) {
            None | Some((_, _, true)) => {
                skipped_at.insert(handle, "not_found");
            }
            Some((id, _, _)) if blocked.contains(id) => {
                skipped_at.insert(handle, "blocked");
            }
            Some((id, canonical, _)) => candidates.push((handle.as_str(), id.clone(), canonical.clone())),
        }
    }
    let ids: Vec<String> = candidates.iter().map(|(_, id, _)| id.clone()).collect();
    let tx = dev.db.begin().await?;
    let sql = "select pg_advisory_xact_lock(hashtext($1))::text";
    tx.all("v1.list.lock", sql, &[&format!("list-members:{list}")]).await?;
    let sql = r#"select "userId" from custom_feed_leave where "feedId" = $1 and "userId" = any($2)"#;
    let mut left = HashSet::new();
    for row in tx.all("v1.list.left", sql, &[&list, &ids]).await? {
        left.insert(row.try_get::<_, String>(0)?);
    }
    let kept: Vec<String> = ids.iter().filter(|id| !left.contains(*id)).cloned().collect();
    let sql = r#"delete from custom_feed_member where "feedId" = $1 and "userId" <> all($2)"#;
    tx.all("v1.list.remove", sql, &[&list, &kept]).await?;
    let sql = r#"insert into custom_feed_member ("feedId", "userId", "addedAt")
        select $1, id, $3 from unnest($2) as id on conflict do nothing"#;
    tx.all("v1.list.add", sql, &[&list, &kept, &At::now()]).await?;
    tx.commit().await?;
    let mut members = Vec::new();
    for (handle, id, canonical) in candidates {
        if left.contains(&id) {
            skipped_at.insert(handle, "left");
        } else {
            members.push(canonical);
        }
    }
    let skipped = handles
        .iter()
        .filter_map(|handle| Some(Skipped { handle: handle.clone(), reason: skipped_at.get(handle.as_str())? }))
        .collect();
    dev.json(&Members { id: list, member_count: members.len(), members, skipped })
}

// ─── Job applications ────────────────────────────────────────────────────

const STATUSES: [&str; 9] = [
    "not_applied",
    "planning",
    "applied",
    "networking",
    "interviewing",
    "final_round",
    "rejected",
    "offer",
    "withdrawn",
];

/// A day or an instant, as `when` takes it, read as `new Date` reads it.
fn moment(value: &Json) -> Result<At, Said> {
    let text = body::string(Some(value))?;
    body::at_least(text, 8)?;
    body::at_most(text, 40)?;
    let wrong = || "Dates are YYYY-MM-DD or an ISO 8601 instant.".to_owned();
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
    let (day, time) = text.split_once('T').map_or((text, None), |(day, time)| (day, Some(time)));
    let shaped = day.len() == 10
        && day.bytes().enumerate().all(|(i, b)| if matches!(i, 4 | 7) { b == b'-' } else { b.is_ascii_digit() });
    if !shaped {
        return Err(wrong());
    }
    let Some(time) = time else { return At::parse(day).ok_or_else(wrong) };
    // The offset, with its colon put in where it has none.
    let (clock, zone) = if let Some(clock) = time.strip_suffix('Z') {
        (clock, "Z".to_owned())
    } else if let Some(at) = time.rfind(['+', '-']) {
        let offset = time[at + 1..].replacen(':', "", 1);
        if offset.len() != 4 || !digits(&offset) {
            return Err(wrong());
        }
        (&time[..at], format!("{}{}:{}", &time[at..=at], &offset[..2], &offset[2..]))
    } else {
        // No zone is the server's own, which is UTC.
        (time, String::new())
    };
    if clock.is_empty() || !clock.bytes().all(|b| b.is_ascii_digit() || b == b':' || b == b'.') {
        return Err(wrong());
    }
    At::parse(&format!("{day}T{clock}{zone}")).ok_or_else(wrong)
}

#[derive(Default)]
struct Patch {
    status: Option<&'static str>,
    applied: Option<Option<At>>,
    follow_up: Option<Option<At>>,
    interviews: Option<Vec<At>>,
    notes: Option<Option<String>>,
}

fn application_patch(value: &Json) -> Result<Patch, Said> {
    let fields = body::object(value)?;
    let mut patch = Patch::default();
    if let Some(status) = fields.get("status") {
        patch.status = Some(body::one_of(Some(status), &STATUSES).map_err(|_| no_option(&STATUSES))?);
    }
    let date = |value: &Json| if value.is_null() { Ok(None) } else { moment(value).map(Some) };
    patch.applied = fields.get("appliedDate").map(date).transpose()?;
    patch.follow_up = fields.get("followUpDate").map(date).transpose()?;
    if let Some(value) = fields.get("interviewDates") {
        let items = body::array(Some(value))?;
        if items.len() > 25 {
            return Err("Too big: expected array to have <=25 items".to_owned());
        }
        patch.interviews = Some(items.iter().map(moment).collect::<Result<Vec<_>, _>>()?);
    }
    patch.notes = match fields.get("notes") {
        None => None,
        Some(Json::Null) => Some(None),
        value => Some(Some(body::at_most(body::string(value)?, 2000)?.to_owned())),
    };
    fields.only(&["status", "appliedDate", "followUpDate", "interviewDates", "notes"])?;
    if patch.status.is_none()
        && patch.applied.is_none()
        && patch.follow_up.is_none()
        && patch.interviews.is_none()
        && patch.notes.is_none()
    {
        return Err("Send at least one field to change.".to_owned());
    }
    Ok(patch)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Job {
    id: String,
    title: String,
    company: String,
    location: Option<String>,
    remote: String,
    url: Option<String>,
    deadline: Option<String>,
    own: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Event {
    id: String,
    #[serde(rename = "type")]
    kind: String,
    from_status: Option<String>,
    to_status: Option<String>,
    fields: Vec<String>,
    created_at: At,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Application {
    id: String,
    status: String,
    applied_date: Option<At>,
    follow_up_date: Option<At>,
    interview_dates: Vec<At>,
    notes: Option<String>,
    updated_at: At,
    job: Job,
    events: Vec<Event>,
}

/// `getApplicationForKey`: the owner's application for a job of the catalogue or of their own.
async fn application(dev: &Dev, id: &str) -> Result<Option<Application>, Fail> {
    let sql = r#"select a.id, a.status::text, a."appliedDate", a."followUpDate",
            coalesce(a."interviewDates", '{}'), a.notes, a."updatedAt", j.id, j.title, c.name, j."locationRaw",
            j."remoteStatus"::text, j."originalPostingUrl", j."applicationDeadline", j."ownerId"
        from ladder_application a join ladder_job j on j.id = a."jobId" join ladder_company c on c.id = j."companyId"
        where a.id = $1 and a."userId" = $2 and (j."ownerId" is null or j."ownerId" = $2)"#;
    let Some(row) = dev.db.one("v1.ladder.application", sql, &[&id, &dev.user_id]).await? else { return Ok(None) };
    let sql = r#"select id, type, "fromStatus"::text, "toStatus"::text, data, "createdAt"
        from ladder_application_event where "applicationId" = $1 and "userId" = $2
        order by "createdAt" desc, id desc limit 50"#;
    let mut events = Vec::new();
    for event in dev.db.all("v1.ladder.events", sql, &[&id, &dev.user_id]).await? {
        let data: Option<Json> = event.try_get(4)?;
        let fields = data.as_ref().and_then(|data| data.get("fields")).and_then(Json::as_array).unwrap_or_default();
        events.push(Event {
            id: event.try_get(0)?,
            kind: event.try_get(1)?,
            from_status: event.try_get(2)?,
            to_status: event.try_get(3)?,
            fields: fields.iter().filter_map(Json::as_str).map(str::to_owned).collect(),
            created_at: event.try_get(5)?,
        });
    }
    let url: String = row.try_get(12)?;
    let owner: Option<String> = row.try_get(14)?;
    Ok(Some(Application {
        id: row.try_get(0)?,
        status: row.try_get(1)?,
        applied_date: row.try_get(2)?,
        follow_up_date: row.try_get(3)?,
        interview_dates: row.try_get(4)?,
        notes: row.try_get(5)?,
        updated_at: row.try_get(6)?,
        job: Job {
            id: row.try_get(7)?,
            title: row.try_get(8)?,
            company: row.try_get(9)?,
            location: row.try_get(10)?,
            remote: row.try_get(11)?,
            url: Some(url).filter(|url| !url.is_empty()),
            deadline: row.try_get::<_, Option<At>>(13)?.map(|at| at.to_string()[..10].to_owned()),
            own: owner.is_some_and(|owner| !owner.is_empty()),
        },
        events,
    }))
}

const NEW_EVENT: &str = r#"insert into ladder_application_event
    (id, "applicationId", "userId", type, "fromStatus", "toStatus", data, "createdAt")
    values ($1, $2, $3, $4, $5::text::"LadderApplicationStatus", $6::text::"LadderApplicationStatus", $7, $8)"#;

const PREFS: &str = r#"insert into ladder_user_prefs (id, "userId") values ($1, $2)
    on conflict ("userId") do nothing"#;

fn event_data(fields: &[&str], source: Option<&str>) -> Json {
    let names = fields.iter().map(|name| Json::String((*name).to_owned())).collect();
    let mut data = vec![("fields".to_owned(), Json::Array(names))];
    if let Some(source) = source {
        data.push(("source".to_owned(), Json::String(source.to_owned())));
    }
    Json::Object(data)
}

async fn edit_application(dev: Dev) -> Result<Reply, Fail> {
    let id = said!(dev, body::path(&dev, "id", 64), kept_by_nobody).to_owned();
    let patch = said!(dev, application_patch(&dev.read_json()), kept_by_nobody);
    if too_many(&dev, "v1-ladder-write") {
        return Ok(kept_by_nobody(slow_down(&dev)?));
    }
    let missing = |dev: &Dev| Ok(kept_by_nobody(not_found(dev, "Application not found.")?));
    let sql = r#"select a.status::text from ladder_application a join ladder_job j on j.id = a."jobId"
        where a.id = $1 and a."userId" = $2 and (j."ownerId" is null or j."ownerId" = $2)"#;
    let Some(row) = dev.db.one("v1.ladder.own", sql, &[&id, &dev.user_id]).await? else { return missing(&dev) };
    let before: String = row.try_get(0)?;
    dev.db.all("v1.ladder.prefs", PREFS, &[&id::cuid(), &dev.user_id]).await?;
    let (sets_applied, sets_follow_up) = (patch.applied.is_some(), patch.follow_up.is_some());
    let (applied, follow_up) = (patch.applied.flatten(), patch.follow_up.flatten());
    let sets_notes = patch.notes.is_some();
    let notes = patch.notes.clone().flatten();
    let sets_interviews = patch.interviews.is_some();
    let interviews = patch.interviews.clone().unwrap_or_default();
    let status = patch.status.map(str::to_owned);
    let sql = r#"update ladder_application set
            status = coalesce($3::text::"LadderApplicationStatus", status),
            "appliedDate" = case when $4 then $5 else "appliedDate" end,
            "followUpDate" = case when $6 then $7 else "followUpDate" end,
            "interviewDates" = case when $8 then $9 else "interviewDates" end,
            notes = case when $10 then $11 else notes end,
            "updatedAt" = $12
        where id = $1 and "userId" = $2"#;
    let now = At::now();
    let args: [&dyn Arg; 12] = [
        &id,
        &dev.user_id,
        &status,
        &sets_applied,
        &applied,
        &sets_follow_up,
        &follow_up,
        &sets_interviews,
        &interviews,
        &sets_notes,
        &notes,
        &now,
    ];
    dev.db.all("v1.ladder.update", sql, &args).await?;
    // The names of what was sent, in the order of the site's schema.
    let sent: Vec<&str> = [
        (patch.status.is_some(), "status"),
        (sets_applied, "appliedDate"),
        (sets_notes, "notes"),
        (sets_follow_up, "followUpDate"),
        (sets_interviews, "interviewDates"),
    ]
    .iter()
    .filter_map(|(sent, name)| sent.then_some(*name))
    .collect();
    let changed = status.as_ref().filter(|status| **status != before);
    let kind = if changed.is_some() { "status_changed" } else { "application_updated" };
    let from = changed.map(|_| before.clone());
    let args: [&dyn Arg; 8] =
        [&id::cuid(), &id, &dev.user_id, &kind, &from, &changed.cloned(), &event_data(&sent, None), &At::now()];
    dev.db.all("v1.ladder.event", NEW_EVENT, &args).await?;
    match application(&dev, &id).await? {
        Some(data) => Ok(kept_by_nobody(dev.json(&One { data })?)),
        None => missing(&dev),
    }
}

// ─── A job of one's own ──────────────────────────────────────────────────

struct OwnJob {
    title: String,
    company: String,
    link: Option<String>,
    location: Option<String>,
    remote: String,
    employment: String,
    deadline: Option<At>,
}

/// `createOwnJobBody`: the types alone. The words and limits are `ownJobBody`'s, which refuses without saying why.
fn job_body(value: &Json) -> Result<Fields<'_>, Said> {
    let fields = body::object(value)?;
    body::string(fields.get("title"))?;
    body::string(fields.get("company"))?;
    let nullish = |name: &str| match fields.get(name) {
        None | Some(Json::Null) => Ok(()),
        value => body::string(value).map(drop),
    };
    let optional = |name: &str| fields.get(name).map_or(Ok(()), |value| body::string(Some(value)).map(drop));
    nullish("link")?;
    nullish("location")?;
    optional("remoteStatus")?;
    optional("employmentType")?;
    nullish("deadline")?;
    fields.only(&["title", "company", "link", "location", "remoteStatus", "employmentType", "deadline"])?;
    Ok(fields)
}

/// `collapseWhitespace`.
fn collapsed(text: &str) -> String {
    text.split(js::is_space).filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" ")
}

/// `normalizeOwnJobLink`.
fn job_link(raw: &str) -> Option<String> {
    let text = js::trim(raw);
    if text.is_empty() || js::len(text) > 2000 {
        return None;
    }
    let url = url::Url::parse(text).ok()?;
    let web = matches!(url.scheme(), "http" | "https");
    (web && url.username().is_empty() && url.password().is_none_or(str::is_empty)).then(|| url.to_string())
}

/// `ownJobBody`.
fn checked_job(fields: Fields<'_>) -> Option<OwnJob> {
    let text = |name: &str| fields.get(name).and_then(Json::as_str);
    let named = |name: &str, most: usize| {
        let value = collapsed(text(name)?);
        (!value.is_empty() && js::points(&value) <= most).then_some(value)
    };
    let title = named("title", 160)?;
    let company = named("company", 120)?;
    let link = match text("link").filter(|link| !link.is_empty()) {
        None => None,
        Some(link) => {
            let link = js::trim(link);
            if js::points(link) > 2000 {
                return None;
            }
            Some(job_link(link)?)
        }
    };
    let location = text("location").filter(|location| !location.is_empty()).map(collapsed);
    if location.as_deref().is_some_and(|location| js::points(location) > 160) {
        return None;
    }
    let among = |name: &str, names: &[&str], usual: &str| {
        let value = text(name).unwrap_or(usual);
        names.contains(&value).then(|| value.to_owned())
    };
    let remote = among("remoteStatus", &["onsite", "hybrid", "remote_us"], "onsite")?;
    let employment = among("employmentType", &["internship", "full_time"], "internship")?;
    let deadline = match text("deadline") {
        None => None,
        Some(day) if is_day(day) && &day[..4] >= "2000" => Some(At::parse(&format!("{day}T12:00:00.000Z"))?),
        Some(_) => return None,
    };
    Some(OwnJob { title, company, link, location, remote, employment, deadline })
}

/// Lower case with only `a` to `z`, digits and single spaces, apostrophes gone.
fn plain(text: &str) -> String {
    let kept: String = text
        .chars()
        .filter(|c| *c != '\'')
        .map(|c| if c.is_ascii_lowercase() || c.is_ascii_digit() { c } else { ' ' })
        .collect();
    kept.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `normalizeCompanyName`: without the words a company's name ends with, unless nothing else is left.
fn company_key(name: &str) -> String {
    const SUFFIXES: [&str; 14] = [
        "incorporated",
        "inc",
        "llc",
        "llp",
        "lp",
        "ltd",
        "plc",
        "corp",
        "corporation",
        "company",
        "co",
        "group",
        "holdings",
        "partners",
    ];
    let cleaned = plain(&name.to_lowercase().replace('&', " "));
    let words: Vec<&str> = cleaned.split(' ').collect();
    let mut kept = Vec::new();
    let mut at = 0;
    while at < words.len() {
        let word = words[at];
        if word == "capital" && words.get(at + 1) == Some(&"markets") {
            at += 2;
            continue;
        }
        if word != "management" && !SUFFIXES.contains(&word) {
            kept.push(word);
        }
        at += 1;
    }
    let stripped = kept.join(" ");
    if stripped.is_empty() { cleaned } else { stripped }
}

/// The length of a requisition number at the start of `rest`: `[…]`, `(r-12)` or, at a word's start, `r-1234`.
fn requisition(rest: &str, starts_word: bool) -> Option<usize> {
    let digits = |text: &str| text.bytes().take_while(u8::is_ascii_digit).count();
    if rest.starts_with('[') {
        return rest.find(']').map(|end| end + 1);
    }
    if let Some(after) = rest.strip_prefix("(r") {
        let number = after.strip_prefix('-').unwrap_or(after);
        let many = digits(number);
        if many > 0 && number[many..].starts_with(')') {
            return Some(rest.len() - number.len() + many + 1);
        }
    }
    if starts_word && let Some(after) = rest.strip_prefix('r') {
        let number = after.strip_prefix('-').unwrap_or(after);
        let many = digits(number);
        let ends = !number[many..].starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_');
        if many >= 4 && ends {
            return Some(rest.len() - number.len() + many);
        }
    }
    None
}

/// `normalizeTitle`.
fn title_key(title: &str) -> String {
    let lowered = title.to_lowercase();
    let mut out = String::with_capacity(lowered.len());
    let mut rest = lowered.as_str();
    let mut word_before = false;
    while let Some(first) = rest.chars().next() {
        if let Some(length) = requisition(rest, !word_before) {
            out.push(' ');
            word_before = rest[..length].ends_with(|c: char| c.is_ascii_alphanumeric() || c == '_');
            rest = &rest[length..];
            continue;
        }
        word_before = first.is_ascii_alphanumeric() || first == '_';
        out.push(first);
        rest = &rest[first.len_utf8()..];
    }
    plain(&out)
}

async fn own_job(dev: Dev) -> Result<Reply, Fail> {
    let value = dev.read_json();
    let fields = said!(dev, job_body(&value), kept_by_nobody);
    if too_many(&dev, "v1-ladder-write") {
        return Ok(kept_by_nobody(slow_down(&dev)?));
    }
    let Some(job) = checked_job(fields) else { return Ok(kept_by_nobody(invalid(&dev, "Invalid job.")?)) };
    let tx = dev.db.begin().await?;
    // The most a member may keep is counted and then added to, so two at once take turns.
    let sql = "select pg_advisory_xact_lock(hashtext($1))::text";
    tx.all("v1.ownJob.lock", sql, &[&format!("ladder-own-job:{}", dev.user_id)]).await?;
    let sql = r#"select count(*) from ladder_job where "ownerId" = $1"#;
    let Some(row) = tx.one("v1.ownJob.count", sql, &[&dev.user_id]).await? else {
        return Err(Fail::broke("no count"));
    };
    if row.try_get::<_, i64>(0)? >= 300 {
        let message = "You can track up to 300 jobs you added yourself. Delete one first";
        return Ok(kept_by_nobody(dev.error_as("conflict", message, 409)));
    }
    let key = company_key(&job.company);
    let sql = r#"select id from ladder_company where "normalizedName" = $1 and "ownerId" is null limit 1"#;
    let company: String = match tx.one("v1.ownJob.catalogue", sql, &[&key]).await? {
        Some(row) => row.try_get(0)?,
        None => {
            let key = if key.is_empty() { js::trim(&job.company).to_lowercase() } else { key };
            let own = format!("own:{}:{key}", dev.user_id);
            let sql = r#"insert into ladder_company
                (id, name, "normalizedName", industry, "firmType", enabled, "ownerId")
                values ($1, $2, $3, 'Other', 'other', false, $4)
                on conflict ("normalizedName") do update set "normalizedName" = excluded."normalizedName"
                returning id"#;
            let args: [&dyn Arg; 4] = [&id::cuid(), &job.company, &own, &dev.user_id];
            let Some(row) = tx.one("v1.ownJob.company", sql, &args).await? else {
                return Err(Fail::broke("no company"));
            };
            row.try_get(0)?
        }
    };
    let job_id = id::uuid_v4();
    let program = if job.employment == "internship" { "internship" } else { "entry_level" };
    let link = job.link.clone().unwrap_or_default();
    let sql = r#"insert into ladder_job (id, "companyId", "ownerId", "sourcePlatform", status, "dedupeHash", title,
            "normalizedTitle", "programType", "locationRaw", "remoteStatus", "employmentType", "applicationDeadline",
            "sourceUrl", "originalPostingUrl")
        values ($1, $2, $3, 'manual', 'active', $4, $5, $6, $7::text::"LadderProgramType", $8,
            $9::text::"LadderRemoteStatus", $10::text::"LadderEmploymentType", $11, $12, $12)"#;
    let args: [&dyn Arg; 12] = [
        &job_id,
        &company,
        &dev.user_id,
        &format!("own:{job_id}"),
        &job.title,
        &title_key(&job.title),
        &program,
        &job.location,
        &job.remote,
        &job.employment,
        &job.deadline,
        &link,
    ];
    tx.all("v1.ownJob.add", sql, &args).await?;
    tx.all("v1.ownJob.prefs", PREFS, &[&id::cuid(), &dev.user_id]).await?;
    let application_id = id::cuid();
    let sql = r#"insert into ladder_application (id, "userId", "jobId", status, "updatedAt")
        values ($1, $2, $3, 'not_applied', $4)"#;
    let args: [&dyn Arg; 4] = [&application_id, &dev.user_id, &job_id, &At::now()];
    tx.all("v1.ownJob.application", sql, &args).await?;
    let none: Option<String> = None;
    let data = event_data(&["created"], Some("own_job"));
    let args: [&dyn Arg; 8] =
        [&id::cuid(), &application_id, &dev.user_id, &"application_updated", &none, &none, &data, &At::now()];
    tx.all("v1.ownJob.event", NEW_EVENT, &args).await?;
    tx.commit().await?;
    match application(&dev, &application_id).await? {
        Some(data) => Ok(kept_by_nobody(dev.json_as(201, &One { data })?)),
        None => Ok(kept_by_nobody(not_found(&dev, "Not found.")?)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `lib/rmhladder/normalize.ts` and the schemas of these writes.
    #[test]
    fn names_are_normalized_and_refusals_are_zods() {
        assert_eq!(company_key("Acme Capital Markets, Inc."), "acme");
        assert_eq!(company_key("Partners Group"), "partners group");
        assert_eq!(company_key("AT&T Co."), "at t");
        assert_eq!(title_key("Analyst [NYC] (R-12) R-12345 O'Neil"), "analyst oneil");
        assert_eq!(title_key("xr-12345 r2"), "xr 12345 r2");
        let json = |text: &str| Json::parse(text.as_bytes()).unwrap();
        let why = |text: &str| read_body(&json(text)).err().unwrap_or_default();
        assert_eq!(why(r#"{"ids":[]}"#), "Too small: expected array to have >=1 items");
        assert_eq!(why(r#"{"ids":[1]}"#), "Invalid input");
        assert_eq!(why(&format!(r#"{{"ids":[{}1]}}"#, "1,".repeat(100))), "Invalid input");
        assert_eq!(why(r#"{"before":"x"}"#), "Not a valid time.");
        assert_eq!(why("{}"), "Invalid input");
        assert_eq!(moment(&json(r#""2026-12-02T15:00+0200""#)), Ok(At::parse("2026-12-02T13:00:00Z").unwrap()));
        assert_eq!(moment(&json(r#""2026-12-02T15:00""#)), Ok(At::parse("2026-12-02T15:00:00Z").unwrap()));
    }
}
