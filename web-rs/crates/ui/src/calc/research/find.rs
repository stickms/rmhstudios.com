//! What the search page shows of an understood search (`components/rmh-research/find-view.ts`): the answer's shapes,
//! how the question was read, the filter lists and the years. Every choice is the search it leads to.

use serde::Deserialize;

use super::search::{DROPS, Search, TYPES};

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct Field {
    pub id: i64,
    pub name: String,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct Named {
    pub id: Option<String>,
    pub name: String,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default, rename_all = "camelCase")]
pub struct Applied {
    pub q: String,
    pub institution: Option<Named>,
    pub author: Option<Named>,
    pub coauthor: Option<Named>,
    pub venue: Option<Named>,
    pub field: Option<Field>,
    pub from: Option<u32>,
    pub to: Option<u32>,
    #[serde(rename = "type")]
    pub kind_of: String,
    pub oa: bool,
    pub sort: String,
    pub source: String,
    pub inferred: Vec<String>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct Understood {
    pub kind: String,
    pub status: String,
    pub text: Option<String>,
    pub value: String,
    pub id: Option<String>,
    pub role: Option<String>,
    pub from: String,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct Candidate {
    pub id: String,
    pub name: String,
    pub hint: Option<String>,
    pub works: i64,
    pub citations: Option<i64>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct Unmatched {
    pub kind: String,
    pub text: String,
    pub reason: String,
    pub people: Vec<Candidate>,
    pub institutions: Vec<Candidate>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct Suggested {
    pub kind: String,
    pub id: String,
    pub name: String,
    pub text: String,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct YearCount {
    pub year: i64,
    pub count: i64,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct Scoped<T: Default> {
    pub scope: String,
    pub values: Vec<T>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default, rename = "TypeCount")]
pub struct TypeCount {
    #[serde(rename = "type")]
    pub kind_of: String,
    pub count: i64,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct FieldCount {
    pub field: Field,
    pub count: i64,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct IdCount {
    pub id: String,
    pub name: String,
    pub count: i64,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct OpenAccess {
    pub scope: String,
    pub open: i64,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default, rename_all = "camelCase")]
pub struct Facets {
    pub years: Scoped<YearCount>,
    pub types: Scoped<TypeCount>,
    pub fields: Scoped<FieldCount>,
    pub open_access: Option<OpenAccess>,
    pub institutions: Scoped<IdCount>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct ReadYears {
    pub from: Option<u32>,
    pub to: Option<u32>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct Reading {
    pub years: ReadYears,
}

/// The parts of a `FindResponse` the reading and the filters are made from.
#[derive(Deserialize, Default, Clone)]
#[serde(default, rename_all = "camelCase")]
pub struct Understanding {
    pub mode: String,
    pub reading: Reading,
    pub read_by: String,
    pub understood: Vec<Understood>,
    pub unmatched: Vec<Unmatched>,
    pub suggestions: Vec<Suggested>,
    pub filters: Applied,
    pub facets: Facets,
}

fn intern(value: &str, options: &[&'static str]) -> Option<&'static str> {
    options.iter().find(|o| **o == value).copied()
}

/// Takes the parameters a filter is carried by.
fn clear(s: &mut Search, key: &str) {
    match key {
        "institution" => s.institution = None,
        "person" => s.author = None,
        "venue" => s.venue = None,
        "field" => s.field = None,
        "years" => (s.from, s.to) = (None, None),
        "type" => s.kind_of = None,
        "oa" => s.oa = false,
        "sort" => s.sort = None,
        _ => {}
    }
}

fn dropping(s: &mut Search, keys: &[&str]) {
    s.drop = DROPS.iter().copied().filter(|d| keys.contains(d)).collect();
}

/// A filter set by the reader is no longer one the reader removed.
pub fn set_filter(s: &Search, key: &str, patch: impl FnOnce(&mut Search)) -> Search {
    let mut next = s.clone();
    clear(&mut next, key);
    patch(&mut next);
    let keep: Vec<&str> = s.drop.iter().copied().filter(|k| *k != key).collect();
    dropping(&mut next, &keep);
    next.page = None;
    next
}

/// A filter removed: its parameters leave, and one the words would set again is named in `drop`.
pub fn remove_filter(s: &Search, key: &str, inferred: &[&str]) -> Search {
    let mut next = s.clone();
    clear(&mut next, key);
    if inferred.contains(&key) && !s.drop.contains(&key) {
        let mut keys: Vec<&str> = s.drop.clone();
        keys.push(key);
        dropping(&mut next, &keys);
    }
    next.page = None;
    next
}

/// The words as typed: no reading.
pub fn exact_words(s: &Search) -> Search {
    let mut next = s.clone();
    next.as_typed = true;
    next.drop.clear();
    (next.institution, next.author, next.venue, next.page) = (None, None, None, None);
    next
}

impl Understanding {
    /// Whether the question's own words carry years.
    pub fn years_in_words(&self) -> bool {
        self.filters.inferred.iter().any(|k| k == "years")
            || self.understood.iter().any(|u| u.kind == "years" && u.from == "query")
            || self.reading.years.from.is_some()
            || self.reading.years.to.is_some()
    }

    /// The filters the words would set again.
    pub fn inferred(&self) -> Vec<&str> {
        let mut out: Vec<&str> = self.filters.inferred.iter().map(String::as_str).collect();
        if self.years_in_words() && !out.contains(&"years") {
            out.push("years");
        }
        out
    }
}

pub struct Choice {
    pub id: String,
    pub name: String,
    pub hint: Option<String>,
    pub works: i64,
    pub citations: Option<i64>,
    pub search: Search,
}

pub struct Item {
    pub kind: String,
    /// `suggested`: the words name it, nothing cued it.
    pub status: String,
    pub value: String,
    pub text: Option<String>,
    pub role: Option<String>,
    pub years: Option<(Option<u32>, Option<u32>)>,
    pub apply: Option<Search>,
    pub remove: Option<Search>,
    pub reason: Option<String>,
    pub choices: Vec<Choice>,
}

pub struct ReadView {
    pub items: Vec<Item>,
    pub exact: Option<Search>,
    pub reread: Option<Search>,
}

fn filter_of(kind: &str) -> Option<&'static str> {
    intern(kind, &["institution", "person", "venue", "field", "years", "type", "oa", "sort"])
}

/// `2020-`, `-2019`, `2015-2020`, `2020`.
pub fn years_of(value: &str) -> Option<(Option<u32>, Option<u32>)> {
    let value = value.trim();
    let year = |v: &str| (v.len() == 4 && v.bytes().all(|b| b.is_ascii_digit())).then(|| v.parse().ok()).flatten();
    match value.split_once('-') {
        Some((a, b)) => {
            let from = if a.is_empty() { None } else { Some(year(a)?) };
            let to = if b.is_empty() { None } else { Some(year(b)?) };
            (from.is_some() || to.is_some()).then_some((from, to))
        }
        None => year(value).map(|y| (Some(y), Some(y))),
    }
}

fn entity(s: &Search, kind: &str, id: Option<&str>) -> Option<Search> {
    let id = id.filter(|id| !id.is_empty())?.to_owned();
    Some(match kind {
        "institution" => set_filter(s, "institution", |n| n.institution = Some(id)),
        "person" => set_filter(s, "person", |n| n.author = Some(id)),
        "venue" => set_filter(s, "venue", |n| n.venue = Some(id)),
        "field" => {
            let field = id.parse().ok().filter(|n| (11..=36).contains(n))?;
            set_filter(s, "field", |n| n.field = Some(field))
        }
        _ => return None,
    })
}

fn choices_of(s: &Search, u: &Unmatched) -> Vec<Choice> {
    let one = |c: &Candidate, search: Search, citations| Choice {
        id: c.id.clone(),
        name: c.name.clone(),
        hint: c.hint.clone(),
        works: c.works,
        citations,
        search,
    };
    u.people
        .iter()
        .map(|p| one(p, set_filter(s, "person", |n| n.author = Some(p.id.clone())), p.citations))
        .chain(
            u.institutions
                .iter()
                .map(|i| one(i, set_filter(s, "institution", |n| n.institution = Some(i.id.clone())), None)),
        )
        .collect()
}

fn same_words(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

/// The reading, item by item. Nothing is shown for a question that was only words.
pub fn read_view(s: &Search, find: &Understanding) -> ReadView {
    let inferred = find.inferred();
    let mut left: Vec<&Unmatched> = find.unmatched.iter().collect();
    let mut items: Vec<Item> = find
        .understood
        .iter()
        .map(|u| {
            let picked = u.role.as_deref() == Some("coauthor") && u.from == "param";
            let filter =
                if u.role.as_deref() == Some("coauthor") && !picked { Some("coauthor") } else { filter_of(&u.kind) };
            let text = u.text.as_deref().unwrap_or_default();
            let at = left
                .iter()
                .position(|x| x.kind == u.kind && (same_words(&x.text, text) || same_words(&x.text, &u.value)));
            let un = at.filter(|_| u.status == "ambiguous" || u.status == "unmatched").map(|at| left.remove(at));
            let remove = match (u.status.as_str(), filter, &un) {
                ("applied", Some(f), _) => Some(remove_filter(s, f, if picked { &[] } else { &inferred })),
                (_, Some(f), Some(un)) if un.reason == "unknown-id" => Some(remove_filter(s, f, &[])),
                _ => None,
            };
            Item {
                kind: u.kind.clone(),
                status: u.status.clone(),
                value: u.value.clone(),
                text: u.text.clone().filter(|t| !t.is_empty() && !same_words(t, &u.value)),
                role: u.role.clone(),
                years: (u.kind == "years").then(|| years_of(&u.value)).flatten(),
                apply: (u.status == "recognised").then(|| entity(s, &u.kind, u.id.as_deref())).flatten(),
                remove,
                reason: un.as_ref().map(|un| un.reason.clone()).or_else(|| match u.status.as_str() {
                    "unmatched" => Some("none".to_owned()),
                    "ambiguous" => Some("several".to_owned()),
                    _ => None,
                }),
                choices: un.map(|un| choices_of(s, un)).unwrap_or_default(),
            }
        })
        .collect();
    for u in left {
        items.push(Item {
            kind: u.kind.clone(),
            status: if u.reason == "none" || u.reason == "unknown-id" { "unmatched" } else { "ambiguous" }.to_owned(),
            value: u.text.clone(),
            text: None,
            role: None,
            years: None,
            apply: None,
            remove: (u.reason == "unknown-id").then(|| remove_filter(s, filter_of(&u.kind).unwrap_or("person"), &[])),
            reason: Some(u.reason.clone()),
            choices: choices_of(s, u),
        });
    }
    for g in &find.suggestions {
        if find.understood.iter().any(|u| u.kind == g.kind && u.id.as_deref() == Some(g.id.as_str())) {
            continue;
        }
        items.push(Item {
            kind: g.kind.clone(),
            status: "suggested".to_owned(),
            value: g.name.clone(),
            text: (!same_words(&g.text, &g.name)).then(|| g.text.clone()),
            role: None,
            years: None,
            apply: Some(set_filter(s, "institution", |n| n.institution = Some(g.id.clone()))),
            remove: None,
            reason: None,
            choices: Vec::new(),
        });
    }
    let q = s.q.as_deref().unwrap_or_default();
    let only_words = items.iter().all(|i| i.kind == "topic" && i.status == "applied" && same_words(&i.value, q));
    let exact = (!s.as_typed && find.read_by != "none" && !only_words).then(|| exact_words(s));
    let reread = s.as_typed.then(|| {
        let mut next = s.clone();
        (next.as_typed, next.page) = (false, None);
        next
    });
    if only_words {
        items.clear();
    }
    ReadView { items, exact, reread }
}

/// The types each index serves (`TYPES_BY_SOURCE`), `any` left out.
pub fn source_types(source: &str) -> &'static [&'static str] {
    match source {
        "openalex" | "crossref" => &["article", "preprint", "book", "dataset"],
        "pubmed" | "europepmc" => &["article", "preprint"],
        "arxiv" => &[],
        "datacite" => &["dataset", "software"],
        _ => &["article", "preprint", "book", "dataset", "software"],
    }
}

/// The orders each index serves (`SORTS_BY_SOURCE`).
pub fn source_sorts(source: &str) -> &'static [&'static str] {
    match source {
        "pubmed" | "arxiv" => &["relevance", "newest"],
        _ => &["relevance", "cited", "newest"],
    }
}

/// The orders offered: a list with no words has no relevance to order by.
pub fn sorts(f: &Applied) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = source_sorts(&f.source)
        .iter()
        .copied()
        .filter(|o| *o != "relevance" || !f.q.is_empty() || f.sort == "relevance")
        .collect();
    if let Some(on) = intern(&f.sort, &["relevance", "cited", "newest"]).filter(|on| !out.contains(on)) {
        out.push(on);
    }
    out
}

pub fn sort_search(s: &Search, inferred: &[&str], sort: &str) -> Search {
    match intern(sort, &["cited", "newest"]) {
        None => remove_filter(s, "sort", inferred),
        Some(sort) => set_filter(s, "sort", |n| n.sort = Some(sort)),
    }
}

/// A new index: the sort, type and field it cannot serve are dropped.
pub fn with_source(s: &Search, source: &str) -> Search {
    let mut next = s.clone();
    next.source = intern(source, &super::search::SOURCES);
    next.sort = next.sort.filter(|sort| source_sorts(source).contains(sort));
    next.kind_of = match s.kind_of {
        Some("review") => next.kind_of.filter(|_| source == "openalex"),
        kind => kind.filter(|kind| source_types(source).contains(kind)),
    };
    if !matches!(source, "all" | "openalex") {
        next.field = None;
    }
    next.page = None;
    next
}

/// The same question asked of researchers: the paper filters do not apply to people.
pub fn to_researchers(s: &Search) -> Search {
    Search { q: s.q.clone(), kind: Some("authors"), as_typed: s.as_typed, ..Search::default() }
}

pub struct Option_ {
    pub id: String,
    /// A proper noun from the index; None where the page words it from `id`.
    pub name: Option<String>,
    pub count: Option<i64>,
    pub on: bool,
    pub search: Search,
}

pub struct Group {
    /// `type`, `oa`, `field`, `institution`, `author`, `venue`.
    pub key: &'static str,
    pub scope: Option<String>,
    pub options: Vec<Option_>,
}

fn option(id: &str, name: Option<&str>, count: Option<i64>, on: bool, search: Search) -> Option_ {
    Option_ { id: id.to_owned(), name: name.map(str::to_owned), count, on, search }
}

/// The filter lists: what is applied, and what the answer counted.
pub fn groups(s: &Search, find: &Understanding) -> Vec<Group> {
    let f = &find.filters;
    let fc = &find.facets;
    let inferred = find.inferred();
    let scoped = |scope: &str, any: bool| any.then(|| scope.to_owned());
    let mut out = Vec::new();

    let mut types: Vec<&str> = if find.mode == "index" || find.mode == "top" || f.source == "openalex" {
        vec!["article", "review", "preprint", "book", "dataset"]
    } else {
        source_types(&f.source).to_vec()
    };
    if let Some(on) = intern(&f.kind_of, &TYPES).filter(|on| !types.contains(on)) {
        types.push(on);
    }
    if !types.is_empty() {
        let mut options = vec![option("any", None, None, f.kind_of == "any", remove_filter(s, "type", &inferred))];
        options.extend(types.iter().filter_map(|ty| {
            let ty = intern(ty, &TYPES)?;
            let count = fc.types.values.iter().find(|v| v.kind_of == ty).map(|v| v.count);
            let on = f.kind_of == ty;
            let search =
                if on { remove_filter(s, "type", &inferred) } else { set_filter(s, "type", |n| n.kind_of = Some(ty)) };
            Some(option(ty, None, count, on, search))
        }));
        out.push(Group { key: "type", scope: scoped(&fc.types.scope, !fc.types.values.is_empty()), options });
    }

    let search = if f.oa { remove_filter(s, "oa", &inferred) } else { set_filter(s, "oa", |n| n.oa = true) };
    out.push(Group {
        key: "oa",
        scope: fc.open_access.as_ref().map(|o| o.scope.clone()),
        options: vec![option("open", None, fc.open_access.as_ref().map(|o| o.open), f.oa, search)],
    });

    let on_field = f.field.as_ref();
    let mut fields: Vec<Option_> = fc
        .fields
        .values
        .iter()
        .filter(|v| Some(v.field.id) != on_field.map(|f| f.id))
        .filter_map(|v| {
            let id = u32::try_from(v.field.id).ok()?;
            let search = set_filter(s, "field", |n| n.field = Some(id));
            Some(option(&id.to_string(), Some(&v.field.name), Some(v.count), false, search))
        })
        .collect();
    if let Some(on) = on_field {
        let count = fc.fields.values.iter().find(|v| v.field.id == on.id).map(|v| v.count);
        let search = remove_filter(s, "field", &inferred);
        fields.insert(0, option(&on.id.to_string(), Some(&on.name), count, true, search));
    }
    if !fields.is_empty() {
        out.push(Group {
            key: "field",
            scope: scoped(&fc.fields.scope, !fc.fields.values.is_empty()),
            options: fields,
        });
    }

    let on_place = f.institution.as_ref();
    let mut places: Vec<Option_> = fc
        .institutions
        .values
        .iter()
        .filter(|v| Some(v.id.as_str()) != on_place.and_then(|i| i.id.as_deref()))
        .map(|v| {
            let search = set_filter(s, "institution", |n| n.institution = Some(v.id.clone()));
            option(&v.id, Some(&v.name), Some(v.count), false, search)
        })
        .collect();
    if let Some(on) = on_place {
        let count = fc.institutions.values.iter().find(|v| Some(v.id.as_str()) == on.id.as_deref()).map(|v| v.count);
        let id = on.id.as_deref().unwrap_or("institution");
        places.insert(0, option(id, Some(&on.name), count, true, remove_filter(s, "institution", &inferred)));
    }
    if !places.is_empty() {
        let scope = scoped(&fc.institutions.scope, !fc.institutions.values.is_empty());
        out.push(Group { key: "institution", scope, options: places });
    }

    let id_of = |n: &Named| n.id.clone().unwrap_or_default();
    if let Some(author) = &f.author {
        let mut options =
            vec![option(&id_of(author), Some(&author.name), None, true, remove_filter(s, "person", &inferred))];
        if let Some(co) = &f.coauthor {
            let search = if inferred.contains(&"coauthor") {
                remove_filter(s, "coauthor", &inferred)
            } else {
                remove_filter(s, "person", &[])
            };
            options.push(option(&id_of(co), Some(&co.name), None, true, search));
        }
        out.push(Group { key: "author", scope: None, options });
    }
    if let Some(venue) = &f.venue {
        let options = vec![option(&id_of(venue), Some(&venue.name), None, true, remove_filter(s, "venue", &inferred))];
        out.push(Group { key: "venue", scope: None, options });
    }
    out
}

/// How many filters are on.
pub fn filters_on(f: &Applied) -> usize {
    [
        !f.kind_of.is_empty() && f.kind_of != "any",
        f.oa,
        f.field.is_some(),
        f.institution.is_some(),
        f.author.is_some(),
        f.venue.is_some(),
        f.from.is_some() || f.to.is_some(),
    ]
    .iter()
    .filter(|on| **on)
    .count()
}

/// Every filter taken off in one address; the words and the kind of list stay.
pub fn clear_filters(s: &Search, find: Option<&Understanding>) -> Search {
    let mut next = Search { q: s.q.clone(), kind: s.kind, as_typed: s.as_typed, ..Search::default() };
    if let Some(find) = find {
        dropping(&mut next, &find.inferred());
    }
    next
}

/// The years as at most `max` bars `(from, to, count)`: one year each, else runs of 2, 5, 10, 20 or 50.
pub fn year_buckets(values: &[YearCount], last_year: i64, max: i64) -> Vec<(i64, i64, i64)> {
    let years: Vec<&YearCount> = values.iter().filter(|v| v.year <= last_year && v.count > 0).collect();
    let (Some(first), Some(last)) = (years.iter().map(|v| v.year).min(), years.iter().map(|v| v.year).max()) else {
        return Vec::new();
    };
    let span = last - first + 1;
    let size = [1, 2, 5, 10, 20, 50].into_iter().find(|n| (span + n - 1) / n <= max).unwrap_or(50);
    // Runs end on the last year with papers.
    let mut from = last - (span + size - 1) / size * size + 1;
    let mut out = Vec::new();
    while from <= last {
        let to = last.min(from + size - 1);
        let count = years.iter().filter(|v| v.year >= from && v.year <= to).map(|v| v.count).sum();
        out.push((from, to, count));
        from += size;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn search(q: &str) -> Search {
        Search { q: Some(q.into()), ..Search::default() }
    }

    #[test]
    fn a_filter_the_words_set_is_named_when_removed() {
        let s = Search { from: Some(2020), page: Some(3), ..search("crispr since 2020") };
        let off = remove_filter(&s, "years", &["years"]);
        assert_eq!((off.from, off.page, off.drop.as_slice()), (None, None, &["years"][..]));
        let on = set_filter(&off, "years", |n| n.from = Some(2021));
        assert_eq!((on.from, on.drop.len()), (Some(2021), 0));
        assert!(remove_filter(&s, "years", &[]).drop.is_empty());
    }

    #[test]
    fn years_and_runs_of_years() {
        assert_eq!(years_of("2020-"), Some((Some(2020), None)));
        assert_eq!(years_of("-2019"), Some((None, Some(2019))));
        assert_eq!(years_of("2020"), Some((Some(2020), Some(2020))));
        assert_eq!(years_of("-"), None);
        let values: Vec<YearCount> = (2000..=2030).map(|year| YearCount { year, count: 1 }).collect();
        let runs = year_buckets(&values, 2025, 14);
        assert_eq!((runs.len(), runs[0], runs[12]), (13, (2000, 2001, 2), (2024, 2025, 2)));
    }

    #[test]
    fn a_question_that_was_only_words_says_nothing() {
        let find = Understanding {
            read_by: "rules".into(),
            understood: vec![Understood {
                kind: "topic".into(),
                status: "applied".into(),
                value: "CRISPR".into(),
                ..Understood::default()
            }],
            ..Understanding::default()
        };
        let view = read_view(&search("crispr"), &find);
        assert!(view.items.is_empty() && view.exact.is_none());
    }

    #[test]
    fn an_index_drops_what_it_cannot_serve() {
        let s = Search { sort: Some("cited"), kind_of: Some("book"), field: Some(17), ..search("x") };
        let next = with_source(&s, "pubmed");
        assert_eq!((next.source, next.sort, next.kind_of, next.field), (Some("pubmed"), None, None, None));
    }
}
