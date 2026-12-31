//! The Secondaries tab (`SecondariesTab.tsx`, `ui/secondaries/*`): the school's prompts, regular and MD-PhD apart,
//! when it decides, how long members take to return a secondary, and where each figure was read. It holds no input.

use leptos::prelude::*;
use serde::Deserialize;
use site_ui::address::{Address, segment};
use site_ui::dates::Day;
use site_ui::i18n::{T, use_t};

use super::controls;
use super::facts::source_ref::SourceRef;
use super::facts::{fmt, rules};
use super::interviews::{Detail, detail_path, program_now, program_of};
use crate::query::use_query;
use crate::ui::{MedEmpty, labels};

/// Whether this tab is drawn yet: until then its address is React's.
pub const READY: bool = true;

fn path(slug: &str, program: &str) -> String {
    format!("/api/medschools/schools/{}/secondaries?program={program}", segment(slug))
}

/// What the tab asks of the API when the page is opened on it (`admit`: the reader's source is in the address).
pub fn asks(slug: &str, address: &Address) -> Vec<String> {
    vec![path(slug, program_of(address))]
}

#[derive(Clone, Debug, Deserialize)]
struct Limit {
    kind: String,
    value: u32,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Prompt {
    text: String,
    limit: Option<Limit>,
    #[serde(default)]
    optional: bool,
    #[serde(default)]
    themes: Vec<String>,
    status: Option<String>,
    previous_text: Option<String>,
    #[serde(default)]
    cycles: Vec<i32>,
    #[serde(default)]
    sources: Vec<String>,
    last_checked_at: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Group {
    program: String,
    state: String,
    shown_cycle: i32,
    compared_with: Option<i32>,
    #[serde(default)]
    prompts: Vec<Prompt>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SourceDto {
    source: String,
    url: Option<String>,
    checked_at: Option<String>,
    status: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Policy {
    program: String,
    rolling: bool,
    evidence: String,
    url: String,
    checked_on: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Turnaround {
    program: String,
    members: f64,
    p25_days: f64,
    median_days: f64,
    p75_days: f64,
    as_of: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Secondaries {
    cycle_year: i32,
    groups: Vec<Group>,
    sources: Vec<SourceDto>,
    admissions: Vec<Policy>,
    turnaround: Vec<Turnaround>,
}

/// `year numeric, month short, day numeric`, in UTC.
fn date(iso: &str) -> String {
    fmt::day(iso, Day::Medium)
}

fn status_words(status: &str) -> &'static str {
    let t = use_t("medschools");
    match status {
        "same" => t.s("secondaries-status-same", "Same as last cycle"),
        "reworded" => t.s("secondaries-status-reworded", "Reworded"),
        "new" => t.s("secondaries-status-new", "New"),
        "gone" => t.s("secondaries-status-gone", "Not seen this cycle"),
        "last-cycle" => t.s("secondaries-status-last-cycle", "From last cycle"),
        _ => "",
    }
}

fn theme(id: &str) -> &'static str {
    let t = use_t("medschools");
    match id {
        "why-school" => t.s("secondaries-theme-why-school", "Why this school"),
        "why-medicine" => t.s("secondaries-theme-why-medicine", "Why medicine"),
        "diversity" => t.s("secondaries-theme-diversity", "Diversity"),
        "adversity" => t.s("secondaries-theme-adversity", "Adversity"),
        "challenge" => t.s("secondaries-theme-challenge", "Challenge"),
        "gap-year" => t.s("secondaries-theme-gap-year", "Gap year"),
        "service" => t.s("secondaries-theme-service", "Service"),
        "research" => t.s("secondaries-theme-research", "Research"),
        "leadership" => t.s("secondaries-theme-leadership", "Leadership"),
        "growth" => t.s("secondaries-theme-growth", "Growth"),
        "additional-info" => t.s("secondaries-theme-additional-info", "Additional information"),
        "future-goals" => t.s("secondaries-theme-future-goals", "Future goals"),
        _ => t.s("secondaries-theme-other", "Other"),
    }
}

fn limit_words(limit: &Limit) -> String {
    let t = use_t("medschools");
    let n = fmt::number(f64::from(limit.value));
    let text = if limit.kind == "WORDS" {
        t.count("secondaries-limit-words", "{{n}} word", "{{n}} words", limit.value as usize)
    } else {
        t.count("secondaries-limit-chars", "{{n}} character", "{{n}} characters", limit.value as usize)
    };
    text.replace("{{n}}", &n)
}

fn source_name(source: &str, school: &str) -> String {
    let t = use_t("medschools");
    match source {
        "ADMIT" => t.s("secondaries-source-admit", "Admit.org").to_owned(),
        "SDN" => t.s("secondaries-source-sdn", "Student Doctor Network").to_owned(),
        _ => t.s("secondaries-source-school", "{{school}} website").replace("{{school}}", school),
    }
}

/// `2023–2024 to 2025–2026, 2027–2028`: runs of consecutive cycles collapse.
fn cycle_ranges(cycles: &[i32]) -> String {
    let t = use_t("medschools");
    let mut years = cycles.to_vec();
    years.sort_unstable();
    years.dedup();
    let mut ranges: Vec<(i32, i32)> = Vec::new();
    for year in years {
        match ranges.last_mut() {
            Some(last) if year == last.1 + 1 => last.1 = year,
            _ => ranges.push((year, year)),
        }
    }
    let said: Vec<String> = ranges
        .into_iter()
        .map(|(from, to)| {
            if from == to {
                fmt::cycle(from)
            } else {
                t.s("secondaries-cycles-range", "{{from}} to {{to}}")
                    .replace("{{from}}", &fmt::cycle(from))
                    .replace("{{to}}", &fmt::cycle(to))
            }
        })
        .collect();
    fmt::list(&said, false)
}

fn prompt_row(prompt: &Prompt, school: &str, show_status: bool) -> impl IntoView + use<> {
    let t = use_t("medschools");
    let status = prompt.status.as_deref().filter(|_| show_status);
    let limit = prompt.limit.as_ref().map(|l| view! { <span class="font-mono">{limit_words(l)}</span> });
    let optional = prompt.optional.then(|| view! { <span>{t.s("secondaries-optional", "Optional")}</span> });
    let mark = status.map(|s| view! { <span>{status_words(s)}</span> });
    let facts = (limit.is_some() || optional.is_some() || mark.is_some())
        .then(|| view! { <p class="medapp-meta medapp-facts">{limit} {optional} {mark}</p> });
    let previous = prompt.previous_text.as_ref().filter(|p| status == Some("reworded") && !p.is_empty()).map(|p| {
        view! {
            <p class="medapp-meta">{t.s("secondaries-previous", "Last cycle: {{text}}").replace("{{text}}", p)}</p>
        }
    });
    let sources = prompt.sources.iter().map(|s| source_name(s, school)).collect::<Vec<_>>().join(", ");
    let mut seen = t.s("secondaries-seen", "Seen in {{cycles}}").replace("{{cycles}}", &cycle_ranges(&prompt.cycles));
    if !prompt.themes.is_empty() {
        let themes = prompt.themes.iter().map(|id| theme(id)).collect::<Vec<_>>().join(" · ");
        seen.push_str(&format!(" · {themes}"));
    }
    let checked = t
        .s("secondaries-row-checked", "{{sources}}, checked {{date}}")
        .replace("{{sources}}", &sources)
        .replace("{{date}}", &date(&prompt.last_checked_at));
    view! {
        <li>
            <p class="medapp-text">{prompt.text.clone()}</p>
            {facts}
            {previous}
            <p class="medapp-meta">{seen}</p>
            <p class="medapp-meta">{checked}</p>
        </li>
    }
}

fn source_text(t: T, s: &SourceDto, school: &str) -> String {
    let text = if s.status == "EMPTY" {
        t.s("secondaries-source-empty", "Source: {{name}}, checked {{date}}, nothing found")
    } else {
        t.s("secondaries-source-line", "Source: {{name}}, checked {{date}}")
    };
    text.replace("{{name}}", &source_name(&s.source, school))
        .replace("{{date}}", &s.checked_at.as_deref().map(date).unwrap_or_default())
}

/// The prompt sources as icons at the end of a heading row; a source with no page is attribution text only.
fn source_refs(data: &Secondaries, school: &str) -> Option<impl IntoView + use<>> {
    let t = use_t("medschools");
    (!data.sources.is_empty()).then(|| {
        view! {
            <span class="medapp-srcrefs">
                {data
                    .sources
                    .iter()
                    .map(|s| match s.url.clone().filter(|u| !u.is_empty()) {
                        Some(url) => {
                            let detail = s
                                .checked_at
                                .as_deref()
                                .map(|at| {
                                    let text = if s.status == "EMPTY" {
                                        t.s("source-checked-empty", "Checked {{date}}, nothing found")
                                    } else {
                                        t.s("source-checked", "Checked {{date}}")
                                    };
                                    text.replace("{{date}}", &date(at))
                                });
                            view! {
                                <SourceRef
                                    name=source_name(&s.source, school)
                                    detail=detail
                                    href=url
                                    attribution=source_text(t, s, school)
                                />
                            }
                                .into_any()
                        }
                        None => view! { <span class="sr-only">{source_text(t, s, school)}</span> }.into_any(),
                    })
                    .collect_view()}
            </span>
        }
    })
}

fn group(data: &Secondaries, group: &Group, detail: &Detail) -> impl IntoView + use<> {
    let t = use_t("medschools");
    let school = &detail.school.short_name;
    let not_yet = group.state == "not-yet";
    // A first year of data has nothing to compare with; before the school publishes, nothing is "gone".
    let show_status = !not_yet && group.prompts.iter().any(|p| p.status.is_some());
    let id = format!("secondaries-group-{}", group.program);
    let labelled = id.clone();
    let heading = if group.program == "REG" {
        t.s("secondaries-group-reg", "Regular prompts").to_owned()
    } else {
        t.s("secondaries-group-phd", "{{program}} prompts")
            .replace("{{program}}", labels::program("PHD", Some(&detail.school.degree)))
    };
    let phd = (group.program == "PHD").then(|| {
        view! {
            <p class="medapp-meta">
                {t
                    .s(
                        "secondaries-phd-note",
                        "These are in addition to or instead of the regular prompts. Check the school's instructions.",
                    )}
            </p>
        }
    });
    let note = if not_yet {
        Some(
            t.s("secondaries-not-yet", "This cycle's prompts are not out yet. These are from the {{cycle}} cycle.")
                .replace("{{cycle}}", &fmt::cycle(group.shown_cycle)),
        )
    } else {
        group.compared_with.filter(|_| show_status).map(|c| {
            t.s("secondaries-compared", "Compared with the {{cycle}} cycle.").replace("{{cycle}}", &fmt::cycle(c))
        })
    };
    view! {
        <section class="medapp-section medapp-section--panel" aria-labelledby=labelled>
            <div class="medapp-srcrow">
                <h2 id=id class="medapp-h2">
                    {heading}
                </h2>
                {source_refs(data, school)}
            </div>
            {phd}
            {note.map(|n| view! { <p class="medapp-meta">{n}</p> })}
            <ul class="medapp-list">
                {group.prompts.iter().map(|p| prompt_row(p, school, show_status)).collect_view()}
            </ul>
        </section>
    }
}

fn admissions(policies: &[Policy], detail: &Detail) -> Option<impl IntoView + use<>> {
    let t = use_t("medschools");
    let many = policies.len() > 1;
    (!policies.is_empty()).then(|| {
        view! {
            <section class="medapp-section medapp-section--panel">
                <h2 class="medapp-h2">{t.s("admissions-heading", "When decisions are made")}</h2>
                <ul class="medapp-list">
                    {policies
                        .iter()
                        .map(|p| {
                            let school = &detail.school.short_name;
                            let prefix = if many {
                                format!("{}: ", labels::program(&p.program, Some(&detail.school.degree)))
                            } else {
                                String::new()
                            };
                            let kind = if p.rolling {
                                t.s("admissions-rolling", "Rolling admissions")
                            } else {
                                t.s("admissions-set-dates", "Decisions on set dates")
                            };
                            let checked = date(&p.checked_on);
                            view! {
                                <li>
                                    <div class="medapp-srcrow">
                                        <p class="medapp-text font-medium">{prefix} {kind}</p>
                                        <SourceRef
                                            name=t
                                                .s("admissions-source-name", "{{school}} admissions page")
                                                .replace("{{school}}", school)
                                            detail=Some(
                                                t.s("source-checked", "Checked {{date}}").replace("{{date}}", &checked),
                                            )
                                            quote=Some(p.evidence.clone())
                                            href=rules::fragment_url(&p.url, &p.evidence)
                                            attribution=t
                                                .s(
                                                    "admissions-source",
                                                    "Source: {{school}} admissions page, checked {{date}}",
                                                )
                                                .replace("{{school}}", school)
                                                .replace("{{date}}", &checked)
                                        />
                                    </div>
                                    <p class="medapp-meta">
                                        {t.s("admissions-quote", "“{{text}}”").replace("{{text}}", &p.evidence)}
                                    </p>
                                </li>
                            }
                        })
                        .collect_view()}
                </ul>
            </section>
        }
    })
}

fn turnaround(rows: &[Turnaround], detail: &Detail) -> Option<impl IntoView + use<>> {
    let t = use_t("medschools");
    let many = rows.len() > 1;
    (!rows.is_empty()).then(|| {
        view! {
            <section class="medapp-section medapp-section--panel">
                <h2 class="medapp-h2">{t.s("turnaround-heading", "Turnaround")}</h2>
                <ul class="medapp-list">
                    {rows
                        .iter()
                        .map(|r| {
                            let prefix = if many {
                                format!("{}: ", labels::program(&r.program, Some(&detail.school.degree)))
                            } else {
                                String::new()
                            };
                            let median = t
                                .count(
                                    "turnaround-median",
                                    "Members return the secondary in a median of {{n}} day.",
                                    "Members return the secondary in a median of {{n}} days.",
                                    r.median_days as usize,
                                )
                                .replace("{{n}}", &fmt::number(r.median_days));
                            let range = t
                                .s(
                                    "turnaround-range",
                                    "The middle half took {{low}} to {{high}} days, from {{members}} members who shared. Updated {{date}}.",
                                )
                                .replace("{{low}}", &fmt::number(r.p25_days))
                                .replace("{{high}}", &fmt::number(r.p75_days))
                                .replace("{{members}}", &fmt::number(r.members))
                                .replace("{{date}}", &date(&r.as_of));
                            view! {
                                <li>
                                    <p class="medapp-text">{prefix} {median}</p>
                                    <p class="medapp-meta">{range}</p>
                                </li>
                            }
                        })
                        .collect_view()}
                </ul>
            </section>
        }
    })
}

fn loaded(data: &Secondaries, detail: &Detail) -> impl IntoView + use<> {
    let t = use_t("medschools");
    let any = !data.groups.is_empty();
    let groups = any.then(|| data.groups.iter().map(|g| group(data, g, detail)).collect_view());
    let none = (!any).then(
        || view! { <MedEmpty title=t.s("secondaries-empty", "No secondary prompts on file for this school yet.") /> },
    );
    let sources = (!any && !data.sources.is_empty()).then(|| {
        view! {
            <div class="medapp-srcrow">
                <span class="medapp-meta">{t.s("sources-label", "Sources")}</span>
                {source_refs(data, &detail.school.short_name)}
            </div>
        }
    });
    let cycle = any.then(|| {
        let text = t
            .s(
                "secondaries-cycle-note",
                "A cycle such as {{cycle}} is the application year of the class that enters in {{year}}.",
            )
            .replace("{{cycle}}", &fmt::cycle(data.cycle_year))
            .replace("{{year}}", &data.cycle_year.to_string());
        view! { <p class="medapp-meta">{text}</p> }
    });
    view! {
        <div class="medapp-tab">
            {groups}
            {none}
            {admissions(&data.admissions, detail)}
            {turnaround(&data.turnaround, detail)}
            {sources}
            {cycle}
        </div>
    }
}

/// The tab has its own program toggles, as React's does.
#[component]
pub fn SecondariesTab(#[prop(into)] slug: String) -> impl IntoView {
    let t = use_t("medschools");
    let detail = {
        let slug = slug.clone();
        use_query::<Detail>(move || Some(detail_path(&slug)))
    };
    let degree = Signal::derive(move || detail.data.get().map(|d| d.school.degree.clone()));
    let (program, set_program) = program_now(degree);
    let query = use_query::<Secondaries>(move || Some(path(&slug, program.get())));
    view! {
        <div class="medapp-tab">
            <div class="medapp-controls">
                {move || degree.get().map(|degree| controls::program_toggles(&degree, program.get(), set_program))}
            </div>
            <div class=move || if query.stale.get() { "medapp-swap medapp-stale" } else { "medapp-swap" }>
                {move || {
                    if query.error.get().is_some() {
                        return view! {
                            <MedEmpty
                                title=t.s("secondaries-load-failed", "Could not load the secondary prompts.")
                                on_retry=Callback::new(move |()| query.refetch())
                            />
                        }
                            .into_any();
                    }
                    match (query.data.get(), detail.data.get()) {
                        (Some(data), Some(detail)) => loaded(&data, &detail).into_any(),
                        _ => super::facts::placeholder(6).into_any(),
                    }
                }}
            </div>
        </div>
    }
}
