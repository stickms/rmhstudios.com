//! The TF2 HUD editor's HUDs: the workshop, versions, forks, likes and share links (`lib/tf2-hud/hud.server.ts` and
//! `lib/tf2-hud/api`). What reads or writes a file's bytes in object storage is Node's, and so is the assistant.

use std::collections::{HashMap, HashSet};

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use http::{Method, StatusCode};
use serde::Serialize;
use tokio_postgres::Row;
use unicode_normalization::UnicodeNormalization;

use crate::db::{Arg, Sql};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, Json as Any};
use crate::limit::{Limit, READ, WRITE};
use crate::reply::{Json, Reply};
use crate::{id, valid, visible};

const MAX_FILES: usize = 2000;
const MAX_BLOB_BYTES: i64 = 8 * MB;
const MAX_TOTAL_BYTES: i64 = 40 * MB;
const MAX_HUDS: i64 = 50;
const MAX_TAGS: usize = 8;
const MAX_VERSIONS: i32 = 100;
const AUTOSAVE_WINDOW_MS: i64 = 15 * 60_000;
const MB: i64 = 1024 * 1024;

const ROOT_FOLDERS: [&str; 4] = ["resource", "scripts", "materials", "sound"];
const TEXT_EXTENSIONS: [&str; 8] = ["res", "txt", "vdf", "vmt", "menu", "cfg", "layout", "md"];
const IMAGE_EXTENSIONS: [&str; 5] = ["png", "jpg", "jpeg", "tga", "vtf"];
const FONT_EXTENSIONS: [&str; 2] = ["ttf", "otf"];
const SOUND_EXTENSIONS: [&str; 3] = ["wav", "mp3", "ogg"];

pub fn endpoints() -> Vec<Endpoint> {
    let by_member = |name, most| Limit::new(name, most, 60_000).by_member();
    let writes = |name| Limit { name, ..WRITE }.by_member();
    vec![
        endpoint(Method::GET, "/api/tf2-hud/huds", list).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::POST, "/api/tf2-hud/huds", create).limit(writes("tf2hud-create")),
        endpoint(Method::GET, "/api/tf2-hud/huds/$id", get).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::PUT, "/api/tf2-hud/huds/$id", update).limit(by_member("tf2hud-update", 120.0)),
        endpoint(Method::DELETE, "/api/tf2-hud/huds/$id", delete).limit(writes("tf2hud-delete")),
        endpoint(Method::POST, "/api/tf2-hud/huds/$id/download", download)
            .for_whom(Who::Anybody)
            .limit(Limit::new("tf2hud-dl", 20.0, 60_000)),
        endpoint(Method::POST, "/api/tf2-hud/huds/$id/fork", fork).limit(writes("tf2hud-fork")),
        endpoint(Method::POST, "/api/tf2-hud/huds/$id/like", like).limit(writes("tf2hud-like")),
        endpoint(Method::POST, "/api/tf2-hud/huds/$id/share", share).limit(writes("tf2hud-share")),
        endpoint(Method::DELETE, "/api/tf2-hud/huds/$id/share", unshare).limit(writes("tf2hud-share")),
        endpoint(Method::GET, "/api/tf2-hud/huds/$id/versions", versions).limit(READ),
        endpoint(Method::POST, "/api/tf2-hud/huds/$id/versions/$n", restore).limit(writes("tf2hud-restore")),
        endpoint(Method::GET, "/api/tf2-hud/share/$token", shared).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::POST, "/api/tf2-hud/blobs/check", check).limit(by_member("tf2hud-check", 120.0)),
    ]
}

fn refused(status: u16, error: &str) -> Fail {
    Reply::error(status, error).into()
}

/// A write to a HUD that a moderator removed.
fn removed() -> Fail {
    Reply::code(409, "GAME_CONTENT_REMOVED_BY_MODERATOR", "A moderator removed this, so it cannot be changed or deleted")
        .into()
}

fn not_found() -> Fail {
    refused(404, "Not found")
}

fn no_content() -> Reply {
    Reply { status: StatusCode::NO_CONTENT, headers: Default::default(), body: Default::default() }
}

/* ───────────── what is taken ───────────── */

struct ListQuery {
    q: Option<String>,
    sort: &'static str,
    tag: Option<String>,
    cursor: Option<String>,
    mine: bool,
    limit: i64,
}

impl Input for ListQuery {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let query = given.query;
        let tag = query.last("tag").map(|tag| js::trim(tag).to_lowercase());
        if tag.as_deref().is_some_and(|tag| js::len(tag) > 24) {
            return Err(Invalid::Query);
        }
        Ok(ListQuery {
            q: query.trimmed("q", 0..=80)?.map(str::to_owned),
            sort: query.one_of("sort", &["new", "top", "forks"])?.unwrap_or("top"),
            tag,
            cursor: query.text("cursor", 0..=40)?.map(str::to_owned),
            mine: query.one_of("mine", &["true", "false"])? == Some("true"),
            limit: query.integer("limit", 1..=48)?.unwrap_or(24),
        })
    }
}

#[derive(Clone)]
struct Entry {
    path: String,
    sha1: Option<String>,
    deleted: bool,
}

