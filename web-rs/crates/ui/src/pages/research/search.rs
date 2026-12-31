//! /rmh-research/search (`places/ResultsPlace.tsx`, `find-extras.tsx`, `find-filters.tsx`, `find-read.tsx`,
//! `find-lab.tsx`): one page of results, how the question was read, the filters as choices that are addresses, the
//! researchers it names and the sources' notes. Without words it is the lobby. Passes of an answer still coming are
//! asked by `browser/research/search.rs` from [`part`].

use leptos::prelude::*;
use serde::Deserialize;

use super::place::{Face, Place, State, Way, place};
use super::types::Work;
use super::{Sheet, frame, home, kit, words};
use crate::address::{Address, href};
use crate::calc::research::find::{self as read, Group, Item, ReadView, Understanding};
use crate::calc::research::search::{SOURCES, Search};
use crate::calc::research::{author_href, paper_href};
use crate::dates::Moment;
use crate::i18n::T;
use crate::layout::early;
use crate::pages::{Answers, Drawn, Head, drawn};

const PATH: &str = "/rmh-research/search";
const DESC: &str = "Search papers and the researchers who wrote them, in any field, across OpenAlex, Crossref, PubMed, arXiv and DataCite. Paste a DOI, PMID, arXiv id or ORCID to go straight to it.";
/// Options shown of a filter before the rest fold away.
const SHOWN: usize = 6;
/// Co-authors shown before the rest fold away.
const COAUTHORS: usize = 8;

