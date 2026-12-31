//! What a member does in the library (`lib/library/api/*.server.ts`): their place and marks in a book, what they read
//! on, their collections, their quota, and a report of a book. Files and pictures (the books themselves, covers,
//! uploads, the deletion of a book with its file) and what asks an AI are Node's.

use std::collections::HashMap;

use http::{Method, StatusCode};
use serde::ser::SerializeMap;
use serde::{Serialize, Serializer};
use tokio_postgres::Row;

use super::library::{self, Unfinished};
use crate::db::{Arg, Tx};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At, DAY, Json as Value};
use crate::limit::{Limit, READ, WRITE};
use crate::reply::{Json, Reply};
use crate::valid;

pub fn endpoints() -> Vec<Endpoint> {
    let marks = "/api/library/$slug/marks";
    let collection = "/api/library/collection/$id";
    let items = "/api/library/collection/$id/items";
    let put = Limit::new("reader-marks", 30.0, 60_000).by_member();
    vec![
        endpoint(Method::GET, marks, get_marks).limit(READ),
        endpoint(Method::PUT, marks, put_marks).limit(put),
        endpoint(Method::DELETE, marks, delete_marks).limit(WRITE),
        endpoint(Method::GET, "/api/library/continue", continue_reading).limit(READ),
        endpoint(Method::POST, "/api/library/$slug", report),
        endpoint(Method::GET, "/api/library/quota", quota),
        endpoint(Method::POST, "/api/library/quota", ask_for_more).empty_body(),
        endpoint(Method::GET, "/api/library/collections", collections).for_whom(Who::Anybody),
        endpoint(Method::POST, "/api/library/collections", create)
            .for_whom(Who::Anybody)
            .most_body(64 * 1024)
            .empty_body(),
        endpoint(Method::PATCH, collection, update).for_whom(Who::Anybody).most_body(64 * 1024).empty_body(),
        endpoint(Method::DELETE, collection, remove).for_whom(Who::Anybody).banned_too(),
        endpoint(Method::POST, items, add_item).for_whom(Who::Anybody).most_body(16 * 1024).empty_body(),
        endpoint(Method::DELETE, items, remove_item)
            .for_whom(Who::Anybody)
            .banned_too()
            .most_body(16 * 1024)
            .empty_body(),
        endpoint(Method::PATCH, items, reorder).for_whom(Who::Anybody).most_body(1_000_000).empty_body(),
    ]
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

const DONE: Json<Done> = Json(Done { ok: true });

fn refuse<T>(status: u16, error: &str) -> Result<T, Fail> {
    Err(Reply::error(status, error).into())
}

/* ── the place and the marks ─────────────────────────────────────────────── */

/// How long a deletion is remembered.
const TOMBSTONE_TTL: i64 = 30 * DAY;
const PLACE: &str = "place";
const MOST_PER_BOOK: i64 = 500;
const MOST_PER_MEMBER: i64 = 5000;

/// The slug in the path, when it can be a book's.
fn slug_of(ctx: &Ctx) -> Result<&str, Fail> {
    let slug = ctx.param("slug");
    if (1..=200).contains(&js::len(slug)) { Ok(slug) } else { refuse(404, "Not found.") }
}

/// Whether this member can open the book: it is there and is not hidden.
async fn readable(ctx: &Ctx, slug: &str) -> Result<(), Fail> {
    let sql = r#"select 1 from library_document where slug = $1 and not hidden"#;
    match ctx.db.one("libraryDocument.readable", sql, &[&slug]).await? {
        Some(_) => Ok(()),
        None => refuse(404, "Not found."),
    }
}

/// `MarkRecord`.
#[derive(Clone)]
struct Mark {
    id: String,
    kind: &'static str,
    page: i64,
    location: Option<String>,
    label: Option<String>,
    body: Option<String>,
    created_at: i64,
    updated_at: i64,
    deleted_at: Option<i64>,
    /// It came without a `location`, which Node then adds behind the other fields.
    location_last: bool,
}

impl Serialize for Mark {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(9))?;
        map.serialize_entry("id", &self.id)?;
        map.serialize_entry("kind", self.kind)?;
        map.serialize_entry("page", &self.page)?;
        if !self.location_last {
            map.serialize_entry("location", &self.location)?;
        }
        map.serialize_entry("label", &self.label)?;
        map.serialize_entry("body", &self.body)?;
        map.serialize_entry("createdAt", &self.created_at)?;
        map.serialize_entry("updatedAt", &self.updated_at)?;
        map.serialize_entry("deletedAt", &self.deleted_at)?;
        if self.location_last {
            map.serialize_entry("location", &self.location)?;
        }
        map.end()
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Place {
    page: i64,
    location: Option<String>,
    updated_at: i64,
}

#[derive(Serialize)]
struct Marks {
    place: Option<Place>,
    marks: Vec<Mark>,
    rejected: Vec<String>,
}

const MARK: &str = r#""clientId", kind, page, location, label, body, "createdAt", "updatedAt", "deletedAt""#;

/// A stored row, and the kind it says, which for the place is neither a bookmark nor a note.
fn stored(row: &Row) -> Result<(String, Mark), Fail> {
    let kind: String = row.try_get(1)?;
    let mark = Mark {
        id: row.try_get(0)?,
        kind: if kind == "note" { "note" } else { "bookmark" },
        page: row.try_get::<_, i32>(2)?.into(),
        location: row.try_get(3)?,
        label: row.try_get(4)?,
        body: row.try_get(5)?,
        created_at: row.try_get::<_, At>(6)?.0,
        updated_at: row.try_get::<_, At>(7)?.0,
        deleted_at: row.try_get::<_, Option<At>>(8)?.map(|at| at.0),
        location_last: false,
    };
    Ok((kind, mark))
}

fn place_of(mark: &Mark) -> Place {
    Place { page: mark.page, location: mark.location.clone(), updated_at: mark.updated_at }
}

async fn get_marks(ctx: Ctx, (): ()) -> Result<Json<Marks>, Fail> {
    let me = ctx.me()?.id.clone();
    let slug = slug_of(&ctx)?;
    readable(&ctx, slug).await?;
    let sql = format!(
        r#"select {MARK} from library_reader_mark where "userId" = $1 and "docSlug" = $2
            and ("deletedAt" is null or "deletedAt" > $3) order by page, "createdAt", id limit 2000"#
    );
    let since = At::now().plus(-TOMBSTONE_TTL);
    let args: [&dyn Arg; 3] = [&me, &slug, &since];
    let mut place = None;
    let mut marks = Vec::new();
    for row in &ctx.db.all("libraryReaderMark.ofBook", &sql, &args).await? {
        let (kind, mark) = stored(row)?;
        if kind == PLACE {
            place.get_or_insert_with(|| place_of(&mark));
        } else {
            marks.push(mark);
        }
    }
    Ok(Json(Marks { place, marks, rejected: Vec::new() }))
}

struct Batch {
    place: Option<Place>,
    marks: Vec<Mark>,
}

/// A time in milliseconds, up to the year 2100.
fn epoch(value: &Value) -> Result<i64, valid::No> {
    valid::integer(0..=4_102_444_800_000)(value)
}

fn page(value: &Value) -> Result<i64, valid::No> {
    valid::integer(1..=100_000)(value)
}

fn nullable_text(most: usize) -> impl Fn(&Value) -> Result<Option<String>, valid::No> {
    move |value| {
        if value.is_null() { Ok(None) } else { valid::text(0..=most)(value).map(|text| Some(text.to_owned())) }
    }
}

/// `markInput`.
fn mark(value: &Value) -> Result<Mark, valid::No> {
    let fields = valid::object(value)?;
    let id = fields.must("id", valid::text(21..=40))?;
    if !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-') {
        return Err(valid::No);
    }
    let kind = fields.must("kind", valid::one_of(&["bookmark", "note"]))?;
    let location = fields.maybe("location", nullable_text(200))?;
    let body = fields.must("body", nullable_text(2000))?;
    if kind != "note" && body.is_some() {
        return Err(valid::No);
    }
    let deleted_at =
        fields.must("deletedAt", |value| if value.is_null() { Ok(None) } else { epoch(value).map(Some) })?;
    Ok(Mark {
        id: id.to_owned(),
        kind,
        page: fields.must("page", page)?,
        location_last: location.is_none(),
        location: location.flatten(),
        label: fields.must("label", nullable_text(120))?,
        body,
        created_at: fields.must("createdAt", epoch)?,
        updated_at: fields.must("updatedAt", epoch)?,
        deleted_at,
    })
}

