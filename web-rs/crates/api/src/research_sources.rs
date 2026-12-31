//! The other indexes of RMH Research and the one door to them: `net/http.server.ts`, `net/pace.server.ts`, the shape
//! every index answers in (`search/candidate.ts`), and the clients of DataCite, arXiv, PubMed and OpenCitations.
//! Every host is fixed here. Both servers ask at once, so turns are taken in Redis under Node's keys, by Node's
//! scripts, and what is kept is kept under Node's keys in Node's shape. Health and errors are `research_net`'s.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::App;
use crate::cache::Keep;
use crate::fail::Fail;
use crate::js;
use crate::research_net::{
    Kind, PACE_SLOT, SourceError, address, fetch_within, record_failure, record_ok, resting_until,
};
use crate::research_oa::{WorkSummary, clean_title, norm_doi};

const HOUR: u64 = 3_600_000;

fn now() -> i64 {
    js::At::now().0
}

// ── the pace ──────────────────────────────────────────────────────────────

/// One `PaceRule`: the gap between requests and, where `limit` is not 0, how many may be out at once. `site_wide` is
/// a source whose terms set a rate for the whole site: it is refused, not paced alone, when Redis is there and fails.
pub(crate) struct Pool {
    pub name: &'static str,
    pub source: &'static str,
    pub gap: i64,
    pub limit: i64,
    pub lease_hold: i64,
    pub timeout: u64,
    pub site_wide: bool,
}

/// `LEASE_ACQUIRE_LUA`.
const LEASE: &str = "
local t = redis.call('TIME')
local now = tonumber(t[1]) * 1000 + math.floor(tonumber(t[2]) / 1000)
redis.call('ZREMRANGEBYSCORE', KEYS[1], '-inf', now)
if redis.call('ZCARD', KEYS[1]) >= tonumber(ARGV[2]) then return 0 end
local ttl = tonumber(ARGV[3])
redis.call('ZADD', KEYS[1], now + ttl, ARGV[1])
redis.call('PEXPIRE', KEYS[1], ttl + 1000)
return 1
";

/// The pace of a process without Redis: when its next request may go, and how many of each pool are out.
#[derive(Default)]
struct Local {
    next: HashMap<&'static str, i64>,
    held: HashMap<&'static str, i64>,
}

static LOCAL: LazyLock<Mutex<Local>> = LazyLock::new(Default::default);

fn local() -> MutexGuard<'static, Local> {
    LOCAL.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A held turn. A lease in Redis that is never given back ends by itself.
struct Turn<'a> {
    app: &'a App,
    pool: &'static Pool,
    held: Held,
}

enum Held {
    Lease(String),
    Here,
    No,
}

impl Turn<'_> {
    async fn release(&mut self) {
        match std::mem::replace(&mut self.held, Held::No) {
            Held::Lease(token) => {
                if let Some(redis) = &self.app.redis {
                    let key = format!("rr:lease:{}", self.pool.name);
                    let _: Option<i64> = redis.state_ask(redis::cmd("ZREM").arg(key).arg(token)).await;
                }
            }
            Held::Here => give_back(self.pool.name),
            Held::No => {}
        }
    }
}

fn give_back(name: &'static str) {
    if let Some(held) = local().held.get_mut(name) {
        *held = (*held - 1).max(0);
    }
}

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        // For a request that was dropped while it held a turn here.
        if matches!(self.held, Held::Here) {
            give_back(self.pool.name);
        }
    }
}

fn busy(pool: &Pool) -> SourceError {
    SourceError::new(Kind::Busy, 0, Some(now() + pool.gap)).of_source(pool.source)
}

/// `takeSlot`: the lease, then the slot.
async fn take_turn<'a>(app: &'a App, pool: &'static Pool, max_wait: u64) -> Result<Turn<'a>, SourceError> {
    let deadline = Instant::now() + Duration::from_millis(max_wait);
    let left = || deadline.saturating_duration_since(Instant::now()).as_millis() as i64;
    let hold = pool.lease_hold.max(left() + pool.timeout as i64 + 2_000);
    let token = crate::id::cuid();
    let mut turn = Turn { app, pool, held: Held::No };
    if pool.limit > 0 {
        loop {
            let shared = match &app.redis {
                Some(redis) => {
                    let mut command = redis::cmd("EVAL");
                    command.arg(LEASE).arg(1).arg(format!("rr:lease:{}", pool.name));
                    command.arg(&token).arg(pool.limit).arg(hold);
                    redis.state_ask::<i64>(&command).await
                }
                None => None,
            };
            match shared {
                Some(1) => {
                    turn.held = Held::Lease(token);
                    break;
                }
                Some(_) => {}
                None if app.redis.is_some() && pool.site_wide => return Err(busy(pool)),
                None => {
                    let mut all = local();
                    let held = all.held.entry(pool.name).or_default();
                    if *held < pool.limit {
                        *held += 1;
                        turn.held = Held::Here;
                        break;
                    }
                }
            }
            if left() <= 0 {
                return Err(busy(pool));
            }
            tokio::time::sleep(Duration::from_millis(left().min(150) as u64)).await;
        }
    }
    let max_wait = left().max(0);
    let shared = match &app.redis {
        Some(redis) => {
            let mut command = redis::cmd("EVAL");
            command.arg(PACE_SLOT).arg(1).arg(format!("rr:pace:{}", pool.name)).arg(pool.gap).arg(max_wait);
            redis.state_ask::<i64>(&command).await
        }
        None => None,
    };
    let wait = match shared {
        Some(wait) => wait,
        None if app.redis.is_some() && pool.site_wide => -1,
        None => {
            let mut all = local();
            let at = now();
            let slot = at.max(all.next.get(pool.name).copied().unwrap_or(0));
            if slot - at > max_wait {
                -1
            } else {
                all.next.insert(pool.name, slot + pool.gap);
                slot - at
            }
        }
    };
    if wait < 0 {
        turn.release().await;
        return Err(busy(pool));
    }
    tokio::time::sleep(Duration::from_millis(wait as u64)).await;
    Ok(turn)
}

