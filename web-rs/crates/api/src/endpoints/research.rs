//! RMH Research: what the site itself keeps. A member's saved papers, highlights and watches, and what everybody may
//! read of the site's own counts: the register, a stored r-index and the state of the indexes
//! (`lib/rmh-research/api`). The two file downloads are `research_files.rs`, what asks another site `research_outside.rs`.

use base64::Engine;
use base64::alphabet::URL_SAFE;
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};
use http::{Method, StatusCode, header};
use serde::Serialize;
use tokio_postgres::Row;
use unicode_normalization::UnicodeNormalization;

use crate::db::{Arg, Sql};
use crate::endpoint::{Cached, Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, DAY, Json};
use crate::limit::{READ, WRITE};
use crate::reply::Reply;
use crate::valid::{No, array, boolean, integer, object, one_of, text};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/research/library", library).limit(READ),
        endpoint(Method::GET, "/api/research/library/item", item).limit(READ),
        endpoint(Method::PATCH, "/api/research/library/item", update_item).limit(WRITE),
        endpoint(Method::DELETE, "/api/research/library/item", remove_item).limit(WRITE),
        endpoint(Method::GET, "/api/research/highlights", highlights).limit(READ),
        endpoint(Method::PATCH, "/api/research/highlights", update_highlight).limit(WRITE),
        endpoint(Method::DELETE, "/api/research/highlights", remove_highlight).limit(WRITE),
        endpoint(Method::GET, "/api/research/watches", watches).limit(READ),
        endpoint(Method::PATCH, "/api/research/watches/item", update_watch).limit(WRITE),
        endpoint(Method::DELETE, "/api/research/watches/item", remove_watch).limit(WRITE),
        endpoint(Method::GET, "/api/research/register", register)
            .for_whom(Who::Unasked)
            .limit(READ)
            .not_micro()
            .cached(Cached::public(60).shared(60).stale(300)),
        endpoint(Method::GET, "/api/research/r-index", r_index).for_whom(Who::Unasked).limit(READ),
        endpoint(Method::GET, "/api/research/sources", sources)
            .for_whom(Who::Unasked)
            .limit(READ)
            .cached(Cached::public(30).shared(30).stale(60)),
    ]
}

/// `libraryJson`: one member's own, so nobody may keep it.
fn mine<T: Serialize>(body: &T) -> Result<Reply, Fail> {
    Ok(private(Reply::json(body)?))
}

/// `libraryRefusal`.
pub(crate) fn private(reply: Reply) -> Reply {
    reply.header(header::CACHE_CONTROL, "private, no-store").header(header::VARY, "Cookie")
}

pub(crate) fn not_found() -> Reply {
    private(Reply::code(404, "NOT_FOUND", "That doesn't exist (or was removed)"))
}

// ── what the schemas take ────────────────────────────────────────────────

const STATUSES: [&str; 3] = ["to_read", "reading", "done"];
const SORTS: [&str; 4] = ["added", "updated", "year", "title"];
pub(crate) const HIGHLIGHT_TAGS: [&str; 5] = ["none", "finding", "limitation", "method", "question"];

fn digits_after<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    let head = text.get(..prefix.len())?;
    let rest = &text[prefix.len()..];
    let digits = !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit());
    (head.eq_ignore_ascii_case(prefix) && digits).then_some(rest)
}

/// A saved paper's own address (`W…` or `pmid:…`), in its stored spelling.
pub(crate) fn saved_id(text: &str) -> Option<String> {
    let text = js::trim(text);
    if digits_after(text, "w").is_some_and(|d| (2..=12).contains(&d.len())) {
        return Some(text.to_ascii_uppercase());
    }
    digits_after(text, "pmid:").filter(|d| d.len() <= 9).map(|_| text.to_ascii_lowercase())
}

/// One tag as stored: Unicode-normalised, trimmed, inner runs of space closed to one.
pub(crate) fn tag(raw: &str) -> Option<String> {
    if js::points(raw) > 200 {
        return None;
    }
    let normal: String = raw.nfc().collect();
    let tag = normal.split(js::is_space).filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" ");
    let control = tag.chars().any(|c| c < ' ' || c == '\u{7f}');
    ((1..=40).contains(&js::points(&tag)) && !control).then_some(tag)
}

/// Repeats dropped ignoring case, the first spelling kept.
fn dedupe(tags: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    tags.into_iter().filter(|tag| seen.insert(tag.to_lowercase())).collect()
}

fn is_cuid(text: &str, length: std::ops::RangeInclusive<usize>) -> bool {
    length.contains(&text.len()) && text.bytes().all(|b| b.is_ascii_alphanumeric())
}

fn string(value: &Json) -> Result<&str, No> {
    value.as_str().ok_or(No)
}

// ── the saved library ────────────────────────────────────────────────────

struct Listing {
    q: Option<String>,
    tag: Option<String>,
    status: Option<&'static str>,
    field: Option<i32>,
    sort: &'static str,
    cursor: Option<String>,
    limit: i64,
}

impl Input for Listing {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let query = given.query;
        Ok(Listing {
            q: query.trimmed("q", 1..=200)?.map(str::to_owned),
            tag: query.last("tag").map(|raw| tag(raw).ok_or(Invalid::Query)).transpose()?,
            status: query.one_of("status", &STATUSES)?,
            field: query.integer("field", 11..=36)?.map(|field| field as i32),
            sort: query.one_of("sort", &SORTS)?.unwrap_or("updated"),
            cursor: query.text("cursor", 1..=4000)?.map(str::to_owned),
            limit: query.integer("limit", 1..=50)?.unwrap_or(30),
        })
    }
}