fn batch(value: &Value) -> Result<Batch, valid::No> {
    let fields = valid::object(value)?;
    let place = fields.maybe("place", |value| {
        let fields = valid::object(value)?;
        Ok(Place {
            page: fields.must("page", page)?,
            location: fields.must("location", nullable_text(200))?,
            updated_at: fields.must("updatedAt", epoch)?,
        })
    })?;
    let marks = fields.maybe("marks", valid::array(0..=50, mark))?.unwrap_or_default();
    Ok(Batch { place, marks })
}

impl Input for Batch {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(batch(given.body)?)
    }
}

/// `winner`: whether the stored one is kept against the one sent.
fn stored_wins(sent: &Mark, stored: &Mark) -> bool {
    if sent.updated_at != stored.updated_at {
        return stored.updated_at > sent.updated_at;
    }
    let (sent_gone, stored_gone) = (sent.deleted_at.is_some(), stored.deleted_at.is_some());
    if sent_gone != stored_gone {
        return stored_gone;
    }
    let content = |m: &Mark| {
        let text = |t: &Option<String>| t.clone().unwrap_or_default();
        let key =
            format!("{}\u{1}{}\u{1}{}\u{1}{}\u{1}{}", m.kind, m.page, text(&m.location), text(&m.label), text(&m.body));
        key.encode_utf16().collect::<Vec<_>>()
    };
    // Equal in all: `winner(sent, stored)` is `sent`.
    content(sent) < content(stored)
}

