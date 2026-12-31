//! The school page's charts (`ui/charts/`), each in the frame of [`super::chart`].

use std::sync::Arc;

use leptos::prelude::*;
use site_ui::i18n::use_t;

use super::chart::{self, Draw, GEOMETRIES, Geometry, Plot, Probe, Row, Window};
use super::data::{self, day, number};
use super::geometry::{self as geo};
use crate::ui::labels;

pub type Zoom = RwSignal<Window>;

/// A category's line: its status colour, and a dash so colour is never the only cue.
pub fn category_style(kind: &str) -> (&'static str, Option<&'static str>) {
    match kind {
        "SECONDARY" => ("var(--app-med-secondary-text)", Some("2 3")),
        "ACCEPTANCE" => ("var(--app-med-accept-text)", Some("8 3 2 3")),
        "REJECTION" => ("var(--app-med-reject-text)", Some("10 4")),
        "WAITLIST" => ("var(--app-med-waitlist-text)", Some("6 3")),
        _ => ("var(--app-med-interview-text)", None),
    }
}

/// A source's colour and dash.
fn source_style(source: &str) -> (&'static str, Option<&'static str>) {
    match source {
        "CYCLETRACK" => ("var(--app-med-chart-1)", None),
        "ADMIT" => ("var(--app-med-chart-2)", Some("6 3")),
        "SDN" => ("var(--app-med-chart-3)", Some("2 3")),
        "RMH" => ("var(--app-med-chart-4)", Some("8 3 2 3")),
        _ => ("var(--app-med-chart-5)", Some("3 3")),
    }
}

const CYCLE_STYLE: [(&str, Option<&str>); 5] = [
    ("var(--app-med-chart-1)", None),
    ("var(--app-med-chart-2)", Some("6 3")),
    ("var(--app-med-chart-3)", Some("2 3")),
    ("var(--app-med-chart-4)", Some("8 3 2 3")),
    ("var(--app-med-chart-5)", Some("3 3")),
];

/* ------------------------- words ------------------------- */

fn hint() -> String {
    use_t("medschools").s("chart-hint", "Use the left and right arrow keys to read the values by date.").to_owned()
}

fn summary(lines: &[(&str, f64)]) -> String {
    let lines: Vec<String> = lines.iter().map(|(name, total)| format!("{name} {}", number(*total))).collect();
    use_t("medschools")
        .s("chart-summary", "Chart of reported events: {{lines}}")
        .replace("{{lines}}", &lines.join("; "))
}

fn sources_line(primary: &str, comparison: &[&str]) -> String {
    let t = use_t("medschools");
    if comparison.is_empty() {
        t.s("chart-sources", "Sources: {{primary}} (primary)").replace("{{primary}}", primary)
    } else {
        t.s("chart-sources-with-others", "Sources: {{primary}} (primary), {{others}}")
            .replace("{{primary}}", primary)
            .replace("{{others}}", &comparison.join(", "))
    }
}

fn sources_plain(names: &[&str]) -> String {
    use_t("medschools").s("chart-sources-plain", "Sources: {{names}}").replace("{{names}}", &names.join(", "))
}

fn empty_text() -> &'static str {
    use_t("medschools").s("chart-empty", "No reported events yet")
}

fn date_word() -> String {
    use_t("medschools").s("chart-date", "Date").to_owned()
}

fn wave_row(count: usize) -> Row {
    let text = use_t("medschools").count("wave-probe", "Wave: {{n}} invite", "Wave: {{n}} invites", count);
    Row {
        name: text.replace("{{n}}", &number(count as f64)),
        color: "var(--app-text-muted)",
        dash: None,
        text: String::new(),
        y: None,
    }
}

/* ------------------------- step lines over days ------------------------- */

#[derive(Clone)]
struct Line {
    name: String,
    color: &'static str,
    dash: Option<&'static str>,
    points: Vec<(f64, f64)>,
}

fn path(d: String, color: &'static str, width: f64, dash: Option<&'static str>) -> impl IntoView {
    view! {
        <path
            d=d
            fill="none"
            stroke=color
            stroke-width=width.to_string()
            stroke-dasharray=dash
            stroke-linejoin="round"
        ></path>
    }
}

