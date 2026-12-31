//! What admins publish and hide: the lore glossary (`lib/reading/glossary.server.ts`), release notes
//! (`lib/developer/release-notes.server.ts`) and the context notes waiting for a look.

use http::{Method, StatusCode};
use serde::Serialize;
use tokio_postgres::Row;

use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At, Cut};
use crate::limit::{READ, WRITE};
use crate::reply::Reply;
use crate::valid::{No, array, boolean, object, trimmed};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/admin/reading/glossary", glossary).for_whom(Who::Admin).limit(READ),
        endpoint(Method::POST, "/api/admin/reading/glossary", add_term).for_whom(Who::Admin).limit(WRITE),
        endpoint(Method::PATCH, "/api/admin/reading/glossary/$id", change_term).for_whom(Who::Admin).limit(WRITE),
        endpoint(Method::DELETE, "/api/admin/reading/glossary/$id", remove_term).for_whom(Who::Admin).limit(WRITE),
        endpoint(Method::GET, "/api/admin/release-notes", notes).for_whom(Who::Admin).limit(READ),
        endpoint(Method::POST, "/api/admin/release-notes", add_note).for_whom(Who::Admin).limit(WRITE),
        endpoint(Method::PATCH, "/api/admin/release-notes/$id", change_note).for_whom(Who::Admin).limit(WRITE),
        endpoint(Method::DELETE, "/api/admin/release-notes/$id", remove_note).for_whom(Who::Admin).limit(WRITE),
        endpoint(Method::GET, "/api/admin/context-notes", context_notes).for_whom(Who::Admin).limit(READ),
    ]
}

const PRIVATE: &str = "private, no-store";

fn kept_private<T: Serialize>(value: &T) -> Result<Reply, Fail> {
    Ok(Reply::json(value)?.header(http::header::CACHE_CONTROL, PRIVATE))
}

fn not_found() -> Reply {
    Reply::error(404, "Not found")
}

#[derive(Serialize)]
struct Fine {
    ok: bool,
}

const OK: Fine = Fine { ok: true };

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Term {
    id: String,
    term: String,
    aliases: Vec<String>,
    definition: String,
    link_url: Option<String>,
}

const TERM: &str = r#"id, term, coalesce(aliases, '{}'), definition, "linkUrl""#;

fn term(row: &Row) -> Result<Term, Fail> {
    Ok(Term {
        id: row.try_get(0)?,
        term: row.try_get(1)?,
        aliases: row.try_get(2)?,
        definition: row.try_get(3)?,
        link_url: row.try_get(4)?,
    })
}

#[derive(Serialize)]
struct Terms {
    terms: Vec<Term>,
}

#[derive(Serialize)]
struct OneTerm {
    term: Term,
}

async fn glossary(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = format!("select {TERM} from glossary_term order by term, id limit 500");
    let rows = ctx.db.all("glossaryTerm.all", &sql, &[]).await?;
    kept_private(&Terms { terms: rows.iter().map(term).collect::<Result<_, _>>()? })
}

/// `glossaryTermSchema`.
struct NewTerm {
    term: String,
    aliases: Vec<String>,
    definition: String,
    link: Option<String>,
}

impl Input for NewTerm {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let alias = |value| trimmed(2..=80)(value).map(str::to_owned);
        let link = fields.nullable("linkUrl", |value| {
            let link = trimmed(0..=300)(value)?;
            let site = link.starts_with('/') && !link.starts_with("//");
            (site || link.starts_with("https://")).then(|| link.to_owned()).ok_or(No)
        })?;
        Ok(NewTerm {
            term: fields.must("term", trimmed(2..=80))?.to_owned(),
            aliases: fields.maybe("aliases", array(0..=12, alias))?.unwrap_or_default(),
            definition: fields.must("definition", trimmed(1..=600))?.to_owned(),
            link: link.flatten(),
        })
    }
}

/// `GLOSSARY_KEY`.
fn key(term: &str) -> String {
    let lower = term.to_lowercase();
    lower.split(js::is_space).filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ")
}

/// Each alias once, in the order they came.
fn distinct(aliases: &[String]) -> Vec<String> {
    let mut kept: Vec<String> = Vec::new();
    for alias in aliases {
        let alias = js::trim(alias);
        if !alias.is_empty() && !kept.iter().any(|known| known == alias) {
            kept.push(alias.to_owned());
        }
    }
    kept
}

