//! The endpoints that take a file (`lib/admin/api`, `lib/creator/api`, `lib/library`, `lib/emoji`, `lib/builds`):
//! pictures and clips of the blog and the curated builds, the audio of a studio challenge, a library book, an emoji of
//! a pack and a picture of a user build.
//!
//! Album slides and Slice It songs stay with Node: sharp reads AVIF and TIFF, which nothing here does, and a song is
//! decoded, encoded anew and queued for charting.

use std::io::Write;
use std::sync::LazyLock;
use std::time::Duration;

use bytes::Bytes;
use flate2::Compression;
use flate2::write::GzEncoder;
use http::{Method, Request, StatusCode, header};
use http_body_util::Full;
use serde::Serialize;

use crate::endpoint::{Ctx, Endpoint, Who, endpoint};
use crate::entitle;
use crate::fail::Fail;
use crate::js::{self, At};
use crate::limit::{Limit, Limiter, UPLOAD, WRITE};
use crate::media::{self, Stored};
use crate::multipart::{Form, Part};
use crate::picture::{self, Want};
use crate::reply::{Json, Reply};
use crate::storage::keys;
use crate::{id, outbound, sniff};

const MB: usize = 1024 * 1024;

const CURATED_MOST: usize = 5 * MB;
const BLOG_IMAGE_MOST: usize = 10 * MB;
const BLOG_VIDEO_MOST: usize = 100 * MB;
const CHALLENGE_AUDIO_MOST: usize = 8 * MB;
const ITEM_MOST: usize = 256 * 1024;
const COVER_MOST: usize = 2 * MB;
const BOOK_MOST_ADMIN: usize = 64 * MB;
const BOOK_MOST_MEMBER: usize = 10 * MB;

/// `rateLimit()` inside a handler (`lib/rate-limit.ts`), which Node counts in the process and not in Redis.
static OWN_LIMITS: LazyLock<Limiter> =
    LazyLock::new(|| Limiter::new(None, std::env::var("RATE_LIMIT_MULTIPLIER").ok().as_deref()));

pub fn endpoints() -> Vec<Endpoint> {
    // Where Node checks the declared length itself, `most_body` is wider, so that its own words are said.
    vec![
        endpoint(Method::POST, "/api/admin/curated-builds/image", curated_image)
            .for_whom(Who::Admin)
            .limit(UPLOAD)
            .most_body(32 * MB),
        endpoint(Method::POST, "/api/admin/blog/media", blog_media)
            .for_whom(Who::Admin)
            .limit(UPLOAD)
            .most_body(256 * MB),
        endpoint(Method::POST, "/api/admin/studio-challenges/upload", challenge_sample)
            .for_whom(Who::Admin)
            .limit(WRITE)
            .most_body(32 * MB),
        endpoint(Method::POST, "/api/studio/challenges/audio", challenge_audio)
            .limit(Limit::new("studio-challenge-audio", 6.0, 60_000))
            .most_body(32 * MB),
        endpoint(Method::POST, "/api/library/upload", library_book)
            .for_whom(Who::Anybody)
            .most_body(BOOK_MOST_ADMIN + COVER_MOST + 2 * MB)
            .body_for_members(),
        endpoint(Method::POST, "/api/emoji-packs/$slug/upload", pack_item)
            .feature(entitle::STICKER_PACKS)
            .limit(UPLOAD)
            .most_body(ITEM_MOST + 256 * 1024),
        endpoint(Method::POST, "/api/user-builds/$id/images", build_image)
            .limit(Limit::new("build-image", 20.0, 60_000).saying("Too many uploads. Try again later."))
            .most_body(media::BUILD.most_bytes + MB),
    ]
}

/// What `request.formData()` gives. None where it throws. An address-encoded body is a form too, one without files.
fn form_data(ctx: &Ctx, form: Form) -> Option<Form> {
    if form.0.is_some() {
        return Some(form);
    }
    let kind = ctx.header("content-type").unwrap_or_default().to_ascii_lowercase();
    kind.starts_with("application/x-www-form-urlencoded").then(|| Form(Some(Vec::new())))
}

