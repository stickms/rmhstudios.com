//! What a member keeps of what they read (`lib/reading/api/*.server.ts`): highlights and notes, shelves, the yearly
//! goal, the settings of reading time, and what they follow. A highlight or a note that is not public is its owner's
//! alone, in every statement here.
//!
//! Node's: a new highlight and a book put on a shelf (both send a webhook), the export (dates as `Intl` writes them),
//! and the reading time itself (a day in the member's time zone, a week as their language starts it).

use std::collections::HashMap;

use http::{Method, header};
use serde::{Deserialize, Serialize};
use tokio_postgres::Row;

use super::library::{self, Goal, Subscription};
use super::news;
use crate::cache::Keep;
use crate::db::{Arg, Sql, Tx};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Query, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At, Json as Value};
use crate::limit::{READ, WRITE};
use crate::people::{self, Person};
use crate::reply::{Json, Reply};
use crate::{valid, visible};

pub fn endpoints() -> Vec<Endpoint> {
    let goal = "/api/reading/goal";
    let one = "/api/reading/highlights/$id";
    let prefs = "/api/reading/time/prefs";
    let follow = "/api/reading/subscriptions/$id";
    vec![
        endpoint(Method::GET, "/api/reading/doc", doc).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::GET, "/api/reading/goal", get_goal).limit(READ),
        endpoint(Method::PUT, goal, set_goal).limit(WRITE),
        endpoint(Method::DELETE, goal, clear_goal).limit(WRITE),
        endpoint(Method::GET, "/api/reading/highlights", highlights).limit(READ),
        endpoint(Method::GET, "/api/reading/highlights/search", search).limit(READ),
        endpoint(Method::PATCH, one, update_highlight).limit(WRITE),
        endpoint(Method::DELETE, one, delete_highlight).limit(WRITE),
        endpoint(Method::GET, "/api/reading/shelves", shelves).limit(READ),
        endpoint(Method::DELETE, "/api/reading/shelves", unshelve).limit(WRITE),
        endpoint(Method::PUT, "/api/reading/shelves/prefs", shelf_prefs).limit(WRITE),
        endpoint(Method::DELETE, "/api/reading/time", delete_time).limit(WRITE),
        endpoint(Method::GET, prefs, time_prefs).limit(READ),
        endpoint(Method::PUT, prefs, set_time_prefs).limit(WRITE),
        endpoint(Method::POST, "/api/reading/subscriptions", subscribe).limit(WRITE),
        endpoint(Method::PATCH, follow, update_subscription).limit(WRITE),
        endpoint(Method::DELETE, follow, unsubscribe).limit(WRITE),
    ]
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

const DONE: Json<Done> = Json(Done { ok: true });

fn refuse<T>(status: u16, error: &str) -> Result<T, Fail> {
    Err(Reply::error(status, error).into())
}

/// An answer that nobody keeps, said by the handler itself.
fn unkept<T: Serialize>(value: &T) -> Result<Reply, Fail> {
    Ok(Reply::json(value)?.header(header::CACHE_CONTROL, "private, no-store"))
}

const KINDS: &[&str] = &["library", "blog", "news"];

/// `recordTombstone`: that something of theirs was deleted, for who keeps a copy.
const TOMBSTONE: &str = r#"insert into sync_tombstone ("userId", kind, "entityId", "deletedAt")
    values ($1, $2, $3, $4)"#;

/* ── highlights ──────────────────────────────────────────────────────────── */

/// `HighlightView`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Highlight {
    id: String,
    unit: String,
    exact: String,
    prefix: String,
    suffix: String,
    start: i32,
    end: i32,
    version: String,
    note: Option<String>,
    is_public: bool,
    created_at: At,
}

/// What `Highlight::read` wants of `reading_highlight h`.
pub(super) const VIEW: &str = r#"h.id, h.unit, h.exact, h.prefix, h.suffix, h.start, h."end", h.version, h.note, h."isPublic",
    h."createdAt""#;