/// Writes one row, new or over the one with its id.
async fn write_mark(tx: &Tx, me: &str, slug: &str, kind: &str, mark: &Mark, created: Option<At>) -> Result<(), Fail> {
    let (row, page) = (id::cuid(), mark.page as i32);
    let (deleted, updated) = (mark.deleted_at.map(At), At(mark.updated_at));
    match created {
        Some(created) => {
            let sql = r#"insert into library_reader_mark (id, "userId", "docSlug", "clientId", kind, page, location,
                    label, body, "deletedAt", "updatedAt", "createdAt")
                values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)"#;
            let args: [&dyn Arg; 12] = [
                &row,
                &me,
                &slug,
                &mark.id,
                &kind,
                &page,
                &mark.location,
                &mark.label,
                &mark.body,
                &deleted,
                &updated,
                &created,
            ];
            tx.all("libraryReaderMark.create", sql, &args).await?;
        }
        None => {
            let sql = r#"update library_reader_mark set kind = $4, page = $5, location = $6, label = $7, body = $8,
                    "deletedAt" = $9, "updatedAt" = $10
                where "userId" = $1 and "docSlug" = $2 and "clientId" = $3"#;
            let args: [&dyn Arg; 10] =
                [&me, &slug, &mark.id, &kind, &page, &mark.location, &mark.label, &mark.body, &deleted, &updated];
            tx.all("libraryReaderMark.update", sql, &args).await?;
        }
    }
    Ok(())
}