#[derive(Deserialize, Default)]
#[serde(default)]
struct Institution {
    name: String,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Person {
    id: String,
    name: String,
    institution: Option<Institution>,
    works: i64,
    h: Option<i64>,
    r: Option<i64>,
    fields: Vec<super::types::FieldRef>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Coauthor {
    id: String,
    name: String,
    papers: i64,
    last_year: Option<i64>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Basis {
    papers: i64,
    total: i64,
    sort: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Lab {
    head: Person,
    institution: Option<Institution>,
    counted: String,
    coauthors: Vec<Coauthor>,
    basis: Basis,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct SourceRun {
    source: String,
    state: String,
}

#[derive(Deserialize, Default)]
struct Resolved {
    kind: String,
    id: String,
}

#[derive(Deserialize, Default, Clone)]
struct FoundIn {
    source: String,
}

#[derive(Deserialize, Default)]
struct Row {
    #[serde(flatten)]
    work: Work,
    #[serde(default)]
    found: Vec<FoundIn>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Results {
    kind: String,
    source: String,
    total: i64,
    exact_total: bool,
    per_page: i64,
    has_more: bool,
    results: Vec<serde_json::Value>,
    years: Vec<read::YearCount>,
    years_scope: String,
    sort_applied: String,
    sources: Vec<SourceRun>,
    pending: Vec<String>,
    pass: u32,
    notices: Vec<String>,
    until: Option<String>,
    resolved: Option<Resolved>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Answer {
    people: Vec<Person>,
    lab: Option<Lab>,
    search: Results,
}

pub fn asks(address: &Address) -> Vec<String> {
    let s = Search::read(address);
    if s.q.is_none() {
        return home::asks(address);
    }
    vec![s.at("/api/research/find")]
}

fn head(address: &Address) -> Head {
    Head {
        title: "Search | RMH Research".to_owned(),
        description: DESC.to_owned(),
        path: PATH.to_owned(),
        // A results page is an unbounded address space that spends the indexes' allowances.
        hidden: Search::read(address).q.is_some(),
        ..Head::default()
    }
}

/// The last pass the page asks for.
const LAST_PASS: u32 = 3;

fn source_name(id: &str) -> String {
    kit::source_name(id).to_owned()
}

/// "OpenAlex, Crossref and PubMed": the reader's way of joining names, near enough for proper nouns.
fn list(t: T, names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => {
            t.with("rr-and-list", "{{list}} and {{last}}", &[("list", &rest.join(", ")), ("last", last)]).into_owned()
        }
    }
}

fn sort_name(t: T, sort: &str) -> &'static str {
    match sort {
        "cited" => t.s("rr-sr-cited", "Most cited"),
        "newest" => t.s("rr-sr-newest", "Newest"),
        _ => t.s("rr-sr-relevance", "Relevance"),
    }
}

fn type_name(t: T, ty: &str) -> String {
    match ty {
        "any" => t.s("rr-type-any", "Any type"),
        "article" => t.s("rr-type-article", "Articles"),
        "review" => t.s("rr-find-type-review", "Reviews"),
        "preprint" => t.s("rr-type-preprint", "Preprints"),
        "book" => t.s("rr-type-book", "Books"),
        "dataset" => t.s("rr-type-dataset", "Datasets"),
        "software" => t.s("rr-type-software", "Software"),
        other => return other.to_owned(),
    }
    .to_owned()
}

fn person_line(t: T, p: &Person) -> String {
    let works = kit::fig(p.works);
    let count = usize::try_from(p.works).unwrap_or(0);
    let works = t.count("pp-sr-works", "{{n}} work", "{{n}} works", count).replace("{{n}}", &works);
    [
        p.r.map(|r| t.with("pp-sr-r", "r {{n}}", &[("n", &kit::fig(r))]).into_owned()),
        p.h.map(|h| t.with("pp-sr-h", "h {{n}}", &[("n", &kit::fig(h))]).into_owned()),
        Some(works),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" · ")
}

fn person(t: T, p: &Person) -> impl IntoView + use<> {
    kit::person_row(&p.id, &p.name, p.institution.as_ref().map(|i| i.name.clone()), person_line(t, p), None)
}

fn year_word(from: Option<u32>, to: Option<u32>, t: T) -> String {
    match (from, to) {
        (Some(a), Some(b)) if a == b => t.with("rr-cp-years-in", "in {{year}}", &[("year", &a)]),
        (Some(a), Some(b)) => t.with("rr-cp-years-range", "{{from}} to {{to}}", &[("from", &a), ("to", &b)]),
        (Some(a), None) => t.with("rr-cp-years-since", "since {{from}}", &[("from", &a)]),
        (None, b) => t.with("rr-cp-years-until", "until {{to}}", &[("to", &b.unwrap_or_default())]),
    }
    .into_owned()
}

fn item_value(t: T, it: &Item) -> String {
    match it.kind.as_str() {
        "years" => match it.years {
            Some((from, to)) => year_word(from, to, t),
            None => it.value.clone(),
        },
        "type" => type_name(t, &it.value),
        "oa" => t.s("pp-sr-free-only", "Free to read only").to_owned(),
        "sort" if matches!(it.value.as_str(), "relevance" | "cited" | "newest") => sort_name(t, &it.value).to_owned(),
        "field" => it.value.parse().map_or_else(|_| it.value.clone(), |id| kit::field_name(t, id, &it.value)),
        _ => it.value.clone(),
    }
}

/// "Papers by Geoffrey Hinton at the University of Toronto since 2020", or None when nothing but words was read.
fn read_line(t: T, view: &ReadView) -> Option<String> {
    let applied: Vec<&Item> = view.items.iter().filter(|i| i.status == "applied").collect();
    if !applied.iter().any(|i| i.kind != "topic") {
        return None;
    }
    let subject = applied
        .iter()
        .find(|i| i.kind == "type")
        .map_or_else(|| t.s("pp-sr-read-papers", "Papers").to_owned(), |i| type_name(t, &i.value));
    let mut words = vec![subject];
    for it in &applied {
        let v = item_value(t, it);
        let v: &[(&str, &dyn std::fmt::Display)] = &[("name", &v)];
        let said = match it.kind.as_str() {
            "topic" => t.with("pp-sr-read-on", "on {{name}}", v),
            "person" if it.role.as_deref() == Some("coauthor") => t.with("pp-sr-read-with", "with {{name}}", v),
            "person" => t.with("pp-sr-read-by", "by {{name}}", v),
            "institution" => t.with("pp-sr-read-at", "at {{name}}", v),
            "venue" | "field" => t.with("pp-sr-read-in", "in {{name}}", v),
            "years" => item_value(t, it).into(),
            _ => continue,
        };
        words.push(said.into_owned());
    }
    let mut out = vec![words.join(" ")];
    if applied.iter().any(|i| i.kind == "oa") {
        out.push(t.s("pp-sr-read-free", "free to read").to_owned());
    }
    match applied.iter().find(|i| i.kind == "sort").map(|i| i.value.as_str()) {
        Some("cited") => out.push(t.s("pp-sr-read-cited", "most cited first").to_owned()),
        Some("newest") => out.push(t.s("pp-sr-read-newest", "newest first").to_owned()),
        _ => {}
    }
    Some(out.join(", "))
}

/// A check whose tick is an address: the browser goes there when it is pressed.
fn check(to: String, on: bool, label: String, count: Option<String>) -> impl IntoView {
    view! {
        <label class="pp-check">
            <input type="checkbox" class="pp-check-input" checked=on data-rr-go=to />
            <span class="pp-check-box" aria-hidden="true"></span>
            <span class="pp-check-text"><bdi dir="auto" class="pp-sr-part">{label}</bdi></span>
            {count.map(|c| view! { <span class="pp-check-count">{c}</span> })}
        </label>
    }
}

/// Choices as links: `(chosen, address, label, count)`.
fn choice(label: &str, column: bool, options: Vec<(bool, String, AnyView, Option<String>)>) -> impl IntoView + use<> {
    let label = label.to_owned();
    view! {
        <nav class="pp-choice" data-layout=if column { "column" } else { "row" } aria-label=label.clone()>
            <span class="pp-choice-legend">{label.clone()}</span>
            <div class="pp-choice-items">
                {options
                    .into_iter()
                    .map(|(on, to, words, count)| view! {
                        <a class="pp-choice-item" href=to data-chosen=on.then_some("") aria-current=on.then_some("true")>
                            <span class="pp-choice-mark" aria-hidden="true"></span>
                            <span class="pp-choice-text">{words}</span>
                            {count.map(|c| view! { <span class="pp-choice-count">{c}</span> })}
                        </a>
                    })
                    .collect_view()}
            </div>
        </nav>
    }
}

fn note(t: T, it: Item) -> AnyView {
    let text = it.text.clone().unwrap_or_else(|| it.value.clone());
    let text_var: &[(&str, &dyn std::fmt::Display)] = &[("text", &text)];
    let id_var: &[(&str, &dyn std::fmt::Display)] = &[("id", &text)];
    if it.reason.as_deref() == Some("unknown-id") {
        let body = match it.kind.as_str() {
            "institution" => {
                t.with("pp-sr-id-unknown-institution", "No institution has the id {{id}}. It was left out.", id_var)
            }
            "person" => {
                t.with("pp-sr-id-unknown-researcher", "No researcher has the id {{id}}. It was left out.", id_var)
            }
            _ => t.with("pp-sr-id-unknown-journal", "No journal has the id {{id}}. It was left out.", id_var),
        };
        return kit::notice(
            Some(t.s("pp-sr-not-found", "Not found")),
            true,
            view! {
                <p>{body.into_owned()}</p>
                {it.remove.map(|s| view! { <div>{kit::act(s.at(PATH), t.s("pp-sr-remove-it", "Remove it"), false)}</div> })}
            },
        );
    }
    if it.status == "keyword" {
        let said = t.with("pp-sr-slow", "The index was slow to name {{text}}. It was searched as words.", text_var);
        return kit::notice(None, false, view! { <p>{said.into_owned()}</p> });
    }
    let reason = it.reason.as_deref().unwrap_or_default();
    let body = if reason == "not-at-institution" {
        t.s("rr-find-s-elsewhere", "Nobody by this name at the institution. Searched as words.").into()
    } else if reason == "several" || it.status == "ambiguous" {
        if it.kind == "person" {
            t.s("rr-find-s-several-people", "Several researchers have this name. None is applied.").into()
        } else {
            t.s("rr-find-s-several", "Several match this name. None is applied.").into()
        }
    } else {
        match it.kind.as_str() {
            "institution" => t.with(
                "pp-sr-none-institution",
                "No institution named {{text}} was found. It was searched as words.",
                text_var,
            ),
            "person" => t.with(
                "pp-sr-none-researcher",
                "No researcher named {{text}} was found. It was searched as words.",
                text_var,
            ),
            _ => {
                t.with("pp-sr-none-journal", "No journal named {{text}} was found. It was searched as words.", text_var)
            }
        }
    };
    let options: Vec<_> = it
        .choices
        .into_iter()
        .map(|c| {
            let papers = t.with("rr-works-n", "{{n}} papers", &[("n", &kit::fig(c.works))]).into_owned();
            let cited =
                c.citations.map(|n| t.with("rr-xrow-cited", "cited by {{n}}", &[("n", &kit::fig(n))]).into_owned());
            let count = [Some(papers), cited].into_iter().flatten().collect::<Vec<_>>().join(" · ");
            let words = view! {
                <bdi dir="auto">{c.name}</bdi>
                {c.hint.map(|h| view! { " · "<bdi dir="auto" class="pp-sr-hint">{h}</bdi> })}
            };
            (false, c.search.at(PATH), words.into_any(), Some(count))
        })
        .collect();
    kit::notice(
        None,
        false,
        view! {
            <p>{body.into_owned()}</p>
            {(!options.is_empty()).then(|| choice(t.s("rr-find-choices", "In the index"), true, options))}
        },
    )
}

/// What the reading could not do, a note each, and the way back to the words as typed or to the reading.
fn notes(t: T, view: ReadView) -> Option<impl IntoView> {
    let ReadView { items, exact, reread } = view;
    let shown: Vec<Item> = items
        .into_iter()
        .filter(|it| {
            it.reason.as_deref() == Some("unknown-id")
                || it.status == "ambiguous"
                || it.status == "unmatched"
                || (it.status == "keyword" && matches!(it.kind.as_str(), "person" | "institution" | "venue"))
        })
        .collect();
    if shown.is_empty() && reread.is_none() && exact.is_none() {
        return None;
    }
    let exact = exact.filter(|_| !shown.is_empty());
    Some(view! {
        <div class="pp-sr-notes">
            {shown.into_iter().map(|it| note(t, it)).collect_view()}
            {reread.map(|s| view! {
                <p class="pp-sr-exact">
                    {t.s("rr-find-exact-on", "The words exactly as typed.")}" "
                    {kit::act(s.at(PATH), t.s("rr-find-reread", "Read the question"), false)}
                </p>
            })}
            {exact.map(|s| view! {
                <p class="pp-sr-exact">{kit::act(s.at(PATH), t.s("rr-find-exact", "Search these exact words"), false)}</p>
            })}
        </div>
    })
}

fn yearly(t: T, s: &Search, understood: &Understanding, results: &Results) -> Option<impl IntoView + use<>> {
    let f = &understood.filters;
    let values =
        if understood.facets.years.values.is_empty() { &results.years } else { &understood.facets.years.values };
    let index = if understood.facets.years.values.is_empty() {
        results.years_scope == "index"
    } else {
        understood.facets.years.scope == "index"
    };
    let buckets = read::year_buckets(values, i64::from(use_context::<crate::pages::Year>().map_or(2100, |y| y.0)), 14);
    if buckets.len() < 2 && f.from.is_none() && f.to.is_none() {
        return None;
    }
    let set = |a: i64, b: i64| {
        read::set_filter(s, "years", |n| (n.from, n.to) = (u32::try_from(a).ok(), u32::try_from(b).ok())).at(PATH)
    };
    let papers = t.s("pp-sr-papers", "Papers");
    let caption = if index {
        t.s("pp-sr-years-cap-index", "Papers by year, counted over all results.")
    } else {
        t.s("pp-sr-years-cap-results", "Papers by year, counted over the papers shown.")
    };
    let series = vec![kit::Series {
        name: papers.to_owned(),
        values: buckets.iter().map(|(from, to, n)| (from.to_string(), *n, Some(set(*from, *to)))).collect(),
    }];
    let figure = (buckets.len() >= 2)
        .then(|| kit::bars(true, series, papers, caption, "pp-sr-years-table", Some(t.s("rr-find-k-years", "Years"))));
    // The form is a plain GET, so the years work before the script: everything else of the search rides along.
    let keep: Vec<_> = s.pairs().into_iter().filter(|(n, _)| !matches!(*n, "from" | "to" | "page" | "drop")).collect();
    let dropped: Vec<&str> = s.drop.iter().copied().filter(|d| *d != "years").collect();
    let field = |name: &'static str, label: &'static str, value: Option<u32>| {
        let id = ["pp-sr-", name].concat();
        view! {
            <div class="pp-field pp-field--short">
                <label class="pp-field-label" for=id.clone()>{label}</label>
                <input id=id class="pp-field-input" type="number" inputmode="numeric" min="1500" max="2100" name=name value=value.map(|v| v.to_string()) />
            </div>
        }
    };
    let clear = (f.from.is_some() || f.to.is_some()).then(|| {
        let mut inferred = understood.inferred();
        if understood.years_in_words() && !inferred.contains(&"years") {
            inferred.push("years");
        }
        let to = read::remove_filter(s, "years", &inferred).at(PATH);
        view! { <div>{kit::act(to, t.s("pp-sr-clear-years", "Clear years"), false)}</div> }
    });
    Some(view! {
        <fieldset class="pp-sr-group">
            <legend class="pp-sr-legend">{t.s("rr-find-k-years", "Years")}</legend>
            <form class="pp-sr-years" action=PATH method="get">
                {keep.into_iter().map(|(n, v)| view! { <input type="hidden" name=n value=v /> }).collect_view()}
                {(!dropped.is_empty()).then(|| view! { <input type="hidden" name="drop" value=dropped.join(",") /> })}
                {field("from", t.s("pp-sr-from", "From"), f.from)}
                {field("to", t.s("pp-sr-to", "To"), f.to)}
                <button type="submit" class="pp-vh">{t.s("pp-sr-apply-years", "Apply years")}</button>
            </form>
            {figure}
            {clear}
        </fieldset>
    })
}

fn facets(t: T, group: Group, label: &str) -> impl IntoView + use<> {
    let scope = group.scope.map(|s| {
        let said = if s == "index" {
            t.s("rr-find-scope-index", "Counts of all results")
        } else {
            t.s("rr-find-scope-results", "Counts of the papers shown")
        };
        view! { <p class="pp-sr-scope">{said}</p> }
    });
    let hidden = group.options.len().saturating_sub(SHOWN);
    let field = group.key == "field";
    let rows = group
        .options
        .into_iter()
        .enumerate()
        .map(|(i, o)| {
            let name = o.name.unwrap_or_else(|| o.id.clone());
            let name = match o.id.parse() {
                Ok(id) if field => kit::field_name(t, id, &name),
                _ => name,
            };
            let row = check(o.search.at(PATH), o.on, name, o.count.map(kit::fig));
            view! { <div data-rr-more=(i >= SHOWN).then_some("") hidden={i >= SHOWN}>{row}</div> }
        })
        .collect_view();
    let more = (hidden > 0).then(|| {
        view! {
            <div>
                <button type="button" class="pp-act" data-rr-show-more="">
                    {t.with("rr-find-co-more", "{{n}} more", &[("n", &hidden)]).into_owned()}
                </button>
            </div>
        }
    });
    view! {
        <fieldset class="pp-sr-group">
            <legend class="pp-sr-legend">{label.to_owned()}</legend>
            {scope}
            <div class="pp-sr-checklist">{rows}</div>
            {more}
        </fieldset>
    }
}

fn filters(t: T, s: &Search, understood: &Understanding, results: &Results, by_words: bool) -> AnyView {
    let show = choice(
        t.s("pp-sr-show", "Show"),
        true,
        vec![
            (!s.authors(), s.with(|n| n.kind = None), t.s("rr-sr-papers", "Papers").into_any(), None),
            (s.authors(), read::to_researchers(s).at(PATH), t.s("rr-sr-people", "Researchers").into_any(), None),
        ],
    );
    if s.authors() {
        return view! { <div class="pp-sr-filters-in">{show}</div> }.into_any();
    }
    let f = &understood.filters;
    let inferred = understood.inferred();
    let source = if f.source.is_empty() { "all" } else { f.source.as_str() };
    let sort = f.sort.as_str();
    let sorts = choice(
        t.s("pp-sr-sort", "Sort"),
        true,
        read::sorts(f)
            .into_iter()
            .map(|o| (o == sort, read::sort_search(s, &inferred, o).at(PATH), sort_name(t, o).into_any(), None))
            .collect(),
    );
    let mut type_choice = None;
    let mut others: Vec<AnyView> = Vec::new();
    let mut groups = read::groups(s, understood);
    for group in groups.extract_if(.., |g| g.key == "type") {
        let options = group
            .options
            .into_iter()
            .map(|o| (o.on, o.search.at(PATH), type_name(t, &o.id).into_any(), o.count.map(kit::fig)))
            .collect();
        type_choice = Some(choice(t.s("rr-sr-type", "Type"), true, options));
    }
    for group in groups {
        let label = match group.key {
            "institution" => t.s("rr-find-k-institution", "Institution"),
            "author" => t.s("rr-find-k-person", "Researcher"),
            "venue" => t.s("rr-find-k-venue", "Journal"),
            // The field is picked from the list below, and open access has its own check.
            _ => continue,
        };
        others.push(facets(t, group, label).into_any());
    }
    let current = f.field.as_ref().map_or(0, |f| f.id);
    let field = matches!(source, "all" | "openalex").then(|| {
        let option = |to: String, on: bool, name: String| view! { <option value=to selected=on>{name}</option> };
        view! {
            <div class="pp-pick">
                <label class="pp-field-label" for="pp-sr-field">{t.s("rr-sr-field", "Field")}</label>
                <select id="pp-sr-field" class="pp-pick-select" data-rr-go="">
                    {option(read::remove_filter(s, "field", &inferred).at(PATH), current == 0, t.s("rr-sr-any-field", "Any field").to_owned())}
                    {DOMAINS
                        .iter()
                        .map(|(domain, fields)| view! {
                            <optgroup label=kit::domain_name(t, *domain)>
                                {fields
                                    .iter()
                                    .map(|id| {
                                        let n = u32::try_from(*id).unwrap_or_default();
                                        let to = read::set_filter(s, "field", |x| x.field = Some(n)).at(PATH);
                                        option(to, current == *id, kit::field_name(t, *id, ""))
                                    })
                                    .collect_view()}
                            </optgroup>
                        })
                        .collect_view()}
                </select>
            </div>
        }
    });
    let free = if f.oa { read::remove_filter(s, "oa", &inferred) } else { read::set_filter(s, "oa", |n| n.oa = true) };
    let index = by_words.then(|| {
        let mut options = vec![(
            source == "all",
            read::with_source(s, "all").at(PATH),
            t.s("rr-src-all", "All indexes").into_any(),
            None,
        )];
        options.extend(
            SOURCES
                .iter()
                .map(|id| (source == *id, read::with_source(s, id).at(PATH), source_name(id).into_any(), None)),
        );
        choice(t.s("pp-sr-index", "Index"), true, options)
    });
    let any = read::filters_on(f) > 0 || sort != "relevance" || source != "all";
    let clear = any.then(|| {
        let to = read::clear_filters(s, Some(understood)).at(PATH);
        view! { <div>{kit::act(to, t.s("pp-sr-clear-filters", "Clear filters"), false)}</div> }
    });
    view! {
        <div class="pp-sr-filters-in">
            {show}
            {sorts}
            {yearly(t, s, understood, results)}
            {type_choice}
            {field}
            <fieldset class="pp-sr-group">
                <legend class="pp-sr-legend">{t.s("pp-sr-open-access", "Open access")}</legend>
                {check(free.at(PATH), f.oa, t.s("pp-sr-free-only", "Free to read only").to_owned(), None)}
            </fieldset>
            {others}
            {index}
            {clear}
        </div>
    }
    .into_any()
}

/// The fields of each domain (`lib/rmh-research/scholar/fields.ts`).
const DOMAINS: [(i64, &[i64]); 4] = [
    (1, &[11, 13, 24, 28, 30]),
    (2, &[12, 14, 18, 20, 32, 33]),
    (3, &[15, 16, 17, 19, 21, 22, 23, 25, 26, 31]),
    (4, &[27, 29, 34, 35, 36]),
];

/// The head's time of day, from the answer's moment (UTC; the browser writes the reader's own).
fn clock(until: Option<&str>) -> impl IntoView + use<> {
    let iso = until.and_then(Moment::read).map(|m| m.iso()).unwrap_or_default();
    let shown = iso.get(11..16).map_or_else(|| "00:00 UTC".to_owned(), |hm| [hm, " UTC"].concat());
    view! { <time datetime=iso data-rr-time="">{shown}</time> }
}

/// What the sources held back, each in a sentence.
fn notices(t: T, results: &Results, top: bool) -> Option<impl IntoView + use<>> {
    let empty = results.results.is_empty();
    let held: Vec<&String> = results.notices.iter().filter(|n| !(empty && *n == "depth-limit")).collect();
    if held.is_empty() && !top {
        return None;
    }
    let timed = |key: &str, english: &'static str| {
        let said = t.with(key, english, &[("time", &"\u{e000}")]).into_owned();
        view! { <p>{kit::linkify(&said, vec![clock(results.until.as_deref()).into_any()])}</p> }.into_any()
    };
    let top = top.then(|| {
        kit::notice(
            Some(t.s("pp-sr-resting", "Resting")),
            false,
            timed("rr-find-top", "Only the ten closest titles are shown today. The full list returns after {{time}}."),
        )
    });
    let rows = held
        .into_iter()
        .map(|n| {
            let said = match n.as_str() {
                "openalex-resting" => timed(
                    "rr-nt-openalex-resting",
                    "OpenAlex has used today’s allowance. Results come from the other indexes until {{time}}.",
                ),
                "openalex-search-resting" => view! {
                    <p>{t.s("rr-nt-search-resting", "OpenAlex search is resting for today. These are the joined results instead.")}</p>
                }
                .into_any(),
                "depth-limit" => view! {
                    <p>{t.s("rr-nt-depth", "That is as deep as the joined list goes. One index on its own pages further.")}</p>
                }
                .into_any(),
                "query-not-understood" => view! {
                    <p>{t.s("rr-nt-query-syntax", "This index could not read the query. Check its brackets and quotes, or search all indexes.")}</p>
                }
                .into_any(),
                _ => timed("rr-nt-people-top", "Only the ten closest researchers are shown today. More return after {{time}}."),
            };
            kit::notice(None, false, said)
        })
        .collect_view();
    Some(view! { <div class="pp-sr-notes" role="status">{top}{rows}</div> })
}

/// How many were found, which indexes did not answer, their notices, and how the joined list is ordered.
fn sources(t: T, results: &Results) -> Option<impl IntoView + use<>> {
    if results.sources.is_empty() {
        return None;
    }
    let named = |states: &[&str]| -> Vec<String> {
        results.sources.iter().filter(|r| states.contains(&r.state.as_str())).map(|r| source_name(&r.source)).collect()
    };
    let missed = named(&["error", "timeout"]).join(", ");
    let left = named(&["skipped"]).join(", ");
    let found =
        (results.total > 0).then(|| t.with("rr-st-ok", "{{n}} found", &[("n", &kit::fig(results.total))]).into_owned());
    let any = found.is_some() || !missed.is_empty() || !left.is_empty();
    let used = |id: &str| results.sources.iter().any(|r| r.source == id);
    let how = (results.source == "all").then(|| {
        view! {
            <div>
                <button type="button" class="pp-act" aria-expanded="false" aria-controls="pp-sr-how" data-rr-open="">
                    {t.s("rr-sr-how", "How this list is ordered")}
                </button>
                <p id="pp-sr-how" class="pp-sr-note" hidden>
                    {t.s(
                        "rr-sr-how-body",
                        "Each paper scores on how many of your words its title holds, how high each index ranked it, and its citations per year. Errata and retracted papers sink, and records that hold few of your words drop out.",
                    )}
                </p>
            </div>
        }
    });
    Some(view! {
        <aside class="pp-sr-sources" aria-label=t.s("rr-foot-sources", "Sources")>
            <ul class="pp-sr-runs" hidden=!any>
                {found.map(|f| view! { <li>{f}</li> })}
                {(!missed.is_empty()).then(|| view! { <li>{t.with("pp-sr-missed", "{{names}} did not answer.", &[("names", &missed)]).into_owned()}</li> })}
                {(!left.is_empty()).then(|| view! { <li>{t.with("pp-sr-left-out", "{{names}} left out this time.", &[("names", &left)]).into_owned()}</li> })}
            </ul>
            {(used("pubmed") || used("arxiv")).then(|| view! {
                <div class="pp-sr-credits">{kit::required_credits(used("pubmed"), used("arxiv"))}</div>
            })}
            {how}
        </aside>
    })
}

/// A lab: its head, the researchers beside them, and the frequent co-authors with the papers they share.
fn lab_rows(t: T, lab: Lab, people: &[Person]) -> impl IntoView + use<> {
    let institution = lab.institution.as_ref().map(|i| i.name.clone());
    let heading = match (&institution, lab.counted.as_str()) {
        (Some(name), "institution") => {
            t.with("rr-find-co-at", "Frequent co-authors at {{institution}}", &[("institution", name)]).into_owned()
        }
        _ => t.s("rr-find-co-shared", "Frequent co-authors sharing an affiliation").to_owned(),
    };
    let basis = lab.basis;
    let total = basis.total.max(basis.papers);
    let counted = (basis.papers > 0 && !lab.coauthors.is_empty()).then(|| {
        let (n, m) = (kit::fig(basis.papers), kit::fig(total));
        let vars: &[(&str, &dyn std::fmt::Display)] = &[("n", &n), ("m", &m)];
        match basis.sort.as_str() {
            "cited" => t.with("rr-find-basis-cited", "Counted from the {{n}} most cited of {{m}} papers.", vars),
            "newest" => t.with("rr-find-basis-newest", "Counted from the {{n}} newest of {{m}} papers.", vars),
            _ => t.with("rr-find-basis", "Counted from {{n}} of {{m}} papers.", vars),
        }
        .into_owned()
    });
    let more = lab.coauthors.len().saturating_sub(COAUTHORS);
    let rows = lab
        .coauthors
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let shared = if basis.papers > 0 {
                t.with(
                    "pp-sr-coauthor",
                    "frequent co-author, from {{n}} of {{m}} papers",
                    &[("n", &kit::fig(c.papers)), ("m", &kit::fig(basis.papers))],
                )
                .into_owned()
            } else {
                t.s("pp-sr-coauthor-bare", "frequent co-author").to_owned()
            };
            let last = c.last_year.map(|y| t.with("rr-find-co-last", "latest {{year}}", &[("year", &y)]).into_owned());
            let line = [Some(shared), last].into_iter().flatten().collect::<Vec<_>>().join(" · ");
            view! {
                <div data-rr-more=(i >= COAUTHORS).then_some("") hidden={i >= COAUTHORS} style="display:contents">
                    {kit::person_row(&c.id, &c.name, None, line, None)}
                </div>
            }
        })
        .collect_view();
    let list = (!lab.coauthors.is_empty()).then(|| {
        view! {
            <h3 class="pp-sr-sub">{heading}</h3>
            {counted.map(|c| view! { <p class="pp-sr-note">{c}</p> })}
            <ul class="pp-rows">{rows}</ul>
            {(more > 0).then(|| view! {
                <div>
                    <button type="button" class="pp-act" data-rr-show-more="">
                        {t.with("rr-find-co-more", "{{n}} more", &[("n", &kit::fig(more as i64))]).into_owned()}
                    </button>
                </div>
            })}
        }
    });
    view! {
        <ul class="pp-rows">{person(t, &lab.head)}{people.iter().map(|p| person(t, p)).collect_view()}</ul>
        {list}
    }
}

/// The sheet of a paper (`paperEntry`), with the indexes that found it.
fn paper_face(t: T, row: Row) -> Option<Face> {
    let work = row.work;
    let to = paper_href(&work.id, work.locations.landing_url.as_deref())?;
    let mut note = work.field.as_ref().map(|f| kit::field_name(t, f.id, &f.name)).unwrap_or_default();
    // OpenAlex alone is the index every search starts from, so it is not worth a line.
    if !row.found.is_empty() && !(row.found.len() == 1 && row.found[0].source == "openalex") {
        let names: Vec<String> = row.found.iter().map(|f| source_name(&f.source)).collect();
        let found = t.with("rr-row-found", "Found in {{list}}", &[("list", &list(t, &names))]);
        note = [note.as_str(), &found].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" · ");
    }
    let title = match work.title.trim() {
        "" => t.s("rr-untitled", "Untitled").to_owned(),
        title => title.to_owned(),
    };
    Some(Face {
        href: to,
        title,
        kind: t.s("rr-kind-paper", "Paper").to_owned(),
        meta: home::byline(t, &work),
        note,
        current: false,
        role: "leaf",
    })
}

fn person_face(t: T, p: &Person) -> Face {
    Face {
        href: author_href(&p.id),
        title: p.name.clone(),
        kind: t.s("rr-rg-name", "Researcher").to_owned(),
        meta: p.institution.as_ref().map(|i| i.name.clone()).unwrap_or_default(),
        note: p.fields.first().map(|f| kit::field_name(t, f.id, &f.name)).unwrap_or_default(),
        current: false,
        role: "leaf",
    }
}

/// The results, from the answer: everything inside the sheet's page.
fn results(address: &Address, answers: &Answers) -> Option<AnyView> {
    let t = words();
    if !early() {
        super::cite::provide(answers.found(1));
    }
    let s = Search::read(address);
    let q = s.q.clone()?;
    let waiting = early();
    let (understood, answer): (Understanding, Answer) =
        if waiting { Default::default() } else { (answers.found(0)?, answers.found(0)?) };
    let Answer { people, lab, search: mut data } = answer;
    let title = format!("{} {q}", t.s("rr-sr-for", "Results for"));
    let lobby = (crate::calc::research::HOME.to_owned(), t.s("lk-crumb-home", "RMH Research").to_owned());
    let label = if data.kind == "authors" { t.s("rr-sr-people", "Researchers") } else { t.s("rr-sr-papers", "Papers") };
    let kind = t.s("rr-nav-search", "Search").to_owned();
    // An identifier that resolved opens its page.
    let resolved = data.resolved.as_ref().and_then(|r| match r.kind.as_str() {
        "author" => Some(author_href(&r.id)),
        _ => paper_href(&r.id, None),
    });
    // Rows are still coming: the place is loading, never empty.
    let still = data.results.is_empty() && !data.pending.is_empty();
    let asking = waiting || still || resolved.is_some();
    let next_pass = (!waiting
        && matches!(understood.mode.as_str(), "keyword")
        && !data.pending.is_empty()
        && data.pass < LAST_PASS)
        .then(|| {
            let mut pairs = s.pairs();
            pairs.push(("pass", (data.pass + 1).to_string()));
            let query: Vec<(&str, Option<&str>)> = pairs.iter().map(|(n, v)| (*n, Some(v.as_str()))).collect();
            href("/api/rs/research-results", &query)
        });
    let keep: Vec<_> = s
        .pairs()
        .into_iter()
        .filter(|(n, _)| !matches!(*n, "q" | "page" | "institution" | "author" | "venue" | "drop" | "kind"))
        .collect();
    let field = kit::Ask { authors: s.authors(), keep, ..kit::Ask::page(q.clone()) };
    let page = s.page.unwrap_or(1);
    let per = data.per_page.max(1);
    let pages = if data.total > 0 || data.has_more {
        ((data.total + per - 1) / per).max(i64::from(page) + i64::from(data.has_more)).min(50)
    } else {
        0
    };
    let top = understood.mode == "top";
    let count = data.results.len() as i64;
    let line = if asking {
        String::new()
    } else if top {
        t.s("pp-pl-top", "Only the ten closest titles are shown today.").to_owned()
    } else if count == 0 {
        String::new()
    } else {
        let from = i64::from(page - 1) * per + 1;
        let to = from + count - 1;
        let (a, b, total) = (kit::fig(from), kit::fig(to), kit::fig(data.total));
        let vars: &[(&str, &dyn std::fmt::Display)] = &[("from", &a), ("to", &b), ("total", &total)];
        if data.kind == "authors" {
            t.with("pp-pl-rs-range", "Researchers {{from}} to {{to}}", vars).into_owned()
        } else {
            let range = match (from == to, data.exact_total) {
                (true, true) => t.with("pp-pl-range-one-of", "Result {{from}} of {{total}}", vars),
                (true, false) => t.with("pp-pl-range-one", "Result {{from}}", vars),
                (false, true) => t.with("pp-pl-range-of", "Results {{from}} to {{to}} of {{total}}", vars),
                (false, false) => t.with("pp-pl-range", "Results {{from}} to {{to}}", vars),
            };
            let place = (data.source != "all").then(|| {
                t.with("pp-sr-in-source", "in {{source}}", &[("source", &source_name(&data.source))]).into_owned()
            });
            let order = match data.sort_applied.as_str() {
                "cited" => t.s("pp-sr-by-cited", "most cited first"),
                "newest" => t.s("pp-sr-by-newest", "newest first"),
                _ => t.s("pp-sr-by-relevance", "by relevance"),
            };
            let mut line = [Some(range.into_owned()), place, Some(order.to_owned())]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" · ");
            if !data.pending.is_empty() {
                let names: Vec<String> = data.pending.iter().map(|p| source_name(p)).collect();
                let pending = t.count(
                    "pp-sr-pending",
                    "{{list}} is still answering.",
                    "{{list}} are still answering.",
                    names.len(),
                );
                line = [line, pending.replace("{{list}}", &list(t, &names))].join(" · ");
            }
            line
        }
    };
    let range = |n: u32| {
        let from = i64::from(n - 1) * per + 1;
        let end = i64::from(n) * per;
        let to = if data.exact_total && data.total >= from { data.total.min(end) } else { end };
        t.with("pp-pl-range", "Results {{from}} to {{to}}", &[("from", &kit::fig(from)), ("to", &kit::fig(to))])
            .into_owned()
    };
    let at = |n: u32| {
        let mut next = s.clone();
        next.page = (n > 1).then_some(n);
        next.at(PATH)
    };
    let prev: Option<Way> = (page > 1).then(|| (at(page - 1), range(page - 1)));
    let next: Option<Way> = (!asking && i64::from(page) < pages).then(|| (at(page + 1), range(page + 1)));