impl Highlight {
    pub(super) fn read(row: &Row) -> Result<Highlight, Fail> {
        Ok(Highlight {
            id: row.try_get(0)?,
            unit: row.try_get(1)?,
            exact: row.try_get(2)?,
            prefix: row.try_get(3)?,
            suffix: row.try_get(4)?,
            start: row.try_get(5)?,
            end: row.try_get(6)?,
            version: row.try_get(7)?,
            note: row.try_get(8)?,
            is_public: row.try_get(9)?,
            created_at: row.try_get(10)?,
        })
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Term {
    id: String,
    term: String,
    aliases: Vec<String>,
    definition: String,
    link_url: Option<String>,
}

#[derive(Clone, Serialize, Deserialize)]
struct Popular {
    unit: String,
    sample: String,
    start: i32,
    readers: i32,
}

#[derive(Serialize, Deserialize)]
struct Author {
    id: String,
    name: Option<String>,
    image: Option<String>,
    handle: Option<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Note {
    id: String,
    unit: String,
    exact: String,
    prefix: String,
    suffix: String,
    start: i32,
    end: i32,
    version: String,
    note: Option<String>,
    is_public: bool,
    created_at: String,
    author: Author,
}

struct DocRef {
    kind: &'static str,
    key: String,
}

impl Input for DocRef {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let kind = given.query.one_of("kind", KINDS)?.ok_or(Invalid::Query)?;
        let key = given.query.text("key", 1..=200)?.ok_or(Invalid::Query)?.to_owned();
        Ok(DocRef { kind, key })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Bundle {
    glossary: Vec<Term>,
    signed_in: bool,
    mine: Vec<Highlight>,
    public_notes: std::sync::Arc<Vec<Note>>,
    popular: Vec<Popular>,
}

pub(super) async fn glossary(ctx: &Ctx) -> Result<Vec<Term>, Fail> {
    let load = async || {
        let sql = r#"select id, term, coalesce(aliases, '{}'), definition, "linkUrl" from glossary_term
            order by term, id limit 500"#;
        let term = |row: &Row| {
            Ok(Term {
                id: row.try_get(0)?,
                term: row.try_get(1)?,
                aliases: row.try_get(2)?,
                definition: row.try_get(3)?,
                link_url: row.try_get(4)?,
            })
        };
        ctx.db.all("glossaryTerm.list", sql, &[]).await?.iter().map(term).collect::<Result<Vec<_>, Fail>>()
    };
    Ok((*ctx.cache.get("reading:glossary", Keep::ms(5 * 60_000).here(), load).await?).clone())
}

/// Passages that at least three readers marked.
async fn popular(ctx: &Ctx, of: &DocRef) -> Result<Vec<Popular>, Fail> {
    let load = async || {
        let sql = r#"select unit, sample, start, readers from reading_passage_stat
            where "docKind" = $1::text::"ReadingDocKind" and "docKey" = $2 and readers >= 3
            order by readers desc, id limit 200"#;
        let passage = |row: &Row| {
            Ok(Popular {
                unit: row.try_get(0)?,
                sample: row.try_get(1)?,
                start: row.try_get(2)?,
                readers: row.try_get(3)?,
            })
        };
        let rows = ctx.db.all("readingPassageStat.popular", sql, &[&of.kind, &of.key]).await?;
        rows.iter().map(passage).collect::<Result<Vec<_>, Fail>>()
    };
    let key = format!("reading:popular:{}:{}", of.kind, of.key);
    Ok((*ctx.cache.get(&key, Keep::ms(30_000).here(), load).await?).clone())
}

/// The public notes on a document, without the viewer's own and those of whom they block or mute.
async fn public_notes(ctx: &Ctx, of: &DocRef, viewer: Option<&str>) -> Result<std::sync::Arc<Vec<Note>>, Fail> {
    let without = match viewer {
        Some(viewer) => {
            let mut ids = visible::hidden(ctx, Some(viewer)).await;
            ids.push(viewer.to_owned());
            ids
        }
        None => Vec::new(),
    };
    let load = async || {
        let sql = format!(
            r#"select {}, {VIEW} from reading_highlight h join {} on u.id = h."userId"
                where h."docKind" = $1::text::"ReadingDocKind" and h."docKey" = $2 and h."isPublic"
                    and h.note is not null and not h."userId" = any($3)
                order by h."createdAt" desc, h.id limit 30"#,
            people::COLUMNS,
            people::FROM,
        );
        let args: [&dyn Arg; 3] = [&of.kind, &of.key, &without];
        let mut notes = Vec::new();
        for row in &ctx.db.all("readingHighlight.public", &sql, &args).await? {
            let person = Person::read(ctx, row, 0)?;
            let at = people::WIDTH;
            notes.push(Note {
                id: row.try_get(at)?,
                unit: row.try_get(at + 1)?,
                exact: row.try_get(at + 2)?,
                prefix: row.try_get(at + 3)?,
                suffix: row.try_get(at + 4)?,
                start: row.try_get(at + 5)?,
                end: row.try_get(at + 6)?,
                version: row.try_get(at + 7)?,
                note: row.try_get(at + 8)?,
                is_public: row.try_get(at + 9)?,
                created_at: row.try_get::<_, At>(at + 10)?.to_string(),
                author: Author { id: person.id, name: person.name, image: person.image, handle: person.handle },
            });
        }
        Ok::<_, Fail>(notes)
    };
    // Only what everybody who is not signed in sees is kept.
    match viewer {
        Some(_) => Ok(std::sync::Arc::new(load().await?)),
        None => {
            let key = format!("reading:pubnotes:{}:{}", of.kind, of.key);
            ctx.cache.get(&key, Keep::ms(30_000).here(), load).await
        }
    }
}

/// Everything the reading tools need for one document.
async fn doc(ctx: Ctx, of: DocRef) -> Result<Reply, Fail> {
    let viewer = ctx.member().map(|user| user.id.as_str());
    let (glossary, popular) = tokio::try_join!(glossary(&ctx), popular(&ctx, &of))?;
    let mine = async {
        let Some(viewer) = viewer else { return Ok(Vec::new()) };
        let sql = format!(
            r#"select {VIEW} from reading_highlight h
                where h."userId" = $1 and h."docKind" = $2::text::"ReadingDocKind" and h."docKey" = $3
                order by h.unit, h.start, h.id limit 300"#
        );
        let args: [&dyn Arg; 3] = [&viewer, &of.kind, &of.key];
        ctx.db.all("readingHighlight.ofDocument", &sql, &args).await?.iter().map(Highlight::read).collect()
    };
    let (mine, public_notes) = tokio::try_join!(mine, public_notes(&ctx, &of, viewer))?;
    unkept(&Bundle { glossary, signed_in: viewer.is_some(), mine, public_notes, popular })
}

/// A highlight in the list of all of them (`MyHighlightRow`).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Mine {
    #[serde(flatten)]
    view: Highlight,
    kind: String,
    key: String,
    title: String,
    href: String,
    card_decks: Vec<Deck>,
}

#[derive(Clone, Serialize)]
struct Deck {
    id: String,
    title: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    items: Vec<Mine>,
    next_cursor: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    total: Option<i64>,
}

/// `documentTitles`, by kind and key. A Log that is no longer published has none.
async fn titles(ctx: &Ctx, rows: &[(Highlight, String, String)]) -> Result<HashMap<(String, String), String>, Fail> {
    let keys = |kind: &str| -> Vec<String> {
        let mut keys: Vec<String> =
            rows.iter().filter(|(_, of, _)| of == kind).map(|(_, _, key)| key.clone()).collect();
        keys.sort_unstable();
        keys.dedup();
        keys
    };
    let (blog, news, books, now) = (keys("blog"), keys("news"), keys("library"), At::now());
    let logs = r#"select slug, title from blog_post
        where slug = any($1) and status = 'published' and "publishedAt" <= $2 and not "newsroomOnly""#;
    let log_args: [&dyn Arg; 2] = [&blog, &now];
    let mut titles = HashMap::new();
    let mut add = |kind: &str, rows: Vec<Row>| -> Result<(), Fail> {
        for row in &rows {
            titles.insert((kind.to_owned(), row.try_get(0)?), row.try_get(1)?);
        }
        Ok(())
    };
    let (logs, news, books) = tokio::try_join!(
        async { if blog.is_empty() { Ok(Vec::new()) } else { ctx.db.all("blogPost.titles", logs, &log_args).await } },
        async {
            let sql = "select slug, title from news_article where slug = any($1)";
            if news.is_empty() { Ok(Vec::new()) } else { ctx.db.all("newsArticle.titles", sql, &[&news]).await }
        },
        async {
            let sql = "select slug, title from library_document where slug = any($1)";
            if books.is_empty() { Ok(Vec::new()) } else { ctx.db.all("libraryDocument.titles", sql, &[&books]).await }
        },
    )?;
    add("blog", logs)?;
    add("news", news)?;
    add("library", books)?;
    Ok(titles)
}

/// The decks that hold a card made from each highlight, only for the reader's own.
async fn card_decks(ctx: &Ctx, me: &str, highlights: Vec<String>) -> Result<HashMap<String, Vec<Deck>>, Fail> {
    let mut decks: HashMap<String, Vec<Deck>> = HashMap::new();
    if highlights.is_empty() {
        return Ok(decks);
    }
    let sql = r#"select l."highlightId", d.id, d.title from highlight_card_link l
        join reading_highlight h on h.id = l."highlightId" and h."userId" = $2
        join flashcard c on c.id = l."cardId" join flashcard_deck d on d.id = c."deckId"
        where l."highlightId" = any($1) order by l."createdAt""#;
    let args: [&dyn Arg; 2] = [&highlights, &me];
    for row in &ctx.db.all("highlightCardLink.decks", sql, &args).await? {
        let of = decks.entry(row.try_get(0)?).or_default();
        let id: String = row.try_get(1)?;
        if !of.iter().any(|deck| deck.id == id) {
            of.push(Deck { id, title: row.try_get(2)? });
        }
    }
    Ok(decks)
}

/// The order of a list, as its columns and whether the greatest is first.
type Order = (&'static [&'static str], bool);
const NEWEST: Order = (&[r#""createdAt""#, "id"], true);
const OLDEST: Order = (&[r#""createdAt""#, "id"], false);
const BY_DOCUMENT: Order = (&[r#""docKind""#, r#""docKey""#, "unit", "start", "id"], false);

/// One page of thirty of the rows that `filter` leaves of the reader's own.
async fn page(
    ctx: &Ctx,
    me: &str,
    filter: impl Fn(&mut Sql),
    order: Order,
    cursor: Option<&str>,
    total: bool,
) -> Result<Page, Fail> {
    let (columns, down) = order;
    let mine = || {
        let mut sql = Sql::new("");
        let me = sql.arg(me.to_owned());
        sql.push(&format!(r#" from reading_highlight h where h."userId" = {me}"#));
        filter(&mut sql);
        sql
    };
    let mut rows = mine();
    rows.text = format!(r#"select {VIEW}, h."docKind"::text, h."docKey"{}"#, rows.text);
    // The place of the cursor's row, which need be neither the reader's nor in the list. It is left out itself.
    if let Some(cursor) = cursor.filter(|cursor| !cursor.is_empty()) {
        let cursor = rows.arg(cursor.to_owned());
        let of = |table: &str| columns.iter().map(|c| format!("{table}.{c}")).collect::<Vec<_>>().join(", ");
        let than = if down { "<=" } else { ">=" };
        rows.push(&format!(
            " and ({}) {than} (select {} from reading_highlight as c where c.id = {cursor})",
            of("h"),
            of("c")
        ));
    }
    let direction = if down { "desc" } else { "asc" };
    let by = columns.iter().map(|c| format!("h.{c} {direction}")).collect::<Vec<_>>().join(", ");
    rows.push(&format!(" order by {by} limit 31"));
    if cursor.is_some_and(|cursor| !cursor.is_empty()) {
        rows.push(" offset 1");
    }
    let mut count = mine();
    count.text = format!("select count(*){}", count.text);
    let (rows, count) = tokio::try_join!(rows.all(&ctx.db, "readingHighlight.page"), async {
        if total { count.one(&ctx.db, "readingHighlight.count").await } else { Ok(None) }
    })?;
    let more = rows.len() > 30;
    let rows: Vec<(Highlight, String, String)> = rows
        .iter()
        .take(30)
        .map(|row| Ok((Highlight::read(row)?, row.try_get(11)?, row.try_get(12)?)))
        .collect::<Result<_, Fail>>()?;
    let ids: Vec<String> = rows.iter().map(|(view, _, _)| view.id.clone()).collect();
    let (titles, mut decks) = tokio::try_join!(titles(ctx, &rows), card_decks(ctx, me, ids.clone()))?;
    let next_cursor = ids.last().filter(|_| more).cloned();
    let items = rows
        .into_iter()
        .map(|(view, kind, key)| {
            let title = titles.get(&(kind.clone(), key.clone())).unwrap_or(&key).clone();
            let shelf = match kind.as_str() {
                "blog" => "blog",
                "news" => "news",
                _ => "library",
            };
            let href = format!("/{shelf}/{key}");
            let card_decks = decks.remove(&view.id).unwrap_or_default();
            Mine { view, kind, key, title, href, card_decks }
        })
        .collect();
    let total = count.map(|row| row.try_get(0)).transpose()?;
    Ok(Page { items, next_cursor, total })
}

struct Cursor(Option<String>);

impl Input for Cursor {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Cursor(given.query.text("cursor", 0..=64)?.map(str::to_owned)))
    }
}

async fn highlights(ctx: Ctx, cursor: Cursor) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    unkept(&page(&ctx, &me, |_| {}, NEWEST, cursor.0.as_deref(), false).await?)
}

struct Filter {
    words: Option<String>,
    kind: Option<&'static str>,
    with_note: bool,
    public: Option<bool>,
    order: Order,
    cursor: Option<String>,
}

impl Input for Filter {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let query = given.query;
        Ok(Filter {
            words: query.trimmed("q", 0..=200)?.map(str::to_owned),
            kind: query.one_of("kind", KINDS)?,
            with_note: query.one_of("hasNote", &["true"])?.is_some(),
            public: query.one_of("visibility", &["public", "private"])?.map(|v| v == "public"),
            order: match query.one_of("sort", &["newest", "oldest", "document"])? {
                Some("oldest") => OLDEST,
                Some("document") => BY_DOCUMENT,
                _ => NEWEST,
            },
            cursor: query.text("cursor", 0..=64)?.map(str::to_owned),
        })
    }
}

async fn search(ctx: Ctx, filter: Filter) -> Result<Json<Page>, Fail> {
    let me = ctx.me()?.id.clone();
    let narrow = |sql: &mut Sql| {
        if let Some(kind) = filter.kind {
            let kind = sql.arg(kind);
            sql.push(&format!(r#" and h."docKind" = {kind}::text::"ReadingDocKind""#));
        }
        if let Some(public) = filter.public {
            let public = sql.arg(public);
            sql.push(&format!(r#" and h."isPublic" = {public}"#));
        }
        if filter.with_note {
            sql.push(" and h.note is not null");
        }
        // `contains`, which escapes nothing.
        if let Some(words) = filter.words.as_deref().filter(|words| !words.is_empty()) {
            let words = sql.arg(format!("%{words}%"));
            sql.push(&format!(" and (h.exact ilike {words} or h.note ilike {words})"));
        }
    };
    Ok(Json(page(&ctx, &me, narrow, filter.order, filter.cursor.as_deref(), true).await?))
}

pub(super) struct Passage {
    passage: String,
    sample: String,
    start: i32,
}

struct Patch {
    /// None leaves the note, `Some(None)` takes it away.
    note: Option<Option<String>>,
    public: Option<bool>,
    passages: Vec<Passage>,
}

pub(super) fn passage(value: &Value) -> Result<Passage, valid::No> {
    let fields = valid::object(value)?;
    let passage = fields.must("passage", valid::text(8..=24))?;
    if !passage.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) {
        return Err(valid::No);
    }
    Ok(Passage {
        passage: passage.to_owned(),
        sample: fields.must("sample", valid::text(1..=400))?.to_owned(),
        start: fields.must("start", valid::integer(0..=5_000_000))? as i32,
    })
}

impl Input for Patch {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = valid::object(given.body)?;
        let note = fields.nullable("note", valid::trimmed(0..=2000))?.map(|note| note.map(str::to_owned));
        let public = fields.maybe("isPublic", valid::boolean)?;
        let passages = fields.maybe("passages", valid::array(0..=4, passage))?.unwrap_or_default();
        if note.is_none() && public.is_none() {
            return Err(Invalid::Body);
        }
        Ok(Patch { note, public, passages })
    }
}

/// A public highlight counts once for its reader in each passage it touches.
pub(super) async fn add_passages(
    tx: &Tx,
    highlight: &str,
    me: &str,
    (kind, key, unit): (&str, &str, &str),
    passages: &[Passage],
) -> Result<(), Fail> {
    for p in passages {
        let sql = r#"insert into reading_passage_stat (id, "docKind", "docKey", unit, passage, sample, start,
                "updatedAt") values ($1, $2::text::"ReadingDocKind", $3, $4, $5, $6, $7, $8)
            on conflict ("docKind", "docKey", unit, passage)
                do update set sample = excluded.sample, start = excluded.start, "updatedAt" = excluded."updatedAt"
            returning id"#;
        let (row, now) = (id::cuid(), At::now());
        let args: [&dyn Arg; 8] = [&row, &kind, &key, &unit, &p.passage, &p.sample, &p.start, &now];
        let Some(stat) = tx.one("readingPassageStat.upsert", sql, &args).await? else {
            return Err(Fail::broke("no passage was written"));
        };
        let stat: String = stat.try_get(0)?;
        let sql = r#"select 1 from reading_highlight_passage where "statId" = $1 and "userId" = $2 limit 1"#;
        let already = !tx.all("readingHighlightPassage.counted", sql, &[&stat, &me]).await?.is_empty();
        let sql = r#"insert into reading_highlight_passage ("highlightId", "statId", "userId") values ($1, $2, $3)"#;
        tx.all("readingHighlightPassage.create", sql, &[&highlight, &stat, &me]).await?;
        if !already {
            let sql = r#"update reading_passage_stat set readers = readers + 1, "updatedAt" = $2 where id = $1"#;
            tx.all("readingPassageStat.add", sql, &[&stat, &now]).await?;
        }
    }
    Ok(())
}

async fn remove_passages(tx: &Tx, highlight: &str, me: &str) -> Result<(), Fail> {
    let sql = r#"delete from reading_highlight_passage where "highlightId" = $1 returning "statId""#;
    for row in &tx.all("readingHighlightPassage.remove", sql, &[&highlight]).await? {
        let stat: String = row.try_get(0)?;
        let sql = r#"select 1 from reading_highlight_passage where "statId" = $1 and "userId" = $2 limit 1"#;
        if tx.all("readingHighlightPassage.counted", sql, &[&stat, &me]).await?.is_empty() {
            let sql = r#"update reading_passage_stat set readers = readers - 1, "updatedAt" = $2
                where id = $1 and readers > 0"#;
            tx.all("readingPassageStat.take", sql, &[&stat, &At::now()]).await?;
        }
    }
    Ok(())
}

/// Their highlight of this id: the document it is on, the unit, and whether it is public.
async fn own_highlight(ctx: &Ctx, me: &str, id: &str) -> Result<(String, String, String, bool), Fail> {
    let sql = r#"select "docKind"::text, "docKey", unit, "isPublic" from reading_highlight
        where id = $1 and "userId" = $2"#;
    // Another member's is not there at all.
    let Some(row) = ctx.db.one("readingHighlight.own", sql, &[&id, &me]).await? else {
        return refuse(404, "Not found");
    };
    Ok((row.try_get(0)?, row.try_get(1)?, row.try_get(2)?, row.try_get(3)?))
}

pub(super) async fn forget(ctx: &Ctx, kind: &str, key: &str) {
    ctx.cache.drop_key(&format!("reading:popular:{kind}:{key}")).await;
    ctx.cache.drop_key(&format!("reading:pubnotes:{kind}:{key}")).await;
}

#[derive(Serialize)]
struct One {
    highlight: Highlight,
}

async fn update_highlight(ctx: Ctx, patch: Patch) -> Result<Json<One>, Fail> {
    let me = ctx.me()?.id.clone();
    let id = ctx.param("id");
    let (kind, key, unit, was_public) = own_highlight(&ctx, &me, id).await?;
    let tx = ctx.db.begin().await?;
    let note = patch.note.as_ref().map(|note| note.clone().filter(|note| !note.is_empty()));
    let (sets_note, note) = (note.is_some(), note.flatten());
    let sql = format!(
        r#"update reading_highlight h set note = case when $3 then $4 else h.note end,
                "isPublic" = coalesce($5, h."isPublic"), "updatedAt" = $6
            where h.id = $1 and h."userId" = $2 returning {VIEW}"#
    );
    let now = At::now();
    let args: [&dyn Arg; 6] = [&id, &me, &sets_note, &note, &patch.public, &now];
    let Some(row) = tx.one("readingHighlight.update", &sql, &args).await? else {
        return Err(Fail::broke("the highlight went away"));
    };
    let highlight = Highlight::read(&row)?;
    if patch.public == Some(true) && !was_public {
        add_passages(&tx, id, &me, (&kind, &key, &unit), &patch.passages).await?;
    } else if patch.public == Some(false) && was_public {
        remove_passages(&tx, id, &me).await?;
    }
    tx.commit().await?;
    forget(&ctx, &kind, &key).await;
    Ok(Json(One { highlight }))
}

async fn delete_highlight(ctx: Ctx, (): ()) -> Result<Json<Done>, Fail> {
    let me = ctx.me()?.id.clone();
    let id = ctx.param("id");
    let (kind, key, _, was_public) = own_highlight(&ctx, &me, id).await?;
    let tx = ctx.db.begin().await?;
    if was_public {
        remove_passages(&tx, id, &me).await?;
    }
    let sql = r#"delete from reading_highlight where id = $1 and "userId" = $2 returning 1"#;
    if tx.all("readingHighlight.delete", sql, &[&id, &me]).await?.is_empty() {
        // Somebody else was first: nothing to record. What was taken off the passages stays, as in Node.
        tx.commit().await?;
        return refuse(404, "Not found");
    }
    tx.all("syncTombstone.create", TOMBSTONE, &[&me, &"highlight", &id, &At::now()]).await?;
    tx.commit().await?;
    forget(&ctx, &kind, &key).await;
    Ok(DONE)
}

/* ── shelves and the goal ────────────────────────────────────────────────── */

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Entry {
    pub(super) slug: String,
    pub(super) title: String,
    pub(super) shelf: String,
    pub(super) pages: i32,
    pub(super) finished_at: Option<At>,
    pub(super) updated_at: At,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Prefs {
    want_public: bool,
    reading_public: bool,
    read_public: bool,
}

impl Prefs {
    fn read(row: &Row) -> Result<Prefs, Fail> {
        Ok(Prefs { want_public: row.try_get(0)?, reading_public: row.try_get(1)?, read_public: row.try_get(2)? })
    }
}

#[derive(Serialize)]
struct Shelves {
    entries: Vec<Entry>,
    prefs: Prefs,
}

async fn shelves(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.as_str();
    let args: [&dyn Arg; 1] = [&me];
    let entries = r#"select "docSlug", title, shelf::text, pages, "finishedAt", "updatedAt" from reading_shelf_entry
        where "userId" = $1 order by "updatedAt" desc, id limit 500"#;
    let prefs = r#"select "wantPublic", "readingPublic", "readPublic" from reading_prefs where "userId" = $1"#;
    let (entries, prefs) = tokio::try_join!(
        ctx.db.all("readingShelfEntry.own", entries, &args),
        ctx.db.one("readingPrefs.shelves", prefs, &args),
    )?;
    let entry = |row: &Row| {
        Ok(Entry {
            slug: row.try_get(0)?,
            title: row.try_get(1)?,
            shelf: row.try_get(2)?,
            pages: row.try_get(3)?,
            finished_at: row.try_get(4)?,
            updated_at: row.try_get(5)?,
        })
    };
    let entries = entries.iter().map(entry).collect::<Result<_, Fail>>()?;
    let prefs = prefs.map(|row| Prefs::read(&row)).transpose()?.unwrap_or_default();
    unkept(&Shelves { entries, prefs })
}

struct Slug(String);

impl Input for Slug {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Slug(given.query.text("slug", 1..=200)?.ok_or(Invalid::Query)?.to_owned()))
    }
}

async fn unshelve(ctx: Ctx, slug: Slug) -> Result<Json<Done>, Fail> {
    let me = ctx.me()?.id.as_str();
    let sql = r#"delete from reading_shelf_entry where "userId" = $1 and "docSlug" = $2 returning 1"#;
    if !ctx.db.all("readingShelfEntry.remove", sql, &[&me, &slug.0]).await?.is_empty() {
        ctx.db.all("syncTombstone.create", TOMBSTONE, &[&me, &"shelf_entry", &slug.0, &At::now()]).await?;
    }
    Ok(DONE)
}

struct NewPrefs {
    want: Option<bool>,
    reading: Option<bool>,
    read: Option<bool>,
}

impl Input for NewPrefs {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = valid::object(given.body)?;
        let prefs = NewPrefs {
            want: fields.maybe("wantPublic", valid::boolean)?,
            reading: fields.maybe("readingPublic", valid::boolean)?,
            read: fields.maybe("readPublic", valid::boolean)?,
        };
        if prefs.want.is_none() && prefs.reading.is_none() && prefs.read.is_none() {
            return Err(Invalid::Body);
        }
        Ok(prefs)
    }
}

#[derive(Serialize)]
struct SavedPrefs {
    prefs: Prefs,
}

async fn shelf_prefs(ctx: Ctx, new: NewPrefs) -> Result<Json<SavedPrefs>, Fail> {
    let me = ctx.me()?.id.as_str();
    let sql = r#"insert into reading_prefs as p ("userId", "wantPublic", "readingPublic", "readPublic")
        values ($1, coalesce($2, false), coalesce($3, false), coalesce($4, false))
        on conflict ("userId") do update set "wantPublic" = coalesce($2, p."wantPublic"),
            "readingPublic" = coalesce($3, p."readingPublic"), "readPublic" = coalesce($4, p."readPublic")
        returning "wantPublic", "readingPublic", "readPublic""#;
    let args: [&dyn Arg; 4] = [&me, &new.want, &new.reading, &new.read];
    let Some(row) = ctx.db.one("readingPrefs.setShelves", sql, &args).await? else {
        return Err(Fail::broke("no settings were written"));
    };
    Ok(Json(SavedPrefs { prefs: Prefs::read(&row)? }))
}

/// `?year=`, or this one.
struct Year(i64);

impl Input for Year {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Year(year_of(given.query)?))
    }
}

fn year_of(query: &Query) -> Result<i64, Invalid> {
    Ok(query.integer("year", 2000..=2200)?.unwrap_or_else(|| At::now().date().0))
}

#[derive(Serialize)]
struct Challenge {
    goal: Option<Goal>,
}

async fn get_goal(ctx: Ctx, year: Year) -> Result<Reply, Fail> {
    let goal = library::goal(&ctx, &ctx.me()?.id, year.0).await?;
    unkept(&Challenge { goal })
}

struct NewGoal {
    year: i32,
    unit: &'static str,
    target: i32,
}

impl Input for NewGoal {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = valid::object(given.body)?;
        Ok(NewGoal {
            year: fields.must("year", valid::integer(2000..=2200))? as i32,
            unit: fields.must("unit", valid::one_of(&["books", "pages"]))?,
            target: fields.must("target", valid::integer(1..=100_000))? as i32,
        })
    }
}

async fn set_goal(ctx: Ctx, new: NewGoal) -> Result<Json<Challenge>, Fail> {
    let me = ctx.me()?.id.as_str();
    let sql = r#"insert into reading_goal (id, "userId", year, unit, target, "updatedAt")
        values ($1, $2, $3, $4::text::"ReadingGoalUnit", $5, $6)
        on conflict ("userId", year) do update set unit = excluded.unit, target = excluded.target,
            "updatedAt" = excluded."updatedAt""#;
    let (row, now) = (id::cuid(), At::now());
    let args: [&dyn Arg; 6] = [&row, &me, &new.year, &new.unit, &new.target, &now];
    ctx.db.all("readingGoal.set", sql, &args).await?;
    Ok(Json(Challenge { goal: library::goal(&ctx, me, new.year.into()).await? }))
}

async fn clear_goal(ctx: Ctx, year: Year) -> Result<Json<Done>, Fail> {
    let me = ctx.me()?.id.as_str();
    let sql = r#"delete from reading_goal where "userId" = $1 and year = $2"#;
    ctx.db.all("readingGoal.clear", sql, &[&me, &(year.0 as i32)]).await?;
    Ok(DONE)
}

/* ── reading time ────────────────────────────────────────────────────────── */

async fn delete_time(ctx: Ctx, (): ()) -> Result<Json<Done>, Fail> {
    let me = ctx.me()?.id.as_str();
    let sql = r#"delete from reading_time_day where "userId" = $1"#;
    ctx.db.all("readingTimeDay.clear", sql, &[&me]).await?;
    Ok(DONE)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TimePrefs {
    track_time: bool,
    weekly_minutes_target: Option<i32>,
    doc_seconds: Option<i64>,
}

async fn time_of(ctx: &Ctx, me: &str, doc: Option<(&str, &str)>) -> Result<TimePrefs, Fail> {
    let prefs = r#"select "trackTime", "weeklyMinutesTarget" from reading_prefs where "userId" = $1"#;
    let total = r#"select coalesce(sum(seconds), 0)::bigint from reading_time_day
        where "userId" = $1 and "docKind" = $2::text::"ReadingDocKind" and "docKey" = $3"#;
    let (row, total) = tokio::try_join!(async { ctx.db.one("readingPrefs.time", prefs, &[&me]).await }, async {
        match doc {
            Some((kind, key)) => ctx.db.one("readingTimeDay.ofDocument", total, &[&me, &kind, &key]).await,
            None => Ok(None),
        }
    },)?;
    Ok(TimePrefs {
        track_time: row.as_ref().map(|row| row.try_get(0)).transpose()?.unwrap_or(false),
        weekly_minutes_target: row.as_ref().map(|row| row.try_get(1)).transpose()?.flatten(),
        doc_seconds: total.map(|row| row.try_get(0)).transpose()?,
    })
}

struct Asked(Option<&'static str>, Option<String>);

impl Input for Asked {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Asked(given.query.one_of("kind", KINDS)?, given.query.text("key", 1..=200)?.map(str::to_owned)))
    }
}

async fn time_prefs(ctx: Ctx, asked: Asked) -> Result<Reply, Fail> {
    let doc = asked.0.zip(asked.1.as_deref());
    unkept(&time_of(&ctx, &ctx.me()?.id, doc).await?)
}

struct NewTimePrefs {
    track: Option<bool>,
    target: Option<Option<i32>>,
}

impl Input for NewTimePrefs {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = valid::object(given.body)?;
        let track = fields.maybe("trackTime", valid::boolean)?;
        let target = fields.nullable("weeklyMinutesTarget", valid::integer(10..=2000))?;
        if track.is_none() && target.is_none() {
            return Err(Invalid::Body);
        }
        Ok(NewTimePrefs { track, target: target.map(|target| target.map(|target| target as i32)) })
    }
}

async fn set_time_prefs(ctx: Ctx, new: NewTimePrefs) -> Result<Json<TimePrefs>, Fail> {
    let me = ctx.me()?.id.as_str();
    if let Some(track) = new.track {
        let sql = r#"insert into reading_prefs ("userId", "trackTime") values ($1, $2)
            on conflict ("userId") do update set "trackTime" = excluded."trackTime""#;
        ctx.db.all("readingPrefs.track", sql, &[&me, &track]).await?;
    }
    if let Some(target) = new.target {
        let sql = r#"insert into reading_prefs ("userId", "weeklyMinutesTarget") values ($1, $2)
            on conflict ("userId") do update set "weeklyMinutesTarget" = excluded."weeklyMinutesTarget""#;
        ctx.db.all("readingPrefs.target", sql, &[&me, &target]).await?;
    }
    Ok(Json(time_of(&ctx, me, None).await?))
}

/* ── what they follow ────────────────────────────────────────────────────── */

const FOLLOWS: &[&str] = &["blog", "blog_tag", "news_category", "news_story"];
const MOST_FOLLOWS: i64 = 100;

/// A subscription of the reader's own, with the title of the story it follows.
const FOLLOWED: &str = r#"select r.id, r.kind, r.target, s.title, r."inApp", r.email, r."createdAt"
    from reading_subscription r left join news_story s on r.kind = 'news_story' and s.slug = r.target"#;

#[derive(Serialize)]
struct Following {
    subscription: Subscription,
}

fn subscription(row: &Row) -> Result<Subscription, Fail> {
    Ok(Subscription {
        id: row.try_get(0)?,
        kind: row.try_get(1)?,
        target: row.try_get(2)?,
        title: row.try_get(3)?,
        in_app: row.try_get(4)?,
        email: row.try_get(5)?,
        created_at: row.try_get(6)?,
    })
}

struct Follow {
    kind: &'static str,
    target: String,
}

impl Input for Follow {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = valid::object(given.body)?;
        let kind = fields.must("kind", valid::one_of(FOLLOWS))?;
        let target = fields.maybe("target", valid::text(0..=80))?.unwrap_or_default().to_owned();
        Ok(Follow { kind, target })
    }
}

fn not_followed(status: u16, reason: &str) -> Result<Reply, Fail> {
    #[derive(Serialize)]
    struct Refused<'a> {
        error: &'a str,
        reason: &'a str,
    }
    let error = match reason {
        "limit-reached" => "You follow the most you can. Unfollow something first.",
        "target-not-found" => "That tag or story does not exist.",
        _ => "That cannot be followed.",
    };
    let status = http::StatusCode::from_u16(status).map_err(Fail::broke)?;
    Ok(Reply::json(&Refused { error, reason })?.status(status))
}

