//! /rmh-research/paper/:paperId and /rmh-research/paper/doi/*doi (`WorkPage.tsx`, `RecordChecks.tsx`,
//! `NeighboursPanel.tsx`, `SaveControl.tsx`): one paper as a record sheet. The record and Crossref's notices are drawn
//! here; the citation lists, the years and the related papers each cost the site's OpenAlex allowance, so the browser
//! asks their parts when the reader reaches them. An address React answers by sending the reader on (an old title, a
//! DOI OpenAlex knows by its own id) is left to it.

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::{Value, json};

use super::types::Work;
use super::{Held, Sheet, cite, frame, kit, words};
use crate::address::{Address, href};
use crate::calc::research::ids::is_work_address;
use crate::calc::research::{author_href, fields, paper_href, reader_href, search_for};
use crate::dates::{Day, Moment};
use crate::i18n::{Locale, T};
use crate::pages::{Answers, Drawn, Head, Image, Said, drawn};
use crate::viewer::use_user;

/// `RESEARCH_CARD_VERSION` (`lib/og/static-card-index.ts`).
const CARD: &str = "rr-2";

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
struct Topic {
    id: String,
    name: String,
    field: Option<super::types::FieldRef>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default, rename_all = "camelCase")]
struct Biblio {
    volume: Option<String>,
    issue: Option<String>,
    first_page: Option<String>,
    last_page: Option<String>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default, rename_all = "camelCase")]
struct Copy {
    host: Option<String>,
    version: Option<String>,
    licence: Option<String>,
    landing_url: Option<String>,
    pdf_url: Option<String>,
    free: bool,
    reusable: bool,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
struct Version {
    id: String,
    kind: String,
    source: String,
    venue: Option<String>,
    year: Option<i64>,
    doi: Option<String>,
    url: Option<String>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default, rename_all = "camelCase")]