async fn put_marks(ctx: Ctx, batch: Batch) -> Result<Json<Marks>, Fail> {
    let me = ctx.me()?.id.clone();
    let slug = slug_of(&ctx)?;
    readable(&ctx, slug).await?;
    let now = At::now().0;
    let clamp = |at: i64| at.min(now).max(0);

    // One entry for each id: the later one of the batch, at the earlier one's place.
    let mut incoming: Vec<Mark> = Vec::new();
    for mut sent in batch.marks {
        sent.updated_at = clamp(sent.updated_at);
        sent.created_at = clamp(sent.created_at);
        if sent.deleted_at.is_some() {
            // A deleted note's words are not kept, and it is stamped with the time of the edit.
            (sent.label, sent.body, sent.deleted_at) = (None, None, Some(sent.updated_at));
        }
        match incoming.iter_mut().find(|known| known.id == sent.id) {
            Some(known) => *known = sent,
            None => incoming.push(sent),
        }
    }
    let ids: Vec<String> = incoming.iter().map(|mark| mark.id.clone()).collect();

    let tx = ctx.db.begin().await?;
    let lock = format!("reader-marks:{me}");
    tx.all("advisory.lock", "select pg_advisory_xact_lock(hashtext($1))::text", &[&lock]).await?;
    let expired = At(now - TOMBSTONE_TTL);
    let sql = r#"delete from library_reader_mark where "userId" = $1 and "deletedAt" < $2"#;
    tx.all("libraryReaderMark.prune", sql, &[&me, &expired]).await?;

    let mut wanted = ids.clone();
    if batch.place.is_some() {
        wanted.push(PLACE.to_owned());
    }
    let sql = format!(
        r#"select {MARK} from library_reader_mark where "userId" = $1 and "docSlug" = $2 and "clientId" = any($3)"#
    );
    let args: [&dyn Arg; 3] = [&me, &slug, &wanted];
    let mut existing: HashMap<String, (String, Mark)> = HashMap::new();
    for row in &tx.all("libraryReaderMark.sent", &sql, &args).await? {
        let found = stored(row)?;
        existing.insert(found.1.id.clone(), found);
    }

    let mut canonical: HashMap<String, Mark> = HashMap::new();
    // What is to be written: the mark, what is there of it, and whether it adds a live one.
    let mut pending: Vec<(Mark, Option<Mark>, bool)> = Vec::new();
    for sent in incoming {
        let found = existing.get(&sent.id);
        let mut record = sent;
        if let Some((_, row)) = found
            && record.location.is_none()
            && record.page == row.page
        {
            record.location = row.location.clone();
        }
        let Some((kind, row)) = found else {
            if record.deleted_at.is_some() {
                canonical.insert(record.id.clone(), record);
            } else {
                pending.push((record, None, true));
            }
            continue;
        };
        if kind != record.kind || stored_wins(&record, row) {
            canonical.insert(record.id.clone(), row.clone());
            continue;
        }
        let adds = row.deleted_at.is_some() && record.deleted_at.is_none();
        pending.push((record, Some(row.clone()), adds));
    }

    let adding: Vec<String> = pending.iter().filter(|(_, _, adds)| *adds).map(|(mark, _, _)| mark.id.clone()).collect();
    let mut rejected = Vec::new();
    if !adding.is_empty() {
        let sql = r#"select count(*) filter (where "docSlug" = $2), count(*) from library_reader_mark
            where "userId" = $1 and kind in ('bookmark', 'note') and "deletedAt" is null"#;
        let row = tx.one("libraryReaderMark.live", sql, &[&me, &slug]).await?;
        let (of_book, of_member): (i64, i64) = match &row {
            Some(row) => (row.try_get(0)?, row.try_get(1)?),
            None => (0, 0),
        };
        let room = (MOST_PER_BOOK - of_book).min(MOST_PER_MEMBER - of_member).max(0) as usize;
        rejected = adding.into_iter().skip(room).collect();
    }

    for (record, row, _) in pending {
        if rejected.contains(&record.id) {
            if let Some(row) = row {
                canonical.insert(record.id.clone(), row);
            }
            continue;
        }
        let created = row.is_none().then_some(At(record.created_at));
        write_mark(&tx, &me, slug, record.kind, &record, created).await?;
        canonical.insert(record.id.clone(), record);
    }

    // The place: the last write wins.
    let known = existing.get(PLACE).map(|(_, row)| place_of(row));
    let mut place = known.clone();
    if let Some(sent) = batch.place {
        let updated_at = clamp(sent.updated_at);
        if known.as_ref().is_none_or(|known| updated_at > known.updated_at) {
            let sql = r#"insert into library_reader_mark
                    (id, "userId", "docSlug", "clientId", kind, page, location, "updatedAt")
                values ($1, $2, $3, 'place', 'place', $4, $5, $6)
                on conflict ("userId", "docSlug", "clientId") do update set kind = excluded.kind, page = excluded.page,
                    location = excluded.location, "updatedAt" = excluded."updatedAt""#;
            let (row, page, at) = (id::cuid(), sent.page as i32, At(updated_at));
            let args: [&dyn Arg; 6] = [&row, &me, &slug, &page, &sent.location, &at];
            tx.all("libraryReaderMark.place", sql, &args).await?;
            place = Some(Place { updated_at, ..sent });
        }
    }
    tx.commit().await?;
    let marks = ids.iter().filter_map(|id| canonical.remove(id)).collect();
    Ok(Json(Marks { place, marks, rejected }))
}

#[derive(Serialize)]
struct Removed {
    ok: bool,
    removed: usize,
}

/// Their own data, so it needs no access to the book.
async fn delete_marks(ctx: Ctx, (): ()) -> Result<Json<Removed>, Fail> {
    let me = ctx.me()?.id.clone();
    let slug = slug_of(&ctx)?;
    let sql = r#"delete from library_reader_mark where "userId" = $1 and "docSlug" = $2 returning 1"#;
    let removed = ctx.db.all("libraryReaderMark.ofBook.delete", sql, &[&me, &slug]).await?.len();
    Ok(Json(Removed { ok: true, removed }))
}

