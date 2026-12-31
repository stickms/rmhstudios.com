//! RMH Research's endpoints that read one paper from the sources (`fullWork`, `research_work.rs`): the work page, a
//! save to the library and a new highlight (`lib/rmh-research/api`, `library.server.ts`, `highlights.server.ts`).
//! What a member keeps of a paper is read by the server: nothing the client says of it is stored.

use std::time::Duration;

use http::{Method, StatusCode};
use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;

use super::research::{self, HIGHLIGHT, HIGHLIGHT_TAGS, not_found, private, saved, saved_id};
use super::research_outside::{openalex_id, unavailable, until_of};
use crate::App;
use crate::cache::Keep;
use crate::db::Arg;
use crate::endpoint::{Cached, Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At};
use crate::limit::{Limit, READ, WRITE};
use crate::reply::Reply;
use crate::research_cite::short_name;
use crate::research_net::{Kind, SourceError};
use crate::research_oa::{self as oa, Work, YearCount};
use crate::research_sources as sources;
use crate::research_work::full_work;
use crate::valid::{No, integer, object, one_of, text};

pub fn endpoints() -> Vec<Endpoint> {
    let hours = Cached::public(3600).shared(21_600).stale(86_400);
    vec![
        endpoint(Method::GET, "/api/research/work", work).for_whom(Who::Unasked).limit(READ).cached(hours),
        endpoint(Method::GET, "/api/research/work/time", work_time)
            .for_whom(Who::Unasked)
            .limit(READ)
            .cached(Cached::public(600).shared(1800).stale(3600)),
        endpoint(Method::GET, "/api/research/count", count)
            .for_whom(Who::Unasked)
            .limit(Limit::new("research-count", 90.0, 60_000))
            .cached(Cached::public(600).shared(3600).stale(86_400)),
        endpoint(Method::GET, "/api/research/researcher/facts", facts)
            .for_whom(Who::Unasked)
            .limit(READ)
            .cached(Cached::public(3600).shared(86_400).stale(604_800)),
        endpoint(Method::POST, "/api/research/library", save).limit(WRITE),
        endpoint(Method::POST, "/api/research/highlights", mark).limit(WRITE),
    ]
}

/// `address` in `scholar/schemas.ts`.
fn address(raw: &str) -> Option<String> {
    let raw = js::trim(raw);
    let plain = !raw.chars().any(|c| js::is_space(c) || matches!(c, '<' | '>' | '"'));
    (plain && (2..=200).contains(&js::points(raw))).then(|| raw.to_owned())
}

struct Address(String);

impl Input for Address {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        given.query.last("id").and_then(address).map(Address).ok_or(Invalid::Query)
    }
}

async fn work(ctx: Ctx, Address(id): Address) -> Result<Reply, Fail> {
    #[derive(Serialize)]
    struct Found {
        work: Work,
    }
    match full_work(&ctx.app, &id).await {
        Ok(Some(work)) => Reply::json(&Found { work }),
        Ok(None) => Err(Reply::error(404, "Not found").into()),
        Err(fail) => Err(SourceError::of(&fail).map_or(fail, |error| unavailable(&error))),
    }
}

// ── a paper in time ──────────────────────────────────────────────────────

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Times {
    citing: Vec<YearCount>,
    references: Vec<YearCount>,
    read_at: String,
}

async fn work_time(ctx: Ctx, Address(address): Address) -> Result<Reply, Fail> {
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Said<'a> {
        mode: &'static str,
        citing: &'a [YearCount],
        references: &'a [YearCount],
        read_at: Option<&'a str>,
        until: Option<At>,
    }
    let none = |until| Reply::json(&Said { mode: "uncounted", citing: &[], references: &[], read_at: None, until });
    let down = |fail: Fail| SourceError::of(&fail).map_or(fail, |error| unavailable(&error));
    let Some(id) = openalex_id(&ctx, &address).await.map_err(down)? else { return none(None) };
    let (app, of) = (ctx.app.clone(), id.clone());
    let load = move || async move {
        let (citing, references) = (format!("cites:{of}"), format!("cited_by:{of}"));
        let (citing, references) =
            tokio::try_join!(oa::year_counts(&app, &citing), oa::year_counts(&app, &references))?;
        Ok(Times { citing, references, read_at: At::now().to_string() })
    };
    let two_days = Duration::from_millis(2 * DAY);
    match ctx.app.cache.aging(&format!("rr:time:v1:{id}"), Keep::ms(DAY), two_days, load).await {
        Ok(times) => Reply::json(&Said {
            mode: "full",
            citing: &times.citing,
            references: &times.references,
            read_at: Some(&times.read_at),
            until: None,
        }),
        Err(fail) => match SourceError::of(&fail) {
            Some(error) if error.source == "openalex" => none(until_of(&ctx, &error).await),
            _ => Err(down(fail)),
        },
    }
}