struct Provenance {
    record: String,
    r#abstract: Option<String>,
    cited_by: Option<String>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
struct YearCount {
    year: i64,
    count: i64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Full {
    #[serde(flatten)]
    work: Work,
    r#abstract: Option<String>,
    topics: Vec<Topic>,
    keywords: Vec<String>,
    biblio: Biblio,
    publisher: Option<String>,
    cites_by_year: Vec<YearCount>,
    reference_count: i64,
    versions: Vec<Version>,
    copies: Vec<Copy>,
    provenance: Option<Provenance>,
    cited_by_source: Option<String>,
}

#[derive(Deserialize, Default)]
struct WorkAnswer {
    work: Value,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
struct Notice {
    kind: String,
    label: String,
    doi: Option<String>,
    date: Option<String>,
    source: String,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Notices {
    in_crossref: bool,
    notices: Vec<Notice>,
    notice_for: Vec<Notice>,
    read_at: String,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct SavedItem {
    status: String,
    tags: Vec<String>,
    note: String,
    last_page: Option<i64>,
    highlights: i64,
}

#[derive(Deserialize)]
struct Saved {
    item: Option<SavedItem>,
}

/// The address the page is at, as the API takes it.
fn address_of(at: &Address) -> String {
    let doi = at.param("doi").trim_matches('/');
    if doi.is_empty() { at.param("paperId").to_owned() } else { ["doi:", &doi.to_lowercase()].concat() }
}

/// A paper kept by the account is addressed `W…` or `pmid:…` (`isSavedWorkId`).
fn savable(id: &str) -> bool {
    let digits =
        |s: &str, least: usize, most: usize| (least..=most).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit());
    id.strip_prefix(['W', 'w']).is_some_and(|d| digits(d, 2, 12))
        || id.strip_prefix("pmid:").is_some_and(|d| digits(d, 1, 9))
}

pub fn asks(at: &Address) -> Vec<String> {
    let id = address_of(at);
    if !is_work_address(&id) {
        return Vec::new();
    }
    vec![href("/api/research/work", &[("id", Some(&id))])]
}

pub fn member_asks(at: &Address) -> Vec<String> {
    let id = address_of(at);
    if !savable(&id) {
        return Vec::new();
    }
    vec![href("/api/research/library/item", &[("id", Some(&id))])]
}

/// Crossref's notices, which only the paper's DOI can ask for.
pub fn then(_: &Address, answers: &Answers) -> Vec<String> {
    let Some(answer) = answers.0.first().filter(|a| a.status == 200) else { return Vec::new() };
    let doi = serde_json::from_slice::<Value>(&answer.body)
        .ok()
        .and_then(|v| v["work"]["ids"]["doi"].as_str().map(str::to_owned));
    doi.map(|doi| vec![href("/api/research/work/notices", &[("doi", Some(&doi))])]).unwrap_or_default()
}

/// What Crossref's answer says, or that it did not answer.
enum Checked {
    NoDoi,
    Down,
    Read(Notices),
}

fn upper(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

fn kind_word(t: T, n: &Notice) -> String {
    match n.kind.as_str() {
        "retraction" => t.s("rr-nc-kind-retraction", "Retraction"),
        "partial-retraction" => t.s("rr-nc-kind-partial", "Partial retraction"),
        "withdrawal" => t.s("rr-nc-kind-withdrawal", "Withdrawal"),
        "removal" => t.s("rr-nc-kind-removal", "Removal"),
        "expression-of-concern" => t.s("rr-nc-kind-concern", "Expression of concern"),
        "correction" => t.s("rr-nc-kind-correction", "Correction"),
        "erratum" => t.s("rr-nc-kind-erratum", "Erratum"),
        "addendum" => t.s("rr-nc-kind-addendum", "Addendum"),
        "reinstatement" => t.s("rr-nc-kind-reinstatement", "Reinstatement"),
        "new-version" => t.s("rr-nc-kind-new-version", "New version"),
        _ if !n.label.is_empty() => return n.label.clone(),
        _ => t.s("rr-nc-kind-other", "Notice"),
    }
    .to_owned()
}

/// Withdrawn before concern before corrected; a withdrawal older than a reinstatement no longer counts
/// (`bannerGroup`).
fn banner_group(notices: &[Notice]) -> Option<&'static str> {
    let reinstated = notices.iter().filter(|n| n.kind == "reinstatement").filter_map(|n| n.date.as_deref()).max();
    notices
        .iter()
        .filter_map(|n| match n.kind.as_str() {
            "retraction" | "partial-retraction" | "withdrawal" | "removal" => {
                let undone = matches!((reinstated, n.date.as_deref()), (Some(r), Some(d)) if d < r);
                (!undone).then_some((0, "withdrawn"))
            }
            "expression-of-concern" => Some((1, "concern")),
            "correction" | "erratum" | "addendum" => Some((2, "corrected")),
            _ => None,
        })
        .min()
        .map(|g| g.1)
}

fn day(date: &str) -> String {
    let full = match date.len() {
        4 => return date.to_owned(),
        7 => [date, "-01T00:00:00Z"].concat(),
        10 => [date, "T00:00:00Z"].concat(),
        _ => date.to_owned(),
    };
    let form = if date.len() == 7 { Day::Month } else { Day::Long };
    Moment::read(&full).map_or_else(|| date.to_owned(), |m| m.day(form))
}

fn by(t: T, n: &Notice) -> &'static str {
    if n.source == "retraction-watch" {
        t.s("rr-nc-by-rw", "Recorded by Retraction Watch, via Crossref")
    } else {
        t.s("rr-nc-by-publisher", "Deposited by the publisher in Crossref")
    }
}

/// The stamp a group of notices puts on the paper: its word, and whether it is the red one.
fn notice_stamp(t: T, group: Option<&str>, retracted: bool) -> Option<(&'static str, bool)> {
    match group {
        Some("withdrawn") => Some((t.s("rr-row-retracted", "Retracted"), true)),
        None if retracted => Some((t.s("rr-row-retracted", "Retracted"), true)),
        Some("concern") => Some((t.s("pp-nc-stamp-concern", "Concern"), true)),
        Some(_) => Some((t.s("pp-nc-stamp-corrected", "Corrected"), false)),
        None => None,
    }
}

/// The Notice part: the banner, then each notice. None when there is none.
fn notice_part(t: T, checked: &Checked, retracted: bool) -> Option<impl IntoView + use<>> {
    let empty = Notices::default();
    let data = match checked {
        Checked::Read(data) => data,
        _ => &empty,
    };
    let read = matches!(checked, Checked::Read(_));
    if !retracted && data.notices.is_empty() && data.notice_for.is_empty() {
        return None;
    }
    let group = banner_group(&data.notices);
    let banner = notice_stamp(t, group, retracted).map(|(word, alert)| {
        let line = match group {
            Some("withdrawn") => t.s("rr-nc-banner-withdrawn", "This paper has been retracted or withdrawn."),
            None if retracted => t.s("rr-nc-banner-withdrawn", "This paper has been retracted or withdrawn."),
            Some("concern") => {
                t.s("rr-nc-banner-concern", "An expression of concern has been published about this paper.")
            }
            _ => t.s("rr-nc-banner-corrected", "This paper has a published correction."),
        };
        let from = if read && retracted && data.notices.is_empty() {
            t.s("rr-nc-flag-only", "OpenAlex marks this paper as retracted. Crossref holds no notice for it.")
        } else if group.is_none() && retracted {
            t.s("rr-nc-flag-openalex", "According to OpenAlex.")
        } else if data.notices.iter().any(|n| n.source == "retraction-watch") {
            t.s("rr-nc-by-rw", "Recorded by Retraction Watch, via Crossref")
        } else {
            t.s("rr-nc-by-publisher", "Deposited by the publisher in Crossref")
        };
        kit::notice(Some(word), alert, view! { <p><strong>{line}</strong></p><p>{from}</p> })
    });
    let about = (!data.notice_for.is_empty()).then(|| {
        view! {
            <ul class="pp-rows">
                {data
                    .notice_for
                    .iter()
                    .map(|n| view! {
                        <li>
                            <p>
                                <strong>{kind_word(t, n)}</strong>" "
                                {t.s("rr-nc-is-notice", "This record is a notice about")}" "
                                {n.doi.clone().map(|doi| {
                                    paper_href(&["doi:", &doi].concat(), None).map(|to| kit::act(to, doi, false))
                                })}
                            </p>
                        </li>
                    })
                    .collect_view()}
            </ul>
        }
    });
    let list = (!data.notices.is_empty()).then(|| {
        view! {
            <ul class="pp-rows">
                {data
                    .notices
                    .iter()
                    .map(|n| view! {
                        <li>
                            <p>
                                <strong>{kind_word(t, n)}</strong>
                                {n.date.as_deref().map(|d| view! { <span class="pp-wk-typed">{day(d)}</span> })}
                            </p>
                            <p class="pp-wk-note">{by(t, n)}</p>
                            {n.doi.as_ref().map(|doi| kit::out(["https://doi.org/", doi].concat(), t.s("rr-nc-read", "Read the notice")))}
                        </li>
                    })
                    .collect_view()}
            </ul>
        }
    });
    let when = read.then(|| {
        let date = day(data.read_at.get(..10).unwrap_or_default());
        view! {
            <p class="pp-wk-note">
                {t.with("rr-nc-checked", "Checked on {{date}}.", &[("date", &date)]).into_owned()}" "
                {t.s("rr-nc-credit", "Retraction data from Retraction Watch, through Crossref.")}
            </p>
        }
    });
    Some(kit::part(t.s("pp-wk-part-notice", "Notice"), "notice", false, view! { {banner}{about}{list}{when} }))
}

/// The Record's "Notices" row for a paper with no notice: what was and was not checked.
fn notice_row(t: T, checked: &Checked, retracted: bool) -> Option<(String, AnyView)> {
    let said = match checked {
        Checked::NoDoi => {
            t.s("rr-nc-no-doi", "This paper has no DOI, so Crossref cannot be asked about notices.").into_any()
        }
        Checked::Down => {
            let here = use_context::<Address>().map(|a| a.whole()).unwrap_or_default();
            view! {
                <span role="alert">
                    {t.s("rr-nc-down", "Crossref did not answer, so notices were not checked.")}" "
                    <a class="pp-act" href=here data-no-ahead="">{t.s("rr-retry", "Try again")}</a>
                </span>
            }
            .into_any()
        }
        Checked::Read(data) if retracted || !data.notices.is_empty() || !data.notice_for.is_empty() => return None,
        Checked::Read(data) if !data.in_crossref => t
            .s(
                "rr-nc-not-in-crossref",
                "Crossref does not hold this DOI. It may be registered elsewhere, such as DataCite.",
            )
            .into_any(),
        Checked::Read(_) => t
            .s("rr-nc-none", "No notice is recorded in Crossref or Retraction Watch. That is not proof none exists.")
            .into_any(),
    };
    Some((t.s("rr-nc-title", "Notices").to_owned(), said))
}

fn licence_word(t: T, licence: Option<&str>) -> String {
    match licence.filter(|l| !l.is_empty()) {
        None => t.s("rr-cpy-licence-none", "No licence stated").to_owned(),
        Some("publisher-specific-oa" | "other-oa") => t.s("rr-cpy-licence-own", "The publisher's own terms").to_owned(),
        Some("public-domain") => t.s("rr-cpy-licence-pd", "Public domain").to_owned(),
        Some(other) => {
            let up = other.to_uppercase();
            up.strip_prefix("CC-").map_or_else(|| up.clone(), |rest| ["CC ", rest].concat())
        }
    }
}

/// Every copy OpenAlex lists, when there is more than one, and the versions the copies do not hold.
fn copies(t: T, full: &Full) -> Option<AnyView> {
    let work = &full.work;
    let many = full.copies.len() >= 2;
    let listed: Vec<&str> =
        full.copies.iter().flat_map(|c| [c.landing_url.as_deref(), c.pdf_url.as_deref()]).flatten().collect();
    let versions: Vec<&Version> = full
        .versions
        .iter()
        .filter(|v| !many || !v.id.is_empty() || v.url.as_deref().is_none_or(|u| !listed.contains(&u)))
        .collect();
    if !many && versions.is_empty() {
        return None;
    }
    let rows = many.then(|| {
        view! {
            <ul class="pp-wk-copies">
                {full
                    .copies
                    .iter()
                    .map(|c| {
                        let version = match c.version.as_deref() {
                            Some("submitted") => t.s("rr-cpy-submitted", "Submitted version (preprint)"),
                            Some("accepted") => t.s("rr-cpy-accepted", "Accepted manuscript"),
                            Some("published") => t.s("rr-cpy-published", "Published version"),
                            _ => t.s("rr-cpy-version-unstated", "Version not stated"),
                        };
                        let host = c.host.clone().unwrap_or_else(|| t.s("rr-cpy-host-unnamed", "Host not named").to_owned());
                        let host = match c.landing_url.clone().or_else(|| c.pdf_url.clone()) {
                            Some(to) => kit::out(to, host),
                            None => view! { <span>{host}</span> }.into_any(),
                        };
                        let free = if c.free {
                            t.s("rr-cpy-free", "Free to read")
                        } else {
                            t.s("rr-cpy-not-free", "Not listed as free to read")
                        };
                        let here = (c.reusable && work.locations.readable)
                            .then(|| reader_href(&work.id))
                            .flatten()
                            .map(|to| kit::act(to, t.s("pp-cpy-read-here", "Read here"), false));
                        view! {
                            <li>
                                <span class="pp-wk-typed">{version}</span>
                                {host}
                                <span class="pp-wk-note">{free}" · "{licence_word(t, c.licence.as_deref())}</span>
                                {here}
                            </li>
                        }
                    })
                    .collect_view()}
            </ul>
        }
    });
    let versions = (!versions.is_empty()).then(|| {
        view! {
            <ul class="pp-wk-copies">
                {versions
                    .into_iter()
                    .map(|v| {
                        let kind = match v.kind.as_str() {
                            "preprint" => t.s("rr-wk-version-preprint", "Preprint").to_owned(),
                            "published" => t.s("rr-wk-version-published", "Published").to_owned(),
                            _ => kit::source_name(&v.source).to_owned(),
                        };
                        let landing = v.url.clone().or_else(|| v.doi.as_ref().map(|d| ["https://doi.org/", d].concat()));
                        let venue = v.venue.clone().unwrap_or_else(|| kit::source_name(&v.source).to_owned());
                        let said = v.year.map_or_else(|| venue.clone(), |y| [venue.as_str(), ", ", &y.to_string()].concat());
                        let said = match paper_href(&v.id, landing.as_deref()) {
                            Some(to) => kit::act(to, said, false),
                            None => view! { <span>{said}</span> }.into_any(),
                        };
                        view! { <li><span class="pp-wk-typed">{kind}</span>{said}</li> }
                    })
                    .collect_view()}
            </ul>
        }
    });
    Some(view! { {rows}{versions} }.into_any())
}

fn id_link(value: &str, to: String) -> AnyView {
    view! {
        <a class="pp-wk-link" href=to target="_blank" rel="noopener noreferrer"><bdi dir="ltr">{value.to_owned()}</bdi></a>
    }
    .into_any()
}

/// The Record: identifiers, kind, field, topics, keywords, counts, licence, copies, notices.
fn record(t: T, full: &Full, checked: &Checked, member: bool) -> impl IntoView + use<> {
    let work = &full.work;
    let ids = &work.ids;
    let mut rows = Vec::new();
    let mut identifier = |label: &str, value: &Option<String>, base: &str, end: &str| {
        if let Some(v) = value.as_ref().filter(|v| !v.is_empty()) {
            rows.push(kit::Fact {
                label: label.to_owned(),
                value: id_link(v, [base, v, end].concat()),
                copy: Some(v.clone()),
                typed: true,
            });
        }
    };
    identifier("DOI", &ids.doi, "https://doi.org/", "");
    identifier("PMID", &ids.pmid, "https://pubmed.ncbi.nlm.nih.gov/", "/");
    identifier("PMCID", &ids.pmcid, "https://www.ncbi.nlm.nih.gov/pmc/articles/", "/");
    identifier("arXiv", &ids.arxiv, "https://arxiv.org/abs/", "");
    identifier("OpenAlex", &ids.openalex, "https://openalex.org/", "");
    let mut plain =
        |label: &str, value: AnyView| rows.push(kit::Fact { label: label.to_owned(), value, copy: None, typed: false });
    if let Some(kind) = work.kind_of.as_ref().filter(|k| !k.is_empty()) {
        plain(t.s("pp-wk-type", "Type"), upper(&kind.replace('-', " ")).into_any());
    }
    let field = work.field.as_ref().or_else(|| full.topics.first().and_then(|t| t.field.as_ref()));
    if let Some((field, slug)) = field.and_then(|f| Some((f, fields::slug_of(f.id)?))) {
        let name = kit::field_name(t, field.id, &field.name);
        plain(t.s("pp-wk-field", "Field"), kit::act(fields::href(slug), view! { <bdi>{name}</bdi> }, false));
    }
    if !full.topics.is_empty() {
        let list = view! {
            <ul class="pp-wk-topics">
                {full
                    .topics
                    .iter()
                    .take(4)
                    .map(|topic| {
                        let kept = member
                            && topic.id.strip_prefix('T').is_some_and(|d| (1..=6).contains(&d.len()) && d.bytes().all(|b| b.is_ascii_digit()));
                        let name = topic.name.clone();
                        view! {
                            <li>
                                {kit::act(search_for(&name), view! { <bdi dir="auto">{name.clone()}</bdi> }, false)}
                                {kept.then(|| kit::act(
                                    href("/rmh-research/topics", &[("pick", Some(&topic.id))]),
                                    t.s("pp-wk-topic-papers", "Papers in this topic"),
                                    false,
                                ))}
                            </li>
                        }
                    })
                    .collect_view()}
            </ul>
        };
        plain(t.s("pp-wk-topics", "Topics"), list.into_any());
    }
    if !full.keywords.is_empty() {
        let list = view! {
            <ul class="pp-wk-keywords">
                {full
                    .keywords
                    .iter()
                    .take(8)
                    .map(|k| view! { <li>{kit::act(search_for(k), view! { <bdi dir="auto">{k.clone()}</bdi> }, false)}</li> })
                    .collect_view()}
            </ul>
        };
        plain(t.s("pp-wk-keywords", "Keywords"), list.into_any());
    }
    // Each count with who counted it.
    let mut counts: Vec<(i64, String)> = Vec::new();
    let provenance_oc = work_oc(full);
    let source = full.cited_by_source.as_deref().filter(|s| *s != "opencitations").unwrap_or(&work.source);
    if work.source == "openalex" || full.cited_by_source.is_some() || provenance_oc {
        let said = if provenance_oc {
            t.s("rr-wk-wit-oc", "counted by OpenCitations").to_owned()
        } else {
            t.with("rr-wk-wit-record", "on its {{source}} record", &[("source", &kit::source_name(source))])
                .into_owned()
        };
        counts.push((work.cited_by, said));
    }
    if work.source == "openalex" && !full.cites_by_year.is_empty() {
        counts
            .push((full.cites_by_year.iter().map(|y| y.count).sum(), t.s("rr-wk-wit-c", "summed by year").to_owned()));
    }
    if !counts.is_empty() {
        let list = view! {
            <ul class="pp-wk-counts">
                {counts.into_iter().map(|(n, who)| view! { <li><span class="pp-wk-typed">{kit::fig(n)}</span>" "{who}</li> }).collect_view()}
            </ul>
        };
        plain(t.s("pp-wk-cited-by", "Cited by"), list.into_any());
    }
    if let Some(copy) = full.copies.iter().find(|c| c.free && c.licence.as_deref().is_some_and(|l| !l.is_empty())) {
        plain(t.s("pp-wk-licence", "Licence"), licence_word(t, copy.licence.as_deref()).into_any());
    }
    if let Some(copies) = copies(t, full) {
        plain(t.s("pp-wk-copies", "Other copies and versions"), copies);
    }
    if let Some((label, value)) = notice_row(t, checked, work.retracted) {
        plain(&label, value);
    }
    kit::facts(rows)
}

fn work_oc(full: &Full) -> bool {
    full.cited_by_source.as_deref() == Some("opencitations")
        || full.provenance.as_ref().and_then(|p| p.cited_by.as_deref()) == Some("opencitations")
}

/// The sources named beside the record (`SourceCredits`).
fn credits(t: T, full: &Full) -> impl IntoView + use<> {
    let work = &full.work;
    let arxiv = work.ids.arxiv.is_some();
    let mut all: Vec<String> = vec![work.source.clone()];
    let mut named: Vec<String> = Vec::new();
    let mut lines: Vec<AnyView> = Vec::new();
    let mut line = |key: &str, english: &'static str, id: &str| {
        let said = t.with(key, english, &[("source", &"\u{e000}")]).into_owned();
        named.push(id.to_owned());
        lines.push(view! { <p>{kit::linkify(&said, vec![kit::source_link(id).into_any()])}</p> }.into_any());
    };
    if let Some(p) = &full.provenance {
        line("rr-wk-record-from", "Record from {{source}}.", &p.record);
        if let Some(from) = &p.r#abstract {
            line("rr-wk-abstract-from", "Abstract from {{source}}.", from);
        }
        if let Some(from) = &p.cited_by {
            line("rr-wk-cites-from", "Citation count from {{source}}.", from);
        }
    }
    all.extend(named.iter().cloned());
    if arxiv {
        all.push("arxiv".to_owned());
    }
    let mut rest: Vec<String> = Vec::new();
    for id in &all {
        let wanted = full.provenance.is_none() || (!named.contains(id) && id != "arxiv");
        if wanted && !rest.contains(id) {
            rest.push(id.clone());
        }
    }
    let data = (!rest.is_empty()).then(|| {
        let marks = match rest.len() {
            1 => "\u{e000}".to_owned(),
            n => [vec!["\u{e000}"; n - 1].join(", "), t.s("rr-and", "and").to_owned(), "\u{e000}".to_owned()].join(" "),
        };
        let said = t.with("rr-credit-data", "Data from {{list}}.", &[("list", &marks)]).into_owned();
        let links = rest.iter().map(|id| kit::source_link(id).into_any()).collect();
        view! { <p>{kit::linkify(&said, links)}</p> }
    });
    view! {
        <div class="pp-wk-sources">
            {lines}
            {data}
            {kit::required_credits(all.iter().any(|s| s == "pubmed"), all.iter().any(|s| s == "arxiv"))}
        </div>
    }
}

/// The paper's citation record (`toCiteRecord`), which a browser keep holds so it cites with no request.
fn cite_record(full: &Full) -> Value {
    let work = &full.work;
    let authors: Vec<&str> = work.authors.iter().map(|a| a.name.trim()).filter(|n| !n.is_empty()).collect();
    let doi = work.ids.doi.as_deref().filter(|d| !d.is_empty());
    json!({
        "id": work.id,
        "title": work.title,
        "authors": authors.iter().take(100).collect::<Vec<_>>(),
        "moreAuthors": work.more_authors || authors.len() > 100,
        "year": work.year,
        "date": work.date,
        "type": work.kind_of,
        "venue": work.venue,
        "publisher": full.publisher,
        "biblio": {
            "volume": full.biblio.volume, "issue": full.biblio.issue,
            "firstPage": full.biblio.first_page, "lastPage": full.biblio.last_page,
        },
        "ids": {
            "openalex": work.ids.openalex, "doi": work.ids.doi, "pmid": work.ids.pmid,
            "pmcid": work.ids.pmcid, "arxiv": work.ids.arxiv,
        },
        "url": doi.map_or_else(|| work.locations.landing_url.clone(), |d| Some(["https://doi.org/", d].concat())),
    })
}

/// Keep: one press keeps the paper, a second takes it out (`browser/research/keep.rs`).
fn keep(t: T, id: &str, record: &Value, item: Option<&SavedItem>, member: bool) -> impl IntoView + use<> {
    let kept = item.is_some();
    view! {
        <span style="display:inline-flex;flex-wrap:wrap;align-items:center;column-gap:12px" data-rr-keeper="">
            <label class="pp-check">
                <input
                    type="checkbox"
                    class="pp-check-input"
                    checked=kept
                    data-rr-keep=id.to_owned()
                    data-rec=record.to_string()
                    data-highlights=item.map_or(0, |i| i.highlights).to_string()
                    data-kept-word=t.s("rr-keep-kept-word", "Kept")
                    data-keep-word=t.s("rr-keep", "Keep")
                    data-kept=t.s("rr-keep-kept", "Kept.")
                    data-unkept=t.s("rr-keep-unkept", "Taken out of your library.")
                    data-kept-here=t.s("rr-keep-kept-here", "Kept in this browser.")
                    data-dropped=t.s("rr-keep-dropped-here", "Taken out of this browser.")
                    data-full=t.s("rr-keep-full-here", "This browser holds 200 papers. Sign in to keep more.")
                    data-blocked=t.s("rr-keep-blocked-here", "This browser does not allow keeping. Sign in to keep it.")
                    data-failed=t.s("rr-keep-failed", "That was not kept. Try again.")
                />
                <span class="pp-check-box" aria-hidden="true"></span>
                <span class="pp-check-text">{if kept { t.s("rr-keep-kept-word", "Kept") } else { t.s("rr-keep", "Keep") }}</span>
            </label>
            {(!member).then(|| view! { <small style="font:var(--pp-t-data);color:var(--pp-ink2)">{t.s("rr-keep-here-small", "in this browser")}</small> })}
            <span role="alert" style="font:var(--pp-t-small);color:var(--pp-stamp)" data-rr-keep-trouble=""></span>
            <span class="pp-vh" role="status" aria-live="polite" data-rr-keep-said=""></span>
        </span>
    }
}

/// "Your copy": how far along, tags, a note and taking it out, for the account's paper or the browser's.
fn shelf(t: T, item: Option<&SavedItem>, member: bool) -> impl IntoView + use<> {
    let status = item.map_or("to_read", |i| i.status.as_str()).to_owned();
    let tags = item.map(|i| i.tags.clone()).unwrap_or_default();
    let note = item.map(|i| i.note.clone()).unwrap_or_default();
    let names = [
        ("to_read", t.s("rr-lib-to-read", "To read")),
        ("reading", t.s("rr-lib-reading", "Reading")),
        ("done", t.s("rr-keep-done", "Done")),
    ];
    let far = t.s("rr-save-status", "How far along");
    let takeout = |n: i64| {
        t.count(
            "rr-keep-takeout-q",
            "Take this paper and its highlight out of your library?",
            "Take this paper and its {{count}} highlights out of your library?",
            usize::try_from(n).unwrap_or(0),
        )
        .into_owned()
    };
    let highlights = item.map_or(0, |i| i.highlights);
    let here = use_context::<Address>().map(|a| a.whole()).unwrap_or_default();
    let sign_in = href("/login", &[("callbackURL", Some(&here))]);
    view! {
        <div
            data-rr-shelf=""
            data-saved=t.s("rr-save-kept", "Saved.")
            data-failed=t.s("rr-save-failed", "That did not save. Try again.")
            data-kept-here=t.s("rr-keep-kept-here", "Kept in this browser.")
            data-takeout-failed=t.s("rr-keep-takeout-failed", "It was not taken out. Try again.")
            style="display:grid;row-gap:16px;min-inline-size:0"
        >
            <fieldset class="pp-choice" data-layout="row">
                <legend class="pp-choice-legend">{far}</legend>
                <div class="pp-choice-items" role="radiogroup" aria-label=far>
                    {names
                        .into_iter()
                        .map(|(value, name)| view! {
                            <label class="pp-choice-item">
                                <input type="radio" name="rr-shelf-status" value=value checked={value == status} />
                                <span class="pp-choice-mark" aria-hidden="true"></span>
                                <span class="pp-choice-text">{name}</span>
                            </label>
                        })
                        .collect_view()}
                </div>
            </fieldset>
            <div style="display:grid;row-gap:12px">
                <div role="group" aria-label=t.s("rr-save-tags", "Tags") style="display:flex;flex-wrap:wrap;column-gap:20px" data-rr-tags="">
                    {tags
                        .into_iter()
                        .map(|tag| view! {
                            <label class="pp-check">
                                <input type="checkbox" class="pp-check-input" checked=true data-rr-tag=tag.clone() />
                                <span class="pp-check-box" aria-hidden="true"></span>
                                <span class="pp-check-text"><bdi dir="auto">{tag}</bdi></span>
                            </label>
                        })
                        .collect_view()}
                </div>
                <div class="pp-field">
                    <label class="pp-field-label" for="rr-shelf-tag">{t.s("pp-save-add-tag", "Add a tag")}</label>
                    <input id="rr-shelf-tag" class="pp-field-input" type="text" maxlength="40" autocomplete="off" data-rr-add-tag="" />
                </div>
            </div>
            <div class="pp-field">
                <label class="pp-field-label" for="rr-shelf-note">{t.s("rr-save-note", "Note")}</label>
                <textarea
                    id="rr-shelf-note"
                    class="pp-field-input"
                    maxlength="4000"
                    placeholder=t.s("rr-save-note-hint", "What this paper is for, what to check, where it disagrees.")
                    data-rr-note=""
                >
                    {note}
                </textarea>
            </div>
            <div style="display:flex;flex-wrap:wrap;align-items:center;column-gap:28px">
                <button type="button" class="pp-act" data-tone="stamp" data-rr-take-out="">{t.s("rr-keep-take-out", "Take it out")}</button>
                {kit::act(
                    "/rmh-research/library".to_owned(),
                    if member { t.s("rr-save-open-library", "Open your library") } else { t.s("rr-keep-open-kept", "Open your keeps") },
                    false,
                )}
            </div>
            <p style="font:var(--pp-t-small);color:var(--pp-ink2)" role="status" aria-live="polite" data-rr-shelf-said=""></p>
            <div class="pp-confirm" data-rr-confirm="" hidden>
                <div class="pp-confirm-sheet" role="alertdialog" aria-modal="true" aria-labelledby="rr-takeout-q">
                    <p id="rr-takeout-q" class="pp-confirm-title">{takeout(highlights)}</p>
                    <div class="pp-confirm-acts">
                        <button type="button" class="pp-act" data-rr-leave="">{t.s("rr-keep-leave-it", "Leave it")}</button>
                        <button type="button" class="pp-act" data-tone="stamp" data-primary="" data-rr-take="">{t.s("rr-keep-take-out", "Take it out")}</button>
                    </div>
                </div>
            </div>
        </div>
        {(!member).then(|| kit::act(sign_in, t.s("rr-keep-signin-line", "Sign in to keep them everywhere."), false))}
    }
}

/// A part the browser fills in when the reader reaches it. `held` asks first whether the day's allowance is low.
fn later(ask: String, costs: bool, button: &'static str) -> impl IntoView + use<> {
    view! {
        <div data-rr-load=ask data-rr-costs=costs.then_some("")>
            {costs.then(|| view! { <button type="button" class="pp-act" data-rr-ask-load="" hidden>{button}</button> })}
            <div data-rr-slot="">{kit::loading(4, None)}</div>
        </div>
    }
}

fn head(at: &Address, full: &Full) -> Head {
    let work = &full.work;
    let id = address_of(at);
    let path = ["/rmh-research/paper/", &id].concat();
    let names: Vec<&str> = work.authors.iter().map(|a| a.name.as_str()).collect();
    let byline = if names.len() > 3 || work.more_authors {
        [names.first().copied().unwrap_or_default(), " et al."].concat()
    } else {
        names.join(", ")
    };
    let year = work.year.map(|y| ["(", &y.to_string(), ")"].concat()).unwrap_or_default();
    let lead = [byline.as_str(), &year, work.venue.as_deref().unwrap_or_default()]
        .into_iter()
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let about = full.r#abstract.clone().unwrap_or_else(|| format!("Cited by {}.", work.cited_by));
    let mut description = [lead.as_str(), ". ", &about].concat();
    if description.chars().count() > 300 {
        description = description.chars().take(299).collect::<String>().trim_end().to_owned() + "\u{2026}";
    }
    let image = if id.contains('/') {
        ["/api/og/research/paper/address?id=", &crate::address::segment(&id), "&v=", CARD].concat()
    } else {
        ["/api/og/research/paper/", &crate::address::segment(&id), "?v=", CARD].concat()
    };
    let title = [work.title.as_str(), " | RMH Research"].concat();
    let section = work.field.as_ref().map_or("Research", |f| f.name.as_str());
    let article = json!({
        "@context": "https://schema.org",
        "@type": "Article",
        "headline": work.title,
        "description": description,
        "datePublished": work.year.map(|y| y.to_string()).unwrap_or_default(),
        "articleSection": section,
        "image": (["https://rmhstudios.com", image.as_str()].concat()),
        "mainEntityOfPage": { "@type": "WebPage", "@id": (["https://rmhstudios.com", path.as_str()].concat()) },
        "publisher": { "@type": "Organization", "name": "RMH Studios" },
    });
    Head {
        title,
        description,
        path,
        image: Some(Image { url: image, size: Some((1200, 630)), alt: None }),
        json_ld: vec![article],
        ..Head::default()
    }
}

/// No index knows the address (`WorkPage`'s own missing sheet), answered 404.
fn missing(at: &Address) -> Option<Drawn> {
    let t = words();
    let title = t.s("rr-status-missing-title", "Nothing at this address.");
    let page = kit::body(view! {
        {kit::record(kit::Record { kind: t.s("pp-wk-kind", "Paper").to_owned(), title: title.to_owned(), ..kit::Record::default() })}
        <div class="pp-wk-state">
            {kit::empty(
                t.s("rr-wk-missing", "No index knows this paper."),
                Some(kit::act("/rmh-research/search".to_owned(), t.s("rr-nav-search", "Search"), false)),
            )}
        </div>
    });
    drawn(frame(Sheet::new("status"), page)).map(|d| {
        d.with_status(404).with_head(Head {
            title: "Paper not found | RMH Research".to_owned(),
            description: "A paper on RMH Research: its abstract, citations, references and PDF.".to_owned(),
            path: ["/rmh-research/paper/", &address_of(at)].concat(),
            noindex: true,
            ..Head::default()
        })
    })
}

pub fn draw(at: &Address, answers: &Answers) -> Option<Drawn> {
    let address = address_of(at);
    if !is_work_address(&address) {
        return None;
    }
    // A DOI given to the one-part address has its own, which React sends the reader to.
    if at.param("doi").is_empty() && address.to_ascii_lowercase().starts_with("doi:") {
        return None;
    }
    let answer: WorkAnswer = match answers.said(0)? {
        Said::Found(answer) => answer,
        Said::Missing => return missing(at),
    };
    let full: Full = serde_json::from_value(answer.work.clone()).ok()?;
    let work = &full.work;
    // Canonical at the id the index gives: React sends a DOI or another form on to it.
    if work.id != address && !(work.id.is_empty() && address.starts_with("doi:")) {
        return None;
    }
    let t = words();
    let user = use_user();
    let member = user.is_some();
    let can_save = savable(&work.id);
    let asked_item = member && savable(&address);
    let item = if asked_item { answers.found::<Saved>(1).and_then(|s| s.item) } else { None };
    let at_notices = if asked_item { 2 } else { 1 };
    // The last answer is the page's data; the notices are before it when the paper has a DOI.
    let checked = if work.ids.doi.as_deref().is_none_or(str::is_empty) {
        Checked::NoDoi
    } else {
        match answers.said::<Notices>(at_notices) {
            Some(Said::Found(notices)) => Checked::Read(notices),
            _ => Checked::Down,
        }
    };
    cite::provide(answers.0.len().checked_sub(1).and_then(|last| answers.found(last)));

    let data = match &checked {
        Checked::Read(n) => Some(n),
        _ => None,
    };
    let stamp = notice_stamp(t, data.and_then(|n| banner_group(&n.notices)), work.retracted);
    let title = if work.title.is_empty() { t.s("rr-untitled", "Untitled").to_owned() } else { work.title.clone() };
    let shown = work.authors.len().min(12);
    let left = work.authors.len() - shown;
    let sep = if Locale::current().code.starts_with("ar") { "\u{60c} " } else { ", " };
    let authors = (shown > 0).then(|| {
        view! {
            <span class="pp-wk-by">
                {work
                    .authors
                    .iter()
                    .take(12)
                    .enumerate()
                    .map(|(i, a)| {
                        let name = view! { <bdi dir="auto">{a.name.clone()}</bdi> };
                        let name = match a.id.as_deref().filter(|id| !id.is_empty()) {
                            Some(id) => view! { <a href=author_href(id)>{name}</a> }.into_any(),
                            None => name.into_any(),
                        };
                        view! { <span>{(i > 0).then_some(sep)}{name}</span> }
                    })
                    .collect_view()}
                {if left > 0 {
                    Some([" ", &t.with("pp-wk-and-more", "and {{n}} more", &[("n", &kit::fig(left as i64))])].concat())
                } else {
                    work.more_authors.then(|| [" ", t.s("rr-et-al", "et al.")].concat())
                }}
            </span>
        }
        .into_any()
    });
    let date = work.date.as_deref().filter(|d| !d.is_empty()).map(day).or_else(|| work.year.map(|y| y.to_string()));
    let kind_of = work.kind_of.as_ref().filter(|k| !k.is_empty()).map(|k| upper(&k.replace('-', " ")));
    let typed: Vec<String> = [kind_of, work.venue.clone(), date, full.publisher.clone()]
        .into_iter()
        .flatten()
        .filter(|p| !p.is_empty())
        .collect();
    let typed = (!typed.is_empty()).then(|| {
        typed
            .into_iter()
            .enumerate()
            .map(|(i, part)| view! { {(i > 0).then_some(" · ")}<bdi dir="auto">{part}</bdi> })
            .collect_view()
            .into_any()
    });
    let stamps = (work.locations.is_open_access || stamp.is_some()).then(|| {
        view! {
            {work.locations.is_open_access.then(|| kit::stamp(false, t.s("rr-oa", "Open access")))}
            {stamp.map(|(word, alert)| kit::stamp(alert, word))}
        }
        .into_any()
    });

    // Where it is read: here, else arXiv first where the paper has an arXiv id, else its landing page.
    let readable = work.locations.readable;
    let arxiv = work.ids.arxiv.as_deref().filter(|a| !a.is_empty()).map(|a| {
        let end =
            a.rfind('v').filter(|at| *at > 0 && a[at + 1..].bytes().all(|b| b.is_ascii_digit()) && at + 1 < a.len());
        ["https://arxiv.org/abs/", &a[..end.unwrap_or(a.len())]].concat()
    });
    let landing = if work.source == "arxiv" && arxiv.is_some() {
        arxiv.clone()
    } else {
        work.locations.landing_url.clone().or_else(|| work.ids.doi.as_ref().map(|d| ["https://doi.org/", d].concat()))
    };
    let host = if readable { None } else { arxiv.clone().or_else(|| landing.clone()) };
    let second = if readable {
        landing.clone()
    } else if host.is_some() && host == arxiv {
        landing.clone().filter(|l| !l.to_ascii_lowercase().contains("arxiv.org"))
    } else {
        None
    };
    let host_label = |url: &str| {
        if url.to_ascii_lowercase().contains("arxiv.org") {
            t.s("rr-wk-read-arxiv", "Read on arXiv")
        } else {
            t.s("rr-wk-landing", "Publisher page")
        }
    };
    let resume = item.as_ref().and_then(|i| i.last_page).filter(|p| *p > 1);
    let read = readable.then(|| reader_href(&work.id)).flatten().map(|to| {
        let label = match resume {
            Some(page) => t.with("pp-pl-resume", "Resume on page {{n}}", &[("n", &kit::fig(page))]).into_owned(),
            None => t.s("rr-xrow-read", "Read here").to_owned(),
        };
        // The browser says where an anonymous reader left off.
        view! {
            <a class="pp-act" href=to data-primary="" data-rr-resume=work.id.clone() data-rr-resume-word=t.s("pp-pl-resume", "Resume on page {{n}}")>{label}</a>
        }
        .into_any()
    });
    let read = read.or_else(|| {
        let url = host.clone()?;
        let label = host_label(&url);
        Some(
            view! { <a class="pp-act" href=url data-primary="" target="_blank" rel="noopener noreferrer">{label}</a> }
                .into_any(),
        )
    });
    let record_json = cite_record(&full);
    let actions = view! {
        {read.is_none().then(|| view! { <a class="pp-act" href="#cite" data-primary="" data-rr-cite-jump="">{t.s("rr-wk-cite", "Cite")}</a> })}
        {read.is_some().then(|| view! { <a class="pp-act" href="#cite" data-rr-cite-jump="">{t.s("rr-wk-cite", "Cite")}</a> })}
        {can_save.then(|| keep(t, &work.id, &record_json, item.as_ref(), member))}
        {second.map(|url| { let label = host_label(&url); kit::out(url, label) })}
        {work.locations.pdf_url.clone().filter(|u| !u.is_empty()).map(|url| kit::out(url, t.s("pp-wk-pdf-host", "PDF at its host")))}
    };
    let actions = view! { {read}{actions} }.into_any();

    let abstract_part = match full.r#abstract.as_deref().filter(|a| !a.trim().is_empty()) {
        Some(text) => {
            let prose = text
                .split('\n')
                .filter(|p| !p.trim().is_empty())
                .map(|p| view! { <p dir="auto">{p.to_owned()}</p> })
                .collect_view();
            // Members may mark the sentences whose words state a finding or a limit (the citation widget does it, with
            // React's own cue phrases).
            let marks = (member && cite::available()).then(|| {
                view! {
                    <div class="pp-wk-marks" data-rr-marks=""
                        data-finding=t.s("rr-am-finding", "finding phrase")
                        data-limitation=t.s("rr-am-limitation", "limitation phrase")
                        data-future=t.s("rr-am-future", "further work")
                        data-uncertain=t.s("rr-am-uncertain", "not known")
                        data-method=t.s("rr-am-method", "Marked by English cue phrases such as “we found” and “was associated with”. The sentences are the authors’, unchanged.")
                        data-none=t.s("rr-am-none", "No sentence in the abstract uses a finding phrase.")
                    >
                        <label class="pp-check">
                            <input type="checkbox" class="pp-check-input" data-rr-mark-toggle="" />
                            <span class="pp-check-box" aria-hidden="true"></span>
                            <span class="pp-check-text">{t.s("pp-am-toggle", "Mark findings and limits")}</span>
                        </label>
                        <p class="pp-wk-note" data-rr-mark-note="" hidden></p>
                    </div>
                }
            });
            view! { <div class="pp-prose" data-rr-abstract="">{prose}</div>{marks} }.into_any()
        }
        None => kit::empty(t.s("rr-wk-no-abstract", "The sources hold no abstract for this paper."), None),
    };