/// Where the last row of a page sat in the sort.
enum Place {
    Moment(At),
    Year(Option<i32>),
    Title(String),
}

const BASE64: GeneralPurpose = GeneralPurpose::new(
    &URL_SAFE,
    GeneralPurposeConfig::new()
        .with_decode_allow_trailing_bits(true)
        .with_decode_padding_mode(DecodePaddingMode::RequireNone),
);

/// `decodeCursor`. None is a cursor that is refused. One that only JavaScript can judge is Node's.
fn decode_cursor(raw: &str, sort: &str) -> Result<Option<(Place, String)>, Fail> {
    if raw.is_empty() || !raw.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
        return Ok(None);
    }
    let Some(text) = BASE64.decode(raw).ok().and_then(|bytes| String::from_utf8(bytes).ok()) else {
        return Ok(None);
    };
    // A text that is JSON to neither, or only to JavaScript (a lone surrogate, a number past every double).
    let Some(parsed) = Json::parse(text.strip_prefix('\u{feff}').unwrap_or(&text).as_bytes()) else {
        return Err(Fail::Node);
    };
    let Some([of, value, id]) = parsed.as_array() else { return Ok(None) };
    let Some(id) = id.as_str().filter(|id| is_cuid(id, 1..=40)) else { return Ok(None) };
    if of.as_str() != Some(sort) {
        return Ok(None);
    }
    let place = match sort {
        "added" | "updated" => {
            let Some(text) = value.as_str() else { return Ok(None) };
            // `Date.parse` reads more than the server writes.
            Place::Moment(At::parse(text).filter(|at| at.to_string() == text).ok_or(Fail::Node)?)
        }
        "year" if value.is_null() => Place::Year(None),
        "year" => match value.as_f64().filter(|year| year.fract() == 0.0) {
            // Past a column's own numbers Postgres refuses it, which is Node's to say.
            Some(year) if year.abs() < f64::from(i32::MAX) => Place::Year(Some(year as i32)),
            Some(_) => return Err(Fail::Node),
            None => return Ok(None),
        },
        _ => match value.as_str().filter(|title| js::len(title) <= 1200) {
            Some(title) => Place::Title(title.to_owned()),
            None => return Ok(None),
        },
    };
    Ok(Some((place, id.to_owned())))
}

fn encode_cursor(sort: &str, row: &SavedRow) -> Result<String, Fail> {
    let value = match sort {
        "added" => Json::String(row.work.created_at.to_string()),
        "updated" => Json::String(row.work.updated_at.to_string()),
        "year" => row.work.year.map_or(Json::Null, |year| Json::Number(year.into())),
        _ => Json::String(row.work.title.clone()),
    };
    let cursor = Json::Array(vec![Json::String(sort.to_owned()), value, Json::String(row.id.clone())]);
    Ok(BASE64_PLAIN.encode(js::stringify(&cursor)?))
}

const BASE64_PLAIN: GeneralPurpose = base64::engine::general_purpose::URL_SAFE_NO_PAD;

pub(crate) const SAVED: &str = r#"select s.id, s."workId", s.title, s.authors, s.year, s.venue, s.doi, s."fieldId",
    coalesce(s.tags, '{}'), s.note, s.status::text, s."lastPage",
    (select count(*) from research_highlight h where h."savedWorkId" = s.id), s."createdAt", s."updatedAt",
    s.citation from research_saved_work s"#;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SavedWork {
    work_id: String,
    title: String,
    authors: String,
    year: Option<i32>,
    venue: Option<String>,
    doi: Option<String>,
    field_id: Option<i32>,
    tags: Vec<String>,
    note: String,
    status: String,
    last_page: Option<i32>,
    highlights: i64,
    created_at: At,
    updated_at: At,
    pub(crate) citation: Json,
}

pub(crate) struct SavedRow {
    id: String,
    pub(crate) work: SavedWork,
}

/// `isCiteRecord`, where an array is an object too.
fn is_cite_record(value: &Json) -> bool {
    let text = |name| value.get(name).is_some_and(|v| v.as_str().is_some());
    let object = |name| value.get(name).is_some_and(|v| matches!(v, Json::Object(_) | Json::Array(_)));
    text("id")
        && text("title")
        && value.get("authors").is_some_and(|v| v.as_array().is_some())
        && object("biblio")
        && object("ids")
}

/// `citationOf`: what was kept, or one made from the row's own columns.
fn citation(stored: Json, work: &SavedWork) -> Json {
    if is_cite_record(&stored) {
        return stored;
    }
    let object = |fields: Vec<(&str, Json)>| Json::Object(fields.into_iter().map(|(n, v)| (n.to_owned(), v)).collect());
    let string = |text: &str| Json::String(text.to_owned());
    let maybe = |text: Option<&str>| text.map_or(Json::Null, string);
    let pmid = work.work_id.strip_prefix("pmid:").filter(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()));
    let doi = work.doi.as_deref();
    object(vec![
        ("id", string(&work.work_id)),
        ("title", string(&work.title)),
        ("authors", Json::Array(Vec::new())),
        ("moreAuthors", Json::Bool(false)),
        ("year", work.year.map_or(Json::Null, |year| Json::Number(year.into()))),
        ("date", Json::Null),
        ("type", Json::Null),
        ("venue", maybe(work.venue.as_deref())),
        ("publisher", Json::Null),
        ("biblio", object(["volume", "issue", "firstPage", "lastPage"].map(|name| (name, Json::Null)).into())),
        (
            "ids",
            object(vec![
                ("openalex", if pmid.is_some() { Json::Null } else { string(&work.work_id) }),
                ("doi", maybe(doi)),
                ("pmid", maybe(pmid)),
                ("pmcid", Json::Null),
                ("arxiv", Json::Null),
            ]),
        ),
        ("url", doi.filter(|d| !d.is_empty()).map_or(Json::Null, |d| Json::String(format!("https://doi.org/{d}")))),
    ])
}

