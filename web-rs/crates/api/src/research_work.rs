//! One paper with everything the work page shows: `fullWork` (`scholar/service.server.ts`). OpenAlex first, else the
//! index the address names: Crossref or DataCite for a DOI, arXiv for an arXiv id, PubMed for a PMID. A record is
//! fresh for a day and kept 13 more while a refresh runs; "no index knows it" is remembered an hour. Both under
//! Node's keys, in Node's shape.

use std::sync::Arc;
use std::time::Duration;

use crate::App;
use crate::cache::Keep;
use crate::fail::Fail;
use crate::research_crossref as crossref;
use crate::research_net::SourceError;
use crate::research_oa::{self as oa, Biblio, Provenance, Version, Work};
use crate::research_sources::{self as sources, Absent, Candidate};

const DAY: u64 = 86_400_000;
const NOT_FOUND: &str = "work not found";
const OC_BOX: Duration = Duration::from_millis(2_000);
/// How long a new record waits for PubMed's or arXiv's abstract, and a kept one that has none.
const ABSTRACT_BOX: Duration = Duration::from_millis(4_000);
const ABSTRACT_PEEK: Duration = Duration::from_millis(1_500);

/// The other versions a candidate names.
fn versions_of(c: &Candidate) -> Vec<Version> {
    let kind = match c.source.as_str() {
        "datacite" => "version",
        _ if c.kind == "preprint" => "published",
        _ => "preprint",
    };
    let source = if c.source == "openalex-titles" { "openalex" } else { &c.source };
    c.links
        .iter()
        .take(8)
        .filter_map(|link| {
            let (of, value) = link.split_once(':')?;
            if value.is_empty() || !["doi", "arxiv", "pmid"].contains(&of) {
                return None;
            }
            let doi = (of == "doi").then(|| value.to_owned());
            let url = match of {
                "doi" => Some(format!("https://doi.org/{value}")),
                "arxiv" => Some(sources::arxiv_abs_url(value)),
                _ => None,
            };
            let odd = link.chars().any(|c| crate::js::is_space(c) || matches!(c, '<' | '>' | '"'));
            let id = if odd || crate::js::len(link) > 200 { String::new() } else { link.clone() };
            Some(Version { id, kind: kind.to_owned(), source: source.to_owned(), venue: None, year: None, doi, url })
        })
        .collect()
}

/// A record built from one index's candidate, with OpenCitations' count when it is the larger.
async fn from_candidate(app: &Arc<App>, c: Candidate) -> Work {
    let mut row = c.to_row();
    let source = row.source.clone();
    // Crossref's abstracts are publishers' text under their own terms: never shown.
    let abstract_text = c.abstract_text.clone().filter(|_| c.source != "crossref");
    let counted = match c.key("doi") {
        Some(doi) => {
            let (app, doi) = (app.clone(), doi.to_owned());
            let count = async move { sources::citation_count(&app, &doi).await.ok().flatten() };
            crate::in_time(OC_BOX, count).await.flatten()
        }
        None => None,
    };
    let own = c.cited_by;
    let other = counted.filter(|count| *count > own.unwrap_or(-1.0));
    row.cited_by = other.or(own).unwrap_or(0.0);
    let by = other.map(|_| "opencitations".to_owned()).or_else(|| own.map(|_| source.clone()));
    row.cited_by_source = by.clone();
    if row.id.is_empty() {
        row.id = c.row_address();
    }
    row.retracted = Some(c.retracted);
    let provenance =
        Provenance { record: source.clone(), abstract_from: abstract_text.as_ref().map(|_| source), cited_by: by };
    Work {
        row,
        abstract_text,
        topics: Vec::new(),
        keywords: Vec::new(),
        biblio: Biblio::default(),
        publisher: c.publisher.clone(),
        cites_by_year: Vec::new(),
        reference_count: 0.0,
        related: Vec::new(),
        language: None,
        versions: Some(versions_of(&c)),
        copies: None,
        provenance: Some(provenance),
    }
}

/// `attempt`: a source that fails is kept for later and counts as "not found here".
fn attempt<T>(found: Result<Option<T>, Fail>, errors: &mut Vec<SourceError>) -> Result<Option<T>, Fail> {
    match found {
        Ok(found) => Ok(found),
        Err(fail) => match SourceError::of(&fail) {
            Some(error) => {
                errors.push(error);
                Ok(None)
            }
            None => Err(fail),
        },
    }
}

