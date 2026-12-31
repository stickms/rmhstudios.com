//! "Where else these members interviewed" (`FlowsSection.tsx`, `FlowList.tsx`, `FlowSankey.tsx`): signed in with
//! tracker data it is the nearest members to the reader, else everyone who interviewed here.

use leptos::prelude::*;
use serde::Deserialize;
use site_ui::address::segment;
use site_ui::dates::Day;
use site_ui::i18n::use_t;

use crate::app::use_med;
use crate::query::use_query;
use crate::views::school::facts::fmt;

/// The Sankey draws at most this many destinations; the list beside it has every one.
const SANKEY_MAX: usize = 8;

pub fn path(slug: &str) -> String {
    format!("/api/medschools/schools/{}/flows", segment(slug))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Edge {
    name: String,
    people: f64,
    pct: f64,
    median_gap_days: Option<f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Week {
    week_start: String,
    people: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Outcome {
    event_type: String,
    people: f64,
    pct: f64,
}

/// The public flows, or the reader's cohort, which adds `mode` and `basis`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Flows {
    cycle_year: i32,
    base: Option<f64>,
    edges: Vec<Edge>,
    weeks: Vec<Week>,
    outcomes: Vec<Outcome>,
    #[serde(default)]
    mode: Option<String>,
    #[serde(default)]
    basis: Vec<String>,
}

fn color(i: usize) -> String {
    format!("var(--app-med-chart-{})", i % 5 + 1)
}

/// One band's height and where it starts on the left node and on the right.
fn layout(people: &[f64], height: f64) -> Vec<(f64, f64, f64)> {
    const GAP: f64 = 8.0;
    const PAD: f64 = 4.0;
    let total: f64 = people.iter().sum();
    if people.is_empty() || total == 0.0 {
        return Vec::new();
    }
    let available = height - PAD * 2.0 - GAP * (people.len() as f64 - 1.0);
    let mut used = 0.0;
    people
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let h = p / total * available;
            let band = (h, PAD + used, PAD + used + i as f64 * GAP);
            used += h;
            band
        })
        .collect()
}

fn sankey(edges: &[Edge], label: &'static str) -> Option<AnyView> {
    let edges = &edges[..edges.len().min(SANKEY_MAX)];
    if edges.is_empty() {
        return None;
    }
    let height = (edges.len() as f64 * 36.0).max(120.0);
    let bands = layout(&edges.iter().map(|e| e.people).collect::<Vec<_>>(), height);
    let bottom = bands.iter().map(|b| b.1 + b.0).fold(4.0, f64::max);
    let shapes = edges
        .iter()
        .zip(&bands)
        .enumerate()
        .map(|(i, (e, &(h, left, right)))| {
            let d = format!(
                "M10,{left} C100,{left} 100,{right} 190,{right} L190,{} C100,{} 100,{} 10,{} Z",
                right + h,
                right + h,
                left + h,
                left + h,
            );
            let name = if e.name.chars().count() > 36 {
                format!("{}…", e.name.chars().take(35).collect::<String>())
            } else {
                e.name.clone()
            };
            view! {
                <g>
                    <path d=d fill=color(i) fill-opacity="0.35" stroke=color(i) stroke-width="1"></path>
                    <rect x="190" y=right.to_string() width="10" height=h.to_string() fill=color(i)></rect>
                    <text
                        x="208"
                        y=(right + h / 2.0).to_string()
                        dy="0.32em"
                        font-size="13"
                        fill="var(--app-text)"
                    >
                        {format!("{name} · {}", fmt::percent(e.pct / 100.0, 0))}
                    </text>
                </g>
            }
        })
        .collect_view();
    Some(
        view! {
            <svg
                class="medapp-flow"
                viewBox=format!("0 0 540 {height}")
                role="img"
                aria-label=label
                preserveAspectRatio="xMinYMid meet"
            >
                <rect x="0" y="4" width="10" height=(bottom - 4.0).to_string() fill="var(--app-text-muted)"></rect>
                {shapes}
            </svg>
        }
        .into_any(),
    )
}

/// The ranked rows: the Sankey's text alternative and, on a phone, the whole figure.
fn list(edges: &[Edge]) -> impl IntoView + use<> {
    let t = use_t("medschools");
    let gap = |days: f64| {
        if days == 0.0 {
            return t.s("flows-gap-same", "same day").to_owned();
        }
        let count = days.abs() as usize;
        let text = if days > 0.0 {
            t.count("flows-gap-later", "{{n}} day later", "{{n}} days later", count)
        } else {
            t.count("flows-gap-earlier", "{{n}} day earlier", "{{n}} days earlier", count)
        };
        text.replace("{{n}}", &fmt::number(days.abs()))
    };
    view! {
        <ul class="medapp-flowlist">
            {edges
                .iter()
                .enumerate()
                .map(|(i, e)| {
                    let members = t
                        .count("flows-members", "{{n}} member", "{{n}} members", e.people as usize)
                        .replace("{{n}}", &fmt::number(e.people));
                    let meta = match e.median_gap_days {
                        Some(days) => format!("{members} · {}", gap(days)),
                        None => members,
                    };
                    view! {
                        <li class="medapp-flowrow">
                            <span class="medapp-flowrow__name">{e.name.clone()}</span>
                            <span class="medapp-flowrow__pct">{fmt::percent(e.pct / 100.0, 0)}</span>
                            <span class="medapp-flowrow__bar" aria-hidden="true">
                                <span style=format!("inline-size:{}%;background:{}", e.pct, color(i))></span>
                            </span>
                            <span class="medapp-flowrow__meta">{meta}</span>
                        </li>
                    }
                })
                .collect_view()}
        </ul>
    }
}

