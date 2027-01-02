//! Files that members give the site, and the taking back of them: pictures for posts, a profile's picture and banner,
//! a name's pronunciation, a flashcard's picture and sound, a stamp, a photo of the day
//! (`lib/media/api`, `lib/api/routes/profile.*`, `lib/profile`, `lib/study`, `lib/delight`).
//!
//! **Whose file it is** is in every statement and every name here: a new file is named after the member of the session,
//! and what is replaced or deleted is what that member's own row points at.
//!
//! A voice note (`/api/messages/$conversationId/voice`) is Node's: sending one asks the gate of message requests and
//! may set off an away reply, which Rust does not have.

use bytes::Bytes;
use hmac::{Hmac, KeyInit, Mac};
use http::{Method, StatusCode, header};
use serde::Serialize;
use sha2::Sha256;

use crate::cache::display_key;
use crate::endpoint::{Ctx, Endpoint, Who, endpoint};
use crate::fail::Fail;
use crate::id::cuid;
use crate::js::{self, At, DAY};
use crate::limit::{Limit, READ, WRITE};
use crate::media::{self, Surface};
use crate::multipart::{Form, Part};
use crate::people;
use crate::picture::{self, Format, Want};
use crate::reply::Reply;
use crate::sniff;
use crate::storage::{self, keys};

const MB: usize = 1024 * 1024;
/// For an endpoint whose Node handler judges the declared length itself and has no cap of its own.
const AUDIO_BODY: usize = 8 * MB;

const IMAGES: Limit = Limit::new("rmhark-image-upload", 10.0, 60_000).saying("Too many uploads. Try again later.");
const AVATARS: Limit = Limit::new("avatar-upload", 5.0, 60_000).saying("Too many uploads. Try again later.");
const BANNERS: Limit = Limit::new("banner-upload", 5.0, 60_000).saying("Too many uploads. Try again later.");
const AVATAR_REMOVAL: Limit = Limit::new("mutation:profile/avatar", 30.0, 60_000).by_member();
const BANNER_REMOVAL: Limit = Limit::new("mutation:profile/banner", 30.0, 60_000).by_member();
const CLIPS: Limit =
    Limit::new("profile-pronunciation", 6.0, 60_000).saying("Too many uploads. Try again in a minute.");
const CARD_IMAGES: Limit = Limit::new("card-image", 20.0, 60_000).saying("Too many uploads. Try again later.");
const CARD_SOUNDS: Limit = Limit::new("card-sound", 6.0, 60_000).saying("Too many uploads. Try again in a minute.");
const STAMPS: Limit = Limit::new("stamp-create", 6.0, 60_000).saying("Too many uploads. Try again in a minute.");
const PHOTOS: Limit = Limit::new("potd-upload", 5.0, 60_000).by_member();

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::POST, "/api/rmharks/image", post_images)
            .limit(IMAGES)
            .most_body(4 * media::POST.most_bytes + MB),
        endpoint(Method::POST, "/api/profile/avatar", set_avatar)
            .limit(AVATARS)
            .most_body(media::AVATAR.most_bytes + MB),
        endpoint(Method::DELETE, "/api/profile/avatar", remove_avatar).limit(AVATAR_REMOVAL),
        endpoint(Method::POST, "/api/profile/banner", set_banner).limit(BANNERS).most_body(2 * BANNER_MOST + MB),
        endpoint(Method::DELETE, "/api/profile/banner", remove_banner).limit(BANNER_REMOVAL),
        endpoint(Method::POST, "/api/profile/pronunciation", set_clip).limit(CLIPS).most_body(AUDIO_BODY),
        endpoint(Method::DELETE, "/api/profile/pronunciation", remove_clip).limit(WRITE),
        endpoint(Method::GET, "/api/profile/$id/pronunciation", clip).for_whom(Who::Unasked).limit(READ),
        endpoint(Method::POST, "/api/study/card-images", card_image)
            .limit(CARD_IMAGES)
            .most_body(media::FLASHCARD.most_bytes + MB),
        endpoint(Method::POST, "/api/study/card-sound", card_sound).limit(CARD_SOUNDS).most_body(AUDIO_BODY),
        endpoint(Method::POST, "/api/stamps", create_stamp).limit(STAMPS).most_body(AUDIO_BODY),
        endpoint(Method::POST, "/api/photo-of-the-day", nominate).limit(PHOTOS).most_body(media::POST.most_bytes + MB),
    ]
}

// --- forms -------------------------------------------------------------------------------------------------------

/// `await request.formData()`. None where it throws. It reads a body of `a=b&c=d` too, whose fields are strings: no
/// endpoint here takes a string for a file, so that one is as a form with nothing in it.
fn form_data(ctx: &Ctx, form: Form) -> Option<Form> {
    let urlencoded = ctx.header("content-type").is_some_and(|kind| {
        let kind = kind.split(';').next().unwrap_or_default();
        js::trim(kind).eq_ignore_ascii_case("application/x-www-form-urlencoded")
    });
    match form.0 {
        Some(parts) => Some(Form(Some(parts))),
        None => urlencoded.then(|| Form(Some(Vec::new()))),
    }
}

