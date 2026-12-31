//! Files that only some may have: a voice note its two, a card's sound who recorded it, a HUD's file whoever may read
//! the HUD, a banner's source its owner. Each is checked here as Node's handler checks it.

use hmac::{Hmac, KeyInit, Mac};
use http::{Method, header};
use sha2::Sha256;

use super::{byte_range, text, whole};
use crate::chats::Dm;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, Json};
use crate::limit::{Limit, READ};
use crate::reply::Reply;
use crate::storage::keys;

const HUD_SHARED: Limit = Limit::new("tf2hud-sfile", 1200.0, 60_000);
const HUD_OWN: Limit = Limit::new("tf2hud-file", 1200.0, 60_000);

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/messages/voice/$filename", voice).limit(READ),
        endpoint(Method::GET, "/api/study/card-sound/$file", card_sound).limit(READ),
        endpoint(Method::GET, "/api/profile/banner-source", banner_source)
            .limit(Limit::new("read:profile/banner-source", 120.0, 60_000).by_member()),
        endpoint(Method::GET, "/api/tf2-hud/huds/$id/file", hud_file).for_whom(Who::Anybody).limit(HUD_OWN),
        endpoint(Method::GET, "/api/tf2-hud/share/$token/file", shared_hud_file)
            .for_whom(Who::Unasked)
            .limit(HUD_SHARED),
    ]
}

/// `parseVoiceFilename`: the conversation of `<conversation>_<random>.<ext>`.
fn voice_conversation(name: &str) -> Option<&str> {
    let (conversation, rest) = name.split_once('_')?;
    let (unique, ext) = rest.split_once('.')?;
    let fine = !conversation.is_empty()
        && conversation.bytes().all(|b| b.is_ascii_alphanumeric())
        && !unique.is_empty()
        && unique.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        && matches!(ext.to_ascii_lowercase().as_str(), "webm" | "ogg" | "m4a" | "mp4" | "aac" | "mp3");
    fine.then_some(conversation)
}

/// What the name of a voice note says it is, where the store says nothing.
fn voice_type(name: &str) -> &'static str {
    match name.rsplit_once('.').map(|(_, ext)| ext.to_ascii_lowercase()).as_deref() {
        Some("webm") => "audio/webm",
        Some("ogg") => "audio/ogg",
        Some("m4a" | "mp4") => "audio/mp4",
        Some("aac") => "audio/aac",
        Some("mp3") => "audio/mpeg",
        _ => "application/octet-stream",
    }
}

/// **Only the two of the conversation**, and only while the message stands.
async fn voice(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.as_str();
    let name = ctx.param("filename");
    let missing = || text(404, "Not Found");
    if !keys::is_safe_filename(name) {
        return Ok(missing());
    }
    let Some(conversation) = voice_conversation(name) else { return Ok(missing()) };
    if Dm::of(&ctx.app, conversation, me).await?.is_none() {
        return Ok(missing());
    }
    let url = format!("/api/messages/voice/{name}");
    let sql = r#"select "deletedAt" from chat_message where "chatId" = $1 and "audioUrl" = $2 limit 1"#;
    let Some(row) = ctx.db.one("chatMessage.voice", sql, &[&conversation, &url]).await? else { return Ok(missing()) };
    if row.try_get::<_, Option<At>>(0)?.is_some() {
        return Ok(text(410, "Gone"));
    }
    let Some(object) = ctx.storage.get(&format!("dm-voice/{name}")).await? else { return Ok(missing()) };
    let content_type =
        if object.content_type.is_empty() { voice_type(name) } else { object.content_type.as_str() }.to_owned();
    let total = object.body.len();
    let head = |body: bytes::Bytes| {
        let length = body.len().to_string();
        whole(body, &content_type, "private, max-age=300")
            .header(header::ACCEPT_RANGES, "bytes")
            .header(header::CONTENT_LENGTH, &length)
    };
    let Some((start, end)) = ctx.header("range").as_deref().and_then(byte_range) else { return Ok(head(object.body)) };
    // Here a start that is missing is the first byte, and `bytes=-` is all of it.
    let size = total as f64;
    let first = start.unwrap_or(0.0);
    let last = end.map_or(size - 1.0, |end| end.min(size - 1.0));
    if !first.is_finite() || first > last || first >= size {
        return Ok(Reply::empty(416).header(header::CONTENT_RANGE, &format!("bytes */{total}")));
    }
    let (first, last) = (first as usize, last as usize);
    let mut reply =
        head(object.body.slice(first..=last)).header(header::CONTENT_RANGE, &format!("bytes {first}-{last}/{total}"));
    reply.status = http::StatusCode::PARTIAL_CONTENT;
    Ok(reply)
}

