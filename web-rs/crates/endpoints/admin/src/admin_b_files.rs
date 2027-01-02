//! The desk's removals that reach the file store (`lib/albums.admin.server.ts`, the books of `lib/library`), and the
//! check that the library's files are there (`lib/library/storage-health.server.ts`).

use http::Method;
use serde::Serialize;
use tokio::task::JoinSet;
use tokio_postgres::Row;

use super::admin::log_action;
use super::admin_desk_ops::audit;
use crate::endpoint::{Ctx, Endpoint, Who, endpoint};
use crate::fail::Fail;
use crate::js;
use crate::limit::WRITE;
use crate::reply::Reply;
use crate::storage::{self, Storage};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::DELETE, "/api/admin/albums/$id", remove_album),
        endpoint(Method::DELETE, "/api/admin/albums/$id/slides/$slideId", remove_slide).limit(WRITE.by_member()),
        endpoint(Method::DELETE, "/api/admin/library/$id", remove_book),
        endpoint(Method::GET, "/api/admin/library/storage-health", storage_health),
    ]
    .into_iter()
    .map(|endpoint| endpoint.for_whom(Who::Admin))
    .collect()
}

#[derive(Serialize)]
struct Success {
    success: bool,
}

/// The keys of a slide's row from its column `from`: `fullKey`, `srcKey`, `thumbKey`, the empty ones left out.
fn slide_keys(row: &Row, from: usize, keys: &mut Vec<String>) -> Result<(), Fail> {
    for at in from..from + 3 {
        keys.extend(row.try_get::<_, Option<String>>(at)?.filter(|key| !key.is_empty()));
    }
    Ok(())
}

/// Each object is deleted and forgotten by the CDN; one that stays does not stop the removal, as in Node.
async fn remove_keys(store: &Storage, keys: &[String]) {
    for key in keys {
        if let Err(error) = store.delete(key).await {
            eprintln!("[albums] could not delete {key}: {error:?}");
        }
        storage::purge(key).await;
    }
}

async fn remove_album(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let album = ctx.param("id");
    if ctx.db.one("album.byId", "select id from album where id = $1", &[&album]).await?.is_none() {
        return Ok(Reply::error(404, "Album not found."));
    }
    let sql = r#"select "fullKey", "srcKey", "thumbKey" from album_slide where "albumId" = $1"#;
    let mut keys = Vec::new();
    for row in &ctx.db.all("albumSlide.keys", sql, &[&album]).await? {
        slide_keys(row, 0, &mut keys)?;
    }
    remove_keys(&ctx.storage, &keys).await;
    // Of two at once the second finds no row, which is Node's failed `delete`.
    if ctx.db.all("album.delete", "delete from album where id = $1 returning id", &[&album]).await?.is_empty() {
        return Err(Fail::broke("the album went while it was being removed"));
    }
    log_action(&ctx, &ctx.me()?.id, "album.delete", "Album", album, None).await;
    Reply::json(&Success { success: true })
}