/// The same where Node lets it throw.
fn whole_form(ctx: &Ctx, form: Form) -> Result<Form, Fail> {
    form_data(ctx, form).ok_or_else(|| Fail::broke("the body is no form"))
}

/// `Number(request.headers.get('content-length') ?? 0) > most`.
fn declares_more(ctx: &Ctx, most: usize) -> bool {
    let length = ctx.header("content-length").map_or(0.0, |length| js::number(&length));
    length.is_finite() && length > most as f64
}

/// `logAdminAction`: it never fails the request.
async fn log_admin(ctx: &Ctx, admin: &str, action: &str, target: &str, target_id: &str, detail: Option<&str>) {
    let sql = r#"insert into admin_audit_log (id, "adminId", action, "targetType", "targetId", detail)
        values ($1, $2, $3, $4, $5, $6)"#;
    let row = id::cuid();
    let detail = detail.map(|detail| js::head(detail, 500));
    let args: &[&dyn crate::db::Arg] = &[&row, &admin, &action, &target, &target_id, &detail];
    if let Err(error) = ctx.db.all("audit.create", sql, args).await {
        eprintln!("[audit] failed to log action: {error:?}");
    }
}

#[derive(Serialize)]
struct Image {
    image: String,
}

async fn curated_image(ctx: Ctx, form: Form) -> Result<Reply, Fail> {
    if declares_more(&ctx, CURATED_MOST + MB) {
        return Ok(Reply::error(413, "Upload too large."));
    }
    let form = whole_form(&ctx, form)?;
    let Some(file) = form.file("image") else { return Ok(Reply::error(400, "No file provided")) };
    if file.data.len() > CURATED_MOST {
        return Ok(Reply::error(400, "Image too large. Maximum size is 5 MB."));
    }
    if sniff::image_ext(&file.data).is_none() {
        return Ok(Reply::error(400, "Invalid image. Only PNG, JPEG, GIF, and WebP are allowed."));
    }
    let want = Want { width: Some(1280), height: Some(1280), quality: 82, upright: true, ..Want::default() };
    let made = picture::optimize(file.data.clone(), want).await.map_err(|why| Fail::broke(why.0))?;

    let name = format!("build-{}.webp", id::uuid_v4());
    ctx.storage.put(&format!("{}{name}", keys::CURATED_BUILDS), made.data, "image/webp").await?;

    let previous = form.text("oldImageUrl");
    let previous = previous.as_deref().and_then(|url| url.strip_prefix("/api/admin/curated-builds/image/"));
    // Only ever one of ours, and never what was just written.
    if let Some(previous) = previous.filter(|old| *old != name && keys::is_safe_filename(old)) {
        // A file left behind costs storage; the upload does not fail for it.
        let _ = ctx.storage.delete(&format!("{}{previous}", keys::CURATED_BUILDS)).await;
    }

    let me = ctx.me()?;
    log_admin(&ctx, &me.id, "curated-build.image-upload", "CuratedBuildImage", &name, None).await;
    Reply::json(&Image { image: format!("/api/admin/curated-builds/image/{name}") })
}

#[derive(Serialize)]
struct Media {
    url: String,
    kind: &'static str,
}

/// `detectVideoExt`: an MP4 or a MOV by its `ftyp` box, a WebM by its EBML head.
fn video_ext(data: &[u8]) -> Option<&'static str> {
    if data.len() >= 12 && &data[4..8] == b"ftyp" {
        return Some(if &data[8..12] == b"qt  " { ".mov" } else { ".mp4" });
    }
    data.starts_with(&[0x1a, 0x45, 0xdf, 0xa3]).then_some(".webm")
}

