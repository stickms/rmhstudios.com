//! The files of the games that the asset sync publishes (`lib/tf2-game/assets`, `lib/tf2-loadout`,
//! `lib/tf2-hud/base-store.server.ts`): anybody's, sent as they are kept, Brotli's to whoever takes it.

use std::io::Read;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::time::Duration;

use base64::Engine;
use bytes::Bytes;
use http::{Method, header};
use sha1::{Digest, Sha1};

use super::{splat, whole};
use crate::cache::Lru;
use crate::endpoint::{Ctx, Endpoint, Query, Who, endpoint};
use crate::fail::Fail;
use crate::js;
use crate::limit::Limit;
use crate::reply::Reply;

/// `GAME_ASSET_RATE_LIMIT`.
const LIMIT: Limit = Limit::new("game-assets", 2400.0, 60_000);

pub fn endpoints() -> Vec<Endpoint> {
    let open = |endpoint: Endpoint| endpoint.for_whom(Who::Unasked).limit(LIMIT);
    vec![
        open(endpoint(Method::GET, "/api/tf2-game/assets/$", tf2)),
        open(endpoint(Method::GET, "/api/hl2-game/assets/$", hl2)),
        open(endpoint(Method::GET, "/api/portal-game/assets/$", portal)),
        open(endpoint(Method::GET, "/api/csgo-game/assets/$", csgo)),
        open(endpoint(Method::GET, "/api/tf2-loadout/paintkits/$", paintkit)),
        open(endpoint(Method::GET, "/api/tf2-loadout/particles/$", particle)),
        open(endpoint(Method::GET, "/api/tf2-loadout/icons/$id", icon)),
        open(endpoint(Method::GET, "/api/tf2-loadout/models/$id", model)),
        open(endpoint(Method::GET, "/api/tf2-hud/base/$", base)),
    ]
}

/// The bytes of a Brotli stream, at most `most`.
pub fn unbrotli(body: &[u8], most: usize) -> Option<Bytes> {
    let mut out = Vec::new();
    let reader = brotli::Decompressor::new(body, 4096);
    reader.take(most as u64 + 1).read_to_end(&mut out).ok()?;
    (out.len() <= most).then(|| out.into())
}

async fn inflated(body: Bytes) -> Result<Option<Bytes>, Fail> {
    tokio::task::spawn_blocking(move || unbrotli(&body, 1 << 30)).await.map_err(Fail::broke)
}

/// A file as the store keeps it.
struct Stored {
    body: Bytes,
    brotli: bool,
    /// A hash of the stored bytes (`etagOf`).
    tag: String,
}

async fn stored(ctx: &Ctx, key: &str) -> Result<Option<Arc<Stored>>, Fail> {
    let Some((body, _, brotli)) = ctx.storage.stored(key).await? else { return Ok(None) };
    let mut tag = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(Sha1::digest(&body));
    tag.truncate(22);
    Ok(Some(Arc::new(Stored { body, brotli, tag })))
}

/// `readStored`: read once and held for ten minutes, and that there is none for one.
async fn held(ctx: &Ctx, key: &str) -> Result<Option<Arc<Stored>>, Fail> {
    static HELD: LazyLock<Mutex<Lru>> = LazyLock::new(|| Mutex::new(Lru::new(10_000, 64 << 20)));
    let lock = || HELD.lock().unwrap_or_else(PoisonError::into_inner);
    let known = lock().get(key).and_then(|value| value.downcast::<Option<Arc<Stored>>>().ok());
    if let Some(known) = known {
        return Ok((*known).clone());
    }
    let file = stored(ctx, key).await?;
    let size = file.as_ref().map_or(0, |file| file.body.len());
    if size <= 8 << 20 {
        let keep = Duration::from_secs(if file.is_some() { 600 } else { 60 });
        lock().set(key, Arc::new(file.clone()), keep, size);
    }
    Ok(file)
}

fn not_found() -> Reply {
    Reply::error(404, "Not found")
}

/// `ACCEPTS_BR`: `br` in the list, unless with a quality of nothing.
fn accepts_br(accept: &str) -> bool {
    accept.split(',').any(|item| {
        let item = js::trim(item);
        let Some(rest) = item.get(..2).filter(|name| name.eq_ignore_ascii_case("br")).map(|_| &item[2..]) else {
            return false;
        };
        let rest = rest.trim_start_matches(js::is_space);
        let Some(rest) = rest.strip_prefix(';') else { return rest.is_empty() };
        let rest = rest.trim_start_matches(js::is_space);
        let Some(quality) = rest.strip_prefix("q=").or_else(|| rest.strip_prefix("Q=")) else { return false };
        let number = !quality.is_empty() && quality.bytes().all(|b| b.is_ascii_digit() || b == b'.');
        let none = quality == "0" || quality.strip_prefix("0.").is_some_and(|zeros| zeros.bytes().all(|b| b == b'0'));
        number && !none
    })
}