fn section(data: &Flows) -> AnyView {
    let t = use_t("medschools");
    let you = data.mode.as_deref() == Some("you");
    let heading = if you {
        t.s("flows-you-heading", "People like you")
    } else {
        t.s("flows-heading", "Where else these members interviewed")
    };
    let source = t.s("flows-source", "Reported by Admit.org members, not all applicants.");
    let Some(base) = data.base else {
        return view! {
            <section
                aria-labelledby="medschools-flows"
                class="medapp-section medapp-section--panel medapp-flowsection"
            >
                <h2 id="medschools-flows" class="medapp-h2">
                    {heading}
                </h2>
                <p class="medapp-meta">{source}</p>
                <p class="medapp-text">
                    {t.s("flows-empty", "Not enough reports yet to show where members also interviewed.")}
                </p>
            </section>
        }
        .into_any();
    };
    let basis = if you {
        let signals: Vec<String> = data
            .basis
            .iter()
            .map(|b| {
                match b.as_str() {
                    "schools" => t.s("flows-signal-schools", "schools"),
                    "program" => t.s("flows-signal-program", "program"),
                    "timing" => t.s("flows-signal-timing", "interview timing"),
                    _ => t.s("flows-signal-stats", "GPA and MCAT"),
                }
                .to_owned()
            })
            .collect();
        t.s("flows-you-basis", "Closest {{n}} members who interviewed here, ranked on your {{signals}}.")
            .replace("{{n}}", &fmt::number(base))
            .replace("{{signals}}", &fmt::list(&signals, true))
    } else {
        t.count(
            "flows-base",
            "{{n}} member reported an interview here in the {{year}} cycle.",
            "{{n}} members reported an interview here in the {{year}} cycle.",
            base as usize,
        )
        .replace("{{n}}", &fmt::number(base))
        .replace("{{year}}", &data.cycle_year.to_string())
    };
    let edges = if data.edges.is_empty() {
        view! { <p class="medapp-text">{t.s("flows-no-edges", "No other school has enough reports yet to show.")}</p> }
            .into_any()
    } else {
        view! {
            <div class="medapp-flowlayout">
                {sankey(
                    &data.edges,
                    t
                        .s(
                            "flows-chart-label",
                            "Share of members who interviewed here and also reported an interview at each school",
                        ),
                )}
                <div
                    class="medapp-flowcard"
                    role="region"
                    aria-label=t.s("flows-card-label", "Other schools these members interviewed at")
                    tabindex="0"
                >
                    <p class="medapp-flowcard__head">{t.s("flows-card-head", "Also interviewed at")}</p>
                    {list(&data.edges)}
                </div>
            </div>
        }
        .into_any()
    };
    let outcomes = (!data.outcomes.is_empty()).then(|| {
        view! {
            <h3 class="medapp-h3">{t.s("flows-outcomes-heading", "Where these members stand")}</h3>
            <dl class="medapp-defs">
                {data
                    .outcomes
                    .iter()
                    .map(|o| {
                        let label = match o.event_type.as_str() {
                            "ACCEPTANCE" => t.s("flows-outcome-accepted", "Accepted"),
                            "WAITLIST" => t.s("flows-outcome-waitlisted", "Waitlisted"),
                            _ => t.s("flows-outcome-rejected", "Rejected"),
                        };
                        let value = t
                            .s("flows-outcome-value", "{{n}} members ({{pct}})")
                            .replace("{{n}}", &fmt::number(o.people))
                            .replace("{{pct}}", &fmt::percent(o.pct / 100.0, 0));
                        view! {
                            <div>
                                <dt>{label}</dt>
                                <dd>{value}</dd>
                            </div>
                        }
                    })
                    .collect_view()}
            </dl>
        }
    });
    let most = data.weeks.iter().map(|w| w.people).fold(1.0, f64::max);
    let weeks = (!data.weeks.is_empty()).then(|| {
        view! {
            <h3 class="medapp-h3">{t.s("flows-weeks-heading", "When members here reported interviews")}</h3>
            <ul class="medapp-flow-weeks">
                {data
                    .weeks
                    .iter()
                    .map(|w| {
                        let week = t
                            .s("flows-week-of", "Week of {{date}}")
                            .replace("{{date}}", &fmt::day(&w.week_start, Day::Short));
                        view! {
                            <li>
                                <span>{week}</span>
                                <span class="medapp-bar-track" aria-hidden="true">
                                    <span style=format!(
                                        "inline-size:{}%;background:var(--app-med-interview-text)",
                                        (w.people / most * 100.0).round(),
                                    )></span>
                                </span>
                                <span>{fmt::number(w.people)}</span>
                            </li>
                        }
                    })
                    .collect_view()}
            </ul>
        }
    });
    view! {
        <section aria-labelledby="medschools-flows" class="medapp-section medapp-section--panel medapp-flowsection">
            <h2 id="medschools-flows" class="medapp-h2">
                {heading}
            </h2>
            <p class="medapp-meta">{source} " " {basis}</p>
            {edges}
            {outcomes}
            {weeks}
        </section>
    }
    .into_any()
}

/// The public answer is always asked (the same for everyone); nothing is drawn while loading or after a failure.
#[component]
pub fn FlowsSection(slug: String) -> impl IntoView {
    let med = use_med();
    let public = {
        let slug = slug.clone();
        use_query::<Flows>(move || Some(path(&slug)))
    };
    let mine = use_query::<Flows>(move || {
        med.signed_in().then(|| format!("/api/medschools/me/cohort?school={}", segment(&slug)))
    });
    move || {
        let data = mine.data.get().filter(|m| m.mode.as_deref() == Some("you")).or_else(|| public.data.get());
        data.map(|data| section(&data))
    }
}
