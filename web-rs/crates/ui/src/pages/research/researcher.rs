//! /rmh-research/authors/:authorId (`ResearcherPage.tsx`, `ResearcherFacts.tsx`, `ProfileFacts.tsx`): a researcher as
//! OpenAlex holds them.

use leptos::prelude::*;
use serde::Deserialize;

use super::types::FieldRef;
use super::{Sheet, fields::card, frame, kit, rindex_panel, words};
use crate::address::{Address, href};
use crate::calc::grow::fixed;
use crate::calc::research::{author_href, fields, ids};
use crate::i18n::{Locale, T};
use crate::pages::{Answers, Drawn, Head, Said, drawn};

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Institution {
    pub name: String,
    pub country: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Year {
    year: i64,
    count: i64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Topic {
    name: String,
    count: i64,
    field: Option<FieldRef>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Affiliation {
    institution: Institution,
    years: Vec<i64>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Researcher {
    pub id: String,
    pub name: String,
    orcid: Option<String>,
    institution: Option<Institution>,
    works: i64,
    citations: i64,
    h: Option<i64>,
    i10: Option<i64>,
    institutions: Vec<Institution>,
    works_by_year: Vec<Year>,
    cites_by_year: Vec<Year>,
    topics: Vec<Topic>,
    alternate_names: Vec<String>,
    affiliations: Vec<Affiliation>,
    claimed: bool,
}

#[derive(Deserialize)]
pub struct Found {
    pub researcher: Researcher,
}

pub fn asks(address: &Address) -> Vec<String> {
    let id = address.param("authorId");
    vec![href("/api/research/researcher", &[("id", Some(id))]), href("/api/research/r-index", &[("id", Some(id))])]
}

fn outside(to: String, text: String) -> AnyView {
    view! { <a class="pp-link" href=to target="_blank" rel="noopener noreferrer">{text}</a> }.into_any()
}

fn fact(label: &str, value: impl IntoView + 'static, typed: bool) -> kit::Fact {
    kit::Fact { label: label.to_owned(), value: value.into_any(), copy: None, typed }
}

/// "1989–1991, 2030", newest run first.
fn runs(years: &[i64]) -> String {
    let mut sorted = years.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    let mut out: Vec<(i64, i64)> = Vec::new();
    for year in sorted {
        match out.last_mut() {
            Some(last) if year == last.1 + 1 => last.1 = year,
            _ => out.push((year, year)),
        }
    }
    out.iter()
        .rev()
        .map(|(from, to)| if from == to { from.to_string() } else { format!("{from}–{to}") })
        .collect::<Vec<_>>()
        .join(", ")
}

/// Fields and places (`ProfileFacts`): the topics' fields counted, the years, the affiliations. No judgement.
fn profile(t: T, person: &Researcher) -> Option<AnyView> {
    let mut mix: Vec<(i64, String, i64)> = Vec::new();
    for topic in &person.topics {
        let Some(field) = topic.field.as_ref().filter(|_| topic.count > 0) else { continue };
        match mix.iter_mut().find(|m| m.0 == field.id) {
            Some(had) => had.2 += topic.count,
            None => mix.push((field.id, field.name.clone(), topic.count)),
        }
    }
    mix.sort_by(|a, b| b.2.cmp(&a.2).then(a.0.cmp(&b.0)));
    let years: Vec<i64> = person.works_by_year.iter().filter(|y| y.count > 0).map(|y| y.year).collect();
    let span = years.iter().min().zip(years.iter().max());
    if mix.is_empty() && span.is_none() && person.affiliations.is_empty() {
        return None;
    }
    let mut rows = Vec::new();
    if let Some((from, to)) = span {
        let text =
            t.with("rr-pf-span", "Publishing from {{from}} to {{to}}", &[("from", from), ("to", to)]).into_owned();
        rows.push(fact(t.s("pp-pf-span-label", "Publishing"), text, true));
    }
    if !person.affiliations.is_empty() {
        let list = person
            .affiliations
            .iter()
            .map(|a| {
                let country = a.institution.country.clone().filter(|c| !c.is_empty());
                view! {
                    <li class="pp-rs-aff">
                        <span>
                            <bdi dir="auto">{a.institution.name.clone()}</bdi>
                            {country.map(|c| view! { <span class="pp-rs-sub">" · "{c}</span> })}
                        </span>
                        {(!a.years.is_empty()).then(|| view! { <span class="pp-data pp-rs-n">{runs(&a.years)}</span> })}
                    </li>
                }
            })
            .collect_view();
        rows.push(fact(
            t.s("rr-pf-affiliations", "Affiliations on record"),
            view! { <ul class="pp-rs-list">{list}</ul> },
            false,
        ));
    }
    if person.claimed {
        rows.push(fact(
            t.s("pp-pf-claimed-label", "Profile"),
            t.s("rr-pf-claimed", "Profile claimed at OpenAlex."),
            false,
        ));
    }
    let figure = (!mix.is_empty()).then(|| {
        let total: i64 = mix.iter().map(|m| m.2).sum();
        // Shannon entropy of the shares over its most: 0 is all in one field, 1 an even split.
        let entropy: f64 = if mix.len() < 2 || total == 0 {
            0.0
        } else {
            let h: f64 = mix
                .iter()
                .map(|m| m.2 as f64 / total as f64)
                .filter(|s| *s > 0.0)
                .map(|s| -s * s.ln())
                .sum();
            (h / (mix.len() as f64).ln()).clamp(0.0, 1.0)
        };
        let unit = t.s("pp-pf-unit", "Topic assignments");
        let values = mix
            .iter()
            .map(|m| (kit::field_name(t, m.0, &m.1), m.2, fields::slug_of(m.0).map(fields::href)))
            .collect();
        let caption = t.with("pp-pf-caption", "Counted over the {{n}} topics OpenAlex lists for this researcher. A paper can count toward up to three topics, so the counts add up to more than the papers.", &[("n", &kit::fig(person.topics.len() as i64))]).into_owned();
        let figure = kit::bars(
            false,
            vec![kit::Series { name: unit.to_owned(), values }],
            unit,
            &caption,
            "pp-pf-mix",
            Some(t.s("pp-pf-col-field", "Field")),
        );
        let spread = (person.topics.len() >= 3 && mix.len() >= 2).then(|| {
            let mut even = fixed(entropy, 2);
            if matches!(Locale::current().code.split('-').next(), Some("es" | "pt" | "fr" | "ru")) {
                even = even.replace('.', ",");
            }
            let sentence = t.with("pp-pf-spread", "Spread across {{n}} fields, evenness {{e}}. 0 is all in one field and 1 an even split across them.", &[("n", &kit::fig(mix.len() as i64)), ("e", &even)]).into_owned();
            view! { <p class="pp-note">{sentence}</p> }
        });
        view! { {figure}{spread} }
    });
    let report = outside(
        ["https://openalex.org/", &person.id].concat(),
        t.s("rr-pf-report", "Report a mix-up at OpenAlex").to_owned(),
    );
    let content = view! {
        {figure}
        {(!rows.is_empty()).then(|| kit::facts(rows))}
        <p>{report}</p>
    };
    Some(kit::part(t.s("rr-pf-title", "Fields and places"), "fields-and-places", false, content))
}

/// Works and citations by year, each on a scale of its own.
fn by_year(t: T, person: &Researcher) -> Option<AnyView> {
    if person.works_by_year.len() < 2 && person.cites_by_year.len() < 2 {
        return None;
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let this_year = 1970 + i64::try_from(now / 31_556_952).unwrap_or(0);
    let series = |name: &str, list: &[Year]| {
        let values: Vec<_> =
            list.iter().filter(|y| y.year <= this_year).map(|y| (y.year.to_string(), y.count, None)).collect();
        (values.len() > 1).then(|| kit::Series { name: name.to_owned(), values })
    };
    let series: Vec<_> = [
        series(t.s("rr-rs-works-by-year", "Works"), &person.works_by_year),
        series(t.s("rr-rs-cites-by-year", "Citations"), &person.cites_by_year),
    ]
    .into_iter()
    .flatten()
    .collect();
    let figure = kit::bars_scaled(
        true,
        true,
        series,
        t.s("pp-rs-years-unit", "Per year"),
        t.s("pp-rs-years-caption", "OpenAlex counts by year. Works and citations are each drawn on their own scale. The latest year is still open."),
        "pp-rs-years",
        Some(t.s("rr-wk-time-year", "Year")),
    );
    Some(kit::part(t.s("pp-rs-years", "By year"), "by-year", true, figure))
}

fn sheet(t: T, person: &Researcher, state: Option<rindex_panel::State>) -> AnyView {
    let measured = state.as_ref().filter(|s| s.status == "done").map(|s| s.r);
    let mut rows = vec![kit::Fact {
        label: "OpenAlex".to_owned(),
        value: person.id.clone().into_any(),
        copy: Some(person.id.clone()),
        typed: false,
    }];
    let orcid = person.orcid.clone().filter(|o| !o.is_empty());
    let orcid_at = orcid.as_ref().map(|o| ["https://orcid.org/", o].concat());
    if let (Some(orcid), Some(at)) = (&orcid, &orcid_at) {
        rows.push(kit::Fact {
            label: "ORCID".to_owned(),
            value: outside(at.clone(), orcid.clone()),
            copy: Some(orcid.clone()),
            typed: false,
        });
    }
    if !person.alternate_names.is_empty() {
        let names = person.alternate_names.join("; ");
        rows.push(fact(t.s("pp-rs-also-as", "Also written as"), view! { <bdi dir="auto">{names}</bdi> }, false));
    }
    rows.push(fact(t.s("pp-rs-col-works", "Works"), kit::fig(person.works), true));
    rows.push(fact(t.s("pp-rs-col-citations", "Citations"), kit::fig(person.citations), true));
    if let Some(h) = person.h {
        rows.push(fact(t.s("pp-rs-col-h", "H-index"), kit::fig(h), true));
    }
    if let Some(i10) = person.i10 {
        rows.push(fact(t.s("pp-rs-col-i10", "I10-index"), kit::fig(i10), true));
    }
    let typed: Vec<String> = [
        Some(t.with("pp-works-count", "{{n}} works", &[("n", &kit::fig(person.works))]).into_owned()),
        Some(t.with("pp-rs-cited", "cited {{n}}", &[("n", &kit::fig(person.citations))]).into_owned()),
        person.h.map(|h| t.with("pp-rs-h-typed", "h {{n}}", &[("n", &kit::fig(h))]).into_owned()),
    ]
    .into_iter()
    .flatten()
    .collect();
    let typed = typed
        .into_iter()
        .enumerate()
        .map(|(i, part)| view! { {(i > 0).then_some(" · ")}<bdi>{part}</bdi> })
        .collect_view();
    let places = (!person.institutions.is_empty()).then(|| {
        person
            .institutions
            .iter()
            .enumerate()
            .map(|(i, inst)| view! { {(i > 0).then_some(" · ")}<bdi dir="auto">{inst.name.clone()}</bdi> })
            .collect_view()
            .into_any()
    });
    let here = author_href(&person.id);
    let first = match measured {
        Some(r) => t.with("pp-rs-r-act", "r-index {{r}}", &[("r", &kit::fig(r))]).into_owned(),
        None => t.s("pp-rs-measure-act", "Measure the r-index").to_owned(),
    };
    let actions = view! {
        <a class="pp-act" href=[here.as_str(), "#r-index"].concat() data-primary="" data-rr-first-act="">{first}</a>
        {kit::act([here.as_str(), "/works"].concat(), t.s("pp-pl-papers-act", "Papers"), false)}
        {orcid_at.map(|at| kit::out(at, t.s("pp-rs-orcid-act", "ORCID")))}
    };
    let placard = view! {
        <header class="pp-record">
            <p class="pp-kind">{t.s("pp-rs-kind", "Researcher")}</p>
            <h1 class="pp-title"><bdi dir="auto">{person.name.clone()}</bdi></h1>
            {places.map(|places| view! { <p class="pp-line">{places}</p> })}
            <p class="pp-line pp-line--typed">{typed}</p>
            <div class="pp-actline">{actions}</div>
        </header>
    };
    // The facts of Wikidata and ROR come after the page is up: their source can be slow (`browser/research`).
    let record = view! { {kit::facts(rows)}<div data-rr-facts=person.id.clone()></div> };
    let rindex = view! {
        {rindex_panel::panel(t, &person.id, &person.name, state)}
        <p>{kit::act("/rmh-research/r-index".to_owned(), t.s("pp-rs-how", "How the r-index is worked out"), false)}</p>
    };
    let mut topics = person.topics.iter().take(12).peekable();
    let topics = topics.peek().is_some().then(|| {
        let rows = topics
            .map(|topic| {
                let to = href("/rmh-research/search", &[("q", Some(&topic.name))]);
                view! {
                    <li>
                        <div>
                            <div class="pp-rs-topic">
                                <a class="pp-act" href=to><bdi dir="auto">{topic.name.clone()}</bdi></a>
                                <span class="pp-data pp-rs-n">{kit::fig(topic.count)}</span>
                            </div>
                        </div>
                    </li>
                }
            })
            .collect_view();
        kit::part(t.s("rr-wk-topics", "Topics"), "topics", false, view! { <ul class="pp-rows">{rows}</ul> })
    });
    kit::body((
        placard,
        kit::part(t.s("pp-rs-record", "Record"), "record", false, record),
        kit::part(t.s("rr-rp-title", "The r-index"), "r-index", false, rindex),
        by_year(t, person),
        topics,
        profile(t, person),
    ))
}

pub fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = words();
    let id = address.param("authorId");
    // A name of the retired archive, an ORCID that has its id and an unknown researcher are React's to redirect or
    // refuse.
    if !ids::is_author_address(id) {
        return None;
    }
    let path = author_href(id).replace("%3A", ":");
    let person = match answers.0.first().map(|a| a.status) {
        Some(200..300) => match answers.said::<Found>(0)? {
            Said::Found(found) => Some(found.researcher),
            Said::Missing => return None,
        },
        Some(404) => return None,
        _ => None,
    };
    let kind = t.s("pp-rs-kind", "Researcher");
    let (title, description, page) = match &person {
        Some(person) if person.id != id => return None,
        Some(person) => {
            let at = person.institution.as_ref().filter(|i| !i.name.is_empty());
            let at = at.map(|i| [", ", &i.name].concat()).unwrap_or_default();
            let mut description = format!(
                "{}{at}. {} papers, {} citations, h-index {}. Measure their r-index, read and cite their work on RMH Research.",
                person.name,
                person.works,
                person.citations,
                person.h.unwrap_or(0)
            );
            if description.chars().count() > 300 {
                let cut: String = description.chars().take(299).collect();
                description = [cut.trim_end(), "…"].concat();
            }
            let state = answers.found::<rindex_panel::Answer>(1).and_then(|a| a.state);
            (format!("{} | RMH Research", person.name), description, sheet(t, person, state))
        }
        None => {
            let failed = kit::part(
                kind,
                "",
                false,
                kit::failed(t.s("pp-rs-failed", "OpenAlex did not answer, so the researcher is missing.")),
            );
            let placard =
                kit::record(kit::Record { kind: kind.to_owned(), title: kind.to_owned(), ..kit::Record::default() });
            (
                "Researcher | RMH Research".to_owned(),
                "A researcher on RMH Research: their papers, citations and r-index.".to_owned(),
                kit::body((placard, failed)),
            )
        }
    };
    let head = Head { title, description, path, image: Some(card("author", id)), ..Head::default() };
    let mut sheet = Sheet::new("author");
    sheet.held = person.as_ref().map(|p| super::Held {
        kind: kind.to_owned(),
        title: p.name.clone(),
        meta: p.institutions.first().map(|i| i.name.clone()).unwrap_or_default(),
    });
    drawn(frame(sheet, page)).map(|d| d.with_head(head))
}

// --- The facts of Wikidata and ROR, a part the script fetches ---

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Wikidata {
    url: String,
    fields_of_work: Vec<String>,
    employers: Vec<String>,
    awards: Vec<Award>,
    educated_at: Vec<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Award {
    label: String,
    year: Option<i64>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Ror {
    name: String,
    website: Option<String>,
    country: Option<String>,
    established: Option<i64>,
    types: Vec<String>,
    url: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Facts {
    wikidata: Option<Wikidata>,
    institutions: Vec<Ror>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct FactsAnswer {
    facts: Option<Facts>,
}

/// `labels` is the language Wikidata labels in: the reader's base one.
pub fn facts_asks(address: &Address) -> Vec<String> {
    let lang =
        address.query("labels").filter(|l| (2..=3).contains(&l.len()) && l.bytes().all(|b| b.is_ascii_lowercase()));
    let id = address.query("id");
    vec![href("/api/research/researcher/facts", &[("id", id), ("lang", Some(lang.unwrap_or("en")))])]
}

/// A ROR organisation type in the reader's language; an unknown one is left out.
fn ror_type(t: T, kind: &str) -> Option<&'static str> {
    Some(match kind {
        "education" => t.s("rr-ror-education", "Education"),
        "funder" => t.s("rr-ror-funder", "Funder"),
        "healthcare" => t.s("rr-ror-healthcare", "Healthcare"),
        "company" => t.s("rr-ror-company", "Company"),
        "archive" => t.s("rr-ror-archive", "Archive"),
        "nonprofit" => t.s("rr-ror-nonprofit", "Nonprofit"),
        "government" => t.s("rr-ror-government", "Government"),
        "facility" => t.s("rr-ror-facility", "Facility"),
        "other" => t.s("rr-ror-other", "Other"),
        _ => return None,
    })
}

pub fn facts_part(_: &Address, answers: &Answers) -> Option<Drawn> {
    let t = words();
    let facts = answers.found::<FactsAnswer>(0).and_then(|a| a.facts).unwrap_or_default();
    let mut rows = Vec::new();
    let mut add = |label: &str, items: Vec<String>| {
        if !items.is_empty() {
            let items = items.join("; ");
            rows.push(fact(label, view! { <bdi dir="auto">{items}</bdi> }, false));
        }
    };
    let mut source = None;
    if let Some(w) = facts.wikidata {
        let awards = w.awards.into_iter().map(|a| match a.year {
            Some(year) => format!("{} ({year})", a.label),
            None => a.label,
        });
        add(t.s("rr-rs-fields-of-work", "Fields of work"), w.fields_of_work);
        add(t.s("rr-rs-employers", "Employers"), w.employers);
        add(t.s("rr-rs-awards", "Awards"), awards.collect());
        add(t.s("rr-rs-education", "Educated at"), w.educated_at);
        source = Some(w.url);
    }
    // A record with nothing in it and no institution is not worth rows.
    if rows.is_empty() && facts.institutions.is_empty() {
        return drawn(());
    }
    if !facts.institutions.is_empty() {
        let list = facts
            .institutions
            .into_iter()
            .map(|inst| {
                let web = inst.website.filter(|w| {
                    let low = w.to_ascii_lowercase();
                    low.starts_with("http://") || low.starts_with("https://")
                });
                let name = view! { <bdi dir="auto">{inst.name}</bdi> };
                let name = match web {
                    Some(to) => view! { <a class="pp-link" href=to target="_blank" rel="noopener noreferrer">{name}</a> }.into_any(),
                    None => name.into_any(),
                };
                let types: Vec<_> = inst.types.iter().filter_map(|k| ror_type(t, k)).collect();
                // The script writes the country's name in the reader's language for its code.
                let country = inst
                    .country
                    .filter(|c| !c.is_empty())
                    .map(|code| view! { <span data-rr-country=code.clone()>{code.clone()}</span> }.into_any());
                let rest = [inst.established.map(|y| y.to_string()), (!types.is_empty()).then(|| types.join(", "))];
                let parts: Vec<AnyView> =
                    country.into_iter().chain(rest.into_iter().flatten().map(|s| s.into_any())).collect();
                let parts = parts
                    .into_iter()
                    .enumerate()
                    .map(|(i, part)| view! { {(i > 0).then_some(" · ")}{part} })
                    .collect_view();
                view! {
                    <li class="pp-rs-fact">
                        <span>{name}</span>
                        <span class="pp-rs-sub">{parts}" · "{outside(inst.url, t.s("rr-rs-from-ror", "From ROR").to_owned())}</span>
                    </li>
                }
            })
            .collect_view();
        rows.push(fact(t.s("rr-rs-institutions", "Institutions"), view! { <ul class="pp-rs-list">{list}</ul> }, false));
    }
    if let Some(url) = source {
        rows.push(fact(
            t.s("pp-rs-source", "Source"),
            outside(url, t.s("rr-rs-from-wikidata", "From Wikidata").to_owned()),
            false,
        ));
    }
    drawn(view! { <div class="pp-rs-sep">{kit::facts(rows)}</div> })
}