async fn blog_media(ctx: Ctx, form: Form) -> Result<Reply, Fail> {
    if declares_more(&ctx, BLOG_VIDEO_MOST + MB) {
        return Ok(Reply::error(413, "File too large."));
    }
    let form = whole_form(&ctx, form)?;
    let Some(file) = form.file("file") else { return Ok(Reply::error(400, "No file provided")) };
    if file.data.len() > BLOG_VIDEO_MOST {
        return Ok(Reply::error(413, "File too large."));
    }
    // `Date.now()` and eight random bytes: the uploaded name is never part of the key.
    let random_name = || format!("{}-{}", At::now().0, id::hex::<8>());
    let keep = async |name: String, data: Bytes, content_type: &str, kind: &'static str| {
        ctx.storage.put(&format!("{}{name}", keys::BLOG_MEDIA), data, content_type).await?;
        Reply::json(&Media { url: keys::blog_media_url(&ctx.build.cdn, &name), kind })
    };
    if let Some(ext) = video_ext(&file.data) {
        let name = format!("{}{ext}", random_name());
        let content_type = keys::content_type(&name);
        return keep(name, file.data.clone(), content_type, "video").await;
    }
    if file.data.len() > BLOG_IMAGE_MOST {
        return Ok(Reply::error(413, "Image too large. Maximum size is 10 MB."));
    }
    let Some(ext) = sniff::image_ext(&file.data) else {
        return Ok(Reply::error(400, "Invalid image. Only PNG, JPEG, GIF, and WebP are allowed."));
    };
    let gif = ext == ".gif";
    let want =
        Want { width: Some(2400), height: Some(2400), quality: 82, animated: gif, upright: !gif, ..Want::default() };
    match picture::optimize(file.data.clone(), want).await {
        Ok(made) => {
            let name = keys::with_dimensions(&format!("{}.webp", random_name()), made.width, made.height);
            keep(name, made.data, made.content_type, "image").await
        }
        Err(why) => {
            eprintln!("[blog-media] webp conversion failed, storing original: {}", why.0);
            let name = format!("{}{ext}", random_name());
            let content_type = keys::content_type(&name);
            keep(name, file.data.clone(), content_type, "image").await
        }
    }
}

/// `sniffChallengeAudio`: the extension and the content type.
fn challenge_container(data: &[u8]) -> Option<(&'static str, &'static str)> {
    if data.len() < 12 {
        return None;
    }
    if data.starts_with(b"RIFF") && &data[8..12] == b"WAVE" {
        return Some(("wav", "audio/wav"));
    }
    if data.starts_with(b"ID3") || (data[0] == 0xff && data[1] & 0xe0 == 0xe0 && data[1] & 0x06 != 0) {
        return Some(("mp3", "audio/mpeg"));
    }
    if data.starts_with(b"OggS") {
        return Some(("ogg", "audio/ogg"));
    }
    if data.starts_with(&[0x1a, 0x45, 0xdf, 0xa3]) {
        return Some(("webm", "audio/webm"));
    }
    (&data[4..8] == b"ftyp").then_some(("m4a", "audio/mp4"))
}

fn random_below_a_billion() -> u64 {
    let mut bytes = [0u8; 4];
    let _ = getrandom::fill(&mut bytes);
    u64::from(u32::from_le_bytes(bytes)) % 1_000_000_000
}

/// Both uploads of a challenge up to `saveChallengeAudio`: the key, which begins with the uploader's id.
async fn save_audio(ctx: &Ctx, form: Form) -> Result<String, Fail> {
    if declares_more(ctx, CHALLENGE_AUDIO_MOST + 64 * 1024) {
        return Err(Reply::error(413, "Keep audio under 8 MB.").into());
    }
    let Some(form) = form_data(ctx, form) else { return Err(Reply::error(400, "Invalid input").into()) };
    let Some(audio) = form.file("audio") else { return Err(Reply::error(400, "No file provided").into()) };
    if audio.data.len() > CHALLENGE_AUDIO_MOST {
        return Err(Reply::error(413, "Keep audio under 8 MB.").into());
    }
    let Some((ext, content_type)) = challenge_container(&audio.data) else {
        return Err(Reply::error(400, "Use a WAV, MP3, OGG, M4A or WebM file.").into());
    };
    let me = &ctx.me()?.id;
    let key = format!("studio-challenge/{me}-{}-{}.{ext}", At::now().0, random_below_a_billion());
    ctx.storage.put(&key, audio.data.clone(), content_type).await?;
    Ok(key)
}

#[derive(Serialize)]
struct Sample {
    key: String,
}

