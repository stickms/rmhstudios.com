//! A book's file and cover (`app/routes/api/library/file/$id.ts`, `lib/library/api/library.cover.$id.server.ts`).
//!
//! **A book is sent only while its row is there and not hidden**, which is asked on every request and before anything
//! is taken from memory. A cover is anybody's by its id, as Node has it.

use std::io::Read;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::time::Duration;

use bytes::Bytes;
use http::{Method, header};
use http_body_util::BodyExt;
use tokio::sync::Semaphore;

use super::{IMMUTABLE, NOT_KEPT, byte_range, refused, streamed, text, variants, whole};
use crate::cache::Lru;
use crate::endpoint::{Ctx, Endpoint, Query, Who, endpoint};
use crate::fail::Fail;
use crate::limit::Limit;
use crate::reply::Reply;
use crate::storage::{ByteRange, ObjectBody, ObjectStream};

/// `LIBRARY_PDF_MAX_BYTES_ADMIN`.
const MOST_BOOK: u64 = 64 * 1024 * 1024;
/// Reads of a whole book, for one address. Ranged reads of a plain one are cheap and not counted.
const FULL_READS: Limit = Limit::new("library-file-full", 30.0, 60_000);
const HOUR: Duration = Duration::from_secs(3600);

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/library/cover/$id", cover)
            .for_whom(Who::Unasked)
            .limit(Limit::new("library-cover", 600.0, 60_000).saying("Rate limited")),
        endpoint(Method::GET, "/api/library/file/$id", file).for_whom(Who::Unasked),
    ]
}

/// `isSafeLibraryId`.
fn is_safe_id(id: &str) -> bool {
    !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

async fn cover(ctx: Ctx, query: Query) -> Result<Reply, Fail> {
    // Whatever fails is a 404.
    Ok(book_cover(&ctx, &query).await.unwrap_or_else(|_| text(404, "Not Found")))
}

async fn book_cover(ctx: &Ctx, query: &Query) -> Result<Reply, Fail> {
    let id = ctx.param("id");
    if !is_safe_id(id) {
        return Ok(text(404, "Not Found"));
    }
    let key = format!("library/covers/{id}.jpg");
    if let Some(asked) = variants::Asked::of(query) {
        let want = asked.cover(ctx.header("accept").as_deref());
        return Ok(match super::variant(ctx, &format!("library-cover|{key}"), &key, want).await {
            Ok(Some(made)) => whole(made.data, made.content_type, IMMUTABLE)
                .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
                .header(header::VARY, "Accept"),
            Err(variants::Failed::Busy) => variants::busy(),
            Ok(None) | Err(variants::Failed::Broke(_)) => text(404, "Not Found"),
        });
    }
    let Some(object) = ctx.storage.get(&key).await? else { return Ok(text(404, "Not Found")) };
    let content_type = if object.content_type.is_empty() { "image/jpeg" } else { &object.content_type };
    let length = object.body.len().to_string();
    Ok(whole(object.body, content_type, IMMUTABLE).header(header::CONTENT_LENGTH, &length))
}

/// Where a book's bytes are, learned once and remembered.
#[derive(Clone)]
struct Layout {
    key: String,
    gzipped: bool,
    total: u64,
}

static LAYOUTS: LazyLock<Mutex<Lru>> = LazyLock::new(|| Mutex::new(Lru::new(2000, 4 << 20)));
/// Books that are kept gzipped, as they are read: a range of one cannot be asked of the store.
static INFLATED: LazyLock<Mutex<Lru>> = LazyLock::new(|| Mutex::new(Lru::new(8, 256 << 20)));
/// Books being inflated at once, each of which may be as large as a book may be.
static INFLATING: Semaphore = Semaphore::const_new(2);

fn recall<T: Clone + Send + Sync + 'static>(of: &Mutex<Lru>, id: &str) -> Option<T> {
    let value = of.lock().unwrap_or_else(PoisonError::into_inner).get(id)?;
    value.downcast::<T>().ok().map(|value| (*value).clone())
}