/// The same, where Node lets it throw.
fn form_or_500(ctx: &Ctx, form: Form) -> Result<Form, Fail> {
    form_data(ctx, form).ok_or_else(|| Fail::broke("the body is no form"))
}

/// `formData.get(name)`: the first part of that name, a file or a string.
fn field<'a>(form: &'a Form, name: &str) -> Option<&'a Part> {
    form.parts().iter().find(|part| part.name == name)
}

/// `Number(form.get(name))`: nothing is 0 and a file is no number.
fn number(form: &Form, name: &str) -> f64 {
    match field(form, name) {
        None => 0.0,
        Some(part) if part.filename.is_some() => f64::NAN,
        Some(part) => js::number(&String::from_utf8_lossy(&part.data)),
    }
}

/// `Number(request.headers.get('content-length') ?? 0) > most`.
fn longer_than(ctx: &Ctx, most: usize) -> bool {
    ctx.header("content-length").map_or(0.0, |length| js::number(&length)) > most as f64
}

/// Production refuses to keep a profile's files in a folder (`s3Configured`).
fn no_store_in_production() -> bool {
    let set = |name: &str| std::env::var(name).is_ok_and(|value| !value.is_empty());
    std::env::var("NODE_ENV").is_ok_and(|env| env == "production")
        && !["S3_BUCKET", "S3_ENDPOINT", "S3_ACCESS_KEY_ID", "S3_SECRET_ACCESS_KEY"].into_iter().all(set)
}

/// `Date.now()` and a number below a thousand million, which make a name nobody else has.
fn unique() -> String {
    let mut bytes = [0u8; 4];
    let _ = getrandom::fill(&mut bytes);
    format!("{}-{}", At::now().0, u64::from(u32::from_le_bytes(bytes)) % 1_000_000_000)
}

/// `ingest` without a tier: no daily allowance, as Node's routes here give none.
async fn ingest(ctx: &Ctx, data: Bytes, surface: Surface) -> Result<Result<media::Stored, Reply>, Fail> {
    let prepared = match media::prepare(ctx, data, surface, None).await? {
        Ok(prepared) => prepared,
        Err(refusal) => return Ok(Err(refusal.reply())),
    };
    let (stored, _) = prepared.store(ctx, &ctx.me()?.id, None).await?;
    Ok(Ok(stored))
}

// --- pictures for posts ------------------------------------------------------------------------------------------

const MOST_IMAGES: usize = 4;

#[derive(Serialize)]
struct Urls {
    urls: Vec<String>,
}

async fn post_images(ctx: Ctx, form: Form) -> Result<Reply, Fail> {
    let form = form_or_500(&ctx, form)?;
    let files: Vec<Bytes> = form.files("images").map(|part| part.data.clone()).collect();
    if files.is_empty() {
        return Ok(Reply::error(400, "No file provided"));
    }
    if files.len() > MOST_IMAGES {
        return Ok(Reply::error(400, "At most 4 images per post."));
    }
    let mut urls = Vec::with_capacity(files.len());
    // One after another: a picture's decoding is heavy.
    for data in files {
        match ingest(&ctx, data, media::POST).await? {
            Ok(stored) => urls.push(stored.url),
            Err(refused) => return Ok(refused),
        }
    }
    Reply::json(&Urls { urls })
}

// --- the profile's picture ---------------------------------------------------------------------------------------

/// What all profiles' pictures may take, and all banners.
const MOST_KEPT: i64 = 10 * 1024 * 1024 * 1024;

#[derive(Serialize)]
struct Image {
    image: Option<String>,
}

/// `removeStoredAvatar`: only a name in the folder of avatars, taken from the address the member's row holds.
async fn drop_avatar(ctx: &Ctx, url: Option<&str>) {
    let Some(name) = url.and_then(|url| keys::user_avatar_filename(&ctx.build.cdn, url)) else { return };
    let key = format!("{}{name}", keys::USER_AVATARS);
    let _ = ctx.storage.delete(&key).await;
    storage::purge(&key).await;
}

async fn avatar_of(ctx: &Ctx, member: &str) -> Result<Option<String>, Fail> {
    let sql = r#"select "customImage" from user_profile where "userId" = $1"#;
    let row = ctx.db.one("userProfile.avatar", sql, &[&member]).await?;
    Ok(row.map(|row| row.try_get(0)).transpose()?.flatten())
}

