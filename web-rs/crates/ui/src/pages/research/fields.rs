//! /rmh-research/fields and a field (`places/FieldsPlace.tsx`, `FieldPlace.tsx` and their builders).

use leptos::prelude::*;
use serde::Deserialize;

use super::place::{Face, Place, State, place};
use super::types::Work;
use super::{Sheet, frame, home, kit, words};
use crate::address::{Address, href};
use crate::calc::research::{fields, paper_href};
use crate::dates::{Day, Moment};
use crate::i18n::T;
use crate::pages::{Answers, Drawn, Head, Image, drawn};
use crate::viewer::use_user;

/// The version in a research card's address (`RESEARCH_CARD_VERSION`).
pub(super) fn card(kind: &str, id: &str) -> Image {
    let url = ["/api/og/research/", kind, "/", &crate::address::segment(id), "?v=rr-2"].concat();
    Image { url, size: Some((1200, 630)), alt: None }
}

/// The next UTC midnight, when the OpenAlex day resets: for an answer that names no reopening time.
pub(super) fn next_midnight() -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
    let day = 86_400_000_i64;
    Moment::from_ms((i64::try_from(now).unwrap_or(0) / day + 1) * day).iso()
}

/// A sentence with `{{time}}` as `\u{e000}`, the time in its place: UTC as the server says it, the reader's own once
/// the script has it.
pub(super) fn timed(sentence: &str, iso: Option<&str>) -> AnyView {
    let iso = iso.map_or_else(next_midnight, str::to_owned);
    let clock = [iso.get(11..16).unwrap_or_default(), " UTC"].concat();
    let time = view! { <time datetime=iso.clone() data-rr-local="">{clock}</time> }.into_any();
    kit::linkify(sentence, vec![time]).into_any()
}

/// A date or name set inside a line of another direction keeps its own order.
fn isolate(value: &str) -> String {
    ["\u{2068}", value, "\u{2069}"].concat()
}

