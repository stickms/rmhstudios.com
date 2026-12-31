//! The `GET`s that send a stored file. Those anybody may have are here: pictures, sounds, videos. `library` has the
//! books and their covers, `private` what only one reader may have, `assets` the games' files.

mod assets;
mod library;
mod private;
mod variants;

use bytes::Bytes;
use http::{Method, header};

use crate::endpoint::{Ctx, Endpoint, Query, Who, endpoint};
use crate::fail::Fail;
use crate::limit::{Limit, READ};
use crate::reply::Reply;
use crate::storage::{ByteRange, ObjectStream, keys};
use crate::stream;

const IMMUTABLE: &str = "public, max-age=31536000, immutable";
/// What Node's server says of an answer that says nothing of who may keep it. An endpoint that is a file of routes in
/// Node says it itself, so that no `Vary: Cookie` is added that Node's answer has not.
const NOT_KEPT: &str = "private, no-store";
const PLAIN: &str = "text/plain;charset=UTF-8";

pub fn endpoints() -> Vec<Endpoint> {
    let mut all = vec![
        endpoint(Method::GET, "/api/albums/asset/$", album).for_whom(Who::Unasked),
        endpoint(Method::GET, "/api/builds/cover/$file", build_cover).for_whom(Who::Unasked),
        endpoint(Method::GET, "/api/feed/image/$filename", feed_image).for_whom(Who::Unasked),
        endpoint(Method::GET, "/api/personas/avatar/$filename", persona_avatar).for_whom(Who::Unasked),
        endpoint(Method::GET, "/api/profile/avatar/$filename", avatar).for_whom(Who::Unasked),
        endpoint(Method::GET, "/api/profile/banner/$filename", banner).for_whom(Who::Unasked),
        endpoint(Method::GET, "/api/vibe/thumb/$slug", vibe_thumb).for_whom(Who::Unasked),
        endpoint(Method::GET, "/api/blog/media/$filename", blog_media).for_whom(Who::Unasked),
        endpoint(Method::GET, "/api/admin/curated-builds/image/$filename", curated_build)
            .for_whom(Who::Unasked)
            .limit(Limit::new("curated-build-image", 300.0, 60_000).saying("Rate limited")),
        endpoint(Method::GET, "/api/stamps/image/$filename", stamp).for_whom(Who::Unasked).limit(READ),
        endpoint(Method::GET, "/api/studio/challenges/audio/$filename", challenge_audio)
            .for_whom(Who::Unasked)
            .limit(READ),
    ];
    all.extend(library::endpoints());
    all.extend(private::endpoints());
    all.extend(assets::endpoints());
    all
}

/// `new Response(text, { status })`.
fn text(status: u16, body: &'static str) -> Reply {
    let mut reply = Reply::empty(status).header(header::CONTENT_TYPE, PLAIN);
    reply.body = Bytes::from_static(body.as_bytes());
    reply
}

/// The same from a file of routes (`NOT_KEPT`).
fn refused(status: u16, body: &'static str) -> Reply {
    text(status, body).header(header::CACHE_CONTROL, NOT_KEPT)
}

/// A whole file.
fn whole(body: Bytes, content_type: &str, cache: &str) -> Reply {
    let mut reply = Reply::empty(200).header(header::CONTENT_TYPE, content_type).header(header::CACHE_CONTROL, cache);
    reply.body = body;
    reply
}

/// An object, or a part of it, sent as it is read. `head` says what else there is to say.
fn streamed(head: Reply, object: ObjectStream) -> Reply {
    let mut head = head.header(header::CONTENT_LENGTH, &object.length.to_string());
    if let Some((start, end, total)) = object.range {
        head.status = http::StatusCode::PARTIAL_CONTENT;
        head = head.header(header::CONTENT_RANGE, &format!("bytes {start}-{end}/{total}"));
    }
    stream::file(head, object.body)
}

/// `/^bytes=(\d*)-(\d*)$/` of the trimmed header: the two numbers, either of which may be missing.
fn byte_range(header: &str) -> Option<(Option<f64>, Option<f64>)> {
    let (start, end) = crate::js::trim(header).strip_prefix("bytes=")?.split_once('-')?;
    let number = |digits: &str| {
        let all = digits.bytes().all(|b| b.is_ascii_digit());
        all.then(|| digits.parse::<f64>().ok())
    };
    Some((number(start)?, number(end)?))
}