async fn set_avatar(ctx: Ctx, form: Form) -> Result<Reply, Fail> {
    let member = ctx.me()?.id.clone();
    let form = form_or_500(&ctx, form)?;
    let Some(file) = form.file("avatar") else { return Ok(Reply::error(400, "No file provided")) };
    if no_store_in_production() {
        eprintln!("Avatar upload blocked: object storage (S3_*) is not configured.");
        return Ok(Reply::error(500, "Avatar storage is not configured. Please try again later."));
    }
    let prepared = match media::prepare(&ctx, file.data.clone(), media::AVATAR, None).await? {
        Ok(prepared) => prepared,
        Err(refusal) => return Ok(refusal.reply()),
    };
    // The cap is on what is about to be written, and is asked before anything is.
    let sql = r#"select coalesce(sum("customImageSizeBytes"), 0)::bigint from user_profile"#;
    let kept: i64 = match ctx.db.one("userProfile.avatarBytes", sql, &[]).await? {
        Some(row) => row.try_get(0)?,
        None => 0,
    };
    if kept + prepared.bytes() as i64 > MOST_KEPT {
        return Ok(Reply::error(413, "Total avatar storage limit reached. Please try again later."));
    }
    let (stored, _) = prepared.store(&ctx, &member, None).await?;

    // The old one goes only now that the new one is kept.
    drop_avatar(&ctx, avatar_of(&ctx, &member).await?.as_deref()).await;
    let bytes = i32::try_from(stored.bytes).map_err(Fail::broke)?;
    let sql = r#"insert into user_profile (id, "userId", "customImage", "customImageSizeBytes", "updatedAt")
        values ($1, $2, $3, $4, $5)
        on conflict ("userId") do update
        set "customImage" = excluded."customImage", "customImageSizeBytes" = excluded."customImageSizeBytes",
            "updatedAt" = excluded."updatedAt""#;
    ctx.db.all("userProfile.setAvatar", sql, &[&cuid(), &member, &stored.url, &bytes, &At::now()]).await?;
    ctx.cache.drop_key(&display_key(&member)).await;
    Reply::json(&Image { image: Some(stored.url) })
}

async fn remove_avatar(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    const DEFAULT: &str = "/images/social/default_avatar.png";
    let member = ctx.me()?.id.clone();
    let Some(custom) = avatar_of(&ctx, &member).await?.filter(|url| !url.is_empty()) else {
        return Reply::json(&Image { image: None });
    };
    drop_avatar(&ctx, Some(&custom)).await;
    let sql = r#"update user_profile set "customImage" = null, "customImageSizeBytes" = null, "updatedAt" = $2
        where "userId" = $1"#;
    ctx.db.all("userProfile.dropAvatar", sql, &[&member, &At::now()]).await?;
    ctx.cache.drop_key(&display_key(&member)).await;

    let row = ctx.db.one("user.image", r#"select image from "user" where id = $1"#, &[&member]).await?;
    let image: Option<String> = row.map(|row| row.try_get(0)).transpose()?.flatten();
    // An older server wrote the profile's own picture there, which is gone now.
    if image.as_deref().and_then(|url| keys::user_avatar_filename(&ctx.build.cdn, url)).is_some() {
        let sql = r#"update "user" set image = null, "updatedAt" = $2 where id = $1"#;
        ctx.db.all("user.dropImage", sql, &[&member, &At::now()]).await?;
        return Reply::json(&Image { image: Some(DEFAULT.to_owned()) });
    }
    Reply::json(&Image { image: Some(image.filter(|url| !url.is_empty()).unwrap_or_else(|| DEFAULT.to_owned())) })
}

// --- the profile's banner ----------------------------------------------------------------------------------------

const BANNER_MOST: usize = 8 * MB;
const BANNER_ASPECT: f64 = 3.0;
const BANNER_WIDTH: u32 = 1500;
const BANNER_SOURCE_EDGE: u32 = 3000;
const BANNER_SOURCES: &str = "user-banner-sources/";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Banner {
    banner_url: Option<String>,
}

/// `bannerSourceKey`: where the uncropped picture is, a name that only the server can work out. None without a secret.
fn source_key(filename: &str) -> Option<String> {
    let secret = std::env::var("BETTER_AUTH_SECRET").ok().filter(|secret| !secret.is_empty())?;
    let mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).ok()?;
    let digest = mac.chain_update(format!("banner-source:{filename}").as_bytes()).finalize().into_bytes();
    let name: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
    Some(format!("{BANNER_SOURCES}{name}.webp"))
}

/// `removeStoredBanner`: the rendition and its source.
async fn drop_banner(ctx: &Ctx, url: Option<&str>) {
    let Some(name) = url.and_then(|url| keys::user_banner_filename(&ctx.build.cdn, url)) else { return };
    let key = format!("{}{name}", keys::USER_BANNERS);
    let _ = ctx.storage.delete(&key).await;
    if let Some(source) = source_key(name) {
        let _ = ctx.storage.delete(&source).await;
    }
    storage::purge(&key).await;
}

/// `bannerCoverRegion`: left, top, width and height of the largest middle part that is three wide to one high.
fn cover_region(width: u32, height: u32) -> Option<(u32, u32, u32, u32)> {
    if width < 1 || height < 1 {
        return None;
    }
    let mut wide = width;
    let mut high = (f64::from(width) / BANNER_ASPECT + 0.5).floor() as u32;
    if high > height {
        high = height;
        wide = (f64::from(height) * BANNER_ASPECT + 0.5).floor() as u32;
    }
    let wide = wide.min(width);
    (wide >= 1 && high >= 1).then(|| ((width - wide) / 2, (height - high) / 2, wide, high))
}