// ── how many a search would find ─────────────────────────────────────────

struct Asking {
    q: Option<String>,
    field: Option<i64>,
    from: Option<i64>,
    to: Option<i64>,
    oa: Option<&'static str>,
    kind: Option<&'static str>,
    pubmed: bool,
}

impl Input for Asking {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let query = given.query;
        const SOURCES: [&str; 7] = ["all", "openalex", "crossref", "pubmed", "europepmc", "arxiv", "datacite"];
        Ok(Asking {
            q: query.trimmed("q", 1..=300)?.map(str::to_owned),
            field: query.integer("field", 11..=36)?,
            from: query.integer("from", 1500..=2100)?,
            to: query.integer("to", 1500..=2100)?,
            oa: query.one_of("oa", &["1"])?,
            kind: query.one_of("type", &["article", "preprint", "book", "dataset", "software"])?,
            pubmed: query.one_of("source", &SOURCES)? == Some("pubmed"),
        })
    }
}

/// The query uses AND, OR, NOT or a field tag (`parseQueryTerms`).
fn has_operators(q: &str) -> bool {
    let normal: String = q.nfkc().collect();
    let mut words = normal.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'));
    normal.contains('[') || words.any(|w| matches!(w, "AND" | "OR" | "NOT"))
}

/// `queryKey`.
fn query_key(q: &str) -> String {
    let normal: String = q.nfkc().collect();
    let joined = normal.split(js::is_space).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ");
    if has_operators(&joined) { joined } else { joined.to_lowercase() }
}