/// `validateTarget`: the target as it is kept, or why it is none.
fn target_of<'a>(kind: &str, target: &'a str) -> Result<&'a str, &'static str> {
    let value = js::trim(target);
    let story = |v: &str| {
        let plain = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit();
        v.bytes().next().is_some_and(plain) && v.bytes().all(|b| plain(b) || b == b'-')
    };
    match kind {
        "blog" if value.is_empty() => Ok(""),
        "blog" => Err("target-not-allowed"),
        "news_category" if news::CATEGORIES.contains(&value) => Ok(value),
        "news_category" => Err("unknown-category"),
        _ if value.is_empty() => Err("target-required"),
        _ if js::len(value) > 80 => Err("target-too-long"),
        "news_story" if !story(value) => Err("invalid-target"),
        _ => Ok(value),
    }
}

async fn subscribe(ctx: Ctx, follow: Follow) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.as_str();
    let kind = follow.kind;
    let target = match target_of(kind, &follow.target) {
        Ok(target) => target,
        Err(reason) => return not_followed(400, reason),
    };
    let known = match kind {
        "blog_tag" => {
            let sql = r#"select 1 from blog_post where tags @> array[$1] and status = 'published'
                and "publishedAt" <= $2 and not "newsroomOnly" limit 1"#;
            ctx.db.one("blogPost.tagged", sql, &[&target, &At::now()]).await?.is_some()
        }
        "news_story" => {
            let sql = "select 1 from news_story where slug = $1";
            ctx.db.one("newsStory.bySlug", sql, &[&target]).await?.is_some()
        }
        _ => true,
    };
    if !known {
        return not_followed(404, "target-not-found");
    }
    let existing = format!(r#"{FOLLOWED} where r."userId" = $1 and r.kind = $2 and r.target = $3"#);
    let args: [&dyn Arg; 3] = [&me, &kind, &target];
    if let Some(row) = ctx.db.one("readingSubscription.same", &existing, &args).await? {
        return Reply::json(&Following { subscription: subscription(&row)? });
    }
    let sql = r#"select count(*) from reading_subscription where "userId" = $1"#;
    let row = ctx.db.one("readingSubscription.count", sql, &[&me]).await?;
    if row.map_or(Ok(0), |row| row.try_get::<_, i64>(0))? >= MOST_FOLLOWS {
        return not_followed(409, "limit-reached");
    }
    let sql = r#"insert into reading_subscription (id, "userId", kind, target) values ($1, $2, $3, $4)
        on conflict ("userId", kind, target) do nothing"#;
    let row = id::cuid();
    let insert: [&dyn Arg; 4] = [&row, &me, &kind, &target];
    ctx.db.all("readingSubscription.create", sql, &insert).await?;
    // Ours, or the one that a second press made first.
    let Some(row) = ctx.db.one("readingSubscription.same", &existing, &args).await? else {
        return Err(Fail::broke("no subscription was written"));
    };
    Reply::json(&Following { subscription: subscription(&row)? })
}