fn is_sha1(text: &str) -> bool {
    text.len() == 40 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn sha1(value: &Any) -> Result<&str, valid::No> {
    value.as_str().filter(|text| is_sha1(text)).ok_or(valid::No)
}

fn manifest_entry(value: &Any) -> Result<Entry, valid::No> {
    let fields = valid::object(value)?;
    let path = fields.must("path", valid::text(1..=240))?.to_owned();
    let sha1 = fields.maybe("sha1", sha1)?.map(str::to_owned);
    fields.maybe("size", valid::integer(0..=MAX_BLOB_BYTES))?;
    let deleted = fields.maybe("deleted", |value| (value.as_bool() == Some(true)).then_some(true).ok_or(valid::No))?;
    if deleted.is_some() == sha1.is_some() {
        return Err(valid::No);
    }
    Ok(Entry { path, sha1, deleted: deleted.is_some() })
}

fn manifest(value: &Any) -> Result<Vec<Entry>, valid::No> {
    valid::array(0..=MAX_FILES, manifest_entry)(value)
}

fn tags(value: &Any) -> Result<Vec<String>, valid::No> {
    let tag = |value: &Any| {
        let tag = js::trim(value.as_str().ok_or(valid::No)?).to_lowercase();
        let first = |c: char| js::is_letter(c) || js::is_number(c);
        let fits = (1..=24).contains(&js::len(&tag))
            && tag.chars().next().is_some_and(first)
            && tag.chars().all(|c| first(c) || matches!(c, ' ' | '_' | '-'));
        fits.then_some(tag).ok_or(valid::No)
    };
    let items = value.as_array().filter(|items| items.len() <= MAX_TAGS).ok_or(valid::No)?;
    items.iter().map(tag).collect()
}

const VISIBILITIES: &[&str] = &["PRIVATE", "UNLISTED", "PUBLIC"];

struct NewHud {
    title: String,
    description: String,
    tags: Vec<String>,
    visibility: &'static str,
    manifest: Vec<Entry>,
    base_commit: String,
    fork_of: Option<String>,
    message: Option<String>,
}

impl Input for NewHud {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = valid::object(given.body)?;
        Ok(NewHud {
            title: fields.must("title", valid::trimmed(1..=80))?.to_owned(),
            description: fields.maybe("description", valid::text(0..=2000))?.unwrap_or("").to_owned(),
            tags: fields.maybe("tags", tags)?.unwrap_or_default(),
            visibility: fields.maybe("visibility", valid::one_of(VISIBILITIES))?.unwrap_or("PRIVATE"),
            manifest: fields.must("manifest", manifest)?,
            base_commit: fields.must("baseCommit", valid::text(0..=64))?.to_owned(),
            fork_of: fields.maybe("forkOfId", valid::text(0..=40))?.map(str::to_owned),
            message: fields.maybe("message", valid::text(0..=200))?.map(str::to_owned),
        })
    }
}

struct Change {
    title: Option<String>,
    description: Option<String>,
    tags: Option<Vec<String>>,
    visibility: Option<&'static str>,
    manifest: Option<Vec<Entry>>,
    message: Option<String>,
    autosave: Option<bool>,
}

impl Input for Change {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = valid::object(given.body)?;
        Ok(Change {
            title: fields.maybe("title", valid::trimmed(1..=80))?.map(str::to_owned),
            description: fields.maybe("description", valid::text(0..=2000))?.map(str::to_owned),
            tags: fields.maybe("tags", tags)?,
            visibility: fields.maybe("visibility", valid::one_of(VISIBILITIES))?,
            manifest: fields.maybe("manifest", manifest)?,
            message: fields.maybe("message", valid::text(0..=200))?.map(str::to_owned),
            autosave: fields.maybe("autosave", valid::boolean)?,
        })
    }
}

struct Hashes(Vec<String>);

impl Input for Hashes {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = valid::object(given.body)?;
        let hashes = fields.must("hashes", valid::array(1..=500, sha1))?;
        Ok(Hashes(hashes.into_iter().map(str::to_owned).collect()))
    }
}

/* ───────────── rows ───────────── */

const HUD: &str = r#"select h.id, h.slug, h.title, h.description, coalesce(h.tags, '{}'), h.visibility::text,
        h."moderatedAt", h."likeCount", h."forkCount", h."downloadCount", h."fileCount", h."totalBytes",
        h."latestVersion", h."createdAt", h."updatedAt", h."ownerId", h."baseCommit", h."forkOfId",
        u.name, u.image, u.handle, p."displayName", p."customImage",
        f.id, f.slug, f.title, f.visibility::text
    from tf2_hud h join "user" u on u.id = h."ownerId"
    left join user_profile p on p."userId" = u.id
    left join tf2_hud f on f.id = h."forkOfId""#;

#[derive(Clone, Serialize)]
struct Author {
    id: String,
    name: String,
    handle: Option<String>,
    image: Option<String>,
}

#[derive(Clone, Serialize)]
struct Origin {
    id: String,
    slug: String,
    title: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
    id: String,
    slug: String,
    title: String,
    description: String,
    tags: Vec<String>,
    visibility: String,
    removed: bool,
    author: Author,
    like_count: i32,
    fork_count: i32,
    download_count: i32,
    file_count: i32,
    total_bytes: i32,
    latest_version: i32,
    created_at: At,
    updated_at: At,
    fork_of: Option<Origin>,
    liked: bool,
}

struct Hud {
    summary: Summary,
    owner: String,
    base_commit: String,
    fork_of_id: Option<String>,
    moderated: bool,
}