/// The kept object's own type, else the one its name says.
fn or_named(content_type: String, name: &str) -> String {
    if content_type.is_empty() { keys::content_type(name).to_owned() } else { content_type }
}

/// `params._splat`. One written with `%` is Node's to read: its router decodes it in a way of its own.
fn splat(ctx: &Ctx) -> Result<&str, Fail> {
    let path = ctx.param("_splat");
    if path.contains('%') { Err(Fail::Node) } else { Ok(path) }
}

async fn album(ctx: Ctx, query: Query) -> Result<Reply, Fail> {
    // Whatever fails is a 404, as Node's route catches it.
    match album_asset(&ctx, &query).await {
        Err(Fail::Node) => Err(Fail::Node),
        done => Ok(done.unwrap_or_else(|_| refused(404, "Not Found"))),
    }
}

async fn album_asset(ctx: &Ctx, query: &Query) -> Result<Reply, Fail> {
    let missing = || refused(404, "Not Found");
    // What no decoder reads is Node's router's to answer.
    let Some(suffix) = crate::js::decode_component(ctx.param("_splat")) else { return Err(Fail::Node) };
    if !keys::is_safe_album_path(&suffix) {
        return Ok(missing());
    }
    let key = format!("{}{suffix}", keys::ALBUMS);
    let named = keys::content_type(&suffix);

    if named.starts_with("image/")
        && let Some(asked) = variants::Asked::of(query)
    {
        let limit = Limit::new("album-asset-variant", 60.0, 60_000);
        if let Some(over) = ctx.limiter.check(&limit, &crate::client_ip::limited(&ctx.ip())).await {
            return Ok(over.header(header::CACHE_CONTROL, NOT_KEPT));
        }
        let want = asked.want(ctx.header("accept").as_deref());
        return Ok(match variant(ctx, &format!("album|{key}"), &key, want).await {
            Ok(Some(made)) => whole(made.data, made.content_type, IMMUTABLE).header(header::VARY, "Accept"),
            Err(variants::Failed::Busy) => variants::busy(),
            Ok(None) | Err(variants::Failed::Broke(_)) => missing(),
        });
    }

    let head = |content_type: &str| {
        Reply::empty(200)
            .header(header::CONTENT_TYPE, content_type)
            .header(header::ACCEPT_RANGES, "bytes")
            .header(header::CACHE_CONTROL, IMMUTABLE)
    };
    // `parseRange`: what is no range is ignored.
    let range = ctx.header("range").as_deref().and_then(byte_range).and_then(|(start, end)| match (start, end) {
        (None, Some(last)) => (last > 0.0 && last.is_finite()).then_some(ByteRange::Last(last as u64)),
        (Some(start), end) => {
            let fine = start.is_finite() && end.is_none_or(|end| end.is_finite() && end >= start);
            fine.then_some(ByteRange::From(start as u64, end.map(|end| end as u64)))
        }
        (None, None) => None,
    });
    if let Some(range) = range {
        if let Some(part) = ctx.storage.open(&key, Some(range)).await?
            && part.range.is_some()
        {
            return Ok(streamed(head(&part.content_type), part));
        }
        if let ByteRange::From(start, _) = range
            && let Some(total) = ctx.storage.size(&key).await
            && start >= total
        {
            return Ok(refused(416, "Range Not Satisfiable")
                .header(header::CONTENT_RANGE, &format!("bytes */{total}"))
                .header(header::ACCEPT_RANGES, "bytes"));
        }
    }
    if let Some(object) = ctx.storage.open(&key, None).await? {
        return Ok(streamed(head(&object.content_type), object));
    }
    // Kept compressed, which only small text is.
    let Some(object) = ctx.storage.get(&key).await? else { return Ok(missing()) };
    Ok(whole(object.body, &or_named(object.content_type, &suffix), IMMUTABLE))
}

/// A picture of the store made as `want` has it.
async fn variant(
    ctx: &Ctx,
    source: &str,
    key: &str,
    want: crate::picture::Want,
) -> Result<Option<variants::Made>, variants::Failed> {
    variants::get(source, want, || async {
        let object = ctx.storage.get(key).await.map_err(|error| format!("{error:?}"))?;
        Ok(object.map(|object| object.body))
    })
    .await
}