/// The frame of a line chart: the clip, both axes, the paths, and the empty note.
#[allow(clippy::too_many_arguments)]
fn axes(
    g: &'static Geometry,
    clip_id: &str,
    window: Window,
    domain: (f64, f64),
    top: f64,
    has_data: bool,
    date_at: &dyn Fn(i64) -> String,
    paths: AnyView,
    over: AnyView,
) -> AnyView {
    let y = geo::y_ticks(top, g).into_iter().map(|(v, y)| (number(v), y)).collect();
    let x = if has_data {
        geo::x_ticks(window.unwrap_or(domain), g.x_ticks, g).into_iter().map(|(v, x)| (x, date_at(v))).collect()
    } else {
        Vec::new()
    };
    view! {
        {chart::clip(clip_id, g)}
        {chart::y_axis(y, g)}
        {chart::x_axis(x, g)}
        {if has_data {
            view! { <g clip-path=format!("url(#{clip_id})")>{paths}</g> }.into_any()
        } else {
            chart::empty_note(empty_text(), g).into_any()
        }}
        {over}
    }
    .into_any()
}

/* ------------------------- categories ------------------------- */

/// One cumulative step line per visible category on the cycle's own dates.
#[allow(clippy::too_many_arguments)]
pub fn category_lines(
    title: String,
    series: Vec<(String, Vec<(f64, f64)>)>,
    visible: &[String],
    sources: Vec<String>,
    day_zero: String,
    waves: &[data::Wave],
    toggles: AnyView,
    zoom: Zoom,
) -> AnyView {
    let t = use_t("medschools");
    let all_days = || series.iter().flat_map(|(_, points)| points.iter().map(|p| p.0));
    let first = all_days().fold(0.0, f64::min);
    let last = all_days().fold(0.0, f64::max);
    let domain = (first, last);
    let shown: Vec<(String, Line)> = series
        .iter()
        .filter(|(kind, points)| visible.contains(kind) && !points.is_empty())
        .map(|(kind, points)| {
            let (color, dash) = category_style(kind);
            let line = Line {
                name: labels::event(kind).to_owned(),
                color,
                dash,
                points: geo::zero_start(points.clone(), 0.0),
            };
            (kind.clone(), line)
        })
        .collect();
    let interview = shown.iter().any(|(kind, _)| kind == "INTERVIEW");
    let shown: Arc<Vec<Line>> = Arc::new(shown.into_iter().map(|(_, line)| line).collect());
    let has_data = !shown.is_empty();
    let top = geo::nice_max(shown.iter().filter_map(|l| l.points.last()).map(|p| p.1).fold(0.0, f64::max));
    let marks: Arc<Vec<(f64, usize)>> = Arc::new(
        waves
            .iter()
            .filter(|_| interview)
            .map(|w| (geo::day_of_cycle(&w.date, &day_zero) as f64, w.count))
            .filter(|w| w.0 >= first && w.0 <= last)
            .collect(),
    );

    let mut names: Vec<&str> = Vec::new();
    for source in &sources {
        let name = labels::source(source);
        if !names.contains(&name) {
            names.push(name);
        }
    }
    let mut days: Vec<f64> = shown.iter().flat_map(|l| l.points.iter().map(|p| p.0)).collect();
    days.sort_by(f64::total_cmp);
    days.dedup();
    let rows = days
        .iter()
        .map(|d| {
            let mut row = vec![day(&geo::add_days(&day_zero, *d as i64), true)];
            row.extend(shown.iter().map(|l| number(geo::value_at(&l.points, *d).unwrap_or(0.0))));
            row
        })
        .collect();
    let mut head = vec![date_word()];
    head.extend(shown.iter().map(|l| l.name.clone()));
    let totals: Vec<(&str, f64)> =
        shown.iter().map(|l| (l.name.as_str(), l.points.last().map_or(0.0, |p| p.1))).collect();
    let summary = summary(&totals);

    let probe = has_data.then(|| {
        let (lines, marks, day_zero) = (shown.clone(), marks.clone(), day_zero.clone());
        Probe {
            count: (last - first) as usize + 1,
            initial: None,
            x: Arc::new(move |g, i, window| geo::plot_x(first + i as f64, window.unwrap_or(domain), g)),
            at: Arc::new(move |i| {
                let d = first + i as f64;
                let mut rows: Vec<Row> = lines
                    .iter()
                    .map(|l| {
                        let v = geo::value_at(&l.points, d).unwrap_or(0.0);
                        Row {
                            name: l.name.clone(),
                            color: l.color,
                            dash: l.dash,
                            text: number(v),
                            y: Some(Box::new(move |g| geo::plot_y(v, top, g))),
                        }
                    })
                    .collect();
                if let Some(wave) = marks.iter().find(|w| w.0 == d) {
                    rows.push(wave_row(wave.1));
                }
                (day(&geo::add_days(&day_zero, d as i64), true), rows)
            }),
        }
    });
    let legend = view! {
        {toggles}
        {(!marks.is_empty()).then(|| view! { <div class="mt-2">{chart::wave_key(t.s("wave-legend", "Wave"))}</div> })}
    }
    .into_any();
    let draw: Draw = Arc::new(move |g, clip_id, window| {
        let view = window.unwrap_or(domain);
        let paths = shown
            .iter()
            .map(|l| path(geo::line_path(&geo::extend_step(&l.points, last), view, top, true, g), l.color, 2.0, l.dash))
            .collect_view()
            .into_any();
        let ticks = marks
            .iter()
            .filter(|w| window.is_none_or(|v| w.0 >= v.0 && w.0 <= v.1))
            .map(|w| chart::wave_tick(geo::plot_x(w.0, view, g), g))
            .collect_view()
            .into_any();
        let date = |v: i64| day(&geo::add_days(&day_zero, v), false);
        axes(g, clip_id, window, domain, top, has_data, &date, paths, ticks)
    });
    chart::frame(
        title,
        t.s("chart-unit-cumulative", "Reported events, running total"),
        &sources_plain(&names),
        Some(legend),
        chart::table(head, rows),
        chart::plot(Plot { summary, hint: hint(), probe, domain: has_data.then_some(domain), zoom, draw }),
    )
}

