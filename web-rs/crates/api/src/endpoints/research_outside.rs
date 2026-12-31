//! RMH Research's endpoints that ask OpenAlex (`lib/rmh-research/api`, `scholar/lists.server.ts`). Every list is kept
//! for weeks under Node's key; with the credit gate closed and no copy, a list is its free top ten. A new watch is
//! named from OpenAlex's free single records.

use std::time::Duration;

use http::{Method, StatusCode, header};
use serde::{Deserialize, Serialize};

use super::research::{WATCH, Watch, private, watch};
use crate::cache::Keep;
use crate::db::Arg;
use crate::endpoint::{Cached, Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At};
use crate::limit::{Limit, READ, WRITE};
use crate::reply::Reply;
use crate::research_crossref as crossref;
use crate::research_net::{Kind, SourceError, budget_until};
use crate::research_oa as oa;
use crate::valid::{No, object, text};

const DAY: u64 = 86_400_000;
const NOTICES: Limit = Limit::new("rr-lib-notices", 6.0, 60_000).by_member();

pub fn endpoints() -> Vec<Endpoint> {
    let get = |endpoint: Endpoint, cached| endpoint.for_whom(Who::Unasked).limit(READ).cached(cached);
    let lists = Cached::public(600).shared(1800).stale(3600);
    let hour = Cached::public(3600).stale(86_400);
    vec![
        get(endpoint(Method::GET, "/api/research/researcher", researcher), hour.shared(21_600)),
        get(endpoint(Method::GET, "/api/research/researcher/works", researcher_works), lists),
        get(endpoint(Method::GET, "/api/research/work/citations", citations), lists),
        get(endpoint(Method::GET, "/api/research/pulse", pulse), lists),
        get(endpoint(Method::GET, "/api/research/field", field), lists),
        get(endpoint(Method::GET, "/api/research/suggest", suggest), hour.shared(3600)),
        endpoint(Method::POST, "/api/research/watches", add_watch).limit(WRITE),
        get(endpoint(Method::GET, "/api/research/work/notices", work_notices), hour.shared(3600)),
        endpoint(Method::GET, "/api/research/library/notices", library_notices).limit(NOTICES),
    ]
}

/// `address` in `scholar/schemas.ts`.
fn address(raw: &str) -> Result<String, Invalid> {
    let raw = js::trim(raw);
    let plain = !raw.chars().any(|c| js::is_space(c) || matches!(c, '<' | '>' | '"'));
    (plain && (2..=200).contains(&js::points(raw))).then(|| raw.to_owned()).ok_or(Invalid::Query)
}

fn id_of(given: &Given<'_>) -> Result<String, Invalid> {
    address(given.query.last("id").ok_or(Invalid::Query)?)
}

fn page_of(given: &Given<'_>) -> Result<i64, Invalid> {
    Ok(given.query.integer("page", 1..=50)?.unwrap_or(1))
}

/// `sourceUnavailable`: 503 with the index's name and when to ask again, never kept.
pub(crate) fn unavailable(error: &SourceError) -> Fail {
    #[derive(Serialize)]
    struct Down {
        error: &'static str,
        source: &'static str,
        until: Option<At>,
    }
    let until = error.until.map(At);
    let retry = error.until.map_or(60, |until| ((until - At::now().0 + 999).div_euclid(1000)).max(5));
    match Reply::json(&Down { error: "source", source: error.source, until }) {
        Ok(reply) => reply
            .status(StatusCode::SERVICE_UNAVAILABLE)
            .header(header::RETRY_AFTER, &retry.to_string())
            .header(header::CACHE_CONTROL, "no-store")
            .into(),
        Err(fail) => fail,
    }
}

/// `catch (err) { if (err instanceof SourceError) return sourceUnavailable(err) }`.
fn or_unavailable(fail: Fail) -> Fail {
    SourceError::of(&fail).map_or(fail, |error| unavailable(&error))
}

// ── one researcher ────────────────────────────────────────────────────────

struct Id(String);

