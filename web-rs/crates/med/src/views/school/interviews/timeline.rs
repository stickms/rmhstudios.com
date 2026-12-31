//! "When interview invites go out" (`InterviewTimeline.tsx`, `engine/wrap-up.ts`): one line per finished cycle, the
//! share of that cycle's own invites reported by each date, from one source, with when half and 90% were out.

use std::sync::Arc;

use leptos::prelude::*;
use serde::Deserialize;
use site_ui::dates::Day;
use site_ui::i18n::use_t;

use crate::query::use_query;
use crate::shell::use_source;
use crate::ui::labels;
use crate::views::school::chart::{self, Draw, Geometry, Plot, Probe, Row, Window};
use crate::views::school::data;
use crate::views::school::facts::fmt;
use crate::views::school::geometry as geo;

/// A cycle with fewer reports says nothing about timing.
const MIN_TOTAL: f64 = 10.0;
const MAX_CYCLES: usize = 4;
const PRIMARY_ORDER: [&str; 5] = ["CYCLETRACK", "ADMIT", "SDN", "RMH", "MDAPPLICANTS"];
/// Newest first: each cycle's own colour and dash.
const STYLE: [(&str, Option<&str>); 4] = [
    ("var(--app-med-chart-1)", None),
    ("var(--app-med-chart-2)", Some("6 3")),
    ("var(--app-med-chart-3)", Some("2 3")),
    ("var(--app-med-chart-4)", Some("8 3 2 3")),
];

#[derive(Deserialize)]
struct Point {
    day: f64,
    cumulative: f64,
}

#[derive(Deserialize)]
struct Series {
    source: String,
    points: Vec<Point>,
    total: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Cycle {
    cycle_year: i32,
    day_zero_on: String,
    sources: Vec<Series>,
}

#[derive(Deserialize)]
struct History {
    cycles: Vec<Cycle>,
}

pub fn path(slug: &str, program: &str) -> String {
    data::history_path(slug, program, "INTERVIEW")
}

struct Line {
    name: String,
    color: &'static str,
    dash: Option<&'static str>,
    /// Calendar position, and the share of the cycle's invites out by then, 0 to 100.
    points: Vec<(f64, f64)>,
}

/// `overlaySource`: the source the newest and an earlier cycle both have, `prefer` first.
fn overlay_source(cycles: &[&Cycle], prefer: &str) -> Option<&'static str> {
    let newest = cycles.first()?;
    let has = |c: &Cycle, s: &str| c.sources.iter().any(|x| x.source == s);
    let order: Vec<&'static str> = PRIMARY_ORDER
        .into_iter()
        .filter(|s| *s == prefer)
        .chain(PRIMARY_ORDER.into_iter().filter(|s| *s != prefer))
        .collect();
    order
        .iter()
        .find(|s| has(newest, s) && cycles[1..].iter().any(|c| has(c, s)))
        .or_else(|| order.iter().find(|s| has(newest, s)))
        .copied()
}

/// The mean of each cycle's first day at or past `share`, rounded to a day.
fn typical(lines: &[Line], share: f64) -> Option<i64> {
    let at: Vec<f64> = lines.iter().filter_map(|l| l.points.iter().find(|p| p.1 >= share).map(|p| p.0)).collect();
    (!at.is_empty()).then(|| (at.iter().sum::<f64>() / at.len() as f64).round() as i64)
}

fn date(x: i64) -> String {
    fmt::day(&geo::calendar_date(x), Day::Short)
}

fn share_words(v: f64) -> String {
    fmt::percent(v / 100.0, 0)
}