/// `/\bbr\b/`, which the models and the war paints ask instead.
fn names_br(accept: &str) -> bool {
    accept.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).any(|word| word == "br")
}

/// The file for a reader who takes Brotli, or who does not.
async fn sent(file: &Stored, takes: bool) -> Result<(Bytes, bool), Fail> {
    if !file.brotli || takes {
        return Ok((file.body.clone(), file.brotli));
    }
    Ok((inflated(file.body.clone()).await?.ok_or_else(|| Fail::broke("brotli"))?, false))
}

fn encoded(reply: Reply, brotli: bool) -> Reply {
    if brotli { reply.header(header::CONTENT_ENCODING, "br") } else { reply }
}

fn varied(reply: Reply) -> Reply {
    reply.header(header::VARY, "Accept-Encoding").header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
}

/// What follows the last dot, where that is behind the last slash.
fn extension(path: &str) -> &str {
    let name = path.rsplit('/').next().unwrap_or_default();
    name.rsplit_once('.').map_or("", |(_, ext)| ext)
}

/// `GAME_ASSET_TYPES`.
fn game_type(path: &str) -> Option<&'static str> {
    Some(match extension(path).to_ascii_lowercase().as_str() {
        "glb" => "model/gltf-binary",
        "webp" => "image/webp",
        "json" => "application/json",
        "mp3" => "audio/mpeg",
        "bin" | "bsp" => "application/octet-stream",
        "svg" => "image/svg+xml",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "webm" => "video/webm",
        _ => return None,
    })
}

/// `isSafeGameAssetPath`.
fn is_safe_asset(path: &str) -> bool {
    let kinds = ["maps", "mdl", "tex", "snd", "particles", "ui", "menu"];
    let lower = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_./-".contains(&b);
    path.len() <= 512
        && path.split_once('/').is_some_and(|(kind, rest)| kinds.contains(&kind) && !rest.is_empty())
        && path.bytes().all(lower)
        && !path.contains("..")
        && path.split('/').all(|part| !part.is_empty() && !part.starts_with(['.', '_']))
        && game_type(path).is_some()
}

fn is_hex(text: &str) -> bool {
    text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// `isContentAddressed`: named by a hash, so it never changes.
fn is_content_addressed(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or_default();
    name.split_once('.').is_some_and(|(hash, endings)| {
        matches!(hash.len(), 40 | 64)
            && is_hex(hash)
            && endings
                .split('.')
                .all(|e| !e.is_empty() && e.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()))
    })
}

async fn game(ctx: Ctx, root: &str) -> Result<Reply, Fail> {
    let path = splat(&ctx)?;
    let Some(content_type) = game_type(path).filter(|_| is_safe_asset(path)) else { return Ok(not_found()) };
    let Some(file) = held(&ctx, &format!("{root}-game/{path}")).await? else { return Ok(not_found()) };
    let accept = ctx.header("accept-encoding").unwrap_or_default();
    let (body, brotli) = sent(&file, accepts_br(&accept)).await?;
    let cache = if is_content_addressed(path) {
        "public, max-age=31536000, immutable"
    } else {
        "public, max-age=300, stale-while-revalidate=3600"
    };
    let reply = varied(encoded(whole(body, content_type, cache), brotli));
    // An SVG opened by itself is a document that could run script.
    Ok(if content_type == "image/svg+xml" {
        let policy = "default-src 'none'; style-src 'unsafe-inline'; img-src data:; sandbox";
        reply.header(header::CONTENT_SECURITY_POLICY, policy)
    } else {
        reply
    })
}

async fn tf2(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    game(ctx, "tf2").await
}

async fn hl2(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    game(ctx, "hl2").await
}

async fn portal(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    game(ctx, "portal").await
}

async fn csgo(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    game(ctx, "csgo").await
}

/// `isSafePaintkitPath`: `kits/<script>.json` or `tex/<path>.webp`.
fn is_safe_paintkit(path: &str) -> bool {
    let word = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_';
    let kit = path.strip_prefix("kits/").and_then(|rest| rest.strip_suffix(".json"));
    let texture = path.strip_prefix("tex/").and_then(|rest| rest.strip_suffix(".webp"));
    path.len() <= 300
        && (kit.is_some_and(|name| !name.is_empty() && name.bytes().all(word))
            || texture.is_some_and(|name| {
                name.split('/').all(|part| !part.is_empty() && part.bytes().all(|b| word(b) || b == b'-'))
            }))
}