async fn remove_slide(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let (album, slide) = (ctx.param("id"), ctx.param("slideId"));
    let sql = r#"select "fullKey", "srcKey", "thumbKey" from album_slide where id = $1 and "albumId" = $2"#;
    let Some(row) = ctx.db.one("albumSlide.ofAlbum", sql, &[&slide, &album]).await? else {
        return Ok(Reply::error(404, "Slide not found."));
    };
    let mut keys = Vec::new();
    slide_keys(&row, 0, &mut keys)?;
    remove_keys(&ctx.storage, &keys).await;
    let sql = "delete from album_slide where id = $1 returning id";
    if ctx.db.all("albumSlide.delete", sql, &[&slide]).await?.is_empty() {
        return Err(Fail::broke("the slide went while it was being removed"));
    }
    log_action(&ctx, &ctx.me()?.id, "album.slide-delete", "AlbumSlide", slide, None).await;
    Reply::json(&Success { success: true })
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

/// `isSafeLibraryId`.
fn safe(id: &str) -> bool {
    !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

async fn remove_book(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let id = ctx.param("id");
    let missing = || Reply::error(404, "Not found.");
    if !safe(id) {
        return Ok(missing());
    }
    let sql = r#"select "pdfKey", "coverKey", title from library_document where id = $1"#;
    let Some(row) = ctx.db.one("libraryDocument.byId", sql, &[&id]).await? else { return Ok(missing()) };
    let file: String = row.try_get(0)?;
    let cover: Option<String> = row.try_get(1)?;
    let title: String = row.try_get(2)?;
    for key in std::iter::once(file).chain(cover).filter(|key| !key.is_empty()) {
        if let Err(error) = ctx.storage.delete(&key).await {
            eprintln!("[library] could not delete {key}: {error:?}");
        }
    }
    let sql = "delete from library_document where id = $1 returning id";
    if ctx.db.all("libraryDocument.delete", sql, &[&id]).await?.is_empty() {
        return Err(Fail::broke("the book went while it was being removed"));
    }
    let me = ctx.me()?.id.clone();
    let detail = js::stored(&title, 120);
    audit(&ctx, &me, "library.delete", "LibraryDocument", Some(id), Some(&detail)).await;
    Reply::json(&Done { ok: true })
}

#[derive(Serialize)]
struct Missing {
    slug: String,
    title: String,
    key: String,
}

#[derive(Serialize)]
struct Health {
    durable: bool,
    backend: &'static str,
    bucket: Option<String>,
    total: usize,
    missing: Vec<Missing>,
}

/// How many files are asked about at once.
const AT_ONCE: usize = 8;

async fn storage_health(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let set = |name: &str| std::env::var(name).ok().filter(|value| !value.is_empty());
    let durable = ["S3_BUCKET", "S3_ENDPOINT", "S3_ACCESS_KEY_ID", "S3_SECRET_ACCESS_KEY"]
        .into_iter()
        .all(|name| set(name).is_some());
    let sql = r#"select slug, title, "pdfKey" from library_document order by "createdAt" desc, id limit 2000"#;
    let rows = ctx.db.all("libraryDocument.storage", sql, &[]).await?;
    let total = rows.len();
    let mut asked = JoinSet::new();
    let mut missing = Vec::new();
    for row in &rows {
        let Some(key) = row.try_get::<_, Option<String>>(2)?.filter(|key| !key.is_empty()) else { continue };
        let book = Missing { slug: row.try_get(0)?, title: row.try_get(1)?, key };
        if asked.len() >= AT_ONCE
            && let Some(answer) = asked.join_next().await
        {
            missing.extend(answer.map_err(Fail::broke)?);
        }
        let app = ctx.app.clone();
        asked.spawn(async move { app.storage.size(&book.key).await.is_none().then_some(book) });
    }
    while let Some(answer) = asked.join_next().await {
        missing.extend(answer.map_err(Fail::broke)?);
    }
    let backend = if durable {
        "Object storage (S3 / Cloudflare R2)"
    } else {
        "Local filesystem \u{2014} EPHEMERAL: files vanish when the container recycles"
    };
    let bucket = set("S3_BUCKET").filter(|_| durable);
    Reply::json(&Health { durable, backend, bucket, total, missing })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A removal that runs a second time, or beside another, finds its files gone and goes on.
    #[tokio::test]
    async fn keys_are_removed_twice_without_harm() {
        let folder = std::env::temp_dir().join(format!("remove-twice-{}", crate::id::hex::<8>()));
        let store = Storage::folder(folder.clone());
        store.put("albums/a/1-src.webp", bytes::Bytes::from_static(b"x"), "image/webp").await.unwrap();
        let keys = ["albums/a/1-src.webp".to_owned(), "albums/a/never.webp".to_owned()];
        for _ in 0..2 {
            remove_keys(&store, &keys).await;
            assert!(store.size(&keys[0]).await.is_none());
            assert!(store.delete(&keys[0]).await.is_ok());
        }
        let _ = std::fs::remove_dir_all(folder);
    }
}