fn drawing(lines: Arc<Vec<Line>>, source: &str, zoom: RwSignal<Window>) -> AnyView {
    let t = use_t("medschools");
    let xs = || lines.iter().flat_map(|l| l.points.iter().map(|p| p.0));
    let domain = (xs().fold(0.0, f64::min), xs().fold(0.0, f64::max));
    let has_data = lines.iter().any(|l| !l.points.is_empty());
    let mut all: Vec<f64> = xs().collect();
    all.sort_by(f64::total_cmp);
    all.dedup();
    // Blank before a cycle starts and after its last report.
    let rows = all
        .iter()
        .map(|x| {
            let mut row = vec![date(*x as i64)];
            row.extend(lines.iter().map(|l| match l.points.last() {
                Some(last) if *x <= last.0 => share_words(geo::value_at(&l.points, *x).unwrap_or(0.0)),
                _ => String::new(),
            }));
            row
        })
        .collect();
    let mut head = vec![t.s("chart-date", "Date").to_owned()];
    head.extend(lines.iter().map(|l| l.name.clone()));
    let summary = t
        .s(
            "interviews-timeline-summary",
            "Chart of the share of reported interview invites out by date, one line per cycle: {{cycles}}",
        )
        .replace("{{cycles}}", &lines.iter().map(|l| l.name.as_str()).collect::<Vec<_>>().join("; "));
    let legend = chart::legend(lines.iter().map(|l| (l.name.clone(), l.color, l.dash, 2.0)).collect());
    let probe = has_data.then(|| {
        let lines = lines.clone();
        Probe {
            count: (domain.1 - domain.0) as usize + 1,
            initial: None,
            x: Arc::new(move |g, i, window| geo::plot_x(domain.0 + i as f64, window.unwrap_or(domain), g)),
            at: Arc::new(move |i| {
                let x = domain.0 + i as f64;
                let rows = lines
                    .iter()
                    .filter_map(|l| {
                        let last = l.points.last()?;
                        let v = (x <= last.0).then(|| geo::value_at(&l.points, x).unwrap_or(0.0));
                        Some(Row {
                            name: l.name.clone(),
                            color: l.color,
                            dash: l.dash,
                            text: v.map_or_else(|| "\u{2013}".to_owned(), share_words),
                            y: v.map(|v| {
                                Box::new(move |g: &Geometry| geo::plot_y(v, 100.0, g)) as Box<dyn Fn(&Geometry) -> f64>
                            }),
                        })
                    })
                    .collect();
                (date(x as i64), rows)
            }),
        }
    });
    let draw: Draw = Arc::new(move |g, clip_id, window| {
        let view = window.unwrap_or(domain);
        let y = geo::y_ticks(100.0, g).into_iter().map(|(v, y)| (share_words(v), y)).collect();
        let x = if has_data {
            geo::x_ticks(view, g.x_ticks, g).into_iter().map(|(v, x)| (x, date(v))).collect()
        } else {
            Vec::new()
        };
        // Oldest first, so the newest cycle is on top.
        let paths = lines
            .iter()
            .rev()
            .map(|l| {
                view! {
                    <path
                        d=geo::line_path(&l.points, view, 100.0, true, g)
                        fill="none"
                        stroke=l.color
                        stroke-width="2"
                        stroke-dasharray=l.dash
                        stroke-linejoin="round"
                    ></path>
                }
            })
            .collect_view();
        view! {
            {chart::clip(clip_id, g)}
            {chart::y_axis(y, g)}
            {chart::x_axis(x, g)}
            <g clip-path=format!("url(#{clip_id})")>{paths}</g>
            {(!has_data).then(|| chart::empty_note(t.s("chart-empty", "No reported events yet"), g))}
        }
        .into_any()
    });
    let plot = chart::plot(Plot {
        summary,
        hint: t.s("chart-hint", "Use the left and right arrow keys to read the values by date.").to_owned(),
        probe,
        domain: has_data.then_some(domain),
        zoom,
        draw,
    });
    chart::frame(
        t.s("interviews-timeline-title", "When interview invites go out").to_owned(),
        t.s("interviews-timeline-unit", "Share of the cycle’s reported invites"),
        &t.s("chart-sources", "Sources: {{primary}} (primary)").replace("{{primary}}", labels::source(source)),
        legend,
        chart::table(head, rows),
        plot,
    )
}

fn section(data: &History, this_cycle: i32, prefer: &str, zoom: RwSignal<Window>) -> Option<AnyView> {
    let t = use_t("medschools");
    let mut cycles: Vec<&Cycle> = data.cycles.iter().collect();
    cycles.sort_by_key(|c| std::cmp::Reverse(c.cycle_year));
    let source = overlay_source(&cycles, prefer)?;
    // The cycle in progress has no end to measure against.
    let past: Vec<(&Cycle, &Series)> = cycles
        .iter()
        .filter(|c| c.cycle_year < this_cycle)
        .filter_map(|c| Some((*c, c.sources.iter().find(|s| s.source == source && s.total >= MIN_TOTAL)?)))
        .take(MAX_CYCLES)
        .collect();
    if past.is_empty() {
        return None;
    }
    let lines: Vec<Line> = past
        .iter()
        .enumerate()
        .map(|(rank, (cycle, series))| {
            let start = i64::from(cycle.cycle_year - 1);
            let mapped = series
                .points
                .iter()
                .map(|p| {
                    let date = geo::add_days(&cycle.day_zero_on, p.day as i64);
                    (geo::calendar_x(&date, start) as f64, p.cumulative)
                })
                .collect();
            let zero = geo::calendar_x(&cycle.day_zero_on, start) as f64;
            let points = geo::zero_start(mapped, zero)
                .into_iter()
                .map(|(x, y)| (x, (y / series.total * 100.0).clamp(0.0, 100.0)))
                .collect();
            let (color, dash) = STYLE[rank % STYLE.len()];
            Line { name: fmt::cycle(cycle.cycle_year), color, dash, points }
        })
        .collect();
    let words = typical(&lines, 50.0).zip(typical(&lines, 90.0)).map(|(half, most)| {
        t.s(
            "interviews-timeline-typical",
            "In earlier cycles ({{cycles}}), half of the invites were out by {{half}} and 90% by {{most}}.",
        )
        .replace("{{cycles}}", &lines.iter().map(|l| l.name.as_str()).collect::<Vec<_>>().join(", "))
        .replace("{{half}}", &date(half))
        .replace("{{most}}", &date(most))
    });
    Some(
        view! {
            <div class="medapp-section">
                {drawing(Arc::new(lines), source, zoom)} {words.map(|w| view! { <p class="medapp-meta">{w}</p> })}
            </div>
        }
        .into_any(),
    )
}

/// Nothing is drawn after a failure, or when no earlier cycle qualifies.
#[component]
pub fn InterviewTimeline(slug: String, cycle_year: i32, program: Signal<&'static str>) -> impl IntoView {
    let source = use_source();
    let query = use_query::<History>(move || Some(path(&slug, program.get())));
    let zoom = RwSignal::new(None);
    move || {
        if query.error.get().is_some() {
            return None;
        }
        match query.data.get() {
            Some(data) => section(&data, cycle_year, source.primary(), zoom),
            None => Some(view! { {crate::views::school::controls::chart_skeleton()} }.into_any()),
        }
    }
}