async fn collected(object: ObjectStream) -> Result<Bytes, Fail> {
    Ok(match object.body {
        ObjectBody::Whole(body) => body,
        ObjectBody::Coming(body) => {
            let read = tokio::time::timeout(Duration::from_secs(60), body.collect()).await;
            read.map_err(Fail::broke)?.map_err(Fail::broke)?.to_bytes()
        }
    })
}

fn is_gzipped(body: &[u8]) -> bool {
    body.starts_with(&[0x1f, 0x8b])
}

async fn probe(ctx: &Ctx, id: &str, candidates: &[String]) -> Result<Option<Layout>, Fail> {
    if let Some(known) = recall::<Layout>(&LAYOUTS, id) {
        return Ok(Some(known));
    }
    for key in candidates {
        let Some(head) = ctx.storage.open(key, Some(ByteRange::From(0, Some(1)))).await? else { continue };
        let Some((_, _, total)) = head.range else { continue };
        let layout = Layout { key: key.clone(), gzipped: is_gzipped(&collected(head).await?), total };
        let bytes = layout.key.len() + 64;
        LAYOUTS.lock().unwrap_or_else(PoisonError::into_inner).set(id, Arc::new(layout.clone()), HOUR, bytes);
        return Ok(Some(layout));
    }
    Ok(None)
}

/// `decompressStored`: None past `most`, and the bytes as they are when they are no gzip after all.
fn inflate(stored: Bytes, most: u64) -> Option<Bytes> {
    if !is_gzipped(&stored) {
        return Some(stored);
    }
    let mut out = Vec::new();
    let mut reader = flate2::read::MultiGzDecoder::new(&stored[..]).take(most + 1);
    match reader.read_to_end(&mut out) {
        Ok(_) if out.len() as u64 > most => None,
        Ok(_) => Some(out.into()),
        Err(_) => Some(stored),
    }
}

fn not_satisfiable(total: u64) -> Reply {
    refused(416, "Range Not Satisfiable")
        .header(header::CONTENT_RANGE, &format!("bytes */{total}"))
        .header(header::ACCEPT_RANGES, "bytes")
}

/// One charge for a request, however many ways it tries to read the whole book.
async fn charge(ctx: &Ctx, charged: &mut bool) -> Option<Reply> {
    if std::mem::replace(charged, true) {
        return None;
    }
    let over = ctx.limiter.check(&FULL_READS, &crate::client_ip::limited(&ctx.ip())).await;
    over.map(|over| over.header(header::CACHE_CONTROL, NOT_KEPT))
}

async fn file(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let id = ctx.param("id");
    if !is_safe_id(id) {
        return Ok(refused(404, "Not Found"));
    }
    Ok(match book(&ctx, id).await {
        Ok(reply) => reply,
        Err(error) => {
            crate::metrics::error("GET /api/library/file/$id", &format!("{error:?}"), None);
            refused(500, "Server Error")
        }
    })
}