/// `groupSafe`: the query made safe to wrap in brackets ahead of the filters.
fn group_safe(q: &str) -> String {
    let mut text = q.to_owned();
    if text.matches('"').count() % 2 == 1
        && let Some(last) = text.rfind('"')
    {
        text.remove(last);
    }
    let (mut out, mut depth, mut quoted) = (String::with_capacity(text.len()), 0usize, false);
    for c in text.chars() {
        match c {
            '"' => quoted = !quoted,
            '(' if !quoted => depth += 1,
            ')' if !quoted => {
                if depth == 0 {
                    continue;
                }
                depth -= 1;
            }
            _ => {}
        }
        out.push(c);
    }
    out.extend(std::iter::repeat_n(')', depth));
    out
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Count {
    count: Option<f64>,
    basis: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    reason: Option<String>,
    read_at: String,
}

fn counted(count: Option<f64>, basis: &str, reason: Option<&str>) -> Count {
    let reason = reason.map(str::to_owned).or_else(|| count.is_none().then(|| "source".to_owned()));
    Count { count, basis: basis.to_owned(), reason, read_at: At::now().to_string() }
}

async fn pubmed_count(app: &App, asked: &Asking) -> Result<Count, SourceError> {
    // PubMed has no field filter, and no words means nothing to ask it.
    let Some(q) = asked.q.as_deref().filter(|_| asked.field.is_none()) else {
        return Ok(counted(None, "pubmed", None));
    };
    let mut parts = vec![format!("({})", group_safe(q))];
    if asked.from.is_some() || asked.to.is_some() {
        parts.push(format!("{}:{}[dp]", asked.from.unwrap_or(1800), asked.to.unwrap_or(3000)));
    }
    match asked.kind {
        Some("article") => parts.push("journal article[pt]".to_owned()),
        Some("preprint") => parts.push("preprint[pt]".to_owned()),
        _ => {}
    }
    if asked.oa.is_some() {
        parts.push("\"free full text\"[sb]".to_owned());
    }
    let count = sources::pubmed_count(app, &group_safe(&parts.join(" AND "))).await?;
    Ok(counted(count, "pubmed", None))
}

async fn openalex_count(app: &App, asked: &Asking) -> Result<Count, SourceError> {
    let mut parts = Vec::new();
    match (asked.from, asked.to) {
        (Some(from), Some(to)) => parts.push(format!("publication_year:{from}-{to}")),
        (Some(from), None) => parts.push(format!("publication_year:>{}", from - 1)),
        (None, Some(to)) => parts.push(format!("publication_year:<{}", to + 1)),
        (None, None) => {}
    }
    let kind = match asked.kind {
        Some("article") => Some("type:article|review"),
        Some("preprint") => Some("type:preprint"),
        Some("book") => Some("type:book|book-chapter"),
        Some("dataset") => Some("type:dataset"),
        _ => None,
    };
    parts.extend(kind.map(str::to_owned));
    if asked.oa.is_some() {
        parts.push("is_oa:true".to_owned());
    }
    parts.extend(asked.field.map(|field| format!("primary_topic.field.id:{field}")));
    let filter = parts.join(",");
    let words = js::trim(asked.q.as_deref().unwrap_or_default());
    let basis = if words.is_empty() { "filters" } else { "titles" };
    let found = if !words.is_empty() {
        // A title match takes plain words: an operator, a bracket or a field tag would be counted as letters.
        if has_operators(words) || words.contains(['"', '(', ')', '[', ']']) {
            return Ok(counted(None, basis, None));
        }
        oa::title_count(app, js::head(words, 80), &filter).await
    } else if filter.is_empty() {
        return Ok(counted(None, basis, None));
    } else {
        oa::filter_count(app, &filter).await
    };
    match found {
        Ok(count) => Ok(counted(count, basis, None)),
        Err(error) if error.kind == Kind::Budget => Ok(counted(None, basis, Some("budget"))),
        // A request refused as malformed will never work, and the answer may be kept.
        Err(error) if error.kind == Kind::BadRequest => Ok(counted(None, basis, None)),
        Err(error) => Err(error),
    }
}

async fn count(ctx: Ctx, asked: Asking) -> Result<Reply, Fail> {
    let source = if asked.pubmed { "pubmed" } else { "openalex" };
    let number = |n: Option<i64>| n.map(|n| n.to_string()).unwrap_or_default();
    let key = [
        "rr:count:v1".to_owned(),
        source.to_owned(),
        query_key(asked.q.as_deref().unwrap_or_default()),
        number(asked.field),
        number(asked.from),
        number(asked.to),
        asked.oa.unwrap_or_default().to_owned(),
        asked.kind.unwrap_or_default().to_owned(),
    ]
    .join("|");
    let ttl = |count: &Count| {
        let budget = count.reason.as_deref() == Some("budget");
        Duration::from_millis(if budget { 600_000 } else { DAY })
    };
    let load = async || {
        let found = match asked.pubmed {
            true => pubmed_count(&ctx.app, &asked).await,
            false => openalex_count(&ctx.app, &asked).await,
        };
        Ok(found?)
    };
    match ctx.app.cache.through(&key, Keep::ms(DAY).tagged(&["rr-count"]), ttl, load).await {
        Ok(count) => Reply::json(&*count),
        Err(fail) if SourceError::of(&fail).is_some() => {
            let basis = match (&asked.q, asked.pubmed) {
                (None, _) => "filters",
                (Some(_), true) => "pubmed",
                (Some(_), false) => "titles",
            };
            Reply::json(&counted(None, basis, Some("source")))
        }
        Err(fail) => Err(fail),
    }
}

// ── what else is known of a researcher ───────────────────────────────────

struct Facts {
    id: String,
    lang: &'static str,
}

impl Input for Facts {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        const LOCALES: [&str; 9] = ["en", "zh", "ar", "hi", "es", "fr", "pt", "ru", "ja"];
        let id = js::trim(given.query.last("id").ok_or(Invalid::Query)?);
        let digits = id.strip_prefix(['A', 'a']).filter(|d| (2..=12).contains(&d.len()));
        if !digits.is_some_and(|d| d.bytes().all(|b| b.is_ascii_digit())) {
            return Err(Invalid::Query);
        }
        let lang = match given.query.last("lang") {
            None => "en",
            Some(tag) => {
                let tag = js::trim(tag);
                let (base, region) = tag.split_once('-').map_or((tag, None), |(b, r)| (b, Some(r)));
                let right = (2..=3).contains(&base.len())
                    && base.bytes().all(|b| b.is_ascii_lowercase())
                    && region.is_none_or(|r| (2..=4).contains(&r.len()) && r.bytes().all(|b| b.is_ascii_alphabetic()));
                if !right {
                    return Err(Invalid::Query);
                }
                LOCALES.into_iter().find(|known| *known == base).unwrap_or("en")
            }
        };
        Ok(Facts { id: id.to_ascii_uppercase(), lang })
    }
}