fn taken() -> Reply {
    Reply::error(409, "That term already exists")
}

async fn add_term(ctx: Ctx, new: NewTerm) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let term_key = key(&new.term);
    let sql = r#"select id from glossary_term where "termKey" = $1"#;
    if ctx.db.one("glossaryTerm.byKey", sql, &[&term_key]).await?.is_some() {
        return Ok(taken());
    }
    let id = id::cuid();
    let sql = format!(
        r#"insert into glossary_term (id, term, "termKey", aliases, definition, "linkUrl", "createdById", "updatedAt")
            values ($1, $2, $3, $4, $5, $6, $7, $8) returning {TERM}"#
    );
    let aliases = distinct(&new.aliases);
    let row = ctx
        .db
        .one(
            "glossaryTerm.create",
            &sql,
            &[&id, &new.term, &term_key, &aliases, &new.definition, &new.link, me, &At::now()],
        )
        .await?
        .ok_or_else(|| Fail::broke("no term"))?;
    ctx.cache.drop_key("reading:glossary").await;
    Ok(Reply::json(&OneTerm { term: term(&row)? })?.status(StatusCode::CREATED))
}

async fn change_term(ctx: Ctx, new: NewTerm) -> Result<Reply, Fail> {
    let id = ctx.param("id");
    let term_key = key(&new.term);
    let sql = r#"select id from glossary_term where "termKey" = $1 and id <> $2"#;
    if ctx.db.one("glossaryTerm.clash", sql, &[&term_key, &id]).await?.is_some() {
        return Ok(taken());
    }
    let sql = format!(
        r#"update glossary_term set term = $2, "termKey" = $3, aliases = $4, definition = $5, "linkUrl" = $6,
            "updatedAt" = $7 where id = $1 returning {TERM}"#
    );
    let aliases = distinct(&new.aliases);
    let args: [&dyn crate::db::Arg; 7] = [&id, &new.term, &term_key, &aliases, &new.definition, &new.link, &At::now()];
    let Some(row) = ctx.db.one("glossaryTerm.update", &sql, &args).await? else { return Ok(not_found()) };
    ctx.cache.drop_key("reading:glossary").await;
    Reply::json(&OneTerm { term: term(&row)? })
}

async fn remove_term(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = "delete from glossary_term where id = $1 returning id";
    let done = !ctx.db.all("glossaryTerm.delete", sql, &[&ctx.param("id")]).await?.is_empty();
    ctx.cache.drop_key("reading:glossary").await;
    if done { Reply::json(&OK) } else { Ok(not_found()) }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Note {
    id: String,
    version: String,
    title: String,
    body: String,
    published_at: Option<At>,
    created_at: At,
}

const NOTE: &str = r#"id, version, title, body, "publishedAt", "createdAt""#;

fn note(row: &Row) -> Result<Note, Fail> {
    Ok(Note {
        id: row.try_get(0)?,
        version: row.try_get(1)?,
        title: row.try_get(2)?,
        body: row.try_get(3)?,
        published_at: row.try_get(4)?,
        created_at: row.try_get(5)?,
    })
}

#[derive(Serialize)]
struct Notes {
    notes: Vec<Note>,
}

#[derive(Serialize)]
struct OneNote {
    note: Note,
}

async fn notes(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = format!(r#"select {NOTE} from release_note order by "createdAt" desc, id limit 100"#);
    let rows = ctx.db.all("releaseNote.all", &sql, &[]).await?;
    kept_private(&Notes { notes: rows.iter().map(note).collect::<Result<_, _>>()? })
}

/// `releaseNoteSchema`, and its `partial()`.
struct NoteFields {
    version: Option<String>,
    title: Option<String>,
    body: Option<String>,
    publish: Option<bool>,
}

fn note_fields(given: &Given<'_>) -> Result<NoteFields, Invalid> {
    let fields = object(given.body)?;
    let text = |name: &str, most: usize| -> Result<Option<String>, No> {
        Ok(fields.maybe(name, trimmed(1..=most))?.map(str::to_owned))
    };
    Ok(NoteFields {
        version: text("version", 40)?,
        title: text("title", 160)?,
        body: text("body", 8000)?,
        publish: fields.maybe("publish", boolean)?,
    })
}

struct NewNote(NoteFields);

impl Input for NewNote {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = note_fields(&given)?;
        if fields.version.is_none() || fields.title.is_none() || fields.body.is_none() {
            return Err(Invalid::Body);
        }
        Ok(NewNote(fields))
    }
}

struct Patch(NoteFields);

impl Input for Patch {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Patch(note_fields(&given)?))
    }
}