#[derive(Serialize)]
struct Continue {
    books: Vec<Unfinished>,
}

async fn continue_reading(ctx: Ctx, (): ()) -> Result<Json<Continue>, Fail> {
    let books = library::continue_reading(&ctx, &ctx.me()?.id, 6).await?;
    Ok(Json(Continue { books }))
}

/// Anybody signed in may report a book.
async fn report(ctx: Ctx, (): ()) -> Result<Json<Done>, Fail> {
    let slug = ctx.param("slug");
    let sql = r#"update library_document set reported = true where slug = $1 returning id"#;
    match ctx.db.one("libraryDocument.report", sql, &[&slug]).await? {
        Some(_) => Ok(DONE),
        None => refuse(404, "Not found."),
    }
}

/* ── the quota ───────────────────────────────────────────────────────────── */

/// `LIBRARY_USER_QUOTA`.
const QUOTA: i32 = 20;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Quota {
    used: usize,
    quota: i32,
    is_admin: bool,
    pending: bool,
    storage_durable: bool,
    mine: Vec<Upload>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Upload {
    slug: String,
    title: String,
    cover_url: Option<String>,
}

/// `s3Configured`: of the same environment as Node's.
fn storage_is_durable() -> bool {
    ["S3_BUCKET", "S3_ENDPOINT", "S3_ACCESS_KEY_ID", "S3_SECRET_ACCESS_KEY"]
        .iter()
        .all(|name| std::env::var(name).is_ok_and(|value| !value.is_empty()))
}

async fn quota(ctx: Ctx, (): ()) -> Result<Json<Quota>, Fail> {
    let me = ctx.me()?.id.as_str();
    let args: [&dyn Arg; 1] = [&me];
    let own = r#"select "libraryUploadQuota" from "user" where id = $1"#;
    let docs = r#"select id, slug, title, coalesce("coverKey", '') <> '' from library_document
        where "uploadedByUserId" = $1 order by "createdAt" desc"#;
    let pending = r#"select 1 from library_quota_request where "userId" = $1 and status = 'pending' limit 1"#;
    let (own, docs, pending) = tokio::try_join!(
        ctx.db.one("user.libraryQuota", own, &args),
        ctx.db.all("libraryDocument.ofUploader", docs, &args),
        ctx.db.one("libraryQuotaRequest.pending", pending, &args),
    )?;
    let own: Option<i32> = own.map(|row| row.try_get(0)).transpose()?.flatten();
    let upload = |row: &Row| {
        let id: &str = row.try_get(0)?;
        let cover_url = row.try_get::<_, bool>(3)?.then(|| format!("/api/library/cover/{id}"));
        Ok::<_, Fail>(Upload { slug: row.try_get(1)?, title: row.try_get(2)?, cover_url })
    };
    let mine = docs.iter().map(upload).collect::<Result<Vec<_>, _>>()?;
    Ok(Json(Quota {
        used: mine.len(),
        quota: own.unwrap_or(QUOTA),
        is_admin: ctx.is_admin(),
        pending: pending.is_some(),
        storage_durable: storage_is_durable(),
        mine,
    }))
}

struct Appeal {
    total: f64,
    reason: String,
}

impl Input for Appeal {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = valid::object(given.body)?;
        Ok(Appeal {
            total: fields.get("requestedTotal").map_or(f64::NAN, library::number),
            reason: fields.get("reason").and_then(Value::as_str).unwrap_or_default().to_owned(),
        })
    }
}

/// `text.slice(0, most)` as the database gets it: half a character becomes U+FFFD.
fn sliced(text: &str, most: usize) -> String {
    let head = js::head(text, most);
    let mut head = head.to_owned();
    if js::len(&head) < most.min(js::len(text)) {
        head.push('\u{fffd}');
    }
    head
}

async fn ask_for_more(ctx: Ctx, appeal: Appeal) -> Result<Json<Done>, Fail> {
    let me = ctx.me()?.id.as_str();
    let total = appeal.total.floor();
    if !total.is_finite() || !(1.0..=100_000.0).contains(&total) {
        return refuse(422, "Requested amount looks invalid.");
    }
    let sql = r#"select 1 from library_quota_request where "userId" = $1 and status = 'pending' limit 1"#;
    if ctx.db.one("libraryQuotaRequest.pending", sql, &[&me]).await?.is_some() {
        return refuse(409, "You already have a request awaiting review.");
    }
    let sql = r#"insert into library_quota_request (id, "userId", "requestedTotal", reason) values ($1, $2, $3, $4)"#;
    let (row, total, reason) = (id::cuid(), total as i32, sliced(&appeal.reason, 1000));
    let args: [&dyn Arg; 4] = [&row, &me, &total, &reason];
    ctx.db.all("libraryQuotaRequest.create", sql, &args).await?;
    Ok(DONE)
}