async fn facts(ctx: Ctx, Facts { id, lang }: Facts) -> Result<Reply, Fail> {
    #[derive(Serialize)]
    struct Said<'a> {
        facts: Option<&'a crate::research_facts::Facts>,
    }
    match crate::research_facts::researcher_facts(&ctx.app, &id, lang).await {
        Ok(found) => Reply::json(&Said { facts: found.as_deref() }),
        Err(fail) => Err(SourceError::of(&fail).map_or(fail, |error| unavailable(&error))),
    }
}

// ── saving a paper ───────────────────────────────────────────────────────

const DAY: u64 = 86_400_000;
const PAPERS: i64 = 5000;
const CITE_AUTHORS: usize = 100;
const PER_PAPER: i64 = 2000;
const PER_MEMBER: i64 = 20_000;

/// `SOURCES_DOWN`.
fn sources_down() -> Result<Reply, Fail> {
    #[derive(Serialize)]
    struct Down {
        error: &'static str,
    }
    let body = Down { error: "The paper indexes did not answer. Try again in a moment." };
    Ok(private(Reply::json(&body)?.status(StatusCode::BAD_GATEWAY)))
}

fn full(scope: &'static str, limit: i64) -> Result<Reply, Fail> {
    #[derive(Serialize)]
    struct Full {
        error: &'static str,
        code: &'static str,
        scope: &'static str,
        limit: i64,
    }
    let body = Full { error: "You're out of storage", code: "QUOTA_EXCEEDED", scope, limit };
    Ok(private(Reply::json(&body)?.status(StatusCode::PAYLOAD_TOO_LARGE)))
}

/// The paper the sources know by this address that a member may keep: the outer error is an answer to give instead.
async fn paper(ctx: &Ctx, address: &str) -> Result<Result<Work, Reply>, Fail> {
    match full_work(&ctx.app, address).await {
        // A paper the item routes could not address is not saved: it could never be read back or removed.
        Ok(Some(work)) if saved_id(&work.row.id).is_some() => Ok(Ok(work)),
        Ok(_) => Ok(Err(not_found())),
        Err(fail) if SourceError::of(&fail).is_some() => Ok(Err(sources_down()?)),
        Err(fail) => Err(fail),
    }
}

/// `clip`: at most `most` UTF-16 units, an ellipsis where it was cut.
fn clip(text: &str, most: usize) -> String {
    if js::len(text) <= most {
        return text.to_owned();
    }
    format!("{}…", js::head(text, most - 1).trim_end_matches(js::is_space))
}

/// `bylineOf`.
fn byline(names: &[&str], more: bool) -> String {
    if names.is_empty() {
        return String::new();
    }
    let cut = more || names.len() > 3;
    let shown = names.iter().take(if cut { 2 } else { 3 }).map(|n| short_name(n)).collect::<Vec<_>>().join(", ");
    clip(&if cut { format!("{shown} et al.") } else { shown }, 600)
}

#[derive(Serialize)]
struct CiteIds<'a> {
    openalex: Option<&'a str>,
    doi: Option<&'a str>,
    pmid: Option<&'a str>,
    pmcid: Option<&'a str>,
    arxiv: Option<&'a str>,
}

/// `toCiteRecord`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Citation<'a> {
    id: &'a str,
    title: &'a str,
    authors: &'a [&'a str],
    more_authors: bool,
    year: Option<f64>,
    date: Option<&'a str>,
    #[serde(rename = "type")]
    kind: Option<&'a str>,
    venue: Option<&'a str>,
    publisher: Option<&'a str>,
    biblio: &'a crate::research_oa::Biblio,
    ids: CiteIds<'a>,
    url: Option<String>,
}

enum Saved {
    Kept,
    Full,
}