/// **Only who recorded it.** Anybody else is told there is none.
async fn card_sound(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.as_str();
    let name = ctx.param("file");
    let missing = || text(404, "Not found");
    let url = format!("/api/study/card-sound/{name}");
    let owned = !me.is_empty() && name.strip_prefix(me).is_some_and(|rest| rest.starts_with('-'));
    if js::len(&url) > 500 || !keys::is_safe_filename(name) || name.contains("..") || !owned {
        return Ok(missing());
    }
    let sql = r#"select key from "Media" where "userId" = $1 and url = $2 limit 1"#;
    let Some(row) = ctx.db.one("media.cardSound", sql, &[&me, &url]).await? else { return Ok(missing()) };
    let key: String = row.try_get(0)?;
    if key != format!("card-sound/{name}") {
        return Ok(missing());
    }
    let Some(object) = ctx.storage.get(&key).await? else { return Ok(missing()) };
    // From the name, which was written from the bytes, never from what the store says.
    let content_type = match name.rsplit('.').next().unwrap_or_default() {
        "webm" => "audio/webm",
        "ogg" => "audio/ogg",
        "m4a" => "audio/mp4",
        "aac" => "audio/aac",
        _ => "application/octet-stream",
    };
    let length = object.body.len().to_string();
    Ok(whole(object.body, content_type, "private, max-age=31536000, immutable")
        .header(header::CONTENT_LENGTH, &length)
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff"))
}

/// `bannerSourceKey`: unguessable, for the bucket is behind a CDN.
fn banner_source_key(name: &str) -> Option<String> {
    let secret = std::env::var("BETTER_AUTH_SECRET").ok().filter(|secret| !secret.is_empty())?;
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).ok()?;
    mac.update(format!("banner-source:{name}").as_bytes());
    let hex: String = mac.finalize().into_bytes().iter().map(|byte| format!("{byte:02x}")).collect();
    Some(format!("user-banner-sources/{hex}.webp"))
}

/// The picture the reader's own banner was cut from.
async fn banner_source(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.as_str();
    let sql = r#"select "bannerUrl" from user_profile where "userId" = $1"#;
    let row = ctx.db.one("userProfile.bannerUrl", sql, &[&me]).await?;
    let url: Option<String> = row.map(|row| row.try_get(0)).transpose()?.flatten();
    let name = url.as_deref().and_then(|url| keys::user_banner_filename(&ctx.build.cdn, url));
    let mut source = None;
    if let Some(name) = name {
        if let Some(key) = banner_source_key(name) {
            source = ctx.storage.get(&key).await.ok().flatten();
        }
        if source.is_none() {
            // A banner from before sources were kept.
            source = ctx.storage.get(&format!("{}{name}", keys::USER_BANNERS)).await.ok().flatten();
        }
    }
    let Some(object) = source else { return Ok(Reply::error(404, "No banner")) };
    let content_type = if object.content_type.is_empty() { "image/webp" } else { &object.content_type };
    Ok(whole(object.body, content_type, "private, no-store").header(header::X_CONTENT_TYPE_OPTIONS, "nosniff"))
}

/// `fileQuerySchema`.
struct FileQuery {
    path: String,
    version: Option<f64>,
}

impl Input for FileQuery {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let path = given.query.last("path").filter(|path| (1..=240).contains(&js::points(path)));
        let path = path.ok_or(Invalid::Query)?.to_owned();
        let version = given.query.last("v").map(js::number);
        let fine = |v: &f64| v.fract() == 0.0 && (1.0..=9_007_199_254_740_991.0).contains(v);
        if version.as_ref().is_some_and(|v| !fine(v)) {
            return Err(Invalid::Query);
        }
        Ok(FileQuery { path, version })
    }
}

struct Hud {
    id: String,
    owner: String,
    public: bool,
    private: bool,
    removed: bool,
}

async fn hud(ctx: &Ctx, id_or_slug: &str) -> Result<Option<Hud>, Fail> {
    let sql = r#"select id, "ownerId", visibility::text, "moderatedAt" from tf2_hud
        where id = $1 or slug = $1 limit 1"#;
    let Some(row) = ctx.db.one("tf2Hud.file", sql, &[&id_or_slug]).await? else { return Ok(None) };
    let visibility: String = row.try_get(2)?;
    Ok(Some(Hud {
        id: row.try_get(0)?,
        owner: row.try_get(1)?,
        public: visibility == "PUBLIC",
        private: visibility == "PRIVATE",
        removed: row.try_get::<_, Option<At>>(3)?.is_some(),
    }))
}

