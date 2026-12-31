//! A song's cover art, and an admin taking a song down (`features/slice-it`). A cover kept the old way, as a file of
//! Node's folder, stays Node's to send.

use http::{Method, StatusCode, header};

use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id::cuid;
use crate::js::At;
use crate::limit::WRITE;
use crate::reply::Reply;
use crate::valid::{self, object};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/slice-it/songs/$id/cover", cover).for_whom(Who::Anybody),
        endpoint(Method::POST, "/api/slice-it/admin/takedown", take_down).for_whom(Who::Admin).limit(WRITE),
    ]
}

fn missing() -> Reply {
    let mut reply = Reply::empty(404).header(header::CONTENT_TYPE, "text/plain;charset=UTF-8");
    reply.body = "Not Found".into();
    reply
}

async fn cover(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = r#"select "coverUrl", "isPublic", "uploadedBy"::text from song where id = $1"#;
    let Some(song) = ctx.db.one("song.cover", sql, &[&ctx.param("id")]).await? else { return Ok(missing()) };
    let (url, public, uploader): (Option<String>, bool, Option<String>) =
        (song.try_get(0)?, song.try_get(1)?, song.try_get(2)?);
    let own = ctx.member().map(|user| user.id.as_str()) == uploader.as_deref();
    let Some(url) = url.filter(|url| !url.is_empty() && (public || own)) else { return Ok(missing()) };
    if !url.starts_with("slice-it/covers/") {
        return Err(Fail::Node);
    }
    let Some(file) = ctx.storage.get(&url).await? else { return Ok(missing()) };
    let kept = if public { "public, max-age=86400, stale-while-revalidate=604800" } else { "private, max-age=3600" };
    let mut reply = Reply::empty(StatusCode::OK.as_u16())
        .header(header::CONTENT_TYPE, "image/webp")
        .header(header::CACHE_CONTROL, kept);
    reply.body = file.body;
    Ok(reply)
}

struct Claim {
    song: String,
    reason: String,
}

impl Input for Claim {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        Ok(Claim {
            song: fields.must("songId", valid::text(1..=64))?.to_owned(),
            reason: fields.must("reason", valid::trimmed(1..=500))?.to_owned(),
        })
    }
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct TakenDown {
    success: bool,
    took_down: bool,
}

/// The row stays, with its scores; the audio goes.
async fn take_down(ctx: Ctx, claim: Claim) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let now = At::now();
    let sql = r#"update song set "isPublic" = false, "takenDownAt" = $2, "takedownReason" = $3, "updatedAt" = $2
        where id = $1 and "takenDownAt" is null returning "audioUrl""#;
    let Some(song) = ctx.db.one("song.takeDown", sql, &[&claim.song, &now, &claim.reason]).await? else {
        return Reply::json(&TakenDown { success: true, took_down: false });
    };
    let audio: String = song.try_get(0)?;
    // After the row: a store that fails must not leave the song playable.
    if ctx.storage.delete(&audio).await.is_err() {
        eprintln!("[slice-it] takedown storage delete failed {}", claim.song);
    }
    ctx.cache.drop_prefix("slice-it:shelf:").await;
    let sql = r#"insert into admin_audit_log (id, "adminId", action, "targetType", "targetId", detail)
        values ($1, $2, 'slice_it.takedown', 'song', $3, $4)"#;
    // As Node has it, the audit does not undo what is done.
    let _ = ctx.db.all("adminAuditLog.create", sql, &[&cuid(), me, &claim.song, &claim.reason]).await;
    Reply::json(&TakenDown { success: true, took_down: true })
}