/* ------------------------- daily bars ------------------------- */

/// Stacked bars per day, one colour a category, each from its own primary source.
#[allow(clippy::too_many_arguments)]
pub fn daily_bars(
    title: String,
    series: Vec<(String, data::Series)>,
    from: &str,
    to: &str,
    waves: &[data::Wave],
    toggles: AnyView,
    zoom: Zoom,
) -> AnyView {
    let t = use_t("medschools");
    let counts = |s: &data::Series| s.days.iter().map(|d| (d.date.clone(), d.count)).collect::<Vec<_>>();
    let per: Vec<Vec<f64>> =
        series.iter().map(|(_, s)| geo::fill_days(&counts(s), from, to).into_iter().map(|d| d.1).collect()).collect();
    let all: Vec<(String, f64)> = series.iter().flat_map(|(_, s)| counts(s)).collect();
    let totals: Arc<Vec<(String, f64)>> = Arc::new(geo::fill_days(&all, from, to));
    let per = Arc::new(per);
    let has_data = totals.iter().any(|d| d.1 > 0.0);
    let n = totals.len();
    let top = geo::nice_max(if has_data { totals.iter().map(|d| d.1).fold(0.0, f64::max) } else { 0.0 });
    let many = series.len() > 1;
    let names: Arc<Vec<(String, &'static str)>> = Arc::new(
        series
            .iter()
            .map(|(kind, s)| {
                let name = if many { labels::event(kind) } else { labels::source(&s.source) };
                (name.to_owned(), category_style(kind).0)
            })
            .collect(),
    );
    let waves: Arc<Vec<(String, usize)>> = Arc::new(waves.iter().map(|w| (w.date.clone(), w.count)).collect());
    let total_word = t.s("chart-total", "Total").to_owned();

    let mut dates: Vec<&str> = series.iter().flat_map(|(_, s)| s.days.iter().map(|d| d.date.as_str())).collect();
    dates.sort_unstable();
    dates.dedup();
    let rows = dates
        .iter()
        .map(|date| {
            let cells: Vec<f64> =
                series.iter().map(|(_, s)| s.days.iter().find(|d| d.date == *date).map_or(0.0, |d| d.count)).collect();
            let mut row = vec![day(date, true)];
            row.extend(cells.iter().map(|c| number(*c)));
            if many {
                row.push(number(cells.iter().sum()));
            }
            row
        })
        .collect();
    let mut head = vec![date_word()];
    head.extend(names.iter().map(|n| n.0.clone()));
    if many {
        head.push(total_word.clone());
    }
    let mut sources: Vec<&str> = Vec::new();
    for (_, s) in &series {
        let name = labels::source(&s.source);
        if !sources.contains(&name) {
            sources.push(name);
        }
    }
    let sources = match sources.as_slice() {
        [one] => sources_line(one, &[]),
        more => sources_plain(more),
    };
    let summary = summary(
        &names
            .iter()
            .zip(&series)
            .map(|(n, (_, s))| (n.0.as_str(), s.days.iter().map(|d| d.count).sum()))
            .collect::<Vec<_>>(),
    );

    // The days a zoomed window shows (the axis is the day's index).
    let slice = move |window: Window| match window {
        Some((a, b)) => (a.ceil().max(0.0) as usize, (b.floor() as usize).min(n.saturating_sub(1))),
        None => (0, n.saturating_sub(1)),
    };
    let bars_of = {
        let totals = totals.clone();
        move |g: &Geometry, window: Window| {
            let (a, b) = slice(window);
            let counts: Vec<f64> = if has_data { totals[a..=b].iter().map(|d| d.1).collect() } else { Vec::new() };
            geo::bars(&counts, top, g)
        }
    };
    // The stacked segments of day `i`, bottom first: y and height.
    let segments = {
        let (totals, per) = (totals.clone(), per.clone());
        move |bar: geo::Bar, i: usize| {
            let total = totals[i].1;
            let mut bottom = bar.1 + bar.3;
            per.iter()
                .map(|days| {
                    let h = if total > 0.0 { bar.3 * days[i] / total } else { 0.0 };
                    let segment = (geo::round2(bottom - h), geo::round2(h));
                    bottom -= h;
                    segment
                })
                .collect::<Vec<_>>()
        }
    };
    let probe = has_data.then(|| {
        // The bars of each geometry over the whole cycle, made once: every pointer move asks for every x.
        let whole: Arc<Vec<Vec<geo::Bar>>> = Arc::new(GEOMETRIES.iter().map(|g| bars_of(g, None)).collect());
        let of = |g: &Geometry| GEOMETRIES.iter().position(|x| x.id == g.id).unwrap_or(0);
        let x = {
            let (whole, bars_of) = (whole.clone(), bars_of.clone());
            move |g: &Geometry, i: usize, window: Window| {
                let (a, b) = slice(window);
                if i < a || i > b {
                    return -1e6;
                }
                let bar = if window.is_none() { whole[of(g)][i] } else { bars_of(g, window)[i - a] };
                bar.0 + bar.2 / 2.0
            }
        };
        let (totals, per, names, waves) = (totals.clone(), per.clone(), names.clone(), waves.clone());
        let segments = segments.clone();
        let total_word = total_word.clone();
        Probe {
            count: n,
            initial: None,
            x: Arc::new(x),
            at: Arc::new(move |i| {
                let (date, total) = &totals[i];
                let mut rows: Vec<Row> = names
                    .iter()
                    .enumerate()
                    .map(|(k, (name, color))| {
                        let count = per[k][i];
                        let (whole, segments) = (whole.clone(), segments.clone());
                        let y: Option<chart::Height> = (count > 0.0)
                            .then(|| Box::new(move |g: &Geometry| segments(whole[of(g)][i], i)[k].0) as chart::Height);
                        Row { name: name.clone(), color, dash: None, text: number(count), y }
                    })
                    .collect();
                if many {
                    rows.push(Row {
                        name: total_word.clone(),
                        color: "var(--app-text)",
                        dash: None,
                        text: number(*total),
                        y: None,
                    });
                }
                if let Some(wave) = waves.iter().find(|w| w.0 == *date) {
                    rows.push(wave_row(wave.1));
                }
                (day(date, true), rows)
            }),
        }
    });
    let legend = view! {
        {toggles}
        {(!waves.is_empty())
            .then(|| view! { <div class="mt-2">{chart::wave_key(t.s("wave-legend", "Wave"))}</div> })}
    }
    .into_any();
    let draw: Draw = Arc::new(move |g, clip_id, window| {
        let bars = bars_of(g, window);
        let a = slice(window).0;
        let m = bars.len();
        let y = geo::y_ticks(top, g).into_iter().map(|(v, y)| (number(v), y)).collect();
        let mut ticks: Vec<usize> = match m {
            0 => Vec::new(),
            1 => vec![0],
            _ => {
                (0..g.x_ticks).map(|i| ((m - 1) as f64 * i as f64 / (g.x_ticks - 1) as f64).round() as usize).collect()
            }
        };
        ticks.dedup();
        let x = ticks.into_iter().map(|i| (bars[i].0 + bars[i].2 / 2.0, day(&totals[a + i].0, false))).collect();
        let rects = bars
            .iter()
            .enumerate()
            .filter(|(_, bar)| bar.3 > 0.0)
            .flat_map(|(i, bar)| {
                segments(*bar, a + i)
                    .into_iter()
                    .zip(names.iter())
                    .filter(|(segment, _)| segment.1 > 0.0)
                    .map(|((y, h), (_, color))| (bar.0, y, bar.2, h, *color))
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();
        let marks: Vec<f64> = bars
            .iter()
            .enumerate()
            .filter(|(i, _)| waves.iter().any(|w| w.0 == totals[a + i].0))
            .map(|(_, bar)| bar.0 + bar.2 / 2.0)
            .collect();
        view! {
            {chart::clip(clip_id, g)}
            {chart::y_axis(y, g)}
            {chart::x_axis(x, g)}
            {if has_data {
                view! {
                    <g clip-path=format!("url(#{clip_id})")>
                        {rects
                            .into_iter()
                            .map(|(x, y, w, h, color)| {
                                view! {
                                    <rect
                                        x=x.to_string()
                                        y=y.to_string()
                                        width=w.to_string()
                                        height=h.to_string()
                                        fill=color
                                    ></rect>
                                }
                            })
                            .collect_view()}
                    </g>
                }
                    .into_any()
            } else {
                chart::empty_note(empty_text(), g).into_any()
            }}
            {marks.into_iter().map(|x| chart::wave_tick(x, g)).collect_view()}
        }
        .into_any()
    });
    chart::frame(
        title,
        t.s("chart-unit-daily", "Reported events per day"),
        &sources,
        Some(legend),
        chart::table(head, rows),
        chart::plot(Plot { summary, hint: hint(), probe, domain: (n > 1).then(|| (0.0, (n - 1) as f64)), zoom, draw }),
    )
}

/* ------------------------- one category, every source ------------------------- */

/// Running totals on the cycle's calendar, one line per source, the primary first.
pub fn cumulative_line(title: String, sources: Vec<data::Series>, day_zero: String, to: &str, zoom: Zoom) -> AnyView {
    let t = use_t("medschools");
    let lines: Arc<Vec<Line>> = Arc::new(
        sources
            .iter()
            .map(|s| {
                let mut days: Vec<&data::DayCount> = s.days.iter().collect();
                days.sort_by(|a, b| a.date.cmp(&b.date));
                let mut sum = 0.0;
                let points = days
                    .iter()
                    .map(|d| {
                        sum += d.count;
                        (geo::day_of_cycle(&d.date, &day_zero) as f64, sum)
                    })
                    .collect();
                let (color, dash) = source_style(&s.source);
                Line { name: labels::source(&s.source).to_owned(), color, dash, points: geo::zero_start(points, 0.0) }
            })
            .collect(),
    );
    let has_data = sources.first().is_some_and(|s| s.days.iter().any(|d| d.count > 0.0));
    let xs = || lines.iter().flat_map(|l| l.points.iter().map(|p| p.0));
    let last = xs().fold((geo::day_of_cycle(to, &day_zero) as f64).max(0.0), f64::max);
    let first = xs().fold(0.0, f64::min);
    let domain = (first, last);
    let top = geo::nice_max(lines.iter().filter_map(|l| l.points.last()).map(|p| p.1).fold(0.0, f64::max));
    let mut days: Vec<f64> = xs().collect();
    days.sort_by(f64::total_cmp);
    days.dedup();
    let rows = days
        .iter()
        .map(|d| {
            let mut row = vec![day(&geo::add_days(&day_zero, *d as i64), true)];
            row.extend(lines.iter().map(|l| number(geo::value_at(&l.points, *d).unwrap_or(0.0))));
            row
        })
        .collect();
    let cumulative = t.s("chart-cumulative", "cumulative");
    let mut head = vec![date_word()];
    head.extend(lines.iter().map(|l| format!("{} ({cumulative})", l.name)));
    let summary = summary(
        &lines
            .iter()
            .zip(&sources)
            .map(|(l, s)| (l.name.as_str(), s.days.iter().map(|d| d.count).sum()))
            .collect::<Vec<_>>(),
    );
    let names: Vec<&str> = lines.iter().map(|l| l.name.as_str()).collect();
    let sources_text = sources_line(names.first().copied().unwrap_or_default(), names.get(1..).unwrap_or_default());
    let legend = chart::legend(lines.iter().map(|l| (l.name.clone(), l.color, l.dash, 2.0)).collect());
    let probe = has_data.then(|| {
        let (lines, day_zero) = (lines.clone(), day_zero.clone());
        Probe {
            count: (last - first) as usize + 1,
            initial: None,
            x: Arc::new(move |g, i, window| geo::plot_x(first + i as f64, window.unwrap_or(domain), g)),
            at: Arc::new(move |i| {
                let d = first + i as f64;
                let rows = lines
                    .iter()
                    .map(|l| {
                        let v = geo::value_at(&l.points, d).unwrap_or(0.0);
                        Row {
                            name: l.name.clone(),
                            color: l.color,
                            dash: l.dash,
                            text: number(v),
                            y: Some(Box::new(move |g| geo::plot_y(v, top, g))),
                        }
                    })
                    .collect();
                (day(&geo::add_days(&day_zero, d as i64), true), rows)
            }),
        }
    });
    let draw: Draw = Arc::new(move |g, clip_id, window| {
        let view = window.unwrap_or(domain);
        let paths = lines
            .iter()
            .map(|l| path(geo::line_path(&geo::extend_step(&l.points, last), view, top, true, g), l.color, 2.0, l.dash))
            .collect_view()
            .into_any();
        let date = |v: i64| day(&geo::add_days(&day_zero, v), false);
        axes(g, clip_id, window, domain, top, has_data, &date, paths, ().into_any())
    });
    chart::frame(
        title,
        t.s("chart-unit-cumulative", "Reported events, running total"),
        &sources_text,
        legend,
        chart::table(head, rows),
        chart::plot(Plot { summary, hint: hint(), probe, domain: has_data.then_some(domain), zoom, draw }),
    )
}

/* ------------------------- cycle over cycle ------------------------- */

/// One line per cycle from ONE source, newest first, laid over one another by month and day.
pub fn cycle_overlay(title: String, cycles: Vec<(data::Cycle, Vec<data::Point>)>, source: &str, zoom: Zoom) -> AnyView {
    let t = use_t("medschools");
    let lines: Arc<Vec<Line>> = Arc::new(
        cycles
            .iter()
            .enumerate()
            .map(|(rank, (cycle, points))| {
                let start = cycle.cycle_year - 1;
                let mapped = points
                    .iter()
                    .map(|p| {
                        let date = geo::add_days(&cycle.day_zero_on, p.day as i64);
                        (geo::calendar_x(&date, start) as f64, p.cumulative)
                    })
                    .collect();
                let (color, dash) = CYCLE_STYLE[rank % CYCLE_STYLE.len()];
                let zero = geo::calendar_x(&cycle.day_zero_on, start) as f64;
                Line { name: data::cycle_label(cycle.cycle_year), color, dash, points: geo::zero_start(mapped, zero) }
            })
            .collect(),
    );
    let has_data = lines.iter().any(|l| !l.points.is_empty());
    let xs = || lines.iter().flat_map(|l| l.points.iter().map(|p| p.0));
    let domain = (xs().fold(0.0, f64::min), xs().fold(0.0, f64::max));
    let top = geo::nice_max(lines.iter().filter_map(|l| l.points.last()).map(|p| p.1).fold(0.0, f64::max));
    let mut all: Vec<f64> = xs().collect();
    all.sort_by(f64::total_cmp);
    all.dedup();
    let rows = all
        .iter()
        .map(|x| {
            let mut row = vec![day(&geo::calendar_date(*x as i64), false)];
            // Blank before a cycle starts and after its last report: it may still be running.
            row.extend(lines.iter().map(|l| match l.points.last() {
                Some(last) if *x <= last.0 => number(geo::value_at(&l.points, *x).unwrap_or(0.0)),
                _ => String::new(),
            }));
            row
        })
        .collect();
    let mut head = vec![date_word()];
    head.extend(lines.iter().map(|l| l.name.clone()));
    let summary =
        summary(&lines.iter().filter_map(|l| Some((l.name.as_str(), l.points.last()?.1))).collect::<Vec<_>>());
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
                            text: v.map_or_else(|| "\u{2013}".to_owned(), number),
                            y: v.map(|v| Box::new(move |g: &Geometry| geo::plot_y(v, top, g)) as chart::Height),
                        })
                    })
                    .collect();
                (day(&geo::calendar_date(x as i64), false), rows)
            }),
        }
    });
    let draw: Draw = Arc::new(move |g, clip_id, window| {
        let view = window.unwrap_or(domain);
        // Oldest first, so the newest cycle is on top.
        let paths = lines
            .iter()
            .rev()
            .map(|l| path(geo::line_path(&l.points, view, top, true, g), l.color, 2.0, l.dash))
            .collect_view()
            .into_any();
        let date = |v: i64| day(&geo::calendar_date(v), false);
        axes(g, clip_id, window, domain, top, has_data, &date, paths, ().into_any())
    });
    chart::frame(
        title,
        t.s("chart-unit-cumulative", "Reported events, running total"),
        &sources_line(labels::source(source), &[]),
        legend,
        chart::table(head, rows),
        chart::plot(Plot { summary, hint: hint(), probe, domain: has_data.then_some(domain), zoom, draw }),
    )
}

