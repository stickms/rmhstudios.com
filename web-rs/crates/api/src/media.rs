//! `lib/media`: one way in for every upload (`ingest.server.ts`), the daily allowance, and tying an upload to a post.
//!
//! An endpoint: `media::prepare(data, surface)`, then its own check of the bytes to be stored where Node has `reserve`,
//! then `Prepared::store`. Nothing is written before `store`.

use bytes::Bytes;
use serde::Serialize;

use crate::App;
use crate::endpoint::Ctx;
use crate::entitle::Tier;
use crate::fail::Fail;
use crate::js::{At, DAY};
use crate::limit::Limit;
use crate::picture::{self, Format, Want};
use crate::reply::Reply;
use crate::sniff;
use crate::storage::keys;

pub const MAX_MEDIA_PER_POST: usize = 4;
/// `ORPHAN_TTL_MS`: how long an upload that no post took is kept.
pub const ORPHAN_TTL: i64 = DAY;

/// `POLICIES`: what each place that takes a picture allows and makes of it.
#[derive(Clone, Copy, Debug)]
pub struct Surface {
    pub most_bytes: usize,
    /// Else still pictures alone.
    pub gif: bool,
    /// Ascending; the last is the one a row points at.
    pub widths: &'static [u32],
    pub quota: bool,
    place: Place,
    /// Its name says how large the picture is.
    tagged: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Place {
    Feed,
    Avatar,
    Album,
}

const MB: usize = 1024 * 1024;
const fn surface(most: usize, gif: bool, widths: &'static [u32], quota: bool) -> Surface {
    Surface { most_bytes: most * MB, gif, widths, quota, place: Place::Feed, tagged: false }
}

pub const AVATAR: Surface = Surface { place: Place::Avatar, ..surface(5, false, &[512], false) };
pub const POST: Surface = Surface { tagged: true, ..surface(5, true, &[2048], true) };
pub const ALBUM: Surface = Surface { place: Place::Album, ..surface(64, true, &[400, 1600, 4096], false) };
pub const LIBRARY: Surface = surface(2, false, &[1000], false);
pub const BUILD: Surface = surface(5, false, &[1280], false);
pub const FLASHCARD: Surface = surface(5, false, &[400, 1200], true);
pub const CHAT: Surface = Surface { tagged: true, ..surface(5, true, &[2048], true) };

/// `IngestError`: the sender's doing, in words they may be shown.
#[derive(Debug)]
pub struct Refusal {
    pub status: u16,
    pub message: String,
}

impl Refusal {
    fn new(status: u16, message: impl Into<String>) -> Refusal {
        Refusal { status, message: message.into() }
    }

    /// `Response.json({ error: err.message }, { status: err.status })`.
    pub fn reply(&self) -> Reply {
        Reply::error(self.status, &self.message)
    }
}

pub struct Prepared {
    surface: Surface,
    /// Ascending by width.
    pictures: Vec<picture::Picture>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Stored {
    pub key: String,
    pub url: String,
    #[serde(rename = "contentType")]
    pub content_type: &'static str,
    pub bytes: usize,
    pub width: u32,
    pub height: u32,
}

/// The checks and the work, in Node's order: size, kind, the daily allowance, then the encode. `tier` is needed only
/// where the surface counts against the allowance, and without one nothing is counted, as in Node.
pub async fn prepare(
    ctx: &Ctx,
    data: Bytes,
    surface: Surface,
    tier: Option<Tier>,
) -> Result<Result<Prepared, Refusal>, Fail> {
    if data.is_empty() {
        return Ok(Err(Refusal::new(400, "No file provided.")));
    }
    if data.len() > surface.most_bytes {
        let most = (surface.most_bytes + MB / 2) / MB;
        return Ok(Err(Refusal::new(413, format!("File too large. Maximum size is {most} MB."))));
    }
    let kind = sniff::image_type(&data).filter(|kind| match *kind {
        "image/png" | "image/jpeg" | "image/webp" => true,
        "image/gif" => surface.gif,
        _ => false,
    });
    let Some(kind) = kind else {
        let allowed = if surface.gif { "PNG, JPEG, WEBP, GIF" } else { "PNG, JPEG, WEBP" };
        return Ok(Err(Refusal::new(400, format!("Unsupported image format. Allowed: {allowed}."))));
    };
    if surface.quota
        && let (Some(tier), Some(user)) = (tier, ctx.member())
        && !within_quota(ctx, &user.id, tier).await
    {
        return Ok(Err(Refusal::new(429, "Daily upload limit reached.")));
    }
    let animated = kind == "image/gif";
    let mut pictures = Vec::with_capacity(surface.widths.len());
    for width in surface.widths {
        let want = Want {
            width: Some(*width),
            height: Some(*width),
            quality: 82,
            format: Format::Webp,
            animated,
            upright: !animated,
        };
        match picture::optimize(data.clone(), want).await {
            Ok(made) => pictures.push(made),
            // As Node's decoder, which throws: a picture that cannot be read is not kept.
            Err(why) => return Err(Fail::broke(format!("a picture could not be read: {}", why.0))),
        }
    }
    pictures.sort_by_key(|made| made.width);
    Ok(Ok(Prepared { surface, pictures }))
}

/// `checkDailyUploadQuota`, under Node's key.
pub async fn within_quota(app: &App, member: &str, tier: Tier) -> bool {
    let most = match tier {
        Tier::Free => 0.0,
        Tier::Starter => 200.0,
        Tier::Pro => 1000.0,
        Tier::Enterprise => 5000.0,
    };
    app.limiter.check(&Limit::new("media-quota", most, DAY as u64).exact(), member).await.is_none()
}

fn random_below_a_billion() -> u64 {
    let mut bytes = [0u8; 4];
    let _ = getrandom::fill(&mut bytes);
    u64::from(u32::from_le_bytes(bytes)) % 1_000_000_000
}

impl Prepared {
    /// How many bytes `store` will write, for a cap on what is kept (`reserve`).
    pub fn bytes(&self) -> usize {
        self.pictures.iter().map(|made| made.data.len()).sum()
    }