pub(crate) fn saved_row(row: &Row) -> Result<SavedRow, Fail> {
    let mut work = SavedWork {
        work_id: row.try_get(1)?,
        title: row.try_get(2)?,
        authors: row.try_get(3)?,
        year: row.try_get(4)?,
        venue: row.try_get(5)?,
        doi: row.try_get(6)?,
        field_id: row.try_get(7)?,
        tags: row.try_get(8)?,
        note: row.try_get(9)?,
        status: row.try_get(10)?,
        last_page: row.try_get(11)?,
        highlights: row.try_get(12)?,
        created_at: row.try_get(13)?,
        updated_at: row.try_get(14)?,
        citation: Json::Null,
    };
    let stored: Json = row.try_get(15)?;
    work.citation = citation(stored, &work);
    Ok(SavedRow { id: row.try_get(0)?, work })
}

pub(crate) async fn saved(ctx: &Ctx, work_id: &str) -> Result<Option<SavedWork>, Fail> {
    let sql = format!(r#"{SAVED} where s."userId" = $1 and s."workId" = $2"#);
    let row = ctx.db.one("researchSavedWork.one", &sql, &[&ctx.me()?.id, &work_id]).await?;
    row.map(|row| Ok(saved_row(&row)?.work)).transpose()
}

/// `filterWhere`, on the table as `s`.
fn filtered(sql: &mut Sql, user: &str, list: &Listing) {
    let user = sql.arg(user.to_owned());
    sql.push(&format!(r#" where s."userId" = {user}"#));
    if let Some(status) = list.status {
        let status = sql.arg(status.to_owned());
        sql.push(&format!(r#" and s.status = {status}::text::"ResearchReadStatus""#));
    }
    if let Some(field) = list.field {
        let field = sql.arg(field);
        sql.push(&format!(r#" and s."fieldId" = {field}"#));
    }
    if let Some(tag) = &list.tag {
        let tag = sql.arg(vec![tag.clone()]);
        sql.push(&format!(" and s.tags @> {tag}"));
    }
    if let Some(q) = &list.q {
        // `contains` leaves `%` and `_` as they are.
        let q = sql.arg(format!("%{q}%"));
        sql.push(&format!(" and (s.title ilike {q} or s.authors ilike {q} or s.venue ilike {q} or s.note ilike {q})"));
    }
}

fn after(sql: &mut Sql, sort: &str, place: Place, id: String) {
    let id = sql.arg(id);
    let condition = match place {
        Place::Moment(at) => {
            let column = if sort == "added" { r#"s."createdAt""# } else { r#"s."updatedAt""# };
            let at = sql.arg(at);
            format!("({column} < {at} or ({column} = {at} and s.id < {id}))")
        }
        Place::Year(None) => format!("(s.year is null and s.id < {id})"),
        Place::Year(Some(year)) => {
            let year = sql.arg(year);
            format!("(s.year < {year} or s.year is null or (s.year = {year} and s.id < {id}))")
        }
        Place::Title(title) => {
            let title = sql.arg(title);
            format!("(s.title > {title} or (s.title = {title} and s.id > {id}))")
        }
    };
    sql.push(&format!(" and {condition}"));
}

#[derive(Serialize)]
struct TagCount {
    tag: String,
    count: i32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    items: Vec<SavedWork>,
    next_cursor: Option<String>,
    total: i64,
    tags: Vec<TagCount>,
}

#[derive(Serialize)]
struct BadCursor {
    error: &'static str,
    code: &'static str,
    field: &'static str,
}

async fn library(ctx: Ctx, list: Listing) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let cursor = match &list.cursor {
        Some(raw) => match decode_cursor(raw, list.sort)? {
            Some(cursor) => Some(cursor),
            None => {
                let body = BadCursor { error: "Check the form and try again", code: "INVALID_INPUT", field: "cursor" };
                return Ok(private(Reply::json(&body)?.status(StatusCode::BAD_REQUEST)));
            }
        },
        None => None,
    };
    let mut rows = Sql::new(SAVED);
    filtered(&mut rows, &me, &list);
    if let Some((place, id)) = cursor {
        after(&mut rows, list.sort, place, id);
    }
    let order = match list.sort {
        "added" => r#"s."createdAt" desc, s.id desc"#,
        "updated" => r#"s."updatedAt" desc, s.id desc"#,
        "year" => "s.year desc nulls last, s.id desc",
        _ => "s.title asc, s.id asc",
    };
    // One row past the page says whether there is another.
    let take = rows.arg(list.limit + 1);
    rows.push(&format!(" order by {order} limit {take}"));
    let mut total = Sql::new("select count(*) from research_saved_work s");
    filtered(&mut total, &me, &list);
    let tags = r#"select t, count(*)::int as count from research_saved_work, unnest(tags) as t
        where "userId" = $1 group by t order by count desc, t asc limit 50"#;
    let args: [&dyn Arg; 1] = [&me];
    let (rows, total, tags) = tokio::try_join!(
        rows.all(&ctx.db, "researchSavedWork.list"),
        total.one(&ctx.db, "researchSavedWork.count"),
        ctx.db.all("researchSavedWork.tags", tags, &args),
    )?;
    let mut page = rows.iter().map(saved_row).collect::<Result<Vec<_>, Fail>>()?;
    let more = page.len() > list.limit as usize;
    page.truncate(list.limit as usize);
    let next_cursor = match page.last() {
        Some(last) if more => Some(encode_cursor(list.sort, last)?),
        _ => None,
    };
    let tags = tags.iter().map(|row| Ok(TagCount { tag: row.try_get(0)?, count: row.try_get(1)? }));
    let body = Page {
        items: page.into_iter().map(|row| row.work).collect(),
        next_cursor,
        total: match total {
            Some(row) => row.try_get(0)?,
            None => 0,
        },
        tags: tags.collect::<Result<_, Fail>>()?,
    };
    mine(&body)
}

/// `{ id }` in the address.
struct SavedAddress(String);

impl Input for SavedAddress {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        given.query.last("id").and_then(saved_id).map(SavedAddress).ok_or(Invalid::Query)
    }
}

#[derive(Serialize)]
struct Item {
    item: Option<SavedWork>,
}

async fn item(ctx: Ctx, SavedAddress(id): SavedAddress) -> Result<Reply, Fail> {
    mine(&Item { item: saved(&ctx, &id).await? })
}

struct Patch {
    id: String,
    tags: Option<Vec<String>>,
    note: Option<String>,
    status: Option<&'static str>,
    last_page: Option<Option<i32>>,
}

impl Input for Patch {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        Ok(Patch {
            id: fields.must("id", |v| saved_id(string(v)?).ok_or(No))?,
            tags: fields.maybe("tags", array(0..=20, |v| tag(string(v)?).ok_or(No)))?.map(dedupe),
            note: fields.maybe("note", |v| {
                Some(js::trim(string(v)?)).filter(|note| js::points(note) <= 4000).map(str::to_owned).ok_or(No)
            })?,
            status: fields.maybe("status", one_of(&STATUSES))?,
            last_page: fields.nullable("lastPage", integer(1..=100_000))?.map(|page| page.map(|page| page as i32)),
        })
    }
}

/// Each tag in the spelling the rest of the library already uses.
async fn library_casing(ctx: &Ctx, work_id: &str, tags: Vec<String>) -> Result<Vec<String>, Fail> {
    if tags.is_empty() {
        return Ok(tags);
    }
    let keys: Vec<String> = tags.iter().map(|tag| tag.to_lowercase()).collect();
    let sql = r#"select t, count(*)::int as uses from research_saved_work, unnest(tags) as t
        where "userId" = $1 and "workId" <> $2 and lower(t) = any($3::text[])
        group by t order by uses desc, t asc"#;
    let rows = ctx.db.all("researchSavedWork.casing", sql, &[&ctx.me()?.id, &work_id, &keys]).await?;
    let mut casing = std::collections::HashMap::new();
    for row in &rows {
        let tag: String = row.try_get(0)?;
        casing.entry(tag.to_lowercase()).or_insert(tag);
    }
    Ok(dedupe(tags.into_iter().map(|tag| casing.get(&tag.to_lowercase()).cloned().unwrap_or(tag))))
}

async fn update_item(ctx: Ctx, patch: Patch) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let tags = match patch.tags {
        Some(tags) => Some(library_casing(&ctx, &patch.id, tags).await?),
        None => None,
    };
    let changes = tags.is_some() || patch.note.is_some() || patch.status.is_some() || patch.last_page.is_some();
    if changes {
        let mut sql = Sql::new(r#"update research_saved_work set "updatedAt" = "#);
        let now = sql.arg(At::now());
        sql.push(&now);
        if let Some(tags) = tags {
            let tags = sql.arg(tags);
            sql.push(&format!(", tags = {tags}"));
        }
        if let Some(note) = patch.note {
            let note = sql.arg(note);
            sql.push(&format!(", note = {note}"));
        }
        if let Some(status) = patch.status {
            let status = sql.arg(status.to_owned());
            sql.push(&format!(r#", status = {status}::text::"ResearchReadStatus""#));
        }
        if let Some(last_page) = patch.last_page {
            let last_page = sql.arg(last_page);
            sql.push(&format!(r#", "lastPage" = {last_page}"#));
        }
        let (user, work) = (sql.arg(me), sql.arg(patch.id.clone()));
        sql.push(&format!(r#" where "userId" = {user} and "workId" = {work} returning id"#));
        if sql.all(&ctx.db, "researchSavedWork.update").await?.is_empty() {
            return Ok(not_found());
        }
    }
    match saved(&ctx, &patch.id).await? {
        Some(item) => mine(&Item { item: Some(item) }),
        None => Ok(not_found()),
    }
}

#[derive(Serialize)]
struct Removed {
    removed: bool,
}

async fn remove_item(ctx: Ctx, SavedAddress(id): SavedAddress) -> Result<Reply, Fail> {
    let sql = r#"delete from research_saved_work where "userId" = $1 and "workId" = $2 returning id"#;
    let gone = ctx.db.all("researchSavedWork.delete", sql, &[&ctx.me()?.id, &id]).await?;
    mine(&Removed { removed: !gone.is_empty() })
}

// ── highlights ───────────────────────────────────────────────────────────

/// `{ work }` in the address.
struct Paper(String);

impl Input for Paper {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        given.query.last("work").and_then(saved_id).map(Paper).ok_or(Invalid::Query)
    }
}

pub(crate) const HIGHLIGHT: &str = r#"select h.id, s."workId", h.page, h."startOffset", h."endPage", h."endOffset", h.exact,
    h.prefix, h.suffix, h.section, h.origin, h.tag, h.note, h."createdAt", h."updatedAt"
    from research_highlight h join research_saved_work s on s.id = h."savedWorkId""#;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Highlight {
    id: String,
    work_id: String,
    page: i32,
    start_offset: i32,
    end_page: i32,
    end_offset: i32,
    exact: String,
    prefix: String,
    suffix: String,
    section: Option<String>,
    origin: &'static str,
    tag: &'static str,
    note: String,
    created_at: At,
    updated_at: At,
}

pub(crate) fn highlight(row: &Row) -> Result<Highlight, Fail> {
    let (origin, tag): (&str, &str) = (row.try_get(10)?, row.try_get(11)?);
    Ok(Highlight {
        id: row.try_get(0)?,
        work_id: row.try_get(1)?,
        page: row.try_get(2)?,
        start_offset: row.try_get(3)?,
        end_page: row.try_get(4)?,
        end_offset: row.try_get(5)?,
        exact: row.try_get(6)?,
        prefix: row.try_get(7)?,
        suffix: row.try_get(8)?,
        section: row.try_get(9)?,
        origin: if origin == "passage" { "passage" } else { "member" },
        tag: HIGHLIGHT_TAGS.into_iter().find(|known| *known == tag).unwrap_or("none"),
        note: row.try_get(12)?,
        created_at: row.try_get(13)?,
        updated_at: row.try_get(14)?,
    })
}

#[derive(Serialize)]
struct Highlights {
    items: Vec<Highlight>,
}

async fn highlights(ctx: Ctx, Paper(work): Paper) -> Result<Reply, Fail> {
    let sql = format!(
        r#"{HIGHLIGHT} where h."userId" = $1 and s."userId" = $1 and s."workId" = $2
        order by h.page, h."startOffset", h."createdAt", h.id limit 2000"#
    );
    let rows = ctx.db.all("researchHighlight.list", &sql, &[&ctx.me()?.id, &work]).await?;
    mine(&Highlights { items: rows.iter().map(highlight).collect::<Result<_, Fail>>()? })
}

struct Mark {
    id: String,
    note: Option<String>,
    tag: Option<&'static str>,
}

impl Input for Mark {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        Ok(Mark {
            id: fields
                .must("id", |v| Some(string(v)?).filter(|id| is_cuid(id, 1..=40)).map(str::to_owned).ok_or(No))?,
            note: fields.maybe("note", |v| {
                Some(js::trim(string(v)?)).filter(|note| js::points(note) <= 4000).map(str::to_owned).ok_or(No)
            })?,
            tag: fields.maybe("tag", one_of(&HIGHLIGHT_TAGS))?,
        })
    }
}

#[derive(Serialize)]
struct Marked {
    item: Highlight,
}

async fn update_highlight(ctx: Ctx, mark: Mark) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    if mark.note.is_some() || mark.tag.is_some() {
        let mut sql = Sql::new(r#"update research_highlight set "updatedAt" = "#);
        let now = sql.arg(At::now());
        sql.push(&now);
        if let Some(note) = mark.note {
            let note = sql.arg(note);
            sql.push(&format!(", note = {note}"));
        }
        if let Some(tag) = mark.tag {
            let tag = sql.arg(tag.to_owned());
            sql.push(&format!(", tag = {tag}"));
        }
        let (id, user) = (sql.arg(mark.id.clone()), sql.arg(me.clone()));
        sql.push(&format!(r#" where id = {id} and "userId" = {user} returning id"#));
        if sql.all(&ctx.db, "researchHighlight.update").await?.is_empty() {
            return Ok(not_found());
        }
    }
    let sql = format!(r#"{HIGHLIGHT} where h.id = $1 and h."userId" = $2"#);
    let row = ctx.db.one("researchHighlight.one", &sql, &[&mark.id, me]).await?;
    match row {
        Some(row) => mine(&Marked { item: highlight(&row)? }),
        None => Ok(not_found()),
    }
}

/// `{ id }` of a highlight in the address.
struct HighlightId(String);

impl Input for HighlightId {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let id = given.query.last("id").filter(|id| is_cuid(id, 1..=40));
        id.map(|id| HighlightId(id.to_owned())).ok_or(Invalid::Query)
    }
}

async fn remove_highlight(ctx: Ctx, HighlightId(id): HighlightId) -> Result<Reply, Fail> {
    let sql = r#"delete from research_highlight where id = $1 and "userId" = $2 returning id"#;
    let gone = ctx.db.all("researchHighlight.delete", sql, &[&id, &ctx.me()?.id]).await?;
    mine(&Removed { removed: !gone.is_empty() })
}

// ── watches ──────────────────────────────────────────────────────────────

const WATCH_LIMIT: i64 = 10;
pub(crate) const WATCH: &str = r#"select id, picks, names, email, "lastRunAt", "createdAt" from research_watch"#;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Watch {
    id: String,
    picks: String,
    names: Json,
    email: bool,
    last_run_at: Option<At>,
    created_at: At,
}

fn is_keyword(text: &str) -> bool {
    (2..=80).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn is_topic(text: &str) -> bool {
    text.strip_prefix('T').is_some_and(|d| (1..=6).contains(&d.len()) && d.bytes().all(|b| b.is_ascii_digit()))
}

/// `isWatchNames`, or else what the picks say (`parsePicks`), named by their ids.
fn watch_names(stored: Json, picks: &str) -> Json {
    let whole = stored.as_array().is_some_and(|names| {
        (1..=3).contains(&names.len())
            && names.iter().all(|name| {
                let text = |field| name.get(field).and_then(Json::as_str);
                matches!(text("kind"), Some("keyword" | "topic")) && text("id").is_some() && text("name").is_some()
            })
    });
    if whole {
        return stored;
    }
    let mut parts: Vec<&str> = Vec::new();
    for part in picks.split(',').map(js::trim).filter(|part| !part.is_empty()) {
        if !parts.contains(&part) {
            parts.push(part);
        }
    }
    if parts.len() > 3 || !parts.iter().all(|part| is_topic(part) || is_keyword(part)) {
        return Json::Array(Vec::new());
    }
    let name = |part: &str| {
        let kind = if is_topic(part) { "topic" } else { "keyword" };
        let fields = [("kind", kind), ("id", part), ("name", part)];
        Json::Object(fields.map(|(n, v)| (n.to_owned(), Json::String(v.to_owned()))).into())
    };
    Json::Array(parts.into_iter().map(name).collect())
}

pub(crate) fn watch(row: &Row) -> Result<Watch, Fail> {
    let picks: String = row.try_get(1)?;
    Ok(Watch {
        id: row.try_get(0)?,
        names: watch_names(row.try_get(2)?, &picks),
        picks,
        email: row.try_get(3)?,
        last_run_at: row.try_get(4)?,
        created_at: row.try_get(5)?,
    })
}

#[derive(Serialize)]
struct Watches {
    watches: Vec<Watch>,
    limit: i64,
}

async fn watches(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = format!(r#"{WATCH} where "userId" = $1 order by "createdAt" desc, id desc limit $2"#);
    let rows = ctx.db.all("researchWatch.list", &sql, &[&ctx.me()?.id, &WATCH_LIMIT]).await?;
    mine(&Watches { watches: rows.iter().map(watch).collect::<Result<_, Fail>>()?, limit: WATCH_LIMIT })
}

fn watch_id(text: &str) -> Option<String> {
    let id = js::trim(text);
    let plain = id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit());
    ((8..=40).contains(&id.len()) && plain).then(|| id.to_owned())
}

struct Switch {
    id: String,
    email: bool,
}

impl Input for Switch {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        Ok(Switch {
            id: fields.must("id", |v| watch_id(text(0..=usize::MAX)(v)?).ok_or(No))?,
            email: fields.must("email", boolean)?,
        })
    }
}

#[derive(Serialize)]
struct Switched {
    watch: Watch,
}

async fn update_watch(ctx: Ctx, switch: Switch) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let update = r#"update research_watch set email = $1 where id = $2 and "userId" = $3 returning id"#;
    if ctx.db.all("researchWatch.update", update, &[&switch.email, &switch.id, me]).await?.is_empty() {
        return Ok(not_found());
    }
    let sql = format!(r#"{WATCH} where id = $1 and "userId" = $2"#);
    match ctx.db.one("researchWatch.one", &sql, &[&switch.id, me]).await? {
        Some(row) => mine(&Switched { watch: watch(&row)? }),
        None => Ok(not_found()),
    }
}

struct WatchId(String);

impl Input for WatchId {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        given.query.last("id").and_then(watch_id).map(WatchId).ok_or(Invalid::Query)
    }
}

async fn remove_watch(ctx: Ctx, WatchId(id): WatchId) -> Result<Reply, Fail> {
    let sql = r#"delete from research_watch where id = $1 and "userId" = $2 returning id"#;
    let gone = ctx.db.all("researchWatch.delete", sql, &[&id, &ctx.me()?.id]).await?;
    mine(&Removed { removed: !gone.is_empty() })
}

// ── the register and one stored r-index ──────────────────────────────────

/// `FIELDS` of `lib/rmh-research/scholar/fields.ts`, by id from 11 on.
const FIELDS: [&str; 26] = [
    "Agricultural and Biological Sciences",
    "Arts and Humanities",
    "Biochemistry, Genetics and Molecular Biology",
    "Business, Management and Accounting",
    "Chemical Engineering",
    "Chemistry",
    "Computer Science",
    "Decision Sciences",
    "Earth and Planetary Sciences",
    "Economics, Econometrics and Finance",
    "Energy",
    "Engineering",
    "Environmental Science",
    "Immunology and Microbiology",
    "Materials Science",
    "Mathematics",
    "Medicine",
    "Neuroscience",
    "Nursing",
    "Pharmacology, Toxicology and Pharmaceutics",
    "Physics and Astronomy",
    "Psychology",
    "Social Sciences",
    "Veterinary",
    "Dentistry",
    "Health Professions",
];

#[derive(Serialize)]
struct Field {
    id: i32,
    name: &'static str,
}

struct Ranked {
    field: Option<i32>,
    page: i64,
}

impl Input for Ranked {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Ranked {
            field: given.query.integer("field", 11..=36)?.map(|field| field as i32),
            page: given.query.integer("page", 1..=50)?.unwrap_or(1),
        })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    id: String,
    name: String,
    institution: Option<String>,
    r: i32,
    h: Option<i32>,
    works: i32,
    citations: i32,
    field: Option<Field>,
    computed_at: At,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Register {
    total: i64,
    page: i64,
    per_page: i64,
    entries: Vec<Entry>,
}

const PER_PAGE: i64 = 25;

async fn register(ctx: Ctx, ranked: Ranked) -> Result<Reply, Fail> {
    let chosen = |sql: &mut Sql| {
        sql.push(" where status = 'done'");
        if let Some(field) = ranked.field {
            let field = sql.arg(field);
            sql.push(&format!(r#" and "fieldId" = {field}"#));
        }
    };
    let mut total = Sql::new("select count(*) from research_author_metric");
    chosen(&mut total);
    let mut rows = Sql::new(
        r#"select "authorId", name, institution, r, h, works, citations, "fieldId", "computedAt"
        from research_author_metric"#,
    );
    chosen(&mut rows);
    let (take, skip) = (rows.arg(PER_PAGE), rows.arg((ranked.page - 1) * PER_PAGE));
    rows.push(&format!(r#" order by r desc, citations desc, "authorId" limit {take} offset {skip}"#));
    let (total, rows) = tokio::try_join!(
        total.one(&ctx.db, "researchAuthorMetric.count"),
        rows.all(&ctx.db, "researchAuthorMetric.register"),
    )?;
    let entries = rows.iter().map(|row| {
        let field: Option<i32> = row.try_get(7)?;
        let computed: Option<At> = row.try_get(8)?;
        Ok(Entry {
            id: row.try_get(0)?,
            name: row.try_get(1)?,
            institution: row.try_get(2)?,
            r: row.try_get(3)?,
            h: row.try_get(4)?,
            works: row.try_get(5)?,
            citations: row.try_get(6)?,
            field: field.and_then(|id| {
                let name = *FIELDS.get(usize::try_from(id - 11).ok()?)?;
                Some(Field { id, name })
            }),
            computed_at: computed.unwrap_or(At(0)),
        })
    });
    let body = Register {
        total: match total {
            Some(row) => row.try_get(0)?,
            None => 0,
        },
        page: ranked.page,
        per_page: PER_PAGE,
        entries: entries.collect::<Result<_, Fail>>()?,
    };
    Reply::json(&body)
}

/// `idQuery`: any address the site reads a researcher by.
struct Address(String);

impl Input for Address {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let id = given.query.last("id").map(js::trim).filter(|id| {
            (2..=200).contains(&js::points(id)) && !id.chars().any(|c| js::is_space(c) || "<>\"".contains(c))
        });
        id.map(|id| Address(id.to_owned())).ok_or(Invalid::Query)
    }
}

/// `shortId`, of an author: the `A…` that the address ends with.
fn author(address: &str) -> Option<String> {
    let stem = address.trim_end_matches(|c: char| c.is_ascii_digit());
    let digits = &address[stem.len()..];
    (!digits.is_empty() && stem.ends_with(['a', 'A'])).then(|| format!("A{digits}"))
}

#[derive(Serialize)]
struct State {
    state: Option<Json>,
}

/// The `error` column holds a code; older rows hold free text, read as a source failure.
fn error_code(error: Option<&str>) -> Json {
    let code = error.filter(|error| !error.is_empty()).map(|error| {
        ["allowance", "timeout", "stopped", "source"].into_iter().find(|code| *code == error).unwrap_or("source")
    });
    code.map_or(Json::Null, |code| Json::String(code.to_owned()))
}

/// `emptyState`, without what `asState` puts over it anyway.
fn empty_state() -> Vec<(String, Json)> {
    let text = r#"{"authorId":"","status":"","progress":null,"r":0,"h":null,"core":[],
        "totals":{"raw":0,"live":0,"carried":0,"score":0},"reach":[],"computedAt":null,"error":null,
        "metric":"r2","reachFrom":0}"#;
    match Json::parse(text.as_bytes()) {
        Some(Json::Object(fields)) => fields,
        _ => Vec::new(),
    }
}

async fn r_index(ctx: Ctx, Address(address): Address) -> Result<Reply, Fail> {
    let row = match author(&address) {
        Some(id) => {
            let sql = r#"select "authorId", status, r, h, "progressDone", "progressTotal", "computedAt", error, state
                from research_author_metric where "authorId" = $1"#;
            ctx.db.one("researchAuthorMetric.one", sql, &[&id]).await?
        }
        None => None,
    };
    let state = match row {
        None => None,
        Some(row) => {
            let stored: Option<Json> = row.try_get(8)?;
            let mut fields = match stored {
                None | Some(Json::Null) => empty_state(),
                Some(Json::Object(fields)) => fields,
                // A spread of anything else is JavaScript's to say.
                Some(_) => return Err(Fail::Node),
            };
            // `{ ...base, authorId, … }`: a key that is there keeps its place.
            let mut set = |name: &str, value: Json| match fields.iter_mut().find(|(known, _)| known == name) {
                Some(field) => field.1 = value,
                None => fields.push((name.to_owned(), value)),
            };
            let number = |n: i32| Json::Number(n.into());
            let (done, total): (i32, i32) = (row.try_get(4)?, row.try_get(5)?);
            set("authorId", Json::String(row.try_get(0)?));
            set("status", Json::String(row.try_get(1)?));
            set("r", number(row.try_get(2)?));
            // `row.h ?? base.h`: with neither there is no `h`.
            if let Some(h) = row.try_get::<_, Option<i32>>(3)? {
                set("h", number(h));
            }
            set("progress", Json::Object(vec![("done".to_owned(), number(done)), ("total".to_owned(), number(total))]));
            let computed: Option<At> = row.try_get(6)?;
            set("computedAt", computed.map_or(Json::Null, |at| Json::String(at.to_string())));
            set("error", Json::Null);
            set("errorCode", error_code(row.try_get(7)?));
            Some(Json::Object(fields))
        }
    };
    Ok(Reply::json(&State { state })?.header(header::CACHE_CONTROL, "no-store"))
}

// ── the indexes ──────────────────────────────────────────────────────────

/// `SOURCE_IDS` of `lib/rmh-research/scholar/sources.ts`, in its order.
const SOURCE_IDS: [&str; 9] =
    ["openalex", "crossref", "pubmed", "europepmc", "arxiv", "datacite", "opencitations", "ror", "wikidata"];

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Source {
    id: &'static str,
    state: &'static str,
    until: Option<At>,
    last_ok_at: Option<At>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Sources {
    level: &'static str,
    level_until: Option<At>,
    sources: Vec<Source>,
}

fn finite(raw: &Option<Vec<u8>>) -> Option<f64> {
    let text = String::from_utf8_lossy(raw.as_deref()?);
    Some(js::number(&text)).filter(|n| n.is_finite())
}

/// `ms ? new Date(ms).toISOString() : null`.
fn moment(ms: Option<f64>) -> Option<At> {
    ms.filter(|ms| *ms != 0.0).map(|ms| At(ms as i64))
}

/// The state of each index and of the day's credits, from what the Node servers count in Redis (`health.server.ts`,
/// `budget.server.ts`, the rules of `budget-policy.ts`). When Redis does not say, only Node knows.
async fn sources(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let Some(redis) = &ctx.redis else { return Err(Fail::Node) };
    let now = At::now().0;
    let day: String = At(now).to_string().chars().take(10).filter(|c| *c != '-').collect();
    let mut keys: Vec<String> =
        SOURCE_IDS.iter().flat_map(|id| [format!("rr:src:{id}:cool"), format!("rr:src:{id}:ok")]).collect();
    keys.extend(["spent", "low", "limit"].map(|name| format!("rr:oa:b:{day}:{name}")));
    keys.push("rr:oa:b:out".to_owned());
    let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
    let Some(found) = redis.state_get_many(&keys).await else { return Err(Fail::Node) };

    let sources = SOURCE_IDS.iter().zip(found.chunks(2)).map(|(&id, pair)| {
        // An empty text is no number here, and 0 in the budget's keys below.
        let number = |raw: &Option<Vec<u8>>| raw.as_ref().filter(|raw| !raw.is_empty()).and(finite(raw));
        let cool = number(&pair[0]).filter(|until| *until > now as f64);
        Source {
            id,
            state: if cool.is_some() { "resting" } else { "ok" },
            until: moment(cool),
            last_ok_at: moment(number(&pair[1])),
        }
    });
    let sources: Vec<Source> = sources.collect();

    let budget = &found[SOURCE_IDS.len() * 2..];
    let out = budget[3].as_deref().and_then(Json::parse);
    let out = out.and_then(|out| out.get("until").and_then(Json::as_f64)).filter(|until| *until > now as f64);
    let limit = finite(&budget[2]).unwrap_or(1000.0);
    let spent = finite(&budget[0]).unwrap_or(0.0);
    let remaining = (limit - spent).min(finite(&budget[1]).unwrap_or(limit)).max(0.0);
    let share = if limit > 0.0 { remaining / limit } else { 0.0 };
    let level = match share {
        _ if out.is_some() => "resting",
        share if share >= 0.5 => "normal",
        share if share >= 0.25 => "frugal",
        share if share >= 0.05 => "reserve",
        _ => "resting",
    };
    let midnight = (now.div_euclid(DAY) + 1) * DAY;
    let until = out.or((level != "normal").then(|| (midnight + 60_000) as f64));
    Reply::json(&Sources { level, level_until: moment(until), sources })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_saved_paper_has_two_addresses() {
        assert_eq!(saved_id(" w12 ").as_deref(), Some("W12"));
        assert_eq!(saved_id("PMID:9").as_deref(), Some("pmid:9"));
        for bad in ["W1", "w1234567890123", "pmid:", "pmid:1234567890", "doi:10.1/x", "é12", ""] {
            assert_eq!(saved_id(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_tag_is_tidied_then_held_to_its_length() {
        assert_eq!(tag("  Machine \n\t learning ").as_deref(), Some("Machine learning"));
        assert_eq!(tag("e\u{301}").as_deref(), Some("é"));
        assert_eq!((tag(""), tag(" "), tag("a\u{1}"), tag(&"x".repeat(41))), (None, None, None, None));
        assert_eq!(dedupe(["ML", "ml", "a"].map(str::to_owned)), ["ML", "a"]);
    }

    #[test]
    fn an_author_is_what_the_address_ends_with() {
        assert_eq!(author("https://openalex.org/a5023888391").as_deref(), Some("A5023888391"));
        for bad in ["W12", "A", "12", "A12x"] {
            assert_eq!(author(bad), None, "{bad}");
        }
    }
}
