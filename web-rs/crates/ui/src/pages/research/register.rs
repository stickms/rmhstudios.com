//! /rmh-research/authors (`places/ResearchersPlace.tsx`, `RegisterPage.tsx`): the researchers whose r-index has been
//! measured here, highest first.

use leptos::prelude::*;
use serde::Deserialize;

use super::place::{Face, Place, State, place};
use super::types::FieldRef;
use super::{Sheet, frame, kit, words};
use crate::address::{Address, href};
use crate::calc::research::{author_href, fields};
use crate::pages::{Answers, Drawn, drawn};

const PATH: &str = "/rmh-research/authors";

#[derive(Deserialize, Default)]
#[serde(default)]
struct Entry {
    id: String,
    name: String,
    institution: Option<String>,
    r: i64,
    h: Option<i64>,
    works: i64,
    field: Option<FieldRef>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Register {
    total: i64,
    per_page: i64,
    entries: Vec<Entry>,
}

fn number(value: Option<&str>, least: i64, most: i64) -> Option<i64> {
    value
        .filter(|v| v.len() <= 5 && v.bytes().all(|b| b.is_ascii_digit()))
        .and_then(|v| v.parse().ok())
        .filter(|n| (least..=most).contains(n))
}

fn read(address: &Address) -> (Option<i64>, i64) {
    (number(address.query("field"), 11, 36), number(address.query("page"), 2, 50).unwrap_or(1))
}

fn at(path: &str, field: Option<i64>, page: i64) -> String {
    let field = field.map(|f| f.to_string());
    let page = (page > 1).then(|| page.to_string());
    href(path, &[("field", field.as_deref()), ("page", page.as_deref())])
}

pub fn asks(address: &Address) -> Vec<String> {
    let (field, page) = read(address);
    let field = field.map(|f| f.to_string());
    vec![href("/api/research/register", &[("field", field.as_deref()), ("page", Some(&page.to_string()))])]
}

/// The field picker: a form the script sends on change.
fn pick(field: Option<i64>) -> impl IntoView {
    let t = words();
    let label = t.s("pp-rg-field-label", "Measured researchers in");
    let groups = fields::DOMAINS
        .into_iter()
        .map(|domain| {
            let options = fields::in_domain(domain)
                .map(|(id, _)| view! { <option value=id selected=field == Some(id)>{kit::field_name(t, id, "")}</option> })
                .collect_view();
            view! { <optgroup label=kit::domain_name(t, domain)>{options}</optgroup> }
        })
        .collect_view();
    view! {
        <form class="pp-pick" action=PATH method="get">
            <label class="pp-field-label pp-vh" for="pp-rg-pick">{label}</label>
            <select id="pp-rg-pick" class="pp-pick-select" name="field" data-rr-field="">
                <option value="">{t.s("rr-sr-any-field", "Any field")}</option>
                {groups}
            </select>
            <noscript><button type="submit" class="pp-act">{t.s("rr-nav-search", "Search")}</button></noscript>
        </form>
        <p class="pp-note">{t.s("pp-rg-order", "Highest r-index first.")}</p>
    }
}

pub fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = words();
    let (field, page) = read(address);
    let data: Option<Register> = answers.found(0);
    let title = t.s("pp-rg-title", "Researchers");
    let (per_page, total) = data.as_ref().map_or((25, 0), |d| (d.per_page.max(1), d.total));
    let pages = if data.is_some() { ((total + per_page - 1) / per_page).clamp(1, 50) } else { 1 };
    let range = |p: i64| {
        let (from, to) = ((p - 1) * per_page + 1, p * per_page);
        let to = if data.is_some() { to.min(total) } else { to };
        t.with("pp-pl-rs-range", "Researchers {{from}} to {{to}}", &[("from", &kit::fig(from)), ("to", &kit::fig(to))])
            .into_owned()
    };
    let door = |p: i64| (at(PATH, field, p), range(p));
    let way = |href: &str, title: &str| (href.to_owned(), title.to_owned());
    let prev = if page > 1 {
        Some(door(page - 1))
    } else {
        field.is_none().then(|| way("/rmh-research/fields", t.s("pp-fields-title", "Fields")))
    };
    let next = if data.is_some() && page < pages {
        Some(door(page + 1))
    } else {
        field.is_none().then(|| way("/rmh-research/reports", t.s("pp-nav-reports", "Reports")))
    };
    let lobby = way("/rmh-research", t.s("lk-crumb-home", "RMH Research"));
    let back = if field.is_some() { vec![way(PATH, title), lobby] } else { vec![lobby] };
    let field_name = field.map(|id| kit::field_name(t, id, ""));
    let (line, state) = match &data {
        None => (
            String::new(),
            State::Failed(t.s("pp-pl-rg-failed", "The list of researchers did not load. Try again.").to_owned()),
        ),
        Some(d) if d.entries.is_empty() => {
            let sentence = match &field_name {
                Some(name) => {
                    t.with("pp-rg-empty-field", "Nobody measured in {{field}} yet.", &[("field", name)]).into_owned()
                }
                None => t.s("pp-rg-empty", "Nobody measured in this field yet.").to_owned(),
            };
            (String::new(), State::Empty(sentence))
        }
        Some(d) => {
            let mut sheets = Vec::new();
            if let Some(name) = &field_name {
                sheets.push(Face {
                    href: PATH.to_owned(),
                    title: name.clone(),
                    kind: t.s("pp-rg-field", "Field").to_owned(),
                    current: true,
                    role: "choice",
                    ..Face::default()
                });
            }
            for entry in &d.entries {
                let mut note = vec![t.with("pp-silo-r-value", "r {{r}}", &[("r", &kit::fig(entry.r))]).into_owned()];
                let h = entry.h.map(|h| t.with("pp-rs-h-typed", "h {{n}}", &[("n", &kit::fig(h))]).into_owned());
                let works = t.with("pp-works-count", "{{n}} works", &[("n", &kit::fig(entry.works))]).into_owned();
                note.push(h.into_iter().chain([works]).collect::<Vec<_>>().join(" · "));
                note.extend(entry.field.as_ref().map(|f| kit::field_name(t, f.id, &f.name)));
                sheets.push(Face {
                    href: author_href(&entry.id),
                    title: entry.name.clone(),
                    kind: t.s("pp-rs-kind", "Researcher").to_owned(),
                    meta: entry.institution.clone().unwrap_or_default(),
                    note: note.join(" · "),
                    current: false,
                    role: "leaf",
                });
            }
            let line = if d.total > 0 {
                t.with("pp-rg-typed", "{{n}} measured", &[("n", &kit::fig(d.total))]).into_owned()
            } else {
                String::new()
            };
            (line, State::Ready(sheets))
        }
    };
    let find = kit::ask(kit::Ask {
        label: Some(t.s("pp-rg-find", "Find a researcher")),
        authors: true,
        ..kit::Ask::page(String::new())
    });
    let extra = view! {
        <div class="pp-rg-find" data-rr-ask-hash="r-index">{find}</div>
        {kit::part(t.s("pp-rg-field", "Field"), "field", false, pick(field))}
    };
    drawn(frame(
        Sheet::new("authors"),
        place(
            Place {
                title: title.to_owned(),
                kind: String::new(),
                label: title.to_owned(),
                line,
                state,
                back,
                prev,
                next,
            },
            extra,
        ),
    ))
}