async fn challenge_sample(ctx: Ctx, form: Form) -> Result<Json<Sample>, Fail> {
    Ok(Json(Sample { key: save_audio(&ctx, form).await? }))
}

#[derive(Serialize)]
struct Entry {
    key: String,
    url: String,
}

async fn challenge_audio(ctx: Ctx, form: Form) -> Result<Json<Entry>, Fail> {
    let key = save_audio(&ctx, form).await?;
    let url = format!("/api/studio/challenges/audio/{}", js::encode_component(&key));
    Ok(Json(Entry { key, url }))
}

/// `validateBookBuffer` for a file that is not empty: `pdf` or `epub`, by its first bytes.
fn book_format(data: &[u8]) -> Option<&'static str> {
    const COMPRESSED: [&[u8]; 6] = [
        &[0x1f, 0x8b],
        &[0x42, 0x5a, 0x68],
        &[0xfd, 0x37, 0x7a, 0x58, 0x5a, 0x00],
        &[0x28, 0xb5, 0x2f, 0xfd],
        &[0x37, 0x7a, 0xbc, 0xaf, 0x27, 0x1c],
        &[0x04, 0x22, 0x4d, 0x18],
    ];
    if data.len() < 4 {
        return None;
    }
    let head = &data[..data.len().min(1024)];
    let holds = |what: &[u8]| head.windows(what.len()).any(|window| window == what);
    let zip = data.starts_with(&[0x50, 0x4b, 0x03, 0x04]);
    if !zip && !COMPRESSED.iter().any(|magic| data.starts_with(magic)) && holds(b"%PDF-") {
        return Some("pdf");
    }
    (zip && (holds(b"application/epub+zip") || holds(b"META-INF") || holds(b"mimetype"))).then_some("epub")
}

/// `slugifyTitle`.
fn slugify(title: &str) -> String {
    let lower = title.to_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit()))
        .filter(|word| !word.is_empty())
        .collect();
    if words.is_empty() { "book".to_owned() } else { words.join("-") }
}

/// `compressPdfForStorage`: gzip where that is smaller. The reader knows it by its first bytes.
async fn gzipped(data: Bytes) -> Result<Bytes, Fail> {
    tokio::task::spawn_blocking(move || {
        let mut encoder = GzEncoder::new(Vec::new(), Compression::best());
        match encoder.write_all(&data).and_then(|()| encoder.finish()) {
            Ok(small) if small.len() < data.len() => Bytes::from(small),
            _ => data,
        }
    })
    .await
    .map_err(Fail::broke)
}

/// `pingIndexNow`: told and forgotten.
fn ping_index_now(path: &str) {
    let Some(key) = std::env::var("INDEXNOW_KEY").ok().filter(|key| !key.is_empty()) else { return };
    let body = serde_json::json!({
        "host": "rmhstudios.com",
        "key": key,
        "keyLocation": format!("https://rmhstudios.com/{key}.txt"),
        "urlList": [format!("https://rmhstudios.com{path}")],
    });
    let request = Request::post("https://api.indexnow.org/indexnow")
        .header(header::CONTENT_TYPE, "application/json; charset=utf-8")
        .body(Full::new(body.to_string().into()));
    let Ok(request) = request else { return };
    tokio::spawn(async move {
        if let Ok(answer) = outbound::send(request, Duration::from_secs(5)).await
            && !answer.status().is_success()
        {
            eprintln!("IndexNow: {} for 1 url(s)", answer.status());
        }
    });
}

#[derive(Serialize)]
struct Book {
    slug: String,
    url: String,
}

/// What the form says of a book, as `String(form.get(name) ?? '')` reads it.
fn words(form: &Form, name: &str) -> String {
    match form.parts().iter().find(|part| part.name == name) {
        Some(part) if part.filename.is_some() => "[object File]".to_owned(),
        Some(part) => String::from_utf8_lossy(&part.data).into_owned(),
        None => String::new(),
    }
}

struct NewBook<'a> {
    id: &'a str,
    file: Bytes,
    format: &'static str,
    cover: Option<Bytes>,
    title: &'a str,
    description: &'a str,
    pages: f64,
    owner: &'a str,
    official: bool,
}