impl Hud {
    fn of(row: &Row) -> Result<Hud, Fail> {
        let owner: String = row.try_get(15)?;
        let moderated = row.try_get::<_, Option<At>>(6)?.is_some();
        let (name, image): (Option<String>, Option<String>) = (row.try_get(18)?, row.try_get(19)?);
        let (display, custom): (Option<String>, Option<String>) = (row.try_get(21)?, row.try_get(22)?);
        let origin = match (row.try_get::<_, Option<String>>(23)?, row.try_get::<_, Option<String>>(26)?) {
            (Some(id), Some(visibility)) if visibility != "PRIVATE" => {
                Some(Origin { id, slug: row.try_get(24)?, title: row.try_get(25)? })
            }
            _ => None,
        };
        let summary = Summary {
            id: row.try_get(0)?,
            slug: row.try_get(1)?,
            title: row.try_get(2)?,
            description: row.try_get(3)?,
            tags: row.try_get(4)?,
            visibility: row.try_get(5)?,
            removed: moderated,
            author: Author {
                id: owner.clone(),
                name: display.or(name).unwrap_or_else(|| "Unknown".to_owned()),
                handle: row.try_get(20)?,
                image: custom.or(image),
            },
            like_count: row.try_get(7)?,
            fork_count: row.try_get(8)?,
            download_count: row.try_get(9)?,
            file_count: row.try_get(10)?,
            total_bytes: row.try_get(11)?,
            latest_version: row.try_get(12)?,
            created_at: row.try_get(13)?,
            updated_at: row.try_get(14)?,
            fork_of: origin,
            liked: false,
        };
        Ok(Hud { summary, owner, base_commit: row.try_get(16)?, fork_of_id: row.try_get(17)?, moderated })
    }

    fn can_read(&self, viewer: Option<&str>) -> bool {
        viewer == Some(&self.owner) || (self.summary.visibility != "PRIVATE" && !self.moderated)
    }
}

/// `findRow`: by id or by slug.
async fn find(ctx: &Ctx, key: &str) -> Result<Option<Hud>, Fail> {
    let sql = format!("{HUD} where h.id = $1 or h.slug = $1 limit 1");
    ctx.db.one("tf2Hud.find", &sql, &[&key]).await?.as_ref().map(Hud::of).transpose()
}

async fn readable(ctx: &Ctx, key: &str, viewer: Option<&str>) -> Result<Hud, Fail> {
    find(ctx, key).await?.filter(|hud| hud.can_read(viewer)).ok_or_else(not_found)
}

async fn owned(ctx: &Ctx, key: &str, user: &str) -> Result<Hud, Fail> {
    find(ctx, key).await?.filter(|hud| hud.owner == user).ok_or_else(not_found)
}

async fn liked_set(ctx: &Ctx, viewer: Option<&str>, ids: &[String]) -> Result<HashSet<String>, Fail> {
    let Some(viewer) = viewer.filter(|_| !ids.is_empty()) else { return Ok(HashSet::new()) };
    let sql = r#"select "hudId" from tf2_hud_like where "userId" = $1 and "hudId" = any($2)"#;
    let args: [&dyn Arg; 2] = [&viewer, &ids];
    let rows = ctx.db.all("tf2HudLike.mine", sql, &args).await?;
    rows.iter().map(|row| Ok(row.try_get(0)?)).collect()
}

/* ───────────── reads ───────────── */

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    items: Vec<Summary>,
    next_cursor: Option<String>,
}