impl Input for Id {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        id_of(&given).map(Id)
    }
}

async fn researcher(ctx: Ctx, Id(id): Id) -> Result<Reply, Fail> {
    #[derive(Serialize)]
    struct Found {
        researcher: oa::Researcher,
    }
    match oa::get_researcher(&ctx.app, &id).await? {
        Some(researcher) => Reply::json(&Found { researcher }),
        None => Err(Reply::error(404, "Not found").into()),
    }
}

// ── the lists ─────────────────────────────────────────────────────────────

#[derive(Serialize)]
struct Listed {
    #[serde(flatten)]
    list: oa::WorkList,
    mode: &'static str,
    until: Option<At>,
}

/// `untilOf`: the gate's reopening.
pub(crate) async fn until_of(ctx: &Ctx, error: &SourceError) -> Option<At> {
    match error.until {
        Some(until) if error.kind == Kind::Budget => Some(At(until)),
        _ => budget_until(&ctx.app).await.map(At),
    }
}

/// A kept list (3 days fresh, 11 more stale), or the top form when OpenAlex cannot be asked and nothing is kept.
async fn kept_list(ctx: &Ctx, key: String, filter: String, sort: &'static str, page: i64) -> Result<Reply, Fail> {
    let (app, of) = (ctx.app.clone(), filter.clone());
    let load = move || async move { oa::work_list(&app, &of, sort, page).await };
    let found = ctx.app.cache.aging(&key, Keep::ms(3 * DAY), Duration::from_millis(11 * DAY), load).await;
    let answer = match found {
        Ok(list) => Listed { list: (*list).clone(), mode: "full", until: None },
        Err(fail) => {
            let Some(error) = SourceError::of(&fail) else { return Err(fail) };
            let until = until_of(ctx, &error).await;
            // The top form has one page: the ten most cited.
            let results = match page {
                1 => oa::top_by_filter(&ctx.app, &filter).await.map_err(or_unavailable)?,
                _ => Vec::new(),
            };
            let list = oa::WorkList { total: results.len() as f64, page, per_page: 20, results };
            Listed { list, mode: "top", until }
        }
    };
    Reply::json(&answer)
}

fn empty(page: i64) -> Result<Reply, Fail> {
    let list = oa::WorkList { total: 0.0, page, per_page: 20, results: Vec::new() };
    Reply::json(&Listed { list, mode: "full", until: None })
}

struct ByResearcher {
    id: String,
    page: i64,
    sort: &'static str,
}

impl Input for ByResearcher {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(ByResearcher {
            id: id_of(&given)?,
            page: page_of(&given)?,
            sort: given.query.one_of("sort", &["cited", "newest"])?.unwrap_or("cited"),
        })
    }
}

async fn researcher_works(ctx: Ctx, query: ByResearcher) -> Result<Reply, Fail> {
    let ByResearcher { id: address, page, sort } = query;
    let id = if oa::is_author_id(&address) {
        address.to_ascii_uppercase()
    } else {
        match oa::get_researcher(&ctx.app, &address).await.map_err(or_unavailable)? {
            Some(found) => found.id,
            None => return empty(page),
        }
    };
    let Some(id) = oa::short_id(&id) else { return empty(page) };
    let order = if sort == "cited" { "cited_by_count:desc" } else { "publication_date:desc" };
    let key = format!("rr:list:v1:author:{id}:{sort}:{page}");
    kept_list(&ctx, key, format!("author.id:{id}"), order, page).await
}

struct Citations {
    id: String,
    dir: &'static str,
    page: i64,
}

impl Input for Citations {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Citations {
            id: id_of(&given)?,
            dir: given.query.one_of("dir", &["cited-by", "references"])?.ok_or(Invalid::Query)?,
            page: page_of(&given)?,
        })
    }
}

