//! The shared charts (`components/ui/bar-chart.tsx`, `day-heatmap.tsx`, `line-chart.tsx`, `chart-skeleton.tsx`),
//! written out: the same classes, and the same numbers in words for who cannot see them.

use kit::js::short;
use kit::{Html as Markup, html};

use super::format;
use crate::engine::history;

pub struct Columns<'a> {
    pub label: &'a str,
    pub value: &'a str,
}

/// Bars of values that are not below zero: (label, value, the value as words).
pub fn bars(rows: &[(String, i64, String)], label: &str, summary: &str, columns: Columns) -> Markup {
    let max = rows.iter().map(|row| row.1).max().unwrap_or(0).max(0);
    html! {
        figure class="m-0" {
            figcaption class="sr-only" { (summary) }
            div aria-hidden="true" class="flex h-28 items-end gap-0.5 border-b border-site-border" {
                @for row in rows {
                    div class="min-w-0 flex-1" style={
                        "height:" (if max > 0 { [short(row.1 as f64 * 100.0 / max as f64), "%".into()].concat() } else { "0".into() })
                        ";min-height:" (if row.1 > 0 { "2px" } else { "0" })
                        ";background:var(--chart-ink, var(--site-text))"
                    } {}
                }
            }
            @if let (Some(first), Some(last)) = (rows.first(), rows.last()) {
                div aria-hidden="true" class="mt-1 font-mono text-xs leading-[1.3] text-site-text-muted flex justify-between" {
                    span { (first.0) }
                    span { (last.0) }
                }
            }
            div class="sr-only" {
                table {
                    caption { (label) }
                    thead { tr { th scope="col" { (columns.label) } th scope="col" { (columns.value) } } }
                    tbody { @for row in rows { tr { th scope="row" { (row.0) } td { (row.2) } } } }
                }
            }
        }
    }
}

/// `heatLevel`, and the share of the ink in each shade.
fn mix(count: i64, max: i64) -> u8 {
    if count <= 0 || max <= 0 {
        return 8;
    }
    let r = count as f64 / max as f64;
    if r > 0.75 {
        100
    } else if r > 0.5 {
        72
    } else if r > 0.25 {
        48
    } else {
        28
    }
}