async fn paintkit(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let path = splat(&ctx)?;
    if !is_safe_paintkit(path) {
        return Ok(not_found());
    }
    let Some(file) = held(&ctx, &format!("tf2-paintkits/{path}")).await? else { return Ok(not_found()) };
    let takes = names_br(&ctx.header("accept-encoding").unwrap_or_default());
    // What will not inflate is sent as it is.
    let (body, brotli) = match (file.brotli, takes) {
        (true, false) => (inflated(file.body.clone()).await?.unwrap_or_else(|| file.body.clone()), false),
        (brotli, _) => (file.body.clone(), brotli),
    };
    let content_type = if path.ends_with(".json") { "application/json" } else { "image/webp" };
    let cache = "public, max-age=86400, stale-while-revalidate=604800";
    Ok(varied(encoded(whole(body, content_type, cache), brotli)))
}

async fn particle(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let path = splat(&ctx)?;
    let named = |folder: &str, ending: &str| {
        let hash = path.strip_prefix(folder).and_then(|rest| rest.strip_suffix(ending));
        hash.is_some_and(|hash| hash.len() == 64 && is_hex(hash))
    };
    if path != "manifest.json" && !named("effects/", ".json") && !named("tex/", ".webp") {
        return Ok(not_found());
    }
    let Some(file) = held(&ctx, &format!("tf2-particles/{path}")).await? else { return Ok(not_found()) };
    let accept = ctx.header("accept-encoding").unwrap_or_default();
    let (body, brotli) = sent(&file, accepts_br(&accept)).await?;
    let content_type = if path.ends_with(".json") { "application/json" } else { "image/webp" };
    let cache = if path == "manifest.json" {
        "public, max-age=300, stale-while-revalidate=3600"
    } else {
        "public, max-age=31536000, immutable"
    };
    Ok(varied(encoded(whole(body, content_type, cache), brotli)))
}

async fn icon(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let id = ctx.param("id");
    let id = id.strip_suffix(".webp").unwrap_or(id);
    if !(1..=7).contains(&id.len()) || !id.bytes().all(|b| b.is_ascii_digit()) {
        return Ok(not_found());
    }
    let Some(object) = ctx.storage.get(&format!("tf2-icons/{id}.webp")).await? else { return Ok(not_found()) };
    let cache = "public, max-age=86400, stale-while-revalidate=604800";
    Ok(whole(object.body, "image/webp", cache).header(header::X_CONTENT_TYPE_OPTIONS, "nosniff"))
}

/// `MODEL_NAME`.
fn is_model(name: &str) -> bool {
    let digits = |text: &str, most: usize| (1..=most).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_digit());
    let class = |text: &str| (3..=10).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_lowercase());
    if let Some(name) = name.strip_prefix("class_") {
        return class(name);
    }
    if let Some(rest) = name.strip_prefix("anim_") {
        return rest.split_once('_').is_some_and(|(of, clip)| {
            class(of)
                && (1..=64).contains(&clip.len())
                && clip.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
        });
    }
    let mut parts = name.split('_');
    let style = |part: &str| part.strip_prefix('s').is_some_and(|number| digits(number, 3));
    if !parts.next().is_some_and(|number| digits(number, 7)) {
        return false;
    }
    match (parts.next(), parts.next(), parts.next()) {
        (None, ..) => true,
        (Some(one), None, _) => class(one) || style(one),
        (Some(one), Some(two), None) => class(one) && style(two),
        _ => false,
    }
}

async fn model(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let id = ctx.param("id");
    if id == "anims.json" {
        let Some(file) = held(&ctx, "tf2-models/anims.json").await? else { return Ok(not_found()) };
        let body = if file.brotli { inflated(file.body.clone()).await? } else { Some(file.body.clone()) };
        let Some(body) = body else { return Ok(not_found()) };
        // `toString('utf8')`.
        let body = Bytes::from(String::from_utf8_lossy(&body).into_owned());
        let cache = "public, max-age=300, stale-while-revalidate=3600";
        return Ok(whole(body, "application/json", cache).header(header::X_CONTENT_TYPE_OPTIONS, "nosniff"));
    }
    let name = id.strip_suffix(".glb").unwrap_or(id);
    if !is_model(name) {
        return Ok(not_found());
    }
    let Some(file) = held(&ctx, &format!("tf2-models/{name}.glb")).await? else { return Ok(not_found()) };
    let takes = names_br(&ctx.header("accept-encoding").unwrap_or_default());
    let (body, brotli) = match (file.brotli, takes) {
        (true, false) => (inflated(file.body.clone()).await?.unwrap_or_else(|| file.body.clone()), false),
        (brotli, _) => (file.body.clone(), brotli),
    };
    // A Brotli copy and a plain one never share a tag.
    let tag = if brotli { format!("\"{}-br\"", file.tag) } else { format!("\"{}\"", file.tag) };
    let cached = |reply: Reply| {
        reply
            .header(header::ETAG, &tag)
            .header(header::VARY, "Accept-Encoding")
            .header(header::CACHE_CONTROL, "public, max-age=300, stale-while-revalidate=300")
    };
    let bare = |tag: &str| js::trim(tag).strip_prefix("W/").unwrap_or(js::trim(tag)).to_owned();
    let known = ctx.header("if-none-match").filter(|known| !known.is_empty());
    if known.is_some_and(|known| js::trim(&known) == "*" || known.split(',').any(|one| bare(one) == tag)) {
        return Ok(cached(Reply::empty(304)));
    }
    let mut reply = cached(encoded(Reply::empty(200), brotli))
        .header(header::CONTENT_TYPE, "model/gltf-binary")
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff");
    reply.body = body;
    Ok(reply)
}