// ── the door ──────────────────────────────────────────────────────────────

/// How a source is asked: a GET that accepts this, or a form posted for JSON.
#[derive(Clone, Copy)]
pub(crate) enum Ask<'a> {
    Get(&'static str),
    Form(&'a str),
}

pub(crate) const JSON: Ask<'static> = Ask::Get("application/json");
const XML: Ask<'static> = Ask::Get("application/atom+xml, application/xml;q=0.9, text/xml;q=0.8");

/// `sourceFetch`: the body of a 2xx, None for a 404.
pub(crate) async fn source_fetch(
    app: &App,
    url: &url::Url,
    pool: &'static Pool,
    max_wait: u64,
    retries: u32,
    ask: Ask<'_>,
) -> Result<Option<(u16, String)>, SourceError> {
    let (accept, form) = match ask {
        Ask::Get(accept) => (accept, None),
        Ask::Form(form) => ("application/json", Some(form)),
    };
    let source = pool.source;
    let error = |kind, status, until| SourceError::new(kind, status, until).of_source(source);
    if let Some(until) = resting_until(app, source).await {
        return Err(error(Kind::Cooling, 0, Some(until)));
    }
    let mut attempt = 0;
    loop {
        let mut turn = take_turn(app, pool, max_wait).await?;
        let answer = fetch_within(url, Duration::from_millis(pool.timeout), accept, form).await;
        turn.release().await;
        let again = attempt < retries;
        let backoff = Duration::from_millis(400 << attempt);
        attempt += 1;
        let answer = match answer {
            Ok(answer) => answer,
            Err(failed) => {
                record_failure(app, source, failed, None).await;
                if failed == Kind::Down && again {
                    tokio::time::sleep(backoff).await;
                    continue;
                }
                return Err(error(failed, 0, None));
            }
        };
        match answer.status {
            status @ 200..300 => {
                record_ok(app, source).await;
                return Ok(Some((status, answer.body)));
            }
            404 => return Ok(None),
            429 => {
                let after = answer.headers.get(http::header::RETRY_AFTER).and_then(|v| v.to_str().ok());
                let after = after.map(js::number).filter(|a| a.is_finite() && *a >= 0.0).map(|a| (a * 1000.0) as i64);
                if again && let Some(after) = after.filter(|after| *after <= 2_000) {
                    tokio::time::sleep(Duration::from_millis(after.max(250) as u64)).await;
                    continue;
                }
                record_failure(app, source, Kind::RateLimit, after).await;
                let rest = after.unwrap_or(if source == "arxiv" { 60_000 } else { 5_000 });
                return Err(error(Kind::RateLimit, 429, Some(now() + rest)));
            }
            status @ 500.. => {
                record_failure(app, source, Kind::Down, None).await;
                if again {
                    tokio::time::sleep(backoff).await;
                    continue;
                }
                return Err(error(Kind::Down, status, None));
            }
            status => return Err(error(Kind::BadRequest, status, None)),
        }
    }
}

/// `sourceJson`: a body that is not JSON is the source being down.
pub(crate) async fn source_json<T: DeserializeOwned>(
    app: &App,
    url: &url::Url,
    pool: &'static Pool,
    max_wait: u64,
    retries: u32,
) -> Result<Option<T>, SourceError> {
    let Some((status, body)) = source_fetch(app, url, pool, max_wait, retries, JSON).await? else {
        return Ok(None);
    };
    let down = || SourceError::new(Kind::Down, status, None).of_source(pool.source);
    serde_json::from_str(&body).map(Some).map_err(|_| down())
}

// ── what is kept, or known not to be there ────────────────────────────────

/// Node's mark of an absence.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Absent {
    #[serde(rename = "__rmhCacheNegative__")]
    pub yes: bool,
}

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum Kept<T> {
    Absent(Absent),
    Is(T),
}

/// `cachedNullable` with a time of its own for an absence.
async fn nullable<T>(
    app: &App,
    key: &str,
    ttl: u64,
    absent: u64,
    load: impl Future<Output = Result<Option<T>, SourceError>>,
) -> Result<Option<T>, Fail>
where
    T: Clone + Serialize + DeserializeOwned + Send + Sync + 'static,
{
    let time =
        |kept: &Kept<T>| Duration::from_millis(if matches!(kept, Kept::Absent(_)) { absent.min(ttl) } else { ttl });
    let load = async || Ok(load.await?.map_or(Kept::Absent(Absent { yes: true }), Kept::Is));
    let found: Arc<Kept<T>> = app.cache.through(key, Keep::ms(ttl), time, load).await?;
    Ok(match &*found {
        Kept::Is(value) => Some(value.clone()),
        Kept::Absent(_) => None,
    })
}

// ── one index's answer for one paper ──────────────────────────────────────

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Author {
    pub name: String,
    pub family: Option<String>,
    pub orcid: Option<String>,
}

/// `Candidate`, all of it: arXiv's is kept, and Node reads it.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Candidate {
    pub source: String,
    pub rank: i64,
    pub keys: Vec<String>,
    pub links: Vec<String>,
    pub title: String,
    pub subtitle: Option<String>,
    #[serde(rename = "abstract")]
    pub abstract_text: Option<String>,
    pub authors: Vec<Author>,
    pub more_authors: bool,
    pub venue: Option<String>,
    pub year: Option<i64>,
    pub date: Option<String>,
    #[serde(rename = "type")]
    pub kind_name: Option<String>,
    pub kind: String,
    pub paratext: bool,
    pub cited_by: Option<f64>,
    pub is_open_access: bool,
    pub landing_url: Option<String>,
    pub arxiv_category: Option<String>,
    pub retracted: bool,
    pub publisher: Option<String>,
}