async fn book(ctx: &Ctx, id: &str) -> Result<Reply, Fail> {
    let sql = r#"select format, "pdfKey", "sizeBytes", hidden from library_document where id = $1"#;
    let Some(row) = ctx.db.one("libraryDocument.file", sql, &[&id]).await? else {
        return Ok(refused(404, "Not Found"));
    };
    if row.try_get::<_, bool>(3)? {
        return Ok(refused(404, "Not Found"));
    }
    let epub = row.try_get::<_, Option<String>>(0)?.as_deref() == Some("epub");
    let recorded: Option<String> = row.try_get(1)?;
    let size: Option<i32> = row.try_get(2)?;
    let content_type = if epub { "application/epub+zip" } else { "application/pdf" };
    let pdf = format!("library/{id}.pdf");
    let (mine, other) = {
        let epub_key = format!("library/{id}.epub");
        if epub { (epub_key, pdf.clone()) } else { (pdf.clone(), epub_key) }
    };
    let mut candidates: Vec<String> = Vec::new();
    for key in recorded.into_iter().chain([mine, other, pdf]) {
        if !key.is_empty() && !candidates.contains(&key) {
            candidates.push(key);
        }
    }

    let range = ctx.header("range").as_deref().and_then(byte_range);
    // `bytes=-` is no range.
    let range = range.filter(|(start, end)| start.is_some() || end.is_some());
    let head = || {
        Reply::empty(200)
            .header(header::CONTENT_TYPE, content_type)
            .header(header::CONTENT_DISPOSITION, "inline")
            // An hour and not a year: a book can be taken down.
            .header(header::CACHE_CONTROL, "public, max-age=3600")
            .header(header::ACCEPT_RANGES, "bytes")
    };
    // The first and last byte asked of a book of `total`, where `most` bounds the last.
    let bounds = |(start, end): (Option<f64>, Option<f64>), total: u64| {
        let size = total as f64;
        let first = start.unwrap_or_else(|| (size - end.unwrap_or(0.0)).max(0.0));
        let last = match (start, end) {
            (Some(_), Some(end)) => end.min(size - 1.0),
            _ => size - 1.0,
        };
        (first.is_finite() && first <= last && first < size).then_some((first as u64, last as u64))
    };

    let mut charged = false;
    match range {
        Some(range) => {
            if let Some(layout) = probe(ctx, id, &candidates).await?.filter(|layout| !layout.gzipped) {
                let Some((first, last)) = bounds(range, layout.total) else {
                    return Ok(not_satisfiable(layout.total));
                };
                let asked = ByteRange::From(first, Some(last));
                if let Some(part) = ctx.storage.open(&layout.key, Some(asked)).await? {
                    return Ok(streamed(head(), part));
                }
            }
        }
        None => {
            if let Some(over) = charge(ctx, &mut charged).await {
                return Ok(over);
            }
            if let Some(layout) = probe(ctx, id, &candidates).await?.filter(|layout| !layout.gzipped)
                && let Some(object) = ctx.storage.open(&layout.key, None).await?
            {
                return Ok(streamed(head(), object));
            }
        }
    }

    let body = match recall::<Bytes>(&INFLATED, id) {
        Some(body) => body,
        None => {
            if let Some(over) = charge(ctx, &mut charged).await {
                return Ok(over);
            }
            let _turn = INFLATING.acquire().await.map_err(Fail::broke)?;
            let mut stored = None;
            for key in &candidates {
                if let Some(object) = ctx.storage.get(key).await? {
                    stored = Some(object.body);
                    break;
                }
            }
            let Some(stored) = stored else { return Ok(refused(404, "Not Found")) };
            let gzipped = is_gzipped(&stored);
            let most = MOST_BOOK.max(size.map_or(0, |size| u64::try_from(size).unwrap_or(0)));
            let body = tokio::task::spawn_blocking(move || inflate(stored, most)).await.map_err(Fail::broke)?;
            let Some(body) = body else {
                return Err(Fail::broke(format!("library file {id} inflates past {most} bytes")));
            };
            if gzipped {
                let bytes = body.len();
                INFLATED.lock().unwrap_or_else(PoisonError::into_inner).set(id, Arc::new(body.clone()), HOUR, bytes);
            }
            body
        }
    };
    let total = body.len() as u64;
    let mut reply = head();
    reply.body = match range {
        Some(range) => {
            let Some((first, last)) = bounds(range, total) else { return Ok(not_satisfiable(total)) };
            reply.status = http::StatusCode::PARTIAL_CONTENT;
            reply = reply.header(header::CONTENT_RANGE, &format!("bytes {first}-{last}/{total}"));
            body.slice(first as usize..=last as usize)
        }
        None => body,
    };
    let length = reply.body.len().to_string();
    Ok(reply.header(header::CONTENT_LENGTH, &length))
}