#[derive(Deserialize, Default, Clone)]
struct Count {
    id: i64,
    count: i64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Pulse {
    since: String,
    total: i64,
    fields: Vec<Count>,
}

fn since(iso: &str) -> String {
    let full = if iso.len() == 10 { [iso, "T00:00:00Z"].concat() } else { iso.to_owned() };
    Moment::read(&full).map(|m| m.day(Day::Long)).unwrap_or_default()
}

pub fn index_asks(_: &Address) -> Vec<String> {
    vec!["/api/research/pulse".to_owned()]
}

fn articles(t: T, n: i64) -> String {
    let count = usize::try_from(n).unwrap_or(0);
    t.count("rr-silo-articles", "{{n}} article", "{{n}} articles", count).replace("{{n}}", &kit::fig(n))
}

/// "As a table" with the table under it.
fn as_table(id: &'static str, table: impl IntoView + 'static) -> impl IntoView {
    let t = words();
    view! {
        <div>
            <button type="button" class="pp-act" aria-expanded="false" aria-controls=id data-rr-as-table="" data-figure=t.s("pp-as-figure", "As a figure")>
                {t.s("pp-as-table", "As a table")}
            </button>
        </div>
        <div id=id class="pp-vh">{table}</div>
    }
}

pub fn index(_: &Address, answers: &Answers) -> Option<Drawn> {
    let t = words();
    let pulse: Option<Pulse> = answers.found(0);
    let count_of = |id: i64| pulse.as_ref().and_then(|p| p.fields.iter().find(|f| f.id == id)).map(|f| f.count);
    let kind = t.s("pp-field-kind", "Field");
    let mut sheets = Vec::new();
    for domain in fields::DOMAINS {
        for (id, slug) in fields::in_domain(domain) {
            sheets.push(Face {
                href: fields::href(slug),
                title: kit::field_name(t, id, ""),
                kind: kind.to_owned(),
                meta: kit::domain_name(t, domain).to_owned(),
                note: count_of(id).filter(|n| *n > 0).map(|n| articles(t, n)).unwrap_or_default(),
                current: false,
                role: "place",
            });
        }
    }
    // Topics is a member's own tool.
    if use_user().is_some() {
        sheets.push(Face {
            href: "/rmh-research/topics".to_owned(),
            kind: t.s("rr-tp-topic", "Topic").to_owned(),
            title: t.s("rr-wk-topics", "Topics").to_owned(),
            role: "leaf",
            ..Face::default()
        });
    }
    let title = t.s("pp-fields-title", "Fields");
    let line = match &pulse {
        Some(p) if p.total > 0 => t
            .with(
                "pp-fields-typed",
                "{{n}} articles since {{date}} in 26 fields",
                &[("n", &kit::fig(p.total)), ("date", &isolate(&since(&p.since)))],
            )
            .into_owned(),
        _ => t.s("pp-fields-typed-none", "26 fields in four domains").to_owned(),
    };
    let failed = pulse.is_none().then(|| {
        kit::part(
            t.s("pp-fields-failed-label", "Counts"),
            "",
            false,
            kit::failed(t.s("pp-fields-failed", "OpenAlex did not answer, so the counts are missing.")),
        )
    });
    let census = pulse.as_ref().map(|_| {
        let mut rows = Vec::new();
        for domain in fields::DOMAINS {
            for (id, _) in fields::in_domain(domain) {
                rows.push(vec![
                    kit::field_name(t, id, "").into_any(),
                    kit::domain_name(t, domain).into_any(),
                    kit::fig(count_of(id).unwrap_or(0)).into_any(),
                ]);
            }
        }
        let columns = [t.s("pp-fields-col-field", "Field"), t.s("pp-fields-col-domain", "Domain"), t.s("pp-fields-col-count", "Articles")];
        let table = kit::table(t.s("pp-fields-table", "Articles by main field"), &columns, &[false, false, true], rows);
        kit::part(
            t.s("pp-fields-census", "Census"),
            "",
            true,
            view! { <p class="pp-fl-caption">{t.s("pp-fields-caption", "OpenAlex, articles by main field.")}</p>{as_table("pp-fields-table", table)} },
        )
    });
    let lobby = ("/rmh-research".to_owned(), t.s("lk-crumb-home", "RMH Research").to_owned());
    drawn(frame(
        Sheet::new("fields"),
        place(
            Place {
                title: title.to_owned(),
                kind: String::new(),
                label: title.to_owned(),
                line,
                state: State::Ready(sheets),
                back: vec![lobby.clone()],
                prev: Some(lobby),
                next: Some(("/rmh-research/authors".to_owned(), t.s("pp-nav-register", "Researchers").to_owned())),
            },
            (failed, census),
        ),
    ))
}

pub fn asks(address: &Address) -> Vec<String> {
    vec![href("/api/research/field", &[("slug", Some(address.param("fieldId")))]), "/api/research/pulse".to_owned()]
}

#[derive(Deserialize, Default)]
struct Topic {
    name: String,
    count: i64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Feed {
    results: Vec<Work>,
    top_topics: Vec<Topic>,
    mode: String,
    until: Option<String>,
}

pub fn field(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = words();
    // A retired or numbered address is React's to redirect, an unknown one its to refuse.
    let (id, slug, domain) = fields::by_slug(address.param("fieldId"))?;
    let name = kit::field_name(t, id, "");
    let feed: Option<Feed> = answers.found(0);
    let pulse: Option<Pulse> = answers.found(1);
    let domain_name = kit::domain_name(t, domain);
    let typed = match pulse.as_ref().and_then(|p| Some((p, p.fields.iter().find(|f| f.id == id)?.count))) {
        Some((p, n)) if n > 0 => t
            .count(
                "pp-pl-field-typed",
                "{{domain}} · {{n}} article since {{since}}",
                "{{domain}} · {{n}} articles since {{since}}",
                usize::try_from(n).unwrap_or(0),
            )
            .replace("{{domain}}", &isolate(domain_name))
            .replace("{{n}}", &kit::fig(n))
            .replace("{{since}}", &isolate(&since(&p.since))),
        _ => domain_name.to_owned(),
    };
    let state = match &feed {
        None => State::Failed(
            t.s("pp-field-failed", "OpenAlex did not answer, so the field’s papers are missing.").to_owned(),
        ),
        Some(feed) => {
            let mut seen: Vec<&str> = Vec::new();
            let mut sheets: Vec<Face> = Vec::new();
            for work in &feed.results {
                let Some(to) = paper_href(&work.id, work.locations.landing_url.as_deref()) else { continue };
                if !work.id.is_empty() && seen.contains(&work.id.as_str()) {
                    continue;
                }
                seen.push(&work.id);
                let title = match work.title.trim() {
                    "" => t.s("rr-untitled", "Untitled").to_owned(),
                    title => title.to_owned(),
                };
                sheets.push(Face {
                    href: to,
                    title,
                    kind: t.s("rr-kind-paper", "Paper").to_owned(),
                    meta: home::byline(t, work),
                    note: work.field.as_ref().map(|f| kit::field_name(t, f.id, &f.name)).unwrap_or_default(),
                    current: false,
                    role: "leaf",
                });
                if sheets.len() >= 12 {
                    break;
                }
            }
            let papers = sheets.len();
            let mut names: Vec<&str> = Vec::new();
            for topic in &feed.top_topics {
                let topic_name = topic.name.trim();
                if topic_name.is_empty() || names.contains(&topic_name) {
                    continue;
                }
                names.push(topic_name);
                let id = id.to_string();
                sheets.push(Face {
                    href: href(
                        "/rmh-research/search",
                        &[("q", Some(topic_name)), ("field", Some(&id)), ("sort", Some("cited"))],
                    ),
                    kind: t.s("rr-tp-topic", "Topic").to_owned(),
                    title: topic_name.to_owned(),
                    meta: t.with("pp-works-count", "{{n}} works", &[("n", &kit::fig(topic.count))]).into_owned(),
                    note: String::new(),
                    current: false,
                    role: "place",
                });
                if names.len() >= 10 {
                    break;
                }
            }
            if papers == 0 && names.is_empty() {
                State::Empty(t.s("pp-field-none", "No papers in this field have been counted yet.").to_owned())
            } else {
                sheets.push(Face {
                    href: format!("/rmh-research/authors?field={id}"),
                    kind: t.s("pp-rs-kind", "Researcher").to_owned(),
                    title: t.with("pp-field-people-act", "Researchers in {{field}}", &[("field", &name)]).into_owned(),
                    role: "place",
                    ..Face::default()
                });
                State::Ready(sheets)
            }
        }
    };
    let top = feed.as_ref().filter(|f| f.mode == "top").map(|f| {
        let sentence = t.with(
            "rr-rs-works-top",
            "The ten most cited papers. The full list returns after {{time}}.",
            &[("time", &"\u{e000}")],
        );
        view! { <p class="pp-note">{timed(&sentence, f.until.as_deref())}</p> }
    });
    let search = t.with("pp-field-search", "Search in {{field}}", &[("field", &name)]).into_owned();
    let act = kit::part(&name, "", false, kit::act(format!("/rmh-research/search?field={id}"), search, true));
    let english = kit::FIELDS.iter().find(|f| f.0 == id).map_or("", |f| f.1);
    let head = Head {
        title: format!("{english} | RMH Research"),
        description: format!(
            "{english} on RMH Research: what the field has cited most this year, its busiest topics, and a search across its papers."
        ),
        path: fields::href(slug),
        image: Some(card("field", slug)),
        ..Head::default()
    };
    let page = place(
        Place {
            title: name.clone(),
            kind: t.s("pp-field-kind", "Field").to_owned(),
            label: t.s("pp-field-top", "Most cited").to_owned(),
            line: typed,
            state,
            back: vec![
                ("/rmh-research/fields".to_owned(), t.s("rr-nav-fields", "Fields").to_owned()),
                ("/rmh-research".to_owned(), t.s("lk-crumb-home", "RMH Research").to_owned()),
            ],
            prev: None,
            next: None,
        },
        (top, act),
    );
    drawn(frame(Sheet::new("field"), page)).map(|d| d.with_head(head))
}