fn from(found: Result<Option<Candidate>, SourceError>) -> Result<Option<Candidate>, Fail> {
    found.map_err(Fail::from)
}

/// PubMed's abstract for the record, else arXiv's. Both are kept on their own, absences included.
async fn other_abstract(app: Arc<App>, pmid: Option<String>, arxiv: Option<String>) -> Option<(String, &'static str)> {
    if let Some(pmid) = pmid.filter(|id| !id.is_empty())
        && let Ok(Some(text)) = sources::pubmed_abstract(&app, &pmid).await
        && !text.is_empty()
    {
        return Some((text, "pubmed"));
    }
    let arxiv = arxiv.filter(|id| !id.is_empty())?;
    let found = sources::arxiv_by_id(&app, &arxiv).await.ok()??;
    Some((found.abstract_text.filter(|text| !text.is_empty())?, "arxiv"))
}

/// An OpenAlex record, with PubMed's or arXiv's abstract when it has none, waited for at most `patience`.
async fn with_abstract(app: &Arc<App>, mut work: Work, patience: Duration) -> Work {
    let openalex = || Some("openalex".to_owned());
    let has = work.abstract_text.as_ref().is_some_and(|a| !a.is_empty());
    let mut from = openalex().filter(|_| has);
    if !has {
        let ids = &work.row.ids;
        let other = other_abstract(app.clone(), ids.pmid.clone(), ids.arxiv.clone());
        let found = crate::in_time(patience, other).await.flatten();
        from = found.as_ref().map(|(_, from)| (*from).to_owned());
        work.abstract_text = found.map(|(text, _)| text);
    }
    work.provenance = Some(Provenance { record: "openalex".to_owned(), abstract_from: from, cited_by: openalex() });
    work
}

/// A kept OpenAlex record that has no abstract yet, but PubMed or arXiv may have one by now.
fn may_gain_abstract(work: &Work) -> bool {
    let ids = &work.row.ids;
    let some = |id: &Option<String>| id.as_ref().is_some_and(|id| !id.is_empty());
    work.abstract_text.as_ref().is_none_or(String::is_empty)
        && work.provenance.as_ref().is_some_and(|p| p.record == "openalex")
        && (some(&ids.pmid) || some(&ids.arxiv))
}

/// `loadWork`. "Not found" only when every index said no.
async fn load(app: Arc<App>, address: String) -> Result<Work, Fail> {
    let mut errors = Vec::new();
    let found = oa::fetch_work(&app, &address).await.map_err(Fail::from);
    if let Some(work) = attempt(found, &mut errors)? {
        return Ok(with_abstract(&app, work, ABSTRACT_BOX).await);
    }
    let (kind, value) = address.split_once(':').unwrap_or_default();
    let value = crate::js::trim(value);
    let found = match kind.to_ascii_lowercase().as_str() {
        "doi" => {
            let doi = value.to_lowercase();
            let today = crate::js::At::now().to_string();
            let today = today.get(..10).unwrap_or_default();
            let c = match attempt(from(crossref::work(&app, &doi, today).await), &mut errors)? {
                Some(c) => Some(c),
                None => attempt(from(sources::datacite_work(&app, &doi).await), &mut errors)?,
            };
            match c {
                Some(c) => Some(from_candidate(&app, c).await),
                None => None,
            }
        }
        "arxiv" => match attempt(sources::arxiv_by_id(&app, value).await, &mut errors)? {
            Some(c) => Some(from_candidate(&app, c).await),
            None => None,
        },
        "pmid" if (1..=9).contains(&value.len()) && value.bytes().all(|b| b.is_ascii_digit()) => {
            let (row, abstract_text) =
                tokio::join!(sources::pubmed_record(&app, value), sources::pubmed_abstract(&app, value));
            let abstract_text = abstract_text.ok().flatten().filter(|a| !a.is_empty());
            attempt(row, &mut errors)?.map(|mut row| {
                row.retracted = Some(row.retracted.unwrap_or(false));
                let provenance = Provenance {
                    record: "pubmed".to_owned(),
                    abstract_from: abstract_text.as_ref().map(|_| "pubmed".to_owned()),
                    cited_by: None,
                };
                Work {
                    row,
                    abstract_text,
                    topics: Vec::new(),
                    keywords: Vec::new(),
                    biblio: Biblio::default(),
                    publisher: None,
                    cites_by_year: Vec::new(),
                    reference_count: 0.0,
                    related: Vec::new(),
                    language: None,
                    versions: None,
                    copies: None,
                    provenance: Some(provenance),
                }
            })
        }
        _ => None,
    };
    if let Some(work) = found {
        return Ok(work);
    }
    // An index that failed may know the paper: that is not "not found", and a stale copy keeps serving.
    match errors.pop() {
        Some(error) => Err(error.into()),
        None => Err(Fail::broke(NOT_FOUND)),
    }
}

