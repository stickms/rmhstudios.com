//! `components/ui/line-chart.tsx`, drawn as it draws.

use kit::js::short;
use kit::{Html, act, html};

use super::Msg;
use super::library::LibraryMsg;
use super::parts::{self, Look, Size};
use crate::engine;

pub struct Series {
    pub label: &'static str,
    pub points: Vec<(String, f64)>,
}

pub struct Labels {
    pub chart: &'static str,
    pub show_chart: &'static str,
    pub show_table: &'static str,
    pub day: &'static str,
    pub points: &'static str,
}

/// Which chart is a table and which point is looked at.
#[derive(Default, Clone)]
pub struct Looked {
    pub table: bool,
    pub active: Option<usize>,
}

const W: f64 = 640.0;
const H: f64 = 260.0;
const LEFT: f64 = 48.0;
const RIGHT: f64 = 14.0;
const TOP: f64 = 14.0;
const BOTTOM: f64 = 30.0;
const INK: [&str; 2] = ["var(--chart-ink, var(--site-text))", "var(--chart-ink-2, var(--site-text-muted))"];
const RULE: &str = "var(--chart-rule, var(--site-border))";

/// `niceTicks`.
fn ticks(mut min: f64, mut max: f64) -> Vec<f64> {
    if min == max {
        let pad = if min.abs() * 0.1 == 0.0 { 1.0 } else { min.abs() * 0.1 };
        (min, max) = (min - pad, max + pad);
    }
    let raw = (max - min) / 4.0;
    let magnitude = 10f64.powf(raw.log10().floor());
    let norm = raw / magnitude;
    let step = magnitude
        * if norm <= 1.0 {
            1.0
        } else if norm <= 2.0 {
            2.0
        } else if norm <= 5.0 {
            5.0
        } else {
            10.0
        };
    let end = (max / step).ceil() * step + step / 2.0;
    let mut out = Vec::new();
    let mut value = (min / step).floor() * step;
    while value <= end && out.len() < 20 {
        out.push((value / step).round() * step);
        value += step;
    }
    out
}