/// A kept file as it is, else `missing`, which also answers when the store cannot be asked.
async fn plain(ctx: &Ctx, key: &str, name: &str, fallback: &str, missing: &'static str) -> Result<Reply, Fail> {
    Ok(match ctx.storage.get(key).await {
        Ok(Some(object)) => {
            let content_type = if object.content_type.is_empty() {
                if fallback.is_empty() { keys::content_type(name) } else { fallback }.to_owned()
            } else {
                object.content_type
            };
            whole(object.body, &content_type, IMMUTABLE)
        }
        _ => refused(404, missing),
    })
}

async fn build_cover(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let file = ctx.param("file");
    // `/^[A-Za-z0-9._-]+\.webp$/`: something before the ending.
    if !keys::is_safe_filename(file) || file.len() <= 5 || !file.ends_with(".webp") {
        return Ok(refused(404, "Not found"));
    }
    plain(&ctx, &format!("{}{file}", keys::BUILD_COVERS), file, "image/webp", "Not found").await
}

async fn feed_image(ctx: Ctx, query: Query) -> Result<Reply, Fail> {
    let name = ctx.param("filename");
    if !keys::is_safe_filename(name) {
        return Ok(refused(404, "Not Found"));
    }
    let key = format!("{}{name}", keys::FEED_IMAGES);
    let Some(asked) = variants::Asked::of(&query) else {
        return plain(&ctx, &key, name, "", "Not Found").await;
    };
    let want = asked.want(ctx.header("accept").as_deref());
    Ok(match variant(&ctx, &format!("feed|{key}"), &key, want).await {
        Ok(Some(made)) => whole(made.data, made.content_type, IMMUTABLE)
            .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
            .header(header::VARY, "Accept"),
        Err(variants::Failed::Busy) => variants::busy(),
        Ok(None) | Err(variants::Failed::Broke(_)) => refused(404, "Not Found"),
    })
}

async fn persona_avatar(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let name = ctx.param("filename");
    if !keys::is_safe_filename(name) {
        return Ok(refused(404, "Not Found"));
    }
    plain(&ctx, &format!("{}{name}", keys::PERSONA_AVATARS), name, "", "Not Found").await
}

async fn banner(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let name = ctx.param("filename");
    if !keys::is_safe_filename(name) {
        return Ok(refused(404, "Not found"));
    }
    plain(&ctx, &format!("{}{name}", keys::USER_BANNERS), name, "", "Not found").await
}

async fn vibe_thumb(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let slug = ctx.param("slug");
    if !keys::is_safe_filename(slug) {
        return Ok(refused(404, "Not found"));
    }
    let name = format!("{slug}.webp");
    plain(&ctx, &format!("{}{name}", keys::VIBE_THUMBS), &name, "image/webp", "Not found").await
}

/// A member's picture, else the one of who has none: no miss and no failure shows a broken picture.
async fn avatar(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let name = ctx.param("filename");
    if keys::is_safe_filename(name)
        && let Ok(Some(object)) = ctx.storage.get(&format!("{}{name}", keys::USER_AVATARS)).await
    {
        return Ok(whole(object.body, &or_named(object.content_type, name), IMMUTABLE));
    }
    const PATH: &str = "/images/social/default_avatar.png";
    let hour = "public, max-age=3600";
    Ok(match tokio::fs::read(format!("public{PATH}")).await {
        Ok(body) => whole(body.into(), "image/png", hour),
        Err(_) => Reply::empty(302).header(header::LOCATION, PATH).header(header::CACHE_CONTROL, hour),
    })
}