async fn citations(ctx: Ctx, query: Citations) -> Result<Reply, Fail> {
    let Citations { id, dir, page } = query;
    let Some(id) = openalex_id(&ctx, &id).await.map_err(or_unavailable)? else { return empty(page) };
    let filter = if dir == "cited-by" { format!("cites:{id}") } else { format!("cited_by:{id}") };
    let key = format!("rr:list:v1:cites:{dir}:{id}:{page}");
    kept_list(&ctx, key, filter, "cited_by_count:desc", page).await
}

/// `openAlexWorkId`: the address itself for `W…`, else the record's, else none.
pub(crate) async fn openalex_id(ctx: &Ctx, address: &str) -> Result<Option<String>, Fail> {
    let a = js::trim(address);
    let number = a.strip_prefix(['W', 'w']);
    if number.is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())) {
        return Ok(Some(a.to_ascii_uppercase()));
    }
    let work = crate::research_work::full_work(&ctx.app, a).await?;
    Ok(work.and_then(|work| work.row.ids.openalex).filter(|id| !id.is_empty()))
}

// ── the feeds ─────────────────────────────────────────────────────────────

/// `windowStart`: the first day of the month `months` before now.
fn window_start(now: At, months: i64) -> Result<String, Fail> {
    let written = js::stringify(&now)?;
    let text = String::from_utf8_lossy(&written);
    let part = |from: usize, to: usize| text.get(from..to).and_then(|part| part.parse::<i64>().ok());
    let (Some(year), Some(month)) = (part(1, 5), part(6, 8)) else { return Err(Fail::broke("a date")) };
    let months = year * 12 + (month - 1) - months;
    Ok(format!("{:04}-{:02}-01", months.div_euclid(12), months.rem_euclid(12) + 1))
}

#[derive(Serialize)]
struct PulseSaid {
    #[serde(flatten)]
    pulse: oa::Pulse,
    mode: &'static str,
    until: Option<At>,
}

async fn pulse(ctx: Ctx, _: ()) -> Result<Reply, Fail> {
    let since = window_start(At::now(), 3)?;
    let (app, from) = (ctx.app.clone(), since.clone());
    let load = move || async move { oa::pulse(&app, &from).await };
    let found = ctx.app.cache.aging("rr:pulse:v2", Keep::ms(3 * DAY), Duration::from_millis(27 * DAY), load).await;
    let answer = match found {
        Ok(pulse) => PulseSaid { pulse: (*pulse).clone(), mode: "full", until: None },
        Err(fail) => {
            let Some(error) = SourceError::of(&fail) else { return Err(fail) };
            let empty = oa::Pulse { since, total: 0.0, results: Vec::new(), fields: Vec::new() };
            PulseSaid { pulse: empty, mode: "top", until: until_of(&ctx, &error).await }
        }
    };
    Reply::json(&answer)
}

struct Slug(String);

impl Input for Slug {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        given.query.trimmed("slug", 2..=60)?.map(|slug| Slug(slug.to_owned())).ok_or(Invalid::Query)
    }
}

#[derive(Serialize)]
struct FieldHead {
    id: u8,
    name: &'static str,
    slug: &'static str,
    domain: u8,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FeedSaid {
    field: FieldHead,
    since: String,
    total: f64,
    results: Vec<oa::WorkSummary>,
    top_topics: Vec<oa::TopTopic>,
    mode: &'static str,
    until: Option<At>,
}

async fn field(ctx: Ctx, Slug(slug): Slug) -> Result<Reply, Fail> {
    let Some(field) = oa::field_by_slug(&slug) else { return Err(Reply::error(404, "Not found").into()) };
    let head = FieldHead { id: field.id, name: field.name, slug: field.slug, domain: field.domain };
    let since = window_start(At::now(), 12)?;
    let (app, from, id) = (ctx.app.clone(), since.clone(), field.id);
    let load = move || async move { oa::field_feed(&app, id, &from).await };
    let key = format!("rr:field:v2:{id}");
    let found = ctx.app.cache.aging(&key, Keep::ms(7 * DAY), Duration::from_millis(23 * DAY), load).await;
    let answer = match found {
        Ok(feed) => {
            let oa::FieldFeed { since, total, results, top_topics, .. } = (*feed).clone();
            FeedSaid { field: head, since, total, results, top_topics, mode: "full", until: None }
        }
        Err(fail) => {
            let Some(error) = SourceError::of(&fail) else { return Err(fail) };
            let filter = oa::field_feed_filter(id, &since);
            let results = oa::top_by_filter(&ctx.app, &filter).await.map_err(or_unavailable)?;
            let until = until_of(&ctx, &error).await;
            let total = results.len() as f64;
            FeedSaid { field: head, since, total, results, top_topics: Vec::new(), mode: "top", until }
        }
    };
    Reply::json(&answer)
}

// ── type-ahead ────────────────────────────────────────────────────────────

struct Term(String);

impl Input for Term {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        given.query.trimmed("q", 1..=80)?.map(|q| Term(q.to_owned())).ok_or(Invalid::Query)
    }
}