/// `^W\d{2,12}$` or `^(doi|pmid|pmcid|arxiv):\S+$`.
fn is_address(a: &str) -> bool {
    if a.strip_prefix(['W', 'w']).is_some_and(|d| (2..=12).contains(&d.len()) && d.bytes().all(|b| b.is_ascii_digit()))
    {
        return true;
    }
    a.split_once(':').is_some_and(|(kind, value)| {
        ["doi", "pmid", "pmcid", "arxiv"].iter().any(|k| kind.eq_ignore_ascii_case(k))
            && !value.is_empty()
            && !value.chars().any(crate::js::is_space)
    })
}

/// `fullWork`. None when no index knows the paper; a source failure with no copy is a `SourceError`.
pub async fn full_work(app: &Arc<App>, address: &str) -> Result<Option<Work>, Fail> {
    let a = crate::js::trim(address);
    if !is_address(a) {
        return Ok(None);
    }
    let normal = if a.starts_with(['W', 'w']) { a.to_ascii_uppercase() } else { a.to_owned() };
    let key = a.to_lowercase();
    let absent = format!("rr:work:404:{key}");
    if let Some(redis) = &app.redis
        && let Some(raw) = redis.get(&absent).await
        && serde_json::from_slice::<Absent>(&raw).is_ok_and(|a| a.yes)
    {
        return Ok(None);
    }
    let (loader, stale) = (app.clone(), Duration::from_millis(13 * DAY));
    let load = move || load(loader, normal);
    let found = app.cache.aging(&format!("rr:work:v3:{key}"), Keep::ms(DAY), stale, load).await;
    let work = match found {
        Ok(work) => (*work).clone(),
        Err(Fail::Broke(broke)) if broke.why == NOT_FOUND => {
            if let Some(redis) = &app.redis {
                let mark = serde_json::to_vec(&Absent { yes: true }).unwrap_or_default();
                redis.set(&absent, &mark, Duration::from_secs(3_600)).await;
            }
            return Ok(None);
        }
        Err(fail) => return Err(fail),
    };
    Ok(Some(match may_gain_abstract(&work) {
        true => with_abstract(app, work, ABSTRACT_PEEK).await,
        false => work,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_of_a_paper() {
        for right in ["W12", "doi:10.1/x", "PMID:5", "arxiv:2101.00001"] {
            assert!(is_address(right), "{right}");
        }
        for wrong in ["W1", "A12", "doi:", "doi:a b", "10.1/x"] {
            assert!(!is_address(wrong), "{wrong}");
        }
    }

    /// What Node keeps under `rr:work:v3:` is read and written again field for field.
    #[test]
    fn a_kept_record_is_read_back_in_nodes_order() {
        let kept = r#"{"id":"W1","title":"T","year":2020,"date":null,"type":"article","venue":null,"authors":[],"moreAuthors":false,"citedBy":3,"field":null,"ids":{"openalex":"W1","doi":null,"pmid":null,"pmcid":null,"arxiv":null},"locations":{"pdfUrl":null,"landingUrl":null,"isOpenAccess":false,"oaStatus":null,"readable":false},"source":"openalex","kind":"article","retracted":false,"abstract":null,"topics":[],"keywords":[],"biblio":{"volume":null,"issue":null,"firstPage":null,"lastPage":null},"publisher":null,"citesByYear":[],"referenceCount":0,"related":[],"language":null,"versions":[],"copies":[],"provenance":{"record":"openalex","abstract":null,"citedBy":"openalex"}}"#;
        let work: Work = serde_json::from_str(kept).unwrap();
        assert_eq!(String::from_utf8(crate::js::stringify(&work).unwrap()).unwrap(), kept);
    }
}