/// The end of `processLibraryUpload`: the slug, the objects and the row. The new slug.
async fn keep_book(ctx: &Ctx, book: NewBook<'_>) -> Result<String, Fail> {
    let base = slugify(book.title);
    let mut slug = base.clone();
    let mut n = 2;
    while ctx
        .db
        .one("libraryDocument.slug", "select 1 from library_document where slug = $1", &[&slug])
        .await?
        .is_some()
    {
        slug = format!("{base}-{n}");
        n += 1;
    }
    let id = book.id;
    let file_key = format!("library/{id}.{}", book.format);
    let cover_key = book.cover.as_ref().map(|_| format!("library/covers/{id}.jpg"));
    let size = i32::try_from(book.file.len()).map_err(Fail::broke)?;
    let content_type = if book.format == "epub" { "application/epub+zip" } else { "application/pdf" };
    let stored = gzipped(book.file).await?;
    ctx.storage.put(&file_key, stored, content_type).await?;
    if let (Some(cover), Some(key)) = (book.cover, &cover_key) {
        ctx.storage.put(key, cover, "image/jpeg").await?;
    }
    // `sanitizePages`.
    let pages = if book.pages.is_finite() && book.pages > 0.0 { book.pages.floor() } else { 0.0 };
    if pages > f64::from(i32::MAX) {
        return Err(Fail::broke("more pages than the column holds"));
    }
    let pages = pages as i32;
    let title = js::trim(book.title);
    let sql = r#"insert into library_document
        (id, slug, title, description, pages, format, "pdfKey", "coverKey", "sizeBytes", "uploadedByUserId", official)
        values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)"#;
    let args: &[&dyn crate::db::Arg] = &[
        &id,
        &slug,
        &title,
        &book.description,
        &pages,
        &book.format,
        &file_key,
        &cover_key,
        &size,
        &book.owner,
        &book.official,
    ];
    ctx.db.all("libraryDocument.create", sql, args).await?;
    Ok(slug)
}