/* ── collections ─────────────────────────────────────────────────────────── */

const MOST_OWN: i64 = 30;
const MOST_BOOKS: i64 = 500;

#[derive(Serialize)]
struct Collections {
    collections: Vec<library::Collection>,
}

async fn collections(ctx: Ctx, (): ()) -> Result<Json<Collections>, Fail> {
    let viewer = ctx.member().map(|user| user.id.as_str());
    Ok(Json(Collections { collections: library::collections(&ctx, viewer).await? }))
}

/// `logAdminAction`: what an admin did to a collection. It never fails the request.
async fn audit(ctx: &Ctx, action: &str, target: &str, detail: Option<String>) {
    let Some(admin) = ctx.member().filter(|user| user.is_admin) else { return };
    let sql = r#"insert into admin_audit_log (id, "adminId", action, "targetType", "targetId", detail)
        values ($1, $2, $3, 'LibraryCollection', $4, $5)"#;
    let (row, detail) = (id::cuid(), detail.map(|detail| sliced(&detail, 500)));
    let args: [&dyn Arg; 5] = [&row, &admin.id, &action, &target, &detail];
    if let Err(error) = ctx.db.all("adminAuditLog.create", sql, &args).await {
        eprintln!("[audit] failed to log action: {error:?}");
    }
}

/// A field of a body that the handler reads by hand. A body of `null` breaks it, as it does Node's.
fn loose<'a>(body: &'a Value, name: &str) -> Result<Option<&'a Value>, Fail> {
    if body.is_null() { Err(Fail::broke("the body is null")) } else { Ok(body.get(name)) }
}

/// `validateCollectionFields`: the title and the description as they are stored.
fn fields(title: &str, description: &str) -> Result<(String, String), &'static str> {
    let (title, description) = (js::trim(title), js::trim(description));
    if title.is_empty() {
        Err("A title is required.")
    } else if js::len(title) > 120 {
        Err("Title must be 120 characters or fewer.")
    } else if js::len(description) > 500 {
        Err("Description must be 500 characters or fewer.")
    } else {
        Ok((title.to_owned(), description.to_owned()))
    }
}

/// `slugifyTitle`.
fn slugify(title: &str) -> String {
    let lower = title.to_lowercase();
    let words = lower.split(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit())).filter(|w| !w.is_empty());
    let slug = words.collect::<Vec<_>>().join("-");
    if slug.is_empty() { "book".to_owned() } else { slug }
}

async fn taken(ctx: &Ctx, slug: &str) -> Result<bool, Fail> {
    let sql = "select 1 from library_collection where slug = $1";
    Ok(ctx.db.one("libraryCollection.slug", sql, &[&slug]).await?.is_some())
}

async fn free_slug(ctx: &Ctx, root: String) -> Result<String, Fail> {
    if !taken(ctx, &root).await? {
        return Ok(root);
    }
    for n in 2..10_000 {
        let candidate = format!("{root}-{n}");
        if !taken(ctx, &candidate).await? {
            return Ok(candidate);
        }
    }
    Ok(format!("{root}-{}", At::now().0))
}

#[derive(Serialize)]
struct Created {
    id: String,
    slug: String,
}