#[derive(Clone, Serialize, Deserialize)]
struct Suggestion {
    kind: String,
    id: String,
    label: String,
    hint: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct Suggested {
    list: Vec<Suggestion>,
    complete: bool,
}

#[derive(Serialize)]
struct Suggestions<'a> {
    suggestions: &'a [Suggestion],
}

async fn suggest(ctx: Ctx, Term(q): Term) -> Result<Reply, Fail> {
    let term = js::head(&q, 80).to_owned();
    if js::len(&term) < 2 {
        return Reply::json(&Suggestions { suggestions: &[] });
    }
    let key = format!("rr:oa:suggest:v2:{}", term.to_lowercase());
    let load = async || {
        let wait = 300;
        let (works, people) = tokio::join!(oa::titles(&ctx.app, &term, "", wait), oa::authors(&ctx.app, &term, wait));
        let complete = works.is_ok() && people.is_ok();
        let say = |kind: &str, id, label, hint| Suggestion { kind: kind.to_owned(), id, label, hint };
        let people = oa::rerank(&term, people.unwrap_or_default());
        let people = people.into_iter().take(3).map(|a| say("author", a.id, a.name, a.hint));
        let works = works.unwrap_or_default().into_iter().take(5).map(|w| say("work", w.id, w.title, w.hint));
        let list: Vec<Suggestion> = people.chain(works).collect();
        if complete {
            return Ok(Suggested { list, complete });
        }
        // An answer cut short by a busy source is not kept: it leaves the cache as a failure that holds the answer.
        Err(Fail::Refused(Box::new(Reply::json(&Suggestions { suggestions: &list })?)))
    };
    match ctx.app.cache.get(&key, Keep::ms(3_600_000), load).await {
        Ok(found) => Reply::json(&Suggestions { suggestions: &found.list }),
        Err(Fail::Refused(reply)) => Ok(*reply),
        Err(fail) => Err(fail),
    }
}

// ── a new watch ───────────────────────────────────────────────────────────

const WATCH_LIMIT: i64 = 10;

/// One to three topic ids (`T…`) or keyword slugs, in the watch's own order: each once, by their letters.
struct Picks(Vec<String>);

fn is_topic(part: &str) -> bool {
    part.strip_prefix('T').is_some_and(|d| (1..=6).contains(&d.len()) && d.bytes().all(|b| b.is_ascii_digit()))
}

fn picks(raw: &str) -> Option<Vec<String>> {
    let raw = js::trim(raw);
    let keyword = |part: &str| {
        (2..=80).contains(&part.len())
            && part.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    };
    let mut parts: Vec<&str> = raw.split(',').collect();
    let whole = js::points(raw) <= 260 && parts.len() <= 3 && parts.iter().all(|p| is_topic(p) || keyword(p));
    parts.sort_unstable();
    parts.dedup();
    whole.then(|| parts.into_iter().map(str::to_owned).collect())
}

impl Input for Picks {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        Ok(Picks(fields.must("pick", |v| picks(text(0..=usize::MAX)(v)?).ok_or(No))?))
    }
}