impl Candidate {
    /// `keyValue`.
    pub fn key(&self, prefix: &str) -> Option<&str> {
        self.keys.iter().find_map(|key| key.strip_prefix(prefix)?.strip_prefix(':'))
    }

    /// `workIdOf`.
    pub fn work_id(&self) -> Option<&str> {
        let is =
            |k: &&String| k.strip_prefix('W').is_some_and(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()));
        self.keys.iter().find(is).map(String::as_str)
    }

    /// `rowAddress`: what a row from this candidate links to, '' when nothing safe.
    pub fn row_address(&self) -> String {
        let safe = |a: String| {
            let plain = !a.chars().any(|c| js::is_space(c) || matches!(c, '<' | '>' | '"'));
            if (2..=200).contains(&js::len(&a)) && plain { a } else { String::new() }
        };
        if let Some(w) = self.work_id() {
            return w.to_owned();
        }
        let arxiv = self.key("arxiv").filter(|a| !a.contains('/'));
        let (pmid, doi) = (self.key("pmid"), self.key("doi"));
        if self.source == "arxiv" {
            return arxiv.map(|a| safe(format!("arxiv:{a}"))).unwrap_or_default();
        }
        if matches!(self.source.as_str(), "pubmed" | "europepmc")
            && let Some(pmid) = pmid
        {
            return safe(format!("pmid:{pmid}"));
        }
        let address = doi
            .map(|d| format!("doi:{d}"))
            .or_else(|| pmid.map(|p| format!("pmid:{p}")))
            .or_else(|| arxiv.map(|a| format!("arxiv:{a}")));
        address.map(safe).unwrap_or_default()
    }

    /// `candidateToRow`.
    pub fn to_row(&self) -> WorkSummary {
        WorkSummary::from_candidate(self)
    }
}

/// `arxivAbsUrl`.
pub(crate) fn arxiv_abs_url(id: &str) -> String {
    format!("https://arxiv.org/abs/{id}")
}

/// `kindOf`: the site's kind for an index's type word, and whether it marks a notice rather than a paper.
pub(crate) fn kind_of(raw: &str) -> (&'static str, bool) {
    match js::trim(raw).to_lowercase().as_str() {
        "journal-article" | "proceedings-article" | "article" | "review" | "letter" => ("article", false),
        "posted-content" | "preprint" => ("preprint", false),
        "book" | "book-chapter" | "monograph" | "edited-book" | "reference-entry" | "reference-book" => ("book", false),
        "dataset" => ("dataset", false),
        "software" => ("software", false),
        "erratum"
        | "correction"
        | "editorial"
        | "peer-review"
        | "component"
        | "grant"
        | "retraction"
        | "supplementary-materials"
        | "paratext" => ("other", true),
        _ => ("other", false),
    }
}

/// `paratextTitle`.
pub(crate) fn paratext_title(title: &str) -> bool {
    let title = js::trim(title).to_lowercase();
    ["correction to", "corrigendum", "erratum", "errata", "retraction", "retracted:", "expression of concern"]
        .iter()
        .any(|start| title.starts_with(start))
}

/// `yearIn`: the first four digits in a row, when they are a year that has come.
pub(crate) fn year_in(text: &str, max: i64) -> Option<i64> {
    let at = text.as_bytes().windows(4).position(|w| w.iter().all(u8::is_ascii_digit))?;
    let year: i64 = text.get(at..at + 4)?.parse().ok()?;
    (1000..=max).contains(&year).then_some(year)
}

/// `familyOf`: from "Given Family", "Family, Given" or PubMed's "Family GI".
pub(crate) fn family_of(name: &str) -> Option<String> {
    let name = js::trim(name);
    if name.is_empty() {
        return None;
    }
    if let Some((family, _)) = name.split_once(',') {
        return Some(js::trim(family)).filter(|f| !f.is_empty()).map(str::to_owned);
    }
    let parts: Vec<&str> = name.split(js::is_space).filter(|p| !p.is_empty()).collect();
    let initials = |p: &&str| (1..=3).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_uppercase());
    if parts.len() > 1 && parts.last().is_some_and(initials) {
        return Some(parts[..parts.len() - 1].join(" "));
    }
    parts.last().map(|p| (*p).to_owned())
}

/// An ORCID inside a text.
pub(crate) fn orcid_in(raw: &str) -> Option<String> {
    raw.as_bytes().windows(19).find_map(|w| {
        let right = w.iter().enumerate().all(|(i, b)| match i {
            4 | 9 | 14 => *b == b'-',
            18 => b.is_ascii_digit() || b.eq_ignore_ascii_case(&b'x'),
            _ => b.is_ascii_digit(),
        });
        right.then(|| String::from_utf8_lossy(w).to_ascii_uppercase())
    })
}

/// `stripEmails`: a word with an `@` and a dot after it, and the space before it.
pub(crate) fn strip_emails(text: &str) -> String {
    let email = |word: &str| {
        word.find('@').is_some_and(|at| {
            at > 0 && word.get(at + 2..).is_some_and(|r| r.find('.').is_some_and(|d| d + 1 < r.len()))
        })
    };
    let kept: Vec<&str> = text.split(js::is_space).filter(|word| !email(word)).collect();
    js::trim(&kept.join(" ")).to_owned()
}

/// `isOpenLicence`.
pub(crate) fn is_open_licence(url: Option<&str>) -> bool {
    let url = url.unwrap_or_default().to_ascii_lowercase();
    url.contains("creativecommons.org/licenses/") || url.contains("creativecommons.org/publicdomain/")
}