/* ------------------------- forecast ------------------------- */

const MEDIAN: (Option<&str>, f64) = (Some("6 3"), 2.0);
const BOUND: (Option<&str>, f64) = (Some("2 3"), 1.0);

/// The reported running total, then the median and the 10th and 90th percentiles to the end of the cycle.
pub fn forecast_band(title: String, kind: &str, data: &data::Forecast, zoom: Zoom) -> AnyView {
    let t = use_t("medschools");
    let observed_word = t.s("forecast-legend-observed", "Reported so far");
    let median_word = t.s("forecast-legend-median", "Median forecast");
    let range_word = t.s("forecast-legend-range", "10th to 90th percentile");
    let low_word = t.s("forecast-legend-low", "10th percentile");
    let high_word = t.s("forecast-legend-high", "90th percentile");
    let color = category_style(kind).0;
    let day_zero = data.day_zero_on.clone();
    let band: Arc<Vec<data::Band>> = Arc::new(data.band.clone());
    let has_band = !band.is_empty();
    let has_observed = !data.observed.is_empty();
    let has_data = has_observed || has_band;
    let obs: Arc<Vec<(f64, f64)>> =
        Arc::new(geo::zero_start(data.observed.iter().map(|p| (p.day, p.cumulative)).collect(), 0.0));
    let band_start = band.first().map(|b| b.day);
    let last_observed = data.observed.last().map_or(0.0, |p| p.day);
    let days = || data.observed.iter().map(|p| p.day).chain(data.band.iter().map(|b| b.day));
    let last = days().fold(last_observed.max(0.0), f64::max);
    let first = days().fold(0.0, f64::min);
    let domain = (first, last);
    let observed_total = obs.last().map_or(0.0, |p| p.1);
    let top = geo::nice_max(band.iter().map(|b| b.p90).fold(observed_total.max(0.0), f64::max));
    // The observed line runs on to where the band starts, so the two read as one path.
    let obs_line = band_start.map_or_else(|| obs.to_vec(), |start| geo::extend_step(&obs, start));
    let band_at = {
        let band = band.clone();
        move |d: f64| band.iter().find(|b| Some(d) >= band_start && b.day == d).copied()
    };

    // The table: a row a week from the cycle's start, and the last day.
    let mut table_days = Vec::new();
    let mut d = first;
    while d <= last {
        table_days.push(d);
        d += 7.0;
    }
    if table_days.last() != Some(&last) && has_data {
        table_days.push(last);
    }
    let rows = if has_data {
        table_days
            .iter()
            .map(|d| {
                let b = band_at(*d);
                let o = (*d <= last_observed && has_observed).then(|| number(geo::value_at(&obs, *d).unwrap_or(0.0)));
                let of = |pick: fn(&data::Band) -> f64| b.as_ref().map(|b| number(pick(b))).unwrap_or_default();
                vec![
                    day(&geo::add_days(&day_zero, *d as i64), true),
                    o.unwrap_or_default(),
                    of(|b| b.p50),
                    of(|b| b.p10),
                    of(|b| b.p90),
                ]
            })
            .collect()
    } else {
        Vec::new()
    };
    let head = [date_word().as_str(), observed_word, median_word, low_word, high_word].map(str::to_owned).to_vec();
    let mut lines = Vec::new();
    if has_observed {
        lines.push((observed_word, observed_total));
    }
    if let Some(b) = band.last() {
        lines.push((median_word, b.p50));
    }
    let summary = summary(&lines);
    let mut keys = Vec::new();
    if has_observed {
        keys.push((observed_word.to_owned(), color, None, 2.0));
    }
    if has_band {
        keys.push((median_word.to_owned(), color, MEDIAN.0, 2.0));
        keys.push((range_word.to_owned(), color, BOUND.0, BOUND.1));
    }
    let probe = has_data.then(|| {
        let (obs, day_zero, band_at) = (obs.clone(), day_zero.clone(), band_at.clone());
        Probe {
            count: (last - first) as usize + 1,
            initial: Some((band_start.unwrap_or(last_observed).min(last) - first).max(0.0) as usize),
            x: Arc::new(move |g, i, window| geo::plot_x(first + i as f64, window.unwrap_or(domain), g)),
            at: Arc::new(move |i| {
                let d = first + i as f64;
                let row = |name: &str, dash, v: f64| Row {
                    name: name.to_owned(),
                    color,
                    dash,
                    text: number(v),
                    y: Some(Box::new(move |g| geo::plot_y(v, top, g))),
                };
                let rows = match band_at(d).filter(|_| !(has_observed && d <= last_observed)) {
                    Some(b) => vec![
                        row(median_word, MEDIAN.0, b.p50),
                        row(high_word, BOUND.0, b.p90),
                        row(low_word, BOUND.0, b.p10),
                    ],
                    None => vec![row(observed_word, None, geo::value_at(&obs, d).unwrap_or(0.0))],
                };
                (day(&geo::add_days(&day_zero, d as i64), true), rows)
            }),
        }
    });
    let draw: Draw = Arc::new(move |g, clip_id, window| {
        let view = window.unwrap_or(domain);
        let line = |pick: fn(&data::Band) -> f64| {
            let points: Vec<(f64, f64)> = band.iter().map(|b| (b.day, pick(b))).collect();
            geo::line_path(&points, view, top, false, g)
        };
        let paths = view! {
            {has_band
                .then(|| {
                    view! {
                        {path(line(|b| b.p90), color, BOUND.1, BOUND.0)}
                        {path(line(|b| b.p10), color, BOUND.1, BOUND.0)}
                        {path(line(|b| b.p50), color, MEDIAN.1, MEDIAN.0)}
                    }
                })}
            {has_observed.then(|| path(geo::line_path(&obs_line, view, top, true, g), color, 2.0, None))}
        }
        .into_any();
        let date = |v: i64| day(&geo::add_days(&day_zero, v), false);
        axes(g, clip_id, window, domain, top, has_data, &date, paths, ().into_any())
    });
    let source = data.source.as_deref().map(labels::source).unwrap_or_default();
    chart::frame(
        title,
        t.s("chart-unit-cumulative", "Reported events, running total"),
        &sources_line(source, &[]),
        chart::legend(keys),
        chart::table(head, rows),
        chart::plot(Plot { summary, hint: hint(), probe, domain: has_data.then_some(domain), zoom, draw }),
    )
}