#[derive(Serialize)]
struct Added {
    watch: Watch,
}

#[derive(Serialize)]
struct Full {
    error: &'static str,
    code: &'static str,
    scope: &'static str,
    limit: i64,
}

#[derive(Serialize)]
struct WatchName<'a> {
    kind: &'static str,
    id: &'a str,
    name: &'a str,
}

async fn add_watch(ctx: Ctx, Picks(picks): Picks) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let key = picks.join(",");
    let kept = format!(r#"{WATCH} where "userId" = $1 and picks = $2"#);
    let added = |row: &tokio_postgres::Row| Ok(private(Reply::json(&Added { watch: watch(row)? })?));
    let args: [&dyn Arg; 2] = [&me, &key];
    if let Some(row) = ctx.db.one("researchWatch.byPicks", &kept, &args).await? {
        if row.try_get::<_, bool>(3)? {
            return added(&row);
        }
        let on = r#"update research_watch set email = true where "userId" = $1 and picks = $2 returning id"#;
        ctx.db.all("researchWatch.on", on, &args).await?;
        let row =
            ctx.db.one("researchWatch.byPicks", &kept, &args).await?.ok_or_else(|| Fail::broke("a watch gone"))?;
        return added(&row);
    }
    let count = r#"select count(*) from research_watch where "userId" = $1"#;
    let count: i64 = match ctx.db.one("researchWatch.count", count, &[&me]).await? {
        Some(row) => row.try_get(0)?,
        None => 0,
    };
    if count >= WATCH_LIMIT {
        let full = Full {
            error: "You're out of storage",
            code: "QUOTA_EXCEEDED",
            scope: "research-watches",
            limit: WATCH_LIMIT,
        };
        return Ok(private(Reply::json(&full)?.status(StatusCode::PAYLOAD_TOO_LARGE)));
    }
    let ask = async |at: usize| match picks.get(at) {
        Some(id) => oa::pick_info(&ctx.app, is_topic(id), id).await.map(Some),
        None => Ok(None),
    };
    let (first, second, third) = tokio::try_join!(ask(0), ask(1), ask(2)).map_err(or_unavailable)?;
    let mut names = Vec::new();
    for (id, info) in picks.iter().zip([&first, &second, &third]) {
        let Some(Some(info)) = info else {
            return Ok(private(Reply::code(404, "NOT_FOUND", "That doesn't exist (or was removed)")));
        };
        let kind = if is_topic(id) { "topic" } else { "keyword" };
        names.push(WatchName { kind, id, name: js::head(&info.name, 200) });
    }
    // Another request for the same set, racing this one, lands on the unique index and gets that row.
    let names = js::Json::parse(&js::stringify(&names)?).ok_or_else(|| Fail::broke("a watch's names"))?;
    let insert = r#"insert into research_watch (id, "userId", picks, names) values ($1, $2, $3, $4)
        on conflict ("userId", picks) do update set email = true returning id"#;
    ctx.db.all("researchWatch.add", insert, &[&crate::id::cuid(), &me, &key, &names]).await?;
    let row = ctx.db.one("researchWatch.byPicks", &kept, &args).await?.ok_or_else(|| Fail::broke("a watch gone"))?;
    added(&row)
}

// ── Crossref's notices ────────────────────────────────────────────────────

struct Doi(String);

impl Input for Doi {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let doi = given.query.trimmed("doi", 6..=300)?.filter(|doi| crossref::doi_path(doi).is_some());
        doi.map(|doi| Doi(doi.to_owned())).ok_or(Invalid::Query)
    }
}

fn notices_key(doi: &str) -> String {
    format!("rr:cr:notice:v1:{doi}")
}