async fn list(ctx: Ctx, ask: ListQuery) -> Result<Json<Page>, Fail> {
    let viewer = ctx.member().map(|user| user.id.clone());
    if ask.mine && viewer.is_none() {
        return Err(refused(403, "Sign in to see your HUDs"));
    }
    let mut sql = Sql::new(HUD);
    if ask.mine {
        let me = sql.arg(viewer.clone().unwrap_or_default());
        sql.push(&format!(r#" where h."ownerId" = {me}"#));
    } else {
        let hidden = visible::hidden(&ctx, viewer.as_deref()).await;
        let (hidden, now) = (sql.arg(hidden), sql.arg(At::now()));
        sql.push(&format!(
            r#" where h.visibility = 'PUBLIC' and h."latestVersion" > 0 and h."ownerId" <> all({hidden})
                and (u."bannedUntil" is null or u."bannedUntil" <= {now}) and h."moderatedAt" is null"#
        ));
    }
    if let Some(q) = ask.q.filter(|q| !q.is_empty()) {
        let (like, tag) = (sql.arg(format!("%{q}%")), sql.arg(vec![q.to_lowercase()]));
        sql.push(&format!(" and (h.title ilike {like} or h.description ilike {like} or h.tags @> {tag})"));
    }
    if let Some(tag) = ask.tag.filter(|tag| !tag.is_empty()) {
        let tag = sql.arg(vec![tag]);
        sql.push(&format!(" and h.tags @> {tag}"));
    }
    let keys: &[&str] = match ask.sort {
        "new" => &[r#""updatedAt""#, "id"],
        "forks" => &[r#""forkCount""#, r#""updatedAt""#, "id"],
        _ => &[r#""likeCount""#, r#""updatedAt""#, "id"],
    };
    let cursor = ask.cursor.filter(|cursor| !cursor.is_empty());
    let after = cursor.is_some();
    if let Some(cursor) = cursor {
        let cursor = sql.arg(cursor);
        let of = |table: &str| keys.iter().map(|key| format!("{table}.{key}")).collect::<Vec<_>>().join(", ");
        sql.push(&format!(" and ({}) <= (select {} from tf2_hud c where c.id = {cursor})", of("h"), of("c")));
    }
    let order: Vec<String> = keys.iter().map(|key| format!("h.{key} desc")).collect();
    let limit = sql.arg(ask.limit + 1);
    sql.push(&format!(" order by {} limit {limit}", order.join(", ")));
    if after {
        sql.push(" offset 1");
    }
    let rows = sql.all(&ctx.db, "tf2Hud.list").await?;
    let more = rows.len() as i64 > ask.limit;
    let mut items = rows
        .iter()
        .take(ask.limit as usize)
        .map(|row| Ok(Hud::of(row)?.summary))
        .collect::<Result<Vec<_>, Fail>>()?;
    let ids: Vec<String> = items.iter().map(|item| item.id.clone()).collect();
    let liked = liked_set(&ctx, viewer.as_deref(), &ids).await?;
    for item in &mut items {
        item.liked = liked.contains(&item.id);
    }
    let next_cursor = if more { ids.last().cloned() } else { None };
    Ok(Json(Page { items, next_cursor }))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Detail {
    #[serde(flatten)]
    summary: Summary,
    manifest: Any,
    base_commit: String,
    is_owner: bool,
    share_token: Option<String>,
    via_share: bool,
}

/// The manifest of the newest version, as it is stored.
async fn latest_manifest(ctx: &Ctx, hud: &str) -> Result<Vec<Any>, Fail> {
    let sql = r#"select manifest from tf2_hud_version where "hudId" = $1 order by number desc limit 1"#;
    let Some(row) = ctx.db.one("tf2HudVersion.latest", sql, &[&hud]).await? else { return Ok(Vec::new()) };
    Ok(match row.try_get(0)? {
        Any::Array(entries) => entries,
        _ => Vec::new(),
    })
}

async fn detail(ctx: &Ctx, mut hud: Hud, viewer: Option<&str>, via_share: bool) -> Result<Detail, Fail> {
    let is_owner = viewer == Some(&hud.owner);
    let id = hud.summary.id.clone();
    let share = async {
        if !is_owner {
            return Ok(None);
        }
        let sql = r#"select token from tf2_hud_share where "hudId" = $1 limit 1"#;
        let row = ctx.db.one("tf2HudShare.of", sql, &[&id]).await?;
        Ok::<_, Fail>(row.map(|row| row.try_get::<_, String>(0)).transpose()?)
    };
    let (manifest, liked, share_token) = tokio::try_join!(
        latest_manifest(ctx, &id),
        liked_set(ctx, viewer, std::slice::from_ref(&id)),
        share
    )?;
    hud.summary.liked = liked.contains(&id);
    Ok(Detail {
        summary: hud.summary,
        manifest: Any::Array(manifest),
        base_commit: hud.base_commit,
        is_owner,
        share_token,
        via_share,
    })
}

async fn get_hud(ctx: &Ctx, key: &str, viewer: Option<&str>) -> Result<Detail, Fail> {
    let hud = readable(ctx, key, viewer).await?;
    detail(ctx, hud, viewer, false).await
}

async fn get(ctx: Ctx, (): ()) -> Result<Json<Detail>, Fail> {
    let viewer = ctx.member().map(|user| user.id.clone());
    Ok(Json(get_hud(&ctx, ctx.param("id"), viewer.as_deref()).await?))
}

async fn shared(ctx: Ctx, (): ()) -> Result<Json<Detail>, Fail> {
    let viewer = ctx.member().map(|user| user.id.clone());
    let sql = r#"select "hudId" from tf2_hud_share where token = $1"#;
    let token = ctx.param("token");
    let row = ctx.db.one("tf2HudShare.byToken", sql, &[&token]).await?.ok_or_else(not_found)?;
    let hud: String = row.try_get(0)?;
    // A share link outlives a private HUD on purpose, but not a moderator's removal.
    let hud = find(&ctx, &hud)
        .await?
        .filter(|hud| !hud.moderated || viewer.as_deref() == Some(&hud.owner))
        .ok_or_else(not_found)?;
    Ok(Json(detail(&ctx, hud, viewer.as_deref(), true).await?))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Version {
    number: i32,
    message: String,
    file_count: i32,
    total_bytes: i32,
    created_at: At,
}

async fn versions(ctx: Ctx, (): ()) -> Result<Json<Vec<Version>>, Fail> {
    let user = &ctx.me()?.id;
    let key = ctx.param("id");
    owned(&ctx, key, user).await?;
    let sql = r#"select number, message, "fileCount", "totalBytes", "createdAt", autosave from tf2_hud_version
        where "hudId" = $1 order by number desc"#;
    let rows = ctx.db.all("tf2HudVersion.list", sql, &[&key]).await?;
    let version = |row: &Row| {
        let (message, autosave): (String, bool) = (row.try_get(1)?, row.try_get(5)?);
        Ok(Version {
            number: row.try_get(0)?,
            message: if message.is_empty() && autosave { "Autosave".to_owned() } else { message },
            file_count: row.try_get(2)?,
            total_bytes: row.try_get(3)?,
            created_at: row.try_get(4)?,
        })
    };
    Ok(Json(rows.iter().map(version).collect::<Result<_, Fail>>()?))
}

#[derive(Serialize)]
struct Missing {
    missing: Vec<String>,
}

async fn check(ctx: Ctx, Hashes(hashes): Hashes) -> Result<Json<Missing>, Fail> {
    let user = &ctx.me()?.id;
    let sql = r#"select sha1 from tf2_hud_user_blob where "userId" = $1 and sha1 = any($2)"#;
    let args: [&dyn Arg; 2] = [user, &hashes];
    let rows = ctx.db.all("tf2HudUserBlob.have", sql, &args).await?;
    let have = rows.iter().map(|row| row.try_get::<_, String>(0)).collect::<Result<HashSet<_>, _>>()?;
    Ok(Json(Missing { missing: hashes.into_iter().filter(|hash| !have.contains(hash)).collect() }))
}

/* ───────────── manifests ───────────── */

fn extension(path: &str) -> String {
    let base = path.rsplit('/').next().unwrap_or(path);
    match base.rfind('.') {
        Some(dot) if dot > 0 => base[dot + 1..].to_lowercase(),
        _ => String::new(),
    }
}

fn most_bytes(path: &str) -> i64 {
    let extension = extension(path);
    let among = |list: &[&str]| list.contains(&extension.as_str());
    match () {
        _ if extension == "vmt" => 64 * 1024,
        _ if among(&TEXT_EXTENSIONS) => MB,
        _ if among(&FONT_EXTENSIONS) => 3 * MB,
        _ if among(&SOUND_EXTENSIONS) || among(&IMAGE_EXTENSIONS) => 4 * MB,
        _ => MB,
    }
}

fn is_allowed_extension(extension: &str) -> bool {
    [&TEXT_EXTENSIONS[..], &IMAGE_EXTENSIONS, &FONT_EXTENSIONS, &SOUND_EXTENSIONS]
        .iter()
        .any(|list| list.contains(&extension))
}

/// `sanitizePath`.
fn sanitize(raw: &str) -> Option<String> {
    if raw.is_empty() || js::len(raw) > 240 || raw.contains('\0') {
        return None;
    }
    let unified = raw.replace('\\', "/");
    let bytes = unified.as_bytes();
    if unified.starts_with('/') || (bytes.len() > 1 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':') {
        return None;
    }
    let mut parts = Vec::new();
    for part in unified.split('/') {
        match part {
            "" | "." => continue,
            ".." => return None,
            _ if part.chars().any(|c| "<>:\"|?*".contains(c) || c < ' ') => return None,
            _ => parts.push(part),
        }
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}

struct Checked {
    entries: Any,
    files: i32,
    bytes: i32,
}

fn text(text: &str) -> Any {
    Any::String(text.to_owned())
}

fn object(fields: Vec<(&str, Any)>) -> Any {
    Any::Object(fields.into_iter().map(|(name, value)| (name.to_owned(), value)).collect())
}

/// `checkManifest`: the rules for what a HUD may hold, with the sizes of what the author has uploaded.
async fn checked(ctx: &Ctx, user: &str, manifest: &[Entry]) -> Result<Checked, Fail> {
    if manifest.len() > MAX_FILES {
        return Err(refused(413, "Too many files"));
    }
    let mut seen = HashSet::new();
    for entry in manifest {
        let raw = &entry.path;
        let path = sanitize(raw).filter(|path| path == raw);
        let Some(path) = path else { return Err(refused(400, &format!("Invalid path: {raw}"))) };
        let first = path.split('/').next().unwrap_or_default().to_lowercase();
        if !ROOT_FOLDERS.contains(&first.as_str()) {
            let why = format!("Files must live under resource/, scripts/, materials/ or sound/: {path}");
            return Err(refused(400, &why));
        }
        if !is_allowed_extension(&extension(&path)) {
            return Err(refused(400, &format!("Unsupported file type: {path}")));
        }
        if !seen.insert(path.to_lowercase()) {
            return Err(refused(400, &format!("Duplicate path: {path}")));
        }
    }
    let hashes: Vec<String> = manifest
        .iter()
        .filter(|entry| !entry.deleted)
        .filter_map(|entry| entry.sha1.clone())
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    let mut sizes = HashMap::new();
    if !hashes.is_empty() {
        let sql = r#"select b.sha1, b.size from tf2_hud_user_blob o join tf2_hud_blob b on b.sha1 = o.sha1
            where o."userId" = $1 and o.sha1 = any($2)"#;
        let args: [&dyn Arg; 2] = [&user, &hashes];
        for row in ctx.db.all("tf2HudUserBlob.sizes", sql, &args).await? {
            sizes.insert(row.try_get::<_, String>(0)?, i64::from(row.try_get::<_, i32>(1)?));
        }
    }
    let (mut bytes, mut files) = (0i64, 0i32);
    let mut entries = Vec::with_capacity(manifest.len());
    for Entry { path, sha1, deleted } in manifest {
        if *deleted {
            entries.push(object(vec![("path", text(path)), ("deleted", Any::Bool(true))]));
            continue;
        }
        let Some((sha1, &size)) = sha1.as_ref().and_then(|sha1| Some((sha1, sizes.get(sha1)?))) else {
            return Err(refused(400, &format!("File contents for {path} have not been uploaded")));
        };
        bytes += size;
        files += 1;
        let most = most_bytes(path);
        if size > most {
            let megabytes = (most as f64 / MB as f64 + 0.5).floor();
            let why = format!("{path} is larger than {megabytes} MB, the limit for that file type");
            return Err(refused(413, &why));
        }
        entries.push(object(vec![("path", text(path)), ("sha1", text(sha1)), ("size", Any::Number(size as f64))]));
    }
    if bytes > MAX_TOTAL_BYTES {
        return Err(refused(413, &format!("This HUD is larger than {} MB", MAX_TOTAL_BYTES / MB)));
    }
    Ok(Checked { entries: Any::Array(entries), files, bytes: bytes as i32 })
}

/// A stored manifest, to be checked again.
fn stored(entries: &[Any]) -> Result<Vec<Entry>, Fail> {
    let entry = |value: &Any| {
        let path = value.get("path").and_then(Any::as_str).ok_or_else(|| Fail::broke("a manifest entry has no path"))?;
        let deleted = match value.get("deleted") {
            None | Some(Any::Null | Any::Bool(false)) => false,
            Some(Any::Number(number)) => *number != 0.0,
            Some(Any::String(text)) => !text.is_empty(),
            Some(_) => true,
        };
        let sha1 = value.get("sha1").and_then(Any::as_str).filter(|sha1| !sha1.is_empty());
        Ok(Entry { path: path.to_owned(), sha1: sha1.map(str::to_owned), deleted })
    };
    entries.iter().map(entry).collect()
}

/* ───────────── writes ───────────── */

/// `writeVersion`: adds a version, or folds an autosave into the last one.
async fn write_version(ctx: &Ctx, hud: &str, what: &Checked, message: &str, autosave: bool) -> Result<(), Fail> {
    let tx = ctx.db.begin().await?;
    let sql = r#"select "latestVersion" from tf2_hud where id = $1"#;
    let row = tx.one("tf2Hud.version", sql, &[&hud]).await?.ok_or_else(not_found)?;
    let mut number: i32 = row.try_get(0)?;
    let latest = if number == 0 {
        None
    } else {
        let sql = r#"select autosave, "createdAt" from tf2_hud_version where "hudId" = $1 and number = $2"#;
        let args: [&dyn Arg; 2] = [&hud, &number];
        tx.one("tf2HudVersion.latestOf", sql, &args).await?
    };
    let now = At::now();
    let fold = match &latest {
        Some(row) if autosave => {
            row.try_get::<_, bool>(0)? && now.0 - row.try_get::<_, At>(1)?.0 < AUTOSAVE_WINDOW_MS
        }
        _ => false,
    };
    if fold {
        let sql = r#"update tf2_hud_version set manifest = $3, "fileCount" = $4, "totalBytes" = $5
            where "hudId" = $1 and number = $2"#;
        let args: [&dyn Arg; 5] = [&hud, &number, &what.entries, &what.files, &what.bytes];
        tx.all("tf2HudVersion.fold", sql, &args).await?;
    } else {
        number += 1;
        let version = id::cuid();
        let sql = r#"insert into tf2_hud_version (id, "hudId", number, message, autosave, manifest, "fileCount",
            "totalBytes") values ($1, $2, $3, $4, $5, $6, $7, $8)"#;
        let args: [&dyn Arg; 8] =
            [&version, &hud, &number, &message, &autosave, &what.entries, &what.files, &what.bytes];
        tx.all("tf2HudVersion.create", sql, &args).await?;
        let stale = number - MAX_VERSIONS;
        if stale > 0 {
            let sql = r#"delete from tf2_hud_version where "hudId" = $1 and number <= $2"#;
            let args: [&dyn Arg; 2] = [&hud, &stale];
            tx.all("tf2HudVersion.prune", sql, &args).await?;
        }
    }
    let sql = r#"update tf2_hud set "latestVersion" = $2, "fileCount" = $3, "totalBytes" = $4, "updatedAt" = $5
        where id = $1"#;
    let args: [&dyn Arg; 5] = [&hud, &number, &what.files, &what.bytes, &now];
    tx.all("tf2Hud.counts", sql, &args).await?;
    tx.commit().await
}

async fn quota(ctx: &Ctx, user: &str) -> Result<(), Fail> {
    let sql = r#"select count(*) from tf2_hud where "ownerId" = $1"#;
    let row = ctx.db.one("tf2Hud.count", sql, &[&user]).await?;
    let count: i64 = row.map(|row| row.try_get(0)).transpose()?.unwrap_or(0);
    if count >= MAX_HUDS { Err(refused(429, "HUD limit reached — delete one first")) } else { Ok(()) }
}

/// `slugify` of `lib/tf2-hud/zip/export.ts`.
fn slugify(name: &str) -> String {
    let mut slug = String::new();
    let mut gap = false;
    for c in name.to_lowercase().nfkd().filter(|c| !('\u{300}'..='\u{36f}').contains(c)) {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            if gap && !slug.is_empty() {
                slug.push('_');
            }
            gap = false;
            slug.push(c);
        } else {
            gap = true;
        }
    }
    slug.truncate(48);
    if slug.is_empty() { "my_hud".to_owned() } else { slug }
}

fn random<const N: usize>() -> Result<[u8; N], Fail> {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).map_err(Fail::broke)?;
    Ok(bytes)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

async fn unique_slug(ctx: &Ctx, title: &str) -> Result<String, Fail> {
    let mut base = slugify(title).replace('_', "-");
    base.truncate(40);
    for _ in 0..5 {
        let slug = format!("{base}-{}", hex(&random::<3>()?));
        if ctx.db.one("tf2Hud.slug", "select id from tf2_hud where slug = $1", &[&slug]).await?.is_none() {
            return Ok(slug);
        }
    }
    Ok(format!("{base}-{}", hex(&random::<6>()?)))
}

/// `createHud`.
async fn create_hud(ctx: &Ctx, user: &str, new: NewHud) -> Result<Detail, Fail> {
    quota(ctx, user).await?;
    let what = checked(ctx, user, &new.manifest).await?;
    let mut fork_of = None;
    if let Some(source) = new.fork_of.filter(|source| !source.is_empty()) {
        let sql = r#"select "ownerId", visibility::text, "moderatedAt" from tf2_hud where id = $1"#;
        if let Some(row) = ctx.db.one("tf2Hud.source", sql, &[&source]).await? {
            let (owner, visibility): (String, String) = (row.try_get(0)?, row.try_get(1)?);
            let moderated = row.try_get::<_, Option<At>>(2)?.is_some();
            if !moderated && (owner == user || visibility != "PRIVATE") {
                fork_of = Some(source);
            }
        }
    }
    let slug = unique_slug(ctx, &new.title).await?;
    let (hud, now) = (id::cuid(), At::now());
    let sql = r#"insert into tf2_hud (id, "ownerId", slug, title, description, tags, visibility, "baseCommit",
        "forkOfId", "updatedAt") values ($1, $2, $3, $4, $5, $6, $7::text::tf2_hud_visibility, $8, $9, $10)"#;
    let args: [&dyn Arg; 10] = [
        &hud,
        &user,
        &slug,
        &new.title,
        &new.description,
        &new.tags,
        &new.visibility,
        &new.base_commit,
        &fork_of,
        &now,
    ];
    ctx.db.all("tf2Hud.create", sql, &args).await?;
    if let Some(source) = &fork_of {
        let sql = r#"update tf2_hud set "forkCount" = "forkCount" + 1, "updatedAt" = $2 where id = $1"#;
        let args: [&dyn Arg; 2] = [source, &At::now()];
        ctx.db.all("tf2Hud.forked", sql, &args).await?;
    }
    write_version(ctx, &hud, &what, new.message.as_deref().unwrap_or(""), false).await?;
    get_hud(ctx, &hud, Some(user)).await
}

async fn create(ctx: Ctx, new: NewHud) -> Result<Reply, Fail> {
    let user = ctx.me()?.id.clone();
    Ok(Reply::json(&create_hud(&ctx, &user, new).await?)?.status(StatusCode::CREATED))
}

async fn update(ctx: Ctx, change: Change) -> Result<Json<Detail>, Fail> {
    let user = ctx.me()?.id.clone();
    let key = ctx.param("id");
    let current = owned(&ctx, key, &user).await?;
    // A removed HUD stays private and keeps its name and text: the owner can still edit its files.
    if current.moderated
        && (change.visibility.is_some_and(|visibility| visibility != "PRIVATE")
            || change.title.as_ref().is_some_and(|title| *title != current.summary.title)
            || change.description.as_ref().is_some_and(|text| *text != current.summary.description)
            || change.tags.as_ref().is_some_and(|tags| tags.join("\n") != current.summary.tags.join("\n")))
    {
        return Err(removed());
    }
    let what = match &change.manifest {
        Some(manifest) => Some(checked(&ctx, &user, manifest).await?),
        None => None,
    };
    if change.title.is_some() || change.description.is_some() || change.tags.is_some() || change.visibility.is_some() {
        let mut sql = Sql::new("update tf2_hud set ");
        let now = sql.arg(At::now());
        sql.push(&format!(r#""updatedAt" = {now}"#));
        if let Some(title) = change.title {
            let title = sql.arg(title);
            sql.push(&format!(", title = {title}"));
        }
        if let Some(description) = change.description {
            let description = sql.arg(description);
            sql.push(&format!(", description = {description}"));
        }
        if let Some(tags) = change.tags {
            let tags = sql.arg(tags);
            sql.push(&format!(", tags = {tags}"));
        }
        if let Some(visibility) = change.visibility {
            let visibility = sql.arg(visibility);
            sql.push(&format!(", visibility = {visibility}::text::tf2_hud_visibility"));
        }
        let key = sql.arg(key.to_owned());
        sql.push(&format!(" where id = {key} returning id"));
        // Node's update throws for a row that is not there, as when a slug is given.
        if sql.one(&ctx.db, "tf2Hud.update").await?.is_none() {
            return Err(Fail::broke("no HUD to update"));
        }
    }
    if let Some(what) = what {
        let message = change.message.as_deref().unwrap_or("");
        write_version(&ctx, key, &what, message, change.autosave.unwrap_or(false)).await?;
    }
    Ok(Json(get_hud(&ctx, key, Some(&user)).await?))
}

async fn delete(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let user = &ctx.me()?.id;
    let key = ctx.param("id");
    let hud = owned(&ctx, key, user).await?;
    let tx = ctx.db.begin().await?;
    if let Some(source) = &hud.fork_of_id {
        let sql = r#"update tf2_hud set "forkCount" = "forkCount" - 1, "updatedAt" = $2
            where id = $1 and "forkCount" > 0"#;
        let args: [&dyn Arg; 2] = [source, &At::now()];
        tx.all("tf2Hud.unforked", sql, &args).await?;
    }
    if tx.one("tf2Hud.delete", "delete from tf2_hud where id = $1 returning id", &[&key]).await?.is_none() {
        return Err(Fail::broke("no HUD to delete"));
    }
    tx.commit().await?;
    Ok(no_content())
}

async fn fork(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let user = ctx.me()?.id.clone();
    let source = readable(&ctx, ctx.param("id"), Some(&user)).await?;
    // Not even its owner copies a removed HUD.
    if source.moderated {
        return Err(removed());
    }
    quota(&ctx, &user).await?;
    let manifest = stored(&latest_manifest(&ctx, &source.summary.id).await?)?;
    let hashes: Vec<String> =
        manifest.iter().filter_map(|entry| entry.sha1.clone()).collect::<HashSet<_>>().into_iter().collect();
    // Reading the source is what entitles the forker to its blobs.
    if !hashes.is_empty() {
        let sql = r#"insert into tf2_hud_user_blob ("userId", sha1) select $1, unnest($2::text[])
            on conflict do nothing"#;
        let args: [&dyn Arg; 2] = [&user, &hashes];
        ctx.db.all("tf2HudUserBlob.fork", sql, &args).await?;
    }
    let title = format!("{} (copy)", source.summary.title);
    let mut cut = js::head(&title, 80).to_owned();
    // JavaScript cuts a character of two units in half, which the database keeps as U+FFFD.
    if cut.len() < title.len() && js::len(&cut) < 80 {
        cut.push('\u{FFFD}');
    }
    let new = NewHud {
        title: cut,
        description: source.summary.description,
        tags: source.summary.tags,
        visibility: "PRIVATE",
        manifest,
        base_commit: source.base_commit,
        fork_of: Some(source.summary.id),
        message: Some(format!("Forked from {}", source.summary.title)),
    };
    Ok(Reply::json(&create_hud(&ctx, &user, new).await?)?.status(StatusCode::CREATED))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Liked {
    liked: bool,
    like_count: i32,
}

async fn like(ctx: Ctx, (): ()) -> Result<Json<Liked>, Fail> {
    let user = &ctx.me()?.id;
    let hud = readable(&ctx, ctx.param("id"), Some(user)).await?;
    if hud.moderated {
        return Err(removed());
    }
    let hud = &hud.summary.id;
    let args: [&dyn Arg; 2] = [user, hud];
    let tx = ctx.db.begin().await?;
    let sql = r#"select "userId" from tf2_hud_like where "userId" = $1 and "hudId" = $2"#;
    let had = tx.one("tf2HudLike.one", sql, &args).await?.is_some();
    let step = if had {
        let sql = r#"delete from tf2_hud_like where "userId" = $1 and "hudId" = $2 returning "userId""#;
        if tx.one("tf2HudLike.delete", sql, &args).await?.is_none() {
            return Err(Fail::broke("the like was already gone"));
        }
        -1
    } else {
        tx.all("tf2HudLike.create", r#"insert into tf2_hud_like ("userId", "hudId") values ($1, $2)"#, &args).await?;
        1
    };
    let sql = r#"update tf2_hud set "likeCount" = "likeCount" + $2, "updatedAt" = $3 where id = $1
        returning "likeCount""#;
    let args: [&dyn Arg; 3] = [hud, &step, &At::now()];
    let row = tx.one("tf2Hud.liked", sql, &args).await?.ok_or_else(|| Fail::broke("no HUD to like"))?;
    let count: i32 = row.try_get(0)?;
    tx.commit().await?;
    Ok(Json(Liked { liked: !had, like_count: if had { count.max(0) } else { count } }))
}

#[derive(Serialize)]
struct Done {
    success: bool,
}

async fn download(ctx: Ctx, (): ()) -> Result<Json<Done>, Fail> {
    let viewer = ctx.member().map(|user| user.id.clone());
    let hud = readable(&ctx, ctx.param("id"), viewer.as_deref()).await?;
    if hud.summary.visibility != "PRIVATE" && !hud.moderated {
        let sql = r#"update tf2_hud set "downloadCount" = "downloadCount" + 1, "updatedAt" = $2 where id = $1"#;
        let args: [&dyn Arg; 2] = [&hud.summary.id, &At::now()];
        ctx.db.all("tf2Hud.downloaded", sql, &args).await?;
    }
    Ok(Json(Done { success: true }))
}

#[derive(Serialize)]
struct Token {
    token: String,
}

async fn share(ctx: Ctx, (): ()) -> Result<Json<Token>, Fail> {
    let user = &ctx.me()?.id;
    let key = ctx.param("id");
    owned(&ctx, key, user).await?;
    let sql = r#"select token from tf2_hud_share where "hudId" = $1 limit 1"#;
    if let Some(row) = ctx.db.one("tf2HudShare.of", sql, &[&key]).await? {
        return Ok(Json(Token { token: row.try_get(0)? }));
    }
    let token = URL_SAFE_NO_PAD.encode(random::<18>()?);
    let share = id::cuid();
    let sql = r#"insert into tf2_hud_share (id, "hudId", token) values ($1, $2, $3)"#;
    let args: [&dyn Arg; 3] = [&share, &key, &token];
    ctx.db.all("tf2HudShare.create", sql, &args).await?;
    Ok(Json(Token { token }))
}

async fn unshare(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let user = &ctx.me()?.id;
    let key = ctx.param("id");
    owned(&ctx, key, user).await?;
    ctx.db.all("tf2HudShare.revoke", r#"delete from tf2_hud_share where "hudId" = $1"#, &[&key]).await?;
    Ok(no_content())
}

async fn restore(ctx: Ctx, (): ()) -> Result<Json<Detail>, Fail> {
    let user = ctx.me()?.id.clone();
    let number = js::parse_int(ctx.param("n")).filter(|n| n.is_finite() && *n >= 1.0);
    let Some(number) = number else { return Err(refused(400, "Invalid version")) };
    let key = ctx.param("id");
    owned(&ctx, key, &user).await?;
    // Past what the column holds, the database refuses Node's question.
    if number > f64::from(i32::MAX) {
        return Err(Fail::broke("no such version number"));
    }
    let number = number as i32;
    let sql = r#"select manifest from tf2_hud_version where "hudId" = $1 and number = $2"#;
    let args: [&dyn Arg; 2] = [&key, &number];
    let row = ctx.db.one("tf2HudVersion.one", sql, &args).await?.ok_or_else(not_found)?;
    let manifest = match row.try_get(0)? {
        Any::Array(entries) => stored(&entries)?,
        _ => Vec::new(),
    };
    let what = checked(&ctx, &user, &manifest).await?;
    write_version(&ctx, key, &what, &format!("Restored v{number}"), false).await?;
    Ok(Json(get_hud(&ctx, key, Some(&user)).await?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_is_as_node_takes_it() {
        assert_eq!(sanitize("resource\\ui/./a.res"), Some("resource/ui/a.res".to_owned()));
        for bad in ["", "/a", "c:/a", "a/../b", "a/b?", "a/\u{1}", "."] {
            assert_eq!(sanitize(bad), None, "{bad}");
        }
        assert_eq!((extension("a/.res"), extension("a/b.VTF")), (String::new(), "vtf".to_owned()));
    }

    #[test]
    fn a_slug_is_made_as_node_makes_it() {
        assert_eq!(slugify("  Éco HUD — v2!  "), "eco_hud_v2");
        assert_eq!(slugify("日本"), "my_hud");
    }
}