/* ------------------------- arrivals ------------------------- */

/// A histogram in one category's colour: the full label, the short axis label and the count of each bar.
pub fn arrival_bars(
    title: String,
    items: Vec<(String, Option<String>, f64)>,
    color: &'static str,
    unit: &str,
    sources: &str,
    head: [String; 2],
    zoom: Zoom,
) -> AnyView {
    let total: f64 = items.iter().map(|i| i.2).sum();
    let has_data = total > 0.0;
    let items = Arc::new(items);
    let counts: Vec<f64> = if has_data { items.iter().map(|i| i.2).collect() } else { Vec::new() };
    let top = geo::nice_max(counts.iter().copied().fold(0.0, f64::max));
    let fill = color.replace("-text)", "-fill)");
    let table = chart::table(head.to_vec(), items.iter().map(|i| vec![i.0.clone(), number(i.2)]).collect());
    let summary = summary(&[(&title, total)]);
    let probe = has_data.then(|| {
        let (items, counts, name) = (items.clone(), counts.clone(), title.clone());
        let x = counts.clone();
        Probe {
            count: items.len(),
            initial: None,
            x: Arc::new(move |g, i, _| {
                let bar = geo::bars(&x, top, g)[i];
                bar.0 + bar.2 / 2.0
            }),
            at: Arc::new(move |i| {
                let counts = counts.clone();
                let row = Row {
                    name: name.clone(),
                    color,
                    dash: None,
                    text: number(items[i].2),
                    y: Some(Box::new(move |g| geo::bars(&counts, top, g)[i].1)),
                };
                (items[i].0.clone(), vec![row])
            }),
        }
    });
    let draw: Draw = Arc::new(move |g, clip_id, _| {
        let bars = geo::bars(&counts, top, g);
        let y = geo::y_ticks(top, g).into_iter().map(|(v, y)| (number(v), y)).collect();
        let x = bars
            .iter()
            .zip(items.iter())
            .filter_map(|(bar, item)| Some((bar.0 + bar.2 / 2.0, item.1.clone()?)))
            .collect();
        view! {
            {chart::clip(clip_id, g)}
            {chart::y_axis(y, g)}
            {chart::x_axis(x, g)}
            {if has_data {
                view! {
                    <g clip-path=format!("url(#{clip_id})")>
                        {bars
                            .into_iter()
                            .map(|(x, y, w, h)| {
                                view! {
                                    <rect
                                        x=x.to_string()
                                        y=y.to_string()
                                        width=w.to_string()
                                        height=h.to_string()
                                        fill=fill.clone()
                                        stroke=color
                                        stroke-width="1"
                                    ></rect>
                                }
                            })
                            .collect_view()}
                    </g>
                }
                    .into_any()
            } else {
                chart::empty_note(empty_text(), g).into_any()
            }}
        }
        .into_any()
    });
    chart::frame(
        title,
        unit,
        sources,
        None,
        table,
        chart::plot(Plot { summary, hint: hint(), probe, domain: None, zoom, draw }),
    )
}
