//! The desk's albums (`lib/albums.admin.server.ts`): the list, a new one, its words and the order of things. What
//! stores or removes files (slides, deleting an album) is Node's.

use http::{Method, StatusCode};
use serde::Serialize;

use super::admin::log_action;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::At;
use crate::limit::WRITE;
use crate::reply::Reply;
use crate::valid::{No, array, object, text, trimmed};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/admin/albums", list),
        endpoint(Method::POST, "/api/admin/albums", create),
        endpoint(Method::PATCH, "/api/admin/albums/$id", patch),
        endpoint(Method::POST, "/api/admin/albums/$id/reorder", slide_order).limit(WRITE.by_member()),
        endpoint(Method::POST, "/api/admin/albums/reorder", album_order).limit(WRITE.by_member()),
    ]
    .into_iter()
    .map(|endpoint| endpoint.for_whom(Who::Admin))
    .collect()
}

fn refused(message: &str) -> Invalid {
    Invalid::Saying(Box::new(Reply::error(400, message)))
}

/// `albumAssetUrl`.
fn url(cdn: &str, key: &str) -> String {
    let suffix = key.strip_prefix("albums/").unwrap_or(key);
    if cdn.is_empty() { format!("/api/albums/asset/{suffix}") } else { format!("{cdn}/albums/{suffix}") }
}

#[derive(Serialize)]
struct Slide {
    id: String,
    #[serde(rename = "type")]
    kind: String,
    position: i32,
    thumb: String,
    src: String,
}

#[derive(Serialize)]
struct Album {
    id: String,
    slug: String,
    title: String,
    description: String,
    position: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    slides: Option<Vec<Slide>>,
}

#[derive(Serialize)]
struct Albums {
    albums: Vec<Album>,
}

#[derive(Serialize)]
struct One {
    album: Album,
}

async fn list(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let albums = r#"select id, slug, title, description, position from album order by position, "createdAt""#;
    let slides = r#"select "albumId", id, type, position, "srcKey", "thumbKey" from album_slide
        order by position, "createdAt""#;
    let (albums, slides) =
        tokio::try_join!(ctx.db.all("album.list", albums, &[]), ctx.db.all("albumSlide.list", slides, &[]))?;
    let mut by_album = std::collections::HashMap::<String, Vec<Slide>>::new();
    for row in &slides {
        by_album.entry(row.try_get(0)?).or_default().push(Slide {
            id: row.try_get(1)?,
            kind: row.try_get(2)?,
            position: row.try_get(3)?,
            thumb: url(&ctx.build.cdn, row.try_get(5)?),
            src: url(&ctx.build.cdn, row.try_get(4)?),
        });
    }
    let mut out = Vec::with_capacity(albums.len());
    for row in &albums {
        let id: String = row.try_get(0)?;
        out.push(Album {
            slides: Some(by_album.remove(&id).unwrap_or_default()),
            id,
            slug: row.try_get(1)?,
            title: row.try_get(2)?,
            description: row.try_get(3)?,
            position: row.try_get(4)?,
        });
    }
    Reply::json(&Albums { albums: out })
}

struct New {
    title: String,
    description: String,
}

impl Input for New {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let read = || -> Result<New, No> {
            let fields = object(given.body)?;
            Ok(New {
                title: fields.must("title", trimmed(1..=120))?.to_owned(),
                description: fields.maybe("description", trimmed(0..=2000))?.unwrap_or("").to_owned(),
            })
        };
        read().map_err(|_| refused("Title is required."))
    }
}

/// `slugifyAlbum`.
fn slug(title: &str) -> String {
    let lower = title.to_lowercase();
    let runs = lower.split(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit()));
    let slug = runs.filter(|run| !run.is_empty()).collect::<Vec<_>>().join("-");
    if slug.is_empty() { "album".to_owned() } else { slug }
}

async fn taken(ctx: &Ctx, slug: &str) -> Result<bool, Fail> {
    Ok(ctx.db.one("album.bySlug", "select id from album where slug = $1", &[&slug.to_owned()]).await?.is_some())
}