fn hud_missing() -> Reply {
    Reply::error(404, "Not found")
}

/// `serve`: the file of a version's manifest, from its blob.
async fn serve(ctx: &Ctx, hud: &Hud, query: &FileQuery) -> Result<Reply, Fail> {
    // A number the column cannot hold is the database's error in Node, too.
    let version =
        query.version.map(|v| i32::try_from(v as i64)).transpose().map_err(|_| Fail::broke("no such version"))?;
    let sql = r#"select manifest from tf2_hud_version where "hudId" = $1 and ($2::int4 is null or number = $2)
        order by number desc limit 1"#;
    let row = ctx.db.one("tf2HudVersion.manifest", sql, &[&hud.id, &version]).await?;
    let manifest: Option<js::Json> = row.map(|row| row.try_get(0)).transpose()?;
    let entry = manifest
        .as_ref()
        .and_then(Json::as_array)
        .and_then(|entries| entries.iter().find(|entry| entry.get("path").and_then(Json::as_str) == Some(&query.path)));
    let deleted = |entry: &Json| {
        !matches!(entry.get("deleted"), None | Some(Json::Null | Json::Bool(false)))
            && entry.get("deleted").and_then(Json::as_f64) != Some(0.0)
            && entry.get("deleted").and_then(Json::as_str) != Some("")
    };
    let sha1 = entry.filter(|entry| !deleted(entry)).and_then(|entry| entry.get("sha1")).and_then(Json::as_str);
    let Some(sha1) = sha1.filter(|sha1| !sha1.is_empty()) else { return Ok(hud_missing()) };
    let sql = r#"select "storageKey", encoding, size from tf2_hud_blob where sha1 = $1"#;
    let Some(blob) = ctx.db.one("tf2HudBlob.file", sql, &[&sha1]).await? else { return Ok(hud_missing()) };
    let (key, encoding, size): (String, String, i32) = (blob.try_get(0)?, blob.try_get(1)?, blob.try_get(2)?);
    let Some(object) = ctx.storage.get(&key).await? else { return Ok(hud_missing()) };
    let body = if encoding == "br" {
        let most = usize::try_from(size).unwrap_or(0) + 1;
        let stored = object.body;
        let inflated = tokio::task::spawn_blocking(move || super::assets::unbrotli(&stored, most));
        inflated.await.map_err(Fail::broke)?.ok_or_else(|| Fail::broke("Stored file is corrupt"))?
    } else {
        object.body
    };
    let cache = if hud.public { "public, max-age=31536000, immutable" } else { "private, max-age=3600" };
    Ok(whole(body, keys::content_type(&query.path), cache)
        .header(header::ETAG, &format!("\"{sha1}\""))
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        .header(header::CONTENT_SECURITY_POLICY, "sandbox; default-src 'none'")
        .header(header::CONTENT_DISPOSITION, "attachment"))
}

/// `readFile`: the owner's own, else one that is not private and no moderator has removed.
async fn hud_file(ctx: Ctx, query: FileQuery) -> Result<Reply, Fail> {
    let reader = ctx.member().map(|user| user.id.as_str());
    let found = hud(&ctx, ctx.param("id")).await?;
    match found.filter(|hud| reader == Some(hud.owner.as_str()) || (!hud.private && !hud.removed)) {
        Some(hud) => serve(&ctx, &hud, &query).await,
        None => Ok(hud_missing()),
    }
}

/// `readSharedFile`: the link outlives privacy, not a moderator's removal. Nobody is asked who they are.
async fn shared_hud_file(ctx: Ctx, query: FileQuery) -> Result<Reply, Fail> {
    let sql = r#"select "hudId" from tf2_hud_share where token = $1"#;
    let Some(share) = ctx.db.one("tf2HudShare.file", sql, &[&ctx.param("token")]).await? else {
        return Ok(hud_missing());
    };
    let found = hud(&ctx, &share.try_get::<_, String>(0)?).await?;
    match found.filter(|hud| !hud.removed) {
        Some(hud) => serve(&ctx, &hud, &query).await,
        None => Ok(hud_missing()),
    }
}
