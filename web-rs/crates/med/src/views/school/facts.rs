//! The Facts tab: the entering class, the curriculum, the AAMC admissions facts and the MD-PhD program
//! (`ui/facts/*`), and the school's own tiles and links (`SchoolFacts.tsx`). One request serves the four panels.

mod admissions;
mod curriculum;
mod entering;
pub mod fmt;
mod mdphd;
pub mod rules;
pub mod source_ref;

use leptos::prelude::*;
use serde::Deserialize;
use site_ui::address::Address;
use site_ui::i18n::use_t;

pub use entering::kind_label;

use crate::query::{Query, use_query};
use crate::views::school::interviews::{Detail, detail_path};

/// Whether this tab is drawn yet: until then its address is React's.
pub const READY: bool = true;

fn path(slug: &str) -> String {
    super::data::facts_path(slug)
}

/// What the tab asks of the API when the page is opened on it (`admit`: the reader's source is in the address).
pub fn asks(slug: &str, _address: &Address) -> Vec<String> {
    vec![path(slug)]
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Fact {
    kind: String,
    report: String,
    cycle_year: i32,
    value: Option<String>,
    printed: Option<String>,
    num: Option<f64>,
    note: Option<String>,
    source_url: String,
    source_label: String,
    checked_on: String,
    page: Option<u32>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Facts {
    #[serde(default)]
    facts: Vec<Fact>,
    mdphd: Option<mdphd::MdPhd>,
    #[serde(default)]
    classes: Vec<entering::Class>,
}

/// Placeholder rows in a panel, while an answer is on its way.
pub fn placeholder(rows: usize) -> impl IntoView {
    view! {
        <section aria-hidden="true" class="medapp-section medapp-section--panel">
            {(0..rows).map(|_| view! { <span class="medapp-skeleton h-4 w-48 max-w-full"></span> }).collect_view()}
        </section>
    }
}

/// An answer that failed: the words and a way to ask again.
fn failed<T: Send + Sync + 'static>(query: Query<T>, title: &'static str) -> AnyView {
    view! { <crate::ui::MedEmpty title=title on_retry=Callback::new(move |()| query.refetch()) /> }.into_any()
}

#[component]
pub fn FactsTab(#[prop(into)] slug: String) -> impl IntoView {
    let t = use_t("medschools");
    let detail = {
        let slug = slug.clone();
        use_query::<Detail>(move || Some(detail_path(&slug)))
    };
    let facts = {
        let slug = slug.clone();
        use_query::<Facts>(move || Some(path(&slug)))
    };
    move || {
        let Some(detail) = detail.data.get() else { return placeholder(6).into_any() };
        let school = &detail.school;
        let admit = detail.links.iter().find(|l| l.source == "ADMIT").map(|l| l.href.clone());
        let md = school.degree == "MD";
        match facts.data.get() {
            Some(data) => view! {
                {entering::entering_class(&data.classes, &school.short_name, &school.degree)}
                {curriculum::curriculum(&data.facts, admit)}
                {md.then(|| admissions::admissions(&data.facts))}
                {data.mdphd.as_ref().map(|m| mdphd::program(m, &school.degree))}
            }
            .into_any(),
            None if facts.error.get().is_some() => view! {
                {failed(facts, t.s("curriculum-load-failed", "Could not load the curriculum."))}
                {md.then(|| failed(facts, t.s("facts-load-failed", "Could not load the admissions facts.")))}
            }
            .into_any(),
            None => view! {
                {placeholder(4)}
                {md.then(|| placeholder(4))}
            }
            .into_any(),
        }
    }
}

/// Interview format and type as tiles, then the school's own pages as link buttons, under the school's name.
#[component]
pub fn SchoolFacts(#[prop(into)] slug: String) -> impl IntoView {
    let t = use_t("medschools");
    let detail = use_query::<Detail>(move || Some(detail_path(&slug)));
    move || {
        let detail = detail.data.get()?;
        let school = &detail.school;
        let is_do = school.degree == "DO";
        let rows: Vec<(&'static str, String)> = [
            (t.s("school-fact-format", "Interview format"), &school.interview_format),
            (t.s("school-fact-type", "Interview type"), &school.interview_type),
        ]
        .into_iter()
        .filter_map(|(label, value)| Some((label, value.clone().filter(|v| !v.is_empty())?)))
        .collect();
        let admissions = if is_do {
            t.s("school-fact-admissions-do", "DO admissions")
        } else {
            t.s("school-fact-admissions-md", "MD admissions")
        };
        let mdphd = if is_do {
            t.s("school-fact-mdphd-do", "DO-PhD program")
        } else {
            t.s("school-fact-mdphd-md", "MD-PhD program")
        };
        let links: Vec<(&'static str, String)> = [
            (t.s("school-fact-website", "Website"), &school.website),
            (admissions, &school.admissions_url),
            (mdphd, &school.mdphd_url),
        ]
        .into_iter()
        .filter_map(|(label, url)| Some((label, url.clone().filter(|u| !u.is_empty())?)))
        .collect();
        (!rows.is_empty() || !links.is_empty()).then(|| {
            view! {
                <div class="medapp-facts">
                    {(!rows.is_empty())
                        .then(|| {
                            view! {
                                <dl class="medapp-tiles">
                                    {rows
                                        .into_iter()
                                        .map(|(label, value)| {
                                            view! {
                                                <div class="medapp-tile">
                                                    <dt>{label}</dt>
                                                    <dd>{value}</dd>
                                                </div>
                                            }
                                        })
                                        .collect_view()}
                                </dl>
                            }
                        })}
                    {(!links.is_empty())
                        .then(|| {
                            view! {
                                <ul class="medapp-tilelinks">
                                    {links
                                        .into_iter()
                                        .map(|(label, url)| {
                                            view! {
                                                <li>
                                                    <a
                                                        class="medapp-tilelink"
                                                        href=url
                                                        target="_blank"
                                                        rel="noopener noreferrer"
                                                    >
                                                        {label}
                                                    </a>
                                                </li>
                                            }
                                        })
                                        .collect_view()}
                                </ul>
                            }
                        })}
                </div>
            }
        })
    }
}
