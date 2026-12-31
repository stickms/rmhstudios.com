//! OpenAlex, as far as Rust asks it: `lib/rmh-research/scholar/openalex.server.ts`, the fields table (`fields.ts`) and
//! the little of `search/candidate.ts` that a top list needs. What these structs hold is what is kept in Redis, where
//! Node reads it too: the fields and their order are Node's.

use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

use crate::App;
use crate::fail::Fail;
use crate::js::{self, Json};
use crate::research_net::{Asked, Lane, PAGE_WAIT, SourceError, oa_get};

const WORK_ROW_SELECT: &str = "id,doi,display_name,publication_year,publication_date,type,cited_by_count,authorships,primary_location,best_oa_location,open_access,primary_topic,ids,is_retracted";
const WORK_PAGE_EXTRA: &str =
    ",locations,abstract_inverted_index,topics,keywords,biblio,counts_by_year,referenced_works_count,language";
const AUTHOR_ROW_SELECT: &str =
    "id,display_name,orcid,works_count,cited_by_count,summary_stats,last_known_institutions,topics";
const AUTHOR_PAGE_EXTRA: &str = ",display_name_alternatives,counts_by_year,affiliations,is_claimed";

// ── fields ────────────────────────────────────────────────────────────────

pub struct Field {
    pub id: u8,
    pub slug: &'static str,
    pub name: &'static str,
    pub domain: u8,
}

macro_rules! fields {
    ($($id:literal $slug:literal $name:literal $domain:literal,)*) => {
        const FIELDS: [Field; 26] = [$(Field { id: $id, slug: $slug, name: $name, domain: $domain }),*];
    };
}

fields! {
    26 "mathematics" "Mathematics" 3,
    31 "physics-astronomy" "Physics and Astronomy" 3,
    16 "chemistry" "Chemistry" 3,
    17 "computer-science" "Computer Science" 3,
    22 "engineering" "Engineering" 3,
    25 "materials-science" "Materials Science" 3,
    15 "chemical-engineering" "Chemical Engineering" 3,
    21 "energy" "Energy" 3,
    19 "earth-planetary" "Earth and Planetary Sciences" 3,
    23 "environmental-science" "Environmental Science" 3,
    13 "biochemistry-genetics" "Biochemistry, Genetics and Molecular Biology" 1,
    11 "agriculture-biology" "Agricultural and Biological Sciences" 1,
    24 "immunology-microbiology" "Immunology and Microbiology" 1,
    28 "neuroscience" "Neuroscience" 1,
    30 "pharmacology" "Pharmacology, Toxicology and Pharmaceutics" 1,
    27 "medicine" "Medicine" 4,
    29 "nursing" "Nursing" 4,
    36 "health-professions" "Health Professions" 4,
    35 "dentistry" "Dentistry" 4,
    34 "veterinary" "Veterinary" 4,
    32 "psychology" "Psychology" 2,
    33 "social-sciences" "Social Sciences" 2,
    20 "economics-finance" "Economics, Econometrics and Finance" 2,
    14 "business-management" "Business, Management and Accounting" 2,
    18 "decision-sciences" "Decision Sciences" 2,
    12 "arts-humanities" "Arts and Humanities" 2,
}

pub fn field_by_slug(slug: &str) -> Option<&'static Field> {
    FIELDS.iter().find(|field| field.slug == slug)
}

/// `parseFieldId`: the number at the end, when it is a field's.
fn parse_field(raw: &str) -> Option<&'static Field> {
    let raw = js::trim(raw);
    let digits = &raw[raw.trim_end_matches(|c: char| c.is_ascii_digit()).len()..];
    let id: f64 = digits.parse().ok()?;
    FIELDS.iter().find(|field| f64::from(field.id) == id)
}