pub fn line_chart(
    which: u8,
    series: &[Series],
    labels: &Labels,
    looked: &Looked,
    y: impl Fn(f64) -> String,
    x: impl Fn(&str) -> String,
    summary: impl Fn(&str, String, String, String, String) -> String,
) -> Html {
    let mut xs: Vec<&str> = series.iter().flat_map(|s| s.points.iter().map(|p| p.0.as_str())).collect();
    // Run numbers in their own order, days by their names.
    if xs.iter().any(|x| x.contains('-')) {
        xs.sort_unstable();
    }
    let mut seen: Vec<&str> = Vec::new();
    xs.retain(|x| {
        !seen.contains(x) && {
            seen.push(x);
            true
        }
    });
    if xs.is_empty() {
        return html! {};
    }
    let all = || series.iter().flat_map(|s| s.points.iter().map(|p| p.1));
    let marks = ticks(all().fold(f64::INFINITY, f64::min), all().fold(f64::NEG_INFINITY, f64::max));
    let (low, high) = (marks[0], marks[marks.len() - 1]);
    let n = xs.len();
    let px =
        |i: usize| LEFT + if n > 1 { i as f64 / (n - 1) as f64 * (W - LEFT - RIGHT) } else { (W - LEFT - RIGHT) / 2.0 };
    let span = if high == low { 1.0 } else { high - low };
    let py = |v: f64| TOP + (1.0 - (v - low) / span) * (H - TOP - BOTTOM);
    let value = |s: &Series, at: &str| s.points.iter().find(|p| p.0 == at).map(|p| p.1);
    let reading = |i: usize| {
        let said: Vec<String> =
            series.iter().filter_map(|s| Some([s.label, " ", &y(value(s, xs[i])?)].concat())).collect();
        [x(xs[i]), ": ".into(), said.join(", ")].concat()
    };
    let told: Vec<String> = series
        .iter()
        .filter(|s| !s.points.is_empty())
        .map(|s| {
            let low = s.points.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
            let high = s.points.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max);
            summary(s.label, y(s.points[0].1), y(s.points[s.points.len() - 1].1), y(low), y(high))
        })
        .collect();
    let active = looked.active.filter(|i| *i < n);
    let stop = active.unwrap_or(n - 1);
    let mut under = vec![0, (n - 1) / 2, n - 1];
    under.dedup();
    let view_box = ["0 0 ", &short(W), " ", &short(H)].concat();
    let toggle = Msg::Library(LibraryMsg::ChartTable(which));
    html! {
        figure class="m-0" {
            div class="flex items-center justify-between gap-3" {
                figcaption class="t-label" { (labels.chart) }
                button type="button" aria-pressed=(if looked.table { "true" } else { "false" }) data-do=(act(&toggle))
                    class=(parts::button_class(Look::Ghost, Size::Xs)) {
                    @if looked.table { (labels.show_chart) } @else { (labels.show_table) }
                }
            }
            @if looked.table {
                div class="mt-2 max-h-72 overflow-auto" {
                    table class="w-full text-start text-sm" {
                        caption class="sr-only" { (labels.chart) }
                        thead { tr class="border-b" style={ "border-color:" (RULE) } {
                            th scope="col" class="py-1.5 pe-3 font-medium text-start" { (labels.day) }
                            @for s in series { th scope="col" class="py-1.5 pe-3 text-end font-medium" { (s.label) } }
                        } }
                        tbody {
                            @for at in &xs {
                                tr class="border-b" style={ "border-color:" (RULE) } {
                                    th scope="row" class="py-1.5 pe-3 font-normal text-start" { (x(at)) }
                                    @for s in series { td class="py-1.5 pe-3 text-end font-mono" { @if let Some(v) = value(s, at) { (y(v)) } } }
                                }
                            }
                        }
                    }
                }
            } @else {
                div class="relative mt-2" dir="ltr" {
                    svg viewBox=(view_box) preserveAspectRatio="xMidYMid meet" role="img" aria-label={ (labels.chart) ". " (told.join(" ")) } class="block h-auto w-full" {
                        @for v in &marks {
                            g {
                                line x1=(short(LEFT)) x2=(short(W - RIGHT)) y1=(short(py(*v))) y2=(short(py(*v))) stroke=(RULE) stroke-width="1" {}
                                text x=(short(LEFT - 6.0)) y=(short(py(*v))) text-anchor="end" dominant-baseline="middle" font-size="11" fill=(INK[1]) { (y(*v)) }
                            }
                        }
                        @for &i in &under {
                            text x=(short(px(i))) y=(short(H - 8.0))
                                text-anchor=(if i == 0 && n > 1 { "start" } else if i == n - 1 && n > 1 { "end" } else { "middle" })
                                font-size="11" fill=(INK[1]) { (x(xs[i])) }
                        }
                        @for (si, s) in series.iter().enumerate() {
                            @if s.points.len() > 1 {
                                polyline points=(s.points.iter().map(|p| [short(px(xs.iter().position(|at| *at == p.0).unwrap_or(0))), short(py(p.1))].join(",")).collect::<Vec<_>>().join(" "))
                                    fill="none" stroke=(INK[si.min(1)]) stroke-width=(if si == 0 { "1.5" } else { "2" })
                                    stroke-dasharray=[(si != 0).then_some("6 4")] stroke-linejoin="round" stroke-linecap="round" {}
                            }
                        }
                        @if let Some(i) = active {
                            g {
                                line x1=(short(px(i))) x2=(short(px(i))) y1=(short(TOP)) y2=(short(H - BOTTOM)) stroke=(RULE) stroke-width="1" {}
                                @for (si, s) in series.iter().enumerate() {
                                    @if let Some(v) = value(s, xs[i]) { circle cx=(short(px(i))) cy=(short(py(v))) r="4" fill=(INK[si.min(1)]) {} }
                                }
                            }
                        }
                        @if series.first().is_some_and(|s| s.points.len() == 1) {
                            @for (si, s) in series.iter().enumerate() {
                                @if let Some(p) = s.points.first() {
                                    circle cx=(short(px(xs.iter().position(|at| *at == p.0).unwrap_or(0)))) cy=(short(py(p.1))) r="3" fill=(INK[si.min(1)]) {}
                                }
                            }
                        }
                    }
                    svg viewBox=(view_box) preserveAspectRatio="xMidYMid meet" role="group" aria-label=(labels.points) class="absolute inset-0 block h-full w-full" {
                        @for (i, at) in xs.iter().enumerate() {
                            @let point = Msg::Library(LibraryMsg::Point(which, i, n));
                            circle role="img" aria-label=(reading(i)) tabindex=(if i == stop { "0" } else { "-1" })
                                data-point=[(active == Some(i)).then_some("on")] data-over=(act(&point)) data-down=(act(&point))
                                cx=(short(px(i))) cy=(short(py(series.iter().find_map(|s| value(s, at)).unwrap_or(0.0))))
                                r=(if n > 120 { "5" } else { "8" }) fill="transparent" {}
                        }
                    }
                }
                p class="t-meta mt-1 min-h-[1.2em]" aria-live="polite" { @if let Some(i) = active { (reading(i)) } }
            }
        }
    }
}

/// `rollingAverage` over a week, to one decimal.
pub fn rolling(values: &[f64]) -> Vec<f64> {
    (0..values.len())
        .map(|i| {
            let slice = &values[i.saturating_sub(6)..=i];
            engine::round1(slice.iter().sum::<f64>() / slice.len() as f64)
        })
        .collect()
}