struct Channels {
    in_app: Option<bool>,
    email: Option<bool>,
}

impl Input for Channels {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = valid::object(given.body)?;
        let channels =
            Channels { in_app: fields.maybe("inApp", valid::boolean)?, email: fields.maybe("email", valid::boolean)? };
        if channels.in_app.is_none() && channels.email.is_none() {
            return Err(Invalid::Body);
        }
        Ok(channels)
    }
}

async fn update_subscription(ctx: Ctx, channels: Channels) -> Result<Json<Following>, Fail> {
    let me = ctx.me()?.id.as_str();
    let id = ctx.param("id");
    let sql = r#"update reading_subscription set "inApp" = coalesce($3, "inApp"), email = coalesce($4, email)
        where id = $1 and "userId" = $2 returning kind"#;
    let args: [&dyn Arg; 4] = [&id, &me, &channels.in_app, &channels.email];
    let Some(row) = ctx.db.one("readingSubscription.update", sql, &args).await? else {
        return refuse(404, "Not found.");
    };
    if !FOLLOWS.contains(&row.try_get::<_, &str>(0)?) {
        return refuse(404, "Not found.");
    }
    let sql = format!(r#"{FOLLOWED} where r.id = $1 and r."userId" = $2"#);
    let Some(row) = ctx.db.one("readingSubscription.byId", &sql, &[&id, &me]).await? else {
        return refuse(404, "Not found.");
    };
    Ok(Json(Following { subscription: subscription(&row)? }))
}

async fn unsubscribe(ctx: Ctx, (): ()) -> Result<Json<Done>, Fail> {
    let me = ctx.me()?.id.as_str();
    let id = ctx.param("id");
    let sql = r#"delete from reading_subscription where id = $1 and "userId" = $2 returning 1"#;
    if ctx.db.all("readingSubscription.delete", sql, &[&id, &me]).await?.is_empty() {
        return refuse(404, "Not found.");
    }
    Ok(DONE)
}