    let lists = work.source == "openalex" && work.id.starts_with('W');
    let ask_of = |path: &str, more: &[(&str, Option<&str>)]| {
        let mut query = vec![("id", Some(work.id.as_str()))];
        query.extend_from_slice(more);
        href(path, &query)
    };
    let listed = lists.then(|| {
        let part = |dir: &str, label: String, id: &str, button: &'static str| {
            let ask = ask_of("/api/rs/research-cites", &[("dir", Some(dir))]);
            kit::part(&label, id, true, later(ask, true, button))
        };
        let refs =
            t.with("pp-wk-part-refs", "References, {{n}}", &[("n", &kit::fig(full.reference_count))]).into_owned();
        let cites = t.with("pp-wk-part-cites", "Cited by, {{n}}", &[("n", &kit::fig(work.cited_by))]).into_owned();
        view! {
            {part("references", refs, "references", t.s("pp-wk-show-refs", "Show the references"))}
            {part("cited-by", cites, "cited-by", t.s("rr-wk-show-cites", "Show citing papers"))}
            {kit::part(
                t.s("pp-wk-part-years", "By year"),
                "by-year",
                true,
                later(ask_of("/api/rs/research-years", &[]), true, t.s("pp-wk-count-years", "Count the years")),
            )}
        }
    });
    let related = (work.id.strip_prefix('W').is_some_and(|d| (2..=12).contains(&d.len()))).then(|| {
        let body = if member {
            let cocited = ask_of("/api/rs/research-neighbours", &[("strand", Some("cocited"))]);
            view! {
                {later(ask_of("/api/rs/research-neighbours", &[("strand", Some("related"))]), false, "")}
                <div class="pp-wk-cocited">
                    <button type="button" class="pp-act" data-rr-cocited=cocited>{t.s("rr-nb-cocited-open", "Find papers cited together")}</button>
                </div>
            }
            .into_any()
        } else {
            let here = use_context::<Address>().map(|a| a.whole()).unwrap_or_default();
            let sign_in = href("/login", &[("callbackURL", Some(&here))]);
            view! {
                <p>{t.s("pp-nb-signed-out", "Sign in to see related papers and what each shares with this one.")}</p>
                {kit::act(sign_in, t.s("rr-sign-in", "Sign in"), false)}
            }
            .into_any()
        };
        kit::part(t.s("pp-wk-part-related", "Related"), "related", false, body)
    });
    let copy_part = can_save.then(|| {
        view! {
            <div data-rr-your-copy="" hidden=item.is_none()>
                {kit::part(t.s("pp-wk-part-copy", "Your copy"), "your-copy", false, shelf(t, item.as_ref(), member))}
            </div>
        }
    });
    let cite_part = cite::available()
        .then(|| kit::part(t.s("rr-cite-title", "Cite"), "cite", false, cite::one(answer.work.clone())));

    let page = kit::body(view! {
        {kit::record(kit::Record {
            kind: t.s("pp-wk-kind", "Paper").to_owned(),
            title: title.clone(),
            lines: authors.into_iter().collect(),
            typed,
            stamps,
            actions: Some(actions),
        })}
        {notice_part(t, &checked, work.retracted)}
        {kit::part(t.s("rr-wk-abstract", "Abstract"), "abstract", false, abstract_part)}
        {kit::part(t.s("pp-wk-part-record", "Record"), "record", true, record(t, &full, &checked, member))}
        {cite_part}
        {listed}
        {related}
        {copy_part}
        {kit::part(t.s("rr-foot-sources", "Sources"), "sources", false, credits(t, &full))}
    });
    let head = head(at, &full);
    let sheet = Sheet {
        key: "paper",
        held: Some(Held { kind: t.s("rr-kind-paper", "Paper").to_owned(), title, meta: super::home::byline(t, work) }),
    };
    drawn(frame(sheet, page)).map(|d| d.with_head(head))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn notice(kind: &str, date: &str) -> Notice {
        Notice { kind: kind.into(), date: (!date.is_empty()).then(|| date.into()), ..Notice::default() }
    }

    #[test]
    fn the_worst_notice_is_said_unless_it_was_undone() {
        assert_eq!(banner_group(&[notice("correction", ""), notice("retraction", "2020-01-01")]), Some("withdrawn"));
        assert_eq!(banner_group(&[notice("retraction", "2020-01-01"), notice("reinstatement", "2021-01-01")]), None);
        assert_eq!(banner_group(&[notice("expression-of-concern", ""), notice("erratum", "")]), Some("concern"));
    }

    #[test]
    fn only_a_work_or_a_pubmed_id_can_be_kept() {
        assert!(savable("W2741809807") && savable("pmid:9"));
        assert!(!savable("doi:10.1/x") && !savable("W1"));
    }
}