    // The choices hang first and are at most four: the other orders, the researchers, free to read.
    let mut sheets = Vec::new();
    let empty = !asking && data.results.is_empty();
    if !asking && !empty {
        let choice = |title: String, kind: &str, to: String, current: bool| Face {
            href: to,
            title,
            kind: kind.to_owned(),
            current,
            role: "choice",
            ..Face::default()
        };
        let name = s.q.clone().unwrap_or_default();
        if s.authors() {
            let title = t.with("pp-pl-papers-matching", "Papers matching {{q}}", &[("q", &name)]).into_owned();
            sheets.push(choice(title, t.s("pp-sr-show", "Show"), s.with(|n| n.kind = None), false));
        } else {
            let f = &understood.filters;
            let inferred = understood.inferred();
            for o in read::sorts(f) {
                let to = read::sort_search(&s, &inferred, o).at(PATH);
                sheets.push(choice(sort_name(t, o).to_owned(), t.s("pp-sr-sort", "Sort"), to, o == f.sort));
            }
            if !people.is_empty() || lab.is_some() {
                let title = t.with("pp-pl-researchers-named", "Researchers named {{q}}", &[("q", &name)]).into_owned();
                sheets.push(choice(title, t.s("pp-sr-show", "Show"), read::to_researchers(&s).at(PATH), false));
            }
            let free = if f.oa {
                read::remove_filter(&s, "oa", &inferred)
            } else {
                read::set_filter(&s, "oa", |n| n.oa = true)
            };
            let title = t.s("pp-sr-free-only", "Free to read only").to_owned();
            sheets.push(choice(title, t.s("pp-sr-open-access", "Open access"), free.at(PATH), f.oa));
        }
        sheets.truncate(4);
    }
    // The rows, and for the cite panel the works as the answer gave them.
    let mut cite = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for value in std::mem::take(&mut data.results) {
        let face = if data.kind == "authors" {
            serde_json::from_value::<Person>(value).ok().map(|p| person_face(t, &p))
        } else {
            cite.push(value.clone());
            serde_json::from_value::<Row>(value).ok().and_then(|row| paper_face(t, row))
        };
        if let Some(face) = face.filter(|f| !seen.contains(&f.href)) {
            seen.push(face.href.clone());
            sheets.push(face);
        }
    }
    let state = if asking {
        State::Loading
    } else if empty {
        State::Empty(
            t.s("pp-sr-none-help", "Nothing matched. Fewer words, another spelling or fewer filters usually finds it.")
                .to_owned(),
        )
    } else {
        State::Ready(sheets)
    };
    let view = (!asking).then(|| read::read_view(&s, &understood));
    let line_read = view.as_ref().and_then(|v| read_line(t, v));
    let checks = view.as_ref().map(|v| {
        v.items
            .iter()
            .filter_map(|it| {
                let on = it.status == "applied";
                let to = if on {
                    it.remove.as_ref()
                } else if matches!(it.status.as_str(), "recognised" | "suggested") {
                    it.apply.as_ref()
                } else {
                    None
                }?;
                Some(check(to.at(PATH), on, item_value(t, it), None))
            })
            .collect_view()
    });
    let checks = checks.filter(|c| !c.is_empty()).map(|c| {
        view! { <span class="pp-sr-checks" role="group" aria-label=t.s("rr-find-read", "Read as")>{c}</span> }
    });
    let by_words = matches!(understood.mode.as_str(), "" | "keyword" | "identifier");
    let on = read::filters_on(&understood.filters);
    let aside = (!asking).then(|| {
        let summary = if on > 0 {
            t.with("pp-sr-filters-on", "Filters, {{n}} on", &[("n", &kit::fig(on as i64))]).into_owned()
        } else {
            t.s("rr-sr-filters", "Filters").to_owned()
        };
        view! {
            <details class="pp-sr-filters" data-rr-wide-open="">
                <summary class="pp-sr-summary">{summary}</summary>
                {filters(t, &s, &understood, &data, by_words)}
            </details>
        }
    });
    let named: Vec<Person> = if data.kind == "authors" {
        Vec::new()
    } else {
        let head = lab.as_ref().map(|l| l.head.id.clone());
        people.into_iter().filter(|p| Some(&p.id) != head.as_ref()).collect()
    };
    let researchers = (!empty && !asking && (lab.is_some() || !named.is_empty())).then(|| {
        let rows = match lab {
            Some(lab) => lab_rows(t, lab, &named).into_any(),
            None => view! { <ul class="pp-rows">{named.iter().map(|p| person(t, p)).collect_view()}</ul> }.into_any(),
        };
        view! {
            <section class="pp-sr-block" aria-labelledby="pp-sr-people-h">
                <h2 class="pp-sr-h" id="pp-sr-people-h">{t.s("rr-sr-people", "Researchers")}</h2>
                {rows}
            </section>
        }
    });
    let cite = (!asking && !cite.is_empty()).then(|| super::cite::these(cite));
    let any_filter = on > 0
        || s.kind_of.is_some()
        || s.oa
        || s.from.is_some()
        || s.to.is_some()
        || s.field.is_some()
        || s.source.is_some()
        || s.sort.is_some();
    let clear = (empty && any_filter).then(|| {
        let to = read::clear_filters(&s, Some(&understood)).at(PATH);
        view! { <div>{kit::act(to, t.s("pp-sr-clear-filters", "Clear filters"), false)}</div> }
    });
    let extra = view! {
        {kit::part(
            t.s("rr-nav-search", "Search"),
            "",
            false,
            view! {
                <div class="pp-sr-ask">{kit::ask(field)}</div>
                {line_read.map(|l| view! { <p class="pp-sr-note">{l}</p> })}
                {checks}
            },
        )}
        {view.and_then(|v| notes(t, v))}
        <div class="pp-sr">
            {aside.map_or_else(|| view! { <div class="pp-sr-filters"></div> }.into_any(), IntoAny::into_any)}
            <div class="pp-sr-results">
                {(!asking).then(|| view! {
                    {notices(t, &data, top)}
                    {clear}
                    {researchers}
                    {cite}
                    {sources(t, &data)}
                })}
            </div>
        </div>
    };
    let drawn =
        place(Place { title, kind, label: label.to_owned(), line, state, back: vec![lobby], prev, next }, extra);
    Some(
        view! {
            <div data-rr-results="" data-rr-resolve=resolved data-rr-pass=next_pass>{drawn}</div>
        }
        .into_any(),
    )
}

pub fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    if Search::read(address).q.is_none() {
        return home::draw(address, answers).map(|d| d.with_head(head(address)));
    }
    let page = results(address, answers)?;
    drawn(frame(Sheet::new("search"), page)).map(|d| d.with_head(head(address)))
}

/// The results alone, for a later pass of the same search.
pub fn part(address: &Address, answers: &Answers) -> Option<Drawn> {
    drawn(results(address, answers)?)
}

pub fn part_asks(address: &Address) -> Vec<String> {
    let s = Search::read(address);
    let pass = address.query("pass").filter(|p| p.len() == 1 && p.bytes().all(|b| b.is_ascii_digit()));
    let mut ask = s.at("/api/research/find");
    if let Some(pass) = pass {
        ask = [ask.as_str(), if ask.contains('?') { "&" } else { "?" }, "pass=", pass].concat();
    }
    vec![ask]
}