/// `saveWork`: the snapshot of the paper, over the member's earlier one, whose tags, note and place stay.
async fn keep(ctx: &Ctx, me: &str, work: &Work) -> Result<Saved, Fail> {
    let row = &work.row;
    let has = r#"select id from research_saved_work where "userId" = $1 and "workId" = $2"#;
    if ctx.db.one("researchSavedWork.id", has, &[&me, &row.id]).await?.is_none() {
        let count = r#"select count(*) from research_saved_work where "userId" = $1"#;
        let count: i64 = match ctx.db.one("researchSavedWork.count", count, &[&me]).await? {
            Some(row) => row.try_get(0)?,
            None => 0,
        };
        if count >= PAPERS {
            return Ok(Saved::Full);
        }
    }
    let names: Vec<&str> = row.authors.iter().map(|a| js::trim(&a.name)).filter(|n| !n.is_empty()).collect();
    let more = row.more_authors || names.len() > CITE_AUTHORS;
    let doi = row.ids.doi.as_deref().filter(|doi| !doi.is_empty());
    let citation = Citation {
        id: &row.id,
        title: &row.title,
        authors: &names[..names.len().min(CITE_AUTHORS)],
        more_authors: more,
        year: row.year,
        date: row.date.as_deref(),
        kind: row.work_type.as_deref(),
        venue: row.venue.as_deref(),
        publisher: work.publisher.as_deref(),
        biblio: &work.biblio,
        ids: CiteIds {
            openalex: row.ids.openalex.as_deref(),
            doi: row.ids.doi.as_deref(),
            pmid: row.ids.pmid.as_deref(),
            pmcid: row.ids.pmcid.as_deref(),
            arxiv: row.ids.arxiv.as_deref(),
        },
        url: doi.map(|doi| format!("https://doi.org/{doi}")).or_else(|| row.locations.landing_url.clone()),
    };
    let authors = byline(citation.authors, more);
    let title = clip(js::trim(&row.title), 600);
    let year = row.year.map(|year| year as i32);
    let venue = row.venue.as_deref().filter(|v| !v.is_empty()).map(|v| clip(js::trim(v), 300));
    // A cut DOI would point at another paper, so one too long for the column is left out of it.
    let short_doi = row.ids.doi.as_deref().map(js::trim).filter(|doi| !doi.is_empty() && js::len(doi) <= 200);
    let field = row.field.as_ref().map(|field| field.id as i32);
    let citation = js::Json::parse(&js::stringify(&citation)?).ok_or_else(|| Fail::broke("a citation"))?;
    let upsert = r#"insert into research_saved_work
        (id, "userId", "workId", title, authors, year, venue, doi, "fieldId", citation, "updatedAt")
        values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
        on conflict ("userId", "workId") do update set title = excluded.title, authors = excluded.authors,
            year = excluded.year, venue = excluded.venue, doi = excluded.doi, "fieldId" = excluded."fieldId",
            citation = excluded.citation, "updatedAt" = excluded."updatedAt"
        returning id"#;
    let (id, now) = (crate::id::cuid(), At::now());
    let args: [&dyn Arg; 11] =
        [&id, &me, &row.id, &title, &authors, &year, &venue, &short_doi, &field, &citation, &now];
    ctx.db.all("researchSavedWork.upsert", upsert, &args).await?;
    Ok(Saved::Kept)
}

struct Save(String);

impl Input for Save {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        Ok(Save(fields.must("id", |v| address(text(0..=usize::MAX)(v)?).ok_or(No))?))
    }
}

async fn save(ctx: Ctx, Save(id): Save) -> Result<Reply, Fail> {
    #[derive(Serialize)]
    struct Item {
        item: Option<research::SavedWork>,
    }
    let me = ctx.me()?.id.clone();
    let work = match paper(&ctx, &id).await? {
        Ok(work) => work,
        Err(reply) => return Ok(reply),
    };
    match keep(&ctx, &me, &work).await? {
        Saved::Full => full("research-library", PAPERS),
        Saved::Kept => Ok(private(Reply::json(&Item { item: saved(&ctx, &work.row.id).await? })?)),
    }
}

// ── a new highlight ──────────────────────────────────────────────────────

struct Mark {
    work: String,
    page: i32,
    start: i32,
    end_page: i32,
    end: i32,
    exact: String,
    prefix: String,
    suffix: String,
    section: Option<String>,
    origin: &'static str,
    tag: &'static str,
    note: String,
}