async fn create(ctx: Ctx, body: Value) -> Result<Reply, Fail> {
    let Some(me) = ctx.member().map(|user| user.id.clone()) else { return refuse(401, "You must be signed in.") };
    let limit = Limit::new("library-collection", 20.0, 10 * 60_000);
    if ctx.limiter.check_here(&limit, &ctx.ip()).is_some() {
        return refuse(429, "Too many requests. Try again later.");
    }
    let title = match loose(&body, "title")? {
        Some(Value::Object(fields)) if fields.iter().any(|(name, _)| name == "toString") => {
            return Err(Fail::broke("a title that is no text"));
        }
        Some(value) if !value.is_null() => library::string(value),
        _ => String::new(),
    };
    let description = loose(&body, "description")?.and_then(Value::as_str).unwrap_or_default();
    let (title, description) = match self::fields(&title, description) {
        Ok(fields) => fields,
        Err(error) => return refuse(422, error),
    };
    if !ctx.is_admin() {
        let sql = r#"select count(*) from library_collection where "ownerUserId" = $1"#;
        let row = ctx.db.one("libraryCollection.ownCount", sql, &[&me]).await?;
        if row.map_or(Ok(0), |row| row.try_get::<_, i64>(0))? >= MOST_OWN {
            return refuse(429, "You've reached the limit of 30 collections.");
        }
    }
    let last = "select coalesce(max(position), 0) from library_collection";
    let sql = r#"insert into library_collection (id, slug, title, description, "ownerUserId", official, position,
            "updatedAt") values ($1, $2, $3, $4, $5, $6, $7, $8)"#;
    let (row, official, now) = (id::cuid(), ctx.is_admin(), At::now());
    let mut tries = 0;
    let slug = loop {
        let (slug, max) = tokio::try_join!(free_slug(&ctx, slugify(&title)), async {
            ctx.db.one("libraryCollection.last", last, &[]).await
        })?;
        let position = max.map_or(Ok(0), |row| row.try_get::<_, i32>(0))? + 1;
        let args: [&dyn Arg; 8] = [&row, &slug, &title, &description, &me, &official, &position, &now];
        match ctx.db.all("libraryCollection.create", sql, &args).await {
            Ok(_) => break slug,
            // Another one took the name between the look and the insert.
            Err(fail) if fail.is_unique_violation() && tries < 3 => tries += 1,
            Err(fail) => return Err(fail),
        }
    };
    audit(&ctx, "library.collection.create", &row, Some(title)).await;
    Ok(Reply::json(&Created { id: row, slug })?.status(StatusCode::CREATED))
}

/// `isSafeLibraryId`.
fn collection_id(ctx: &Ctx) -> Result<&str, Fail> {
    let id = ctx.param("id");
    let safe = !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    if safe { Ok(id) } else { refuse(404, "Not found.") }
}

/// `requireManageable`: the collection is theirs, or they are an admin.
async fn manageable(ctx: &Ctx, id: &str) -> Result<(), Fail> {
    let Some(viewer) = ctx.member() else { return refuse(401, "You must be signed in.") };
    let sql = r#"select "ownerUserId" from library_collection where id = $1"#;
    let Some(row) = ctx.db.one("libraryCollection.owner", sql, &[&id]).await? else {
        return refuse(404, "Collection not found.");
    };
    let owner: Option<String> = row.try_get(0)?;
    if !viewer.is_admin && owner.as_deref() != Some(viewer.id.as_str()) {
        return refuse(403, "You can only edit your own collections.");
    }
    Ok(())
}

#[derive(Serialize)]
struct Updated {
    ok: bool,
    slug: String,
}

async fn update(ctx: Ctx, body: Value) -> Result<Json<Updated>, Fail> {
    let id = collection_id(&ctx)?;
    let title = loose(&body, "title")?.and_then(Value::as_str);
    let description = loose(&body, "description")?.and_then(Value::as_str);
    manageable(&ctx, id).await?;
    let mut new_title = None;
    let mut new_description = None;
    if title.is_some() || description.is_some() {
        let checked = fields(title.unwrap_or("placeholder"), description.unwrap_or_default());
        if title.is_some() {
            match &checked {
                Ok((title, _)) => new_title = Some(title.clone()),
                Err(error) => return refuse(422, error),
            }
        }
        if let Some(description) = description {
            if let Err(error) = &checked
                && title.is_none()
            {
                return refuse(422, error);
            }
            new_description = Some(js::trim(description).to_owned());
        }
    }
    let changed: Vec<&str> = [new_title.as_ref().map(|_| "title"), new_description.as_ref().map(|_| "description")]
        .into_iter()
        .flatten()
        .collect();
    if changed.is_empty() {
        return refuse(400, "Nothing to update.");
    }
    let sql = r#"update library_collection set title = coalesce($2, title), description = coalesce($3, description),
            "updatedAt" = $4 where id = $1 returning slug"#;
    let now = At::now();
    let args: [&dyn Arg; 4] = [&id, &new_title, &new_description, &now];
    let Some(row) = ctx.db.one("libraryCollection.update", sql, &args).await? else {
        return Err(Fail::broke("the collection went away"));
    };
    let slug = row.try_get(0)?;
    audit(&ctx, "library.collection.update", id, Some(changed.join(","))).await;
    Ok(Json(Updated { ok: true, slug }))
}

