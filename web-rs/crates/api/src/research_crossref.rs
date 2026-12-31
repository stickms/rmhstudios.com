//! Crossref: one paper's record, and the notices it holds on a paper (retractions, concerns, corrections): the client
//! of `scholar/clients/crossref.server.ts` and `scholar/notices.ts`. It is asked through `research_sources.rs`.

use std::collections::{HashMap, VecDeque};

use serde::{Deserialize, Serialize};

use crate::App;
use crate::js;
use crate::research_net::{SourceError, address};
use crate::research_oa::{clean_title, norm_doi as clean_doi};
use crate::research_sources::{
    Author, Candidate, Pool, family_of, orcid_in, paratext_title, source_json, strip_emails, year_in,
};

const BASE: &str = "https://api.crossref.org";
const SOURCE: &str = "crossref";

const SINGLE: Pool = Pool {
    name: "crossref:single",
    source: SOURCE,
    gap: 220,
    limit: 1,
    lease_hold: 10_000,
    timeout: 8_000,
    site_wide: true,
};
const LIST: Pool = Pool {
    name: "crossref:list",
    source: SOURCE,
    gap: 1_050,
    limit: 1,
    lease_hold: 15_000,
    timeout: 8_000,
    site_wide: true,
};
/// `fillMaxWaitMs` of each.
const SINGLE_WAIT: u64 = 5_000;
const LIST_WAIT: u64 = 10_000;

/// `sourceJson` for Crossref: None for a 404.
async fn ask<T: serde::de::DeserializeOwned>(
    app: &App,
    path: &str,
    params: &[(&str, String)],
    pool: &'static Pool,
    wait: u64,
) -> Result<Option<T>, SourceError> {
    let url = address(BASE, path, params, None).map_err(|e| e.of_source(SOURCE))?;
    source_json(app, &url, pool, wait, 1).await
}

/// `crossrefWork`: one record by DOI, as a candidate. None when Crossref does not know the DOI.
pub async fn work(app: &App, doi: &str, today: &str) -> Result<Option<Candidate>, SourceError> {
    #[derive(Deserialize)]
    struct One {
        message: Option<Item>,
    }
    let Some(path) = doi_path(doi) else { return Ok(None) };
    let found: Option<One> = ask(app, &format!("/works/{path}"), &[], &SINGLE, SINGLE_WAIT).await?;
    Ok(found.and_then(|one| one.message).and_then(|item| candidate(&item, 1, today)))
}

// ── one record ────────────────────────────────────────────────────────────

#[derive(Default, Deserialize)]
#[serde(default)]
struct DateParts {
    #[serde(rename = "date-parts")]
    parts: Option<Vec<Vec<Option<f64>>>>,
}