// ── what is shown ─────────────────────────────────────────────────────────

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FieldRef {
    pub id: f64,
    pub name: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AuthorRef {
    pub(crate) id: Option<String>,
    pub(crate) name: String,
    pub(crate) orcid: Option<String>,
    pub(crate) institutions: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WorkIds {
    pub(crate) openalex: Option<String>,
    pub(crate) doi: Option<String>,
    pub(crate) pmid: Option<String>,
    pub(crate) pmcid: Option<String>,
    pub(crate) arxiv: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Locations {
    pub(crate) pdf_url: Option<String>,
    pub(crate) landing_url: Option<String>,
    pub(crate) is_open_access: bool,
    pub(crate) oa_status: Option<String>,
    pub(crate) readable: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkSummary {
    pub id: String,
    pub(crate) title: String,
    pub(crate) year: Option<f64>,
    pub(crate) date: Option<String>,
    #[serde(rename = "type")]
    pub(crate) work_type: Option<String>,
    pub(crate) venue: Option<String>,
    pub(crate) authors: Vec<AuthorRef>,
    pub(crate) more_authors: bool,
    pub(crate) cited_by: f64,
    pub(crate) field: Option<FieldRef>,
    pub(crate) ids: WorkIds,
    pub(crate) locations: Locations,
    pub(crate) source: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) kind: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) retracted: Option<bool>,
    // Only a row that a search kept has these: passed on as they are.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) found: Option<Json>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) versions: Option<Json>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) cited_by_source: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct InstitutionRef {
    id: Option<String>,
    name: String,
    country: Option<String>,
    #[serde(default)]
    pub(crate) ror: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct YearCount {
    year: f64,
    count: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct TopicCount {
    name: String,
    count: f64,
    field: Option<FieldRef>,
    subfield: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Affiliation {
    institution: InstitutionRef,
    years: Vec<f64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Researcher {
    pub id: String,
    name: String,
    pub(crate) orcid: Option<String>,
    institution: Option<InstitutionRef>,
    works: f64,
    citations: f64,
    h: Option<f64>,
    fields: Vec<FieldRef>,
    top_topics: Vec<String>,
    i10: Option<f64>,
    mean_citedness2y: Option<f64>,
    pub(crate) institutions: Vec<InstitutionRef>,
    works_by_year: Vec<YearCount>,
    cites_by_year: Vec<YearCount>,
    topics: Vec<TopicCount>,
    alternate_names: Vec<String>,
    affiliations: Vec<Affiliation>,
    claimed: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkList {
    pub total: f64,
    pub page: i64,
    pub per_page: i64,
    pub results: Vec<WorkSummary>,
}

// ── what OpenAlex says (only what is read) ────────────────────────────────

#[derive(Default, Deserialize)]
#[serde(default)]
struct RawField {
    id: Option<String>,
    display_name: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct RawTopic {
    id: Option<String>,
    display_name: Option<String>,
    count: Option<f64>,
    subfield: Option<RawField>,
    field: Option<RawField>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct RawSource {
    display_name: Option<String>,
    host_organization_name: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct RawLocation {
    pdf_url: Option<String>,
    landing_page_url: Option<String>,
    is_oa: Option<bool>,
    license: Option<String>,
    version: Option<String>,
    source: Option<RawSource>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct RawInstitution {
    id: Option<String>,
    ror: Option<String>,
    display_name: Option<String>,
    country_code: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct RawPerson {
    id: Option<String>,
    display_name: Option<String>,
    orcid: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct RawAuthorship {
    author: Option<RawPerson>,
    institutions: Option<Vec<RawInstitution>>,
    raw_author_name: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct RawIds {
    doi: Option<String>,
    pmid: Option<String>,
    pmcid: Option<String>,
    arxiv: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct RawAccess {
    is_oa: Option<bool>,
    oa_status: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct RawWork {
    id: Option<String>,
    doi: Option<String>,
    display_name: Option<String>,
    publication_year: Option<f64>,
    publication_date: Option<String>,
    #[serde(rename = "type")]
    work_type: Option<String>,
    cited_by_count: Option<f64>,
    authorships: Option<Vec<RawAuthorship>>,
    primary_location: Option<RawLocation>,
    best_oa_location: Option<RawLocation>,
    open_access: Option<RawAccess>,
    primary_topic: Option<RawTopic>,
    ids: Option<RawIds>,
    is_retracted: Option<bool>,
    // Only a paper's own record asks for what follows.
    locations: Option<Vec<RawLocation>>,
    abstract_inverted_index: Option<BTreeMap<String, Vec<i64>>>,
    topics: Option<Vec<RawTopic>>,
    keywords: Option<Vec<RawKeyword>>,
    biblio: Option<RawBiblio>,
    counts_by_year: Option<Vec<RawYear>>,
    referenced_works_count: Option<f64>,
    language: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct RawKeyword {
    display_name: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct RawBiblio {
    volume: Option<String>,
    issue: Option<String>,
    first_page: Option<String>,
    last_page: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct RawStats {
    h_index: Option<f64>,
    i10_index: Option<f64>,
    #[serde(rename = "2yr_mean_citedness")]
    mean: Option<f64>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct RawYear {
    year: f64,
    cited_by_count: Option<f64>,
    works_count: Option<f64>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct RawAffiliation {
    institution: Option<RawInstitution>,
    years: Option<Vec<f64>>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct RawAuthor {
    id: Option<String>,
    display_name: Option<String>,
    display_name_alternatives: Option<Vec<String>>,
    orcid: Option<String>,
    works_count: Option<f64>,
    cited_by_count: Option<f64>,
    summary_stats: Option<RawStats>,
    last_known_institutions: Option<Vec<RawInstitution>>,
    affiliations: Option<Vec<RawAffiliation>>,
    is_claimed: Option<bool>,
    topics: Option<Vec<RawTopic>>,
    counts_by_year: Option<Vec<RawYear>>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Meta {
    count: Option<f64>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Group {
    key: String,
    key_display_name: Option<String>,
    count: f64,
}

#[derive(Deserialize)]
#[serde(default)]
struct RawList<T> {
    meta: Option<Meta>,
    results: Option<Vec<T>>,
    group_by: Option<Vec<Group>>,
}

impl<T> Default for RawList<T> {
    fn default() -> Self {
        RawList { meta: None, results: None, group_by: None }
    }
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct RawHit {
    id: Option<String>,
    display_name: Option<String>,
    hint: Option<String>,
    cited_by_count: Option<f64>,
    works_count: Option<f64>,
    external_id: Option<String>,
}

// ── mapping ───────────────────────────────────────────────────────────────

/// `shortId`: `https://openalex.org/W123` → `W123`.
pub fn short_id(raw: &str) -> Option<String> {
    let raw = raw.trim_end_matches(js::is_space);
    let letter = raw.trim_end_matches(|c: char| c.is_ascii_digit());
    let kind = letter.chars().next_back()?;
    if letter.len() == raw.len() || !"waiscftp".contains(kind.to_ascii_lowercase()) {
        return None;
    }
    Some(raw[letter.len() - 1..].to_ascii_uppercase())
}

/// What follows the first of `prefixes` that the text begins with, in any case; all of it when none does.
fn without<'a>(raw: &'a str, prefixes: &[&str]) -> &'a str {
    let begins = |prefix: &&&str| raw.get(..prefix.len()).is_some_and(|head| head.eq_ignore_ascii_case(prefix));
    prefixes.iter().find(begins).map_or(raw, |prefix| &raw[prefix.len()..])
}

fn clean_id(raw: Option<&str>, prefixes: &[&str]) -> Option<String> {
    Some(without(raw?, prefixes)).filter(|left| !left.is_empty()).map(str::to_owned)
}

const DOI_HOSTS: [&str; 4] = ["https://doi.org/", "http://doi.org/", "https://dx.doi.org/", "http://dx.doi.org/"];
const ORCID_HOSTS: [&str; 2] = ["https://orcid.org/", "http://orcid.org/"];

/// `replace(/<\/?[a-z][^>]*>/gi, '')`.
fn strip_tags(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('<') {
        out.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        let name = after.strip_prefix('/').unwrap_or(after);
        match after.find('>').filter(|_| name.starts_with(|c: char| c.is_ascii_alphabetic())) {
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

fn field_ref(raw: Option<&RawField>) -> Option<FieldRef> {
    let field = parse_field(raw?.id.as_deref()?)?;
    Some(FieldRef { id: f64::from(field.id), name: field.name.to_owned() })
}

fn author_ref(a: &RawAuthorship) -> AuthorRef {
    let author = a.author.as_ref();
    AuthorRef {
        id: author.and_then(|a| short_id(a.id.as_deref()?)),
        name: author.and_then(|a| a.display_name.clone()).or_else(|| a.raw_author_name.clone()).unwrap_or_default(),
        orcid: clean_id(author.and_then(|a| a.orcid.as_deref()), &ORCID_HOSTS),
        institutions: a
            .institutions
            .iter()
            .flatten()
            .filter_map(|i| i.display_name.clone())
            .filter(|name| !name.is_empty())
            .collect(),
    }
}

/// `openAlexKind`.
fn kind_of(work_type: Option<&str>) -> &'static str {
    match work_type.unwrap_or_default().to_lowercase().as_str() {
        "article" | "review" | "letter" => "article",
        "preprint" => "preprint",
        "book" | "book-chapter" | "monograph" | "edited-book" | "reference-entry" => "book",
        "dataset" => "dataset",
        "software" => "software",
        _ => "other",
    }
}

fn https_url(raw: &str) -> bool {
    url::Url::parse(raw.trim())
        .is_ok_and(|u| u.scheme() == "https" && u.username().is_empty() && u.password().is_none())
}

/// `mayRedistribute`: free under a licence that lets the site keep a copy.
fn may_redistribute(loc: &RawLocation) -> bool {
    let Some(licence) = loc.license.as_deref().filter(|licence| !licence.is_empty()) else { return false };
    let licence = js::trim(licence).to_lowercase();
    let licence = licence.strip_prefix("https://openalex.org/licenses/").unwrap_or(&licence);
    loc.is_oa == Some(true) && ["cc-by", "cc-by-sa", "cc-by-nd", "cc0", "public-domain"].contains(&licence)
}

fn on_host(loc: &RawLocation, hosts: &[&str]) -> bool {
    [&loc.landing_page_url, &loc.pdf_url].into_iter().flatten().any(|url| without(url, hosts).len() != url.len())
}

fn hosts(names: &[&str]) -> Vec<String> {
    names.iter().flat_map(|name| [format!("https://{name}"), format!("http://{name}")]).collect()
}

/// Whether `pdfCandidatesOf(raw).urls` has anything in it.
fn readable(raw: &RawWork) -> bool {
    let free: Vec<&RawLocation> = [&raw.best_oa_location, &raw.primary_location]
        .into_iter()
        .flatten()
        .filter(|loc| may_redistribute(loc))
        .collect();
    if free.iter().any(|loc| loc.pdf_url.as_deref().is_some_and(https_url)) {
        return true;
    }
    let any_on = |names: &[&str]| {
        let names = hosts(names);
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        free.iter().any(|loc| on_host(loc, &names))
    };
    let ids = raw.ids.as_ref();
    let arxiv = clean_id(
        ids.and_then(|i| i.arxiv.as_deref()),
        &["https://arxiv.org/abs/", "http://arxiv.org/abs/", "https://www.arxiv.org/abs/", "http://www.arxiv.org/abs/"],
    );
    if arxiv.is_some_and(|id| is_arxiv_id(js::trim(&id)))
        && any_on(&["arxiv.org/", "www.arxiv.org/", "export.arxiv.org/"])
    {
        return true;
    }
    ids.and_then(|i| i.pmcid.as_deref()).is_some_and(is_pmcid)
        && any_on(&[
            "ncbi.nlm.nih.gov/pmc/",
            "www.ncbi.nlm.nih.gov/pmc/",
            "europepmc.org/",
            "www.europepmc.org/",
            "pmc.ncbi.nlm.nih.gov/",
        ])
}

/// `ARXIV_ID_RE`.
fn is_arxiv_id(id: &str) -> bool {
    let id = id.to_ascii_lowercase();
    let id = match id.rsplit_once('v') {
        Some((head, version)) if !version.is_empty() && version.bytes().all(|b| b.is_ascii_digit()) => head,
        _ => &id,
    };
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

/// Whether `normalizePmcid` finds an id.
fn is_pmcid(raw: &str) -> bool {
    let raw = js::trim(raw);
    let raw = raw.strip_suffix('/').unwrap_or(raw);
    let last = raw.rsplit('/').next().unwrap_or_default();
    let number = without(last, &["pmc"]);
    (1..=10).contains(&number.len()) && number.bytes().all(|b| b.is_ascii_digit())
}

fn summary(raw: &RawWork) -> WorkSummary {
    summary_of(raw, 8)
}

fn summary_of(raw: &RawWork, most: usize) -> WorkSummary {
    let id = raw.id.as_deref().and_then(short_id).unwrap_or_default();
    let authorships = raw.authorships.as_deref().unwrap_or_default();
    let (best, primary) = (raw.best_oa_location.as_ref(), raw.primary_location.as_ref());
    let pdf_url = best
        .and_then(|b| b.pdf_url.clone())
        .or_else(|| primary.filter(|p| p.is_oa == Some(true)).and_then(|p| p.pdf_url.clone()));
    let venue_of = |loc: Option<&RawLocation>| loc?.source.as_ref()?.display_name.clone();
    let ids = raw.ids.as_ref();
    let bare = |id: Option<String>| id.map(|id| id.strip_suffix('/').unwrap_or(&id).to_owned());
    let access = raw.open_access.as_ref();
    WorkSummary {
        title: js::trim(&strip_tags(raw.display_name.as_deref().unwrap_or_default())).to_owned(),
        year: raw.publication_year,
        date: raw.publication_date.clone(),
        work_type: raw.work_type.clone(),
        venue: venue_of(primary).or_else(|| venue_of(best)),
        authors: authorships.iter().take(most).map(author_ref).collect(),
        more_authors: authorships.len() > most,
        cited_by: raw.cited_by_count.unwrap_or(0.0),
        field: field_ref(raw.primary_topic.as_ref().and_then(|t| t.field.as_ref())),
        ids: WorkIds {
            openalex: Some(id.clone()).filter(|id| !id.is_empty()),
            doi: clean_id(ids.and_then(|i| i.doi.as_deref()).or(raw.doi.as_deref()), &DOI_HOSTS),
            pmid: bare(clean_id(
                ids.and_then(|i| i.pmid.as_deref()),
                &["https://pubmed.ncbi.nlm.nih.gov/", "http://pubmed.ncbi.nlm.nih.gov/"],
            )),
            pmcid: bare(clean_id(
                ids.and_then(|i| i.pmcid.as_deref()),
                &[
                    "https://ncbi.nlm.nih.gov/pmc/articles/",
                    "http://ncbi.nlm.nih.gov/pmc/articles/",
                    "https://www.ncbi.nlm.nih.gov/pmc/articles/",
                    "http://www.ncbi.nlm.nih.gov/pmc/articles/",
                ],
            )),
            arxiv: clean_id(ids.and_then(|i| i.arxiv.as_deref()), &["https://arxiv.org/abs/", "http://arxiv.org/abs/"]),
        },
        locations: Locations {
            pdf_url,
            landing_url: primary
                .and_then(|p| p.landing_page_url.clone())
                .or_else(|| best.and_then(|b| b.landing_page_url.clone())),
            is_open_access: access.and_then(|a| a.is_oa).unwrap_or(false),
            oa_status: access.and_then(|a| a.oa_status.clone()),
            readable: readable(raw),
        },
        id,
        source: "openalex".to_owned(),
        kind: Some(kind_of(raw.work_type.as_deref()).to_owned()),
        retracted: Some(raw.is_retracted.unwrap_or(false)),
        found: None,
        versions: None,
        cited_by_source: None,
    }
}

/// `rorIdOf`: `https://ror.org/05a28rw58` → `05a28rw58`.
fn ror_id(raw: Option<&str>) -> Option<String> {
    let raw = js::trim(raw?);
    let raw = raw.strip_suffix('/').unwrap_or(raw);
    let id = raw.get(raw.len().checked_sub(9)?..)?.to_ascii_lowercase();
    let bytes = id.as_bytes();
    (bytes[0] == b'0' && bytes[1..7].iter().all(u8::is_ascii_alphanumeric) && bytes[7..].iter().all(u8::is_ascii_digit))
        .then_some(id)
}

fn institution(i: &RawInstitution) -> InstitutionRef {
    InstitutionRef {
        id: i.id.as_deref().and_then(short_id),
        name: i.display_name.clone().unwrap_or_default(),
        country: i.country_code.clone(),
        ror: ror_id(i.ror.as_deref()),
    }
}

fn years(rows: Option<&[RawYear]>, of: impl Fn(&RawYear) -> Option<f64>) -> Vec<YearCount> {
    let mut out: Vec<YearCount> =
        rows.unwrap_or_default().iter().map(|r| YearCount { year: r.year, count: of(r).unwrap_or(0.0) }).collect();
    out.sort_by(|a, b| a.year.total_cmp(&b.year));
    out
}

fn researcher(raw: &RawAuthor) -> Researcher {
    let topics = raw.topics.as_deref().unwrap_or_default();
    // `authorFields`: by weight, and of two that weigh the same, the one seen first.
    let mut weights: Vec<(FieldRef, f64)> = Vec::new();
    for t in topics {
        if let Some(field) = field_ref(t.field.as_ref()) {
            let weight = t.count.unwrap_or(1.0);
            match weights.iter_mut().find(|(f, _)| f.id == field.id) {
                Some(found) => found.1 += weight,
                None => weights.push((field, weight)),
            }
        }
    }
    weights.sort_by(|a, b| b.1.total_cmp(&a.1));
    let last = raw.last_known_institutions.as_deref().unwrap_or_default();
    let affiliated = raw.affiliations.as_deref().unwrap_or_default();
    let institutions = last
        .iter()
        .map(|i| {
            let mut found = institution(i);
            if found.ror.is_none() && found.id.is_some() {
                let same = affiliated
                    .iter()
                    .find(|a| a.institution.as_ref().and_then(|i| short_id(i.id.as_deref()?)) == found.id);
                found.ror = same.and_then(|a| ror_id(a.institution.as_ref()?.ror.as_deref()));
            }
            found
        })
        .collect();
    let mut affiliations: Vec<Affiliation> = affiliated
        .iter()
        .filter_map(|a| {
            let i = a.institution.as_ref().filter(|i| i.display_name.as_ref().is_some_and(|n| !n.is_empty()))?;
            let mut seen = BTreeMap::new();
            for year in a.years.iter().flatten().filter(|year| year.fract() == 0.0) {
                seen.insert(*year as i64, *year);
            }
            Some(Affiliation { institution: institution(i), years: seen.into_values().rev().collect() })
        })
        .collect();
    let latest = |a: &Affiliation| a.years.first().copied().unwrap_or(0.0);
    affiliations.sort_by(|a, b| latest(b).total_cmp(&latest(a)));
    affiliations.truncate(30);
    let stats = raw.summary_stats.as_ref();
    Researcher {
        id: raw.id.as_deref().and_then(short_id).unwrap_or_default(),
        name: raw.display_name.clone().unwrap_or_default(),
        orcid: clean_id(raw.orcid.as_deref(), &ORCID_HOSTS),
        institution: last.first().map(institution),
        works: raw.works_count.unwrap_or(0.0),
        citations: raw.cited_by_count.unwrap_or(0.0),
        h: stats.and_then(|s| s.h_index),
        fields: weights.into_iter().take(3).map(|(f, _)| f).collect(),
        top_topics: topics.iter().take(3).filter_map(|t| t.display_name.clone()).filter(|n| !n.is_empty()).collect(),
        i10: stats.and_then(|s| s.i10_index),
        mean_citedness2y: stats.and_then(|s| s.mean),
        institutions,
        works_by_year: years(raw.counts_by_year.as_deref(), |r| r.works_count),
        cites_by_year: years(raw.counts_by_year.as_deref(), |r| r.cited_by_count),
        topics: topics
            .iter()
            .take(50)
            .map(|t| TopicCount {
                name: t.display_name.clone().unwrap_or_default(),
                count: t.count.unwrap_or(0.0),
                field: field_ref(t.field.as_ref()),
                subfield: t.subfield.as_ref().and_then(|s| s.display_name.clone()),
            })
            .collect(),
        alternate_names: raw.display_name_alternatives.iter().flatten().take(6).cloned().collect(),
        affiliations,
        claimed: raw.is_claimed == Some(true),
    }
}

// ── one paper's own record ────────────────────────────────────────────────

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TopicRef {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) field: Option<FieldRef>,
    pub(crate) subfield: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Biblio {
    pub(crate) volume: Option<String>,
    pub(crate) issue: Option<String>,
    pub(crate) first_page: Option<String>,
    pub(crate) last_page: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Version {
    pub(crate) id: String,
    pub(crate) kind: String,
    pub(crate) source: String,
    pub(crate) venue: Option<String>,
    pub(crate) year: Option<f64>,
    pub(crate) doi: Option<String>,
    pub(crate) url: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CopyOf {
    host: Option<String>,
    version: Option<String>,
    licence: Option<String>,
    landing_url: Option<String>,
    pdf_url: Option<String>,
    free: bool,
    reusable: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Provenance {
    pub(crate) record: String,
    #[serde(rename = "abstract")]
    pub(crate) abstract_from: Option<String>,
    pub(crate) cited_by: Option<String>,
}

/// `Work`, in the order Node writes it.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Work {
    #[serde(flatten)]
    pub(crate) row: WorkSummary,
    #[serde(rename = "abstract")]
    pub(crate) abstract_text: Option<String>,
    pub(crate) topics: Vec<TopicRef>,
    pub(crate) keywords: Vec<String>,
    pub(crate) biblio: Biblio,
    pub(crate) publisher: Option<String>,
    pub(crate) cites_by_year: Vec<YearCount>,
    pub(crate) reference_count: f64,
    pub(crate) related: Vec<String>,
    pub(crate) language: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) versions: Option<Vec<Version>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) copies: Option<Vec<CopyOf>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) provenance: Option<Provenance>,
}

impl WorkSummary {
    /// `candidateToRow`: a list row from another index's answer alone. It is never `readable`.
    pub(crate) fn from_candidate(c: &crate::research_sources::Candidate) -> WorkSummary {
        let doi = c.key("doi").map(str::to_owned);
        let arxiv = c.key("arxiv").map(str::to_owned);
        let source = if c.source == "openalex-titles" { "openalex" } else { &c.source };
        let landing = c
            .landing_url
            .clone()
            .or_else(|| arxiv.as_deref().map(crate::research_sources::arxiv_abs_url))
            .or_else(|| doi.as_ref().map(|doi| format!("https://doi.org/{doi}")));
        let author = |a: &crate::research_sources::Author| AuthorRef {
            id: None,
            name: a.name.clone(),
            orcid: a.orcid.clone(),
            institutions: Vec::new(),
        };
        WorkSummary {
            id: c.row_address(),
            title: c.title.clone(),
            year: c.year.map(|y| y as f64),
            date: c.date.clone(),
            work_type: c.kind_name.clone(),
            venue: c.venue.clone(),
            authors: c.authors.iter().take(8).map(author).collect(),
            more_authors: c.more_authors || c.authors.len() > 8,
            cited_by: c.cited_by.unwrap_or(0.0),
            field: None,
            ids: WorkIds {
                openalex: c.work_id().map(str::to_owned),
                doi,
                pmid: c.key("pmid").map(str::to_owned),
                pmcid: c.key("pmcid").map(str::to_ascii_uppercase),
                arxiv,
            },
            locations: Locations {
                pdf_url: None,
                landing_url: landing,
                is_open_access: c.is_open_access,
                oa_status: None,
                readable: false,
            },
            source: source.to_owned(),
            kind: Some(c.kind.clone()),
            retracted: Some(c.retracted),
            found: None,
            versions: None,
            cited_by_source: c.cited_by.filter(|_| source != "openalex").map(|_| source.to_owned()),
        }
    }
}

/// `abstractFromIndex`: the words put back where they stood, and the space before a stop taken out.
fn abstract_of(index: Option<&BTreeMap<String, Vec<i64>>>) -> Option<String> {
    let mut words = BTreeMap::new();
    for (word, places) in index? {
        for place in places.iter().filter(|place| **place >= 0) {
            words.insert(*place, word.as_str());
        }
    }
    let joined = words.into_values().collect::<Vec<_>>().join(" ");
    let mut out = String::with_capacity(joined.len());
    for c in joined.chars() {
        if matches!(c, ',' | '.' | ';' | ':' | '!' | '?' | ')') {
            out.truncate(out.trim_end_matches(js::is_space).len());
        }
        out.push(c);
    }
    Some(js::trim(&out).to_owned()).filter(|text| !text.is_empty())
}

/// `versionsOf`: a submitted copy is a preprint, a published one the record.
fn versions_of(locations: &[RawLocation]) -> Vec<Version> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for loc in locations {
        let url = loc.landing_page_url.as_ref().or(loc.pdf_url.as_ref()).filter(|url| !url.is_empty());
        let Some(url) = url.filter(|url| seen.insert(url.as_str())) else { continue };
        let kind = match loc.version.as_deref() {
            Some("submittedVersion") => "preprint",
            Some("publishedVersion") => "published",
            _ => "version",
        };
        let bare = without(url, &DOI_HOSTS);
        out.push(Version {
            id: String::new(),
            kind: kind.to_owned(),
            source: "openalex".to_owned(),
            venue: loc.source.as_ref().and_then(|s| s.display_name.clone()),
            year: None,
            doi: (bare.len() != url.len()).then(|| bare.to_lowercase()),
            url: Some(url.clone()),
        });
        if out.len() >= 8 {
            break;
        }
    }
    out
}

/// `copiesOf`: one per landing page, at most 12.
fn copies_of(locations: &[RawLocation]) -> Vec<CopyOf> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for loc in locations {
        let key = loc.landing_page_url.as_ref().or(loc.pdf_url.as_ref()).filter(|key| !key.is_empty());
        if !key.is_some_and(|key| seen.insert(key.as_str())) {
            continue;
        }
        let licence = loc.license.as_deref().filter(|l| !l.is_empty()).map(|l| {
            let l = js::trim(l).to_lowercase();
            l.strip_prefix("https://openalex.org/licenses/").map(str::to_owned).unwrap_or(l)
        });
        let version = match loc.version.as_deref() {
            Some("submittedVersion") => Some("submitted"),
            Some("acceptedVersion") => Some("accepted"),
            Some("publishedVersion") => Some("published"),
            _ => None,
        };
        let source = loc.source.as_ref();
        out.push(CopyOf {
            host: source.and_then(|s| s.display_name.clone().or_else(|| s.host_organization_name.clone())),
            version: version.map(str::to_owned),
            licence: licence.filter(|l| !l.is_empty()),
            landing_url: loc.landing_page_url.clone(),
            pdf_url: loc.pdf_url.clone(),
            free: loc.is_oa == Some(true),
            reusable: may_redistribute(loc),
        });
        if out.len() >= 12 {
            break;
        }
    }
    out
}

/// `toWork`.
fn work(raw: &RawWork) -> Work {
    let locations = raw.locations.as_deref().unwrap_or_default();
    let biblio = raw.biblio.as_ref();
    let host = raw.primary_location.as_ref().and_then(|p| p.source.as_ref());
    Work {
        row: summary_of(raw, 400),
        abstract_text: abstract_of(raw.abstract_inverted_index.as_ref()),
        topics: raw
            .topics
            .iter()
            .flatten()
            .map(|t| TopicRef {
                id: t.id.as_deref().and_then(short_id).unwrap_or_default(),
                name: t.display_name.clone().unwrap_or_default(),
                field: field_ref(t.field.as_ref()),
                subfield: t.subfield.as_ref().and_then(|s| s.display_name.clone()),
            })
            .collect(),
        keywords: raw
            .keywords
            .iter()
            .flatten()
            .filter_map(|k| k.display_name.clone())
            .filter(|k| !k.is_empty())
            .collect(),
        biblio: Biblio {
            volume: biblio.and_then(|b| b.volume.clone()),
            issue: biblio.and_then(|b| b.issue.clone()),
            first_page: biblio.and_then(|b| b.first_page.clone()),
            last_page: biblio.and_then(|b| b.last_page.clone()),
        },
        publisher: host.and_then(|s| s.host_organization_name.clone()),
        cites_by_year: years(raw.counts_by_year.as_deref(), |r| r.cited_by_count),
        reference_count: raw.referenced_works_count.unwrap_or(0.0),
        // `related_works` is no longer asked for.
        related: Vec::new(),
        language: raw.language.clone(),
        versions: Some(versions_of(locations)),
        copies: Some(copies_of(locations)),
        provenance: None,
    }
}

/// `workPath`: every address encoded so that it cannot leave `/works/`.
fn work_path(address: &str) -> Option<String> {
    let a = js::trim(address);
    let digits = |d: &str| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit());
    if a.strip_prefix(['W', 'w']).is_some_and(digits) {
        return Some(format!("/works/{}", a.to_ascii_uppercase()));
    }
    let (kind, value) = a.split_once(':')?;
    let value = js::trim(value);
    let doi = |doi: &str| Some(format!("/works/doi:{}", crate::research_crossref::doi_path(doi)?));
    match kind.to_ascii_lowercase().as_str() {
        // An old-style arXiv id holds a `/`, which stays a path separator in its DOI.
        "arxiv" => doi(&format!("10.48550/arxiv.{}", crate::research_sources::norm_arxiv(value)?)),
        "doi" => doi(value),
        "pmid" => (digits(value) && value.len() <= 9).then(|| format!("/works/pmid:{value}")),
        "pmcid" => {
            let number = value.get(..3).filter(|head| head.eq_ignore_ascii_case("pmc")).map(|_| &value[3..]);
            number
                .filter(|n| digits(n) && n.len() <= 12)
                .map(|_| format!("/works/pmcid:{}", value.to_ascii_uppercase()))
        }
        _ => None,
    }
}

/// `fetchWork`: a single record, free. None when OpenAlex does not know it.
pub async fn fetch_work(app: &App, address: &str) -> Result<Option<Work>, SourceError> {
    let Some(path) = work_path(address) else { return Ok(None) };
    let params = [("select", format!("{WORK_ROW_SELECT}{WORK_PAGE_EXTRA}"))];
    let raw: Option<RawWork> = oa_get(app, &path, &params, Lane::Free, Asked::Single, PAGE_WAIT).await?;
    Ok(raw.map(|raw| work(&raw)))
}

// ── counts ───────────────────────────────────────────────────────────────

#[derive(Default, Deserialize)]
#[serde(default)]
struct RawMeta {
    count: Option<f64>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct RawCount {
    meta: Option<RawMeta>,
}

/// The exact `meta.count` of the free title autocomplete.
pub async fn title_count(app: &App, q: &str, filter: &str) -> Result<Option<f64>, SourceError> {
    let params = [("q", q.to_owned()), ("filter", filter.to_owned())];
    let found: Option<RawCount> =
        oa_get(app, "/autocomplete/works", &params, Lane::Free, Asked::Autocomplete, PAGE_WAIT).await?;
    Ok(found.and_then(|f| f.meta).and_then(|m| m.count))
}

/// How many works match a filter: one list credit.
pub async fn filter_count(app: &App, filter: &str) -> Result<Option<f64>, SourceError> {
    let params = [("filter", filter.to_owned()), ("per_page", "1".to_owned()), ("select", "id".to_owned())];
    let found: Option<RawCount> = oa_get(app, "/works", &params, Lane::Page, Asked::List, PAGE_WAIT).await?;
    Ok(found.and_then(|f| f.meta).and_then(|m| m.count))
}

/// `fetchYearCounts`: one group credit.
pub async fn year_counts(app: &App, filter: &str) -> Result<Vec<YearCount>, SourceError> {
    #[derive(Deserialize)]
    struct Group {
        key: serde_json::Value,
        count: f64,
    }
    #[derive(Deserialize)]
    struct Grouped {
        group_by: Option<Vec<Group>>,
    }
    let params = [("filter", filter.to_owned()), ("group_by", "publication_year".to_owned())];
    let found: Option<Grouped> = oa_get(app, "/works", &params, Lane::Page, Asked::Group, PAGE_WAIT).await?;
    let mut years: Vec<YearCount> = found
        .and_then(|f| f.group_by)
        .into_iter()
        .flatten()
        .filter_map(|g| {
            let year = g.key.as_f64().or_else(|| g.key.as_str().map(js::number))?;
            (year.is_finite() && year.fract() == 0.0 && g.count > 0.0).then_some(YearCount { year, count: g.count })
        })
        .collect();
    years.sort_by(|a, b| a.year.total_cmp(&b.year));
    Ok(years)
}

// ── queries ───────────────────────────────────────────────────────────────

/// `authorPath`.
fn author_path(address: &str) -> Option<String> {
    let a = js::trim(address);
    if is_author_id(a) {
        return Some(format!("/authors/{}", a.to_ascii_uppercase()));
    }
    let orcid = without(a, &["orcid:"]);
    let right = |(i, b): (usize, u8)| match i {
        4 | 9 | 14 => b == b'-',
        18 => b.is_ascii_digit() || b.eq_ignore_ascii_case(&b'x'),
        _ => b.is_ascii_digit(),
    };
    (orcid.len() != a.len() && orcid.len() == 19 && orcid.bytes().enumerate().all(right))
        .then(|| format!("/authors/orcid:{}", orcid.to_ascii_uppercase()))
}

/// `^A\d+$`, in any case.
pub fn is_author_id(a: &str) -> bool {
    a.strip_prefix(['A', 'a']).is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// One researcher by OpenAlex id or ORCID, kept for 12 hours. The failure is a `SourceError`.
pub async fn get_researcher(app: &App, address: &str) -> Result<Option<Researcher>, Fail> {
    const ABSENT: &str = "no such researcher";
    let Some(path) = author_path(address) else { return Ok(None) };
    let key = format!("rr:oa:author:v3:{path}");
    let load = async || {
        let params = [("select", format!("{AUTHOR_ROW_SELECT}{AUTHOR_PAGE_EXTRA}"))];
        let raw: Option<RawAuthor> = oa_get(app, &path, &params, Lane::Free, Asked::Single, PAGE_WAIT).await?;
        // An absence is not kept, so it leaves the cache as a failure.
        raw.map(|raw| researcher(&raw)).ok_or_else(|| Fail::broke(ABSENT))
    };
    match app.cache.get(&key, crate::cache::Keep::ms(12 * 3_600_000), load).await {
        Ok(found) => Ok(Some((*found).clone())),
        Err(Fail::Broke(broke)) if broke.why == ABSENT => Ok(None),
        Err(fail) => Err(fail),
    }
}

#[derive(Serialize, Deserialize)]
pub struct PickInfo {
    pub name: String,
    works: f64,
}

/// `pickInfo`: what a topic (`T…`) or a keyword is called, a free single record kept a week. None when OpenAlex has no
/// such one, which is not kept. The failure is a `SourceError`. The caller has checked the id's form.
pub async fn pick_info(app: &App, topic: bool, id: &str) -> Result<Option<Arc<PickInfo>>, Fail> {
    const ABSENT: &str = "no such pick";
    #[derive(Deserialize)]
    struct Raw {
        display_name: Option<String>,
        works_count: Option<f64>,
    }
    let (kind, path) = if topic { ("topic", "topics") } else { ("keyword", "keywords") };
    let load = async || {
        let params = [("select", "id,display_name,works_count".to_owned())];
        let path = format!("/{path}/{id}");
        let raw: Option<Raw> = oa_get(app, &path, &params, Lane::Free, Asked::Single, PAGE_WAIT).await?;
        let info = raw.and_then(|raw| {
            let name = raw.display_name.filter(|name| !name.is_empty())?;
            Some(PickInfo { name, works: raw.works_count.unwrap_or(0.0).max(0.0) })
        });
        info.ok_or_else(|| Fail::broke(ABSENT))
    };
    let key = format!("rr:oa:entity:v1:{kind}:{id}");
    match app.cache.get(&key, crate::cache::Keep::ms(7 * 24 * 3_600_000), load).await {
        Ok(found) => Ok(Some(found)),
        Err(Fail::Broke(broke)) if broke.why == ABSENT => Ok(None),
        Err(fail) => Err(fail),
    }
}

/// A page of 20 works of `filter`, sorted: 1 credit.
pub async fn work_list(app: &App, filter: &str, sort: &str, page: i64) -> Result<WorkList, Fail> {
    let params = [
        ("filter", filter.to_owned()),
        ("sort", sort.to_owned()),
        ("page", page.to_string()),
        ("per-page", "20".to_owned()),
        ("select", WORK_ROW_SELECT.to_owned()),
    ];
    let list: Option<RawList<RawWork>> = oa_get(app, "/works", &params, Lane::Page, Asked::List, PAGE_WAIT).await?;
    let list = list.unwrap_or_default();
    Ok(WorkList {
        total: list.meta.and_then(|m| m.count).unwrap_or(0.0),
        page,
        per_page: 20,
        results: list.results.iter().flatten().map(summary).collect(),
    })
}

#[derive(Clone, Serialize, Deserialize)]
pub struct TopTopic {
    name: String,
    count: f64,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FieldFeed {
    field_id: f64,
    pub since: String,
    pub total: f64,
    pub results: Vec<WorkSummary>,
    pub top_topics: Vec<TopTopic>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct FieldCount {
    id: f64,
    count: f64,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Pulse {
    pub since: String,
    pub total: f64,
    pub results: Vec<WorkSummary>,
    pub fields: Vec<FieldCount>,
}

/// The most cited works of a filter and how many there are by `group`: 2 credits.
async fn top_and_groups(
    app: &App,
    filter: &str,
    rows: u32,
    group: &str,
) -> Result<(f64, Vec<WorkSummary>, Vec<Group>), Fail> {
    let top = [
        ("filter", filter.to_owned()),
        ("sort", "cited_by_count:desc".to_owned()),
        ("per-page", rows.to_string()),
        ("select", WORK_ROW_SELECT.to_owned()),
    ];
    let grouped = [("filter", filter.to_owned()), ("group_by", group.to_owned())];
    // Both run to their end, so that each settles what it reserved.
    let (list, groups) = tokio::join!(
        oa_get::<RawList<RawWork>>(app, "/works", &top, Lane::Page, Asked::List, PAGE_WAIT),
        oa_get::<RawList<Json>>(app, "/works", &grouped, Lane::Page, Asked::Group, PAGE_WAIT),
    );
    let (list, groups) = (list?.unwrap_or_default(), groups?.unwrap_or_default());
    Ok((
        list.meta.and_then(|m| m.count).unwrap_or(0.0),
        list.results.iter().flatten().map(summary).collect(),
        groups.group_by.unwrap_or_default(),
    ))
}

pub fn field_feed_filter(field: u8, since: &str) -> String {
    format!("primary_topic.field.id:{field},from_publication_date:{since},type:article|review,is_paratext:false")
}

pub async fn field_feed(app: &App, field: u8, since: &str) -> Result<FieldFeed, Fail> {
    let filter = field_feed_filter(field, since);
    let (total, results, groups) = top_and_groups(app, &filter, 12, "primary_topic.id").await?;
    let top_topics = groups
        .into_iter()
        .take(10)
        .map(|g| TopTopic { name: g.key_display_name.unwrap_or_default(), count: g.count })
        .filter(|t| !t.name.is_empty())
        .collect();
    Ok(FieldFeed { field_id: f64::from(field), since: since.to_owned(), total, results, top_topics })
}

pub async fn pulse(app: &App, since: &str) -> Result<Pulse, Fail> {
    let filter = format!("from_publication_date:{since},type:article,is_paratext:false");
    let (total, results, groups) = top_and_groups(app, &filter, 10, "primary_topic.field.id").await?;
    let fields = groups
        .iter()
        .filter_map(|g| Some(FieldCount { id: f64::from(parse_field(&g.key)?.id), count: g.count }))
        .collect();
    Ok(Pulse { since: since.to_owned(), total, results, fields })
}

// ── autocomplete ──────────────────────────────────────────────────────────

pub struct TitleHit {
    pub id: String,
    pub title: String,
    pub hint: Option<String>,
    cited_by: f64,
    doi: Option<String>,
}

async fn autocomplete(app: &App, path: &str, params: &[(&str, String)], wait: u64) -> Result<Vec<RawHit>, SourceError> {
    let found: Option<RawList<RawHit>> = oa_get(app, path, params, Lane::Free, Asked::Autocomplete, wait).await?;
    Ok(found.and_then(|list| list.results).unwrap_or_default())
}

/// `titlesAutocomplete`: at most 10 works by citations. With no words, the ten most cited of the filter.
pub async fn titles(app: &App, q: &str, filter: &str, wait: u64) -> Result<Vec<TitleHit>, SourceError> {
    let params = [("q", js::head(js::trim(q), 80).to_owned()), ("filter", filter.to_owned())];
    let hits = autocomplete(app, "/autocomplete/works", &params, wait).await?;
    Ok(hits
        .into_iter()
        .filter_map(|x| {
            let id = x.id.as_deref().and_then(short_id).filter(|id| id.starts_with('W'))?;
            let title = x.display_name.filter(|name| !name.is_empty())?;
            let doi = x
                .external_id
                .filter(|doi| doi.to_ascii_lowercase().contains("doi.org/"))
                .and_then(|doi| clean_id(Some(&doi), &DOI_HOSTS))
                .map(|doi| doi.to_lowercase());
            let title = js::trim(&strip_tags(&title)).to_owned();
            Some(TitleHit { id, title, hint: x.hint, cited_by: x.cited_by_count.unwrap_or(0.0), doi })
        })
        .collect())
}

pub struct AuthorHit {
    pub id: String,
    pub name: String,
    pub hint: Option<String>,
    works: f64,
    citations: f64,
}

pub async fn authors(app: &App, q: &str, wait: u64) -> Result<Vec<AuthorHit>, SourceError> {
    let params = [("q", js::head(js::trim(q), 80).to_owned())];
    let hits = autocomplete(app, "/autocomplete/authors", &params, wait).await?;
    Ok(hits
        .into_iter()
        .filter_map(|x| {
            Some(AuthorHit {
                id: x.id.as_deref().and_then(short_id).filter(|id| id.starts_with('A'))?,
                name: x.display_name.filter(|name| !name.is_empty())?,
                hint: x.hint,
                works: x.works_count.unwrap_or(0.0),
                citations: x.cited_by_count.unwrap_or(0.0),
            })
        })
        .collect())
}

fn fold_name(name: &str) -> String {
    let plain: String = name.nfkd().filter(|c| !is_combining_mark(*c)).collect::<String>().to_lowercase();
    plain.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
}

/// `rerankAuthorHits`: one-paper strays out, then exact names, works and citations.
pub fn rerank(q: &str, hits: Vec<AuthorHit>) -> Vec<AuthorHit> {
    let query = fold_name(q);
    let words: HashSet<&str> = query.split(' ').filter(|w| !w.is_empty()).collect();
    let mut kept: Vec<(bool, AuthorHit)> = hits
        .into_iter()
        .filter_map(|h| {
            let name = fold_name(&h.name);
            let stray = h.works <= 1.0 && name.split(' ').any(|w| !w.is_empty() && !words.contains(w));
            (!stray).then_some((name == query, h))
        })
        .collect();
    kept.sort_by(|(exact, a), (other, b)| {
        other.cmp(exact).then(b.works.total_cmp(&a.works)).then(b.citations.total_cmp(&a.citations))
    });
    kept.into_iter().map(|(_, h)| h).collect()
}

// ── the top form of a list ────────────────────────────────────────────────

/// `titleCandidate` and `candidateToRow`: a row from an autocomplete hit alone.
fn row_of_hit(hit: &TitleHit) -> WorkSummary {
    let doi = hit.doi.as_deref().and_then(norm_doi);
    let hint = hit.hint.as_deref().unwrap_or_default();
    let trimmed = js::trim(hint);
    let cut = |text: &'_ str| -> Option<usize> {
        let text = text.strip_suffix('.').unwrap_or(text);
        let at = text.len().checked_sub(5)?;
        text.get(at..)?.eq_ignore_ascii_case("et al").then_some(at)
    };
    let more = cut(trimmed).is_some_and(|at| !trimmed[..at].ends_with(|c: char| c.is_ascii_alphanumeric() || c == '_'));
    let names = match cut(hint) {
        Some(at) => {
            let head = hint[..at].trim_end_matches(js::is_space);
            head.strip_suffix(',').unwrap_or(head)
        }
        None => hint,
    };
    let authors: Vec<AuthorRef> = names
        .split(',')
        .map(js::trim)
        .filter(|n| !n.is_empty())
        .map(|name| AuthorRef { id: None, name: name.to_owned(), orcid: None, institutions: Vec::new() })
        .collect();
    let landing = doi.as_ref().map(|doi| format!("https://doi.org/{doi}"));
    WorkSummary {
        id: hit.id.clone(),
        title: clean_title(&hit.title),
        year: None,
        date: None,
        work_type: None,
        venue: None,
        more_authors: more || authors.len() > 8,
        authors: authors.into_iter().take(8).collect(),
        cited_by: hit.cited_by,
        field: None,
        ids: WorkIds { openalex: Some(hit.id.clone()), doi, pmid: None, pmcid: None, arxiv: None },
        locations: Locations {
            pdf_url: None,
            landing_url: landing,
            is_open_access: false,
            oa_status: None,
            readable: false,
        },
        source: "openalex".to_owned(),
        kind: Some("other".to_owned()),
        retracted: Some(false),
        found: None,
        versions: None,
        cited_by_source: None,
    }
}

/// `normDoi` with `cleanDoi`.
pub(crate) fn norm_doi(raw: &str) -> Option<String> {
    let doi = without(without(js::trim(raw), &DOI_HOSTS), &["doi:"]).trim_start_matches(js::is_space);
    let doi = doi.trim_end_matches(['.', ',', ';', ')', ']']).to_lowercase();
    let (prefix, rest) = doi.strip_prefix("10.")?.split_once('/')?;
    let right = (4..=9).contains(&prefix.len()) && prefix.bytes().all(|b| b.is_ascii_digit());
    (right && !rest.is_empty() && !rest.chars().any(js::is_space)).then_some(doi)
}

/// `cleanTitle`.
pub(crate) fn clean_title(raw: &str) -> String {
    let text = entities(&strip_tags(raw));
    let text = text.split(js::is_space).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ");
    match text.strip_suffix('.') {
        Some(head) if !head.is_empty() && !head.ends_with('.') => head.to_owned(),
        _ => text,
    }
}

/// `decodeEntities`: the hexadecimal ones, then the decimal ones, then the named ones. A number that is no character
/// stays as it is written (Node throws there).
fn entities(text: &str) -> String {
    fn pass(text: &str, open: &str, of: impl Fn(char) -> bool, say: impl Fn(&str) -> Option<String>) -> String {
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(at) = rest.find('&') {
            out.push_str(&rest[..at]);
            rest = &rest[at..];
            let said = rest.get(..open.len()).filter(|head| head.eq_ignore_ascii_case(open)).and_then(|_| {
                let body = &rest[open.len()..];
                let end = body.find(|c| !of(c))?;
                (end > 0 && body[end..].starts_with(';'))
                    .then(|| say(&body[..end]))
                    .flatten()
                    .map(|said| (said, open.len() + end + 1))
            });
            match said {
                Some((said, used)) => {
                    out.push_str(&said);
                    rest = &rest[used..];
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
    let point = |n: u32| char::from_u32(n).map(String::from);
    let text = pass(text, "&#x", |c| c.is_ascii_hexdigit(), |h| point(u32::from_str_radix(h, 16).ok()?));
    let text = pass(&text, "&#", |c| c.is_ascii_digit(), |n| point(n.parse().ok()?));
    pass(
        &text,
        "&",
        |c| c.is_ascii_alphabetic(),
        |name| {
            let said = match name.to_ascii_lowercase().as_str() {
                "amp" => "&",
                "lt" => "<",
                "gt" => ">",
                "quot" => "\"",
                "apos" => "'",
                "nbsp" => " ",
                _ => return None,
            };
            Some(said.to_owned())
        },
    )
}

/// A row in the row cache (`enrich.server.ts`): a paper, or that OpenAlex does not know it.
#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum Row {
    Miss { miss: bool },
    Work(Box<WorkSummary>),
}

/// `topByFilter`: the ten most cited of a filter, free.
pub async fn top_by_filter(app: &std::sync::Arc<App>, filter: &str) -> Result<Vec<WorkSummary>, Fail> {
    let hits = titles(app, "", filter, PAGE_WAIT).await?;
    let keys: Vec<String> = hits.iter().map(|h| format!("rr:row:v1:{}", h.id)).collect();
    let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
    let kept = match &app.redis {
        Some(redis) => redis.get_many(&keys).await,
        None => vec![None; keys.len()],
    };
    let kept: Vec<Option<Row>> = kept.into_iter().map(|raw| serde_json::from_slice(&raw?).ok()).collect();
    let fetched = std::sync::Arc::new(std::sync::Mutex::new(std::collections::HashMap::new()));
    let singles: Vec<_> = hits
        .iter()
        .zip(&kept)
        .filter(|(_, row)| row.is_none())
        .take(10)
        .map(|(hit, _)| {
            let (app, id, fetched) = (app.clone(), hit.id.clone(), fetched.clone());
            // Each runs to its end and keeps what it got, however long the reader waits.
            tokio::spawn(async move {
                let path = format!("/works/{id}");
                let params = [("select", WORK_ROW_SELECT.to_owned())];
                let Ok(raw) = oa_get::<RawWork>(&app, &path, &params, Lane::Free, Asked::Single, PAGE_WAIT).await
                else {
                    return;
                };
                let row = raw.map(|raw| summary(&raw));
                let (value, ttl) = match &row {
                    Some(row) => (Row::Work(Box::new(row.clone())), 7 * 24 * 3_600),
                    None => (Row::Miss { miss: true }, 24 * 3_600),
                };
                if let (Some(redis), Ok(json)) = (&app.redis, js::stringify(&value)) {
                    redis.set(&format!("rr:row:v1:{id}"), &json, Duration::from_secs(ttl)).await;
                }
                if let Some(row) = row {
                    fetched.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(id, row);
                }
            })
        })
        .collect();
    let _ = tokio::time::timeout(Duration::from_secs(2), futures_util::future::join_all(singles)).await;
    let mut fetched = fetched.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    Ok(hits
        .iter()
        .zip(kept)
        .map(|(hit, row)| match row {
            Some(Row::Work(row)) => *row,
            _ => fetched.remove(&hit.id).unwrap_or_else(|| row_of_hit(hit)),
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_a_work_as_node_does() {
        let raw: RawWork = serde_json::from_str(
            r#"{"id":"https://openalex.org/W12","display_name":" A <i>b</i> < c ","type":"review","cited_by_count":3,
            "doi":"https://doi.org/10.1234/x","primary_topic":{"field":{"id":"https://openalex.org/fields/17"}},
            "best_oa_location":{"is_oa":true,"license":"cc-by","pdf_url":"https://example.test/a.pdf"},
            "authorships":[{"author":null,"raw_author_name":"N"}],"ids":{"pmid":"https://pubmed.ncbi.nlm.nih.gov/5/"}}"#,
        )
        .unwrap();
        let row = summary(&raw);
        assert_eq!((row.id.as_str(), row.title.as_str()), ("W12", "A b < c"));
        assert_eq!(row.ids.doi.as_deref(), Some("10.1234/x"));
        assert_eq!(row.ids.pmid.as_deref(), Some("5"));
        assert_eq!(row.field.unwrap().name, "Computer Science");
        assert!(row.locations.readable);
        assert_eq!(row.authors[0].name, "N");
        assert_eq!(row.kind.as_deref(), Some("article"));
    }

    #[test]
    fn reads_addresses() {
        assert_eq!(author_path(" a5 ").as_deref(), Some("/authors/A5"));
        assert_eq!(author_path("ORCID:0000-0002-1825-009x").as_deref(), Some("/authors/orcid:0000-0002-1825-009X"));
        for wrong in ["A", "W5", "A5/../x", "0000-0002-1825-0097", "orcid:x"] {
            assert_eq!(author_path(wrong), None, "{wrong}");
        }
        assert_eq!(short_id("https://openalex.org/a12 ").as_deref(), Some("A12"));
        assert_eq!(ror_id(Some("https://ror.org/05a28rw58/")).as_deref(), Some("05a28rw58"));
        assert!(is_arxiv_id("1706.03762v2") && is_arxiv_id("hep-th/9901001") && !is_arxiv_id("x/1"));
        assert!(is_pmcid("https://www.ncbi.nlm.nih.gov/pmc/articles/5815332") && !is_pmcid("abc"));
    }

    #[test]
    fn makes_a_row_of_a_hit() {
        let hit = TitleHit {
            id: "W1".into(),
            title: "Ions &amp; atoms.".into(),
            hint: Some("A. One, B. Two, et al.".into()),
            cited_by: 2.0,
            doi: Some("10.1234/Ab".into()),
        };
        let row = row_of_hit(&hit);
        assert_eq!(row.title, "Ions & atoms");
        assert_eq!((row.authors.len(), row.more_authors), (2, true));
        assert_eq!(row.locations.landing_url.as_deref(), Some("https://doi.org/10.1234/ab"));
    }

    #[test]
    fn ranks_researchers() {
        let hit = |id: &str, name: &str, works| AuthorHit {
            id: id.into(),
            name: name.into(),
            hint: None,
            works,
            citations: 0.0,
        };
        let ranked = rerank(
            "Ada Byron",
            vec![
                hit("A1", "Ada Byron King", 50.0),
                hit("A2", "Ada Byron Prize Winner", 1.0),
                hit("A3", "Áda Byron", 2.0),
            ],
        );
        assert_eq!(ranked.iter().map(|h| h.id.as_str()).collect::<Vec<_>>(), ["A3", "A1"]);
    }
}