async fn create(ctx: Ctx, New { title, description }: New) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let base = slug(&title);
    let mut free = base.clone();
    let mut n = 2;
    while taken(&ctx, &free).await? {
        free = format!("{base}-{n}");
        n += 1;
    }
    let last = ctx.db.one("album.last", "select position from album order by position desc limit 1", &[]).await?;
    let position: i32 = match last {
        Some(row) => row.try_get::<_, i32>(0)? + 1,
        None => 0,
    };
    let album = Album { id: id::cuid(), slug: free, title, description, position, slides: Some(Vec::new()) };
    let sql = r#"insert into album (id, slug, title, description, position, "updatedAt")
        values ($1, $2, $3, $4, $5, $6)"#;
    let args = [
        &album.id as _,
        &album.slug as _,
        &album.title as _,
        &album.description as _,
        &album.position as _,
        &At::now() as _,
    ];
    ctx.db.all("album.create", sql, &args).await?;
    log_action(&ctx, me, "album.create", "Album", &album.id, Some(&album.title)).await;
    Reply::json(&One { album })
}

struct Patch {
    title: Option<String>,
    description: Option<String>,
}

impl Input for Patch {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let read = || -> Result<Patch, No> {
            let fields = object(given.body)?;
            Ok(Patch {
                title: fields.maybe("title", trimmed(1..=120))?.map(str::to_owned),
                description: fields.maybe("description", trimmed(0..=2000))?.map(str::to_owned),
            })
        };
        read().map_err(|_| refused("Nothing to update."))
    }
}

async fn patch(ctx: Ctx, Patch { title, description }: Patch) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    if title.is_none() && description.is_none() {
        return Ok(Reply::error(400, "Nothing to update."));
    }
    let album = ctx.param("id").to_owned();
    let sql = r#"update album set title = coalesce($2, title), description = coalesce($3, description),
        "updatedAt" = $4 where id = $1 returning id, slug, title, description, position"#;
    let Some(row) = ctx.db.one("album.update", sql, &[&album, &title, &description, &At::now()]).await? else {
        return Ok(Reply::error(404, "Album not found."));
    };
    let album = Album {
        id: row.try_get(0)?,
        slug: row.try_get(1)?,
        title: row.try_get(2)?,
        description: row.try_get(3)?,
        position: row.try_get(4)?,
        slides: None,
    };
    log_action(&ctx, me, "album.edit", "Album", &album.id, Some(&album.title)).await;
    Reply::json(&One { album })
}

struct Order<const MOST: usize>(Vec<String>);

impl<const MOST: usize> Input for Order<MOST> {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let read = || -> Result<Self, No> {
            let ids = object(given.body)?.must("ids", array(0..=MOST, text(0..=usize::MAX)))?;
            Ok(Order(ids.into_iter().map(str::to_owned).collect()))
        };
        read().map_err(|_| refused("Invalid order."))
    }
}

#[derive(Serialize)]
struct Done {
    success: bool,
}

fn done() -> Result<Reply, Fail> {
    Ok(Reply::json(&Done { success: true })?.status(StatusCode::OK))
}

async fn slide_order(ctx: Ctx, Order(ids): Order<5000>) -> Result<Reply, Fail> {
    let album = ctx.param("id").to_owned();
    let tx = ctx.db.begin().await?;
    for (position, slide) in ids.iter().enumerate() {
        let sql = r#"update album_slide set position = $3 where id = $1 and "albumId" = $2"#;
        tx.all("albumSlide.position", sql, &[slide, &album, &(position as i32)]).await?;
    }
    tx.commit().await?;
    done()
}

async fn album_order(ctx: Ctx, Order(ids): Order<1000>) -> Result<Reply, Fail> {
    let tx = ctx.db.begin().await?;
    for (position, album) in ids.iter().enumerate() {
        let sql = r#"update album set position = $2, "updatedAt" = $3 where id = $1"#;
        tx.all("album.position", sql, &[album, &(position as i32), &At::now()]).await?;
    }
    tx.commit().await?;
    done()
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_slug_is_of_small_letters_and_digits() {
        assert_eq!(super::slug("  Héllo, World 2! "), "h-llo-world-2");
        assert_eq!(super::slug("é é"), "album");
    }
}
