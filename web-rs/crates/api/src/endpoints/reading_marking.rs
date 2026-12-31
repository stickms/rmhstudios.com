//! A new highlight and a book put on a shelf (`createHighlight` of `lib/reading/highlights.server.ts`, `setShelf` of
//! `shelves.server.ts`). Both tell the member's webhooks, after the write.

use http::{Method, StatusCode};
use serde::Serialize;

use super::reading::{Entry, Highlight, Passage, VIEW, add_passages, forget, passage};
use crate::db::Arg;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::At;
use crate::limit::{Limit, WRITE};
use crate::reply::{Json, Reply};
use crate::{valid, webhooks};

const HIGHLIGHTS: Limit = Limit::new("reading-highlight", 60.0, 60_000);

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::POST, "/api/reading/highlights", create).limit(HIGHLIGHTS),
        endpoint(Method::PUT, "/api/reading/shelves", shelve).limit(WRITE),
    ]
}

const KINDS: &[&str] = &["library", "blog", "news"];

struct New {
    kind: &'static str,
    key: String,
    unit: String,
    exact: String,
    prefix: String,
    suffix: String,
    start: i32,
    end: i32,
    version: String,
    note: Option<String>,
    public: bool,
    passages: Vec<Passage>,
}

impl Input for New {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = valid::object(given.body)?;
        let short = |name: &str, most: usize| -> Result<String, valid::No> {
            Ok(fields.maybe(name, valid::text(0..=most))?.unwrap_or_default().to_owned())
        };
        let unit = short("unit", 16)?;
        // `/^[a-z]?\d*$/`.
        let digits = unit.strip_prefix(|c: char| c.is_ascii_lowercase()).unwrap_or(&unit);
        if !digits.bytes().all(|b| b.is_ascii_digit()) {
            return Err(Invalid::Body);
        }
        let new = New {
            kind: fields.must("kind", valid::one_of(KINDS))?,
            key: fields.must("key", valid::text(1..=200))?.to_owned(),
            unit,
            exact: fields.must("exact", valid::text(1..=2000))?.to_owned(),
            prefix: short("prefix", 64)?,
            suffix: short("suffix", 64)?,
            start: fields.must("start", valid::integer(0..=5_000_000))? as i32,
            end: fields.must("end", valid::integer(1..=5_000_000))? as i32,
            version: short("version", 16)?,
            note: fields.maybe("note", valid::trimmed(0..=2000))?.map(str::to_owned),
            public: fields.maybe("isPublic", valid::boolean)?.unwrap_or(false),
            passages: fields.maybe("passages", valid::array(0..=4, passage))?.unwrap_or_default(),
        };
        if new.end <= new.start {
            return Err(Invalid::Body);
        }
        Ok(new)
    }
}

#[derive(Serialize)]
struct One {
    highlight: Highlight,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Created<'a> {
    highlight_id: &'a str,
    doc_kind: &'a str,
    doc_key: &'a str,
    created_at: String,
}

async fn create(ctx: Ctx, new: New) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let now = At::now();
    let exists = match new.kind {
        "library" => {
            let sql = "select 1 from library_document where slug = $1 and not hidden";
            ctx.db.one("libraryDocument.open", sql, &[&new.key]).await?
        }
        "news" => {
            let sql = "select 1 from news_article where slug = $1 and status::text = 'PUBLISHED'";
            ctx.db.one("newsArticle.published", sql, &[&new.key]).await?
        }
        _ => {
            let sql = r#"select 1 from blog_post where slug = $1 and status = 'published' and "publishedAt" <= $2
                and not "newsroomOnly""#;
            ctx.db.one("blogPost.published", sql, &[&new.key, &now]).await?
        }
    };
    if exists.is_none() {
        return Ok(Reply::error(404, "Document not found"));
    }
    let sql = r#"select count(*) from reading_highlight
        where "userId" = $1 and "docKind" = $2::text::"ReadingDocKind" and "docKey" = $3"#;
    let args: [&dyn Arg; 3] = [&me, &new.kind, &new.key];
    let count = ctx.db.one("readingHighlight.ofDocumentCount", sql, &args).await?;
    if count.map_or(Ok(0), |row| row.try_get::<_, i64>(0))? >= 300 {
        return Ok(Reply::error(409, "Highlight limit reached for this document"));
    }
    let tx = ctx.db.begin().await?;
    let sql = format!(
        r#"insert into reading_highlight as h (id, "userId", "docKind", "docKey", unit, exact, prefix, suffix, start,
                "end", version, note, "isPublic", "updatedAt")
            values ($1, $2, $3::text::"ReadingDocKind", $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)
            returning {VIEW}"#
    );
    let row = id::cuid();
    let note = new.note.as_deref().filter(|note| !note.is_empty());
    let args: [&dyn Arg; 14] = [
        &row,
        &me,
        &new.kind,
        &new.key,
        &new.unit,
        &new.exact,
        &new.prefix,
        &new.suffix,
        &new.start,
        &new.end,
        &new.version,
        &note,
        &new.public,
        &now,
    ];
    let highlight = Highlight::read(&tx.must("readingHighlight.create", &sql, &args).await?)?;
    if new.public {
        add_passages(&tx, &row, &me, (new.kind, &new.key, &new.unit), &new.passages).await?;
    }
    let sql = r#"select "createdAt" from reading_highlight where id = $1"#;
    let made: At = tx.must("readingHighlight.madeAt", sql, &[&row]).await?.try_get(0)?;
    tx.commit().await?;
    forget(&ctx, new.kind, &new.key).await;
    // It names the document and the highlight, never its text or note.
    let data = Created { highlight_id: &row, doc_kind: new.kind, doc_key: &new.key, created_at: made.to_string() };
    webhooks::emit(&ctx.app, &me, "highlight.created", &data).await;
    Ok(Reply::json(&One { highlight })?.status(StatusCode::CREATED))
}