impl Input for Mark {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let page = |name| fields.must(name, integer(1..=100_000)).map(|n| n as i32);
        let offset = |name| fields.must(name, integer(0..=10_000_000)).map(|n| n as i32);
        let trimmed = |v: &js::Json, length: std::ops::RangeInclusive<usize>| {
            let text = js::trim(text(0..=usize::MAX)(v)?);
            length.contains(&js::points(text)).then(|| text.to_owned()).ok_or(No)
        };
        let mark = Mark {
            work: fields.must("work", |v| saved_id(text(0..=usize::MAX)(v)?).ok_or(No))?,
            page: page("page")?,
            start: offset("startOffset")?,
            end_page: page("endPage")?,
            end: offset("endOffset")?,
            exact: fields.must("exact", |v| trimmed(v, 3..=2000))?,
            prefix: fields.maybe("prefix", text(0..=64))?.unwrap_or_default().to_owned(),
            suffix: fields.maybe("suffix", text(0..=64))?.unwrap_or_default().to_owned(),
            section: fields.maybe("section", |v| trimmed(v, 1..=200))?,
            origin: fields.must("origin", one_of(&["member", "passage"]))?,
            tag: fields.maybe("tag", one_of(&HIGHLIGHT_TAGS))?.unwrap_or("none"),
            note: fields.maybe("note", |v| trimmed(v, 0..=4000))?.unwrap_or_default(),
        };
        if (mark.end_page, mark.end) < (mark.page, mark.start) {
            return Err(No.into());
        }
        Ok(mark)
    }
}

async fn mark(ctx: Ctx, mark: Mark) -> Result<Reply, Fail> {
    #[derive(Serialize)]
    struct Marked {
        item: research::Highlight,
        saved: bool,
    }
    let me = ctx.me()?.id.clone();
    let row = r#"select id from research_saved_work where "userId" = $1 and "workId" = $2"#;
    let mut kept = false;
    let found = ctx.db.one("researchSavedWork.id", row, &[&me, &mark.work]).await?;
    let paper_id: String = match found {
        Some(found) => found.try_get(0)?,
        None => {
            let work = match paper(&ctx, &mark.work).await? {
                Ok(work) => work,
                Err(reply) => return Ok(reply),
            };
            if let Saved::Full = keep(&ctx, &me, &work).await? {
                return full("research-library", PAPERS);
            }
            let Some(found) = ctx.db.one("researchSavedWork.id", row, &[&me, &work.row.id]).await? else {
                return Ok(not_found());
            };
            kept = true;
            found.try_get(0)?
        }
    };
    let on_paper = r#"select count(*) from research_highlight where "userId" = $1 and "savedWorkId" = $2"#;
    let overall = r#"select count(*) from research_highlight where "userId" = $1"#;
    let (by_paper, by_member): ([&dyn Arg; 2], [&dyn Arg; 1]) = ([&me, &paper_id], [&me]);
    let (on_paper, overall) = tokio::try_join!(
        ctx.db.one("researchHighlight.countPaper", on_paper, &by_paper),
        ctx.db.one("researchHighlight.count", overall, &by_member),
    )?;
    let count = |row: Option<tokio_postgres::Row>| row.map_or(Ok(0i64), |row| row.try_get(0));
    if count(on_paper)? >= PER_PAPER {
        return full("research-highlights-paper", PER_PAPER);
    }
    if count(overall)? >= PER_MEMBER {
        return full("research-highlights", PER_MEMBER);
    }
    let insert = r#"insert into research_highlight
        (id, "userId", "savedWorkId", page, "startOffset", "endPage", "endOffset", exact, prefix, suffix, section,
         origin, tag, note, "updatedAt")
        values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15)"#;
    let (id, now, tag) = (crate::id::cuid(), At::now(), mark.tag.to_owned());
    let origin = mark.origin.to_owned();
    let args: [&dyn Arg; 15] = [
        &id,
        &me,
        &paper_id,
        &mark.page,
        &mark.start,
        &mark.end_page,
        &mark.end,
        &mark.exact,
        &mark.prefix,
        &mark.suffix,
        &mark.section,
        &origin,
        &tag,
        &mark.note,
        &now,
    ];
    ctx.db.all("researchHighlight.create", insert, &args).await?;
    let sql = format!(r#"{HIGHLIGHT} where h.id = $1 and h."userId" = $2"#);
    match ctx.db.one("researchHighlight.one", &sql, &[&id, &me]).await? {
        Some(row) => Ok(private(Reply::json(&Marked { item: research::highlight(&row)?, saved: kept })?)),
        None => Err(Fail::broke("a highlight gone")),
    }
}