/// `replace(/<[^>]+>/g, '')`.
fn no_tags(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('<') {
        out.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        match after.find('>').filter(|end| *end > 0) {
            Some(end) => rest = &after[end + 1..],
            None => {
                out.push('<');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

fn one_spaced(text: &str) -> String {
    text.split(js::is_space).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
}

fn this_year() -> i64 {
    let day = js::At::now().to_string();
    day.get(..4).and_then(|y| y.parse().ok()).unwrap_or(9999)
}

// ── DataCite ──────────────────────────────────────────────────────────────

const DATACITE: Pool = Pool {
    name: "datacite",
    source: "datacite",
    gap: 650,
    limit: 2,
    lease_hold: 10_000,
    timeout: 8_000,
    site_wide: false,
};

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct DcTitle {
    title: Option<String>,
    title_type: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct DcNameId {
    name_identifier_scheme: Option<String>,
    name_identifier: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct DcCreator {
    name: Option<String>,
    given_name: Option<String>,
    family_name: Option<String>,
    name_identifiers: Option<Vec<DcNameId>>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct DcTypes {
    resource_type_general: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct DcRights {
    rights_uri: Option<String>,
    rights_identifier: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct DcRelated {
    relation_type: Option<String>,
    related_identifier: Option<String>,
    related_identifier_type: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct DcDescription {
    description: Option<String>,
    description_type: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct DcAttributes {
    doi: Option<String>,
    titles: Option<Vec<DcTitle>>,
    creators: Option<Vec<DcCreator>>,
    publication_year: Option<serde_json::Value>,
    publisher: Option<serde_json::Value>,
    types: Option<DcTypes>,
    rights_list: Option<Vec<DcRights>>,
    citation_count: Option<serde_json::Value>,
    related_identifiers: Option<Vec<DcRelated>>,
    descriptions: Option<Vec<DcDescription>>,
}

/// `dataciteCandidate`, for a single record, with its description.
fn datacite_candidate(a: &DcAttributes, max_year: i64) -> Option<Candidate> {
    let doi = norm_doi(a.doi.as_deref()?)?;
    let titles = a.titles.as_deref().unwrap_or_default();
    let typed = |t: &&DcTitle| t.title_type.as_deref().is_some_and(|t| !t.is_empty());
    let main = titles.iter().find(|t| !typed(t)).or_else(|| titles.first());
    let title = clean_title(main.and_then(|t| t.title.as_deref()).unwrap_or_default());
    if title.is_empty() {
        return None;
    }
    let subtitle = titles.iter().find(|t| t.title_type.as_deref() == Some("Subtitle")).and_then(|t| t.title.as_deref());
    let general = a.types.as_ref().and_then(|t| t.resource_type_general.clone()).unwrap_or_default().to_lowercase();
    let kind = match general.as_str() {
        "software" => "software",
        "dataset" => "dataset",
        g if g.contains("text") || g == "journalarticle" => "article",
        "preprint" => "preprint",
        _ => "other",
    };
    let authors: Vec<Author> = a
        .creators
        .iter()
        .flatten()
        .map(|c| {
            let both =
                c.given_name.as_deref().zip(c.family_name.as_deref()).filter(|(g, f)| !g.is_empty() && !f.is_empty());
            let name = both.map_or_else(|| c.name.clone().unwrap_or_default(), |(g, f)| format!("{g} {f}"));
            let orcid =
                c.name_identifiers.iter().flatten().find(|n| n.name_identifier_scheme.as_deref() == Some("ORCID"));
            Author {
                family: c.family_name.clone().or_else(|| family_of(&name)),
                orcid: orcid.and_then(|n| orcid_in(n.name_identifier.as_deref()?)),
                name: js::trim(&name).to_owned(),
            }
        })
        .collect();
    let links = a
        .related_identifiers
        .iter()
        .flatten()
        .filter(|r| {
            r.relation_type.as_deref() == Some("IsVersionOf") && r.related_identifier_type.as_deref() == Some("DOI")
        })
        .filter_map(|r| norm_doi(r.related_identifier.as_deref()?))
        .filter(|linked| *linked != doi)
        .map(|linked| format!("doi:{linked}"))
        .collect();
    let publisher =
        a.publisher.as_ref().and_then(|p| p.as_str().or_else(|| p.get("name")?.as_str())).map(str::to_owned);
    let descriptions = a.descriptions.as_deref().unwrap_or_default();
    let described = descriptions
        .iter()
        .find(|d| d.description_type.as_deref() == Some("Abstract"))
        .or_else(|| descriptions.first());
    let description = described
        .and_then(|d| d.description.as_deref())
        .map(|d| js::trim(&no_tags(d)).to_owned())
        .filter(|d| !d.is_empty())
        .map(|d| match js::len(&d) > 1500 {
            true => format!("{}…", js::head(&d, 1499).trim_end_matches(js::is_space)),
            false => d,
        });
    let year = a.publication_year.as_ref().and_then(|y| {
        let text = y.as_str().map(str::to_owned).unwrap_or_else(|| y.to_string());
        year_in(&text, max_year)
    });
    let open = a.rights_list.iter().flatten().any(|r| {
        let id = r.rights_identifier.as_deref().unwrap_or_default().to_ascii_lowercase();
        is_open_licence(r.rights_uri.as_deref()) || id.starts_with("cc0") || id.starts_with("cc-by")
    });
    let para = paratext_title(&title);
    Some(Candidate {
        source: "datacite".to_owned(),
        rank: 1,
        keys: vec![format!("doi:{doi}")],
        links,
        subtitle: subtitle.filter(|s| !s.is_empty()).map(clean_title),
        title,
        abstract_text: description,
        more_authors: authors.len() > 8,
        authors: authors.into_iter().filter(|x| !x.name.is_empty()).take(8).collect(),
        venue: publisher.clone(),
        year,
        date: None,
        kind_name: Some(general).filter(|g| !g.is_empty()),
        kind: (if para { "other" } else { kind }).to_owned(),
        paratext: para,
        cited_by: a.citation_count.as_ref().and_then(serde_json::Value::as_f64),
        is_open_access: open,
        landing_url: Some(format!("https://doi.org/{doi}")),
        arxiv_category: None,
        retracted: false,
        publisher,
    })
}

/// `dataciteWork`. None when DataCite does not know the DOI.
pub(crate) async fn datacite_work(app: &App, doi: &str) -> Result<Option<Candidate>, SourceError> {
    #[derive(Deserialize)]
    struct Data {
        attributes: Option<DcAttributes>,
    }
    #[derive(Deserialize)]
    struct One {
        data: Option<Data>,
    }
    let Some(path) = crate::research_crossref::doi_path(doi) else { return Ok(None) };
    let fields = "doi,titles,creators,publicationYear,publisher,types,rightsList,citationCount,relatedIdentifiers,url,descriptions";
    let url =
        address("https://api.datacite.org", &format!("/dois/{path}"), &[("fields[dois]", fields.to_owned())], None)
            .map_err(|e| e.of_source("datacite"))?;
    let found: Option<One> = source_json(app, &url, &DATACITE, 5_000, 1).await?;
    Ok(found.and_then(|o| o.data).and_then(|d| d.attributes).and_then(|a| datacite_candidate(&a, this_year())))
}

// ── OpenCitations ─────────────────────────────────────────────────────────

const OPENCITATIONS: Pool = Pool {
    name: "opencitations",
    source: "opencitations",
    gap: 350,
    limit: 2,
    lease_hold: 12_000,
    timeout: 12_000,
    site_wide: false,
};

/// `ocCitationCount`: None when it has none (it answers 0 for a DOI it does not know).
pub(crate) async fn citation_count(app: &App, doi: &str) -> Result<Option<f64>, SourceError> {
    #[derive(Deserialize)]
    struct Count {
        count: Option<serde_json::Value>,
    }
    let Some(path) = crate::research_crossref::doi_path(doi) else { return Ok(None) };
    let url = address("https://api.opencitations.net", &format!("/index/v2/citation-count/doi:{path}"), &[], None)
        .map_err(|e| e.of_source("opencitations"))?;
    let found: Option<Vec<Count>> = source_json(app, &url, &OPENCITATIONS, 2_000, 0).await?;
    let count = found.and_then(|f| f.into_iter().next()).and_then(|c| c.count);
    let count = count.map(|c| c.as_f64().or_else(|| c.as_str().map(js::number)).unwrap_or(f64::NAN));
    Ok(count.filter(|n| n.is_finite() && *n > 0.0))
}

// ── arXiv ─────────────────────────────────────────────────────────────────

const ARXIV: Pool =
    Pool { name: "arxiv", source: "arxiv", gap: 3_100, limit: 1, lease_hold: 30_000, timeout: 25_000, site_wide: true };

/// `normArxiv`: the id without its version, lower case.
pub(crate) fn norm_arxiv(raw: &str) -> Option<String> {
    let mut id = js::trim(raw).to_lowercase();
    for scheme in ["https://", "http://"] {
        for host in ["arxiv.org/abs/", "www.arxiv.org/abs/", "export.arxiv.org/abs/"] {
            if let Some(rest) = id.strip_prefix(scheme).and_then(|r| r.strip_prefix(host)) {
                id = rest.to_owned();
            }
        }
    }
    if let Some(rest) = id.strip_prefix("arxiv:") {
        id = rest.to_owned();
    }
    if let Some((head, version)) = id.rsplit_once('v')
        && !version.is_empty()
        && version.bytes().all(|b| b.is_ascii_digit())
    {
        id = head.to_owned();
    }
    is_arxiv_id(&id).then_some(id)
}

fn is_arxiv_id(id: &str) -> bool {
    let digits = |part: &str| part.bytes().all(|b| b.is_ascii_digit());
    if let Some((month, number)) = id.split_once('.')
        && month.len() == 4
        && digits(month)
        && matches!(number.len(), 4 | 5)
        && digits(number)
    {
        return true;
    }
    let letters = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_lowercase() || b == b'-');
    id.split_once('/').is_some_and(|(archive, number)| {
        let named = match archive.split_once('.') {
            Some((name, class)) => letters(name) && class.len() == 2 && class.bytes().all(|b| b.is_ascii_lowercase()),
            None => letters(archive),
        };
        named && number.len() == 7 && digits(number)
    })
}

/// Each `<name …>inside</name>` of an Atom feed, with what the tag itself says. Atom as arXiv writes it: no element
/// holds another of its own name.
fn elements<'a>(xml: &'a str, name: &str) -> Vec<(&'a str, &'a str)> {
    let (open, close) = (format!("<{name}"), format!("</{name}>"));
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(at) = rest.find(&open) {
        rest = &rest[at + open.len()..];
        if !rest.starts_with(|c: char| c == '>' || c == '/' || js::is_space(c)) {
            continue;
        }
        let Some(end) = rest.find('>') else { break };
        let (tag, after) = (&rest[..end], &rest[end + 1..]);
        if tag.ends_with('/') {
            out.push((tag, ""));
            rest = after;
            continue;
        }
        let Some(to) = after.find(&close) else { break };
        out.push((tag, &after[..to]));
        rest = &after[to + close.len()..];
    }
    out
}

/// What an element says, its entities read.
fn text_of(xml: &str, name: &str) -> String {
    elements(xml, name).first().map_or_else(String::new, |(_, inside)| js::trim(&xml_text(inside)).to_owned())
}

/// The entities of XML, `&amp;` last so that nothing is read twice.
fn xml_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let said = rest.find(';').filter(|end| *end <= 10).and_then(|end| {
            let name = &rest[1..end];
            let c = match name {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                _ => match name.strip_prefix("#x") {
                    Some(hex) => u32::from_str_radix(hex, 16).ok().and_then(char::from_u32),
                    None => name.strip_prefix('#').and_then(|n| n.parse().ok()).and_then(char::from_u32),
                },
            };
            c.map(|c| (c, end))
        });
        match said {
            Some((c, end)) => {
                out.push(c);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn attribute(tag: &str, name: &str) -> Option<String> {
    let at = tag.find(&format!("{name}=\""))? + name.len() + 2;
    let value = tag.get(at..)?;
    Some(xml_text(&value[..value.find('"')?]))
}

/// `arxivCandidate`, of the first entry of a feed that is one.
fn arxiv_candidate(entry: &str, max_year: i64) -> Option<Candidate> {
    let address = text_of(entry, "id");
    let raw = ["https://", "http://"]
        .iter()
        .filter_map(|scheme| address.strip_prefix(scheme))
        .find_map(|rest| {
            ["arxiv.org/abs/", "www.arxiv.org/abs/", "export.arxiv.org/abs/"].iter().find_map(|h| rest.strip_prefix(h))
        })
        .unwrap_or(&address);
    let id = norm_arxiv(raw).filter(|_| !raw.starts_with("arxiv:") && js::trim(raw) == raw)?;
    let title = clean_title(&text_of(entry, "title"));
    if title.is_empty() {
        return None;
    }
    let doi = norm_doi(&text_of(entry, "arxiv:doi"));
    let authors: Vec<Author> = elements(entry, "author")
        .iter()
        .map(|(_, author)| {
            let name = one_spaced(&text_of(author, "name"));
            Author { family: family_of(&name), orcid: None, name }
        })
        .collect();
    let published = text_of(entry, "published");
    let term = |name| elements(entry, name).first().and_then(|(tag, _)| attribute(tag, "term"));
    let summary = one_spaced(&text_of(entry, "summary"));
    let day = published
        .get(..10)
        .filter(|d| d.bytes().enumerate().all(|(i, b)| if i == 4 || i == 7 { b == b'-' } else { b.is_ascii_digit() }));
    let para = paratext_title(&title);
    Some(Candidate {
        source: "arxiv".to_owned(),
        rank: 1,
        keys: vec![format!("arxiv:{id}"), format!("doi:10.48550/arxiv.{id}")],
        // arXiv's DOI field names the published version: the e-print is its preprint.
        links: doi.map(|doi| format!("doi:{doi}")).into_iter().collect(),
        title,
        subtitle: None,
        abstract_text: Some(summary).filter(|s| !s.is_empty()),
        more_authors: authors.len() > 8,
        authors: authors.into_iter().filter(|a| !a.name.is_empty()).take(8).collect(),
        venue: Some("arXiv".to_owned()),
        year: year_in(&published, max_year),
        date: day.map(str::to_owned),
        kind_name: Some("preprint".to_owned()),
        kind: (if para { "other" } else { "preprint" }).to_owned(),
        paratext: para,
        cited_by: None,
        is_open_access: true,
        landing_url: Some(arxiv_abs_url(&id)),
        arxiv_category: term("arxiv:primary_category").or_else(|| term("category")),
        retracted: false,
        publisher: None,
    })
}

/// `arxivById`: one record, kept 30 days; waits at most 6 s for arXiv's pace.
pub(crate) async fn arxiv_by_id(app: &App, id: &str) -> Result<Option<Candidate>, Fail> {
    let Some(id) = norm_arxiv(id) else { return Ok(None) };
    let load = async {
        let params = [("id_list", id.clone()), ("max_results", "1".to_owned())];
        let url = address("https://export.arxiv.org", "/api/query", &params, None).map_err(|e| e.of_source("arxiv"))?;
        // Without Redis the site's one request in three seconds cannot be kept, so arXiv is not asked.
        if app.redis.is_none() {
            return Err(busy(&ARXIV));
        }
        let xml = source_fetch(app, &url, &ARXIV, 6_000, 0, XML).await?.map_or_else(String::new, |(_, body)| body);
        let year = this_year();
        Ok(elements(&xml, "entry").iter().find_map(|(_, entry)| arxiv_candidate(entry, year)))
    };
    nullable(app, &format!("rr:arxiv:rec:{id}"), 30 * 24 * HOUR, HOUR, load).await
}

// ── PubMed ────────────────────────────────────────────────────────────────

const PUBMED: Pool =
    Pool { name: "pubmed", source: "pubmed", gap: 350, limit: 0, lease_hold: 0, timeout: 8_000, site_wide: true };

fn is_pmid(id: &str) -> bool {
    (1..=9).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_digit())
}

/// One E-utilities request, waiting as a fill does. An empty text for a 404.
async fn eutil(
    app: &App,
    path: &str,
    params: &[(&str, String)],
    accept: Ask<'_>,
    wait: u64,
) -> Result<String, SourceError> {
    let mut params = params.to_vec();
    params.push(("tool", "rmhstudios-research".to_owned()));
    let url = address("https://eutils.ncbi.nlm.nih.gov", &format!("/entrez/eutils/{path}"), &params, None)
        .map_err(|e| e.of_source("pubmed"))?;
    let found = source_fetch(app, &url, &PUBMED, wait, 1, accept).await?;
    Ok(found.map_or_else(String::new, |(_, body)| body))
}

/// The abstract of an `efetch` answer, its section labels as plain lead-ins.
fn abstract_of(xml: &str) -> Option<String> {
    let decode = |text: &str| {
        let mut text = no_tags(text);
        for (from, to) in [("&lt;", "<"), ("&gt;", ">"), ("&quot;", "\""), ("&apos;", "'")] {
            text = text.replace(from, to);
        }
        let mut out = String::with_capacity(text.len());
        let mut rest = text.as_str();
        while let Some(at) = rest.find("&#") {
            out.push_str(&rest[..at]);
            let body = &rest[at + 2..];
            let digits = body.len() - body.trim_start_matches(|c: char| c.is_ascii_digit()).len();
            let point = body[digits..].starts_with(';').then(|| body[..digits].parse().ok()).flatten();
            match point.and_then(char::from_u32) {
                Some(c) => {
                    out.push(c);
                    rest = &body[digits + 1..];
                }
                None => {
                    out.push_str("&#");
                    rest = body;
                }
            }
        }
        out.push_str(rest);
        out.replace("&amp;", "&")
    };
    let mut parts = Vec::new();
    for (tag, inside) in elements(xml, "AbstractText") {
        let text = js::trim(&decode(inside)).to_owned();
        if text.is_empty() {
            continue;
        }
        let label = attribute(tag, "Label").filter(|l| !l.is_empty());
        parts.push(match label {
            Some(label) => {
                let mut letters = label.chars();
                let first: String = letters.next().into_iter().collect();
                format!("{first}{}. {text}", letters.as_str().to_lowercase())
            }
            None => text,
        });
    }
    (!parts.is_empty()).then(|| parts.join("\n\n"))
}

/// `pubmedAbstract`: kept a week, and six hours when there is none.
pub(crate) async fn pubmed_abstract(app: &App, pmid: &str) -> Result<Option<String>, Fail> {
    if !is_pmid(pmid) {
        return Ok(None);
    }
    let load = async {
        let params = [("db", "pubmed"), ("id", pmid), ("rettype", "abstract"), ("retmode", "xml")]
            .map(|(n, v)| (n, v.to_owned()));
        Ok(abstract_of(&eutil(app, "efetch.fcgi", &params, XML, 5_000).await?))
    };
    nullable(app, &format!("rr:pm:abstract:v2:{pmid}"), 7 * 24 * HOUR, 6 * HOUR, load).await
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Named {
    name: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct ArticleId {
    idtype: Option<String>,
    value: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Doc {
    uid: Option<String>,
    title: Option<String>,
    pubdate: Option<String>,
    sortpubdate: Option<String>,
    source: Option<String>,
    fulljournalname: Option<String>,
    authors: Option<Vec<Named>>,
    articleids: Option<Vec<ArticleId>>,
    pubtype: Option<Vec<String>>,
    error: Option<String>,
}

/// `pubmedCandidate`, of a single record.
fn pubmed_candidate(doc: &Doc, max_year: i64) -> Option<Candidate> {
    let pmid = doc.uid.as_deref().filter(|id| is_pmid(id))?;
    if doc.error.as_deref().is_some_and(|e| !e.is_empty()) {
        return None;
    }
    let title = clean_title(doc.title.as_deref().unwrap_or_default());
    if title.is_empty() {
        return None;
    }
    let types: Vec<String> = doc.pubtype.iter().flatten().map(|t| t.to_lowercase()).collect();
    let trimmed: Vec<&str> = types.iter().map(|t| js::trim(t)).filter(|t| !t.is_empty()).collect();
    let kind_name = ["preprint", "journal article"]
        .into_iter()
        .find(|t| trimmed.contains(t))
        .or_else(|| trimmed.first().copied())
        .map(str::to_owned);
    let has = |name: &str| types.iter().any(|t| t == name);
    let paratext = paratext_title(&title) || has("published erratum") || has("retraction of publication");
    let kind = match kind_name.as_deref() {
        _ if paratext => "other",
        Some("preprint") => "preprint",
        Some("journal article") => "article",
        _ if has("review") => "article",
        _ => "other",
    };
    let authors: Vec<Author> = doc
        .authors
        .iter()
        .flatten()
        .filter_map(|a| a.name.clone().filter(|n| !n.is_empty()))
        .map(|name| Author { family: family_of(&name), orcid: None, name })
        .collect();
    let id_of = |kind: &str| {
        doc.articleids.iter().flatten().find(|a| a.idtype.as_deref() == Some(kind)).and_then(|a| a.value.as_deref())
    };
    let doi = id_of("doi").and_then(norm_doi);
    let pmcid = id_of("pmc").or_else(|| id_of("pmcid")).and_then(|raw| {
        let lower = raw.to_ascii_lowercase();
        lower.match_indices("pmc").find_map(|(at, _)| {
            let digits: String = lower[at + 3..].chars().take_while(char::is_ascii_digit).collect();
            (!digits.is_empty()).then(|| format!("PMC{digits}"))
        })
    });
    let mut keys = vec![format!("pmid:{pmid}")];
    keys.extend(doi.map(|doi| format!("doi:{doi}")));
    keys.extend(pmcid.as_ref().map(|p| format!("pmcid:{p}")));
    let sorted = doc.sortpubdate.as_deref();
    let date = sorted
        .and_then(|s| s.get(..10))
        .filter(|d| d.bytes().enumerate().all(|(i, b)| if i == 4 || i == 7 { b == b'/' } else { b.is_ascii_digit() }));
    Some(Candidate {
        source: "pubmed".to_owned(),
        rank: 1,
        keys,
        links: Vec::new(),
        title,
        subtitle: None,
        abstract_text: None,
        more_authors: authors.len() > 8,
        authors: authors.into_iter().take(8).collect(),
        venue: doc.fulljournalname.clone().or_else(|| doc.source.clone()),
        year: sorted.or(doc.pubdate.as_deref()).and_then(|d| year_in(d, max_year)),
        date: date.map(|d| d.replace('/', "-")),
        kind_name,
        kind: kind.to_owned(),
        paratext,
        cited_by: None,
        // PubMed gives no licence: a PMC copy means it is free to read.
        is_open_access: pmcid.is_some(),
        landing_url: Some(format!("https://pubmed.ncbi.nlm.nih.gov/{pmid}/")),
        arxiv_category: None,
        retracted: has("retracted publication"),
        publisher: None,
    })
}

/// `pubmedRecord`: the row of a PMID OpenAlex does not know, kept a day. An absence is not kept.
pub(crate) async fn pubmed_record(app: &App, pmid: &str) -> Result<Option<WorkSummary>, Fail> {
    const ABSENT: &str = "no such record";
    if !is_pmid(pmid) {
        return Ok(None);
    }
    let load = async || {
        let params = [("db", "pubmed"), ("id", pmid), ("retmode", "json")].map(|(n, v)| (n, v.to_owned()));
        let body = eutil(app, "esummary.fcgi", &params, JSON, 5_000).await?;
        // A 200 that is no JSON is the source being down.
        let summary: serde_json::Value = match body.is_empty() {
            true => serde_json::Value::Null,
            false => {
                serde_json::from_str(&body).map_err(|_| SourceError::new(Kind::Down, 200, None).of_source("pubmed"))?
            }
        };
        let doc = summary.get("result").and_then(|r| r.get(pmid));
        let doc: Option<Doc> = doc.and_then(|d| serde_json::from_value(d.clone()).ok());
        let found = doc.and_then(|d| pubmed_candidate(&d, this_year()));
        found.map(|c| c.to_row()).ok_or_else(|| Fail::broke(ABSENT))
    };
    match app.cache.get(&format!("rr:pm:record:v2:{pmid}"), Keep::ms(24 * HOUR), load).await {
        Ok(found) => Ok(Some((*found).clone())),
        Err(Fail::Broke(broke)) if broke.why == ABSENT => Ok(None),
        Err(fail) => Err(fail),
    }
}

/// How many records PubMed's search finds, as a page asks. None when it does not say.
pub(crate) async fn pubmed_count(app: &App, term: &str) -> Result<Option<f64>, SourceError> {
    let params =
        [("db", "pubmed"), ("term", term), ("retmax", "0"), ("retmode", "json")].map(|(n, v)| (n, v.to_owned()));
    let body = eutil(app, "esearch.fcgi", &params, JSON, 2_000).await?;
    if body.is_empty() {
        return Ok(None);
    }
    let down = || SourceError::new(Kind::Down, 200, None).of_source("pubmed");
    let found: serde_json::Value = serde_json::from_str(&body).map_err(|_| down())?;
    let count = found.get("esearchresult").and_then(|r| r.get("count"));
    let count = count.map(|c| c.as_f64().or_else(|| c.as_str().map(js::number)).unwrap_or(f64::NAN));
    Ok(count.filter(|n| n.is_finite()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_an_arxiv_entry() {
        let feed = r#"<feed><title>q</title><entry><id>http://arxiv.org/abs/2101.00001v2</id>
            <published>2021-01-02T00:00:00Z</published><title>A  study
            of &amp; things.</title><summary> Words. </summary><author><name>Ada Lovelace</name></author>
            <arxiv:doi xmlns:arxiv="a">10.1000/X</arxiv:doi>
            <arxiv:primary_category xmlns:arxiv="a" term="cs.LG" scheme="s"/></entry></feed>"#;
        let found = elements(feed, "entry").iter().find_map(|(_, e)| arxiv_candidate(e, 2030)).unwrap();
        assert_eq!(found.title, "A study of & things");
        assert_eq!(found.keys, ["arxiv:2101.00001", "doi:10.48550/arxiv.2101.00001"]);
        assert_eq!(found.links, ["doi:10.1000/x"]);
        assert_eq!((found.year, found.date.as_deref()), (Some(2021), Some("2021-01-02")));
        assert_eq!(found.arxiv_category.as_deref(), Some("cs.LG"));
        assert_eq!(found.row_address(), "arxiv:2101.00001");
    }

    #[test]
    fn reads_an_abstract_and_a_record() {
        let xml = r#"<AbstractText Label="BACKGROUND">A &lt;b&gt; &amp; c&#46;</AbstractText><AbstractText/>"#;
        assert_eq!(abstract_of(xml).as_deref(), Some("Background. A <b> & c."));
        let doc: Doc = serde_json::from_str(
            r#"{"uid":"12","title":"T.","sortpubdate":"2020/03/04 00:00","pubtype":["Case Reports","Journal Article"],
            "authors":[{"name":"Doudna JA"}],"articleids":[{"idtype":"pmc","value":"PMC55"}]}"#,
        )
        .unwrap();
        let found = pubmed_candidate(&doc, 2030).unwrap();
        assert_eq!((found.title.as_str(), found.kind.as_str()), ("T", "article"));
        assert_eq!(found.keys, ["pmid:12", "pmcid:PMC55"]);
        assert_eq!(found.authors[0].family.as_deref(), Some("Doudna"));
        assert_eq!(found.date.as_deref(), Some("2020-03-04"));
    }

    #[test]
    fn small_readers() {
        assert_eq!(strip_emails("Ada a@b.org Lovelace"), "Ada Lovelace");
        assert_eq!(orcid_in("https://orcid.org/0000-0002-1825-009x"), Some("0000-0002-1825-009X".into()));
        assert_eq!(norm_arxiv("arXiv:hep-th/9901001v3"), Some("hep-th/9901001".into()));
        assert_eq!(year_in("Spring 2099", 2030), None);
    }
}