fn unread(why: picture::Unreadable) -> Fail {
    Fail::broke(format!("a picture could not be read: {}", why.0))
}

/// `renderBannerRendition`: upright, cut to the banner's shape, at most 1500 by 500. None when it cannot be read or is
/// too small.
async fn rendition(data: Bytes) -> Result<Option<Bytes>, Fail> {
    if picture::dimensions(&data).is_none() {
        return Ok(None);
    }
    let want = Want { format: Format::Png, upright: true, ..Want::default() };
    let upright = picture::optimize(data, want).await.map_err(unread)?;
    let Some((left, top, wide, high)) = cover_region(upright.width, upright.height) else { return Ok(None) };
    let cut = tokio::task::spawn_blocking(move || -> Result<Vec<u8>, image::ImageError> {
        let width = wide.clamp(1, BANNER_WIDTH);
        let height = ((f64::from(width) / BANNER_ASPECT + 0.5).floor() as u32).max(1);
        let cut = image::load_from_memory(&upright.data)?.crop_imm(left, top, wide, high).resize_exact(
            width,
            height,
            image::imageops::FilterType::Lanczos3,
        );
        let mut out = std::io::Cursor::new(Vec::new());
        cut.write_to(&mut out, image::ImageFormat::Png)?;
        Ok(out.into_inner())
    })
    .await
    .map_err(Fail::broke)?
    .map_err(Fail::broke)?;
    let want = Want { quality: 82, ..Want::default() };
    Ok(Some(picture::optimize(cut.into(), want).await.map_err(unread)?.data))
}

/// `encodeBannerSource`.
async fn banner_source(data: Bytes) -> Result<Bytes, Fail> {
    let want = Want {
        width: Some(BANNER_SOURCE_EDGE),
        height: Some(BANNER_SOURCE_EDGE),
        quality: 90,
        upright: true,
        ..Want::default()
    };
    Ok(picture::optimize(data, want).await.map_err(unread)?.data)
}

/// `readBannerSource`: the source that was kept, or the banner itself. With what type it is kept under.
async fn kept_source(ctx: &Ctx, url: Option<&str>) -> Option<(Bytes, String)> {
    let name = keys::user_banner_filename(&ctx.build.cdn, url?)?;
    if let Some(key) = source_key(name)
        && let Ok(Some(object)) = ctx.storage.get(&key).await
    {
        return Some((object.body, object.content_type));
    }
    let object = ctx.storage.get(&format!("{}{name}", keys::USER_BANNERS)).await.ok()??;
    Some((object.body, object.content_type))
}

/// The parts `banner` and `original`, as the schema of Node's route takes them.
fn image_part(part: Option<&Part>) -> Result<Bytes, &'static str> {
    match part {
        Some(part) if part.filename.is_some() && !part.data.is_empty() => {
            if part.data.len() <= BANNER_MOST {
                Ok(part.data.clone())
            } else {
                Err("Banner too large. Maximum size is 8 MB.")
            }
        }
        _ => Err("No file provided"),
    }
}