/// Ranges are answered because Safari plays no video whose source cannot.
async fn blog_media(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let name = ctx.param("filename");
    if !keys::is_safe_filename(name) {
        return Ok(text(404, "Not Found"));
    }
    let key = format!("{}{name}", keys::BLOG_MEDIA);
    let head = |content_type: &str| {
        Reply::empty(200)
            .header(header::ACCEPT_RANGES, "bytes")
            .header(header::CACHE_CONTROL, IMMUTABLE)
            .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
            .header(header::CONTENT_TYPE, content_type)
    };
    if let Some((start, end)) = ctx.header("range").as_deref().and_then(byte_range)
        && (start.is_some() || end.is_some())
    {
        let Some(total) = ctx.storage.size(&key).await else { return Ok(text(404, "Not Found")) };
        let size = total as f64;
        // `bytes=-N` is the last N bytes.
        let first = start.unwrap_or_else(|| (size - end.unwrap_or(0.0)).max(0.0));
        let last = match (start, end) {
            (Some(_), Some(end)) => end.min(size - 1.0),
            _ => size - 1.0,
        };
        if !first.is_finite() || first > last || first >= size {
            return Ok(Reply::empty(416).header(header::CONTENT_RANGE, &format!("bytes */{total}")));
        }
        let range = ByteRange::From(first as u64, Some(last as u64));
        if let Some(part) = ctx.storage.open(&key, Some(range)).await? {
            return Ok(streamed(head(&or_named(part.content_type.clone(), name)), part));
        }
    }
    if let Some(object) = ctx.storage.open(&key, None).await? {
        return Ok(streamed(head(&or_named(object.content_type.clone(), name)), object));
    }
    let Some(object) = ctx.storage.get(&key).await? else { return Ok(text(404, "Not Found")) };
    let mut reply = head(&or_named(object.content_type, name));
    reply.body = object.body;
    Ok(reply)
}

async fn curated_build(ctx: Ctx, query: Query) -> Result<Reply, Fail> {
    let name = ctx.param("filename");
    if !keys::is_safe_filename(name) {
        return Ok(Reply::error(400, "Invalid filename"));
    }
    // The store, then where thumbnails were kept on disk before it.
    let read = || async {
        let stored = ctx.storage.get(&format!("{}{name}", keys::CURATED_BUILDS)).await?;
        Ok::<_, Fail>(match stored {
            Some(object) => Some(object.body),
            None => tokio::fs::read(format!("db/builds/{name}")).await.ok().map(Bytes::from),
        })
    };
    let missing = || Reply::error(404, "File not found");
    let Some(asked) = variants::Asked::of(&query) else {
        let Some(body) = read().await? else { return Ok(missing()) };
        return Ok(whole(body, keys::content_type(name), IMMUTABLE).header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*"));
    };
    let mut want = asked.want(ctx.header("accept").as_deref());
    // Stored thumbnails are no larger, so a larger size is the same picture.
    want.width = want.width.map(|side| side.min(1280));
    want.height = want.height.map(|side| side.min(1280));
    let load = || async { read().await.map_err(|error| format!("{error:?}")) };
    match variants::get(&format!("curated-build|{name}"), want, load).await {
        Ok(Some(made)) => Ok(whole(made.data, made.content_type, IMMUTABLE)
            .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
            .header(header::VARY, "Accept")),
        Ok(None) => Ok(missing()),
        Err(variants::Failed::Busy) => Ok(variants::busy()),
        Err(variants::Failed::Broke(why)) => Err(Fail::broke(why)),
    }
}

async fn stamp(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let name = ctx.param("filename");
    if !keys::is_safe_filename(name) || !name.ends_with(".webp") {
        return Ok(text(404, "Not found"));
    }
    let Some(object) = ctx.storage.get(&format!("profile-stamps/{name}")).await? else {
        return Ok(text(404, "Not found"));
    };
    Ok(whole(object.body, "image/webp", IMMUTABLE).header(header::X_CONTENT_TYPE_OPTIONS, "nosniff"))
}

/// A sample or an entry of a studio challenge.
async fn challenge_audio(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let name = ctx.param("filename");
    let content_type = match name.rsplit('.').next().unwrap_or_default() {
        "wav" => Some("audio/wav"),
        "mp3" => Some("audio/mpeg"),
        "ogg" => Some("audio/ogg"),
        "webm" => Some("audio/webm"),
        "m4a" => Some("audio/mp4"),
        _ => None,
    };
    let Some(content_type) = content_type.filter(|_| keys::is_safe_filename(name)) else {
        return Ok(text(404, "Not found"));
    };
    let Some(object) = ctx.storage.get(&format!("studio-challenge/{name}")).await? else {
        return Ok(text(404, "Not found"));
    };
    let length = object.body.len().to_string();
    Ok(whole(object.body, content_type, IMMUTABLE)
        .header(header::CONTENT_LENGTH, &length)
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff"))
}