impl DateParts {
    fn first(&self) -> &[Option<f64>] {
        self.parts.as_ref().and_then(|p| p.first()).map_or(&[], Vec::as_slice)
    }
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Person {
    given: Option<String>,
    family: Option<String>,
    name: Option<String>,
    #[serde(rename = "ORCID")]
    orcid: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Relation {
    #[serde(rename = "id-type")]
    id_type: Option<String>,
    id: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct License {
    #[serde(rename = "URL")]
    url: Option<String>,
    #[serde(rename = "content-version")]
    version: Option<String>,
    start: Option<DateParts>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Named {
    name: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
struct Item {
    #[serde(rename = "DOI")]
    doi: Option<String>,
    title: Option<Vec<String>>,
    subtitle: Option<Vec<String>>,
    container_title: Option<Vec<String>>,
    issued: Option<DateParts>,
    posted: Option<DateParts>,
    published: Option<DateParts>,
    #[serde(rename = "type")]
    kind: Option<String>,
    author: Option<Vec<Person>>,
    is_referenced_by_count: Option<f64>,
    relation: Option<HashMap<String, serde_json::Value>>,
    license: Option<Vec<License>>,
    publisher: Option<String>,
    institution: Option<Vec<Named>>,
}

fn day_of(parts: &[Option<f64>]) -> String {
    let part = |i: usize| parts.get(i).copied().flatten().unwrap_or(1.0);
    format!("{}-{:02}-{:02}", parts.first().copied().flatten().unwrap_or(0.0), part(1) as i64, part(2) as i64)
}

/// `crossrefCandidate`. Its abstract is never taken.
fn candidate(item: &Item, rank: i64, today: &str) -> Option<Candidate> {
    let doi = clean_doi(item.doi.as_deref()?)?;
    let first = |list: &Option<Vec<String>>| list.as_ref().and_then(|l| l.first()).map(|t| clean_title(t));
    let title = first(&item.title).filter(|t| !t.is_empty())?;
    let max_year = today.get(..4).and_then(|y| y.parse().ok()).unwrap_or(0);
    let posted = item.kind.as_deref() == Some("posted-content");
    let dated = if posted && item.posted.is_some() {
        item.posted.as_ref()
    } else {
        item.issued.as_ref().or(item.published.as_ref())
    };
    let parts = dated.map_or(&[] as &[_], DateParts::first);
    let year = parts.first().copied().flatten().and_then(|y| year_in(&y.to_string(), max_year));
    let part = |i: usize| parts.get(i).copied().flatten().filter(|n| *n != 0.0);
    let date = match (year, part(1), part(2)) {
        (Some(year), Some(month), Some(day)) => Some(format!("{year}-{:02}-{:02}", month as i64, day as i64)),
        _ => None,
    };
    let (kind, paratext) = crate::research_sources::kind_of(item.kind.as_deref().unwrap_or_default());
    let authors: Vec<Author> = item
        .author
        .iter()
        .flatten()
        .map(|a| {
            let joined = [&a.given, &a.family].into_iter().flatten().filter(|p| !p.is_empty());
            let name = a.name.clone().unwrap_or_else(|| joined.map(String::as_str).collect::<Vec<_>>().join(" "));
            let name = strip_emails(&name);
            let family = a.family.clone().or_else(|| family_of(&name));
            Author { family, orcid: a.orcid.as_deref().and_then(orcid_in), name }
        })
        .collect();
    let mut links = Vec::new();
    for relation in ["is-preprint-of", "has-preprint", "is-version-of", "has-version"] {
        let listed = item.relation.as_ref().and_then(|r| r.get(relation));
        let listed: Vec<Relation> = listed.and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
        for r in listed {
            let linked = r.id.as_deref().filter(|_| r.id_type.as_deref() == Some("doi")).and_then(clean_doi);
            if let Some(linked) = linked.filter(|linked| *linked != doi) {
                links.push(format!("doi:{linked}"));
            }
        }
    }
    // Open access: a Creative Commons licence on the version of record that has started by today.
    let open = item.license.iter().flatten().any(|l| {
        if l.version.as_deref() != Some("vor") || !crate::research_sources::is_open_licence(l.url.as_deref()) {
            return false;
        }
        let parts = l.start.as_ref().map_or(&[] as &[_], DateParts::first);
        parts.first().copied().flatten().is_none_or(|y| y == 0.0) || day_of(parts).as_str() <= today
    });
    let venue = first(&item.container_title).map(Some).unwrap_or_else(|| {
        let name = item.institution.as_ref().and_then(|i| i.first()).and_then(|i| i.name.clone());
        name.filter(|_| posted).map(|n| clean_title(&n))
    });
    let para = paratext_title(&title);
    Some(Candidate {
        source: "crossref".to_owned(),
        rank,
        keys: vec![format!("doi:{doi}")],
        links,
        subtitle: first(&item.subtitle).filter(|s| !s.is_empty()),
        title,
        abstract_text: None,
        more_authors: authors.len() > 8,
        authors: authors.into_iter().filter(|a| !a.name.is_empty()).take(8).collect(),
        venue: venue.filter(|v| !v.is_empty()),
        year,
        date,
        kind_name: item.kind.clone(),
        kind: (if para { "other" } else { kind }).to_owned(),
        paratext: paratext || para,
        cited_by: item.is_referenced_by_count,
        is_open_access: open,
        landing_url: Some(format!("https://doi.org/{doi}")),
        arxiv_category: None,
        retracted: false,
        publisher: item.publisher.clone(),
    })
}

// ── DOIs ─────────────────────────────────────────────────────────────────

/// `normDoi`: the DOI in one spelling, lower case, or None when it is not one.
pub fn norm_doi(raw: &str) -> Option<String> {
    let mut doi = js::trim(raw).to_lowercase();
    for host in ["https://doi.org/", "http://doi.org/", "https://dx.doi.org/", "http://dx.doi.org/"] {
        if let Some(rest) = doi.strip_prefix(host) {
            doi = rest.to_owned();
            break;
        }
    }
    if let Some(rest) = doi.strip_prefix("doi:") {
        doi = rest.trim_start_matches(js::is_space).to_owned();
    }
    let doi = doi.trim_end_matches(['.', ',', ';', ')', ']']);
    let (registrant, rest) = doi.strip_prefix("10.")?.split_once('/')?;
    let numbered = (4..=9).contains(&registrant.len()) && registrant.bytes().all(|b| b.is_ascii_digit());
    (numbered && !rest.is_empty() && !rest.chars().any(js::is_space)).then(|| doi.to_owned())
}

/// `doiPath`: every segment encoded as `encodeURIComponent` does, and no dot segment.
pub fn doi_path(raw: &str) -> Option<String> {
    let doi = norm_doi(raw)?;
    let mut segments = Vec::new();
    for segment in doi.split('/') {
        if segment == "." || segment == ".." {
            return None;
        }
        let mut out = String::new();
        for byte in segment.bytes() {
            if byte.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&byte) {
                out.push(char::from(byte));
            } else {
                out.push_str(&format!("%{byte:02X}"));
            }
        }
        segments.push(out);
    }
    Some(segments.join("/"))
}

// ── notices ──────────────────────────────────────────────────────────────

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Notice {
    kind: String,
    label: String,
    doi: Option<String>,
    date: Option<String>,
    source: String,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Notices {
    doi: String,
    in_crossref: bool,
    pub notices: Vec<Notice>,
    notice_for: Vec<Notice>,
    read_at: String,
}

#[derive(Deserialize)]
struct RawDate {
    #[serde(rename = "date-parts")]
    parts: Option<Vec<Vec<Option<f64>>>>,
}

#[derive(Deserialize)]
struct RawUpdate {
    #[serde(rename = "DOI")]
    doi: Option<String>,
    #[serde(rename = "type")]
    kind: Option<String>,
    label: Option<String>,
    source: Option<String>,
    updated: Option<RawDate>,
}

#[derive(Deserialize)]
struct Record {
    #[serde(rename = "DOI")]
    doi: Option<String>,
    #[serde(rename = "updated-by")]
    updated_by: Option<Vec<RawUpdate>>,
    #[serde(rename = "update-to")]
    update_to: Option<Vec<RawUpdate>>,
}

fn notice_kind(raw: &str) -> &'static str {
    let lower = js::trim(raw).to_lowercase();
    let key: Vec<&str> = lower.split(|c| c == '-' || js::is_space(c)).filter(|part| !part.is_empty()).collect();
    match key.join("_").as_str() {
        "retraction" => "retraction",
        "partial_retraction" => "partial-retraction",
        "withdrawal" => "withdrawal",
        "removal" => "removal",
        "expression_of_concern" => "expression-of-concern",
        "correction" | "corrigendum" | "clarification" => "correction",
        "erratum" => "erratum",
        "addendum" => "addendum",
        "reinstatement" => "reinstatement",
        "new_version" => "new-version",
        _ => "other",
    }
}

/// `RANK[groupOf(kind)]`: withdrawn, concern, corrected, other.
fn rank(kind: &str) -> u8 {
    match kind {
        "retraction" | "partial-retraction" | "withdrawal" | "removal" => 0,
        "expression-of-concern" => 1,
        "correction" | "erratum" | "addendum" => 2,
        _ => 3,
    }
}

fn iso(parts: &[Option<f64>]) -> Option<String> {
    let year = (*parts.first()?)?;
    let Some(month) = parts.get(1).copied().flatten() else { return Some(format!("{year}")) };
    Some(match parts.get(2).copied().flatten() {
        Some(day) => format!("{year}-{:0>2}-{:0>2}", month.to_string(), day.to_string()),
        None => format!("{year}-{:0>2}", month.to_string()),
    })
}

fn notice(update: &RawUpdate) -> Notice {
    let label = update.label.as_deref().or(update.kind.as_deref()).unwrap_or("");
    let first = update.updated.as_ref().and_then(|u| u.parts.as_ref()).and_then(|p| p.first());
    let retraction_watch = update.source.as_deref() == Some("retraction-watch");
    Notice {
        kind: notice_kind(update.kind.as_deref().unwrap_or("")).to_owned(),
        label: js::head(js::trim(label), 80).to_owned(),
        doi: update.doi.as_deref().filter(|d| !d.is_empty()).map(|d| js::trim(d).to_lowercase()),
        date: first.and_then(|parts| iso(parts)),
        source: if retraction_watch { "retraction-watch" } else { "publisher" }.to_owned(),
    }
}

/// The notices in date order, one for each kind, DOI and day; Retraction Watch's over the publisher's.
fn listed(updates: Option<&[RawUpdate]>, most: usize) -> Vec<Notice> {
    let mut seen: HashMap<(String, Option<String>, Option<String>), usize> = HashMap::new();
    let mut list: Vec<Notice> = Vec::new();
    for n in updates.unwrap_or_default().iter().map(notice) {
        let key = (n.kind.clone(), n.doi.clone(), n.date.clone());
        match seen.get(&key) {
            Some(&at) => {
                if list[at].source == "publisher" && n.source == "retraction-watch" {
                    list[at] = n;
                }
            }
            None => {
                seen.insert(key, list.len());
                list.push(n);
            }
        }
    }
    list.sort_by(|a, b| a.date.cmp(&b.date).then_with(|| rank(&a.kind).cmp(&rank(&b.kind))));
    list.truncate(most);
    list
}

fn answer(record: Option<&Record>, doi: &str, read_at: &str) -> Notices {
    Notices {
        doi: doi.to_lowercase(),
        in_crossref: record.is_some(),
        notices: listed(record.and_then(|r| r.updated_by.as_deref()), 40),
        notice_for: listed(record.and_then(|r| r.update_to.as_deref()), 20),
        read_at: read_at.to_owned(),
    }
}

/// `bannerGroup`: the most severe banner the notices call for.
pub fn banner(notices: &[Notice]) -> Option<&'static str> {
    let reinstated = notices.iter().filter(|n| n.kind == "reinstatement").filter_map(|n| n.date.as_deref()).max();
    let best = notices.iter().map(|n| {
        let rank = rank(&n.kind);
        let undone = rank == 0 && reinstated.is_some_and(|r| n.date.as_deref().is_some_and(|d| !d.is_empty() && d < r));
        if undone { 3 } else { rank }
    });
    best.min().and_then(|rank| ["withdrawn", "concern", "corrected"].get(usize::from(rank)).copied())
}

/// One DOI's notices. A DOI Crossref does not hold is an answer too.
pub async fn notices(app: &App, doi: &str) -> Result<Notices, SourceError> {
    #[derive(Deserialize)]
    struct One {
        message: Option<Record>,
    }
    let record = match doi_path(doi) {
        Some(path) => {
            ask::<One>(app, &format!("/works/{path}"), &[], &SINGLE, SINGLE_WAIT).await?.and_then(|one| one.message)
        }
        None => None,
    };
    Ok(answer(record.as_ref(), doi, &js::At::now().to_string()))
}

async fn batch(app: &App, dois: &[String]) -> Result<HashMap<String, Record>, SourceError> {
    #[derive(Deserialize)]
    struct Items {
        items: Option<Vec<Record>>,
    }
    #[derive(Deserialize)]
    struct Many {
        message: Option<Items>,
    }
    let params = [
        ("filter", dois.iter().map(|d| format!("doi:{d}")).collect::<Vec<_>>().join(",")),
        ("select", "DOI,updated-by,update-to".to_owned()),
        ("rows", dois.len().to_string()),
    ];
    let found: Option<Many> = ask(app, "/works", &params, &LIST, LIST_WAIT).await?;
    let items = found.and_then(|m| m.message).and_then(|m| m.items).unwrap_or_default();
    Ok(items.into_iter().filter_map(|r| Some((norm_doi(r.doi.as_deref()?)?, r))).collect())
}

/// `readNotices`: at most 8 calls, in lists of 50. A DOI that could not be asked is not in the answer.
pub async fn read_notices(app: &App, dois: &[String], read_at: &str) -> HashMap<String, Notices> {
    let mut out = HashMap::new();
    let mut calls = 0;
    // A comma would split the list's filter, so such a DOI is asked singly.
    let (single, listed): (Vec<String>, Vec<String>) = dois.iter().cloned().partition(|d| d.contains(','));
    let mut waiting: VecDeque<Vec<String>> = listed.chunks(50).map(<[String]>::to_vec).collect();
    while let Some(dois) = waiting.pop_front() {
        if calls >= 8 {
            break;
        }
        calls += 1;
        match batch(app, &dois).await {
            Ok(found) => {
                for doi in dois {
                    let notices = answer(found.get(&doi), &doi, read_at);
                    out.insert(doi, notices);
                }
            }
            Err(error) if error.status == 400 && dois.len() > 10 => {
                for small in dois.chunks(10).rev() {
                    waiting.push_front(small.to_vec());
                }
            }
            Err(_) => {}
        }
    }
    for doi in single {
        if calls >= 8 {
            break;
        }
        calls += 1;
        if let Ok(mut found) = notices(app, &doi).await {
            found.read_at = read_at.to_owned();
            out.insert(doi, found);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_dois_and_builds_paths() {
        assert_eq!(norm_doi(" https://doi.org/10.1000/ABC). "), Some("10.1000/abc".into()));
        assert_eq!(doi_path("10.1000/a?b#c"), Some("10.1000/a%3Fb%23c".into()));
        assert_eq!(doi_path("10.1000/x/../works"), None);
        assert_eq!(norm_doi("10.1/x"), None);
    }

    #[test]
    fn folds_and_ranks_notices() {
        let record: Record = serde_json::from_str(
            r#"{"updated-by":[
                {"DOI":"10.1/R","type":"retraction","source":"publisher","updated":{"date-parts":[[2020,3,1]]}},
                {"DOI":"10.1/r","type":"Retraction","source":"retraction-watch","updated":{"date-parts":[[2020,3,1]]}},
                {"type":"correction","updated":{"date-parts":[[2019]]}},
                {"type":"reinstatement","updated":{"date-parts":[[2021,1]]}}]}"#,
        )
        .unwrap();
        let found = answer(Some(&record), "10.1000/x", "now");
        assert_eq!(found.notices.len(), 3);
        assert_eq!(found.notices[1].source, "retraction-watch");
        assert_eq!(found.notices[1].date.as_deref(), Some("2020-03-01"));
        assert_eq!(banner(&found.notices), Some("corrected"));
    }
}