/// Home's "What's new" card lists the published notes.
async fn refresh_home(ctx: &Ctx) {
    ctx.cache.drop_tag("home-updates").await;
}

async fn add_note(ctx: Ctx, NewNote(new): NewNote) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let published = (new.publish == Some(true)).then(At::now);
    let sql = format!(
        r#"insert into release_note (id, version, title, body, "authorId", "publishedAt")
            values ($1, $2, $3, $4, $5, $6) returning {NOTE}"#
    );
    let row = ctx
        .db
        .one("releaseNote.create", &sql, &[&id::cuid(), &new.version, &new.title, &new.body, me, &published])
        .await?
        .ok_or_else(|| Fail::broke("no note"))?;
    refresh_home(&ctx).await;
    Ok(Reply::json(&OneNote { note: note(&row)? })?.status(StatusCode::CREATED))
}

async fn change_note(ctx: Ctx, Patch(change): Patch) -> Result<Reply, Fail> {
    let id = ctx.param("id");
    // A note that is published keeps the time it was first published at.
    let sql = format!(
        r#"update release_note set version = coalesce($2, version), title = coalesce($3, title),
            body = coalesce($4, body), "publishedAt" = case when $5::boolean is null then "publishedAt"
                when $5 then coalesce("publishedAt", $6) else null end
            where id = $1 returning {NOTE}"#
    );
    let args: [&dyn crate::db::Arg; 6] =
        [&id, &change.version, &change.title, &change.body, &change.publish, &At::now()];
    let Some(row) = ctx.db.one("releaseNote.update", &sql, &args).await? else { return Ok(not_found()) };
    refresh_home(&ctx).await;
    Reply::json(&OneNote { note: note(&row)? })
}

async fn remove_note(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = "delete from release_note where id = $1 returning id";
    if ctx.db.all("releaseNote.delete", sql, &[&ctx.param("id")]).await?.is_empty() {
        return Ok(not_found());
    }
    refresh_home(&ctx).await;
    Reply::json(&OK)
}

struct Filter(&'static str);

impl Input for Filter {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let filters = &["shown", "pending", "hidden"];
        Ok(Filter(given.query.one_of("filter", filters)?.unwrap_or("shown")))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ContextNote {
    id: String,
    post_id: String,
    body: String,
    helpful_count: i32,
    not_count: i32,
    visible: bool,
    hidden: bool,
    created_at: At,
    post_excerpt: Cut,
}

#[derive(Serialize)]
struct ContextNotes {
    notes: Vec<ContextNote>,
}

async fn context_notes(ctx: Ctx, Filter(filter): Filter) -> Result<Reply, Fail> {
    let which = match filter {
        "hidden" => "n.hidden",
        "shown" => "n.visible and not n.hidden",
        _ => "not n.visible and not n.hidden",
    };
    let sql = format!(
        r#"select n.id, n."postId", n.body, n."helpfulCount", n."notCount", n.visible, n.hidden, n."createdAt",
            p.content from context_note n join rmheet p on p.id = n."postId" where {which}
            order by n."createdAt" desc, n.id limit 50"#
    );
    let mut notes = Vec::new();
    for row in ctx.db.all("contextNote.review", &sql, &[]).await? {
        notes.push(ContextNote {
            id: row.try_get(0)?,
            post_id: row.try_get(1)?,
            body: row.try_get(2)?,
            helpful_count: row.try_get(3)?,
            not_count: row.try_get(4)?,
            visible: row.try_get(5)?,
            hidden: row.try_get(6)?,
            created_at: row.try_get(7)?,
            post_excerpt: Cut::at(row.try_get(8)?, 160).map_err(|_| Fail::broke("no excerpt"))?,
        });
    }
    Reply::json(&ContextNotes { notes })
}