struct Shelve {
    slug: String,
    title: String,
    shelf: &'static str,
    pages: i32,
}

impl Input for Shelve {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = valid::object(given.body)?;
        // The book's own title is what is kept, so the body's is only checked.
        let title = fields.must("title", valid::text(1..=300))?.to_owned();
        Ok(Shelve {
            slug: fields.must("slug", valid::text(1..=200))?.to_owned(),
            title,
            shelf: fields.must("shelf", valid::one_of(&["want", "reading", "read"]))?,
            pages: fields.maybe("pages", valid::integer(0..=100_000))?.unwrap_or(0) as i32,
        })
    }
}

#[derive(Serialize)]
struct Shelved {
    entry: Entry,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Finished<'a> {
    doc_kind: &'a str,
    doc_key: &'a str,
    title: &'a str,
    finished_at: String,
}

async fn shelve(ctx: Ctx, new: Shelve) -> Result<Json<Shelved>, Fail> {
    let me = ctx.me()?.id.clone();
    let _ = &new.title;
    let sql = "select title, coalesce(pages, 0) from library_document where slug = $1 and not hidden";
    let Some(book) = ctx.db.one("libraryDocument.shelved", sql, &[&new.slug]).await? else {
        return Err(Reply::error(404, "Book not found").into());
    };
    let (title, book_pages): (String, i32) = (book.try_get(0)?, book.try_get(1)?);
    let sql = r#"select "finishedAt", pages from reading_shelf_entry where "userId" = $1 and "docSlug" = $2"#;
    let existing = ctx.db.one("readingShelfEntry.existing", sql, &[&me, &new.slug]).await?;
    let was: Option<At> = existing.as_ref().map(|row| row.try_get(0)).transpose()?.flatten();
    let had: i32 = existing.as_ref().map(|row| row.try_get(1)).transpose()?.unwrap_or(0);
    let now = At::now();
    let finished = (new.shelf == "read").then(|| was.unwrap_or(now));
    let pages = if book_pages > 0 {
        book_pages
    } else if new.pages != 0 {
        new.pages
    } else {
        had
    };
    let sql = r#"insert into reading_shelf_entry (id, "userId", "docSlug", title, shelf, pages, "finishedAt",
            "updatedAt") values ($1, $2, $3, $4, $5::text::"ReadingShelf", $6, $7, $8)
        on conflict ("userId", "docSlug") do update set title = excluded.title, shelf = excluded.shelf,
            pages = excluded.pages, "finishedAt" = excluded."finishedAt", "updatedAt" = excluded."updatedAt"
        returning "docSlug", title, shelf::text, pages, "finishedAt", "updatedAt""#;
    let row = id::cuid();
    let args: [&dyn Arg; 8] = [&row, &me, &new.slug, &title, &new.shelf, &pages, &finished, &now];
    let Some(row) = ctx.db.one("readingShelfEntry.set", sql, &args).await? else {
        return Err(Fail::broke("nothing was shelved"));
    };
    let entry = Entry {
        slug: row.try_get(0)?,
        title: row.try_get(1)?,
        shelf: row.try_get(2)?,
        pages: row.try_get(3)?,
        finished_at: row.try_get(4)?,
        updated_at: row.try_get(5)?,
    };
    if let (None, Some(finished)) = (was, finished) {
        let data =
            Finished { doc_kind: "library", doc_key: &new.slug, title: &title, finished_at: finished.to_string() };
        webhooks::emit(&ctx.app, &me, "reading.finished", &data).await;
    }
    Ok(Json(Shelved { entry }))
}