    /// Writes every size and gives the largest, and all of them smallest first. `owner` begins the name, which is what
    /// says whose the file is; `entity` is the album's id.
    pub async fn store(&self, app: &App, owner: &str, entity: Option<&str>) -> Result<(Stored, Vec<Stored>), Fail> {
        let unique = format!("{}-{}", At::now().0, random_below_a_billion());
        let cdn = &app.build.cdn;
        let mut all = Vec::with_capacity(self.pictures.len());
        for (i, made) in self.pictures.iter().enumerate() {
            let largest = i + 1 == self.pictures.len();
            let suffix = if largest { String::new() } else { format!("-{}", made.width) };
            let mut name = format!("{owner}-{unique}{suffix}.webp");
            if self.surface.tagged {
                name = keys::with_dimensions(&name, made.width, made.height);
            }
            let (key, url) = match self.surface.place {
                Place::Avatar => (format!("{}{name}", keys::USER_AVATARS), keys::user_avatar_url(cdn, &name)),
                Place::Feed => (format!("{}{name}", keys::FEED_IMAGES), keys::feed_image_url(cdn, &name)),
                Place::Album => {
                    let album = entity.ok_or_else(|| Fail::broke("Album slides need an album id."))?;
                    if !keys::is_safe_filename(album) {
                        return Err(Fail::broke("not an album's id"));
                    }
                    let key = format!("{}{album}/{name}", keys::ALBUMS);
                    let url = keys::album_asset_url(cdn, &key);
                    (key, url)
                }
            };
            all.push(Stored {
                key,
                url,
                content_type: made.content_type,
                bytes: made.data.len(),
                width: made.width,
                height: made.height,
            });
        }
        for (made, stored) in self.pictures.iter().zip(&all) {
            app.storage.put(&stored.key, made.data.clone(), made.content_type).await?;
        }
        let full = all.last().cloned().ok_or_else(|| Fail::broke("a surface without a size"))?;
        Ok((full, all))
    }
}

/// `newMediaId`: `media_` and 21 letters.
pub fn new_id() -> String {
    const LETTERS: &[u8; 64] = b"useandom-26T198340PX75pxJACKVERYMINDBUSHWOLF_GQZbfghjklqvwyzrict";
    let mut bytes = [0u8; 21];
    let _ = getrandom::fill(&mut bytes);
    let id: String = bytes.iter().map(|byte| char::from(LETTERS[usize::from(byte & 63)])).collect();
    format!("media_{id}")
}

/// A `Media` row for an upload that a post will take by its id (`IngestCtx.record`, `createMediaFromUpload`). **It is a
/// claim ticket**: the sweep deletes the object a day later unless a post takes it, so make one only for such a caller.
pub async fn record(app: &App, owner: &str, file: &Stored, now: At) -> Result<(String, At), Fail> {
    let id = new_id();
    let sql = r#"insert into "Media" (id, "userId", key, url, "contentType", bytes, status, "createdAt")
        values ($1, $2, $3, $4, $5, $6, 'PENDING', $7)"#;
    let bytes = i32::try_from(file.bytes).map_err(Fail::broke)?;
    app.db.all("media.create", sql, &[&id, &owner, &file.key, &file.url, &file.content_type, &bytes, &now]).await?;
    Ok((id, At(now.0 + ORPHAN_TTL)))
}

/// `resolveMediaForPost`: the addresses of `ids` in their order, now the post's. In the transaction that writes the
/// post: an `Err` of words means nothing of it may be kept, so drop the transaction.
pub async fn attach(
    tx: &crate::db::Tx,
    member: &str,
    ids: &[String],
    post: &str,
) -> Result<Result<Vec<String>, &'static str>, Fail> {
    if ids.is_empty() {
        return Ok(Ok(Vec::new()));
    }
    if ids.len() > MAX_MEDIA_PER_POST {
        return Ok(Err("At most 4 images per post."));
    }
    if !ids.iter().all(|id| id.starts_with("media_")) {
        return Ok(Err("Media not found."));
    }
    let sql = r#"select id, url, "userId", status::text, "createdAt" from "Media" where id = any($1) for update"#;
    let rows = tx.all("media.ofPost", sql, &[&ids]).await?;
    let now = At::now();
    let mut urls = Vec::with_capacity(ids.len());
    for id in ids {
        let Some(row) = rows.iter().find(|row| row.get::<_, &str>(0) == id) else { return Ok(Err("Media not found.")) };
        // Another member's is as one that is not there.
        if row.get::<_, &str>(2) != member {
            return Ok(Err("Media not found."));
        }
        if row.get::<_, &str>(3) != "PENDING" {
            return Ok(Err("Media already attached to a post."));
        }
        // The sweep may have taken its file already.
        if row.get::<_, At>(4).0 < now.0 - ORPHAN_TTL {
            return Ok(Err("Media not found."));
        }
        urls.push(row.get::<_, String>(1));
    }
    let sql = r#"update "Media" set status = 'ATTACHED', "postId" = $2, "attachedAt" = $3
        where id = any($1) and status = 'PENDING' returning id"#;
    if tx.all("media.attach", sql, &[&ids, &post, &now]).await?.len() != ids.len() {
        return Ok(Err("One or more media were already attached."));
    }
    Ok(Ok(urls))
}