async fn library_book(ctx: Ctx, form: Form) -> Result<Reply, Fail> {
    let Some(me) = ctx.member() else { return Ok(Reply::error(401, "You must be signed in to upload.")) };
    let (user, admin) = (me.id.as_str(), me.is_admin);

    let set = |name: &str| std::env::var(name).is_ok_and(|value| !value.is_empty());
    let durable = ["S3_BUCKET", "S3_ENDPOINT", "S3_ACCESS_KEY_ID", "S3_SECRET_ACCESS_KEY"].into_iter().all(set);
    if !durable && std::env::var("LIBRARY_ALLOW_LOCAL_STORAGE").as_deref() != Ok("true") {
        eprintln!("Library upload refused: object storage (S3_*) is not configured, uploads would not persist.");
        return Ok(Reply::error(
            503,
            "Uploads are disabled: durable object storage is not configured on the server. Set the S3_* environment variables (Cloudflare R2).",
        ));
    }
    if !admin {
        let limit =
            Limit::new("library-upload", 30.0, 10 * 60_000).saying("You've hit the upload limit. Try again later.");
        if let Some(refused) = OWN_LIMITS.check(&limit, &ctx.ip()).await {
            // Node's says when to come back and no more.
            let mut reply = Reply::error(429, limit.message);
            if let Some(wait) = refused.headers.get(header::RETRY_AFTER) {
                reply.headers.insert(header::RETRY_AFTER, wait.clone());
            }
            return Ok(reply);
        }
    }
    if declares_more(&ctx, BOOK_MOST_ADMIN + COVER_MOST + 2 * MB) {
        return Ok(Reply::error(413, "File too large."));
    }

    let form = whole_form(&ctx, form)?;
    let find = |name: &str| form.parts().iter().find(|part| part.name == name);
    let has_file = |part: &&Part| part.filename.is_some() && !part.data.is_empty();
    let Some(file) = find("file").or_else(|| find("pdf")).filter(has_file) else {
        return Ok(Reply::error(400, "No file provided."));
    };
    // A cover is optional, and one that is too large or no picture is left out.
    let cover = form
        .file("cover")
        .filter(|cover| cover.data.len() <= COVER_MOST && sniff::image_ext(&cover.data).is_some())
        .map(|cover| cover.data.clone());
    let title = words(&form, "title");
    let description = words(&form, "description");
    let pages = match find("pages") {
        Some(part) if part.filename.is_some() => f64::NAN,
        Some(part) => js::number(&String::from_utf8_lossy(&part.data)),
        None => 0.0,
    };

    if !admin {
        let sql = r#"select coalesce((select "libraryUploadQuota" from "user" where id = $1), 20)::int8,
            (select count(*) from library_document where "uploadedByUserId" = $1)"#;
        let row = ctx.db.one("libraryDocument.quota", sql, &[&user]).await?;
        let row = row.ok_or_else(|| Fail::broke("no quota"))?;
        let (quota, count): (i64, i64) = (row.try_get(0)?, row.try_get(1)?);
        if count >= quota {
            let error = format!("You've reached your upload limit of {quota} books. Delete one or request more.");
            return Ok(Reply::error(429, &error));
        }
    }
    let Some(format) = book_format(&file.data) else {
        return Ok(Reply::error(415, "That doesn't look like a PDF or EPUB."));
    };
    let most = if admin { BOOK_MOST_ADMIN } else { BOOK_MOST_MEMBER };
    if file.data.len() > most {
        return Ok(Reply::error(413, &format!("File too large. Maximum size is {} MB.", most / MB)));
    }
    let trimmed = js::trim(&title);
    if trimmed.is_empty() {
        return Ok(Reply::error(422, "A title is required."));
    }
    if js::len(trimmed) > 200 {
        return Ok(Reply::error(422, "Title must be 200 characters or fewer."));
    }
    if js::len(&description) > 1000 {
        return Ok(Reply::error(422, "Description must be 1000 characters or fewer."));
    }

    let id = id::uuid_v4();
    let (pdf_key, epub_key) = (format!("library/{id}.pdf"), format!("library/{id}.epub"));
    let cover_key = format!("library/covers/{id}.jpg");
    let book = NewBook {
        id: &id,
        file: file.data.clone(),
        format,
        cover,
        title: &title,
        description: &description,
        pages,
        owner: user,
        official: admin,
    };
    let slug = match keep_book(&ctx, book).await {
        Ok(slug) => slug,
        Err(failed) => {
            // Objects may have been written and no row has them.
            for key in [&pdf_key, &epub_key, &cover_key] {
                let _ = ctx.storage.delete(key).await;
            }
            return Err(failed);
        }
    };
    // A miss in the store is said now and not to whoever opens the book.
    if ctx.storage.size(&pdf_key).await.is_none() && ctx.storage.size(&epub_key).await.is_none() {
        eprintln!("Library upload {id}: stored object not found after write, rolling back.");
        let _ = ctx.db.all("libraryDocument.delete", "delete from library_document where id = $1", &[&id]).await;
        let _ = ctx.storage.delete(&cover_key).await;
        return Ok(Reply::error(502, "The file could not be stored. Please try again."));
    }
    if admin {
        let detail = js::head(js::trim(&title), 120);
        log_admin(&ctx, user, "library.upload", "LibraryDocument", &id, Some(detail)).await;
    }
    ping_index_now(&format!("/library/{slug}"));
    Ok(Reply::json(&Book { slug, url: format!("/api/library/file/{id}") })?.status(StatusCode::CREATED))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Item {
    media_id: String,
}

async fn pack_item(ctx: Ctx, form: Form) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let form = whole_form(&ctx, form)?;
    let Some(file) = form.file("image") else { return Ok(Reply::error(400, "No file provided")) };
    if file.data.len() > ITEM_MOST {
        return Ok(Reply::error(400, "Image too large. Maximum is 256 KB."));
    }
    if sniff::image_ext(&file.data).is_none() {
        return Ok(Reply::error(400, "Invalid image. Only PNG, JPEG, GIF, and WebP are allowed."));
    }
    let most = if form.text("kind").as_deref() == Some("sticker") { 512 } else { 128 };
    let want = Want { width: Some(most), height: Some(most), quality: 90, animated: true, ..Want::default() };
    let made = picture::optimize(file.data.clone(), want).await.map_err(|why| Fail::broke(why.0))?;
    // `validateUpload`.
    let ext = sniff::image_ext(&made.data).filter(|_| made.data.len() <= 5 * MB);
    let ext = ext.ok_or_else(|| Fail::broke("what was made of the picture is too large"))?;

    let now = At::now();
    let name = format!("{me}-{}-{}{ext}", now.0, random_below_a_billion());
    let kept = Stored {
        key: format!("{}{name}", keys::FEED_IMAGES),
        url: keys::feed_image_url(&ctx.build.cdn, &name),
        content_type: keys::content_type(&name),
        bytes: made.data.len(),
        width: made.width,
        height: made.height,
    };
    // The row first, so that the sweep knows of whatever reaches the store.
    let (media_id, _) = media::record(&ctx, &me, &kept, now).await?;
    if let Err(failed) = ctx.storage.put(&kept.key, made.data, kept.content_type).await {
        let _ = ctx.db.all("media.delete", r#"delete from "Media" where id = $1"#, &[&media_id]).await;
        return Err(failed);
    }
    Ok(Reply::json(&Item { media_id })?.status(StatusCode::CREATED))
}

#[derive(Serialize)]
struct Screenshot {
    url: String,
    width: u32,
    height: u32,
}

async fn build_image(ctx: Ctx, form: Form) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let form = form_data(&ctx, form);
    let name = ctx.param("id");
    let find = async |by: &str| {
        let sql = format!(r#"select "userId", visibility::text from user_build where {by} = $1"#);
        ctx.db.one("userBuild.screenshots", &sql, &[&name]).await
    };
    let build = match find("id").await? {
        Some(row) => Some(row),
        None => find("slug").await?,
    };
    let not_found = || Ok(Reply::code(404, "BUILD_NOT_FOUND", "Build not found"));
    let Some(build) = build else { return not_found() };
    let (owner, visibility): (String, String) = (build.try_get(0)?, build.try_get(1)?);
    // Another's private build is as one that is not there.
    if owner != me {
        if visibility == "PRIVATE" {
            return not_found();
        }
        return Ok(Reply::code(403, "BUILD_PICTURES_OWNER_ONLY", "Only the build’s owner can add pictures"));
    }
    let Some(file) = form.as_ref().and_then(|form| form.file("image")) else {
        return Ok(Reply::code(400, "FILE_MISSING", "No file provided"));
    };
    let prepared = match media::prepare(&ctx, file.data.clone(), media::BUILD, None).await? {
        Ok(prepared) => prepared,
        Err(refusal) => return Ok(refusal.reply()),
    };
    let (full, _) = prepared.store(&ctx, &me, None).await?;
    media::record(&ctx, &me, &full, At::now()).await?;
    Reply::json(&Screenshot { url: full.url, width: full.width, height: full.height })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_book_is_known_by_its_bytes() {
        assert_eq!(book_format(b"junk%PDF-1.7"), Some("pdf"));
        assert_eq!(book_format(b"PK\x03\x04....mimetypeapplication/epub+zip"), Some("epub"));
        for other in [&b"\x1f\x8b..%PDF-"[..], b"PK\x03\x04 %PDF-", b"text", b"%P"] {
            assert_eq!(book_format(other), None);
        }
        assert_eq!((slugify("  A: Tale, of 2! "), slugify("é")), ("a-tale-of-2".to_owned(), "book".to_owned()));
    }

    #[test]
    fn a_clip_is_known_by_its_bytes() {
        assert_eq!(video_ext(b"\0\0\0\x18ftypqt  "), Some(".mov"));
        assert_eq!(video_ext(b"\0\0\0\x18ftypisom"), Some(".mp4"));
        assert_eq!(challenge_container(b"ID3 01234567"), Some(("mp3", "audio/mpeg")));
        // A frame sync with no layer is AAC, which a challenge does not take.
        assert_eq!(challenge_container(&[0xff, 0xf1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]), None);
    }
}