/// `isSafeBasePath`, and what such a file is (`BASE_TYPES`).
fn base_type(path: &str) -> Option<&'static str> {
    let part = |part: &str| {
        part.bytes().next().is_some_and(|b| b.is_ascii_alphanumeric() || b == b'_')
            && part.bytes().all(|b| b.is_ascii_alphanumeric() || b"_.- ".contains(&b))
    };
    if path.len() > 300 || path.contains("..") || !path.split('/').all(part) {
        return None;
    }
    // A name before the ending.
    let name = path.rsplit('/').next()?;
    let (stem, ext) = name.rsplit_once('.')?;
    if stem.is_empty() {
        return None;
    }
    Some(match ext.to_ascii_lowercase().as_str() {
        "res" | "txt" | "menu" | "lst" | "scr" | "vmt" => "text/plain; charset=utf-8",
        "vtf" => "application/octet-stream",
        "json" => "application/json",
        _ => return None,
    })
}

async fn base(ctx: Ctx, query: Query) -> Result<Reply, Fail> {
    let path = splat(&ctx)?;
    let Some(content_type) = base_type(path) else { return Ok(not_found()) };
    let Some(file) = stored(&ctx, &format!("tf2-hud-base/{path}")).await? else { return Ok(not_found()) };
    let takes = names_br(&ctx.header("accept-encoding").unwrap_or_default());
    let (body, brotli) = match (file.brotli, takes) {
        (true, false) => (inflated(file.body.clone()).await?.unwrap_or_else(|| file.body.clone()), false),
        (brotli, _) => (file.body.clone(), brotli),
    };
    // A reader who names a file's content keeps it for good.
    let named = query.first("v").is_some_and(|v| v.len() >= 12 && v.get(..12).is_some_and(is_hex));
    let cache = if path == "manifest.json" {
        "public, max-age=300, stale-while-revalidate=3600"
    } else if named {
        "public, max-age=31536000, immutable"
    } else {
        "public, max-age=3600, stale-while-revalidate=86400"
    };
    Ok(varied(encoded(whole(body, content_type, cache), brotli)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_is_a_games_or_nothing() {
        let hash = "a".repeat(40);
        assert!(is_safe_asset("maps/x/index.json") && is_safe_asset(&format!("tex/{hash}.webp")));
        for bad in ["maps", "maps/", "maps/_state.json", "maps/../x.json", "other/x.json", "maps/X.json", "tex/x.exe"] {
            assert!(!is_safe_asset(bad), "{bad}");
        }
        assert!(is_content_addressed(&format!("maps/{hash}.hulls.bin")) && !is_content_addressed("maps/index.json"));
        assert!(is_safe_paintkit("kits/a_1.json") && is_safe_paintkit("tex/a/b-c.webp"));
        assert!(!is_safe_paintkit("kits/a/b.json") && !is_safe_paintkit("tex//a.webp"));
        for good in ["940", "940_soldier", "940_s2", "940_soldier_s2", "class_scout", "anim_scout_taunt_1"] {
            assert!(is_model(good), "{good}");
        }
        for bad in ["", "12345678", "940_", "class_ab", "anim_scout", "940_soldier_x"] {
            assert!(!is_model(bad), "{bad}");
        }
        assert!(base_type("resource/ui/Hud Layout.res").is_some() && base_type("manifest.json").is_some());
        assert!(base_type(".env.txt").is_none() && base_type("a//b.res").is_none() && base_type("a.exe").is_none());
    }

    #[test]
    fn who_takes_brotli() {
        for yes in ["br", "gzip, br", "BR;q=0.5", "br ; q=1, gzip", "br;q=0.001"] {
            assert!(accepts_br(yes), "{yes}");
        }
        for no in ["", "gzip", "brx", "br;q=0", "br;q=0.000", "br;level=1"] {
            assert!(!accepts_br(no), "{no}");
        }
    }
}