/// A year of days, a column for each week. `days` is oldest first and one after another.
pub fn heatmap(days: &[(String, i64)], first_day: i64, label: &str, summary: &str, columns: Columns) -> Markup {
    let offset = days.first().map_or(0, |d| (history::weekday(&d.0) - first_day + 7) % 7) as usize;
    let cells: Vec<Option<&(String, i64)>> = std::iter::repeat_n(None, offset).chain(days.iter().map(Some)).collect();
    let weeks: Vec<&[Option<&(String, i64)>]> = cells.chunks(7).collect();
    let weeks = &weeks[weeks.len().saturating_sub(53)..];
    let max = days.iter().map(|d| d.1).max().unwrap_or(0).max(0);
    html! {
        figure class="m-0" {
            figcaption class="sr-only" { (summary) }
            div aria-hidden="true" class="grid w-full gap-0.5"
                style={ "grid-template-columns:repeat(" (weeks.len().max(1)) ", minmax(0, 1fr));max-width:" (weeks.len() * 16) "px" } {
                @for week in weeks {
                    div class="grid min-w-0 gap-0.5" style="grid-template-columns:minmax(0, 1fr)" {
                        @for cell in week.iter() {
                            @match cell {
                                Some(day) => {
                                    div data-key=(day.0) class="aspect-square w-full rounded-site-sm" style={
                                        "background:color-mix(in srgb, var(--heat-ink, var(--site-text)) " (mix(day.1, max))
                                        "%, var(--heat-ground, var(--site-bg)))"
                                    } {}
                                }
                                None => { div class="aspect-square w-full" {} }
                            }
                        }
                    }
                }
            }
            div class="sr-only" {
                table {
                    caption { (label) }
                    thead { tr { th scope="col" { (columns.label) } th scope="col" { (columns.value) } } }
                    tbody {
                        @for day in days {
                            tr {
                                th scope="row" { (format::day(&day.0, format::Style::Medium)) }
                                td { (format::num(day.1)) }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn skeleton(class: &str) -> Markup {
    html! { div data-slot="skeleton" class={ "rounded-site-sm bg-site-bg-subtle " (class) } {} }
}

pub fn bars_skeleton() -> Markup {
    html! {
        div aria-hidden="true" data-slot="bar-chart-skeleton" {
            div class="flex h-28 items-end border-b border-site-border" {
                div data-slot="skeleton" class="h-full w-full rounded-none bg-site-bg-subtle" {}
            }
            div class="mt-1 flex justify-between" {
                @for _ in 0..2 {
                    div data-slot="skeleton-text" aria-hidden="true" {
                        div class="font-mono text-xs leading-[1.3] text-site-text-muted flex h-[1lh] items-center" {
                            div data-slot="skeleton" class="h-[0.72em] max-w-full rounded-site-sm bg-site-bg-subtle" style="inline-size:3rem" {}
                        }
                    }
                }
            }
        }
    }
}

pub fn heatmap_skeleton() -> Markup {
    html! {
        div data-slot="skeleton" aria-hidden="true" class="w-full rounded-site-sm bg-site-bg-subtle"
            style="max-width:848px;aspect-ratio:53 / 7" {}
    }
}

pub fn line_skeleton(label: &str) -> Markup {
    html! {
        div data-slot="line-chart-skeleton" {
            div class="flex items-center justify-between gap-3" {
                p class="text-[13px] leading-[1.3] font-semibold text-site-text-muted" { (label) }
                (skeleton("h-7 w-24 pointer-coarse:h-11"))
            }
            (skeleton("mt-2 aspect-[640/260] w-full"))
            p aria-hidden="true" class="mt-1 font-mono text-xs leading-[1.3] text-site-text-muted min-h-[1.2em]" {}
        }
    }
}

/// Round tick positions covering [min, max] (`niceTicks`).
fn ticks(mut min: f64, mut max: f64) -> Vec<f64> {
    if min == max {
        let pad = if min == 0.0 { 1.0 } else { min.abs() * 0.1 };
        min -= pad;
        max += pad;
    }
    let raw = (max - min) / 4.0;
    let mag = 10f64.powi(raw.log10().floor() as i32);
    let norm = raw / mag;
    let step = mag
        * if norm <= 1.0 {
            1.0
        } else if norm <= 2.0 {
            2.0
        } else if norm <= 5.0 {
            5.0
        } else {
            10.0
        };
    let mut out = Vec::new();
    let mut v = (min / step).floor() * step;
    while v <= (max / step).ceil() * step + step / 2.0 {
        out.push((v / step + 0.5).floor() * step);
        v += step;
    }
    out
}

/// What the line chart says, already in the reader's language.
pub struct Words<'a> {
    pub label: &'a str,
    pub series: &'a str,
    pub show_chart: &'a str,
    pub show_table: &'a str,
    pub day: &'a str,
    pub points: &'a str,
    pub summary: &'a str,
}

const INK: &str = "var(--chart-ink, var(--site-text))";
const MUTED: &str = "var(--chart-ink-2, var(--site-text-muted))";
const RULE: &str = "var(--chart-rule, var(--site-border))";

/// One line of values over time: (x as words, y). `active` is the point being read, `table` the numbers instead.
pub fn line(
    points: &[(String, f64)],
    words: Words,
    table: bool,
    active: Option<usize>,
    toggle: &str,
    at: impl Fn(usize) -> String,
) -> Markup {
    let n = points.len();
    if n == 0 {
        return html! {};
    }
    let low = points.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
    let high = points.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max);
    let ticks = ticks(low, high);
    let (lo, hi) = (ticks.first().copied().unwrap_or(0.0), ticks.last().copied().unwrap_or(1.0));
    let (w, h, left, right, top, bottom) = (640.0, 260.0, 48.0, 14.0, 14.0, 30.0);
    let px =
        |i: usize| left + if n > 1 { i as f64 / (n - 1) as f64 * (w - left - right) } else { (w - left - right) / 2.0 };
    let py = |v: f64| {
        let span = if hi > lo { hi - lo } else { 1.0 };
        top + (1.0 - (v - lo) / span) * (h - top - bottom)
    };
    let reading = |i: usize| format!("{}: {} {}", points[i].0, words.series, short(points[i].1));
    let stop = active.filter(|i| *i < n).unwrap_or(n - 1);
    let mut labels = vec![0, (n - 1) / 2, n - 1];
    labels.dedup();
    let drawn: Vec<String> =
        points.iter().enumerate().map(|(i, p)| format!("{},{}", short(px(i)), short(py(p.1)))).collect();
    html! {
        figure class="m-0" {
            div class="flex items-center justify-between gap-3" {
                figcaption class="text-[13px] leading-[1.3] font-semibold text-site-text-muted" { (words.label) }
                button type="button" aria-pressed=(if table { "true" } else { "false" }) data-do=(toggle)
                    class="inline-flex min-h-7 items-center rounded-app-sm px-2 text-xs font-medium text-app-text-muted pointer-coarse:min-h-11 hover:text-app-text" {
                    (if table { words.show_chart } else { words.show_table })
                }
            }
            @if table {
                div class="mt-2 max-h-72 overflow-auto" data-key="table" {
                    table class="w-full text-start text-sm" {
                        caption class="sr-only" { (words.label) }
                        thead {
                            tr class="border-b" style={ "border-color:" (RULE) } {
                                th scope="col" class="py-1.5 pe-3 text-start font-medium" { (words.day) }
                                th scope="col" class="py-1.5 pe-3 text-end font-medium" { (words.series) }
                            }
                        }
                        tbody {
                            @for p in points {
                                tr class="border-b" style={ "border-color:" (RULE) } {
                                    th scope="row" class="py-1.5 pe-3 text-start font-normal" { (p.0) }
                                    td class="py-1.5 pe-3 text-end font-mono" { (short(p.1)) }
                                }
                            }
                        }
                    }
                }
            } @else {
                div class="relative mt-2" data-key="chart" dir="ltr" {
                    svg viewBox="0 0 640 260" preserveAspectRatio="xMidYMid meet" role="img"
                        aria-label={ (words.label) ". " (words.summary) } class="block h-auto w-full" {
                        @for v in &ticks {
                            g {
                                line x1="48" x2="626" y1=(short(py(*v))) y2=(short(py(*v))) stroke=(RULE) stroke-width="1" {}
                                text x="42" y=(short(py(*v))) text-anchor="end" dominant-baseline="middle" font-size="11"
                                    fill=(MUTED) { (short(*v)) }
                            }
                        }
                        @for i in &labels {
                            text x=(short(px(*i))) y="252"
                                text-anchor=(if *i == 0 && n > 1 { "start" } else if *i == n - 1 && n > 1 { "end" } else { "middle" })
                                font-size="11" fill=(MUTED) { (points[*i].0) }
                        }
                        @if n > 1 {
                            polyline points=(drawn.join(" ")) fill="none" stroke=(INK) stroke-width="1.5"
                                stroke-linejoin="round" stroke-linecap="round" {}
                        } @else {
                            circle cx=(short(px(0))) cy=(short(py(points[0].1))) r="3" fill=(INK) {}
                        }
                        @if let Some(i) = active.filter(|i| *i < n) {
                            g {
                                line x1=(short(px(i))) x2=(short(px(i))) y1="14" y2="230" stroke=(RULE) stroke-width="1" {}
                                circle cx=(short(px(i))) cy=(short(py(points[i].1))) r="4" fill=(INK) {}
                            }
                        }
                    }
                    svg viewBox="0 0 640 260" preserveAspectRatio="xMidYMid meet" role="group" aria-label=(words.points)
                        class="absolute inset-0 block h-full w-full" {
                        @for (i, p) in points.iter().enumerate() {
                            circle data-key=(i) data-point-on[i == stop] role="img" aria-label=(reading(i))
                                tabindex=(if i == stop { "0" } else { "-1" }) cx=(short(px(i))) cy=(short(py(p.1)))
                                r=(if n > 120 { "5" } else { "8" }) fill="transparent" data-over=(at(i)) data-do=(at(i)) {}
                        }
                    }
                }
                p class="mt-1 font-mono text-xs leading-[1.3] text-site-text-muted min-h-[1.2em]" aria-live="polite" {
                    @if let Some(i) = active.filter(|i| *i < n) { (reading(i)) }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ticks_are_round_and_cover_the_values() {
        assert_eq!(ticks(12.0, 97.0), [0.0, 50.0, 100.0]);
        assert_eq!(ticks(80.0, 80.0), [70.0, 75.0, 80.0, 85.0, 90.0]);
        assert_eq!(ticks(0.0, 0.0), [-1.0, -0.5, 0.0, 0.5, 1.0]);
    }
}