async fn remove(ctx: Ctx, (): ()) -> Result<Json<Done>, Fail> {
    let id = collection_id(&ctx)?;
    manageable(&ctx, id).await?;
    let sql = "delete from library_collection where id = $1 returning 1";
    if ctx.db.one("libraryCollection.delete", sql, &[&id]).await?.is_none() {
        return Err(Fail::broke("the collection went away"));
    }
    audit(&ctx, "library.collection.delete", id, None).await;
    Ok(DONE)
}

/// The `bookSlug` of a body, refused when there is none.
fn book_slug(body: &Value) -> Result<&str, Fail> {
    match body.get("bookSlug").and_then(Value::as_str) {
        Some(slug) if !slug.is_empty() => Ok(slug),
        _ => refuse(400, "No book specified."),
    }
}

async fn add_item(ctx: Ctx, body: Value) -> Result<Json<Done>, Fail> {
    let id = collection_id(&ctx)?;
    let slug = book_slug(&body)?;
    manageable(&ctx, id).await?;
    // An admin adds any book that is there, a member their own uploads.
    let sql = r#"select "uploadedByUserId" from library_document where slug = $1"#;
    let book = ctx.db.one("libraryDocument.uploader", sql, &[&slug]).await?;
    let uploader: Option<String> = book.as_ref().map(|row| row.try_get(0)).transpose()?.flatten();
    let me = ctx.member().map(|user| user.id.as_str());
    if book.is_none() || !(ctx.is_admin() || uploader.as_deref() == me) {
        return refuse(403, "You can only add your own books to a collection.");
    }
    let sql = r#"select count(*), coalesce(max(position), 0) from library_collection_item where "collectionId" = $1"#;
    let row = ctx.db.one("libraryCollectionItem.count", sql, &[&id]).await?;
    let (count, max): (i64, i32) = match &row {
        Some(row) => (row.try_get(0)?, row.try_get(1)?),
        None => (0, 0),
    };
    if count >= MOST_BOOKS {
        return refuse(429, "A collection can hold at most 500 books.");
    }
    let sql = r#"insert into library_collection_item (id, "collectionId", "bookSlug", position) values ($1, $2, $3, $4)
        on conflict ("collectionId", "bookSlug") do nothing"#;
    let (row, position) = (id::cuid(), max + 1);
    let args: [&dyn Arg; 4] = [&row, &id, &slug, &position];
    ctx.db.all("libraryCollectionItem.add", sql, &args).await?;
    audit(&ctx, "library.collection.add-item", id, Some(slug.to_owned())).await;
    Ok(DONE)
}

async fn remove_item(ctx: Ctx, body: Value) -> Result<Json<Done>, Fail> {
    let id = collection_id(&ctx)?;
    let slug = book_slug(&body)?;
    manageable(&ctx, id).await?;
    let sql = r#"delete from library_collection_item where "collectionId" = $1 and "bookSlug" = $2"#;
    if let Err(error) = ctx.db.all("libraryCollectionItem.remove", sql, &[&id, &slug]).await {
        eprintln!("[api] a book not taken out of a collection: {error:?}");
    }
    audit(&ctx, "library.collection.remove-item", id, Some(slug.to_owned())).await;
    Ok(DONE)
}

async fn reorder(ctx: Ctx, body: Value) -> Result<Json<Done>, Fail> {
    let id = collection_id(&ctx)?;
    let slugs: Vec<String> = loose(&body, "slugs")?
        .and_then(Value::as_array)
        .unwrap_or_default()
        .iter()
        .filter_map(|slug| slug.as_str().map(str::to_owned))
        .collect();
    if slugs.is_empty() || slugs.len() > 5000 {
        return refuse(400, "Invalid order.");
    }
    manageable(&ctx, id).await?;
    // Each takes its place in the list, the last where it is named twice.
    let sql = r#"update library_collection_item i set position = s.place from (
            select slug, (max(n) - 1)::int as place from unnest($2) with ordinality as t(slug, n) group by slug) s
        where i."collectionId" = $1 and i."bookSlug" = s.slug"#;
    let args: [&dyn Arg; 2] = [&id, &slugs];
    ctx.db.all("libraryCollectionItem.reorder", sql, &args).await?;
    audit(&ctx, "library.collection.reorder", id, Some(format!("{} books", slugs.len()))).await;
    Ok(DONE)
}