async fn set_banner(ctx: Ctx, form: Form) -> Result<Reply, Fail> {
    let member = ctx.me()?.id.clone();
    let form = form_or_500(&ctx, form)?;
    let crop = image_part(field(&form, "banner"));
    let original = field(&form, "original").map(|part| image_part(Some(part))).transpose();
    let source = field(&form, "source");
    let keep = source.is_some_and(|part| part.filename.is_none() && &part.data[..] == b"keep");
    let (crop, original) = match (crop, original) {
        (Err(why), _) | (Ok(_), Err(why)) => return Ok(Reply::error(400, why)),
        (Ok(_), Ok(_)) if source.is_some() && !keep => {
            return Ok(Reply::error(400, r#"Invalid input: expected "keep""#));
        }
        (Ok(crop), Ok(original)) => (crop, original),
    };
    for data in std::iter::once(&crop).chain(&original) {
        if sniff::image_ext(data).is_none() {
            return Ok(Reply::error(400, "Invalid image. Only PNG, JPEG, GIF, and WebP are allowed."));
        }
    }
    if no_store_in_production() {
        eprintln!("Banner upload blocked: object storage (S3_*) is not configured.");
        return Ok(Reply::error(500, "Banner storage is not configured. Please try again later."));
    }
    let Some(banner) = rendition(crop.clone()).await? else {
        return Ok(Reply::error(400, "Banner image is too small."));
    };

    let sql = r#"select "bannerUrl", "bannerSizeBytes" from user_profile where "userId" = $1"#;
    let row = ctx.db.one("userProfile.banner", sql, &[&member]).await?;
    let (old_url, old_bytes): (Option<String>, Option<i32>) = match row {
        Some(row) => (row.try_get(0)?, row.try_get(1)?),
        None => (None, None),
    };

    let mut source: Option<(Bytes, String)> = None;
    if let Some(original) = original {
        source = Some((banner_source(original).await?, "image/webp".to_owned()));
    } else if keep {
        source = kept_source(&ctx, old_url.as_deref()).await;
    }
    let (source, source_type) = match source {
        Some(source) => source,
        None => (banner_source(crop).await?, "image/webp".to_owned()),
    };

    let stored = (banner.len() + source.len()) as i64;
    let sql = r#"select coalesce(sum("bannerSizeBytes"), 0)::bigint from user_profile"#;
    let kept: i64 = match ctx.db.one("userProfile.bannerBytes", sql, &[]).await? {
        Some(row) => row.try_get(0)?,
        None => 0,
    };
    if kept - i64::from(old_bytes.unwrap_or(0)) + stored > MOST_KEPT {
        return Ok(Reply::error(413, "Total banner storage limit reached. Please try again later."));
    }

    let name = format!("{member}-{}.webp", unique());
    let key = source_key(&name);
    let banner_len = banner.len();
    let mut bytes = banner_len;
    if let Some(key) = key {
        bytes += source.len();
        ctx.storage.put(&key, source, &source_type).await?;
    }
    ctx.storage.put(&format!("{}{name}", keys::USER_BANNERS), banner, "image/webp").await?;
    let url = keys::user_banner_url(&ctx.build.cdn, &name);
    let bytes = i32::try_from(bytes).map_err(Fail::broke)?;
    let sql = r#"insert into user_profile (id, "userId", "bannerUrl", "bannerSizeBytes", "updatedAt")
        values ($1, $2, $3, $4, $5)
        on conflict ("userId") do update
        set "bannerUrl" = excluded."bannerUrl", "bannerSizeBytes" = excluded."bannerSizeBytes",
            "updatedAt" = excluded."updatedAt""#;
    ctx.db.all("userProfile.setBanner", sql, &[&cuid(), &member, &url, &bytes, &At::now()]).await?;

    // Only now that the row points at the new one.
    drop_banner(&ctx, old_url.as_deref()).await;
    Reply::json(&Banner { banner_url: Some(url) })
}

async fn remove_banner(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let member = ctx.me()?.id.clone();
    let sql = r#"select "bannerUrl" from user_profile where "userId" = $1"#;
    let row = ctx.db.one("userProfile.bannerUrl", sql, &[&member]).await?;
    let url: Option<String> = row.map(|row| row.try_get(0)).transpose()?.flatten();
    let Some(url) = url.filter(|url| !url.is_empty()) else { return Reply::json(&Banner { banner_url: None }) };
    drop_banner(&ctx, Some(&url)).await;
    let sql = r#"update user_profile set "bannerUrl" = null, "bannerSizeBytes" = null, "updatedAt" = $2
        where "userId" = $1"#;
    ctx.db.all("userProfile.dropBanner", sql, &[&member, &At::now()]).await?;
    Reply::json(&Banner { banner_url: None })
}

// --- the name's pronunciation ------------------------------------------------------------------------------------

const CLIP_MOST: usize = 160 * 1024;
const CLIP_MOST_MS: f64 = 5600.0;
const CLIPS_FOLDER: &str = "profile-pronunciation/";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Clip {
    pronunciation_url: Option<String>,
    pronunciation_ms: Option<i64>,
}

/// `pronunciationUrl`: with the name of the file as its version.
fn clip_url(member: &str, key: &str) -> String {
    let file = key.rsplit('/').next().unwrap_or(key);
    let version = match file.rsplit_once('.') {
        Some((stem, ext)) if !ext.is_empty() && ext.bytes().all(|b| b.is_ascii_alphanumeric()) => stem,
        _ => file,
    };
    format!("/api/profile/{}/pronunciation?v={}", js::encode_component(member), js::encode_component(version))
}

async fn clip_key(ctx: &Ctx, member: &str) -> Result<Option<String>, Fail> {
    let sql = r#"select "pronunciationKey" from profile_plus where "userId" = $1"#;
    let row = ctx.db.one("profilePlus.clip", sql, &[&member]).await?;
    Ok(row.map(|row| row.try_get(0)).transpose()?.flatten())
}

async fn set_clip(ctx: Ctx, form: Form) -> Result<Reply, Fail> {
    let member = ctx.me()?.id.clone();
    let too_large = || Reply::code(413, "VOICE_TOO_LARGE", "That recording is too large.");
    if longer_than(&ctx, CLIP_MOST + 64 * 1024) {
        return Ok(too_large());
    }
    let Some(form) = form_data(&ctx, form) else { return Ok(Reply::error(400, "Invalid input")) };
    let Some(audio) = form.file("audio") else {
        return Ok(Reply::code(400, "VOICE_MISSING", "No recording provided"));
    };
    if audio.data.len() > CLIP_MOST {
        return Ok(too_large());
    }
    let ms = number(&form, "durationMs");
    if !ms.is_finite() || ms <= 0.0 || ms > CLIP_MOST_MS {
        return Ok(Reply::error(400, "Pronunciation clips can be up to 5 seconds."));
    }
    // Both what it is said to be and its bytes must say audio, and the bytes say which.
    let declared = audio.content_type.to_ascii_lowercase();
    let declared = js::trim(declared.split(';').next().unwrap_or_default());
    let declared = ["audio/webm", "audio/ogg", "audio/mp4", "audio/aac", "audio/mpeg"].contains(&declared);
    let Some((kind, ext)) = sniff::audio_container(&audio.data).filter(|_| declared) else {
        return Ok(Reply::error(400, "That audio format is not supported."));
    };

    let key = format!("{CLIPS_FOLDER}{member}-{}.{ext}", unique());
    ctx.storage.put(&key, audio.data.clone(), kind).await?;
    let previous = clip_key(&ctx, &member).await?;
    let rounded = (ms + 0.5).floor() as i32;
    let sql = r#"insert into profile_plus ("userId", "pronunciationKey", "pronunciationMs", "updatedAt")
        values ($1, $2, $3, $4)
        on conflict ("userId") do update
        set "pronunciationKey" = excluded."pronunciationKey", "pronunciationMs" = excluded."pronunciationMs",
            "updatedAt" = excluded."updatedAt""#;
    ctx.db.all("profilePlus.setClip", sql, &[&member, &key, &rounded, &At::now()]).await?;
    // The old one goes only now that the new one is live.
    if let Some(previous) = previous.filter(|previous| !previous.is_empty() && *previous != key) {
        let _ = ctx.storage.delete(&previous).await;
    }
    let now = clip_key(&ctx, &member).await?.filter(|key| !key.is_empty());
    Reply::json(&Clip {
        pronunciation_url: now.map(|key| clip_url(&member, &key)),
        pronunciation_ms: Some(i64::from(rounded)),
    })
}

async fn remove_clip(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let member = ctx.me()?.id.clone();
    if let Some(key) = clip_key(&ctx, &member).await?.filter(|key| !key.is_empty()) {
        let sql = r#"update profile_plus set "pronunciationKey" = null, "pronunciationMs" = null, "updatedAt" = $2
            where "userId" = $1"#;
        ctx.db.all("profilePlus.dropClip", sql, &[&member, &At::now()]).await?;
        let _ = ctx.storage.delete(&key).await;
    }
    Reply::json(&Clip { pronunciation_url: None, pronunciation_ms: None })
}

/// `readPronunciation`, for anybody: the clip is on the member's public profile.
async fn clip(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let missing = || {
        let mut reply = Reply::empty(404).header(header::CONTENT_TYPE, "text/plain;charset=UTF-8");
        reply.body = Bytes::from_static(b"Not found");
        reply
    };
    let Some(key) = clip_key(&ctx, ctx.param("id")).await? else { return Ok(missing()) };
    // What Node takes of it, whatever the key begins with: as long as the folder's name, then a safe file name.
    if !key.get(CLIPS_FOLDER.len()..).is_some_and(keys::is_safe_filename) {
        return Ok(missing());
    }
    let Some(object) = ctx.storage.get(&key).await? else { return Ok(missing()) };
    // From the name, which was written from the bytes.
    let kind = match key.rsplit('.').next().unwrap_or_default() {
        "webm" => "audio/webm",
        "ogg" => "audio/ogg",
        "m4a" => "audio/mp4",
        "aac" => "audio/aac",
        _ => "application/octet-stream",
    };
    let mut reply = Reply::empty(StatusCode::OK.as_u16())
        .header(header::CONTENT_TYPE, kind)
        .header(header::CONTENT_LENGTH, &object.body.len().to_string())
        .header(header::CACHE_CONTROL, "public, max-age=31536000, immutable")
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff");
    reply.body = object.body;
    Ok(reply)
}

// --- flashcards --------------------------------------------------------------------------------------------------

#[derive(Serialize)]
struct CardImage {
    url: String,
    width: u32,
    height: u32,
}

async fn card_image(ctx: Ctx, form: Form) -> Result<Reply, Fail> {
    let member = ctx.me()?.id.clone();
    let form = form_data(&ctx, form);
    let Some(file) = form.as_ref().and_then(|form| form.file("image")) else {
        return Ok(Reply::code(400, "FILE_MISSING", "No file provided"));
    };
    let stored = match ingest(&ctx, file.data.clone(), media::FLASHCARD).await? {
        Ok(stored) => stored,
        Err(refused) => return Ok(refused),
    };
    // A claim ticket: the sweep takes the picture back unless a card is saved with it.
    media::record(&ctx, &member, &stored, At::now()).await?;
    Reply::json(&CardImage { url: stored.url, width: stored.width, height: stored.height })
}

const SOUND_MOST: usize = 512 * 1024;
const SOUND_MOST_MS: f64 = 15_000.0;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CardSound {
    url: String,
    duration_ms: i64,
    bytes: usize,
}

/// `nanoid()`: 21 letters.
fn nanoid() -> String {
    media::new_id().trim_start_matches("media_").to_owned()
}

async fn card_sound(ctx: Ctx, form: Form) -> Result<Reply, Fail> {
    let member = ctx.me()?.id.clone();
    let too_large = || Reply::code(413, "STUDY_SOUND_TOO_LARGE", "That sound is too large. Keep it under 512 KB.");
    if longer_than(&ctx, SOUND_MOST + 64 * 1024) {
        return Ok(too_large());
    }
    let Some(form) = form_data(&ctx, form) else { return Ok(Reply::error(400, "Invalid input")) };
    let Some(audio) = form.file("audio") else {
        return Ok(Reply::code(400, "VOICE_MISSING", "No recording provided"));
    };
    if audio.data.len() > SOUND_MOST {
        return Ok(too_large());
    }
    let ms = number(&form, "durationMs");
    if !ms.is_finite() || !(1.0..=SOUND_MOST_MS).contains(&ms) {
        return Ok(Reply::code(400, "STUDY_SOUND_TOO_LONG", "A sound can be up to 15 seconds."));
    }
    let Some((kind, ext)) = sniff::audio_container(&audio.data) else {
        return Ok(Reply::code(415, "AUDIO_FORMAT_UNSUPPORTED", "That audio format is not supported."));
    };
    let name = format!("{member}-{}.{ext}", nanoid());
    let stored = media::Stored {
        key: format!("card-sound/{name}"),
        url: format!("/api/study/card-sound/{name}"),
        content_type: kind,
        bytes: audio.data.len(),
        width: 0,
        height: 0,
    };
    ctx.storage.put(&stored.key, audio.data.clone(), kind).await?;
    media::record(&ctx, &member, &stored, At::now()).await?;
    Reply::json(&CardSound { url: stored.url, duration_ms: (ms + 0.5).floor() as i64, bytes: stored.bytes })
}

// --- stamps ------------------------------------------------------------------------------------------------------

const STAMP_MOST: usize = 96 * 1024;
const STAMP_MOST_KEPT: usize = 64 * 1024;
const STAMP_MOST_MADE: i64 = 12;
const STAMP_MOST_A_DAY: i64 = 3;

#[derive(Serialize)]
struct Made {
    stamp: Stamp,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Stamp {
    id: String,
    name: String,
    image_url: String,
    width: i32,
    height: i32,
    add_count: i32,
    creator: Creator,
}

#[derive(Serialize)]
struct Creator {
    id: String,
    name: Option<String>,
    handle: Option<String>,
}

/// `judgeStampImage`, of the measures.
fn misfit(width: u32, height: u32) -> Option<&'static str> {
    if width > 176 || height > 176 {
        return Some("That image is too big. Stamps can be up to 176×176 pixels.");
    }
    // The classic button of 88 by 31 and its like: one thin side where the other is wide.
    ((width < 16 || height < 16) && (width.max(height) < 32 || width.min(height) < 8))
        .then_some("That image is too small to be a stamp.")
}

async fn create_stamp(ctx: Ctx, form: Form) -> Result<Reply, Fail> {
    const TOO_LARGE: &str = "That image is too large. Stamps can be up to 96 KB.";
    const FORMAT: &str = "Unsupported image. Use a PNG, GIF or WebP.";
    let member = ctx.me()?.id.clone();
    if longer_than(&ctx, STAMP_MOST + 64 * 1024) {
        return Ok(Reply::code(413, "POST_IMAGE_TOO_LARGE", "That image is too large."));
    }
    let Some(form) = form_data(&ctx, form) else { return Ok(Reply::error(400, "Invalid input")) };
    let Some(image) = form.file("image") else {
        return Ok(Reply::code(400, "POST_IMAGE_MISSING", "No image provided"));
    };
    let name = form.text("name").map(|name| js::trim(&name).to_owned());
    let Some(name) = name.filter(|name| (1..=40).contains(&js::len(name))) else {
        return Ok(Reply::error(400, "Give your stamp a name (up to 40 characters)."));
    };
    if image.data.len() > STAMP_MOST {
        return Ok(Reply::error(413, TOO_LARGE));
    }

    let now = At::now();
    let sql = r#"select count(*), count(*) filter (where "createdAt" >= $2) from stamp where "creatorId" = $1"#;
    let row = ctx.db.one("stamp.counts", sql, &[&member, &At(now.0 - DAY)]).await?;
    let (total, today): (i64, i64) = match row {
        Some(row) => (row.try_get(0)?, row.try_get(1)?),
        None => (0, 0),
    };
    if total >= STAMP_MOST_MADE {
        return Ok(Reply::error(409, "You can create up to 12 stamps."));
    }
    if today >= STAMP_MOST_A_DAY {
        return Ok(Reply::error(429, "You can create 3 stamps a day."));
    }

    let kind = sniff::image_type(&image.data).filter(|kind| matches!(*kind, "image/png" | "image/gif" | "image/webp"));
    let (Some(kind), Some((width, height))) = (kind, picture::dimensions(&image.data)) else {
        return Ok(Reply::error(400, FORMAT));
    };
    if let Some(why) = misfit(width, height) {
        return Ok(Reply::error(400, why));
    }
    // Written anew, so nothing about the original is kept, and what moves still does.
    let want = Want { quality: 90, animated: kind != "image/png", ..Want::default() };
    let encoded = picture::optimize(image.data.clone(), want).await.map_err(unread)?;
    if encoded.data.len() > STAMP_MOST_KEPT {
        return Ok(Reply::error(413, TOO_LARGE));
    }

    let mut bytes = [0u8; 4];
    let _ = getrandom::fill(&mut bytes);
    let file = format!("{member}-{}-{}.webp", now.0, u64::from(u32::from_le_bytes(bytes)) % 1_000_000_000);
    let key = format!("profile-stamps/{file}");
    let cdn = ctx.build.cdn.trim_end_matches('/');
    let url = if cdn.is_empty() { format!("/api/stamps/image/{file}") } else { format!("{cdn}/{key}") };
    let length = i32::try_from(encoded.data.len()).map_err(Fail::broke)?;
    let (width, height) =
        (i32::try_from(encoded.width).map_err(Fail::broke)?, i32::try_from(encoded.height).map_err(Fail::broke)?);
    ctx.storage.put(&key, encoded.data, encoded.content_type).await?;

    let id = cuid();
    let sql = r#"insert into stamp (id, "creatorId", name, "imageKey", "imageUrl", width, height, bytes)
        values ($1, $2, $3, $4, $5, $6, $7, $8)"#;
    ctx.db.all("stamp.create", sql, &[&id, &member, &name, &key, &url, &width, &height, &length]).await?;
    let creator = people::fresh(&ctx, std::slice::from_ref(&member)).await?.remove(&member);
    let creator = match creator {
        Some(person) => Creator { id: person.id.clone(), name: person.name.clone(), handle: person.handle.clone() },
        None => return Err(Fail::broke("a stamp without its maker")),
    };
    let stamp = Stamp { id, name, image_url: url, width, height, add_count: 0, creator };
    Ok(Reply::json(&Made { stamp })?.status(StatusCode::CREATED))
}

// --- photo of the day --------------------------------------------------------------------------------------------

#[derive(Serialize)]
struct Nominated {
    id: String,
}

/// One nomination a member a day. The picture is kept before that is asked, as in Node.
async fn nominate(ctx: Ctx, form: Form) -> Result<Reply, Fail> {
    let member = ctx.me()?.id.clone();
    let form = form_or_500(&ctx, form)?;
    let Some(file) = form.file("image") else { return Ok(Reply::error(400, "No image provided")) };
    let caption = match field(&form, "caption") {
        None => String::new(),
        Some(part) if part.filename.is_some() => "[object File]".to_owned(),
        Some(part) => String::from_utf8_lossy(&part.data).into_owned(),
    };
    let caption = js::head(js::trim(&caption), 140).to_owned();
    let url = match ingest(&ctx, file.data.clone(), media::POST).await? {
        Ok(stored) => stored.url,
        Err(refused) => return Ok(refused),
    };
    let taken = || Reply::error(409, "You already nominated a photo today");
    let (year, month, day) = At::now().date();
    let today = format!("{year:04}-{month:02}-{day:02}");
    let sql = r#"select id from photo_nomination where "userId" = $1 and "dayKey" = $2"#;
    if ctx.db.one("photoNomination.mine", sql, &[&member, &today]).await?.is_some() {
        return Ok(taken());
    }
    let id = cuid();
    let sql = r#"insert into photo_nomination (id, "userId", "dayKey", "imageUrl", caption)
        values ($1, $2, $3, $4, $5)"#;
    // Node answers any failure of the insert, a lost race above all, as a second nomination.
    if ctx.db.all("photoNomination.create", sql, &[&id, &member, &today, &url, &caption]).await.is_err() {
        return Ok(taken());
    }
    Ok(Reply::json(&Nominated { id })?.status(StatusCode::CREATED))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_banner_is_cut_from_the_middle() {
        assert_eq!(cover_region(1500, 500), Some((0, 0, 1500, 500)));
        assert_eq!(cover_region(300, 300), Some((0, 100, 300, 100)));
        assert_eq!(cover_region(1000, 100), Some((350, 0, 300, 100)));
        assert_eq!(cover_region(1, 1), None);
    }

    #[test]
    fn a_stamp_may_be_a_thin_button() {
        assert!(misfit(88, 31).is_none() && misfit(88, 8).is_none() && misfit(16, 16).is_none());
        assert!(misfit(31, 15).is_some() && misfit(88, 7).is_some() && misfit(177, 20).is_some());
    }

    #[test]
    fn a_clip_is_versioned_by_its_file() {
        assert_eq!(clip_url("u", "profile-pronunciation/u-1-2.ogg"), "/api/profile/u/pronunciation?v=u-1-2");
    }
}