async fn work_notices(ctx: Ctx, Doi(doi): Doi) -> Result<Reply, Fail> {
    let doi = crossref::norm_doi(&doi).ok_or_else(|| Fail::broke("a DOI"))?;
    let load = async || Ok(crossref::notices(&ctx.app, &doi).await?);
    let found = ctx.app.cache.get(&notices_key(&doi), Keep::ms(DAY), load).await.map_err(or_unavailable)?;
    Reply::json(&*found)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SavedNotice<'a> {
    work_id: &'a str,
    title: &'a str,
    doi: &'a str,
    group: Option<&'static str>,
    notices: &'a [crossref::Notice],
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SavedNotices<'a> {
    items: Vec<SavedNotice<'a>>,
    with_doi: i64,
    asked: usize,
    resolved: usize,
    capped: bool,
    status: &'static str,
    read_at: &'a str,
}

/// `noticesForMany`: the 200 saved papers with a DOI touched last.
async fn library_notices(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let read_at = At::now().to_string();
    let list = r#"select "workId", doi, title from research_saved_work where "userId" = $1 and doi is not null
        order by "updatedAt" desc, id limit 200"#;
    let count = r#"select count(*) from research_saved_work where "userId" = $1 and doi is not null"#;
    let args: [&dyn Arg; 1] = [&me];
    let (rows, count) = tokio::try_join!(
        ctx.db.all("researchSavedWork.withDoi", list, &args),
        ctx.db.one("researchSavedWork.countDoi", count, &args),
    )?;
    let with_doi: i64 = match count {
        Some(row) => row.try_get(0)?,
        None => 0,
    };
    let mut papers: Vec<(String, String, String)> = Vec::new();
    for row in &rows {
        if let Some(doi) = crossref::norm_doi(row.try_get(1)?) {
            papers.push((row.try_get(0)?, row.try_get(2)?, doi));
        }
    }
    let mut seen = std::collections::HashSet::new();
    let dois: Vec<&str> = papers.iter().map(|p| p.2.as_str()).filter(|doi| seen.insert(*doi)).collect();
    let keys: Vec<String> = dois.iter().map(|doi| notices_key(doi)).collect();
    let (app, at) = (ctx.app.clone(), read_at.clone());
    let load = async move |missing: Vec<String>| {
        let asked: Vec<String> =
            missing.iter().filter_map(|k| k.strip_prefix(&notices_key(""))).map(str::to_owned).collect();
        let read = crossref::read_notices(&app, &asked, &at).await;
        Ok(read.into_iter().map(|(doi, notices)| (notices_key(&doi), notices)).collect())
    };
    let found = ctx.app.cache.many_known::<crossref::Notices, _>(&keys, Keep::ms(DAY), load).await?;
    let items = papers.iter().filter_map(|(work_id, title, doi)| {
        let notices = &found.get(&notices_key(doi))?.notices;
        let group = crossref::banner(notices);
        (!notices.is_empty()).then_some(SavedNotice { work_id, title, doi, group, notices })
    });
    let resolved = keys.iter().filter(|key| found.contains_key(*key)).count();
    let status = match resolved {
        n if n == dois.len() => "ok",
        0 => "down",
        _ => "partial",
    };
    let body = SavedNotices {
        items: items.collect(),
        with_doi,
        asked: dois.len(),
        resolved,
        capped: with_doi > rows.len() as i64,
        status,
        read_at: &read_at,
    };
    Ok(private(Reply::json(&body)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_are_put_in_order() {
        assert_eq!(picks(" medieval-trade,T12,T12 "), Some(vec!["T12".into(), "medieval-trade".into()]));
        for wrong in ["", "a", "T1234567", "ab,cd,ef,gh", "ab, cd"] {
            assert_eq!(picks(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn a_window_starts_on_a_first_day() {
        // 2027-01-15
        assert_eq!(window_start(At(1_800_000_000_000), 3).unwrap(), "2026-10-01");
        assert_eq!(window_start(At(1_800_000_000_000), 12).unwrap(), "2026-01-01");
    }

    #[test]
    fn an_address_has_no_space_or_bracket() {
        assert!(address(" W12 ").is_ok_and(|a| a == "W12"));
        for wrong in ["W", "a b", "<x>", "\"q\""] {
            assert!(address(wrong).is_err(), "{wrong}");
        }
    }
}
